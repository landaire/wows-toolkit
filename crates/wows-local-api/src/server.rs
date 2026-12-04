//! The HTTP server: listening, the checks every request passes, dispatch to the backend, and
//! encoding.

use std::convert::Infallible;
use std::net::IpAddr;
use std::net::Ipv4Addr;
use std::net::Ipv6Addr;
use std::net::SocketAddr;
use std::sync::Arc;
use std::time::Duration;

use bytes::Bytes;
use http_body_util::BodyExt;
use http_body_util::Full;
use http_body_util::LengthLimitError;
use http_body_util::Limited;
use hyper::HeaderMap;
use hyper::Method;
use hyper::Request;
use hyper::Response;
use hyper::StatusCode;
use hyper::body::Incoming;
use hyper::header;
use hyper::header::HeaderValue;
use hyper::service::service_fn;
use hyper_util::rt::TokioExecutor;
use hyper_util::rt::TokioIo;
use hyper_util::rt::TokioTimer;
use hyper_util::server::conn::auto;
use hyper_util::server::graceful::GracefulShutdown;
use serde::Serialize;
use tokio::net::TcpListener;
use tokio::sync::Semaphore;
use tokio::sync::watch;
use tokio_util::sync::CancellationToken;

use crate::backend::Backend;
use crate::current_match::CurrentMatch;
use crate::error::ApiError;
use crate::error::ErrorBody;
use crate::error::ErrorCode;
use crate::error::ListenError;
use crate::loopback;
use crate::route::Route;
use crate::route::route;
use crate::ship::Png;
use crate::translation::SingleTranslation;
use crate::translation::TranslateRequest;
use crate::websocket;

/// What the current match feed holds: the match, or `None` while none has been observed.
pub type MatchFeed = watch::Receiver<Option<CurrentMatch>>;

/// The address a server is bound to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Endpoint {
    address: SocketAddr,
}

impl Endpoint {
    pub const fn new(address: SocketAddr) -> Self {
        Self { address }
    }

    pub const fn address(self) -> SocketAddr {
        self.address
    }

    /// The base URL a client on this machine uses. An unspecified bind address is reached through
    /// loopback.
    pub fn url(self) -> String {
        let ip = match self.address.ip() {
            IpAddr::V4(ip) if ip.is_unspecified() => IpAddr::V4(Ipv4Addr::LOCALHOST),
            IpAddr::V6(ip) if ip.is_unspecified() => IpAddr::V6(Ipv6Addr::LOCALHOST),
            ip => ip,
        };

        format!("http://{}", SocketAddr::new(ip, self.address.port()))
    }
}

/// A bound server, ready to serve.
pub struct LocalApiServer {
    listener: TcpListener,
    endpoint: Endpoint,
    backend: Arc<dyn Backend>,
    feed: MatchFeed,
}

/// What every request handler reads.
struct Shared {
    backend: Arc<dyn Backend>,
    feed: MatchFeed,
    endpoint: Endpoint,
    /// Bounds the open WebSockets, which outlive the connection slot their upgrade held.
    sockets: Arc<Semaphore>,
    shutdown: CancellationToken,
}

impl LocalApiServer {
    /// Binds `address`, which must be a loopback one: the API has no authentication.
    pub async fn bind(address: SocketAddr, backend: Arc<dyn Backend>, feed: MatchFeed) -> Result<Self, ListenError> {
        if !address.ip().is_loopback() {
            return Err(ListenError::NotLoopback { address });
        }
        let listener = TcpListener::bind(address).await.map_err(|source| ListenError::Bind { address, source })?;
        let bound = listener.local_addr().map_err(|source| ListenError::LocalAddress { address, source })?;

        Ok(Self { listener, endpoint: Endpoint::new(bound), backend, feed })
    }

    pub fn endpoint(&self) -> Endpoint {
        self.endpoint
    }

