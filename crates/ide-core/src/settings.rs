use serde::{Deserialize, Serialize};
use std::fs;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum UiLanguage {
    #[default]
    English,
    Turkish,
}

impl UiLanguage {
    pub const ALL: [Self; 2] = [Self::English, Self::Turkish];

    pub const fn display_name(self) -> &'static str {
        match self {
            Self::English => "English",
            Self::Turkish => "Türkçe",
        }
    }

    /// Zero-allocation bilingual text selector (`en` for English, `tr` for Turkish).
    #[inline]
    pub const fn t<'a>(self, en: &'a str, tr: &'a str) -> &'a str {
        match self {
            Self::English => en,
            Self::Turkish => tr,
        }
    }

    pub const fn toggle(self) -> Self {
        match self {
            Self::English => Self::Turkish,
            Self::Turkish => Self::English,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum ThemeMode {
    #[default]
    Dark,
    Light,
    HighContrast,
}

impl ThemeMode {
    pub const ALL: [Self; 3] = [Self::Dark, Self::Light, Self::HighContrast];

    pub const fn display_name(self, lang: UiLanguage) -> &'static str {
        match self {
            Self::Dark => lang.t("Dark", "Koyu"),
            Self::Light => lang.t("Light", "Açık"),
            Self::HighContrast => lang.t("High Contrast", "Yüksek Kontrast"),
        }
    }

    pub const fn next(self) -> Self {
        match self {
            Self::Dark => Self::Light,
            Self::Light => Self::HighContrast,
            Self::HighContrast => Self::Dark,
        }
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
    pub success_color: [u8; 3],
    pub syntax: SyntaxPalette,
}

/// Syntax highlighting colors for dark, light, and high-contrast themes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SyntaxPalette {
    pub plain: [u8; 3],
    pub keyword: [u8; 3],
    pub type_name: [u8; 3],
    pub function: [u8; 3],
    pub string: [u8; 3],
    pub number: [u8; 3],
    pub comment: [u8; 3],
    pub operator: [u8; 3],
    pub preprocessor: [u8; 3],
    pub punctuation: [u8; 3],
}

impl ThemePalette {
    pub fn for_mode(mode: ThemeMode) -> Self {
        match mode {
            ThemeMode::Dark => Self {
                background: [24, 26, 31],
                panel_background: [30, 33, 40],
                editor_background: [20, 22, 27],
                terminal_background: [15, 17, 21],
                accent: [106, 176, 240],
                text_primary: [236, 240, 248],
                text_muted: [168, 178, 196],
                dirty_indicator: [235, 190, 92],
                error_color: [235, 102, 102],
                warning_color: [235, 185, 86],
                info_color: [98, 178, 235],
                success_color: [115, 201, 145],
                syntax: SyntaxPalette {
                    plain: [220, 224, 232],
                    keyword: [198, 120, 221],
                    type_name: [229, 192, 123],
                    function: [97, 175, 239],
                    string: [152, 195, 121],
                    number: [209, 154, 102],
                    comment: [118, 128, 146],
                    operator: [86, 182, 194],
                    preprocessor: [224, 108, 117],
                    punctuation: [171, 178, 191],
                },
            },
            ThemeMode::Light => Self {
                background: [244, 245, 248],
                panel_background: [235, 237, 242],
                editor_background: [255, 255, 255],
                terminal_background: [248, 249, 252],
                accent: [26, 98, 184],
                text_primary: [24, 28, 36],
                text_muted: [84, 94, 110],
                dirty_indicator: [196, 128, 16],
                error_color: [196, 45, 45],
                warning_color: [180, 118, 12],
                info_color: [32, 108, 186],
                success_color: [34, 134, 58],
                syntax: SyntaxPalette {
                    plain: [36, 41, 47],
                    keyword: [166, 38, 164],
                    type_name: [152, 104, 1],
                    function: [64, 120, 242],
                    string: [80, 161, 79],
                    number: [183, 107, 1],
                    comment: [132, 141, 151],
                    operator: [1, 132, 188],
                    preprocessor: [207, 34, 46],
                    punctuation: [88, 96, 105],
                },
            },
            ThemeMode::HighContrast => Self {
                background: [0, 0, 0],
                panel_background: [12, 12, 16],
                editor_background: [0, 0, 0],
                terminal_background: [0, 0, 0],
                accent: [64, 210, 255],
                text_primary: [255, 255, 255],
                text_muted: [204, 212, 224],
                dirty_indicator: [255, 220, 64],
                error_color: [255, 85, 85],
                warning_color: [255, 215, 64],
                info_color: [96, 210, 255],
                success_color: [90, 255, 130],
                syntax: SyntaxPalette {
                    plain: [255, 255, 255],
                    keyword: [255, 135, 255],
                    type_name: [255, 230, 102],
                    function: [96, 210, 255],
                    string: [120, 255, 140],
                    number: [255, 184, 108],
                    comment: [176, 190, 206],
                    operator: [102, 240, 255],
                    preprocessor: [255, 105, 120],
                    punctuation: [240, 244, 250],
                },
            },
        }
    }
}

/// Optional AI backend for the Prompt-to-Form visual layout generator.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum AiProvider {
    #[default]
    Offline,
    Ollama,
    Gemini,
    OpenAi,
}

