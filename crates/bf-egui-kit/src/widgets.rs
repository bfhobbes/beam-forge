//! The kit's other controls: badges, sections, bars, segmented controls,
//! labelled fields and selects, alerts and text styles.

use egui::{
    Align, Color32, ComboBox, CornerRadius, FontFamily, FontId, Frame, Id, Layout, Margin,
    Response, RichText, Role, Sense, Stroke, StrokeKind, TextEdit, Ui, Vec2, WidgetInfo,
};

use crate::button::{Button, Size};
use crate::icons::Icon;
use crate::tokens::{Palette, SPACE, alpha, radius, text};

// ---- text ----

/// `text-muted-foreground`.
pub fn muted(text: impl Into<String>) -> RichText {
    RichText::new(text)
}

/// `font-medium`, e.g. a section title.
pub fn medium(text: impl Into<String>) -> RichText {
    RichText::new(text).family(FontFamily::Name(crate::MEDIUM.into()))
}

/// `font-semibold`, e.g. a section or panel title.
pub fn title(text: impl Into<String>) -> RichText {
    RichText::new(text).family(FontFamily::Name(crate::SEMIBOLD.into()))
}

/// `font-mono`.
pub fn mono(text: impl Into<String>) -> RichText {
    RichText::new(text).monospace()
}

/// Shows muted text (`text-muted-foreground`), `small` for `text-xs`.
pub fn muted_label(ui: &mut Ui, text: impl Into<String>, small: bool) -> Response {
    let colour = Palette::of(ui).muted_foreground;
    let text = muted(text).color(colour);
    ui.label(if small { text.size(text::XS) } else { text })
}

// ---- badge ----

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum BadgeVariant {
    #[default]
    Default,
    Secondary,
    Destructive,
    Outline,
}

/// A pill-shaped status label (`components/ui/badge`).
pub fn badge(ui: &mut Ui, text: &str, icon: Option<Icon>, variant: BadgeVariant) -> Response {
    let p = Palette::of(ui);
    let (fill, border, fg) = match variant {
        BadgeVariant::Default => (p.primary, Color32::TRANSPARENT, p.primary_foreground),
        BadgeVariant::Secondary => (p.secondary, Color32::TRANSPARENT, p.secondary_foreground),
        BadgeVariant::Destructive => (
            alpha(p.destructive, if p.dark { 0.2 } else { 0.1 }),
            Color32::TRANSPARENT,
            p.destructive,
        ),
        BadgeVariant::Outline => (Color32::TRANSPARENT, p.border, p.foreground),
    };
    let font = FontId::new(text::XS, FontFamily::Name(crate::MEDIUM.into()));
    let label = ui.painter().layout_no_wrap(text.to_owned(), font, fg);
    let glyph = icon.map(|icon| {
        let font = FontId::new(text::XS, FontFamily::Name(crate::ICONS.into()));
        ui.painter()
            .layout_no_wrap(icon.glyph().to_string(), font, fg)
    });
    let gap = SPACE;
    let icon_w = glyph.as_ref().map_or(0.0, |g| g.size().x + gap);
    let size = Vec2::new(label.size().x + icon_w + 4.0 * SPACE, 20.0);
    let (rect, response) = ui.allocate_exact_size(size, Sense::hover());
    let name = text.to_owned();
    response.widget_info(|| WidgetInfo::labeled(Role::Label, true, &name));
    let painter = ui.painter();
    painter.rect(
        rect,
        CornerRadius::same(255),
        fill,
        Stroke::new(1.0, border),
        StrokeKind::Inside,
    );
    let mut x = rect.min.x + 2.0 * SPACE;
    if let Some(glyph) = glyph {
        painter.galley(
            egui::pos2(x, rect.center().y - glyph.size().y / 2.0),
            glyph,
            fg,
        );
        x += icon_w;
    }
    painter.galley(
        egui::pos2(x, rect.center().y - label.size().y / 2.0),
        label,
        fg,
    );
    response
}

// ---- layout ----

/// A titled block (`<section>` with an `<h2>`): `trailing` goes on the
/// right of the title row, e.g. a badge or a small button.
pub fn section<R>(
    ui: &mut Ui,
    title: &str,
    trailing: impl FnOnce(&mut Ui),
    body: impl FnOnce(&mut Ui) -> R,
) -> R {
    ui.vertical(|ui| {
        ui.spacing_mut().item_spacing.y = 3.0 * SPACE;
        ui.horizontal(|ui| {
            ui.set_min_height(20.0);
            ui.label(self::title(title).size(text::SM));
            ui.with_layout(Layout::right_to_left(Align::Center), trailing);
        });
        body(ui)
    })
    .inner
}

