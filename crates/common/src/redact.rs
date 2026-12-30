// SPDX-License-Identifier: GPL-3.0-or-later

//! Removes from a log line what must never be written down (docs/10-errors-and-recovery.md,
//! Logs): the rest of a URL after its first path segment, credentials in a URL, and the
//! home folder. At `debug` a search and a show title are written, and the ID of a show also
//! above it, marked, so that a log that is passed on can lose them again.

use std::path::Path;

use crate::ids::AnilistId;

const QUERY_MARK: &str = "⟨query:";
const TITLE_MARK: &str = "⟨title:";
const SHOW_MARK: &str = "⟨show:";
const MARK_END: char = '⟩';

/// A search as a log line at `debug` holds it.
pub fn mark_query(value: &str) -> String {
    marked(QUERY_MARK, value)
}

/// A show title as a log line at `debug` holds it.
pub fn mark_title(value: &str) -> String {
    marked(TITLE_MARK, value)
}

/// The ID of a show as a log line holds it: it says which one as well as the title does.
pub fn mark_show(id: AnilistId) -> String {
    marked(SHOW_MARK, &id.0.to_string())
}

/// The value loses the characters of the marks, so that it cannot end its own.
fn marked(mark: &str, value: &str) -> String {
    let value: String = value
        .chars()
        .filter(|c| !matches!(*c, '⟨' | MARK_END))
        .collect();
    format!("{mark}{value}{MARK_END}")
}

/// A marked value of a line that may stay, and what it is.
#[derive(Debug, Clone, Copy)]
pub enum Marked<'a> {
    Title(&'a str),
    /// The AniList ID of a show.
    Show(&'a str),
}

/// Takes the marks of a line out. A search always goes. A title and a show stay as they are
/// without `instead`, and become what it says with it. A mark that a cut line left open takes
/// the rest of its line.
pub fn take_out_marks(text: &str, instead: Option<&dyn Fn(Marked) -> String>) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(at) = rest.find('⟨') {
        let (before, mark) = rest.split_at(at);
        out.push_str(before);
        let kinds = [QUERY_MARK, TITLE_MARK, SHOW_MARK];
        let Some(kind) = kinds.into_iter().find(|kind| mark.starts_with(kind)) else {
            out.push('⟨');
            rest = &mark['⟨'.len_utf8()..];
            continue;
        };
        let value = &mark[kind.len()..];
        let end = value.find([MARK_END, '\n']);
        let value = &value[..end.unwrap_or(value.len())];
        let replaced = match (kind, instead) {
            (QUERY_MARK, _) => "<query>".into(),
            (_, None) => value.to_owned(),
            (TITLE_MARK, Some(instead)) => instead(Marked::Title(value)),
            (_, Some(instead)) => instead(Marked::Show(value)),
        };
        out.push_str(&replaced);
        rest = &mark[kind.len() + value.len()..];
        rest = rest.strip_prefix(MARK_END).unwrap_or(rest);
    }
    out.push_str(rest);
    out
}

/// Replaces `words` where they stand on their own, as they are or as an address writes them.
/// A single character is left alone: it names nothing.
pub fn hide_words(text: &str, words: &str, with: &str) -> String {
    let words = words.trim();
    if words.chars().count() < 2 {
        return text.to_owned();
    }
    let mut text = replace_alone(text, words, with);
    if words.contains(' ') {
        for space in ["+", "%20"] {
            text = replace_alone(&text, &words.replace(' ', space), with);
        }
    }
    text
}

/// Replaces `words`, but not inside a longer word.
fn replace_alone(text: &str, words: &str, with: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut copied = 0;
    for (at, _) in text.match_indices(words) {
        let end = at + words.len();
        let joins_before = text[..at]
            .chars()
            .next_back()
            .is_some_and(char::is_alphanumeric);
        let joins_after = text[end..]
            .chars()
            .next()
            .is_some_and(char::is_alphanumeric);
        if !joins_before && !joins_after {
            out.push_str(&text[copied..at]);
            out.push_str(with);
            copied = end;
        }
    }
    out.push_str(&text[copied..]);
    out
}

#[derive(Debug, Clone, Default)]
pub struct Redactor {
    /// The home folder as it can appear in a line, longest form first.
    home: Vec<String>,
}

impl Redactor {
    pub fn new(home: Option<&Path>) -> Self {
        let home = home
            .map(|path| path.to_string_lossy())
            .map(|path| path.trim_end_matches(['/', '\\']).to_owned())
            .filter(|path| !path.is_empty());
        let mut forms = Vec::new();
        if let Some(path) = home {
            // `{:?}` doubles a backslash, which a name may hold here too.
            let escaped = path.replace('\\', "\\\\");
            if escaped != path {
                forms.push(escaped);
            }
            forms.push(path);
        }
        Self { home: forms }
    }

