// SPDX-License-Identifier: GPL-3.0-or-later
#![allow(clippy::unwrap_used)]

use std::io::Read;
use std::sync::Mutex;
use std::time::Duration;

use moonreel_common::http::HttpClient;
use moonreel_updates::download::{DownloadError, Progress, Verified, Wanted, download};
use moonreel_updates::fetch::{FetchError, fetch_bounded};
use sha2::{Digest, Sha256};
use tempfile::TempDir;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpListener;
use tokio_util::sync::CancellationToken;

const BODY: &[u8] = b"0123456789";

/// A server that also gives answers no honest one gives.
struct Server {
    address: String,
    client: HttpClient,
    folder: TempDir,
}

impl Server {
    async fn start() -> Self {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let address = listener.local_addr().unwrap().to_string();
        tokio::spawn(async move {
            while let Ok((mut stream, _)) = listener.accept().await {
                tokio::spawn(async move {
                    let mut request = vec![0; 4096];
                    let read = stream.read(&mut request).await.unwrap_or(0);
                    let request = String::from_utf8_lossy(&request[..read]).into_owned();
                    let path = request.split(' ').nth(1).unwrap_or_default();
                    // The other side hangs up on some of these.
                    let _ = answer(&mut stream, path).await;
                });
            }
        });
        Self {
            client: HttpClient::for_tests(&address).unwrap(),
            address,
            folder: TempDir::new().unwrap(),
        }
    }

    fn url(&self, path: &str) -> String {
        format!("http://{}/{path}", self.address)
    }

    fn wanted(&self, paths: &[&str]) -> Wanted {
        Wanted {
            urls: paths
                .iter()
                .map(|path| self.url(path).parse().unwrap())
                .collect(),
            sha256: hex::encode(Sha256::digest(BODY)),
            size: BODY.len() as u64,
        }
    }

    async fn download(&self, paths: &[&str]) -> Result<Verified, DownloadError> {
        let (wanted, cancel) = (self.wanted(paths), CancellationToken::new());
        let folder = self.folder.path();
        download(&self.client, &wanted, folder, None, |_| {}, &cancel).await
    }

    fn files(&self) -> usize {
        std::fs::read_dir(self.folder.path()).unwrap().count()
    }
}

async fn answer(stream: &mut tokio::net::TcpStream, path: &str) -> std::io::Result<()> {
    let head = |status: &str, headers: &str| {
        format!("HTTP/1.1 {status}\r\n{headers}connection: close\r\n\r\n").into_bytes()
    };
    let full = "content-length: 10\r\n";
    match path {
        "/good" => {
            stream
                .write_all(&[&head("200 OK", full), BODY].concat())
                .await?
        }
        "/other" => {
            stream
                .write_all(&[&head("200 OK", full), &b"0123456780"[..]].concat())
                .await?;
        }
        "/missing" => {
            stream
                .write_all(&head("404 Not Found", "content-length: 0\r\n"))
                .await?
        }
        "/short" => {
            stream
                .write_all(&[&head("200 OK", ""), &BODY[..5]].concat())
                .await?
        }
        "/cut" => {
            stream
                .write_all(&[&head("200 OK", full), &BODY[..5]].concat())
                .await?
        }
        "/announced" => {
            stream
                .write_all(&head("200 OK", "content-length: 9999999999\r\n"))
                .await?;
            std::future::pending::<()>().await;
        }
        "/endless" => {
            stream.write_all(&head("200 OK", "")).await?;
            loop {
                stream.write_all(&[b'x'; 4096]).await?;
            }
        }
        "/silent" => {
            stream
                .write_all(&[&head("200 OK", full), &BODY[..5]].concat())
                .await?;
            std::future::pending::<()>().await;
        }
        "/away" => {
            let header = "location: https://other.example.com/file\r\ncontent-length: 0\r\n";
            stream.write_all(&head("302 Found", header)).await?;
        }
        _ => {}
    }
    stream.shutdown().await
}

#[tokio::test]
async fn a_file_is_checked_and_kept() {
    let server = Server::start().await;
    let seen = Mutex::new(Vec::new());
    let progress = |progress: Progress| seen.lock().unwrap().push(progress.received);
    let (wanted, cancel) = (server.wanted(&["good"]), CancellationToken::new());

    let folder = server.folder.path();
    let mut verified = download(&server.client, &wanted, folder, None, progress, &cancel)
        .await
        .unwrap();
    let mut text = Vec::new();
    verified.file.read_to_end(&mut text).unwrap();
    assert_eq!(text, BODY);
    let seen = seen.into_inner().unwrap();
    assert_eq!((seen.first(), seen.last()), (Some(&0), Some(&10)));

    let place = folder.join("kept");
    verified.keep_as(&place).unwrap();
    assert_eq!(std::fs::read(place).unwrap(), BODY);
    assert_eq!(server.files(), 1);
}

