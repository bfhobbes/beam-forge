//! The fault panel. Faults travel to the emulator in bf-sim's text form
//! (`alarm 1`, `error 20 line 3`, `stall 2s`), the same text a scenario
//! script uses, so the panel and Rust tests share one parser.

use bf_egui_kit::widgets::{self, BadgeVariant, FieldLabel, TextField};
use bf_egui_kit::{Button, Icon, Size, Variant};
use bf_sim_host::link::Host;
use bf_sim_host::machine::MachineSnapshot;
use eframe::egui::{self, Ui};

use crate::format::whole_number;

/// GRBL 1.1 alarm codes (gnea/grbl doc/csv/alarm_codes_en_US.csv).
pub const ALARMS: [(u8, &str); 9] = [
    (1, "Hard limit"),
    (2, "Soft limit"),
    (3, "Abort during cycle"),
    (4, "Probe fail: initial state"),
    (5, "Probe fail: no contact"),
    (6, "Homing fail: reset"),
    (7, "Homing fail: door"),
    (8, "Homing fail: pull-off"),
    (9, "Homing fail: no switch"),
];

/// GRBL 1.1 error codes (gnea/grbl doc/csv/error_codes_en_US.csv). 18 and 19 are unused.
pub const ERRORS: [(u8, &str); 36] = [
    (1, "Expected command letter"),
    (2, "Bad number format"),
    (3, "Invalid statement"),
    (4, "Value < 0"),
    (5, "Setting disabled"),
    (6, "Value < 3 µs"),
    (7, "EEPROM read fail"),
    (8, "Not idle"),
    (9, "G-code lock"),
    (10, "Homing not enabled"),
    (11, "Line overflow"),
    (12, "Step rate > 30 kHz"),
    (13, "Check door"),
    (14, "Line length exceeded"),
    (15, "Travel exceeded"),
    (16, "Invalid jog command"),
    (17, "Laser mode needs PWM"),
    (20, "Unsupported command"),
    (21, "Modal group violation"),
    (22, "Undefined feed rate"),
    (23, "Command value not integer"),
    (24, "Axis command conflict"),
    (25, "Word repeated"),
    (26, "No axis words"),
    (27, "Invalid line number"),
    (28, "Value word missing"),
    (29, "G59.x not supported"),
    (30, "G53 needs G0 or G1"),
    (31, "Axis words unused"),
    (32, "G2/G3 need in-plane axis"),
    (33, "Invalid motion target"),
    (34, "Invalid arc radius"),
    (35, "G2/G3 need offset words"),
    (36, "Value words unused"),
    (37, "G43.1 offset not on tool axis"),
    (38, "Tool number > max"),
];

/// A starting point for the scenario editor; also documents the syntax.
pub const EXAMPLE_SCENARIO: &str = "# Lines count from when the scenario starts.
# \"after N:\" fires once the host's Nth line has been answered;
# a fault without it fires straight away.
latency 10ms
after 3: error 20   # the 4th line gets error:20 instead of running
after 4: alarm 1    # then a hard limit trips
";

pub struct FaultPanel {
    pub alarm: u8,
    pub error: u8,
    pub error_line: String,
    pub stall: String,
    pub latency: String,
    pub rx: String,
    pub script: String,
}

impl Default for FaultPanel {
    fn default() -> Self {
        FaultPanel {
            alarm: 1,
            error: 20,
            error_line: "1".into(),
            stall: "2000".into(),
            latency: "50".into(),
            rx: "64".into(),
            script: EXAMPLE_SCENARIO.into(),
        }
    }
}

/// A numeric fault: label, field, button, what the number is, and the fault it makes.
type NumberRow<'a> = (&'a str, &'a mut String, &'a str, &'a str, fn(u64) -> String);

/// Runs `make(n)` on a whole number typed in a field, or explains the problem.
fn with_number(text: &str, what: &str, make: impl FnOnce(u64) -> String) -> Result<String, String> {
    whole_number(text)
        .map(make)
        .ok_or_else(|| format!("{what} needs a whole number."))
}

