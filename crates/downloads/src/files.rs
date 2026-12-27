// SPDX-License-Identifier: GPL-3.0-or-later

//! The downloaded files the user has (docs/06-downloads.md, The offline library).

use std::collections::{BTreeSet, HashMap};
use std::io;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

use moonreel_common::ids::{AnilistId, EpisodeNumber, Mode};
use moonreel_common::time::unix_now;
use moonreel_storage::settings::SettingsStore;
use moonreel_storage::settings::template::Template;
use moonreel_storage::{Database, DownloadFile, FileSubtitles, Incomplete};
use serde::Serialize;
use tokio::fs;
use tokio::sync::mpsc;
use ts_rs::TS;

use crate::naming::{self, ShowTitles, Subject};
use crate::worker::size_of;
use crate::{DownloadError, DownloadEvent, ShowNames, Trash, TrashError};

const BETWEEN_RESCANS: Duration = Duration::from_secs(24 * 3600);

/// A file as the page sees it. Where it lies is not told: commands name it by its ID.
#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[ts(export)]
pub struct DownloadedFile {
    pub id: i64,
    pub anilist_id: AnilistId,
    /// In the language that is set.
    pub title: String,
    pub episode: EpisodeNumber,
    pub mode: Mode,
    pub size_bytes: u64,
    /// As the source writes it.
    pub quality: Option<String>,
    pub subtitles: FileSubtitles,
    /// It was not there when it was last looked for.
    pub missing: bool,
    /// Set when the user has kept it although it is too short.
    pub incomplete: Option<Incomplete>,
    /// Unix seconds.
    pub added_at: i64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, TS)]
#[ts(export)]
pub struct Rescan {
    pub checked: u32,
    /// So many of them are not there.
    pub missing: u32,
}

pub struct Files {
    pub database: Database,
    pub settings: Arc<SettingsStore>,
    pub names: Arc<dyn ShowNames>,
    pub trash: Arc<dyn Trash>,
    pub events: mpsc::UnboundedSender<DownloadEvent>,
}

impl Files {
    /// Those of one show, or of all.
    pub async fn list(
        &self,
        show: Option<AnilistId>,
    ) -> Result<Vec<DownloadedFile>, DownloadError> {
        let mut titles = HashMap::<AnilistId, String>::new();
        let mut files = Vec::new();
        for DownloadFile {
            id,
            file,
            missing,
            added_at,
        } in self.database.download_files(show).await?
        {
            let title = match titles.get(&file.anilist_id) {
                Some(title) => title.clone(),
                None => {
                    let title = self.names.titles(file.anilist_id).await.title;
                    titles.insert(file.anilist_id, title.clone());
                    title
                }
            };
            files.push(DownloadedFile {
                id,
                anilist_id: file.anilist_id,
                title: if title.is_empty() { file.title } else { title },
                episode: file.episode,
                mode: file.mode,
                size_bytes: file.size_bytes,
                quality: file.quality,
                subtitles: file.subtitles,
                missing,
                incomplete: file.incomplete,
                added_at,
            });
        }
        Ok(files)
    }

    /// Deletes a file and its subtitles, or only forgets it when it is gone. Without
    /// `permanently` it goes to the trash or stays: that there is none is for the user to know
    /// before anything is lost.
    pub async fn delete(&self, id: i64, permanently: bool) -> Result<(), DownloadError> {
        let Some(known) = self.database.download_file(id).await? else {
            return Ok(());
        };
        // A file whose entry cannot be taken off the list is left where it is.
        if let Some(error) = self.database.write_error() {
            return Err(error.into());
        }
        let path = Path::new(&known.file.path);
        self.discard(path, permanently).await?;
        if let Some(sidecar) = &known.file.sidecar
            && let Err(error) = self
                .discard(&path.with_file_name(sidecar), permanently)
                .await
        {
            tracing::warn!(%error, "the subtitles of a deleted file stay");
        }
        // Last: should the app end before, the next rescan finds the file gone.
        self.database.delete_download_file(id).await?;
        self.tell(known.file.anilist_id);
        Ok(())
    }

    /// Takes a file that is gone off the list, after one more look. False when it is back:
    /// what is stored is then put right. No file is touched either way.
    pub async fn forget(&self, id: i64) -> Result<bool, DownloadError> {
        let Some(known) = self.database.download_file(id).await? else {
            return Ok(true);
        };
        if self.look(&known).await?.is_some() {
            return Ok(false);
        }
        self.database.delete_download_file(id).await?;
        self.tell(known.file.anilist_id);
        Ok(true)
    }

