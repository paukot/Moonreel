// SPDX-License-Identifier: GPL-3.0-or-later

//! The way of a downloaded video from its job folder to its place (docs/06-downloads.md,
//! Finish). Each step can be done again, so a run that was cut off is simply repeated.

use std::io;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use moonreel_storage::settings::SubtitleHandling;
use moonreel_storage::{Conflict, DownloadRow, FileSubtitles, Placing};
use tokio::fs;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::sync::oneshot;
use tokio_util::sync::CancellationToken;

use super::probe::Lengths;
use super::{End, Outcome, Run, Worker};
use crate::DownloadError;
use crate::drivers::ffmpeg::{self, UNFINISHED};
use crate::naming;
use crate::parts::{self, Parts, VIDEO, folder_of};
use crate::subtitles::{Kind, Subtitles};
use crate::trash::TrashError;

/// Between two looks whether to stop.
const PIECE: usize = 1024 * 1024;

/// What a finish is given.
#[derive(Debug, Clone, PartialEq)]
pub struct FinishOrder {
    /// With the path of the file settled.
    pub row: DownloadRow,
    pub lengths: Lengths,
    pub replaces: Option<Replaced>,
}

/// The file at the target is a short one that the user kept, and this one is to take its place.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Replaced {
    /// The name of the subtitle file beside it.
    pub sidecar: Option<String>,
}

/// Asks the queue whether the file may be put in its place now. True only when that is stored, so
/// that whatever happens then the file is known to be Moonreel's.
pub type Gate = Box<dyn Fn(Placing) -> oneshot::Receiver<bool> + Send + Sync>;

impl FinishOrder {
    fn may_replace(&self) -> bool {
        self.replaces.is_some() || self.row.conflict == Some(Conflict::Replace)
    }
}

impl Worker {
    pub(super) async fn place(
        &self,
        order: &FinishOrder,
        stop: &CancellationToken,
        gate: Gate,
    ) -> Result<Outcome, End> {
        let row = &order.row;
        let target = PathBuf::from(&row.target_path);
        if let Some(placing) = &row.placing
            && size_of(&target).await == Some(placing.size_bytes)
            // Where nothing was to be replaced, there was no file when the queue said yes.
            && (!order.may_replace() || has_moved(row).await)
        {
            // The app ended before it could be stored.
            drop_file(&part_of(row)).await;
            drop_old_sidecar(order, &target, placing).await;
            return Ok(Outcome::Placed(placing.clone()));
        }
        if row.conflict == Some(Conflict::Adopt) {
            return self.adopt(order, &target, stop).await;
        }

        let folder = folder_of(&row.temp_dir, row.id);
        if !parts::has_video(&folder).await {
            return Ok(Outcome::NothingThere);
        }
        let parts = Parts::open(folder.clone(), row.created_at).await;
        let parts = parts.map_err(|error| DownloadError::of_file(&error, &folder))?;
        if !parts.has_video().await {
            return Ok(Outcome::NothingThere);
        }
        let ffmpeg = self.find(moonreel_tools::discovery::Tool::Ffmpeg).await;
        let has_ffmpeg = ffmpeg.is_some();
        let run = Run {
            parts,
            ffmpeg: ffmpeg.unwrap_or_default(),
            expected: order.lengths.exact.or(order.lengths.usual),
            subtitles: None,
            stop,
            tell: Arc::new(Box::new(|_| {})),
        };

        let checked = self
            .check(&folder, Path::new(VIDEO), order.lengths, stop)
            .await?;
        if checked.missed_by.is_some() && !row.keeps_anyway {
            return Err(DownloadError::OutputInvalid(checked.missed_by).into());
        }

        let found = match row.subtitles {
            SubtitleHandling::None => None,
            _ => Subtitles::found_in(&folder).await,
        };
        let (subtitles, beside) = match found {
            None => (FileSubtitles::None, None),
            Some(found) if row.subtitles == SubtitleHandling::Embed && has_ffmpeg => {
                if self.embed(&run, found.kind).await? {
                    (FileSubtitles::Embedded, None)
                } else {
                    (FileSubtitles::Sidecar, Some(found))
                }
            }
            Some(found) => (FileSubtitles::Sidecar, Some(found)),
        };

        let sidecar = match &beside {
            Some(text) => Some(free_sidecar(order, &target, text).await),
            None => None,
        };
        let video = folder.join(VIDEO);
        let size_bytes = sync(&video).await.map_err(|error| run.broken(&error))?;
        let placing = Placing {
            size_bytes,
            subtitles,
            sidecar,
            incomplete: checked.missed_by,
        };
        self.put(
            order,
            &video,
            &target,
            &placing,
            beside.as_ref(),
            stop,
            &gate,
        )
        .await?;
        Ok(Outcome::Placed(placing))
    }

