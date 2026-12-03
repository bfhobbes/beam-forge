//! The protocol inspector panel: filters, search, buffer graphs and the log.

use bf_sim_host::inspector::BufferSample;
use bf_sim_host::link::Host;
use eframe::egui::{
    self, Color32, FontId, Pos2, Rect, Sense, Shape, Stroke, TextFormat, Ui, Vec2, WidgetInfo,
    text::LayoutJob,
};

use crate::export::save_download;
use crate::protocol::{Entry, FILTER_KINDS, Filter, ProtocolLog, Tone, export_text, segments};
use bf_egui_kit::tokens::oklch;
use bf_egui_kit::widgets::{self, FieldLabel, TextField};
use bf_egui_kit::{self as kit, Button, Icon, Palette, Size, Variant};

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
        let mut copy = false;
        let mut export = false;
        let any = !shown.is_empty();
        let filter = &mut self.filter;
        let follow = &mut self.follow;
        widgets::toolbar(
            ui,
            |ui| {
                ui.label(widgets::title("Protocol inspector"));
                for ((_, label), shown) in FILTER_KINDS.iter().zip(&mut filter.kinds) {
                    let toggle = Button::toggle(label, *shown)
                        .size(Size::Xs)
                        .name(format!("Show {}", label.to_lowercase()));
                    if toggle.show(ui).clicked() {
                        *shown = !*shown;
                    }
                }
                TextField::new(FieldLabel::Hidden("Search the log"), &mut filter.search)
                    .hint("Search")
                    .width(160.0)
                    .show(ui);
            },
            390.0,
            |ui| {
                let small = |text, icon| Button::new(text).icon(icon).size(Size::Sm);
                export = small("Export", Icon::Save)
                    .variant(Variant::Outline)
                    .enabled(any)
                    .show(ui)
                    .clicked();
                copy = small("Copy", Icon::Copy)
                    .variant(Variant::Ghost)
                    .enabled(any)
                    .show(ui)
                    .clicked();
                clear = small("Clear", Icon::Trash2)
                    .variant(Variant::Ghost)
                    .show(ui)
                    .clicked();
                let (text, icon) = if *follow {
                    ("Pause scroll", Icon::Pause)
                } else {
                    ("Follow", Icon::ArrowDownToLine)
                };
                let button = small(text, icon)
                    .variant(if *follow {
                        Variant::Ghost
                    } else {
                        Variant::Secondary
                    })
                    .selected(!*follow);
                if button.show(ui).clicked() {
                    *follow = !*follow;
                }
            },
        );
        if copy {
            ui.ctx().copy_text(export_text(shown.iter().copied()));
            self.notice = format!("Copied {} lines.", shown.len());
        }
        if export {
            self.notice = match save_download("log", export_text(shown.iter().copied()).as_bytes())
            {
                Ok(path) => format!("Saved {} lines to {}", shown.len(), path.display()),
                Err(error) => error,
            };
        }

        let border = Palette::of(ui).border;
        let graphs = egui::Frame::NONE
            .inner_margin(egui::Margin::symmetric(16, 8))
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.columns(2, |columns| {
                    let rx: Vec<u32> = self.samples.iter().map(|s| s.rx).collect();
                    let overflowed: Vec<bool> =
                        self.samples.iter().map(|s| s.overflowed > 0).collect();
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
            });
        let rect = graphs.response.rect;
        ui.painter()
            .hline(rect.x_range(), rect.max.y, Stroke::new(1.0, border));
        if !self.notice.is_empty() {
            egui::Frame::NONE
                .inner_margin(egui::Margin::symmetric(16, 4))
                .show(ui, |ui| widgets::muted_label(ui, &self.notice, true));
        }

        if shown.is_empty() {
            egui::Frame::NONE
                .inner_margin(egui::Margin::symmetric(16, 8))
                .show(ui, |ui| {
                    widgets::muted_label(
                        ui,
                        "No traffic yet. Connect a host to see every byte it exchanges.",
                        false,
                    )
                });
        }
        let row_height = ui.text_style_height(&egui::TextStyle::Monospace) + 2.0;
        let mut picked = None;
        let p = Palette::of(ui);
        egui::ScrollArea::vertical()
            .auto_shrink(false)
            .content_margin(egui::Margin::symmetric(16, 8))
            .stick_to_bottom(self.follow)
            .show_rows(ui, row_height, shown.len(), |ui, rows| {
                for entry in &shown[rows] {
                    let job = layout(ui, entry);
                    let fill = if entry.line.is_some() && entry.line == *selection {
                        kit::tokens::alpha(p.highlight, 0.2)
                    } else if entry.error {
                        kit::tokens::alpha(p.destructive, 0.1)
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

/// Tailwind colours the Svelte inspector uses: sky-700/300, amber-700/300,
/// violet-700/300, beside the theme's foreground, muted and destructive.
fn tone_colour(ui: &Ui, tone: Tone) -> Color32 {
    let p = Palette::of(ui);
    let pick = |light: (f32, f32, f32), dark: (f32, f32, f32)| {
        let (l, c, h) = if p.dark { dark } else { light };
        oklch(l, c, h, 1.0)
    };
    match tone {
        Tone::Time | Tone::Muted => p.muted_foreground,
        Tone::Out => pick((0.5, 0.134, 242.749), (0.828, 0.111, 230.318)),
        Tone::In => p.foreground,
        Tone::Realtime => pick((0.555, 0.163, 48.998), (0.879, 0.169, 91.605)),
        Tone::Error => p.destructive,
        Tone::Event => pick((0.491, 0.27, 292.581), (0.811, 0.111, 293.571)),
    }
}

fn layout(ui: &Ui, entry: &Entry) -> LayoutJob {
    let font = FontId::monospace(12.0);
    let mut job = LayoutJob::default();
    for (text, tone) in segments(entry) {
        let mut format = TextFormat::simple(font.clone(), tone_colour(ui, tone));
        if tone == Tone::Realtime {
            format.background = kit::tokens::alpha(Palette::of(ui).highlight, 0.15);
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
    let p = Palette::of(ui);
    ui.horizontal(|ui| {
        widgets::muted_label(ui, label, true);
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            let text = widgets::mono(format!("{current}/{capacity} {unit}")).size(12.0);
            ui.label(if full {
                text.color(p.destructive)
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
    widgets::inset(ui, rect);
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
