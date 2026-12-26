//! Non-destructive Code → Canvas reverse synchronization.
//!
//! Parses text, placeholder, aria-label, and window title edits made in generated
//! HTML, React TSX, Svelte 5 `.svelte`, or Slint `.slint` files and merges them
//! back into an existing `FormDesign` without disturbing coordinates, layout props,
//! data bindings, tokens, or event handlers.

use crate::schema::{FormDesign, WidgetKind, WidgetNode};
use std::collections::HashMap;

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct CodeSyncReport {
    pub updated_widgets: Vec<String>,
    pub updated_fields: usize,
}

#[derive(Debug, Default)]
struct ExtractedProps {
    text: Option<String>,
    placeholder: Option<String>,
    aria_label: Option<String>,
}

/// Synchronizes edited text, placeholder, aria-label, and window title properties from
/// generated markup/code back into `design`.
pub fn sync_code_to_design(code: &str, design: &mut FormDesign) -> CodeSyncReport {
    let mut report = CodeSyncReport::default();

    // 1. Window title sync (`<title>...</title>` or Slint `title: "...";`)
    if let Some(new_title) = extract_window_title(code) {
        if !new_title.is_empty() && design.root.text != new_title {
            design.root.text = new_title;
            report.updated_widgets.push(design.root.id.clone());
            report.updated_fields += 1;
        }
    }

    // 2. Collect per-id attributes & inner text from HTML / JSX / Svelte tags
    let extracted = extract_id_elements(code);
    if !extracted.is_empty() {
        apply_extracted_recursive(&mut design.root, &extracted, &mut report);
    }

    report
}

fn apply_extracted_recursive(
    node: &mut WidgetNode,
    map: &HashMap<String, ExtractedProps>,
    report: &mut CodeSyncReport,
) {
    if let Some(props) = map.get(&node.id) {
        let mut changed = false;
        if let Some(ph) = &props.placeholder {
            if node.placeholder != *ph {
                node.placeholder = ph.clone();
                report.updated_fields += 1;
                changed = true;
            }
        }
        if let Some(aria) = &props.aria_label {
            if node.accessible_name != *aria && node.kind != WidgetKind::Icon {
                node.accessible_name = aria.clone();
                report.updated_fields += 1;
                changed = true;
            }
        }
        if let Some(txt) = &props.text {
            let allows_inner_text = matches!(
                node.kind,
                WidgetKind::Button
                    | WidgetKind::ToggleButton
                    | WidgetKind::LinkButton
                    | WidgetKind::Label
                    | WidgetKind::StatusBar
                    | WidgetKind::TextArea
            );
            if allows_inner_text && node.text != *txt {
                node.text = txt.clone();
                report.updated_fields += 1;
                changed = true;
            }
        }
        if changed && !report.updated_widgets.contains(&node.id) {
            report.updated_widgets.push(node.id.clone());
        }
    }

    for child in &mut node.children {
        apply_extracted_recursive(child, map, report);
    }
}

fn extract_window_title(code: &str) -> Option<String> {
    // HTML <title>...</title>
    let lower = code.to_ascii_lowercase();
    if let Some(start) = lower.find("<title>") {
        let content_start = start + "<title>".len();
        if let Some(end_rel) = lower[content_start..].find("</title>") {
            let raw = code[content_start..content_start + end_rel].trim();
            if !raw.is_empty() {
                return Some(unescape_html(raw));
            }
        }
    }
    // Slint `title: "...";`
    for line in code.lines() {
        let trimmed = line.trim();
        if let Some(rest) = trimmed.strip_prefix("title:") {
            let val = rest.trim().trim_end_matches(';').trim();
            if val.len() >= 2 && val.starts_with('"') && val.ends_with('"') {
                return Some(val[1..val.len() - 1].replace("\\\"", "\""));
            }
        }
    }
    None
}

