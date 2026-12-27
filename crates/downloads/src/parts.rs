// SPDX-License-Identifier: GPL-3.0-or-later

//! The folder of a job and what is known of the parts in it. yt-dlp goes on with whatever
//! parts it finds and ends well even when they are those of another stream, so what they belong
//! to is written down here (docs/06-downloads.md, Resuming).

use std::fs::{File, TryLockError};
use std::io;
use std::path::{Path, PathBuf};
use std::time::Duration;

use moonreel_common::ids::StreamLink;
use moonreel_storage::DownloadRow;
use serde::{Deserialize, Serialize};
use tokio::fs;
use tokio::time::sleep;

use crate::job::Tool;

/// The finished video. It never has this name before it is whole, or whole but for its
/// container.
pub(crate) const VIDEO: &str = "video.mp4";
const PART: &str = "video.mp4.part";
const STATE: &str = "video.mp4.ytdl";
const RECORD: &str = "parts.json";
const LOCK: &str = "lock";

/// A tool that a killed Moonreel left behind ends at its next line of output, if it is yt-dlp.
/// ffmpeg goes on.
const LEFTOVER_ENDS: Duration = Duration::from_secs(5);
const LOOK_AGAIN: Duration = Duration::from_millis(100);

const FORGOTTEN: Duration = Duration::from_secs(30 * 24 * 60 * 60);

/// What the parts belong to. No address: it could not be used again, and has no place on disk.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct Origin {
    pub server: String,
    pub quality: String,
    pub tool: Tool,
    pub hls: bool,
}

