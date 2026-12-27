// SPDX-License-Identifier: GPL-3.0-or-later

//! What text loses before it goes into the diagnostics bundle, which is meant to be attached to a
//! public report (docs/10-errors-and-recovery.md, Diagnostics bundle). The log on disk has been
//! through [`crate::redact`] already; this cuts what only its owner may see.

use std::collections::{BTreeSet, HashMap};
use std::sync::{Mutex, PoisonError};

use crate::http::{ALLOWED_HOSTS, BROWSER_HOSTS};
use crate::ids::AnilistId;
use crate::redact::{Marked, Redactor, take_out_marks};

/// What follows one of these is a secret, wherever it stands.
const BEFORE_A_SECRET: [&str; 6] = [
    "Bearer ",
    "token=",
    "password=",
    "sig=",
    "signature=",
    "secret=",
];
/// What a program writes before the name of a server it could not reach.
const BEFORE_A_HOST: [&str; 4] = ["host: ", "resolve host ", "resolve ", "connect to "];
/// Ends of names that are servers. Ends that files have (`sh`, `rs`, `so`, `md`) are not here.
const SERVER_ENDS: [&str; 63] = [
    "ai", "anime", "app", "at", "be", "biz", "buzz", "ca", "cam", "cc", "cfd", "ch", "click",
    "cloud", "club", "cn", "co", "com", "cx", "de", "dev", "es", "eu", "fm", "fr", "fun", "gg",
    "icu", "info", "io", "is", "it", "jp", "kr", "la", "li", "link", "live", "lol", "me", "moe",
    "net", "nl", "nz", "one", "online", "org", "pl", "pro", "ru", "sbs", "site", "space", "st",
    "su", "to", "top", "tv", "uk", "us", "vip", "ws", "xyz",
];
/// Names that end like a server and are Moonreel itself, `storage.io` as a code of its errors.
const OWN_NAMES: [&str; 3] = ["moonreel.app", "localhost", "storage.io"];
/// Where programs and libraries of the system lie. A path below one says nothing about its owner.
const SYSTEM_FOLDERS: [&str; 13] = [
    "/usr/",
    "/bin/",
    "/sbin/",
    "/opt/",
    "/nix/",
    "/snap/",
    "/app/",
    "/var/lib/flatpak/",
    "/dev/null",
    "/proc/",
    "/sys/",
    "/rustc/",
    "/etc/os-release",
];
/// The same below the home folder: where programs are installed, never where anything is kept.
const HOME_PROGRAM_FOLDERS: [&str; 4] = [
    "~/.local/bin/",
    "~/.cargo/",
    "~/.rustup/",
    "~/.nix-profile/",
];

/// The rules of one export, with what is known to be private.
#[derive(Debug, Default)]
pub struct Scrub {
    redactor: Redactor,
    secrets: Vec<String>,
    folders: Vec<String>,
    titles_stay: bool,
    known: Known,
    /// The known titles of shows that have an ID, in small letters.
    titles: HashMap<String, AnilistId>,
    /// The shows in the order this export has met them, which numbers them.
    shows: Mutex<Vec<AnilistId>>,
}

impl Scrub {
    /// `redactor` shortens addresses and the home folder. With `titles_stay` a show title and ID
    /// that a line holds are left in place.
    pub fn new(redactor: Redactor, titles_stay: bool) -> Self {
        Self {
            redactor,
            titles_stay,
            ..Self::default()
        }
    }

    /// A folder of Moonreel's own, as it is on disk. Paths below it stay, unless it is on a
    /// server, whose name would stay with them.
    pub fn keep_folder(&mut self, folder: &str) {
        let folder = self.redactor.redact(folder);
        let folder = folder.trim_end_matches(['/', '\\']);
        let on_a_server = folder.starts_with(r"\\") || folder.starts_with("//");
        if !folder.is_empty() && folder != "~" && !on_a_server {
            // Another program may write a path with either, as Wine does, and a field of the log
            // doubles each "\".
            for form in [folder.to_owned(), as_logged(folder)] {
                self.folders.push(format!("{form}/"));
                self.folders.push(format!("{form}\\"));
            }
        }
    }

    /// Text that must not occur at all.
    pub fn secret(&mut self, secret: &str) {
        if secret.chars().count() >= 3 {
            self.secrets.push(secret.to_owned());
            // The longest first, so that a whole address goes before its parts.
            self.secrets
                .sort_by_key(|secret| std::cmp::Reverse(secret.len()));
        }
    }

