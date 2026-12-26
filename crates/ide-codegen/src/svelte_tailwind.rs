use crate::error::CodegenError;
use crate::util::{
    escape_html_attr, escape_string_literal, sanitize_ident, to_pascal_ident, AUTO_GENERATED_HEADER,
};
use crate::{CodeGenerator, GeneratedFile, GeneratedFiles, UiDocument};
use ide_designer::{DesignTokens, ModelFieldType, Orientation, WidgetKind, WidgetNode};
use std::collections::BTreeSet;
use std::fmt::Write as _;
use std::path::PathBuf;

/// Generates modern Svelte 5 (Runes) + TypeScript + Tailwind CSS components from `.uidesign.json`:
/// - `src/<FormName>View.svelte` (`designer_file` — always regenerated)
/// - `src/<FormName>Handlers.ts` (`user_stub_file` — created only when absent; preserves user logic)
pub struct SvelteTailwindGenerator;

impl CodeGenerator for SvelteTailwindGenerator {
    fn target_id(&self) -> &str {
        "svelte_tailwind"
    }

    fn display_name(&self) -> &str {
        "Svelte 5 + Tailwind (.svelte)"
    }

    fn generate(&self, doc: &UiDocument, form_name: &str) -> Result<GeneratedFiles, CodegenError> {
        let comp_name = to_pascal_ident(form_name, "MainForm");

        let mut handlers: BTreeSet<String> = BTreeSet::new();
        collect_svelte_handlers(&doc.root, &mut handlers);

        let view_svelte = render_view_svelte(doc, &comp_name, &handlers);
        let stub_ts = render_user_stub_ts(&comp_name, &handlers);

        Ok(GeneratedFiles {
            designer_file: GeneratedFile {
                relative_path: PathBuf::from(format!("src/{comp_name}View.svelte")),
                content: view_svelte,
            },
            user_stub_file: GeneratedFile {
                relative_path: PathBuf::from(format!("src/{comp_name}Handlers.ts")),
                content: stub_ts,
            },
        })
    }
}

fn collect_svelte_handlers(node: &WidgetNode, handlers: &mut BTreeSet<String>) {
    for handler in node.events.values() {
        let clean = sanitize_ident(handler, "onEvent");
        if !clean.is_empty() {
            handlers.insert(clean);
        }
    }
    for child in &node.children {
        collect_svelte_handlers(child, handlers);
    }
}

fn escape_svelte_text(raw: &str) -> String {
    raw.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('{', "&#123;")
        .replace('}', "&#125;")
}

fn collect_validation_rules(
    node: &WidgetNode,
    out: &mut Vec<(String, String, bool, Option<usize>)>,
) {
    if node.validation.required || node.validation.min_length.is_some() {
        let field = if !node.bind_field.trim().is_empty() {
            sanitize_ident(&node.bind_field, "field")
        } else {
            sanitize_ident(&node.id, "field")
        };
        let msg = if node.validation.error_message.trim().is_empty() {
            format!("{} is required", node.id)
        } else {
            node.validation.error_message.clone()
        };
        out.push((
            field,
            msg,
            node.validation.required,
            node.validation.min_length,
        ));
    }
    for child in &node.children {
        collect_validation_rules(child, out);
    }
}

