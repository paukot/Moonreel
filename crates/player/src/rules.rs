// SPDX-License-Identifier: GPL-3.0-or-later

//! The rules for resuming, for what counts as watched and for what comes next
//! (docs/05-player.md, Resume, watched and next), and the order of the back ends.

use std::time::Duration;

use moonreel_common::ids::EpisodeNumber;
use moonreel_storage::TrackChoice;
use moonreel_storage::settings::Backend;

use crate::types::TrackInfo;

/// Up to here an episode was only looked into.
const WORTH_RESUMING: f64 = 30.0;
/// The sound and the picture of a file, and the length its list promises, differ by less.
const MISSING_AT_THE_END: f64 = 10.0;
/// A player that cannot be controlled has to run for this share of the episode.
const RAN_FOR_WATCHED: f64 = 0.7;
/// The length of an episode of which nothing says anything, in seconds.
const USUAL_LENGTH: f64 = 24.0 * 60.0;
const FALLBACK_ORDER: [Backend; 3] = [Backend::Embedded, Backend::Mpv, Backend::Vlc];

/// Where to go on. None is the beginning. `threshold` is the setting, in percent.
pub fn resume_at(position: f64, duration: Option<f64>, threshold: u8) -> Option<f64> {
    (position > WORTH_RESUMING && !reaches_threshold(position, duration, threshold))
        .then_some(position)
}

/// Where to start in an episode of this length: from the beginning when there is nothing left to
/// show. A position can be from another version of the episode that is longer.
pub fn start_within(start: f64, length: Option<f64>) -> f64 {
    let is_within = known(length).is_none_or(|length| start < length);
    if is_within { start } else { 0.0 }
}

pub fn reaches_threshold(position: f64, duration: Option<f64>, threshold: u8) -> bool {
    known(duration).is_some_and(|duration| position >= duration * f64::from(threshold) / 100.0)
}

/// Whether going on to the next episode at this point means that this one was watched.
pub fn next_means_watched(position: f64, duration: Option<f64>) -> bool {
    known(duration).is_some_and(|duration| position > duration * 0.5)
}

/// Whether a file that ended here has come to its end. Players report a stream that broke off
/// in the same way, so what counts is how much of it is missing. Without a length nobody can
/// tell, and then it broke off: an episode that was not seen must not become watched.
pub fn is_the_end(position: f64, duration: Option<f64>) -> bool {
    known(duration)
        .is_some_and(|duration| duration - position <= (duration * 0.05).min(MISSING_AT_THE_END))
}

/// Whether a player that cannot be controlled ran long enough for its episode to count as
/// watched. `length` is the episode's, in seconds, where something says it.
pub fn ran_long_enough(ran: Duration, length: Option<f64>) -> bool {
    let length = known(length).unwrap_or(USUAL_LENGTH);
    ran.as_secs_f64() >= length * RAN_FOR_WATCHED
}

/// A live or broken stream reports a length of zero.
fn known(duration: Option<f64>) -> Option<f64> {
    duration.filter(|duration| *duration > 0.0)
}

/// By the order of the source's list, never by counting: there are episodes such as 12.5.
pub fn next<'a>(list: &'a [EpisodeNumber], episode: &EpisodeNumber) -> Option<&'a EpisodeNumber> {
    list.get(place(list, episode)? + 1)
}

pub fn previous<'a>(
    list: &'a [EpisodeNumber],
    episode: &EpisodeNumber,
) -> Option<&'a EpisodeNumber> {
    list.get(place(list, episode)?.checked_sub(1)?)
}

fn place(list: &[EpisodeNumber], episode: &EpisodeNumber) -> Option<usize> {
    list.iter().position(|one| one == episode)
}

/// The track that a choice made in another file of the show means in this one: the same language
/// and title, else the same language, else the same title. Outer None is "it is not here", and
/// inner None is "none at all".
pub fn chosen_track(choice: &TrackChoice, kind: &str, tracks: &[TrackInfo]) -> Option<Option<i64>> {
    let TrackChoice::Track { lang, title } = choice else {
        return Some(None);
    };
    let of_kind = || tracks.iter().filter(|track| track.kind == kind);
    let same_lang = |track: &&TrackInfo| lang.is_some() && track.lang == *lang;
    let same_title = |track: &&TrackInfo| title.is_some() && track.title == *title;
    of_kind()
        .filter(same_lang)
        .find(|track| track.title == *title)
        .or_else(|| of_kind().find(same_lang))
        .or_else(|| of_kind().find(same_title))
        .map(|track| Some(track.id))
}

/// The back ends to try, in this order. `wanted` is the one of the request or the setting.
pub fn backends_to_try(wanted: Backend) -> impl Iterator<Item = Backend> {
    let others = FALLBACK_ORDER.into_iter().filter(move |b| *b != wanted);
    std::iter::once(wanted).chain(others)
}
