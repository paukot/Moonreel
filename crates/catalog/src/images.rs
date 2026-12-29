// SPDX-License-Identifier: GPL-3.0-or-later

//! Posters and banners, fetched once and kept in the cache folder
//! (docs/03-architecture.md, Images). The page names a picture by the show's ID and a size:
//! which address that stands for, and where the file lies, is known here only.

use std::collections::HashMap;
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

use moonreel_common::http::{Connection, HttpError};
use moonreel_common::ids::AnilistId;
use moonreel_common::picture;
use moonreel_common::time::unix_now;
use moonreel_storage::settings::SettingsStore;
use moonreel_storage::{CachedImage, Database, Picture};
use sha2::{Digest, Sha256};
use tokio::sync::{Mutex as AsyncMutex, RwLock};

use crate::CatalogError;

/// Far above any poster or banner.
const LARGEST_IMAGE: u64 = 8 * 1024 * 1024;
const DOWNLOAD_TIMEOUT: Duration = Duration::from_secs(30);
/// A hit marks its picture as used no more often than this, to spare the database.
const MARKED_AS_USED_EVERY: i64 = 3600;

/// What a request of the image protocol asks for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ImageRoute {
    id: AnilistId,
    picture: Picture,
}

impl ImageRoute {
    /// `cover/<id>/large`, `cover/<id>/extra_large` or `banner/<id>`. Nothing else is taken.
    pub fn parse(route: &str) -> Option<Self> {
        let mut parts = route.split('/');
        let kind = parts.next()?;
        let id = parts.next()?;
        // `parse` alone would take a sign.
        if !id.bytes().all(|byte| byte.is_ascii_digit()) {
            return None;
        }
        let id = AnilistId(id.parse().ok()?);
        let picture = match (kind, parts.next()) {
            ("cover", Some("large")) => Picture::Cover,
            ("cover", Some("extra_large")) => Picture::CoverExtraLarge,
            ("banner", None) => Picture::Banner,
            _ => return None,
        };
        parts.next().is_none().then_some(Self { id, picture })
    }