    /// Takes the file that has the name already for the episode. It is not touched.
    async fn adopt(
        &self,
        order: &FinishOrder,
        target: &Path,
        stop: &CancellationToken,
    ) -> Result<Outcome, End> {
        let Some(size_bytes) = size_of(target).await else {
            return Ok(Outcome::NothingThere);
        };
        let scratch = &self.parts.env.scratch;
        if let Err(error) = fs::create_dir_all(scratch).await {
            return Err(DownloadError::of_file(&error, scratch).into());
        }
        let checked = self.check(scratch, target, order.lengths, stop).await?;
        if checked.missed_by.is_some() && !order.row.keeps_anyway {
            return Err(DownloadError::OutputInvalid(checked.missed_by).into());
        }
        let mut sidecar = None;
        for kind in Kind::ALL {
            let name = sidecar_name(target, 1, kind);
            if sidecar.is_none() && size_of(&target.with_file_name(&name)).await.is_some() {
                sidecar = Some(name);
            }
        }
        Ok(Outcome::Placed(Placing {
            size_bytes,
            subtitles: match &sidecar {
                Some(_) => FileSubtitles::Sidecar,
                None if checked.has_subtitles => FileSubtitles::Embedded,
                None => FileSubtitles::None,
            },
            sidecar,
            incomplete: checked.missed_by,
        }))
    }

    /// Puts the subtitles into the video. False when that did not work out: the video is as it
    /// was then.
    async fn embed(&self, run: &Run<'_>, kind: Kind) -> Result<bool, End> {
        let env = self.parts.env.for_files();
        let program = run.program(&run.ffmpeg, ffmpeg::embed_args(kind), env);
        let done = match self.write_with_ffmpeg(run, program, |_| {}).await {
            Ok(()) => {
                let unfinished = Path::new(UNFINISHED);
                let folder = run.parts.folder();
                self.check(folder, unfinished, Lengths::default(), run.stop)
                    .await
                    .map(|_| ())
            }
            Err(end) => Err(end),
        };
        match done {
            Ok(()) => {
                // Written out before it replaces the only good one.
                let synced = sync(&run.unfinished()).await;
                synced.map_err(|error| run.broken(&error))?;
                run.finish_file().await?;
                Ok(true)
            }
            Err(end) => {
                run.drop_unfinished().await;
                match end {
                    End::Stopped => Err(End::Stopped),
                    End::Failed(error) => {
                        tracing::warn!(%error, "subtitles stay beside the video");
                        Ok(false)
                    }
                }
            }
        }
    }

    /// The only step that touches the folder of the user.
    #[expect(clippy::too_many_arguments, reason = "one step, called once")]
    async fn put(
        &self,
        order: &FinishOrder,
        video: &Path,
        target: &Path,
        placing: &Placing,
        beside: Option<&Subtitles>,
        stop: &CancellationToken,
        gate: &Gate,
    ) -> Result<(), End> {
        let row = &order.row;
        let folder = target.parent().unwrap_or(target);
        let broken = |error: io::Error| End::from(DownloadError::of_file(&error, folder));
        fs::create_dir_all(folder).await.map_err(broken)?;
        let old = fs::symlink_metadata(target).await.ok();
        let may_replace = order.may_replace();
        let is_folder = old.as_ref().is_some_and(std::fs::Metadata::is_dir);
        if old.is_some() && (!may_replace || is_folder) {
            return Err(occupied(target));
        }
        if !gate(placing.clone()).await.unwrap_or(false) {
            return Err(End::Stopped);
        }

        if old.is_some() && row.conflict == Some(Conflict::Replace) {
            match self.parts.trash.trash(target).await {
                // Without a trash it is overwritten, which is what the user has asked for.
                Ok(()) | Err(TrashError::Unavailable | TrashError::Missing) => {}
                Err(error) => {
                    tracing::warn!(?error, "a file that is to be replaced stays");
                    return Err(broken(io::ErrorKind::PermissionDenied.into()));
                }
            }
        }
        let part = part_of(row);
        let sidecar = placing
            .sidecar
            .as_ref()
            .map(|name| target.with_file_name(name));
        // One that is there already holds the same text, or belongs to the file that goes.
        let is_new = match &sidecar {
            Some(path) => size_of(path).await.is_none(),
            None => false,
        };
        let moved = async {
            if let (Some(sidecar), Some(text)) = (&sidecar, beside) {
                fs::write(&part, &text.text).await.map_err(broken)?;
                fs::rename(&part, sidecar).await.map_err(broken)?;
            }
            if stop.is_cancelled() {
                return Err(End::Stopped);
            }
            // Somebody may have put another file there while the subtitles were written.
            if !may_replace && fs::symlink_metadata(target).await.is_ok() {
                return Err(occupied(target));
            }
            match fs::rename(video, target).await {
                Err(error) if error.kind() == io::ErrorKind::CrossesDevices => {
                    copy(video, &part, stop).await?.map_err(broken)?;
                    if size_of(&part).await != Some(placing.size_bytes) {
                        return Err(broken(io::ErrorKind::WriteZero.into()));
                    }
                    if !may_replace && fs::symlink_metadata(target).await.is_ok() {
                        return Err(occupied(target));
                    }
                    fs::rename(&part, target).await.map_err(broken)?;
                    // As after a move, which is what `has_moved` goes by.
                    drop_file(video).await;
                    Ok(())
                }
                moved => moved.map_err(broken),
            }
        };
        if let Err(end) = moved.await {
            drop_file(&part).await;
            if let Some(sidecar) = sidecar.filter(|_| is_new) {
                drop_file(&sidecar).await;
            }
            return Err(end);
        }
        drop_old_sidecar(order, target, placing).await;
        Ok(())
    }
}

