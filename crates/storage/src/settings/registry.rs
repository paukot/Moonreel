// SPDX-License-Identifier: GPL-3.0-or-later

use std::collections::BTreeMap;
use std::path::Path;

use moonreel_common::ids::{Mode, QualityPref};
use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use ts_rs::TS;
use url::Url;

use super::mpv_keys;
use super::template::{self, Template};

/// What the defaults depend on besides this table.
#[derive(Debug, Clone)]
pub struct SettingsDefaults {
    /// The OS videos folder plus `Moonreel`.
    pub downloads_folder: String,
    /// Versions before 1.0 follow the beta channel.
    pub pre_release: bool,
}

/// A page of the settings screen, for "Reset this page".
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
#[serde(rename_all = "snake_case")]
pub enum Page {
    General,
    Playback,
    Players,
    Downloads,
    Library,
    Trackers,
    Notifications,
    Engine,
    Updates,
    Advanced,
}

/// Who may change a setting.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Access {
    /// The page, through `settings_set`.
    Page,
    /// The user, in an OS dialog the host opens (G41). The page can only empty it.
    Dialog,
    /// The host alone.
    Host,
    /// The user, through a command of its own. A reset of all settings takes it away, a reset
    /// of its page does not.
    Choice,
}

pub(super) struct KeyInfo {
    pub key: &'static str,
    /// None for the internal keys, which no reset touches.
    pub page: Option<Page>,
    pub access: Access,
}

