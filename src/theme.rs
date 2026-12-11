//! Phrase 32: "A desktop should feel like yours — but it must feel finished
//! the moment it boots."
//!
//! The Rustix theme system: color presets and a wallpaper pattern, applied
//! everywhere in the desktop. Presets persist in `/etc/theme.rsc` (a plain
//! file a user can `cat` or rewrite) — ownership without a settings GUI yet;
//! the Settings app arrives in phrase 35.
//!
//! Design notes from docs/UX-RESEARCH.md:
//! - "Midnight" (Windows 11 dark-inspired) is the default: calm, finished,
//!   no configuration required — the strongest lesson from the research.
//! - "Terminal" and "Amber" honor the CRT heritage Rustix grew from.
//! - "Paper" is the light theme (GNOME-style minimalism pole).

use crate::fs;
use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;
use crate::vga::Color;

/// Where the theme persists between boots.
pub const THEME_PATH: &str = "/etc/theme.rsc";

/// Every color surface the desktop paints, in one Copy-able struct so
/// render passes can hold a snapshot without borrowing.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Theme {
    /// Preset name (also the `preset=` value in /etc/theme.rsc).
    pub name: &'static str,
    /// Wallpaper pattern character + colors.
    pub wall_char: u8,
    pub wall_fg: Color,
    pub wall_bg: Color,
    /// Taskbar colors.
    pub bar_bg: Color,
    pub bar_fg: Color,
    /// Accent: focused window title strips, menu selection, progress.
    pub accent: Color,
    pub accent_fg: Color,
    /// Window body colors.
    pub win_bg: Color,
    pub win_fg: Color,
    /// Start menu surface color.
    pub menu_bg: Color,
}

/// The built-in presets. `midnight` first: it is the default.
pub const PRESETS: [Theme; 4] = [
    // Windows 11 dark-inspired: near-black walls, dark taskbar, blue accent.
    Theme {
        name: "midnight",
        wall_char: b'.',
        wall_fg: Color::DarkGray,
        wall_bg: Color::Black,
        bar_bg: Color::DarkGray,
        bar_fg: Color::White,
        accent: Color::Blue,
        accent_fg: Color::White,
        win_bg: Color::Black,
        win_fg: Color::LightGray,
        menu_bg: Color::DarkGray,
    },
    // CRT green heritage: the palette Rustix phrases 01-31 grew up in.
    Theme {
        name: "terminal",
        wall_char: b':',
        wall_fg: Color::Green,
        wall_bg: Color::Black,
        bar_bg: Color::Black,
        bar_fg: Color::LightGreen,
        accent: Color::Green,
        accent_fg: Color::Black,
        win_bg: Color::Black,
        win_fg: Color::LightGreen,
        menu_bg: Color::Black,
    },
    // Amber phosphor, the other classic terminal palette.
    Theme {
        name: "amber",
        wall_char: b'~',
        wall_fg: Color::Brown,
        wall_bg: Color::Black,
        bar_bg: Color::Brown,
        bar_fg: Color::Yellow,
        accent: Color::Yellow,
        accent_fg: Color::Black,
        win_bg: Color::Black,
        win_fg: Color::Yellow,
        menu_bg: Color::Black,
    },
    // Light theme: the GNOME-simplicity pole from the research.
    Theme {
        name: "paper",
        wall_char: b'.',
        wall_fg: Color::Cyan,
        wall_bg: Color::LightGray,
        bar_bg: Color::LightGray,
        bar_fg: Color::Black,
        accent: Color::Blue,
        accent_fg: Color::White,
        win_bg: Color::White,
        win_fg: Color::Black,
        menu_bg: Color::White,
    },
];

/// The default theme (calm, finished, zero configuration).
pub fn default_theme() -> Theme {
    PRESETS[0]
}

/// Finds a preset by name; unknown names fall back to the default.
pub fn by_name(name: &str) -> Theme {
    PRESETS
        .iter()
        .copied()
        .find(|t| t.name == name)
        .unwrap_or_else(default_theme)
}

/// Reads `preset=<name>` from /etc/theme.rsc. Missing or corrupt file
/// always yields the default — a broken theme file must never break boot.
pub fn load() -> Theme {
    match fs::read_file(&Vec::new(), THEME_PATH) {
        Ok(text) => {
            for line in text.lines() {
                if let Some(name) = line.strip_prefix("preset=") {
                    return by_name(name.trim());
                }
            }
            default_theme()
        }
        Err(_) => default_theme(),
    }
}

/// Persists a preset to /etc/theme.rsc (creates /etc if needed).
pub fn save(theme: &Theme) -> Result<(), &'static str> {
    let empty: Vec<String> = Vec::new();
    if fs::kind_at(&empty).is_none() {
        fs::mkdir(&empty, "/etc").ok();
    }
    let content = format!("preset={}\n# rustix theme file - see docs/UX-RESEARCH.md\n", theme.name);
    fs::write_file(&empty, THEME_PATH, &content, false)
}

#[test_case]
fn test_default_theme_is_midnight() {
    assert_eq!(load().name, "midnight");
}

#[test_case]
fn test_unknown_preset_falls_back() {
    assert_eq!(by_name("no-such-theme").name, "midnight");
    assert_eq!(by_name("").name, "midnight");
}

#[test_case]
fn test_theme_save_and_load_roundtrip() {
    let empty: Vec<String> = Vec::new();
    if fs::kind_at(&["etc".into()]) != Some(crate::fs::Kind::Dir) {
        fs::mkdir(&empty, "/etc").expect("mkdir /etc for theme test");
    }
    save(&by_name("amber")).expect("save theme");
    assert_eq!(load().name, "amber");
    // restore the default so other tests keep their expectations
    save(&default_theme()).expect("restore theme");
    assert_eq!(load().name, "midnight");
}
