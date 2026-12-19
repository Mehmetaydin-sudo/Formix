use crate::schema::{FormDesign, WidgetKind, WidgetNode};

/// Built-in starter form templates ready for instant visual editing and code generation.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum FormTemplateKind {
    Blank,
    LoginForm,
    SettingsDialog,
    Dashboard,
    CrudForm,
}

impl FormTemplateKind {
    pub const ALL: [Self; 5] = [
        Self::Blank,
        Self::LoginForm,
        Self::SettingsDialog,
        Self::Dashboard,
        Self::CrudForm,
    ];

    pub const fn display_name(self) -> &'static str {
        match self {
            Self::Blank => "Blank Form",
            Self::LoginForm => "Login Dialog",
            Self::SettingsDialog => "Settings Window",
            Self::Dashboard => "App Dashboard",
            Self::CrudForm => "Master-Detail CRUD",
        }
    }

    pub const fn default_form_name(self) -> &'static str {
        match self {
            Self::Blank => "MainForm",
            Self::LoginForm => "LoginForm",
            Self::SettingsDialog => "SettingsDialog",
            Self::Dashboard => "DashboardForm",
            Self::CrudForm => "RecordsForm",
        }
    }
}

/// Builds a clean, non-overlapping `FormDesign` from one of the built-in templates.
pub fn build_form_template(kind: FormTemplateKind, form_name: &str) -> FormDesign {
    let name = if form_name.trim().is_empty() {
        kind.default_form_name()
    } else {
        form_name.trim()
    };

    match kind {
        FormTemplateKind::Blank => FormDesign::new_empty(name),
        FormTemplateKind::LoginForm => build_login_form(name),
        FormTemplateKind::SettingsDialog => build_settings_dialog(name),
        FormTemplateKind::Dashboard => build_dashboard_form(name),
        FormTemplateKind::CrudForm => build_crud_form(name),
    }
}

fn build_login_form(name: &str) -> FormDesign {
    let mut form = FormDesign::new_empty(name);
    form.root.text = "Sign In".to_string();
    form.root.width = 440.0;
    form.root.height = 340.0;

    let mut title = WidgetNode::new("lbl_title", WidgetKind::Label, 40.0, 28.0);
    title.text = "Welcome Back".to_string();
    title.width = 360.0;
    title.height = 30.0;
    title.style.font_size = 20.0;

    let mut lbl_user = WidgetNode::new("lbl_username", WidgetKind::Label, 40.0, 74.0);
    lbl_user.text = "Username or Email".to_string();
    lbl_user.width = 200.0;

    let mut txt_user = WidgetNode::new("txt_username", WidgetKind::TextBox, 40.0, 98.0);
    txt_user.width = 360.0;
    txt_user.height = 32.0;
    txt_user.placeholder = "you@example.com".to_string();

    let mut lbl_pass = WidgetNode::new("lbl_password", WidgetKind::Label, 40.0, 142.0);
    lbl_pass.text = "Password".to_string();
    lbl_pass.width = 200.0;

    let mut pwd = WidgetNode::new("pwd_password", WidgetKind::PasswordBox, 40.0, 166.0);
    pwd.width = 360.0;
    pwd.height = 32.0;
    pwd.placeholder = "Enter password...".to_string();

    let mut chk = WidgetNode::new("chk_remember", WidgetKind::CheckBox, 40.0, 210.0);
    chk.text = "Remember me".to_string();
    chk.width = 160.0;

    let mut lnk = WidgetNode::new("lnk_forgot", WidgetKind::LinkButton, 260.0, 210.0);
    lnk.text = "Forgot password?".to_string();
    lnk.width = 140.0;

    let mut btn = WidgetNode::new("btn_login", WidgetKind::Button, 40.0, 256.0);
    btn.text = "Sign In".to_string();
    btn.width = 360.0;
    btn.height = 38.0;
    btn.events
        .insert("on_click".to_string(), "btn_login_Click".to_string());

    form.root.children = vec![title, lbl_user, txt_user, lbl_pass, pwd, chk, lnk, btn];
    form
}

