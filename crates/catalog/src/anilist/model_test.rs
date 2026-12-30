// SPDX-License-Identifier: GPL-3.0-or-later

use super::{Date, description, plain_text, start_of};

#[test]
fn a_description_becomes_plain_text() {
    for (from, to) in [
        ("A keeper.", Some("A keeper.")),
        ("One.<br><br>\nTwo.", Some("One.\n\nTwo.")),
        ("One.<BR />Two.", Some("One.\nTwo.")),
        (
            "<i>Tide</i> and <a href=\"x\">lines</a>",
            Some("Tide and lines"),
        ),
        (
            "Tom &amp; Jo&#39;s &quot;light&quot;&#x21;",
            Some("Tom & Jo's \"light\"!"),
        ),
        // What was escaped is text, not markup.
        ("&lt;b&gt;not bold&lt;/b&gt;", Some("<b>not bold</b>")),
        ("1 < 2 > 0 & so on", Some("1 < 2 > 0 & so on")),
        ("&unknown; &", Some("&unknown; &")),
        (
            "<br><br>\n\n(Source: Someone)\n\n\n\n",
            Some("(Source: Someone)"),
        ),
        ("<i></i><br>", None),
        ("", None),
        // A tag that is not closed stays as it is.
        ("see <here", Some("see <here")),
    ] {
        assert_eq!(plain_text(from).as_deref(), to, "{from:?}");
    }
}

#[test]
fn a_date_is_written_as_far_as_it_is_known() {
    for (year, month, day, to) in [
        (Some(2026), Some(4), Some(3), Some("2026-04-03")),
        (Some(2026), Some(4), None, Some("2026-04")),
        (Some(2026), None, Some(3), Some("2026")),
        (None, Some(4), Some(3), None),
    ] {
        assert_eq!(Date { year, month, day }.iso().as_deref(), to);
    }
}

#[test]
fn a_text_is_cut_between_words() {
    for (from, to) in [
        ("Short.", "Short."),
        ("Ten chars.", "Ten chars."),
        ("The keeper, who stays", "The…"),
        ("One two, three", "One two…"),
        // No word ends in time.
        ("Unbreakable", "Unbreakabl…"),
        ("灯台守の長い長い物語そして", "灯台守の長い長い物語…"),
    ] {
        assert_eq!(start_of(from.into(), 10), to, "{from:?}");
    }
}

#[test]
fn a_persons_description_loses_its_markup_and_its_spoilers() {
    for (from, to) in [
        ("__Height:__ 170 cm", Some("Height: 170 cm")),
        ("Before ~!the end!~ after", Some("Before  after")),
        ("Before ~!the end", Some("Before")),
        ("~!All of it!~", None),
        (
            "At [the sea](https://example.org), **far**",
            Some("At the sea, far"),
        ),
        ("A [list] (of things)", Some("A [list] (of things)")),
        ("An open [bracket", Some("An open [bracket")),
    ] {
        assert_eq!(description(from).as_deref(), to, "{from:?}");
    }
}
