// SPDX-License-Identifier: GPL-3.0-or-later
//! The updates of the app itself, put together from what the host knows. The rules are those of
//! `crates/updates`; here is what needs Tauri's plugin: fetching a new version and checking its
//! signature.

use std::sync::Arc;

use moonreel_common::error::CommandError;
use moonreel_common::http::HttpClient;
use moonreel_common::time::unix_now;
use moonreel_storage::settings::SettingsStore;
use moonreel_updates::{AppPlaces, AppUpdates, AppUpdatesParts, RunningImage};
use tauri::{AppHandle, Emitter};

use crate::engine::forward;
use crate::events::APP_UPDATE_EVENT;
use crate::lifecycle;
use crate::overrides::Overrides;
use crate::state::AppState;

/// What is known of a newer version, and whom this run asks for one.
pub struct Updater {
    pub service: Arc<AppUpdates>,
    origin: Origin,
    /// What a new version takes the place of. None when this copy cannot do that.
    #[cfg_attr(
        not(feature = "managed-downloads"),
        expect(dead_code, reason = "such a build only announces")
    )]
    image: Option<RunningImage>,
}

impl Updater {
    /// Asks nobody yet.
    pub fn new(settings: Arc<SettingsStore>, version: &str, overrides: &Overrides) -> Self {
        let origin = Origin::of_this_run(overrides);
        let http = origin.client(version, &settings.current().proxy);
        let image = cfg!(feature = "managed-downloads")
            .then(|| origin.image())
            .flatten();
        if let Some(image) = &image {
            image.remove_leftover();
        }
        let service = Arc::new(AppUpdates::new(AppUpdatesParts {
            settings,
            version: version.into(),
            places: origin.places(),
            can_install: image.is_some(),
            repository: env!("CARGO_PKG_REPOSITORY").into(),
            http,
        }));
        Self {
            service,
            origin,
            image,
        }
    }

    /// Takes the setting `network.proxy` from the next request on.
    pub fn set_proxy(&self, version: &str, proxy: &str) {
        self.service.set_client(self.origin.client(version, proxy));
    }
}

/// The schedule. Beside the start, which does not wait for it.
pub fn begin(updates: &Arc<AppUpdates>, accepted: impl Future<Output = ()> + Send + 'static) {
    let updates = updates.clone();
    tauri::async_runtime::spawn(async move {
        accepted.await;
        updates.run(unix_now).await;
    });
}

pub fn forward_events(app: &AppHandle, updates: &AppUpdates) {
    let app = app.clone();
    tauri::async_runtime::spawn(forward(updates.changes(), move |update| {
        // An event that cannot be sent has no page to reach.
        let _ = app.emit(APP_UPDATE_EVENT, update);
    }));
}

/// What the restart after an installation would interrupt, as an error for the page to ask about.
pub async fn check_busy(state: &AppState) -> Result<(), CommandError> {
    let downloads = match state.downloads() {
        Ok(downloads) => downloads.list().await?.queue.active,
        Err(_) => 0,
    };
    let plays = state
        .player()
        .is_ok_and(|player| lifecycle::goes_on(&player.snapshots().borrow()));
    if downloads == 0 && !plays {
        return Ok(());
    }
    Err(CommandError::new("updates.app_busy")
        .with_number("downloads", downloads.into())
        .with_number("playing", u8::from(plays).into()))
}

#[cfg(feature = "managed-downloads")]
pub use install::{install, plugin};

/// A build that downloads no programs only says that there is a newer version.
#[cfg(not(feature = "managed-downloads"))]
pub fn install(_app: &AppHandle, _state: &AppState) -> Result<(), CommandError> {
    Err(CommandError::new("updates.app_unsupported_install"))
}

#[cfg(feature = "managed-downloads")]
mod install {
    use moonreel_common::error::CommandError;
    use moonreel_common::http::{HttpClient, HttpError};
    use moonreel_updates::{AppInstall, AppInstallError, RunningImage};
    use tauri::plugin::TauriPlugin;
    use tauri::{AppHandle, Manager, Runtime, Url};
    use tauri_plugin_updater::{Error, UpdaterExt};
    use tokio::sync::Notify;