fn build_settings_dialog(name: &str) -> FormDesign {
    let mut form = FormDesign::new_empty(name);
    form.root.text = "Settings".to_string();
    form.root.width = 620.0;
    form.root.height = 440.0;

    let mut txt_search = WidgetNode::new("txt_search", WidgetKind::TextBox, 20.0, 16.0);
    txt_search.width = 580.0;
    txt_search.height = 30.0;
    txt_search.placeholder = "Search settings...".to_string();

    let mut tabs = WidgetNode::new("tabs_settings", WidgetKind::TabControl, 20.0, 58.0);
    tabs.width = 580.0;
    tabs.height = 290.0;
    tabs.items = vec![
        "General".to_string(),
        "Appearance".to_string(),
        "Editor".to_string(),
    ];

    let mut tgl_dark = WidgetNode::new("tgl_dark_mode", WidgetKind::ToggleSwitch, 20.0, 44.0);
    tgl_dark.text = "Enable Dark Theme".to_string();
    tgl_dark.checked = true;
    tgl_dark.width = 220.0;
    tgl_dark.events.insert(
        "on_checked_changed".to_string(),
        "on_theme_toggled".to_string(),
    );

    let mut lbl_lang = WidgetNode::new("lbl_language", WidgetKind::Label, 20.0, 88.0);
    lbl_lang.text = "Interface Language".to_string();
    lbl_lang.width = 180.0;

    let mut cmb_lang = WidgetNode::new("cmb_language", WidgetKind::ComboBox, 20.0, 114.0);
    cmb_lang.width = 220.0;
    cmb_lang.items = vec!["English".to_string(), "Türkçe".to_string()];

    let mut lbl_font = WidgetNode::new("lbl_font_size", WidgetKind::Label, 280.0, 88.0);
    lbl_font.text = "Editor Font Size".to_string();
    lbl_font.width = 180.0;

    let mut num_font = WidgetNode::new("num_font_size", WidgetKind::NumericUpDown, 280.0, 114.0);
    num_font.min_value = 10.0;
    num_font.max_value = 28.0;
    num_font.value = 14.0;

    let mut chk_autosave = WidgetNode::new("chk_autosave", WidgetKind::CheckBox, 20.0, 164.0);
    chk_autosave.text = "Auto-save files on focus loss".to_string();
    chk_autosave.width = 260.0;

    tabs.children = vec![
        tgl_dark,
        lbl_lang,
        cmb_lang,
        lbl_font,
        num_font,
        chk_autosave,
    ];

    let mut btn_cancel = WidgetNode::new("btn_cancel", WidgetKind::Button, 376.0, 360.0);
    btn_cancel.text = "Cancel".to_string();
    btn_cancel.width = 104.0;
    btn_cancel
        .events
        .insert("on_click".to_string(), "btn_cancel_Click".to_string());

    let mut btn_save = WidgetNode::new("btn_save", WidgetKind::Button, 492.0, 360.0);
    btn_save.text = "Save Settings".to_string();
    btn_save.width = 108.0;
    btn_save
        .events
        .insert("on_click".to_string(), "btn_save_Click".to_string());

    let mut status = WidgetNode::new("sts_settings", WidgetKind::StatusBar, 0.0, 412.0);
    status.width = 620.0;
    status.height = 28.0;
    status.text = "Settings loaded from config".to_string();

    form.root.children = vec![txt_search, tabs, btn_cancel, btn_save, status];
    form
}

fn build_dashboard_form(name: &str) -> FormDesign {
    let mut form = FormDesign::new_empty(name);
    form.root.text = "Dashboard".to_string();
    form.root.width = 760.0;
    form.root.height = 480.0;

    let mut menu = WidgetNode::new("menu_main", WidgetKind::MenuBar, 0.0, 0.0);
    menu.width = 760.0;
    menu.height = 28.0;

    let mut toolbar = WidgetNode::new("toolbar_main", WidgetKind::ToolBar, 0.0, 28.0);
    toolbar.width = 760.0;
    toolbar.height = 34.0;

    let mut sidebar = WidgetNode::new("panel_sidebar", WidgetKind::Panel, 12.0, 74.0);
    sidebar.width = 190.0;
    sidebar.height = 366.0;
    let mut tree = WidgetNode::new("tree_nav", WidgetKind::TreeView, 10.0, 12.0);
    tree.width = 170.0;
    tree.height = 340.0;
    tree.text = "Navigation".to_string();
    tree.items = vec![
        "Overview".to_string(),
        "Analytics".to_string(),
        "Projects".to_string(),
        "Settings".to_string(),
    ];
    sidebar.children.push(tree);

    let mut grp_metrics = WidgetNode::new("grp_metrics", WidgetKind::GroupBox, 216.0, 74.0);
    grp_metrics.text = "System Health".to_string();
    grp_metrics.width = 532.0;
    grp_metrics.height = 170.0;

    let mut lbl_cpu = WidgetNode::new("lbl_cpu", WidgetKind::Label, 16.0, 32.0);
    lbl_cpu.text = "Build Pipeline Progress".to_string();
    lbl_cpu.width = 240.0;

    let mut prg = WidgetNode::new("prg_build", WidgetKind::ProgressBar, 16.0, 62.0);
    prg.width = 496.0;
    prg.value = 72.0;
    prg.progress = 0.72;

    let mut lbl_scale = WidgetNode::new("lbl_throttle", WidgetKind::Label, 16.0, 98.0);
    lbl_scale.text = "Worker Concurrency".to_string();
    lbl_scale.width = 200.0;

    let mut sld = WidgetNode::new("sld_workers", WidgetKind::Slider, 16.0, 126.0);
    sld.width = 300.0;
    sld.min_value = 1.0;
    sld.max_value = 16.0;
    sld.value = 8.0;

    let mut btn_refresh = WidgetNode::new("btn_refresh", WidgetKind::Button, 384.0, 118.0);
    btn_refresh.text = "Refresh Now".to_string();
    btn_refresh.width = 128.0;
    btn_refresh
        .events
        .insert("on_click".to_string(), "btn_refresh_Click".to_string());

    grp_metrics.children = vec![lbl_cpu, prg, lbl_scale, sld, btn_refresh];

    let mut grp_activity = WidgetNode::new("grp_activity", WidgetKind::GroupBox, 216.0, 256.0);
    grp_activity.text = "Recent Events".to_string();
    grp_activity.width = 532.0;
    grp_activity.height = 184.0;
    let mut lst = WidgetNode::new("lst_events", WidgetKind::ListBox, 16.0, 30.0);
    lst.width = 496.0;
    lst.height = 138.0;
    lst.items = vec![
        "v1.0.0 release published".to_string(),
        "CI pipeline passed on Linux & Windows".to_string(),
        "Rust egui generator enabled".to_string(),
    ];
    grp_activity.children.push(lst);

    let mut status = WidgetNode::new("sts_dashboard", WidgetKind::StatusBar, 0.0, 452.0);
    status.width = 760.0;
    status.height = 28.0;
    status.text = "Connected — All systems operational".to_string();

    form.root.children = vec![menu, toolbar, sidebar, grp_metrics, grp_activity, status];
    form
}

