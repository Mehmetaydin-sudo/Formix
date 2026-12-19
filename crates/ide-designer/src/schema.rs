use crate::error::DesignerError;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// Built-in cross-framework UI control kinds represented in `.uidesign.json`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum WidgetKind {
    Window,
    Panel,
    Button,
    Label,
    TextBox,
    CheckBox,
    ComboBox,
    ProgressBar,
}

impl WidgetKind {
    /// Controls offered in the left Toolbox panel (excluding top-level `Window`).
    pub const fn toolbox_items() -> &'static [Self] {
        &[
            Self::Panel,
            Self::Button,
            Self::Label,
            Self::TextBox,
            Self::CheckBox,
            Self::ComboBox,
            Self::ProgressBar,
        ]
    }

    pub const fn display_name(self) -> &'static str {
        match self {
            Self::Window => "Window",
            Self::Panel => "Panel",
            Self::Button => "Button",
            Self::Label => "Label",
            Self::TextBox => "TextBox",
            Self::CheckBox => "CheckBox",
            Self::ComboBox => "ComboBox",
            Self::ProgressBar => "ProgressBar",
        }
    }

    pub const fn description(self) -> &'static str {
        match self {
            Self::Window => "Top-level form window",
            Self::Panel => "Nested layout container",
            Self::Button => "Clickable push button",
            Self::Label => "Static text label",
            Self::TextBox => "Single-line text input",
            Self::CheckBox => "Boolean toggle checkbox",
            Self::ComboBox => "Dropdown selection list",
            Self::ProgressBar => "Horizontal progress indicator",
        }
    }

    pub const fn is_container(self) -> bool {
        matches!(self, Self::Window | Self::Panel)
    }

    pub const fn id_prefix(self) -> &'static str {
        match self {
            Self::Window => "window",
            Self::Panel => "panel",
            Self::Button => "btn",
            Self::Label => "lbl",
            Self::TextBox => "txt",
            Self::CheckBox => "chk",
            Self::ComboBox => "cmb",
            Self::ProgressBar => "prg",
        }
    }

    pub const fn default_size(self) -> (f32, f32) {
        match self {
            Self::Window => (640.0, 420.0),
            Self::Panel => (220.0, 140.0),
            Self::Button => (120.0, 34.0),
            Self::Label => (120.0, 24.0),
            Self::TextBox => (180.0, 30.0),
            Self::CheckBox => (140.0, 26.0),
            Self::ComboBox => (160.0, 30.0),
            Self::ProgressBar => (180.0, 22.0),
        }
    }

    pub const fn min_size(self) -> (f32, f32) {
        match self {
            Self::Window => (240.0, 160.0),
            Self::Panel => (60.0, 48.0),
            Self::Button => (40.0, 22.0),
            Self::Label => (24.0, 18.0),
            Self::TextBox => (48.0, 22.0),
            Self::CheckBox => (40.0, 20.0),
            Self::ComboBox => (56.0, 22.0),
            Self::ProgressBar => (48.0, 14.0),
        }
    }

    pub const fn default_text(self) -> &'static str {
        match self {
            Self::Window => "MainForm",
            Self::Panel => "Panel",
            Self::Button => "Button",
            Self::Label => "Label",
            Self::TextBox => "",
            Self::CheckBox => "CheckBox",
            Self::ComboBox => "Option 1",
            Self::ProgressBar => "",
        }
    }

    /// Standard framework-neutral event names surfaced in the Properties Inspector.
    pub const fn supported_events(self) -> &'static [&'static str] {
        match self {
            Self::Window => &["on_load", "on_close"],
            Self::Panel => &["on_click"],
            Self::Button => &["on_click"],
            Self::Label => &["on_click"],
            Self::TextBox => &["on_text_changed", "on_submit"],
            Self::CheckBox => &["on_checked_changed"],
            Self::ComboBox => &["on_selection_changed"],
            Self::ProgressBar => &[],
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

fn default_progress() -> f32 {
    0.45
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
    pub style: WidgetStyle,
    #[serde(default)]
    pub events: BTreeMap<String, String>,
    #[serde(default)]
    pub children: Vec<WidgetNode>,
}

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
        let items = if kind == WidgetKind::ComboBox {
            vec![
                "Option 1".to_string(),
                "Option 2".to_string(),
                "Option 3".to_string(),
            ]
        } else {
            Vec::new()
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
            style: WidgetStyle::default(),
            events: BTreeMap::new(),
            children: Vec::new(),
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
            schema_version: 1,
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
