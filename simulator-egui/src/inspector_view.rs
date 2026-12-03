//! The protocol inspector panel: filters, search, buffer graphs and the log.

use bf_sim_host::inspector::BufferSample;
use bf_sim_host::link::Host;
use eframe::egui::{
    self, Color32, FontId, Pos2, Rect, Sense, Shape, Stroke, TextFormat, Ui, Vec2, WidgetInfo,
    text::LayoutJob,
};

use crate::burn::HIGHLIGHT;
use crate::export::save_download;
use crate::protocol::{Entry, FILTER_KINDS, Filter, ProtocolLog, Tone, export_text, segments};

/// Samples the graphs span: all the host keeps (15 s).
const SPAN: usize = 300;

pub struct InspectorView {
    log: ProtocolLog,
    since: u64,
    samples: Vec<BufferSample>,
    rx_capacity: u32,
    planner_capacity: u32,
    filter: Filter,
    /// Auto-scroll is paused when false.
    follow: bool,
    notice: String,
}

impl Default for InspectorView {
    fn default() -> Self {
        InspectorView {
            log: ProtocolLog::default(),
            since: 0,
            samples: Vec::new(),
            rx_capacity: 0,
            planner_capacity: 0,
            filter: Filter::default(),
            follow: true,
            notice: String::new(),
        }
    }
}

impl InspectorView {
    pub fn entries(&self) -> usize {
        self.log.entries.len()
    }

    pub fn poll(&mut self, host: &Host) {
        let batch = host.inspector(self.since);
        if batch.missed && self.since > 0 {
            self.log
                .gap(batch.events.first().map_or(0.0, |event| event.at));
        }
        self.since = batch.next;
        self.log.apply(&batch.events);
        self.samples = batch.samples;
        self.rx_capacity = batch.rx_capacity;
        self.planner_capacity = batch.planner_capacity;
    }

    pub fn ui(&mut self, ui: &mut Ui, selection: &mut Option<u64>) {
        let shown: Vec<&Entry> = self
            .log
            .entries
            .iter()
            .filter(|entry| self.filter.shows(entry))
            .collect();
        let mut clear = false;
        ui.horizontal_wrapped(|ui| {
            ui.strong("Protocol inspector");
            ui.add_space(8.0);
            for ((_, label), shown) in FILTER_KINDS.iter().zip(&mut self.filter.kinds) {
                ui.toggle_value(shown, *label);
            }
            let search = ui.weak("Search");
            ui.add(egui::TextEdit::singleline(&mut self.filter.search).desired_width(140.0))
                .labelled_by(search.id);
        });
        ui.horizontal_wrapped(|ui| {
            let follow = if self.follow {
                "Pause scroll"
            } else {
                "Follow"
            };
            if ui.selectable_label(!self.follow, follow).clicked() {
                self.follow = !self.follow;
            }
            clear = ui.button("Clear").clicked();
            if ui
                .add_enabled(!shown.is_empty(), egui::Button::new("Copy"))
                .clicked()
            {
                ui.ctx().copy_text(export_text(shown.iter().copied()));
                self.notice = format!("Copied {} lines.", shown.len());
            }
            if ui
                .add_enabled(!shown.is_empty(), egui::Button::new("Export"))
                .clicked()
            {
                self.notice =
                    match save_download("log", export_text(shown.iter().copied()).as_bytes()) {
                        Ok(path) => format!("Saved {} lines to {}", shown.len(), path.display()),
                        Err(error) => error,
                    };
            }
        });

        ui.columns(2, |columns| {
            let rx: Vec<u32> = self.samples.iter().map(|s| s.rx).collect();
            let overflowed: Vec<bool> = self.samples.iter().map(|s| s.overflowed > 0).collect();
            buffer_graph(
                &mut columns[0],
                "RX buffer",
                "bytes",
                &rx,
                self.rx_capacity,
                &overflowed,
            );
            let planner: Vec<u32> = self.samples.iter().map(|s| s.planner).collect();
            buffer_graph(
                &mut columns[1],
                "Planner",
                "blocks",
                &planner,
                self.planner_capacity,
                &[],
            );
        });
        if !self.notice.is_empty() {
            ui.weak(&self.notice);
        }
        ui.separator();

        if shown.is_empty() {
            ui.weak("No traffic yet. Connect a host to see every byte it exchanges.");
        }
        let row_height = ui.text_style_height(&egui::TextStyle::Monospace) + 2.0;
        let mut picked = None;
        egui::ScrollArea::vertical()
            .auto_shrink(false)
            .stick_to_bottom(self.follow)
            .show_rows(ui, row_height, shown.len(), |ui, rows| {
                for entry in &shown[rows] {
                    let job = layout(ui, entry);
                    let fill = if entry.line.is_some() && entry.line == *selection {
                        HIGHLIGHT.gamma_multiply(0.25)
                    } else if entry.error {
                        ui.visuals().error_fg_color.gamma_multiply(0.12)
                    } else {
                        Color32::TRANSPARENT
                    };
                    let line = entry.line;
                    let response = egui::Frame::NONE
                        .fill(fill)
                        .show(ui, |ui| {
                            ui.set_min_width(ui.available_width());
                            let sense = if line.is_some() {
                                Sense::click()
                            } else {
                                Sense::hover()
                            };
                            ui.add(
                                egui::Label::new(job)
                                    .wrap_mode(egui::TextWrapMode::Truncate)
                                    .sense(sense),
                            )
                        })
                        .inner;
                    if let Some(line) = line {
                        // A line can be picked to highlight what it burned.
                        let response =
                            response.on_hover_text(format!("Line {line}: highlight its burn"));
                        if response.clicked() {
                            picked = Some(line);
                        }
                    }
                }
            });
        if let Some(line) = picked {
            *selection = if *selection == Some(line) {
                None
            } else {
                Some(line)
            };
        }
        if clear {
            self.log.clear();
        }
    }
}

