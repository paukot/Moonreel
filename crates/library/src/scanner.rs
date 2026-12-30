// SPDX-License-Identifier: GPL-3.0-or-later

//! Strictly read-only recursive folder scanner with incremental fingerprinting
//! (docs/04-local-library.md, G70).

use std::collections::{BTreeMap, HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::time::UNIX_EPOCH;

use moonreel_common::time::unix_now;
use moonreel_storage::{
    Database, GroupKind, LibraryRoot, LocalGroup, LocalMediaFile, MediaFileKind, NewLocalGroup,
    NewLocalMediaFile,
};
use serde::Serialize;
use ts_rs::TS;

use crate::error::LibraryError;
use crate::parser::{
    ParsedFolder, Place, is_extra_dir_name, is_subtitle_extension, is_video_extension,
    parse_folder_name, parse_video_stem,
};

/// Live scan progress emitted to the frontend.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[ts(export)]
pub struct ScanProgress {
    pub root_id: i64,
    pub root_label: String,
    pub phase: ScanPhase,
    pub files_seen: u32,
    pub groups_total: u32,
    pub groups_matched: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, TS)]
#[ts(export)]
#[serde(rename_all = "snake_case")]
pub enum ScanPhase {
    Walking,
    Matching,
    Done,
}

/// Summary returned when a scan completes.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, TS)]
#[ts(export)]
pub struct ScanSummary {
    pub roots_scanned: u32,
    pub files_found: u32,
    pub files_added: u32,
    pub files_added_or_updated: u32,
    pub files_marked_missing: u32,
    pub groups_total: u32,
    pub groups_matched: u32,
    pub groups_unmatched: u32,
}

#[derive(Debug, Clone)]
struct DiscoveredFile {
    abs_path: PathBuf,
    rel_group_key: String,
    group_dir_name: Option<String>,
    in_extras_dir: bool,
    size_bytes: u64,
    mtime_unix: i64,
    sidecar_path: Option<PathBuf>,
}

/// Walks a single library root strictly read-only on a blocking thread.
pub async fn scan_root(
    database: &Database,
    root: &LibraryRoot,
) -> Result<(Vec<LocalGroup>, ScanSummary), LibraryError> {
    let root_path = PathBuf::from(&root.path);
    if !tokio::fs::try_exists(&root_path).await.unwrap_or(false) {
        return Err(LibraryError::RootNotFound(root.path.clone()));
    }

    let walk_root = root_path.clone();
    let discovered = tokio::task::spawn_blocking(move || walk_read_only(&walk_root))
        .await
        .map_err(|err| LibraryError::ScanIo(std::io::Error::other(err.to_string())))??;

    let existing_files = database.local_files_for_root(root.id).await?;
    let existing_by_path: HashMap<&str, &LocalMediaFile> = existing_files
        .iter()
        .map(|file| (file.path.as_str(), file))
        .collect();

    // Group discovered files by `rel_group_key`.
    let mut by_group: BTreeMap<String, Vec<DiscoveredFile>> = BTreeMap::new();
    for item in discovered {
        by_group
            .entry(item.rel_group_key.clone())
            .or_default()
            .push(item);
    }

    let now = unix_now();
    let mut seen_paths: HashSet<String> = HashSet::new();
    let mut groups: Vec<LocalGroup> = Vec::with_capacity(by_group.len());
    let mut summary = ScanSummary {
        roots_scanned: 1,
        ..ScanSummary::default()
    };

    for (rel_key, files) in by_group {
        let group_spec = build_group_spec(root.id, &rel_key, &files);
        let stored_group = database.upsert_local_group(&group_spec, now).await?;

        let videos = files.iter().filter(|file| !file.in_extras_dir).count();

        for file in &files {
            let path_str = file.abs_path.to_string_lossy().into_owned();
            seen_paths.insert(path_str.clone());
            summary.files_found += 1;

            let current_sidecar = file
                .sidecar_path
                .as_ref()
                .map(|p| p.to_string_lossy().into_owned());

            let stem = file
                .abs_path
                .file_stem()
                .and_then(|s| s.to_str())
                .unwrap_or_default();
            let place = match file.in_extras_dir {
                true => Place::Extras,
                false if videos > 1 => Place::Series,
                false => Place::Alone,
            };
            let parsed = parse_video_stem(stem, place);

            // Nothing is written for a file that is as it was. What its name says can change
            // without it: with the videos beside it, and with what the parser understands.
            let old = existing_by_path.get(path_str.as_str());
            if old.is_some_and(|old| {
                old.size_bytes == file.size_bytes
                    && old.mtime_unix == file.mtime_unix
                    && !old.missing
                    && old.sidecar_path == current_sidecar
                    && old.file_episode == parsed.episode
                    && old.kind == parsed.kind
            }) {
                continue;
            }

            let new_file = NewLocalMediaFile {
                group_id: stored_group.id,
                anilist_id: stored_group.anilist_id,
                path: path_str,
                size_bytes: file.size_bytes,
                mtime_unix: file.mtime_unix,
                episode: parsed.episode,
                kind: parsed.kind,
                variant: parsed.variant,
                sidecar_path: current_sidecar,
                resolution: parsed.resolution,
                audio_tags: parsed.audio_tags,
                video_codec: parsed.video_codec,
                release_group: parsed.release_group,
            };
            database.upsert_local_file(&new_file, now).await?;
            summary.files_added += u32::from(old.is_none());
            summary.files_added_or_updated += 1;
        }

        groups.push(stored_group);
    }

    // Mark any previously indexed files under this root that vanished from disk as missing.
    for file in &existing_files {
        if !seen_paths.contains(&file.path) && !file.missing {
            database.mark_local_file_missing(file.id, true).await?;
            summary.files_marked_missing += 1;
        }
    }

    database.mark_root_scanned(root.id, now).await?;
    summary.groups_total = u32::try_from(groups.len()).unwrap_or(u32::MAX);
    Ok((groups, summary))
}

