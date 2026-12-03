//! Manual control from the Machine panel's jog pad: jogging, homing, the
//! work origin, air assist and the laser test fire.
//!
//! Everything timed runs on the connection's owner thread in `bf_core`: a
//! held jog cancels itself unless `machine_jog_hold` keeps renewing it, and
//! the test fire's off command goes out after its duration even if the
//! window freezes or closes.

use std::time::Duration;

use bf_core::machine::{
    ConnectionHandle, JogDirection, MachineProfile, MachineState, MachineStatus, SendError,
    TestFire,
};
use bf_core::project::Point;
use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Runtime};
use ts_rs::TS;

use super::Machine;

/// A one-shot machine command from the jog pad.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(tag = "command", rename_all = "camelCase")]
#[ts(export)]
pub enum MachineCommand {
    /// The homing cycle (`$H`); the UI offers it only when `$22=1`.
    Home,
    /// Clear an alarm lock without homing (`$X`).
    Unlock,
    /// Jog to work X0 Y0 at `feed` mm/min.
    GoToOrigin { feed: f64 },
    /// Make the head's position work X0 Y0.
    SetOrigin,
    /// Put work X0 Y0 back on machine X0 Y0.
    ClearOrigin,
    /// Air assist on (the profile's command, usually `M8`) or off (`M9`).
    AirAssist { on: bool },
}

/// The longest a test home may take: a full-bed seek at a slow `$25`.
const HOME_TIMEOUT: Duration = Duration::from_secs(120);

fn handle<R: Runtime>(app: &AppHandle<R>) -> Result<ConnectionHandle, String> {
    let inner = Machine::of(app).lock();
    inner
        .connection
        .as_ref()
        .map(|connection| connection.handle())
        .ok_or_else(|| SendError::Closed.to_string())
}

fn send<R: Runtime, T>(
    app: &AppHandle<R>,
    command: impl FnOnce(&ConnectionHandle) -> Result<T, SendError>,
) -> Result<T, String> {
    command(&handle(app)?).map_err(|error| error.to_string())
}

/// The head's machine position, for the profile's park position. Refused
/// unless the machine is connected, idle and homed on this connection:
/// before homing, machine coordinates don't say where the head is.
#[tauri::command]
pub fn machine_park_here<R: Runtime>(app: AppHandle<R>) -> Result<Point, String> {
    let handle = handle(&app)?;
    let status = Machine::of(&app).lock().status.clone();
    park_here(handle.homed(), handle.job_active(), status.as_ref())
}

fn park_here(
    homed: bool,
    job_active: bool,
    status: Option<&MachineStatus>,
) -> Result<Point, String> {
    if job_active {
        return Err(SendError::JobRunning.to_string());
    }
    if !homed {
        return Err("Home the machine first: until then its position isn't known.".to_string());
    }
    let Some(status) = status.filter(|status| status.state == MachineState::Idle) else {
        return Err("Wait for the machine to be idle.".to_string());
    };
    let position = status
        .machine_position
        .ok_or_else(|| "The machine hasn't reported its position yet.".to_string())?;
    Ok(Point {
        x: position.x,
        y: position.y,
    })
}

/// Jogs `distance` mm in `direction` at `feed` mm/min.
#[tauri::command]
pub fn machine_jog<R: Runtime>(
    app: AppHandle<R>,
    direction: JogDirection,
    distance: f64,
    feed: f64,
) -> Result<(), String> {
    send(&app, |handle| handle.jog(direction, distance, feed))
}

/// Starts or renews a held jog. Call about every 100 ms while held; the
/// jog stops by itself about 400 ms after the last call.
#[tauri::command]
pub fn machine_jog_hold<R: Runtime>(
    app: AppHandle<R>,
    direction: JogDirection,
    feed: f64,
) -> Result<(), String> {
    send(&app, |handle| handle.jog_hold(direction, feed))
}

