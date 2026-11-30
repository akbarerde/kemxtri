use std::{
    sync::{Condvar, Mutex},
    thread,
    time::Duration,
};

use kemxtri_kernel::{clock::SystemClock, message::Message};
use kemxtri_organizer::{Organizer, OrganizerSettingsInput};
use serde::Serialize;
use specta::Type;
use tauri::{AppHandle, Emitter, Manager};

use super::client::OrganizerClient;
use crate::{
    error::{CommandError, MessageDto},
    state::AppState,
};

const INTERVAL: Duration = Duration::from_secs(30);
const MAX_BACKOFF: Duration = Duration::from_secs(600);
pub(crate) const EVENT: &str = "organizer-sync";

#[derive(Default)]
pub(crate) struct SyncControl {
    worker: Mutex<()>,
    changed: Condvar,
    pending: Mutex<bool>,
}

impl SyncControl {
    pub(crate) fn wake(&self) {
        let mut pending = self
            .pending
            .lock()
            .unwrap_or_else(|error| error.into_inner());
        *pending = true;
        self.changed.notify_one();
    }

    fn wait(&self, duration: Duration) -> bool {
        let pending = self
            .pending
            .lock()
            .unwrap_or_else(|error| error.into_inner());
        let (mut pending, _) = self
            .changed
            .wait_timeout_while(pending, duration, |value| !*value)
            .unwrap_or_else(|error| error.into_inner());
        std::mem::take(&mut *pending)
    }
}

#[derive(Clone, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct SyncReport {
    pub ok: bool,
    pub error: Option<MessageDto>,
    pub server_time_ms: Option<f64>,
    pub sent: u32,
}

impl SyncReport {
    fn new(ping: Result<kemxtri_organizer_core::protocol::Ping, Message>) -> Self {
        match ping {
            Ok(ping) => Self {
                ok: true,
                error: None,
                server_time_ms: Some(ping.server_time_ms),
                sent: 0,
            },
            Err(error) => Self {
                ok: false,
                error: Some(error.into()),
                server_time_ms: None,
                sent: 0,
            },
        }
    }

    fn fail(&mut self, error: Message) {
        self.ok = false;
        self.error = Some(error.into());
    }
}

fn connection(state: &AppState) -> Result<Option<(String, String)>, CommandError> {
    let db = state.lock_db()?;
    Ok(Organizer::new(&db, &SystemClock).connection()?)
}

pub(crate) fn test_connection(
    state: &AppState,
    input: &OrganizerSettingsInput,
) -> Result<SyncReport, CommandError> {
    let settings = {
        let db = state.lock_db()?;
        Organizer::new(&db, &SystemClock).test_connection_values(input)?
    };
    Ok(SyncReport::new(OrganizerClient::new(&settings).ping()))
}

pub fn run_once(state: &AppState) -> Result<SyncReport, CommandError> {
    let _worker = state
        .organizer_sync
        .worker
        .lock()
        .map_err(|_| CommandError::database("organizer sync lock poisoned"))?;
    let Some(settings) = connection(state)? else {
        return Ok(SyncReport::new(Err(Message::new(
            "error.organizer.notConfigured",
        ))));
    };
    let client = OrganizerClient::new(&settings);
    let ping = client.ping();
    let server_version = ping.as_ref().ok().and_then(|ping| ping.price_version);
    let mut report = SyncReport::new(ping);
    if report.ok {
        drain(state, &settings, &client, server_version, &mut report)?;
    }
    if report.ok
        && connection(state)?.as_ref() == Some(&settings)
        && let Err(error) = super::archives::pull(&client, &state.data_dir)
    {
        report.fail(error);
    }

    let db = state.lock_db()?;
    let organizer = Organizer::new(&db, &SystemClock);
    if organizer.connection()?.as_ref() == Some(&settings) {
        let result = match &report.error {
            Some(error) => Err(error.key.clone()),
            None => Ok(()),
        };
        organizer.record_sync(result)?;
    } else {
        report.fail(Message::new("error.organizer.configChanged"));
    }
    Ok(report)
}

fn drain(
    state: &AppState,
    settings: &(String, String),
    client: &OrganizerClient<'_>,
    server_version: Option<u32>,
    report: &mut SyncReport,
) -> Result<(), CommandError> {
    let mut renumbered = false;
    loop {
        let item = {
            let db = state.lock_db()?;
            let organizer = Organizer::new(&db, &SystemClock);
            if organizer.connection()?.as_ref() != Some(settings) {
                break;
            }
            organizer.outbox_next()?
        };
        let Some(item) = item else { break };
        let result = match item.kind.as_str() {
            "publishPrices" => client.publish_prices(&item.body),
            _ => Err(Message::new("error.organizer.outboxKind")),
        };
        let db = state.lock_db()?;
        let organizer = Organizer::new(&db, &SystemClock);
        if organizer.connection()?.as_ref() != Some(settings) {
            break;
        }
        if let Err(error) = &result
            && error.key == "error.organizer.priceVersionStale"
            && item.kind == "publishPrices"
            && !renumbered
        {
            // The server holds a newer version than this Console: send ours above it.
            renumbered = true;
            organizer.renumber_prices(&item.id, server_version.unwrap_or(0))?;
            continue;
        }
        if let Err(error) = result {
            organizer.outbox_failed(&item.id, error.key)?;
            report.fail(error);
            break;
        }
        organizer.outbox_done(&item.id)?;
        report.sent += 1;
    }
    Ok(())
}

pub(crate) fn start(app: AppHandle) {
    thread::spawn(move || {
        let state = app.state::<AppState>();
        let mut pause = Duration::ZERO;
        let mut backoff = INTERVAL;
        loop {
            if state.organizer_sync.wait(pause) {
                backoff = INTERVAL;
            }
            match connection(&state) {
                Ok(None) => {
                    pause = INTERVAL;
                    backoff = INTERVAL;
                    continue;
                }
                Ok(Some(_)) => {}
                Err(error) => {
                    crate::startup::log(&format!("Could not read organizer settings: {error}"));
                    pause = INTERVAL;
                    continue;
                }
            }
            let report = match run_once(&state) {
                Ok(report) => report,
                Err(error) => {
                    crate::startup::log(&format!("Organizer sync failed: {error}"));
                    SyncReport::new(Err(Message::new("error.organizer.syncFailed")))
                }
            };
            if report.ok {
                pause = INTERVAL;
                backoff = INTERVAL;
            } else {
                pause = backoff;
                backoff = (backoff * 2).min(MAX_BACKOFF);
            }
            let _ = app.emit(EVENT, &report);
        }
    });
}
