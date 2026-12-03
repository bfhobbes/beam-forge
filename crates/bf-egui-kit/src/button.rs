//! Buttons with shadcn's variants and sizes (`components/ui/button`),
//! painted by the kit rather than egui's default button.

use egui::{
    Color32, CornerRadius, FontFamily, FontId, Response, Role, Sense, Stroke, StrokeKind, Ui, Vec2,
    Widget, WidgetInfo,
};

use crate::icons::Icon;
use crate::tokens::{Palette, SPACE, alpha, height, radius, text};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Variant {
    /// Filled with `primary`.
    #[default]
    Default,
    Outline,
    Secondary,
    Ghost,
    Destructive,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Size {
    /// h-6, `text-xs`.
    Xs,
    /// h-7.
    Sm,
    /// h-8.
    #[default]
    Default,
}

impl Size {
    fn height(self) -> f32 {
        match self {
            Size::Xs => height::XS,
            Size::Sm => height::SM,
            Size::Default => height::DEFAULT,
        }
    }

    fn font(self) -> f32 {
        match self {
            Size::Xs => text::XS,
            Size::Sm => 13.0,
            Size::Default => text::SM,
        }
    }

    fn icon(self) -> f32 {
        match self {
            Size::Xs => 12.0,
            Size::Sm => 14.0,
            Size::Default => 16.0,
        }
    }

    fn padding(self) -> f32 {
        match self {
            Size::Xs => 2.0 * SPACE,
            Size::Sm | Size::Default => 2.5 * SPACE,
        }
    }
}

/// A button. `show` returns egui's response; `clicked()` is what the user did.
#[must_use = "call .show(ui)"]
pub struct Button<'a> {
    text: &'a str,
    icon: Option<Icon>,
    variant: Variant,
    size: Size,
    /// For toggles: pressed or not, announced as such.
    selected: Option<bool>,
    name: Option<String>,
    tooltip: Option<String>,
    enabled: bool,
    fill_width: bool,
}

impl<'a> Button<'a> {
    pub fn new(text: &'a str) -> Self {
        Button {
            text,
            icon: None,
            variant: Variant::Default,
            size: Size::Default,
            selected: None,
            name: None,
            tooltip: None,
            enabled: true,
            fill_width: false,
        }
    }

    /// An icon-only button: `name` is its accessible name and tooltip.
    pub fn icon_only(icon: Icon, name: impl Into<String>) -> Self {
        let name = name.into();
        Button::new("").icon(icon).name(name.clone()).tooltip(name)
    }

    /// A toggle in shadcn's pattern: secondary when pressed, ghost when not.
    pub fn toggle(text: &'a str, pressed: bool) -> Self {
        Button::new(text)
            .variant(if pressed {
                Variant::Secondary
            } else {
                Variant::Ghost
            })
            .selected(pressed)
    }

    pub fn icon(mut self, icon: Icon) -> Self {
        self.icon = Some(icon);
        self
    }

    pub fn variant(mut self, variant: Variant) -> Self {
        self.variant = variant;
        self
    }

    pub fn size(mut self, size: Size) -> Self {
        self.size = size;
        self
    }

    pub fn selected(mut self, selected: bool) -> Self {
        self.selected = Some(selected);
        self
    }

    /// The accessible name, when the visible text alone is ambiguous.
    pub fn name(mut self, name: impl Into<String>) -> Self {
        self.name = Some(name.into());
        self
    }

    pub fn tooltip(mut self, tooltip: impl Into<String>) -> Self {
        self.tooltip = Some(tooltip.into());
        self
    }

    pub fn enabled(mut self, enabled: bool) -> Self {
        self.enabled = enabled;
        self
    }

    /// As wide as the space it is in (`w-full`).
    pub fn fill_width(mut self) -> Self {
        self.fill_width = true;
        self
    }

    pub fn show(self, ui: &mut Ui) -> Response {
        ui.add(self)
    }
}

