use serde::{Deserialize, Serialize};
use std::path::PathBuf;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ThemeMode {
    Dark,
    Light,
}

impl Default for ThemeMode {
    fn default() -> Self {
        Self::Dark
    }
}

/// Platform-neutral RGB palette used by UI crates to style panels consistently.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ThemePalette {
    pub background: [u8; 3],
    pub panel_background: [u8; 3],
    pub editor_background: [u8; 3],
    pub terminal_background: [u8; 3],
    pub accent: [u8; 3],
    pub text_primary: [u8; 3],
    pub text_muted: [u8; 3],
    pub dirty_indicator: [u8; 3],
    pub error_color: [u8; 3],
    pub warning_color: [u8; 3],
    pub info_color: [u8; 3],
}

impl ThemePalette {
    pub fn for_mode(mode: ThemeMode) -> Self {
        match mode {
            ThemeMode::Dark => Self {
                background: [24, 26, 31],
                panel_background: [30, 33, 40],
                editor_background: [20, 22, 27],
                terminal_background: [15, 17, 21],
                accent: [86, 156, 214],
                text_primary: [224, 228, 236],
                text_muted: [138, 146, 160],
                dirty_indicator: [235, 190, 92],
                error_color: [235, 102, 102],
                warning_color: [235, 185, 86],
                info_color: [98, 178, 235],
            },
            ThemeMode::Light => Self {
                background: [244, 245, 248],
                panel_background: [235, 237, 242],
                editor_background: [255, 255, 255],
                terminal_background: [248, 249, 252],
                accent: [30, 102, 185],
                text_primary: [32, 36, 44],
                text_muted: [108, 116, 130],
                dirty_indicator: [196, 128, 16],
                error_color: [196, 45, 45],
                warning_color: [180, 118, 12],
                info_color: [32, 108, 186],
            },
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct IdeSettings {
    pub theme: ThemeMode,
    pub editor_font_size: f32,
    pub terminal_font_size: f32,
    pub tab_width: usize,
    pub show_line_numbers: bool,
    pub show_right_inspector: bool,
    pub show_bottom_terminal: bool,
    pub profiles_dir: PathBuf,
}

impl Default for IdeSettings {
    fn default() -> Self {
        Self {
            theme: ThemeMode::Dark,
            editor_font_size: 14.0,
            terminal_font_size: 13.0,
            tab_width: 4,
            show_line_numbers: true,
            show_right_inspector: true,
            show_bottom_terminal: true,
            profiles_dir: PathBuf::from("profiles"),
        }
    }
}
