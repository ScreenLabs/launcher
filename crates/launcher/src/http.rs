//! HTTP client, verified downloads and cached JSON.

use std::{
    io,
    path::{Path, PathBuf},
};

use serde::de::DeserializeOwned;
use sha1::{Digest, Sha1};

#[derive(thiserror::Error, Debug)]
pub enum DownloadError {
    #[error("falha de rede em {url}: {source}")]
    Request { url: String, source: reqwest::Error },
    #[error("{url} respondeu {status}")]
    Status { url: String, status: reqwest::StatusCode },
    #[error("erro de disco em {path}: {source}")]
    Io { path: PathBuf, source: io::Error },
    #[error("arquivo baixado de {url} veio corrompido (sha1 {actual}, esperado {expected})")]
    HashMismatch { url: String, expected: String, actual: String },
    #[error("resposta de {url} não é o JSON esperado: {source}")]
    Json { url: String, source: serde_json::Error },
}

impl DownloadError {
    /// Whether asking again may work: the network or the server had a bad
    /// moment. A file that does not exist or a full disk stay as they are.
    pub(crate) fn may_pass(&self) -> bool {
        match self {
            Self::Request { .. } | Self::HashMismatch { .. } => true,
            Self::Status { status, .. } => status.is_server_error() || matches!(status.as_u16(), 408 | 429),
            Self::Io { .. } | Self::Json { .. } => false,
        }
    }
}

/// What [`client`] makes, for code outside this crate to name.
pub use reqwest::Client;

pub fn client() -> reqwest::Client {
    reqwest::Client::builder()
        .user_agent(schema::USER_AGENT.as_str())
        .connect_timeout(std::time::Duration::from_secs(15))
        .read_timeout(std::time::Duration::from_secs(30))
        .build()
        .expect("cliente HTTP")
}

pub use manifest::hash::{sha1_bytes, sha1_file, sha256_file};

/// Downloads `url` to `dest`. The bytes go to `<dest>.part` first and only
/// take the final name after the sha1 matches, so `dest` is either absent or
/// whole. A `dest` that already matches `sha1` is left alone.
pub async fn download(
    client: &reqwest::Client,
    url: &str,
    dest: &Path,
    sha1: Option<&str>,
) -> Result<(), DownloadError> {
    if let Some(expected) = sha1
        && dest.is_file()
        && sha1_file(dest).is_ok_and(|actual| actual.eq_ignore_ascii_case(expected))
    {
        return Ok(());
    }

    let io_error = |path: &Path| {
        let path = path.to_path_buf();
        move |source| DownloadError::Io { path, source }
    };

    if let Some(parent) = dest.parent() {
        tokio::fs::create_dir_all(parent).await.map_err(io_error(parent))?;
    }

    let part = part_path(dest);
    let fetched = fetch_to(client, url, &part, sha1).await;
    if fetched.is_err() {
        let _ = tokio::fs::remove_file(&part).await;
        return fetched;
    }
    tokio::fs::rename(&part, dest).await.map_err(io_error(dest))
}

async fn fetch_to(client: &reqwest::Client, url: &str, part: &Path, sha1: Option<&str>) -> Result<(), DownloadError> {
    use tokio::io::AsyncWriteExt;

    let request_error = |source| DownloadError::Request { url: url.to_string(), source };
    let io_error = |source| DownloadError::Io { path: part.to_path_buf(), source };

    let mut response = client.get(url).send().await.map_err(request_error)?;
    if !response.status().is_success() {
        return Err(DownloadError::Status { url: url.to_string(), status: response.status() });
    }

    let mut file = tokio::fs::File::create(part).await.map_err(io_error)?;
    let mut hasher = Sha1::new();
    while let Some(chunk) = response.chunk().await.map_err(request_error)? {
        hasher.update(&chunk);
        file.write_all(&chunk).await.map_err(io_error)?;
    }
    file.flush().await.map_err(io_error)?;
    drop(file);

    if let Some(expected) = sha1 {
        let actual = hex::encode(hasher.finalize());
        if !actual.eq_ignore_ascii_case(expected) {
            return Err(DownloadError::HashMismatch { url: url.to_string(), expected: expected.to_string(), actual });
        }
    }
    Ok(())
}

/// The body of `url`, whole in memory: for something of a few megabytes.
pub(crate) async fn get_bytes(client: &reqwest::Client, url: &str) -> Result<Vec<u8>, DownloadError> {
    let request_error = |source| DownloadError::Request { url: url.to_string(), source };
    let response = client.get(url).send().await.map_err(request_error)?;
    if !response.status().is_success() {
        return Err(DownloadError::Status { url: url.to_string(), status: response.status() });
    }
    Ok(response.bytes().await.map_err(request_error)?.to_vec())
}

/// Downloads a small text resource, such as a `.sha1` file next to a jar.
pub async fn get_text(client: &reqwest::Client, url: &str) -> Result<String, DownloadError> {
    let request_error = |source| DownloadError::Request { url: url.to_string(), source };
    let response = client.get(url).send().await.map_err(request_error)?;
    if !response.status().is_success() {
        return Err(DownloadError::Status { url: url.to_string(), status: response.status() });
    }
    response.text().await.map_err(request_error)
}