/// A horizontal line in `border` with room around it (`<Separator />`).
pub fn separator(ui: &mut Ui) {
    let colour = Palette::of(ui).border;
    ui.add_space(SPACE);
    let (rect, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 1.0), Sense::hover());
    ui.painter()
        .hline(rect.x_range(), rect.center().y, Stroke::new(1.0, colour));
    ui.add_space(SPACE);
}

/// The frame of a bar (header, toolbar): `px-4 py-2` on the background.
pub fn bar_frame(ui: &Ui) -> Frame {
    Frame::NONE
        .fill(Palette::of(ui).background)
        .inner_margin(Margin::symmetric(16, 8))
}

/// A toolbar in a bar with a bottom border: `start` from the left, then
/// `end` aligned right (`ml-auto`) on the same row if it is at least
/// `end_width` wide, else on a row of its own (`flex-wrap`). `end` is laid
/// out right to left, so add its controls last first.
pub fn toolbar(
    ui: &mut Ui,
    start: impl FnOnce(&mut Ui),
    end_width: f32,
    end: impl FnOnce(&mut Ui),
) {
    let colour = Palette::of(ui).border;
    let response = bar_frame(ui)
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.spacing_mut().item_spacing.x = 2.0 * SPACE;
            let end_row =
                |ui: &mut Ui, end| ui.with_layout(Layout::right_to_left(Align::Center), end);
            let fits = ui
                .horizontal(|ui| {
                    start(ui);
                    ui.available_size_before_wrap().x >= end_width
                })
                .inner;
            if fits {
                // Back on the row just drawn: overlay the end group on its right.
                let row = ui.min_rect();
                ui.scope_builder(egui::UiBuilder::new().max_rect(row), |ui| end_row(ui, end));
            } else {
                ui.horizontal(|ui| end_row(ui, end));
            }
        })
        .response;
    let rect = response.rect;
    ui.painter()
        .hline(rect.x_range(), rect.max.y, Stroke::new(1.0, colour));
}

/// A row of toggle buttons choosing one value (`role="group"`). Each is
/// named "`group`: `label`", so two groups can share labels (a `100x`
/// speed and a `100x` playback rate) and still be told apart.
pub fn segmented<T: PartialEq + Copy>(
    ui: &mut Ui,
    group: &str,
    size: Size,
    options: &[(T, &str)],
    value: &mut T,
) -> bool {
    let mut changed = false;
    // Inside a right-to-left layout the row is laid out from the right, so
    // add the options in reverse to keep them reading left to right.
    let reversed = ui.layout().prefer_right_to_left();
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = SPACE;
        let ordered: Vec<_> = if reversed {
            options.iter().rev().collect()
        } else {
            options.iter().collect()
        };
        for &&(option, label) in &ordered {
            let pressed = *value == option;
            let clicked = Button::toggle(label, pressed)
                .size(size)
                .name(format!("{group}: {label}"))
                .show(ui)
                .clicked();
            if clicked && !pressed {
                *value = option;
                changed = true;
            }
        }
    });
    changed
}

/// A destructive banner (`role="alert"`).
pub fn alert(ui: &mut Ui, text: &str) -> Response {
    let p = Palette::of(ui);
    Frame::NONE
        .fill(alpha(p.destructive, 0.1))
        .inner_margin(Margin::symmetric(16, 8))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.label(RichText::new(text).color(p.destructive))
        })
        .inner
}

// ---- fields ----

/// How a field is named for assistive technology.
#[derive(Debug, Clone, Copy)]
pub enum FieldLabel<'a> {
    /// A muted label drawn before the field, which names it.
    Visible(&'a str),
    /// No visible label (`aria-label`): the name is only announced.
    Hidden(&'a str),
    /// Named by a label already on screen.
    By(Id),
}

impl FieldLabel<'_> {
    /// Draws a visible label and names `response` after it.
    fn label_before(&self, ui: &mut Ui) -> Option<Id> {
        match self {
            FieldLabel::Visible(text) => Some(muted_label(ui, *text, false).id),
            FieldLabel::By(id) => Some(*id),
            FieldLabel::Hidden(_) => None,
        }
    }

    fn name(&self, response: Response, label: Option<Id>) -> Response {
        match (self, label) {
            (FieldLabel::Hidden(name), _) => response.accessible_name(*name),
            (_, Some(id)) => response.labelled_by(id),
            _ => response,
        }
    }
}

