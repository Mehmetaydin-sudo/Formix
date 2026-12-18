use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use thiserror::Error;

#[derive(Debug, Error)]
pub enum DesignerError {
    #[error("failed to serialize or deserialize UI design schema: {0}")]
    Json(#[from] serde_json::Error),

    #[error("widget id not found: {0}")]
    WidgetNotFound(String),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum WidgetKind {
    Window,
    Panel,
    Button,
    Label,
    TextBox,
    CheckBox,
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
    #[serde(default)]
    pub events: BTreeMap<String, String>,
    #[serde(default)]
    pub children: Vec<WidgetNode>,
}

/// Top-level Intermediate Representation (IR) for visual form designs (`.uidesign.json`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct FormDesign {
    pub schema_version: u32,
    pub name: String,
    pub root: WidgetNode,
}

impl FormDesign {
    pub fn new_empty(name: impl Into<String>) -> Self {
        let form_name = name.into();
        Self {
            schema_version: 1,
            name: form_name.clone(),
            root: WidgetNode {
                id: "main_window".to_string(),
                kind: WidgetKind::Window,
                x: 0.0,
                y: 0.0,
                width: 640.0,
                height: 420.0,
                text: form_name,
                events: BTreeMap::new(),
                children: Vec::new(),
            },
        }
    }

    pub fn to_json_pretty(&self) -> Result<String, DesignerError> {
        Ok(serde_json::to_string_pretty(self)?)
    }

    pub fn from_json(raw: &str) -> Result<Self, DesignerError> {
        Ok(serde_json::from_str(raw)?)
    }
}

/// Snap-to-grid helper used by the visual canvas in Phase 3.
pub fn snap_to_grid(value: f32, grid_size: f32) -> f32 {
    if grid_size <= 0.0 {
        value
    } else {
        (value / grid_size).round() * grid_size
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn round_trips_uidesign_json_schema() {
        let mut form = FormDesign::new_empty("MainForm");
        let mut events = BTreeMap::new();
        events.insert("on_click".to_string(), "OnSubmitClick".to_string());

        form.root.children.push(WidgetNode {
            id: "btn_submit".to_string(),
            kind: WidgetKind::Button,
            x: 24.0,
            y: 48.0,
            width: 120.0,
            height: 36.0,
            text: "Submit".to_string(),
            events,
            children: Vec::new(),
        });

        let json = form.to_json_pretty().expect("serialize");
        let parsed = FormDesign::from_json(&json).expect("deserialize");
        assert_eq!(form, parsed);
        assert_eq!(snap_to_grid(23.0, 8.0), 24.0);
    }
}