macro_rules! choices {
    ($($name:ident { $($variant:ident = $text:literal),* $(,)? })*) => {$(
        #[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
        #[ts(export)]
        pub enum $name { $(#[serde(rename = $text)] $variant),* }
    )*};
}

choices! {
    Theme { Dark = "dark", Light = "light", System = "system" }
    TitleLanguage { English = "english", Romaji = "romaji", Native = "native" }
    AutoOnOff { Auto = "auto", On = "on", Off = "off" }
    SystemOnOff { System = "system", On = "on", Off = "off" }
    GamepadGlyphs {
        Auto = "auto", Xbox = "xbox", Playstation = "playstation", Nintendo = "nintendo",
        SteamDeck = "steamdeck",
    }
    StartScreen { Home = "home", Library = "library", Discover = "discover", Watchlist = "watchlist" }
    Backend {
        Embedded = "embedded", Mpv = "mpv", Vlc = "vlc", Syncplay = "syncplay",
        Custom = "custom",
    }
    ResumePolicy { Ask = "ask", Always = "always", Never = "never" }
    HardwareDecoding { Auto = "auto", Off = "off" }
    SubtitleHandling { Embed = "embed", Sidecar = "sidecar", None = "none" }
    CloseAction { Ask = "ask", Continue = "continue", Pause = "pause" }
    ImpersonateMode { Auto = "auto", Off = "off" }
    UpdateChannel { Stable = "stable", Beta = "beta" }
    LogLevel { Error = "error", Warn = "warn", Info = "info", Debug = "debug" }
}

/// Builds a struct with one typed field per setting, and from the same rows its defaults,
/// its validation and its list of keys, so that none of them can miss a setting.
///
/// A row is `"key" field: Type = default, Access[, check];`. A type that cannot hold a wrong
/// value needs no check.
macro_rules! settings {
    (
        $(#[$meta:meta])*
        $name:ident, |$env:ident| {
            $($page:tt {
                $($key:literal $field:ident: $ty:ty = $default:expr, $access:ident $(, $check:expr)?;)*
            })*
        }
    ) => {
        #[derive(Debug, Clone, PartialEq, Serialize)]
        $(#[$meta])*
        pub struct $name {
            $($(#[serde(rename = $key)] pub $field: $ty,)*)*
        }

        impl $name {
            pub(super) const KEYS: &[KeyInfo] = &[
                $($(KeyInfo { key: $key, page: settings!(@page $page), access: Access::$access },)*)*
            ];

            pub fn defaults($env: &SettingsDefaults) -> Self {
                Self { $($($field: $default,)*)* }
            }

            /// Takes over a JSON value. On an error nothing changes, and the reason never
            /// repeats the value: a proxy address may hold a password.
            pub(super) fn apply(&mut self, key: &str, value: &Value) -> Result<(), &'static str> {
                match key {
                    $($($key => {
                        let parsed: $ty = parse(value)?;
                        $(if !holds(&parsed, $check) {
                            return Err("the value is not allowed");
                        })?
                        self.$field = parsed;
                    })*)*
                    _ => return Err("there is no such setting"),
                }
                Ok(())
            }
        }
    };
    (@page Internal) => { None };
    (@page $page:ident) => { Some(Page::$page) };
}

settings! {
    /// Every setting that has a page. This is what `settings_get_all` returns.
    #[derive(TS)]
    #[ts(export)]
    Settings, |env| {
        General {
            "ui.language" language: String = "system".into(), Page, |v| is_language(v);
            "ui.theme" theme: Theme = Theme::Dark, Page;
            "ui.title_language" title_language: TitleLanguage = TitleLanguage::English, Page;
            "ui.text_scale" text_scale: u8 = 100, Page, |v| (90..=150).contains(v) && v % 10 == 0;
            "ui.controller_mode" controller_mode: AutoOnOff = AutoOnOff::Auto, Page;
            "ui.controller_remote" controller_remote: AutoOnOff = AutoOnOff::Auto, Page;
            "ui.gamepad_glyphs" gamepad_glyphs: GamepadGlyphs = GamepadGlyphs::Auto, Page;
            "ui.reduce_motion" reduce_motion: SystemOnOff = SystemOnOff::System, Page;
            "ui.start_screen" start_screen: StartScreen = StartScreen::Home, Page;
            "search.exact" search_exact: bool = false, Page;
            "search.remember" search_remember: bool = true, Page;
        }
        Playback {
            "playback.default_backend" default_backend: Backend = Backend::Embedded, Page;
            "playback.mode" mode: Mode = Mode::Sub, Page;
            "playback.quality" quality: QualityPref = QualityPref::Best, Page, is_offered_quality;
            "playback.resume" resume: ResumePolicy = ResumePolicy::Ask, Page;
            "playback.watched_threshold" watched_threshold: u8 = 85, Page, |v| (50..=95).contains(v);
            "playback.auto_next" auto_next: bool = true, Page;
            "playback.auto_next_seconds" auto_next_seconds: u8 = 10, Page, |v| *v <= 30;
            "playback.auto_skip_intro" auto_skip_intro: bool = false, Page;
            "playback.auto_skip_outro" auto_skip_outro: bool = false, Page;
            "playback.auto_skip_recap" auto_skip_recap: bool = false, Page;
            "playback.skip_times" skip_times: bool = true, Page;
            "playback.subtitles" subtitles: bool = true, Page;
            "playback.subtitle_scale" subtitle_scale: f64 = 1.0, Page, |v| (0.5..=2.0).contains(v);
            "playback.subtitle_color" subtitle_color: String = "#FFFFFF".into(), Page, |v| is_hex_colour(v);
            "playback.subtitle_outline" subtitle_outline: f64 = 2.0, Page, |v| (0.0..=4.0).contains(v);
            "playback.audio_language" audio_language: String = "jpn,ja,jp".into(), Page;
            "playback.subtitle_language" subtitle_language: String = "eng,en".into(), Page;
            "playback.volume" volume: u8 = 100, Page, |v| *v <= 100;
            "playback.speed" speed: f64 = 1.0, Page, |v| (0.5..=2.0).contains(v);
            "playback.remember_speed" remember_speed: bool = false, Page;
            "playback.seek_small" seek_small: u8 = 5, Page, |v| (1..=30).contains(v);
            "playback.seek_large" seek_large: u8 = 10, Page, |v| (5..=120).contains(v);
            "playback.pause_on_minimise" pause_on_minimise: bool = false, Page;
            "playback.hardware_decoding" hardware_decoding: HardwareDecoding = HardwareDecoding::Auto, Page;
        }
        Players {
            "players.mpv_path" mpv_path: String = String::new(), Dialog, |v| is_empty_or_path(v);
            "players.mpv_flatpak" mpv_flatpak: bool = false, Page;
            "players.mpv_extra_args" mpv_extra_args: Vec<String> = Vec::new(), Page, |v| are_options(v);
            "players.vlc_path" vlc_path: String = String::new(), Dialog, |v| is_empty_or_path(v);
            "players.syncplay_path" syncplay_path: String = String::new(), Dialog, |v| is_empty_or_path(v);
            "players.custom_name" custom_name: String = "Custom".into(), Page, |v| !v.trim().is_empty();
            "players.custom_command" custom_command: Vec<String> = Vec::new(), Page, |v| is_command(v);
            "players.mpv_key_skip" mpv_key_skip: String = "TAB".into(), Page, |v| mpv_keys::is_key(v);
            "players.mpv_key_next" mpv_key_next: String = "Shift+n".into(), Page, |v| mpv_keys::is_key(v);
            "players.mpv_key_cancel_next" mpv_key_cancel_next: String = "ESC".into(), Page, |v| mpv_keys::is_key(v);
            "playback.embedded_load_mpv_conf" embedded_load_mpv_conf: bool = false, Page;
            "playback.embedded_disabled_reason" embedded_disabled_reason: Option<String> = None, Host;
        }
        Downloads {
            "downloads.folder" downloads_folder: String = env.downloads_folder.clone(), Dialog, |v| is_path(v);
            "downloads.temp_dir" downloads_temp_dir: String = String::new(), Dialog, |v| is_empty_or_path(v);
            "downloads.ytdlp_path" ytdlp_path: String = String::new(), Dialog, |v| is_empty_or_path(v);
            "downloads.ffmpeg_path" ffmpeg_path: String = String::new(), Dialog, |v| is_empty_or_path(v);
            "downloads.template" downloads_template: String = template::DEFAULT.into(), Page, |v| Template::parse(v).is_some();
            "downloads.quality" downloads_quality: QualityPref = QualityPref::Best, Page, is_offered_quality;
            "downloads.subtitles" downloads_subtitles: SubtitleHandling = SubtitleHandling::Embed, Page;
            "downloads.parallel" downloads_parallel: u8 = 2, Page, |v| (1..=4).contains(v);
            "downloads.fragments" downloads_fragments: u8 = 8, Page, |v| (1..=16).contains(v);
            "downloads.speed_limit" downloads_speed_limit: u32 = 0, Page;
            "downloads.min_free_space" downloads_min_free_space: u8 = 2, Page, |v| *v <= 100;
            "downloads.retries" downloads_retries: u8 = 3, Page, |v| *v <= 10;
            "downloads.on_close" downloads_on_close: CloseAction = CloseAction::Ask, Page;
            "downloads.prevent_sleep" downloads_prevent_sleep: bool = true, Page;
        }
        Library {
            "library.auto_scan_on_startup" library_auto_scan_on_startup: bool = true, Page;
            "library.watch_folders" library_watch_folders: bool = true, Page;
            "library.auto_add" library_auto_add: bool = true, Page;
            "library.auto_complete" library_auto_complete: bool = true, Page;
            "library.anicli_writeback" library_anicli_writeback: bool = false, Page;
            "library.continue_days" library_continue_days: u16 = 180, Page, |v| (30..=365).contains(v);
            "notifications.new_episodes" notify_new_episodes: bool = false, Page;
        }
        Trackers {
            "trackers.pull_interval_min" trackers_pull_interval_min: u8 = 30, Page, |v| (15..=240).contains(v);
            "trackers.sync_scores" trackers_sync_scores: bool = true, Page;
            "trackers.push_on_watch" trackers_push_on_watch: bool = true, Page;
            "trackers.anilist_client_id" trackers_anilist_client_id: String = String::new(), Page, |v| is_one_word(v);
            "trackers.mal_client_id" trackers_mal_client_id: String = String::new(), Page, |v| is_one_word(v);
        }
        Notifications {
            "notifications.download_finished" notify_download_finished: bool = true, Page;
        }
        Engine {
            "engine.auto_update" engine_auto_update: bool = true, Page;
            "engine.pinned_pack" engine_pinned_pack: Option<String> = None, Choice;
            "engine.use_curl_impersonate" engine_use_curl_impersonate: ImpersonateMode = ImpersonateMode::Auto, Page;
            "engine.curl_impersonate_path" curl_impersonate_path: String = String::new(), Dialog, |v| is_empty_or_path(v);
            "engine.manifest_interval_h" engine_manifest_interval_h: u8 = 6, Page, |v| (1..=48).contains(v);
        }
        Updates {
            "updates.app_auto_check" updates_app_auto_check: bool = true, Page;
            "updates.channel" updates_channel: UpdateChannel =
                if env.pre_release { UpdateChannel::Beta } else { UpdateChannel::Stable }, Page;
            "updates.skipped_version" updates_skipped_version: Option<String> = None, Host;
        }
        Advanced {
            "network.proxy" proxy: String = String::new(), Page, |v| is_empty_or_proxy(v);
            "storage.image_cache_mb" image_cache_mb: u16 = 500, Page, |v| (100..=5000).contains(v);
            "advanced.log_level" log_level: LogLevel = LogLevel::Info, Page;
        }
    }
}

settings! {
    /// Bookkeeping kept in the same table. Never sent to the page as a setting.
    InternalSettings, |_env| {
        Internal {
            "setup.completed" setup_completed: bool = false, Host;
            "setup.anicli_import_offered" anicli_import_offered: bool = false, Host;
            "setup.notice_accepted_at" notice_accepted_at: Option<i64> = None, Host;
            "advanced.debug_since" debug_since: Option<i64> = None, Host;
            "ui.host_strings" host_strings: BTreeMap<String, String> = BTreeMap::new(), Host;
            "engine.last_manifest_check" last_manifest_check: Option<i64> = None, Host;
            "updates.last_app_check" last_app_check: Option<i64> = None, Host;
            "catalog.home_cache" home_cache: Value = Value::Null, Host;
            "downloads.queue_paused" queue_paused: bool = false, Host;
            "downloads.last_rescan" last_rescan: Option<i64> = None, Host;
        }
    }
}

fn parse<T: DeserializeOwned>(value: &Value) -> Result<T, &'static str> {
    T::deserialize(value).map_err(|_| "the value has the wrong type")
}

/// Gives a closure in the table its argument type.
fn holds<T>(value: &T, check: impl Fn(&T) -> bool) -> bool {
    check(value)
}

fn is_language(tag: &str) -> bool {
    tag.len() <= 35
        && tag.split('-').all(|part| {
            (1..=8).contains(&part.len()) && part.chars().all(|c| c.is_ascii_alphanumeric())
        })
}

fn is_offered_quality(quality: &QualityPref) -> bool {
    match quality {
        QualityPref::Best | QualityPref::Worst => true,
        QualityPref::Height(height) => [1080, 720, 480, 360].contains(height),
    }
}

fn is_hex_colour(text: &str) -> bool {
    text.strip_prefix('#')
        .is_some_and(|digits| digits.len() == 6 && digits.chars().all(|c| c.is_ascii_hexdigit()))
}

fn is_path(text: &str) -> bool {
    Path::new(text).is_absolute() && !text.contains('\0')
}

fn is_empty_or_path(text: &str) -> bool {
    text.is_empty() || is_path(text)
}

/// No operating system can pass a NUL inside an argument.
fn are_arguments(arguments: &[String]) -> bool {
    arguments.iter().all(|argument| !argument.contains('\0'))
}

fn is_option(argument: &str) -> bool {
    let name = argument
        .strip_prefix("--")
        .or_else(|| argument.strip_prefix('-'));
    !argument.contains('\0') && name.is_some_and(|name| !matches!(name, "" | "{" | "}"))
}

/// A stored list of options that holds another entry too keeps the rest, where a write of it
/// is refused: the row may be of an earlier build.
pub(super) fn readable(key: &str, mut value: Value) -> Value {
    if key == "players.mpv_extra_args"
        && let Value::Array(entries) = &mut value
    {
        let before = entries.len();
        // What is no text at all makes the row unreadable, as for every list.
        entries.retain(|entry| entry.as_str().is_none_or(is_option));
        if entries.len() < before {
            tracing::warn!(key, "a stored entry is left out, it is no option");
        }
    }
    value
}

/// Each entry one option of mpv, as the command line takes it: what is a file to play, or
/// changes how mpv reads what follows, would be left out without a word.
fn are_options(arguments: &[String]) -> bool {
    arguments.iter().all(|argument| is_option(argument))
}

/// A program and its arguments, or nothing at all.
fn is_command(entries: &[String]) -> bool {
    are_arguments(entries) && entries.first().is_none_or(|program| !program.is_empty())
}

fn is_one_word(text: &str) -> bool {
    !text.chars().any(|c| c.is_whitespace() || c.is_control())
}

fn is_empty_or_proxy(text: &str) -> bool {
    text.is_empty()
        || Url::parse(text).is_ok_and(|url| {
            matches!(url.scheme(), "http" | "https" | "socks5")
                && url.host_str().is_some_and(|host| !host.is_empty())
        })
}