/// What the user did to a field this frame.
#[derive(Debug)]
pub struct FieldResponse {
    pub response: Response,
    /// Focus left the field (blur or Enter): commit a typed value, like
    /// an input's `change` event.
    pub committed: bool,
    /// Enter was pressed in it.
    pub submitted: bool,
}

/// A single-line input (`components/ui/input`), always named.
#[must_use = "call .show(ui)"]
pub struct TextField<'a> {
    label: FieldLabel<'a>,
    value: &'a mut String,
    width: f32,
    mono: bool,
    right: bool,
    hint: Option<&'a str>,
}

impl<'a> TextField<'a> {
    pub fn new(label: FieldLabel<'a>, value: &'a mut String) -> Self {
        TextField {
            label,
            value,
            width: 120.0,
            mono: false,
            right: false,
            hint: None,
        }
    }

    pub fn width(mut self, width: f32) -> Self {
        self.width = width;
        self
    }

    pub fn mono(mut self) -> Self {
        self.mono = true;
        self
    }

    /// Right-aligned text, for numbers.
    pub fn right(mut self) -> Self {
        self.right = true;
        self
    }

    pub fn hint(mut self, hint: &'a str) -> Self {
        self.hint = Some(hint);
        self
    }

    pub fn show(self, ui: &mut Ui) -> FieldResponse {
        let label = self.label.label_before(ui);
        let font = if self.mono {
            FontId::monospace(13.0)
        } else {
            FontId::proportional(text::SM)
        };
        let mut edit = TextEdit::singleline(self.value)
            .font(font)
            .desired_width(self.width)
            // `desired_width` is only a hint (a grid cell can squeeze it).
            .min_size(Vec2::new(self.width, 0.0))
            .margin(Margin::symmetric(8, 5));
        if self.right {
            edit = edit.align(egui::Align2::RIGHT_CENTER);
        }
        if let Some(hint) = self.hint {
            edit = edit.hint_text(hint);
        }
        let response = self.label.name(ui.add(edit), label);
        let committed = response.lost_focus();
        let submitted = committed && ui.input(|input| input.key_pressed(egui::Key::Enter));
        FieldResponse {
            response,
            committed,
            submitted,
        }
    }
}

/// A multi-line code field, e.g. a script editor.
pub fn text_area(ui: &mut Ui, label: FieldLabel<'_>, value: &mut String, rows: usize) -> Response {
    let id = label.label_before(ui);
    let edit = TextEdit::multiline(value)
        .code_editor()
        .font(FontId::monospace(text::XS))
        .desired_rows(rows)
        .desired_width(f32::INFINITY)
        .margin(Margin::symmetric(8, 4));
    label.name(ui.add(edit), id)
}

/// A drop-down choice (native `<select>`), always named.
pub fn select<T: PartialEq + Copy>(
    ui: &mut Ui,
    label: FieldLabel<'_>,
    width: f32,
    options: &[(T, String)],
    value: &mut T,
) -> bool {
    let id = label.label_before(ui);
    let salt = match label {
        FieldLabel::Visible(text) | FieldLabel::Hidden(text) => Id::NULL.with(text),
        FieldLabel::By(id) => id,
    };
    let selected = options
        .iter()
        .find(|(option, _)| option == value)
        .map_or(String::new(), |(_, text)| text.clone());
    let before = *value;
    // A combo box's width is only its minimum; it grows to fit its text
    // unless the space it is in is no wider, so give it exactly `width`.
    let response = ui
        .allocate_ui_with_layout(
            Vec2::new(width, crate::tokens::height::SM),
            Layout::left_to_right(Align::Center),
            |ui| {
                ui.set_max_width(width);
                ComboBox::from_id_salt(salt)
                    .selected_text(selected)
                    .width(width)
                    // A long choice is cut short rather than widening the row (`<select>`).
                    .truncate()
                    .show_ui(ui, |ui| {
                        for (option, text) in options {
                            ui.selectable_value(value, *option, text);
                        }
                    })
                    .response
            },
        )
        .inner;
    label.name(response, id);
    *value != before
}

/// A rounded box for content drawn by the caller (`rounded-md border
/// bg-muted/40`), e.g. a small graph.
pub fn inset(ui: &mut Ui, rect: egui::Rect) {
    let p = Palette::of(ui);
    ui.painter().rect(
        rect,
        CornerRadius::same(radius::MD as u8),
        alpha(p.muted, 0.4),
        Stroke::new(1.0, p.border),
        StrokeKind::Inside,
    );
}
