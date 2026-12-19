use crate::schema::{FormDesign, WidgetKind, WidgetNode};

/// Reverse-imports an HTML snippet or document into an editable Formix `.uidesign.json` `FormDesign`.
///
/// Recognizes `<title>`, `<h1>`-`<h3>`, `<label>`, `<input>` (`text`, `email`, `password`,
/// `number`, `date`, `checkbox`, `radio`, `range`, `submit`), `<textarea>`, `<select>`/`<option>`,
/// `<button>`, `<a href>`, `<progress>`, `<hr>`, `<nav>`, and `<footer>`.
pub fn import_html_to_form(html: &str, form_name: &str) -> FormDesign {
    let clean_name = if form_name.trim().is_empty() {
        "ImportedForm"
    } else {
        form_name.trim()
    };
    let mut form = FormDesign::new_empty(clean_name);
    form.root.width = 640.0;

    if let Some(title) = extract_tag_inner_text(html, "title") {
        let t = title.trim();
        if !t.is_empty() {
            form.root.text = t.to_string();
        }
    }

    let mut y = 20.0_f32;
    let mut seq = 1usize;
    let bytes = html.as_bytes();
    let mut i = 0usize;

    while i < bytes.len() {
        if bytes[i] != b'<' {
            i += 1;
            continue;
        }
        let Some(rel_end) = html[i..].find('>') else {
            break;
        };
        let tag_end = i + rel_end;
        let raw_tag = html[i + 1..tag_end].trim();
        i = tag_end + 1;

        if raw_tag.is_empty() || raw_tag.starts_with('/') || raw_tag.starts_with('!') {
            continue;
        }

        let tag_name = raw_tag
            .split(|c: char| c.is_whitespace() || c == '/')
            .next()
            .unwrap_or_default()
            .to_ascii_lowercase();

        let id_attr = extract_attr(raw_tag, "id");
        let placeholder_attr = extract_attr(raw_tag, "placeholder").unwrap_or_default();
        let value_attr = extract_attr(raw_tag, "value").unwrap_or_default();
        let name_attr = extract_attr(raw_tag, "name").unwrap_or_default();

        let next_id = |prefix: &str, seq: &mut usize| -> String {
            if let Some(ref existing) = id_attr {
                let clean: String = existing
                    .chars()
                    .filter(|c| c.is_ascii_alphanumeric() || *c == '_')
                    .collect();
                if !clean.is_empty() {
                    return clean;
                }
            }
            let out = format!("{prefix}_{}", *seq);
            *seq += 1;
            out
        };

        match tag_name.as_str() {
            "h1" | "h2" | "h3" | "label" => {
                if let Some((inner, next_pos)) = read_until_close(html, i, &tag_name) {
                    let clean_text = strip_inner_tags(&inner);
                    if !clean_text.is_empty() && !inner.to_ascii_lowercase().contains("<input") {
                        let mut lbl =
                            WidgetNode::new(next_id("lbl", &mut seq), WidgetKind::Label, 24.0, y);
                        lbl.text = clean_text;
                        lbl.width = 480.0;
                        lbl.style.font_size = match tag_name.as_str() {
                            "h1" => 20.0,
                            "h2" => 17.0,
                            "h3" => 15.0,
                            _ => 13.0,
                        };
                        y += lbl.height + 8.0;
                        form.root.children.push(lbl);
                        i = next_pos;
                    }
                }
            }
            "input" => {
                let input_type = extract_attr(raw_tag, "type")
                    .unwrap_or_else(|| "text".to_string())
                    .to_ascii_lowercase();
                let mut node = match input_type.as_str() {
                    "password" => {
                        let mut n = WidgetNode::new(
                            next_id("pwd", &mut seq),
                            WidgetKind::PasswordBox,
                            24.0,
                            y,
                        );
                        n.width = 340.0;
                        n.placeholder = placeholder_attr;
                        n
                    }
                    "number" => {
                        let mut n = WidgetNode::new(
                            next_id("num", &mut seq),
                            WidgetKind::NumericUpDown,
                            24.0,
                            y,
                        );
                        if let Ok(v) = value_attr.parse::<f32>() {
                            n.value = v;
                        }
                        n
                    }
                    "date" => {
                        let mut n = WidgetNode::new(
                            next_id("dtp", &mut seq),
                            WidgetKind::DatePicker,
                            24.0,
                            y,
                        );
                        if !value_attr.is_empty() {
                            n.text = value_attr;
                        }
                        n
                    }
                    "checkbox" => {
                        let mut n = WidgetNode::new(
                            next_id("chk", &mut seq),
                            WidgetKind::CheckBox,
                            24.0,
                            y,
                        );
                        n.checked = raw_tag.to_ascii_lowercase().contains("checked");
                        if !name_attr.is_empty() {
                            n.text = name_attr.clone();
                        }
                        n
                    }
                    "radio" => {
                        let mut n = WidgetNode::new(
                            next_id("rad", &mut seq),
                            WidgetKind::RadioButton,
                            24.0,
                            y,
                        );
                        n.checked = raw_tag.to_ascii_lowercase().contains("checked");
                        if !value_attr.is_empty() {
                            n.text = value_attr;
                        }
                        n
                    }
                    "range" => {
                        let mut n =
                            WidgetNode::new(next_id("sld", &mut seq), WidgetKind::Slider, 24.0, y);
                        n.width = 280.0;
                        if let Ok(v) = value_attr.parse::<f32>() {
                            n.value = v;
                        }
                        n
                    }
                    "submit" | "button" => {
                        let mut n =
                            WidgetNode::new(next_id("btn", &mut seq), WidgetKind::Button, 24.0, y);
                        n.text = if value_attr.is_empty() {
                            "Submit".to_string()
                        } else {
                            value_attr
                        };
                        n.events
                            .insert("on_click".to_string(), format!("{}_Click", n.id));
                        n
                    }
                    "hidden" => continue,
                    _ => {
                        let mut n =
                            WidgetNode::new(next_id("txt", &mut seq), WidgetKind::TextBox, 24.0, y);
                        n.width = 340.0;
                        n.placeholder = placeholder_attr;
                        n.text = value_attr;
                        n
                    }
                };
                if !name_attr.is_empty() {
                    node.bind_field = name_attr;
                }
                y += node.height + 12.0;
                form.root.children.push(node);
            }
            "textarea" => {
                if let Some((inner, next_pos)) = read_until_close(html, i, "textarea") {
                    let mut n =
                        WidgetNode::new(next_id("txta", &mut seq), WidgetKind::TextArea, 24.0, y);
                    n.width = 420.0;
                    n.placeholder = placeholder_attr;
                    n.text = inner.trim().to_string();
                    if !name_attr.is_empty() {
                        n.bind_field = name_attr;
                    }
                    y += n.height + 12.0;
                    form.root.children.push(n);
                    i = next_pos;
                }
            }
            "select" => {
                if let Some((inner, next_pos)) = read_until_close(html, i, "select") {
                    let options = extract_all_tag_texts(&inner, "option");
                    let is_listbox = extract_attr(raw_tag, "size")
                        .and_then(|s| s.parse::<u32>().ok())
                        .is_some_and(|sz| sz > 1);
                    let kind = if is_listbox {
                        WidgetKind::ListBox
                    } else {
                        WidgetKind::ComboBox
                    };
                    let mut n = WidgetNode::new(next_id(kind.id_prefix(), &mut seq), kind, 24.0, y);
                    n.width = 280.0;
                    if !options.is_empty() {
                        n.items = options;
                    }
                    if !name_attr.is_empty() {
                        n.bind_field = name_attr;
                    }
                    y += n.height + 12.0;
                    form.root.children.push(n);
                    i = next_pos;
                }
            }
            "button" => {
                if let Some((inner, next_pos)) = read_until_close(html, i, "button") {
                    let label = strip_inner_tags(&inner);
                    let mut n =
                        WidgetNode::new(next_id("btn", &mut seq), WidgetKind::Button, 24.0, y);
                    if !label.is_empty() {
                        n.text = label;
                    }
                    n.events
                        .insert("on_click".to_string(), format!("{}_Click", n.id));
                    y += n.height + 12.0;
                    form.root.children.push(n);
                    i = next_pos;
                }
            }
            "progress" => {
                let mut n =
                    WidgetNode::new(next_id("prg", &mut seq), WidgetKind::ProgressBar, 24.0, y);
                n.width = 320.0;
                if let Ok(v) = value_attr.parse::<f32>() {
                    n.value = v;
                    n.progress = (v / 100.0).clamp(0.0, 1.0);
                }
                y += n.height + 12.0;
                form.root.children.push(n);
            }
            "hr" => {
                let mut n =
                    WidgetNode::new(next_id("sep", &mut seq), WidgetKind::Separator, 24.0, y);
                n.width = 580.0;
                y += n.height + 10.0;
                form.root.children.push(n);
            }
            "footer" => {
                if let Some((inner, next_pos)) = read_until_close(html, i, "footer") {
                    let label = strip_inner_tags(&inner);
                    let mut n =
                        WidgetNode::new(next_id("sts", &mut seq), WidgetKind::StatusBar, 0.0, y);
                    n.width = 640.0;
                    if !label.is_empty() {
                        n.text = label;
                    }
                    y += n.height + 8.0;
                    form.root.children.push(n);
                    i = next_pos;
                }
            }
            "nav" => {
                if let Some((inner, next_pos)) = read_until_close(html, i, "nav") {
                    let mut items = extract_all_tag_texts(&inner, "a");
                    if items.is_empty() {
                        items = extract_all_tag_texts(&inner, "button");
                    }
                    let mut n =
                        WidgetNode::new(next_id("menu", &mut seq), WidgetKind::MenuBar, 0.0, y);
                    n.width = 640.0;
                    if !items.is_empty() {
                        n.items = items;
                    }
                    y += n.height + 12.0;
                    form.root.children.push(n);
                    i = next_pos;
                }
            }
            _ => {}
        }
    }

    form.root.height = (y + 24.0).max(360.0);
    form
}

