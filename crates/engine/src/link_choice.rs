// SPDX-License-Identifier: GPL-3.0-or-later

//! Which link is played: the rule of ani-cli's `select_quality`, the same in both engine
//! modes (docs/04-engine-ani-cli.md, Choosing a link).

use std::cmp::Reverse;

use moonreel_common::ids::{QualityPref, StreamLink};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LinkChoice<'a> {
    pub link: &'a StreamLink,
    /// The wanted quality is not there, so this is the best one.
    pub quality_fallback: bool,
}

/// Highest quality first, `default` and the like last, otherwise in the given order.
pub fn sort(links: &mut [StreamLink]) {
    links.sort_by_key(|link| Reverse(height(&link.quality)));
}

/// `links` are sorted by [`sort`]. None only when there are none.
pub fn choose(links: &[StreamLink], wanted: QualityPref) -> Option<LinkChoice<'_>> {
    let best = links.first()?;
    let matching = match wanted {
        QualityPref::Best => Some(best),
        QualityPref::Worst => links
            .iter()
            .rfind(|link| matches!(digits(&link.quality).len(), 3 | 4)),
        QualityPref::Height(wanted) => {
            let wanted = wanted.to_string();
            links.iter().find(|link| link.quality.starts_with(&wanted))
        }
    };
    let link = matching.unwrap_or(best);
    let with_subtitle = || {
        links
            .iter()
            .find(|other| other.quality == link.quality && other.subtitle_url.is_some())
    };
    Some(LinkChoice {
        link: match link.subtitle_url {
            Some(_) => link,
            None => with_subtitle().unwrap_or(link),
        },
        quality_fallback: matching.is_none(),
    })
}

/// The qualities to offer, best first, each once.
pub fn qualities(links: &[StreamLink]) -> Vec<&str> {
    let mut qualities: Vec<&str> = Vec::new();
    for link in links {
        if !qualities.contains(&link.quality.as_str()) {
            qualities.push(&link.quality);
        }
    }
    qualities
}

fn digits(quality: &str) -> &str {
    let end = quality
        .find(|c: char| !c.is_ascii_digit())
        .unwrap_or(quality.len());
    &quality[..end]
}

/// None sorts below every number.
fn height(quality: &str) -> Option<u32> {
    digits(quality).parse().ok()
}
