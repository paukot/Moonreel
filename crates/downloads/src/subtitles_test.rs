// SPDX-License-Identifier: GPL-3.0-or-later

use super::{Kind, Subtitles};

const VTT: &str = "WEBVTT\n\n00:01.000 --> 00:02.000 line:0\nHéllo\n";
const SRT: &str = "1\r\n00:00:01,000 --> 00:00:02,000\r\nHéllo\r\n";
const ASS: &str = "[Script Info]\n\n[Events]\nDialogue: 0,0:00:01.00,0:00:02.00,D,,0,0,0,,Héllo\n";

fn wide(text: &str, mark: [u8; 2], to: fn(u16) -> [u8; 2]) -> Vec<u8> {
    let units = text.encode_utf16().flat_map(to);
    mark.into_iter().chain(units).collect()
}

#[test]
fn subtitles_are_told_by_what_they_hold() {
    for (text, kind) in [(VTT, Kind::Vtt), (SRT, Kind::Srt), (ASS, Kind::Ass)] {
        let latin: Vec<u8> = text.chars().map(|c| u8::try_from(c).unwrap()).collect();
        for bytes in [
            text.as_bytes().to_vec(),
            [b"\xEF\xBB\xBF", text.as_bytes()].concat(),
            wide(text, [0xFF, 0xFE], u16::to_le_bytes),
            wide(text, [0xFE, 0xFF], u16::to_be_bytes),
            latin,
        ] {
            let read = Subtitles::read(&bytes).unwrap();
            assert_eq!((read.kind, read.text.as_str()), (kind, text));
        }
    }
}

#[test]
fn what_has_no_line_to_show_is_none() {
    for bytes in [
        "".as_bytes(),
        b"WEBVTT\n",
        b"WEBVTT\n\nNOTE nothing",
        b"[Script Info]\nTitle: none",
        b"<!DOCTYPE html>\n<!-- 12:30 -->\n<html>",
        b"#EXTM3U\n#EXTINF:6,\na.vtt",
        b"\x00\x01\x02\xFF",
    ] {
        assert_eq!(Subtitles::read(bytes), None, "{bytes:?}");
    }
}
