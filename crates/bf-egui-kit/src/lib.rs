//! Beam Forge's egui design kit (spike, #62).
//!
//! The look-and-feel layer an egui screen is built from, so screens don't
//! style raw egui widgets one by one: shadcn's tokens ([`tokens`]), Geist and
//! Lucide ([`icons`]) installed once with [`install`], and the controls the
//! Svelte apps get from shadcn-svelte ([`Button`], [`widgets`]). Components
//! take plain data and return what the user did; no app state lives here.

pub mod button;
pub mod icons;
pub mod tokens;
pub mod widgets;

pub use button::{Button, Size, Variant};
pub use icons::Icon;
pub use tokens::Palette;

use std::sync::Arc;

use egui::{
    Color32, Context, CornerRadius, FontData, FontDefinitions, FontFamily, FontId, Margin, Stroke,
    Style, TextStyle, Theme, Visuals,
};

use tokens::{SPACE, alpha, radius, text};

/// Font family for medium weight (`font-medium`): headings, buttons, badges.
pub const MEDIUM: &str = "medium";
/// Font family for semibold (`font-semibold`): titles.
pub const SEMIBOLD: &str = "semibold";
/// Font family holding only the icon glyphs.
pub const ICONS: &str = "icons";

/// Installs the fonts and both themes' styles. Call once at start-up; egui
/// then follows the system's light or dark setting.
pub fn install(ctx: &Context) {
    ctx.set_fonts(fonts());
    for theme in [Theme::Light, Theme::Dark] {
        ctx.style_mut_of(theme, |style| {
            apply(style, &Palette::for_dark(theme == Theme::Dark))
        });
    }
}

fn fonts() -> FontDefinitions {
    let mut fonts = FontDefinitions::default();
    let data = [
        ("geist", &include_bytes!("../assets/Geist-Regular.ttf")[..]),
        (
            "geist-medium",
            &include_bytes!("../assets/Geist-Medium.ttf")[..],
        ),
        (
            "geist-semibold",
            &include_bytes!("../assets/Geist-SemiBold.ttf")[..],
        ),
        ("lucide", &include_bytes!("../assets/lucide-subset.ttf")[..]),
    ];
    for (name, bytes) in data {
        let mut font = FontData::from_static(bytes);
        if name == "lucide" {
            // Lucide's glyphs sit on the baseline; centre them on text.
            font.tweak.y_offset_factor = 0.08;
        }
        fonts.font_data.insert(name.into(), Arc::new(font));
    }
    // egui's own fonts stay as fallbacks for symbols Geist lacks (→, …, •).
    let fallback = fonts.families[&FontFamily::Proportional].clone();
    let family = |first: &str| {
        let mut list = vec![first.to_owned(), "lucide".to_owned()];
        list.extend(fallback.iter().cloned());
        list
    };
    fonts
        .families
        .insert(FontFamily::Proportional, family("geist"));
    fonts
        .families
        .insert(FontFamily::Name(MEDIUM.into()), family("geist-medium"));
    fonts
        .families
        .insert(FontFamily::Name(SEMIBOLD.into()), family("geist-semibold"));
    fonts
        .families
        .insert(FontFamily::Name(ICONS.into()), vec!["lucide".to_owned()]);
    fonts
        .families
        .get_mut(&FontFamily::Monospace)
        .expect("egui has a monospace family")
        .push("lucide".to_owned());
    fonts
}

fn apply(style: &mut Style, p: &Palette) {
    let medium = FontFamily::Name(MEDIUM.into());
    style.text_styles = [
        (TextStyle::Small, FontId::proportional(text::XS)),
        (TextStyle::Body, FontId::proportional(text::SM)),
        (TextStyle::Button, FontId::new(text::SM, medium.clone())),
        (
            TextStyle::Heading,
            FontId::new(text::BASE, FontFamily::Name(SEMIBOLD.into())),
        ),
        (TextStyle::Monospace, FontId::monospace(13.0)),
    ]
    .into();
    let spacing = &mut style.spacing;
    spacing.item_spacing = egui::vec2(2.0 * SPACE, 1.5 * SPACE);
    spacing.button_padding = egui::vec2(2.5 * SPACE, SPACE);
    spacing.interact_size.y = 28.0;
    spacing.window_margin = Margin::same(16);
    spacing.menu_margin = Margin::same(4);
    spacing.combo_height = 300.0;

    let mut v = if p.dark {
        Visuals::dark()
    } else {
        Visuals::light()
    };
    v.panel_fill = p.background;
    v.window_fill = p.card;
    v.window_stroke = Stroke::new(1.0, p.border);
    v.window_corner_radius = CornerRadius::same(radius::LG as u8);
    v.menu_corner_radius = CornerRadius::same(radius::MD as u8);
    v.extreme_bg_color = if p.dark {
        alpha(p.input, 0.3)
    } else {
        p.background
    };
    v.text_edit_bg_color = Some(v.extreme_bg_color);
    v.faint_bg_color = p.muted;
    v.hyperlink_color = p.foreground;
    v.error_fg_color = p.destructive;
    v.warn_fg_color = p.highlight;
    v.weak_text_color = Some(p.muted_foreground);
    v.override_text_color = None;
    v.selection.bg_fill = alpha(p.ring, 0.35);
    v.selection.stroke = Stroke::new(1.0, p.foreground);
    let corner = CornerRadius::same(radius::MD as u8);
    let border = if p.dark { p.input } else { p.border };
    let w = &mut v.widgets;
    w.noninteractive.bg_fill = p.background;
    w.noninteractive.weak_bg_fill = p.background;
    w.noninteractive.bg_stroke = Stroke::new(1.0, p.border);
    w.noninteractive.fg_stroke = Stroke::new(1.0, p.foreground);
    w.noninteractive.corner_radius = corner;
    for (state, fill) in [
        (&mut w.inactive, v.extreme_bg_color),
        (
            &mut w.hovered,
            if p.dark { alpha(p.input, 0.5) } else { p.muted },
        ),
        (&mut w.active, p.muted),
        (&mut w.open, p.muted),
    ] {
        // `weak_bg_fill` fills buttons and combo boxes; `bg_fill` is the
        // slider rail and check boxes, which need contrast on the background.
        state.bg_fill = p.muted;
        state.weak_bg_fill = fill;
        state.bg_stroke = Stroke::new(1.0, border);
        state.fg_stroke = Stroke::new(1.0, p.foreground);
        state.corner_radius = corner;
        state.expansion = 0.0;
    }
    w.hovered.bg_stroke = Stroke::new(1.0, p.ring);
    w.active.bg_stroke = Stroke::new(1.0, p.ring);
    v.popup_shadow.color = Color32::from_black_alpha(if p.dark { 80 } else { 25 });
    style.visuals = v;
}
