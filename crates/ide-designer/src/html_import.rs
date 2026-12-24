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
    let needle_eq = format!("{}=", attr_name.to_ascii_lowercase());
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

/// Auto-detects Qt Designer `.ui` XML, Avalonia/WPF `.axaml`/`.xaml`, or HTML markup
/// and imports it into an editable `FormDesign`. Returns `(FormDesign, detected_format_label)`.
pub fn import_ui_auto(source: &str, form_name: &str) -> (FormDesign, &'static str) {
    let trimmed = source.trim();
    if trimmed.contains("<ui ") && trimmed.contains("<widget ") {
        (import_qt_ui_to_form(trimmed, form_name), "Qt .ui")
    } else if trimmed.contains("schemas.microsoft.com/winfx/2006/xaml")
        || trimmed.contains("github.com/avaloniaui")
        || trimmed.contains("<Window")
        || trimmed.contains("<UserControl")
        || trimmed.contains("<StackPanel")
        || trimmed.contains("<TextBlock")
    {
        (import_xaml_to_form(trimmed, form_name), "XAML/AXAML")
    } else {
        (import_html_to_form(trimmed, form_name), "HTML")
    }
}

/// Reverse-imports a Qt Designer `.ui` XML document into a Formix `.uidesign.json` `FormDesign`.
pub fn import_qt_ui_to_form(xml: &str, form_name: &str) -> FormDesign {
    let clean_name = if form_name.trim().is_empty() {
        "ImportedQtForm"
    } else {
        form_name.trim()
    };
    let mut form = FormDesign::new_empty(clean_name);
    form.root.width = 640.0;
    form.root.height = 440.0;

    let mut y = 20.0_f32;
    let mut seq = 1usize;
    let mut cursor = 0usize;

    while let Some(rel) = xml[cursor..].find("<widget ") {
        let start = cursor + rel;
        let Some(tag_end_rel) = xml[start..].find('>') else {
            break;
        };
        let raw_tag = &xml[start + 1..start + tag_end_rel];
        cursor = start + tag_end_rel + 1;

        let class_name = extract_attr(raw_tag, "class").unwrap_or_default();
        let obj_name = extract_attr(raw_tag, "name").unwrap_or_default();
        let next_chunk_end = xml[cursor..]
            .find("<widget ")
            .map(|p| cursor + p)
            .unwrap_or(xml.len());
        let props_slice = &xml[cursor..next_chunk_end];

        if matches!(
            class_name.as_str(),
            "QMainWindow" | "QDialog" | "QWidget" | "QMenuBar" | "QStatusBar"
        ) && seq == 1
            && matches!(class_name.as_str(), "QMainWindow" | "QDialog" | "QWidget")
        {
            if let Some(title) = extract_qt_property_string(props_slice, "windowTitle") {
                form.root.text = title;
            }
            if let Some((_, _, w, h)) = extract_qt_geometry(props_slice) {
                form.root.width = w.max(320.0);
                form.root.height = h.max(240.0);
            }
            continue;
        }

        let Some(kind) = map_qt_class_to_kind(&class_name) else {
            continue;
        };

        let id = sanitize_or_seq(&obj_name, kind.id_prefix(), &mut seq);
        let (gx, gy, gw, gh) = extract_qt_geometry(props_slice).unwrap_or_else(|| {
            let (dw, dh) = kind.default_size();
            let cy = y;
            y += dh + 12.0;
            (24.0, cy, dw, dh)
        });
        let mut node = WidgetNode::new(id, kind, gx, gy);
        node.width = gw.max(kind.min_size().0);
        node.height = gh.max(kind.min_size().1);
        if let Some(txt) = extract_qt_property_string(props_slice, "text")
            .or_else(|| extract_qt_property_string(props_slice, "title"))
        {
            node.text = txt;
        }
        if let Some(ph) = extract_qt_property_string(props_slice, "placeholderText") {
            node.placeholder = ph;
        }
        if kind == WidgetKind::Button {
            node.events
                .insert("on_click".to_string(), format!("{}_Click", node.id));
        }
        form.root.children.push(node);
    }

    form.root.height = form.root.height.max(y + 24.0);
    form
}

fn map_qt_class_to_kind(class_name: &str) -> Option<WidgetKind> {
    match class_name {
        "QPushButton" | "QToolButton" => Some(WidgetKind::Button),
        "QLabel" => Some(WidgetKind::Label),
        "QLineEdit" => Some(WidgetKind::TextBox),
        "QTextEdit" | "QPlainTextEdit" => Some(WidgetKind::TextArea),
        "QCheckBox" => Some(WidgetKind::CheckBox),
        "QRadioButton" => Some(WidgetKind::RadioButton),
        "QComboBox" => Some(WidgetKind::ComboBox),
        "QSpinBox" | "QDoubleSpinBox" => Some(WidgetKind::NumericUpDown),
        "QDateEdit" | "QDateTimeEdit" => Some(WidgetKind::DatePicker),
        "QSlider" => Some(WidgetKind::Slider),
        "QProgressBar" => Some(WidgetKind::ProgressBar),
        "QListWidget" | "QListView" => Some(WidgetKind::ListBox),
        "QTableWidget" | "QTableView" => Some(WidgetKind::DataGrid),
        "QTreeWidget" | "QTreeView" => Some(WidgetKind::TreeView),
        "QGroupBox" => Some(WidgetKind::GroupBox),
        "QTabWidget" => Some(WidgetKind::TabControl),
        "QScrollArea" => Some(WidgetKind::ScrollViewer),
        "QFrame" => Some(WidgetKind::Card),
        "QMenuBar" => Some(WidgetKind::MenuBar),
        "QToolBar" => Some(WidgetKind::ToolBar),
        "QStatusBar" => Some(WidgetKind::StatusBar),
        _ => None,
    }
}

