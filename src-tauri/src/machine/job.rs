//! Running a GCode file, or a job generated from the design, on the
//! connected machine.
//!
//! `machine_pick_file` asks for a file, scans it and returns its pre-run
//! checklist; `machine_run_file` checks it again and streams it;
//! `machine_run_document` generates GCode from the design in memory and
//! streams that the same way; `machine_frame` streams the job's frame, and
//! `machine_frame_file` the picked file's.
//! Pause, resume and stop act on the running job, and `machine_override`
//! moves the feed and laser power overrides live. Progress arrives as
//! `machine:job` events carrying a [`JobProgress`]; the last one for a job
//! has a done state.
//!
//! Before a design runs, `machine_preflight` returns the pre-run checklist
//! ([`Preflight`]); `machine_run_document` runs the same checks again and
//! refuses unless every warning still raised was acknowledged.
//! `machine_job_stop_wait` stops a job and waits until the machine is idle
//! with the laser off, for closing the app mid-job.

use std::fs::File;
use std::io::BufReader;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::{Duration, Instant, SystemTime};

use bf_core::gcode::{
    DesignRun, FrameShape, JobPlacement, JobSummary, RunPlan, ScannedFile, file_frame_refusal,
    frame, frame_file, run,
};
use bf_core::machine::{
    ConnectionHandle, Job, JobProgress, MachineProfile, OverrideKind, Preflight, PreflightCheckId,
    SendError, preflight, preflight_file,
};
use bf_core::project::{DesignDocument, Point};
use serde::Serialize;
use tauri::{AppHandle, Manager, Runtime};
use tauri_plugin_dialog::DialogExt;
use ts_rs::TS;

use super::Machine;

pub const JOB_EVENT: &str = "machine:job";

/// The name a frame runs under.
pub const FRAME_JOB: &str = "Frame";

/// How long a stop may take: the feed hold, the reset and the idle report
/// each have their own timeout in `bf_core`, which add up to 18 s.
pub const STOP_WAIT: Duration = Duration::from_secs(25);

/// File extensions offered in the file dialog.
const GCODE_EXTENSIONS: &[&str] = &["gcode", "nc", "gc", "ngc", "tap"];

/// The file the next `machine_pick_file` checks instead of asking, for tests
/// (the native dialog can't run under the mock runtime).
#[derive(Default)]
pub struct JobPicker(Mutex<Option<PathBuf>>);

impl JobPicker {
    #[cfg(test)]
    pub fn pick(&self, path: PathBuf) {
        *self.0.lock().unwrap() = Some(path);
    }
}

/// The file `machine_pick_file` checked, which `machine_run_file` streams.
/// Its path never comes from the frontend.
#[derive(Default)]
pub struct PendingFile(Mutex<Option<CheckedFile>>);

/// A picked file as it was when it was scanned.
struct CheckedFile {
    path: PathBuf,
    stamp: FileStamp,
    scanned: ScannedFile,
}

/// What tells whether a file changed since it was checked.
#[derive(Debug, Clone, PartialEq, Eq)]
struct FileStamp {
    size: u64,
    modified: Option<SystemTime>,
}

impl FileStamp {
    fn of(path: &Path) -> std::io::Result<Self> {
        let metadata = std::fs::metadata(path)?;
        Ok(FileStamp {
            size: metadata.len(),
            modified: metadata.modified().ok(),
        })
    }
}

/// A picked GCode file and its pre-run checklist.
#[derive(Debug, Clone, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct PickedFile {
    /// The file's name, which the job runs under.
    pub name: String,
    pub preflight: Preflight,
    /// Why the file can't be framed wherever the head is, e.g. it uses
    /// `G92`; `None` if it can.
    pub frame_refusal: Option<String>,
}

