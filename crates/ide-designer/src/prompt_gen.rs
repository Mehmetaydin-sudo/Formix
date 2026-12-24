use crate::error::DesignerError;
use crate::schema::{FormDesign, WidgetKind, WidgetNode};
use crate::templates::{build_form_template, FormTemplateKind};

/// System prompt for optional external LLM backends producing Formix `.uidesign.json` directly.
pub const AI_FORM_SYSTEM_PROMPT: &str = r#"You are a Formix UI Designer generator. Return ONLY valid JSON matching the Formix `.uidesign.json` schema (`FormDesign`), with non-overlapping widgets inside `root.children`. Include `tokens` (DesignTokens), `model_fields` (data model), `bind_field`, and `validation` rules where appropriate. Supported widget kinds: Panel, StackPanel, Grid, GroupBox, ScrollViewer, TabControl, MenuBar, ToolBar, Button, ToggleButton, LinkButton, TextBox, TextArea, PasswordBox, NumericUpDown, CheckBox, RadioButton, ToggleSwitch, ComboBox, DatePicker, Label, Image, Separator, Slider, ProgressBar, ListBox, TreeView, StatusBar."#;

/// System prompt for iterative AI editing of an existing Formix `.uidesign.json`.
pub const AI_FORM_REFINE_SYSTEM_PROMPT: &str = r#"You are a Formix UI Designer assistant refining an existing `.uidesign.json` form. You will receive the current `FormDesign` JSON and a modification request. Preserve existing widget IDs, event bindings, and data bindings unless the request explicitly asks to remove or rename them. Return ONLY the complete updated `FormDesign` JSON with no markdown prose."#;

/// System prompt for Vision / Image-to-Form generation from a wireframe or UI screenshot.
pub const AI_FORM_VISION_SYSTEM_PROMPT: &str = r#"You are a Formix UI Designer vision analyzer. Recreate the UI shown in the attached wireframe or screenshot as a clean, non-overlapping Formix `.uidesign.json` (`FormDesign`) using appropriate containers (`Panel`, `StackPanel`, `Grid`, `GroupBox`, `TabControl`) and controls, matching the color palette via `tokens`. Return ONLY valid JSON."#;

/// Formats the user prompt sent to external LLMs when refining an existing form.
pub fn build_refine_user_prompt(current: &FormDesign, instruction: &str) -> String {
    let snapshot = current
        .to_json_pretty()
        .unwrap_or_else(|_| "{}".to_string());
    format!(
        "Current FormDesign JSON:\n{snapshot}\n\nRequested changes:\n{}",
        instruction.trim()
    )
}

