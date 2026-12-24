use crate::error::CodegenError;
use crate::util::{
    escape_string_literal, sanitize_ident, to_pascal_ident, to_snake_case, AUTO_GENERATED_HEADER,
};
use crate::{CodeGenerator, GeneratedFile, GeneratedFiles, UiDocument};
use ide_designer::{DesignTokens, ModelFieldType, Orientation, WidgetKind, WidgetNode};
use std::collections::BTreeSet;
use std::fmt::Write as _;
use std::path::PathBuf;

/// Generates Material 3 Flutter (Dart) UI views + protected StatefulWidget controllers:
/// - `lib/<form_name>_view.dart` (`designer_file` — always regenerated)
/// - `lib/<form_name>.dart` (`user_stub_file` — created only when absent; preserves user logic)
pub struct FlutterDartGenerator;

impl CodeGenerator for FlutterDartGenerator {
    fn target_id(&self) -> &str {
        "flutter_dart"
    }

    fn display_name(&self) -> &str {
        "Flutter (Dart / Material 3)"
    }

    fn generate(&self, doc: &UiDocument, form_name: &str) -> Result<GeneratedFiles, CodegenError> {
        let class_name = to_pascal_ident(form_name, "MainForm");
        let file_stem = to_snake_case(form_name, "main_form");

        let mut handlers: BTreeSet<String> = BTreeSet::new();
        collect_flutter_handlers(&doc.root, &mut handlers);

        let view_dart = render_view_dart(doc, &class_name, &handlers);
        let stub_dart = render_user_stub_dart(&class_name, &file_stem, &handlers);

        Ok(GeneratedFiles {
            designer_file: GeneratedFile {
                relative_path: PathBuf::from(format!("lib/{file_stem}_view.dart")),
                content: view_dart,
            },
            user_stub_file: GeneratedFile {
                relative_path: PathBuf::from(format!("lib/{file_stem}.dart")),
                content: stub_dart,
            },
        })
    }
}

fn collect_flutter_handlers(node: &WidgetNode, handlers: &mut BTreeSet<String>) {
    for handler in node.events.values() {
        let clean = sanitize_ident(handler, "onEvent");
        if !clean.is_empty() {
            handlers.insert(clean);
        }
    }
    for child in &node.children {
        collect_flutter_handlers(child, handlers);
    }
}

fn dart_color(rgb: [u8; 3]) -> String {
    format!("Color(0xFF{:02X}{:02X}{:02X})", rgb[0], rgb[1], rgb[2])
}

