//! Design tokens from the shadcn theme the Svelte apps use
//! (`simulator/src/routes/layout.css`, the same values as the main app's
//! `src/routes/layout.css`): colours as OKLCH, converted once at start-up, plus
//! Tailwind's spacing, radius and type scale. One CSS px is one egui point.

use egui::Color32;

/// Converts a CSS `oklch(l c h)` colour, with alpha 0 to 1, to sRGB.
pub fn oklch(l: f32, c: f32, h: f32, alpha: f32) -> Color32 {
    let (a, b) = (c * h.to_radians().cos(), c * h.to_radians().sin());
    let l_ = (l + 0.396_337_78 * a + 0.215_803_76 * b).powi(3);
    let m_ = (l - 0.105_561_346 * a - 0.063_854_17 * b).powi(3);
    let s_ = (l - 0.089_484_18 * a - 1.291_485_5 * b).powi(3);
    let linear = [
        4.076_741_7 * l_ - 3.307_711_6 * m_ + 0.230_969_94 * s_,
        -1.268_438 * l_ + 2.609_757_4 * m_ - 0.341_319_4 * s_,
        -0.004_196_086_3 * l_ - 0.703_418_6 * m_ + 1.707_614_7 * s_,
    ];
    let [r, g, b] = linear.map(|x| {
        let x = x.clamp(0.0, 1.0);
        let srgb = if x <= 0.003_130_8 {
            12.92 * x
        } else {
            1.055 * x.powf(1.0 / 2.4) - 0.055
        };
        (srgb * 255.0).round() as u8
    });
    Color32::from_rgba_unmultiplied(r, g, b, (alpha * 255.0).round() as u8)
}

/// The shadcn colour tokens, named as in CSS without the `--`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Palette {
    pub dark: bool,
    pub background: Color32,
    pub foreground: Color32,
    pub card: Color32,
    pub primary: Color32,
    pub primary_foreground: Color32,
    pub secondary: Color32,
    pub secondary_foreground: Color32,
    pub muted: Color32,
    pub muted_foreground: Color32,
    pub accent: Color32,
    pub destructive: Color32,
    pub border: Color32,
    pub input: Color32,
    pub ring: Color32,
    /// Not a shadcn token: the amber the Svelte apps use for highlights
    /// (Tailwind `amber-500`).
    pub highlight: Color32,
}

impl Palette {
    /// `:root` in `layout.css`.
    pub fn light() -> Self {
        let foreground = oklch(0.141, 0.005, 285.823, 1.0);
        let primary = oklch(0.21, 0.006, 285.885, 1.0);
        let muted = oklch(0.967, 0.001, 286.375, 1.0);
        let border = oklch(0.92, 0.004, 286.32, 1.0);
        Palette {
            dark: false,
            background: oklch(1.0, 0.0, 0.0, 1.0),
            foreground,
            card: oklch(1.0, 0.0, 0.0, 1.0),
            primary,
            primary_foreground: oklch(0.985, 0.0, 0.0, 1.0),
            secondary: muted,
            secondary_foreground: primary,
            muted,
            muted_foreground: oklch(0.552, 0.016, 285.938, 1.0),
            accent: muted,
            destructive: oklch(0.577, 0.245, 27.325, 1.0),
            border,
            input: border,
            ring: oklch(0.705, 0.015, 286.067, 1.0),
            highlight: oklch(0.769, 0.188, 70.08, 1.0),
        }
    }

    /// `.dark` in `layout.css`.
    pub fn dark() -> Self {
        let muted = oklch(0.274, 0.006, 286.033, 1.0);
        Palette {
            dark: true,
            background: oklch(0.141, 0.005, 285.823, 1.0),
            foreground: oklch(0.985, 0.0, 0.0, 1.0),
            card: oklch(0.21, 0.006, 285.885, 1.0),
            primary: oklch(0.92, 0.004, 286.32, 1.0),
            primary_foreground: oklch(0.21, 0.006, 285.885, 1.0),
            secondary: muted,
            secondary_foreground: oklch(0.985, 0.0, 0.0, 1.0),
            muted,
            muted_foreground: oklch(0.705, 0.015, 286.067, 1.0),
            accent: muted,
            destructive: oklch(0.704, 0.191, 22.216, 1.0),
            border: oklch(1.0, 0.0, 0.0, 0.10),
            input: oklch(1.0, 0.0, 0.0, 0.15),
            ring: oklch(0.552, 0.016, 285.938, 1.0),
            highlight: oklch(0.769, 0.188, 70.08, 1.0),
        }
    }

    /// The palette for the theme `ui` is drawn in.
    pub fn of(ui: &egui::Ui) -> Self {
        Self::for_dark(ui.visuals().dark_mode)
    }

    pub fn for_dark(dark: bool) -> Self {
        if dark { Self::dark() } else { Self::light() }
    }
}

/// `color/alpha` in Tailwind, e.g. `bg-destructive/10`.
pub fn alpha(color: Color32, alpha: f32) -> Color32 {
    let [r, g, b, a] = color.to_srgba_unmultiplied();
    Color32::from_rgba_unmultiplied(r, g, b, (f32::from(a) * alpha).round() as u8)
}

/// Tailwind's spacing unit: `p-2` is `2.0 * SPACE`.
pub const SPACE: f32 = 4.0;

/// `--radius` (0.625rem) and the steps Tailwind derives from it.
pub mod radius {
    pub const LG: f32 = 10.0;
    pub const MD: f32 = 8.0;
    pub const SM: f32 = 6.0;
    pub const FULL: f32 = 999.0;
}

/// Type sizes: Tailwind `text-xs`, `text-sm`, `text-base`.
pub mod text {
    pub const XS: f32 = 12.0;
    pub const SM: f32 = 14.0;
    pub const BASE: f32 = 16.0;
}

/// Control heights: shadcn button sizes `xs` (h-6), `sm` (h-7), default (h-8).
pub mod height {
    pub const XS: f32 = 24.0;
    pub const SM: f32 = 28.0;
    pub const DEFAULT: f32 = 32.0;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn oklch_matches_known_srgb() {
        // Tailwind zinc-950 and zinc-900, which these tokens are.
        assert_eq!(
            oklch(0.141, 0.005, 285.823, 1.0),
            Color32::from_rgb(0x09, 0x09, 0x0b)
        );
        assert_eq!(
            oklch(0.21, 0.006, 285.885, 1.0),
            Color32::from_rgb(0x18, 0x18, 0x1b)
        );
        assert_eq!(oklch(1.0, 0.0, 0.0, 1.0), Color32::WHITE);
    }
}
