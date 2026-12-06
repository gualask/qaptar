//! Downloads from the Hugging Face Hub, by the public `resolve` address.
//! It never sends a token: the models are public, and a stale token saved
//! by another tool makes the Hub refuse them.

use std::fs::OpenOptions;
use std::io::{Read, Seek, SeekFrom, Write};
use std::path::Path;
use std::time::Duration;

use ureq::Agent;
use ureq::tls::{RootCerts, TlsConfig, TlsProvider};

const HUB: &str = "https://huggingface.co";

pub struct Hub {
    agent: Agent,
    /// For the `resolve` address itself, whose redirect carries the
    /// file's etag and size.
    no_redirect: Agent,
}

/// Why a download ended before the file was whole. What arrived stays in
/// the partial file, for the next attempt.
#[derive(Debug, PartialEq)]
pub enum Stop {
    Cancelled,
    Failed(String),
}

impl From<String> for Stop {
    fn from(message: String) -> Self {
        Self::Failed(message)
    }
}

/// A file of a revision, as the Hub describes it.
pub struct FileInfo {
    pub etag: String,
    pub size: u64,
    /// Where its bytes are served.
    pub url: String,
}

impl Hub {
    pub fn new() -> Self {
        Self {
            agent: agent(10),
            no_redirect: agent(0),
        }
    }

    pub fn info(&self, repo_id: &str, revision: &str, filename: &str) -> Result<FileInfo, String> {
        let url = format!("{HUB}/{repo_id}/resolve/{revision}/{filename}");
        let response = self
            .no_redirect
            .head(&url)
            .call()
            .map_err(|e| format!("HEAD {url}: {e}"))?;
        let status = response.status();
        if !status.is_success() && !status.is_redirection() {
            return Err(format!("HEAD {url}: HTTP {status}"));
        }
        let header = |name: &str| {
            response
                .headers()
                .get(name)
                .and_then(|value| value.to_str().ok())
                .map(|value| value.trim_matches('"').to_string())
        };
        let missing = |name: &str| format!("HEAD {url}: no {name} header");
        let size = header("x-linked-size")
            .or_else(|| header("content-length").filter(|_| status.is_success()))
            .ok_or_else(|| missing("size"))?;
        let url_of_bytes = match header("location").filter(|_| status.is_redirection()) {
            Some(location) if location.starts_with('/') => format!("{HUB}{location}"),
            Some(location) => location,
            None => url.clone(),
        };
        Ok(FileInfo {
            etag: header("x-linked-etag")
                .or_else(|| header("etag"))
                .ok_or_else(|| missing("etag"))?,
            size: size
                .parse()
                .map_err(|_| format!("HEAD {url}: invalid size {size}"))?,
            url: url_of_bytes,
        })
    }

    /// Fills `partial` with the file, going on from the bytes it already
    /// holds, and reports how many it holds as they arrive.
    pub fn download(
        &self,
        info: &FileInfo,
        partial: &Path,
        on_bytes: &mut dyn FnMut(u64),
        should_cancel: &dyn Fn() -> bool,
    ) -> Result<(), Stop> {
        let io = |e: std::io::Error| format!("{}: {e}", partial.display());
        let mut have = std::fs::metadata(partial).map_or(0, |meta| meta.len());
        if have > info.size {
            have = 0;
        }
        if have < info.size {
            let mut request = self.agent.get(&info.url);
            if have > 0 {
                request = request.header("Range", format!("bytes={have}-"));
            }
            let mut response = request
                .call()
                .map_err(|e| format!("GET {}: {e}", info.url))?;
            match response.status().as_u16() {
                206 if content_range_start(&response) == Some(have) => {}
                200 => have = 0,
                status => return Err(format!("GET {}: HTTP {status}", info.url).into()),
            }
            let mut file = OpenOptions::new()
                .create(true)
                .write(true)
                .truncate(false)
                .open(partial)
                .map_err(io)?;
            file.set_len(have).map_err(io)?;
            file.seek(SeekFrom::Start(have)).map_err(io)?;
            on_bytes(have);
            let mut body = response.body_mut().as_reader();
            let mut buf = vec![0u8; 1 << 16];
            loop {
                if should_cancel() {
                    file.sync_all().map_err(io)?;
                    return Err(Stop::Cancelled);
                }
                let read = body
                    .read(&mut buf)
                    .map_err(|e| format!("GET {}: {e}", info.url))?;
                if read == 0 {
                    break;
                }
                file.write_all(&buf[..read]).map_err(io)?;
                have += read as u64;
                on_bytes(have);
            }
            file.sync_all().map_err(io)?;
        }
        if have != info.size {
            return Err(format!("GET {}: {have} of {} bytes received", info.url, info.size).into());
        }
        Ok(())
    }
}