    use crate::lifecycle;
    use crate::state::AppState;

    /// An AppImage has less than half of it. What comes is kept in memory until it is checked.
    const LARGEST_FILE: u64 = 512 * 1024 * 1024;
    /// The plugin wants an address to ask for versions, and is never told to ask.
    const NEVER_ASKED: &str = "https://github.com/";

    /// It is only asked from Rust, and gets no permission for the page.
    pub fn plugin<R: Runtime>() -> TauriPlugin<R, tauri_plugin_updater::Config> {
        tauri_plugin_updater::Builder::new().build()
    }

    /// Begins to put the offered version in the place of this one. What becomes of it is told
    /// by the status, and at its end Moonreel starts again.
    pub fn install(app: &AppHandle, state: &AppState) -> Result<(), CommandError> {
        let updater = state.updater()?;
        let (Some(image), Some(key), Some(http)) = (
            updater.image.clone(),
            updater.origin.key(),
            updater.service.client(),
        ) else {
            return Err(CommandError::new("updates.app_unsupported_install"));
        };
        // Before anything is fetched for nothing.
        image.check()?;
        let Some(install) = updater.service.begin_install() else {
            // There is nothing to install, or it is being installed.
            return Ok(());
        };
        let app = app.clone();
        tauri::async_runtime::spawn(async move {
            carry_out(&app, install, image, &key, http).await;
        });
        Ok(())
    }

    async fn carry_out(
        app: &AppHandle,
        mut install: AppInstall,
        image: RunningImage,
        key: &str,
        http: HttpClient,
    ) {
        let version = install.version.clone();
        tracing::info!(version, "a newer Moonreel is being fetched");
        let new = match fetch(app, &mut install, key, http).await {
            Ok(Some(new)) => new,
            // Cancelled.
            Ok(None) => return,
            Err(error) => return failed(install, error),
        };
        let state = app.state::<AppState>();
        if !install.is_received() {
            return;
        }
        // From here on nothing else may remove or replace the data and end the app.
        if !state.claim_data() {
            tracing::warn!("the data is going, and the new version is not installed");
            return;
        }
        let written = tauri::async_runtime::spawn_blocking(move || image.replace(&new))
            .await
            .unwrap_or_else(|error| Err(AppInstallError::Disk(error.to_string())));
        match written {
            Ok(()) => {
                tracing::info!(version, "the newer Moonreel is there, and is started");
                install.is_installed();
                lifecycle::restart(app);
            }
            Err(error) => {
                state.release_data();
                failed(install, error);
            }
        }
    }

    fn failed(install: AppInstall, error: AppInstallError) {
        tracing::warn!(%error, "the newer Moonreel was not installed");
        install.has_failed(error.into());
    }

