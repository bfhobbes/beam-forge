//! Keeps the computer awake while a job runs: no idle sleep, no display
//! sleep, no screen saver. A suspend mid-job stops the USB serial stream and
//! ruins the job.
//!
//! [`KeepAwake`] decides when the lock is held (a job is active and the
//! setting is on); an [`Inhibitor`] holds it. Both run on one thread of
//! their own: Windows ties the lock to the thread that took it, and a slow
//! D-Bus call on Linux must not stall the thread streaming the job. Failing
//! to take the lock logs a line in the machine console
//! ([`KEEP_AWAKE_EVENT`]) and the job runs anyway.

use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::Mutex;
use std::sync::mpsc::{self, Sender};
use std::time::Duration;

use bf_core::machine::JobState;
use tauri::{AppHandle, Emitter, Manager, Runtime};

/// Carries a line for the machine console when the lock can't be taken.
pub const KEEP_AWAKE_EVENT: &str = "machine:keep-awake";

/// Shown by the OS next to the lock, e.g. in `powercfg /requests`.
const REASON: &str = "A laser job is running";
const APP_NAME: &str = "Beam Forge";
const APP_ID: &str = "dev.bfhobbes.beamforge";

/// Holds the OS's sleep, display sleep and screen saver off.
pub trait Inhibitor {
    /// Takes the lock. An error says why it couldn't; part of it may still
    /// be held, so [`release`](Inhibitor::release) follows either way.
    fn acquire(&mut self) -> Result<(), String>;
    /// Drops whatever `acquire` took.
    fn release(&mut self);
}

/// Holds the lock from a job's first active progress until it is done, the
/// machine disconnects or the app exits, while the setting is on.
pub struct KeepAwake<I> {
    inhibitor: I,
    enabled: bool,
    job_active: bool,
    /// `acquire` was called and `release` not yet. Stays set when acquiring
    /// failed, so a job logs the failure once instead of on every progress.
    held: bool,
}

impl<I: Inhibitor> KeepAwake<I> {
    /// On by default, like the setting.
    pub fn new(inhibitor: I) -> Self {
        KeepAwake {
            inhibitor,
            enabled: true,
            job_active: false,
            held: false,
        }
    }

    /// The setting changed. A line for the console if the lock couldn't be taken.
    pub fn set_enabled(&mut self, enabled: bool) -> Option<String> {
        self.enabled = enabled;
        self.update()
    }

    /// A job's progress arrived.
    pub fn job(&mut self, state: &JobState) -> Option<String> {
        self.job_active = !state.is_done();
        self.update()
    }

    /// The machine disconnected or the app is exiting: no job can run.
    pub fn disconnected(&mut self) {
        self.job_active = false;
        self.update();
    }

    fn update(&mut self) -> Option<String> {
        let want = self.enabled && self.job_active;
        if want && !self.held {
            self.held = true;
            if let Err(reason) = self.inhibitor.acquire() {
                return Some(format!("Couldn't keep the computer awake: {reason}"));
            }
        } else if !want && self.held {
            self.held = false;
            self.inhibitor.release();
        }
        None
    }
}

/// The OS's own locks, via the `keepawake` crate. Windows:
/// `SetThreadExecutionState` (SYSTEM and DISPLAY in `powercfg /requests`).
/// Linux: `org.freedesktop.ScreenSaver` on the session bus and a logind
/// `idle` inhibitor, taken separately so one missing service doesn't lose
/// the other.
#[derive(Default)]
pub struct SystemInhibitor {
    held: Vec<keepawake::KeepAwake>,
}

impl SystemInhibitor {
    fn locks() -> Vec<keepawake::Builder> {
        let lock = |display: bool, idle: bool| {
            let mut builder = keepawake::Builder::default();
            builder
                .display(display)
                .idle(idle)
                .reason(REASON)
                .app_name(APP_NAME)
                .app_reverse_domain(APP_ID);
            builder
        };
        if cfg!(target_os = "linux") {
            vec![lock(true, false), lock(false, true)]
        } else {
            vec![lock(true, true)]
        }
    }
}