fn extract_qt_property_string(slice: &str, prop_name: &str) -> Option<String> {
    let needle = format!("name=\"{prop_name}\"");
    let pos = slice.find(&needle)?;
    let rest = &slice[pos..];
    extract_tag_inner_text(rest, "string")
}

fn extract_qt_geometry(slice: &str) -> Option<(f32, f32, f32, f32)> {
    let pos = slice.find("name=\"geometry\"")?;
    let rest = &slice[pos..];
    let (rect_inner, _) = read_until_close(rest, rest.find("<rect>")? + 6, "rect")?;
    let x = extract_tag_inner_text(&rect_inner, "x")?
        .parse::<f32>()
        .ok()?;
    let y = extract_tag_inner_text(&rect_inner, "y")?
        .parse::<f32>()
        .ok()?;
    let w = extract_tag_inner_text(&rect_inner, "width")?
        .parse::<f32>()
        .ok()?;
    let h = extract_tag_inner_text(&rect_inner, "height")?
        .parse::<f32>()
        .ok()?;
    Some((x, y, w, h))
}

/// Reverse-imports an Avalonia `.axaml` or WPF `.xaml` layout into a Formix `.uidesign.json` `FormDesign`.
pub fn import_xaml_to_form(xaml: &str, form_name: &str) -> FormDesign {
    let clean_name = if form_name.trim().is_empty() {
        "ImportedXamlForm"
    } else {
        form_name.trim()
    };
    let mut form = FormDesign::new_empty(clean_name);
    form.root.width = 640.0;
    form.root.height = 440.0;

    let mut y = 20.0_f32;
    let mut seq = 1usize;
    let bytes = xaml.as_bytes();
    let mut i = 0usize;

    while i < bytes.len() {
        if bytes[i] != b'<' {
            i += 1;
            continue;
        }
        let Some(rel_end) = xaml[i..].find('>') else {
            break;
        };
        let tag_end = i + rel_end;
        let raw_tag = xaml[i + 1..tag_end].trim();
        i = tag_end + 1;

        if raw_tag.is_empty()
            || raw_tag.starts_with('/')
            || raw_tag.starts_with('!')
            || raw_tag.starts_with('?')
        {
            continue;
        }

        let tag_full = raw_tag
            .split(|c: char| c.is_whitespace() || c == '/')
            .next()
            .unwrap_or_default();
        let tag_name = tag_full.rsplit(':').next().unwrap_or(tag_full);

        if matches!(tag_name, "Window" | "UserControl") {
            if let Some(title) = extract_attr(raw_tag, "Title") {
                form.root.text = title;
            }
            if let Some(w) = extract_attr(raw_tag, "Width").and_then(|v| v.parse::<f32>().ok()) {
                form.root.width = w.max(320.0);
            }
            if let Some(h) = extract_attr(raw_tag, "Height").and_then(|v| v.parse::<f32>().ok()) {
                form.root.height = h.max(240.0);
            }
            continue;
        }

        let kind = match tag_name {
            "Button" => WidgetKind::Button,
            "ToggleButton" => WidgetKind::ToggleButton,
            "HyperlinkButton" => WidgetKind::LinkButton,
            "TextBlock" | "Label" => WidgetKind::Label,
            "TextBox" => WidgetKind::TextBox,
            "PasswordBox" => WidgetKind::PasswordBox,
            "NumericUpDown" => WidgetKind::NumericUpDown,
            "CheckBox" => WidgetKind::CheckBox,
            "RadioButton" => WidgetKind::RadioButton,
            "ToggleSwitch" => WidgetKind::ToggleSwitch,
            "ComboBox" => WidgetKind::ComboBox,
            "DatePicker" => WidgetKind::DatePicker,
            "Slider" => WidgetKind::Slider,
            "ProgressBar" => WidgetKind::ProgressBar,
            "ListBox" => WidgetKind::ListBox,
            "DataGrid" => WidgetKind::DataGrid,
            "TreeView" => WidgetKind::TreeView,
            "Border" => WidgetKind::Card,
            "GroupBox" => WidgetKind::GroupBox,
            "TabControl" => WidgetKind::TabControl,
            "Menu" => WidgetKind::MenuBar,
            "Separator" => WidgetKind::Separator,
            _ => continue,
        };

        let name_attr = extract_attr(raw_tag, "x:Name")
            .or_else(|| extract_attr(raw_tag, "Name"))
            .unwrap_or_default();
        let id = sanitize_or_seq(&name_attr, kind.id_prefix(), &mut seq);
        let (dw, dh) = kind.default_size();
        let cx = extract_attr(raw_tag, "Canvas.Left")
            .and_then(|v| v.parse::<f32>().ok())
            .unwrap_or(24.0);
        let cy = extract_attr(raw_tag, "Canvas.Top")
            .and_then(|v| v.parse::<f32>().ok())
            .unwrap_or_else(|| {
                let cur = y;
                y += dh + 12.0;
                cur
            });
        let mut node = WidgetNode::new(id, kind, cx, cy);
        if let Some(w) = extract_attr(raw_tag, "Width").and_then(|v| v.parse::<f32>().ok()) {
            node.width = w.max(kind.min_size().0);
        } else {
            node.width = dw;
        }
        if let Some(h) = extract_attr(raw_tag, "Height").and_then(|v| v.parse::<f32>().ok()) {
            node.height = h.max(kind.min_size().1);
        } else {
            node.height = dh;
        }
        if let Some(txt) = extract_attr(raw_tag, "Content")
            .or_else(|| extract_attr(raw_tag, "Text"))
            .or_else(|| extract_attr(raw_tag, "Header"))
        {
            node.text = txt;
        }
        if let Some(ph) =
            extract_attr(raw_tag, "Watermark").or_else(|| extract_attr(raw_tag, "PlaceholderText"))
        {
            node.placeholder = ph;
        }
        if let Some(click) = extract_attr(raw_tag, "Click") {
            node.events.insert("on_click".to_string(), click);
        } else if kind == WidgetKind::Button {
            node.events
                .insert("on_click".to_string(), format!("{}_Click", node.id));
        }
        form.root.children.push(node);
    }

    form.root.height = form.root.height.max(y + 24.0);
    form
}