/// Asks for a GCode file, scans it against `profile` (the active machine
/// profile; GRBL defaults when there is none) and returns its pre-run
/// checklist. The file is held for `machine_run_file`. `None` if the user
/// cancelled the dialog.
#[tauri::command]
pub async fn machine_pick_file<R: Runtime>(
    app: AppHandle<R>,
    profile: Option<MachineProfile>,
) -> Result<Option<PickedFile>, String> {
    // Check before asking, so the user doesn't pick a file for nothing.
    ready(&handle(&app)?)?;
    let picked = app.state::<JobPicker>().0.lock().unwrap().take();
    let dialog = app.clone();
    tauri::async_runtime::spawn_blocking(move || {
        let path = match picked {
            Some(path) => path,
            None => {
                let picked = dialog
                    .dialog()
                    .file()
                    .set_title("Run GCode file")
                    .add_filter("GCode", GCODE_EXTENSIONS)
                    .blocking_pick_file();
                let Some(file) = picked else { return Ok(None) };
                file.into_path().map_err(|error| error.to_string())?
            }
        };
        let unreadable =
            |error: std::io::Error| format!("Couldn't read {}: {error}", path.display());
        let stamp = FileStamp::of(&path).map_err(unreadable)?;
        let bed = profile.clone().unwrap_or_default();
        let file = File::open(&path).map_err(unreadable)?;
        let scanned = ScannedFile::read(BufReader::new(file), &bed).map_err(unreadable)?;
        // The connection may have changed while the dialog was open.
        let handle = handle(&dialog)?;
        let preflight = file_checks(&dialog, &handle, profile.as_ref(), &scanned);
        let name = file_name(&path);
        let frame_refusal = file_frame_refusal(&scanned);
        *dialog.state::<PendingFile>().0.lock().unwrap() = Some(CheckedFile {
            path,
            stamp,
            scanned,
        });
        Ok(Some(PickedFile {
            name,
            preflight,
            frame_refusal,
        }))
    })
    .await
    .map_err(|error| error.to_string())?
}

/// Streams the file `machine_pick_file` checked. Runs its pre-run checks
/// again against the machine as last reported, refusing on any that blocks
/// or warns and isn't in `acknowledged`, and refuses if the file changed
/// since it was checked. Returns the job's name. Starting resets the
/// overrides to 100%.
#[tauri::command]
pub async fn machine_run_file<R: Runtime>(
    app: AppHandle<R>,
    profile: Option<MachineProfile>,
    acknowledged: Option<Vec<PreflightCheckId>>,
) -> Result<String, String> {
    let handle = handle(&app)?;
    ready(&handle)?;
    tauri::async_runtime::spawn_blocking(move || {
        let pending = app.state::<PendingFile>();
        let mut pending = pending.0.lock().unwrap();
        let Some(checked) = pending.as_ref() else {
            return Err("Pick a GCode file first.".to_string());
        };
        if let Err(changed) = unchanged(checked) {
            *pending = None;
            return Err(changed);
        }
        let name = file_name(&checked.path);
        let checks = file_checks(&app, &handle, profile.as_ref(), &checked.scanned);
        if let Some(refusal) = checks.refusal(&acknowledged.unwrap_or_default()) {
            return Err(refusal);
        }
        let job = file_job(&checked.path, profile.as_ref())
            .map_err(|error| format!("Couldn't read {}: {error}", checked.path.display()))?;
        handle.start_job(job).map_err(|error| error.to_string())?;
        *pending = None;
        Ok(name)
    })
    .await
    .map_err(|error| error.to_string())?
}

/// Traces the outline of the file `machine_pick_file` checked: its bounding
/// box or rubber band (convex hull), with the laser off (or at the profile's
/// low frame power). A file that starts wherever the head is is traced
/// around the head's position. Refuses a file whose bounds are unknown, or
/// that changed since it was checked. Runs as a job named "Frame", like a
/// design's frame; the file stays picked.
#[tauri::command]
pub async fn machine_frame_file<R: Runtime>(
    app: AppHandle<R>,
    profile: Option<MachineProfile>,
    shape: FrameShape,
) -> Result<String, String> {
    let handle = handle(&app)?;
    ready(&handle)?;
    tauri::async_runtime::spawn_blocking(move || {
        let pending = app.state::<PendingFile>();
        let mut pending = pending.0.lock().unwrap();
        let Some(checked) = pending.as_ref() else {
            return Err("Pick a GCode file first.".to_string());
        };
        if let Err(changed) = unchanged(checked) {
            *pending = None;
            return Err(changed);
        }
        let profile = profile.unwrap_or_default();
        let framed = frame_file(
            &checked.scanned,
            &profile,
            Machine::work_position(&app),
            shape,
        )
        .map_err(|error| error.to_string())?;
        let job = Job::from_lines(FRAME_JOB.to_string(), framed.lines());
        handle.start_job(job).map_err(|error| error.to_string())?;
        Ok(FRAME_JOB.to_string())
    })
    .await
    .map_err(|error| error.to_string())?
}