impl Inhibitor for SystemInhibitor {
    fn acquire(&mut self) -> Result<(), String> {
        let mut errors = Vec::new();
        for lock in Self::locks() {
            match lock.create() {
                Ok(held) => self.held.push(held),
                Err(error) => errors.push(error.to_string()),
            }
        }
        if errors.is_empty() {
            Ok(())
        } else {
            Err(errors.join("; "))
        }
    }

    fn release(&mut self) {
        for held in self.held.drain(..) {
            // On Linux, dropping panics if the session bus has gone away;
            // the lock went with it.
            let _ = catch_unwind(AssertUnwindSafe(|| drop(held)));
        }
    }
}

enum Message {
    Enabled(bool),
    Job(JobState),
    Disconnected,
    /// Answers once every message before it is handled.
    Flush(mpsc::Sender<()>),
}

/// The keep-awake thread, started on first use.
#[derive(Default)]
pub struct KeepAwakeThread(Mutex<Option<Sender<Message>>>);

impl KeepAwakeThread {
    fn send<R: Runtime>(app: &AppHandle<R>, message: Message) {
        let state = app.state::<KeepAwakeThread>();
        let mut sender = state
            .0
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        let sender = sender.get_or_insert_with(|| spawn(app.clone()));
        let _ = sender.send(message);
    }
}

fn spawn<R: Runtime>(app: AppHandle<R>) -> Sender<Message> {
    let (sender, receiver) = mpsc::channel();
    std::thread::Builder::new()
        .name("keep-awake".to_string())
        .spawn(move || {
            let mut keep_awake = KeepAwake::new(SystemInhibitor::default());
            for message in receiver {
                let note = match message {
                    Message::Enabled(enabled) => keep_awake.set_enabled(enabled),
                    Message::Job(state) => keep_awake.job(&state),
                    Message::Disconnected => {
                        keep_awake.disconnected();
                        None
                    }
                    Message::Flush(done) => {
                        let _ = done.send(());
                        None
                    }
                };
                if let Some(note) = note {
                    let _ = app.emit(KEEP_AWAKE_EVENT, note);
                }
            }
        })
        .expect("Unable to start the keep-awake thread");
    sender
}

/// A job's progress arrived.
pub fn job<R: Runtime>(app: &AppHandle<R>, state: &JobState) {
    KeepAwakeThread::send(app, Message::Job(state.clone()));
}

/// The machine disconnected: drops the lock.
pub fn disconnected<R: Runtime>(app: &AppHandle<R>) {
    KeepAwakeThread::send(app, Message::Disconnected);
}

/// For when the app exits: drops the lock, waiting up to `timeout`.
pub fn release_and_wait<R: Runtime>(app: &AppHandle<R>, timeout: Duration) {
    let (done, wait) = mpsc::channel();
    KeepAwakeThread::send(app, Message::Disconnected);
    KeepAwakeThread::send(app, Message::Flush(done));
    let _ = wait.recv_timeout(timeout);
}

/// "Keep this computer awake while a job runs". The frontend keeps the
/// preference and sends it at startup and whenever it changes; it applies
/// at once, mid-job included.
#[tauri::command]
pub fn machine_set_keep_awake<R: Runtime>(app: AppHandle<R>, enabled: bool) {
    KeepAwakeThread::send(&app, Message::Enabled(enabled));
}

#[cfg(test)]
mod tests {
    use std::cell::RefCell;
    use std::rc::Rc;

    use super::*;

    #[derive(Default)]
    struct Log {
        acquired: u32,
        released: u32,
        held: bool,
    }

    /// Records calls; fails to acquire when `failure` is set.
    #[derive(Clone, Default)]
    struct Fake {
        log: Rc<RefCell<Log>>,
        failure: Option<String>,
    }

    impl Inhibitor for Fake {
        fn acquire(&mut self) -> Result<(), String> {
            let mut log = self.log.borrow_mut();
            log.acquired += 1;
            match &self.failure {
                Some(reason) => Err(reason.clone()),
                None => {
                    log.held = true;
                    Ok(())
                }
            }
        }

        fn release(&mut self) {
            let mut log = self.log.borrow_mut();
            log.released += 1;
            log.held = false;
        }
    }

    fn keep_awake() -> (KeepAwake<Fake>, Rc<RefCell<Log>>) {
        let fake = Fake::default();
        let log = fake.log.clone();
        (KeepAwake::new(fake), log)
    }

