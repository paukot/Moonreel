// SPDX-License-Identifier: GPL-3.0-or-later

//! The one SQLite database: opening, migrations and typed access
//! (docs/07-data-and-storage.md).

mod answers;
mod collections;
mod continue_watching;
mod database;
mod delete_all;
mod diagnostics;
mod error;
mod export;
mod favourites;
mod identity;
mod images;
mod import;
mod left_behind;
mod library;
mod local_library;
mod migrate;
mod notifications;
mod outbox;
mod progress;
mod recovery;
mod replace;
mod searches;
pub mod settings;
mod show_playback;
mod shows;
mod skip_times;
mod sources;
mod stats;
mod trackers;

pub use collections::Collection;
pub use continue_watching::{Airing, ContinueEpisode, ContinueShow, UpNext};
pub use database::Database;
pub use delete_all::DeleteAll;
pub use diagnostics::PrivateWords;
pub use error::StorageError;
pub use export::{FileEntry, FileHidden, FileProgress, FileShow, FileSitting, LibraryFile};
pub use favourites::{Favourite, FavouriteKind};
pub use identity::Word;
pub use images::CachedImage;
pub use import::ImportSummary;
pub use library::{
    HIGHEST_PRIORITY, LibraryCounts, LibraryEntry, LibraryPatch, LibraryRows, LibraryRules,
    LibraryStatus, ListedEntry, Marked, sorted,
};
pub use local_library::{
    FolderShare, GroupKind, LibraryRoot, LocalAvailability, LocalGroup, LocalMakeup,
    LocalMediaFile, MatchStatus, MediaFileKind, NewLocalGroup, NewLocalMediaFile,
};
pub use notifications::{Notice, StoredNotification};
pub use outbox::{OutboxAction, OutboxRow, PullState};
pub use progress::{
    EpisodeProgress, HistoryCursor, HistoryEvent, HistoryRow, HistoryScope, Position,
};
pub use recovery::{Backup, newest_backup, restore_backup, start_fresh};
pub use replace::{make_beside, put_in_place, remove_beside, write_replacing};
pub use show_playback::{ShowPlayback, TrackChoice};
pub use shows::{
    CharacterEntry, EpisodeMetadata, EpisodeTitle, ExternalLink, KnownShow, OwnShow, Picture,
    Ranking, Recommendation, Relation, ReviewEntry, ScoreCount, ShowData, ShowDetailExtra, ShowTag,
    StaffEntry, StatusCount, StoredShow, StudioEntry, TrailerInfo,
};
pub use skip_times::{SegmentKind, StoredSegment};
pub use sources::{Guess, GuessOutcome, StoredSource};
pub use stats::{DayWatched, ScoreShare, ShowWatched, StatsRange, TimeShare, WatchStats};
pub use trackers::{
    AccountLook, EntryDetails, SUGGESTIONS, ScoreFormat, SyncConflictKind, SyncConflictRow,
    TrackerAccount, TrackerAccountStatus, TrackerKind, TrackerLink, account_answers,
};

#[cfg(test)]
#[path = "identity_test.rs"]
mod identity_test;
#[cfg(test)]
#[path = "migrate_test.rs"]
mod migrate_test;