fn build_crud_form(name: &str) -> FormDesign {
    let mut form = FormDesign::new_empty(name);
    form.root.text = "Record Manager".to_string();
    form.root.width = 720.0;
    form.root.height = 460.0;

    let mut txt_filter = WidgetNode::new("txt_filter", WidgetKind::TextBox, 16.0, 16.0);
    txt_filter.width = 360.0;
    txt_filter.height = 32.0;
    txt_filter.placeholder = "Filter records...".to_string();

    let mut btn_add = WidgetNode::new("btn_add", WidgetKind::Button, 392.0, 16.0);
    btn_add.text = "+ Add".to_string();
    btn_add.width = 96.0;
    btn_add
        .events
        .insert("on_click".to_string(), "btn_add_Click".to_string());

    let mut btn_delete = WidgetNode::new("btn_delete", WidgetKind::Button, 500.0, 16.0);
    btn_delete.text = "Delete".to_string();
    btn_delete.width = 96.0;
    btn_delete
        .events
        .insert("on_click".to_string(), "btn_delete_Click".to_string());

    let mut lst_records = WidgetNode::new("lst_records", WidgetKind::ListBox, 16.0, 62.0);
    lst_records.width = 240.0;
    lst_records.height = 354.0;
    lst_records.items = vec![
        "Record #101 — Alpha".to_string(),
        "Record #102 — Beta".to_string(),
        "Record #103 — Gamma".to_string(),
    ];
    lst_records.events.insert(
        "on_selection_changed".to_string(),
        "on_record_selected".to_string(),
    );

    let mut grp_detail = WidgetNode::new("grp_detail", WidgetKind::GroupBox, 272.0, 62.0);
    grp_detail.text = "Record Details".to_string();
    grp_detail.width = 432.0;
    grp_detail.height = 354.0;

    let mut lbl_name = WidgetNode::new("lbl_name", WidgetKind::Label, 16.0, 32.0);
    lbl_name.text = "Title".to_string();
    let mut txt_name = WidgetNode::new("txt_title", WidgetKind::TextBox, 16.0, 56.0);
    txt_name.width = 396.0;
    txt_name.placeholder = "Record title...".to_string();

    let mut lbl_date = WidgetNode::new("lbl_date", WidgetKind::Label, 16.0, 100.0);
    lbl_date.text = "Due Date".to_string();
    let mut dtp = WidgetNode::new("dtp_due", WidgetKind::DatePicker, 16.0, 124.0);
    dtp.width = 200.0;

    let mut chk_active = WidgetNode::new("chk_active", WidgetKind::CheckBox, 240.0, 126.0);
    chk_active.text = "Active".to_string();
    chk_active.checked = true;

    let mut txta = WidgetNode::new("txta_notes", WidgetKind::TextArea, 16.0, 168.0);
    txta.width = 396.0;
    txta.height = 112.0;
    txta.placeholder = "Notes...".to_string();

    let mut btn_save = WidgetNode::new("btn_save", WidgetKind::Button, 284.0, 296.0);
    btn_save.text = "Save Changes".to_string();
    btn_save.width = 128.0;
    btn_save
        .events
        .insert("on_click".to_string(), "btn_save_Click".to_string());

    grp_detail.children = vec![
        lbl_name, txt_name, lbl_date, dtp, chk_active, txta, btn_save,
    ];

    let mut status = WidgetNode::new("sts_crud", WidgetKind::StatusBar, 0.0, 432.0);
    status.width = 720.0;
    status.height = 28.0;
    status.text = "3 records loaded".to_string();

    form.root.children = vec![
        txt_filter,
        btn_add,
        btn_delete,
        lst_records,
        grp_detail,
        status,
    ];
    form
}
