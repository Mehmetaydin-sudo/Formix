use crate::error::CodegenError;
use crate::util::{
    collect_descendants, escape_string_literal, sanitize_ident, to_pascal_ident, to_snake_case,
    AUTO_GENERATED_HEADER,
};
use crate::{CodeGenerator, GeneratedFile, GeneratedFiles, UiDocument};
use ide_designer::{Orientation, WidgetKind, WidgetNode};
use std::collections::BTreeSet;
use std::fmt::Write as _;
use std::path::PathBuf;

/// Code generator targeting **C++17/20 with GTK4** (`form_name_ui.hpp` + `form_name.cpp`).
#[derive(Debug, Default)]
pub struct CppGtk4Generator;

impl CodeGenerator for CppGtk4Generator {
    fn target_id(&self) -> &str {
        "cpp_gtk4"
    }

    fn display_name(&self) -> &str {
        "C++ (GTK4)"
    }

    fn generate(&self, doc: &UiDocument, form_name: &str) -> Result<GeneratedFiles, CodegenError> {
        let snake = to_snake_case(form_name, "main_form");
        let struct_name = format!("{}Ui", to_pascal_ident(form_name, "MainForm"));
        let header_name = format!("{snake}_ui.hpp");

        let header_content = render_ui_hpp(doc, &struct_name);
        let cpp_content = render_user_stub_cpp(doc, &struct_name, &header_name, &snake);

        Ok(GeneratedFiles {
            designer_file: GeneratedFile {
                relative_path: PathBuf::from(header_name),
                content: header_content,
            },
            user_stub_file: GeneratedFile {
                relative_path: PathBuf::from(format!("{snake}.cpp")),
                content: cpp_content,
            },
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum GtkCallbackKind {
    WidgetEvent,
    PropertyNotify,
    ListRowSelected,
}

fn gtk_signal_binding(
    kind: WidgetKind,
    event_name: &str,
) -> Option<(&'static str, GtkCallbackKind)> {
    match (kind, event_name) {
        (WidgetKind::Button | WidgetKind::ToggleButton | WidgetKind::LinkButton, "on_click") => {
            Some(("clicked", GtkCallbackKind::WidgetEvent))
        }
        (WidgetKind::TextBox | WidgetKind::PasswordBox, "on_text_changed") => {
            Some(("changed", GtkCallbackKind::WidgetEvent))
        }
        (WidgetKind::TextBox | WidgetKind::PasswordBox, "on_submit") => {
            Some(("activate", GtkCallbackKind::WidgetEvent))
        }
        (
            WidgetKind::CheckBox | WidgetKind::RadioButton | WidgetKind::ToggleButton,
            "on_checked_changed",
        ) => Some(("toggled", GtkCallbackKind::WidgetEvent)),
        (WidgetKind::ToggleSwitch, "on_checked_changed") => {
            Some(("notify::active", GtkCallbackKind::PropertyNotify))
        }
        (WidgetKind::ComboBox, "on_selection_changed") => {
            Some(("notify::selected", GtkCallbackKind::PropertyNotify))
        }
        (WidgetKind::Slider | WidgetKind::NumericUpDown, "on_value_changed") => {
            Some(("value-changed", GtkCallbackKind::WidgetEvent))
        }
        (WidgetKind::ListBox | WidgetKind::TreeView, "on_selection_changed") => {
            Some(("row-selected", GtkCallbackKind::ListRowSelected))
        }
        (WidgetKind::DatePicker, "on_date_changed") => {
            Some(("day-selected", GtkCallbackKind::WidgetEvent))
        }
        (WidgetKind::Window, "on_load") => Some(("show", GtkCallbackKind::WidgetEvent)),
        (WidgetKind::Window, "on_close") => Some(("destroy", GtkCallbackKind::WidgetEvent)),
        _ => None,
    }
}

fn render_ui_hpp(doc: &UiDocument, struct_name: &str) -> String {
    let mut out = String::new();
    let mut descendants = Vec::new();
    collect_descendants(&doc.root, &mut descendants);

    let mut callbacks = BTreeSet::new();
    collect_callbacks_gtk(&doc.root, &mut callbacks);

    let _ = writeln!(out, "{AUTO_GENERATED_HEADER}");
    let _ = writeln!(out, "#pragma once");
    let _ = writeln!(out);
    let _ = writeln!(out, "#include <gtk/gtk.h>");
    let _ = writeln!(out, "#include <string>");
    let _ = writeln!(out, "#include <vector>");
    let _ = writeln!(out);

    let model_fields = doc.effective_model_fields();
    if !model_fields.is_empty() {
        let _ = writeln!(out, "struct {struct_name}Model {{");
        for f in &model_fields {
            let fname = sanitize_ident(&f.name, "field");
            match f.field_type {
                ide_designer::ModelFieldType::String => {
                    let _ = writeln!(
                        out,
                        "    std::string {fname} = \"{}\";",
                        escape_string_literal(&f.default_value)
                    );
                }
                ide_designer::ModelFieldType::Int => {
                    let v = f.default_value.trim().parse::<i64>().unwrap_or(0);
                    let _ = writeln!(out, "    int {fname} = {v};");
                }
                ide_designer::ModelFieldType::Float => {
                    let v = f.default_value.trim().parse::<f64>().unwrap_or(0.0);
                    let _ = writeln!(out, "    double {fname} = {v};");
                }
                ide_designer::ModelFieldType::Bool => {
                    let v = if f.default_value.eq_ignore_ascii_case("true") {
                        "true"
                    } else {
                        "false"
                    };
                    let _ = writeln!(out, "    bool {fname} = {v};");
                }
            }
        }
        let _ = writeln!(out, "}};");
        let _ = writeln!(out);
    }

    if !callbacks.is_empty() {
        for (cb, cb_kind) in &callbacks {
            match cb_kind {
                GtkCallbackKind::WidgetEvent => {
                    let _ = writeln!(out, "void {cb}(GtkWidget* widget, gpointer user_data);");
                }
                GtkCallbackKind::PropertyNotify => {
                    let _ = writeln!(
                        out,
                        "void {cb}(GObject* object, GParamSpec* pspec, gpointer user_data);"
                    );
                }
                GtkCallbackKind::ListRowSelected => {
                    let _ = writeln!(
                        out,
                        "void {cb}(GtkListBox* box, GtkListBoxRow* row, gpointer user_data);"
                    );
                }
            }
        }
        let _ = writeln!(out);
    }

    let _ = writeln!(out, "struct {struct_name} {{");
    let _ = writeln!(out, "    GtkWidget* window = nullptr;");
    let _ = writeln!(out, "    GtkWidget* fixed_root = nullptr;");

    for widget in &descendants {
        let field = sanitize_ident(&widget.id, "widget");
        let _ = writeln!(out, "    GtkWidget* {field} = nullptr;");
    }

    let _ = writeln!(out);
    let _ = writeln!(
        out,
        "    inline void build(GtkApplication* app, gpointer user_data = nullptr) {{"
    );
    let _ = writeln!(out, "        (void)user_data;");
    let _ = writeln!(out, "        window = gtk_application_window_new(app);");
    let _ = writeln!(
        out,
        "        gtk_window_set_title(GTK_WINDOW(window), \"{}\");",
        escape_string_literal(&doc.root.text)
    );
    let _ = writeln!(
        out,
        "        gtk_window_set_default_size(GTK_WINDOW(window), {:.0}, {:.0});",
        doc.root.width, doc.root.height
    );

    for (ev_name, handler_raw) in &doc.root.events {
        if let Some((sig, _)) = gtk_signal_binding(WidgetKind::Window, ev_name) {
            let handler = sanitize_ident(handler_raw, "on_window_event");
            let _ = writeln!(
                out,
                "        g_signal_connect(window, \"{sig}\", G_CALLBACK({handler}), user_data);"
            );
        }
    }

    let _ = writeln!(out);
    let _ = writeln!(out, "        fixed_root = gtk_fixed_new();");
    let _ = writeln!(
        out,
        "        gtk_window_set_child(GTK_WINDOW(window), fixed_root);"
    );
    let _ = writeln!(out);

    for child in &doc.root.children {
        emit_widget_init_gtk(&mut out, child, "fixed_root", WidgetKind::Window);
    }

    let _ = writeln!(out, "        gtk_window_present(GTK_WINDOW(window));");
    let _ = writeln!(out, "    }}");
    let model_fields_end = doc.effective_model_fields();
    if !model_fields_end.is_empty() {
        let _ = writeln!(out);
        let _ = writeln!(out, "    {struct_name}Model model{{}};");
    }
    let validated: Vec<&&WidgetNode> = descendants
        .iter()
        .filter(|w| !w.validation.is_empty())
        .collect();
    if !validated.is_empty() {
        let _ = writeln!(out);
        let _ = writeln!(out, "    std::vector<std::string> validate_form() const {{");
        let _ = writeln!(out, "        std::vector<std::string> errors;");
        for w in &validated {
            let field = sanitize_ident(&w.id, "widget");
            if matches!(w.kind, WidgetKind::TextBox | WidgetKind::PasswordBox)
                && w.validation.required
            {
                let msg = if w.validation.error_message.is_empty() {
                    format!("{} is required.", escape_string_literal(&w.id))
                } else {
                    escape_string_literal(&w.validation.error_message)
                };
                let _ = writeln!(
                    out,
                    "        if ({field} && std::string(gtk_editable_get_text(GTK_EDITABLE({field}))).empty()) errors.push_back(\"{msg}\");"
                );
            }
        }
        let _ = writeln!(out, "        return errors;");
        let _ = writeln!(out, "    }}");
    }
    let _ = writeln!(out, "}};");

    out
}

fn emit_widget_init_gtk(
    out: &mut String,
    widget: &WidgetNode,
    parent_var: &str,
    parent_kind: WidgetKind,
) {
    let field = sanitize_ident(&widget.id, "widget");
    let text_esc = escape_string_literal(&widget.text);

    let mut child_parent_var = field.clone();

    match widget.kind {
        WidgetKind::Panel => {
            let _ = writeln!(out, "        {field} = gtk_fixed_new();");
        }
        WidgetKind::StackPanel => {
            let sp = &widget.layout_props.stack_panel;
            let orient = match sp.orientation {
                Orientation::Vertical => "GTK_ORIENTATION_VERTICAL",
                Orientation::Horizontal => "GTK_ORIENTATION_HORIZONTAL",
            };
            let _ = writeln!(
                out,
                "        {field} = gtk_box_new({orient}, {:.0});",
                sp.spacing
            );
        }
        WidgetKind::Grid => {
            let gp = &widget.layout_props.grid;
            let _ = writeln!(out, "        {field} = gtk_grid_new();");
            let _ = writeln!(
                out,
                "        gtk_grid_set_row_spacing(GTK_GRID({field}), {:.0});",
                gp.row_spacing
            );
            let _ = writeln!(
                out,
                "        gtk_grid_set_column_spacing(GTK_GRID({field}), {:.0});",
                gp.col_spacing
            );
        }
        WidgetKind::GroupBox | WidgetKind::Card => {
            let inner = format!("{field}_content");
            let _ = writeln!(out, "        {field} = gtk_frame_new(\"{text_esc}\");");
            let _ = writeln!(out, "        GtkWidget* {inner} = gtk_fixed_new();");
            let _ = writeln!(
                out,
                "        gtk_frame_set_child(GTK_FRAME({field}), {inner});"
            );
            child_parent_var = inner;
        }
        WidgetKind::ScrollViewer => {
            let inner = format!("{field}_content");
            let _ = writeln!(out, "        {field} = gtk_scrolled_window_new();");
            let _ = writeln!(out, "        GtkWidget* {inner} = gtk_fixed_new();");
            let _ = writeln!(
                out,
                "        gtk_scrolled_window_set_child(GTK_SCROLLED_WINDOW({field}), {inner});"
            );
            child_parent_var = inner;
        }
        WidgetKind::TabControl => {
            let inner = format!("{field}_content");
            let _ = writeln!(out, "        {field} = gtk_notebook_new();");
            let _ = writeln!(out, "        GtkWidget* {inner} = gtk_fixed_new();");
            let tab_titles: Vec<String> = if widget.items.is_empty() {
                vec!["Tab 1".to_string()]
            } else {
                widget.items.clone()
            };
            let active_idx = widget.selected_index.min(tab_titles.len() - 1);
            for (idx, title) in tab_titles.iter().enumerate() {
                let esc = escape_string_literal(title);
                if idx == active_idx {
                    let _ = writeln!(
                        out,
                        "        gtk_notebook_append_page(GTK_NOTEBOOK({field}), {inner}, gtk_label_new(\"{esc}\"));"
                    );
                } else {
                    let _ = writeln!(
                        out,
                        "        gtk_notebook_append_page(GTK_NOTEBOOK({field}), gtk_fixed_new(), gtk_label_new(\"{esc}\"));"
                    );
                }
            }
            child_parent_var = inner;
        }
        WidgetKind::Button => {
            let _ = writeln!(
                out,
                "        {field} = gtk_button_new_with_label(\"{text_esc}\");"
            );
        }
        WidgetKind::ToggleButton => {
            let _ = writeln!(
                out,
                "        {field} = gtk_toggle_button_new_with_label(\"{text_esc}\");"
            );
            if widget.checked {
                let _ = writeln!(
                    out,
                    "        gtk_toggle_button_set_active(GTK_TOGGLE_BUTTON({field}), TRUE);"
                );
            }
        }
        WidgetKind::LinkButton => {
            let uri = if widget.placeholder.is_empty() {
                "https://example.com".to_string()
            } else {
                escape_string_literal(&widget.placeholder)
            };
            let _ = writeln!(
                out,
                "        {field} = gtk_link_button_new_with_label(\"{uri}\", \"{text_esc}\");"
            );
        }
        WidgetKind::Label | WidgetKind::StatusBar => {
            let _ = writeln!(out, "        {field} = gtk_label_new(\"{text_esc}\");");
        }
        WidgetKind::MenuBar | WidgetKind::ToolBar => {
            let _ = writeln!(
                out,
                "        {field} = gtk_box_new(GTK_ORIENTATION_HORIZONTAL, 6);"
            );
            for item in &widget.items {
                let esc = escape_string_literal(item);
                let _ = writeln!(
                    out,
                    "        gtk_box_append(GTK_BOX({field}), gtk_button_new_with_label(\"{esc}\"));"
                );
            }
        }
        WidgetKind::TextBox => {
            let _ = writeln!(out, "        {field} = gtk_entry_new();");
            if !widget.text.is_empty() {
                let _ = writeln!(
                    out,
                    "        gtk_editable_set_text(GTK_EDITABLE({field}), \"{text_esc}\");"
                );
            }
            if !widget.placeholder.is_empty() {
                let ph = escape_string_literal(&widget.placeholder);
                let _ = writeln!(
                    out,
                    "        gtk_entry_set_placeholder_text(GTK_ENTRY({field}), \"{ph}\");"
                );
            }
        }
        WidgetKind::TextArea => {
            let _ = writeln!(out, "        {field} = gtk_text_view_new();");
            let _ = writeln!(
                out,
                "        gtk_text_view_set_wrap_mode(GTK_TEXT_VIEW({field}), GTK_WRAP_WORD_CHAR);"
            );
            if !widget.text.is_empty() {
                let _ = writeln!(
                    out,
                    "        gtk_text_buffer_set_text(gtk_text_view_get_buffer(GTK_TEXT_VIEW({field})), \"{text_esc}\", -1);"
                );
            }
        }
        WidgetKind::PasswordBox => {
            let _ = writeln!(out, "        {field} = gtk_password_entry_new();");
            let _ = writeln!(
                out,
                "        gtk_password_entry_set_show_peek_icon(GTK_PASSWORD_ENTRY({field}), TRUE);"
            );
            if !widget.text.is_empty() {
                let _ = writeln!(
                    out,
                    "        gtk_editable_set_text(GTK_EDITABLE({field}), \"{text_esc}\");"
                );
            }
        }
        WidgetKind::NumericUpDown => {
            let max_v = widget.max_value.max(widget.min_value + 1.0);
            let val = widget.value.clamp(widget.min_value, max_v);
            let _ = writeln!(
                out,
                "        {field} = gtk_spin_button_new_with_range({:.1}, {:.1}, 1.0);",
                widget.min_value, max_v
            );
            let _ = writeln!(
                out,
                "        gtk_spin_button_set_value(GTK_SPIN_BUTTON({field}), {:.1});",
                val
            );
        }
        WidgetKind::CheckBox | WidgetKind::RadioButton => {
            let _ = writeln!(
                out,
                "        {field} = gtk_check_button_new_with_label(\"{text_esc}\");"
            );
            if widget.checked {
                let _ = writeln!(
                    out,
                    "        gtk_check_button_set_active(GTK_CHECK_BUTTON({field}), TRUE);"
                );
            }
        }
        WidgetKind::ToggleSwitch => {
            let _ = writeln!(out, "        {field} = gtk_switch_new();");
            if widget.checked {
                let _ = writeln!(
                    out,
                    "        gtk_switch_set_active(GTK_SWITCH({field}), TRUE);"
                );
            }
        }
        WidgetKind::ComboBox => {
            let items: Vec<String> = widget
                .items
                .iter()
                .map(|s| format!("\"{}\"", escape_string_literal(s)))
                .collect();
            let _ = writeln!(
                out,
                "        static const char* const {field}_items[] = {{ {}, nullptr }};",
                if items.is_empty() {
                    "\"Option 1\"".to_string()
                } else {
                    items.join(", ")
                }
            );
            let _ = writeln!(
                out,
                "        {field} = gtk_drop_down_new_from_strings({field}_items);"
            );
            let item_count = widget.items.len().max(1);
            let safe_idx = widget.selected_index.min(item_count - 1);
            let _ = writeln!(
                out,
                "        gtk_drop_down_set_selected(GTK_DROP_DOWN({field}), {safe_idx});"
            );
        }
        WidgetKind::DatePicker => {
            let _ = writeln!(out, "        {field} = gtk_calendar_new();");
        }
        WidgetKind::Image => {
            if widget.text.is_empty() {
                let _ = writeln!(out, "        {field} = gtk_picture_new();");
            } else {
                let _ = writeln!(
                    out,
                    "        {field} = gtk_picture_new_for_filename(\"{text_esc}\");"
                );
            }
        }
        WidgetKind::Separator => {
            let _ = writeln!(
                out,
                "        {field} = gtk_separator_new(GTK_ORIENTATION_HORIZONTAL);"
            );
        }
        WidgetKind::Slider => {
            let max_v = widget.max_value.max(widget.min_value + 1.0);
            let val = widget.value.clamp(widget.min_value, max_v);
            let _ = writeln!(
                out,
                "        {field} = gtk_scale_new_with_range(GTK_ORIENTATION_HORIZONTAL, {:.1}, {:.1}, 1.0);",
                widget.min_value, max_v
            );
            let _ = writeln!(
                out,
                "        gtk_range_set_value(GTK_RANGE({field}), {:.1});",
                val
            );
        }
        WidgetKind::ProgressBar => {
            let _ = writeln!(out, "        {field} = gtk_progress_bar_new();");
            let _ = writeln!(
                out,
                "        gtk_progress_bar_set_fraction(GTK_PROGRESS_BAR({field}), {:.2});",
                widget.normalized_value_ratio()
            );
        }
        WidgetKind::Icon => {
            let icon_lbl = if widget.icon_name.is_empty() {
                text_esc.as_str()
            } else {
                widget.icon_name.as_str()
            };
            let _ = writeln!(
                out,
                "        {field} = gtk_label_new(\"[{}]\");",
                escape_string_literal(icon_lbl)
            );
        }
        WidgetKind::DataGrid => {
            let _ = writeln!(out, "        {field} = gtk_list_box_new();");
            let hdr = if widget.columns.is_empty() {
                "ID | Name | Status".to_string()
            } else {
                widget.columns.join(" | ")
            };
            let _ = writeln!(
                out,
                "        gtk_list_box_append(GTK_LIST_BOX({field}), gtk_label_new(\"{}\"));",
                escape_string_literal(&hdr)
            );
            for row in &widget.rows {
                let _ = writeln!(
                    out,
                    "        gtk_list_box_append(GTK_LIST_BOX({field}), gtk_label_new(\"{}\"));",
                    escape_string_literal(&row.join(" | "))
                );
            }
        }
        WidgetKind::Chart => {
            let summary: Vec<String> = widget
                .chart_series()
                .into_iter()
                .map(|(k, v)| format!("{k}:{v:.0}"))
                .collect();
            let _ = writeln!(out, "        {field} = gtk_frame_new(\"{text_esc}\");");
            let _ = writeln!(
                out,
                "        gtk_frame_set_child(GTK_FRAME({field}), gtk_label_new(\"{}\"));",
                escape_string_literal(&summary.join(" · "))
            );
        }
        WidgetKind::ListBox | WidgetKind::TreeView => {
            let _ = writeln!(out, "        {field} = gtk_list_box_new();");
            for item in &widget.items {
                let _ = writeln!(
                    out,
                    "        gtk_list_box_append(GTK_LIST_BOX({field}), gtk_label_new(\"{}\"));",
                    escape_string_literal(item)
                );
            }
        }
        WidgetKind::Window => return,
    }

    let _ = writeln!(
        out,
        "        gtk_widget_set_size_request({field}, {:.0}, {:.0});",
        widget.width, widget.height
    );
    if !widget.style.enabled {
        let _ = writeln!(out, "        gtk_widget_set_sensitive({field}, FALSE);");
    }
    if !widget.style.visible {
        let _ = writeln!(out, "        gtk_widget_set_visible({field}, FALSE);");
    }

    match parent_kind {
        WidgetKind::StackPanel => {
            let _ = writeln!(
                out,
                "        gtk_box_append(GTK_BOX({parent_var}), {field});"
            );
        }
        WidgetKind::Grid => {
            let _ = writeln!(
                out,
                "        gtk_grid_attach(GTK_GRID({parent_var}), {field}, {}, {}, 1, 1);",
                widget.layout_props.grid_col, widget.layout_props.grid_row
            );
        }
        _ => {
            let _ = writeln!(
                out,
                "        gtk_fixed_put(GTK_FIXED({parent_var}), {field}, {:.0}, {:.0});",
                widget.x, widget.y
            );
        }
    }

    for (ev_name, handler_raw) in &widget.events {
        if let Some((sig, _)) = gtk_signal_binding(widget.kind, ev_name) {
            let handler = sanitize_ident(handler_raw, "on_event");
            let _ = writeln!(
                out,
                "        g_signal_connect({field}, \"{sig}\", G_CALLBACK({handler}), user_data);"
            );
        }
    }

    for nested in &widget.children {
        emit_widget_init_gtk(out, nested, &child_parent_var, widget.kind);
    }
    let _ = writeln!(out);
}

fn render_user_stub_cpp(
    doc: &UiDocument,
    struct_name: &str,
    header_name: &str,
    snake_name: &str,
) -> String {
    let mut out = String::new();
    let mut callbacks = BTreeSet::new();
    collect_callbacks_gtk(&doc.root, &mut callbacks);

    let _ = writeln!(out, "#include \"{header_name}\"");
    let _ = writeln!(out);
    let _ = writeln!(out, "static {struct_name} g_ui;");
    let _ = writeln!(out);

    for (cb, cb_kind) in &callbacks {
        match cb_kind {
            GtkCallbackKind::WidgetEvent => {
                let _ = writeln!(out, "void {cb}(GtkWidget* widget, gpointer user_data) {{");
                let _ = writeln!(out, "    (void)widget;");
                let _ = writeln!(out, "    (void)user_data;");
                let _ = writeln!(out, "    // TODO: Add event logic");
                let _ = writeln!(out, "}}");
            }
            GtkCallbackKind::PropertyNotify => {
                let _ = writeln!(
                    out,
                    "void {cb}(GObject* object, GParamSpec* pspec, gpointer user_data) {{"
                );
                let _ = writeln!(out, "    (void)object;");
                let _ = writeln!(out, "    (void)pspec;");
                let _ = writeln!(out, "    (void)user_data;");
                let _ = writeln!(out, "    // TODO: Add selection changed logic");
                let _ = writeln!(out, "}}");
            }
            GtkCallbackKind::ListRowSelected => {
                let _ = writeln!(
                    out,
                    "void {cb}(GtkListBox* box, GtkListBoxRow* row, gpointer user_data) {{"
                );
                let _ = writeln!(out, "    (void)box;");
                let _ = writeln!(out, "    (void)row;");
                let _ = writeln!(out, "    (void)user_data;");
                let _ = writeln!(out, "    // TODO: Add list selection logic");
                let _ = writeln!(out, "}}");
            }
        }
        let _ = writeln!(out);
    }

    let _ = writeln!(
        out,
        "void {snake_name}_activate(GtkApplication* app, gpointer user_data) {{"
    );
    let _ = writeln!(out, "    g_ui.build(app, user_data);");
    let _ = writeln!(out, "}}");

    out
}

fn collect_callbacks_gtk(node: &WidgetNode, out: &mut BTreeSet<(String, GtkCallbackKind)>) {
    for (ev_name, handler_raw) in &node.events {
        if let Some((_, cb_kind)) = gtk_signal_binding(node.kind, ev_name) {
            out.insert((sanitize_ident(handler_raw, "on_event"), cb_kind));
        }
    }
    for child in &node.children {
        collect_callbacks_gtk(child, out);
    }
}
