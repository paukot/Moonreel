// SPDX-License-Identifier: GPL-3.0-or-later

//! Local-first anime library: strictly read-only folder scanning, real-world anime
//! filename/folder parsing, and franchise-aware AniList matching (docs/04-local-library.md).

pub mod error;
pub mod matcher;
pub mod parser;
mod placement;
pub mod scanner;
mod title;
pub mod watcher;

use std::path::Path;

use moonreel_common::ids::AnilistId;
use moonreel_common::time::unix_now;
use moonreel_storage::{Database, LibraryRoot, LocalGroup, MatchStatus};
use tokio::sync::mpsc;

pub use error::LibraryError;
pub use matcher::{CandidateShow, EpisodeCount, MetadataLookup, RelatedShow};
pub use parser::{ParsedFile, ParsedFolder, Place, parse_folder_name, parse_video_stem};
pub use scanner::{ScanPhase, ScanProgress, ScanSummary};

/// High-level coordinator for local library operations (no `tauri` dependency).
pub struct LibraryService {
    database: Database,
}

impl LibraryService {
    pub fn new(database: Database) -> Self {
        Self { database }
    }

    pub async fn roots(&self) -> Result<Vec<LibraryRoot>, LibraryError> {
        Ok(self.database.library_roots().await?)
    }

    /// Registers a new read-only library root folder.
    pub async fn add_root(&self, path: &Path) -> Result<LibraryRoot, LibraryError> {
        if !tokio::fs::try_exists(path).await.unwrap_or(false) {
            return Err(LibraryError::RootNotFound(
                path.to_string_lossy().into_owned(),
            ));
        }
        let canonical = tokio::fs::canonicalize(path)
            .await
            .unwrap_or_else(|_| path.to_path_buf());
        let path_str = canonical.to_string_lossy().into_owned();
        let existing = self.database.library_roots().await?;
        if existing.iter().any(|r| r.path == path_str) {
            return Err(LibraryError::RootDuplicate(path_str));
        }
        // A file belongs to one folder: two that share it would take it from each other.
        if existing
            .iter()
            .any(|r| canonical.starts_with(&r.path) || Path::new(&r.path).starts_with(&canonical))
        {
            return Err(LibraryError::RootNested(path_str));
        }
        let label = canonical
            .file_name()
            .and_then(|n| n.to_str())
            .filter(|s| !s.is_empty())
            .unwrap_or(&path_str)
            .to_owned();
        Ok(self.database.add_library_root(&path_str, &label).await?)
    }

    pub async fn remove_root(&self, root_id: i64) -> Result<(), LibraryError> {
        Ok(self.database.remove_library_root(root_id).await?)
    }

    pub async fn set_root_enabled(&self, root_id: i64, enabled: bool) -> Result<(), LibraryError> {
        Ok(self
            .database
            .set_library_root_enabled(root_id, enabled)
            .await?)
    }

    /// Manually assigns (or clears) the AniList match for a local group so rescans keep it.
    pub async fn set_manual_match(
        &self,
        group_id: i64,
        anilist_id: Option<AnilistId>,
    ) -> Result<(), LibraryError> {
        let status = if anilist_id.is_some() {
            MatchStatus::Matched
        } else {
            MatchStatus::Unmatched
        };
        Ok(self
            .database
            .set_group_match(group_id, anilist_id, status, Some(1.0), true, unix_now())
            .await?)
    }

    pub async fn unmatched_groups(&self) -> Result<Vec<LocalGroup>, LibraryError> {
        Ok(self.database.unmatched_local_groups().await?)
    }

    /// Lets the next scan ask again what the unlinked groups are, also those that AniList
    /// answered a short while ago.
    pub async fn ask_again(&self) -> Result<(), LibraryError> {
        Ok(self.database.forget_groups_asked().await?)
    }

    /// Scans all enabled library roots read-only and matches unlinked groups via `lookup`.
    /// A group that AniList answered within the last day is not asked for.
    ///
    /// A lookup that fails ends the matching and not the scan: the files of every folder are
    /// found first, and then the error is given.
    pub async fn scan_all(
        &self,
        mut lookup: Option<&dyn MetadataLookup>,
        progress: Option<&mpsc::UnboundedSender<ScanProgress>>,
    ) -> Result<ScanSummary, LibraryError> {
        let roots = self.database.library_roots().await?;
        let mut total = ScanSummary::default();
        let mut lookup_failed = None;

        for root in roots.into_iter().filter(|r| r.enabled) {
            let mut at = ScanProgress {
                root_id: root.id,
                root_label: root.label.clone(),
                phase: ScanPhase::Walking,
                files_seen: 0,
                groups_total: 0,
                groups_matched: 0,
            };
            let scanned = self
                .scan_one(&root, lookup, &mut at, progress, &mut total)
                .await;
            // However it went: the page shows a scan until it hears of the end.
            at.phase = ScanPhase::Done;
            send_progress(progress, &at);
            match scanned {
                Ok(()) => {}
                Err(LibraryError::RootNotFound(missing_path)) => tracing::warn!(
                    root_id = root.id,
                    path = %missing_path,
                    "skipping unavailable library root during scan"
                ),
                Err(error @ LibraryError::Lookup(_)) => {
                    lookup = None;
                    lookup_failed = Some(error);
                }
                Err(error) => return Err(error),
            }
        }
        lookup_failed.map_or(Ok(total), Err)
    }

    async fn scan_one(
        &self,
        root: &LibraryRoot,
        lookup: Option<&dyn MetadataLookup>,
        at: &mut ScanProgress,
        progress: Option<&mpsc::UnboundedSender<ScanProgress>>,
        total: &mut ScanSummary,
    ) -> Result<(), LibraryError> {
        send_progress(progress, at);
        let (groups, found) = scanner::scan_root(&self.database, root).await?;
        total.roots_scanned += found.roots_scanned;
        total.files_found += found.files_found;
        total.files_added += found.files_added;
        total.files_added_or_updated += found.files_added_or_updated;
        total.files_marked_missing += found.files_marked_missing;
        total.groups_total += found.groups_total;
        at.files_seen = found.files_found;
        at.groups_total = found.groups_total;

        if let Some(lookup) = lookup {
            at.phase = ScanPhase::Matching;
            send_progress(progress, at);
            let (matched, unmatched) =
                matcher::match_groups(&self.database, lookup, &groups).await?;
            placement::place_files(&self.database, lookup, root.id).await?;
            total.groups_matched += matched;
            total.groups_unmatched += unmatched;
            at.groups_matched = matched;
        }
        Ok(())
    }
}

fn send_progress(tx: Option<&mpsc::UnboundedSender<ScanProgress>>, at: &ScanProgress) {
    if let Some(tx) = tx {
        let _ = tx.send(at.clone());
    }
}