fn extract_attr(raw_tag: &str, attr_name: &str) -> Option<String> {
    let lower = raw_tag.to_ascii_lowercase();
    let needle_eq = format!("{attr_name}=");
    let pos = lower.find(&needle_eq)?;
    let rest = raw_tag[pos + needle_eq.len()..].trim_start();
    let mut chars = rest.chars();
    let first = chars.next()?;
    if first == '"' || first == '\'' {
        let after = &rest[first.len_utf8()..];
        let end = after.find(first)?;
        Some(after[..end].to_string())
    } else {
        let end = rest
            .find(|c: char| c.is_whitespace() || c == '/' || c == '>')
            .unwrap_or(rest.len());
        Some(rest[..end].to_string())
    }
}

fn read_until_close(html: &str, start: usize, tag_name: &str) -> Option<(String, usize)> {
    let close_pat = format!("</{tag_name}");
    let lower = html[start..].to_ascii_lowercase();
    let rel = lower.find(&close_pat)?;
    let inner = html[start..start + rel].to_string();
    let after_close_start = start + rel + close_pat.len();
    let close_gt = html[after_close_start..].find('>')?;
    Some((inner, after_close_start + close_gt + 1))
}

fn extract_tag_inner_text(html: &str, tag_name: &str) -> Option<String> {
    let open = format!("<{tag_name}");
    let lower = html.to_ascii_lowercase();
    let pos = lower.find(&open)?;
    let gt = html[pos..].find('>')?;
    let (inner, _) = read_until_close(html, pos + gt + 1, tag_name)?;
    Some(strip_inner_tags(&inner))
}