#[tokio::test]
async fn a_file_that_is_not_kept_is_deleted() {
    let server = Server::start().await;
    let verified = server.download(&["good"]).await.unwrap();
    assert_eq!(server.files(), 1);
    drop(verified);
    assert_eq!(server.files(), 0);
}

#[tokio::test]
async fn the_next_address_is_tried_whatever_the_one_before_gave() {
    let server = Server::start().await;
    for bad in [
        "other",
        "missing",
        "short",
        "cut",
        "announced",
        "endless",
        "away",
    ] {
        let found = server.download(&[bad, "good"]).await;
        assert!(found.is_ok(), "{bad}: {found:?}");
    }
    assert_eq!(server.files(), 0);
}

#[tokio::test]
async fn a_wrong_file_is_told_from_none() {
    let server = Server::start().await;
    for wrong in ["other", "short", "announced", "endless"] {
        let found = server.download(&["missing", wrong, "missing"]).await;
        assert!(
            matches!(found, Err(DownloadError::WrongFile(_))),
            "{wrong}: {found:?}"
        );
    }
    for unreachable in ["missing", "cut", "away"] {
        let found = server.download(&[unreachable]).await;
        assert!(
            matches!(found, Err(DownloadError::Unreachable(_))),
            "{unreachable}: {found:?}"
        );
    }
    assert_eq!(server.files(), 0);
}

#[tokio::test]
async fn it_can_be_cancelled_while_it_runs() {
    let server = Server::start().await;
    let (wanted, cancel) = (server.wanted(&["silent", "good"]), CancellationToken::new());
    let progress = |progress: Progress| {
        if progress.received > 0 {
            cancel.cancel();
        }
    };
    let folder = server.folder.path();
    let found = download(&server.client, &wanted, folder, None, progress, &cancel).await;
    assert!(matches!(found, Err(DownloadError::Cancelled)), "{found:?}");
    assert_eq!(server.files(), 0);
}

#[tokio::test(start_paused = true)]
async fn a_server_that_stops_sending_is_given_up() {
    let server = Server::start().await;
    let (wanted, cancel) = (server.wanted(&["silent"]), CancellationToken::new());
    let (folder, longest) = (server.folder.path(), Some(Duration::from_secs(60)));
    let found = download(&server.client, &wanted, folder, longest, |_| {}, &cancel).await;
    assert!(
        matches!(found, Err(DownloadError::Unreachable(_))),
        "{found:?}"
    );
}

#[tokio::test]
async fn a_folder_that_cannot_be_written_to_ends_it() {
    let server = Server::start().await;
    let (wanted, cancel) = (server.wanted(&["good"]), CancellationToken::new());
    let nowhere = server.folder.path().join("nowhere");
    let found = download(&server.client, &wanted, &nowhere, None, |_| {}, &cancel).await;
    assert!(matches!(found, Err(DownloadError::Disk(_))), "{found:?}");
}

#[tokio::test]
async fn a_small_file_is_fetched_within_its_limits() {
    let server = Server::start().await;
    let cancel = CancellationToken::new();
    let fetch = async |path: &str, largest| {
        let url = server.url(path);
        let longest = Duration::from_secs(60);
        fetch_bounded(&server.client, &url, largest, longest, &cancel).await
    };
    let found = fetch("good", 10).await.unwrap();
    assert_eq!(
        (&found.bytes[..], found.final_url),
        (BODY, server.url("good"))
    );
    for (path, largest) in [("good", 9), ("announced", 10), ("endless", 10)] {
        let found = fetch(path, largest).await;
        assert!(
            matches!(found, Err(FetchError::TooLarge(_))),
            "{path}: {found:?}"
        );
    }
    let found = fetch("missing", 10).await;
    assert!(matches!(found, Err(FetchError::NotFound)), "{found:?}");
    for path in ["cut", "away"] {
        let found = fetch(path, 10).await;
        assert!(
            matches!(found, Err(FetchError::Unreachable(_))),
            "{path}: {found:?}"
        );
    }
    cancel.cancel();
    assert!(matches!(
        fetch("good", 10).await,
        Err(FetchError::Cancelled)
    ));
}
