// SPDX-License-Identifier: GPL-3.0-or-later

//! One installation, from the signed list to a copy that works.

use std::io::{self, ErrorKind};
use std::sync::Arc;

use moonreel_updates::ToolEntry;
use moonreel_updates::download::DownloadError;
use tokio_util::sync::CancellationToken;

use super::error::Space;
use super::running::Running;
use super::{Setup, SetupError, SetupPhase};
use crate::archive::{Shape, UnpackError, unpack};
use crate::managed::{ManagedTool, Program, Record, program_in};

/// Left free besides what is written: a disk without any room breaks more than this.
const SPARE: u64 = 50 * 1024 * 1024;

pub(super) async fn run(
    running: &Running,
    tool: ManagedTool,
    cancel: &CancellationToken,
) -> Result<(), SetupError> {
    let setup = &running.setup;
    let entry = tokio::select! {
        biased;
        () = cancel.cancelled() => return Err(SetupError::Cancelled(tool)),
        entry = setup.entry(tool) => entry?,
    };
    if setup.has(tool, &entry).await {
        setup.look_again(tool).await;
        return Ok(());
    }
    setup.check_space(tool, &entry).await?;

    let store = setup.parts.store.clone();
    let staged = blocking(tool, move || store.stage()).await?;
    running.enter(SetupPhase::Downloading);
    let updates = setup
        .parts
        .updates
        .as_ref()
        .ok_or(SetupError::NoList(tool))?;
    let verified = updates
        .fetch_tool(
            &entry,
            staged.folder(),
            |progress| running.downloaded(progress.received, progress.total),
            cancel,
        )
        .await
        .map_err(|error| of_download(tool, error))?;

    running.enter(SetupPhase::Unpacking);
    let (files, listed, stop) = (staged.files(), entry.clone(), cancel.clone());
    let unpacked = tokio::task::spawn_blocking(move || {
        let programs: Vec<&str> = listed.bin.iter().map(|program| &*program.path).collect();
        let shape = Shape {
            archive: listed.archive,
            keep: listed.keep.as_deref(),
            programs: &programs,
            largest: listed.unpacked_size,
        };
        let written = unpack(verified.file.try_clone()?, &shape, &files, &stop)?;
        if written < listed.unpacked_size {
            let expected = listed.unpacked_size;
            let reason = format!("{written} bytes instead of {expected}");
            return Err(UnpackError::Refused(reason));
        }
        Ok(())
    });
    match unpacked.await {
        Ok(result) => result.map_err(|error| of_unpacking(tool, error))?,
        Err(_) => return Err(SetupError::Stopped(tool)),
    }

    running.enter(SetupPhase::Testing);
    let bin: Vec<Program> = entry.bin.iter().map(program).collect();
    for asked in tool.programs() {
        let path = program_in(&staged.files(), &bin, *asked);
        let works = match path {
            Some(path) => setup.parts.discovery.accepts(*asked, &path).await,
            None => false,
        };
        if !works {
            return Err(SetupError::NotWorking(tool, asked.names()[0]));
        }
    }
    if cancel.is_cancelled() {
        return Err(SetupError::Cancelled(tool));
    }

    let record = Record {
        version: entry.version.clone(),
        sha256: entry.file.sha256.clone(),
        bin,
        installed_at: 0,
    };
    let _changing = setup.changing.lock().await;
    let store = setup.parts.store.clone();
    blocking(tool, move || store.commit(tool, staged, record)).await?;
    tracing::info!(
        tool = tool.name(),
        version = entry.version,
        "a tool was installed"
    );
    setup.look_again(tool).await;
    Ok(())
}

impl Setup {
    /// What the list has for this system. Gets a list first if there is none.
    async fn entry(&self, tool: ManagedTool) -> Result<Arc<ToolEntry>, SetupError> {
        let updates = self
            .parts
            .updates
            .as_ref()
            .ok_or(SetupError::NoList(tool))?;
        let list = || updates.list().borrow().list.clone();
        let list = match list() {
            Some(list) => list,
            None => {
                let got = updates.refresh_list().await;
                got.map_err(|error| SetupError::ListUnavailable(error.to_string()))?;
                list().ok_or_else(|| SetupError::ListUnavailable("there is none".into()))?
            }
        };
        let entry = super::status::listed(&list.manifest, tool);
        Ok(Arc::new(entry.ok_or(SetupError::NotListed(tool))?.clone()))
    }

    /// Whether this very copy is installed and works.
    async fn has(&self, tool: ManagedTool, entry: &ToolEntry) -> bool {
        let store = self.parts.store.clone();
        let read = tokio::task::spawn_blocking(move || store.installed(tool)).await;
        let Some(copy) = read.ok().flatten() else {
            return false;
        };
        if copy.record.sha256 != entry.file.sha256 {
            return false;
        }
        for asked in tool.programs() {
            let Some(path) = copy.program(*asked) else {
                return false;
            };
            if !self.parts.discovery.accepts(*asked, &path).await {
                return false;
            }
        }
        true
    }

    async fn check_space(&self, tool: ManagedTool, entry: &ToolEntry) -> Result<(), SetupError> {
        let (folder, look) = (self.parts.store.folder().to_owned(), self.parts.free_space);
        let looked = tokio::task::spawn_blocking(move || {
            std::fs::create_dir_all(&folder)?;
            look(&folder)
        });
        let free = match looked.await {
            Ok(Ok(free)) => free,
            // Then writing will show it.
            Ok(Err(error)) => {
                tracing::warn!(%error, "the free space is not known");
                return Ok(());
            }
            Err(_) => return Ok(()),
        };
        let needed = entry.file.size + entry.unpacked_size + SPARE;
        if free < needed {
            return Err(SetupError::DiskFull(tool, Some(Space { free, needed })));
        }
        Ok(())
    }
}

fn program(listed: &moonreel_updates::Program) -> Program {
    Program {
        name: listed.name.clone(),
        path: listed.path.clone(),
    }
}

async fn blocking<T: Send + 'static>(
    tool: ManagedTool,
    work: impl FnOnce() -> io::Result<T> + Send + 'static,
) -> Result<T, SetupError> {
    let done = tokio::task::spawn_blocking(work).await;
    done.unwrap_or_else(|error| Err(io::Error::other(error)))
        .map_err(|error| of_disk(tool, &error))
}

fn of_download(tool: ManagedTool, error: DownloadError) -> SetupError {
    match error {
        DownloadError::Cancelled => SetupError::Cancelled(tool),
        DownloadError::Unreachable(why) => SetupError::Download(tool, why),
        DownloadError::WrongFile(why) => SetupError::WrongFile(tool, why),
        DownloadError::Disk(error) => of_disk(tool, &error),
    }
}

fn of_unpacking(tool: ManagedTool, error: UnpackError) -> SetupError {
    match error {
        UnpackError::Cancelled => SetupError::Cancelled(tool),
        UnpackError::Refused(why) => SetupError::Unpack(tool, why),
        UnpackError::Io(error) => of_disk(tool, &error),
    }
}

fn of_disk(tool: ManagedTool, error: &io::Error) -> SetupError {
    match error.kind() {
        // Something else has filled it since it was looked at.
        ErrorKind::StorageFull | ErrorKind::QuotaExceeded => SetupError::DiskFull(tool, None),
        _ => SetupError::Write(tool, error.to_string()),
    }
}