fn render_view_dart(doc: &UiDocument, class_name: &str, handlers: &BTreeSet<String>) -> String {
    let mut out = String::with_capacity(4096);
    let title = if doc.root.text.trim().is_empty() {
        class_name
    } else {
        doc.root.text.as_str()
    };
    let model_fields = doc.effective_model_fields();

    let _ = writeln!(out, "{AUTO_GENERATED_HEADER}");
    let _ = writeln!(out, "import 'package:flutter/material.dart';");
    let _ = writeln!(out);
    let _ = writeln!(out, "class {class_name}Tokens {{");
    let _ = writeln!(
        out,
        "  static const Color primary = {};",
        dart_color(doc.tokens.primary_color)
    );
    let _ = writeln!(
        out,
        "  static const Color surface = {};",
        dart_color(doc.tokens.surface_color)
    );
    let _ = writeln!(
        out,
        "  static const Color textColor = {};",
        dart_color(doc.tokens.text_color)
    );
    let _ = writeln!(
        out,
        "  static const Color accent = {};",
        dart_color(doc.tokens.accent_color)
    );
    let _ = writeln!(
        out,
        "  static const double borderRadius = {:.1};",
        doc.tokens.border_radius
    );
    let _ = writeln!(
        out,
        "  static const String primaryHex = '{}';",
        DesignTokens::rgb_hex(doc.tokens.primary_color)
    );
    let _ = writeln!(out, "}}");
    let _ = writeln!(out);

    if !model_fields.is_empty() {
        let _ = writeln!(out, "class {class_name}Model {{");
        for f in &model_fields {
            let fname = sanitize_ident(&f.name, "field");
            let (ty, def) = match f.field_type {
                ModelFieldType::String => (
                    "String",
                    format!("'{}'", escape_string_literal(&f.default_value)),
                ),
                ModelFieldType::Int => (
                    "int",
                    f.default_value
                        .trim()
                        .parse::<i64>()
                        .map(|n| n.to_string())
                        .unwrap_or_else(|_| "0".to_string()),
                ),
                ModelFieldType::Float => (
                    "double",
                    f.default_value
                        .trim()
                        .parse::<f64>()
                        .map(|n| format!("{n}"))
                        .unwrap_or_else(|_| "0.0".to_string()),
                ),
                ModelFieldType::Bool => (
                    "bool",
                    if f.default_value.eq_ignore_ascii_case("true") {
                        "true".to_string()
                    } else {
                        "false".to_string()
                    },
                ),
            };
            let _ = writeln!(out, "  {ty} {fname} = {def};");
        }
        let _ = writeln!(out, "}}");
        let _ = writeln!(out);
    }

    let _ = writeln!(out, "class {class_name}View extends StatelessWidget {{");
    let _ = writeln!(out, "  final GlobalKey<FormState>? formKey;");
    if !model_fields.is_empty() {
        let _ = writeln!(out, "  final {class_name}Model? model;");
    }
    for h in handlers {
        let _ = writeln!(out, "  final VoidCallback? {h};");
    }
    let _ = writeln!(out);
    let _ = writeln!(out, "  const {class_name}View({{");
    let _ = writeln!(out, "    super.key,");
    let _ = writeln!(out, "    this.formKey,");
    if !model_fields.is_empty() {
        let _ = writeln!(out, "    this.model,");
    }
    for h in handlers {
        let _ = writeln!(out, "    this.{h},");
    }
    let _ = writeln!(out, "  }});");
    let _ = writeln!(out);
    let _ = writeln!(out, "  @override");
    let _ = writeln!(out, "  Widget build(BuildContext context) {{");
    let _ = writeln!(out, "    return Scaffold(");
    let _ = writeln!(
        out,
        "      appBar: AppBar(title: const Text('{}')),",
        escape_string_literal(title)
    );
    let _ = writeln!(out, "      body: Form(");
    let _ = writeln!(out, "        key: formKey,");
    let _ = writeln!(out, "        child: SingleChildScrollView(");
    let _ = writeln!(out, "          padding: const EdgeInsets.all(16),");
    let _ = writeln!(out, "          child: Column(");
    let _ = writeln!(
        out,
        "            crossAxisAlignment: CrossAxisAlignment.stretch,"
    );
    let _ = writeln!(out, "            children: [");
    for child in &doc.root.children {
        emit_widget_dart(&mut out, child, 7);
    }
    let _ = writeln!(out, "            ],");
    let _ = writeln!(out, "          ),");
    let _ = writeln!(out, "        ),");
    let _ = writeln!(out, "      ),");
    let _ = writeln!(out, "    );");
    let _ = writeln!(out, "  }}");
    let _ = writeln!(out, "}}");
    out
}