/// Offline iterative refinement engine: mutates an existing `FormDesign` cleanly based on natural
/// language instructions (English & Turkish) without discarding existing widgets or events.
pub fn refine_form_from_prompt(current: &FormDesign, instruction: &str) -> FormDesign {
    let mut form = current.clone();
    let lower = instruction.to_ascii_lowercase();
    let p = instruction.to_lowercase();
    let has = |terms: &[&str]| terms.iter().any(|t| p.contains(t) || lower.contains(t));
    let tr = is_turkish(&p);

    // 1. Theme / Design Tokens refinements
    if has(&["dark", "koyu", "karanlık", "gece"]) {
        form.tokens = crate::schema::DesignTokens::dark_preset();
        form.root.style.background = Some(form.tokens.surface_color);
        form.root.style.foreground = Some(form.tokens.text_color);
    } else if has(&["light", "açık", "aydınlık", "beyaz"]) {
        form.tokens = crate::schema::DesignTokens::light_preset();
        form.root.style.background = Some(form.tokens.surface_color);
        form.root.style.foreground = Some(form.tokens.text_color);
    }

    if has(&["rounded", "yuvarlak", "modern"]) {
        form.tokens.border_radius = 10.0;
    }

    // 2. Add Validation rules to all inputs
    if has(&["validat", "doğrula", "zorunlu", "required"]) {
        apply_validation_recursive(&mut form.root, tr);
    }

    // 3. Auto-bind inputs to model_fields
    if has(&["bind", "veri bağla", "model", "viewmodel"]) {
        auto_bind_inputs_recursive(&mut form.root, &mut form.model_fields);
    }

    // Compute bottom-most Y for cleanly appending new elements
    let mut next_y = form
        .root
        .children
        .iter()
        .filter(|w| w.kind != WidgetKind::StatusBar)
        .map(|w| w.y + w.height)
        .fold(20.0_f32, f32::max)
        + 14.0;
    let base_x = 24.0_f32;

    // 4. Add Forgot Password link
    if has(&[
        "forgot",
        "şifremi unuttum",
        "parolamı unuttum",
        "reset password",
    ]) {
        let mut lnk = WidgetNode::new(
            "lnk_forgot_password",
            WidgetKind::LinkButton,
            base_x,
            next_y,
        );
        lnk.width = 180.0;
        lnk.height = 24.0;
        lnk.text = if tr {
            "Şifremi unuttum?".to_string()
        } else {
            "Forgot password?".to_string()
        };
        lnk.events
            .insert("on_click".to_string(), "OnForgotPasswordClick".to_string());
        form.root.children.push(lnk);
        next_y += 34.0;
    }

    // 5. Add Cancel / Close button
    if has(&["cancel", "iptal", "kapat", "close button"]) {
        let mut btn = WidgetNode::new("btn_cancel", WidgetKind::Button, base_x + 164.0, next_y);
        btn.width = 120.0;
        btn.height = 34.0;
        btn.text = if tr { "İptal" } else { "Cancel" }.to_string();
        btn.events
            .insert("on_click".to_string(), "OnCancelClick".to_string());
        form.root.children.push(btn);
        next_y += 44.0;
    }

    // 6. Add Search bar at the top (shifting existing non-chrome widgets down)
    if has(&["search", "arama", "filtre", "filter"])
        && !form.root.children.iter().any(|w| w.id == "txt_search")
    {
        for child in &mut form.root.children {
            if !matches!(
                child.kind,
                WidgetKind::MenuBar | WidgetKind::ToolBar | WidgetKind::StatusBar
            ) {
                child.y += 44.0;
            }
        }
        let top_y = if form
            .root
            .children
            .iter()
            .any(|w| w.kind == WidgetKind::ToolBar)
        {
            68.0
        } else if form
            .root
            .children
            .iter()
            .any(|w| w.kind == WidgetKind::MenuBar)
        {
            36.0
        } else {
            16.0
        };
        let mut txt = WidgetNode::new("txt_search", WidgetKind::TextBox, base_x, top_y);
        txt.width = (form.root.width - base_x * 2.0 - 104.0).max(160.0);
        txt.height = 30.0;
        txt.placeholder = if tr { "Ara..." } else { "Search..." }.to_string();
        txt.bind_field = "search_query".to_string();
        let mut btn = WidgetNode::new(
            "btn_search",
            WidgetKind::Button,
            base_x + txt.width + 8.0,
            top_y,
        );
        btn.width = 96.0;
        btn.height = 30.0;
        btn.text = if tr { "Ara" } else { "Search" }.to_string();
        btn.events
            .insert("on_click".to_string(), "OnSearchClick".to_string());
        form.root.children.push(txt);
        form.root.children.push(btn);
        next_y += 44.0;
    }

    // 7. Add StatusBar
    if has(&["status bar", "statusbar", "durum çubu"])
        && !form
            .root
            .children
            .iter()
            .any(|w| w.kind == WidgetKind::StatusBar)
    {
        let h = form.root.height.max(next_y + 38.0);
        form.root.height = h;
        let mut sts = WidgetNode::new("sts_bar", WidgetKind::StatusBar, 0.0, h - 28.0);
        sts.width = form.root.width;
        sts.height = 28.0;
        sts.text = if tr { "Hazır" } else { "Ready" }.to_string();
        form.root.children.push(sts);
    }

    // 8. Convert top-level content into a clean 2-column grid layout if requested
    if has(&[
        "2 sütun",
        "iki sütun",
        "2 column",
        "two column",
        "2-column",
        "grid",
    ]) {
        let col_w = ((form.root.width - 64.0) / 2.0).max(160.0);
        let mut idx = 0usize;
        for child in &mut form.root.children {
            if matches!(
                child.kind,
                WidgetKind::MenuBar | WidgetKind::ToolBar | WidgetKind::StatusBar
            ) {
                continue;
            }
            let col = idx % 2;
            let row = idx / 2;
            child.x = 20.0 + (col as f32) * (col_w + 16.0);
            child.y = 20.0 + (row as f32) * 52.0;
            child.width = child.width.min(col_w);
            idx += 1;
        }
        next_y = 20.0 + ((idx.div_ceil(2)) as f32) * 52.0 + 24.0;
    }

    if next_y + 20.0 > form.root.height {
        form.root.height = next_y + 28.0;
    }

    form
}