fn agent(max_redirects: u32) -> Agent {
    Agent::config_builder()
        .tls_config(
            TlsConfig::builder()
                .provider(TlsProvider::NativeTls)
                .root_certs(RootCerts::PlatformVerifier)
                .build(),
        )
        .http_status_as_error(false)
        .max_redirects(max_redirects)
        .timeout_connect(Some(Duration::from_secs(30)))
        // A connection that stops sending is dropped; the next attempt
        // resumes from what arrived.
        .timeout_per_read(Some(Duration::from_secs(60)))
        .build()
        .into()
}

/// The first byte a `206` answer carries: `bytes {start}-{end}/{size}`.
fn content_range_start(response: &ureq::http::Response<ureq::Body>) -> Option<u64> {
    let range = response.headers().get("content-range")?.to_str().ok()?;
    range
        .strip_prefix("bytes ")?
        .split('-')
        .next()?
        .parse()
        .ok()
}

#[cfg(test)]
mod tests {
    use std::io::{BufRead, BufReader};
    use std::net::TcpListener;
    use std::path::PathBuf;
    use std::sync::{Arc, Mutex};

    use super::*;

    /// How the test server answers.
    #[derive(Clone, Copy)]
    struct Server {
        honours_range: bool,
        /// Closes the connection after sending this many body bytes.
        cut_after: Option<usize>,
    }

    const GOOD: Server = Server {
        honours_range: true,
        cut_after: None,
    };

    fn file_bytes() -> Vec<u8> {
        (0..200_000u32).map(|i| (i % 251) as u8).collect()
    }

    /// Serves `file_bytes` once per given behaviour, and records the
    /// `Range` header of each request.
    fn serve(behaviours: Vec<Server>) -> (String, Arc<Mutex<Vec<Option<String>>>>) {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!("http://{}/file", listener.local_addr().unwrap());
        let ranges = Arc::new(Mutex::new(Vec::new()));
        let seen = Arc::clone(&ranges);
        std::thread::spawn(move || {
            let bytes = file_bytes();
            for behaviour in behaviours {
                let (mut stream, _) = listener.accept().unwrap();
                let mut reader = BufReader::new(stream.try_clone().unwrap());
                let mut range = None;
                loop {
                    let mut line = String::new();
                    reader.read_line(&mut line).unwrap();
                    if line == "\r\n" || line.is_empty() {
                        break;
                    }
                    if let Some(value) = line.to_ascii_lowercase().strip_prefix("range: ") {
                        range = Some(value.trim().to_string());
                    }
                }
                seen.lock().unwrap().push(range.clone());
                let start = range
                    .filter(|_| behaviour.honours_range)
                    .and_then(|r| r.strip_prefix("bytes=")?.strip_suffix('-')?.parse().ok());
                let head = match start {
                    Some(start) => format!(
                        "HTTP/1.1 206 Partial Content\r\nContent-Length: {}\r\n\
                         Content-Range: bytes {start}-{}/{}\r\n\r\n",
                        bytes.len() - start,
                        bytes.len() - 1,
                        bytes.len()
                    ),
                    None => format!("HTTP/1.1 200 OK\r\nContent-Length: {}\r\n\r\n", bytes.len()),
                };
                let body = &bytes[start.unwrap_or(0)..];
                let body = &body[..behaviour.cut_after.unwrap_or(body.len()).min(body.len())];
                stream.write_all(head.as_bytes()).unwrap();
                let _ = stream.write_all(body);
            }
        });
        (url, ranges)
    }

    fn info(url: String) -> FileInfo {
        FileInfo {
            etag: String::new(),
            size: file_bytes().len() as u64,
            url,
        }
    }

