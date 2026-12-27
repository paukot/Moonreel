// SPDX-License-Identifier: GPL-3.0-or-later

use moonreel_common::error::CommandError;
use moonreel_downloads::{BatchProgress, DownloadEvent, Notice, QueueSummary, StopReason};
use moonreel_storage::settings::CloseAction::{self, Ask, Continue, Pause};

use super::{Background, CloseChoice, CloseRequest, Input, Step, TrayView};

fn heard(queue: QueueSummary) -> Input {
    Input::Downloads(Box::new(DownloadEvent::Queue(queue)))
}

/// Everything waiting, and the queue paused.
fn paused() -> QueueSummary {
    QueueSummary {
        waiting: 5,
        paused: true,
        ..QueueSummary::default()
    }
}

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

/// Paused by the queue itself, as for a full disk.
fn stopped() -> QueueSummary {
    QueueSummary {
        paused_by: Some(CommandError::new("downloads.disk_full")),
        ..paused()
    }
}

/// One episode has its file.
fn ended() -> Input {
    Input::Downloads(Box::new(DownloadEvent::Ended {
        id: 1,
        failed: false,
    }))
}

fn finished(number: u32) -> Step {
    Step::Notify(Notice::Done { done: 1, failed: 0 }, number)
}

/// With or without downloads that go on, and a player that does.
fn with(downloads: bool, player: bool) -> Background {
    let mut background = Background::default();
    let queue = if downloads { running() } else { empty() };
    assert_eq!(background.step(heard(queue)), []);
    assert_eq!(background.step(Input::Player(player)), []);
    background
}

fn close(background: &mut Background, on_close: CloseAction, has_tray: bool) -> Vec<Step> {
    background.step(Input::Close { on_close, has_tray })
}

fn answer(background: &mut Background, choice: CloseChoice, has_tray: bool) -> Vec<Step> {
    background.step(Input::Answer { choice, has_tray })
}