fn extract_id_elements(code: &str) -> HashMap<String, ExtractedProps> {
    let mut map: HashMap<String, ExtractedProps> = HashMap::new();
    let bytes = code.as_bytes();
    let mut cursor = 0usize;

    while cursor < bytes.len() {
        let Some(rel_lt) = bytes[cursor..].iter().position(|&b| b == b'<') else {
            break;
        };
        let tag_start = cursor + rel_lt;
        if tag_start + 1 >= bytes.len() {
            break;
        }
        // Skip closing tags and comments
        if bytes[tag_start + 1] == b'/' || bytes[tag_start + 1] == b'!' {
            cursor = tag_start + 1;
            continue;
        }
        let Some(tag_end) = find_tag_close(code, tag_start + 1) else {
            break;
        };
        let tag_inner = &code[tag_start + 1..tag_end];
        let self_closing = tag_inner.trim_end().ends_with('/');
        let tag_name: String = tag_inner
            .chars()
            .take_while(|c| c.is_ascii_alphanumeric() || *c == '-' || *c == '_')
            .collect();

        if let Some(id) = extract_attr_value(tag_inner, "id") {
            let entry = map.entry(id).or_default();
            if let Some(ph) = extract_attr_value(tag_inner, "placeholder") {
                entry.placeholder = Some(unescape_html(&ph));
            }
            if let Some(aria) = extract_attr_value(tag_inner, "aria-label") {
                entry.aria_label = Some(unescape_html(&aria));
            }
            if !self_closing && !tag_name.is_empty() {
                let close_pat = format!("</{tag_name}>");
                let after_open = tag_end + 1;
                if let Some(rel_close) = code[after_open..].find(&close_pat) {
                    let inner = &code[after_open..after_open + rel_close];
                    // Only treat as plain inner text when there are no nested child tags
                    if !inner.contains('<') {
                        entry.text = Some(unescape_html(inner.trim()));
                    }
                }
            }
        }
        cursor = tag_end + 1;
    }

    map
}

fn find_tag_close(code: &str, start: usize) -> Option<usize> {
    let bytes = code.as_bytes();
    let mut i = start;
    let mut quote: Option<u8> = None;
    let mut brace_depth = 0usize;
    while i < bytes.len() {
        let b = bytes[i];
        if let Some(q) = quote {
            if b == q {
                quote = None;
            }
        } else {
            match b {
                b'"' | b'\'' => quote = Some(b),
                b'{' => brace_depth += 1,
                b'}' => brace_depth = brace_depth.saturating_sub(1),
                b'>' if brace_depth == 0 => return Some(i),
                _ => {}
            }
        }
        i += 1;
    }
    None
}

fn extract_attr_value(tag: &str, attr_name: &str) -> Option<String> {
    let needle = format!("{attr_name}=\"");
    let mut search_from = 0usize;
    while let Some(rel) = tag[search_from..].find(&needle) {
        let pos = search_from + rel;
        let preceded_ok = pos == 0 || tag.as_bytes()[pos - 1].is_ascii_whitespace();
        if preceded_ok {
            let val_start = pos + needle.len();
            if let Some(end_rel) = tag[val_start..].find('"') {
                return Some(tag[val_start..val_start + end_rel].to_string());
            }
            return None;
        }
        search_from = pos + needle.len();
    }
    None
}

fn unescape_html(raw: &str) -> String {
    raw.replace("&quot;", "\"")
        .replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&#123;", "{")
        .replace("&#125;", "}")
        .replace("&amp;", "&")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn syncs_edited_svelte_or_html_labels_and_placeholders_back_to_design() {
        let mut form = FormDesign::new_empty("LoginForm");
        let mut email = WidgetNode::new("txt_email", WidgetKind::TextBox, 24.0, 48.0);
        email.placeholder = "Old placeholder".to_string();
        let mut btn = WidgetNode::new("btn_login", WidgetKind::Button, 24.0, 96.0);
        btn.text = "Sign In".to_string();
        form.root.children.push(email);
        form.root.children.push(btn);

        let edited_svelte = r#"
<script lang="ts">
  // user edited labels in VS Code
</script>
<main>
  <input id="txt_email" type="text" placeholder="Work email &amp; domain" aria-label="Company Email" />
  <button id="btn_login" onclick={() => { activeHandlers.on_login(); }}>Continue with SSO</button>
</main>
"#;
        let report = sync_code_to_design(edited_svelte, &mut form);
        assert_eq!(report.updated_fields, 3);
        assert!(report.updated_widgets.contains(&"btn_login".to_string()));
        assert!(report.updated_widgets.contains(&"txt_email".to_string()));

        // Verify coordinates were preserved while text/placeholder/aria-label synced cleanly
        let btn_after = find_node(&form.root, "btn_login").expect("btn_login");
        assert_eq!(btn_after.text, "Continue with SSO");
        assert!((btn_after.x - 24.0).abs() < 0.01);

        let email_after = find_node(&form.root, "txt_email").expect("txt_email");
        assert_eq!(email_after.placeholder, "Work email & domain");
        assert_eq!(email_after.accessible_name, "Company Email");
    }

    #[test]
    fn syncs_slint_window_title_back_to_root() {
        let mut form = FormDesign::new_empty("AppForm");
        let slint =
            "export component AppForm inherits Window {\n    title: \"Updated Slint Title\";\n}\n";
        let report = sync_code_to_design(slint, &mut form);
        assert_eq!(report.updated_fields, 1);
        assert_eq!(form.root.text, "Updated Slint Title");
    }

    fn find_node<'a>(node: &'a WidgetNode, id: &str) -> Option<&'a WidgetNode> {
        if node.id == id {
            return Some(node);
        }
        node.children.iter().find_map(|c| find_node(c, id))
    }
}