/// Refuses a file that changed since it was checked.
fn unchanged(checked: &CheckedFile) -> Result<(), String> {
    if FileStamp::of(&checked.path).ok().as_ref() == Some(&checked.stamp) {
        return Ok(());
    }
    Err(format!(
        "{} changed since it was checked. Run it again to check it.",
        file_name(&checked.path)
    ))
}

/// The name a file runs under, as `Job::from_file` names it.
fn file_name(path: &Path) -> String {
    path.file_name().map_or_else(
        || path.display().to_string(),
        |name| name.to_string_lossy().into(),
    )
}

/// The pre-run checks for a file against the machine as last reported. A
/// file that starts wherever the head is is placed from the head's reported
/// work position.
fn file_checks<R: Runtime>(
    app: &AppHandle<R>,
    handle: &ConnectionHandle,
    profile: Option<&MachineProfile>,
    scanned: &ScannedFile,
) -> Preflight {
    let status = Machine::of(app).lock().status.clone();
    let head = status
        .as_ref()
        .and_then(|status| status.work_position)
        .map(|position| Point {
            x: position.x,
            y: position.y,
        });
    let summary = scanned.placed(head, &profile.cloned().unwrap_or_default());
    preflight_file(profile, status.as_ref(), handle.homed(), &summary)
}

/// The pre-run checklist for the design, placed as `placement` says: the
/// machine's state, its settings (from `profile`, the active machine
/// profile) and whether the job stays on the bed.
#[tauri::command]
pub async fn machine_preflight<R: Runtime>(
    app: AppHandle<R>,
    document: DesignDocument,
    profile: Option<MachineProfile>,
    placement: JobPlacement,
    name: String,
) -> Result<Preflight, String> {
    let handle = handle(&app)?;
    tauri::async_runtime::spawn_blocking(move || {
        let design = generate(&app, &document, profile.as_ref(), placement, name)?;
        Ok(checks(&app, &handle, profile.as_ref(), &design.job.summary))
    })
    .await
    .map_err(|error| error.to_string())?
}

/// Generates GCode from the design, placed as `placement` says, and streams
/// it to the machine as the job `name`, straight from memory. Returns the
/// plan the UI follows the job's progress on the canvas with.
///
/// The run path is: refuse if not ready, generate, run the pre-run checks
/// (refusing on any that blocks, or warns and isn't in `acknowledged`),
/// then start streaming. Starting resets the overrides to 100%.
#[tauri::command]
pub async fn machine_run_document<R: Runtime>(
    app: AppHandle<R>,
    document: DesignDocument,
    profile: Option<MachineProfile>,
    placement: JobPlacement,
    name: String,
    acknowledged: Option<Vec<PreflightCheckId>>,
) -> Result<RunPlan, String> {
    let handle = handle(&app)?;
    ready(&handle)?;
    tauri::async_runtime::spawn_blocking(move || {
        let design = generate(&app, &document, profile.as_ref(), placement, name)?;
        let checks = checks(&app, &handle, profile.as_ref(), &design.job.summary);
        if let Some(refusal) = checks.refusal(&acknowledged.unwrap_or_default()) {
            return Err(refusal);
        }
        start_design(
            &handle,
            design_job(&design.job.gcode, &design.plan.name, profile.as_ref()),
        )?;
        Ok(design.plan)
    })
    .await
    .map_err(|error| error.to_string())?
}