    /// Serves until `shutdown` is cancelled, then closes every WebSocket and waits a bounded time
    /// for open requests to finish.
    pub async fn run(self, shutdown: CancellationToken) {
        // Bounds descriptors and tasks a local process can make the server hold.
        const MAX_CONNECTIONS: usize = 64;
        const MAX_SOCKETS: usize = 32;
        // A connection that never finishes its headers would hold a slot.
        const HEADER_READ_TIMEOUT: Duration = Duration::from_secs(10);
        const DRAIN_TIMEOUT: Duration = Duration::from_secs(5);
        // Keeps a persistent accept failure such as descriptor exhaustion from spinning.
        const ACCEPT_RETRY_DELAY: Duration = Duration::from_millis(100);

        let Self { listener, endpoint, backend, feed } = self;
        let shared = Arc::new(Shared {
            backend,
            feed,
            endpoint,
            sockets: Arc::new(Semaphore::new(MAX_SOCKETS)),
            shutdown: shutdown.child_token(),
        });
        // HTTP/1 only: protocol detection waits for a first byte without a timeout, so an idle
        // socket would hold a connection slot forever.
        let mut builder = auto::Builder::new(TokioExecutor::new()).http1_only();
        builder.http1().timer(TokioTimer::new()).header_read_timeout(HEADER_READ_TIMEOUT);
        let graceful = GracefulShutdown::new();
        let permits = Arc::new(Semaphore::new(MAX_CONNECTIONS));
        tracing::info!(address = %endpoint.address(), "serving the local API");

        loop {
            let permit = tokio::select! {
                () = shutdown.cancelled() => break,
                permit = Arc::clone(&permits).acquire_owned() => {
                    permit.expect("the connection semaphore is never closed")
                }
            };
            let accepted = tokio::select! {
                () = shutdown.cancelled() => break,
                accepted = listener.accept() => accepted,
            };
            let (stream, peer) = match accepted {
                Ok(accepted) => accepted,
                Err(error) => {
                    tracing::warn!(%error, "failed to accept a connection");
                    tokio::time::sleep(ACCEPT_RETRY_DELAY).await;
                    continue;
                }
            };

            let shared = Arc::clone(&shared);
            let service = service_fn(move |request| {
                let shared = Arc::clone(&shared);
                async move { Ok::<_, Infallible>(handle(&shared, request).await) }
            });
            let connection = builder.serve_connection_with_upgrades(TokioIo::new(stream), service).into_owned();
            let connection = graceful.watch(connection);
            tokio::spawn(async move {
                if let Err(error) = connection.await {
                    tracing::debug!(%peer, %error, "connection ended with an error");
                }
                drop(permit);
            });
        }

        drop(listener);
        shared.shutdown.cancel();
        if tokio::time::timeout(DRAIN_TIMEOUT, graceful.shutdown()).await.is_err() {
            tracing::warn!("local API connections still open after shutdown; abandoning them");
        }
        tracing::info!(address = %endpoint.address(), "local API stopped");
    }
}

type Answer = Response<Full<Bytes>>;

async fn handle(shared: &Shared, request: Request<Incoming>) -> Answer {
    if let Err(error) = check_host(request.headers(), shared.endpoint) {
        return error_answer(&error);
    }
    let origin = match allowed_origin(request.headers()) {
        Ok(origin) => origin,
        Err(error) => return error_answer(&error),
    };

    let answer = if request.method() == Method::OPTIONS {
        preflight()
    } else {
        dispatch(shared, request).await.unwrap_or_else(|error| error_answer(&error))
    };

    with_origin(answer, origin)
}

async fn dispatch(shared: &Shared, request: Request<Incoming>) -> Result<Answer, ApiError> {
    let route = route(request.method(), request.uri().path(), request.uri().query())?;
    let backend = &shared.backend;

    match route {
        Route::CurrentMatch => {
            let current = shared.feed.borrow().clone().filter(|current| current.in_progress);
            let current =
                current.ok_or_else(|| ApiError::new(ErrorCode::NoMatchInProgress, "no battle is in progress"))?;
            json_answer(&current)
        }
        Route::LastMatch => {
            let last = shared.feed.borrow().clone();
            let last = last.ok_or_else(|| {
                ApiError::new(ErrorCode::NoMatch, "no match has been observed since the program started")
            })?;
            json_answer(&last)
        }
        Route::WebSocket => websocket::upgrade(request, shared.feed.clone(), &shared.sockets, &shared.shutdown),
        Route::Ship { ship } => json_answer(&backend.ship(ship).await?),
        Route::ShipImage { ship, kind } => Ok(png_answer(backend.ship_image(ship, kind).await?)),
        Route::Translate(query) => {
            let request = TranslateRequest { language: query.language, keys: vec![query.key], build: query.build };
            let answer = SingleTranslation::from_batch(backend.translate(request).await?)
                .ok_or_else(|| ApiError::new(ErrorCode::Internal, "the backend did not answer the one key asked"))?;
            json_answer(&answer)
        }
        Route::TranslateBatch => {
            let request = read_batch(request).await?;
            json_answer(&backend.translate(request).await?)
        }
        Route::Languages { build } => json_answer(&backend.languages(build).await?),
        Route::Replays(query) => json_answer(&backend.replays(query).await?),
        Route::Replay { arena_id } => json_answer(&backend.replay(arena_id).await?),
        Route::ReplayResults { arena_id } => json_answer(&backend.replay_results(arena_id).await?),
    }
}