impl FaultPanel {
    /// Shows the panel; a failed action's message goes to `error`.
    pub fn ui(&mut self, ui: &mut Ui, host: &Host, machine: &MachineSnapshot, error: &mut String) {
        let mut action: Option<Result<String, String>> = None;
        let mut scenario = None;
        let mut clear = false;
        let button = |text| Button::new(text).variant(Variant::Outline).size(Size::Sm);

        widgets::section(
            ui,
            "Faults",
            |ui| {
                clear = Button::new("Clear faults")
                    .icon(Icon::X)
                    .variant(Variant::Ghost)
                    .size(Size::Xs)
                    .show(ui)
                    .clicked();
            },
            |ui| {
                widgets::muted_label(
                    ui,
                    "Faults show in the protocol inspector. Clearing ends stalls, latency, a \
                     smaller RX buffer, pending errors and the scenario; alarms need a reset, \
                     as on the real board.",
                    true,
                );

                ui.horizontal(|ui| {
                    let alarms: Vec<_> = ALARMS
                        .iter()
                        .map(|(code, name)| (*code, format!("ALARM:{code} {name}")))
                        .collect();
                    let width = ui.available_width() - 88.0;
                    widgets::select(
                        ui,
                        FieldLabel::Hidden("Alarm"),
                        width,
                        &alarms,
                        &mut self.alarm,
                    );
                    let raise = Button::new("Raise")
                        .icon(Icon::Siren)
                        .variant(Variant::Destructive)
                        .size(Size::Sm);
                    if raise.show(ui).clicked() {
                        action = Some(Ok(format!("alarm {}", self.alarm)));
                    }
                });
                ui.horizontal(|ui| {
                    let errors: Vec<_> = ERRORS
                        .iter()
                        .map(|(code, name)| (*code, format!("error:{code} {name}")))
                        .collect();
                    let width = ui.available_width() - 130.0;
                    widgets::select(
                        ui,
                        FieldLabel::Hidden("Error"),
                        width,
                        &errors,
                        &mut self.error,
                    );
                    TextField::new(
                        FieldLabel::Hidden("Line, counting from the next (1)"),
                        &mut self.error_line,
                    )
                    .mono()
                    .width(40.0)
                    .show(ui);
                    if button("Answer").show(ui).clicked() {
                        let code = self.error;
                        action = Some(with_number(&self.error_line, "The line", |line| {
                            format!("error {code} line {line}")
                        }));
                    }
                });

                ui.columns(2, |columns| {
                    let door = if machine.state.starts_with("Door") {
                        ("Close door", Icon::DoorClosed, "door closed")
                    } else {
                        ("Open door", Icon::DoorOpen, "door open")
                    };
                    if button(door.0)
                        .icon(door.1)
                        .fill_width()
                        .show(&mut columns[0])
                        .clicked()
                    {
                        action = Some(Ok(door.2.into()));
                    }
                    let hold = button("Feed hold").icon(Icon::Hand).fill_width();
                    if hold.show(&mut columns[1]).clicked() {
                        action = Some(Ok("hold".into()));
                    }
                });
                let pull = button("Pull the USB cable").icon(Icon::Unplug).fill_width();
                if pull.show(ui).clicked() {
                    action = Some(Ok("disconnect".into()));
                }

                egui::Grid::new("fault-numbers")
                    .num_columns(3)
                    .spacing([8.0, 8.0])
                    .show(ui, |ui| {
                        let rows: [NumberRow; 3] = [
                            ("Stall, ms", &mut self.stall, "Stall", "The stall", |ms| {
                                format!("stall {ms}ms")
                            }),
                            (
                                "Ack latency, ms",
                                &mut self.latency,
                                "Set",
                                "The latency",
                                |ms| format!("latency {ms}ms"),
                            ),
                            (
                                "RX buffer, bytes",
                                &mut self.rx,
                                "Shrink",
                                "The RX buffer",
                                |bytes| format!("rx {bytes}"),
                            ),
                        ];
                        for (label, value, text, what, make) in rows {
                            let label = widgets::muted_label(ui, label, false);
                            TextField::new(FieldLabel::By(label.id), value)
                                .mono()
                                .width(72.0)
                                .show(ui);
                            if button(text).show(ui).clicked() {
                                action = Some(with_number(value, what, make));
                            }
                            ui.end_row();
                        }
                    });

                let label = ui
                    .horizontal(|ui| {
                        let label = ui.label(widgets::medium("Scenario"));
                        if machine.scenario_pending > 0 {
                            ui.with_layout(
                                egui::Layout::right_to_left(egui::Align::Center),
                                |ui| {
                                    let text = format!("{} to fire", machine.scenario_pending);
                                    widgets::badge(ui, &text, None, BadgeVariant::Secondary);
                                },
                            );
                        }
                        label.id
                    })
                    .inner;
                widgets::text_area(ui, FieldLabel::By(label), &mut self.script, 8);
                if button("Run scenario")
                    .icon(Icon::Play)
                    .fill_width()
                    .show(ui)
                    .clicked()
                {
                    scenario = Some(self.script.clone());
                }
            },
        );

        let result = if clear {
            host.with_machine(|machine, _| machine.clear_faults());
            Ok(())
        } else if let Some(script) = scenario {
            host.with_machine(|machine, _| machine.run_scenario(&script))
        } else if let Some(fault) = action {
            fault.and_then(|fault| host.with_machine(|machine, _| machine.inject(&fault)))
        } else {
            return;
        };
        *error = result.err().unwrap_or_default();
    }
}