fn generate<R: Runtime>(
    app: &AppHandle<R>,
    document: &DesignDocument,
    profile: Option<&MachineProfile>,
    placement: JobPlacement,
    name: String,
) -> Result<DesignRun, String> {
    let profile = profile.cloned().unwrap_or_default();
    run(
        document,
        &profile,
        placement,
        Machine::work_position(app),
        name,
    )
    .map_err(|error| error.to_string())
}

/// The pre-run checks against the machine as last reported.
fn checks<R: Runtime>(
    app: &AppHandle<R>,
    handle: &ConnectionHandle,
    profile: Option<&MachineProfile>,
    summary: &JobSummary,
) -> Preflight {
    let status = Machine::of(app).lock().status.clone();
    preflight(profile, status.as_ref(), handle.homed(), summary)
}

/// Streams a generated design's job.
fn start_design(handle: &ConnectionHandle, job: Job) -> Result<(), String> {
    handle.start_job(job).map_err(|error| error.to_string())
}

/// A generated design's GCode as the job `name`, parking where `profile`
/// says once it finishes.
fn design_job(gcode: &str, name: &str, profile: Option<&MachineProfile>) -> Job {
    Job::from_lines(name, gcode.lines()).parked(profile.and_then(MachineProfile::park))
}

/// The file at `path` as a job, parking where `profile` says once it
/// finishes.
fn file_job(path: &Path, profile: Option<&MachineProfile>) -> std::io::Result<Job> {
    Ok(Job::from_file(path)?.parked(profile.and_then(MachineProfile::park)))
}

/// A frame's lines as a job. A frame never parks: the head stays where the
/// frame left it, ready for the job.
fn frame_job<'a>(lines: impl IntoIterator<Item = &'a str>) -> Job {
    Job::from_lines(FRAME_JOB.to_string(), lines)
}

/// Traces the outline of the job the design would be, placed as `placement`
/// says, with the laser off (or at the profile's low frame power). Runs as a
/// job named "Frame", so it shows in the Job panel and can be stopped.
#[tauri::command]
pub async fn machine_frame<R: Runtime>(
    app: AppHandle<R>,
    document: DesignDocument,
    profile: Option<MachineProfile>,
    placement: JobPlacement,
    shape: FrameShape,
) -> Result<String, String> {
    let handle = handle(&app)?;
    ready(&handle)?;
    tauri::async_runtime::spawn_blocking(move || {
        let profile = profile.unwrap_or_default();
        let framed = frame(
            &document,
            &profile,
            placement,
            Machine::work_position(&app),
            shape,
        )
        .map_err(|error| error.to_string())?;
        let job = frame_job(framed.lines());
        handle.start_job(job).map_err(|error| error.to_string())?;
        Ok(FRAME_JOB.to_string())
    })
    .await
    .map_err(|error| error.to_string())?
}

/// The running job's latest progress, or the last job's final progress.
#[tauri::command]
pub fn machine_job<R: Runtime>(app: AppHandle<R>) -> Option<JobProgress> {
    Machine::of(&app).lock().job.clone()
}

/// Feed hold. Resume continues from where the head stopped.
#[tauri::command]
pub fn machine_job_pause<R: Runtime>(app: AppHandle<R>) -> Result<(), String> {
    send(&app, ConnectionHandle::pause_job)
}

/// Resumes a paused job, or continues past a line the machine rejected.
#[tauri::command]
pub fn machine_job_resume<R: Runtime>(app: AppHandle<R>) -> Result<(), String> {
    send(&app, ConnectionHandle::resume_job)
}

/// Stops the job: feed hold, soft reset, then `M5`, leaving the laser off
/// and the machine idle.
#[tauri::command]
pub fn machine_job_stop<R: Runtime>(app: AppHandle<R>) -> Result<(), String> {
    send(&app, ConnectionHandle::stop_job)
}