impl AiProvider {
    pub const ALL: [Self; 4] = [Self::Offline, Self::Ollama, Self::Gemini, Self::OpenAi];

    pub const fn display_name(self) -> &'static str {
        match self {
            Self::Offline => "Offline (Built-in)",
            Self::Ollama => "Ollama (Local LLM)",
            Self::Gemini => "Google Gemini API",
            Self::OpenAi => "OpenAI-Compatible API",
        }
    }

    pub const fn default_endpoint(self) -> &'static str {
        match self {
            Self::Offline => "",
            Self::Ollama => "http://localhost:11434/api/generate",
            Self::Gemini => "https://generativelanguage.googleapis.com/v1beta/models",
            Self::OpenAi => "https://api.openai.com/v1/chat/completions",
        }
    }

    pub const fn default_model(self) -> &'static str {
        match self {
            Self::Offline => "",
            Self::Ollama => "qwen2.5-coder:7b",
            Self::Gemini => "gemini-2.5-flash",
            Self::OpenAi => "gpt-4o-mini",
        }
    }
}

fn default_editor_font_size() -> f32 {
    14.0
}
fn default_terminal_font_size() -> f32 {
    13.0
}
fn default_ui_scale() -> f32 {
    1.0
}
fn default_tab_width() -> usize {
    4
}
fn default_true() -> bool {
    true
}
fn default_grid_size() -> f32 {
    16.0
}
fn default_profiles_dir() -> PathBuf {
    PathBuf::from("profiles")
}

/// Persistent application settings saved to `~/.config/formix/settings.toml`
/// (Linux/macOS) or `%APPDATA%\formix\settings.toml` (Windows).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AppSettings {
    #[serde(default)]
    pub language: UiLanguage,
    #[serde(default)]
    pub theme: ThemeMode,
    #[serde(default = "default_editor_font_size")]
    pub editor_font_size: f32,
    #[serde(default = "default_terminal_font_size")]
    pub terminal_font_size: f32,
    #[serde(default = "default_ui_scale")]
    pub ui_scale: f32,

    #[serde(default = "default_tab_width")]
    pub tab_width: usize,
    #[serde(default = "default_true")]
    pub show_line_numbers: bool,
    #[serde(default)]
    pub word_wrap: bool,
    #[serde(default)]
    pub auto_save: bool,

    #[serde(default = "default_grid_size")]
    pub designer_grid_size: f32,
    #[serde(default = "default_true")]
    pub designer_snap_to_grid: bool,
    #[serde(default = "default_true")]
    pub designer_auto_codegen_on_save: bool,

    #[serde(default = "default_true")]
    pub show_right_inspector: bool,
    #[serde(default = "default_true")]
    pub show_bottom_terminal: bool,
    #[serde(default = "default_profiles_dir")]
    pub profiles_dir: PathBuf,

    #[serde(default)]
    pub ai_provider: AiProvider,
    #[serde(default)]
    pub ai_endpoint: String,
    #[serde(default)]
    pub ai_model: String,
    #[serde(default)]
    pub ai_api_key: String,
}

/// Backwards-compatible alias kept for earlier crate imports.
pub type IdeSettings = AppSettings;

impl Default for AppSettings {
    fn default() -> Self {
        Self {
            language: UiLanguage::English,
            theme: ThemeMode::Dark,
            editor_font_size: default_editor_font_size(),
            terminal_font_size: default_terminal_font_size(),
            ui_scale: default_ui_scale(),
            tab_width: default_tab_width(),
            show_line_numbers: true,
            word_wrap: false,
            auto_save: false,
            designer_grid_size: default_grid_size(),
            designer_snap_to_grid: true,
            designer_auto_codegen_on_save: true,
            show_right_inspector: true,
            show_bottom_terminal: true,
            profiles_dir: default_profiles_dir(),
            ai_provider: AiProvider::Offline,
            ai_endpoint: String::new(),
            ai_model: String::new(),
            ai_api_key: String::new(),
        }
    }
}

impl AppSettings {
    /// Clamps numeric values into safe UI ranges.
    pub fn sanitize(&mut self) {
        self.editor_font_size = self.editor_font_size.clamp(10.0, 28.0);
        self.terminal_font_size = self.terminal_font_size.clamp(10.0, 24.0);
        self.ui_scale = self.ui_scale.clamp(0.8, 1.75);
        self.tab_width = self.tab_width.clamp(2, 8);
        self.designer_grid_size = self.designer_grid_size.clamp(4.0, 64.0);
    }