    pub fn redact(&self, line: &str) -> String {
        let mut line = hide_secrets(&shorten_urls(line));
        for home in &self.home {
            line = replace_folder(&line, home);
        }
        line
    }
}

/// Replaces `folder` with `~`, but not inside a longer name: `/home/al` is not `/home/alice`.
fn replace_folder(line: &str, folder: &str) -> String {
    let mut out = String::with_capacity(line.len());
    let mut rest = line;
    while let Some(at) = rest.find(folder) {
        let after = &rest[at + folder.len()..];
        let ends_here = !after
            .chars()
            .next()
            .is_some_and(|next| next.is_alphanumeric() || matches!(next, '_' | '-' | '.'));
        out.push_str(&rest[..at]);
        out.push_str(if ends_here { "~" } else { folder });
        rest = after;
    }
    out.push_str(rest);
    out
}

/// What stands before a secret of a sign-in, in a request, an answer or a form.
const SECRET_NAMES: [&str; 5] = [
    "Bearer",
    "access_token",
    "refresh_token",
    "code_verifier",
    "client_id",
];
/// Every JSON Web Token begins like this.
const TOKEN_START: &str = "eyJ";
/// A shorter word is no token, but a word such as `Bearer error`.
const SHORTEST_SECRET: usize = 8;

/// No code logs a token or a client ID on purpose. This is for the text of an error that a
/// service wrote.
fn hide_secrets(line: &str) -> String {
    let mut out = String::with_capacity(line.len());
    let mut rest = line;
    while let Some((at, begins)) = next_secret(rest) {
        let secret = &rest[begins..];
        let ends = secret
            .find(|c: char| !(c.is_ascii_alphanumeric() || "._~+/=-".contains(c)))
            .unwrap_or(secret.len());
        // What only begins like one stays, and the search goes on behind it.
        let (kept, instead) = if ends < SHORTEST_SECRET {
            (at + 1, "")
        } else {
            (begins, "<secret>")
        };
        out.push_str(&rest[..kept]);
        out.push_str(instead);
        rest = if instead.is_empty() {
            &rest[kept..]
        } else {
            &secret[ends..]
        };
    }
    out.push_str(rest);
    out
}

/// Where the name of the next secret begins, and the secret itself.
fn next_secret(text: &str) -> Option<(usize, usize)> {
    let named = SECRET_NAMES.iter().flat_map(|name| {
        text.match_indices(name).filter_map(|(at, name)| {
            let after = &text[at + name.len()..];
            let secret = after.trim_start_matches(['"', '\\', '\'', ':', '=', ' ']);
            let between = after.len() - secret.len();
            (between > 0).then_some((at, at + name.len() + between))
        })
    });
    let bare = text.match_indices(TOKEN_START).map(|(at, _)| (at, at));
    named.chain(bare).min()
}

/// Cuts every URL to scheme, host and first path segment.
fn shorten_urls(line: &str) -> String {
    let mut out = String::with_capacity(line.len());
    let mut rest = line;
    while let Some(colon) = rest.find("://") {
        let (before, from_colon) = rest.split_at(colon);
        let address = &from_colon[3..];
        // Only characters that never stand unescaped in a URL end it. Cutting too much is
        // harmless; stopping early would leave the tail of a signed address in the log.
        let end = address
            .find(|c: char| c.is_whitespace() || matches!(c, '"' | '<' | '>' | '`'))
            .unwrap_or(address.len());
        let (address, after) = address.split_at(end);

        out.push_str(before);
        out.push_str("://");
        out.push_str(&shorten_address(address));
        rest = after;
    }
    out.push_str(rest);
    out
}

fn shorten_address(address: &str) -> String {
    let host_end = address.find(['/', '?', '#']).unwrap_or(address.len());
    let (authority, tail) = address.split_at(host_end);
    let host = authority.rsplit('@').next().unwrap_or(authority);

    let mut short = host.to_owned();
    let mut hidden = tail;
    if let Some(path) = tail.strip_prefix('/') {
        let segment_end = path.find(['/', '?', '#']).unwrap_or(path.len());
        short.push('/');
        short.push_str(&path[..segment_end]);
        hidden = &path[segment_end..];
    }
    if !matches!(hidden, "" | "/") {
        short.push_str("/…");
    }
    short
}