/// Stops the running job, if any, and waits until the machine has turned
/// the laser off (and air assist, if the job had it on) and is idle. For
/// closing the app mid-job: the window closes only after this returns.
#[tauri::command]
pub async fn machine_job_stop_wait<R: Runtime>(app: AppHandle<R>) -> Result<(), String> {
    let Ok(handle) = handle(&app) else {
        return Ok(());
    };
    tauri::async_runtime::spawn_blocking(move || stop_and_wait(&handle, STOP_WAIT))
        .await
        .map_err(|error| error.to_string())?
}

/// Stops the job on `handle`, if one runs, and waits up to `timeout` for it
/// to end: by then the owner thread has sent `M5` (and `M9`).
pub fn stop_and_wait(handle: &ConnectionHandle, timeout: Duration) -> Result<(), String> {
    if !handle.job_active() {
        return Ok(());
    }
    // A closed connection has no job left to stop.
    if handle.stop_job().is_err() {
        return Ok(());
    }
    let deadline = Instant::now() + timeout;
    while handle.job_active() {
        if Instant::now() >= deadline {
            return Err(
                "The machine didn't confirm the stop. Check that the laser is off.".to_string(),
            );
        }
        std::thread::sleep(Duration::from_millis(20));
    }
    Ok(())
}

/// Moves the feed or laser power override towards `percent` (10-200), live.
/// The status reports' `overrides` show where it got to.
#[tauri::command]
pub fn machine_override<R: Runtime>(
    app: AppHandle<R>,
    kind: OverrideKind,
    percent: u16,
) -> Result<(), String> {
    send(&app, |handle| handle.set_override(kind, percent))
}

fn handle<R: Runtime>(app: &AppHandle<R>) -> Result<ConnectionHandle, String> {
    let inner = Machine::of(app).lock();
    let connection = inner.connection.as_ref();
    connection
        .map(|connection| connection.handle())
        .ok_or_else(|| "Connect to the machine first.".to_string())
}

fn ready(handle: &ConnectionHandle) -> Result<(), String> {
    if handle.job_active() {
        return Err("A job is already running.".to_string());
    }
    Ok(())
}

fn send<R: Runtime>(
    app: &AppHandle<R>,
    command: impl FnOnce(&ConnectionHandle) -> Result<(), SendError>,
) -> Result<(), String> {
    let handle = handle(app)?;
    command(&handle).map_err(|error| error.to_string())
}

#[cfg(test)]
mod tests {
    use bf_core::machine::{AxisValues, Park};
    use bf_core::project::Point;

    use super::*;

    fn parking_profile() -> MachineProfile {
        MachineProfile {
            park_position: Some(Point { x: -150.0, y: -5.0 }),
            max_rate: AxisValues {
                x: 6000.0,
                y: 4000.0,
                z: 500.0,
            },
            ..MachineProfile::default()
        }
    }

    const PARKED: Park = Park {
        position: Point { x: -150.0, y: -5.0 },
        feed: 4000.0,
    };

    #[test]
    fn design_jobs_park_where_the_profile_says() {
        let profile = parking_profile();
        let job = design_job("G0 X1\nM5", "Tag", Some(&profile));
        assert_eq!((job.name.as_str(), job.park), ("Tag", Some(PARKED)));
        assert_eq!(design_job("M5", "Tag", None).park, None);
        assert_eq!(
            design_job("M5", "Tag", Some(&MachineProfile::default())).park,
            None,
            "parking off"
        );
    }

    #[test]
    fn file_jobs_park_where_the_profile_says() {
        let path = std::env::temp_dir().join(format!("bf-park-{}.gcode", std::process::id()));
        std::fs::write(&path, "G1 X5 F3000\n").unwrap();
        let profile = parking_profile();

        assert_eq!(file_job(&path, Some(&profile)).unwrap().park, Some(PARKED));
        assert_eq!(file_job(&path, None).unwrap().park, None);
        let _ = std::fs::remove_file(&path);
    }

    #[test]
    fn frames_never_park() {
        let job = frame_job("G0 X1\nG0 X0".lines());
        assert_eq!((job.name.as_str(), job.park), (FRAME_JOB, None));
    }
}
