// SPDX-License-Identifier: GPL-3.0-or-later

use notify::event::{CreateKind, DataChange, MetadataKind, RemoveKind, RenameMode};

use super::*;

const SECOND: Duration = Duration::from_secs(1);

/// Sends each change at its second, and gives the seconds at which a scan was asked for.
async fn scans_after(changes: impl IntoIterator<Item = (u64, Change)>) -> Vec<u64> {
    let (tx, rx) = mpsc::unbounded_channel();
    let (scans_tx, mut scans) = mpsc::unbounded_channel();
    tokio::spawn(gather(rx, scans_tx, Pace::default()));
    let began = Instant::now();
    let listening = tokio::spawn(async move {
        let mut at = Vec::new();
        while scans.recv().await.is_some() {
            at.push(began.elapsed().as_secs());
        }
        at
    });
    for (second, change) in changes {
        tokio::time::sleep_until(began + SECOND * u32::try_from(second).unwrap()).await;
        tx.send(change).unwrap();
    }
    // Longer than any scan is put off, before the end of the changes ends it all.
    tokio::time::sleep(Pace::default().written * 2).await;
    drop(tx);
    listening.await.unwrap()
}

#[tokio::test(start_paused = true)]
async fn files_that_come_together_are_one_scan() {
    let came = [(0, Change::Files), (2, Change::Files), (4, Change::Files)];
    assert_eq!(scans_after(came).await, [7]);
}

#[tokio::test(start_paused = true)]
async fn a_download_that_goes_on_is_a_scan_every_five_minutes() {
    let written = (0..=900).map(|second| (second, Change::Contents));
    let scans = scans_after(written).await;
    assert_eq!(scans[0], 300);
    assert!(
        scans.windows(2).all(|two| two[1] - two[0] >= 300),
        "{scans:?}"
    );
    assert!(scans[1] <= 602, "{scans:?}");
}

#[tokio::test(start_paused = true)]
async fn a_file_that_comes_during_a_download_is_found_soon() {
    let mut changes: Vec<_> = (0..=60).map(|second| (second, Change::Contents)).collect();
    changes.insert(11, (10, Change::Files));
    let scans = scans_after(changes).await;
    // Never quiet, so at the latest: half a minute after the file.
    assert_eq!(scans[0], 40);
}

#[test]
fn tells_files_that_come_from_files_that_are_written_to() {
    let of = |kind, path: &str| change_of(&Event::new(kind).add_path(path.into()));
    let written = EventKind::Modify(ModifyKind::Data(DataChange::Any));
    let touched = EventKind::Modify(ModifyKind::Metadata(MetadataKind::Any));
    let renamed = EventKind::Modify(ModifyKind::Name(RenameMode::To));

    assert_eq!(of(written, "/no/Show - 01.mkv"), Some(Change::Contents));
    assert_eq!(of(touched, "/no/Show - 01.mkv"), Some(Change::Contents));
    // What Windows says of a file that is written to.
    let any = EventKind::Modify(ModifyKind::Any);
    assert_eq!(of(any, "/no/Show - 01.mkv"), Some(Change::Contents));
    assert_eq!(of(renamed, "/no/Show - 01.mkv"), Some(Change::Files));
    let came = EventKind::Create(CreateKind::File);
    assert_eq!(of(came, "/no/Show - 01.mkv"), Some(Change::Files));
    let gone = EventKind::Remove(RemoveKind::File);
    assert_eq!(of(gone, "/no/Show - 01.ass"), Some(Change::Files));
    assert_eq!(of(written, "/no/notes.txt"), None);
    assert_eq!(of(written, "/"), None);
}