/// Cancels any jog at once (GRBL's jog cancel, `0x85`).
#[tauri::command]
pub fn machine_jog_stop<R: Runtime>(app: AppHandle<R>) -> Result<(), String> {
    send(&app, ConnectionHandle::jog_stop)
}

#[tauri::command]
pub fn machine_command<R: Runtime>(
    app: AppHandle<R>,
    command: MachineCommand,
    profile: Option<MachineProfile>,
) -> Result<(), String> {
    send(&app, |handle| {
        let dialect = handle.dialect();
        match command {
            MachineCommand::Home => handle.send_line(dialect.home()),
            MachineCommand::Unlock => handle.send_line(dialect.unlock()),
            MachineCommand::GoToOrigin { feed } => handle.go_to_origin(feed),
            MachineCommand::SetOrigin => handle.send_line(dialect.set_work_origin()),
            MachineCommand::ClearOrigin => handle.send_line(dialect.clear_work_origin()),
            MachineCommand::AirAssist { on: true } => {
                let profile = profile.unwrap_or_default();
                handle.send_line(profile.air_assist.trim())
            }
            MachineCommand::AirAssist { on: false } => handle.send_line(dialect.air_assist_off()),
        }
    })
}

/// Fires the laser with the head still: at most 10% of the profile's
/// maximum S for at most a second, whatever is asked. Returns what fired.
#[tauri::command]
pub fn machine_test_fire<R: Runtime>(
    app: AppHandle<R>,
    fire: TestFire,
    profile: Option<MachineProfile>,
) -> Result<TestFire, String> {
    let max_spindle = profile.unwrap_or_default().max_spindle;
    send(&app, |handle| handle.test_fire(fire, max_spindle))
}

/// Runs the homing cycle and waits for it to finish, for the setup
/// checklist's test home. Fails with the controller's reason if it didn't
/// home, such as an alarm when a limit switch isn't found.
#[tauri::command]
pub async fn machine_test_home<R: Runtime>(app: AppHandle<R>) -> Result<(), String> {
    let handle = handle(&app)?;
    if handle.job_active() {
        return Err(SendError::JobRunning.to_string());
    }
    tauri::async_runtime::spawn_blocking(move || {
        handle
            .query(handle.dialect().home(), HOME_TIMEOUT)
            .map_err(|error| format!("Homing failed: {error}"))?;
        // An alarm mid-cycle can still be followed by an `ok`.
        if handle.homed() {
            Ok(())
        } else {
            Err("Homing failed: the machine raised an alarm.".to_string())
        }
    })
    .await
    .map_err(|error| error.to_string())?
}

#[cfg(test)]
mod park_tests {
    use bf_core::machine::{Pins, Position};

    use super::*;

    fn status(state: MachineState, at: Option<Position>) -> MachineStatus {
        MachineStatus {
            state,
            machine_position: at,
            work_position: None,
            work_offset: None,
            feed: 0.0,
            spindle: None,
            overrides: None,
            buffer: None,
            pins: Pins::default(),
            accessories: None,
            line: None,
        }
    }

    #[test]
    fn parks_at_the_head_once_homed_and_idle() {
        let at = Position {
            x: -150.0,
            y: -5.0,
            z: -1.0,
        };
        let idle = status(MachineState::Idle, Some(at));

        assert_eq!(
            park_here(true, false, Some(&idle)),
            Ok(Point { x: -150.0, y: -5.0 })
        );
        let refused = park_here(false, false, Some(&idle)).unwrap_err();
        assert!(refused.starts_with("Home the machine first"), "{refused}");
        assert!(park_here(true, true, Some(&idle)).is_err(), "job running");
        let jogging = status(MachineState::Jog, Some(at));
        assert!(park_here(true, false, Some(&jogging)).is_err());
        assert!(park_here(true, false, None).is_err());
        let unknown = status(MachineState::Idle, None);
        assert!(park_here(true, false, Some(&unknown)).is_err());
    }
}