/// The window is brought up first: a question on a minimised one is not seen.
fn ask(with_player: bool, has_tray: bool) -> [Step; 2] {
    let question = CloseRequest::Ask {
        with_player,
        has_tray,
    };
    [Step::Raise, Step::Page(question)]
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
        (true, false, Ask, true, &ask(false, true)),
        (true, true, Ask, false, &ask(true, false)),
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

/// An app that stays takes the question off the page, where it would otherwise be found later.
#[test]
fn a_second_close_does_not_wait_for_an_answer() {
    let withdrawn = Step::Page(CloseRequest::Withdrawn);
    for (player, steps) in [
        (false, &[Step::Exit][..]),
        (true, &[withdrawn, Step::Hide, Step::Hold]),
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
    assert_eq!(close(&mut background, Ask, true), ask(false, true));
    assert_eq!(answer(&mut with(true, false), CloseChoice::Pause, true), []);
}

#[test]
fn an_open_question_hears_that_the_player_came_or_went() {
    let reword = |with_player| [Step::Page(CloseRequest::Reword { with_player })];
    let mut background = with(true, true);
    close(&mut background, Ask, true);
    // The same news again changes no word.
    assert_eq!(background.step(Input::Player(true)), []);
    assert_eq!(background.step(Input::Player(false)), reword(false));
    assert_eq!(background.step(Input::Player(true)), reword(true));
    answer(&mut background, CloseChoice::Cancel, true);
    assert_eq!(background.step(Input::Player(false)), []);
}

#[test]
fn an_answer_that_comes_when_nothing_downloads_any_more_means_nothing() {
    let mut background = with(true, false);
    close(&mut background, Ask, true);
    assert_eq!(background.step(heard(empty())), []);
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
    assert_eq!(background.step(heard(waiting)), []);
    assert_eq!(background.step(heard(empty())), [Step::Exit]);
}

#[test]
fn a_queue_that_pauses_itself_says_so_before_a_hidden_app_ends() {
    let mut background = with(true, false);
    close(&mut background, Continue, true);
    let notice = Step::Notify(Notice::Stopped(StopReason::DiskFull), 1);
    assert_eq!(background.step(heard(stopped())), [notice]);
    // The queue can still be resumed there.
    let view = background.tray().map(|view| (view.paused, view.over));
    assert_eq!(view, Some((true, false)));
    assert_eq!(background.step(Input::NoticeOver(1)), [Step::Exit]);
}

#[test]
fn a_hidden_app_stays_until_its_notification_is_over() {
    let mut background = with(true, false);
    close(&mut background, Continue, true);
    assert_eq!(background.step(ended()), []);
    assert_eq!(background.step(heard(empty())), [finished(1)]);
    assert_eq!(background.tray().map(|view| view.over), Some(true));
    assert_eq!(background.step(Input::NoticeOver(1)), [Step::Exit]);
}

/// A job paused by hand earlier keeps the end of the others from nobody.
#[test]
fn a_hidden_app_says_that_the_others_are_done_before_it_ends() {
    let one_paused = |active| {
        heard(QueueSummary {
            active,
            paused_jobs: 1,
            ..QueueSummary::default()
        })
    };
    let mut background = with(true, false);
    close(&mut background, Continue, true);
    assert_eq!(background.step(one_paused(1)), []);
    assert_eq!(background.step(ended()), []);
    assert_eq!(background.step(one_paused(0)), [finished(1)]);
    assert_eq!(background.step(Input::NoticeOver(1)), [Step::Exit]);
}

#[test]
fn a_window_that_the_notification_brought_back_stays() {
    let mut background = with(true, false);
    close(&mut background, Continue, true);
    background.step(ended());
    background.step(heard(empty()));
    assert_eq!(background.step(Input::Shown), []);
    assert_eq!(background.step(Input::NoticeOver(1)), []);
}

#[test]
fn an_earlier_notification_ends_no_wait_for_a_later_one() {
    let mut background = with(true, false);
    // With the window there, there is something to say and nothing to wait for.
    background.step(ended());
    assert_eq!(background.step(heard(empty())), [finished(1)]);
    background.step(heard(running()));
    close(&mut background, Continue, true);
    background.step(ended());
    assert_eq!(background.step(heard(empty())), [finished(2)]);
    assert_eq!(background.step(Input::NoticeOver(1)), []);
    assert_eq!(background.step(Input::NoticeOver(2)), [Step::Exit]);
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
    assert_eq!(background.step(heard(empty())), [Step::Exit]);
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
    assert_eq!(background.step(heard(empty())), []);
}

/// The tray is there only without a window, and only for the downloads.
#[test]
fn the_tray_shows_while_downloads_go_on_without_a_window() {
    let view = TrayView {
        paused: false,
        over: false,
        progress: BatchProgress {
            done: 0,
            total: 5,
            percent: 0,
        },
    };
    let mut background = with(true, false);
    assert_eq!(background.tray(), None);
    close(&mut background, Continue, true);
    assert_eq!(background.tray(), Some(view));
    background.step(Input::Shown);
    assert_eq!(background.tray(), None);

    // With a player and without downloads, and with downloads that are held.
    let mut background = with(false, true);
    close(&mut background, Ask, true);
    assert_eq!(background.tray(), None);
    let mut background = with(true, true);
    close(&mut background, Pause, true);
    assert_eq!(background.tray(), None);
}

#[test]
fn downloads_paused_in_the_tray_stay_there_until_they_go_on() {
    let mut background = with(true, false);
    close(&mut background, Continue, true);
    assert_eq!(background.step(Input::TrayPause), [Step::PauseAll]);
    // A summary from before the pause may still be on its way.
    assert_eq!(background.step(heard(running())), []);
    assert_eq!(background.step(heard(paused())), []);
    assert_eq!(background.tray().map(|view| view.paused), Some(true));

    assert_eq!(background.step(Input::TrayResume), [Step::ResumeAll]);
    assert_eq!(background.step(heard(running())), []);
    assert_eq!(background.tray().map(|view| view.paused), Some(false));
    assert_eq!(background.step(heard(empty())), [Step::Exit]);
}

#[test]
fn going_on_with_nothing_left_ends_a_hidden_app() {
    let mut background = with(true, false);
    close(&mut background, Continue, true);
    background.step(Input::TrayPause);
    background.step(heard(paused()));
    background.step(Input::TrayResume);
    assert_eq!(background.step(heard(empty())), [Step::Exit]);
}

#[test]
fn a_window_that_is_there_again_forgets_the_pause_of_the_tray() {
    let mut background = with(true, false);
    close(&mut background, Continue, true);
    background.step(Input::TrayPause);
    background.step(heard(paused()));
    background.step(Input::Shown);
    // Closed again, a paused queue keeps nothing.
    assert_eq!(close(&mut background, Continue, true), [Step::Exit]);
}

/// Whether the settings want it or not.
#[test]
fn the_computer_is_to_stay_awake_while_downloads_go_on_and_are_not_held() {
    assert!(!with(false, false).keeps_awake());
    assert!(with(true, false).keeps_awake());

    let mut background = with(true, true);
    close(&mut background, Pause, true);
    assert!(!background.keeps_awake());
    background.step(Input::Shown);
    assert!(background.keeps_awake());
    background.step(heard(paused()));
    assert!(!background.keeps_awake());
}

#[test]
fn a_question_goes_with_the_page_that_showed_it() {
    let mut background = with(true, false);
    close(&mut background, Ask, true);
    assert_eq!(background.step(Input::PageGone), []);
    assert_eq!(close(&mut background, Ask, true), ask(false, true));
}