fn render_view_svelte(doc: &UiDocument, comp_name: &str, handlers: &BTreeSet<String>) -> String {
    let mut out = String::with_capacity(4096);
    let w = doc.root.width.max(320.0);
    let model_fields = doc.effective_model_fields();

    let primary_hex = DesignTokens::rgb_hex(doc.tokens.primary_color);
    let surface_hex = DesignTokens::rgb_hex(doc.tokens.surface_color);
    let text_hex = DesignTokens::rgb_hex(doc.tokens.text_color);
    let accent_hex = DesignTokens::rgb_hex(doc.tokens.accent_color);
    let danger_hex = DesignTokens::rgb_hex(doc.tokens.danger_color);

    let _ = writeln!(out, "<!-- {AUTO_GENERATED_HEADER} -->");
    let _ = writeln!(out, "<script module lang=\"ts\">");
    let _ = writeln!(out, "  export const {comp_name}Tokens = {{");
    let _ = writeln!(out, "    primary: \"{primary_hex}\",");
    let _ = writeln!(out, "    surface: \"{surface_hex}\",");
    let _ = writeln!(out, "    text: \"{text_hex}\",");
    let _ = writeln!(out, "    accent: \"{accent_hex}\",");
    let _ = writeln!(out, "    danger: \"{danger_hex}\",");
    let _ = writeln!(out, "    borderRadius: {:.0},", doc.tokens.border_radius);
    let _ = writeln!(out, "  }} as const;");
    let _ = writeln!(out);

    if !model_fields.is_empty() {
        let _ = writeln!(out, "  export interface {comp_name}Model {{");
        for f in &model_fields {
            let fname = sanitize_ident(&f.name, "field");
            let ty = match f.field_type {
                ModelFieldType::String => "string",
                ModelFieldType::Int | ModelFieldType::Float => "number",
                ModelFieldType::Bool => "boolean",
            };
            let _ = writeln!(out, "    {fname}: {ty};");
        }
        let _ = writeln!(out, "  }}");
        let _ = writeln!(out);
    }

    if !doc.i18n_strings.is_empty() {
        let i18n_json =
            serde_json::to_string_pretty(&doc.i18n_strings).unwrap_or_else(|_| "{}".to_string());
        let _ = writeln!(
            out,
            "  export const {comp_name}I18n: Record<string, Record<string, string>> = {i18n_json};"
        );
    }
    let _ = writeln!(out, "</script>");
    let _ = writeln!(out);
    let _ = writeln!(out, "<script lang=\"ts\">");
    let _ = writeln!(
        out,
        "  import {{ create{comp_name}Handlers, type {comp_name}Handlers }} from \"./{comp_name}Handlers\";"
    );
    let _ = writeln!(out);

    let _ = writeln!(out, "  interface Props {{");
    let _ = writeln!(out, "    handlers?: Partial<{comp_name}Handlers>;");
    let _ = writeln!(out, "    onNavigate?: (route: string) => void;");
    let _ = writeln!(out, "  }}");
    let _ = writeln!(out);
    let _ = writeln!(
        out,
        "  let {{ handlers = {{}}, onNavigate }}: Props = $props();"
    );
    let _ = writeln!(
        out,
        "  const activeHandlers: {comp_name}Handlers = {{ ...create{comp_name}Handlers(), ...handlers }};"
    );

    if !model_fields.is_empty() {
        let _ = writeln!(out);
        let _ = writeln!(out, "  let model = $state<{comp_name}Model>({{");
        for f in &model_fields {
            let fname = sanitize_ident(&f.name, "field");
            let init = match f.field_type {
                ModelFieldType::String => {
                    format!("\"{}\"", escape_string_literal(&f.default_value))
                }
                ModelFieldType::Int => f
                    .default_value
                    .trim()
                    .parse::<i64>()
                    .unwrap_or(0)
                    .to_string(),
                ModelFieldType::Float => {
                    let v = f.default_value.trim().parse::<f64>().unwrap_or(0.0);
                    format!("{v}")
                }
                ModelFieldType::Bool => {
                    if f.default_value.trim().eq_ignore_ascii_case("true") {
                        "true".to_string()
                    } else {
                        "false".to_string()
                    }
                }
            };
            let _ = writeln!(out, "    {fname}: {init},");
        }
        let _ = writeln!(out, "  }});");
    }

    let mut rules = Vec::new();
    collect_validation_rules(&doc.root, &mut rules);
    let _ = writeln!(out);
    let _ = writeln!(out, "  export function validateForm(): string[] {{");
    let _ = writeln!(out, "    const errors: string[] = [];");
    if !model_fields.is_empty() {
        let model_names: BTreeSet<String> = model_fields
            .iter()
            .map(|f| sanitize_ident(&f.name, "field"))
            .collect();
        for (field, msg, req, min_len) in &rules {
            if !model_names.contains(field) {
                continue;
            }
            let emsg = escape_string_literal(msg);
            if *req {
                let _ = writeln!(
                    out,
                    "    if (!String(model.{field} ?? \"\").trim()) errors.push(\"{emsg}\");"
                );
            }
            if let Some(min) = min_len {
                let _ = writeln!(
                    out,
                    "    if (String(model.{field} ?? \"\").length < {min}) errors.push(\"{emsg}\");"
                );
            }
        }
    }
    let _ = writeln!(out, "    return errors;");
    let _ = writeln!(out, "  }}");

    // Reference `handlers` cleanly if empty to keep unused lints quiet in user projects
    let _ = handlers;
    let _ = writeln!(out, "</script>");
    let _ = writeln!(out);
    let _ = writeln!(
        out,
        "<main class=\"mx-auto w-full max-w-[{w:.0}px] rounded-xl border border-slate-700 bg-slate-900 p-5 text-slate-100 shadow-2xl flex flex-col gap-3\" style=\"--formix-primary: {primary_hex}; --formix-surface: {surface_hex}; --formix-accent: {accent_hex}; --formix-danger: {danger_hex};\">"
    );
    for child in &doc.root.children {
        emit_widget_svelte(&mut out, child, 1, !model_fields.is_empty());
    }
    let _ = writeln!(out, "</main>");
    out
}

