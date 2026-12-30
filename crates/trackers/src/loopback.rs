// SPDX-License-Identifier: GPL-3.0-or-later

//! Takes the answer of a sign-in from the browser at an address of this computer
//! (docs/08-metadata-and-trackers.md, Signing in). It listens only while a sign-in waits, and
//! no other computer can reach it.

use std::collections::HashMap;
use std::io;
use std::net::Ipv4Addr;
use std::time::Duration;

use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream};
use tokio::task::JoinSet;
use url::Url;

use crate::sign_in::same;

/// Always the same: MyAnimeList takes only an address that was registered letter for letter.
/// It is below the ports that Linux gives to outgoing connections.
pub const PORT: u16 = 24873;
const PATH: &str = "/callback";
/// Browsers open connections that they then do not use.
const REQUEST_WITHIN: Duration = Duration::from_secs(10);
const LONGEST_REQUEST: usize = 16 * 1024;

/// The address to register at the service.
pub fn address() -> String {
    address_at(PORT)
}

fn address_at(port: u16) -> String {
    format!("http://{}:{port}{PATH}", Ipv4Addr::LOCALHOST)
}

/// The words of the page that the browser ends at.
#[derive(Debug, Clone, Default)]
pub struct Words {
    pub title: String,
    pub body: String,
}

pub struct Loopback {
    listener: TcpListener,
    address: String,
}

impl Loopback {
    /// Fails while another program has the port.
    pub async fn open(port: u16) -> io::Result<Self> {
        let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, port)).await?;
        let address = address_at(listener.local_addr()?.port());
        Ok(Self { listener, address })
    }

    pub fn address(&self) -> &str {
        &self.address
    }

    /// Waits for the request that names `state`, answers it with a small page, and gives the
    /// address that was asked for. Every other request is turned away.
    pub async fn answer(self, state: &str, words: &Words) -> io::Result<String> {
        let page = page(words);
        let mut asking = JoinSet::new();
        loop {
            tokio::select! {
                accepted = self.listener.accept() => {
                    let (stream, _) = accepted?;
                    let serve = serve(stream, self.address.clone(), state.to_owned(), page.clone());
                    asking.spawn(tokio::time::timeout(REQUEST_WITHIN, serve));
                }
                Some(asked) = asking.join_next() => {
                    if let Ok(Ok(Ok(Some(answer)))) = asked {
                        return Ok(answer);
                    }
                }
            }
        }
    }
}

/// The address, when it is the answer that is waited for.
async fn serve(
    mut stream: TcpStream,
    address: String,
    state: String,
    page: String,
) -> io::Result<Option<String>> {
    let head = read_head(&mut stream).await?;
    let answer = asked_for(&head)
        .and_then(|target| target.strip_prefix(PATH))
        .map(|rest| format!("{address}{rest}"))
        .filter(|answer| names(answer, &state));
    let (status, page) = match answer {
        Some(_) => ("200 OK", page.as_str()),
        None => ("404 Not Found", ""),
    };
    let response = format!(
        "HTTP/1.1 {status}\r\n\
         Content-Type: text/html; charset=utf-8\r\n\
         Content-Length: {}\r\n\
         Content-Security-Policy: default-src 'none'; style-src 'unsafe-inline'\r\n\
         Cache-Control: no-store\r\n\
         Referrer-Policy: no-referrer\r\n\
         Connection: close\r\n\r\n{page}",
        page.len()
    );
    // The answer counts also when the browser is gone already.
    let _ = stream.write_all(response.as_bytes()).await;
    let _ = stream.shutdown().await;
    Ok(answer)
}

async fn read_head(stream: &mut TcpStream) -> io::Result<String> {
    let mut head = Vec::new();
    let mut part = [0; 1024];
    while !head.windows(4).any(|four| four == b"\r\n\r\n") {
        let read = stream.read(&mut part).await?;
        if read == 0 || head.len() > LONGEST_REQUEST {
            return Err(io::ErrorKind::InvalidData.into());
        }
        head.extend_from_slice(&part[..read]);
    }
    Ok(String::from_utf8_lossy(&head).into_owned())
}

fn asked_for(head: &str) -> Option<&str> {
    let mut line = head.lines().next()?.split(' ');
    (line.next() == Some("GET")).then_some(())?;
    line.next()
}

fn names(answer: &str, state: &str) -> bool {
    let Ok(url) = Url::parse(answer) else {
        return false;
    };
    let named: HashMap<_, _> = url.query_pairs().collect();
    url.path() == PATH && named.get("state").is_some_and(|named| same(named, state))
}

fn page(words: &Words) -> String {
    let title = escape(&words.title);
    let body = escape(&words.body);
    format!(
        "<!doctype html><meta charset=\"utf-8\"><title>{title}</title>\
         <style>html{{color-scheme:light dark}}body{{font:1rem/1.5 system-ui,sans-serif;\
         max-width:32rem;margin:20vh auto;padding:0 1.5rem}}</style>\
         <h1>{title}</h1><p>{body}</p>"
    )
}

fn escape(text: &str) -> String {
    text.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
}
