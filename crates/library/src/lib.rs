// SPDX-License-Identifier: GPL-3.0-or-later

//! Local-first anime library: strictly read-only folder scanning, real-world anime
//! filename/folder parsing, and franchise-aware AniList matching (docs/04-local-library.md).

pub mod error;
pub mod matcher;
pub mod parser;
pub mod scanner;
pub mod watcher;

use std::path::Path;

use moonreel_common::ids::AnilistId;
use moonreel_common::time::unix_now;
use moonreel_storage::{Database, LibraryRoot, LocalGroup, MatchStatus};
use tokio::sync::mpsc;

pub use error::LibraryError;
pub use matcher::{CandidateShow, MetadataLookup, RelatedShow};
pub use parser::{ParsedFile, ParsedFolder, parse_folder_name, parse_video_stem};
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

    /// Scans all enabled library roots read-only and matches unlinked groups via `lookup`.
    pub async fn scan_all(
        &self,
        lookup: Option<&dyn MetadataLookup>,
        progress: Option<&mpsc::UnboundedSender<ScanProgress>>,
    ) -> Result<ScanSummary, LibraryError> {
        let roots = self.database.library_roots().await?;
        let mut total = ScanSummary::default();

        for root in roots.into_iter().filter(|r| r.enabled) {
            send_progress(
                progress,
                ScanProgress {
                    root_id: root.id,
                    root_label: root.label.clone(),
                    phase: ScanPhase::Walking,
                    files_seen: 0,
                    groups_total: 0,
                    groups_matched: 0,
                },
            );

            let (groups, root_summary) = match scanner::scan_root(&self.database, &root).await {
                Ok(scanned) => scanned,
                Err(LibraryError::RootNotFound(missing_path)) => {
                    tracing::warn!(
                        root_id = root.id,
                        path = %missing_path,
                        "skipping unavailable library root during scan"
                    );
                    send_progress(
                        progress,
                        ScanProgress {
                            root_id: root.id,
                            root_label: root.label.clone(),
                            phase: ScanPhase::Done,
                            files_seen: 0,
                            groups_total: 0,
                            groups_matched: 0,
                        },
                    );
                    continue;
                }
                Err(err) => return Err(err),
            };
            total.roots_scanned += root_summary.roots_scanned;
            total.files_found += root_summary.files_found;
            total.files_added_or_updated += root_summary.files_added_or_updated;
            total.files_marked_missing += root_summary.files_marked_missing;
            total.groups_total += root_summary.groups_total;

            let mut matched = 0u32;
            let mut unmatched = 0u32;
            if let Some(lookup) = lookup {
                send_progress(
                    progress,
                    ScanProgress {
                        root_id: root.id,
                        root_label: root.label.clone(),
                        phase: ScanPhase::Matching,
                        files_seen: root_summary.files_found,
                        groups_total: root_summary.groups_total,
                        groups_matched: 0,
                    },
                );
                let (m, u) = matcher::match_groups(&self.database, lookup, &groups).await?;
                matched = m;
                unmatched = u;
            }
            total.groups_matched += matched;
            total.groups_unmatched += unmatched;

            send_progress(
                progress,
                ScanProgress {
                    root_id: root.id,
                    root_label: root.label.clone(),
                    phase: ScanPhase::Done,
                    files_seen: root_summary.files_found,
                    groups_total: root_summary.groups_total,
                    groups_matched: matched,
                },
            );
        }

        Ok(total)
    }
}

fn send_progress(tx: Option<&mpsc::UnboundedSender<ScanProgress>>, event: ScanProgress) {
    if let Some(tx) = tx {
        let _ = tx.send(event);
    }
}
