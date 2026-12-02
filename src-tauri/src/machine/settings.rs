//! `$` settings and machine profile commands over `bf_core::machine`.
//!
//! Reading the settings also creates or refreshes the connected machine's
//! profile, stored as `machines/<id>.json` in the app data directory.

use std::path::PathBuf;
use std::sync::Mutex;
use std::time::Duration;

use bf_core::machine::{
    ConnectionHandle, ConnectionState, MachineInfo, MachineProfile, MachineSetting, MachineState,
    PortInfo, ProfileStore, Settings, validate_setting,
};
use serde::Serialize;
use tauri::{AppHandle, Manager, Runtime};
use ts_rs::TS;

use super::Machine;

/// How long to wait for `$$` or a setting write. Writes go to EEPROM, which
/// takes GRBL a few milliseconds per byte.
const QUERY_TIMEOUT: Duration = Duration::from_secs(5);

/// The settings table and the profile they refreshed.
#[derive(Debug, Clone, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct MachineSettings {
    pub settings: Vec<MachineSetting>,
    pub profile: MachineProfile,
}

/// Where profiles are stored: `<app data>/machines` unless set otherwise.
#[derive(Default)]
pub struct Profiles(Mutex<Option<PathBuf>>);

impl Profiles {
    /// Stores profiles in `dir` instead, for tests.
    #[cfg(test)]
    pub fn use_dir(&self, dir: PathBuf) {
        *self.0.lock().unwrap() = Some(dir);
    }

    fn store<R: Runtime>(app: &AppHandle<R>) -> Result<ProfileStore, String> {
        let mut dir = app.state::<Profiles>().inner().0.lock().unwrap();
        if dir.is_none() {
            let data = app
                .path()
                .app_data_dir()
                .map_err(|error| format!("Couldn't find the app data folder: {error}"))?;
            *dir = Some(data.join("machines"));
        }
        Ok(ProfileStore::new(dir.clone().unwrap_or_default()))
    }
}

pub const NOT_IDLE: &str = "Pause or finish the job, and wait for the machine to be idle, before reading or changing settings.";
pub const NO_STATUS: &str = "Wait for the machine to report its state.";

/// Whether `$$` and `$n=value` may be sent. GRBL parses them only in Idle or
/// Alarm: in a hold the line sits unparsed in its RX buffer, and once resumed
/// it is refused with `error:8` (`system.c`). A job between holds counts as
/// busy too, so nothing is slipped in between its lines.
pub fn may_configure(state: Option<MachineState>, job_active: bool) -> Result<(), &'static str> {
    match state {
        _ if job_active => Err(NOT_IDLE),
        None => Err(NO_STATUS),
        Some(MachineState::Idle | MachineState::Alarm) => Ok(()),
        Some(_) => Err(NOT_IDLE),
    }
}

/// The connected machine if it may be configured now, or why not.
fn connected<R: Runtime>(
    app: &AppHandle<R>,
) -> Result<(ConnectionHandle, PortInfo, MachineInfo), String> {
    let inner = Machine::of(app).lock();
    match (&inner.state, &inner.connection) {
        (ConnectionState::Connected { port, machine }, Some(connection)) => {
            let handle = connection.handle();
            let state = inner.status.as_ref().map(|status| status.state);
            may_configure(state, handle.job_active())?;
            Ok((handle, port.clone(), machine.clone()))
        }
        _ => Err("Connect to the machine first.".to_string()),
    }
}

/// Reads `$$` and syncs the profile. Blocks until the machine replies.
fn read_settings<R: Runtime>(app: &AppHandle<R>) -> Result<MachineSettings, String> {
    let (handle, port, machine) = connected(app)?;
    let lines = handle
        .query(handle.dialect().settings_query(), QUERY_TIMEOUT)
        .map_err(|error| format!("Couldn't read the settings: {error}"))?;
    let settings = Settings::parse(lines.iter().map(String::as_str));
    if settings.is_empty() {
        return Err("The machine reported no settings.".to_string());
    }
    let profile = Profiles::store(app)?
        .sync(&port, &machine, &settings)
        .map_err(|error| error.to_string())?;
    Ok(MachineSettings {
        settings: settings.describe(),
        profile,
    })
}

async fn blocking<T: Send + 'static>(
    work: impl FnOnce() -> Result<T, String> + Send + 'static,
) -> Result<T, String> {
    tauri::async_runtime::spawn_blocking(work)
        .await
        .map_err(|error| error.to_string())?
}

/// Reads the settings table and creates or refreshes the machine's profile.
#[tauri::command]
pub async fn machine_settings<R: Runtime>(app: AppHandle<R>) -> Result<MachineSettings, String> {
    blocking(move || read_settings(&app)).await
}

/// Writes one setting, then reads them all back so the table shows what the
/// controller actually stored.
#[tauri::command]
pub async fn machine_write_setting<R: Runtime>(
    app: AppHandle<R>,
    number: u16,
    value: String,
) -> Result<MachineSettings, String> {
    let value = validate_setting(number, &value).map_err(|error| error.to_string())?;
    blocking(move || {
        let (handle, ..) = connected(&app)?;
        handle
            .query(
                &handle.dialect().write_setting(number, &value),
                QUERY_TIMEOUT,
            )
            .map_err(|error| format!("Couldn't change ${number}: {error}"))?;
        read_settings(&app)
    })
    .await
}

#[tauri::command]
pub fn machine_profiles<R: Runtime>(app: AppHandle<R>) -> Result<Vec<MachineProfile>, String> {
    Ok(Profiles::store(&app)?.list())
}

/// Validates and saves a profile the user edited.
#[tauri::command]
pub fn machine_profile_save<R: Runtime>(
    app: AppHandle<R>,
    profile: MachineProfile,
) -> Result<MachineProfile, String> {
    Profiles::store(&app)?
        .save(&profile)
        .map_err(|error| error.to_string())?;
    Ok(profile)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn settings_may_be_read_or_written_only_when_idle_or_in_alarm() {
        assert_eq!(may_configure(Some(MachineState::Idle), false), Ok(()));
        assert_eq!(may_configure(Some(MachineState::Alarm), false), Ok(()));
        for state in [
            MachineState::Run,
            MachineState::Hold { code: 0 },
            MachineState::Hold { code: 1 },
            MachineState::Jog,
            MachineState::Door { code: 0 },
            MachineState::Door { code: 1 },
            MachineState::Home,
            MachineState::Check,
            MachineState::Sleep,
        ] {
            assert_eq!(
                may_configure(Some(state), false),
                Err(NOT_IDLE),
                "{state:?}"
            );
        }
        assert_eq!(may_configure(None, false), Err(NO_STATUS));
    }

    #[test]
    fn an_active_job_refuses_settings_even_when_idle() {
        assert_eq!(may_configure(Some(MachineState::Idle), true), Err(NOT_IDLE));
        assert_eq!(
            may_configure(Some(MachineState::Alarm), true),
            Err(NOT_IDLE)
        );
        assert_eq!(may_configure(None, true), Err(NOT_IDLE));
    }
}
