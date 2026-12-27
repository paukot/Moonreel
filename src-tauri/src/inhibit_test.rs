// SPDX-License-Identifier: GPL-3.0-or-later

//! Against made-up services on a bus of the test's own: the computer of the user is never held.

use std::collections::HashMap;
use std::io::{PipeReader, Read};

use tokio::sync::{mpsc, watch};
use zbus::connection::Connection;
use zbus::zvariant::{ObjectPath, OwnedFd, OwnedObjectPath, OwnedValue};

use super::{hold, keep_awake};
use crate::test_bus::Bus;

const REQUEST: &str = "/org/freedesktop/portal/desktop/request/test/1";

/// What was asked of logind, and the other end of the lock that it gave.
struct Logind(mpsc::UnboundedSender<([String; 4], PipeReader)>);

#[zbus::interface(name = "org.freedesktop.login1.Manager")]
impl Logind {
    fn inhibit(&self, what: &str, who: &str, why: &str, mode: &str) -> OwnedFd {
        let (reader, writer) = std::io::pipe().unwrap();
        let asked = [what, who, why, mode].map(str::to_string);
        self.0.send((asked, reader)).unwrap();
        std::os::fd::OwnedFd::from(writer).into()
    }
}

/// The flags and the reason that the portal was asked with.
struct Portal(mpsc::UnboundedSender<(u32, String)>);

#[zbus::interface(name = "org.freedesktop.portal.Inhibit")]
impl Portal {
    fn inhibit(
        &self,
        _window: &str,
        flags: u32,
        mut options: HashMap<String, OwnedValue>,
    ) -> OwnedObjectPath {
        let reason = options.remove("reason").map(String::try_from);
        self.0.send((flags, reason.unwrap().unwrap())).unwrap();
        ObjectPath::try_from(REQUEST).unwrap().into()
    }
}

struct Request(mpsc::UnboundedSender<()>);

#[zbus::interface(name = "org.freedesktop.portal.Request")]
impl Request {
    fn close(&self) {
        self.0.send(()).unwrap();
    }
}

async fn logind(
    bus: &Bus,
) -> (
    Connection,
    mpsc::UnboundedReceiver<([String; 4], PipeReader)>,
) {
    let (sender, asked) = mpsc::unbounded_channel();
    let served = bus
        .builder()
        .name("org.freedesktop.login1")
        .unwrap()
        .serve_at("/org/freedesktop/login1", Logind(sender))
        .unwrap()
        .build()
        .await
        .unwrap();
    (served, asked)
}

/// Waits until nothing holds the other end any more.
async fn let_go(mut lock: PipeReader) {
    let read = tokio::task::spawn_blocking(move || lock.read_to_end(&mut Vec::new()));
    assert_eq!(read.await.unwrap().unwrap(), 0);
}

#[tokio::test]
async fn logind_is_asked_to_hold_off_every_suspend_until_the_hold_is_let_go() {
    let bus = Bus::start();
    let (_logind, mut asked) = logind(&bus).await;

    let held = hold(Some(bus.connect().await), None, "Downloading episodes").await;

    let (what, lock) = asked.recv().await.unwrap();
    assert_eq!(what, ["sleep", "Moonreel", "Downloading episodes", "block"]);
    held.unwrap().release().await;
    let_go(lock).await;
}

#[tokio::test]
async fn without_logind_the_desktop_portal_is_asked_to_hold_off_suspend() {
    let bus = Bus::start();
    let (sender, mut asked) = mpsc::unbounded_channel();
    let (closed, mut closes) = mpsc::unbounded_channel();
    let _portal = bus
        .builder()
        .name("org.freedesktop.portal.Desktop")
        .unwrap()
        .serve_at("/org/freedesktop/portal/desktop", Portal(sender))
        .unwrap()
        .serve_at(REQUEST, Request(closed))
        .unwrap()
        .build()
        .await
        .unwrap();

    // A system bus that has no logind on it.
    let system = bus.connect().await;
    let held = hold(Some(system), Some(bus.connect().await), "Why").await;

    assert_eq!(asked.recv().await.unwrap(), (4, "Why".to_string()));
    held.unwrap().release().await;
    closes.recv().await.unwrap();
}

#[tokio::test]
async fn where_neither_is_there_nothing_is_held() {
    let bus = Bus::start();
    assert!(hold(None, Some(bus.connect().await), "Why").await.is_none());
}

#[tokio::test]
async fn the_computer_is_held_for_as_long_as_it_is_wanted() {
    let bus = Bus::start();
    let (_logind, mut asked) = logind(&bus).await;
    let system = bus.connect().await;
    let (wanted, heard) = watch::channel(false);
    let kept = tokio::spawn(keep_awake(
        heard,
        move || {
            let system = system.clone();
            async move { (Some(system), None) }
        },
        || "Why".to_string(),
    ));

    wanted.send(true).unwrap();
    let (_, lock) = asked.recv().await.unwrap();
    wanted.send(false).unwrap();
    let_go(lock).await;

    wanted.send(true).unwrap();
    let (_, lock) = asked.recv().await.unwrap();
    // The app goes.
    drop(wanted);
    kept.await.unwrap();
    let_go(lock).await;
}