fn apply_validation_recursive(node: &mut WidgetNode, tr: bool) {
    match node.kind {
        WidgetKind::TextBox | WidgetKind::TextArea => {
            node.validation.required = true;
            if node.id.contains("email") || node.placeholder.contains('@') {
                node.validation.pattern = "@".to_string();
                node.validation.error_message = if tr {
                    "Geçerli bir e-posta adresi girin.".to_string()
                } else {
                    "Please enter a valid email address.".to_string()
                };
            } else if node.validation.min_length.is_none() {
                node.validation.min_length = Some(2);
            }
        }
        WidgetKind::PasswordBox => {
            node.validation.required = true;
            node.validation.min_length = Some(6);
            node.validation.error_message = if tr {
                "Şifre en az 6 karakter olmalıdır.".to_string()
            } else {
                "Password must be at least 6 characters.".to_string()
            };
        }
        _ => {}
    }
    for child in &mut node.children {
        apply_validation_recursive(child, tr);
    }
}

fn auto_bind_inputs_recursive(
    node: &mut WidgetNode,
    model_fields: &mut Vec<crate::schema::ModelField>,
) {
    let bindable = matches!(
        node.kind,
        WidgetKind::TextBox
            | WidgetKind::TextArea
            | WidgetKind::PasswordBox
            | WidgetKind::CheckBox
            | WidgetKind::ToggleSwitch
            | WidgetKind::ComboBox
            | WidgetKind::Slider
            | WidgetKind::NumericUpDown
            | WidgetKind::DatePicker
    );
    if bindable && node.bind_field.trim().is_empty() {
        let stripped = node
            .id
            .trim_start_matches("txt_")
            .trim_start_matches("pwd_")
            .trim_start_matches("chk_")
            .trim_start_matches("tgl_")
            .trim_start_matches("cmb_")
            .trim_start_matches("sld_")
            .trim_start_matches("num_")
            .trim_start_matches("dtp_")
            .to_string();
        if !stripped.is_empty() {
            node.bind_field = stripped.clone();
            if !model_fields.iter().any(|f| f.name == stripped) {
                let field_type = match node.kind {
                    WidgetKind::CheckBox | WidgetKind::ToggleSwitch => {
                        crate::schema::ModelFieldType::Bool
                    }
                    WidgetKind::Slider => crate::schema::ModelFieldType::Float,
                    WidgetKind::NumericUpDown | WidgetKind::ComboBox => {
                        crate::schema::ModelFieldType::Int
                    }
                    _ => crate::schema::ModelFieldType::String,
                };
                model_fields.push(crate::schema::ModelField {
                    name: stripped,
                    field_type,
                    default_value: node.text.clone(),
                });
            }
        }
    }
    for child in &mut node.children {
        auto_bind_inputs_recursive(child, model_fields);
    }
}

