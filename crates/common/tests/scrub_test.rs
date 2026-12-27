// SPDX-License-Identifier: GPL-3.0-or-later

use std::path::Path;

use moonreel_common::ids::AnilistId;
use moonreel_common::redact::{Redactor, mark_query, mark_show, mark_title};
use moonreel_common::scrub::Scrub;

fn scrub(titles_stay: bool) -> Scrub {
    Scrub::new(Redactor::new(Some(Path::new("/home/al"))), titles_stay)
}

fn table(scrub: &Scrub, rows: &[(&str, &str)]) {
    for (line, expected) in rows {
        assert_eq!(scrub.text(line), *expected, "{line}");
    }
}

#[test]
fn a_marked_search_goes_and_a_marked_title_goes_or_stays() {
    let line = format!(
        "args=[\"{}\", \"{}\"]",
        mark_query("one piece"),
        mark_title("Frieren")
    );
    assert_eq!(scrub(false).text(&line), "args=[\"<query>\", \"<title>\"]");
    assert_eq!(scrub(true).text(&line), "args=[\"<query>\", \"Frieren\"]");
    // A line that was cut off inside a mark.
    assert_eq!(
        scrub(false).text("x ⟨query:one pie\nnext ⟨other⟩"),
        "x <query>\nnext ⟨other⟩"
    );
}

#[test]
fn servers_that_are_not_moonreels_are_not_named() {
    table(
        &scrub(false),
        &[
            (
                "GET https://cdn.streamy.to/v/a.m3u8?x=1 now",
                "GET https://<host>/v/… now",
            ),
            (
                "curl: (6) Could not resolve host: media.intra.lan",
                "curl: (6) Could not resolve host: <host>",
            ),
            (
                "curl: (7) Failed to connect to edge.streamy.to port 443",
                "curl: (7) Failed to connect to <host> port 443",
            ),
            ("refused by api.sourceplace.to.", "refused by <host>."),
            ("Referer: streamy.xyz", "Referer: <host>"),
            ("peer 203.0.113.9:443 reset", "peer <host>:443 reset"),
            // What stays: Moonreel's own places, this machine, files and names of programs.
            (
                "https://graphql.anilist.co and https://api.github.com/x",
                "https://graphql.anilist.co and https://api.github.com/x",
            ),
            (
                "proxy at 127.0.0.1:8080, app dev.moonreel.client",
                "proxy at 127.0.0.1:8080, app dev.moonreel.client",
            ),
            (
                "moonreel_tools::process ran ani-cli.sh, wrote moonreel.db and a.mkv",
                "moonreel_tools::process ran ani-cli.sh, wrote moonreel.db and a.mkv",
            ),
            (
                "ani-cli 5.2.4, yt-dlp 2026.10.09",
                "ani-cli 5.2.4, yt-dlp 2026.10.09",
            ),
            (
                "name org.freedesktop.portal.Desktop",
                "name org.freedesktop.portal.Desktop",
            ),
        ],
    );
    // A name seen in an address is hidden wherever it stands, whatever it ends in.
    assert_eq!(
        scrub(false).text("https://files.intra.lan/a\nno route to files.intra.lan\n"),
        "https://<host>/a\nno route to <host>\n"
    );
}

#[test]
fn paths_stay_only_below_the_system_and_moonreel() {
    let mut scrub = scrub(false);
    scrub.keep_folder("/home/al/.local/share/dev.moonreel.client");
    table(
        &scrub,
        &[
            ("program=/usr/bin/mpv", "program=/usr/bin/mpv"),
            (
                "program=/home/al/.local/bin/yt-dlp",
                "program=~/.local/bin/yt-dlp",
            ),
            (
                "open /home/al/.local/share/dev.moonreel.client/engine",
                "open ~/.local/share/dev.moonreel.client/engine",
            ),
            (
                "path=/run/media/bob/Stick/Frieren (2023)/e 1.mkv",
                "path=<path>",
            ),
            (
                "path=\"/mnt/My \\\"Shows\\\"/x\" reason=gone",
                "path=\"<path>\" reason=gone",
            ),
            (
                "cannot replace '/srv/Tom's films/a.mkv': busy",
                "cannot replace '<path>': busy",
            ),
            ("saved to /home/al/Videos/Moonreel/x", "saved to ~/<path>"),
            ("ffprobe file:/data/x.mkv", "ffprobe file:<path>"),
            ("at D:\\Anime\\ep.mkv", "at D:\\Anime\\ep.mkv"),
            ("folder D:\\Anime\\ep.mkv", "folder <path>"),
            ("sub/dub and 1/2", "sub/dub and 1/2"),
        ],
    );
}