    /// Returns the OS-standard persistent settings path:
    /// - Windows: `%APPDATA%\formix\settings.toml`
    /// - Linux/macOS: `$XDG_CONFIG_HOME/formix/settings.toml` or `$HOME/.config/formix/settings.toml`
    pub fn default_config_path() -> Option<PathBuf> {
        #[cfg(target_os = "windows")]
        {
            std::env::var_os("APPDATA")
                .map(PathBuf::from)
                .map(|dir| dir.join("formix").join("settings.toml"))
        }
        #[cfg(not(target_os = "windows"))]
        {
            if let Some(xdg) = std::env::var_os("XDG_CONFIG_HOME").filter(|v| !v.is_empty()) {
                return Some(PathBuf::from(xdg).join("formix").join("settings.toml"));
            }
            std::env::var_os("HOME")
                .map(PathBuf::from)
                .map(|dir| dir.join(".config").join("formix").join("settings.toml"))
        }
    }

    pub fn load_from_path(path: &Path) -> Result<Self, String> {
        let raw = fs::read_to_string(path)
            .map_err(|err| format!("Ayar dosyası okunamadı ({}): {err}", path.display()))?;
        let mut settings: Self = toml::from_str(&raw)
            .map_err(|err| format!("Ayar dosyası ayrıştırılamadı ({}): {err}", path.display()))?;
        settings.sanitize();
        Ok(settings)
    }

    pub fn save_to_path(&self, path: &Path) -> Result<(), String> {
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent).map_err(|err| {
                format!("Ayar klasörü oluşturulamadı ({}): {err}", parent.display())
            })?;
        }
        let mut clean = self.clone();
        clean.sanitize();
        let serialized = toml::to_string_pretty(&clean)
            .map_err(|err| format!("Ayarlar serileştirilemedi: {err}"))?;
        fs::write(path, serialized)
            .map_err(|err| format!("Ayar dosyası yazılamadı ({}): {err}", path.display()))
    }

    pub fn load_from_path_or_default(path: &Path) -> Self {
        if !path.is_file() {
            return Self::default();
        }
        Self::load_from_path(path).unwrap_or_default()
    }

    pub fn load_or_default() -> Self {
        let Some(path) = Self::default_config_path() else {
            return Self::default();
        };
        Self::load_from_path_or_default(&path)
    }

    pub fn save(&self) -> Result<PathBuf, String> {
        let path = Self::default_config_path()
            .ok_or_else(|| "Standart kullanıcı yapılandırma klasörü bulunamadı.".to_string())?;
        self.save_to_path(&path)?;
        Ok(path)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{SystemTime, UNIX_EPOCH};

    #[test]
    fn round_trips_app_settings_toml_and_defaults() {
        let defaults = AppSettings::default();
        assert_eq!(defaults.theme, ThemeMode::Dark);
        assert_eq!(defaults.tab_width, 4);
        assert_eq!(defaults.designer_grid_size, 16.0);
        assert!(defaults.designer_snap_to_grid);
        assert!(defaults.designer_auto_codegen_on_save);

        let mut custom = AppSettings {
            language: UiLanguage::Turkish,
            theme: ThemeMode::HighContrast,
            editor_font_size: 20.0,
            ui_scale: 1.25,
            tab_width: 2,
            word_wrap: true,
            auto_save: true,
            designer_grid_size: 8.0,
            designer_snap_to_grid: false,
            designer_auto_codegen_on_save: false,
            ..Default::default()
        };
        custom.sanitize();

        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0);
        let path = std::env::temp_dir()
            .join(format!("formix_settings_test_{nanos}"))
            .join("settings.toml");

        custom.save_to_path(&path).expect("save settings");
        let loaded = AppSettings::load_from_path(&path).expect("load settings");
        assert_eq!(loaded, custom);

        // Partial TOML should cleanly fill missing fields with defaults.
        let partial: AppSettings =
            toml::from_str("theme = \"Light\"\ntab_width = 2\n").expect("parse partial settings");
        assert_eq!(partial.theme, ThemeMode::Light);
        assert_eq!(partial.language, UiLanguage::English);
        assert_eq!(partial.tab_width, 2);
        assert_eq!(partial.editor_font_size, 14.0);
        assert_eq!(partial.designer_grid_size, 16.0);

        if let Some(parent) = path.parent() {
            let _ = fs::remove_dir_all(parent);
        }
    }

    #[test]
    fn recovers_gracefully_from_empty_or_corrupt_settings_file() {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0);
        let dir = std::env::temp_dir().join(format!("formix_settings_edge_{nanos}"));
        let _ = fs::create_dir_all(&dir);

        // Missing file -> defaults
        let missing = dir.join("does_not_exist.toml");
        assert_eq!(
            AppSettings::load_from_path_or_default(&missing),
            AppSettings::default()
        );

        // Empty file -> defaults
        let empty = dir.join("empty.toml");
        fs::write(&empty, "").expect("write empty");
        assert_eq!(
            AppSettings::load_from_path_or_default(&empty),
            AppSettings::default()
        );

        // Corrupt TOML -> Err on strict load, Default on resilient load
        let corrupt = dir.join("corrupt.toml");
        fs::write(&corrupt, "theme = [[[not_valid_toml").expect("write corrupt");
        assert!(AppSettings::load_from_path(&corrupt).is_err());
        assert_eq!(
            AppSettings::load_from_path_or_default(&corrupt),
            AppSettings::default()
        );

        let _ = fs::remove_dir_all(&dir);
    }
}