fn build_group_spec(root_id: i64, rel_key: &str, files: &[DiscoveredFile]) -> NewLocalGroup {
    // Standalone file at root: rel_key is the filename itself and group_dir_name is None.
    if let Some(first) = files.first()
        && first.group_dir_name.is_none()
    {
        let stem = first
            .abs_path
            .file_stem()
            .and_then(|s| s.to_str())
            .unwrap_or(rel_key);
        let parsed = parse_video_stem(stem, Place::Alone);
        let inferred_kind = match parsed.kind {
            MediaFileKind::Movie => GroupKind::Movie,
            MediaFileKind::Ova => GroupKind::Ova,
            MediaFileKind::Special => GroupKind::Special,
            MediaFileKind::Episode | MediaFileKind::Extra => GroupKind::Series,
        };
        return NewLocalGroup {
            root_id,
            rel_path: rel_key.to_owned(),
            parsed_title: parsed.title,
            parsed_season: parsed.season,
            parsed_part: parsed.part,
            parsed_year: parsed.year,
            inferred_kind,
        };
    }

    let dir_name = files
        .first()
        .and_then(|f| f.group_dir_name.as_deref())
        .unwrap_or(rel_key);
    let mut parsed = parse_folder_name(dir_name);
    if !parsed.names_show
        && let Some(show) = show_above(rel_key)
    {
        parsed.title = show.title;
        // `Show S01+Movies` does not say that the films are its first season.
        if parsed.inferred_kind != GroupKind::Movie {
            parsed.season = parsed.season.or(show.season);
        }
        parsed.year = parsed.year.or(show.year);
    }
    NewLocalGroup {
        root_id,
        rel_path: rel_key.to_owned(),
        parsed_title: parsed.title,
        parsed_season: parsed.season,
        parsed_part: parsed.part,
        parsed_year: parsed.year,
        inferred_kind: parsed.inferred_kind,
    }
}

/// The nearest folder above that names a show, within the library folder.
fn show_above(rel_key: &str) -> Option<ParsedFolder> {
    Path::new(rel_key)
        .ancestors()
        .skip(1)
        .filter_map(|folder| folder.file_name()?.to_str())
        .map(parse_folder_name)
        .find(|folder| folder.names_show)
}

/// Pure read-only directory walk. Never writes, renames or modifies anything.
/// Follows symlinks safely with canonical-path cycle detection.
fn walk_read_only(root: &Path) -> Result<Vec<DiscoveredFile>, std::io::Error> {
    let mut results = Vec::new();
    let mut visited_dirs = HashSet::new();
    if let Ok(canonical) = std::fs::canonicalize(root) {
        visited_dirs.insert(canonical);
    }
    walk_dir(root, root, &mut visited_dirs, &mut results)?;
    Ok(results)
}