    /// A proxy address: its user, its password and its server are secrets.
    pub fn proxy(&mut self, address: &str) {
        let without_scheme = address.split_once("://").map_or(address, |(_, rest)| rest);
        let authority = without_scheme.split('/').next().unwrap_or_default();
        let (user, host) = match authority.rsplit_once('@') {
            Some((user, host)) => (Some(user), host),
            None => (None, authority),
        };
        self.secret(address);
        self.secret(authority);
        if let Some(user) = user {
            self.secret(user);
            for part in user.split(':') {
                self.secret(part);
            }
        }
        let name = host.rsplit_once(':').map_or(host, |(name, _)| name);
        if !is_this_machine(name) {
            self.secret(name);
        }
    }

    /// A search, which never stays.
    pub fn query(&mut self, query: &str) {
        let query = query.trim();
        for form in [query, &as_logged(query)] {
            self.known.add(form, Instead::Query, 2);
            if form.contains(' ') {
                for space in ["+", "%20"] {
                    self.known.add(&form.replace(' ', space), Instead::Query, 2);
                }
            }
        }
    }

    /// A show title, of the show with this ID if it is known which. Call it only when titles
    /// are to go.
    pub fn title(&mut self, title: &str, show: Option<AnilistId>) {
        let title = title.trim();
        let instead = show.map_or(Instead::Title, Instead::Show);
        for form in [title, &as_logged(title)] {
            // A shorter one would take ordinary words with it.
            self.known.add(form, instead, 4);
            if let Some(show) = show {
                self.titles.insert(form.to_lowercase(), show);
            }
        }
    }

    pub fn text(&self, text: &str) -> String {
        let marked = |found: Marked| match found {
            Marked::Title(title) => self
                .titles
                .get(&title.trim().to_lowercase())
                .map_or_else(|| "<title>".into(), |show| self.number(*show)),
            Marked::Show(id) => id
                .parse()
                .map_or_else(|_| "<show>".into(), |id| self.number(AnilistId(id))),
        };
        let marked = (!self.titles_stay).then_some(&marked as &dyn Fn(Marked) -> String);
        let mut text = take_out_marks(text, marked);
        for secret in &self.secrets {
            if text.contains(secret) {
                text = text.replace(secret, "<secret>");
            }
        }
        for before in BEFORE_A_SECRET {
            text = cut_after(&text, before);
        }
        let text = self.redactor.redact(&text);
        let text = hide_hosts(&text);
        let text = self.hide_paths(&text);
        self.known.replace(&text, &|instead| match instead {
            Instead::Query => "<query>".into(),
            Instead::Title => "<title>".into(),
            Instead::Show(show) => self.number(show),
        })
    }

    /// The same for one show all through an export, and nothing that says which it is.
    fn number(&self, show: AnilistId) -> String {
        let mut shows = self.shows.lock().unwrap_or_else(PoisonError::into_inner);
        let at = shows
            .iter()
            .position(|met| *met == show)
            .unwrap_or_else(|| {
                shows.push(show);
                shows.len() - 1
            });
        format!("<show {}>", at + 1)
    }

    fn hide_paths(&self, text: &str) -> String {
        let mut out = String::with_capacity(text.len());
        for line in text.split_inclusive('\n') {
            // A frame of a backtrace names the source file of a build.
            if line.trim_start().starts_with("at ") {
                out.push_str(line);
                continue;
            }
            let (line, end) = match line.strip_suffix('\n') {
                Some(line) => (line, "\n"),
                None => (line, ""),
            };
            self.hide_paths_in(line, &mut out);
            out.push_str(end);
        }
        out
    }

    fn hide_paths_in(&self, line: &str, out: &mut String) {
        let mut copied = 0;
        // Up to here is a folder that stays: no path begins inside it.
        let mut kept = 0;
        let mut before = None;
        for (at, c) in line.char_indices() {
            let previous = before.replace(c);
            // Behind an escape a path begins as it does at the start of a line.
            let opens = previous.filter(|_| !after_an_escape(line, at));
            if at < copied.max(kept) || !starts_a_path(&line[at..], opens) {
                continue;
            }
            if let Some(folder) = self.stays(&line[at..]) {
                kept = at + folder;
                continue;
            }
            let end = match previous {
                Some(quote @ ('"' | '\'' | '`')) => closing(line, at, quote),
                _ => line.len(),
            };
            out.push_str(&line[copied..at]);
            out.push_str(if line[at..].starts_with('~') {
                "~/<path>"
            } else {
                "<path>"
            });
            copied = end;
        }
        out.push_str(&line[copied..]);
    }