#[test]
fn moonreels_folders_stay_as_windows_writes_them() {
    let home = Path::new(r"C:\Users\al");
    let mut scrub = Scrub::new(Redactor::new(Some(home)), false);
    scrub.keep_folder(r"C:\Users\al\AppData\Roaming\dev.moonreel.client");
    // Outside the home folder, where the drive stays in front of the path.
    scrub.keep_folder(r"D:\Moonreel\data");
    // Names a server, and mostly the user as well.
    scrub.keep_folder(r"\\fs01\home$\pat\dev.moonreel.client");
    table(
        &scrub,
        &[
            (
                r#"program=C:\Users\al\AppData\Roaming\dev.moonreel.client\sh.exe args=["-c"]"#,
                r#"program=~\AppData\Roaming\dev.moonreel.client\sh.exe args=["-c"]"#,
            ),
            // As "Debug" writes it, with every "\" doubled.
            (
                r#"folder="C:\\Users\\al\\AppData\\Roaming\\dev.moonreel.client\\engine" n=1"#,
                r#"folder="~\\AppData\\Roaming\\dev.moonreel.client\\engine" n=1"#,
            ),
            (
                r#"file="D:\\Moonreel\\data\\moonreel.db" busy"#,
                r#"file="D:\\Moonreel\\data\\moonreel.db" busy"#,
            ),
            (
                r"open D:\Moonreel\data/moonreel.db",
                r"open D:\Moonreel\data/moonreel.db",
            ),
            (
                r"program=\\fs01\home$\pat\dev.moonreel.client\sh.exe",
                "program=<path>",
            ),
            (
                r#"file="\\\\fs01\\home$\\pat\\dev.moonreel.client\\a" busy"#,
                r#"file="<path>" busy"#,
            ),
            // A folder beside one of them is not inside it.
            (
                r"open C:\Users\al\AppData\Roaming\dev.moonreel.client.old\a",
                "open ~/<path>",
            ),
            (
                r#"file="D:\\Moonreel\\database\\a" busy"#,
                r#"file="<path>" busy"#,
            ),
        ],
    );
}

#[test]
fn secrets_go_wherever_they_stand() {
    let mut scrub = scrub(false);
    scrub.proxy("socks5://pat:hunter22@proxy.corp.lan:1080");
    let text = scrub.text(
        "all_proxy=socks5://pat:hunter22@proxy.corp.lan:1080 user pat pass hunter22 \
         via proxy.corp.lan Authorization: Bearer abc.def token=xyz9 sig=12ab&n=1",
    );
    for secret in ["hunter22", "pat", "corp", "abc.def", "xyz9", "12ab"] {
        assert!(!text.contains(secret), "{secret} in {text}");
    }
}

#[test]
fn known_searches_and_titles_go() {
    let mut scrub = scrub(false);
    scrub.query("one piece");
    scrub.title("Frieren: Beyond Journey's End", Some(AnilistId(154_587)));
    scrub.title("86", Some(AnilistId(116_589)));
    scrub.title("Say \"Hi\"", None);
    table(
        &scrub,
        &[
            (
                "searched One Piece and one+piece",
                "searched <query> and <query>",
            ),
            ("the money, someone pieced", "the money, someone pieced"),
            (
                "no file for frieren: beyond journey's end - 01",
                "no file for <show 1> - 01",
            ),
            // Too short to take out of a sentence.
            ("exit 86", "exit 86"),
            ("title=\"Say \\\"Hi\\\"\"", "title=\"<title>\""),
        ],
    );

    // A field of the log holds the text as `Debug` writes it: an apostrophe stays as it is, and
    // a combining character does not.
    for title in ["Rock 'n' \"Roll\" Show", "ดาบพิฆาตอสูร"] {
        scrub.title(title, None);
        assert_eq!(
            scrub.text(&format!("detail={title:?}")),
            "detail=\"<title>\""
        );
    }
    // A search is held the same way.
    let search = r#"Say "cheese" \ smile"#;
    scrub.query(search);
    assert_eq!(
        scrub.text(&format!("detail={search:?}")),
        "detail=\"<query>\""
    );
}