fn emit_widget_dart(out: &mut String, widget: &WidgetNode, depth: usize) {
    if !widget.style.visible {
        return;
    }
    let ind = "  ".repeat(depth);
    let text = escape_string_literal(&widget.text);
    let placeholder = escape_string_literal(&widget.placeholder);
    let on_click = widget
        .events
        .get("on_click")
        .map(|h| sanitize_ident(h, "onEvent"))
        .unwrap_or_else(|| "null".to_string());

    let wrap_semantics = !widget.accessible_name.trim().is_empty();
    if wrap_semantics {
        let _ = writeln!(
            out,
            "{ind}Semantics(label: '{}', child:",
            escape_string_literal(&widget.accessible_name)
        );
    }

    match widget.kind {
        WidgetKind::Window | WidgetKind::Panel | WidgetKind::GroupBox => {
            let _ = writeln!(out, "{ind}Card(");
            let _ = writeln!(out, "{ind}  child: Padding(");
            let _ = writeln!(out, "{ind}    padding: const EdgeInsets.all(12),");
            let _ = writeln!(out, "{ind}    child: Column(");
            let _ = writeln!(
                out,
                "{ind}      crossAxisAlignment: CrossAxisAlignment.stretch,"
            );
            let _ = writeln!(out, "{ind}      children: [");
            if widget.kind == WidgetKind::GroupBox && !text.is_empty() {
                let _ = writeln!(
                    out,
                    "{ind}        Text('{text}', style: const TextStyle(fontWeight: FontWeight.bold)),"
                );
            }
            for child in &widget.children {
                emit_widget_dart(out, child, depth + 4);
            }
            let _ = writeln!(out, "{ind}      ],");
            let _ = writeln!(out, "{ind}    ),");
            let _ = writeln!(out, "{ind}  ),");
            let _ = writeln!(out, "{ind}),");
        }
        WidgetKind::StackPanel => {
            let container = match widget.layout_props.stack_panel.orientation {
                Orientation::Horizontal => "Row",
                Orientation::Vertical => "Column",
            };
            let _ = writeln!(out, "{ind}{container}(");
            let _ = writeln!(out, "{ind}  children: [");
            for child in &widget.children {
                emit_widget_dart(out, child, depth + 2);
            }
            let _ = writeln!(out, "{ind}  ],");
            let _ = writeln!(out, "{ind}),");
        }
        WidgetKind::Grid => {
            let cols = widget.layout_props.grid.columns.len().max(1);
            let _ = writeln!(out, "{ind}GridView.count(");
            let _ = writeln!(out, "{ind}  crossAxisCount: {cols},");
            let _ = writeln!(out, "{ind}  shrinkWrap: true,");
            let _ = writeln!(out, "{ind}  physics: const NeverScrollableScrollPhysics(),");
            let _ = writeln!(out, "{ind}  children: [");
            for child in &widget.children {
                emit_widget_dart(out, child, depth + 2);
            }
            let _ = writeln!(out, "{ind}  ],");
            let _ = writeln!(out, "{ind}),");
        }
        WidgetKind::ScrollViewer => {
            let _ = writeln!(out, "{ind}SingleChildScrollView(");
            let _ = writeln!(out, "{ind}  child: Column(children: [");
            for child in &widget.children {
                emit_widget_dart(out, child, depth + 2);
            }
            let _ = writeln!(out, "{ind}  ]),");
            let _ = writeln!(out, "{ind}),");
        }
        WidgetKind::TabControl => {
            let tabs = widget
                .items
                .iter()
                .map(|i| format!("Tab(text: '{}')", escape_string_literal(i)))
                .collect::<Vec<_>>()
                .join(", ");
            let _ = writeln!(
                out,
                "{ind}DefaultTabController(length: {}, child: Column(children: [TabBar(tabs: [{tabs}])])),",
                widget.items.len().max(1)
            );
        }
        WidgetKind::MenuBar | WidgetKind::ToolBar => {
            let _ = writeln!(out, "{ind}Wrap(spacing: 8, children: [");
            for item in &widget.items {
                let _ = writeln!(
                    out,
                    "{ind}  TextButton(onPressed: () {{}}, child: const Text('{}')),",
                    escape_string_literal(item)
                );
            }
            let _ = writeln!(out, "{ind}]),");
        }
        WidgetKind::Button | WidgetKind::ToggleButton => {
            let _ = writeln!(
                out,
                "{ind}Padding(padding: const EdgeInsets.symmetric(vertical: 4), child: FilledButton(onPressed: {on_click}, child: const Text('{text}'))),"
            );
        }
        WidgetKind::LinkButton => {
            let _ = writeln!(
                out,
                "{ind}TextButton(onPressed: {on_click}, child: const Text('{text}')),"
            );
        }
        WidgetKind::TextBox
        | WidgetKind::TextArea
        | WidgetKind::PasswordBox
        | WidgetKind::DatePicker => {
            let obscure = if widget.kind == WidgetKind::PasswordBox {
                "true"
            } else {
                "false"
            };
            let max_lines = if widget.kind == WidgetKind::TextArea {
                4
            } else {
                1
            };
            let bind_comment = if widget.bind_field.is_empty() {
                String::new()
            } else {
                format!(" // bind: {}", widget.bind_field)
            };
            let _ = writeln!(out, "{ind}Padding({bind_comment}");
            let _ = writeln!(
                out,
                "{ind}  padding: const EdgeInsets.symmetric(vertical: 4),"
            );
            let _ = writeln!(out, "{ind}  child: TextFormField(");
            let _ = writeln!(out, "{ind}    initialValue: '{text}',");
            let _ = writeln!(out, "{ind}    obscureText: {obscure},");
            let _ = writeln!(out, "{ind}    maxLines: {max_lines},");
            let _ = writeln!(
                out,
                "{ind}    decoration: const InputDecoration(hintText: '{placeholder}', border: OutlineInputBorder()),"
            );
            if !widget.validation.is_empty() {
                let _ = writeln!(out, "{ind}    validator: (v) {{");
                let _ = writeln!(out, "{ind}      final s = (v ?? '').trim();");
                if widget.validation.required {
                    let msg = if widget.validation.error_message.is_empty() {
                        format!("{} is required.", escape_string_literal(&widget.id))
                    } else {
                        escape_string_literal(&widget.validation.error_message)
                    };
                    let _ = writeln!(out, "{ind}      if (s.isEmpty) return '{msg}';");
                }
                if let Some(min) = widget.validation.min_length {
                    let _ = writeln!(
                        out,
                        "{ind}      if (s.length < {min}) return 'Must be at least {min} characters.';"
                    );
                }
                let _ = writeln!(out, "{ind}      return null;");
                let _ = writeln!(out, "{ind}    }},");
            }
            let _ = writeln!(out, "{ind}  ),");
            let _ = writeln!(out, "{ind}),");
        }
        WidgetKind::NumericUpDown => {
            let _ = writeln!(
                out,
                "{ind}TextFormField(initialValue: '{:.0}', keyboardType: TextInputType.number, decoration: const InputDecoration(border: OutlineInputBorder())),",
                widget.value
            );
        }
        WidgetKind::CheckBox | WidgetKind::RadioButton => {
            let _ = writeln!(
                out,
                "{ind}CheckboxListTile(value: {}, onChanged: (_) {{}}, title: const Text('{text}')),",
                widget.checked
            );
        }
        WidgetKind::ToggleSwitch => {
            let _ = writeln!(
                out,
                "{ind}SwitchListTile(value: {}, onChanged: (_) {{}}, title: const Text('{text}')),",
                widget.checked
            );
        }
        WidgetKind::ComboBox => {
            let items = widget
                .items
                .iter()
                .map(|i| {
                    let esc = escape_string_literal(i);
                    format!("DropdownMenuItem(value: '{esc}', child: Text('{esc}'))")
                })
                .collect::<Vec<_>>()
                .join(", ");
            let _ = writeln!(
                out,
                "{ind}DropdownButtonFormField<String>(items: const [{items}], onChanged: (_) {{}}),"
            );
        }
        WidgetKind::Label => {
            let _ = writeln!(
                out,
                "{ind}Padding(padding: const EdgeInsets.symmetric(vertical: 4), child: Text('{text}', style: const TextStyle(fontSize: {:.1}))),",
                widget.style.font_size
            );
        }
        WidgetKind::Image => {
            let _ = writeln!(
                out,
                "{ind}const SizedBox(height: {:.0}, child: Placeholder()),",
                widget.height
            );
        }
        WidgetKind::Separator => {
            let _ = writeln!(out, "{ind}const Divider(),");
        }
        WidgetKind::Slider => {
            let _ = writeln!(
                out,
                "{ind}Slider(value: {:.1}, min: {:.1}, max: {:.1}, onChanged: (_) {{}}),",
                widget.value,
                widget.min_value,
                widget.max_value.max(widget.min_value + 1.0)
            );
        }
        WidgetKind::ProgressBar => {
            let _ = writeln!(
                out,
                "{ind}LinearProgressIndicator(value: {:.2}),",
                widget.normalized_value_ratio()
            );
        }
        WidgetKind::ListBox | WidgetKind::TreeView => {
            let _ = writeln!(out, "{ind}Column(children: const [");
            for item in &widget.items {
                let _ = writeln!(
                    out,
                    "{ind}  ListTile(dense: true, title: Text('{}')),",
                    escape_string_literal(item)
                );
            }
            let _ = writeln!(out, "{ind}]),");
        }
        WidgetKind::Card => {
            let _ = writeln!(out, "{ind}Card(");
            let _ = writeln!(out, "{ind}  elevation: 2,");
            let _ = writeln!(out, "{ind}  child: Padding(");
            let _ = writeln!(out, "{ind}    padding: const EdgeInsets.all(12),");
            let _ = writeln!(out, "{ind}    child: Column(crossAxisAlignment: CrossAxisAlignment.stretch, children: [");
            if !widget.text.is_empty() {
                let _ = writeln!(
                    out,
                    "{ind}      Text('{text}', style: const TextStyle(fontWeight: FontWeight.w600, fontSize: 15)),"
                );
            }
            for child in &widget.children {
                emit_widget_dart(out, child, depth + 3);
            }
            let _ = writeln!(out, "{ind}    ]),");
            let _ = writeln!(out, "{ind}  ),");
            let _ = writeln!(out, "{ind}),");
        }
        WidgetKind::Icon => {
            let icon_lbl = if widget.icon_name.is_empty() {
                text.as_str()
            } else {
                widget.icon_name.as_str()
            };
            let _ = writeln!(
                out,
                "{ind}Tooltip(message: '{}', child: const Icon(Icons.star_rounded, size: 24)),",
                escape_string_literal(icon_lbl)
            );
        }
        WidgetKind::DataGrid => {
            let cols = if widget.columns.is_empty() {
                vec!["ID".to_string(), "Name".to_string(), "Status".to_string()]
            } else {
                widget.columns.clone()
            };
            let _ = writeln!(
                out,
                "{ind}SingleChildScrollView(scrollDirection: Axis.horizontal, child: DataTable("
            );
            let _ = writeln!(out, "{ind}  columns: const [");
            for col in &cols {
                let _ = writeln!(
                    out,
                    "{ind}    DataColumn(label: Text('{}')),",
                    escape_string_literal(col)
                );
            }
            let _ = writeln!(out, "{ind}  ],");
            let _ = writeln!(out, "{ind}  rows: const [");
            for row in &widget.rows {
                let _ = writeln!(out, "{ind}    DataRow(cells: [");
                for cell in row.iter().take(cols.len()) {
                    let _ = writeln!(
                        out,
                        "{ind}      DataCell(Text('{}')),",
                        escape_string_literal(cell)
                    );
                }
                let _ = writeln!(out, "{ind}    ]),");
            }
            let _ = writeln!(out, "{ind}  ],");
            let _ = writeln!(out, "{ind})),");
        }
        WidgetKind::Chart => {
            let series = widget.chart_series();
            let max_v = series.iter().map(|(_, v)| *v).fold(1.0_f32, f32::max);
            let _ = writeln!(out, "{ind}Card(child: Padding(padding: const EdgeInsets.all(12), child: Column(crossAxisAlignment: CrossAxisAlignment.stretch, children: [");
            let _ = writeln!(
                out,
                "{ind}  Text('{text}', style: const TextStyle(fontWeight: FontWeight.w600)),"
            );
            for (lbl, val) in &series {
                let frac = (val / max_v).clamp(0.0, 1.0);
                let _ = writeln!(
                    out,
                    "{ind}  Row(children: [SizedBox(width: 64, child: Text('{}')), Expanded(child: LinearProgressIndicator(value: {frac:.2}))]),",
                    escape_string_literal(lbl)
                );
            }
            let _ = writeln!(out, "{ind}]))),");
        }
        WidgetKind::StatusBar => {
            let _ = writeln!(
                out,
                "{ind}Padding(padding: const EdgeInsets.only(top: 12), child: Text('{text}', style: const TextStyle(fontSize: 12, color: Colors.grey))),"
            );
        }
    }

    if wrap_semantics {
        let _ = writeln!(out, "{ind}),");
    }
}