    /// How long the folder is for which this path stays.
    fn stays(&self, path: &str) -> Option<usize> {
        SYSTEM_FOLDERS
            .into_iter()
            .chain(HOME_PROGRAM_FOLDERS)
            .chain(self.folders.iter().map(String::as_str))
            .chain(["C:\\Program Files"])
            .find(|folder| path.starts_with(folder))
            .map(str::len)
    }
}

/// As a field of the log has it: as `Debug` writes it, without the quotes around it.
fn as_logged(text: &str) -> String {
    let logged = format!("{text:?}");
    logged[1..logged.len() - 1].to_owned()
}

fn starts_a_path(rest: &str, previous: Option<char>) -> bool {
    let begins = previous.is_none_or(|c| {
        c.is_whitespace()
            || matches!(
                c,
                '=' | '"' | '\'' | '`' | '(' | '[' | '{' | ',' | ';' | ':'
            )
    });
    if !begins {
        return false;
    }
    let mut chars = rest.chars();
    match (chars.next(), chars.next(), chars.next()) {
        (Some('~'), Some('/' | '\\'), _) => true,
        (Some('/'), Some(next), _) => !matches!(next, '/') && !next.is_whitespace(),
        (Some(drive), Some(':'), Some('\\' | '/')) => drive.is_ascii_alphabetic(),
        (Some('\\'), Some('\\'), Some(next)) => !next.is_whitespace(),
        _ => false,
    }
}

/// Where the quote that opened before `from` closes again, or the end of the line. A quote that
/// is escaped, or that a word goes on after, is part of the name.
fn closing(line: &str, from: usize, quote: char) -> usize {
    line[from..]
        .match_indices(quote)
        .map(|(at, _)| from + at)
        .find(|&at| {
            let escapes = line[..at].chars().rev().take_while(|c| *c == '\\').count();
            let goes_on = line[at + quote.len_utf8()..]
                .chars()
                .next()
                .is_some_and(char::is_alphanumeric);
            escapes % 2 == 0 && !goes_on
        })
        .unwrap_or(line.len())
}

/// Replaces the word after each `before`.
fn cut_after(text: &str, before: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(at) = rest.find(before) {
        let start = at + before.len();
        let length = rest[start..]
            .find(|c: char| {
                c.is_whitespace() || matches!(c, '"' | '\'' | '&' | '<' | '>' | ',' | ';')
            })
            .unwrap_or(rest.len() - start);
        out.push_str(&rest[..start]);
        if length > 0 {
            out.push_str("<secret>");
        }
        rest = &rest[start + length..];
    }
    out.push_str(rest);
    out
}

fn is_this_machine(host: &str) -> bool {
    matches!(host, "localhost" | "::1" | "[::1]" | "0.0.0.0") || host.starts_with("127.")
}

/// Whether Moonreel may name this server: its own places, and this machine.
fn is_kept(host: &str) -> bool {
    let host = host.to_ascii_lowercase();
    is_this_machine(&host)
        || OWN_NAMES.contains(&host.as_str())
        || ALLOWED_HOSTS.iter().chain(BROWSER_HOSTS).any(|kept| {
            host.strip_suffix(kept)
                .is_some_and(|before| before.is_empty() || before.ends_with('.'))
        })
}

/// Whether the letter before `at` is the log's escape for a line break, a tab or a carriage
/// return: `n`, `t` or `r` behind an odd number of backslashes. It is no part of the word that
/// follows. A path with backslashes, such as one of Wine, looks the same, so this only ever adds a
/// place to read from.
fn after_an_escape(text: &str, at: usize) -> bool {
    let Some([before @ .., b'n' | b't' | b'r']) = text.as_bytes().get(..at) else {
        return false;
    };
    before
        .iter()
        .rev()
        .take_while(|byte| **byte == b'\\')
        .count()
        % 2
        == 1
}

