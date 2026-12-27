// SPDX-License-Identifier: GPL-3.0-or-later

//! The way to mpv's control socket.

use std::io;
use std::path::Path;

use tokio::io::{AsyncRead, AsyncWrite};

pub trait Stream: AsyncRead + AsyncWrite + Send + Unpin {}

impl<T: AsyncRead + AsyncWrite + Send + Unpin> Stream for T {}

pub async fn connect(socket: &Path) -> io::Result<Box<dyn Stream>> {
    Ok(Box::new(tokio::net::UnixStream::connect(socket).await?))
}

/// Makes the folder of the socket. Whoever can open the socket can make mpv run programs, so
/// the folder is closed to everybody else, also when it was there before.
pub async fn private_folder(folder: &Path) -> io::Result<()> {
    use std::fs::Permissions;
    use std::os::unix::fs::PermissionsExt;

    let mut builder = tokio::fs::DirBuilder::new();
    builder.recursive(true).mode(0o700).create(folder).await?;
    // A link could lead to a folder of somebody else.
    if !tokio::fs::symlink_metadata(folder).await?.is_dir() {
        return Err(io::ErrorKind::NotADirectory.into());
    }
    // Refused by the system when the folder belongs to another user.
    tokio::fs::set_permissions(folder, Permissions::from_mode(0o700)).await
}
