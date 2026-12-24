use crate::error::CodegenError;
use crate::util::{escape_string_literal, sanitize_ident, to_pascal_ident, AUTO_GENERATED_HEADER};
use crate::{CodeGenerator, GeneratedFile, GeneratedFiles, UiDocument};
use ide_designer::{Orientation, WidgetKind, WidgetNode};
use std::collections::BTreeSet;
use std::fmt::Write as _;
use std::path::PathBuf;

/// Generates modern React + TypeScript + Tailwind CSS components from `.uidesign.json`:
/// - `src/<FormName>View.tsx` (`designer_file` — always regenerated)
/// - `src/<FormName>.tsx` (`user_stub_file` — created only when absent; preserves user logic)
pub struct ReactTailwindGenerator;

impl CodeGenerator for ReactTailwindGenerator {
    fn target_id(&self) -> &str {
        "react_tailwind"
    }

    fn display_name(&self) -> &str {
        "React + Tailwind (TSX)"
    }

    fn generate(&self, doc: &UiDocument, form_name: &str) -> Result<GeneratedFiles, CodegenError> {
        let comp_name = to_pascal_ident(form_name, "MainForm");

        let mut handlers: BTreeSet<String> = BTreeSet::new();
        collect_react_handlers(&doc.root, &mut handlers);

        let view_tsx = render_view_tsx(doc, &comp_name, &handlers);
        let stub_tsx = render_user_stub_tsx(&comp_name, &handlers);

        Ok(GeneratedFiles {
            designer_file: GeneratedFile {
                relative_path: PathBuf::from(format!("src/{comp_name}View.tsx")),
                content: view_tsx,
            },
            user_stub_file: GeneratedFile {
                relative_path: PathBuf::from(format!("src/{comp_name}.tsx")),
                content: stub_tsx,
            },
        })
    }
}

fn collect_react_handlers(node: &WidgetNode, handlers: &mut BTreeSet<String>) {
    for handler in node.events.values() {
        let clean = sanitize_ident(handler, "onEvent");
        if !clean.is_empty() {
            handlers.insert(clean);
        }
    }
    for child in &node.children {
        collect_react_handlers(child, handlers);
    }
}

fn escape_jsx(raw: &str) -> String {
    raw.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('{', "&#123;")
        .replace('}', "&#125;")
}

fn render_view_tsx(doc: &UiDocument, comp_name: &str, handlers: &BTreeSet<String>) -> String {
    let mut out = String::with_capacity(4096);
    let w = doc.root.width.max(320.0);

    let _ = writeln!(out, "{AUTO_GENERATED_HEADER}");
    let _ = writeln!(out, "import React from \"react\";");
    let _ = writeln!(out);
    let model_fields = doc.effective_model_fields();
    if !model_fields.is_empty() {
        let _ = writeln!(out, "export interface {comp_name}Model {{");
        for f in &model_fields {
            let fname = sanitize_ident(&f.name, "field");
            let ty = match f.field_type {
                ide_designer::ModelFieldType::String => "string",
                ide_designer::ModelFieldType::Int | ide_designer::ModelFieldType::Float => "number",
                ide_designer::ModelFieldType::Bool => "boolean",
            };
            let _ = writeln!(out, "  {fname}: {ty};");
        }
        let _ = writeln!(out, "}}");
        let _ = writeln!(out);
    }
    let _ = writeln!(out, "export const {comp_name}Tokens = {{");
    let _ = writeln!(
        out,
        "  primary: \"{}\",",
        ide_designer::DesignTokens::rgb_hex(doc.tokens.primary_color)
    );
    let _ = writeln!(
        out,
        "  surface: \"{}\",",
        ide_designer::DesignTokens::rgb_hex(doc.tokens.surface_color)
    );
    let _ = writeln!(
        out,
        "  accent: \"{}\",",
        ide_designer::DesignTokens::rgb_hex(doc.tokens.accent_color)
    );
    let _ = writeln!(out, "  borderRadius: {:.0},", doc.tokens.border_radius);
    let _ = writeln!(out, "}} as const;");
    let _ = writeln!(out);
    let _ = writeln!(out, "export interface {comp_name}ViewProps {{");
    if !model_fields.is_empty() {
        let _ = writeln!(out, "  model?: Partial<{comp_name}Model>;");
        let _ = writeln!(
            out,
            "  onModelChange?: (patch: Partial<{comp_name}Model>) => void;"
        );
    }
    for h in handlers {
        let _ = writeln!(out, "  {h}?: () => void;");
    }
    let _ = writeln!(out, "}}");
    let _ = writeln!(out);
    let _ = writeln!(
        out,
        "export const {comp_name}View: React.FC<{comp_name}ViewProps> = (props) => {{"
    );
    let _ = writeln!(out, "  return (");
    let _ = writeln!(
        out,
        "    <main className=\"mx-auto w-full max-w-[{w:.0}px] rounded-xl border border-slate-700 bg-slate-900 p-5 text-slate-100 shadow-2xl flex flex-col gap-3\">"
    );
    for child in &doc.root.children {
        emit_widget_tsx(&mut out, child, 3);
    }
    let _ = writeln!(out, "    </main>");
    let _ = writeln!(out, "  );");
    let _ = writeln!(out, "}};");
    out
}