/// Reads a `POST /api/v1/translate` body.
async fn read_batch(request: Request<Incoming>) -> Result<TranslateRequest, ApiError> {
    const BODY_LIMIT: usize = 256 * 1024;
    // A client that stops sending would hold a connection slot until the server stops.
    const BODY_TIMEOUT: Duration = Duration::from_secs(10);
    const MAX_KEYS: usize = 2000;

    let reading = Limited::new(request.into_body(), BODY_LIMIT).collect();
    let collected = tokio::time::timeout(BODY_TIMEOUT, reading)
        .await
        .map_err(|_| {
            ApiError::new(ErrorCode::RequestTimeout, format!("the body did not arrive within {BODY_TIMEOUT:?}"))
        })?
        .map_err(|error| {
            if error.downcast_ref::<LengthLimitError>().is_some() {
                ApiError::new(ErrorCode::PayloadTooLarge, format!("the body must be at most {BODY_LIMIT} bytes"))
            } else {
                ApiError::new(ErrorCode::BadRequest, format!("the body could not be read: {error}"))
            }
        })?;
    let batch: TranslateRequest = serde_json::from_slice(&collected.to_bytes())
        .map_err(|error| ApiError::new(ErrorCode::BadRequest, format!("invalid translate request: {error}")))?;
    if batch.keys.len() > MAX_KEYS {
        return Err(ApiError::new(ErrorCode::BadRequest, format!("at most {MAX_KEYS} keys may be asked at once")));
    }

    Ok(batch)
}

/// Refuses a `Host` naming anything but this machine. A request without one is from a client
/// that is not a browser, which DNS rebinding cannot direct.
fn check_host(headers: &HeaderMap, endpoint: Endpoint) -> Result<(), ApiError> {
    let Some(host) = headers.get(header::HOST) else {
        return Ok(());
    };
    if host.to_str().is_ok_and(|host| loopback::is_allowed_host(host, endpoint.address())) {
        return Ok(());
    }

    Err(ApiError::new(ErrorCode::ForbiddenHost, "the Host header does not name this machine"))
}

/// The `Origin` a response may be shared with. `None` for a request without one, which is not
/// from a web page. Pages served from this machine are allowed; any other page is refused, so a
/// web site cannot read the API through the reader's browser.
fn allowed_origin(headers: &HeaderMap) -> Result<Option<HeaderValue>, ApiError> {
    let Some(origin) = headers.get(header::ORIGIN) else {
        return Ok(None);
    };
    if origin.to_str().is_ok_and(loopback::is_allowed_origin) {
        return Ok(Some(origin.clone()));
    }

    Err(ApiError::new(ErrorCode::ForbiddenOrigin, "pages from this origin may not use this API"))
}

fn with_origin(mut answer: Answer, origin: Option<HeaderValue>) -> Answer {
    let Some(origin) = origin else {
        return answer;
    };

    let headers = answer.headers_mut();
    headers.insert(header::ACCESS_CONTROL_ALLOW_ORIGIN, origin);
    headers.insert(header::VARY, HeaderValue::from_static("Origin"));

    answer
}

fn preflight() -> Answer {
    let mut answer = Response::new(Full::default());
    *answer.status_mut() = StatusCode::NO_CONTENT;
    let headers = answer.headers_mut();
    headers.insert(header::ACCESS_CONTROL_ALLOW_METHODS, HeaderValue::from_static("GET, POST, OPTIONS"));
    headers.insert(header::ACCESS_CONTROL_ALLOW_HEADERS, HeaderValue::from_static("content-type"));
    headers.insert(header::ACCESS_CONTROL_MAX_AGE, HeaderValue::from_static("600"));

    answer
}

fn json_answer<T>(value: &T) -> Result<Answer, ApiError>
where
    T: Serialize,
{
    let body = serde_json::to_vec(value)
        .map_err(|error| ApiError::new(ErrorCode::Internal, format!("the answer could not be encoded: {error}")))?;

    Ok(answer(StatusCode::OK, "application/json", body))
}

fn png_answer(png: Png) -> Answer {
    let mut answer = answer(StatusCode::OK, "image/png", png.0);
    // A build's pictures do not change while it is loaded.
    answer.headers_mut().insert(header::CACHE_CONTROL, HeaderValue::from_static("max-age=3600"));

    answer
}

pub(crate) fn error_answer(error: &ApiError) -> Answer {
    let body = ErrorBody { error: error.clone() };
    let encoded = serde_json::to_vec(&body).expect("an error body always encodes");

    answer(error.code.status(), "application/json", encoded)
}

fn answer(status: StatusCode, content_type: &'static str, body: impl Into<Bytes>) -> Answer {
    let mut answer = Response::new(Full::new(body.into()));
    *answer.status_mut() = status;
    answer.headers_mut().insert(header::CONTENT_TYPE, HeaderValue::from_static(content_type));

    answer
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn url_reaches_unspecified_addresses_through_loopback() {
        assert_eq!(Endpoint::new("0.0.0.0:4000".parse().unwrap()).url(), "http://127.0.0.1:4000");
        assert_eq!(Endpoint::new("[::1]:4000".parse().unwrap()).url(), "http://[::1]:4000");
    }
}