    async fn discard(&self, path: &Path, permanently: bool) -> Result<(), DownloadError> {
        let denied = || DownloadError::PermissionDenied {
            path: path.parent().unwrap_or(path).to_string_lossy().into_owned(),
        };
        if permanently {
            return match fs::remove_file(path).await {
                Err(error) if error.kind() != io::ErrorKind::NotFound => {
                    tracing::warn!(kind = ?error.kind(), "a file cannot be deleted");
                    Err(denied())
                }
                _ => Ok(()),
            };
        }
        if size_of(path).await.is_none() {
            return Ok(());
        }
        match self.trash.trash(path).await {
            Ok(()) | Err(TrashError::Missing) => Ok(()),
            Err(TrashError::Denied) => Err(denied()),
            Err(TrashError::Unavailable | TrashError::Failed) => {
                Err(DownloadError::TrashUnavailable)
            }
        }
    }

    /// Where a file is, for the file manager.
    pub async fn path(&self, id: i64) -> Result<PathBuf, DownloadError> {
        let known = self.database.download_file(id).await?;
        let known = known.ok_or(DownloadError::FileMissing)?;
        if self.look(&known).await?.is_none() {
            return Err(DownloadError::FileMissing);
        }
        Ok(known.file.path.into())
    }

    /// Looks whether every file is there. One that is gone is marked and not forgotten: it may
    /// be on a drive that comes back.
    pub async fn rescan(&self) -> Result<Rescan, DownloadError> {
        let files = self.database.download_files(None).await?;
        let mut found = Rescan {
            checked: 0,
            missing: 0,
        };
        for known in &files {
            found.checked += 1;
            found.missing += u32::from(self.look(known).await?.is_none());
        }
        let now = unix_now();
        self.settings
            .set("downloads.last_rescan", &now.into())
            .await?;
        Ok(found)
    }

    /// The same at the start of the app, once a day.
    pub async fn rescan_when_due(&self) {
        let last = self.settings.internal().last_rescan;
        let age = last.and_then(|last| u64::try_from(unix_now() - last).ok());
        if age.is_some_and(|age| age < BETWEEN_RESCANS.as_secs()) {
            return;
        }
        if let Err(error) = self.rescan().await {
            tracing::warn!(%error, "the downloaded files could not be looked through");
        }
    }

    /// Forgets the files that are gone, and says how many. Each is looked for once more.
    pub async fn clean_missing(&self) -> Result<u32, DownloadError> {
        let mut gone = BTreeSet::new();
        let mut count = 0;
        for known in self.database.download_files(None).await? {
            if known.missing && self.look(&known).await?.is_none() {
                self.database.delete_download_file(known.id).await?;
                gone.insert(known.file.anilist_id);
                count += 1;
            }
        }
        gone.into_iter().for_each(|show| self.tell(show));
        Ok(count)
    }

    /// The size of a file, or None when it is gone. What is stored about it is put right.
    async fn look(&self, known: &DownloadFile) -> Result<Option<u64>, DownloadError> {
        let size = size_of(Path::new(&known.file.path)).await;
        if known.missing != size.is_none() || size.is_some_and(|size| size != known.file.size_bytes)
        {
            self.database.set_file_found(known.id, size).await?;
            self.tell(known.file.anilist_id);
        }
        Ok(size)
    }

    fn tell(&self, show: AnilistId) {
        // Nobody listens any more when the app ends.
        let _ = self.events.send(DownloadEvent::Library(show));
    }
}

/// What a file would be called with this template, or None when the template is no good.
pub fn template_example(template: &str) -> Option<String> {
    let titles = ShowTitles {
        title: "Frieren: Beyond Journey's End".into(),
        romaji: Some("Sousou no Frieren".into()),
        english: Some("Frieren: Beyond Journey's End".into()),
        year: Some(2023),
    };
    let subject = Subject {
        titles: &titles,
        show: AnilistId(154_587),
        episode: &EpisodeNumber("7".into()),
        mode: Mode::Sub,
    };
    let path = naming::path_of(&Template::parse(template)?, subject);
    Some(naming::with_quality(&path, Some("1080p")))
}