fn render_user_stub_dart(class_name: &str, file_stem: &str, handlers: &BTreeSet<String>) -> String {
    let mut out = String::with_capacity(768);
    let _ = writeln!(out, "import 'package:flutter/material.dart';");
    let _ = writeln!(out, "import '{file_stem}_view.dart';");
    let _ = writeln!(out);
    let _ = writeln!(out, "class {class_name} extends StatefulWidget {{");
    let _ = writeln!(out, "  const {class_name}({{super.key}});");
    let _ = writeln!(out);
    let _ = writeln!(out, "  @override");
    let _ = writeln!(
        out,
        "  State<{class_name}> createState() => _{class_name}State();"
    );
    let _ = writeln!(out, "}}");
    let _ = writeln!(out);
    let _ = writeln!(
        out,
        "class _{class_name}State extends State<{class_name}> {{"
    );
    let _ = writeln!(out, "  final _formKey = GlobalKey<FormState>();");
    for h in handlers {
        let _ = writeln!(out);
        let _ = writeln!(out, "  void {h}() {{");
        let _ = writeln!(out, "    if (_formKey.currentState?.validate() ?? true) {{");
        let _ = writeln!(out, "      // TODO: Add event logic");
        let _ = writeln!(out, "    }}");
        let _ = writeln!(out, "  }}");
    }
    let _ = writeln!(out);
    let _ = writeln!(out, "  @override");
    let _ = writeln!(out, "  Widget build(BuildContext context) {{");
    let _ = writeln!(out, "    return {class_name}View(");
    let _ = writeln!(out, "      formKey: _formKey,");
    for h in handlers {
        let _ = writeln!(out, "      {h}: {h},");
    }
    let _ = writeln!(out, "    );");
    let _ = writeln!(out, "  }}");
    let _ = writeln!(out, "}}");
    out
}
