//! `GET /api/v1/ws`: the upgrade, and the feed of current match messages each socket is sent.

use std::sync::Arc;
use std::time::Duration;

use bytes::Bytes;
use futures_util::SinkExt;
use futures_util::StreamExt;
use http_body_util::Full;
use hyper::Request;
use hyper::Response;
use hyper::StatusCode;
use hyper::body::Incoming;
use hyper::header;
use hyper::header::HeaderValue;
use hyper_util::rt::TokioIo;
use tokio::io::AsyncRead;
use tokio::io::AsyncWrite;
use tokio::sync::Semaphore;
use tokio_tungstenite::WebSocketStream;
use tokio_tungstenite::tungstenite::Message;
use tokio_tungstenite::tungstenite::handshake::derive_accept_key;
use tokio_tungstenite::tungstenite::protocol::CloseFrame;
use tokio_tungstenite::tungstenite::protocol::Role;
use tokio_tungstenite::tungstenite::protocol::frame::coding::CloseCode;
use tokio_util::sync::CancellationToken;

use crate::error::ApiError;
use crate::error::ErrorCode;
use crate::feed::FeedMessage;
use crate::feed::transition;
use crate::server::MatchFeed;

/// The client can no longer be sent to.
struct ClientGone;

/// Accepts a WebSocket handshake and serves the socket on a task of its own once hyper hands the
/// connection over.
pub(crate) fn upgrade(
    mut request: Request<Incoming>,
    feed: MatchFeed,
    sockets: &Arc<Semaphore>,
    shutdown: &CancellationToken,
) -> Result<Response<Full<Bytes>>, ApiError> {
    let headers = request.headers();
    let has_token = |name: header::HeaderName, token: &str| {
        headers
            .get_all(name)
            .iter()
            .filter_map(|value| value.to_str().ok())
            .any(|value| value.split(',').any(|part| part.trim().eq_ignore_ascii_case(token)))
    };
    let not_upgrade = || ApiError::new(ErrorCode::BadRequest, "this endpoint takes a WebSocket handshake");
    if !has_token(header::CONNECTION, "upgrade") || !has_token(header::UPGRADE, "websocket") {
        return Err(not_upgrade());
    }
    if headers.get(header::SEC_WEBSOCKET_VERSION).is_none_or(|version| version != "13") {
        return Err(ApiError::new(ErrorCode::BadRequest, "only WebSocket version 13 is spoken"));
    }
    let key = headers.get(header::SEC_WEBSOCKET_KEY).ok_or_else(not_upgrade)?;
    let accept = derive_accept_key(key.as_bytes());

    let permit = Arc::clone(sockets)
        .try_acquire_owned()
        .map_err(|_| ApiError::new(ErrorCode::TooManyConnections, "every WebSocket slot is taken"))?;
    let upgrading = hyper::upgrade::on(&mut request);
    let shutdown = shutdown.clone();
    tokio::spawn(async move {
        let upgraded = match upgrading.await {
            Ok(upgraded) => upgraded,
            Err(error) => {
                tracing::debug!(%error, "a WebSocket upgrade did not complete");
                return;
            }
        };
        let socket = WebSocketStream::from_raw_socket(TokioIo::new(upgraded), Role::Server, None).await;
        serve(socket, feed, shutdown).await;
        drop(permit);
    });

    let mut answer = Response::new(Full::default());
    *answer.status_mut() = StatusCode::SWITCHING_PROTOCOLS;
    let headers = answer.headers_mut();
    headers.insert(header::CONNECTION, HeaderValue::from_static("Upgrade"));
    headers.insert(header::UPGRADE, HeaderValue::from_static("websocket"));
    headers.insert(
        header::SEC_WEBSOCKET_ACCEPT,
        HeaderValue::from_str(&accept).expect("an accept key is base64, which is a valid header value"),
    );

    Ok(answer)
}

/// Sends the snapshot, then every change, until the client leaves or the server stops. Messages
/// the client sends are read only so pings are answered and a close is noticed.
async fn serve<S>(mut socket: WebSocketStream<S>, mut feed: MatchFeed, shutdown: CancellationToken)
where
    S: AsyncRead + AsyncWrite + Unpin,
{
    let mut shown = feed.borrow_and_update().clone();
    if send(&mut socket, &FeedMessage::snapshot(shown.as_ref())).await.is_err() {
        return;
    }

    loop {
        tokio::select! {
            () = shutdown.cancelled() => {
                close(&mut socket, CloseCode::Away, "the server is stopping").await;
                return;
            }
            changed = feed.changed() => {
                if changed.is_err() {
                    close(&mut socket, CloseCode::Away, "the program is closing").await;
                    return;
                }
                let next = feed.borrow_and_update().clone();
                for message in transition(shown.as_ref(), next.as_ref()) {
                    if send(&mut socket, &message).await.is_err() {
                        return;
                    }
                }
                shown = next;
            }
            incoming = socket.next() => match incoming {
                Some(Ok(_)) => {}
                Some(Err(error)) => {
                    tracing::debug!(%error, "a WebSocket client failed");
                    return;
                }
                None => return,
            },
        }
    }
}

/// Sends one message. A client that does not take it within the bound is dropped rather than
/// holding the feed.
async fn send<S>(socket: &mut WebSocketStream<S>, message: &FeedMessage) -> Result<(), ClientGone>
where
    S: AsyncRead + AsyncWrite + Unpin,
{
    const SEND_TIMEOUT: Duration = Duration::from_secs(10);

    let text = serde_json::to_string(message).expect("a feed message always encodes");
    match tokio::time::timeout(SEND_TIMEOUT, socket.send(Message::text(text))).await {
        Ok(Ok(())) => Ok(()),
        Ok(Err(error)) => {
            tracing::debug!(%error, "a WebSocket client left");
            Err(ClientGone)
        }
        Err(_) => {
            tracing::debug!("a WebSocket client stopped reading");
            Err(ClientGone)
        }
    }
}

async fn close<S>(socket: &mut WebSocketStream<S>, code: CloseCode, reason: &'static str)
where
    S: AsyncRead + AsyncWrite + Unpin,
{
    const CLOSE_TIMEOUT: Duration = Duration::from_secs(2);

    let frame = CloseFrame { code, reason: reason.into() };
    // The client is going away either way; a close it does not take changes nothing.
    let _ = tokio::time::timeout(CLOSE_TIMEOUT, socket.close(Some(frame))).await;
}