/// Takes away the subtitles of the video that was replaced. A player would show them with the new
/// one.
async fn drop_old_sidecar(order: &FinishOrder, target: &Path, placing: &Placing) {
    let old = order.replaces.as_ref().and_then(|old| old.sidecar.as_ref());
    if let Some(old) = old
        && placing.sidecar.as_ref() != Some(old)
    {
        drop_file(&target.with_file_name(old)).await;
    }
}

/// Undoes what a finish has done in the folder of the user, for a job that is not wanted any
/// more. Only what is surely its own goes: that it was about to be put there is stored, the video
/// has left the job folder, and the size has to fit. Never to be used for a file that was adopted.
pub(crate) async fn take_back(row: &DownloadRow) {
    if row.target_path.is_empty() {
        return;
    }
    drop_file(&part_of(row)).await;
    let Some(placing) = &row.placing else { return };
    let target = Path::new(&row.target_path);
    if has_moved(row).await && size_of(target).await == Some(placing.size_bytes) {
        drop_file(target).await;
        if let Some(sidecar) = &placing.sidecar {
            drop_file(&target.with_file_name(sidecar)).await;
        }
    }
}

/// Whether the video of a job that was about to be placed has left the job folder. If not, a file at
/// the target may still be the old one, which can have the same size. Without the folder nobody
/// knows.
async fn has_moved(row: &DownloadRow) -> bool {
    let folder = folder_of(&row.temp_dir, row.id);
    let is_there = fs::metadata(&folder)
        .await
        .is_ok_and(|found| found.is_dir());
    is_there && !parts::has_video(&folder).await
}

fn occupied(target: &Path) -> End {
    let path = target.to_string_lossy().into_owned();
    DownloadError::FileExists { path }.into()
}

/// What is being written in the folder of the user.
fn part_of(row: &DownloadRow) -> PathBuf {
    Path::new(&row.target_path).with_file_name(format!(".moonreel-{}.part", row.id))
}

/// The size of a file, or None when there is none.
pub(crate) async fn size_of(path: &Path) -> Option<u64> {
    let found = fs::metadata(path).await.ok()?;
    found.is_file().then_some(found.len())
}

async fn drop_file(path: &Path) {
    if let Err(error) = fs::remove_file(path).await
        && error.kind() != io::ErrorKind::NotFound
    {
        tracing::warn!(kind = ?error.kind(), "an unwanted file stays");
    }
}

fn sidecar_name(target: &Path, number: u32, kind: Kind) -> String {
    let (stem, ending) = (naming::stem(target), kind.ending());
    if number == 1 {
        format!("{stem}.en.{ending}")
    } else {
        format!("{stem}.en.{number}.{ending}")
    }
}

/// The name for the subtitles beside the video. A file of the user's own is left alone.
async fn free_sidecar(order: &FinishOrder, target: &Path, text: &Subtitles) -> String {
    let old = order.replaces.as_ref().and_then(|old| old.sidecar.as_ref());
    let mut number = 1;
    loop {
        let name = sidecar_name(target, number, text.kind);
        let path = target.with_file_name(&name);
        let is_free = Some(&name) == old
            || fs::symlink_metadata(&path).await.is_err()
            || fs::read(&path)
                .await
                .is_ok_and(|had| had == text.text.as_bytes());
        if is_free {
            return name;
        }
        number += 1;
    }
}

/// Has the system write a file out, and gives its size.
async fn sync(path: &Path) -> io::Result<u64> {
    let file = fs::OpenOptions::new().write(true).open(path).await?;
    file.sync_all().await?;
    Ok(file.metadata().await?.len())
}

/// To another disk. In pieces, so that a stop is heard.
async fn copy(from: &Path, to: &Path, stop: &CancellationToken) -> Result<io::Result<()>, End> {
    let copied = async {
        let mut from = fs::File::open(from).await?;
        let mut to = fs::File::create(to).await?;
        let mut piece = vec![0; PIECE];
        while !stop.is_cancelled() {
            let length = from.read(&mut piece).await?;
            if length == 0 {
                to.sync_all().await?;
                return Ok(true);
            }
            to.write_all(&piece[..length]).await?;
        }
        Ok(false)
    };
    match copied.await {
        Ok(true) => Ok(Ok(())),
        Ok(false) => Err(End::Stopped),
        Err(error) => Ok(Err(error)),
    }
}