fn extract_all_tag_texts(html: &str, tag_name: &str) -> Vec<String> {
    let mut results = Vec::new();
    let open = format!("<{tag_name}");
    let lower = html.to_ascii_lowercase();
    let mut cursor = 0usize;
    while let Some(rel) = lower[cursor..].find(&open) {
        let start = cursor + rel;
        let Some(gt) = html[start..].find('>') else {
            break;
        };
        if let Some((inner, next_pos)) = read_until_close(html, start + gt + 1, tag_name) {
            let text = strip_inner_tags(&inner);
            if !text.is_empty() {
                results.push(text);
            }
            cursor = next_pos;
        } else {
            break;
        }
    }
    results
}

fn strip_inner_tags(raw: &str) -> String {
    let mut out = String::with_capacity(raw.len());
    let mut in_tag = false;
    for ch in raw.chars() {
        match ch {
            '<' => in_tag = true,
            '>' => in_tag = false,
            _ if !in_tag => out.push(ch),
            _ => {}
        }
    }
    out.split_whitespace().collect::<Vec<_>>().join(" ")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn imports_html_form_into_structured_uidesign_widgets() {
        let html = r##"
        <html>
          <head><title>Contact Form</title></head>
          <body>
            <nav><a href="#">Home</a><a href="#">Docs</a></nav>
            <h1>Get in Touch</h1>
            <input id="txt_email" name="email" type="email" placeholder="you@example.com" />
            <input id="pwd_token" name="secret" type="password" placeholder="Secret" />
            <select id="cmb_topic" name="topic">
              <option>Support</option>
              <option>Feedback</option>
            </select>
            <textarea id="txta_msg" name="message" placeholder="Your message"></textarea>
            <button id="btn_send">Send Message</button>
            <footer>Ready</footer>
          </body>
        </html>
        "##;

        let form = import_html_to_form(html, "ContactForm");
        assert_eq!(form.root.text, "Contact Form");
        assert!(form
            .root
            .children
            .iter()
            .any(|w| w.kind == WidgetKind::MenuBar));
        assert!(form
            .root
            .children
            .iter()
            .any(|w| w.id == "txt_email" && w.bind_field == "email"));
        assert!(form
            .root
            .children
            .iter()
            .any(|w| w.id == "pwd_token" && w.kind == WidgetKind::PasswordBox));
        assert!(form
            .root
            .children
            .iter()
            .any(|w| w.id == "cmb_topic" && w.items == vec!["Support", "Feedback"]));
        assert!(form
            .root
            .children
            .iter()
            .any(|w| w.id == "btn_send" && w.text == "Send Message"));
        assert!(form
            .root
            .children
            .iter()
            .any(|w| w.kind == WidgetKind::StatusBar && w.text == "Ready"));
    }
}
