use crate::error::CodegenError;
use crate::util::{escape_string_literal, to_pascal_ident, to_snake_case, AUTO_GENERATED_HEADER};
use crate::{CodeGenerator, GeneratedFile, GeneratedFiles, UiDocument};
use ide_designer::{Orientation, WidgetKind, WidgetNode};
use std::collections::BTreeSet;
use std::fmt::Write as _;
use std::path::PathBuf;

/// Generates declarative Slint UI markup + protected Rust controller logic:
/// - `ui/<form_name>.slint` (`designer_file` — always regenerated)
/// - `src/<form_name>.rs` (`user_stub_file` — created only when absent; preserves user logic)
pub struct RustSlintGenerator;

impl CodeGenerator for RustSlintGenerator {
    fn target_id(&self) -> &str {
        "rust_slint"
    }

    fn display_name(&self) -> &str {
        "Rust (Slint)"
    }

    fn generate(&self, doc: &UiDocument, form_name: &str) -> Result<GeneratedFiles, CodegenError> {
        let comp_name = to_pascal_ident(form_name, "MainForm");
        let file_stem = to_snake_case(form_name, "main_form");

        let mut callbacks: BTreeSet<String> = BTreeSet::new();
        collect_slint_callbacks(&doc.root, &mut callbacks);

        let slint_code = render_slint(doc, &comp_name, &callbacks);
        let rust_stub = render_rust_stub(&comp_name, &callbacks);

        Ok(GeneratedFiles {
            designer_file: GeneratedFile {
                relative_path: PathBuf::from(format!("ui/{file_stem}.slint")),
                content: slint_code,
            },
            user_stub_file: GeneratedFile {
                relative_path: PathBuf::from(format!("src/{file_stem}.rs")),
                content: rust_stub,
            },
        })
    }
}

fn slint_ident(raw: &str) -> String {
    to_snake_case(raw, "on_event").replace('_', "-")
}

fn rust_cb_ident(raw: &str) -> String {
    to_snake_case(raw, "on_event")
}

fn collect_slint_callbacks(node: &WidgetNode, callbacks: &mut BTreeSet<String>) {
    for handler in node.events.values() {
        let clean = rust_cb_ident(handler);
        if !clean.is_empty() {
            callbacks.insert(clean);
        }
    }
    for child in &node.children {
        collect_slint_callbacks(child, callbacks);
    }
}

fn render_slint(doc: &UiDocument, comp_name: &str, callbacks: &BTreeSet<String>) -> String {
    let mut out = String::with_capacity(4096);
    let title = if doc.root.text.trim().is_empty() {
        comp_name
    } else {
        doc.root.text.as_str()
    };
    let w = doc.root.width.max(320.0);
    let h = doc.root.height.max(200.0);

    let _ = writeln!(out, "{AUTO_GENERATED_HEADER}");
    let _ = writeln!(
        out,
        "import {{ Button, CheckBox, ComboBox, GroupBox, LineEdit, ProgressIndicator, ScrollView, Slider, SpinBox, StandardListView, Switch, TabWidget, TextEdit, VerticalBox, HorizontalBox }} from \"std-widgets.slint\";"
    );
    let _ = writeln!(out);
    let _ = writeln!(out, "export global ThemeTokens {{");
    let _ = writeln!(
        out,
        "    out property <color> primary: {};",
        ide_designer::DesignTokens::rgb_hex(doc.tokens.primary_color)
    );
    let _ = writeln!(
        out,
        "    out property <color> surface: {};",
        ide_designer::DesignTokens::rgb_hex(doc.tokens.surface_color)
    );
    let _ = writeln!(
        out,
        "    out property <color> text-color: {};",
        ide_designer::DesignTokens::rgb_hex(doc.tokens.text_color)
    );
    let _ = writeln!(
        out,
        "    out property <length> border-radius: {:.0}px;",
        doc.tokens.border_radius
    );
    let _ = writeln!(out, "}}");
    let _ = writeln!(out);
    let _ = writeln!(out, "export component {comp_name} inherits Window {{");
    let _ = writeln!(out, "    title: \"{}\";", escape_string_literal(title));
    let _ = writeln!(out, "    preferred-width: {w:.0}px;");
    let _ = writeln!(out, "    preferred-height: {h:.0}px;");
    for f in doc.effective_model_fields() {
        let prop = slint_ident(&f.name);
        let (ty, def) = match f.field_type {
            ide_designer::ModelFieldType::String => (
                "string",
                format!("\"{}\"", escape_string_literal(&f.default_value)),
            ),
            ide_designer::ModelFieldType::Int => (
                "int",
                f.default_value
                    .trim()
                    .parse::<i64>()
                    .map(|n| n.to_string())
                    .unwrap_or_else(|_| "0".to_string()),
            ),
            ide_designer::ModelFieldType::Float => (
                "float",
                f.default_value
                    .trim()
                    .parse::<f64>()
                    .map(|n| format!("{n}"))
                    .unwrap_or_else(|_| "0.0".to_string()),
            ),
            ide_designer::ModelFieldType::Bool => (
                "bool",
                if f.default_value.eq_ignore_ascii_case("true") {
                    "true".to_string()
                } else {
                    "false".to_string()
                },
            ),
        };
        let _ = writeln!(out, "    in-out property <{ty}> {prop}: {def};");
    }
    for cb in callbacks {
        let _ = writeln!(out, "    callback {}();", slint_ident(cb));
    }
    let _ = writeln!(out);
    let _ = writeln!(out, "    VerticalBox {{");
    let _ = writeln!(out, "        spacing: 8px;");
    for child in &doc.root.children {
        emit_widget_slint(&mut out, child, 2);
    }
    let _ = writeln!(out, "    }}");
    let _ = writeln!(out, "}}");
    out
}

