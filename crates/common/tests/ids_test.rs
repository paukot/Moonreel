// SPDX-License-Identifier: GPL-3.0-or-later

use moonreel_common::ids::{EpisodeNumber, QualityPref};

#[test]
fn episodes_sort_by_number_and_text_goes_last() {
    let mut episodes = ["10", "special", "2", "12.5", "NaN", "12"]
        .map(|text| EpisodeNumber(text.into()))
        .to_vec();
    episodes.sort_by(|a, b| a.sort_value().total_cmp(&b.sort_value()));

    let sorted: Vec<_> = episodes.iter().map(|episode| episode.0.as_str()).collect();
    assert_eq!(sorted, ["2", "10", "12", "12.5", "special", "NaN"]);
}

#[test]
fn a_quality_is_written_as_text() {
    for text in ["best", "worst", "1080"] {
        let json = format!("\"{text}\"");
        let quality: QualityPref = serde_json::from_str(&json).unwrap();
        assert_eq!(serde_json::to_string(&quality).unwrap(), json);
    }
    assert!(serde_json::from_str::<QualityPref>("\"good\"").is_err());
}