/// Parses raw LLM output (stripping optional ```json markdown fences) into a validated `FormDesign`.
pub fn parse_ai_form_json(raw: &str) -> Result<FormDesign, DesignerError> {
    let trimmed = raw.trim();
    let stripped = if let Some(rest) = trimmed.strip_prefix("```json") {
        rest.trim().strip_suffix("```").unwrap_or(rest).trim()
    } else if let Some(rest) = trimmed.strip_prefix("```") {
        rest.trim().strip_suffix("```").unwrap_or(rest).trim()
    } else {
        trimmed
    };
    FormDesign::from_json(stripped)
}

/// Generates a structured, non-overlapping `FormDesign` directly from a natural-language
/// English or Turkish UI prompt (works 100% offline with zero external API keys).
pub fn generate_form_from_prompt(prompt: &str, form_name: &str) -> FormDesign {
    let lower = prompt.to_ascii_lowercase();
    let p = prompt.to_lowercase();
    let has = |terms: &[&str]| terms.iter().any(|t| p.contains(t) || lower.contains(t));

    let clean_name = if form_name.trim().is_empty() {
        "GeneratedForm"
    } else {
        form_name.trim()
    };

    // Detect whether user wants explicit custom structural composition (sidebar / search / status / etc.)
    let wants_menu = has(&["menu bar", "menubar", "menü çubu", "üst menü"]);
    let wants_toolbar = has(&["toolbar", "araç çubu"]);
    let wants_sidebar = has(&[
        "sidebar",
        "sol menü",
        "yan menü",
        "navigation",
        "navigasyon",
    ]);
    let wants_search = has(&["search", "arama", "filtre", "filter"]);
    let wants_status = has(&["status bar", "statusbar", "durum çubu"]);

    let has_custom_layout =
        wants_menu || wants_toolbar || wants_sidebar || wants_search || wants_status;

    // Fast-path well-known templates when no custom structural overrides are mixed in.
    if !has_custom_layout {
        if has(&["login", "sign in", "giriş", "oturum"]) {
            return build_form_template(FormTemplateKind::LoginForm, clean_name);
        }
        if has(&["crud", "record", "kayıt yönetim", "müşteri", "ürün liste"]) {
            return build_form_template(FormTemplateKind::CrudForm, clean_name);
        }
        if has(&["dashboard", "kontrol paneli", "yönetim paneli", "analytics"]) {
            return build_form_template(FormTemplateKind::Dashboard, clean_name);
        }
        if has(&["settings", "preferences", "ayarlar", "tercihler"]) {
            return build_form_template(FormTemplateKind::SettingsDialog, clean_name);
        }
    }

    // Compose a bespoke form from every UI cue detected in the prompt.
    let width = if wants_sidebar { 760.0 } else { 620.0 };
    let mut top_y = 14.0_f32;

    let mut form = FormDesign::new_empty(clean_name);
    form.root.width = width;
    form.root.height = 480.0;
    form.root.text = infer_window_title(&p, clean_name);

    if wants_menu {
        let mut menu = WidgetNode::new("menu_top", WidgetKind::MenuBar, 0.0, 0.0);
        menu.width = width;
        menu.height = 28.0;
        form.root.children.push(menu);
        top_y = 34.0;
    }

    if wants_toolbar {
        let mut tb = WidgetNode::new("toolbar_top", WidgetKind::ToolBar, 0.0, top_y - 6.0);
        tb.width = width;
        tb.height = 34.0;
        form.root.children.push(tb);
        top_y += 38.0;
    }

    let content_x = if wants_sidebar { 216.0 } else { 20.0 };
    let content_w = width - content_x - 20.0;

    if wants_search {
        let mut txt = WidgetNode::new("txt_search", WidgetKind::TextBox, content_x, top_y);
        txt.width = (content_w - 104.0).max(160.0);
        txt.height = 30.0;
        txt.placeholder = if is_turkish(&p) {
            "Ara...".to_string()
        } else {
            "Search...".to_string()
        };

        let mut btn = WidgetNode::new(
            "btn_search",
            WidgetKind::Button,
            content_x + txt.width + 8.0,
            top_y,
        );
        btn.width = 96.0;
        btn.height = 30.0;
        btn.text = if is_turkish(&p) {
            "Ara".to_string()
        } else {
            "Search".to_string()
        };
        btn.events
            .insert("on_click".to_string(), "btn_search_Click".to_string());

        form.root.children.push(txt);
        form.root.children.push(btn);
        top_y += 42.0;
    }

    let content_start_y = top_y;
    let mut cursor_y = content_start_y;
    let mut seq = 1usize;

    let push_field = |children: &mut Vec<WidgetNode>, cy: &mut f32, mut node: WidgetNode| {
        node.x = content_x;
        node.y = *cy;
        *cy += node.height + 12.0;
        children.push(node);
    };

    if has(&["settings", "ayarlar", "tercih", "preferences"]) {
        let mut tgl = WidgetNode::new("tgl_dark_theme", WidgetKind::ToggleSwitch, 0.0, 0.0);
        tgl.width = 240.0;
        tgl.checked = true;
        tgl.text = if is_turkish(&p) {
            "Koyu Tema".to_string()
        } else {
            "Dark Theme".to_string()
        };
        push_field(&mut form.root.children, &mut cursor_y, tgl);

        let mut cmb = WidgetNode::new("cmb_language", WidgetKind::ComboBox, 0.0, 0.0);
        cmb.width = 240.0;
        cmb.items = vec!["Türkçe".into(), "English".into()];
        push_field(&mut form.root.children, &mut cursor_y, cmb);
    }

    if has(&[
        "username",
        "kullanıcı",
        "email",
        "e-posta",
        "ad",
        "isim",
        "login",
        "giriş",
    ]) {
        let mut txt = WidgetNode::new(format!("txt_input_{seq}"), WidgetKind::TextBox, 0.0, 0.0);
        seq += 1;
        txt.width = content_w.min(340.0);
        txt.placeholder = if has(&["email", "e-posta"]) {
            "name@example.com".to_string()
        } else if is_turkish(&p) {
            "Kullanıcı adı...".to_string()
        } else {
            "Username...".to_string()
        };
        push_field(&mut form.root.children, &mut cursor_y, txt);
    }

    if has(&["password", "şifre", "parola", "login", "giriş"]) {
        let mut pwd = WidgetNode::new("pwd_secret", WidgetKind::PasswordBox, 0.0, 0.0);
        pwd.width = content_w.min(340.0);
        pwd.placeholder = if is_turkish(&p) {
            "Şifre...".to_string()
        } else {
            "Password...".to_string()
        };
        push_field(&mut form.root.children, &mut cursor_y, pwd);
    }

    if has(&["tab", "sekme"]) {
        let mut tabs = WidgetNode::new("tabs_section", WidgetKind::TabControl, 0.0, 0.0);
        tabs.width = content_w;
        tabs.height = 140.0;
        tabs.items = if is_turkish(&p) {
            vec!["Genel".into(), "Görünüm".into(), "Gelişmiş".into()]
        } else {
            vec!["General".into(), "Appearance".into(), "Advanced".into()]
        };
        push_field(&mut form.root.children, &mut cursor_y, tabs);
    }

    if has(&["date", "tarih", "calendar", "takvim"]) {
        let mut dtp = WidgetNode::new("dtp_date", WidgetKind::DatePicker, 0.0, 0.0);
        dtp.width = 200.0;
        push_field(&mut form.root.children, &mut cursor_y, dtp);
    }

    if has(&["slider", "kaydırıcı", "ses", "volume", "parlaklık"]) {
        let mut sld = WidgetNode::new("sld_level", WidgetKind::Slider, 0.0, 0.0);
        sld.width = content_w.min(300.0);
        sld.value = 60.0;
        push_field(&mut form.root.children, &mut cursor_y, sld);
    }

    if has(&["progress", "ilerleme", "yükleme"]) {
        let mut prg = WidgetNode::new("prg_status", WidgetKind::ProgressBar, 0.0, 0.0);
        prg.width = content_w.min(340.0);
        prg.value = 65.0;
        prg.progress = 0.65;
        push_field(&mut form.root.children, &mut cursor_y, prg);
    }

    if has(&["checkbox", "onay", "hatırla", "remember", "kabul"]) {
        let mut chk = WidgetNode::new("chk_option", WidgetKind::CheckBox, 0.0, 0.0);
        chk.width = 240.0;
        chk.text = if has(&["hatırla", "remember"]) {
            if is_turkish(&p) {
                "Beni hatırla".to_string()
            } else {
                "Remember me".to_string()
            }
        } else if is_turkish(&p) {
            "Seçeneği etkinleştir".to_string()
        } else {
            "Enable option".to_string()
        };
        push_field(&mut form.root.children, &mut cursor_y, chk);
    }

    if has(&["notes", "notlar", "açıklama", "mesaj", "textarea", "yorum"]) {
        let mut txta = WidgetNode::new("txta_notes", WidgetKind::TextArea, 0.0, 0.0);
        txta.width = content_w;
        txta.height = 96.0;
        txta.placeholder = if is_turkish(&p) {
            "Açıklama yazın...".to_string()
        } else {
            "Enter details...".to_string()
        };
        push_field(&mut form.root.children, &mut cursor_y, txta);
    }

    if has(&["list", "liste", "tablo", "kayıt", "records"]) {
        let mut lst = WidgetNode::new("lst_items", WidgetKind::ListBox, 0.0, 0.0);
        lst.width = content_w;
        lst.height = 120.0;
        push_field(&mut form.root.children, &mut cursor_y, lst);
    }

    // Ensure at least one primary content widget + action button exist.
    if cursor_y == content_start_y {
        let mut lbl = WidgetNode::new("lbl_heading", WidgetKind::Label, 0.0, 0.0);
        lbl.width = content_w;
        lbl.style.font_size = 17.0;
        lbl.text = form.root.text.clone();
        push_field(&mut form.root.children, &mut cursor_y, lbl);

        let mut txt = WidgetNode::new(format!("txt_input_{seq}"), WidgetKind::TextBox, 0.0, 0.0);
        txt.width = content_w.min(340.0);
        push_field(&mut form.root.children, &mut cursor_y, txt);
    }

    let mut btn_primary = WidgetNode::new("btn_primary", WidgetKind::Button, content_x, cursor_y);
    btn_primary.width = 148.0;
    btn_primary.height = 36.0;
    btn_primary.text = if has(&["login", "giriş"]) {
        if is_turkish(&p) {
            "Giriş Yap"
        } else {
            "Sign In"
        }
    } else if has(&["save", "kaydet", "settings", "ayarlar"]) {
        if is_turkish(&p) {
            "Kaydet"
        } else {
            "Save"
        }
    } else if is_turkish(&p) {
        "Uygula"
    } else {
        "Submit"
    }
    .to_string();
    btn_primary
        .events
        .insert("on_click".to_string(), "btn_primary_Click".to_string());
    form.root.children.push(btn_primary);
    cursor_y += 52.0;

    let final_height = (cursor_y + if wants_status { 40.0 } else { 20.0 }).max(380.0);
    form.root.height = final_height;

    if wants_sidebar {
        let sidebar_top = if wants_toolbar {
            68.0
        } else if wants_menu {
            34.0
        } else {
            14.0
        };
        let sidebar_h =
            (final_height - sidebar_top - if wants_status { 38.0 } else { 14.0 }).max(180.0);
        let mut sidebar = WidgetNode::new("panel_sidebar", WidgetKind::Panel, 12.0, sidebar_top);
        sidebar.width = 190.0;
        sidebar.height = sidebar_h;

        let mut nav = WidgetNode::new("tree_sidebar", WidgetKind::TreeView, 10.0, 10.0);
        nav.width = 170.0;
        nav.height = (sidebar_h - 20.0).max(120.0);
        nav.text = if is_turkish(&p) {
            "Menü".to_string()
        } else {
            "Navigation".to_string()
        };
        nav.items = if is_turkish(&p) {
            vec![
                "Genel".into(),
                "Görünüm".into(),
                "Kısayollar".into(),
                "Hakkında".into(),
            ]
        } else {
            vec![
                "General".into(),
                "Appearance".into(),
                "Shortcuts".into(),
                "About".into(),
            ]
        };
        sidebar.children.push(nav);
        form.root.children.push(sidebar);
    }

    if wants_status {
        let mut sts = WidgetNode::new("sts_bar", WidgetKind::StatusBar, 0.0, final_height - 28.0);
        sts.width = width;
        sts.height = 28.0;
        sts.text = if is_turkish(&p) {
            "Hazır".to_string()
        } else {
            "Ready".to_string()
        };
        form.root.children.push(sts);
    }

    form
}

