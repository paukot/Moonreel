// SPDX-License-Identifier: GPL-3.0-or-later

use moonreel_downloads::QueueSummary;
use moonreel_storage::settings::CloseAction::{self, Ask, Continue, Pause};

use super::{Background, CloseChoice, CloseRequest, Input, Step};

fn running() -> QueueSummary {
    QueueSummary {
        active: 2,
        waiting: 3,
        ..QueueSummary::default()
    }
}

fn empty() -> QueueSummary {
    QueueSummary::default()
}

/// With or without downloads that go on, and a player that does.
fn with(downloads: bool, player: bool) -> Background {
    let mut background = Background::default();
    let queue = if downloads { running() } else { empty() };
    assert_eq!(background.step(Input::Queue(queue)), []);
    assert_eq!(background.step(Input::Player(player)), []);
    background
}

fn close(background: &mut Background, on_close: CloseAction, has_tray: bool) -> Vec<Step> {
    background.step(Input::Close { on_close, has_tray })
}

fn answer(background: &mut Background, choice: CloseChoice, has_tray: bool) -> Vec<Step> {
    background.step(Input::Answer { choice, has_tray })
}

fn ask(with_player: bool) -> Step {
    Step::Page(CloseRequest::Ask { with_player })
}

/// The close table of docs/02.
#[test]
fn closing_the_window() {
    let no_tray = Step::Page(CloseRequest::NoTray);
    let held = [Step::Hide, Step::Hold];
    for (downloads, player, on_close, has_tray, steps) in [
        (false, false, Ask, true, &[Step::Exit][..]),
        (false, false, Continue, true, &[Step::Exit]),
        (false, true, Pause, true, &[Step::Hide]),
        (true, false, Ask, true, &[ask(false)]),
        (true, true, Ask, false, &[ask(true)]),
        (true, false, Continue, true, &[Step::Hide]),
        (true, false, Continue, false, std::slice::from_ref(&no_tray)),
        (true, true, Continue, true, &[Step::Hide]),
        (true, true, Continue, false, &[Step::Hide]),
        (true, false, Pause, true, &[Step::Exit]),
        (true, true, Pause, true, &held),
    ] {
        let mut background = with(downloads, player);
        assert_eq!(
            close(&mut background, on_close, has_tray),
            steps,
            "downloads {downloads}, player {player}, {on_close:?}, tray {has_tray}"
        );
        assert_eq!(background.is_hidden(), steps.contains(&Step::Hide));
    }
}

#[test]
fn a_second_close_does_not_wait_for_an_answer() {
    for (player, steps) in [
        (false, &[Step::Exit][..]),
        (true, &[Step::Hide, Step::Hold]),
    ] {
        let mut background = with(true, player);
        close(&mut background, Ask, true);
        assert_eq!(close(&mut background, Ask, true), steps);
    }
}

#[test]
fn the_answers_to_the_question() {
    for (choice, player, steps) in [
        (CloseChoice::Keep, false, &[Step::Hide][..]),
        (CloseChoice::Pause, false, &[Step::Exit]),
        (CloseChoice::Pause, true, &[Step::Hide, Step::Hold]),
        (CloseChoice::Cancel, false, &[]),
    ] {
        let mut background = with(true, player);
        close(&mut background, Ask, true);
        assert_eq!(answer(&mut background, choice, true), steps, "{choice:?}");
    }
    // After Cancel the next close asks again, and an answer without a question means nothing.
    let mut background = with(true, false);
    close(&mut background, Ask, true);
    answer(&mut background, CloseChoice::Cancel, true);
    assert_eq!(close(&mut background, Ask, true), [ask(false)]);
    assert_eq!(answer(&mut with(true, false), CloseChoice::Pause, true), []);
}

#[test]
fn an_answer_that_comes_when_nothing_downloads_any_more_means_nothing() {
    let mut background = with(true, false);
    close(&mut background, Ask, true);
    assert_eq!(background.step(Input::Queue(empty())), []);
    assert_eq!(answer(&mut background, CloseChoice::Pause, true), []);
    assert!(!background.is_hidden());
}

#[test]
fn the_app_ends_when_nothing_keeps_a_hidden_window() {
    let mut background = with(true, false);
    close(&mut background, Continue, true);
    // A retry wait is still a download.
    let waiting = QueueSummary {
        waiting: 1,
        ..QueueSummary::default()
    };
    assert_eq!(background.step(Input::Queue(waiting)), []);
    assert_eq!(background.step(Input::Queue(empty())), [Step::Exit]);
}

#[test]
fn a_queue_that_pauses_itself_ends_a_hidden_app() {
    let mut background = with(true, false);
    close(&mut background, Continue, true);
    let paused = QueueSummary {
        waiting: 2,
        paused: true,
        ..QueueSummary::default()
    };
    assert_eq!(background.step(Input::Queue(paused)), [Step::Exit]);
}

#[test]
fn a_player_keeps_the_app_until_its_session_is_over() {
    let mut background = with(false, true);
    close(&mut background, Ask, true);
    assert_eq!(background.step(Input::Player(true)), []);
    assert_eq!(background.step(Input::Player(false)), [Step::Exit]);
}

#[test]
fn downloads_keep_the_app_after_the_session() {
    let mut background = with(true, true);
    close(&mut background, Continue, true);
    assert_eq!(background.step(Input::Player(false)), []);
    assert_eq!(background.step(Input::Queue(empty())), [Step::Exit]);
}

#[test]
fn held_downloads_do_not_keep_the_app_after_the_session() {
    let mut background = with(true, true);
    close(&mut background, Pause, true);
    assert_eq!(background.step(Input::Player(false)), [Step::Exit]);
}

#[test]
fn a_window_that_is_there_again_lets_the_queue_go_on_and_keeps_the_app() {
    let mut background = with(true, true);
    close(&mut background, Pause, true);
    assert_eq!(background.step(Input::Shown), [Step::Release]);
    assert!(!background.is_hidden());
    assert_eq!(background.step(Input::Player(false)), []);
    assert_eq!(background.step(Input::Queue(empty())), []);
}
