// SPDX-License-Identifier: GPL-3.0-or-later
//! The updates of the app itself, put together from what the host knows. The rules are those of
//! `crates/updates`; here is what needs Tauri's plugin: fetching a new version and checking its
//! signature.

use std::sync::Arc;

use moonreel_common::error::CommandError;
use moonreel_common::http::HttpClient;
use moonreel_common::time::unix_now;
use moonreel_player::PlayerSnapshot;
use moonreel_storage::settings::SettingsStore;
use moonreel_updates::{AppPlaces, AppUpdateState, AppUpdates, AppUpdatesParts, RunningImage};
use tauri::{AppHandle, Emitter};

use crate::events::{APP_UPDATE_EVENT, forward};
use crate::lifecycle;
use crate::notifications;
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
    let page = app.clone();
    tauri::async_runtime::spawn(forward(updates.changes(), move |update| {
        // An event that cannot be sent has no page to reach.
        let _ = page.emit(APP_UPDATE_EVENT, update);
    }));
    let mut changes = updates.changes();
    tauri::async_runtime::spawn(async move {
        let mut last = None;
        while changes.changed().await.is_ok() {
            let update = changes.borrow_and_update().clone();
            // A download changes it many times a second.
            let known = (update.answered, update.offer.clone());
            if last.as_ref() != Some(&known) {
                notifications::follow_updates(&app, &update).await;
                last = Some(known);
            }
        }
    });
}

/// What a restart would interrupt.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Busy {
    downloads: u32,
    plays: bool,
}

impl Busy {
    pub async fn now(state: &AppState) -> Result<Self, CommandError> {
        Ok(Self {
            downloads: 0,
            plays: state.player().is_ok_and(|player| {
                let session = player.snapshots();
                let session = session.borrow();
                session
                    .as_ref()
                    .is_some_and(PlayerSnapshot::ends_with_the_app)
            }),
        })
    }

    /// As an error for the page to ask about.
    pub fn ask(self) -> Result<(), CommandError> {
        if self.downloads == 0 && !self.plays {
            return Ok(());
        }
        Err(CommandError::new("updates.app_busy")
            .with_number("downloads", self.downloads.into())
            .with_number("playing", u8::from(self.plays).into()))
    }

    /// Whether the user, who agreed to `agreed`, knows that this stops. One more download is no
    /// news to somebody who let others stop: all of them go on after the restart.
    #[cfg_attr(
        not(any(feature = "managed-downloads", test)),
        expect(dead_code, reason = "such a build installs nothing")
    )]
    fn is_known_from(self, agreed: Self) -> bool {
        (self.downloads == 0 || agreed.downloads > 0) && (!self.plays || agreed.plays)
    }
}

/// Starts the version that was installed before. Nothing without one.
pub fn restart(app: &AppHandle, state: &AppState) -> Result<(), CommandError> {
    let updates = &state.updater()?.service;
    if updates.status().state != AppUpdateState::Installed {
        return Ok(());
    }
    lifecycle::check_restart(app)?;
    if !state.claim_data() {
        return Err(CommandError::internal("the data is being removed"));
    }
    if updates.begin_restart() {
        lifecycle::restart(app);
    } else {
        state.release_data();
    }
    Ok(())
}

#[cfg(feature = "managed-downloads")]
pub use install::{install, plugin};

/// A build that downloads no programs only says that there is a newer version.
#[cfg(not(feature = "managed-downloads"))]
pub fn install(_app: &AppHandle, _state: &AppState, _agreed: Busy) -> Result<(), CommandError> {
    Err(CommandError::new("updates.app_unsupported_install"))
}

#[cfg(feature = "managed-downloads")]
mod install {
    use std::sync::Arc;

    use moonreel_common::error::CommandError;
    use moonreel_common::http::{HttpClient, HttpError};
    use moonreel_updates::{AppInstall, AppInstallError, AppUpdates, RunningImage};
    use tauri::plugin::TauriPlugin;
    use tauri::{AppHandle, Manager, Runtime, Url};
    use tauri_plugin_updater::{Error, UpdaterExt};
    use tokio::sync::Notify;

    use super::Busy;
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
    /// by the status. At its end Moonreel starts again, unless that would stop what the user has
    /// not `agreed` to.
    pub fn install(app: &AppHandle, state: &AppState, agreed: Busy) -> Result<(), CommandError> {
        let updater = state.updater()?;
        let (Some(image), Some(key), Some(http)) = (
            updater.image.clone(),
            updater.origin.key(),
            updater.service.client(),
        ) else {
            return Err(CommandError::new("updates.app_unsupported_install"));
        };
        let Some(install) = take_on(&updater.service, &image) else {
            return Ok(());
        };
        let app = app.clone();
        tauri::async_runtime::spawn(async move {
            carry_out(&app, install, image, &key, http, agreed).await;
        });
        Ok(())
    }

    /// None when there is nothing to install, when it is being installed, or when it could not be
    /// put there: then nothing is fetched for nothing.
    pub(super) fn take_on(updates: &Arc<AppUpdates>, image: &RunningImage) -> Option<AppInstall> {
        let install = updates.begin_install()?;
        match image.check() {
            Ok(()) => Some(install),
            Err(error) => {
                failed(install, error);
                None
            }
        }
    }

    async fn carry_out(
        app: &AppHandle,
        mut install: AppInstall,
        image: RunningImage,
        key: &str,
        http: HttpClient,
        agreed: Busy,
    ) {
        let version = install.version.clone();
        tracing::info!(version, "a newer Moonreel is being fetched");
        let new = match fetch(app, &mut install, key, http).await {
            Ok(Some(new)) => new,
            // Cancelled.
            Ok(None) => return,
            Err(error) => return failed(install, error),
        };
        if !install.is_received() {
            return;
        }
        let written = tauri::async_runtime::spawn_blocking(move || image.replace(&new))
            .await
            .unwrap_or_else(|error| Err(AppInstallError::Disk(error.to_string())));
        match written {
            Ok(()) => {
                let restarts = begin_restart(app, agreed).await;
                tracing::info!(version, restarts, "the newer Moonreel is there");
                install.is_installed(restarts);
            }
            Err(error) => failed(install, error),
        }
    }

    /// False when that has to wait: something began while the version was fetched, or the app is
    /// ending already.
    async fn begin_restart(app: &AppHandle, agreed: Busy) -> bool {
        let state = app.state::<AppState>();
        let busy = Busy::now(&state).await;
        if !busy.is_ok_and(|busy| busy.is_known_from(agreed)) {
            return false;
        }
        // From here on nothing else may remove or replace the data and end the app.
        if !state.claim_data() {
            return false;
        }
        let begins = lifecycle::restart(app);
        if !begins {
            state.release_data();
        }
        begins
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
