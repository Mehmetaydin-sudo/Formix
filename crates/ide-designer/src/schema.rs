use crate::error::DesignerError;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// Logical category grouping controls in the Visual Form Toolbox.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ToolboxCategory {
    Layout,
    Actions,
    Inputs,
    Display,
}

impl ToolboxCategory {
    pub const ALL: [Self; 4] = [Self::Layout, Self::Actions, Self::Inputs, Self::Display];

    pub const fn display_name(self) -> &'static str {
        match self {
            Self::Layout => "Layout & Containers",
            Self::Actions => "Buttons & Actions",
            Self::Inputs => "Inputs & Selection",
            Self::Display => "Display & Data",
        }
    }
}

/// Built-in cross-framework UI control kinds represented in `.uidesign.json`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum WidgetKind {
    Window,
    // Layout & Containers
    Panel,
    StackPanel,
    Grid,
    GroupBox,
    ScrollViewer,
    TabControl,
    Card,
    MenuBar,
    ToolBar,
    // Buttons & Actions
    Button,
    ToggleButton,
    LinkButton,
    // Inputs & Selection
    TextBox,
    TextArea,
    PasswordBox,
    NumericUpDown,
    CheckBox,
    RadioButton,
    ToggleSwitch,
    ComboBox,
    DatePicker,
    // Display & Data
    Label,
    Image,
    Icon,
    Separator,
    Slider,
    ProgressBar,
    ListBox,
    DataGrid,
    Chart,
    TreeView,
    StatusBar,
}

