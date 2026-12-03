//! The window driven through its accessibility tree with `egui_kittest`,
//! against a real `bf-sim-host` emulator on a free port. The harness also
//! fails a test if any input widget lacks an accessible name.

use std::sync::Arc;

use bf_sim::Profile;
use bf_sim_host::inspector::Wire;
use bf_sim_host::link::Host;
use bf_sim_host::machine::Speed;
use bf_simulator_egui::app::SimApp;
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;

fn harness() -> Harness<'static, SimApp> {
    let host = Arc::new(Host::start(Profile::diode_laser(), 0));
    let mut harness = Harness::builder()
        .with_size([1280.0, 1800.0])
        .with_context_setup(bf_egui_kit::install)
        .build_ui_state(
            |ui, app: &mut SimApp| app.show(ui, None),
            SimApp::new(host, "test"),
        );
    // The app repaints every 100 ms to poll the host, so step rather than
    // run until idle.
    harness.run_steps(2);
    harness
}

/// Clicks the control labelled `label`, after a frame so state set directly
/// has laid out. Labels are unique: `get_by_label` fails on a duplicate.
fn click(harness: &mut Harness<'static, SimApp>, label: &str) {
    harness.run_steps(1);
    harness.get_by_label(label).click();
    harness.run_steps(2);
}

fn machine(harness: &Harness<'static, SimApp>) -> bf_sim_host::machine::MachineSnapshot {
    harness.state().host().snapshot().machine
}

/// Notes and faults in the host's inspector log, oldest first.
fn events(harness: &Harness<'static, SimApp>) -> Vec<String> {
    harness
        .state()
        .host()
        .inspector(0)
        .events
        .into_iter()
        .filter_map(|event| match event.event {
            Wire::Note { text } | Wire::Fault { text } => Some(text),
            _ => None,
        })
        .collect()
}

#[test]
fn speed_buttons_set_the_simulation_speed() {
    let mut harness = harness();
    assert_eq!(machine(&harness).speed, Speed::X1);
    for (label, speed) in [
        ("Simulation speed: Instant", Speed::Instant),
        ("Simulation speed: 100x", Speed::X100),
        ("Simulation speed: 10x", Speed::X10),
        ("Simulation speed: 1x", Speed::X1),
    ] {
        click(&mut harness, label);
        assert_eq!(machine(&harness).speed, speed, "after {label}");
    }
}

#[test]
fn reset_power_cycles_the_controller() {
    let mut harness = harness();
    harness
        .state()
        .host()
        .with_machine(|machine, _| machine.inject("alarm 1"))
        .unwrap();
    harness.run_steps(2);
    assert_eq!(machine(&harness).state, "Alarm");
    click(&mut harness, "Reset machine");
    assert!(events(&harness).contains(&"Power-cycled".to_string()));
    // GRBL powers up in alarm only with homing enabled; this profile has none.
    assert_eq!(machine(&harness).state, "Idle");
}

#[test]
fn the_door_buttons_open_and_close_the_door() {
    let mut harness = harness();
    click(&mut harness, "Open door");
    assert!(
        machine(&harness).state.starts_with("Door"),
        "{}",
        machine(&harness).state
    );
    // The button flips to closing the door.
    assert!(harness.query_by_label("Open door").is_none());
    click(&mut harness, "Close door");
    assert!(events(&harness).ends_with(&["door open".into(), "door closed".into()]));
}

#[test]
fn faults_are_raised_and_cleared_from_the_panel() {
    let mut harness = harness();
    click(&mut harness, "Feed hold");
    assert_eq!(machine(&harness).state, "Hold:0");
    click(&mut harness, "Shrink");
    assert_eq!(harness.state().host().inspector(0).rx_capacity, 64);
    click(&mut harness, "Raise");
    assert_eq!(machine(&harness).state, "Alarm");
    click(&mut harness, "Clear faults");
    assert_eq!(harness.state().host().inspector(0).rx_capacity, 128);
    let events = events(&harness);
    for fault in ["hold", "rx 64", "alarm 1", "Faults cleared"] {
        assert!(events.contains(&fault.to_string()), "{fault} in {events:?}");
    }
}

#[test]
fn a_bad_number_is_explained_instead_of_injected() {
    let mut harness = harness();
    harness.state_mut().faults.stall = "soon".into();
    click(&mut harness, "Stall");
    assert_eq!(harness.state().error(), "The stall needs a whole number.");
    harness.state_mut().faults.stall = "250".into();
    click(&mut harness, "Stall");
    assert_eq!(harness.state().error(), "");
    assert!(events(&harness).contains(&"stall 250ms".to_string()));
}

#[test]
fn a_scenario_runs_and_a_broken_one_is_reported() {
    let mut harness = harness();
    click(&mut harness, "Run scenario");
    assert_eq!(machine(&harness).scenario_pending, 2);
    assert!(harness.query_by_label_contains("2 to fire").is_some());

    harness.state_mut().faults.script = "after 1: bogus".into();
    click(&mut harness, "Run scenario");
    assert_eq!(
        harness.state().error(),
        "Scenario line 1: unknown fault \"bogus\""
    );
    click(&mut harness, "Clear faults");
    assert_eq!(machine(&harness).scenario_pending, 0);
}

#[test]
fn an_error_answers_the_chosen_line() {
    let mut harness = harness();
    harness.state_mut().faults.error = 22;
    harness.state_mut().faults.error_line = "3".into();
    click(&mut harness, "Answer");
    let events = events(&harness);
    assert!(
        events.contains(&"error 22 line 3".to_string()),
        "{events:?}"
    );
}

/// The settings fields are laid out at a usable width with their values in
/// them: a width taken from inside the grid was about zero on the first
/// frame, so the fields were never drawn.
#[test]
fn settings_fields_show_their_values() {
    let mut harness = harness();
    harness.run_steps(2);
    let field = harness.get_by_label("$0");
    let width = field.rect().width();
    assert!(width > 80.0, "the $0 field is {width} wide");
    assert_eq!(field.value().as_deref(), Some("10"));
}
