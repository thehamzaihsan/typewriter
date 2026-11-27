//! Bundled typewriter fonts. OWNER: agent "fonts".
//!
//! All fonts are embedded at compile time from `assets/fonts/` (see the README there for
//! sources and licences). `family` values were verified with `fc-scan` against each TTF.

use std::borrow::Cow;

pub struct FontInfo {
    /// Exact family name inside the TTF (used with gpui font_family()).
    pub family: &'static str,
    /// Menu label.
    pub label: &'static str,
}

pub const DEFAULT_FAMILY: &str = "Courier Prime";

pub const FONTS: &[FontInfo] = &[
    FontInfo { family: DEFAULT_FAMILY, label: "Courier Prime" },
    FontInfo { family: "Special Elite", label: "Special Elite (worn ink)" },
    FontInfo { family: "Cutive Mono", label: "Cutive Mono (IBM 72)" },
    FontInfo { family: "IBM Plex Mono", label: "IBM Plex Mono" },
    FontInfo { family: "Anonymous Pro", label: "Anonymous Pro" },
    FontInfo { family: "Xanh Mono", label: "Xanh Mono (serif)" },
];

static FONT_DATA: &[(&str, &[u8])] = &[
    ("Courier Prime", include_bytes!("../assets/fonts/CourierPrime-Regular.ttf")),
    ("Special Elite", include_bytes!("../assets/fonts/SpecialElite-Regular.ttf")),
    ("Cutive Mono", include_bytes!("../assets/fonts/CutiveMono-Regular.ttf")),
    ("IBM Plex Mono", include_bytes!("../assets/fonts/IBMPlexMono-Regular.ttf")),
    ("Anonymous Pro", include_bytes!("../assets/fonts/AnonymousPro-Regular.ttf")),
    ("Xanh Mono", include_bytes!("../assets/fonts/XanhMono-Regular.ttf")),
];

/// Raw TTF bytes for a bundled family (used to embed the font in exports).
pub fn font_bytes(family: &str) -> Option<&'static [u8]> {
    FONT_DATA.iter().find(|(name, _)| *name == family).map(|(_, bytes)| *bytes)
}

/// Register all embedded fonts with gpui's text system.
pub fn load(cx: &mut gpui::App) {
    // Add one at a time so a single bad font can't prevent the others from loading.
    for (name, bytes) in FONT_DATA {
        if let Err(e) = cx.text_system().add_fonts(vec![Cow::Borrowed(*bytes)]) {
            eprintln!("typewriter: failed to load font {name}: {e:#}");
        }
    }
}
