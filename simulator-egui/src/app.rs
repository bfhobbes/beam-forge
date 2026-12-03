//! The window: header (speed), sidebar (fake USB link, machine, faults,
//! settings) and the burn view over the protocol inspector, like the Svelte
//! simulator's `+page.svelte`.

use std::sync::Arc;
use std::time::{Duration, Instant};

use bf_egui_kit::widgets::{self, BadgeVariant, FieldLabel, TextField};
use bf_egui_kit::{self as kit, Button, Icon, Palette, Size, Variant};
use bf_sim_host::link::{Host, HostSnapshot};
use bf_sim_host::machine::{self, PresetInfo, SettingRow};
use eframe::egui::{self, Ui};

use crate::bench::Bench;
use crate::burn_view::BurnView;
use crate::faults::FaultPanel;
use crate::format::{SPEEDS, clock, coordinate, parse_port};
use crate::inspector_view::InspectorView;

/// How often the window polls the host while nothing else repaints it, as
/// the Svelte app's 100 ms timers do.
pub const POLL: Duration = Duration::from_millis(100);
/// Sidebar width (`w-80`).
const SIDEBAR: f32 = 320.0;
/// How often the settings table is reloaded: a host can change settings with `$n=value`.
const SETTINGS_POLL: Duration = Duration::from_secs(1);

pub struct SimApp {
    host: Arc<Host>,
    snapshot: HostSnapshot,
    rows: Vec<SettingRow>,
    /// Setting fields as typed, by `$` number.
    edits: Vec<(u16, String)>,
    presets: Vec<PresetInfo>,
    port: String,
    error: String,
    pub faults: FaultPanel,
    burns: BurnView,
    inspector: InspectorView,
    /// The line highlighted in the burn view and inspector.
    selection: Option<u64>,
    settings_read: Option<Instant>,
    /// Which graphics backend runs the window, shown in the header.
    renderer: String,
    bench: Option<Bench>,
}

impl SimApp {
    pub fn new(host: Arc<Host>, renderer: impl Into<String>) -> Self {
        let snapshot = host.snapshot();
        let port = snapshot
            .link
            .address
            .as_deref()
            .and_then(|address| address.rsplit(':').next())
            .unwrap_or("23232")
            .to_string();
        SimApp {
            host,
            snapshot,
            rows: Vec::new(),
            edits: Vec::new(),
            presets: machine::presets(),
            port,
            error: String::new(),
            faults: FaultPanel::default(),
            burns: BurnView::default(),
            inspector: InspectorView::default(),
            selection: None,
            settings_read: None,
            renderer: renderer.into(),
            bench: None,
        }
    }

    pub fn with_bench(mut self, bench: Bench) -> Self {
        self.bench = Some(bench);
        self
    }

    pub fn host(&self) -> &Host {
        &self.host
    }

    pub fn error(&self) -> &str {
        &self.error
    }

    fn refresh_settings(&mut self) {
        self.rows = self.host.with_machine(|machine, _| machine.settings());
        self.edits = self
            .rows
            .iter()
            .map(|row| (row.id, row.text.clone()))
            .collect();
        self.settings_read = Some(Instant::now());
    }

    /// Shows the whole window. `cpu` is the last frame's CPU time, for the benchmark.
    pub fn show(&mut self, ui: &mut Ui, cpu: Option<f32>) {
        self.snapshot = self.host.snapshot();
        self.burns.poll(&self.host);
        self.inspector.poll(&self.host);
        let editing = ui.ctx().memory(|memory| memory.focused().is_some());
        if !editing
            && self
                .settings_read
                .is_none_or(|read| read.elapsed() >= SETTINGS_POLL)
        {
            self.refresh_settings();
        }
        if let Some(bench) = &mut self.bench {
            bench.frame(ui.ctx(), &mut self.burns, cpu);
        }

        egui::Panel::top("header")
            .frame(kit::widgets::bar_frame(ui))
            .show(ui, |ui| self.header(ui));
        if !self.error.is_empty() {
            egui::Panel::top("error")
                .frame(egui::Frame::NONE)
                .show(ui, |ui| kit::widgets::alert(ui, &self.error));
        }
        let background = Palette::of(ui).background;
        egui::Panel::left("sidebar")
            .exact_size(SIDEBAR)
            .resizable(false)
            .frame(egui::Frame::NONE.fill(background))
            .show(ui, |ui| {
                // Solid scroll bars: floating ones would cover the right-hand buttons.
                ui.spacing_mut().scroll = egui::style::ScrollStyle::solid();
                egui::ScrollArea::vertical().show(ui, |ui| {
                    egui::Frame::NONE
                        .inner_margin(egui::Margin::same(16))
                        .show(ui, |ui| {
                            // A fixed width (w-80 less padding and the scroll bar): egui
                            // widens a column to fit an overflowing row, and every row
                            // after it would grow too.
                            ui.set_width(SIDEBAR - 32.0 - 10.0);
                            self.sidebar(ui)
                        });
                });
            });
        egui::CentralPanel::default()
            .frame(egui::Frame::NONE.fill(background))
            .show(ui, |ui| {
                let height = (ui.available_height() * 0.55).max(288.0);
                ui.allocate_ui(egui::Vec2::new(ui.available_width(), height), |ui| {
                    self.burns
                        .ui(ui, &self.host, &self.snapshot.machine, &mut self.selection);
                });
                self.inspector.ui(ui, &mut self.selection);
            });
        ui.ctx().request_repaint_after(POLL);
    }