fn walk_dir(
    root: &Path,
    dir: &Path,
    visited_dirs: &mut HashSet<PathBuf>,
    out: &mut Vec<DiscoveredFile>,
) -> Result<(), std::io::Error> {
    let entries = match std::fs::read_dir(dir) {
        Ok(entries) => entries,
        Err(err) => {
            tracing::warn!(path = %dir.display(), %err, "skipping unreadable directory");
            return Ok(());
        }
    };

    let mut subdirs: Vec<PathBuf> = Vec::new();
    let mut videos: Vec<(PathBuf, u64, i64)> = Vec::new();
    let mut subtitles: Vec<PathBuf> = Vec::new();

    for entry in entries.flatten() {
        let path = entry.path();
        let Ok(file_type) = entry.file_type() else {
            continue;
        };
        // Skip hidden dotfiles/dotdirs (e.g. `.Trash`, `.stfolder`).
        if path
            .file_name()
            .and_then(|n| n.to_str())
            .is_some_and(|n| n.starts_with('.'))
        {
            continue;
        }
        let is_symlink = file_type.is_symlink();
        let resolved_meta = if is_symlink {
            std::fs::metadata(&path).ok()
        } else {
            None
        };
        let is_dir = file_type.is_dir() || resolved_meta.as_ref().is_some_and(|m| m.is_dir());
        let is_file = file_type.is_file() || resolved_meta.as_ref().is_some_and(|m| m.is_file());

        if is_dir {
            if let Ok(canonical) = std::fs::canonicalize(&path) {
                if !visited_dirs.insert(canonical) {
                    continue;
                }
            } else if is_symlink {
                continue;
            }
            subdirs.push(path);
        } else if is_file {
            let ext = path
                .extension()
                .and_then(|e| e.to_str())
                .unwrap_or_default();
            if is_video_extension(ext) {
                let meta = resolved_meta.or_else(|| entry.metadata().ok());
                if let Some(meta) = meta {
                    let mtime = meta
                        .modified()
                        .ok()
                        .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
                        .and_then(|d| i64::try_from(d.as_secs()).ok())
                        .unwrap_or(0);
                    videos.push((path, meta.len(), mtime));
                }
            } else if is_subtitle_extension(ext) {
                subtitles.push(path);
            }
        }
    }

    // Determine group key for videos in this directory.
    let rel_dir = dir.strip_prefix(root).unwrap_or(Path::new(""));
    let dir_name = dir
        .file_name()
        .and_then(|n| n.to_str())
        .map(ToOwned::to_owned);
    let in_extras = dir_name.as_deref().is_some_and(is_extra_dir_name);

    for (video_path, size_bytes, mtime_unix) in videos {
        let sidecar = find_sidecar(&video_path, &subtitles);
        let (rel_group_key, group_dir_name) = if rel_dir.as_os_str().is_empty() {
            // Standalone file directly inside the root folder (e.g. a movie `.mkv`)
            let file_name = video_path
                .file_name()
                .and_then(|n| n.to_str())
                .unwrap_or_default()
                .to_owned();
            (file_name, None)
        } else if in_extras
            && let Some(parent_rel) = rel_dir.parent()
            && !parent_rel.as_os_str().is_empty()
        {
            // Attach `Extras/` files to their parent show/season group.
            let parent_name = parent_rel
                .file_name()
                .and_then(|n| n.to_str())
                .map(ToOwned::to_owned);
            (parent_rel.to_string_lossy().into_owned(), parent_name)
        } else {
            (rel_dir.to_string_lossy().into_owned(), dir_name.clone())
        };

        out.push(DiscoveredFile {
            abs_path: video_path,
            rel_group_key,
            group_dir_name,
            in_extras_dir: in_extras,
            size_bytes,
            mtime_unix,
            sidecar_path: sidecar,
        });
    }

    for subdir in subdirs {
        walk_dir(root, &subdir, visited_dirs, out)?;
    }
    Ok(())
}

fn find_sidecar(video_path: &Path, subtitles: &[PathBuf]) -> Option<PathBuf> {
    let stem = video_path.file_stem()?.to_str()?;
    let prefix = format!("{stem}.");
    subtitles
        .iter()
        .find(|sub| {
            sub.file_stem()
                .and_then(|s| s.to_str())
                .is_some_and(|s| s == stem || s.starts_with(&prefix))
        })
        .cloned()
}