#[test]
fn a_show_is_a_number_of_the_export_and_never_its_id() {
    let line = |id, title| {
        format!(
            "show={} title={}",
            mark_show(AnilistId(id)),
            mark_title(title)
        )
    };
    let mut removed = scrub(false);
    removed.title("Frieren", Some(AnilistId(154_587)));
    removed.title("Mob Psycho 100", Some(AnilistId(21507)));

    // The same show has the same number, however a line names it.
    assert_eq!(
        removed.text(&line(154_587, "frieren")),
        "show=<show 1> title=<show 1>"
    );
    assert_eq!(
        removed.text(&line(21507, "Nobody")),
        "show=<show 2> title=<title>"
    );
    assert_eq!(
        removed.text("Frieren and Mob Psycho 100"),
        "<show 1> and <show 2>"
    );
    assert_eq!(
        scrub(true).text(&line(154_587, "Frieren")),
        "show=154587 title=Frieren"
    );
}

/// Every code of an error is Moonreel's own word, whatever it ends in.
#[test]
fn no_error_code_is_taken_for_a_server() {
    let file = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../src/locales/en/errors.json"
    );
    let text = std::fs::read_to_string(file).unwrap();
    let modules: serde_json::Value = serde_json::from_str(&text).unwrap();
    let scrub = scrub(false);
    let mut codes = 0;
    for (module, names) in modules.as_object().unwrap() {
        for name in names.as_object().unwrap().keys() {
            let code = format!("{module}.{name}");
            let line = format!("code={code} failed with {code}");
            assert_eq!(scrub.text(&line), line, "{code}");
            codes += 1;
        }
    }
    assert!(codes > 50, "{codes}");
}

#[test]
fn an_ipv6_address_goes_wherever_it_stands() {
    table(
        &scrub(false),
        &[
            (
                "Failed to connect to 2606:4700::6810:84e5 port 443",
                "Failed to connect to <host> port 443",
            ),
            (
                "peer [2a00:1450:4001::200e]:443 closed",
                "peer [<host>]:443 closed",
            ),
            ("to 2001:db8:1:2:3:4:5:6: refused", "to <host>: refused"),
            // Directly behind a word, whose end reads like a part of an address.
            ("source:2606:4700::1111 x", "source:<host> x"),
            ("ipv6:2606:4700::1111", "ipv6:<host>"),
            ("code:2606:4700:0:1:2:3:4:5", "code:<host>"),
            ("2606:4700::: refused", "<host>: refused"),
            (
                "addr:fe80::1%wlan0 and ::ffff:93.184.216.34.",
                "addr:<host>%wlan0 and <host>.",
            ),
            // This machine, and what only looks alike.
            ("on ::1 and :: at 12:34:56", "on ::1 and :: at 12:34:56"),
            (
                "std::io and add::be in moonreel_engine::service::run",
                "std::io and add::be in moonreel_engine::service::run",
            ),
        ],
    );
}

/// A field of the log holds a line break, a tab and a carriage return as a backslash and a
/// letter, which is no part of the word that follows.
#[test]
fn what_follows_an_escaped_line_break_is_found() {
    let mut scrub = scrub(false);
    scrub.query("one piece");
    scrub.title("Frieren", None);
    let field = |before: char, rest: &str| format!("detail={:?}", format!("bad{before}{rest}"));
    // A path takes the rest of its line, the closing quote with it.
    let cut = |before: char, path: &str| field(before, path).trim_end_matches('"').to_owned();
    let mut kept = Vec::new();
    for before in ['\n', '\t', '\r'] {
        for (rest, expected) in [
            ("Frieren", "<title>"),
            ("one piece", "<query>"),
            ("2606:4700::1111", "<host>"),
            ("2001:db8:1:2:3:4:5:6", "<host>"),
            ("93.184.216.34", "<host>"),
            ("video.example.com", "<host>"),
        ] {
            let out = scrub.text(&field(before, rest));
            if out != field(before, expected) {
                kept.push(out);
            }
        }
        for (path, expected) in [
            ("/mnt/stick/Private/run.sh", "<path>"),
            ("/home/al/Private/run.sh", "~/<path>"),
        ] {
            let out = scrub.text(&field(before, path));
            if out != cut(before, expected) {
                kept.push(out);
            }
        }
    }
    assert_eq!(kept, Vec::<String>::new());
}

/// A message that is not escaped has Windows paths as they are, `\n` and `\t` among them.
#[test]
fn a_windows_path_is_read_as_it_is_written() {
    let mut scrub = scrub(false);
    scrub.title("Naruto", None);
    scrub.title("Toradora", None);
    table(
        &scrub,
        &[
            (
                r"C:\Program Files\new\tools\run.exe",
                r"C:\Program Files\new\tools\run.exe",
            ),
            (
                r"C:\Program Files\naruto\toradora",
                r"C:\Program Files\<title>\<title>",
            ),
            (r"no file D:\new\tools\naruto.mkv", "no file <path>"),
        ],
    );
}