/// Fill, border and text colours for a variant in a state.
fn colours(p: &Palette, variant: Variant, hovered: bool) -> (Color32, Color32, Color32) {
    let d = p.dark;
    match variant {
        Variant::Default => (
            if hovered {
                alpha(p.primary, 0.8)
            } else {
                p.primary
            },
            Color32::TRANSPARENT,
            p.primary_foreground,
        ),
        Variant::Outline => {
            let fill = match (d, hovered) {
                (false, false) => p.background,
                (false, true) => p.muted,
                (true, false) => alpha(p.input, 0.3),
                (true, true) => alpha(p.input, 0.5),
            };
            (fill, if d { p.input } else { p.border }, p.foreground)
        }
        Variant::Secondary => (
            if hovered {
                p.muted.lerp_to_gamma(p.foreground, 0.05)
            } else {
                p.secondary
            },
            Color32::TRANSPARENT,
            p.secondary_foreground,
        ),
        Variant::Ghost => (
            match (hovered, d) {
                (false, _) => Color32::TRANSPARENT,
                (true, false) => p.muted,
                (true, true) => alpha(p.muted, 0.5),
            },
            Color32::TRANSPARENT,
            p.foreground,
        ),
        Variant::Destructive => {
            let base = if d { 0.2 } else { 0.1 };
            (
                alpha(p.destructive, if hovered { base + 0.1 } else { base }),
                Color32::TRANSPARENT,
                p.destructive,
            )
        }
    }
}

impl Widget for Button<'_> {
    fn ui(self, ui: &mut Ui) -> Response {
        let palette = Palette::of(ui);
        let size = self.size;
        let font = FontId::new(size.font(), FontFamily::Name(crate::MEDIUM.into()));
        let label = (!self.text.is_empty()).then(|| {
            ui.painter()
                .layout_no_wrap(self.text.to_owned(), font, Color32::PLACEHOLDER)
        });
        let icon = self.icon.map(|icon| {
            ui.painter().layout_no_wrap(
                icon.glyph().to_string(),
                FontId::new(size.icon(), FontFamily::Name(crate::ICONS.into())),
                Color32::PLACEHOLDER,
            )
        });
        let gap = 1.5 * SPACE;
        let content = match (&icon, &label) {
            (Some(icon), Some(label)) => icon.size().x + gap + label.size().x,
            (Some(icon), None) => icon.size().x,
            (None, Some(label)) => label.size().x,
            (None, None) => 0.0,
        };
        let h = size.height();
        let mut w = if label.is_none() {
            h
        } else {
            content + 2.0 * size.padding()
        };
        if self.fill_width {
            w = w.max(ui.available_width());
        }
        let sense = if self.enabled {
            Sense::click()
        } else {
            Sense::hover()
        };
        let (rect, response) = ui.allocate_exact_size(Vec2::new(w, h), sense);
        let name = self.name.clone().unwrap_or_else(|| self.text.to_owned());
        let enabled = self.enabled;
        let selected = self.selected;
        response.widget_info(|| match selected {
            Some(selected) => WidgetInfo::selected(Role::Button, enabled, selected, &name),
            None => WidgetInfo::labeled(Role::Button, enabled, &name),
        });
        if ui.is_rect_visible(rect) {
            let hovered = self.enabled && response.hovered();
            let (fill, border, fg) = colours(&palette, self.variant, hovered);
            let fg = if self.enabled { fg } else { alpha(fg, 0.5) };
            let r = CornerRadius::same(if size == Size::Default {
                radius::LG
            } else {
                radius::MD
            } as u8);
            let pressed = response.is_pointer_button_down_on();
            let rect = rect.translate(Vec2::new(0.0, if pressed { 1.0 } else { 0.0 }));
            let painter = ui.painter();
            painter.rect(rect, r, fill, Stroke::new(1.0, border), StrokeKind::Inside);
            if response.has_focus() {
                painter.rect_stroke(
                    rect.expand(1.5),
                    r,
                    Stroke::new(3.0, alpha(palette.ring, 0.5)),
                    StrokeKind::Outside,
                );
            }
            let mut x = rect.center().x - content / 2.0;
            if let Some(icon) = icon {
                let pos = egui::pos2(x, rect.center().y - icon.size().y / 2.0);
                x += icon.size().x + gap;
                painter.galley(pos, icon, fg);
            }
            if let Some(label) = label {
                let pos = egui::pos2(x, rect.center().y - label.size().y / 2.0);
                painter.galley(pos, label, fg);
            }
        }
        match self.tooltip {
            Some(tooltip) => response.on_hover_text(tooltip),
            None => response,
        }
    }
}
