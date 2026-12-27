// SPDX-License-Identifier: GPL-3.0-or-later

use std::fmt;

/// A program's version as numbers. Not semver: "2024.01.01" and "0.41" are versions too.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Version(pub u32, pub u32, pub u32);

impl Version {
    /// The first version number in the first line of `--version` output.
    pub fn find(output: &str) -> Option<Self> {
        output
            .lines()
            .next()?
            .split_whitespace()
            .find_map(Self::from_word)
    }

    fn from_word(word: &str) -> Option<Self> {
        // mpv writes "v0.42.0", and ffmpeg as built from its source "n9.1".
        let word = word.strip_prefix(['v', 'n']).unwrap_or(word);
        let end = word
            .find(|c: char| !c.is_ascii_digit() && c != '.')
            .unwrap_or(word.len());
        let mut numbers = word[..end].split('.').map(str::parse::<u32>);
        let major = numbers.next()?.ok()?;
        // A lone number is a year or a build number, not a version.
        let minor = numbers.next()?.ok()?;
        let patch = numbers.next().and_then(Result::ok).unwrap_or(0);
        Some(Self(major, minor, patch))
    }
}

impl fmt::Display for Version {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}.{}.{}", self.0, self.1, self.2)
    }
}