fn is_turkish(p: &str) -> bool {
    [
        "ayar", "menü", "arama", "durum", "çubuk", "giriş", "şifre", "kaydet", "pencere", "buton",
        "liste", "ekran", "sol ", "alt", "üst",
    ]
    .iter()
    .any(|kw| p.contains(kw))
}

fn infer_window_title(p: &str, fallback: &str) -> String {
    if p.contains("ayarlar") {
        "Ayarlar".to_string()
    } else if p.contains("settings") {
        "Settings".to_string()
    } else if p.contains("giriş") {
        "Giriş Ekranı".to_string()
    } else if p.contains("login") {
        "Sign In".to_string()
    } else if p.contains("dashboard") || p.contains("panel") {
        "Dashboard".to_string()
    } else {
        fallback.to_string()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn generates_turkish_sidebar_search_status_settings_form() {
        let form = generate_form_from_prompt(
            "Sol menülü, üstte arama çubuklu, altta durum çubuklu bir ayarlar penceresi oluştur",
            "SettingsWindow",
        );
        assert_eq!(form.root.text, "Ayarlar");
        assert!(form.root.children.iter().any(|w| w.id == "panel_sidebar"));
        assert!(form.root.children.iter().any(|w| w.id == "txt_search"));
        assert!(form
            .root
            .children
            .iter()
            .any(|w| w.kind == WidgetKind::StatusBar));
        assert!(form
            .root
            .children
            .iter()
            .any(|w| w.kind == WidgetKind::ToggleSwitch));
    }

    #[test]
    fn strips_markdown_fences_when_parsing_ai_json() {
        let sample = build_form_template(FormTemplateKind::LoginForm, "LoginForm");
        let fenced = format!("```json\n{}\n```", sample.to_json_pretty().unwrap());
        let parsed = parse_ai_form_json(&fenced).expect("parse fenced json");
        assert_eq!(parsed.root.text, "Sign In");
        assert!(!parsed.root.children.is_empty());
    }

    #[test]
    fn refines_existing_form_iteratively_without_losing_controls() {
        let base = build_form_template(FormTemplateKind::LoginForm, "LoginForm");
        let orig_count = base.root.children.len();
        let refined = refine_form_from_prompt(
            &base,
            "Koyu tema uygula, doğrulama ekle, veri bağla, şifremi unuttum ve iptal butonu ekle",
        );
        assert!(refined.root.children.len() > orig_count);
        assert_eq!(
            refined.tokens.surface_color,
            crate::schema::DesignTokens::dark_preset().surface_color
        );
        assert!(refined
            .root
            .children
            .iter()
            .any(|w| w.id == "lnk_forgot_password"));
        assert!(refined.root.children.iter().any(|w| w.id == "btn_cancel"));
        assert!(!refined.model_fields.is_empty());
    }
}
