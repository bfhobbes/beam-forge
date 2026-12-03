//! Measurements for the spike (#62), switched on by environment variables so
//! the window behaves normally otherwise. Results go to stdout as single
//! `BF_SIM_*` lines a script can read.
//!
//! - `BF_SIM_REPORT_FIRST_FRAME=1`: prints `BF_SIM_FIRST_FRAME <unix ms>`
//!   when the second frame starts, i.e. once the first one was presented.
//! - `BF_SIM_BENCH_SEGMENTS=<n>`: once the burn view holds at least `n`
//!   segments and no more arrive for a second (stream a job in with
//!   `cargo run --release --example stream_job`), measures 300 frames with the view still (the cached mesh
//!   is reused) and 300 zooming by a hair every frame (the mesh is rebuilt,
//!   as when panning), prints `BF_SIM_BENCH ...` and closes the window.

use std::io::Write;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use eframe::egui::{Context, ViewportCommand};

use crate::burn_view::BurnView;

const FRAMES: usize = 300;
/// Frames skipped at the start of each phase while caches settle.
const WARM_UP: usize = 10;
/// How long the segment count must hold before measuring.
const SETTLE: Duration = Duration::from_secs(1);

#[derive(Debug, Default)]
pub struct Bench {
    report_first_frame: bool,
    segments: Option<usize>,
    frames: u64,
    phase: Phase,
    /// Segment count last frame, and when it last changed.
    seen: (usize, Option<Instant>),
    still: Vec<f32>,
    moving: Vec<f32>,
}

#[derive(Debug, Default, PartialEq)]
enum Phase {
    #[default]
    Waiting,
    Still,
    Moving,
    Done,
}

impl Bench {
    /// The measurements asked for in the environment, if any.
    pub fn from_env() -> Option<Bench> {
        let report_first_frame = std::env::var_os("BF_SIM_REPORT_FIRST_FRAME").is_some();
        let segments = std::env::var("BF_SIM_BENCH_SEGMENTS")
            .ok()
            .and_then(|n| n.parse().ok());
        (report_first_frame || segments.is_some()).then(|| Bench {
            report_first_frame,
            segments,
            ..Bench::default()
        })
    }

    /// Called at the start of every frame with the previous frame's CPU time.
    pub fn frame(&mut self, ctx: &Context, burns: &mut BurnView, cpu: Option<f32>) {
        self.frames += 1;
        if self.report_first_frame && self.frames <= 2 {
            if self.frames == 2 {
                let now = SystemTime::now()
                    .duration_since(UNIX_EPOCH)
                    .map_or(0, |since| since.as_millis());
                report(&format!("BF_SIM_FIRST_FRAME {now}"));
            }
            ctx.request_repaint();
        }
        let Some(target) = self.segments else {
            return;
        };
        let cpu_ms = cpu.map(|seconds| seconds * 1000.0);
        match self.phase {
            Phase::Waiting => {
                // Start once the whole job has arrived: enough segments, and
                // none new for a second.
                let count = burns.segments();
                if count != self.seen.0 || self.seen.1.is_none() {
                    self.seen = (count, Some(Instant::now()));
                }
                let settled = self.seen.1.is_some_and(|at| at.elapsed() >= SETTLE);
                if count < target || !settled {
                    return;
                }
                self.phase = Phase::Still;
            }
            Phase::Still => {
                self.still.extend(cpu_ms);
                if self.still.len() >= FRAMES + WARM_UP {
                    self.phase = Phase::Moving;
                }
            }
            Phase::Moving => {
                self.moving.extend(cpu_ms);
                if self.moving.len() >= FRAMES + WARM_UP {
                    self.phase = Phase::Done;
                    report(&format!(
                        "BF_SIM_BENCH segments={} still {} moving {}",
                        burns.segments(),
                        summary(&self.still[WARM_UP..]),
                        summary(&self.moving[WARM_UP..])
                    ));
                    ctx.send_viewport_cmd(ViewportCommand::Close);
                    return;
                }
            }
            Phase::Done => return,
        }
        if self.phase == Phase::Moving {
            burns.nudge(self.frames);
        }
        ctx.request_repaint();
    }
}

fn report(line: &str) {
    let mut out = std::io::stdout().lock();
    let _ = writeln!(out, "{line}");
    let _ = out.flush();
}

/// `mean=… p50=… p95=… max=…` in milliseconds.
fn summary(samples: &[f32]) -> String {
    let mut sorted = samples.to_vec();
    sorted.sort_by(f32::total_cmp);
    let at = |q: f32| sorted[((sorted.len() - 1) as f32 * q).round() as usize];
    let mean = sorted.iter().sum::<f32>() / sorted.len() as f32;
    format!(
        "mean={mean:.2}ms p50={:.2}ms p95={:.2}ms max={:.2}ms",
        at(0.5),
        at(0.95),
        at(1.0)
    )
}
