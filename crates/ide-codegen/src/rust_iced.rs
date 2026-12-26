use crate::error::CodegenError;
use crate::util::{
    escape_string_literal, sanitize_ident, to_pascal_ident, to_snake_case, AUTO_GENERATED_HEADER,
};
use crate::{CodeGenerator, GeneratedFile, GeneratedFiles, UiDocument};
use ide_designer::{ModelFieldType, Orientation, WidgetKind, WidgetNode};
use std::collections::BTreeSet;
use std::fmt::Write as _;
use std::path::PathBuf;

/// Generates pure-Rust `iced` 0.13 (Elm Architecture) UI code from `.uidesign.json`:
/// - `src/<form_name>_ui.rs` (`designer_file` — always regenerated: `Message`, `State`, `Tokens`, `view()`)
/// - `src/<form_name>.rs` (`user_stub_file` — created only when absent: `update()` business logic)
pub struct RustIcedGenerator;

impl CodeGenerator for RustIcedGenerator {
    fn target_id(&self) -> &str {
        "rust_iced"
    }

    fn display_name(&self) -> &str {
        "Rust (Iced 0.13)"
    }

    fn generate(&self, doc: &UiDocument, form_name: &str) -> Result<GeneratedFiles, CodegenError> {
        let struct_name = to_pascal_ident(form_name, "MainForm");
        let file_stem = to_snake_case(form_name, "main_form");

        let mut messages: BTreeSet<(String, &'static str)> = BTreeSet::new();
        collect_iced_messages(&doc.root, &mut messages);

        let designer_code = render_designer_iced(doc, &struct_name, &messages);
        let stub_code = render_user_stub_iced(&struct_name, &file_stem, &messages);

        Ok(GeneratedFiles {
            designer_file: GeneratedFile {
                relative_path: PathBuf::from(format!("src/{file_stem}_ui.rs")),
                content: designer_code,
            },
            user_stub_file: GeneratedFile {
                relative_path: PathBuf::from(format!("src/{file_stem}.rs")),
                content: stub_code,
            },
        })
    }
}

fn rust_field_name(raw: &str) -> String {
    let base = sanitize_ident(raw, "widget").to_ascii_lowercase();
    match base.as_str() {
        "as" | "async" | "await" | "break" | "const" | "continue" | "crate" | "dyn" | "else"
        | "enum" | "extern" | "false" | "fn" | "for" | "if" | "impl" | "in" | "let" | "loop"
        | "match" | "mod" | "move" | "mut" | "pub" | "ref" | "return" | "self" | "Self"
        | "static" | "struct" | "super" | "trait" | "true" | "type" | "unsafe" | "use"
        | "where" | "while" => format!("{base}_field"),
        _ => base,
    }
}

fn msg_variant(raw: &str) -> String {
    to_pascal_ident(raw, "Action")
}

fn collect_iced_messages(node: &WidgetNode, messages: &mut BTreeSet<(String, &'static str)>) {
    match node.kind {
        WidgetKind::TextBox
        | WidgetKind::PasswordBox
        | WidgetKind::TextArea
        | WidgetKind::DatePicker => {
            messages.insert((format!("{}Changed", msg_variant(&node.id)), "String"));
        }
        WidgetKind::CheckBox
        | WidgetKind::RadioButton
        | WidgetKind::ToggleSwitch
        | WidgetKind::ToggleButton => {
            messages.insert((format!("{}Toggled", msg_variant(&node.id)), "bool"));
        }
        WidgetKind::Slider | WidgetKind::NumericUpDown => {
            messages.insert((format!("{}Changed", msg_variant(&node.id)), "f32"));
        }
        WidgetKind::ComboBox | WidgetKind::ListBox => {
            messages.insert((format!("{}Selected", msg_variant(&node.id)), "String"));
        }
        WidgetKind::Button | WidgetKind::LinkButton => {
            let name = node
                .events
                .get("on_click")
                .map(|h| msg_variant(h))
                .unwrap_or_else(|| format!("{}Pressed", msg_variant(&node.id)));
            messages.insert((name, ""));
        }
        _ => {}
    }
    if !node.navigate_to.trim().is_empty() {
        messages.insert(("Navigate".to_string(), "String"));
    }
    for child in &node.children {
        collect_iced_messages(child, messages);
    }
}

struct IcedField {
    name: String,
    ty: &'static str,
    default_expr: String,
}

fn collect_iced_fields(
    node: &WidgetNode,
    fields: &mut Vec<IcedField>,
    seen: &mut BTreeSet<String>,
) {
    let fname = rust_field_name(&node.id);
    if !seen.contains(&fname) {
        let field = match node.kind {
            WidgetKind::TextBox
            | WidgetKind::PasswordBox
            | WidgetKind::TextArea
            | WidgetKind::DatePicker => Some(IcedField {
                name: fname.clone(),
                ty: "String",
                default_expr: format!("\"{}\".to_string()", escape_string_literal(&node.text)),
            }),
            WidgetKind::CheckBox
            | WidgetKind::RadioButton
            | WidgetKind::ToggleSwitch
            | WidgetKind::ToggleButton => Some(IcedField {
                name: fname.clone(),
                ty: "bool",
                default_expr: node.checked.to_string(),
            }),
            WidgetKind::Slider | WidgetKind::NumericUpDown => Some(IcedField {
                name: fname.clone(),
                ty: "f32",
                default_expr: format!("{:.1}", node.value),
            }),
            WidgetKind::ComboBox | WidgetKind::ListBox => Some(IcedField {
                name: fname.clone(),
                ty: "Option<String>",
                default_expr: node
                    .items
                    .get(node.selected_index)
                    .map(|s| format!("Some(\"{}\".to_string())", escape_string_literal(s)))
                    .unwrap_or_else(|| "None".to_string()),
            }),
            _ => None,
        };
        if let Some(f) = field {
            seen.insert(fname);
            fields.push(f);
        }
    }
    for child in &node.children {
        collect_iced_fields(child, fields, seen);
    }
}

fn collect_validation_checks(
    node: &WidgetNode,
    out: &mut Vec<(String, String, bool, Option<usize>)>,
) {
    if (node.validation.required || node.validation.min_length.is_some())
        && matches!(
            node.kind,
            WidgetKind::TextBox
                | WidgetKind::PasswordBox
                | WidgetKind::TextArea
                | WidgetKind::DatePicker
        )
    {
        let fname = rust_field_name(&node.id);
        let msg = if node.validation.error_message.trim().is_empty() {
            format!("{} is required.", node.id)
        } else {
            node.validation.error_message.clone()
        };
        out.push((
            fname,
            msg,
            node.validation.required,
            node.validation.min_length,
        ));
    }
    for child in &node.children {
        collect_validation_checks(child, out);
    }
}

fn render_designer_iced(
    doc: &UiDocument,
    struct_name: &str,
    messages: &BTreeSet<(String, &'static str)>,
) -> String {
    let mut out = String::with_capacity(4096);
    let mut fields = Vec::new();
    let mut seen = BTreeSet::new();
    collect_iced_fields(&doc.root, &mut fields, &mut seen);
    let model_fields = doc.effective_model_fields();

    let _ = writeln!(out, "{AUTO_GENERATED_HEADER}");
    let _ = writeln!(out, "#![allow(dead_code, unused_variables, clippy::all)]");
    let _ = writeln!(out);
    let _ = writeln!(
        out,
        "use iced::widget::{{button, checkbox, column, container, horizontal_rule, pick_list, progress_bar, row, scrollable, slider, text, text_input, toggler}};"
    );
    let _ = writeln!(out, "use iced::{{Color, Element, Length}};");
    let _ = writeln!(out);

    // Design tokens
    let p = doc.tokens.primary_color;
    let s = doc.tokens.surface_color;
    let t = doc.tokens.text_color;
    let _ = writeln!(
        out,
        "/// Design tokens generated from Formix `.uidesign.json`."
    );
    let _ = writeln!(out, "pub struct {struct_name}Tokens;");
    let _ = writeln!(out, "impl {struct_name}Tokens {{");
    let _ = writeln!(
        out,
        "    pub const PRIMARY: Color = Color::from_rgb({:.3}, {:.3}, {:.3});",
        p[0] as f32 / 255.0,
        p[1] as f32 / 255.0,
        p[2] as f32 / 255.0
    );
    let _ = writeln!(
        out,
        "    pub const SURFACE: Color = Color::from_rgb({:.3}, {:.3}, {:.3});",
        s[0] as f32 / 255.0,
        s[1] as f32 / 255.0,
        s[2] as f32 / 255.0
    );
    let _ = writeln!(
        out,
        "    pub const TEXT: Color = Color::from_rgb({:.3}, {:.3}, {:.3});",
        t[0] as f32 / 255.0,
        t[1] as f32 / 255.0,
        t[2] as f32 / 255.0
    );
    let _ = writeln!(
        out,
        "    pub const BORDER_RADIUS: f32 = {:.1};",
        doc.tokens.border_radius
    );
    let _ = writeln!(out, "}}");
    let _ = writeln!(out);

    // Typed data model
    if !model_fields.is_empty() {
        let _ = writeln!(out, "#[derive(Debug, Clone, Default)]");
        let _ = writeln!(out, "pub struct {struct_name}Model {{");
        for f in &model_fields {
            let fname = rust_field_name(&f.name);
            let ty = match f.field_type {
                ModelFieldType::String => "String",
                ModelFieldType::Int => "i64",
                ModelFieldType::Float => "f64",
                ModelFieldType::Bool => "bool",
            };
            let _ = writeln!(out, "    pub {fname}: {ty},");
        }
        let _ = writeln!(out, "}}");
        let _ = writeln!(out);
    }

    // Elm Message enum
    let _ = writeln!(out, "#[derive(Debug, Clone)]");
    let _ = writeln!(out, "pub enum {struct_name}Message {{");
    for (variant, payload) in messages {
        if payload.is_empty() {
            let _ = writeln!(out, "    {variant},");
        } else {
            let _ = writeln!(out, "    {variant}({payload}),");
        }
    }
    let _ = writeln!(out, "    NoOp,");
    let _ = writeln!(out, "}}");
    let _ = writeln!(out);

    // State struct
    let _ = writeln!(out, "#[derive(Debug, Clone)]");
    let _ = writeln!(out, "pub struct {struct_name}State {{");
    for f in &fields {
        let _ = writeln!(out, "    pub {}: {},", f.name, f.ty);
    }
    let _ = writeln!(out, "}}");
    let _ = writeln!(out);

    let _ = writeln!(out, "impl Default for {struct_name}State {{");
    let _ = writeln!(out, "    fn default() -> Self {{");
    let _ = writeln!(out, "        Self {{");
    for f in &fields {
        let _ = writeln!(out, "            {}: {},", f.name, f.default_expr);
    }
    let _ = writeln!(out, "        }}");
    let _ = writeln!(out, "    }}");
    let _ = writeln!(out, "}}");
    let _ = writeln!(out);

    let mut checks = Vec::new();
    collect_validation_checks(&doc.root, &mut checks);
    let win_title = escape_string_literal(if doc.root.text.is_empty() {
        &doc.name
    } else {
        &doc.root.text
    });
    let _ = writeln!(out, "impl {struct_name}State {{");
    let _ = writeln!(
        out,
        "    pub const WINDOW_TITLE: &'static str = \"{win_title}\";"
    );
    let _ = writeln!(
        out,
        "    pub const WINDOW_SIZE: [f32; 2] = [{:.1}, {:.1}];",
        doc.root.width.max(320.0),
        doc.root.height.max(200.0)
    );
    let _ = writeln!(out);
    let _ = writeln!(out, "    pub fn validate(&self) -> Vec<String> {{");
    let _ = writeln!(out, "        let mut errors = Vec::new();");
    for (fname, msg, req, min_len) in &checks {
        let emsg = escape_string_literal(msg);
        if *req {
            let _ = writeln!(
                out,
                "        if self.{fname}.trim().is_empty() {{ errors.push(\"{emsg}\".to_string()); }}"
            );
        }
        if let Some(min) = min_len {
            let _ = writeln!(
                out,
                "        if self.{fname}.chars().count() < {min} {{ errors.push(\"{emsg}\".to_string()); }}"
            );
        }
    }
    let _ = writeln!(out, "        errors");
    let _ = writeln!(out, "    }}");
    let _ = writeln!(out);
    let _ = writeln!(
        out,
        "    pub fn view(&self) -> Element<'_, {struct_name}Message> {{"
    );
    let _ = writeln!(out, "        let content = column![");
    for child in &doc.root.children {
        emit_iced_widget(&mut out, child, struct_name, 3);
    }
    let _ = writeln!(
        out,
        "        ].spacing({:.0}).padding(16);",
        doc.tokens.spacing_unit.max(4.0)
    );
    let _ = writeln!(
        out,
        "        container(scrollable(content)).width(Length::Fill).height(Length::Fill).into()"
    );
    let _ = writeln!(out, "    }}");
    let _ = writeln!(out, "}}");

    out
}

fn emit_iced_widget(out: &mut String, widget: &WidgetNode, struct_name: &str, depth: usize) {
    if !widget.style.visible {
        return;
    }
    let ind = "    ".repeat(depth);
    let text_esc = escape_string_literal(&widget.text);
    let ph_esc = escape_string_literal(&widget.placeholder);
    let fname = rust_field_name(&widget.id);
    let mvar = msg_variant(&widget.id);

    match widget.kind {
        WidgetKind::Window | WidgetKind::Panel | WidgetKind::GroupBox | WidgetKind::Card => {
            let _ = writeln!(out, "{ind}container(column![");
            if !text_esc.is_empty()
                && matches!(widget.kind, WidgetKind::GroupBox | WidgetKind::Card)
            {
                let _ = writeln!(out, "{ind}    text(\"{text_esc}\").size(15),");
            }
            for child in &widget.children {
                emit_iced_widget(out, child, struct_name, depth + 1);
            }
            let _ = writeln!(out, "{ind}].spacing(8)).padding(10),");
        }
        WidgetKind::StackPanel => {
            let mac = match widget.layout_props.stack_panel.orientation {
                Orientation::Horizontal => "row!",
                Orientation::Vertical => "column!",
            };
            let _ = writeln!(out, "{ind}{mac}[");
            for child in &widget.children {
                emit_iced_widget(out, child, struct_name, depth + 1);
            }
            let _ = writeln!(
                out,
                "{ind}].spacing({:.0}),",
                widget.layout_props.stack_panel.spacing.max(4.0)
            );
        }
        WidgetKind::Grid => {
            let _ = writeln!(out, "{ind}column![");
            for child in &widget.children {
                emit_iced_widget(out, child, struct_name, depth + 1);
            }
            let _ = writeln!(out, "{ind}].spacing(8),");
        }
        WidgetKind::ScrollViewer => {
            let _ = writeln!(out, "{ind}scrollable(column![");
            for child in &widget.children {
                emit_iced_widget(out, child, struct_name, depth + 1);
            }
            let _ = writeln!(out, "{ind}].spacing(6)),");
        }
        WidgetKind::TabControl => {
            let _ = writeln!(out, "{ind}column![");
            let tabs = widget.items.join(" | ");
            let _ = writeln!(
                out,
                "{ind}    text(\"[Tabs: {}]\").size(13),",
                escape_string_literal(&tabs)
            );
            for child in &widget.children {
                emit_iced_widget(out, child, struct_name, depth + 1);
            }
            let _ = writeln!(out, "{ind}].spacing(6),");
        }
        WidgetKind::MenuBar | WidgetKind::ToolBar => {
            let _ = writeln!(out, "{ind}row![");
            for item in &widget.items {
                let _ = writeln!(
                    out,
                    "{ind}    button(text(\"{}\")).on_press({struct_name}Message::NoOp),",
                    escape_string_literal(item)
                );
            }
            let _ = writeln!(out, "{ind}].spacing(6),");
        }
        WidgetKind::Button | WidgetKind::LinkButton => {
            let press_expr = if !widget.navigate_to.trim().is_empty() {
                format!(
                    "{struct_name}Message::Navigate(\"{}\".to_string())",
                    escape_string_literal(widget.navigate_to.trim())
                )
            } else {
                let variant = widget
                    .events
                    .get("on_click")
                    .map(|h| msg_variant(h))
                    .unwrap_or_else(|| format!("{mvar}Pressed"));
                format!("{struct_name}Message::{variant}")
            };
            let _ = writeln!(
                out,
                "{ind}button(text(\"{text_esc}\")).on_press({press_expr}),"
            );
        }
        WidgetKind::ToggleButton | WidgetKind::CheckBox | WidgetKind::RadioButton => {
            let _ = writeln!(
                out,
                "{ind}checkbox(\"{text_esc}\", self.{fname}).on_toggle({struct_name}Message::{mvar}Toggled),"
            );
        }
        WidgetKind::ToggleSwitch => {
            let _ = writeln!(
                out,
                "{ind}toggler(self.{fname}).label(\"{text_esc}\").on_toggle({struct_name}Message::{mvar}Toggled),"
            );
        }
        WidgetKind::TextBox | WidgetKind::TextArea | WidgetKind::DatePicker => {
            let _ = writeln!(
                out,
                "{ind}text_input(\"{ph_esc}\", &self.{fname}).on_input({struct_name}Message::{mvar}Changed),"
            );
        }
        WidgetKind::PasswordBox => {
            let _ = writeln!(
                out,
                "{ind}text_input(\"{ph_esc}\", &self.{fname}).secure(true).on_input({struct_name}Message::{mvar}Changed),"
            );
        }
        WidgetKind::Slider | WidgetKind::NumericUpDown => {
            let min = widget.min_value;
            let max = widget.max_value.max(min + 1.0);
            let _ = writeln!(
                out,
                "{ind}slider({min:.1}..={max:.1}, self.{fname}, {struct_name}Message::{mvar}Changed),"
            );
        }
        WidgetKind::ProgressBar => {
            let pct = (widget.progress.clamp(0.0, 1.0) * 100.0).round();
            let _ = writeln!(out, "{ind}progress_bar(0.0..=100.0, {pct:.1}),");
        }
        WidgetKind::ComboBox | WidgetKind::ListBox => {
            let items_vec: Vec<String> = widget
                .items
                .iter()
                .map(|s| format!("\"{}\".to_string()", escape_string_literal(s)))
                .collect();
            let _ = writeln!(
                out,
                "{ind}pick_list(vec![{}], self.{fname}.clone(), {struct_name}Message::{mvar}Selected),",
                items_vec.join(", ")
            );
        }
        WidgetKind::Label | WidgetKind::StatusBar => {
            let _ = writeln!(
                out,
                "{ind}text(\"{text_esc}\").size({:.0}),",
                widget.style.font_size.max(11.0)
            );
        }
        WidgetKind::Image => {
            let _ = writeln!(out, "{ind}text(\"[Image: {text_esc}]\").size(13),");
        }
        WidgetKind::Icon => {
            let lbl = if widget.icon_name.is_empty() {
                text_esc.as_str()
            } else {
                widget.icon_name.as_str()
            };
            let _ = writeln!(
                out,
                "{ind}text(\"[{}]\").size(14),",
                escape_string_literal(lbl)
            );
        }
        WidgetKind::Separator => {
            let _ = writeln!(out, "{ind}horizontal_rule(1),");
        }
        WidgetKind::DataGrid => {
            let hdr = if widget.columns.is_empty() {
                "ID | Name | Status".to_string()
            } else {
                widget.columns.join(" | ")
            };
            let _ = writeln!(out, "{ind}column![");
            let _ = writeln!(
                out,
                "{ind}    text(\"{}\").size(13),",
                escape_string_literal(&hdr)
            );
            for row in &widget.rows {
                let _ = writeln!(
                    out,
                    "{ind}    text(\"{}\").size(12),",
                    escape_string_literal(&row.join(" | "))
                );
            }
            let _ = writeln!(out, "{ind}].spacing(4),");
        }
        WidgetKind::Chart => {
            let series: Vec<String> = widget
                .chart_series()
                .into_iter()
                .map(|(k, v)| format!("{k}:{v:.0}"))
                .collect();
            let _ = writeln!(
                out,
                "{ind}text(\"{text_esc} ({}) [{}]\").size(13),",
                widget.chart_kind.label(),
                escape_string_literal(&series.join(", "))
            );
        }
        WidgetKind::TreeView => {
            let _ = writeln!(out, "{ind}column![");
            let _ = writeln!(out, "{ind}    text(\"{text_esc}\").size(13),");
            for item in &widget.items {
                let _ = writeln!(
                    out,
                    "{ind}    text(\"  • {}\").size(12),",
                    escape_string_literal(item)
                );
            }
            let _ = writeln!(out, "{ind}].spacing(2),");
        }
    }
}

fn render_user_stub_iced(
    struct_name: &str,
    file_stem: &str,
    messages: &BTreeSet<(String, &'static str)>,
) -> String {
    let mut out = String::with_capacity(1024);
    let _ = writeln!(
        out,
        "use crate::{file_stem}_ui::{{{struct_name}Message, {struct_name}State}};"
    );
    let _ = writeln!(out, "use iced::Element;");
    let _ = writeln!(out);
    let _ = writeln!(out, "#[derive(Default)]");
    let _ = writeln!(out, "pub struct {struct_name} {{");
    let _ = writeln!(out, "    pub ui: {struct_name}State,");
    let _ = writeln!(out, "}}");
    let _ = writeln!(out);
    let _ = writeln!(out, "impl {struct_name} {{");
    let _ = writeln!(out, "    pub fn title(&self) -> String {{");
    let _ = writeln!(out, "        {struct_name}State::WINDOW_TITLE.to_string()");
    let _ = writeln!(out, "    }}");
    let _ = writeln!(out);
    let _ = writeln!(
        out,
        "    pub fn update(&mut self, message: {struct_name}Message) {{"
    );
    let _ = writeln!(out, "        match message {{");
    for (variant, payload) in messages {
        if payload.is_empty() {
            let _ = writeln!(out, "            {struct_name}Message::{variant} => {{");
            let _ = writeln!(out, "                // TODO: Add event logic");
            let _ = writeln!(out, "            }}");
        } else {
            let _ = writeln!(
                out,
                "            {struct_name}Message::{variant}(_val) => {{"
            );
            let _ = writeln!(out, "                // TODO: Handle state update");
            let _ = writeln!(out, "            }}");
        }
    }
    let _ = writeln!(out, "            {struct_name}Message::NoOp => {{}}");
    let _ = writeln!(out, "        }}");
    let _ = writeln!(out, "    }}");
    let _ = writeln!(out);
    let _ = writeln!(
        out,
        "    pub fn view(&self) -> Element<'_, {struct_name}Message> {{"
    );
    let _ = writeln!(out, "        self.ui.view()");
    let _ = writeln!(out, "    }}");
    let _ = writeln!(out, "}}");
    out
}
