//! The burn view: the bed with everything the head traced, pan and zoom,
//! playback, picking a burn to highlight its line, and PNG export.
//!
//! egui repaints the whole window each frame and its painter re-tessellates
//! every shape it is given, so finished segments are tessellated once into a
//! cached mesh (like the Svelte app's offscreen canvas). Only new segments
//! are added each frame; panning, zooming or a new style rebuilds it.

use std::sync::{Arc, Mutex};

use bf_egui_kit::widgets::{self, BadgeVariant};
use bf_egui_kit::{Button, Icon, Palette, Size, Variant};
use bf_sim_host::link::Host;
use bf_sim_host::machine::MachineSnapshot;
use eframe::egui::{
    self, Align2, Color32, ColorImage, FontId, Mesh, Pos2, Rect, Sense, Shape, Stroke, Ui, Vec2,
    WidgetInfo, epaint::Tessellator,
};

use crate::burn::{BurnModel, Colouring, DrawOptions, HIGHLIGHT, Kind, grid_step, modal, style_of};
use crate::export::{png_bytes, save_download};
use crate::format::clock;

/// Playback speeds: simulated ms per wall ms.
const RATES: [(f64, &str); 3] = [(1.0, "1x"), (10.0, "10x"), (100.0, "100x")];
const COLOURINGS: [(Colouring, &str); 2] =
    [(Colouring::Power, "By power"), (Colouring::Pass, "By pass")];
/// How close (screen points) a click must be to pick a burn.
const PICK_RADIUS: f64 = 6.0;
const OUTSIDE: Color32 = Color32::from_rgb(0xd4, 0xd4, 0xd8);
const MATERIAL: Color32 = Color32::from_rgb(0xf3, 0xea, 0xdb);

/// Bed mm at the canvas's bottom-left corner, and points per mm.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct View {
    pub x: f64,
    pub y: f64,
    pub scale: f64,
}

impl View {
    fn to_screen(self, rect: Rect, [x, y]: [f64; 2]) -> Pos2 {
        Pos2::new(
            rect.min.x + ((x - self.x) * self.scale) as f32,
            rect.max.y - ((y - self.y) * self.scale) as f32,
        )
    }

    fn to_bed(self, rect: Rect, point: Pos2) -> [f64; 2] {
        [
            self.x + f64::from(point.x - rect.min.x) / self.scale,
            self.y + f64::from(rect.max.y - point.y) / self.scale,
        ]
    }
}

/// What the cached mesh was built for; any change rebuilds it.
#[derive(Debug, Clone, Copy, PartialEq)]
struct CacheKey {
    view: View,
    rect: Rect,
    pixels_per_point: f32,
    options: DrawOptions,
    generation: Option<u32>,
}

#[derive(Default)]
struct MeshCache {
    key: Option<CacheKey>,
    mesh: Arc<Mesh>,
    baked: usize,
}

pub struct BurnView {
    model: BurnModel,
    generation: Option<u32>,
    since: u32,
    truncated: bool,
    notice: String,
    /// Following the machine, or replaying the trace at `cursor` (app clock ms).
    live: bool,
    playing: bool,
    cursor: f64,
    rate: f64,
    last_tick: Option<f64>,
    options: DrawOptions,
    view: View,
    fitted: bool,
    cache: MeshCache,
    /// The burn view's rect while a screenshot for PNG export is pending.
    capture: Option<Rect>,
    screenshot: Arc<Mutex<Option<Arc<ColorImage>>>>,
}

impl Default for BurnView {
    fn default() -> Self {
        BurnView {
            model: BurnModel::default(),
            generation: None,
            since: 0,
            truncated: false,
            notice: String::new(),
            live: true,
            playing: false,
            cursor: 0.0,
            rate: 10.0,
            last_tick: None,
            options: DrawOptions::default(),
            view: View {
                x: 0.0,
                y: 0.0,
                scale: 1.0,
            },
            fitted: false,
            cache: MeshCache::default(),
            capture: None,
            screenshot: Arc::default(),
        }
    }
}

impl BurnView {
    pub fn segments(&self) -> usize {
        self.model.len()
    }

