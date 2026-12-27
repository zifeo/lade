use std::sync::{Arc, Mutex};
use std::time::Duration;

use super::tables::{now, since};
use super::wire::{Rep, VersionLedger};

const CHECK_SLOT: Duration = Duration::from_secs(3600);
const VERSION_EVERY_MS: i64 = 24 * 3600 * 1000;
// GitHub's anonymous quota, the usual refusal, is counted by the hour.
const VERSION_RETRY_MS: i64 = 3600 * 1000;
// No user waits on this fetch, unlike the 1s one `lade upgrade` used to block on.
const VERSION_FETCH_TIMEOUT: Duration = Duration::from_secs(10);

/// The latest release, fetched at most daily, and the hourly slot for shell
/// notices.
#[derive(Default)]
pub(super) struct ReleaseCheck {
    version: Arc<Mutex<VersionLedger>>,
    last_check_slot: Option<Duration>,
    version_fetch_due: bool,
}

fn lock(ledger: &Mutex<VersionLedger>) -> std::sync::MutexGuard<'_, VersionLedger> {
    ledger
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
}

impl ReleaseCheck {
    pub(super) fn ledger(&self) -> VersionLedger {
        lock(&self.version).clone()
    }

    pub(super) fn notice(&mut self) -> Rep {
        let now_ms = chrono::Utc::now().timestamp_millis();
        let version = {
            // § d1d316x4b.a@c7vcb
            let mut ledger = lock(&self.version);
            // § d1d316x4b.e@wbedy
            let every = if ledger.error.is_some() {
                VERSION_RETRY_MS
            } else {
                VERSION_EVERY_MS
            };
            // § end d1d316x4b.e
            if ledger
                .tried_at_ms
                .is_none_or(|tried| now_ms - tried >= every)
            {
                // Stamp before the fetch so concurrent shells start one.
                ledger.tried_at_ms = Some(now_ms);
                self.version_fetch_due = true;
            }
            ledger.clone()
        };
        // § jpm1fzdj4.c@3z9jj
        let check = self
            .last_check_slot
            .is_none_or(|at| since(at) >= CHECK_SLOT);
        if check {
            self.last_check_slot = Some(now());
        }
        // § end jpm1fzdj4.c
        Rep::Notice { check, version }
    }

    pub(super) fn take_version_fetch(&mut self) -> Option<Arc<Mutex<VersionLedger>>> {
        std::mem::take(&mut self.version_fetch_due).then(|| Arc::clone(&self.version))
    }

    #[cfg(test)]
    pub(super) fn age(&mut self, by: Duration) {
        let by_ms = i64::try_from(by.as_millis()).expect("test duration");
        let mut ledger = lock(&self.version);
        ledger.tried_at_ms = ledger.tried_at_ms.map(|at| at - by_ms);
        self.last_check_slot = self.last_check_slot.and_then(|at| at.checked_sub(by));
    }
}

/// Beside the release fetch: mise keeps tracking each lock's config. A
/// detached thread, so a mise that hangs does not keep an exiting hub alive.
pub(super) fn spawn_manifest_refresh() {
    std::thread::spawn(|| {
        for failure in crate::mise::refresh_manifests() {
            log::warn!("mise manifest refresh: {failure}");
        }
    });
}

/// A failed fetch keeps the last known `latest`.
pub(super) fn spawn_version_fetch(ledger: Arc<Mutex<VersionLedger>>) {
    // § d1d316x4b.b@9q8ka
    tokio::task::spawn_blocking(move || {
        let result = crate::command::upgrade::fetch_latest_tag(VERSION_FETCH_TIMEOUT);
        record_fetch(&mut lock(&ledger), result);
    });
}

pub(super) fn record_fetch(ledger: &mut VersionLedger, result: anyhow::Result<String>) {
    // § d1d316x4b.c@aj85r
    match result {
        Ok(tag) => {
            ledger.latest = Some(tag);
            ledger.error = None;
        }
        Err(error) => ledger.error = Some(format!("{error:#}")),
    }
}