fn sanitize_or_seq(raw: &str, prefix: &str, seq: &mut usize) -> String {
    let clean: String = raw
        .chars()
        .filter(|c| c.is_ascii_alphanumeric() || *c == '_')
        .collect();
    if !clean.is_empty()
        && clean
            .chars()
            .next()
            .is_some_and(|c| c.is_ascii_alphabetic() || c == '_')
    {
        return clean;
    }
    let id = format!("{prefix}_{}", *seq);
    *seq += 1;
    id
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

    #[test]
    fn imports_qt_ui_and_avalonia_xaml_automatically() {
        let qt = r#"
        <ui version="4.0">
          <widget class="QMainWindow" name="MainWindow">
            <property name="windowTitle"><string>Qt Inventory</string></property>
            <widget class="QLineEdit" name="txt_sku">
              <property name="placeholderText"><string>SKU Code</string></property>
            </widget>
            <widget class="QTableWidget" name="tbl_items"/>
            <widget class="QPushButton" name="btn_save">
              <property name="text"><string>Save Item</string></property>
            </widget>
          </widget>
        </ui>
        "#;
        let (qt_form, qt_fmt) = import_ui_auto(qt, "InventoryForm");
        assert_eq!(qt_fmt, "Qt .ui");
        assert_eq!(qt_form.root.text, "Qt Inventory");
        assert!(qt_form
            .root
            .children
            .iter()
            .any(|w| w.id == "tbl_items" && w.kind == WidgetKind::DataGrid));
        assert!(qt_form
            .root
            .children
            .iter()
            .any(|w| w.id == "btn_save" && w.text == "Save Item"));

        let xaml = r#"
        <Window xmlns="https://github.com/avaloniaui" Title="Avalonia Orders" Width="720" Height="480">
          <Canvas>
            <TextBlock x:Name="lbl_title" Text="Orders" Canvas.Left="20" Canvas.Top="16" />
            <TextBox x:Name="txt_search" Watermark="Search order..." Canvas.Left="20" Canvas.Top="48" Width="260" />
            <DataGrid x:Name="tbl_orders" Canvas.Left="20" Canvas.Top="92" Width="640" Height="220" />
            <Button x:Name="btn_export" Content="Export" Click="OnExportClick" Canvas.Left="20" Canvas.Top="330" />
          </Canvas>
        </Window>
        "#;
        let (xaml_form, xaml_fmt) = import_ui_auto(xaml, "OrdersForm");
        assert_eq!(xaml_fmt, "XAML/AXAML");
        assert_eq!(xaml_form.root.text, "Avalonia Orders");
        assert!(xaml_form
            .root
            .children
            .iter()
            .any(|w| w.id == "tbl_orders" && w.kind == WidgetKind::DataGrid));
        assert!(xaml_form.root.children.iter().any(|w| w.id == "btn_export"
            && w.events.get("on_click").map(String::as_str) == Some("OnExportClick")));
    }
}
