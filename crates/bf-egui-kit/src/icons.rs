//! Lucide icons (ISC licence, `assets/LICENSE-lucide.txt`), the set the
//! Svelte apps use through `@lucide/svelte`. The kit embeds a subset of
//! Lucide's icon font, `assets/lucide-subset.ttf`, made by
//! `assets/subset-lucide.py`; add an icon there and here together.

/// An icon, drawn as a glyph of the `icons` font family.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Icon {
    ArrowDownToLine,
    Cable,
    Check,
    ChevronDown,
    Copy,
    DoorClosed,
    DoorOpen,
    Eraser,
    Hand,
    ImageDown,
    Maximize,
    Pause,
    Play,
    Radio,
    RotateCcw,
    Save,
    Search,
    Siren,
    Trash2,
    Unplug,
    Wind,
    X,
    Zap,
}

impl Icon {
    /// The icon's codepoint in Lucide's font (`codepoints.json`).
    pub fn glyph(self) -> char {
        match self {
            Icon::ArrowDownToLine => '\u{e455}',
            Icon::Cable => '\u{e4e3}',
            Icon::Check => '\u{e06c}',
            Icon::ChevronDown => '\u{e06d}',
            Icon::Copy => '\u{e09e}',
            Icon::DoorClosed => '\u{e3d5}',
            Icon::DoorOpen => '\u{e3d6}',
            Icon::Eraser => '\u{e28f}',
            Icon::Hand => '\u{e1d7}',
            Icon::ImageDown => '\u{e53c}',
            Icon::Maximize => '\u{e112}',
            Icon::Pause => '\u{e12e}',
            Icon::Play => '\u{e13c}',
            Icon::Radio => '\u{e142}',
            Icon::RotateCcw => '\u{e148}',
            Icon::Save => '\u{e14d}',
            Icon::Search => '\u{e151}',
            Icon::Siren => '\u{e2ef}',
            Icon::Trash2 => '\u{e18e}',
            Icon::Unplug => '\u{e45d}',
            Icon::Wind => '\u{e1b0}',
            Icon::X => '\u{e1b2}',
            Icon::Zap => '\u{e1b4}',
        }
    }
}
