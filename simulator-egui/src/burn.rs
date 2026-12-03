//! The burn view's model (the Svelte app's `burn.ts`): what each trace
//! segment looks like, which pass it belongs to, and where the head is at any
//! moment of playback. Pure, so it is testable without a window;
//! `burn_view.rs` paints it.

use std::collections::HashMap;

use bf_sim_host::burn::{BurnSegment, Laser};
use eframe::egui::Color32;

/// Travel: laser off. Burn: moving with the laser on. Dwell: on, head still.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Kind {
    Travel,
    Burn,
    Dwell,
}

pub fn kind(segment: &BurnSegment) -> Kind {
    if segment.stationary {
        Kind::Dwell
    } else if segment.power > 0.0 {
        Kind::Burn
    } else {
        Kind::Travel
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Colouring {
    Power,
    Pass,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct DrawOptions {
    pub show_travel: bool,
    pub colouring: Colouring,
}

impl Default for DrawOptions {
    fn default() -> Self {
        DrawOptions {
            show_travel: true,
            colouring: Colouring::Power,
        }
    }
}

/// How a segment is stroked. Widths are in screen points.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Style {
    pub kind: Kind,
    pub colour: Color32,
    pub width: f32,
    pub dashed: bool,
}

/// Shades of power: enough to see M4 ramps.
pub const POWER_LEVELS: f64 = 32.0;
/// Scorch colour on the bed's material.
const SCORCH: [u8; 3] = [0x2b, 0x16, 0x08];
const TRAVEL: [u8; 3] = [0x25, 0x63, 0xeb];
/// Distinct hues for pass 1, 2, 3... repeating.
pub const PASS_COLOURS: [[u8; 3]; 6] = [
    [0x1f, 0x29, 0x37],
    [0xdc, 0x26, 0x26],
    [0x25, 0x63, 0xeb],
    [0x16, 0xa3, 0x4a],
    [0x93, 0x33, 0xea],
    [0xea, 0x58, 0x0c],
];
pub const HIGHLIGHT: Color32 = Color32::from_rgb(0xf5, 0x9e, 0x0b);

fn rgba([r, g, b]: [u8; 3], alpha: f64) -> Color32 {
    Color32::from_rgba_unmultiplied(r, g, b, (alpha.clamp(0.0, 1.0) * 255.0).round() as u8)
}

fn level(power: f64) -> f64 {
    (power.clamp(0.0, 1.0) * POWER_LEVELS).round() / POWER_LEVELS
}

/// The style a segment is drawn with, or `None` if it is hidden. In power
/// colouring a burn's opacity is its power fraction, so `M4` ramps fade in
/// and out with speed exactly as the trace says.
pub fn style_of(segment: &BurnSegment, pass: u32, options: DrawOptions) -> Option<Style> {
    let kind = kind(segment);
    if kind == Kind::Travel {
        return options.show_travel.then_some(Style {
            kind,
            colour: rgba(TRAVEL, 0.35),
            width: 1.0,
            dashed: true,
        });
    }
    let by_pass = options.colouring == Colouring::Pass;
    let colour = if by_pass {
        rgba(PASS_COLOURS[pass as usize % PASS_COLOURS.len()], 0.9)
    } else {
        // Faint but visible even at the lowest power.
        rgba(SCORCH, 0.08 + 0.92 * level(segment.power))
    };
    Some(Style {
        kind,
        colour,
        width: if kind == Kind::Dwell { 0.0 } else { 1.5 },
        dashed: false,
    })
}

/// Rounds a point to 0.01 mm so a repeated path starts at the "same" place.
fn point_key([x, y]: [f64; 2]) -> (i64, i64) {
    ((x * 100.0).round() as i64, (y * 100.0).round() as i64)
}

/// The recorded trace, with what the view needs precomputed as segments
/// arrive: each segment's pass and the segments each line queued.
///
/// A path is a run of laser-on segments between travel moves. A job that
/// repeats a path starts the repeat where the first started, so a path's
/// pass is how many earlier paths started at the same point, plus one.
#[derive(Debug, Default)]
pub struct BurnModel {
    pub segments: Vec<BurnSegment>,
    /// 0-based pass of each segment; travel takes the pass of the path before.
    pub passes: Vec<u32>,
    pub by_line: HashMap<u64, Vec<usize>>,
    starts: HashMap<(i64, i64), u32>,
    pass: u32,
    burning: bool,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Cursor {
    pub index: usize,
    pub position: [f64; 2],
    /// The head is partway along the segment, rather than stopped after it.
    pub running: bool,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Bounds {
    pub min: [f64; 2],
    pub max: [f64; 2],
}

impl Bounds {
    fn add(&mut self, [x, y]: [f64; 2]) {
        self.min = [self.min[0].min(x), self.min[1].min(y)];
        self.max = [self.max[0].max(x), self.max[1].max(y)];
    }
}

impl BurnModel {
    pub fn append(&mut self, segments: Vec<BurnSegment>) {
        for segment in segments {
            let on = kind(&segment) != Kind::Travel;
            if on && !self.burning {
                let key = point_key(segment.start);
                self.pass = self.starts.get(&key).copied().unwrap_or(0);
                self.starts.insert(key, self.pass + 1);
            }
            self.burning = on;
            let index = self.segments.len();
            self.by_line.entry(segment.line).or_default().push(index);
            self.segments.push(segment);
            self.passes.push(self.pass);
        }
    }

    pub fn len(&self) -> usize {
        self.segments.len()
    }

    pub fn is_empty(&self) -> bool {
        self.segments.is_empty()
    }

    /// When the trace starts and ends, in app clock ms; (0, 0) when empty.
    pub fn span(&self) -> (f64, f64) {
        (
            self.segments.first().map_or(0.0, |s| s.t0),
            self.segments.last().map_or(0.0, |s| s.t1),
        )
    }

    /// How many segments have finished by `time`.
    pub fn finished_by(&self, time: f64) -> usize {
        self.segments.partition_point(|segment| segment.t1 <= time)
    }

    /// The head at `time`: where it is, and the segment it is on or last finished.
    pub fn at(&self, time: f64) -> Option<Cursor> {
        let finished = self.finished_by(time);
        if let Some(running) = self.segments.get(finished)
            && running.t0 < time
        {
            return Some(Cursor {
                index: finished,
                position: along(running, time),
                running: true,
            });
        }
        let index = finished.checked_sub(1)?;
        Some(Cursor {
            index,
            position: self.segments[index].end,
            running: false,
        })
    }

    /// Bounds of the trace and bed together, so a fit shows both.
    pub fn bounds(&self, bed: Option<([f64; 2], [f64; 2])>) -> Option<Bounds> {
        let mut bounds = bed.map(|(origin, size)| Bounds {
            min: origin,
            max: [origin[0] + size[0], origin[1] + size[1]],
        });
        for segment in &self.segments {
            for point in [segment.start, segment.end] {
                match &mut bounds {
                    Some(bounds) => bounds.add(point),
                    None => {
                        bounds = Some(Bounds {
                            min: point,
                            max: point,
                        })
                    }
                }
            }
        }
        bounds
    }

    /// The nearest drawn burn to a point within `radius` mm, if any.
    pub fn nearest(&self, point: [f64; 2], radius: f64, up_to: usize) -> Option<usize> {
        let mut best = None;
        let mut best_distance = radius;
        for (index, segment) in self.segments.iter().enumerate().take(up_to) {
            if kind(segment) == Kind::Travel {
                continue;
            }
            let distance = distance_to_segment(point, segment.start, segment.end);
            if distance <= best_distance {
                best = Some(index);
                best_distance = distance;
            }
        }
        best
    }
}

/// Where the head is on a segment at `time`. Speed changes evenly from
/// `start_speed` to `end_speed`, so distance grows quadratically.
pub fn along(segment: &BurnSegment, time: f64) -> [f64; 2] {
    let total = (segment.t1 - segment.t0) / 1000.0;
    let elapsed = ((time - segment.t0) / 1000.0).clamp(0.0, total.max(0.0));
    let v0 = segment.start_speed / 60.0;
    let v1 = segment.end_speed / 60.0;
    let distance = (v0 + v1) / 2.0 * total;
    let travelled = if total > 0.0 {
        v0 * elapsed + (v1 - v0) / total * elapsed * elapsed / 2.0
    } else {
        0.0
    };
    let fraction = if distance > 0.0 {
        travelled / distance
    } else if total > 0.0 {
        elapsed / total
    } else {
        1.0
    };
    let [x0, y0] = segment.start;
    let [x1, y1] = segment.end;
    [x0 + (x1 - x0) * fraction, y0 + (y1 - y0) * fraction]
}

fn distance_to_segment([px, py]: [f64; 2], [x0, y0]: [f64; 2], [x1, y1]: [f64; 2]) -> f64 {
    let (dx, dy) = (x1 - x0, y1 - y0);
    let length_squared = dx * dx + dy * dy;
    let t = if length_squared > 0.0 {
        (((px - x0) * dx + (py - y0) * dy) / length_squared).clamp(0.0, 1.0)
    } else {
        0.0
    };
    (px - (x0 + t * dx)).hypot(py - (y0 + t * dy))
}

/// The modal state a segment ran under, as G-code words.
pub fn modal(segment: &BurnSegment) -> Vec<String> {
    let mut words = vec![
        if segment.stationary {
            "Dwell"
        } else if segment.rapid {
            "G0"
        } else {
            "G1"
        }
        .to_string(),
    ];
    words.push(
        match segment.laser {
            Laser::Dynamic => "M4",
            Laser::Constant => "M3",
            Laser::Off => "M5",
        }
        .to_string(),
    );
    words.push(format!("{}% power", (segment.power * 100.0).round()));
    if !segment.stationary {
        words.push(format!("F{}", segment.feed.round()));
    }
    words.push(if segment.air_assist { "M8 air" } else { "M9" }.to_string());
    words
}

/// A grid step in mm that leaves at least `min_points` between lines.
pub fn grid_step(points_per_mm: f64, min_points: f64) -> f64 {
    [1.0, 5.0, 10.0, 50.0, 100.0, 500.0, 1000.0]
        .into_iter()
        .find(|step| step * points_per_mm >= min_points)
        .unwrap_or(1000.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    pub fn segment(start: [f64; 2], end: [f64; 2], t: (f64, f64), power: f64) -> BurnSegment {
        BurnSegment {
            start,
            end,
            t0: t.0,
            t1: t.1,
            start_speed: 600.0,
            end_speed: 600.0,
            feed: 600.0,
            power,
            laser: if power > 0.0 {
                Laser::Constant
            } else {
                Laser::Off
            },
            air_assist: false,
            rapid: power == 0.0,
            stationary: false,
            line: 1,
        }
    }

    #[test]
    fn a_repeated_path_is_a_second_pass() {
        let mut model = BurnModel::default();
        model.append(vec![
            segment([0.0, 0.0], [10.0, 0.0], (0.0, 1.0), 1.0),
            segment([10.0, 0.0], [0.0, 0.0], (1.0, 2.0), 0.0),
            segment([0.0, 0.0], [10.0, 0.0], (2.0, 3.0), 1.0),
        ]);
        assert_eq!(model.passes, [0, 0, 1]);
        let style = style_of(
            &model.segments[2],
            1,
            DrawOptions {
                show_travel: true,
                colouring: Colouring::Pass,
            },
        );
        assert_eq!(style.unwrap().colour, rgba(PASS_COLOURS[1], 0.9));
        assert!(
            style_of(
                &model.segments[1],
                0,
                DrawOptions {
                    show_travel: false,
                    colouring: Colouring::Power,
                }
            )
            .is_none()
        );
    }

    #[test]
    fn the_cursor_follows_the_clock() {
        let mut model = BurnModel::default();
        model.append(vec![
            segment([0.0, 0.0], [10.0, 0.0], (0.0, 1000.0), 1.0),
            segment([10.0, 0.0], [10.0, 10.0], (1000.0, 2000.0), 1.0),
        ]);
        assert_eq!(model.span(), (0.0, 2000.0));
        assert_eq!(model.finished_by(1500.0), 1);
        let cursor = model.at(1500.0).unwrap();
        assert!(cursor.running);
        assert_eq!(cursor.index, 1);
        assert_eq!(cursor.position, [10.0, 5.0]);
        assert_eq!(model.at(5000.0).unwrap().position, [10.0, 10.0]);
        assert_eq!(model.nearest([5.0, 0.5], 1.0, 2), Some(0));
        assert_eq!(model.nearest([5.0, 5.0], 1.0, 2), None);
    }

    #[test]
    fn grid_steps_and_modal_words() {
        assert_eq!(grid_step(2.0, 8.0), 5.0);
        assert_eq!(grid_step(0.001, 8.0), 1000.0);
        let words = modal(&segment([0.0, 0.0], [1.0, 0.0], (0.0, 1.0), 0.5));
        assert_eq!(words, ["G1", "M3", "50% power", "F600", "M9"]);
    }
}