    /// Takes the new trace from the host. A big job arrives in several batches.
    pub fn poll(&mut self, host: &Host) {
        for _ in 0..50 {
            let batch = host.with_machine(|machine, _| machine.burns(self.since));
            if Some(batch.generation) != self.generation {
                let asked = self.since;
                self.reset(batch.generation);
                if asked != 0 {
                    continue;
                }
            }
            if !batch.segments.is_empty() {
                self.model.append(batch.segments);
            }
            self.since = batch.next;
            self.truncated = batch.truncated;
            if batch.next >= batch.total {
                break;
            }
        }
    }

    fn reset(&mut self, generation: u32) {
        self.model = BurnModel::default();
        self.generation = Some(generation);
        self.since = 0;
        self.live = true;
        self.playing = false;
    }

    /// Zooms in and out by a hair, alternately: the benchmark uses this to
    /// make every frame rebuild the mesh, as panning does.
    pub fn nudge(&mut self, frame: u64) {
        let factor = if frame.is_multiple_of(2) {
            1.001
        } else {
            1.0 / 1.001
        };
        self.view.scale *= factor;
    }

    fn fit(&mut self, rect: Rect, machine: &MachineSnapshot) {
        let bed = Some((machine.bed.origin, machine.bed.size));
        let Some(bounds) = self.model.bounds(bed) else {
            return;
        };
        let pad = 24.0;
        let (width, height) = (f64::from(rect.width()), f64::from(rect.height()));
        if width <= 2.0 * pad || height <= 2.0 * pad {
            return;
        }
        let w = (bounds.max[0] - bounds.min[0]).max(1.0);
        let h = (bounds.max[1] - bounds.min[1]).max(1.0);
        let scale = ((width - 2.0 * pad) / w).min((height - 2.0 * pad) / h);
        self.view = View {
            scale,
            x: bounds.min[0] - (width / scale - w) / 2.0,
            y: bounds.min[1] - (height / scale - h) / 2.0,
        };
        self.fitted = true;
    }