fn emit_widget_slint(out: &mut String, widget: &WidgetNode, depth: usize) {
    if !widget.style.visible {
        return;
    }
    let ind = "    ".repeat(depth);
    let text = escape_string_literal(&widget.text);
    let placeholder = escape_string_literal(&widget.placeholder);
    let enabled = widget.style.enabled;

    match widget.kind {
        WidgetKind::Window | WidgetKind::Panel => {
            let _ = writeln!(out, "{ind}Rectangle {{");
            let _ = writeln!(out, "{ind}    border-width: 1px;");
            let _ = writeln!(out, "{ind}    border-radius: 6px;");
            let _ = writeln!(out, "{ind}    VerticalBox {{");
            for child in &widget.children {
                emit_widget_slint(out, child, depth + 2);
            }
            let _ = writeln!(out, "{ind}    }}");
            let _ = writeln!(out, "{ind}}}");
        }
        WidgetKind::StackPanel => {
            let container = match widget.layout_props.stack_panel.orientation {
                Orientation::Horizontal => "HorizontalBox",
                Orientation::Vertical => "VerticalBox",
            };
            let _ = writeln!(out, "{ind}{container} {{");
            for child in &widget.children {
                emit_widget_slint(out, child, depth + 1);
            }
            let _ = writeln!(out, "{ind}}}");
        }
        WidgetKind::Grid => {
            let cols = widget.layout_props.grid.columns.len().max(1);
            let _ = writeln!(out, "{ind}GridLayout {{");
            let _ = writeln!(out, "{ind}    spacing: 8px;");
            for (idx, child) in widget.children.iter().enumerate() {
                if idx % cols == 0 {
                    let _ = writeln!(out, "{ind}    Row {{");
                }
                emit_widget_slint(out, child, depth + 2);
                if (idx + 1) % cols == 0 || idx + 1 == widget.children.len() {
                    let _ = writeln!(out, "{ind}    }}");
                }
            }
            let _ = writeln!(out, "{ind}}}");
        }
        WidgetKind::GroupBox => {
            let _ = writeln!(out, "{ind}GroupBox {{");
            let _ = writeln!(out, "{ind}    title: \"{text}\";");
            let _ = writeln!(out, "{ind}    VerticalBox {{");
            for child in &widget.children {
                emit_widget_slint(out, child, depth + 2);
            }
            let _ = writeln!(out, "{ind}    }}");
            let _ = writeln!(out, "{ind}}}");
        }
        WidgetKind::ScrollViewer => {
            let _ = writeln!(out, "{ind}ScrollView {{");
            let _ = writeln!(out, "{ind}    VerticalBox {{");
            for child in &widget.children {
                emit_widget_slint(out, child, depth + 2);
            }
            let _ = writeln!(out, "{ind}    }}");
            let _ = writeln!(out, "{ind}}}");
        }
        WidgetKind::TabControl => {
            let _ = writeln!(out, "{ind}TabWidget {{");
            let tabs = if widget.items.is_empty() {
                vec!["Tab 1".into(), "Tab 2".into()]
            } else {
                widget.items.clone()
            };
            for (idx, tab) in tabs.iter().enumerate() {
                let _ = writeln!(out, "{ind}    Tab {{");
                let _ = writeln!(
                    out,
                    "{ind}        title: \"{}\";",
                    escape_string_literal(tab)
                );
                if idx == 0 {
                    let _ = writeln!(out, "{ind}        VerticalBox {{");
                    for child in &widget.children {
                        emit_widget_slint(out, child, depth + 3);
                    }
                    let _ = writeln!(out, "{ind}        }}");
                }
                let _ = writeln!(out, "{ind}    }}");
            }
            let _ = writeln!(out, "{ind}}}");
        }
        WidgetKind::MenuBar | WidgetKind::ToolBar => {
            let items = if widget.items.is_empty() {
                if widget.kind == WidgetKind::MenuBar {
                    vec!["File".into(), "Edit".into(), "View".into(), "Help".into()]
                } else {
                    vec!["New".into(), "Open".into(), "Save".into(), "Run".into()]
                }
            } else {
                widget.items.clone()
            };
            let _ = writeln!(out, "{ind}HorizontalBox {{");
            for item in items {
                let _ = writeln!(
                    out,
                    "{ind}    Button {{ text: \"{}\"; }}",
                    escape_string_literal(&item)
                );
            }
            let _ = writeln!(out, "{ind}}}");
        }
        WidgetKind::Button | WidgetKind::ToggleButton | WidgetKind::LinkButton => {
            let _ = writeln!(out, "{ind}Button {{");
            let _ = writeln!(out, "{ind}    text: \"{text}\";");
            if !enabled {
                let _ = writeln!(out, "{ind}    enabled: false;");
            }
            if let Some(h) = widget.events.get("on_click") {
                let _ = writeln!(out, "{ind}    clicked => {{ root.{}(); }}", slint_ident(h));
            }
            let _ = writeln!(out, "{ind}}}");
        }
        WidgetKind::TextBox => {
            let _ = writeln!(out, "{ind}LineEdit {{");
            let _ = writeln!(out, "{ind}    placeholder-text: \"{placeholder}\";");
            if !text.is_empty() {
                let _ = writeln!(out, "{ind}    text: \"{text}\";");
            }
            if let Some(h) = widget.events.get("on_text_changed") {
                let _ = writeln!(out, "{ind}    edited => {{ root.{}(); }}", slint_ident(h));
            }
            let _ = writeln!(out, "{ind}}}");
        }
        WidgetKind::PasswordBox => {
            let _ = writeln!(out, "{ind}LineEdit {{");
            let _ = writeln!(out, "{ind}    input-type: password;");
            let _ = writeln!(out, "{ind}    placeholder-text: \"{placeholder}\";");
            if let Some(h) = widget.events.get("on_text_changed") {
                let _ = writeln!(out, "{ind}    edited => {{ root.{}(); }}", slint_ident(h));
            }
            let _ = writeln!(out, "{ind}}}");
        }
        WidgetKind::TextArea => {
            let _ = writeln!(out, "{ind}TextEdit {{");
            let _ = writeln!(out, "{ind}    text: \"{text}\";");
            let _ = writeln!(out, "{ind}}}");
        }
        WidgetKind::NumericUpDown => {
            let max_v = widget.max_value.max(widget.min_value + 1.0);
            let _ = writeln!(out, "{ind}SpinBox {{");
            let _ = writeln!(out, "{ind}    minimum: {:.0};", widget.min_value);
            let _ = writeln!(out, "{ind}    maximum: {max_v:.0};");
            let _ = writeln!(out, "{ind}    value: {:.0};", widget.value);
            let _ = writeln!(out, "{ind}}}");
        }
        WidgetKind::CheckBox | WidgetKind::RadioButton => {
            let _ = writeln!(out, "{ind}CheckBox {{");
            let _ = writeln!(out, "{ind}    text: \"{text}\";");
            let _ = writeln!(out, "{ind}    checked: {};", widget.checked);
            if let Some(h) = widget.events.get("on_checked_changed") {
                let _ = writeln!(out, "{ind}    toggled => {{ root.{}(); }}", slint_ident(h));
            }
            let _ = writeln!(out, "{ind}}}");
        }
        WidgetKind::ToggleSwitch => {
            let _ = writeln!(out, "{ind}Switch {{");
            let _ = writeln!(out, "{ind}    text: \"{text}\";");
            let _ = writeln!(out, "{ind}    checked: {};", widget.checked);
            if let Some(h) = widget.events.get("on_checked_changed") {
                let _ = writeln!(out, "{ind}    toggled => {{ root.{}(); }}", slint_ident(h));
            }
            let _ = writeln!(out, "{ind}}}");
        }
        WidgetKind::ComboBox => {
            let items = widget
                .items
                .iter()
                .map(|s| format!("\"{}\"", escape_string_literal(s)))
                .collect::<Vec<_>>()
                .join(", ");
            let _ = writeln!(out, "{ind}ComboBox {{");
            let _ = writeln!(out, "{ind}    model: [{items}];");
            let _ = writeln!(out, "{ind}}}");
        }
        WidgetKind::DatePicker => {
            let _ = writeln!(out, "{ind}LineEdit {{");
            let _ = writeln!(out, "{ind}    placeholder-text: \"YYYY-MM-DD\";");
            let _ = writeln!(out, "{ind}    text: \"{text}\";");
            let _ = writeln!(out, "{ind}}}");
        }
        WidgetKind::Label | WidgetKind::StatusBar => {
            let _ = writeln!(out, "{ind}Text {{ text: \"{text}\"; }}");
        }
        WidgetKind::Image => {
            let _ = writeln!(
                out,
                "{ind}Rectangle {{ height: 80px; border-width: 1px; Text {{ text: \"[Image] {text}\"; }} }}"
            );
        }
        WidgetKind::Separator => {
            let _ = writeln!(out, "{ind}Rectangle {{ height: 1px; background: #444; }}");
        }
        WidgetKind::Slider => {
            let max_v = widget.max_value.max(widget.min_value + 1.0);
            let _ = writeln!(out, "{ind}Slider {{");
            let _ = writeln!(out, "{ind}    minimum: {:.1};", widget.min_value);
            let _ = writeln!(out, "{ind}    maximum: {max_v:.1};");
            let _ = writeln!(out, "{ind}    value: {:.1};", widget.value);
            let _ = writeln!(out, "{ind}}}");
        }
        WidgetKind::ProgressBar => {
            let _ = writeln!(
                out,
                "{ind}ProgressIndicator {{ progress: {:.2}; }}",
                widget.normalized_value_ratio()
            );
        }
        WidgetKind::Card => {
            let _ = writeln!(out, "{ind}Rectangle {{");
            let _ = writeln!(
                out,
                "{ind}    border-width: 1px; border-radius: ThemeTokens.border-radius;"
            );
            let _ = writeln!(out, "{ind}    VerticalBox {{");
            if !widget.text.is_empty() {
                let _ = writeln!(
                    out,
                    "{ind}        Text {{ text: \"{text}\"; font-weight: 600; }}"
                );
            }
            for child in &widget.children {
                emit_widget_slint(out, child, depth + 2);
            }
            let _ = writeln!(out, "{ind}    }}");
            let _ = writeln!(out, "{ind}}}");
        }
        WidgetKind::Icon => {
            let icon_lbl = if widget.icon_name.is_empty() {
                text.as_str()
            } else {
                widget.icon_name.as_str()
            };
            let _ = writeln!(
                out,
                "{ind}Text {{ text: \"[{}]\"; }}",
                escape_string_literal(icon_lbl)
            );
        }
        WidgetKind::DataGrid => {
            let rows_str = widget
                .rows
                .iter()
                .map(|r| format!("{{ text: \"{}\" }}", escape_string_literal(&r.join(" | "))))
                .collect::<Vec<_>>()
                .join(", ");
            let _ = writeln!(out, "{ind}StandardListView {{");
            let _ = writeln!(out, "{ind}    model: [{rows_str}];");
            let _ = writeln!(out, "{ind}}}");
        }
        WidgetKind::Chart => {
            let summary: Vec<String> = widget
                .chart_series()
                .into_iter()
                .map(|(k, v)| format!("{k}:{v:.0}"))
                .collect();
            let _ = writeln!(
                out,
                "{ind}Rectangle {{ border-width: 1px; Text {{ text: \"{text} [{}]\"; }} }}",
                escape_string_literal(&summary.join(", "))
            );
        }
        WidgetKind::ListBox | WidgetKind::TreeView => {
            let items = widget
                .items
                .iter()
                .map(|s| format!("{{ text: \"{}\" }}", escape_string_literal(s)))
                .collect::<Vec<_>>()
                .join(", ");
            let _ = writeln!(out, "{ind}StandardListView {{");
            let _ = writeln!(out, "{ind}    model: [{items}];");
            let _ = writeln!(out, "{ind}}}");
        }
    }
}

fn render_rust_stub(comp_name: &str, callbacks: &BTreeSet<String>) -> String {
    let mut out = String::with_capacity(512);
    let _ = writeln!(out, "slint::include_modules!();");
    let _ = writeln!(out);
    let _ = writeln!(
        out,
        "pub fn run_{}() -> Result<(), slint::PlatformError> {{",
        to_snake_case(comp_name, "main_form")
    );
    let _ = writeln!(out, "    let ui = {comp_name}::new()?;");
    for cb in callbacks {
        let _ = writeln!(out, "    ui.on_{cb}(|| {{");
        let _ = writeln!(out, "        // TODO: Add event logic");
        let _ = writeln!(out, "    }});");
    }
    let _ = writeln!(out, "    ui.run()");
    let _ = writeln!(out, "}}");
    out
}
