//! Standalone vector SVG and Markdown specification exporters for Formix `.uidesign.json`.

use crate::document::{compute_layout_rects, CanvasRect};
use crate::schema::{DesignTokens, FormDesign, WidgetKind, WidgetNode};
use std::collections::HashMap;
use std::fmt::Write;

/// Exports a `FormDesign` to a clean, resolution-independent standalone SVG document.
pub fn export_design_to_svg(design: &FormDesign) -> String {
    let rects = compute_layout_rects(&design.root);
    let title_h = 30.0_f32;
    let total_w = design.root.width.max(240.0);
    let total_h = design.root.height.max(180.0) + title_h;
    let tokens = &design.tokens;
    let bg = design
        .root
        .style
        .background
        .map(DesignTokens::rgb_hex)
        .unwrap_or_else(|| DesignTokens::rgb_hex(tokens.surface_color));
    let fg = design
        .root
        .style
        .foreground
        .map(DesignTokens::rgb_hex)
        .unwrap_or_else(|| DesignTokens::rgb_hex(tokens.text_color));
    let primary = DesignTokens::rgb_hex(tokens.primary_color);
    let accent = DesignTokens::rgb_hex(tokens.accent_color);
    let radius = tokens.border_radius;

    let mut svg = String::with_capacity(4096);
    let _ = writeln!(
        svg,
        r#"<svg xmlns="http://www.w3.org/2000/svg" width="{total_w:.0}" height="{total_h:.0}" viewBox="0 0 {total_w:.0} {total_h:.0}">"#
    );
    let _ = writeln!(
        svg,
        r#"  <defs><style>text {{ font-family: {}; fill: {fg}; }}</style></defs>"#,
        xml_escape(&tokens.font_family)
    );
    // Window chrome + surface
    let _ = writeln!(
        svg,
        r#"  <rect x="0" y="0" width="{total_w:.0}" height="{total_h:.0}" rx="{radius:.1}" fill="{bg}" stroke="{primary}" stroke-opacity="0.35" stroke-width="1.5"/>"#
    );
    let _ = writeln!(
        svg,
        r#"  <rect x="0" y="0" width="{total_w:.0}" height="{title_h:.0}" rx="{radius:.1}" fill="{primary}" fill-opacity="0.18"/>"#
    );
    let _ = writeln!(
        svg,
        r#"  <text x="14" y="20" font-size="13" font-weight="600">{}</text>"#,
        xml_escape(&design.root.text)
    );

    let _ = writeln!(svg, r#"  <g transform="translate(0, {title_h:.0})">"#);
    for child in &design.root.children {
        render_widget_svg(child, &rects, tokens, &primary, &accent, &fg, &mut svg);
    }
    let _ = writeln!(svg, "  </g>");
    let _ = writeln!(svg, "</svg>");
    svg
}

fn render_widget_svg(
    node: &WidgetNode,
    rects: &HashMap<String, CanvasRect>,
    tokens: &DesignTokens,
    primary: &str,
    accent: &str,
    default_fg: &str,
    out: &mut String,
) {
    if !node.style.visible {
        return;
    }
    let Some(r) = rects.get(&node.id).copied() else {
        return;
    };
    let rx = tokens.border_radius;
    let fill = node
        .style
        .background
        .map(DesignTokens::rgb_hex)
        .unwrap_or_else(|| match node.kind {
            WidgetKind::Button | WidgetKind::ToggleButton => primary.to_string(),
            WidgetKind::Panel
            | WidgetKind::StackPanel
            | WidgetKind::Grid
            | WidgetKind::GroupBox
            | WidgetKind::ScrollViewer
            | WidgetKind::TabControl
            | WidgetKind::Card => "#262B38".to_string(),
            WidgetKind::MenuBar | WidgetKind::ToolBar | WidgetKind::StatusBar => {
                "#1F2430".to_string()
            }
            _ => "#181C25".to_string(),
        });
    let fg = node
        .style
        .foreground
        .map(DesignTokens::rgb_hex)
        .unwrap_or_else(|| {
            if matches!(node.kind, WidgetKind::Button | WidgetKind::ToggleButton) {
                "#FFFFFF".to_string()
            } else {
                default_fg.to_string()
            }
        });
    let fs = node.style.font_size.max(10.0);
    let label = if !node.text.is_empty() {
        node.text.as_str()
    } else if !node.placeholder.is_empty() {
        node.placeholder.as_str()
    } else {
        node.id.as_str()
    };

    match node.kind {
        WidgetKind::Label | WidgetKind::LinkButton => {
            let color = if node.kind == WidgetKind::LinkButton {
                primary
            } else {
                &fg
            };
            let _ = writeln!(
                out,
                r#"    <text x="{:.1}" y="{:.1}" font-size="{fs:.1}" fill="{color}">{}</text>"#,
                r.x + 2.0,
                r.y + r.height * 0.65,
                xml_escape(label)
            );
        }
        WidgetKind::Separator => {
            let cy = r.y + r.height * 0.5;
            let _ = writeln!(
                out,
                r#"    <line x1="{:.1}" y1="{cy:.1}" x2="{:.1}" y2="{cy:.1}" stroke="{default_fg}" stroke-opacity="0.25" stroke-width="1.5"/>"#,
                r.x,
                r.right()
            );
        }
        WidgetKind::ProgressBar | WidgetKind::Slider => {
            let ratio = node.normalized_value_ratio();
            let bar_h = if node.kind == WidgetKind::Slider {
                6.0
            } else {
                r.height.min(14.0)
            };
            let by = r.y + (r.height - bar_h) * 0.5;
            let _ = writeln!(
                out,
                r##"    <rect x="{:.1}" y="{by:.1}" width="{:.1}" height="{bar_h:.1}" rx="3" fill="#2A3040"/>"##,
                r.x, r.width
            );
            let _ = writeln!(
                out,
                r#"    <rect x="{:.1}" y="{by:.1}" width="{:.1}" height="{bar_h:.1}" rx="3" fill="{accent}"/>"#,
                r.x,
                (r.width * ratio).max(4.0)
            );
        }
        WidgetKind::CheckBox | WidgetKind::RadioButton | WidgetKind::ToggleSwitch => {
            let box_r = if node.kind == WidgetKind::RadioButton {
                9.0
            } else {
                3.0
            };
            let box_fill = if node.checked { accent } else { "#181C25" };
            let _ = writeln!(
                out,
                r#"    <rect x="{:.1}" y="{:.1}" width="18" height="18" rx="{box_r:.1}" fill="{box_fill}" stroke="{primary}" stroke-width="1.2"/>"#,
                r.x + 2.0,
                r.y + (r.height - 18.0) * 0.5
            );
            let _ = writeln!(
                out,
                r#"    <text x="{:.1}" y="{:.1}" font-size="{fs:.1}" fill="{fg}">{}</text>"#,
                r.x + 26.0,
                r.y + r.height * 0.65,
                xml_escape(label)
            );
        }
        WidgetKind::DataGrid => {
            let _ = writeln!(
                out,
                r#"    <rect x="{:.1}" y="{:.1}" width="{:.1}" height="{:.1}" rx="{rx:.1}" fill="{fill}" stroke="{default_fg}" stroke-opacity="0.25" stroke-width="1"/>"#,
                r.x, r.y, r.width, r.height
            );
            let _ = writeln!(
                out,
                r#"    <rect x="{:.1}" y="{:.1}" width="{:.1}" height="24" rx="{rx:.1}" fill="{primary}" fill-opacity="0.22"/>"#,
                r.x, r.y, r.width
            );
            let cols = if node.columns.is_empty() {
                vec!["ID".to_string(), "Name".to_string(), "Status".to_string()]
            } else {
                node.columns.clone()
            };
            let col_w = r.width / (cols.len().max(1) as f32);
            for (ci, col) in cols.iter().enumerate() {
                let _ = writeln!(
                    out,
                    r#"    <text x="{:.1}" y="{:.1}" font-size="11" font-weight="600" fill="{fg}">{}</text>"#,
                    r.x + (ci as f32) * col_w + 8.0,
                    r.y + 16.0,
                    xml_escape(col)
                );
            }
            for (ri, row) in node.rows.iter().take(4).enumerate() {
                let ry = r.y + 42.0 + (ri as f32) * 22.0;
                if ry > r.bottom() - 4.0 {
                    break;
                }
                for (ci, cell) in row.iter().take(cols.len()).enumerate() {
                    let _ = writeln!(
                        out,
                        r#"    <text x="{:.1}" y="{ry:.1}" font-size="11" fill="{fg}" fill-opacity="0.82">{}</text>"#,
                        r.x + (ci as f32) * col_w + 8.0,
                        xml_escape(cell)
                    );
                }
            }
        }
        WidgetKind::Chart => {
            let _ = writeln!(
                out,
                r#"    <rect x="{:.1}" y="{:.1}" width="{:.1}" height="{:.1}" rx="{rx:.1}" fill="{fill}" stroke="{default_fg}" stroke-opacity="0.25" stroke-width="1"/>"#,
                r.x, r.y, r.width, r.height
            );
            let _ = writeln!(
                out,
                r#"    <text x="{:.1}" y="{:.1}" font-size="12" font-weight="600" fill="{fg}">{}</text>"#,
                r.x + 10.0,
                r.y + 18.0,
                xml_escape(label)
            );
            let series = node.chart_series();
            let max_v = series.iter().map(|(_, v)| *v).fold(1.0_f32, f32::max);
            let plot_h = (r.height - 46.0).max(20.0);
            let plot_w = (r.width - 24.0).max(20.0);
            let slot_w = plot_w / (series.len().max(1) as f32);
            for (idx, (lbl, val)) in series.iter().enumerate() {
                let bh = (val / max_v) * plot_h;
                let bx = r.x + 12.0 + (idx as f32) * slot_w + 4.0;
                let by = r.y + 26.0 + (plot_h - bh);
                let _ = writeln!(
                    out,
                    r#"    <rect x="{bx:.1}" y="{by:.1}" width="{:.1}" height="{bh:.1}" rx="2" fill="{primary}"/>"#,
                    (slot_w - 8.0).max(6.0)
                );
                let _ = writeln!(
                    out,
                    r#"    <text x="{:.1}" y="{:.1}" font-size="9" text-anchor="middle" fill="{fg}" fill-opacity="0.75">{}</text>"#,
                    bx + (slot_w - 8.0).max(6.0) * 0.5,
                    r.bottom() - 5.0,
                    xml_escape(lbl)
                );
            }
        }
        WidgetKind::Icon => {
            let _ = writeln!(
                out,
                r#"    <circle cx="{:.1}" cy="{:.1}" r="{:.1}" fill="{primary}" fill-opacity="0.20" stroke="{primary}" stroke-width="1.2"/>"#,
                r.center_x(),
                r.center_y(),
                (r.width.min(r.height) * 0.45).max(6.0)
            );
            let icon_lbl = if node.icon_name.is_empty() {
                label
            } else {
                node.icon_name.as_str()
            };
            let _ = writeln!(
                out,
                r#"    <text x="{:.1}" y="{:.1}" font-size="10" text-anchor="middle" fill="{fg}">{}</text>"#,
                r.center_x(),
                r.center_y() + 3.5,
                xml_escape(icon_lbl)
            );
        }
        WidgetKind::Button | WidgetKind::ToggleButton => {
            let _ = writeln!(
                out,
                r#"    <rect x="{:.1}" y="{:.1}" width="{:.1}" height="{:.1}" rx="{rx:.1}" fill="{fill}"/>"#,
                r.x, r.y, r.width, r.height
            );
            let _ = writeln!(
                out,
                r#"    <text x="{:.1}" y="{:.1}" font-size="{fs:.1}" font-weight="600" text-anchor="middle" fill="{fg}">{}</text>"#,
                r.center_x(),
                r.center_y() + fs * 0.35,
                xml_escape(label)
            );
        }
        _ => {
            let _ = writeln!(
                out,
                r#"    <rect x="{:.1}" y="{:.1}" width="{:.1}" height="{:.1}" rx="{rx:.1}" fill="{fill}" stroke="{default_fg}" stroke-opacity="0.22" stroke-width="1"/>"#,
                r.x, r.y, r.width, r.height
            );
            let ty = if node.kind.is_container() {
                r.y + 16.0
            } else {
                r.center_y() + fs * 0.35
            };
            let _ = writeln!(
                out,
                r#"    <text x="{:.1}" y="{ty:.1}" font-size="{fs:.1}" fill="{fg}">{}</text>"#,
                r.x + 10.0,
                xml_escape(label)
            );
        }
    }

    for child in &node.children {
        render_widget_svg(child, rects, tokens, primary, accent, default_fg, out);
    }
}

/// Exports a `FormDesign` to a clean Markdown specification table (widgets, data model, validation, events).
pub fn export_design_to_markdown(design: &FormDesign) -> String {
    let mut md = String::with_capacity(2048);
    let _ = writeln!(md, "# {} — Form Specification\n", design.name);
    let _ = writeln!(md, "- **Window Title:** {}", design.root.text);
    let _ = writeln!(
        md,
        "- **Dimensions:** {:.0} × {:.0} px",
        design.root.width, design.root.height
    );
    let _ = writeln!(
        md,
        "- **Design Tokens:** Primary `{}` · Surface `{}` · Accent `{}` · Radius `{:.0}px`\n",
        DesignTokens::rgb_hex(design.tokens.primary_color),
        DesignTokens::rgb_hex(design.tokens.surface_color),
        DesignTokens::rgb_hex(design.tokens.accent_color),
        design.tokens.border_radius
    );

    let fields = design.effective_model_fields();
    if !fields.is_empty() {
        let _ = writeln!(md, "## Data Model (`model_fields`)\n");
        let _ = writeln!(md, "| Field | Type | Default |");
        let _ = writeln!(md, "| :--- | :--- | :--- |");
        for f in &fields {
            let _ = writeln!(
                md,
                "| `{}` | `{:?}` | `{}` |",
                f.name, f.field_type, f.default_value
            );
        }
        let _ = writeln!(md);
    }

    if !design.i18n_strings.is_empty() {
        let _ = writeln!(md, "## Localization (`i18n_strings`)\n");
        let _ = writeln!(md, "| Locale | Widget ID | Text |");
        let _ = writeln!(md, "| :--- | :--- | :--- |");
        for (locale, entries) in &design.i18n_strings {
            for (wid, txt) in entries {
                let _ = writeln!(md, "| `{locale}` | `{wid}` | {} |", txt.replace('|', "\\|"));
            }
        }
        let _ = writeln!(md);
    }

    let _ = writeln!(md, "## Controls & Hierarchy\n");
    let _ = writeln!(
        md,
        "| ID | Type | Text / Placeholder | Binding | Validation | Route | Tab | Events |"
    );
    let _ = writeln!(
        md,
        "| :--- | :--- | :--- | :--- | :--- | :--- | :--- | :--- |"
    );
    collect_md_rows(&design.root, 0, &mut md);
    md
}

fn collect_md_rows(node: &WidgetNode, depth: usize, out: &mut String) {
    let indent = if depth == 0 {
        String::new()
    } else {
        format!("{}↳ ", "  ".repeat(depth - 1))
    };
    let display = if !node.text.is_empty() {
        node.text.as_str()
    } else {
        node.placeholder.as_str()
    };
    let binding = if node.bind_field.is_empty() {
        "—".to_string()
    } else {
        format!("`{}`", node.bind_field)
    };
    let mut rules = Vec::new();
    if node.validation.required {
        rules.push("required".to_string());
    }
    if let Some(min) = node.validation.min_length {
        rules.push(format!("min:{min}"));
    }
    if let Some(max) = node.validation.max_length {
        rules.push(format!("max:{max}"));
    }
    if !node.validation.pattern.is_empty() {
        rules.push(format!("regex:`{}`", node.validation.pattern));
    }
    let validation = if rules.is_empty() {
        "—".to_string()
    } else {
        rules.join(", ")
    };
    let tab = node
        .tab_index
        .map(|i| i.to_string())
        .unwrap_or_else(|| "—".to_string());
    let events = if node.events.is_empty() {
        "—".to_string()
    } else {
        node.events
            .iter()
            .map(|(k, v)| format!("`{k}`→`{v}`"))
            .collect::<Vec<_>>()
            .join(", ")
    };

    let route = if node.navigate_to.is_empty() {
        "—".to_string()
    } else {
        format!("`{}`", node.navigate_to)
    };
    let _ = writeln!(
        out,
        "| `{indent}{}` | `{:?}` | {} | {} | {} | {} | {} | {} |",
        node.id,
        node.kind,
        display.replace('|', "\\|"),
        binding,
        validation,
        route,
        tab,
        events
    );
    for child in &node.children {
        collect_md_rows(child, depth + 1, out);
    }
}

fn xml_escape(input: &str) -> String {
    input
        .replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace('\'', "&apos;")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::templates::{build_form_template, FormTemplateKind};

    #[test]
    fn exports_svg_and_markdown_cleanly() {
        let mut form = build_form_template(FormTemplateKind::LoginForm, "LoginForm");
        if let Some(first) = form.root.children.first_mut() {
            first.bind_field = "username".to_string();
            first.validation.required = true;
        }
        let svg = export_design_to_svg(&form);
        assert!(svg.starts_with("<svg "));
        assert!(svg.contains("</svg>"));
        assert!(svg.contains("Sign In"));

        let md = export_design_to_markdown(&form);
        assert!(md.contains("# LoginForm"));
        assert!(md.contains("`username`"));
        assert!(md.contains("required"));
    }
}