fn emit_widget_svelte(out: &mut String, widget: &WidgetNode, depth: usize, has_model: bool) {
    if !widget.style.visible {
        return;
    }
    let ind = "  ".repeat(depth);
    let id = escape_html_attr(&widget.id);
    let text = escape_svelte_text(&widget.text);
    let placeholder = escape_html_attr(&widget.placeholder);
    let disabled_attr = if widget.style.enabled {
        ""
    } else {
        " disabled"
    };
    let aria_attr = if widget.accessible_name.trim().is_empty() {
        String::new()
    } else {
        format!(
            " aria-label=\"{}\"",
            escape_html_attr(&widget.accessible_name)
        )
    };
    let required_attr = if widget.validation.required {
        " required"
    } else {
        ""
    };

    let ev_call = |key: &str| -> Option<String> {
        widget
            .events
            .get(key)
            .map(|h| format!("activeHandlers.{}()", sanitize_ident(h, "onEvent")))
    };

    let click_attr = || -> String {
        let mut stmts = Vec::new();
        if let Some(call) = ev_call("on_click") {
            stmts.push(call);
        }
        if !widget.navigate_to.trim().is_empty() {
            let route = escape_string_literal(widget.navigate_to.trim());
            stmts.push(format!("onNavigate?.(\"{route}\")"));
        }
        if stmts.is_empty() {
            String::new()
        } else {
            format!(" onclick={{() => {{ {}; }}}}", stmts.join("; "))
        }
    };

    let bind_value = || -> String {
        if has_model && !widget.bind_field.trim().is_empty() {
            let field = sanitize_ident(&widget.bind_field, "field");
            format!(" bind:value={{model.{field}}}")
        } else {
            String::new()
        }
    };

    let bind_checked = || -> String {
        if has_model && !widget.bind_field.trim().is_empty() {
            let field = sanitize_ident(&widget.bind_field, "field");
            format!(" bind:checked={{model.{field}}}")
        } else if widget.checked {
            " checked".to_string()
        } else {
            String::new()
        }
    };

    match widget.kind {
        WidgetKind::Window | WidgetKind::Panel => {
            let _ = writeln!(
                out,
                "{ind}<section id=\"{id}\" class=\"rounded-lg border border-slate-700 bg-slate-800/60 p-3 flex flex-col gap-2\">"
            );
            for child in &widget.children {
                emit_widget_svelte(out, child, depth + 1, has_model);
            }
            let _ = writeln!(out, "{ind}</section>");
        }
        WidgetKind::StackPanel => {
            let dir = match widget.layout_props.stack_panel.orientation {
                Orientation::Horizontal => "flex-row items-center",
                Orientation::Vertical => "flex-col",
            };
            let _ = writeln!(out, "{ind}<div id=\"{id}\" class=\"flex {dir} gap-2\">");
            for child in &widget.children {
                emit_widget_svelte(out, child, depth + 1, has_model);
            }
            let _ = writeln!(out, "{ind}</div>");
        }
        WidgetKind::Grid => {
            let cols = widget.layout_props.grid.columns.len().clamp(1, 12);
            let _ = writeln!(
                out,
                "{ind}<div id=\"{id}\" class=\"grid grid-cols-{cols} gap-2\">"
            );
            for child in &widget.children {
                emit_widget_svelte(out, child, depth + 1, has_model);
            }
            let _ = writeln!(out, "{ind}</div>");
        }
        WidgetKind::GroupBox => {
            let _ = writeln!(
                out,
                "{ind}<fieldset id=\"{id}\" class=\"rounded-lg border border-slate-700 p-3 flex flex-col gap-2\">"
            );
            let _ = writeln!(
                out,
                "{ind}  <legend class=\"px-1 text-xs font-semibold text-slate-400\">{text}</legend>"
            );
            for child in &widget.children {
                emit_widget_svelte(out, child, depth + 1, has_model);
            }
            let _ = writeln!(out, "{ind}</fieldset>");
        }
        WidgetKind::ScrollViewer => {
            let _ = writeln!(
                out,
                "{ind}<div id=\"{id}\" class=\"max-h-72 overflow-y-auto rounded-lg border border-slate-700 p-2 flex flex-col gap-2\">"
            );
            for child in &widget.children {
                emit_widget_svelte(out, child, depth + 1, has_model);
            }
            let _ = writeln!(out, "{ind}</div>");
        }
        WidgetKind::TabControl => {
            let _ = writeln!(
                out,
                "{ind}<div id=\"{id}\" class=\"rounded-lg border border-slate-700 p-3 flex flex-col gap-2\">"
            );
            let _ = writeln!(
                out,
                "{ind}  <div class=\"flex gap-2 border-b border-slate-700 pb-2 text-xs\">"
            );
            for (idx, item) in widget.items.iter().enumerate() {
                let cls = if idx == widget.selected_index {
                    "rounded bg-blue-600 px-2.5 py-1 font-medium text-white"
                } else {
                    "rounded px-2.5 py-1 text-slate-400 hover:bg-slate-800"
                };
                let _ = writeln!(
                    out,
                    "{ind}    <span class=\"{cls}\">{}</span>",
                    escape_svelte_text(item)
                );
            }
            let _ = writeln!(out, "{ind}  </div>");
            for child in &widget.children {
                emit_widget_svelte(out, child, depth + 1, has_model);
            }
            let _ = writeln!(out, "{ind}</div>");
        }
        WidgetKind::Card => {
            let _ = writeln!(
                out,
                "{ind}<article id=\"{id}\" class=\"rounded-xl border border-slate-700/80 bg-slate-800/80 p-4 shadow-md flex flex-col gap-2\"{}>",
                click_attr()
            );
            if !text.is_empty() {
                let _ = writeln!(
                    out,
                    "{ind}  <h3 class=\"text-sm font-semibold text-slate-100\">{text}</h3>"
                );
            }
            for child in &widget.children {
                emit_widget_svelte(out, child, depth + 1, has_model);
            }
            let _ = writeln!(out, "{ind}</article>");
        }
        WidgetKind::MenuBar => {
            let _ = writeln!(
                out,
                "{ind}<nav id=\"{id}\" class=\"flex gap-3 border-b border-slate-700 pb-2 text-xs text-slate-300\">"
            );
            for item in &widget.items {
                let _ = writeln!(
                    out,
                    "{ind}  <button type=\"button\" class=\"hover:text-white\">{}</button>",
                    escape_svelte_text(item)
                );
            }
            let _ = writeln!(out, "{ind}</nav>");
        }
        WidgetKind::ToolBar => {
            let _ = writeln!(
                out,
                "{ind}<div id=\"{id}\" role=\"toolbar\" class=\"flex flex-wrap gap-2 rounded-md bg-slate-800/80 p-1.5\">"
            );
            for item in &widget.items {
                let _ = writeln!(
                    out,
                    "{ind}  <button type=\"button\" class=\"rounded bg-slate-700 px-2.5 py-1 text-xs hover:bg-slate-600\">{}</button>",
                    escape_svelte_text(item)
                );
            }
            let _ = writeln!(out, "{ind}</div>");
        }
        WidgetKind::Button => {
            let _ = writeln!(
                out,
                "{ind}<button id=\"{id}\" type=\"button\" class=\"rounded-md bg-blue-600 px-4 py-2 text-sm font-medium text-white hover:bg-blue-500 disabled:opacity-50\"{aria_attr}{disabled_attr}{}>{text}</button>",
                click_attr()
            );
        }
        WidgetKind::ToggleButton => {
            let on = ev_call("on_checked_changed")
                .map(|c| format!(" onclick={{() => {{ {c}; }}}}"))
                .unwrap_or_default();
            let _ = writeln!(
                out,
                "{ind}<button id=\"{id}\" type=\"button\" aria-pressed=\"{}\" class=\"rounded-md border border-blue-500 px-3 py-1.5 text-sm text-blue-200 hover:bg-blue-600/20\"{disabled_attr}{on}>{text}</button>",
                widget.checked
            );
        }
        WidgetKind::LinkButton => {
            let _ = writeln!(
                out,
                "{ind}<a id=\"{id}\" href=\"#\" class=\"text-sm text-blue-400 underline hover:text-blue-300\"{}>{text}</a>",
                click_attr()
            );
        }
        WidgetKind::Label => {
            let _ = writeln!(
                out,
                "{ind}<span id=\"{id}\" class=\"text-sm text-slate-200\">{text}</span>"
            );
        }
        WidgetKind::TextBox => {
            let on = ev_call("on_text_changed")
                .map(|c| format!(" oninput={{() => {{ {c}; }}}}"))
                .unwrap_or_default();
            let _ = writeln!(
                out,
                "{ind}<input id=\"{id}\" type=\"text\" placeholder=\"{placeholder}\" class=\"w-full rounded-md border border-slate-600 bg-slate-950 px-3 py-2 text-sm text-slate-100 focus:border-blue-500 focus:outline-none\"{aria_attr}{required_attr}{disabled_attr}{}{on} />",
                bind_value()
            );
        }
        WidgetKind::PasswordBox => {
            let on = ev_call("on_text_changed")
                .map(|c| format!(" oninput={{() => {{ {c}; }}}}"))
                .unwrap_or_default();
            let _ = writeln!(
                out,
                "{ind}<input id=\"{id}\" type=\"password\" placeholder=\"{placeholder}\" class=\"w-full rounded-md border border-slate-600 bg-slate-950 px-3 py-2 text-sm text-slate-100 focus:border-blue-500 focus:outline-none\"{aria_attr}{required_attr}{disabled_attr}{}{on} />",
                bind_value()
            );
        }
        WidgetKind::TextArea => {
            let on = ev_call("on_text_changed")
                .map(|c| format!(" oninput={{() => {{ {c}; }}}}"))
                .unwrap_or_default();
            let _ = writeln!(
                out,
                "{ind}<textarea id=\"{id}\" rows=\"4\" placeholder=\"{placeholder}\" class=\"w-full rounded-md border border-slate-600 bg-slate-950 px-3 py-2 text-sm text-slate-100 focus:border-blue-500 focus:outline-none\"{aria_attr}{required_attr}{disabled_attr}{}{on}>{text}</textarea>",
                bind_value()
            );
        }
        WidgetKind::NumericUpDown => {
            let on = ev_call("on_value_changed")
                .map(|c| format!(" oninput={{() => {{ {c}; }}}}"))
                .unwrap_or_default();
            let _ = writeln!(
                out,
                "{ind}<input id=\"{id}\" type=\"number\" min=\"{}\" max=\"{}\" value=\"{}\" class=\"w-36 rounded-md border border-slate-600 bg-slate-950 px-3 py-1.5 text-sm text-slate-100\"{disabled_attr}{on} />",
                widget.min_value, widget.max_value, widget.value
            );
        }
        WidgetKind::CheckBox => {
            let on = ev_call("on_checked_changed")
                .map(|c| format!(" onchange={{() => {{ {c}; }}}}"))
                .unwrap_or_default();
            let _ = writeln!(
                out,
                "{ind}<label class=\"inline-flex items-center gap-2 text-sm text-slate-200\"><input id=\"{id}\" type=\"checkbox\" class=\"h-4 w-4 accent-blue-500\"{disabled_attr}{}{on} />{text}</label>",
                bind_checked()
            );
        }
        WidgetKind::RadioButton => {
            let on = ev_call("on_checked_changed")
                .map(|c| format!(" onchange={{() => {{ {c}; }}}}"))
                .unwrap_or_default();
            let _ = writeln!(
                out,
                "{ind}<label class=\"inline-flex items-center gap-2 text-sm text-slate-200\"><input id=\"{id}\" type=\"radio\" class=\"h-4 w-4 accent-blue-500\"{disabled_attr}{on} />{text}</label>"
            );
        }
        WidgetKind::ToggleSwitch => {
            let on = ev_call("on_checked_changed")
                .map(|c| format!(" onchange={{() => {{ {c}; }}}}"))
                .unwrap_or_default();
            let _ = writeln!(
                out,
                "{ind}<label class=\"inline-flex items-center gap-2 text-sm text-slate-200\"><input id=\"{id}\" type=\"checkbox\" role=\"switch\" class=\"h-4 w-8 accent-blue-500\"{disabled_attr}{}{on} />{text}</label>",
                bind_checked()
            );
        }
        WidgetKind::ComboBox => {
            let on = ev_call("on_selection_changed")
                .map(|c| format!(" onchange={{() => {{ {c}; }}}}"))
                .unwrap_or_default();
            let _ = writeln!(
                out,
                "{ind}<select id=\"{id}\" class=\"rounded-md border border-slate-600 bg-slate-950 px-3 py-2 text-sm text-slate-100\"{disabled_attr}{on}>"
            );
            for item in &widget.items {
                let _ = writeln!(out, "{ind}  <option>{}</option>", escape_svelte_text(item));
            }
            let _ = writeln!(out, "{ind}</select>");
        }
        WidgetKind::DatePicker => {
            let on = ev_call("on_date_changed")
                .or_else(|| ev_call("on_text_changed"))
                .map(|c| format!(" onchange={{() => {{ {c}; }}}}"))
                .unwrap_or_default();
            let _ = writeln!(
                out,
                "{ind}<input id=\"{id}\" type=\"date\" class=\"rounded-md border border-slate-600 bg-slate-950 px-3 py-1.5 text-sm text-slate-100\"{disabled_attr}{on} />"
            );
        }
        WidgetKind::Slider => {
            let on = ev_call("on_value_changed")
                .map(|c| format!(" oninput={{() => {{ {c}; }}}}"))
                .unwrap_or_default();
            let _ = writeln!(
                out,
                "{ind}<input id=\"{id}\" type=\"range\" min=\"{}\" max=\"{}\" value=\"{}\" class=\"w-full accent-blue-500\"{disabled_attr}{on} />",
                widget.min_value, widget.max_value, widget.value
            );
        }
        WidgetKind::ProgressBar => {
            let pct = (widget.progress.clamp(0.0, 1.0) * 100.0).round() as u32;
            let _ = writeln!(
                out,
                "{ind}<progress id=\"{id}\" max=\"100\" value=\"{pct}\" class=\"h-2.5 w-full overflow-hidden rounded-full accent-blue-500\"></progress>"
            );
        }
        WidgetKind::ListBox => {
            let on = ev_call("on_selection_changed")
                .map(|c| format!(" onchange={{() => {{ {c}; }}}}"))
                .unwrap_or_default();
            let _ = writeln!(
                out,
                "{ind}<select id=\"{id}\" size=\"4\" class=\"w-full rounded-md border border-slate-700 bg-slate-950 p-1 text-sm text-slate-200\"{disabled_attr}{on}>"
            );
            for item in &widget.items {
                let _ = writeln!(out, "{ind}  <option>{}</option>", escape_svelte_text(item));
            }
            let _ = writeln!(out, "{ind}</select>");
        }
        WidgetKind::Image => {
            let _ = writeln!(
                out,
                "{ind}<div id=\"{id}\" class=\"flex h-32 items-center justify-center rounded-lg border border-dashed border-slate-600 bg-slate-800/50 text-xs text-slate-400\">{text}</div>"
            );
        }
        WidgetKind::Icon => {
            let icon_lbl = if widget.icon_name.is_empty() {
                text.as_str()
            } else {
                widget.icon_name.as_str()
            };
            let _ = writeln!(
                out,
                "{ind}<span id=\"{id}\" role=\"img\" aria-label=\"{}\" class=\"inline-flex h-8 w-8 items-center justify-center rounded-md bg-blue-500/15 text-xs font-semibold text-blue-300\">{}</span>",
                escape_svelte_text(icon_lbl),
                escape_svelte_text(icon_lbl)
            );
        }
        WidgetKind::Separator => {
            let _ = writeln!(out, "{ind}<hr id=\"{id}\" class=\"border-slate-700\" />");
        }
        WidgetKind::DataGrid => {
            let cols = if widget.columns.is_empty() {
                vec!["ID".to_string(), "Name".to_string(), "Status".to_string()]
            } else {
                widget.columns.clone()
            };
            let _ = writeln!(
                out,
                "{ind}<div id=\"{id}\" class=\"overflow-x-auto rounded-lg border border-slate-700\">"
            );
            let _ = writeln!(out, "{ind}  <table class=\"w-full text-left text-xs\">");
            let _ = writeln!(
                out,
                "{ind}    <thead class=\"bg-slate-800/90 text-slate-200\"><tr>"
            );
            for col in &cols {
                let _ = writeln!(
                    out,
                    "{ind}      <th class=\"px-3 py-2 font-semibold\">{}</th>",
                    escape_svelte_text(col)
                );
            }
            let _ = writeln!(out, "{ind}    </tr></thead>");
            let _ = writeln!(out, "{ind}    <tbody class=\"divide-y divide-slate-800\">");
            for row in &widget.rows {
                let _ = writeln!(out, "{ind}      <tr class=\"hover:bg-slate-800/40\">");
                for cell in row.iter().take(cols.len()) {
                    let _ = writeln!(
                        out,
                        "{ind}        <td class=\"px-3 py-1.5 text-slate-300\">{}</td>",
                        escape_svelte_text(cell)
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
                "{ind}<div id=\"{id}\" class=\"rounded-lg border border-slate-700 bg-slate-900/70 p-3 space-y-2\">"
            );
            let _ = writeln!(
                out,
                "{ind}  <div class=\"text-xs font-semibold text-slate-200\">{text} ({})</div>",
                widget.chart_kind.label()
            );
            for (lbl, val) in &series {
                let pct = ((val / max_v) * 100.0).clamp(4.0, 100.0);
                let _ = writeln!(
                    out,
                    "{ind}  <div class=\"flex items-center gap-2 text-xs\"><span class=\"w-14 text-slate-400\">{}</span><div class=\"h-2 flex-1 rounded bg-slate-800\"><div class=\"h-2 rounded bg-blue-500\" style=\"width: {pct:.0}%\"></div></div><span class=\"w-10 text-right text-slate-300\">{val:.0}</span></div>",
                    escape_svelte_text(lbl)
                );
            }
            let _ = writeln!(out, "{ind}</div>");
        }
        WidgetKind::TreeView => {
            let _ = writeln!(
                out,
                "{ind}<details id=\"{id}\" open class=\"rounded-md border border-slate-700 p-2 text-sm\">"
            );
            let _ = writeln!(
                out,
                "{ind}  <summary class=\"cursor-pointer font-medium\">{text}</summary>"
            );
            let _ = writeln!(
                out,
                "{ind}  <ul class=\"mt-1 list-disc pl-5 text-slate-300\">"
            );
            for item in &widget.items {
                let _ = writeln!(out, "{ind}    <li>{}</li>", escape_svelte_text(item));
            }
            let _ = writeln!(out, "{ind}  </ul>");
            let _ = writeln!(out, "{ind}</details>");
        }
        WidgetKind::StatusBar => {
            let _ = writeln!(
                out,
                "{ind}<footer id=\"{id}\" class=\"mt-auto border-t border-slate-700 pt-2 text-xs text-slate-400\">{text}</footer>"
            );
        }
    }
}

fn render_user_stub_ts(comp_name: &str, handlers: &BTreeSet<String>) -> String {
    let mut out = String::with_capacity(512);
    let _ = writeln!(out, "export interface {comp_name}Handlers {{");
    for h in handlers {
        let _ = writeln!(out, "  {h}: () => void;");
    }
    let _ = writeln!(out, "}}");
    let _ = writeln!(out);
    let _ = writeln!(
        out,
        "export function create{comp_name}Handlers(): {comp_name}Handlers {{"
    );
    let _ = writeln!(out, "  return {{");
    for h in handlers {
        let _ = writeln!(out, "    {h}() {{");
        let _ = writeln!(out, "      // TODO: Add event logic");
        let _ = writeln!(out, "    }},");
    }
    let _ = writeln!(out, "  }};");
    let _ = writeln!(out, "}}");
    out
}
