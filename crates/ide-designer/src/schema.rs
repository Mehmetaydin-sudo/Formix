use crate::error::DesignerError;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// Built-in cross-framework UI control kinds represented in `.uidesign.json`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum WidgetKind {
    Window,
    Panel,
    StackPanel,
    Grid,
    Button,
    Label,
    TextBox,
    CheckBox,
    ComboBox,
    Slider,
    ProgressBar,
    ListBox,
}

impl WidgetKind {
    /// Controls offered in the left Toolbox panel (excluding top-level `Window`).
    pub const fn toolbox_items() -> &'static [Self] {
        &[
            Self::Panel,
            Self::StackPanel,
            Self::Grid,
            Self::Button,
            Self::Label,
            Self::TextBox,
            Self::CheckBox,
            Self::ComboBox,
            Self::Slider,
            Self::ProgressBar,
            Self::ListBox,
        ]
    }

    pub const fn display_name(self) -> &'static str {
        match self {
            Self::Window => "Window",
            Self::Panel => "Panel",
            Self::StackPanel => "StackPanel",
            Self::Grid => "Grid",
            Self::Button => "Button",
            Self::Label => "Label",
            Self::TextBox => "TextBox",
            Self::CheckBox => "CheckBox",
            Self::ComboBox => "ComboBox",
            Self::Slider => "Slider",
            Self::ProgressBar => "ProgressBar",
            Self::ListBox => "ListBox",
        }
    }

    pub const fn description(self) -> &'static str {
        match self {
            Self::Window => "Top-level form window",
            Self::Panel => "Absolute-positioned container",
            Self::StackPanel => "Flexible horizontal/vertical stack",
            Self::Grid => "Responsive row/column grid layout",
            Self::Button => "Clickable push button",
            Self::Label => "Static text label",
            Self::TextBox => "Single-line text input",
            Self::CheckBox => "Boolean toggle checkbox",
            Self::ComboBox => "Dropdown selection list",
            Self::Slider => "Numeric range slider",
            Self::ProgressBar => "Horizontal progress indicator",
            Self::ListBox => "Scrollable item list",
        }
    }

    pub const fn is_container(self) -> bool {
        matches!(
            self,
            Self::Window | Self::Panel | Self::StackPanel | Self::Grid
        )
    }

    pub const fn id_prefix(self) -> &'static str {
        match self {
            Self::Window => "window",
            Self::Panel => "panel",
            Self::StackPanel => "stack",
            Self::Grid => "grid",
            Self::Button => "btn",
            Self::Label => "lbl",
            Self::TextBox => "txt",
            Self::CheckBox => "chk",
            Self::ComboBox => "cmb",
            Self::Slider => "sld",
            Self::ProgressBar => "prg",
            Self::ListBox => "lst",
        }
    }

    pub const fn default_size(self) -> (f32, f32) {
        match self {
            Self::Window => (640.0, 420.0),
            Self::Panel => (240.0, 160.0),
            Self::StackPanel => (260.0, 180.0),
            Self::Grid => (320.0, 200.0),
            Self::Button => (120.0, 34.0),
            Self::Label => (120.0, 24.0),
            Self::TextBox => (180.0, 30.0),
            Self::CheckBox => (140.0, 26.0),
            Self::ComboBox => (160.0, 30.0),
            Self::Slider => (180.0, 28.0),
            Self::ProgressBar => (180.0, 22.0),
            Self::ListBox => (180.0, 110.0),
        }
    }

    pub const fn min_size(self) -> (f32, f32) {
        match self {
            Self::Window => (240.0, 160.0),
            Self::Panel | Self::StackPanel | Self::Grid => (80.0, 60.0),
            Self::Button => (40.0, 22.0),
            Self::Label => (24.0, 18.0),
            Self::TextBox => (48.0, 22.0),
            Self::CheckBox => (40.0, 20.0),
            Self::ComboBox => (56.0, 22.0),
            Self::Slider => (60.0, 20.0),
            Self::ProgressBar => (48.0, 14.0),
            Self::ListBox => (80.0, 48.0),
        }
    }

    pub const fn default_text(self) -> &'static str {
        match self {
            Self::Window => "MainForm",
            Self::Panel => "Panel",
            Self::StackPanel => "StackPanel",
            Self::Grid => "Grid",
            Self::Button => "Button",
            Self::Label => "Label",
            Self::TextBox => "",
            Self::CheckBox => "CheckBox",
            Self::ComboBox => "Option 1",
            Self::Slider => "",
            Self::ProgressBar => "",
            Self::ListBox => "",
        }
    }

    /// Standard framework-neutral event names surfaced in the Properties Inspector.
    pub const fn supported_events(self) -> &'static [&'static str] {
        match self {
            Self::Window => &["on_load", "on_close"],
            Self::Panel | Self::StackPanel | Self::Grid => &["on_click"],
            Self::Button => &["on_click"],
            Self::Label => &["on_click"],
            Self::TextBox => &["on_text_changed", "on_submit"],
            Self::CheckBox => &["on_checked_changed"],
            Self::ComboBox => &["on_selection_changed"],
            Self::Slider => &["on_value_changed"],
            Self::ProgressBar => &[],
            Self::ListBox => &["on_selection_changed"],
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
    #[serde(default)]
    pub style: WidgetStyle,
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
        let placeholder = if kind == WidgetKind::TextBox {
            "Enter text...".to_string()
        } else {
            String::new()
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
            _ => Vec::new(),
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
            selected_index: 0,
            min_value: 0.0,
            max_value: default_max_value(),
            value: default_value(),
            layout_props: LayoutProps::default(),
            style: WidgetStyle::default(),
            events: BTreeMap::new(),
            children: Vec::new(),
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
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct FormDesign {
    pub schema_version: u32,
    pub name: String,
    #[serde(default = "default_grid_size")]
    pub grid_size: f32,
    #[serde(default = "default_true")]
    pub snap_to_grid: bool,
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
            root,
        }
    }

    pub fn to_json_pretty(&self) -> Result<String, DesignerError> {
        Ok(serde_json::to_string_pretty(self)?)
    }

    pub fn from_json(raw: &str) -> Result<Self, DesignerError> {
        Ok(serde_json::from_str(raw)?)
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