fn tone_colour(ui: &Ui, tone: Tone) -> Color32 {
    let dark = ui.visuals().dark_mode;
    match tone {
        Tone::Time | Tone::Muted => ui.visuals().weak_text_color(),
        Tone::Out if dark => Color32::from_rgb(0x7d, 0xd3, 0xfc),
        Tone::Out => Color32::from_rgb(0x03, 0x69, 0xa1),
        Tone::In => ui.visuals().text_color(),
        Tone::Realtime if dark => Color32::from_rgb(0xfc, 0xd3, 0x4d),
        Tone::Realtime => Color32::from_rgb(0xb4, 0x53, 0x09),
        Tone::Error => ui.visuals().error_fg_color,
        Tone::Event if dark => Color32::from_rgb(0xc4, 0xb5, 0xfd),
        Tone::Event => Color32::from_rgb(0x6d, 0x28, 0xd9),
    }
}

fn layout(ui: &Ui, entry: &Entry) -> LayoutJob {
    let font = FontId::monospace(12.0);
    let mut job = LayoutJob::default();
    for (text, tone) in segments(entry) {
        let mut format = TextFormat::simple(font.clone(), tone_colour(ui, tone));
        if tone == Tone::Realtime {
            format.background = HIGHLIGHT.gamma_multiply(0.15);
        }
        job.append(&text, 0.0, format);
    }
    job
}

/// A small fill-over-time graph of one buffer.
fn buffer_graph(
    ui: &mut Ui,
    label: &str,
    unit: &str,
    values: &[u32],
    capacity: u32,
    overflowed: &[bool],
) {
    let current = values.last().copied().unwrap_or(0);
    let full = capacity > 0 && current >= capacity;
    ui.horizontal(|ui| {
        ui.weak(label);
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            let text = egui::RichText::new(format!("{current}/{capacity} {unit}")).monospace();
            ui.label(if full {
                text.color(ui.visuals().error_fg_color)
            } else {
                text
            });
        });
    });
    let (rect, response) =
        ui.allocate_exact_size(Vec2::new(ui.available_width(), 40.0), Sense::hover());
    response.widget_info(|| {
        WidgetInfo::labeled(
            egui::Role::Image,
            true,
            format!("{label}: {current} of {capacity} {unit}"),
        )
    });
    let painter = ui.painter_at(rect);
    painter.rect(
        rect,
        4.0,
        ui.visuals().faint_bg_color,
        Stroke::new(1.0, ui.visuals().widgets.noninteractive.bg_stroke.color),
        egui::StrokeKind::Inside,
    );
    let step = rect.width() / (SPAN.max(2) - 1) as f32;
    let offset = SPAN.saturating_sub(values.len());
    let x = |index: usize| rect.min.x + (offset + index) as f32 * step;
    let y = |value: u32| {
        rect.max.y - value.min(capacity) as f32 / capacity.max(1) as f32 * rect.height()
    };
    for (index, _) in overflowed.iter().enumerate().filter(|(_, flag)| **flag) {
        painter.rect_filled(
            Rect::from_x_y_ranges(x(index) - 1.0..=x(index) + 1.0, rect.y_range()),
            0.0,
            ui.visuals().error_fg_color,
        );
    }
    if !values.is_empty() {
        let points: Vec<Pos2> = values
            .iter()
            .enumerate()
            .map(|(i, &v)| Pos2::new(x(i), y(v)))
            .collect();
        painter.add(Shape::line(
            points,
            Stroke::new(1.5, ui.visuals().text_color()),
        ));
    }
}