    pub fn ui(
        &mut self,
        ui: &mut Ui,
        host: &Host,
        machine: &MachineSnapshot,
        selection: &mut Option<u64>,
    ) {
        self.tick(ui);
        let span = self.model.span();
        let at = self.model.at(if self.live {
            f64::INFINITY
        } else {
            self.cursor
        });
        let laser = if self.live {
            machine.laser_power
        } else {
            at.filter(|at| at.running && !self.model.segments[at.index].stationary)
                .map_or(0.0, |at| self.model.segments[at.index].power)
        };
        let air = if self.live {
            machine.air_assist
        } else {
            at.is_some_and(|at| self.model.segments[at.index].air_assist)
        };

        // Toolbar.
        let mut fit = false;
        let mut clear = false;
        let mut png = false;
        let options = &mut self.options;
        let model = &self.model;
        widgets::toolbar(
            ui,
            |ui| {
                ui.label(widgets::title("Burn view"));
                let travel = Button::toggle("Travel", options.show_travel).size(Size::Xs);
                if travel.show(ui).clicked() {
                    options.show_travel = !options.show_travel;
                }
                widgets::segmented(
                    ui,
                    "Colour burns by",
                    Size::Xs,
                    &COLOURINGS,
                    &mut options.colouring,
                );
                if let Some(line) = *selection {
                    let count = model.by_line.get(&line).map_or(0, Vec::len);
                    let detail = if count > 0 {
                        format!("Line {line} · {count} segments")
                    } else {
                        format!("Line {line} · no burn")
                    };
                    widgets::badge(ui, &detail, None, BadgeVariant::Outline);
                    let stop = Button::icon_only(Icon::X, format!("Stop highlighting line {line}"))
                        .variant(Variant::Ghost)
                        .size(Size::Xs);
                    if stop.show(ui).clicked() {
                        *selection = None;
                    }
                }
            },
            420.0,
            |ui| {
                let png_button = Button::new("PNG")
                    .icon(Icon::ImageDown)
                    .variant(Variant::Outline)
                    .size(Size::Sm);
                png = png_button.show(ui).clicked();
                let ghost = |text, icon| {
                    Button::new(text)
                        .icon(icon)
                        .variant(Variant::Ghost)
                        .size(Size::Sm)
                };
                clear = ghost("Clear bed", Icon::Eraser).show(ui).clicked();
                fit = ghost("Fit", Icon::Maximize).show(ui).clicked();
                let (text, variant) = if air {
                    ("Air on", BadgeVariant::Secondary)
                } else {
                    ("Air off", BadgeVariant::Outline)
                };
                widgets::badge(ui, text, Some(Icon::Wind), variant);
                if laser > 0.0 {
                    let text = format!("Laser {}%", (laser * 100.0).round());
                    widgets::badge(ui, &text, Some(Icon::Zap), BadgeVariant::Destructive);
                } else {
                    widgets::badge(ui, "Laser off", Some(Icon::Zap), BadgeVariant::Outline);
                }
            },
        );
        if clear {
            host.with_machine(|machine, _| machine.clear_burns());
            self.poll(host);
            self.notice.clear();
        }
        if png {
            self.notice = "Capturing…".into();
            let slot = self.screenshot.clone();
            let ctx = ui.ctx().clone();
            ui.ctx().request_screenshot(move |image| {
                *slot.lock().unwrap_or_else(|e| e.into_inner()) = Some(image);
                ctx.request_repaint();
            });
            // Set below, once the canvas rect is known.
            self.capture = Some(Rect::NOTHING);
        }

        // Canvas: everything but the playback bar and status line under it.
        let footer = 76.0;
        let size = Vec2::new(
            ui.available_width(),
            (ui.available_height() - footer).max(120.0),
        );
        let (rect, response) = ui.allocate_exact_size(size, Sense::click_and_drag());
        let count = self.model.len();
        response.widget_info(|| {
            let highlighted =
                selection.map_or(String::new(), |line| format!(", line {line} highlighted"));
            WidgetInfo::labeled(
                egui::Role::Image,
                true,
                format!("Bed with {count} traced segments{highlighted}"),
            )
        });
        if self.capture == Some(Rect::NOTHING) {
            self.capture = Some(rect);
        }
        if fit || !self.fitted || response.double_clicked() {
            self.fit(rect, machine);
        }
        self.interact(ui, rect, &response, selection);
        self.paint(ui, rect, machine, at, laser, air, *selection);
        self.save_capture(ui);
        let border = Palette::of(ui).border;
        ui.painter()
            .hline(rect.x_range(), rect.max.y, egui::Stroke::new(1.0, border));

        // Playback.
        egui::Frame::NONE
            .inner_margin(egui::Margin::symmetric(16, 8))
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    let (icon, name) = if self.playing {
                        (Icon::Pause, "Pause")
                    } else {
                        (Icon::Play, "Play")
                    };
                    let play = Button::icon_only(icon, name)
                        .variant(Variant::Outline)
                        .size(Size::Sm);
                    if play.show(ui).clicked() {
                        self.toggle_play(span);
                    }
                    let time = if self.live { span.1 } else { self.cursor };
                    // Right to left, so the slider takes what is left (`flex-1`).
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        let live = Button::toggle("Live", self.live)
                            .icon(Icon::Radio)
                            .size(Size::Xs);
                        if live.show(ui).clicked() {
                            self.live = true;
                            self.playing = false;
                        }
                        widgets::segmented(ui, "Playback speed", Size::Xs, &RATES, &mut self.rate);
                        ui.label(
                            widgets::mono(format!(
                                "{} / {}",
                                clock(time - span.0),
                                clock(span.1 - span.0)
                            ))
                            .size(12.0),
                        );
                        let mut position = time;
                        ui.spacing_mut().slider_width = ui.available_width() - 8.0;
                        let slider = ui
                            .add_enabled(
                                count > 0,
                                egui::Slider::new(&mut position, span.0..=span.1.max(span.0))
                                    .show_value(false),
                            )
                            .accessible_name("Playback position");
                        if slider.changed() {
                            self.live = false;
                            self.playing = false;
                            self.cursor = position;
                        }
                    });
                });
            });

        // Status line.
        egui::Frame::NONE
            .inner_margin(egui::Margin {
                left: 16,
                right: 16,
                top: 0,
                bottom: 8,
            })
            .show(ui, |ui| {
                ui.horizontal_wrapped(|ui| {
                    match at {
                        Some(at) => {
                            let segment = &self.model.segments[at.index];
                            let text = format!("Line {}", segment.line);
                            let line = Button::new(&text)
                                .variant(Variant::Ghost)
                                .size(Size::Xs)
                                .tooltip("Highlight this line");
                            if line.show(ui).clicked() {
                                *selection = Some(segment.line);
                            }
                            widgets::muted_label(ui, modal(segment).join(" · "), true);
                        }
                        None => {
                            widgets::muted_label(
                                ui,
                                "Nothing burned yet. Run a job from a connected host.",
                                true,
                            );
                        }
                    }
                    if self.truncated {
                        let colour = Palette::of(ui).destructive;
                        ui.label(
                            widgets::muted("Trace full: later motion isn't shown.")
                                .size(12.0)
                                .color(colour),
                        );
                    }
                    if !self.notice.is_empty() {
                        widgets::muted_label(ui, &self.notice, true);
                    }
                });
            });
    }

    fn tick(&mut self, ui: &Ui) {
        let now = ui.input(|input| input.time);
        if self.playing {
            let span = self.model.span();
            let elapsed = self.last_tick.map_or(0.0, |last| now - last);
            self.cursor = (self.cursor + elapsed * 1000.0 * self.rate).min(span.1);
            if self.cursor >= span.1 {
                self.playing = false;
            } else {
                ui.ctx().request_repaint();
            }
        }
        self.last_tick = Some(now);
    }

    fn toggle_play(&mut self, span: (f64, f64)) {
        if self.playing {
            self.playing = false;
            return;
        }
        if self.live || self.cursor >= span.1 {
            self.cursor = span.0;
        }
        self.live = false;
        self.playing = true;
    }

    fn interact(
        &mut self,
        ui: &Ui,
        rect: Rect,
        response: &egui::Response,
        selection: &mut Option<u64>,
    ) {
        if response.dragged() {
            let delta = response.drag_delta();
            self.view.x -= f64::from(delta.x) / self.view.scale;
            self.view.y += f64::from(delta.y) / self.view.scale;
        }
        if response.clicked()
            && let Some(pointer) = response.interact_pointer_pos()
        {
            // A click picks the burn under it and highlights its line.
            let done = self.done();
            let index = self.model.nearest(
                self.view.to_bed(rect, pointer),
                PICK_RADIUS / self.view.scale,
                done,
            );
            *selection = index.map(|index| self.model.segments[index].line);
        }
        if let Some(pointer) = response.hover_pos() {
            let (scroll, zoom) =
                ui.input(|input| (input.smooth_scroll_delta.y, input.zoom_delta()));
            let factor = f64::from(zoom) * (f64::from(scroll) * 0.003).exp();
            if factor != 1.0 {
                let anchor = self.view.to_bed(rect, pointer);
                let scale = (self.view.scale * factor).clamp(0.05, 500.0);
                self.view = View {
                    scale,
                    x: anchor[0] - f64::from(pointer.x - rect.min.x) / scale,
                    y: anchor[1] - f64::from(rect.max.y - pointer.y) / scale,
                };
            }
        }
    }

    /// Segments finished at the cursor (all of them when live).
    fn done(&self) -> usize {
        if self.live {
            self.model.len()
        } else {
            self.model.finished_by(self.cursor)
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn paint(
        &mut self,
        ui: &Ui,
        rect: Rect,
        machine: &MachineSnapshot,
        at: Option<crate::burn::Cursor>,
        laser: f64,
        air: bool,
        selection: Option<u64>,
    ) {
        let painter = ui.painter_at(rect);
        self.paint_bed(&painter, rect, machine);

        // Finished segments are baked into the cached mesh and only new ones
        // tessellated; scrubbing back or changing the view rebuilds it.
        let pixels_per_point = ui.ctx().pixels_per_point();
        let done = self.done();
        let key = CacheKey {
            view: self.view,
            rect,
            pixels_per_point,
            options: self.options,
            generation: self.generation,
        };
        if self.cache.key != Some(key) || done < self.cache.baked {
            self.cache.key = Some(key);
            self.cache.mesh = Arc::default();
            self.cache.baked = 0;
        }
        if done > self.cache.baked {
            let mut tessellator = self.tessellator(ui, rect);
            // Unshared once last frame's shapes are dropped, so no copy.
            let mut mesh = std::mem::take(&mut self.cache.mesh);
            let out = Arc::make_mut(&mut mesh);
            for kind in [Kind::Travel, Kind::Burn, Kind::Dwell] {
                for index in self.cache.baked..done {
                    self.tessellate(&mut tessellator, rect, index, kind, None, out);
                }
            }
            self.cache.mesh = mesh;
            self.cache.baked = done;
        }
        painter.add(Shape::mesh(self.cache.mesh.clone()));

        // The segment the head is on, partway, and the highlighted line.
        let mut extra = Mesh::default();
        let mut tessellator = self.tessellator(ui, rect);
        let running = at.filter(|at| !self.live && at.running);
        if let Some(at) = running {
            let segment = &self.model.segments[at.index];
            self.tessellate(
                &mut tessellator,
                rect,
                at.index,
                crate::burn::kind(segment),
                Some(at.position),
                &mut extra,
            );
        }
        if let Some(line) = selection {
            for &index in self.model.by_line.get(&line).into_iter().flatten() {
                let end = if index < done {
                    None
                } else if running.is_some_and(|at| at.index == index) {
                    running.map(|at| at.position)
                } else {
                    continue;
                };
                let segment = &self.model.segments[index];
                let start = self.view.to_screen(rect, segment.start);
                if segment.stationary {
                    tessellator.tessellate_shape(
                        Shape::circle_filled(start, 4.0, HIGHLIGHT.gamma_multiply(0.9)),
                        &mut extra,
                    );
                } else {
                    let end = self.view.to_screen(rect, end.unwrap_or(segment.end));
                    tessellator.tessellate_line_segment(
                        [start, end],
                        Stroke::new(3.5, HIGHLIGHT.gamma_multiply(0.9)),
                        &mut extra,
                    );
                }
            }
        }
        painter.add(Shape::mesh(extra));
        self.paint_head(&painter, rect, machine, at, laser, air);
    }

    fn tessellator(&self, ui: &Ui, rect: Rect) -> Tessellator {
        let options = ui.ctx().tessellation_options(|options| *options);
        let mut tessellator =
            Tessellator::new(ui.ctx().pixels_per_point(), options, [1, 1], Vec::new());
        tessellator.set_clip_rect(rect);
        tessellator
    }

    /// Adds segment `index` to `out` if it is drawn as `kind`; `end` cuts it short.
    fn tessellate(
        &self,
        tessellator: &mut Tessellator,
        rect: Rect,
        index: usize,
        kind: Kind,
        end: Option<[f64; 2]>,
        out: &mut Mesh,
    ) {
        let segment = &self.model.segments[index];
        let Some(style) = style_of(segment, self.model.passes[index], self.options) else {
            return;
        };
        if style.kind != kind {
            return;
        }
        let start = self.view.to_screen(rect, segment.start);
        let end = self.view.to_screen(rect, end.unwrap_or(segment.end));
        let stroke = Stroke::new(style.width, style.colour);
        match kind {
            Kind::Travel => {
                for dash in Shape::dashed_line(&[start, end], stroke, 4.0, 4.0) {
                    tessellator.tessellate_shape(dash, out);
                }
            }
            Kind::Burn => tessellator.tessellate_line_segment([start, end], stroke, out),
            Kind::Dwell => {
                // Longer dwells burn a bigger spot.
                let radius = 2.5 + ((segment.t1 - segment.t0) / 1000.0).min(3.0) as f32;
                tessellator
                    .tessellate_shape(Shape::circle_filled(start, radius, style.colour), out);
            }
        }
    }

    fn paint_bed(&self, painter: &egui::Painter, rect: Rect, machine: &MachineSnapshot) {
        painter.rect_filled(rect, 0.0, OUTSIDE);
        let [ox, oy] = machine.bed.origin;
        let [w, h] = machine.bed.size;
        let bed = Rect::from_two_pos(
            self.view.to_screen(rect, [ox, oy + h]),
            self.view.to_screen(rect, [ox + w, oy]),
        );
        painter.rect_filled(bed, 0.0, MATERIAL);
        // Fine lines at least 8 points apart, bold every fifth (or tenth) of those.
        let step = grid_step(self.view.scale, 8.0);
        let major = grid_step(self.view.scale, 60.0);
        let [min_x, min_y] = self.view.to_bed(rect, rect.left_bottom());
        let [max_x, max_y] = self.view.to_bed(rect, rect.right_top());
        let visible = bed.intersect(rect);
        for (every, alpha) in [(step, 0.08), (major, 0.2)] {
            let stroke = Stroke::new(1.0, Color32::from_black_alpha((alpha * 255.0) as u8));
            let lines = |from: f64, to: f64| {
                let first = (from / every).ceil() as i64;
                let last = (to / every).floor() as i64;
                (first..=last).map(move |n| n as f64 * every)
            };
            for x in lines(min_x.max(ox), max_x.min(ox + w)) {
                let px = self.view.to_screen(rect, [x, 0.0]).x;
                painter.vline(px, visible.y_range(), stroke);
            }
            for y in lines(min_y.max(oy), max_y.min(oy + h)) {
                let py = self.view.to_screen(rect, [0.0, y]).y;
                painter.hline(visible.x_range(), py, stroke);
            }
        }
        painter.rect_stroke(
            bed,
            0.0,
            Stroke::new(1.0, Color32::from_black_alpha(115)),
            egui::StrokeKind::Inside,
        );
        painter.text(
            rect.left_bottom() + Vec2::new(8.0, -8.0),
            Align2::LEFT_BOTTOM,
            format!("grid {step} mm · bold {major} mm"),
            FontId::proportional(11.0),
            Color32::from_black_alpha(140),
        );
    }

    fn paint_head(
        &self,
        painter: &egui::Painter,
        rect: Rect,
        machine: &MachineSnapshot,
        at: Option<crate::burn::Cursor>,
        laser: f64,
        air: bool,
    ) {
        let position = if self.live {
            [machine.machine_position[0], machine.machine_position[1]]
        } else {
            at.map_or([0.0, 0.0], |at| at.position)
        };
        let center = self.view.to_screen(rect, position);
        if laser > 0.0 {
            let alpha = ((0.25 + 0.5 * laser) * 255.0) as u8;
            painter.circle_filled(
                center,
                9.0,
                Color32::from_rgba_unmultiplied(239, 68, 68, alpha),
            );
        }
        if air {
            let ring: Vec<Pos2> = (0..=48)
                .map(|n| {
                    let angle = n as f32 / 48.0 * std::f32::consts::TAU;
                    center + 13.0 * Vec2::angled(angle)
                })
                .collect();
            painter.extend(Shape::dashed_line(
                &ring,
                Stroke::new(1.5, Color32::from_rgba_unmultiplied(14, 165, 233, 230)),
                3.0,
                3.0,
            ));
        }
        let colour = if laser > 0.0 {
            Color32::from_rgb(0xdc, 0x26, 0x26)
        } else {
            Color32::from_rgb(0x18, 0x18, 0x1b)
        };
        let stroke = Stroke::new(1.5, colour);
        painter.line_segment([center - Vec2::X * 7.0, center + Vec2::X * 7.0], stroke);
        painter.line_segment([center - Vec2::Y * 7.0, center + Vec2::Y * 7.0], stroke);
    }

    /// Saves the burn view from a finished screenshot as a PNG in Downloads.
    fn save_capture(&mut self, ui: &Ui) {
        let image = self
            .screenshot
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .take();
        let (Some(image), Some(rect)) = (image, self.capture) else {
            return;
        };
        self.capture = None;
        let region = image.region(&rect, Some(ui.ctx().pixels_per_point()));
        self.notice = match png_bytes(&region).and_then(|png| save_download("png", &png)) {
            Ok(path) => format!("Saved {}", path.display()),
            Err(error) => error,
        };
    }
}
