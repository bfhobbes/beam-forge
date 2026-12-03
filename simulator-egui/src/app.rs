//! The window: header (speed), sidebar (fake USB link, machine, faults,
//! settings) and the burn view over the protocol inspector, like the Svelte
//! simulator's `+page.svelte`.

use std::sync::Arc;
use std::time::{Duration, Instant};

use bf_sim_host::link::{Host, HostSnapshot};
use bf_sim_host::machine::{self, PresetInfo, SettingRow};
use eframe::egui::{self, Color32, RichText, TextEdit, Ui};

use crate::bench::Bench;
use crate::burn_view::BurnView;
use crate::faults::FaultPanel;
use crate::format::{SPEEDS, clock, coordinate, parse_port};
use crate::inspector_view::InspectorView;

/// How often the window polls the host while nothing else repaints it, as
/// the Svelte app's 100 ms timers do.
pub const POLL: Duration = Duration::from_millis(100);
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

        egui::Panel::top("header").show(ui, |ui| self.header(ui));
        if !self.error.is_empty() {
            egui::Panel::top("error").show(ui, |ui| {
                ui.colored_label(ui.visuals().error_fg_color, &self.error);
            });
        }
        egui::Panel::left("sidebar")
            .exact_size(330.0)
            .resizable(false)
            .show(ui, |ui| {
                // Solid scroll bars: floating ones would cover the right-hand buttons.
                ui.spacing_mut().scroll = egui::style::ScrollStyle::solid();
                egui::ScrollArea::vertical().show(ui, |ui| self.sidebar(ui));
            });
        egui::CentralPanel::default().show(ui, |ui| {
            let height = (ui.available_height() * 0.55).max(288.0);
            ui.allocate_ui(egui::Vec2::new(ui.available_width(), height), |ui| {
                self.burns
                    .ui(ui, &self.host, &self.snapshot.machine, &mut self.selection);
            });
            ui.separator();
            self.inspector.ui(ui, &mut self.selection);
        });
        ui.ctx().request_repaint_after(POLL);
    }

    fn header(&mut self, ui: &mut Ui) {
        ui.horizontal(|ui| {
            ui.heading("Beam Forge Simulator");
            ui.weak(format!("egui · {}", self.renderer));
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                for (speed, label) in SPEEDS.iter().rev() {
                    if ui
                        .selectable_label(self.snapshot.machine.speed == *speed, *label)
                        .clicked()
                    {
                        self.host
                            .with_machine(|machine, now| machine.set_speed(*speed, now));
                        self.error.clear();
                    }
                }
                ui.weak("Speed");
            });
        });
    }

    fn sidebar(&mut self, ui: &mut Ui) {
        let link = self.snapshot.link.clone();
        ui.horizontal(|ui| {
            ui.strong("Fake USB");
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if link.client.is_some() {
                    ui.label(RichText::new("Connected").color(Color32::from_rgb(0x16, 0xa3, 0x4a)));
                } else if link.address.is_some() {
                    ui.weak("Waiting");
                } else {
                    ui.colored_label(ui.visuals().error_fg_color, "Not listening");
                }
            });
        });
        egui::Grid::new("link").num_columns(2).show(ui, |ui| {
            ui.weak("Address");
            ui.monospace(link.address.as_deref().unwrap_or("—"));
            ui.end_row();
            ui.weak("Client");
            ui.monospace(
                link.client
                    .as_ref()
                    .map_or("—", |client| client.peer.as_str()),
            );
            ui.end_row();
            if link.refused > 0 {
                ui.weak("Refused");
                ui.label(format!("{} (one client at a time)", link.refused));
                ui.end_row();
            }
        });
        if let Some(error) = &link.error {
            ui.colored_label(ui.visuals().error_fg_color, error);
        }
        ui.horizontal(|ui| {
            let label = ui.weak("Port");
            let field = ui
                .add(
                    TextEdit::singleline(&mut self.port)
                        .desired_width(90.0)
                        .font(egui::TextStyle::Monospace),
                )
                .labelled_by(label.id);
            let enter = field.lost_focus() && ui.input(|input| input.key_pressed(egui::Key::Enter));
            if ui.button("Listen").clicked() || enter {
                self.error = match parse_port(&self.port) {
                    None => format!("“{}” isn’t a TCP port (1–65535).", self.port),
                    Some(port) => self.host.listen(port).err().unwrap_or_default(),
                };
            }
        });
        ui.separator();

        let machine = self.snapshot.machine.clone();
        ui.horizontal(|ui| {
            ui.strong("Machine");
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let state = RichText::new(&machine.state).monospace();
                ui.label(if machine.state == "Alarm" {
                    state.color(ui.visuals().error_fg_color)
                } else {
                    state
                });
            });
        });
        egui::Grid::new("position")
            .num_columns(3)
            .min_col_width(60.0)
            .show(ui, |ui| {
                ui.label("");
                ui.weak("Machine");
                ui.weak("Work");
                ui.end_row();
                for (index, axis) in ["X", "Y", "Z"].iter().enumerate() {
                    ui.weak(*axis);
                    ui.monospace(coordinate(machine.machine_position[index]));
                    ui.monospace(coordinate(machine.work_position[index]));
                    ui.end_row();
                }
                ui.weak("Clock");
                ui.monospace(clock(machine.clock_ms));
                ui.end_row();
                ui.weak("Profile");
                ui.label(&machine.profile);
                ui.end_row();
            });
        if ui
            .add_sized(
                [ui.available_width(), 0.0],
                egui::Button::new("Reset machine"),
            )
            .clicked()
        {
            self.host.with_machine(|machine, now| machine.power_up(now));
            self.error.clear();
        }
        ui.separator();

        self.faults.ui(ui, &self.host, &machine, &mut self.error);
        ui.separator();

        ui.strong("Settings");
        ui.label(
            RichText::new(
                "Loading a preset or changing a setting power-cycles the controller, like \
                 flashing its EEPROM.",
            )
            .small()
            .weak(),
        );
        let mut reconfigured = false;
        ui.horizontal_wrapped(|ui| {
            for preset in &self.presets {
                if ui.button(&preset.name).clicked() {
                    let id = preset.id;
                    self.host
                        .with_machine(|machine, now| machine.load_preset(id, now));
                    self.error.clear();
                    reconfigured = true;
                }
            }
        });
        let mut commit = None;
        egui::Grid::new("settings")
            .num_columns(2)
            .striped(true)
            .show(ui, |ui| {
                for (id, text) in &mut self.edits {
                    let label = ui.monospace(format!("${id}"));
                    let field = ui
                        .add(
                            TextEdit::singleline(text)
                                .desired_width(120.0)
                                .align(egui::Align2::RIGHT_CENTER)
                                .font(egui::TextStyle::Monospace),
                        )
                        .labelled_by(label.id);
                    if field.lost_focus() {
                        commit = Some((*id, text.clone()));
                    }
                    ui.end_row();
                }
            });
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

impl eframe::App for SimApp {
    fn ui(&mut self, ui: &mut Ui, frame: &mut eframe::Frame) {
        let cpu = frame.info().cpu_usage;
        self.show(ui, cpu);
    }
}