fn emit_widget_tsx(out: &mut String, widget: &WidgetNode, depth: usize) {
    if !widget.style.visible {
        return;
    }
    let ind = "  ".repeat(depth);
    let id = escape_string_literal(&widget.id);
    let text = escape_jsx(&widget.text);
    let placeholder = escape_string_literal(&widget.placeholder);
    let disabled_attr = if widget.style.enabled {
        ""
    } else {
        " disabled"
    };

    let ev = |key: &str, jsx_ev: &str| -> String {
        widget
            .events
            .get(key)
            .map(|h| format!(" {jsx_ev}={{props.{}}}", sanitize_ident(h, "onEvent")))
            .unwrap_or_default()
    };

    match widget.kind {
        WidgetKind::Window | WidgetKind::Panel => {
            let _ = writeln!(
                out,
                "{ind}<section id=\"{id}\" className=\"rounded-lg border border-slate-700 bg-slate-800/60 p-3 flex flex-col gap-2\">"
            );
            for child in &widget.children {
                emit_widget_tsx(out, child, depth + 1);
            }
            let _ = writeln!(out, "{ind}</section>");
        }
        WidgetKind::StackPanel => {
            let dir = match widget.layout_props.stack_panel.orientation {
                Orientation::Horizontal => "flex-row items-center",
                Orientation::Vertical => "flex-col",
            };
            let _ = writeln!(out, "{ind}<div id=\"{id}\" className=\"flex {dir} gap-2\">");
            for child in &widget.children {
                emit_widget_tsx(out, child, depth + 1);
            }
            let _ = writeln!(out, "{ind}</div>");
        }
        WidgetKind::Grid => {
            let cols = widget.layout_props.grid.columns.len().max(1);
            let _ = writeln!(
                out,
                "{ind}<div id=\"{id}\" className=\"grid gap-2\" style={{{{ gridTemplateColumns: \"repeat({cols}, minmax(0, 1fr))\" }}}}>"
            );
            for child in &widget.children {
                emit_widget_tsx(out, child, depth + 1);
            }
            let _ = writeln!(out, "{ind}</div>");
        }
        WidgetKind::GroupBox => {
            let _ = writeln!(
                out,
                "{ind}<fieldset id=\"{id}\" className=\"rounded-lg border border-slate-700 p-3 flex flex-col gap-2\">"
            );
            let _ = writeln!(
                out,
                "{ind}  <legend className=\"px-1 text-sm font-semibold text-slate-200\">{text}</legend>"
            );
            for child in &widget.children {
                emit_widget_tsx(out, child, depth + 1);
            }
            let _ = writeln!(out, "{ind}</fieldset>");
        }
        WidgetKind::ScrollViewer => {
            let _ = writeln!(
                out,
                "{ind}<div id=\"{id}\" className=\"overflow-auto rounded-lg border border-slate-700 p-2\" style={{{{ maxHeight: {:.0} }}}}>",
                widget.height.max(120.0)
            );
            for child in &widget.children {
                emit_widget_tsx(out, child, depth + 1);
            }
            let _ = writeln!(out, "{ind}</div>");
        }
        WidgetKind::TabControl => {
            let _ = writeln!(
                out,
                "{ind}<div id=\"{id}\" className=\"rounded-lg border border-slate-700 p-3 flex flex-col gap-2\">"
            );
            let _ = writeln!(
                out,
                "{ind}  <div className=\"flex gap-1 border-b border-slate-700 pb-2\" role=\"tablist\">"
            );
            for item in &widget.items {
                let _ = writeln!(
                    out,
                    "{ind}    <button type=\"button\" className=\"rounded px-3 py-1 text-sm bg-slate-800 hover:bg-slate-700\">{}</button>",
                    escape_jsx(item)
                );
            }
            let _ = writeln!(out, "{ind}  </div>");
            for child in &widget.children {
                emit_widget_tsx(out, child, depth + 1);
            }
            let _ = writeln!(out, "{ind}</div>");
        }
        WidgetKind::MenuBar | WidgetKind::ToolBar => {
            let click = ev("on_click", "onClick");
            let items = if widget.items.is_empty() {
                if widget.kind == WidgetKind::MenuBar {
                    vec!["File".into(), "Edit".into(), "View".into(), "Help".into()]
                } else {
                    vec!["New".into(), "Open".into(), "Save".into(), "Run".into()]
                }
            } else {
                widget.items.clone()
            };
            let _ = writeln!(
                out,
                "{ind}<nav id=\"{id}\" className=\"flex flex-wrap gap-1 rounded-md border border-slate-700 bg-slate-800/80 px-2 py-1\">"
            );
            for item in items {
                let _ = writeln!(
                    out,
                    "{ind}  <button type=\"button\" className=\"rounded px-2.5 py-1 text-xs font-medium text-slate-200 hover:bg-slate-700\"{click}>{}</button>",
                    escape_jsx(&item)
                );
            }
            let _ = writeln!(out, "{ind}</nav>");
        }
        WidgetKind::Button => {
            let click = ev("on_click", "onClick");
            let _ = writeln!(
                out,
                "{ind}<button id=\"{id}\" type=\"button\" className=\"w-fit rounded-md bg-blue-600 px-4 py-2 text-sm font-medium text-white hover:bg-blue-500\"{disabled_attr}{click}>{text}</button>"
            );
        }
        WidgetKind::ToggleButton => {
            let click = ev("on_checked_changed", "onClick");
            let _ = writeln!(
                out,
                "{ind}<button id=\"{id}\" type=\"button\" className=\"w-fit rounded-md border border-slate-600 bg-slate-800 px-3 py-1.5 text-sm hover:bg-slate-700\"{disabled_attr}{click}>{text}</button>"
            );
        }
        WidgetKind::LinkButton => {
            let click = ev("on_click", "onClick");
            let _ = writeln!(
                out,
                "{ind}<a id=\"{id}\" href=\"#\" className=\"text-sm text-blue-400 hover:underline\"{click}>{text}</a>"
            );
        }
        WidgetKind::TextBox => {
            let ch = ev("on_text_changed", "onChange");
            let _ = writeln!(
                out,
                "{ind}<input id=\"{id}\" type=\"text\" defaultValue=\"{}\" placeholder=\"{placeholder}\" className=\"w-full rounded-md border border-slate-700 bg-slate-950 px-3 py-1.5 text-sm\"{disabled_attr}{ch} />",
                escape_string_literal(&widget.text)
            );
        }
        WidgetKind::TextArea => {
            let ch = ev("on_text_changed", "onChange");
            let _ = writeln!(
                out,
                "{ind}<textarea id=\"{id}\" rows={{4}} defaultValue=\"{}\" placeholder=\"{placeholder}\" className=\"w-full rounded-md border border-slate-700 bg-slate-950 px-3 py-1.5 text-sm\"{disabled_attr}{ch} />",
                escape_string_literal(&widget.text)
            );
        }
        WidgetKind::PasswordBox => {
            let ch = ev("on_text_changed", "onChange");
            let _ = writeln!(
                out,
                "{ind}<input id=\"{id}\" type=\"password\" placeholder=\"{placeholder}\" className=\"w-full rounded-md border border-slate-700 bg-slate-950 px-3 py-1.5 text-sm\"{disabled_attr}{ch} />"
            );
        }
        WidgetKind::NumericUpDown => {
            let ch = ev("on_value_changed", "onChange");
            let max_v = widget.max_value.max(widget.min_value + 1.0);
            let _ = writeln!(
                out,
                "{ind}<input id=\"{id}\" type=\"number\" min={{{:.1}}} max={{{max_v:.1}}} defaultValue={{{:.1}}} className=\"w-36 rounded-md border border-slate-700 bg-slate-950 px-3 py-1.5 text-sm\"{disabled_attr}{ch} />",
                widget.min_value, widget.value
            );
        }
        WidgetKind::CheckBox | WidgetKind::ToggleSwitch => {
            let ch = ev("on_checked_changed", "onChange");
            let checked = if widget.checked {
                " defaultChecked"
            } else {
                ""
            };
            let _ = writeln!(
                out,
                "{ind}<label className=\"inline-flex items-center gap-2 text-sm\"><input id=\"{id}\" type=\"checkbox\"{checked}{disabled_attr}{ch} /> {text}</label>"
            );
        }
        WidgetKind::RadioButton => {
            let ch = ev("on_checked_changed", "onChange");
            let checked = if widget.checked {
                " defaultChecked"
            } else {
                ""
            };
            let _ = writeln!(
                out,
                "{ind}<label className=\"inline-flex items-center gap-2 text-sm\"><input id=\"{id}\" type=\"radio\" name=\"formix_radio\"{checked}{disabled_attr}{ch} /> {text}</label>"
            );
        }
        WidgetKind::ComboBox => {
            let ch = ev("on_selection_changed", "onChange");
            let _ = writeln!(
                out,
                "{ind}<select id=\"{id}\" className=\"w-full rounded-md border border-slate-700 bg-slate-950 px-3 py-1.5 text-sm\"{disabled_attr}{ch}>"
            );
            for item in &widget.items {
                let _ = writeln!(out, "{ind}  <option>{}</option>", escape_jsx(item));
            }
            let _ = writeln!(out, "{ind}</select>");
        }
        WidgetKind::DatePicker => {
            let ch = ev("on_date_changed", "onChange");
            let _ = writeln!(
                out,
                "{ind}<input id=\"{id}\" type=\"date\" defaultValue=\"{}\" className=\"w-48 rounded-md border border-slate-700 bg-slate-950 px-3 py-1.5 text-sm\"{disabled_attr}{ch} />",
                escape_string_literal(&widget.text)
            );
        }
        WidgetKind::Label => {
            let _ = writeln!(
                out,
                "{ind}<span id=\"{id}\" className=\"text-sm text-slate-200\">{text}</span>"
            );
        }
        WidgetKind::Image => {
            let _ = writeln!(
                out,
                "{ind}<div id=\"{id}\" className=\"rounded-md border border-dashed border-slate-600 p-4 text-center text-xs text-slate-400\">[Image] {text}</div>"
            );
        }
        WidgetKind::Separator => {
            let _ = writeln!(
                out,
                "{ind}<hr id=\"{id}\" className=\"border-slate-700\" />"
            );
        }
        WidgetKind::Slider => {
            let ch = ev("on_value_changed", "onChange");
            let max_v = widget.max_value.max(widget.min_value + 1.0);
            let _ = writeln!(
                out,
                "{ind}<input id=\"{id}\" type=\"range\" min={{{:.1}}} max={{{max_v:.1}}} defaultValue={{{:.1}}} className=\"w-full accent-blue-500\"{disabled_attr}{ch} />",
                widget.min_value, widget.value
            );
        }
        WidgetKind::ProgressBar => {
            let pct = (widget.normalized_value_ratio() * 100.0).round();
            let _ = writeln!(
                out,
                "{ind}<progress id=\"{id}\" value={{{pct:.0}}} max={{100}} className=\"h-2 w-full\" />"
            );
        }
        WidgetKind::ListBox => {
            let ch = ev("on_selection_changed", "onChange");
            let _ = writeln!(
                out,
                "{ind}<select id=\"{id}\" size={{4}} className=\"w-full rounded-md border border-slate-700 bg-slate-950 p-1 text-sm\"{disabled_attr}{ch}>"
            );
            for item in &widget.items {
                let _ = writeln!(out, "{ind}  <option>{}</option>", escape_jsx(item));
            }
            let _ = writeln!(out, "{ind}</select>");
        }
        WidgetKind::Card => {
            let _ = writeln!(
                out,
                "{ind}<section id=\"{id}\" className=\"rounded-xl border border-slate-700/80 bg-slate-900/80 p-4 shadow-md space-y-3\">"
            );
            if !widget.text.is_empty() {
                let _ = writeln!(
                    out,
                    "{ind}  <h3 className=\"text-sm font-semibold text-slate-100\">{text}</h3>"
                );
            }
            for child in &widget.children {
                emit_widget_tsx(out, child, depth + 1);
            }
            let _ = writeln!(out, "{ind}</section>");
        }
        WidgetKind::Icon => {
            let icon_lbl = if widget.icon_name.is_empty() {
                text.as_str()
            } else {
                widget.icon_name.as_str()
            };
            let _ = writeln!(
                out,
                "{ind}<span id=\"{id}\" role=\"img\" aria-label=\"{}\" className=\"inline-flex h-8 w-8 items-center justify-center rounded-md bg-blue-500/15 text-xs font-semibold text-blue-300\">{}</span>",
                escape_jsx(icon_lbl),
                escape_jsx(icon_lbl)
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
                "{ind}<div id=\"{id}\" className=\"overflow-x-auto rounded-lg border border-slate-700\">"
            );
            let _ = writeln!(out, "{ind}  <table className=\"w-full text-left text-xs\">");
            let _ = writeln!(
                out,
                "{ind}    <thead className=\"bg-slate-800/90 text-slate-200\"><tr>"
            );
            for col in &cols {
                let _ = writeln!(
                    out,
                    "{ind}      <th className=\"px-3 py-2 font-semibold\">{}</th>",
                    escape_jsx(col)
                );
            }
            let _ = writeln!(out, "{ind}    </tr></thead>");
            let _ = writeln!(
                out,
                "{ind}    <tbody className=\"divide-y divide-slate-800\">"
            );
            for row in &widget.rows {
                let _ = writeln!(out, "{ind}      <tr className=\"hover:bg-slate-800/40\">");
                for cell in row.iter().take(cols.len()) {
                    let _ = writeln!(
                        out,
                        "{ind}        <td className=\"px-3 py-1.5 text-slate-300\">{}</td>",
                        escape_jsx(cell)
                    );
                }
                let _ = writeln!(out, "{ind}      </tr>");
            }
            let _ = writeln!(out, "{ind}    </tbody>");
            let _ = writeln!(out, "{ind}  </table>");
            let _ = writeln!(out, "{ind}</div>");
        }
        WidgetKind::Chart => {
            let series = widget.chart_series();
            let max_v = series.iter().map(|(_, v)| *v).fold(1.0_f32, f32::max);
            let _ = writeln!(
                out,
                "{ind}<div id=\"{id}\" className=\"rounded-lg border border-slate-700 bg-slate-900/70 p-3 space-y-2\">"
            );
            let _ = writeln!(
                out,
                "{ind}  <div className=\"text-xs font-semibold text-slate-200\">{text} ({})</div>",
                widget.chart_kind.label()
            );
            for (lbl, val) in &series {
                let pct = ((val / max_v) * 100.0).clamp(4.0, 100.0);
                let _ = writeln!(
                    out,
                    "{ind}  <div className=\"flex items-center gap-2 text-xs\"><span className=\"w-14 text-slate-400\">{}</span><div className=\"h-2 flex-1 rounded bg-slate-800\"><div className=\"h-2 rounded bg-blue-500\" style={{{{ width: '{pct:.0}%' }}}} /></div><span className=\"w-10 text-right text-slate-300\">{val:.0}</span></div>",
                    escape_jsx(lbl)
                );
            }
            let _ = writeln!(out, "{ind}</div>");
        }
        WidgetKind::TreeView => {
            let _ = writeln!(
                out,
                "{ind}<details id=\"{id}\" open className=\"rounded-md border border-slate-700 p-2 text-sm\">"
            );
            let _ = writeln!(
                out,
                "{ind}  <summary className=\"cursor-pointer font-medium\">{text}</summary>"
            );
            let _ = writeln!(
                out,
                "{ind}  <ul className=\"mt-1 list-disc pl-5 text-slate-300\">"
            );
            for item in &widget.items {
                let _ = writeln!(out, "{ind}    <li>{}</li>", escape_jsx(item));
            }
            let _ = writeln!(out, "{ind}  </ul>");
            let _ = writeln!(out, "{ind}</details>");
        }
        WidgetKind::StatusBar => {
            let _ = writeln!(
                out,
                "{ind}<footer id=\"{id}\" className=\"mt-auto border-t border-slate-700 pt-2 text-xs text-slate-400\">{text}</footer>"
            );
        }
    }
}

fn render_user_stub_tsx(comp_name: &str, handlers: &BTreeSet<String>) -> String {
    let mut out = String::with_capacity(512);
    let _ = writeln!(out, "import React from \"react\";");
    let _ = writeln!(
        out,
        "import {{ {comp_name}View }} from \"./{comp_name}View\";"
    );
    let _ = writeln!(out);
    let _ = writeln!(out, "export const {comp_name}: React.FC = () => {{");
    for h in handlers {
        let _ = writeln!(out, "  const {h} = () => {{");
        let _ = writeln!(out, "    // TODO: Add event logic");
        let _ = writeln!(out, "  }};");
    }
    let _ = writeln!(out);
    let _ = writeln!(out, "  return (");
    let _ = writeln!(out, "    <{comp_name}View");
    for h in handlers {
        let _ = writeln!(out, "      {h}={{{h}}}");
    }
    let _ = writeln!(out, "    />");
    let _ = writeln!(out, "  );");
    let _ = writeln!(out, "}};");
    out
}