/// Takes the name of every server but Moonreel's own out of the text: the source and the
/// servers its streams come from are nobody's business, and a public report must not name them.
fn hide_hosts(text: &str) -> String {
    let text = &hide_ipv6(text);
    let mut named = BTreeSet::new();
    for (at, _) in text.match_indices("://") {
        let rest = &text[at + 3..];
        let end = rest
            .find(|c: char| {
                c.is_whitespace()
                    || matches!(
                        c,
                        '/' | '?' | '#' | '"' | '\'' | ')' | ',' | '<' | '>' | '\\'
                    )
            })
            .unwrap_or(rest.len());
        let authority = &rest[..end];
        let host = authority.rsplit('@').next().unwrap_or_default();
        let host = match host.strip_prefix('[') {
            Some(address) => address.split(']').next().unwrap_or_default(),
            None => host.split(':').next().unwrap_or_default(),
        };
        let host = host.trim_end_matches(['.', '…']);
        if !host.is_empty() && !is_kept(host) {
            named.insert(host.to_ascii_lowercase());
        }
    }
    for before in BEFORE_A_HOST {
        for (at, _) in text.match_indices(before) {
            let rest = &text[at + before.len()..];
            let host: String = rest.chars().take_while(|c| is_of_a_name(*c)).collect();
            let host = host.trim_matches(['.', '-']);
            if host.contains('.') && !is_kept(host) {
                named.insert(host.to_ascii_lowercase());
            }
        }
    }

    let mut out = String::with_capacity(text.len());
    let mut copied = 0;
    let mut start = None;
    // One pass over every run of characters that a name can be made of.
    for (at, c) in text.char_indices().chain([(text.len(), ' ')]) {
        if is_of_a_name(c) {
            start.get_or_insert(at);
            continue;
        }
        let Some(from) = start.take() else {
            continue;
        };
        let run = &text[from..at];
        let name = run.trim_matches(['.', '-']);
        let from = from + (run.len() - run.trim_start_matches(['.', '-']).len());
        let end = from + name.len();
        let lower = name.to_ascii_lowercase();
        let after_an_address = text[..from].ends_with("://") || text[..from].ends_with('@');
        let in_a_path = !after_an_address
            && (text[..from].ends_with('/') && !text[..from].ends_with("//")
                || text[..from].ends_with('\\'));
        let joined = c == '_' || text[..from].ends_with('_');
        let hidden = |name: &str, in_a_path: bool| {
            let looks = is_server_name(name) || is_address(name);
            (named.contains(name) || !in_a_path && !joined && looks) && !is_kept(name)
        };
        let behind_an_escape =
            || after_an_escape(text, from + 1) && lower.get(1..).is_some_and(|n| hidden(n, false));
        let found = if hidden(&lower, in_a_path) {
            Some(from)
        } else {
            behind_an_escape().then_some(from + 1)
        };
        if let Some(from) = found {
            out.push_str(&text[copied..from]);
            out.push_str("<host>");
            copied = end;
        }
    }
    out.push_str(&text[copied..]);
    out
}

/// An IPv6 address is made of other characters than a name, and stands outside an address too:
/// "Failed to connect to 2606:4700::1 port 443".
fn hide_ipv6(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut copied = 0;
    let mut start = None;
    for (at, c) in text.char_indices().chain([(text.len(), ' ')]) {
        if c.is_ascii_hexdigit() || matches!(c, ':' | '.') {
            start.get_or_insert(at);
            continue;
        }
        let Some(from) = start.take() else {
            continue;
        };
        // What the sentence around it adds: "to ::ffff:1.2.3.4: refused".
        let mut address = text[from..at].trim_end_matches('.');
        if address.ends_with(':') && (!address.ends_with("::") || address.ends_with(":::")) {
            address = &address[..address.len() - 1];
        }
        let mut from = from;
        if address.starts_with(':') && !address.starts_with("::") {
            address = &address[1..];
            from += 1;
        }
        let joins = |c: char| c.is_alphanumeric() || c == '_';
        let goes_on = |at: usize| !after_an_escape(text, at) && text[..at].ends_with(joins);
        // The run has also taken the end of a word before it: "source:2606:4700::1".
        if goes_on(from)
            && let Some(colon) = first_single_colon(address)
        {
            address = &address[colon + 1..];
            from += colon + 1;
        }
        let end = from + address.len();
        // Without a digit it is two words of a program: "add::be".
        if address.contains(|c: char| c.is_ascii_digit())
            && !goes_on(from)
            && !text[end..].starts_with(joins)
            && address
                .parse::<std::net::Ipv6Addr>()
                .is_ok_and(|address| !address.is_loopback() && !address.is_unspecified())
        {
            out.push_str(&text[copied..from]);
            out.push_str("<host>");
            copied = end;
        }
    }
    out.push_str(&text[copied..]);
    out
}