impl Origin {
    pub fn of(link: &StreamLink, tool: Tool) -> Self {
        Self {
            server: link.server.clone(),
            quality: link.quality.clone(),
            tool,
            hls: link.hls,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
struct Record {
    /// Of the job. A database that was made anew gives its numbers out again.
    created_at: i64,
    origin: Origin,
    cut: Option<Cut>,
}

/// How the stream is cut, as far as a tool has said it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum Cut {
    Fragments(u32),
    Bytes(u64),
}

/// The folder of one job, held by one run of it.
#[derive(Debug)]
pub(crate) struct Parts {
    folder: PathBuf,
    /// Locked. Every tool of the job gets it too.
    lock: File,
    created_at: i64,
}

/// Where the files of a job are.
pub(crate) fn folder_of(temp_dir: &str, job: i64) -> PathBuf {
    Path::new(temp_dir).join(format!("moonreel-{job}"))
}

/// Deletes everything of a job. There may be nothing.
pub(crate) async fn delete(folder: &Path) -> io::Result<()> {
    match fs::remove_dir_all(folder).await {
        Err(error) if error.kind() != io::ErrorKind::NotFound => Err(error),
        _ => Ok(()),
    }
}

/// Says that what is in the folder is of no use. The next run then begins by deleting it, also
/// when a tool still writes there now or the app ends before.
pub(crate) async fn disown(folder: &Path) -> io::Result<()> {
    match fs::remove_file(folder.join(RECORD)).await {
        Err(error) if error.kind() != io::ErrorKind::NotFound => Err(error),
        _ => Ok(()),
    }
}

/// Deletes the job folders that nobody knows and nobody has touched for so long. The folder they
/// are in may be shared with another Moonreel, so a name alone says nothing: the lock has to be
/// free, and the record one that can be read.
pub(crate) async fn sweep(temp_dir: &Path, known: &[i64]) {
    let Ok(mut entries) = fs::read_dir(temp_dir).await else {
        return;
    };
    while let Ok(Some(entry)) = entries.next_entry().await {
        let name = entry.file_name();
        let id = name
            .to_str()
            .and_then(|name| name.strip_prefix("moonreel-"));
        let Some(id) = id.and_then(|id| id.parse::<i64>().ok()) else {
            continue;
        };
        let folder = entry.path();
        if known.contains(&id) || !is_forgotten(&folder).await {
            continue;
        }
        match delete(&folder).await {
            Ok(()) => tracing::info!(job = id, "a forgotten job folder is deleted"),
            Err(error) => {
                tracing::warn!(kind = ?error.kind(), job = id, "a forgotten job folder stays");
            }
        }
    }
}

async fn is_forgotten(folder: &Path) -> bool {
    let record = folder.join(RECORD);
    let Ok(text) = fs::read(&record).await else {
        return false;
    };
    let changed = fs::metadata(&record)
        .await
        .and_then(|found| found.modified());
    let is_old = changed.is_ok_and(|at| at.elapsed().is_ok_and(|age| age > FORGOTTEN));
    if !is_old || serde_json::from_slice::<Record>(&text).is_err() {
        return false;
    }
    let Ok(lock) = fs::File::open(folder.join(LOCK)).await else {
        return false;
    };
    lock.into_std().await.try_lock().is_ok()
}

/// Deletes the job folders of these jobs without the queue, for a deletion of everything when
/// the queue cannot be told: the database takes no changes, or the app has not started as a
/// whole. Only a folder whose record says that it is of the job, and that nobody holds.
pub async fn delete_job_folders(rows: &[DownloadRow]) {
    for row in rows {
        let folder = folder_of(&row.temp_dir, row.id);
        // A job that never ran has no temporary folder.
        if !folder.is_absolute() || !is_of(&folder, row.created_at).await || is_held(&folder).await
        {
            continue;
        }
        if let Err(error) = delete(&folder).await {
            tracing::warn!(kind = ?error.kind(), job = row.id, "a job folder could not be deleted");
        }
    }
}

/// Reads no more of the record than says whose it is: a newer Moonreel may have written it.
async fn is_of(folder: &Path, created_at: i64) -> bool {
    let Ok(text) = fs::read(folder.join(RECORD)).await else {
        return false;
    };
    serde_json::from_slice::<serde_json::Value>(&text)
        .is_ok_and(|record| record["created_at"] == created_at)
}

async fn is_held(folder: &Path) -> bool {
    match fs::File::open(folder.join(LOCK)).await {
        Err(error) => error.kind() != io::ErrorKind::NotFound,
        Ok(lock) => matches!(
            lock.into_std().await.try_lock(),
            Err(TryLockError::WouldBlock)
        ),
    }
}

pub(crate) async fn has_video(folder: &Path) -> bool {
    fs::metadata(folder.join(VIDEO))
        .await
        .is_ok_and(|found| found.is_file())
}

impl Parts {
    /// Makes the folder ready, and empty where it holds something of another job.
    pub async fn open(folder: PathBuf, created_at: i64) -> io::Result<Self> {
        let lock = match lock_in(&folder).await? {
            Some(lock) => lock,
            None => {
                tracing::warn!("a tool of an earlier run still writes, so its folder is replaced");
                // It goes on with files that no longer have a name.
                delete(&folder).await?;
                let lock = lock_in(&folder).await?;
                lock.ok_or(io::ErrorKind::ResourceBusy)?
            }
        };
        let parts = Self {
            folder,
            lock,
            created_at,
        };
        if parts.record().await.is_none() {
            parts.clear().await?;
        }
        Ok(parts)
    }

    pub fn folder(&self) -> &Path {
        &self.folder
    }

    /// For the standard input of a tool.
    pub fn lock(&self) -> io::Result<File> {
        self.lock.try_clone()
    }

    pub async fn has_video(&self) -> bool {
        has_video(&self.folder).await
    }

    /// Whether there is something to go on with, now that the job is to come from `origin`.
    /// What does not belong to it is deleted.
    pub async fn prepare(&self, origin: Origin) -> io::Result<bool> {
        let record = self.record().await;
        let is_same = record.is_some_and(|record| record.origin == origin);
        let resumes = is_same && self.can_go_on(&origin).await;
        if !resumes {
            self.start_over(origin).await?;
        }
        Ok(resumes)
    }

    /// Deletes the parts, and writes down what the next ones belong to.
    pub async fn start_over(&self, origin: Origin) -> io::Result<()> {
        self.clear().await?;
        self.write(&Record {
            created_at: self.created_at,
            origin,
            cut: None,
        })
        .await
    }

    /// How the parts are cut, if a tool has got so far as to say it.
    pub async fn cut(&self) -> Option<Cut> {
        self.record().await?.cut
    }

    pub async fn put_cut(&self, cut: Cut) -> io::Result<()> {
        match self.record().await {
            Some(record) if record.cut != Some(cut) => {
                self.write(&Record {
                    cut: Some(cut),
                    ..record
                })
                .await
            }
            _ => Ok(()),
        }
    }

    /// yt-dlp puts a whole stream behind the parts of a fragmented one when it cannot read how
    /// far it had come, and does not see that they are cut in another way. ffmpeg cannot go on at
    /// all.
    async fn can_go_on(&self, origin: &Origin) -> bool {
        if origin.tool == Tool::Ffmpeg {
            return false;
        }
        if !origin.hls || !self.has(PART).await {
            return true;
        }
        if self.cut().await.is_none() {
            return false;
        }
        let state = fs::read(self.folder.join(STATE)).await;
        state.is_ok_and(|text| serde_json::from_slice::<serde_json::Value>(&text).is_ok())
    }

    async fn has(&self, name: &str) -> bool {
        fs::try_exists(self.folder.join(name))
            .await
            .unwrap_or(false)
    }

    /// None when there is none that can be read, or it is of another job.
    async fn record(&self) -> Option<Record> {
        let text = fs::read(self.folder.join(RECORD)).await.ok()?;
        let record: Record = serde_json::from_slice(&text).ok()?;
        (record.created_at == self.created_at).then_some(record)
    }

    async fn write(&self, record: &Record) -> io::Result<()> {
        // Renamed into place, so that a kill leaves the old one or the new one.
        let new = self.folder.join("parts.json.new");
        fs::write(&new, serde_json::to_vec(record)?).await?;
        fs::rename(new, self.folder.join(RECORD)).await
    }

    async fn clear(&self) -> io::Result<()> {
        let mut entries = fs::read_dir(&self.folder).await?;
        while let Some(entry) = entries.next_entry().await? {
            if entry.file_name() == LOCK {
                continue;
            }
            if entry.file_type().await?.is_dir() {
                fs::remove_dir_all(entry.path()).await?;
            } else {
                fs::remove_file(entry.path()).await?;
            }
        }
        Ok(())
    }
}

/// None when somebody else holds the lock and does not let go of it.
async fn lock_in(folder: &Path) -> io::Result<Option<File>> {
    fs::create_dir_all(folder).await?;
    let file = fs::OpenOptions::new()
        .read(true)
        .write(true)
        .create(true)
        .truncate(false)
        .open(folder.join(LOCK))
        .await?
        .into_std()
        .await;
    let mut waited = Duration::ZERO;
    loop {
        match file.try_lock() {
            Ok(()) => return Ok(Some(file)),
            Err(TryLockError::WouldBlock) if waited < LEFTOVER_ENDS => {
                sleep(LOOK_AGAIN).await;
                waited += LOOK_AGAIN;
            }
            Err(TryLockError::WouldBlock) => return Ok(None),
            // A file system without locks. Then a leftover cannot be seen.
            Err(TryLockError::Error(error)) => {
                tracing::warn!(kind = ?error.kind(), "a job folder cannot be locked");
                return Ok(Some(file));
            }
        }
    }
}

#[cfg(test)]
#[path = "parts_test.rs"]
mod parts_test;
