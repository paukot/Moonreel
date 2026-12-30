// SPDX-License-Identifier: GPL-3.0-or-later

#![allow(clippy::unwrap_used, clippy::expect_used)]

//! The address of this computer that a sign-in comes back to.

use std::io;

use moonreel_trackers::loopback::{Loopback, Words, address};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpStream;
use tokio::task::JoinHandle;

/// On a port that is free. The app has one of its own.
async fn listening() -> (String, JoinHandle<io::Result<String>>) {
    let loopback = Loopback::open(0).await.unwrap();
    let at = loopback.address().to_owned();
    let words = Words {
        title: "Signed <in>".into(),
        body: "Go back".into(),
    };
    let answer = tokio::spawn(async move { loopback.answer("s-1", &words).await });
    (at, answer)
}

async fn ask(at: &str, request: &str) -> String {
    let host = at.trim_start_matches("http://").split('/').next().unwrap();
    let mut stream = TcpStream::connect(host).await.unwrap();
    stream.write_all(request.as_bytes()).await.unwrap();
    let mut response = String::new();
    stream.read_to_string(&mut response).await.unwrap();
    response
}

fn get(target: &str) -> String {
    format!("GET {target} HTTP/1.1\r\nHost: 127.0.0.1\r\n\r\n")
}

#[tokio::test]
async fn it_takes_the_one_answer_and_stops() {
    let (at, answer) = listening().await;
    // A connection that a browser opened ahead and does not use holds nothing up.
    let host = at.trim_start_matches("http://").split('/').next().unwrap();
    let _unused = TcpStream::connect(host).await.unwrap();

    let response = ask(&at, &get("/callback?code=c%2F1&state=s-1")).await;

    assert!(response.starts_with("HTTP/1.1 200 OK\r\n"));
    assert!(response.contains("<h1>Signed &lt;in&gt;</h1><p>Go back</p>"));
    // Nothing of the answer is on the page, and it loads nothing.
    assert!(!response.contains("s-1"));
    assert!(response.contains("default-src 'none'"));
    let taken = answer.await.unwrap().unwrap();
    assert_eq!(taken, format!("{at}?code=c%2F1&state=s-1"));
    assert!(TcpStream::connect(host).await.is_err());
}

#[tokio::test]
async fn everything_else_is_turned_away_and_it_waits_on() {
    let (at, answer) = listening().await;

    for request in [
        get("/"),
        get("/favicon.ico"),
        get("/callback"),
        get("/callback?code=theirs"),
        get("/callback?code=theirs&state=s-2"),
        get("/callback/more?code=theirs&state=s-1"),
        get("/callbacks?code=theirs&state=s-1"),
        "POST /callback?code=theirs&state=s-1 HTTP/1.1\r\n\r\n".into(),
    ] {
        let response = ask(&at, &request).await;
        assert!(response.starts_with("HTTP/1.1 404"), "{request}");
    }
    assert!(!answer.is_finished());

    ask(&at, &get("/callback?error=access_denied&state=s-1")).await;
    assert!(answer.await.unwrap().unwrap().contains("access_denied"));
}

#[test]
fn the_address_to_register_never_changes() {
    assert_eq!(address(), "http://127.0.0.1:24873/callback");
}
