//! Sharing one replay as an interactive render on ShipBuilds. The protocol is
//! `wows_toolkit_viewmodel::upload::share`; what is here is the request, a
//! future for the tokio runtime.

use std::path::Path;
use std::time::Duration;

use wows_toolkit_viewmodel::upload::RAW_REPLAYS_URL;
use wows_toolkit_viewmodel::upload::share::MAX_REPLAY_BYTES;
use wows_toolkit_viewmodel::upload::share::NAMES_HEADER;
use wows_toolkit_viewmodel::upload::share::RENDER_HEADER;
use wows_toolkit_viewmodel::upload::share::RENDER_HEADER_VALUE;
use wows_toolkit_viewmodel::upload::share::ShareNames;
use wows_toolkit_viewmodel::upload::share::ShareRefusal;
use wows_toolkit_viewmodel::upload::share::ShareResponse;

use crate::http::UserAgent;

#[derive(Debug, thiserror::Error)]
pub enum ShareError {
    #[error("the replay could not be read")]
    Read(#[source] std::io::Error),
    #[error(transparent)]
    Refused(#[from] ShareRefusal),
    #[error(transparent)]
    Client(#[from] crate::http::HttpError),
    #[error("could not reach ShipBuilds")]
    Transport(#[source] reqwest::Error),
    #[error("ShipBuilds answered with a body that could not be read")]
    Decode(#[source] serde_json::Error),
}

/// Uploads the replay at `path` for a shared render named as `names` asks.
pub async fn share(
    agent: UserAgent,
    proxy_url: &str,
    path: &Path,
    names: ShareNames,
) -> Result<ShareResponse, ShareError> {
    share_to(agent, proxy_url, path, names, RAW_REPLAYS_URL).await
}

async fn share_to(
    agent: UserAgent,
    proxy_url: &str,
    path: &Path,
    names: ShareNames,
    endpoint: &str,
) -> Result<ShareResponse, ShareError> {
    let bytes = tokio::fs::read(path).await.map_err(ShareError::Read)?;
    if bytes.len() as u64 > MAX_REPLAY_BYTES {
        return Err(ShareRefusal::TooLarge.into());
    }

    let client = crate::http::client(agent, proxy_url, reqwest::redirect::Policy::none())?;
    let response = client
        .post(endpoint)
        .header(reqwest::header::CONTENT_TYPE, "application/octet-stream")
        .header(RENDER_HEADER, RENDER_HEADER_VALUE)
        .header(NAMES_HEADER, names.header_value())
        .body(bytes)
        .send()
        .await
        .map_err(ShareError::Transport)?;

    let refusal = match response.status().as_u16() {
        200..=299 => {
            let body = response.bytes().await.map_err(ShareError::Transport)?;
            return serde_json::from_slice(&body).map_err(ShareError::Decode);
        }
        400 => {
            let reason = response.text().await.map_err(ShareError::Transport)?;
            ShareRefusal::Unreadable { reason: reason.trim().to_owned() }
        }
        413 => ShareRefusal::TooLarge,
        429 => ShareRefusal::RateLimited,
        503 => ShareRefusal::QueueFull { retry_after: retry_after(&response) },
        status => ShareRefusal::Http { status },
    };
    Err(refusal.into())
}

fn retry_after(response: &reqwest::Response) -> Option<Duration> {
    let value = response.headers().get(reqwest::header::RETRY_AFTER)?;
    value.to_str().ok()?.parse().ok().map(Duration::from_secs)
}

#[cfg(test)]
mod tests {
    use std::io::BufRead;
    use std::io::BufReader;
    use std::io::Read;
    use std::io::Write;
    use std::net::TcpListener;

    use wows_toolkit_viewmodel::upload::share::ShareStatus;

    use super::*;

    const AGENT: UserAgent = UserAgent::new("wows-toolkit-services-test");

    /// A server that reads one request, answers it with `response`, and hands
    /// back the request's header lines, lowercased.
    fn one_answer_server(response: String) -> (String, std::thread::JoinHandle<Vec<String>>) {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let address = listener.local_addr().unwrap();
        let handle = std::thread::spawn(move || {
            let (stream, _) = listener.accept().unwrap();
            let mut reader = BufReader::new(stream);
            let mut headers = Vec::new();
            loop {
                let mut line = String::new();
                reader.read_line(&mut line).unwrap();
                let line = line.trim_end().to_ascii_lowercase();
                if line.is_empty() {
                    break;
                }
                headers.push(line);
            }
            let length: usize = headers
                .iter()
                .find_map(|line| line.strip_prefix("content-length: "))
                .map_or(0, |length| length.parse().unwrap());
            let mut body = vec![0; length];
            reader.read_exact(&mut body).unwrap();
            reader.get_mut().write_all(response.as_bytes()).unwrap();
            headers
        });

        (format!("http://{address}"), handle)
    }

    async fn share_against(response: String, names: ShareNames) -> (Result<ShareResponse, ShareError>, Vec<String>) {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("20261116_120000_PASB110-Yamato_19_OC_prey.wowsreplay");
        std::fs::write(&path, b"replay").unwrap();
        let (url, server) = one_answer_server(response);

        let result = share_to(AGENT, "", &path, names, &url).await;

        (result, server.join().unwrap())
    }

    #[tokio::test]
    async fn a_pseudonymous_share_asks_for_a_render_without_analysis_consent() {
        let body = r#"{"share_id":"GKhVlf_2jiuTeTwJ","share_url":"https://shipbuilds.com/replay/GKhVlf_2jiuTeTwJ","share_status":"pending"}"#;
        let response = format!(
            "HTTP/1.1 202 Accepted\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
            body.len()
        );

        let (result, headers) = share_against(response, ShareNames::Pseudonym).await;

        let shared = result.unwrap();
        assert_eq!(shared.share_url.as_str(), "https://shipbuilds.com/replay/GKhVlf_2jiuTeTwJ");
        assert_eq!(shared.share_status, ShareStatus::Pending);
        assert!(headers.contains(&"x-replay-render: 1".to_owned()), "{headers:?}");
        assert!(headers.contains(&"x-replay-render-names: pseudonym".to_owned()), "{headers:?}");
        assert!(!headers.iter().any(|line| line.contains("consent")), "{headers:?}");
    }

    #[tokio::test]
    async fn a_full_queue_says_when_to_try_again() {
        let response = "HTTP/1.1 503 Service Unavailable\r\nRetry-After: 60\r\nContent-Length: 10\r\nConnection: close\r\n\r\nqueue full";

        let (result, _) = share_against(response.to_owned(), ShareNames::Real).await;

        assert!(
            matches!(
                &result,
                Err(ShareError::Refused(ShareRefusal::QueueFull { retry_after: Some(wait) })) if *wait == Duration::from_secs(60)
            ),
            "{result:?}"
        );
    }

    #[tokio::test]
    async fn an_unreadable_replay_carries_the_service_explanation() {
        let response =
            "HTTP/1.1 400 Bad Request\r\nContent-Length: 25\r\nConnection: close\r\n\r\nunreadable replay header\n";

        let (result, _) = share_against(response.to_owned(), ShareNames::Real).await;

        assert!(
            matches!(
                &result,
                Err(ShareError::Refused(ShareRefusal::Unreadable { reason })) if reason == "unreadable replay header"
            ),
            "{result:?}"
        );
    }
}
