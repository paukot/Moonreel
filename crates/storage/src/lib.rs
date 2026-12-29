// SPDX-License-Identifier: GPL-3.0-or-later

//! The one SQLite database: opening, migrations and typed access
//! (docs/07-data-and-storage.md).

mod anicli_history;
mod continue_watching;
mod database;
mod delete_all;
mod diagnostics;
mod download_files;
mod downloads;
mod error;
mod export;
mod identity;
mod images;
mod import;
mod library;
mod local_library;
mod migrate;
mod packs;
mod progress;
mod recovery;
mod replace;
mod searches;
pub mod settings;
mod shows;
mod skip_times;
mod sources;
mod trackers;

pub use anicli_history::{AnicliHistory, AnicliImport, SkipReason, SkippedLine, history_file};
pub use continue_watching::{Airing, ContinueEpisode, ContinueShow, UpNext};
pub use database::Database;
pub use delete_all::DeleteAll;
pub use diagnostics::PrivateWords;
pub use download_files::{DownloadFile, FileSubtitles, Incomplete, NewFile};
pub use downloads::{
    Conflict, DownloadRow, DownloadState, DownloadTool, NewDownload, Placing, SubtitleWarning,
};
pub use error::StorageError;
pub use export::{FileEntry, FileHidden, FileProgress, FileShow, FileSitting, LibraryFile};
pub use identity::Word;
pub use images::CachedImage;
pub use import::ImportSummary;
pub use library::{
    LibraryCounts, LibraryEntry, LibraryPatch, LibraryRows, LibraryRules, LibraryStatus,
    ListedEntry,
};
pub use local_library::{
    GroupKind, LibraryRoot, LocalAvailability, LocalGroup, LocalMediaFile, MatchStatus,
    MediaFileKind, NewLocalGroup, NewLocalMediaFile,
};
pub use packs::{HealthRow, ManifestRow, PackRow, StoredPack};
pub use progress::{
    EpisodeProgress, HistoryCursor, HistoryEvent, HistoryRow, HistoryScope, Position,
};
pub use recovery::{Backup, newest_backup, restore_backup, start_fresh};
pub use replace::{make_beside, put_in_place, remove_beside, write_replacing};
pub use shows::{
    CharacterEntry, EpisodeMetadata, EpisodeTitle, Picture, Recommendation, Relation, ShowData,
    ShowDetailExtra, ShowTag, StaffEntry, StoredShow, TrailerInfo,
};
pub use skip_times::{SegmentKind, StoredSegment};
pub use sources::{Guess, GuessOutcome, StoredSource};
pub use trackers::{
    SyncConflictKind, SyncConflictRow, TrackerAccount, TrackerAccountStatus, TrackerKind,
    TrackerLink,
};

#[cfg(test)]
#[path = "identity_test.rs"]
mod identity_test;
#[cfg(test)]
#[path = "migrate_test.rs"]
mod migrate_test;