impl WidgetKind {
    /// Controls offered in the left Toolbox panel (excluding top-level `Window`).
    pub const fn toolbox_items() -> &'static [Self] {
        &[
            // Layout & Containers
            Self::Panel,
            Self::StackPanel,
            Self::Grid,
            Self::GroupBox,
            Self::ScrollViewer,
            Self::TabControl,
            Self::Card,
            Self::MenuBar,
            Self::ToolBar,
            // Buttons & Actions
            Self::Button,
            Self::ToggleButton,
            Self::LinkButton,
            // Inputs & Selection
            Self::TextBox,
            Self::TextArea,
            Self::PasswordBox,
            Self::NumericUpDown,
            Self::CheckBox,
            Self::RadioButton,
            Self::ToggleSwitch,
            Self::ComboBox,
            Self::DatePicker,
            // Display & Data
            Self::Label,
            Self::Image,
            Self::Icon,
            Self::Separator,
            Self::Slider,
            Self::ProgressBar,
            Self::ListBox,
            Self::DataGrid,
            Self::Chart,
            Self::TreeView,
            Self::StatusBar,
        ]
    }

    pub const fn category(self) -> ToolboxCategory {
        match self {
            Self::Window
            | Self::Panel
            | Self::StackPanel
            | Self::Grid
            | Self::GroupBox
            | Self::ScrollViewer
            | Self::TabControl
            | Self::Card
            | Self::MenuBar
            | Self::ToolBar => ToolboxCategory::Layout,
            Self::Button | Self::ToggleButton | Self::LinkButton => ToolboxCategory::Actions,
            Self::TextBox
            | Self::TextArea
            | Self::PasswordBox
            | Self::NumericUpDown
            | Self::CheckBox
            | Self::RadioButton
            | Self::ToggleSwitch
            | Self::ComboBox
            | Self::DatePicker => ToolboxCategory::Inputs,
            Self::Label
            | Self::Image
            | Self::Icon
            | Self::Separator
            | Self::Slider
            | Self::ProgressBar
            | Self::ListBox
            | Self::DataGrid
            | Self::Chart
            | Self::TreeView
            | Self::StatusBar => ToolboxCategory::Display,
        }
    }

    pub const fn display_name(self) -> &'static str {
        match self {
            Self::Window => "Window",
            Self::Panel => "Panel",
            Self::StackPanel => "StackPanel",
            Self::Grid => "Grid",
            Self::GroupBox => "GroupBox",
            Self::ScrollViewer => "ScrollViewer",
            Self::TabControl => "TabControl",
            Self::Card => "Card",
            Self::MenuBar => "MenuBar",
            Self::ToolBar => "ToolBar",
            Self::Button => "Button",
            Self::ToggleButton => "ToggleButton",
            Self::LinkButton => "LinkButton",
            Self::TextBox => "TextBox",
            Self::TextArea => "TextArea",
            Self::PasswordBox => "PasswordBox",
            Self::NumericUpDown => "NumericUpDown",
            Self::CheckBox => "CheckBox",
            Self::RadioButton => "RadioButton",
            Self::ToggleSwitch => "ToggleSwitch",
            Self::ComboBox => "ComboBox",
            Self::DatePicker => "DatePicker",
            Self::Label => "Label",
            Self::Image => "Image",
            Self::Icon => "Icon",
            Self::Separator => "Separator",
            Self::Slider => "Slider",
            Self::ProgressBar => "ProgressBar",
            Self::ListBox => "ListBox",
            Self::DataGrid => "DataGrid",
            Self::Chart => "Chart",
            Self::TreeView => "TreeView",
            Self::StatusBar => "StatusBar",
        }
    }

    pub const fn description(self) -> &'static str {
        match self {
            Self::Window => "Top-level form window",
            Self::Panel => "Absolute-positioned container",
            Self::StackPanel => "Flexible horizontal/vertical stack",
            Self::Grid => "Responsive row/column grid layout",
            Self::GroupBox => "Titled bordered container frame",
            Self::ScrollViewer => "Scrollable viewport container",
            Self::TabControl => "Multi-tabbed page container",
            Self::Card => "Elevated surface card container",
            Self::MenuBar => "Top application menu bar",
            Self::ToolBar => "Horizontal quick-action toolbar",
            Self::Button => "Clickable push button",
            Self::ToggleButton => "Checkable toggle push button",
            Self::LinkButton => "Clickable hyperlink action",
            Self::TextBox => "Single-line text input",
            Self::TextArea => "Multi-line text editor",
            Self::PasswordBox => "Masked password input",
            Self::NumericUpDown => "Numeric spinner stepper input",
            Self::CheckBox => "Boolean toggle checkbox",
            Self::RadioButton => "Mutually-exclusive radio option",
            Self::ToggleSwitch => "Modern ON/OFF toggle switch",
            Self::ComboBox => "Dropdown selection list",
            Self::DatePicker => "Calendar date selector",
            Self::Label => "Static text label",
            Self::Image => "Image / picture box",
            Self::Icon => "Built-in vector icon glyph",
            Self::Separator => "Horizontal visual divider",
            Self::Slider => "Numeric range slider",
            Self::ProgressBar => "Horizontal progress indicator",
            Self::ListBox => "Scrollable item list",
            Self::DataGrid => "Multi-column sortable data table",
            Self::Chart => "Bar, line, or pie data visualization chart",
            Self::TreeView => "Hierarchical tree node list",
            Self::StatusBar => "Status message strip",
        }
    }

    pub const fn is_container(self) -> bool {
        matches!(
            self,
            Self::Window
                | Self::Panel
                | Self::StackPanel
                | Self::Grid
                | Self::GroupBox
                | Self::ScrollViewer
                | Self::TabControl
                | Self::Card
        )
    }

    pub const fn id_prefix(self) -> &'static str {
        match self {
            Self::Window => "window",
            Self::Panel => "panel",
            Self::StackPanel => "stack",
            Self::Grid => "grid",
            Self::GroupBox => "grp",
            Self::ScrollViewer => "scroll",
            Self::TabControl => "tabs",
            Self::Card => "card",
            Self::MenuBar => "menu",
            Self::ToolBar => "toolbar",
            Self::Button => "btn",
            Self::ToggleButton => "tbtn",
            Self::LinkButton => "lnk",
            Self::TextBox => "txt",
            Self::TextArea => "txta",
            Self::PasswordBox => "pwd",
            Self::NumericUpDown => "num",
            Self::CheckBox => "chk",
            Self::RadioButton => "rad",
            Self::ToggleSwitch => "tgl",
            Self::ComboBox => "cmb",
            Self::DatePicker => "dtp",
            Self::Label => "lbl",
            Self::Image => "img",
            Self::Icon => "ico",
            Self::Separator => "sep",
            Self::Slider => "sld",
            Self::ProgressBar => "prg",
            Self::ListBox => "lst",
            Self::DataGrid => "tbl",
            Self::Chart => "cht",
            Self::TreeView => "tree",
            Self::StatusBar => "sts",
        }
    }

    pub const fn default_size(self) -> (f32, f32) {
        match self {
            Self::Window => (640.0, 420.0),
            Self::Panel => (240.0, 160.0),
            Self::StackPanel => (260.0, 180.0),
            Self::Grid => (320.0, 200.0),
            Self::GroupBox => (260.0, 160.0),
            Self::ScrollViewer => (260.0, 170.0),
            Self::TabControl => (300.0, 190.0),
            Self::Card => (280.0, 170.0),
            Self::MenuBar => (420.0, 28.0),
            Self::ToolBar => (420.0, 34.0),
            Self::Button => (120.0, 34.0),
            Self::ToggleButton => (124.0, 34.0),
            Self::LinkButton => (130.0, 26.0),
            Self::TextBox => (180.0, 30.0),
            Self::TextArea => (220.0, 96.0),
            Self::PasswordBox => (180.0, 30.0),
            Self::NumericUpDown => (120.0, 30.0),
            Self::CheckBox => (140.0, 26.0),
            Self::RadioButton => (140.0, 26.0),
            Self::ToggleSwitch => (150.0, 28.0),
            Self::ComboBox => (160.0, 30.0),
            Self::DatePicker => (160.0, 30.0),
            Self::Label => (120.0, 24.0),
            Self::Image => (160.0, 120.0),
            Self::Icon => (32.0, 32.0),
            Self::Separator => (220.0, 12.0),
            Self::Slider => (180.0, 28.0),
            Self::ProgressBar => (180.0, 22.0),
            Self::ListBox => (180.0, 110.0),
            Self::DataGrid => (360.0, 170.0),
            Self::Chart => (300.0, 180.0),
            Self::TreeView => (200.0, 130.0),
            Self::StatusBar => (360.0, 26.0),
        }
    }

    pub const fn min_size(self) -> (f32, f32) {
        match self {
            Self::Window => (240.0, 160.0),
            Self::Panel
            | Self::StackPanel
            | Self::Grid
            | Self::GroupBox
            | Self::ScrollViewer
            | Self::TabControl
            | Self::Card => (80.0, 60.0),
            Self::Button | Self::ToggleButton => (40.0, 22.0),
            Self::LinkButton => (40.0, 18.0),
            Self::Label => (24.0, 18.0),
            Self::TextBox | Self::PasswordBox | Self::DatePicker => (48.0, 22.0),
            Self::TextArea => (80.0, 44.0),
            Self::NumericUpDown => (64.0, 22.0),
            Self::CheckBox | Self::RadioButton | Self::ToggleSwitch => (40.0, 20.0),
            Self::ComboBox => (56.0, 22.0),
            Self::Image => (40.0, 40.0),
            Self::Icon => (16.0, 16.0),
            Self::Separator => (24.0, 6.0),
            Self::Slider => (60.0, 20.0),
            Self::ProgressBar => (48.0, 14.0),
            Self::ListBox | Self::TreeView => (80.0, 48.0),
            Self::DataGrid | Self::Chart => (140.0, 90.0),
            Self::StatusBar | Self::MenuBar | Self::ToolBar => (80.0, 20.0),
        }
    }

    pub const fn default_text(self) -> &'static str {
        match self {
            Self::Window => "MainForm",
            Self::Panel => "Panel",
            Self::StackPanel => "StackPanel",
            Self::Grid => "Grid",
            Self::GroupBox => "GroupBox",
            Self::ScrollViewer => "ScrollViewer",
            Self::TabControl => "TabControl",
            Self::Card => "Card Title",
            Self::MenuBar => "MenuBar",
            Self::ToolBar => "ToolBar",
            Self::Button => "Button",
            Self::ToggleButton => "Toggle",
            Self::LinkButton => "Open Link",
            Self::TextBox => "",
            Self::TextArea => "",
            Self::PasswordBox => "",
            Self::NumericUpDown => "",
            Self::CheckBox => "CheckBox",
            Self::RadioButton => "Radio Option",
            Self::ToggleSwitch => "Enable Option",
            Self::ComboBox => "Option 1",
            Self::DatePicker => "2026-01-01",
            Self::Label => "Label",
            Self::Image => "image.png",
            Self::Icon => "star",
            Self::Separator => "",
            Self::Slider => "",
            Self::ProgressBar => "",
            Self::ListBox => "",
            Self::DataGrid => "Data Table",
            Self::Chart => "Monthly Metrics",
            Self::TreeView => "",
            Self::StatusBar => "Ready",
        }
    }

    /// Standard framework-neutral event names surfaced in the Properties Inspector.
    pub const fn supported_events(self) -> &'static [&'static str] {
        match self {
            Self::Window => &["on_load", "on_close"],
            Self::Panel
            | Self::StackPanel
            | Self::Grid
            | Self::GroupBox
            | Self::ScrollViewer
            | Self::Card => &["on_click"],
            Self::TabControl => &["on_selection_changed"],
            Self::MenuBar | Self::ToolBar => &["on_click"],
            Self::Button | Self::LinkButton => &["on_click"],
            Self::ToggleButton => &["on_checked_changed", "on_click"],
            Self::Label | Self::Image | Self::Icon => &["on_click"],
            Self::TextBox | Self::PasswordBox => &["on_text_changed", "on_submit"],
            Self::TextArea => &["on_text_changed"],
            Self::NumericUpDown => &["on_value_changed"],
            Self::CheckBox | Self::RadioButton | Self::ToggleSwitch => &["on_checked_changed"],
            Self::ComboBox | Self::ListBox | Self::TreeView => &["on_selection_changed"],
            Self::DataGrid => &["on_selection_changed", "on_row_activated"],
            Self::Chart => &["on_click"],
            Self::DatePicker => &["on_date_changed"],
            Self::Slider => &["on_value_changed"],
            Self::ProgressBar | Self::Separator | Self::StatusBar => &[],
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum Orientation {
    #[default]
    Vertical,
    Horizontal,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum DockMode {
    #[default]
    None,
    Top,
    Bottom,
    Left,
    Right,
    Fill,
}

impl DockMode {
    pub const ALL: [Self; 6] = [
        Self::None,
        Self::Top,
        Self::Bottom,
        Self::Left,
        Self::Right,
        Self::Fill,
    ];

    pub const fn label(self) -> &'static str {
        match self {
            Self::None => "None",
            Self::Top => "Top",
            Self::Bottom => "Bottom",
            Self::Left => "Left",
            Self::Right => "Right",
            Self::Fill => "Fill",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct AnchorFlags {
    #[serde(default = "default_true")]
    pub left: bool,
    #[serde(default = "default_true")]
    pub top: bool,
    #[serde(default)]
    pub right: bool,
    #[serde(default)]
    pub bottom: bool,
}

impl Default for AnchorFlags {
    fn default() -> Self {
        Self {
            left: true,
            top: true,
            right: false,
            bottom: false,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct StackPanelProps {
    #[serde(default)]
    pub orientation: Orientation,
    #[serde(default = "default_spacing")]
    pub spacing: f32,
    #[serde(default = "default_spacing")]
    pub padding: f32,
}

impl Default for StackPanelProps {
    fn default() -> Self {
        Self {
            orientation: Orientation::Vertical,
            spacing: default_spacing(),
            padding: default_spacing(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct GridProps {
    #[serde(default = "default_grid_tracks")]
    pub rows: Vec<String>,
    #[serde(default = "default_grid_tracks")]
    pub columns: Vec<String>,
    #[serde(default = "default_spacing")]
    pub row_spacing: f32,
    #[serde(default = "default_spacing")]
    pub col_spacing: f32,
}

impl Default for GridProps {
    fn default() -> Self {
        Self {
            rows: default_grid_tracks(),
            columns: default_grid_tracks(),
            row_spacing: default_spacing(),
            col_spacing: default_spacing(),
        }
    }
}

/// Responsive layout properties attached to every `UiNode` (backward-compatible via `#[serde(default)]`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct LayoutProps {
    #[serde(default)]
    pub anchor: AnchorFlags,
    #[serde(default)]
    pub dock: DockMode,
    #[serde(default)]
    pub grid_row: usize,
    #[serde(default)]
    pub grid_col: usize,
    /// `[left, top, right, bottom]` margin in logical pixels.
    #[serde(default)]
    pub margin: [f32; 4],
    #[serde(default)]
    pub stack_panel: StackPanelProps,
    #[serde(default)]
    pub grid: GridProps,
}

impl Default for LayoutProps {
    fn default() -> Self {
        Self {
            anchor: AnchorFlags::default(),
            dock: DockMode::None,
            grid_row: 0,
            grid_col: 0,
            margin: [0.0; 4],
            stack_panel: StackPanelProps::default(),
            grid: GridProps::default(),
        }
    }
}

/// Optional visual styling attached to a widget node.
/// Per-widget form validation rules evaluated in Live Preview and emitted by code generators.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct ValidationRule {
    #[serde(default, skip_serializing_if = "is_false")]
    pub required: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub min_length: Option<usize>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub max_length: Option<usize>,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub pattern: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub error_message: String,
}

impl ValidationRule {
    pub fn is_empty(&self) -> bool {
        !self.required
            && self.min_length.is_none()
            && self.max_length.is_none()
            && self.pattern.is_empty()
            && self.error_message.is_empty()
    }

    /// Validates a text value against this rule, returning `Err(message)` on violation.
    pub fn validate_text(&self, value: &str, field_label: &str) -> Result<(), String> {
        let trimmed = value.trim();
        let fallback = |default_msg: String| {
            if self.error_message.trim().is_empty() {
                default_msg
            } else {
                self.error_message.clone()
            }
        };
        if self.required && trimmed.is_empty() {
            return Err(fallback(format!("{field_label} is required.")));
        }
        if !trimmed.is_empty() {
            let char_len = trimmed.chars().count();
            if let Some(min) = self.min_length {
                if char_len < min {
                    return Err(fallback(format!(
                        "{field_label} must be at least {min} characters."
                    )));
                }
            }
            if let Some(max) = self.max_length {
                if char_len > max {
                    return Err(fallback(format!(
                        "{field_label} must be at most {max} characters."
                    )));
                }
            }
            if !self.pattern.trim().is_empty() {
                // Lightweight built-in checks for common patterns without heavy dependencies
                let pat = self.pattern.trim();
                let matches = if pat.contains('@') {
                    trimmed.contains('@') && trimmed.contains('.')
                } else if pat == "^[0-9]+$" || pat == r"^\d+$" {
                    trimmed.chars().all(|c| c.is_ascii_digit())
                } else {
                    trimmed.contains(pat.trim_matches(|c| c == '^' || c == '$'))
                };
                if !matches {
                    return Err(fallback(format!("{field_label} format is invalid.")));
                }
            }
        }
        Ok(())
    }
}

/// Global design tokens applied across the form canvas, Live Preview, and generated targets.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DesignTokens {
    #[serde(default = "default_primary_color")]
    pub primary_color: [u8; 3],
    #[serde(default = "default_surface_color")]
    pub surface_color: [u8; 3],
    #[serde(default = "default_text_color")]
    pub text_color: [u8; 3],
    #[serde(default = "default_accent_color")]
    pub accent_color: [u8; 3],
    #[serde(default = "default_danger_color")]
    pub danger_color: [u8; 3],
    #[serde(default = "default_font_family")]
    pub font_family: String,
    #[serde(default = "default_font_size")]
    pub font_size_base: f32,
    #[serde(default = "default_border_radius")]
    pub border_radius: f32,
    #[serde(default = "default_spacing")]
    pub spacing_unit: f32,
}

impl Default for DesignTokens {
    fn default() -> Self {
        Self {
            primary_color: default_primary_color(),
            surface_color: default_surface_color(),
            text_color: default_text_color(),
            accent_color: default_accent_color(),
            danger_color: default_danger_color(),
            font_family: default_font_family(),
            font_size_base: default_font_size(),
            border_radius: default_border_radius(),
            spacing_unit: default_spacing(),
        }
    }
}

impl DesignTokens {
    pub fn is_default(&self) -> bool {
        *self == Self::default()
    }

    pub fn rgb_hex(rgb: [u8; 3]) -> String {
        format!("#{:02X}{:02X}{:02X}", rgb[0], rgb[1], rgb[2])
    }

    pub fn dark_preset() -> Self {
        Self {
            primary_color: [59, 130, 246],
            surface_color: [24, 28, 36],
            text_color: [232, 238, 248],
            accent_color: [16, 185, 129],
            danger_color: [239, 68, 68],
            ..Self::default()
        }
    }

    pub fn light_preset() -> Self {
        Self {
            primary_color: [37, 99, 235],
            surface_color: [248, 250, 252],
            text_color: [15, 23, 42],
            accent_color: [5, 150, 105],
            danger_color: [220, 38, 38],
            ..Self::default()
        }
    }
}

fn default_primary_color() -> [u8; 3] {
    [59, 130, 246]
}

fn default_surface_color() -> [u8; 3] {
    [30, 34, 44]
}

fn default_text_color() -> [u8; 3] {
    [226, 232, 240]
}

fn default_accent_color() -> [u8; 3] {
    [16, 185, 129]
}

fn default_danger_color() -> [u8; 3] {
    [239, 68, 68]
}

fn default_font_family() -> String {
    "Inter, Segoe UI, sans-serif".to_string()
}

fn default_border_radius() -> f32 {
    6.0
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct WidgetStyle {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub background: Option<[u8; 3]>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub foreground: Option<[u8; 3]>,
    #[serde(default = "default_font_size")]
    pub font_size: f32,
    #[serde(default = "default_true")]
    pub enabled: bool,
    #[serde(default = "default_true")]
    pub visible: bool,
}

impl Default for WidgetStyle {
    fn default() -> Self {
        Self {
            background: None,
            foreground: None,
            font_size: default_font_size(),
            enabled: true,
            visible: true,
        }
    }
}

fn default_font_size() -> f32 {
    14.0
}

fn default_true() -> bool {
    true
}

fn default_grid_size() -> f32 {
    8.0
}

fn default_spacing() -> f32 {
    8.0
}

fn default_grid_tracks() -> Vec<String> {
    vec!["*".to_string(), "*".to_string()]
}

fn default_progress() -> f32 {
    0.45
}

fn default_max_value() -> f32 {
    100.0
}

fn default_value() -> f32 {
    45.0
}

/// Chart visualization style for `WidgetKind::Chart`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum ChartKind {
    #[default]
    Bar,
    Line,
    Pie,
}

impl ChartKind {
    pub const ALL: [Self; 3] = [Self::Bar, Self::Line, Self::Pie];

    pub const fn label(self) -> &'static str {
        match self {
            Self::Bar => "Bar",
            Self::Line => "Line",
            Self::Pie => "Pie",
        }
    }

    pub fn is_default(&self) -> bool {
        matches!(self, Self::Bar)
    }
}

/// Curated cross-framework vector icon names supported by `WidgetKind::Icon` and icon buttons.
pub const BUILTIN_ICON_NAMES: &[&str] = &[
    "home", "search", "settings", "user", "check", "close", "plus", "trash", "edit", "save",
    "folder", "file", "bell", "mail", "lock", "star", "heart", "chart", "table", "play", "refresh",
    "download", "upload", "info", "warning",
];

/// Responsive layout & breakpoint rules attached to a widget node.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
pub struct ResponsiveRules {
    /// Automatically hides this widget when canvas width drops below compact breakpoint (520px).
    #[serde(default, skip_serializing_if = "is_false")]
    pub hide_on_compact: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub min_width: Option<f32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub min_height: Option<f32>,
    #[serde(default, skip_serializing_if = "is_zero_f32")]
    pub flex_grow: f32,
}

impl ResponsiveRules {
    pub fn is_default(&self) -> bool {
        !self.hide_on_compact
            && self.min_width.is_none()
            && self.min_height.is_none()
            && self.flex_grow.abs() <= f32::EPSILON
    }
}

fn is_zero_f32(v: &f32) -> bool {
    v.abs() <= f32::EPSILON
}

/// Severity level for static form-design audit diagnostics (`formix-cli validate` & Designer Inspector).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum DesignAuditSeverity {
    Error,
    Warning,
}

/// Single diagnostic produced by `FormDesign::audit_design()`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DesignAuditIssue {
    pub severity: DesignAuditSeverity,
    pub widget_id: String,
    pub code: String,
    pub message: String,
}

/// Language-agnostic UI node stored inside `.uidesign.json`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct WidgetNode {
    pub id: String,
    #[serde(rename = "type")]
    pub kind: WidgetKind,
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub height: f32,
    #[serde(default)]
    pub text: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub placeholder: String,
    #[serde(default, skip_serializing_if = "is_false")]
    pub checked: bool,
    #[serde(default = "default_progress")]
    pub progress: f32,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub items: Vec<String>,
    /// Table column headers for `WidgetKind::DataGrid`.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub columns: Vec<String>,
    /// Sample/initial table rows for `WidgetKind::DataGrid`.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub rows: Vec<Vec<String>>,
    /// Chart visualization style for `WidgetKind::Chart`.
    #[serde(default, skip_serializing_if = "ChartKind::is_default")]
    pub chart_kind: ChartKind,
    /// Named vector icon for `WidgetKind::Icon` (or optional leading icon on Buttons/Cards).
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub icon_name: String,
    /// Optional navigation route/target form (e.g. `"SettingsForm"` or `"modal:ConfirmDialog"`).
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub navigate_to: String,
    /// Name of the master component in `.formix-components.json` if this node is a linked instance.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub component_ref: Option<String>,
    #[serde(default)]
    pub selected_index: usize,
    #[serde(default)]
    pub min_value: f32,
    #[serde(default = "default_max_value")]
    pub max_value: f32,
    #[serde(default = "default_value")]
    pub value: f32,
    #[serde(default)]
    pub layout_props: LayoutProps,
    #[serde(default, skip_serializing_if = "ResponsiveRules::is_default")]
    pub responsive: ResponsiveRules,
    #[serde(default)]
    pub style: WidgetStyle,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub bind_field: String,
    #[serde(default, skip_serializing_if = "is_false")]
    pub locked: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tab_index: Option<u32>,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub accessible_name: String,
    #[serde(default, skip_serializing_if = "ValidationRule::is_empty")]
    pub validation: ValidationRule,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub image_path: String,
    #[serde(default)]
    pub events: BTreeMap<String, String>,
    #[serde(default)]
    pub children: Vec<WidgetNode>,
}

/// Ergonomic alias for `WidgetNode`.
pub type UiNode = WidgetNode;

fn is_false(v: &bool) -> bool {
    !*v
}

impl WidgetNode {
    pub fn new(id: impl Into<String>, kind: WidgetKind, x: f32, y: f32) -> Self {
        let (width, height) = kind.default_size();
        let placeholder = match kind {
            WidgetKind::TextBox => "Enter text...".to_string(),
            WidgetKind::TextArea => "Enter multi-line text...".to_string(),
            WidgetKind::PasswordBox => "Enter password...".to_string(),
            WidgetKind::LinkButton => "https://example.com".to_string(),
            WidgetKind::Card => "Card subtitle or description".to_string(),
            _ => String::new(),
        };
        let items = match kind {
            WidgetKind::ComboBox => vec![
                "Option 1".to_string(),
                "Option 2".to_string(),
                "Option 3".to_string(),
            ],
            WidgetKind::ListBox => vec![
                "Item 1".to_string(),
                "Item 2".to_string(),
                "Item 3".to_string(),
            ],
            WidgetKind::TabControl => vec![
                "Tab 1".to_string(),
                "Tab 2".to_string(),
                "Tab 3".to_string(),
            ],
            WidgetKind::MenuBar => vec![
                "File".to_string(),
                "Edit".to_string(),
                "View".to_string(),
                "Help".to_string(),
            ],
            WidgetKind::ToolBar => vec![
                "New".to_string(),
                "Open".to_string(),
                "Save".to_string(),
                "Run".to_string(),
            ],
            WidgetKind::TreeView => vec![
                "Root Node".to_string(),
                "  Child A".to_string(),
                "  Child B".to_string(),
                "Second Node".to_string(),
            ],
            WidgetKind::Chart => vec![
                "Jan:42".to_string(),
                "Feb:68".to_string(),
                "Mar:54".to_string(),
                "Apr:85".to_string(),
                "May:73".to_string(),
            ],
            _ => Vec::new(),
        };
        let (columns, rows) = if kind == WidgetKind::DataGrid {
            (
                vec!["ID".to_string(), "Name".to_string(), "Status".to_string()],
                vec![
                    vec!["101".to_string(), "Alpha".to_string(), "Active".to_string()],
                    vec!["102".to_string(), "Beta".to_string(), "Pending".to_string()],
                    vec!["103".to_string(), "Gamma".to_string(), "Done".to_string()],
                ],
            )
        } else {
            (Vec::new(), Vec::new())
        };
        let icon_name = if kind == WidgetKind::Icon {
            "star".to_string()
        } else {
            String::new()
        };
        let value = match kind {
            WidgetKind::NumericUpDown => 10.0,
            _ => default_value(),
        };

        Self {
            id: id.into(),
            kind,
            x,
            y,
            width,
            height,
            text: kind.default_text().to_string(),
            placeholder,
            checked: false,
            progress: default_progress(),
            items,
            columns,
            rows,
            chart_kind: ChartKind::default(),
            icon_name,
            navigate_to: String::new(),
            component_ref: None,
            selected_index: 0,
            min_value: 0.0,
            max_value: default_max_value(),
            value,
            layout_props: LayoutProps::default(),
            responsive: ResponsiveRules::default(),
            style: WidgetStyle::default(),
            bind_field: String::new(),
            locked: false,
            tab_index: None,
            accessible_name: String::new(),
            validation: ValidationRule::default(),
            image_path: String::new(),
            events: BTreeMap::new(),
            children: Vec::new(),
        }
    }

    /// Parses `Chart` series points (`"Label:42"` -> `("Label", 42.0)`).
    pub fn chart_series(&self) -> Vec<(String, f32)> {
        let mut out = Vec::new();
        for (idx, item) in self.items.iter().enumerate() {
            if let Some((label, val_str)) = item.split_once(':') {
                let v = val_str.trim().parse::<f32>().unwrap_or(50.0).max(0.0);
                out.push((label.trim().to_string(), v));
            } else if let Ok(v) = item.trim().parse::<f32>() {
                out.push((format!("P{}", idx + 1), v.max(0.0)));
            } else if !item.trim().is_empty() {
                out.push((item.trim().to_string(), ((idx + 1) as f32) * 20.0));
            }
        }
        if out.is_empty() {
            vec![
                ("Q1".to_string(), 40.0),
                ("Q2".to_string(), 75.0),
                ("Q3".to_string(), 60.0),
                ("Q4".to_string(), 90.0),
            ]
        } else {
            out
        }
    }

    /// Normalized `[0.0..=1.0]` fill ratio for `ProgressBar` / `Slider`, compatible with both
    /// legacy `progress` and Phase 6 `min_value`/`max_value`/`value`.
    pub fn normalized_value_ratio(&self) -> f32 {
        let span = self.max_value - self.min_value;
        if span.abs() > f32::EPSILON {
            ((self.value - self.min_value) / span).clamp(0.0, 1.0)
        } else {
            self.progress.clamp(0.0, 1.0)
        }
    }
}

/// Top-level Intermediate Representation (IR) for visual form designs (`.uidesign.json`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum ModelFieldType {
    #[default]
    String,
    Int,
    Float,
    Bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ModelField {
    pub name: String,
    #[serde(default)]
    pub field_type: ModelFieldType,
    #[serde(default)]
    pub default_value: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct FormDesign {
    pub schema_version: u32,
    pub name: String,
    #[serde(default = "default_grid_size")]
    pub grid_size: f32,
    #[serde(default = "default_true")]
    pub snap_to_grid: bool,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub model_fields: Vec<ModelField>,
    #[serde(default, skip_serializing_if = "DesignTokens::is_default")]
    pub tokens: DesignTokens,
    /// Default locale tag for form-level i18n string tables (e.g. `"en"`, `"tr"`).
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub default_locale: String,
    /// Per-locale string overrides keyed by `locale -> widget_id -> text`.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub i18n_strings: BTreeMap<String, BTreeMap<String, String>>,
    pub root: WidgetNode,
}

impl FormDesign {
    pub fn new_empty(name: impl Into<String>) -> Self {
        let form_name = name.into();
        let mut root = WidgetNode::new("main_window", WidgetKind::Window, 0.0, 0.0);
        root.text = form_name.clone();
        Self {
            schema_version: 2,
            name: form_name,
            grid_size: default_grid_size(),
            snap_to_grid: true,
            model_fields: Vec::new(),
            tokens: DesignTokens::default(),
            default_locale: String::new(),
            i18n_strings: BTreeMap::new(),
            root,
        }
    }

    /// Resolves a widget's displayed text for `locale`, falling back to `widget.text`.
    pub fn resolve_text<'a>(&'a self, widget: &'a WidgetNode, locale: &str) -> &'a str {
        if !locale.is_empty() {
            if let Some(table) = self.i18n_strings.get(locale) {
                if let Some(translated) = table.get(&widget.id) {
                    if !translated.is_empty() {
                        return translated.as_str();
                    }
                }
            }
        }
        widget.text.as_str()
    }

    /// Lists all configured locale codes (including `default_locale` if set).
    pub fn available_locales(&self) -> Vec<String> {
        let mut locales: Vec<String> = self.i18n_strings.keys().cloned().collect();
        if !self.default_locale.trim().is_empty()
            && !locales.iter().any(|l| l == self.default_locale.trim())
        {
            locales.insert(0, self.default_locale.trim().to_string());
        }
        locales
    }

    /// Runs a static quality, accessibility (WCAG contrast), and schema audit across all widgets,
    /// tokens, bindings, routes, and tab indices.
    pub fn audit_design(&self) -> Vec<DesignAuditIssue> {
        let mut issues = Vec::new();
        let token_ratio = wcag_contrast_ratio(self.tokens.text_color, self.tokens.surface_color);
        if token_ratio < 4.5 {
            issues.push(DesignAuditIssue {
                severity: DesignAuditSeverity::Warning,
                widget_id: self.root.id.clone(),
                code: "W005".to_string(),
                message: format!(
                    "DesignTokens text/surface WCAG contrast ratio is {token_ratio:.2}:1 (recommended >= 4.5:1 for AA)."
                ),
            });
        }
        let mut seen_ids = std::collections::HashSet::new();
        let mut seen_tabs = std::collections::HashSet::new();
        audit_widget_recursive(&self.root, &mut seen_ids, &mut seen_tabs, &mut issues);
        issues
    }

    /// Returns all model fields explicitly defined in `model_fields` plus any additional fields
    /// inferred from `bind_field` attributes on widgets (deduplicated, preserving order).
    pub fn effective_model_fields(&self) -> Vec<ModelField> {
        let mut out = self.model_fields.clone();
        let mut seen: std::collections::HashSet<String> =
            out.iter().map(|f| f.name.clone()).collect();
        collect_inferred_fields(&self.root, &mut seen, &mut out);
        out
    }

    pub fn to_json_pretty(&self) -> Result<String, DesignerError> {
        Ok(serde_json::to_string_pretty(self)?)
    }

    pub fn from_json(raw: &str) -> Result<Self, DesignerError> {
        Ok(serde_json::from_str(raw)?)
    }
}

fn audit_widget_recursive(
    node: &WidgetNode,
    seen_ids: &mut std::collections::HashSet<String>,
    seen_tabs: &mut std::collections::HashSet<u32>,
    issues: &mut Vec<DesignAuditIssue>,
) {
    if !is_valid_widget_id(&node.id) {
        issues.push(DesignAuditIssue {
            severity: DesignAuditSeverity::Error,
            widget_id: node.id.clone(),
            code: "E001".to_string(),
            message: format!(
                "Invalid widget ID '{}' (must be ASCII identifier).",
                node.id
            ),
        });
    }
    if !seen_ids.insert(node.id.clone()) {
        issues.push(DesignAuditIssue {
            severity: DesignAuditSeverity::Error,
            widget_id: node.id.clone(),
            code: "E002".to_string(),
            message: format!("Duplicate widget ID '{}'.", node.id),
        });
    }
    if node.width <= 0.0 || node.height <= 0.0 {
        issues.push(DesignAuditIssue {
            severity: DesignAuditSeverity::Error,
            widget_id: node.id.clone(),
            code: "E003".to_string(),
            message: format!(
                "Widget '{}' has non-positive dimensions ({}x{}).",
                node.id, node.width, node.height
            ),
        });
    }
    if let Some(tab) = node.tab_index {
        if !seen_tabs.insert(tab) {
            issues.push(DesignAuditIssue {
                severity: DesignAuditSeverity::Warning,
                widget_id: node.id.clone(),
                code: "W001".to_string(),
                message: format!("Duplicate tab_index {tab} on '{}'.", node.id),
            });
        }
    }
    if node.kind == WidgetKind::DataGrid && node.columns.is_empty() {
        issues.push(DesignAuditIssue {
            severity: DesignAuditSeverity::Warning,
            widget_id: node.id.clone(),
            code: "W002".to_string(),
            message: format!("DataGrid '{}' has no columns defined.", node.id),
        });
    }
    if !node.navigate_to.trim().is_empty() {
        let route = node
            .navigate_to
            .trim()
            .strip_prefix("modal:")
            .unwrap_or(node.navigate_to.trim());
        if !is_valid_widget_id(route) {
            issues.push(DesignAuditIssue {
                severity: DesignAuditSeverity::Warning,
                widget_id: node.id.clone(),
                code: "W003".to_string(),
                message: format!(
                    "Navigation target '{}' on '{}' is not a clean form identifier.",
                    node.navigate_to, node.id
                ),
            });
        }
    }
    if matches!(
        node.kind,
        WidgetKind::TextBox | WidgetKind::PasswordBox | WidgetKind::TextArea
    ) && node.accessible_name.trim().is_empty()
        && node.placeholder.trim().is_empty()
    {
        issues.push(DesignAuditIssue {
            severity: DesignAuditSeverity::Warning,
            widget_id: node.id.clone(),
            code: "W004".to_string(),
            message: format!(
                "Input '{}' has neither accessible_name nor placeholder.",
                node.id
            ),
        });
    }
    if let (Some(fg), Some(bg)) = (node.style.foreground, node.style.background) {
        let ratio = wcag_contrast_ratio(fg, bg);
        if ratio < 4.5 {
            issues.push(DesignAuditIssue {
                severity: DesignAuditSeverity::Warning,
                widget_id: node.id.clone(),
                code: "W006".to_string(),
                message: format!(
                    "Widget '{}' foreground/background contrast ratio is {ratio:.2}:1 (< 4.5:1 WCAG AA).",
                    node.id
                ),
            });
        }
    }
    for child in &node.children {
        audit_widget_recursive(child, seen_ids, seen_tabs, issues);
    }
}

/// Computes the WCAG 2.1 contrast ratio (`1.0..=21.0`) between two sRGB colors.
pub fn wcag_contrast_ratio(c1: [u8; 3], c2: [u8; 3]) -> f32 {
    let l1 = relative_luminance(c1);
    let l2 = relative_luminance(c2);
    let (hi, lo) = if l1 >= l2 { (l1, l2) } else { (l2, l1) };
    (hi + 0.05) / (lo + 0.05)
}

fn relative_luminance(rgb: [u8; 3]) -> f32 {
    let lin = |c: u8| -> f32 {
        let v = (c as f32) / 255.0;
        if v <= 0.03928 {
            v / 12.92
        } else {
            ((v + 0.055) / 1.055).powf(2.4)
        }
    };
    0.2126 * lin(rgb[0]) + 0.7152 * lin(rgb[1]) + 0.0722 * lin(rgb[2])
}

fn collect_inferred_fields(
    node: &WidgetNode,
    seen: &mut std::collections::HashSet<String>,
    out: &mut Vec<ModelField>,
) {
    let raw = node.bind_field.trim();
    if !raw.is_empty() {
        let name = raw.strip_prefix("model.").unwrap_or(raw).trim().to_string();
        if !name.is_empty() && seen.insert(name.clone()) {
            let (field_type, default_value) = match node.kind {
                WidgetKind::CheckBox
                | WidgetKind::RadioButton
                | WidgetKind::ToggleSwitch
                | WidgetKind::ToggleButton => (
                    ModelFieldType::Bool,
                    if node.checked { "true" } else { "false" }.to_string(),
                ),
                WidgetKind::Slider | WidgetKind::ProgressBar => {
                    (ModelFieldType::Float, format!("{}", node.value))
                }
                WidgetKind::NumericUpDown | WidgetKind::ComboBox | WidgetKind::ListBox => {
                    (ModelFieldType::Int, format!("{}", node.selected_index))
                }
                _ => (ModelFieldType::String, node.text.clone()),
            };
            out.push(ModelField {
                name,
                field_type,
                default_value,
            });
        }
    }
    for child in &node.children {
        collect_inferred_fields(child, seen, out);
    }
}

/// Generates a clean PascalCase event handler name (e.g. `("btn_submit", "on_click")` -> `"OnBtnSubmitClick"`).
pub fn default_event_handler_name(widget_id: &str, event_name: &str) -> String {
    let widget_pascal = to_pascal_case(widget_id);
    let event_clean = event_name.strip_prefix("on_").unwrap_or(event_name);
    let event_pascal = to_pascal_case(event_clean);
    format!("On{widget_pascal}{event_pascal}")
}

fn to_pascal_case(raw: &str) -> String {
    let mut out = String::new();
    for segment in raw.split(|c: char| !c.is_ascii_alphanumeric()) {
        let mut chars = segment.chars();
        if let Some(first) = chars.next() {
            out.push(first.to_ascii_uppercase());
            out.extend(chars);
        }
    }
    out
}

/// Validates that a widget identifier is safe to emit into C/C++/C# code generators.
pub fn is_valid_widget_id(id: &str) -> bool {
    let mut chars = id.chars();
    let Some(first) = chars.next() else {
        return false;
    };
    if !(first.is_ascii_alphabetic() || first == '_') {
        return false;
    }
    chars.all(|c| c.is_ascii_alphanumeric() || c == '_')
}

/// Snap-to-grid helper used by the visual canvas.
pub fn snap_to_grid(value: f32, grid_size: f32) -> f32 {
    if grid_size <= 0.0 {
        value
    } else {
        (value / grid_size).round() * grid_size
    }
}