    fn running(keep_awake: &mut KeepAwake<Fake>) {
        assert_eq!(keep_awake.job(&JobState::Running), None);
        assert_eq!(keep_awake.job(&JobState::Paused), None);
        assert_eq!(keep_awake.job(&JobState::Running), None);
    }

    #[test]
    fn a_job_takes_the_lock_once() {
        let (mut keep_awake, log) = keep_awake();
        running(&mut keep_awake);
        assert_eq!(keep_awake.job(&JobState::Stopping), None);
        let log = log.borrow();
        assert_eq!((log.acquired, log.released), (1, 0));
        assert!(log.held);
    }

    #[test]
    fn however_a_job_ends_the_lock_is_released() {
        let ends = [
            JobState::Finished,
            JobState::Stopped { warning: None },
            JobState::Failed {
                reason: "Alarm".to_string(),
            },
        ];
        for end in ends {
            let (mut keep_awake, log) = keep_awake();
            running(&mut keep_awake);
            assert_eq!(keep_awake.job(&end), None);
            let log = log.borrow();
            assert_eq!((log.acquired, log.released), (1, 1), "{end:?}");
            assert!(!log.held);
        }
    }

    #[test]
    fn disconnecting_releases_the_lock() {
        let (mut keep_awake, log) = keep_awake();
        running(&mut keep_awake);
        keep_awake.disconnected();
        assert_eq!((log.borrow().acquired, log.borrow().released), (1, 1));
        // A disconnect with nothing held does nothing.
        keep_awake.disconnected();
        assert_eq!(log.borrow().released, 1);
    }

    #[test]
    fn the_next_job_takes_it_again() {
        let (mut keep_awake, log) = keep_awake();
        running(&mut keep_awake);
        keep_awake.job(&JobState::Finished);
        running(&mut keep_awake);
        assert_eq!((log.borrow().acquired, log.borrow().released), (2, 1));
    }

    #[test]
    fn with_the_setting_off_no_lock_is_taken() {
        let (mut keep_awake, log) = keep_awake();
        assert_eq!(keep_awake.set_enabled(false), None);
        running(&mut keep_awake);
        keep_awake.job(&JobState::Finished);
        assert_eq!((log.borrow().acquired, log.borrow().released), (0, 0));
    }

    #[test]
    fn toggling_mid_job_releases_and_takes_the_lock() {
        let (mut keep_awake, log) = keep_awake();
        running(&mut keep_awake);
        assert_eq!(keep_awake.set_enabled(false), None);
        assert!(!log.borrow().held);
        assert_eq!(keep_awake.set_enabled(true), None);
        assert!(log.borrow().held);
        keep_awake.job(&JobState::Finished);
        assert_eq!((log.borrow().acquired, log.borrow().released), (2, 2));
    }

    #[test]
    fn toggling_without_a_job_takes_nothing() {
        let (mut keep_awake, log) = keep_awake();
        keep_awake.set_enabled(false);
        keep_awake.set_enabled(true);
        assert_eq!(log.borrow().acquired, 0);
    }

    #[test]
    fn a_failing_inhibitor_logs_once_and_the_job_goes_on() {
        let fake = Fake {
            failure: Some("no D-Bus session".to_string()),
            ..Fake::default()
        };
        let log = fake.log.clone();
        let mut keep_awake = KeepAwake::new(fake);
        assert_eq!(
            keep_awake.job(&JobState::Running).as_deref(),
            Some("Couldn't keep the computer awake: no D-Bus session")
        );
        // Later progress doesn't retry or log again.
        assert_eq!(keep_awake.job(&JobState::Running), None);
        assert_eq!(keep_awake.job(&JobState::Finished), None);
        assert_eq!(log.borrow().acquired, 1);
        // Whatever part of the lock it got is still dropped.
        assert_eq!(log.borrow().released, 1);
    }

    /// Linux CI has no desktop session to take the lock from.
    #[cfg(windows)]
    #[test]
    fn the_system_inhibitor_takes_and_releases_the_lock() {
        let mut inhibitor = SystemInhibitor::default();
        assert_eq!(inhibitor.acquire(), Ok(()));
        assert_eq!(inhibitor.held.len(), 1);
        inhibitor.release();
        assert!(inhibitor.held.is_empty());
    }
}
