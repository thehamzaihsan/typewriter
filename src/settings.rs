//! User settings + persistence (~/.config/typewriter/settings.conf). OWNER: agent "data".
use std::path::PathBuf;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum PaperColor { White, Cream, Yellow }

impl PaperColor {
    pub const ALL: [PaperColor; 3] = [PaperColor::White, PaperColor::Cream, PaperColor::Yellow];
    pub fn label(&self) -> &'static str { match self { Self::White => "White", Self::Cream => "Cream", Self::Yellow => "Yellow" } }
    /// 0xRRGGBB paper base colour.
    pub fn rgb(&self) -> u32 { match self { Self::White => 0xfbfaf6, Self::Cream => 0xf4ecd8, Self::Yellow => 0xf3e6b3 } }
    fn key(&self) -> &'static str { match self { Self::White => "white", Self::Cream => "cream", Self::Yellow => "yellow" } }
    fn parse(s: &str) -> Option<Self> { Self::ALL.into_iter().find(|p| p.key().eq_ignore_ascii_case(s)) }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum BackspaceMode {
    /// Authentic: backspace does nothing (beyond a dull key sound).
    Disabled,
    /// Classic: carriage moves back one space; typing again overstrikes.
    MoveBack,
    /// Modern convenience: move back and erase the character.
    Erase,
}

impl BackspaceMode {
    pub const ALL: [BackspaceMode; 3] = [BackspaceMode::Disabled, BackspaceMode::MoveBack, BackspaceMode::Erase];
    pub fn label(&self) -> &'static str { match self { Self::Disabled => "Off (authentic)", Self::MoveBack => "Move back (overstrike)", Self::Erase => "Erase" } }
    fn key(&self) -> &'static str { match self { Self::Disabled => "disabled", Self::MoveBack => "move_back", Self::Erase => "erase" } }
    fn parse(s: &str) -> Option<Self> { Self::ALL.into_iter().find(|m| m.key().eq_ignore_ascii_case(s)) }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Settings {
    pub paper: PaperColor,
    /// Font family name; one of `crate::fonts::FONTS[..].family`.
    pub font: String,
    /// Point size of type, 14.0..=28.0.
    pub font_size: f32,
    /// Characters per line: 50, 60, 72 or 80.
    pub columns: usize,
    pub backspace: BackspaceMode,
    /// false = muted.
    pub sound: bool,
    /// 0.0..=1.0
    pub volume: f32,
    /// Ring the margin bell near the end of the line.
    pub bell: bool,
    /// Save automatically shortly after each change. When off, closing with
    /// unsaved changes asks first.
    pub autosave: bool,
    /// Show the typing-speed instrument plate at the top.
    pub show_stats: bool,
    /// Character position jitter scale: 0.0 (none) to 3.0 (heavy); 1.0 = default.
    pub shakiness: f32,
    /// Ink opacity variation scale: 0.0 (uniform) to 3.0 (heavy light/dark); 1.0 = default.
    pub ink_shake: f32,
}

impl Default for Settings {
    fn default() -> Self {
        Self { paper: PaperColor::Cream, font: crate::fonts::DEFAULT_FAMILY.to_string(), font_size: 19.0, columns: 60, backspace: BackspaceMode::MoveBack, sound: true, volume: 0.8, bell: true, autosave: false, show_stats: true, shakiness: 1.0, ink_shake: 1.0 }
    }
}

/// Allowed line widths.
pub const COLUMN_CHOICES: [usize; 4] = [50, 60, 72, 80];

fn nearest_columns(n: usize) -> usize {
    *COLUMN_CHOICES.iter().min_by_key(|&&c| c.abs_diff(n)).unwrap()
}

fn parse_bool(s: &str) -> Option<bool> {
    match s.to_ascii_lowercase().as_str() {
        "true" | "1" | "yes" | "on" => Some(true),
        "false" | "0" | "no" | "off" => Some(false),
        _ => None,
    }
}

fn config_path() -> Option<PathBuf> {
    // Windows: %APPDATA%\\typewriter
    #[cfg(windows)]
    if let Some(appdata) = std::env::var_os("APPDATA").filter(|v| !v.is_empty()) {
        return Some(PathBuf::from(appdata).join("typewriter").join("settings.conf"));
    }
    let base = std::env::var_os("XDG_CONFIG_HOME")
        .filter(|v| !v.is_empty())
        .map(PathBuf::from)
        .filter(|p| p.is_absolute())
        .or_else(|| Some(crate::storage::home_dir().join(".config")))?;
    Some(base.join("typewriter").join("settings.conf"))
}

impl Settings {
    /// Parse `key=value` lines; unknown keys and invalid values are ignored.
    fn from_conf(text: &str) -> Self {
        let mut s = Self::default();
        for line in text.lines() {
            let line = line.trim();
            if line.is_empty() || line.starts_with('#') {
                continue;
            }
            let Some((k, v)) = line.split_once('=') else { continue };
            let v = v.trim();
            match k.trim() {
                "paper" => if let Some(p) = PaperColor::parse(v) { s.paper = p },
                "font" => {
                    if let Some(f) = crate::fonts::FONTS.iter().find(|f| f.family.eq_ignore_ascii_case(v)) {
                        s.font = f.family.to_string();
                    }
                }
                "font_size" => {
                    if let Ok(n) = v.parse::<f32>() && n.is_finite() {
                        s.font_size = n.clamp(14.0, 28.0);
                    }
                }
                "columns" => if let Ok(n) = v.parse::<usize>() { s.columns = nearest_columns(n) },
                "backspace" => if let Some(m) = BackspaceMode::parse(v) { s.backspace = m },
                "sound" => if let Some(b) = parse_bool(v) { s.sound = b },
                "volume" => {
                    if let Ok(n) = v.parse::<f32>() && n.is_finite() {
                        s.volume = n.clamp(0.0, 1.0);
                    }
                }
                "bell" => if let Some(b) = parse_bool(v) { s.bell = b },
                "autosave" => if let Some(b) = parse_bool(v) { s.autosave = b },
                "show_stats" => if let Some(b) = parse_bool(v) { s.show_stats = b },
                "shakiness" => {
                    if let Ok(n) = v.parse::<f32>() && n.is_finite() {
                        s.shakiness = n.clamp(0.0, 3.0);
                    }
                }
                "ink_shake" => {
                    if let Ok(n) = v.parse::<f32>() && n.is_finite() {
                        s.ink_shake = n.clamp(0.0, 3.0);
                    }
                }
                _ => {}
            }
        }
        s
    }