/// A GET for something small, kept in memory. "There is no such thing" (404,
/// 204) is an answer, not a failure, and so is a body bigger than
/// `max_bytes`: both give `None`. The body is counted as it arrives, so a
/// server cannot make this hold more than the cap.
pub(crate) async fn get_capped(client: &reqwest::Client, url: &str, max_bytes: usize) -> Result<Option<Vec<u8>>, DownloadError> {
    let request_error = |source| DownloadError::Request { url: url.to_string(), source };
    let mut response = client.get(url).send().await.map_err(request_error)?;
    let status = response.status();
    if status == reqwest::StatusCode::NOT_FOUND || status == reqwest::StatusCode::NO_CONTENT {
        return Ok(None);
    }
    if !status.is_success() {
        return Err(DownloadError::Status { url: url.to_string(), status });
    }
    let mut body = Vec::new();
    while let Some(chunk) = response.chunk().await.map_err(request_error)? {
        if body.len() + chunk.len() > max_bytes {
            return Ok(None);
        }
        body.extend_from_slice(&chunk);
    }
    Ok(Some(body))
}

/// Fetches JSON from the network and remembers the raw answer in `cache`.
/// Without network the remembered answer is used.
pub async fn get_json_cached<T: DeserializeOwned>(
    client: &reqwest::Client,
    url: &str,
    cache: &Path,
) -> Result<T, DownloadError> {
    let parse = |text: &str| serde_json::from_str::<T>(text).map_err(|source| DownloadError::Json { url: url.to_string(), source });

    let online = match get_text(client, url).await {
        Ok(text) => parse(&text).map(|value| (value, text)),
        Err(error) => Err(error),
    };

    match online {
        Ok((value, text)) => {
            if let Some(parent) = cache.parent() {
                let _ = std::fs::create_dir_all(parent);
            }
            let part = part_path(cache);
            if std::fs::write(&part, text).is_ok() {
                let _ = std::fs::rename(&part, cache);
            }
            Ok(value)
        },
        Err(error) => match std::fs::read_to_string(cache).ok().and_then(|text| parse(&text).ok()) {
            Some(value) => {
                log::warn!("usando a cópia guardada de {url}: {error}");
                Ok(value)
            },
            None => Err(error),
        },
    }
}

pub(crate) fn part_path(dest: &Path) -> PathBuf {
    let mut part = dest.as_os_str().to_owned();
    part.push(".part");
    PathBuf::from(part)
}

#[cfg(test)]
pub(crate) mod test_server {
    use std::sync::{
        Arc,
        atomic::{AtomicUsize, Ordering},
    };

    use tokio::io::{AsyncReadExt, AsyncWriteExt};

    /// Serves the same raw HTTP response to every connection and counts them.
    pub async fn serve(response: Vec<u8>) -> (String, Arc<AtomicUsize>) {
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let url = format!("http://{}/file", listener.local_addr().unwrap());
        let hits = Arc::new(AtomicUsize::new(0));
        let counter = Arc::clone(&hits);
        tokio::spawn(async move {
            loop {
                let Ok((mut stream, _)) = listener.accept().await else { return };
                counter.fetch_add(1, Ordering::SeqCst);
                let mut request = [0_u8; 2048];
                let _ = stream.read(&mut request).await;
                let _ = stream.write_all(&response).await;
                let _ = stream.shutdown().await;
            }
        });
        (url, hits)
    }

    /// Serves a different raw response per path and 404 for every other one.
    /// What comes after a `?` is not part of the path. Returns the base
    /// address, without a trailing slash.
    pub async fn serve_paths(routes: Vec<(&'static str, Vec<u8>)>) -> String {
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let base = format!("http://{}", listener.local_addr().unwrap());
        tokio::spawn(async move {
            loop {
                let Ok((mut stream, _)) = listener.accept().await else { return };
                let mut request = [0_u8; 2048];
                let read = stream.read(&mut request).await.unwrap_or(0);
                let head = String::from_utf8_lossy(&request[..read]);
                let asked = head.split_whitespace().nth(1).unwrap_or_default();
                let path = asked.split('?').next().unwrap_or_default();
                let response = match routes.iter().find(|(route, _)| *route == path) {
                    Some((_, response)) => response.clone(),
                    None => NOT_FOUND.to_vec(),
                };
                let _ = stream.write_all(&response).await;
                let _ = stream.shutdown().await;
            }
        });
        base
    }

    pub const NOT_FOUND: &[u8] = b"HTTP/1.1 404 Not Found\r\nContent-Length: 0\r\nConnection: close\r\n\r\n";

    pub fn ok(body: &[u8]) -> Vec<u8> {
        let mut response =
            format!("HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n", body.len()).into_bytes();
        response.extend_from_slice(body);
        response
    }
}

#[cfg(test)]
mod tests {
    use std::sync::atomic::Ordering;

    use super::{test_server::*, *};

    const HELLO_SHA1: &str = "aaf4c61ddcc5e8a2dabede0f3b482cd9aea9434d";