    fn header(&mut self, ui: &mut Ui) {
        ui.horizontal(|ui| {
            ui.label(widgets::title("Beam Forge Simulator").size(16.0));
            widgets::muted_label(ui, format!("egui · {}", self.renderer), true);
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                // Right to left: the group (drawn left to right inside) goes
                // first, then its label to its left.
                let mut speed = self.snapshot.machine.speed;
                if widgets::segmented(ui, "Simulation speed", Size::Sm, &SPEEDS, &mut speed) {
                    self.host
                        .with_machine(|machine, now| machine.set_speed(speed, now));
                    self.error.clear();
                }
                widgets::muted_label(ui, "Speed", true);
            });
        });
    }

    fn sidebar(&mut self, ui: &mut Ui) {
        let link = self.snapshot.link.clone();
        widgets::section(
            ui,
            "Fake USB",
            |ui| {
                if link.client.is_some() {
                    widgets::badge(ui, "Connected", Some(Icon::Cable), BadgeVariant::Default);
                } else if link.address.is_some() {
                    widgets::badge(ui, "Waiting", Some(Icon::Unplug), BadgeVariant::Secondary);
                } else {
                    widgets::badge(ui, "Not listening", None, BadgeVariant::Destructive);
                }
            },
            |ui| {
                egui::Grid::new("link")
                    .num_columns(2)
                    .spacing([16.0, 4.0])
                    .show(ui, |ui| {
                        widgets::muted_label(ui, "Address", false);
                        ui.label(widgets::mono(link.address.as_deref().unwrap_or("—")));
                        ui.end_row();
                        widgets::muted_label(ui, "Client", false);
                        ui.label(widgets::mono(
                            link.client
                                .as_ref()
                                .map_or("—", |client| client.peer.as_str()),
                        ));
                        ui.end_row();
                        if link.refused > 0 {
                            widgets::muted_label(ui, "Refused", false);
                            ui.label(format!("{} (one client at a time)", link.refused));
                            ui.end_row();
                        }
                    });
                if let Some(error) = &link.error {
                    ui.colored_label(Palette::of(ui).destructive, error);
                }
                ui.horizontal(|ui| {
                    let listen_width = 70.0;
                    let field = TextField::new(FieldLabel::Hidden("Port"), &mut self.port)
                        .mono()
                        .width(ui.available_width() - listen_width - 8.0)
                        .show(ui);
                    let listen = Button::new("Listen")
                        .variant(Variant::Outline)
                        .show(ui)
                        .clicked();
                    if listen || field.submitted {
                        self.error = match parse_port(&self.port) {
                            None => format!("“{}” isn’t a TCP port (1–65535).", self.port),
                            Some(port) => self.host.listen(port).err().unwrap_or_default(),
                        };
                    }
                });
            },
        );
        widgets::separator(ui);

        let machine = self.snapshot.machine.clone();
        widgets::section(
            ui,
            "Machine",
            |ui| {
                let variant = if machine.state == "Alarm" {
                    BadgeVariant::Destructive
                } else {
                    BadgeVariant::Outline
                };
                widgets::badge(ui, &machine.state, None, variant);
            },
            |ui| {
                let column = (ui.available_width() - 40.0) / 2.0;
                let muted = Palette::of(ui).muted_foreground;
                let row = |ui: &mut Ui, cells: [egui::RichText; 3]| {
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 0.0;
                        let [axis, machine, work] = cells;
                        cell(ui, 40.0, egui::Align::Min, axis);
                        cell(ui, column, egui::Align::Max, machine);
                        cell(ui, column, egui::Align::Max, work);
                    });
                };
                // A table: rows close together, not spaced like the section's blocks.
                ui.vertical(|ui| {
                    ui.spacing_mut().item_spacing.y = 0.0;
                    row(
                        ui,
                        [
                            widgets::muted(""),
                            widgets::muted("Machine").size(12.0).color(muted),
                            widgets::muted("Work").size(12.0).color(muted),
                        ],
                    );
                    for (index, axis) in ["X", "Y", "Z"].iter().enumerate() {
                        row(
                            ui,
                            [
                                widgets::muted(*axis).color(muted),
                                widgets::mono(coordinate(machine.machine_position[index])),
                                widgets::mono(coordinate(machine.work_position[index])),
                            ],
                        );
                    }
                });
                egui::Grid::new("clock")
                    .num_columns(2)
                    .spacing([16.0, 4.0])
                    .show(ui, |ui| {
                        widgets::muted_label(ui, "Clock", false);
                        ui.label(widgets::mono(clock(machine.clock_ms)));
                        ui.end_row();
                        widgets::muted_label(ui, "Profile", false);
                        ui.label(&machine.profile);
                        ui.end_row();
                    });
                if Button::new("Reset machine")
                    .icon(Icon::RotateCcw)
                    .variant(Variant::Outline)
                    .fill_width()
                    .show(ui)
                    .clicked()
                {
                    self.host.with_machine(|machine, now| machine.power_up(now));
                    self.error.clear();
                }
            },
        );
        widgets::separator(ui);

        self.faults.ui(ui, &self.host, &machine, &mut self.error);
        widgets::separator(ui);

        let mut reconfigured = false;
        let mut commit = None;
        widgets::section(
            ui,
            "Settings",
            |_| {},
            |ui| {
                widgets::muted_label(
                    ui,
                    "Loading a preset or changing a setting power-cycles the controller, like \
                 flashing its EEPROM.",
                    true,
                );
                ui.horizontal_wrapped(|ui| {
                    for preset in &self.presets {
                        let clicked = Button::new(&preset.name)
                            .variant(Variant::Outline)
                            .size(Size::Sm)
                            .show(ui)
                            .clicked();
                        if clicked {
                            let id = preset.id;
                            self.host
                                .with_machine(|machine, now| machine.load_preset(id, now));
                            self.error.clear();
                            reconfigured = true;
                        }
                    }
                });
                // Measured outside the grid: inside it, the available width
                // comes from the last frame's columns, which start at zero,
                // so the fields would never get any width.
                let width = (ui.available_width() - 60.0).max(80.0);
                egui::Grid::new("settings")
                    .num_columns(2)
                    .spacing([12.0, 4.0])
                    .show(ui, |ui| {
                        for (id, text) in &mut self.edits {
                            let colour = Palette::of(ui).muted_foreground;
                            let label = ui.label(widgets::mono(format!("${id}")).color(colour));
                            let field = TextField::new(FieldLabel::By(label.id), text)
                                .mono()
                                .right()
                                .width(width)
                                .show(ui);
                            if field.committed {
                                commit = Some((*id, text.clone()));
                            }
                            ui.end_row();
                        }
                    });
            },
        );
        if let Some((id, text)) = commit {
            let stored = self
                .rows
                .iter()
                .find(|row| row.id == id)
                .map(|row| row.text.clone());
            if stored.as_deref() != Some(text.as_str()) {
                match text
                    .trim()
                    .parse::<f64>()
                    .ok()
                    .filter(|value| value.is_finite())
                {
                    None => self.error = format!("${id} needs a number."),
                    Some(value) => {
                        self.error = self
                            .host
                            .with_machine(|machine, now| machine.set_setting(id, value, now))
                            .err()
                            .unwrap_or_default();
                    }
                }
                reconfigured = true;
            }
        }
        if reconfigured {
            // Show what the controller stored: GRBL truncates integers, and rejected values revert.
            self.refresh_settings();
        }
    }
}

/// Text in a cell `width` wide, aligned to its start or (numbers) its end.
fn cell(ui: &mut Ui, width: f32, align: egui::Align, text: egui::RichText) {
    let layout = if align == egui::Align::Max {
        egui::Layout::right_to_left(egui::Align::Center)
    } else {
        egui::Layout::left_to_right(egui::Align::Center)
    };
    ui.allocate_ui_with_layout(egui::Vec2::new(width, 20.0), layout, |ui| {
        ui.set_min_width(width);
        ui.label(text)
    });
}

impl eframe::App for SimApp {
    fn ui(&mut self, ui: &mut Ui, frame: &mut eframe::Frame) {
        let cpu = frame.info().cpu_usage;
        self.show(ui, cpu);
    }
}
