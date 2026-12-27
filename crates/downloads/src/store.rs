// SPDX-License-Identifier: GPL-3.0-or-later

//! What the queue keeps, and the settings it goes by.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use async_trait::async_trait;
use moonreel_common::time::unix_now;
use moonreel_storage::settings::SettingsStore;
use moonreel_storage::settings::template::Template;
use moonreel_storage::{Database, DownloadFile, DownloadRow, NewDownload, NewFile, StorageError};

/// The folder for unfinished downloads, inside the one for the finished ones.
const TEMP_DIR: &str = ".moonreel-tmp";

/// Where the job folders are when no temporary folder is set.
pub fn own_temporary_folder(downloads_folder: &str) -> PathBuf {
    Path::new(downloads_folder).join(TEMP_DIR)
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct QueueSettings {
    pub parallel: usize,
    pub retries: u32,
    pub paused: bool,
    /// Where new jobs get their folder.
    pub temp_dir: String,
    /// Where the finished files go.
    pub folder: String,
    pub template: Template,
    /// Bytes that no download may take.
    pub least_free: u64,
}

/// The tables and the one setting that the queue writes.
#[async_trait]
pub trait JobStore: Send + Sync {
    fn settings(&self) -> QueueSettings;
    async fn set_paused(&self, paused: bool) -> Result<(), StorageError>;
    /// Puts what ran in the last run of the app back into the queue.
    async fn requeue(&self) -> Result<(), StorageError>;
    async fn read(&self) -> Result<Vec<DownloadRow>, StorageError>;
    async fn add(&self, jobs: &[NewDownload]) -> Result<Vec<DownloadRow>, StorageError>;
    async fn save(&self, row: &DownloadRow) -> Result<(), StorageError>;
    /// Stores a job that is completed, and its file with it.
    async fn complete(&self, row: &DownloadRow, file: &NewFile) -> Result<(), StorageError>;
    /// Every downloaded file that is known.
    async fn files(&self) -> Result<Vec<DownloadFile>, StorageError>;
    async fn put_in_order(&self, ids: &[i64]) -> Result<(), StorageError>;
    async fn delete(&self, id: i64) -> Result<(), StorageError>;
}

/// The real one.
pub struct StoredJobs {
    pub database: Database,
    pub settings: Arc<SettingsStore>,
}

#[async_trait]
impl JobStore for StoredJobs {
    fn settings(&self) -> QueueSettings {
        let settings = self.settings.current();
        let temp_dir = if settings.downloads_temp_dir.is_empty() {
            let folder = own_temporary_folder(&settings.downloads_folder);
            folder.to_string_lossy().into_owned()
        } else {
            settings.downloads_temp_dir.clone()
        };
        QueueSettings {
            parallel: settings.downloads_parallel.into(),
            retries: settings.downloads_retries.into(),
            paused: self.settings.internal().queue_paused,
            temp_dir,
            folder: settings.downloads_folder.clone(),
            template: Template::parse(&settings.downloads_template).unwrap_or_default(),
            // As disks are sold and sizes are shown.
            least_free: u64::from(settings.downloads_min_free_space) * 1_000_000_000,
        }
    }

    async fn set_paused(&self, paused: bool) -> Result<(), StorageError> {
        self.settings
            .set("downloads.queue_paused", &paused.into())
            .await
    }

    async fn requeue(&self) -> Result<(), StorageError> {
        self.database.requeue_downloads().await
    }

    async fn read(&self) -> Result<Vec<DownloadRow>, StorageError> {
        self.database.downloads().await
    }

    async fn add(&self, jobs: &[NewDownload]) -> Result<Vec<DownloadRow>, StorageError> {
        self.database.add_downloads(jobs, unix_now()).await
    }

    async fn save(&self, row: &DownloadRow) -> Result<(), StorageError> {
        self.database.save_download(row, unix_now()).await
    }

    async fn complete(&self, row: &DownloadRow, file: &NewFile) -> Result<(), StorageError> {
        self.database.complete_download(row, file, unix_now()).await
    }

    async fn files(&self) -> Result<Vec<DownloadFile>, StorageError> {
        self.database.download_files(None).await
    }

    async fn put_in_order(&self, ids: &[i64]) -> Result<(), StorageError> {
        self.database.order_downloads(ids).await
    }

    async fn delete(&self, id: i64) -> Result<(), StorageError> {
        self.database.delete_download(id).await
    }
}
