// SPDX-License-Identifier: GPL-3.0-or-later

use std::path::Path;

use super::entry;

#[test]
fn the_entry_takes_the_links_and_starts_the_image() {
    let entry = entry(Path::new("/home/ann/My Apps/Moonreel.AppImage")).unwrap();

    assert!(entry.contains("\nMimeType=x-scheme-handler/moonreel;\n"));
    assert!(entry.contains("\nExec=\"/home/ann/My Apps/Moonreel.AppImage\" %u\n"));
}

#[test]
fn a_path_cannot_add_to_the_entry() {
    let odd = entry(Path::new(r#"/a "b" $c `d` 100% \e"#)).unwrap();
    assert!(
        odd.contains(r#"Exec="/a \\"b\\" \\$c \\`d\\` 100%% \\\\e" %u"#),
        "{odd}"
    );
    assert!(entry(Path::new("/a\nExec=b")).is_err());
}
