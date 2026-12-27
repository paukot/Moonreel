// SPDX-License-Identifier: GPL-3.0-or-later
//! Puts the engine updates of `crates/updates` together from what the host knows, joins them
//! to the engine, and hands what they tell to the page. The rules are the crate's.

use std::sync::Arc;

use async_trait::async_trait;
use moonreel_common::error::CommandError;
use moonreel_common::http::HttpClient;
use moonreel_common::pack::PackList;
use moonreel_common::paths::AppPaths;
use moonreel_engine::pack::Bundled;
use moonreel_engine::service::EngineService;
use moonreel_engine::{HealthStep, StepOutcome};
use moonreel_storage::Database;
use moonreel_storage::settings::SettingsStore;
use moonreel_updates::{
    AppVersion, Change, Changes, Keys, Stopped, Tested, Updates, UpdatesParts, UserAct,
};
use serde::Serialize;
use tauri::{AppHandle, Emitter};
use tokio::sync::watch;
use ts_rs::TS;

use crate::engine::forward;
use crate::events::{ENGINE_PACKS_EVENT, MESSAGES_EVENT, TOAST_EVENT, UPDATE_AVAILABLE_EVENT};
use crate::overrides::Overrides;

/// The engine updates, and whom this run may ask and believe.
pub struct PackUpdates {
    pub service: Arc<Updates>,
    origin: Origin,
}

impl PackUpdates {
    /// Asks nobody. The engine starts after it, with the list that is stored.
    pub async fn open(
        database: Database,
        settings: Arc<SettingsStore>,
        paths: &AppPaths,
        bundled: &Bundled,
        version: &str,
        overrides: &Overrides,
    ) -> Result<(Self, Changes), CommandError> {
        let origin = Origin::of_this_run(overrides);
        let app = AppVersion::parse(version)
            .ok_or_else(|| CommandError::internal("the version of the app is not x.y.z"))?;
        let released_at = moonreel_updates::read_time(&bundled.released_at)
            .map_err(|error| CommandError::internal(format!("the bundled pack: {error}")))?;
        let proxy = settings.current().proxy.clone();
        let (service, changes) = Updates::open(UpdatesParts {
            database,
            settings,
            packs: paths.engine().join("packs"),
            bundled: moonreel_updates::Bundled {
                info: bundled.info(String::new()),
                released_at,
            },
            app,
            keys: origin.keys(),
            places: origin.places(),
            lowest_sequence: origin.lowest_sequence(),
            upstream: origin.upstream(),
            http: origin.client(version, &proxy),
        })
        .await;
        Ok((Self { service, origin }, changes))
    }

    pub fn join(&self, engine: Arc<EngineService>) {
        self.service.join(Arc::new(Joined(engine)));
    }

    /// Takes the setting `network.proxy` from the next request on.
    pub fn set_proxy(&self, version: &str, proxy: &str) {
        self.service.set_client(self.origin.client(version, proxy));
    }
}

/// The engine as the updates see it: `engine` and `updates` do not know each other.
struct Joined(Arc<EngineService>);

#[async_trait]
impl moonreel_updates::Engine for Joined {
    fn set_list(&self, list: PackList) {
        self.0.set_list(list);
    }

    fn active(&self) -> Option<String> {
        self.0.active_pack()
    }

    async fn use_pack(&self, id: Option<&str>, passed: bool) {
        self.0.use_pack(id, passed).await;
    }

    async fn test(&self, id: &str, _by: UserAct) -> Tested {
        let health = self.0.test_pack(id).await;
        let verdict = health.verdict();
        let stopped = match health.steps.into_iter().next_back() {
            Some(HealthStep {
                operation,
                outcome: StepOutcome::Failed(error),
                ..
            }) => Some(Stopped {
                step: operation.name().into(),
                error: error.into(),
            }),
            _ => None,
        };
        Tested { verdict, stopped }
    }

    fn source_used(&self) -> watch::Receiver<()> {
        self.0.source_used()
    }

    fn banner(&self) -> watch::Receiver<bool> {
        self.0.banner()
    }
}

#[cfg(not(feature = "e2e"))]
struct Origin;

#[cfg(not(feature = "e2e"))]
impl Origin {
    fn of_this_run(_overrides: &Overrides) -> Self {
        Self
    }