    #[tokio::test]
    async fn downloads_and_verifies() {
        let temp = tempfile::tempdir().unwrap();
        let dest = temp.path().join("deep/dir/hello.txt");
        let (url, _) = serve(ok(b"hello")).await;

        download(&client(), &url, &dest, Some(HELLO_SHA1)).await.unwrap();

        assert_eq!(std::fs::read(&dest).unwrap(), b"hello");
        assert!(!part_path(&dest).exists());
    }

    #[tokio::test]
    async fn failed_hash_leaves_no_final_file() {
        let temp = tempfile::tempdir().unwrap();
        let dest = temp.path().join("hello.txt");
        let (url, _) = serve(ok(b"tampered")).await;

        let result = download(&client(), &url, &dest, Some(HELLO_SHA1)).await;

        assert!(matches!(result, Err(DownloadError::HashMismatch { .. })), "{result:?}");
        assert!(!dest.exists());
        assert!(!part_path(&dest).exists());
    }

    #[tokio::test]
    async fn truncated_body_leaves_no_final_file() {
        let temp = tempfile::tempdir().unwrap();
        let dest = temp.path().join("hello.txt");
        let (url, _) = serve(b"HTTP/1.1 200 OK\r\nContent-Length: 5000\r\nConnection: close\r\n\r\nhel".to_vec()).await;

        let result = download(&client(), &url, &dest, None).await;

        assert!(matches!(result, Err(DownloadError::Request { .. })), "{result:?}");
        assert!(!dest.exists());
        assert!(!part_path(&dest).exists());
    }

    #[tokio::test]
    async fn existing_valid_file_is_not_redownloaded() {
        let temp = tempfile::tempdir().unwrap();
        let dest = temp.path().join("hello.txt");
        std::fs::write(&dest, b"hello").unwrap();
        let (url, hits) = serve(ok(b"hello")).await;

        download(&client(), &url, &dest, Some(HELLO_SHA1)).await.unwrap();

        assert_eq!(hits.load(Ordering::SeqCst), 0);
    }

    #[tokio::test]
    async fn existing_corrupt_file_is_replaced() {
        let temp = tempfile::tempdir().unwrap();
        let dest = temp.path().join("hello.txt");
        std::fs::write(&dest, b"hellx").unwrap();
        let (url, _) = serve(ok(b"hello")).await;

        download(&client(), &url, &dest, Some(HELLO_SHA1)).await.unwrap();

        assert_eq!(std::fs::read(&dest).unwrap(), b"hello");
    }

    #[tokio::test]
    async fn http_error_status_is_reported() {
        let temp = tempfile::tempdir().unwrap();
        let dest = temp.path().join("hello.txt");
        let (url, _) = serve(b"HTTP/1.1 404 Not Found\r\nContent-Length: 0\r\nConnection: close\r\n\r\n".to_vec()).await;

        let result = download(&client(), &url, &dest, None).await;

        assert!(matches!(result, Err(DownloadError::Status { status, .. }) if status == 404), "{result:?}");
        assert!(!dest.exists());
    }

    #[tokio::test]
    async fn a_capped_get_gives_the_body_or_nothing() {
        let (url, _) = serve(ok(b"hello")).await;
        assert_eq!(get_capped(&client(), &url, 5).await.unwrap(), Some(b"hello".to_vec()));
        assert_eq!(get_capped(&client(), &url, 4).await.unwrap(), None, "bigger than the cap");
        let (gone, _) = serve(NOT_FOUND.to_vec()).await;
        assert_eq!(get_capped(&client(), &gone, 5).await.unwrap(), None);
        assert!(matches!(get_capped(&client(), "http://127.0.0.1:9/file", 5).await, Err(DownloadError::Request { .. })));
    }

    #[tokio::test]
    async fn a_route_is_found_whatever_is_asked_after_the_question_mark() {
        let base = serve_paths(vec![("/projects", ok(b"found"))]).await;
        assert_eq!(get_text(&client(), &format!("{base}/projects?ids=%5B%22a%22%5D")).await.unwrap(), "found");
    }

    #[tokio::test]
    async fn json_falls_back_to_cache_without_network() {
        let temp = tempfile::tempdir().unwrap();
        let cache = temp.path().join("meta/thing.json");
        let (url, _) = serve(ok(br#"{"answer": 42}"#)).await;

        let online: serde_json::Value = get_json_cached(&client(), &url, &cache).await.unwrap();
        // Nothing listens on port 9: the second call has no network.
        let offline: serde_json::Value = get_json_cached(&client(), "http://127.0.0.1:9/file", &cache).await.unwrap();

        assert_eq!(online["answer"], 42);
        assert_eq!(offline, online);
    }

    #[tokio::test]
    async fn json_without_network_or_cache_is_an_error() {
        let temp = tempfile::tempdir().unwrap();
        let result: Result<serde_json::Value, _> =
            get_json_cached(&client(), "http://127.0.0.1:9/file", &temp.path().join("none.json")).await;
        assert!(matches!(result, Err(DownloadError::Request { .. })));
    }
}
