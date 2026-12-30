// SPDX-License-Identifier: GPL-3.0-or-later

//! The rules of docs/08-metadata-and-trackers.md, Rate limit, on a paused clock.

use std::sync::{Arc, Mutex};
use std::time::Duration;

use moonreel_common::limiter::{Limiter, Priority};
use tokio::time::{Instant, advance};

async fn seconds_until_free(limiter: &Limiter, priority: Priority) -> u64 {
    let start = Instant::now();
    assert!(limiter.acquire(priority, None).await.is_ok());
    start.elapsed().as_secs()
}

#[tokio::test(start_paused = true)]
async fn five_go_at_once_and_then_one_every_three_seconds() {
    let limiter = Limiter::default();
    for _ in 0..5 {
        assert_eq!(seconds_until_free(&limiter, Priority::Visible).await, 0);
    }
    for _ in 0..3 {
        assert_eq!(seconds_until_free(&limiter, Priority::Visible).await, 3);
    }
}

#[tokio::test(start_paused = true)]
async fn another_service_has_a_pace_of_its_own() {
    let limiter = Limiter::one_every(Duration::from_secs(1));
    for _ in 0..5 {
        assert_eq!(seconds_until_free(&limiter, Priority::Visible).await, 0);
    }
    assert_eq!(seconds_until_free(&limiter, Priority::Visible).await, 1);
}

#[tokio::test(start_paused = true)]
async fn a_quiet_time_fills_the_burst_again_and_no_more() {
    let limiter = Limiter::default();
    for _ in 0..5 {
        limiter.acquire(Priority::Background, None).await.unwrap();
    }

    advance(Duration::from_secs(600)).await;

    for _ in 0..5 {
        assert_eq!(seconds_until_free(&limiter, Priority::Background).await, 0);
    }
    assert_eq!(seconds_until_free(&limiter, Priority::Background).await, 3);
}

#[tokio::test(start_paused = true)]
async fn what_the_user_looks_at_goes_before_the_background() {
    let limiter = Limiter::default();
    for _ in 0..5 {
        limiter.acquire(Priority::Visible, None).await.unwrap();
    }
    let order = Arc::new(Mutex::new(Vec::new()));
    let ask = |name: &'static str, priority| {
        let (limiter, order) = (limiter.clone(), order.clone());
        tokio::spawn(async move {
            limiter.acquire(priority, None).await.unwrap();
            order.lock().unwrap().push(name);
        })
    };
    let background = ask("background", Priority::Background);
    tokio::task::yield_now().await;
    let visible = ask("visible", Priority::Visible);

    visible.await.unwrap();
    background.await.unwrap();

    assert_eq!(*order.lock().unwrap(), ["visible", "background"]);
}

#[tokio::test(start_paused = true)]
async fn a_request_that_is_given_up_does_not_hold_back_the_background() {
    let limiter = Limiter::default();
    for _ in 0..5 {
        limiter.acquire(Priority::Visible, None).await.unwrap();
    }
    let visible = tokio::spawn({
        let limiter = limiter.clone();
        async move { limiter.acquire(Priority::Visible, None).await.unwrap() }
    });
    tokio::task::yield_now().await;
    visible.abort();
    assert!(visible.await.unwrap_err().is_cancelled());

    assert_eq!(seconds_until_free(&limiter, Priority::Background).await, 3);
}

#[tokio::test(start_paused = true)]
async fn a_stop_holds_every_request_also_one_already_waiting() {
    let limiter = Limiter::default();
    for _ in 0..5 {
        limiter.acquire(Priority::Visible, None).await.unwrap();
    }
    let start = Instant::now();
    let waiting = tokio::spawn({
        let limiter = limiter.clone();
        async move { limiter.acquire(Priority::Visible, None).await.unwrap() }
    });
    tokio::task::yield_now().await;

    limiter.stop_for(Duration::from_secs(60));
    // A shorter stop does not cut a longer one short.
    limiter.stop_for(Duration::from_secs(10));
    waiting.await.unwrap();

    assert_eq!(start.elapsed().as_secs(), 60);
}

#[tokio::test(start_paused = true)]
async fn who_cannot_wait_for_the_end_of_a_pause_is_told_at_once() {
    let limiter = Limiter::default();
    let start = Instant::now();
    limiter.stop_for(Duration::from_secs(8));
    let deadline = Some(start + Duration::from_secs(10));
    let waiting = tokio::spawn({
        let limiter = limiter.clone();
        async move { limiter.acquire(Priority::Visible, deadline).await }
    });
    tokio::task::yield_now().await;
    assert!(!waiting.is_finished(), "the pause ends in time");

    limiter.stop_for(Duration::from_secs(60));
    assert_eq!(waiting.await.unwrap(), Err(Duration::from_secs(60)));
    assert_eq!(start.elapsed(), Duration::ZERO);
}
