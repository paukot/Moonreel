// SPDX-License-Identifier: GPL-3.0-or-later
#![allow(clippy::unwrap_used)]

use std::sync::Arc;
use std::time::Duration;

use moonreel_engine::Operation;
use moonreel_engine::limits::{Cancelled, Limits};
use tokio::time::{Instant, timeout};
use tokio_util::sync::CancellationToken;

/// On the paused clock, time passes only while everything waits.
const LONG: Duration = Duration::from_secs(3600);

#[tokio::test(start_paused = true)]
async fn starts_are_a_second_apart_whatever_starts() {
    let limits = Limits::default();
    let cancel = CancellationToken::new();
    let begin = Instant::now();

    let mut starts = Vec::new();
    for operation in [Operation::Search, Operation::Episodes, Operation::Resolve] {
        limits.enter(operation, &cancel).await.unwrap();
        starts.push(begin.elapsed().as_millis());
    }

    assert_eq!(starts, [0, 1000, 2000]);
}

#[tokio::test(start_paused = true)]
async fn a_quiet_second_is_not_waited_for_again() {
    let limits = Limits::default();
    let cancel = CancellationToken::new();
    limits.enter(Operation::Resolve, &cancel).await.unwrap();
    tokio::time::advance(Duration::from_secs(5)).await;
    let begin = Instant::now();

    limits.enter(Operation::Resolve, &cancel).await.unwrap();

    assert_eq!(begin.elapsed(), Duration::ZERO);
}

#[tokio::test(start_paused = true)]
async fn each_operation_has_its_number_of_places() {
    for (operation, places) in [
        (Operation::Selftest, 1),
        (Operation::Episodes, 2),
        (Operation::Resolve, 2),
    ] {
        let limits = Limits::default();
        let cancel = CancellationToken::new();
        let mut held = Vec::new();
        for _ in 0..places {
            held.push(limits.enter(operation, &cancel).await.unwrap());
        }
        let one_more = timeout(LONG, limits.enter(operation, &cancel)).await;
        assert!(one_more.is_err(), "{operation:?}");

        held.pop();
        assert!(limits.enter(operation, &cancel).await.is_ok());
    }
}

#[tokio::test(start_paused = true)]
async fn a_newer_search_cancels_the_running_one_and_takes_its_place() {
    let limits = Arc::new(Limits::default());
    let cancel = CancellationToken::new();
    let first = limits.enter(Operation::Search, &cancel).await.unwrap();

    let second = tokio::spawn({
        let (limits, cancel) = (limits.clone(), cancel.clone());
        async move { limits.enter(Operation::Search, &cancel).await.map(|_| ()) }
    });
    first.cancel.cancelled().await;
    // The new one waits until the old process is gone.
    assert!(!second.is_finished());
    drop(first);

    assert_eq!(second.await.unwrap(), Ok(()));
    assert!(!cancel.is_cancelled());
}

#[tokio::test(start_paused = true)]
async fn a_search_that_still_waits_is_replaced_too() {
    let limits = Arc::new(Limits::default());
    let cancel = CancellationToken::new();
    let running = limits.enter(Operation::Search, &cancel).await.unwrap();
    let enter = || {
        let (limits, cancel) = (limits.clone(), cancel.clone());
        tokio::spawn(async move { limits.enter(Operation::Search, &cancel).await.map(|_| ()) })
    };
    let waiting = enter();
    running.cancel.cancelled().await;

    let newest = enter();

    assert_eq!(waiting.await.unwrap(), Err(Cancelled));
    drop(running);
    assert_eq!(newest.await.unwrap(), Ok(()));
}

#[tokio::test(start_paused = true)]
async fn waiting_can_be_cancelled_and_takes_no_turn() {
    let limits = Limits::default();
    limits
        .enter(Operation::Resolve, &CancellationToken::new())
        .await
        .unwrap();
    let begin = Instant::now();
    let cancel = CancellationToken::new();
    cancel.cancel();

    let result = limits.enter(Operation::Resolve, &cancel).await;
    assert!(result.is_err());
    assert_eq!(begin.elapsed(), Duration::ZERO);

    limits
        .enter(Operation::Resolve, &CancellationToken::new())
        .await
        .unwrap();
    assert_eq!(begin.elapsed(), Duration::from_secs(1));
}

#[tokio::test(start_paused = true)]
async fn a_search_nobody_typed_replaces_none_and_is_not_replaced() {
    let limits = Arc::new(Limits::default());
    let cancel = CancellationToken::new();
    let typed = limits.enter(Operation::Search, &cancel).await.unwrap();

    let behind = timeout(LONG, limits.enter_behind(Operation::Search, &cancel)).await;
    assert!(behind.is_err());
    assert!(!typed.cancel.is_cancelled());
    drop(typed);

    let behind = limits
        .enter_behind(Operation::Search, &cancel)
        .await
        .unwrap();
    let next = timeout(LONG, limits.enter(Operation::Search, &cancel)).await;
    assert!(next.is_err());
    assert!(!behind.cancel.is_cancelled());
}
