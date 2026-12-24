use crate::error::CodegenError;
use crate::util::{
    escape_string_literal, sanitize_ident, to_pascal_ident, to_snake_case, AUTO_GENERATED_HEADER,
};
use crate::{CodeGenerator, GeneratedFile, GeneratedFiles, UiDocument};
use ide_designer::{Orientation, WidgetKind, WidgetNode};
use std::collections::BTreeSet;
use std::fmt::Write as _;
use std::path::PathBuf;

/// Generates pure-Rust `eframe`/`egui` code from the universal Formix JSON UI IR:
/// - `src/<form_name>_ui.rs` (`designer_file` — always regenerated)
/// - `src/<form_name>.rs` (`user_stub_file` — created only when absent)
pub struct RustEguiGenerator;

impl CodeGenerator for RustEguiGenerator {
    fn target_id(&self) -> &str {
        "rust_egui"
    }

    fn display_name(&self) -> &str {
        "Rust (egui / eframe)"
    }

    fn generate(&self, doc: &UiDocument, form_name: &str) -> Result<GeneratedFiles, CodegenError> {
        let struct_name = to_pascal_ident(form_name, "MainForm");
        let file_stem = to_snake_case(form_name, "main_form");

        let mut handlers: BTreeSet<String> = BTreeSet::new();
        collect_rust_handlers(&doc.root, &mut handlers);

        let designer_code = render_designer_rs(doc, &struct_name, &file_stem, &handlers);
        let stub_code = render_user_stub_rs(&struct_name, &file_stem, &handlers);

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

fn rust_method_name(raw: &str) -> String {
    let base = to_snake_case(raw, "on_event");
    escape_rust_keyword(&base)
}

fn rust_field_name(raw: &str) -> String {
    let base = sanitize_ident(raw, "widget").to_ascii_lowercase();
    escape_rust_keyword(&base)
}

fn escape_rust_keyword(name: &str) -> String {
    match name {
        "as" | "async" | "await" | "break" | "const" | "continue" | "crate" | "dyn" | "else"
        | "enum" | "extern" | "false" | "fn" | "for" | "if" | "impl" | "in" | "let" | "loop"
        | "match" | "mod" | "move" | "mut" | "pub" | "ref" | "return" | "self" | "Self"
        | "static" | "struct" | "super" | "trait" | "true" | "type" | "unsafe" | "use"
        | "where" | "while" => format!("{name}_field"),
        _ => name.to_string(),
    }
}

fn collect_rust_handlers(node: &WidgetNode, handlers: &mut BTreeSet<String>) {
    for handler in node.events.values() {
        let clean = rust_method_name(handler);
        if !clean.is_empty() {
            handlers.insert(clean);
        }
    }
    for child in &node.children {
        collect_rust_handlers(child, handlers);
    }
}

#[derive(Debug, Clone)]
struct StateField {
    name: String,
    ty: String,
    default_expr: String,
}

fn collect_state_fields(
    node: &WidgetNode,
    fields: &mut Vec<StateField>,
    seen: &mut BTreeSet<String>,
) {
    let id = rust_field_name(&node.id);
    let mut push_unique = |name: String, ty: &str, default_expr: String| {
        if seen.insert(name.clone()) {
            fields.push(StateField {
                name,
                ty: ty.to_string(),
                default_expr,
            });
        }
    };

    match node.kind {
        WidgetKind::TextBox | WidgetKind::TextArea | WidgetKind::PasswordBox => {
            push_unique(
                id,
                "String",
                format!("\"{}\".to_string()", escape_string_literal(&node.text)),
            );
        }
        WidgetKind::DatePicker => {
            let init = if node.text.trim().is_empty() {
                "2026-01-01"
            } else {
                node.text.as_str()
            };
            push_unique(
                id,
                "String",
                format!("\"{}\".to_string()", escape_string_literal(init)),
            );
        }
        WidgetKind::CheckBox
        | WidgetKind::RadioButton
        | WidgetKind::ToggleButton
        | WidgetKind::ToggleSwitch => {
            push_unique(id, "bool", node.checked.to_string());
        }
        WidgetKind::Slider | WidgetKind::NumericUpDown => {
            let max_v = node.max_value.max(node.min_value + 1.0);
            let val = node.value.clamp(node.min_value, max_v);
            push_unique(id, "f64", format!("{val:.2}"));
        }
        WidgetKind::ProgressBar => {
            let max_v = node.max_value.max(node.min_value + 1.0);
            let frac = ((node.value - node.min_value) / (max_v - node.min_value)).clamp(0.0, 1.0);
            push_unique(id, "f32", format!("{frac:.3}"));
        }
        WidgetKind::ComboBox | WidgetKind::ListBox | WidgetKind::TreeView => {
            let items = if node.items.is_empty() {
                vec!["Item 1".to_string(), "Item 2".to_string()]
            } else {
                node.items.clone()
            };
            let items_expr = items
                .iter()
                .map(|item| format!("\"{}\".to_string()", escape_string_literal(item)))
                .collect::<Vec<_>>()
                .join(", ");
            push_unique(
                format!("{id}_items"),
                "Vec<String>",
                format!("vec![{items_expr}]"),
            );
            push_unique(format!("{id}_selected"), "usize", "0".to_string());
        }
        WidgetKind::TabControl => {
            let items = if node.items.is_empty() {
                vec!["Tab 1".to_string(), "Tab 2".to_string()]
            } else {
                node.items.clone()
            };
            let items_expr = items
                .iter()
                .map(|item| format!("\"{}\".to_string()", escape_string_literal(item)))
                .collect::<Vec<_>>()
                .join(", ");
            push_unique(
                format!("{id}_tabs"),
                "Vec<String>",
                format!("vec![{items_expr}]"),
            );
            push_unique(format!("{id}_active_tab"), "usize", "0".to_string());
        }
        _ => {}
    }

    for child in &node.children {
        collect_state_fields(child, fields, seen);
    }
}

fn render_designer_rs(
    doc: &UiDocument,
    struct_name: &str,
    file_stem: &str,
    handlers: &BTreeSet<String>,
) -> String {
    let mut out = String::with_capacity(4096);
    let mut fields = Vec::new();
    let mut seen = BTreeSet::new();
    for child in &doc.root.children {
        collect_state_fields(child, &mut fields, &mut seen);
    }

    let title = if doc.root.text.trim().is_empty() {
        struct_name
    } else {
        doc.root.text.as_str()
    };
    let width = doc.root.width.max(240.0);
    let height = doc.root.height.max(160.0);

    let _ = writeln!(out, "{AUTO_GENERATED_HEADER}");
    let _ = writeln!(out, "#![allow(dead_code, unused_variables, clippy::all)]");
    let _ = writeln!(out);
    let _ = writeln!(out, "use eframe::egui;");
    let _ = writeln!(out);

    // State struct
    let _ = writeln!(out, "/// Auto-generated UI state for `{struct_name}`.");
    let _ = writeln!(out, "#[derive(Debug, Clone)]");
    let _ = writeln!(out, "pub struct {struct_name}State {{");
    for field in &fields {
        let _ = writeln!(out, "    pub {}: {},", field.name, field.ty);
    }
    let _ = writeln!(out, "}}");
    let _ = writeln!(out);

    let _ = writeln!(out, "impl {struct_name}State {{");
    let _ = writeln!(
        out,
        "    pub const WINDOW_TITLE: &'static str = \"{}\";",
        escape_string_literal(title)
    );
    let _ = writeln!(
        out,
        "    pub const WINDOW_SIZE: [f32; 2] = [{width:.1}, {height:.1}];"
    );
    let _ = writeln!(
        out,
        "    pub const TOKEN_PRIMARY_RGB: [u8; 3] = [{}, {}, {}];",
        doc.tokens.primary_color[0], doc.tokens.primary_color[1], doc.tokens.primary_color[2]
    );
    let _ = writeln!(
        out,
        "    pub const TOKEN_BORDER_RADIUS: f32 = {:.1};",
        doc.tokens.border_radius
    );

    let mut descendants = Vec::new();
    crate::util::collect_descendants(&doc.root, &mut descendants);
    let validated: Vec<&&WidgetNode> = descendants
        .iter()
        .filter(|w| !w.validation.is_empty())
        .collect();
    let _ = writeln!(out, "    pub fn validate(&self) -> Vec<String> {{");
    let _ = writeln!(out, "        let mut errors = Vec::new();");
    for w in &validated {
        if matches!(
            w.kind,
            WidgetKind::TextBox
                | WidgetKind::TextArea
                | WidgetKind::PasswordBox
                | WidgetKind::DatePicker
        ) {
            let fname = rust_field_name(&w.id);
            if w.validation.required {
                let msg = if w.validation.error_message.is_empty() {
                    format!("{} is required.", escape_string_literal(&w.id))
                } else {
                    escape_string_literal(&w.validation.error_message)
                };
                let _ = writeln!(
                    out,
                    "        if self.{fname}.trim().is_empty() {{ errors.push(\"{msg}\".to_string()); }}"
                );
            }
            if let Some(min) = w.validation.min_length {
                let label = escape_string_literal(&w.id);
                let _ = writeln!(
                    out,
                    "        if self.{fname}.trim().chars().count() < {min} {{ errors.push(\"{label} must be at least {min} characters.\".to_string()); }}"
                );
            }
        }
    }
    let _ = writeln!(out, "        errors");
    let _ = writeln!(out, "    }}");
    let _ = writeln!(out, "}}");
    let _ = writeln!(out);

    let model_fields = doc.effective_model_fields();
    if !model_fields.is_empty() {
        let _ = writeln!(
            out,
            "/// Typed data model generated from Formix `model_fields` / `bind_field`."
        );
        let _ = writeln!(out, "#[derive(Debug, Clone, Default)]");
        let _ = writeln!(out, "pub struct {struct_name}Model {{");
        for f in &model_fields {
            let fname = rust_field_name(&f.name);
            let ty = match f.field_type {
                ide_designer::ModelFieldType::String => "String",
                ide_designer::ModelFieldType::Int => "i64",
                ide_designer::ModelFieldType::Float => "f32",
                ide_designer::ModelFieldType::Bool => "bool",
            };
            let _ = writeln!(out, "    pub {fname}: {ty},");
        }
        let _ = writeln!(out, "}}");
        let _ = writeln!(out);
    }

    let _ = writeln!(out, "impl Default for {struct_name}State {{");
    let _ = writeln!(out, "    fn default() -> Self {{");
    let _ = writeln!(out, "        Self {{");
    for field in &fields {
        let _ = writeln!(out, "            {}: {},", field.name, field.default_expr);
    }
    let _ = writeln!(out, "        }}");
    let _ = writeln!(out, "    }}");
    let _ = writeln!(out, "}}");
    let _ = writeln!(out);

    // Handler trait
    let _ = writeln!(
        out,
        "/// Event handler trait implemented by user logic in `src/{file_stem}.rs`."
    );
    let _ = writeln!(out, "pub trait {struct_name}Handlers {{");
    let _ = writeln!(out, "    fn state(&mut self) -> &mut {struct_name}State;");
    for handler in handlers {
        let _ = writeln!(out, "    fn {handler}(&mut self) {{}}");
    }
    let _ = writeln!(out, "}}");
    let _ = writeln!(out);

    // Render entry point
    let _ = writeln!(
        out,
        "/// Renders the visual form designed in Formix (`{}.uidesign.json`).",
        struct_name
    );
    let _ = writeln!(
        out,
        "pub fn render_{file_stem}<H: {struct_name}Handlers>(ui: &mut egui::Ui, form: &mut H) {{"
    );
    let _ = writeln!(out, "    ui.vertical(|ui| {{");
    let _ = writeln!(
        out,
        "        ui.spacing_mut().item_spacing = egui::vec2(8.0, 8.0);"
    );
    for child in &doc.root.children {
        emit_widget_rs(&mut out, child, 2);
    }
    let _ = writeln!(out, "    }});");
    let _ = writeln!(out, "}}");
    let _ = writeln!(out);

    // Small helper for ToggleSwitch rendering
    let _ = writeln!(
        out,
        "fn render_toggle_switch(ui: &mut egui::Ui, on: &mut bool, label: &str) -> egui::Response {{"
    );
    let _ = writeln!(out, "    ui.horizontal(|ui| {{");
    let _ = writeln!(out, "        let desired = egui::vec2(36.0, 20.0);");
    let _ = writeln!(
        out,
        "        let (rect, mut resp) = ui.allocate_exact_size(desired, egui::Sense::click());"
    );
    let _ = writeln!(out, "        if resp.clicked() {{");
    let _ = writeln!(out, "            *on = !*on;");
    let _ = writeln!(out, "            resp.mark_changed();");
    let _ = writeln!(out, "        }}");
    let _ = writeln!(out, "        if ui.is_rect_visible(rect) {{");
    let _ = writeln!(
        out,
        "            let bg = if *on {{ egui::Color32::from_rgb(56, 139, 253) }} else {{ egui::Color32::from_gray(90) }};"
    );
    let _ = writeln!(out, "            let radius = rect.height() * 0.5;");
    let _ = writeln!(
        out,
        "            ui.painter().rect_filled(rect, egui::CornerRadius::same(radius as u8), bg);"
    );
    let _ = writeln!(
        out,
        "            let knob_x = if *on {{ rect.right() - radius }} else {{ rect.left() + radius }};"
    );
    let _ = writeln!(
        out,
        "            ui.painter().circle_filled(egui::pos2(knob_x, rect.center().y), radius - 2.5, egui::Color32::WHITE);"
    );
    let _ = writeln!(out, "        }}");
    let _ = writeln!(out, "        if !label.is_empty() {{ ui.label(label); }}");
    let _ = writeln!(out, "        resp");
    let _ = writeln!(out, "    }}).inner");
    let _ = writeln!(out, "}}");

    out
}

fn emit_widget_rs(out: &mut String, widget: &WidgetNode, depth: usize) {
    if !widget.style.visible {
        return;
    }
    let ind = "    ".repeat(depth);
    let id = rust_field_name(&widget.id);
    let text = escape_string_literal(&widget.text);
    let placeholder = escape_string_literal(&widget.placeholder);
    let w = widget.width.max(24.0);
    let h = widget.height.max(18.0);
    let font_size = widget.style.font_size.max(9.0);

    let needs_disabled_wrapper = !widget.style.enabled;
    if needs_disabled_wrapper {
        let _ = writeln!(out, "{ind}ui.add_enabled_ui(false, |ui| {{");
    }
    let inner_depth = if needs_disabled_wrapper {
        depth + 1
    } else {
        depth
    };
    let ind2 = "    ".repeat(inner_depth);

    match widget.kind {
        WidgetKind::Window | WidgetKind::Panel => {
            let _ = writeln!(out, "{ind2}egui::Frame::group(ui.style()).show(ui, |ui| {{");
            let _ = writeln!(
                out,
                "{ind2}    ui.set_min_size(egui::vec2({w:.1}, {h:.1}));"
            );
            for child in &widget.children {
                emit_widget_rs(out, child, inner_depth + 1);
            }
            let _ = writeln!(out, "{ind2}}});");
        }
        WidgetKind::StackPanel => {
            let method = match widget.layout_props.stack_panel.orientation {
                Orientation::Horizontal => "horizontal",
                Orientation::Vertical => "vertical",
            };
            let _ = writeln!(out, "{ind2}ui.{method}(|ui| {{");
            let spacing = widget.layout_props.stack_panel.spacing.max(0.0);
            let _ = writeln!(
                out,
                "{ind2}    ui.spacing_mut().item_spacing = egui::vec2({spacing:.1}, {spacing:.1});"
            );
            for child in &widget.children {
                emit_widget_rs(out, child, inner_depth + 1);
            }
            let _ = writeln!(out, "{ind2}}});");
        }
        WidgetKind::Grid => {
            let cols = widget.layout_props.grid.columns.len().max(1);
            let spacing = widget.layout_props.stack_panel.spacing.max(4.0);
            let _ = writeln!(
                out,
                "{ind2}egui::Grid::new(\"{}\").spacing(egui::vec2({spacing:.1}, {spacing:.1})).show(ui, |ui| {{",
                escape_string_literal(&widget.id)
            );
            for (idx, child) in widget.children.iter().enumerate() {
                emit_widget_rs(out, child, inner_depth + 1);
                if (idx + 1) % cols == 0 {
                    let _ = writeln!(out, "{ind2}    ui.end_row();");
                }
            }
            if !widget.children.len().is_multiple_of(cols) {
                let _ = writeln!(out, "{ind2}    ui.end_row();");
            }
            let _ = writeln!(out, "{ind2}}});");
        }
        WidgetKind::GroupBox => {
            let _ = writeln!(out, "{ind2}egui::Frame::group(ui.style()).show(ui, |ui| {{");
            let _ = writeln!(
                out,
                "{ind2}    ui.label(egui::RichText::new(\"{text}\").strong().size({font_size:.1}));"
            );
            let _ = writeln!(out, "{ind2}    ui.separator();");
            for child in &widget.children {
                emit_widget_rs(out, child, inner_depth + 1);
            }
            let _ = writeln!(out, "{ind2}}});");
        }
        WidgetKind::ScrollViewer => {
            let _ = writeln!(
                out,
                "{ind2}egui::ScrollArea::both().id_salt(\"{}\").max_height({h:.1}).show(ui, |ui| {{",
                escape_string_literal(&widget.id)
            );
            for child in &widget.children {
                emit_widget_rs(out, child, inner_depth + 1);
            }
            let _ = writeln!(out, "{ind2}}});");
        }
        WidgetKind::TabControl => {
            let _ = writeln!(out, "{ind2}ui.horizontal(|ui| {{");
            let _ = writeln!(out, "{ind2}    let s = form.state();");
            let _ = writeln!(
                out,
                "{ind2}    for (idx, tab) in s.{id}_tabs.iter().enumerate() {{"
            );
            let _ = writeln!(
                out,
                "{ind2}        ui.selectable_value(&mut s.{id}_active_tab, idx, tab);"
            );
            let _ = writeln!(out, "{ind2}    }}");
            let _ = writeln!(out, "{ind2}}});");
            let _ = writeln!(out, "{ind2}egui::Frame::group(ui.style()).show(ui, |ui| {{");
            for child in &widget.children {
                emit_widget_rs(out, child, inner_depth + 1);
            }
            let _ = writeln!(out, "{ind2}}});");
        }
        WidgetKind::Button => {
            let _ = writeln!(
                out,
                "{ind2}if ui.add_sized(egui::vec2({w:.1}, {h:.1}), egui::Button::new(egui::RichText::new(\"{text}\").size({font_size:.1}))).clicked() {{"
            );
            if let Some(handler) = widget.events.get("on_click") {
                let _ = writeln!(out, "{ind2}    form.{}();", rust_method_name(handler));
            }
            let _ = writeln!(out, "{ind2}}}");
        }
        WidgetKind::ToggleButton => {
            let _ = writeln!(out, "{ind2}let mut toggled = false;");
            let _ = writeln!(out, "{ind2}{{");
            let _ = writeln!(out, "{ind2}    let checked = form.state().{id};");
            let _ = writeln!(
                out,
                "{ind2}    if ui.add_sized(egui::vec2({w:.1}, {h:.1}), egui::Button::new(\"{text}\").selected(checked)).clicked() {{"
            );
            let _ = writeln!(out, "{ind2}        form.state().{id} = !checked;");
            let _ = writeln!(out, "{ind2}        toggled = true;");
            let _ = writeln!(out, "{ind2}    }}");
            let _ = writeln!(out, "{ind2}}}");
            let handler = widget
                .events
                .get("on_checked_changed")
                .or_else(|| widget.events.get("on_click"));
            if let Some(handler) = handler {
                let _ = writeln!(
                    out,
                    "{ind2}if toggled {{ form.{}(); }}",
                    rust_method_name(handler)
                );
            }
        }
        WidgetKind::LinkButton => {
            let _ = writeln!(
                out,
                "{ind2}if ui.link(egui::RichText::new(\"{text}\").size({font_size:.1})).clicked() {{"
            );
            if let Some(handler) = widget.events.get("on_click") {
                let _ = writeln!(out, "{ind2}    form.{}();", rust_method_name(handler));
            }
            let _ = writeln!(out, "{ind2}}}");
        }
        WidgetKind::TextBox => {
            let _ = writeln!(
                out,
                "{ind2}if ui.add_sized(egui::vec2({w:.1}, {h:.1}), egui::TextEdit::singleline(&mut form.state().{id}).hint_text(\"{placeholder}\")).changed() {{"
            );
            if let Some(handler) = widget.events.get("on_text_changed") {
                let _ = writeln!(out, "{ind2}    form.{}();", rust_method_name(handler));
            }
            let _ = writeln!(out, "{ind2}}}");
        }
        WidgetKind::TextArea => {
            let _ = writeln!(
                out,
                "{ind2}if ui.add_sized(egui::vec2({w:.1}, {h:.1}), egui::TextEdit::multiline(&mut form.state().{id}).hint_text(\"{placeholder}\")).changed() {{"
            );
            if let Some(handler) = widget.events.get("on_text_changed") {
                let _ = writeln!(out, "{ind2}    form.{}();", rust_method_name(handler));
            }
            let _ = writeln!(out, "{ind2}}}");
        }
        WidgetKind::PasswordBox => {
            let _ = writeln!(
                out,
                "{ind2}if ui.add_sized(egui::vec2({w:.1}, {h:.1}), egui::TextEdit::singleline(&mut form.state().{id}).password(true).hint_text(\"{placeholder}\")).changed() {{"
            );
            if let Some(handler) = widget.events.get("on_text_changed") {
                let _ = writeln!(out, "{ind2}    form.{}();", rust_method_name(handler));
            }
            let _ = writeln!(out, "{ind2}}}");
        }
        WidgetKind::NumericUpDown => {
            let max_v = widget.max_value.max(widget.min_value + 1.0);
            let _ = writeln!(
                out,
                "{ind2}if ui.add(egui::DragValue::new(&mut form.state().{id}).range({:.1}..={:.1})).changed() {{",
                widget.min_value, max_v
            );
            if let Some(handler) = widget.events.get("on_value_changed") {
                let _ = writeln!(out, "{ind2}    form.{}();", rust_method_name(handler));
            }
            let _ = writeln!(out, "{ind2}}}");
        }
        WidgetKind::CheckBox => {
            let _ = writeln!(
                out,
                "{ind2}if ui.checkbox(&mut form.state().{id}, \"{text}\").changed() {{"
            );
            if let Some(handler) = widget.events.get("on_checked_changed") {
                let _ = writeln!(out, "{ind2}    form.{}();", rust_method_name(handler));
            }
            let _ = writeln!(out, "{ind2}}}");
        }
        WidgetKind::RadioButton => {
            let _ = writeln!(out, "{ind2}let mut radio_changed = false;");
            let _ = writeln!(out, "{ind2}{{");
            let _ = writeln!(out, "{ind2}    let val = &mut form.state().{id};");
            let _ = writeln!(out, "{ind2}    if ui.radio(*val, \"{text}\").clicked() {{");
            let _ = writeln!(out, "{ind2}        *val = !*val;");
            let _ = writeln!(out, "{ind2}        radio_changed = true;");
            let _ = writeln!(out, "{ind2}    }}");
            let _ = writeln!(out, "{ind2}}}");
            if let Some(handler) = widget.events.get("on_checked_changed") {
                let _ = writeln!(
                    out,
                    "{ind2}if radio_changed {{ form.{}(); }}",
                    rust_method_name(handler)
                );
            }
        }
        WidgetKind::ToggleSwitch => {
            let _ = writeln!(
                out,
                "{ind2}if render_toggle_switch(ui, &mut form.state().{id}, \"{text}\").changed() {{"
            );
            if let Some(handler) = widget.events.get("on_checked_changed") {
                let _ = writeln!(out, "{ind2}    form.{}();", rust_method_name(handler));
            }
            let _ = writeln!(out, "{ind2}}}");
        }
        WidgetKind::ComboBox => {
            let _ = writeln!(out, "{ind2}let mut combo_changed = false;");
            let _ = writeln!(out, "{ind2}{{");
            let _ = writeln!(out, "{ind2}    let s = form.state();");
            let _ = writeln!(
                out,
                "{ind2}    let current = s.{id}_items.get(s.{id}_selected).cloned().unwrap_or_default();"
            );
            let _ = writeln!(
                out,
                "{ind2}    egui::ComboBox::from_id_salt(\"{}\").width({w:.1}).selected_text(current).show_ui(ui, |ui| {{",
                escape_string_literal(&widget.id)
            );
            let _ = writeln!(
                out,
                "{ind2}        for (idx, item) in s.{id}_items.iter().enumerate() {{"
            );
            let _ = writeln!(
                out,
                "{ind2}            if ui.selectable_value(&mut s.{id}_selected, idx, item).changed() {{"
            );
            let _ = writeln!(out, "{ind2}                combo_changed = true;");
            let _ = writeln!(out, "{ind2}            }}");
            let _ = writeln!(out, "{ind2}        }}");
            let _ = writeln!(out, "{ind2}    }});");
            let _ = writeln!(out, "{ind2}}}");
            if let Some(handler) = widget.events.get("on_selection_changed") {
                let _ = writeln!(
                    out,
                    "{ind2}if combo_changed {{ form.{}(); }}",
                    rust_method_name(handler)
                );
            }
        }
        WidgetKind::DatePicker => {
            let _ = writeln!(
                out,
                "{ind2}if ui.add_sized(egui::vec2({w:.1}, {h:.1}), egui::TextEdit::singleline(&mut form.state().{id}).hint_text(\"YYYY-MM-DD\")).changed() {{"
            );
            let handler = widget
                .events
                .get("on_date_changed")
                .or_else(|| widget.events.get("on_text_changed"));
            if let Some(handler) = handler {
                let _ = writeln!(out, "{ind2}    form.{}();", rust_method_name(handler));
            }
            let _ = writeln!(out, "{ind2}}}");
        }
        WidgetKind::Label => {
            let _ = writeln!(
                out,
                "{ind2}ui.label(egui::RichText::new(\"{text}\").size({font_size:.1}));"
            );
        }
        WidgetKind::Image => {
            let _ = writeln!(out, "{ind2}egui::Frame::group(ui.style()).show(ui, |ui| {{");
            let _ = writeln!(
                out,
                "{ind2}    ui.set_min_size(egui::vec2({w:.1}, {h:.1}));"
            );
            let _ = writeln!(
                out,
                "{ind2}    ui.centered_and_justified(|ui| {{ ui.label(\"[Image] {text}\"); }});"
            );
            let _ = writeln!(out, "{ind2}}});");
        }
        WidgetKind::Separator => {
            let _ = writeln!(out, "{ind2}ui.separator();");
        }
        WidgetKind::Slider => {
            let max_v = widget.max_value.max(widget.min_value + 1.0);
            let _ = writeln!(
                out,
                "{ind2}if ui.add(egui::Slider::new(&mut form.state().{id}, {:.1}..={:.1})).changed() {{",
                widget.min_value, max_v
            );
            if let Some(handler) = widget.events.get("on_value_changed") {
                let _ = writeln!(out, "{ind2}    form.{}();", rust_method_name(handler));
            }
            let _ = writeln!(out, "{ind2}}}");
        }
        WidgetKind::ProgressBar => {
            let _ = writeln!(
                out,
                "{ind2}ui.add_sized(egui::vec2({w:.1}, {h:.1}), egui::ProgressBar::new(form.state().{id}).show_percentage());"
            );
        }
        WidgetKind::ListBox => {
            let _ = writeln!(out, "{ind2}let mut list_changed = false;");
            let _ = writeln!(out, "{ind2}egui::Frame::group(ui.style()).show(ui, |ui| {{");
            let _ = writeln!(
                out,
                "{ind2}    egui::ScrollArea::vertical().id_salt(\"{}\").max_height({h:.1}).show(ui, |ui| {{",
                escape_string_literal(&widget.id)
            );
            let _ = writeln!(out, "{ind2}        let s = form.state();");
            let _ = writeln!(
                out,
                "{ind2}        for (idx, item) in s.{id}_items.iter().enumerate() {{"
            );
            let _ = writeln!(
                out,
                "{ind2}            if ui.selectable_value(&mut s.{id}_selected, idx, item).changed() {{"
            );
            let _ = writeln!(out, "{ind2}                list_changed = true;");
            let _ = writeln!(out, "{ind2}            }}");
            let _ = writeln!(out, "{ind2}        }}");
            let _ = writeln!(out, "{ind2}    }});");
            let _ = writeln!(out, "{ind2}}});");
            if let Some(handler) = widget.events.get("on_selection_changed") {
                let _ = writeln!(
                    out,
                    "{ind2}if list_changed {{ form.{}(); }}",
                    rust_method_name(handler)
                );
            }
        }
        WidgetKind::TreeView => {
            let _ = writeln!(out, "{ind2}let mut tree_changed = false;");
            let _ = writeln!(out, "{ind2}egui::Frame::group(ui.style()).show(ui, |ui| {{");
            let _ = writeln!(
                out,
                "{ind2}    egui::ScrollArea::vertical().id_salt(\"{}\").max_height({h:.1}).show(ui, |ui| {{",
                escape_string_literal(&widget.id)
            );
            let _ = writeln!(out, "{ind2}        let s = form.state();");
            let _ = writeln!(
                out,
                "{ind2}        egui::CollapsingHeader::new(\"{text}\").default_open(true).show(ui, |ui| {{"
            );
            let _ = writeln!(
                out,
                "{ind2}            for (idx, item) in s.{id}_items.iter().enumerate() {{"
            );
            let _ = writeln!(
                out,
                "{ind2}                if ui.selectable_value(&mut s.{id}_selected, idx, item).changed() {{"
            );
            let _ = writeln!(out, "{ind2}                    tree_changed = true;");
            let _ = writeln!(out, "{ind2}                }}");
            let _ = writeln!(out, "{ind2}            }}");
            let _ = writeln!(out, "{ind2}        }});");
            let _ = writeln!(out, "{ind2}    }});");
            let _ = writeln!(out, "{ind2}}});");
            if let Some(handler) = widget.events.get("on_selection_changed") {
                let _ = writeln!(
                    out,
                    "{ind2}if tree_changed {{ form.{}(); }}",
                    rust_method_name(handler)
                );
            }
        }
        WidgetKind::Card => {
            let _ = writeln!(out, "{ind2}egui::Frame::group(ui.style()).show(ui, |ui| {{");
            if !widget.text.is_empty() {
                let _ = writeln!(out, "{ind2}    ui.strong(\"{text}\");");
            }
            for child in &widget.children {
                emit_widget_rs(out, child, depth + 1);
            }
            let _ = writeln!(out, "{ind2}}});");
        }
        WidgetKind::Icon => {
            let icon_lbl = if widget.icon_name.is_empty() {
                text.as_str()
            } else {
                widget.icon_name.as_str()
            };
            let _ = writeln!(
                out,
                "{ind2}ui.label(egui::RichText::new(\"[{}]\").strong());",
                escape_string_literal(icon_lbl)
            );
        }
        WidgetKind::DataGrid => {
            let cols = if widget.columns.is_empty() {
                vec!["ID".to_string(), "Name".to_string(), "Status".to_string()]
            } else {
                widget.columns.clone()
            };
            let _ = writeln!(out, "{ind2}egui::Frame::group(ui.style()).show(ui, |ui| {{");
            let _ = writeln!(
                out,
                "{ind2}    egui::Grid::new(\"{}\").striped(true).show(ui, |ui| {{",
                escape_string_literal(&widget.id)
            );
            for col in &cols {
                let _ = writeln!(
                    out,
                    "{ind2}        ui.strong(\"{}\");",
                    escape_string_literal(col)
                );
            }
            let _ = writeln!(out, "{ind2}        ui.end_row();");
            for row in &widget.rows {
                for cell in row.iter().take(cols.len()) {
                    let _ = writeln!(
                        out,
                        "{ind2}        ui.label(\"{}\");",
                        escape_string_literal(cell)
                    );
                }
                let _ = writeln!(out, "{ind2}        ui.end_row();");
            }
            let _ = writeln!(out, "{ind2}    }});");
            let _ = writeln!(out, "{ind2}}});");
        }
        WidgetKind::Chart => {
            let series = widget.chart_series();
            let max_v = series.iter().map(|(_, v)| *v).fold(1.0_f32, f32::max);
            let _ = writeln!(out, "{ind2}egui::Frame::group(ui.style()).show(ui, |ui| {{");
            let _ = writeln!(
                out,
                "{ind2}    ui.strong(\"{text} ({})\");",
                widget.chart_kind.label()
            );
            for (lbl, val) in &series {
                let frac = (val / max_v).clamp(0.0, 1.0);
                let _ = writeln!(out, "{ind2}    ui.horizontal(|ui| {{");
                let _ = writeln!(
                    out,
                    "{ind2}        ui.label(\"{}\");",
                    escape_string_literal(lbl)
                );
                let _ = writeln!(
                    out,
                    "{ind2}        ui.add(egui::ProgressBar::new({frac:.2}).text(\"{val:.0}\"));"
                );
                let _ = writeln!(out, "{ind2}    }});");
            }
            let _ = writeln!(out, "{ind2}}});");
        }
        WidgetKind::StatusBar => {
            let _ = writeln!(out, "{ind2}egui::Frame::group(ui.style()).show(ui, |ui| {{");
            let _ = writeln!(
                out,
                "{ind2}    ui.horizontal(|ui| {{ ui.label(egui::RichText::new(\"{text}\").small()); }});"
            );
            let _ = writeln!(out, "{ind2}}});");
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
            let _ = writeln!(out, "{ind2}egui::Frame::group(ui.style()).show(ui, |ui| {{");
            let _ = writeln!(out, "{ind2}    ui.horizontal(|ui| {{");
            for item in items {
                let esc = escape_string_literal(&item);
                let _ = writeln!(out, "{ind2}        if ui.button(\"{esc}\").clicked() {{");
                if let Some(handler) = widget.events.get("on_click") {
                    let _ = writeln!(
                        out,
                        "{ind2}            form.{}();",
                        rust_method_name(handler)
                    );
                }
                let _ = writeln!(out, "{ind2}        }}");
            }
            let _ = writeln!(out, "{ind2}    }});");
            let _ = writeln!(out, "{ind2}}});");
        }
    }

    if needs_disabled_wrapper {
        let _ = writeln!(out, "{ind}}});");
    }
}

fn render_user_stub_rs(struct_name: &str, file_stem: &str, handlers: &BTreeSet<String>) -> String {
    let mut out = String::with_capacity(768);
    let _ = writeln!(out, "use eframe::egui;");
    let _ = writeln!(
        out,
        "use crate::{file_stem}_ui::{{render_{file_stem}, {struct_name}Handlers, {struct_name}State}};"
    );
    let _ = writeln!(out);
    let _ = writeln!(out, "#[derive(Default)]");
    let _ = writeln!(out, "pub struct {struct_name} {{");
    let _ = writeln!(out, "    pub state: {struct_name}State,");
    let _ = writeln!(out, "}}");
    let _ = writeln!(out);
    let _ = writeln!(out, "impl {struct_name}Handlers for {struct_name} {{");
    let _ = writeln!(out, "    fn state(&mut self) -> &mut {struct_name}State {{");
    let _ = writeln!(out, "        &mut self.state");
    let _ = writeln!(out, "    }}");
    for handler in handlers {
        let _ = writeln!(out);
        let _ = writeln!(out, "    fn {handler}(&mut self) {{");
        let _ = writeln!(out, "        // TODO: Add event logic");
        let _ = writeln!(out, "    }}");
    }
    let _ = writeln!(out, "}}");
    let _ = writeln!(out);
    let _ = writeln!(out, "impl eframe::App for {struct_name} {{");
    let _ = writeln!(
        out,
        "    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {{"
    );
    let _ = writeln!(
        out,
        "        egui::CentralPanel::default().show(ctx, |ui| {{"
    );
    let _ = writeln!(out, "            render_{file_stem}(ui, self);");
    let _ = writeln!(out, "        }});");
    let _ = writeln!(out, "    }}");
    let _ = writeln!(out, "}}");
    out
}