    /// Effective ink opacity for a strike given `ink_shake` (0.0 = uniform, 1.0 = default).
    pub fn strike_alpha(&self, base_alpha: f32) -> f32 {
        (0.98 - (0.98 - base_alpha) * self.ink_shake).clamp(0.15, 1.0)
    }

    fn to_conf(&self) -> String {
        format!(
            "# Typewriter settings\npaper={}\nfont={}\nfont_size={}\ncolumns={}\nbackspace={}\nsound={}\nvolume={}\nbell={}\nautosave={}\nshow_stats={}\nshakiness={}\nink_shake={}\n",
            self.paper.key(),
            self.font,
            self.font_size,
            self.columns,
            self.backspace.key(),
            self.sound,
            self.volume,
            self.bell,
            self.autosave,
            self.show_stats,
            self.shakiness,
            self.ink_shake
        )
    }

    /// Never fails: falls back to defaults for missing/invalid values.
    pub fn load() -> Self {
        match config_path().and_then(|p| std::fs::read_to_string(p).ok()) {
            Some(text) => Self::from_conf(&text),
            None => Self::default(),
        }
    }
    /// Best effort; errors are logged to stderr.
    pub fn save(&self) {
        let Some(path) = config_path() else {
            eprintln!("typewriter: no config directory (HOME unset); settings not saved");
            return;
        };
        if let Err(e) = crate::storage::save(&path, &self.to_conf()) {
            eprintln!("typewriter: cannot save settings to {}: {e}", path.display());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn round_trip() {
        let s = Settings { paper: PaperColor::Yellow, font_size: 22.5, columns: 80, backspace: BackspaceMode::Erase, sound: false, volume: 0.25, bell: false, shakiness: 1.75, ink_shake: 0.5, ..Settings::default() };
        assert_eq!(Settings::from_conf(&s.to_conf()), s);
        assert_eq!(Settings::from_conf(&Settings::default().to_conf()), Settings::default());
    }

    #[test]
    fn invalid_and_clamped() {
        let s = Settings::from_conf("paper=purple\nfont=Comic Sans\nfont_size=99\ncolumns=66\nbackspace=??\nsound=maybe\nvolume=-3\nshakiness=9\nink_shake=9\nbell\ngarbage\n");
        let d = Settings::default();
        assert_eq!(s.paper, d.paper);
        assert_eq!(s.font, d.font);
        assert_eq!(s.font_size, 28.0);
        assert_eq!(s.columns, 60);
        assert_eq!(s.backspace, d.backspace);
        assert_eq!(s.sound, d.sound);
        assert_eq!(s.volume, 0.0);
        assert_eq!(s.shakiness, 3.0);
        assert_eq!(s.ink_shake, 3.0);
        assert_eq!(Settings::from_conf("shakiness=-2\n").shakiness, 0.0);
        assert_eq!(Settings::from_conf("shakiness=NaN\n").shakiness, 1.0);
        assert_eq!(Settings::from_conf("ink_shake=-2\n").ink_shake, 0.0);
        assert_eq!(Settings::from_conf("ink_shake=NaN\n").ink_shake, 1.0);
        assert!((Settings { ink_shake: 0.0, ..d.clone() }.strike_alpha(0.6) - 0.98).abs() < 1e-6);
        assert!((d.strike_alpha(0.72) - 0.72).abs() < 1e-6);
        assert!((Settings { ink_shake: 3.0, ..d.clone() }.strike_alpha(0.58) - 0.15).abs() < 1e-6);
        assert_eq!(Settings::from_conf("columns=76\n").columns, 72);
        assert_eq!(Settings::from_conf("columns=10\nfont_size=NaN\n").columns, 50);
        assert_eq!(Settings::from_conf("font_size=NaN\n").font_size, 19.0);
        assert_eq!(Settings::from_conf(""), d);
    }
}
