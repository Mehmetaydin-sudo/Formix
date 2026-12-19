use crate::error::DesignerError;
use crate::schema::{FormDesign, WidgetKind, WidgetNode};
use crate::templates::{build_form_template, FormTemplateKind};

/// System prompt for optional external LLM backends producing Formix `.uidesign.json` directly.
pub const AI_FORM_SYSTEM_PROMPT: &str = r#"You are a Formix UI Designer generator. Return ONLY valid JSON matching the Formix `.uidesign.json` schema (`FormDesign`), with non-overlapping widgets inside `root.children`. Supported widget kinds: Panel, StackPanel, Grid, GroupBox, ScrollViewer, TabControl, MenuBar, ToolBar, Button, ToggleButton, LinkButton, TextBox, TextArea, PasswordBox, NumericUpDown, CheckBox, RadioButton, ToggleSwitch, ComboBox, DatePicker, Label, Image, Separator, Slider, ProgressBar, ListBox, TreeView, StatusBar."#;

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
}