    fn keys(&self) -> Keys {
        Keys::of_this_build()
    }

    fn places(&self) -> Vec<String> {
        moonreel_updates::PLACES.map(Into::into).to_vec()
    }

    fn lowest_sequence(&self) -> u64 {
        moonreel_updates::lowest_sequence()
    }

    #[expect(
        clippy::unnecessary_wraps,
        reason = "a build for testing may have none"
    )]
    fn upstream(&self) -> Option<String> {
        Some(moonreel_updates::UPSTREAM.into())
    }

    fn client(&self, version: &str, proxy: &str) -> Option<HttpClient> {
        HttpClient::new(version, proxy)
            .inspect_err(|error| tracing::warn!(%error, "the engine updates cannot connect"))
            .ok()
    }
}

/// An `e2e` build believes only the throwaway key it was given and asks only the server on
/// this machine, both only beside a data folder of its own. Otherwise it asks nobody.
#[cfg(feature = "e2e")]
struct Origin(Option<(std::net::SocketAddr, String)>);

#[cfg(feature = "e2e")]
impl Origin {
    fn of_this_run(overrides: &Overrides) -> Self {
        let server = overrides.data.as_ref().and(overrides.manifest);
        Self(server.zip(overrides.manifest_key.clone()))
    }

    fn keys(&self) -> Keys {
        let key = self.0.as_ref().map(|(_, key)| &**key);
        Keys::new(key.unwrap_or_default(), "")
    }

    fn places(&self) -> Vec<String> {
        let server = self.0.iter();
        server
            .map(|(address, _)| format!("http://{address}/engine-manifest.signed"))
            .collect()
    }

    fn lowest_sequence(&self) -> u64 {
        0
    }

    fn upstream(&self) -> Option<String> {
        let (address, _) = self.0.as_ref()?;
        Some(format!("http://{address}/pystardust/ani-cli/"))
    }

    fn client(&self, _version: &str, _proxy: &str) -> Option<HttpClient> {
        let (address, _) = self.0.as_ref()?;
        HttpClient::only_for_tests(&address.to_string()).ok()
    }
}

/// Something newer that waits for the user.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[ts(export)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum UpdateAvailable {
    Engine {
        pack: String,
        /// Of ani-cli.
        version: String,
    },
}

/// The schedule, which begins with a check. Beside the start, which does not wait for it.
pub fn begin(updates: &Arc<Updates>, accepted: impl Future<Output = ()> + Send + 'static) {
    let updates = updates.clone();
    tauri::async_runtime::spawn(async move {
        accepted.await;
        updates.run().await;
    });
}

/// The events of the engine updates (docs/03-architecture.md, Events).
pub fn forward_events(app: &AppHandle, changes: Changes, page_listens: watch::Receiver<bool>) {
    let app = app.clone();
    tauri::async_runtime::spawn(async move {
        hand_on(changes, page_listens, |change| {
            // An event that cannot be sent has no page to reach.
            let _ = match change {
                Change::Toast(toast) => app.emit(TOAST_EVENT, toast),
                Change::Available(offer) => {
                    let available = UpdateAvailable::Engine {
                        pack: offer.pack,
                        version: offer.version,
                    };
                    app.emit(UPDATE_AVAILABLE_EVENT, available)
                }
                Change::Messages(messages) => app.emit(MESSAGES_EVENT, messages),
            };
        })
        .await;
    });
}

/// Tells the page to read the packs again. It reads them itself when it is loaded.
pub fn forward_packs(app: &AppHandle, updates: &Updates) {
    let app = app.clone();
    tauri::async_runtime::spawn(forward(updates.packs_changed(), move |()| {
        // An event that cannot be sent has no page to reach.
        let _ = app.emit(ENGINE_PACKS_EVENT, ());
    }));
}

/// Keeps what is told while no page listens: the first check can be over before the page is
/// there, and it tells each thing once.
async fn hand_on(
    mut changes: Changes,
    mut page_listens: watch::Receiver<bool>,
    mut to_the_page: impl FnMut(Change),
) {
    while let Some(change) = changes.recv().await {
        if page_listens.wait_for(|listens| *listens).await.is_err() {
            return;
        }
        to_the_page(change);
    }
}

#[cfg(test)]
#[path = "updates_test.rs"]
mod updates_test;