    fn partial(name: &str, content: &[u8]) -> PathBuf {
        let path = std::env::temp_dir().join(format!(
            "qaptar-hub-{name}-{}-{}.incomplete",
            std::process::id(),
            crate::shared::kernel::logging::now_ms()
        ));
        std::fs::write(&path, content).unwrap();
        path
    }

    fn download(info: &FileInfo, path: &Path) -> Result<Vec<u64>, Stop> {
        let mut reports = Vec::new();
        Hub::new().download(info, path, &mut |bytes| reports.push(bytes), &|| false)?;
        Ok(reports)
    }

    #[test]
    fn a_download_fills_the_file() {
        let (url, ranges) = serve(vec![GOOD]);
        let path = partial("fresh", &[]);

        let reports = download(&info(url), &path).unwrap();

        assert_eq!(std::fs::read(&path).unwrap(), file_bytes());
        assert_eq!(*ranges.lock().unwrap(), vec![None]);
        assert_eq!(reports.last(), Some(&(file_bytes().len() as u64)));
        std::fs::remove_file(path).unwrap();
    }

    #[test]
    fn a_download_resumes_from_the_bytes_it_has() {
        let (url, ranges) = serve(vec![GOOD]);
        let path = partial("resume", &file_bytes()[..70_000]);

        let reports = download(&info(url), &path).unwrap();

        assert_eq!(std::fs::read(&path).unwrap(), file_bytes());
        assert_eq!(
            *ranges.lock().unwrap(),
            vec![Some("bytes=70000-".to_string())]
        );
        assert_eq!(reports.first(), Some(&70_000));
        std::fs::remove_file(path).unwrap();
    }

    #[test]
    fn a_server_that_ignores_the_range_restarts_the_file() {
        let server = Server {
            honours_range: false,
            cut_after: None,
        };
        let (url, _) = serve(vec![server]);
        let path = partial("no-range", &[9; 70_000]);

        download(&info(url), &path).unwrap();

        assert_eq!(std::fs::read(&path).unwrap(), file_bytes());
        std::fs::remove_file(path).unwrap();
    }

    #[test]
    fn a_dropped_connection_keeps_what_arrived_for_the_next_attempt() {
        let cut = Server {
            honours_range: true,
            cut_after: Some(50_000),
        };
        let (url, ranges) = serve(vec![cut, GOOD]);
        let path = partial("dropped", &[]);
        let info = info(url);

        assert!(download(&info, &path).is_err());
        assert_eq!(std::fs::read(&path).unwrap(), file_bytes()[..50_000]);

        download(&info, &path).unwrap();

        assert_eq!(std::fs::read(&path).unwrap(), file_bytes());
        assert_eq!(
            *ranges.lock().unwrap(),
            vec![None, Some("bytes=50000-".to_string())]
        );
        std::fs::remove_file(path).unwrap();
    }

    #[test]
    fn a_partial_file_longer_than_the_file_starts_over() {
        let (url, ranges) = serve(vec![GOOD]);
        let path = partial("too-long", &vec![1; file_bytes().len() + 10]);

        download(&info(url), &path).unwrap();

        assert_eq!(std::fs::read(&path).unwrap(), file_bytes());
        assert_eq!(*ranges.lock().unwrap(), vec![None]);
        std::fs::remove_file(path).unwrap();
    }

    #[test]
    fn a_cancelled_download_keeps_what_arrived() {
        let (url, _) = serve(vec![GOOD]);
        let path = partial("cancelled", &[]);
        let reports = std::cell::Cell::new(0);

        let stop = Hub::new().download(
            &info(url),
            &path,
            &mut |_| reports.set(reports.get() + 1),
            &|| reports.get() > 1,
        );

        assert_eq!(stop, Err(Stop::Cancelled));
        let kept = std::fs::read(&path).unwrap();
        assert!(!kept.is_empty() && kept.len() < file_bytes().len());
        assert_eq!(kept, file_bytes()[..kept.len()]);
        std::fs::remove_file(path).unwrap();
    }

    #[test]
    fn a_complete_partial_file_needs_no_request() {
        let path = partial("complete", &file_bytes());
        let info = info("http://127.0.0.1:9/never-called".to_string());

        download(&info, &path).unwrap();

        assert_eq!(std::fs::read(&path).unwrap(), file_bytes());
        std::fs::remove_file(path).unwrap();
    }
}