    fn key(self) -> String {
        let id = self.id.0;
        match self.picture {
            Picture::Cover => format!("cover:{id}:large"),
            Picture::CoverExtraLarge => format!("cover:{id}:extra_large"),
            Picture::Banner => format!("banner:{id}"),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Image {
    pub bytes: Vec<u8>,
    pub mime: &'static str,
}

#[derive(Debug)]
pub(crate) struct ImageCache {
    database: Database,
    settings: Arc<SettingsStore>,
    connection: Connection,
    folder: PathBuf,
    /// One download at a time for each picture.
    downloads: Mutex<HashMap<String, Arc<AsyncMutex<()>>>>,
    /// Held for reading while a file is written, so that a sweep does not take it for one that
    /// nothing names.
    writing: RwLock<()>,
}

impl ImageCache {
    pub(crate) fn new(
        database: Database,
        settings: Arc<SettingsStore>,
        connection: Connection,
        folder: PathBuf,
    ) -> Self {
        Self {
            database,
            settings,
            connection,
            folder,
            downloads: Mutex::default(),
            writing: RwLock::default(),
        }
    }

    pub(crate) async fn get(&self, route: ImageRoute) -> Result<Image, CatalogError> {
        let url = self.database.picture_url(route.id, route.picture).await?;
        let url = url.ok_or_else(|| failed("there is no address for it"))?;
        let key = route.key();
        if let Some(image) = self.kept(&key, &url).await? {
            return Ok(image);
        }
        let download = self.download_of(&key);
        let result = {
            let _one = download.lock().await;
            // Read again: while this one waited, another request may have fetched the picture,
            // or the show may have been removed with all that was stored of it.
            let now = self.database.picture_url(route.id, route.picture).await?;
            if now.as_ref() != Some(&url) {
                Err(failed("its address is gone or has changed"))
            } else {
                match self.kept(&key, &url).await? {
                    Some(image) => Ok(image),
                    None => self.fetch(&key, &url).await,
                }
            }
        };
        self.done_with(&key, &download);
        result
    }

    /// The file of a show's cover, which is fetched first when it is not there.
    pub(crate) async fn poster(&self, id: AnilistId) -> Result<PathBuf, CatalogError> {
        let route = ImageRoute {
            id,
            picture: Picture::Cover,
        };
        self.get(route).await?;
        let row = self.database.image(&route.key()).await?;
        let row = row.ok_or_else(|| failed("it was not kept"))?;
        Ok(self.folder.join(row.file))
    }

    /// Fetches and caches an `https://s4.anilist.co/` portrait or recommendation cover on disk.
    pub(crate) async fn anilist_asset(&self, url: &str) -> Result<Image, CatalogError> {
        if !url.starts_with("https://s4.anilist.co/") {
            return Err(CatalogError::NotFound);
        }
        let digest = hex::encode(Sha256::digest(url.as_bytes()));
        let dir = self.folder.join("assets");
        let path = dir.join(&digest);
        if let Ok(bytes) = tokio::fs::read(&path).await
            && let Some(mime) = sniff(&bytes)
        {
            return Ok(Image { bytes, mime });
        }
        let client = self
            .connection
            .client()
            .ok_or_else(|| CatalogError::Network("no connection".into()))?;
        let response = client
            .get(url)
            .map_err(|e: HttpError| CatalogError::Network(e.to_string()))?
            .timeout(DOWNLOAD_TIMEOUT)
            .send()
            .await
            .map_err(|e| CatalogError::Network(e.to_string()))?;
        if !response.status().is_success() {
            return Err(CatalogError::NotFound);
        }
        let bytes = response
            .bytes()
            .await
            .map_err(|e| CatalogError::Network(e.to_string()))?;
        if bytes.len() as u64 > LARGEST_IMAGE {
            return Err(CatalogError::NotFound);
        }
        let bytes = bytes.to_vec();
        let mime = sniff(&bytes).ok_or(CatalogError::NotFound)?;
        let _ = tokio::fs::create_dir_all(&dir).await;
        let _ = tokio::fs::write(&path, &bytes).await;
        Ok(Image { bytes, mime })
    }

    /// Removes the pictures of a show, with their rows. One that is being downloaded goes when
    /// the download ends, which the caller does not wait for.
    pub(crate) async fn forget(self: &Arc<Self>, id: AnilistId) -> Result<(), CatalogError> {
        for picture in [Picture::Cover, Picture::CoverExtraLarge, Picture::Banner] {
            let key = ImageRoute { id, picture }.key();
            let download = self.download_of(&key);
            if let Ok(_free) = download.try_lock() {
                self.remove(&key).await?;
            } else {
                let (images, download, key) = (self.clone(), download.clone(), key.clone());
                tokio::spawn(async move {
                    let removed = {
                        let _ended = download.lock().await;
                        images.remove(&key).await
                    };
                    if let Err(error) = removed {
                        tracing::warn!(%error, "a picture of a removed show stays");
                    }
                    images.done_with(&key, &download);
                });
            }
            self.done_with(&key, &download);
        }
        Ok(())
    }

    async fn remove(&self, key: &str) -> Result<(), CatalogError> {
        if let Some(row) = self.database.image(key).await? {
            self.database.remove_image(key).await?;
            self.remove_unnamed(&row.file).await?;
        }
        Ok(())
    }

    /// The lock that everything about one picture takes.
    fn download_of(&self, key: &str) -> Arc<AsyncMutex<()>> {
        let mut downloads = self
            .downloads
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        downloads.entry(key.into()).or_default().clone()
    }

    fn done_with(&self, key: &str, download: &Arc<AsyncMutex<()>>) {
        let mut downloads = self
            .downloads
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        // The map's and the caller's: nobody else waits.
        if Arc::strong_count(download) == 2 {
            downloads.remove(key);
        }
    }

    /// The cached picture of `url`, if the file is there and is a picture.
    async fn kept(&self, key: &str, url: &str) -> Result<Option<Image>, CatalogError> {
        let Some(row) = self.database.image(key).await?.filter(|row| row.url == url) else {
            return Ok(None);
        };
        let Ok(bytes) = tokio::fs::read(self.folder.join(&row.file)).await else {
            return Ok(None);
        };
        let Some(mime) = sniff(&bytes) else {
            return Ok(None);
        };
        let now = unix_now();
        if now - row.last_used_at >= MARKED_AS_USED_EVERY
            && let Err(error) = self.database.use_image(key, now).await
        {
            tracing::debug!(%error, "a picture was not marked as used");
        }
        Ok(Some(Image { bytes, mime }))
    }

    async fn fetch(&self, key: &str, url: &str) -> Result<Image, CatalogError> {
        let bytes = self.download(url).await?;
        let mime = sniff(&bytes).ok_or_else(|| failed("the answer is not a picture"))?;
        // A picture that cannot be kept is still shown.
        if let Err(error) = self.keep(key, url, &bytes).await {
            tracing::warn!(%error, "a picture was not cached");
        }
        Ok(Image { bytes, mime })
    }

    async fn download(&self, url: &str) -> Result<Vec<u8>, CatalogError> {
        let client = self.connection.client();
        let client = client.ok_or_else(|| failed("there is no connection to use"))?;
        let request = client.get(url).map_err(|error| failed(error.to_string()))?;
        let mut response = request
            .timeout(DOWNLOAD_TIMEOUT)
            .send()
            .await
            // Names the host a redirect was refused for, and never the whole address.
            .map_err(|error| failed(HttpError::from(error).to_string()))?;
        if !response.status().is_success() {
            return Err(failed(format!("HTTP {}", response.status())));
        }
        let too_large = || failed("the picture is too large");
        if response
            .content_length()
            .is_some_and(|length| length > LARGEST_IMAGE)
        {
            return Err(too_large());
        }
        let mut bytes = Vec::new();
        // The length a server names is not the length it sends.
        while let Some(chunk) = response
            .chunk()
            .await
            .map_err(|error| failed(error.without_url().to_string()))?
        {
            bytes.extend_from_slice(&chunk);
            if bytes.len() as u64 > LARGEST_IMAGE {
                return Err(too_large());
            }
        }
        Ok(bytes)
    }

    async fn keep(&self, key: &str, url: &str, bytes: &[u8]) -> Result<(), CatalogError> {
        let _writing = self.writing.read().await;
        let name = hex::encode(Sha256::digest(url));
        let file = format!("{}/{name}", &name[..2]);
        let target = self.folder.join(&file);
        let content = bytes.to_vec();
        tokio::task::spawn_blocking(move || write_new(&target, &content))
            .await
            .map_err(|error| failed(error.to_string()))?
            .map_err(|error| failed(error.to_string()))?;
        let before = self.database.image(key).await?;
        self.database
            .put_image(&CachedImage {
                key: key.into(),
                url: url.into(),
                file: file.clone(),
                bytes: i64::try_from(bytes.len()).unwrap_or(i64::MAX),
                last_used_at: unix_now(),
            })
            .await?;
        // The picture had another address before.
        if let Some(before) = before.filter(|before| before.file != file) {
            self.remove_unnamed(&before.file).await?;
        }
        self.make_room(key).await
    }

    /// Removes the pictures used longest ago until the cache is within its limit. The one
    /// under `keep` stays.
    async fn make_room(&self, keep: &str) -> Result<(), CatalogError> {
        let limit = i64::from(self.settings.current().image_cache_mb) * 1024 * 1024;
        let mut size = self.database.images_size().await?;
        if size <= limit {
            return Ok(());
        }
        for image in self.database.images_by_use().await? {
            if size <= limit {
                break;
            }
            if image.key != keep {
                self.database.remove_image(&image.key).await?;
                self.remove_unnamed(&image.file).await?;
                size -= image.bytes;
            }
        }
        Ok(())
    }

    /// Deletes a file that no row names any more. The sweep at the next
    /// start takes one that refuses to go.
    async fn remove_unnamed(&self, file: &str) -> Result<(), CatalogError> {
        if !self.database.image_files().await?.contains(file)
            && let Err(error) = tokio::fs::remove_file(self.folder.join(file)).await
        {
            tracing::debug!(%error, "a picture's file stays for now");
        }
        Ok(())
    }

    /// Forgets every picture and deletes its file. One comes back when it is shown again.
    pub(crate) async fn clear(&self) -> Result<(), CatalogError> {
        let _writing = self.writing.write().await;
        self.database.remove_all_images().await?;
        self.delete_unnamed_files().await;
        Ok(())
    }

    /// Deletes every picture of the cache that no row names, such as what a crash left.
    pub(crate) async fn sweep(&self) {
        let _writing = self.writing.write().await;
        self.delete_unnamed_files().await;
    }

    /// Only files with the names Moonreel gives. The caller holds `writing`.
    async fn delete_unnamed_files(&self) {
        let named = match self.database.image_files().await {
            Ok(named) => named,
            Err(error) => return tracing::warn!(%error, "the picture cache was not swept"),
        };
        let folder = self.folder.clone();
        let swept = tokio::task::spawn_blocking(move || {
            for file in picture::cached_files(&folder) {
                if !named.contains(&file.name)
                    && let Err(error) = std::fs::remove_file(&file.path)
                {
                    tracing::debug!(%error, "a file of the picture cache stays");
                }
            }
        });
        if let Err(error) = swept.await {
            tracing::warn!(%error, "the picture cache was not swept");
        }
    }
}

/// Puts a whole file in place at once. A file that is there already has the same address and
/// so the same content: it is left, which also never replaces a file that is open.
fn write_new(target: &Path, content: &[u8]) -> io::Result<()> {
    let folder = target
        .parent()
        .ok_or_else(|| io::Error::other("a picture without a folder"))?;
    std::fs::create_dir_all(folder)?;
    let mut file = tempfile::Builder::new()
        .prefix(picture::PARTIAL_PREFIX)
        .tempfile_in(folder)?;
    file.write_all(content)?;
    file.as_file().sync_all()?;
    match file.persist_noclobber(target) {
        Ok(_) => Ok(()),
        Err(error) if error.error.kind() == io::ErrorKind::AlreadyExists => {
            // Unless it was damaged, which made this download happen.
            if std::fs::read(target).is_ok_and(|there| sniff(&there).is_none()) {
                std::fs::remove_file(target)?;
                error.file.persist_noclobber(target)?;
            }
            Ok(())
        }
        Err(error) => Err(error.error),
    }
}

/// What kind of picture the bytes are, by how they begin: a server's word for it is not taken.
fn sniff(bytes: &[u8]) -> Option<&'static str> {
    if bytes.starts_with(&[0xFF, 0xD8, 0xFF]) {
        Some("image/jpeg")
    } else if bytes.starts_with(b"\x89PNG\r\n\x1a\n") {
        Some("image/png")
    } else if bytes.starts_with(b"GIF87a") || bytes.starts_with(b"GIF89a") {
        Some("image/gif")
    } else if bytes.len() >= 12 && &bytes[..4] == b"RIFF" && &bytes[8..12] == b"WEBP" {
        Some("image/webp")
    } else if bytes.len() >= 12 && &bytes[4..12] == b"ftypavif" {
        Some("image/avif")
    } else {
        None
    }
}

fn failed(what: impl Into<String>) -> CatalogError {
    CatalogError::Image(what.into())
}

#[cfg(test)]
#[path = "images_test.rs"]
mod images_test;
