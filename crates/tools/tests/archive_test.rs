// SPDX-License-Identifier: GPL-3.0-or-later
#![cfg(feature = "managed")]
#![allow(clippy::unwrap_used, clippy::panic)]

use std::fs;
use std::io::{Seek, Write};

use flate2::Compression;
use flate2::write::GzEncoder;
use liblzma::write::XzEncoder;
use moonreel_tools::archive::{Shape, UnpackError, unpack};
use moonreel_updates::Archive;
use tempfile::TempDir;
use tokio_util::sync::CancellationToken;
use zip::ZipWriter;
use zip::write::SimpleFileOptions;

const NONE: Shape = Shape {
    archive: Archive::Zip,
    keep: None,
    programs: &[],
    largest: 1_000_000,
};

/// An entry as an archive may hold it, whatever a well-behaved writer would allow.
#[derive(Clone)]
enum Entry<'a> {
    File(&'a [u8], &'a [u8], u32),
    Folder(&'a str),
    Link(&'a str, &'a str),
    Other(&'a str, tar::EntryType),
}

fn file<'a>(name: &'a str, text: &'a str) -> Entry<'a> {
    Entry::File(name.as_bytes(), text.as_bytes(), 0o644)
}

fn tar(entries: &[Entry]) -> Vec<u8> {
    let mut builder = tar::Builder::new(Vec::new());
    for entry in entries {
        let mut header = tar::Header::new_gnu();
        let (name, kind, bytes): (&[u8], _, &[u8]) = match entry {
            Entry::File(name, bytes, mode) => {
                header.set_mode(*mode);
                (name, tar::EntryType::Regular, bytes)
            }
            Entry::Folder(name) => (name.as_bytes(), tar::EntryType::Directory, b""),
            Entry::Link(name, target) => {
                header.set_link_name_literal(target).unwrap();
                (name.as_bytes(), tar::EntryType::Symlink, b"")
            }
            Entry::Other(name, kind) => (name.as_bytes(), *kind, b""),
        };
        // The safe way to set a name refuses what has to be tested.
        header.as_old_mut().name[..name.len()].copy_from_slice(name);
        header.set_entry_type(kind);
        header.set_size(bytes.len() as u64);
        header.set_cksum();
        builder.append(&header, bytes).unwrap();
    }
    builder.into_inner().unwrap()
}

fn gz(entries: &[Entry]) -> Vec<u8> {
    let mut encoder = GzEncoder::new(Vec::new(), Compression::fast());
    encoder.write_all(&tar(entries)).unwrap();
    encoder.finish().unwrap()
}

fn xz(entries: &[Entry]) -> Vec<u8> {
    let mut encoder = XzEncoder::new(Vec::new(), 1);
    encoder.write_all(&tar(entries)).unwrap();
    encoder.finish().unwrap()
}

fn zip(entries: &[Entry]) -> Vec<u8> {
    let mut writer = ZipWriter::new(std::io::Cursor::new(Vec::new()));
    for entry in entries {
        let options = SimpleFileOptions::default();
        match entry {
            Entry::File(name, bytes, mode) => {
                let name = std::str::from_utf8(name).unwrap();
                writer
                    .start_file(name, options.unix_permissions(*mode))
                    .unwrap();
                writer.write_all(bytes).unwrap();
            }
            Entry::Folder(name) => writer.add_directory(*name, options).unwrap(),
            Entry::Link(name, target) => writer.add_symlink(*name, *target, options).unwrap(),
            Entry::Other(..) => unreachable!("only in a tar"),
        }
    }
    writer.finish().unwrap().into_inner()
}

struct Unpacked {
    result: Result<u64, UnpackError>,
    /// The folder unpacked into is `in` below it.
    around: TempDir,
}

impl Unpacked {
    fn text(&self, name: &str) -> String {
        fs::read_to_string(self.around.path().join("in").join(name)).unwrap()
    }

    fn has(&self, name: &str) -> bool {
        self.around.path().join("in").join(name).exists()
    }

    fn refusal(&self) -> String {
        let beside: Vec<_> = fs::read_dir(self.around.path()).unwrap().collect();
        assert_eq!(beside.len(), 1, "something was written beside the folder");
        match &self.result {
            Err(UnpackError::Refused(reason)) => reason.clone(),
            other => panic!("not refused: {other:?}"),
        }
    }
}

fn unpacked(bytes: &[u8], shape: Shape) -> Unpacked {
    unpacked_until(bytes, shape, &CancellationToken::new())
}

fn unpacked_until(bytes: &[u8], shape: Shape, cancel: &CancellationToken) -> Unpacked {
    let around = tempfile::tempdir().unwrap();
    let folder = around.path().join("in");
    fs::create_dir(&folder).unwrap();
    let mut archive = tempfile::tempfile().unwrap();
    archive.write_all(bytes).unwrap();
    archive.rewind().unwrap();
    Unpacked {
        result: unpack(archive, &shape, &folder, cancel),
        around,
    }
}

/// Each kind of archive with the same entries.
fn each(entries: &[Entry]) -> [(Archive, Vec<u8>); 3] {
    [
        (Archive::Zip, zip(entries)),
        (Archive::TarGz, gz(entries)),
        (Archive::TarXz, xz(entries)),
    ]
}

#[test]
fn every_kind_gives_the_same_files() {
    let entries = [
        Entry::Folder("top/"),
        Entry::Folder("top/bin/"),
        file("top/bin/tool", "program"),
        file("top/notes.txt", "words"),
    ];
    for (archive, bytes) in each(&entries) {
        let done = unpacked(&bytes, Shape { archive, ..NONE });
        assert_eq!(*done.result.as_ref().unwrap(), 12, "{archive:?}");
        assert_eq!(done.text("top/bin/tool"), "program");
        assert_eq!(done.text("top/notes.txt"), "words");
    }
}

#[test]
fn only_what_is_kept_is_written_and_counted() {
    let keep = ["top/bin/tool".to_owned(), "top/lib/lib".to_owned()];
    let entries = [
        file("top/bin/tool", "12345"),
        file("top/bin/other", "123"),
        file("top/lib/libone.so", "1"),
        file("top/lib/pkgconfig/one.pc", "123"),
    ];
    for (archive, bytes) in each(&entries) {
        let shape = Shape {
            archive,
            keep: Some(&keep),
            largest: 6,
            ..NONE
        };
        let done = unpacked(&bytes, shape);
        assert_eq!(*done.result.as_ref().unwrap(), 6, "{archive:?}");
        assert!(done.has("top/lib/libone.so"));
        assert!(!done.has("top/bin/other") && !done.has("top/lib/pkgconfig"));
    }
}

#[test]
fn a_file_that_is_not_packed_becomes_the_program() {
    let shape = Shape {
        archive: Archive::None,
        programs: &["tool.exe"],
        ..NONE
    };
    let done = unpacked(b"program", shape);
    assert_eq!(*done.result.as_ref().unwrap(), 7);
    assert_eq!(done.text("tool.exe"), "program");
}

#[cfg(unix)]
#[test]
fn programs_can_be_started_and_nothing_else_gains_rights() {
    use std::os::unix::fs::PermissionsExt;
    let entries = [
        file("tool", ""),
        Entry::File(b"helper", b"", 0o6755),
        Entry::File(b"notes", b"", 0o666),
    ];
    for (archive, bytes) in each(&entries) {
        let shape = Shape {
            archive,
            programs: &["tool"],
            ..NONE
        };
        let done = unpacked(&bytes, shape);
        done.result.as_ref().unwrap();
        for (name, expected) in [("tool", 0o755), ("helper", 0o755), ("notes", 0o644)] {
            let path = done.around.path().join("in").join(name);
            let mode = path.metadata().unwrap().permissions().mode() & 0o7777;
            assert_eq!(mode, expected, "{name} {archive:?}");
        }
    }
}

#[test]
fn names_that_leave_the_folder_are_refused_also_when_they_are_not_kept() {
    let names: [&[u8]; 9] = [
        b"../out",
        b"/out",
        b"top/../../out",
        b"top//out",
        b"./out",
        b"top\\..\\out",
        b"C:/out",
        b"top/nul",
        b"\xff\xfe",
    ];
    let keep = ["top/bin/".to_owned()];
    for name in names {
        for keep in [None, Some(keep.as_slice())] {
            let shape = Shape {
                archive: Archive::TarGz,
                keep,
                ..NONE
            };
            let done = unpacked(&gz(&[Entry::File(name, b"x", 0o644)]), shape);
            assert!(done.refusal().contains("no name for a file") || name[0] == 0xff);
        }
    }
    for name in ["../out", "/out", "top\\..\\out"] {
        let refusal = unpacked(&zip(&[file(name, "x")]), NONE).refusal();
        assert!(refusal.contains("no name for a file"), "{name}: {refusal}");
    }
}

#[test]
fn names_that_no_disk_takes_are_refused() {
    let deep = vec!["a"; 17].join("/");
    let long = ["a".repeat(120), "b".repeat(120)].join("/");
    for name in [deep, long] {
        let refusal = unpacked(&zip(&[file(&name, "x")]), NONE).refusal();
        assert!(refusal.contains("no name for a file"), "{refusal}");
    }
}

#[test]
fn a_name_cannot_come_twice() {
    let shape = Shape {
        archive: Archive::TarGz,
        ..NONE
    };
    let same = [file("tool", "one"), file("tool", "two")];
    let folder = [file("tool", "one"), Entry::Folder("tool/")];
    let keep = ["other".to_owned()];
    for keep in [None, Some(keep.as_slice())] {
        for entries in [&same, &folder] {
            let refusal = unpacked(&gz(entries), Shape { keep, ..shape }).refusal();
            assert!(refusal.contains("twice"), "{keep:?}: {refusal}");
        }
    }
    // A file cannot hold another one.
    let both = [file("tool", "one"), file("tool/part", "two")];
    assert!(unpacked(&gz(&both), shape).refusal().contains("twice"));
}

#[test]
fn what_is_neither_a_file_nor_a_folder_is_refused() {
    use tar::EntryType;
    let shape = Shape {
        archive: Archive::TarGz,
        ..NONE
    };
    let keep = ["tool".to_owned()];
    for keep in [None, Some(keep.as_slice())] {
        for kind in [
            EntryType::Link,
            EntryType::Char,
            EntryType::Block,
            EntryType::Fifo,
        ] {
            let bytes = gz(&[Entry::Other("odd", kind)]);
            let refusal = unpacked(&bytes, Shape { keep, ..shape }).refusal();
            assert!(refusal.contains("not a file"), "{kind:?}: {refusal}");
        }
        let linked = [file("tool", "x"), Entry::Link("link", "tool")];
        let refusal = unpacked(&zip(&linked), Shape { keep, ..NONE }).refusal();
        assert!(refusal.contains("not a file"), "{refusal}");
    }
}

#[cfg(unix)]
#[test]
fn a_link_to_a_file_beside_it_is_made() {
    let entries = [
        Entry::Link("lib/libone.so", "libone.so.1"),
        Entry::Link("lib/libone.so.1", "libone.so.1.2"),
        file("lib/libone.so.1.2", "library"),
    ];
    let shape = Shape {
        archive: Archive::TarXz,
        ..NONE
    };
    let done = unpacked(&xz(&entries), shape);
    assert_eq!(*done.result.as_ref().unwrap(), 7);
    assert_eq!(done.text("lib/libone.so"), "library");
}

#[cfg(unix)]
#[test]
fn a_link_to_anything_else_is_refused() {
    let shape = Shape {
        archive: Archive::TarGz,
        ..NONE
    };
    for target in [
        "/etc/passwd",
        "../out",
        "sub/tool",
        "missing",
        "link",
        ".",
        "",
    ] {
        let entries = [
            file("tool", "x"),
            file("sub/tool", "x"),
            Entry::Link("link", target),
        ];
        let refusal = unpacked(&gz(&entries), shape).refusal();
        assert!(refusal.contains("points"), "{target:?}: {refusal}");
    }
    // Links come last, so nothing is written through one.
    let through = [Entry::Link("folder", "tool"), file("folder/out", "x")];
    assert!(unpacked(&gz(&through), shape).refusal().contains("twice"));
}

#[test]
fn nothing_is_written_past_the_size_of_the_list() {
    let text = "0".repeat(100_000);
    for (archive, bytes) in each(&[file("tool", &text)]) {
        let shape = Shape {
            archive,
            largest: 1000,
            ..NONE
        };
        let done = unpacked(&bytes, shape);
        assert!(done.refusal().contains("more than 1000 bytes"));
        let written = done.around.path().join("in/tool").metadata().unwrap().len();
        assert!(written <= 1000, "{written}");
    }
}

#[test]
fn more_entries_than_a_tool_has_are_refused() {
    let names: Vec<String> = (0..10_001).map(|number| number.to_string()).collect();
    let entries: Vec<Entry> = names.iter().map(|name| Entry::Folder(name)).collect();
    let shape = Shape {
        archive: Archive::TarGz,
        ..NONE
    };
    assert!(unpacked(&gz(&entries), shape).refusal().contains("entries"));
}

#[test]
fn a_damaged_archive_is_refused() {
    let text: String = (0..20_000).map(|number| number.to_string()).collect();
    for (archive, bytes) in each(&[file("tool", &text)]) {
        let shape = Shape { archive, ..NONE };
        unpacked(&bytes[..bytes.len() / 2], shape).refusal();
        unpacked(b"no archive at all", shape).refusal();
    }
    let seven = Shape {
        archive: Archive::SevenZ,
        ..NONE
    };
    unpacked(b"7z", seven).refusal();
}

#[test]
fn it_stops_when_it_is_cancelled() {
    let cancel = CancellationToken::new();
    cancel.cancel();
    let done = unpacked_until(&zip(&[file("tool", "x")]), NONE, &cancel);
    assert!(matches!(done.result, Err(UnpackError::Cancelled)));
    assert!(!done.has("tool"));
}

#[test]
fn a_folder_that_cannot_be_made_is_the_fault_of_the_disk() {
    let mut archive = tempfile::tempfile().unwrap();
    archive.write_all(&zip(&[file("tool", "x")])).unwrap();
    archive.rewind().unwrap();
    // No system takes a name this long.
    let folder = tempfile::tempdir().unwrap();
    let too_long = folder.path().join("x".repeat(300));
    let result = unpack(archive, &NONE, &too_long, &CancellationToken::new());
    assert!(matches!(result, Err(UnpackError::Io(_))), "{result:?}");
}