    /// The file of the offered version, signed by `key` for just this version. None when it was
    /// cancelled. The plugin does not look at who it gets it from, so that is done here.
    pub(super) async fn fetch<R: Runtime>(
        app: &AppHandle<R>,
        install: &mut AppInstall,
        key: &str,
        http: HttpClient,
    ) -> Result<Option<Vec<u8>>, AppInstallError> {
        let rules = http.clone();
        let updater = Url::parse(NEVER_ASKED)
            .map_err(Error::from)
            .and_then(|address| app.updater_builder().endpoints(vec![address]))
            .and_then(|builder| {
                builder
                    .pubkey(key)
                    .configure_client(move |theirs| rules.rules_for(theirs))
                    .build()
            })
            .map_err(|error| AppInstallError::Download(error.to_string()))?;
        // Not the plugin's own check: this one asks nobody, and it takes no signature that does
        // not name the version. The list is not signed, and could offer an old file as a new one.
        let update = updater
            .restore_update(install.list.clone())
            .map_err(|error| AppInstallError::Download(error.to_string()))?
            .filter(|update| update.version == install.version)
            .ok_or_else(|| AppInstallError::Download("the list names another version".into()))?;
        if !http.allows(update.download_url.as_str()) {
            return Err(AppInstallError::Download(
                "the list names a host that is not allowed".into(),
            ));
        }

        let (cancelled, too_large) = (install.cancel.clone(), Notify::new());
        let mut received = 0;
        let arriving = update.download(
            |piece, total| {
                received += piece as u64;
                if received > LARGEST_FILE {
                    too_large.notify_one();
                }
                install.received(received, total);
            },
            || {},
        );
        tokio::select! {
            biased;
            () = cancelled.cancelled() => Ok(None),
            () = too_large.notified() => Err(AppInstallError::Download("it is too large".into())),
            arrived = arriving => match arrived {
                Ok(new) => Ok(Some(new)),
                Err(Error::Reqwest(error)) => {
                    Err(AppInstallError::Download(HttpError::from(error).to_string()))
                }
                Err(Error::Network(why)) => Err(AppInstallError::Download(why)),
                // It is all there, and the signature is not that of this file and this version.
                Err(error) => Err(AppInstallError::Signature(error.to_string())),
            },
        }
    }
}

#[cfg(not(feature = "e2e"))]
struct Origin;

#[cfg(not(feature = "e2e"))]
impl Origin {
    /// Empty in a build that looks for no new version.
    const KEY: &str = env!("MOONREEL_UPDATER_KEY");

    fn of_this_run(_overrides: &Overrides) -> Self {
        Self
    }

    fn key(&self) -> Option<String> {
        (!Self::KEY.is_empty()).then(|| Self::KEY.into())
    }

    fn places(&self) -> Option<AppPlaces> {
        self.key().map(|_| AppPlaces::default())
    }

    fn image(&self) -> Option<RunningImage> {
        self.key().and_then(|_| RunningImage::of_this_program())
    }

    fn client(&self, version: &str, proxy: &str) -> Option<HttpClient> {
        HttpClient::new(version, proxy)
            .inspect_err(|error| tracing::warn!(%error, "the updates of the app cannot connect"))
            .ok()
    }
}

/// An `e2e` build never takes the real key. It asks only the server on this machine it was given
/// with a key, both only beside a data folder of its own, and otherwise nobody. It replaces no
/// file but the one it was given.
#[cfg(feature = "e2e")]
struct Origin(Option<E2eOrigin>);

#[cfg(feature = "e2e")]
struct E2eOrigin {
    server: std::net::SocketAddr,
    key: String,
    image: Option<std::path::PathBuf>,
}

#[cfg(feature = "e2e")]
impl Origin {
    fn of_this_run(overrides: &Overrides) -> Self {
        let server = overrides.data.as_ref().and(overrides.update);
        let given = server.zip(overrides.update_key.clone());
        Self(given.map(|(server, key)| E2eOrigin {
            server,
            key,
            image: overrides.appimage.clone(),
        }))
    }

    fn key(&self) -> Option<String> {
        self.0.as_ref().map(|origin| origin.key.clone())
    }

    fn places(&self) -> Option<AppPlaces> {
        let server = self.0.as_ref()?.server;
        Some(AppPlaces {
            stable: format!("http://{server}/stable.json"),
            beta: format!("http://{server}/beta.json"),
        })
    }

    /// As if this program ran from it.
    fn image(&self) -> Option<RunningImage> {
        let file = self.0.as_ref()?.image.as_ref()?;
        let name = file.file_name()?.to_str()?;
        let mount = format!("1 0 0:1 / /mounted ro - fuse.{name} {name} ro");
        RunningImage::find(file, "/mounted".as_ref(), &mount)
    }

    fn client(&self, _version: &str, _proxy: &str) -> Option<HttpClient> {
        let server = self.0.as_ref()?.server;
        HttpClient::only_for_tests(&server.to_string()).ok()
    }
}

#[cfg(test)]
#[path = "updater_test.rs"]
mod updater_test;
