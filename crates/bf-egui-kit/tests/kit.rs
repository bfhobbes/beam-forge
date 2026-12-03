//! The kit's components through their accessibility tree. The harness fails
//! a test if an input has no accessible name or a glyph is missing from the
//! installed fonts.

use bf_egui_kit::widgets::{self, BadgeVariant, FieldLabel, TextField};
use bf_egui_kit::{Button, Icon, Size, Variant};
use egui_kittest::kittest::{NodeT, Queryable};
use egui_kittest::{Harness, Node};

fn harness<S: 'static>(
    state: S,
    ui: impl FnMut(&mut egui::Ui, &mut S) + 'static,
) -> Harness<'static, S> {
    let mut harness = Harness::builder()
        .with_size([600.0, 400.0])
        .with_context_setup(bf_egui_kit::install)
        .build_ui_state(ui, state);
    harness.run();
    harness
}

fn toggled(node: Node<'_>) -> Option<bool> {
    node.accesskit_node()
        .toggled()
        .map(|toggled| toggled == egui::accesskit::Toggled::True)
}

#[derive(Default)]
struct Clicks {
    plain: u32,
    disabled: u32,
    icon: u32,
}

#[test]
fn buttons_report_clicks_and_icon_buttons_are_named() {
    let mut harness = harness(Clicks::default(), |ui, clicks| {
        if Button::new("Reset")
            .icon(Icon::RotateCcw)
            .variant(Variant::Outline)
            .show(ui)
            .clicked()
        {
            clicks.plain += 1;
        }
        if Button::new("Locked").enabled(false).show(ui).clicked() {
            clicks.disabled += 1;
        }
        if Button::icon_only(Icon::Play, "Play")
            .size(Size::Sm)
            .show(ui)
            .clicked()
        {
            clicks.icon += 1;
        }
    });
    harness.get_by_label("Reset").click();
    harness.get_by_label("Locked").click();
    harness.get_by_label("Play").click();
    harness.run();
    let clicks = harness.state();
    assert_eq!((clicks.plain, clicks.disabled, clicks.icon), (1, 0, 1));
}

#[derive(Clone, Copy, PartialEq, Debug)]
enum Rate {
    One,
    Hundred,
}

#[test]
fn segmented_groups_sharing_labels_have_distinct_names() {
    let mut harness = harness((Rate::One, Rate::One), |ui, (speed, playback)| {
        let options = [(Rate::One, "1x"), (Rate::Hundred, "100x")];
        widgets::segmented(ui, "Simulation speed", Size::Sm, &options, speed);
        widgets::segmented(ui, "Playback speed", Size::Xs, &options, playback);
    });
    // Both show "100x"; each is found by its own name, so no duplicate.
    harness.get_by_label("Playback speed: 100x").click();
    harness.run();
    assert_eq!(*harness.state(), (Rate::One, Rate::Hundred));
    assert_eq!(
        toggled(harness.get_by_label("Playback speed: 100x")),
        Some(true)
    );
    assert_eq!(
        toggled(harness.get_by_label("Simulation speed: 100x")),
        Some(false)
    );
}

#[test]
fn fields_are_named_whichever_way_they_are_labelled() {
    let mut harness = harness(
        (String::from("23232"), String::from("50")),
        |ui, (port, latency)| {
            TextField::new(FieldLabel::Hidden("Port"), port)
                .mono()
                .show(ui);
            ui.horizontal(|ui| {
                TextField::new(FieldLabel::Visible("Ack latency, ms"), latency).show(ui);
            });
        },
    );
    assert_eq!(
        harness.get_by_label("Port").value().as_deref(),
        Some("23232")
    );
    harness.get_by_label("Ack latency, ms").focus();
    harness.run();
    harness.get_by_label("Ack latency, ms").type_text("0");
    harness.run();
    assert_eq!(harness.state().1, "500");
}

#[test]
fn a_select_is_named_and_cut_to_its_width() {
    let harness = harness(20u8, |ui, code| {
        let options = vec![
            (20u8, "error:20 Unsupported command".to_string()),
            (22, "error:22 Undefined feed rate".to_string()),
        ];
        widgets::select(ui, FieldLabel::Hidden("Error"), 80.0, &options, code);
    });
    let select = harness.get_by_label("Error");
    let width = select
        .accesskit_node()
        .raw_bounds()
        .map_or(0.0, |rect| rect.width());
    assert!(
        width <= 81.0 * harness.ctx.pixels_per_point() as f64,
        "{width}"
    );
}

#[test]
fn badges_and_every_icon_render_with_the_installed_fonts() {
    // A missing glyph fails the harness, so this checks the Lucide subset.
    let harness = harness((), |ui, ()| {
        widgets::badge(ui, "Connected", Some(Icon::Cable), BadgeVariant::Default);
        ui.horizontal_wrapped(|ui| {
            for icon in ALL_ICONS {
                ui.label(
                    egui::RichText::new(icon.glyph().to_string())
                        .family(egui::FontFamily::Name(bf_egui_kit::ICONS.into())),
                );
            }
        });
    });
    assert!(harness.query_by_label("Connected").is_some());
}

const ALL_ICONS: [Icon; 23] = [
    Icon::ArrowDownToLine,
    Icon::Cable,
    Icon::Check,
    Icon::ChevronDown,
    Icon::Copy,
    Icon::DoorClosed,
    Icon::DoorOpen,
    Icon::Eraser,
    Icon::Hand,
    Icon::ImageDown,
    Icon::Maximize,
    Icon::Pause,
    Icon::Play,
    Icon::Radio,
    Icon::RotateCcw,
    Icon::Save,
    Icon::Search,
    Icon::Siren,
    Icon::Trash2,
    Icon::Unplug,
    Icon::Wind,
    Icon::X,
    Icon::Zap,
];