/// Where the first colon stands that is not one of a pair.
fn first_single_colon(run: &str) -> Option<usize> {
    let is_colon = |at: usize| run.as_bytes().get(at) == Some(&b':');
    (0..run.len())
        .find(|&at| is_colon(at) && !is_colon(at + 1) && !at.checked_sub(1).is_some_and(is_colon))
}

fn is_of_a_name(c: char) -> bool {
    c.is_ascii_alphanumeric() || matches!(c, '.' | '-')
}

fn is_server_name(name: &str) -> bool {
    let Some((before, end)) = name.rsplit_once('.') else {
        return false;
    };
    SERVER_ENDS.contains(&end) && before.split('.').all(|label| !label.is_empty())
}

fn is_address(name: &str) -> bool {
    name.parse::<std::net::Ipv4Addr>().is_ok()
}

/// What takes the place of words that are known to be private.
#[derive(Debug, Clone, Copy)]
enum Instead {
    Query,
    Title,
    Show(AnilistId),
}

/// Words that are known to be private, found by their first word so that thousands of titles
/// cost no more than one.
#[derive(Debug, Default)]
struct Known {
    by_word: HashMap<String, Vec<Words>>,
}

#[derive(Debug)]
struct Words {
    /// Where the first word starts in them.
    offset: usize,
    text: String,
    instead: Instead,
}

impl Known {
    fn add(&mut self, text: &str, instead: Instead, shortest: usize) {
        if text.chars().count() < shortest {
            return;
        }
        let Some(offset) = text.find(char::is_alphanumeric) else {
            return;
        };
        let word: String = text[offset..]
            .chars()
            .take_while(|c| c.is_alphanumeric())
            .collect();
        let entries = self.by_word.entry(word.to_ascii_lowercase()).or_default();
        entries.push(Words {
            offset,
            text: text.to_owned(),
            instead,
        });
        // The longest first: "Show 2" before "Show".
        entries.sort_by_key(|words| std::cmp::Reverse(words.text.len()));
    }

    /// A capital is not another word, as far as ASCII goes.
    fn replace(&self, text: &str, with: &dyn Fn(Instead) -> String) -> String {
        if self.by_word.is_empty() {
            return text.to_owned();
        }
        let mut out = String::with_capacity(text.len());
        let mut copied = 0;
        let mut start = None;
        for (at, c) in text.char_indices().chain([(text.len(), ' ')]) {
            if c.is_alphanumeric() {
                start.get_or_insert(at);
                continue;
            }
            let Some(from) = start.take() else {
                continue;
            };
            // Also as it reads behind an escape: "\nFrieren".
            let behind = after_an_escape(text, from + 1).then_some(from + 1);
            let found = [Some(from), behind].into_iter().flatten().find_map(|from| {
                let word = text[from..at].to_ascii_lowercase();
                self.by_word.get(&word)?.iter().find_map(|words| {
                    let begin = from.checked_sub(words.offset)?;
                    let end = begin + words.text.len();
                    let there = text.get(begin..end)?;
                    (begin >= copied
                        && there.eq_ignore_ascii_case(&words.text)
                        && stands_alone(text, begin, end))
                    .then_some((begin, end, words.instead))
                })
            });
            if let Some((begin, end, instead)) = found {
                out.push_str(&text[copied..begin]);
                out.push_str(&with(instead));
                copied = end;
            }
        }
        out.push_str(&text[copied..]);
        out
    }
}

/// Whether the words from `begin` to `end` are not part of a longer word.
fn stands_alone(text: &str, begin: usize, end: usize) -> bool {
    let words = &text[begin..end];
    let joined = |outside: Option<char>, inside: Option<char>| {
        outside.is_some_and(char::is_alphanumeric) && inside.is_some_and(char::is_alphanumeric)
    };
    (after_an_escape(text, begin)
        || !joined(text[..begin].chars().next_back(), words.chars().next()))
        && !joined(text[end..].chars().next(), words.chars().next_back())
}
