pub mod cpp_gtk4;
pub mod csharp_avalonia;
pub mod error;
pub mod flutter_dart;
pub mod plugin;
pub mod python_pyside6;
pub mod react_tailwind;
pub mod rust_egui;
pub mod rust_iced;
pub mod rust_slint;
pub mod svelte_tailwind;
pub mod templates;
pub mod util;
pub mod web_html;
pub mod writer;

pub use cpp_gtk4::CppGtk4Generator;
pub use csharp_avalonia::CSharpAvaloniaGenerator;
pub use error::CodegenError;
pub use flutter_dart::FlutterDartGenerator;
pub use plugin::{discover_cli_plugins, CliPluginGenerator, CodegenPluginManifest};
pub use python_pyside6::PythonPySide6Generator;
pub use react_tailwind::ReactTailwindGenerator;
pub use rust_egui::RustEguiGenerator;
pub use rust_iced::RustIcedGenerator;
pub use rust_slint::RustSlintGenerator;
pub use svelte_tailwind::SvelteTailwindGenerator;
pub use templates::{
    create_project_from_template, sanitize_project_name, CreatedProject, ProjectTemplateKind,
};
pub use util::AUTO_GENERATED_HEADER;
pub use web_html::WebHtmlGenerator;
pub use writer::{write_generated_files, WriteReport};

use ide_designer::FormDesign;
use std::collections::HashMap;
use std::path::PathBuf;

/// Language-agnostic UI intermediate document consumed by code generators.
pub type UiDocument = FormDesign;

/// Single output file produced by a code generator.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GeneratedFile {
    pub relative_path: PathBuf,
    pub content: String,
}

/// Pair of generated artifacts enforcing strict separation between designer-owned code
/// and user-authored business logic.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GeneratedFiles {
    /// Always overwritten on regeneration (contains auto-generated warning header).
    pub designer_file: GeneratedFile,
    /// Created ONLY when absent on disk; never overwrites user code.
    pub user_stub_file: GeneratedFile,
}

/// Extension point implemented per UI framework target (e.g. `csharp_avalonia`, `cpp_gtk4`).
pub trait CodeGenerator: Send + Sync {
    fn target_id(&self) -> &str;
    fn display_name(&self) -> &str;
    fn generate(&self, doc: &UiDocument, form_name: &str) -> Result<GeneratedFiles, CodegenError>;
}

/// Registry mapping `LanguageProfile::codegen_target` names to concrete code generators.
#[derive(Default)]
pub struct CodegenRegistry {
    generators: HashMap<String, Box<dyn CodeGenerator>>,
}

impl CodegenRegistry {
    pub fn new() -> Self {
        Self::default()
    }

    /// Creates a registry pre-populated with all 7 built-in targets
    /// (`csharp_avalonia`, `cpp_gtk4`, `python_pyside6`, `rust_egui`, `rust_slint`,
    /// `web_html`, `react_tailwind`).
    pub fn with_builtin_generators() -> Self {
        let mut reg = Self::new();
        reg.register(Box::new(CSharpAvaloniaGenerator));
        reg.register(Box::new(CppGtk4Generator));
        reg.register(Box::new(PythonPySide6Generator));
        reg.register(Box::new(RustEguiGenerator));
        reg.register(Box::new(RustIcedGenerator));
        reg.register(Box::new(RustSlintGenerator));
        reg.register(Box::new(WebHtmlGenerator));
        reg.register(Box::new(ReactTailwindGenerator));
        reg.register(Box::new(SvelteTailwindGenerator));
        reg.register(Box::new(FlutterDartGenerator));
        reg
    }

    /// Loads external CLI codegen plugins from `plugins_dir/*.toml` and registers them.
    pub fn load_plugins_from_dir(&mut self, plugins_dir: &std::path::Path) -> usize {
        let discovered = discover_cli_plugins(plugins_dir);
        let count = discovered.len();
        for plugin in discovered {
            self.register(Box::new(plugin));
        }
        count
    }

    pub fn register(&mut self, generator: Box<dyn CodeGenerator>) {
        let key = normalize_target_key(generator.target_id());
        self.generators.insert(key, generator);
    }

    pub fn supports(&self, target_id: &str) -> bool {
        self.generators
            .contains_key(&normalize_target_key(target_id))
    }

    pub fn available_targets(&self) -> Vec<(&str, &str)> {
        let mut list: Vec<(&str, &str)> = self
            .generators
            .values()
            .map(|g| (g.target_id(), g.display_name()))
            .collect();
        list.sort_by_key(|(id, _)| *id);
        list
    }

    pub fn generate(
        &self,
        target_id: &str,
        doc: &UiDocument,
        form_name: &str,
    ) -> Result<GeneratedFiles, CodegenError> {
        let key = normalize_target_key(target_id);
        let generator = self
            .generators
            .get(&key)
            .ok_or_else(|| CodegenError::UnsupportedTarget(target_id.to_string()))?;
        generator.generate(doc, form_name)
    }
}

/// Normalizes target IDs so both `csharp_avalonia` and `csharp-avalonia` resolve identically.
fn normalize_target_key(id: &str) -> String {
    id.trim().to_ascii_lowercase().replace('-', "_")
}

#[cfg(test)]
mod tests {
    use super::*;
    use ide_designer::{WidgetKind, WidgetNode};
    use std::fs;
    use std::time::{SystemTime, UNIX_EPOCH};

    fn sample_login_form() -> UiDocument {
        let mut form = FormDesign::new_empty("LoginForm");

        let mut lbl = WidgetNode::new("lbl_user", WidgetKind::Label, 24.0, 24.0);
        lbl.text = "Kullanıcı Adı".to_string();

        let mut txt = WidgetNode::new("txt_user", WidgetKind::TextBox, 24.0, 56.0);
        txt.placeholder = "Adınızı girin".to_string();

        let mut chk = WidgetNode::new("chk_remember", WidgetKind::CheckBox, 24.0, 96.0);
        chk.text = "Beni Hatırla".to_string();
        chk.checked = true;

        let mut btn = WidgetNode::new("btn_login", WidgetKind::Button, 24.0, 136.0);
        btn.text = "Giriş Yap".to_string();
        btn.events
            .insert("on_click".to_string(), "btn_login_Click".to_string());

        form.root.children.push(lbl);
        form.root.children.push(txt);
        form.root.children.push(chk);
        form.root.children.push(btn);
        form
    }

    #[test]
    fn generates_valid_csharp_avalonia_designer_and_stub() {
        let reg = CodegenRegistry::with_builtin_generators();
        assert!(reg.supports("csharp_avalonia"));
        assert!(reg.supports("csharp-avalonia"));

        let doc = sample_login_form();
        let files = reg
            .generate("csharp_avalonia", &doc, "LoginForm")
            .expect("csharp codegen");

        assert_eq!(
            files.designer_file.relative_path,
            PathBuf::from("LoginForm.designer.cs")
        );
        assert_eq!(
            files.user_stub_file.relative_path,
            PathBuf::from("LoginForm.cs")
        );

        let designer = &files.designer_file.content;
        assert!(designer.starts_with(AUTO_GENERATED_HEADER));
        assert!(designer.contains("public partial class LoginForm : Window"));
        assert!(designer.contains("private TextBlock lbl_user = null!;"));
        assert!(designer.contains("private TextBox txt_user = null!;"));
        assert!(designer.contains("private CheckBox chk_remember = null!;"));
        assert!(designer.contains("private Button btn_login = null!;"));
        assert!(designer.contains("Canvas.SetLeft(btn_login, 24);"));
        assert!(designer.contains("Canvas.SetTop(btn_login, 136);"));
        assert!(designer.contains("btn_login.Click += btn_login_Click;"));

        let stub = &files.user_stub_file.content;
        assert!(stub.contains("public partial class LoginForm : Window"));
        assert!(stub.contains("InitializeComponent();"));
        assert!(stub.contains("private void btn_login_Click(object? sender, RoutedEventArgs e)"));
    }

    #[test]
    fn generates_valid_cpp_gtk4_header_and_stub() {
        let reg = CodegenRegistry::with_builtin_generators();
        assert!(reg.supports("cpp_gtk4"));

        let doc = sample_login_form();
        let files = reg
            .generate("cpp_gtk4", &doc, "LoginForm")
            .expect("cpp gtk4 codegen");

        assert_eq!(
            files.designer_file.relative_path,
            PathBuf::from("login_form_ui.hpp")
        );
        assert_eq!(
            files.user_stub_file.relative_path,
            PathBuf::from("login_form.cpp")
        );

        let hpp = &files.designer_file.content;
        assert!(hpp.starts_with(AUTO_GENERATED_HEADER));
        assert!(hpp.contains("gtk_fixed_new()"));
        assert!(hpp.contains("gtk_label_new(\"Kullanıcı Adı\")"));
        assert!(hpp.contains("gtk_entry_new()"));
        assert!(hpp.contains("gtk_check_button_new_with_label(\"Beni Hatırla\")"));
        assert!(hpp.contains("gtk_button_new_with_label(\"Giriş Yap\")"));
        assert!(hpp.contains("gtk_fixed_put(GTK_FIXED(fixed_root), btn_login, 24, 136);"));
        assert!(hpp.contains(
            "g_signal_connect(btn_login, \"clicked\", G_CALLBACK(btn_login_Click), user_data);"
        ));

        let cpp = &files.user_stub_file.content;
        assert!(cpp.contains("#include \"login_form_ui.hpp\""));
        assert!(cpp.contains("void btn_login_Click(GtkWidget* widget, gpointer user_data)"));
    }

    #[test]
    fn protects_existing_user_stub_file_while_updating_designer_file() {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0);
        let dir = std::env::temp_dir().join(format!("formix_codegen_protect_{nanos}"));
        let _ = fs::create_dir_all(&dir);

        let reg = CodegenRegistry::with_builtin_generators();
        let mut doc = sample_login_form();

        // First generation creates both files.
        let gen1 = reg
            .generate("csharp_avalonia", &doc, "MainForm")
            .expect("gen1");
        let report1 = write_generated_files(&dir, &gen1).expect("write1");
        assert!(report1.user_stub_created);
        assert!(report1.designer_path.exists());
        assert!(report1.user_stub_path.exists());

        // User writes custom business logic into MainForm.cs.
        let custom_user_code = "// USER BUSINESS LOGIC — MUST NEVER BE OVERWRITTEN\npublic partial class MainForm { int secret = 42; }\n";
        fs::write(&report1.user_stub_path, custom_user_code).expect("write user code");

        // User adds a new button in the designer and regenerates.
        let mut btn2 = WidgetNode::new("btn_extra", WidgetKind::Button, 200.0, 136.0);
        btn2.text = "İptal".to_string();
        doc.root.children.push(btn2);

        let gen2 = reg
            .generate("csharp_avalonia", &doc, "MainForm")
            .expect("gen2");
        let report2 = write_generated_files(&dir, &gen2).expect("write2");

        // Designer file MUST be updated, user stub MUST be completely untouched!
        assert!(!report2.user_stub_created);
        let updated_designer = fs::read_to_string(&report2.designer_path).expect("read designer");
        assert!(updated_designer.contains("private Button btn_extra = null!;"));

        let preserved_user = fs::read_to_string(&report2.user_stub_path).expect("read user");
        assert_eq!(preserved_user, custom_user_code);

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn handles_turkish_form_names_reserved_keywords_nested_panels_and_all_signals() {
        let mut form = FormDesign::new_empty("GirişFormu");
        form.root
            .events
            .insert("on_load".to_string(), "OnFormLoad".to_string());
        form.root
            .events
            .insert("on_close".to_string(), "OnFormClose".to_string());

        let mut panel = WidgetNode::new("panel_1", WidgetKind::Panel, 16.0, 16.0);
        let mut reserved_btn = WidgetNode::new("event", WidgetKind::Button, 12.0, 12.0);
        reserved_btn.text = "Kaydet \"Şimdi\"".to_string();
        reserved_btn
            .events
            .insert("on_click".to_string(), "event_Click".to_string());
        panel.children.push(reserved_btn);

        let mut combo = WidgetNode::new("cmb_lang", WidgetKind::ComboBox, 12.0, 56.0);
        combo.items = vec!["C#".to_string(), "C++".to_string()];
        combo.events.insert(
            "on_selection_changed".to_string(),
            "cmb_lang_SelectionChanged".to_string(),
        );
        panel.children.push(combo);
        form.root.children.push(panel);

        let reg = CodegenRegistry::with_builtin_generators();

        // Verify C# Avalonia output
        let cs = reg
            .generate("csharp_avalonia", &form, "GirişFormu")
            .expect("cs gen");
        assert_eq!(
            cs.designer_file.relative_path,
            PathBuf::from("GirisFormu.designer.cs")
        );
        assert!(cs
            .designer_file
            .content
            .contains("private Button ctrl_event = null!;"));
        assert!(cs
            .designer_file
            .content
            .contains("panel_1.Children.Add(ctrl_event);"));
        assert!(cs
            .designer_file
            .content
            .contains("this.Opened += OnFormLoad;"));
        assert!(cs
            .designer_file
            .content
            .contains("this.Closed += OnFormClose;"));

        // Verify C++ GTK4 output
        let cpp = reg
            .generate("cpp_gtk4", &form, "GirişFormu")
            .expect("cpp gen");
        assert_eq!(
            cpp.designer_file.relative_path,
            PathBuf::from("giris_formu_ui.hpp")
        );
        assert!(cpp
            .designer_file
            .content
            .contains("GtkWidget* ctrl_event = nullptr;"));
        assert!(cpp
            .designer_file
            .content
            .contains("gtk_fixed_put(GTK_FIXED(panel_1), ctrl_event, 12, 12);"));
        assert!(cpp.designer_file.content.contains(
            "void cmb_lang_SelectionChanged(GObject* object, GParamSpec* pspec, gpointer user_data);"
        ));
        assert!(cpp.designer_file.content.contains(
            "g_signal_connect(window, \"destroy\", G_CALLBACK(OnFormClose), user_data);"
        ));

        // If `clang++` is available, compile-check the generated C++ with minimal GTK4 stub headers under -Wall -Wextra -Werror!
        let clangpp_ok = std::process::Command::new("clang++")
            .arg("--version")
            .output()
            .is_ok_and(|o| o.status.success());
        if clangpp_ok {
            let nanos = SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .map(|d| d.as_nanos())
                .unwrap_or(0);
            let dir = std::env::temp_dir().join(format!("formix_cpp_syntax_{nanos}"));
            let gtk_dir = dir.join("gtk");
            fs::create_dir_all(&gtk_dir).expect("mkdir gtk");
            fs::write(
                gtk_dir.join("gtk.h"),
                r#"#pragma once
struct GtkWidget {};
struct GtkWindow {};
struct GtkFixed {};
struct GtkEditable {};
struct GtkEntry {};
struct GtkCheckButton {};
struct GtkDropDown {};
struct GtkProgressBar {};
struct GtkApplication {};
struct GObject {};
struct GParamSpec {};
struct GApplication {};
typedef void* gpointer;
typedef void (*GCallback)(void);
#define TRUE 1
#define FALSE 0
#define G_APPLICATION_DEFAULT_FLAGS 0
#define GTK_WINDOW(x) ((GtkWindow*)(x))
#define GTK_FIXED(x) ((GtkFixed*)(x))
#define GTK_EDITABLE(x) ((GtkEditable*)(x))
#define GTK_ENTRY(x) ((GtkEntry*)(x))
#define GTK_CHECK_BUTTON(x) ((GtkCheckButton*)(x))
#define GTK_DROP_DOWN(x) ((GtkDropDown*)(x))
#define GTK_PROGRESS_BAR(x) ((GtkProgressBar*)(x))
#define G_APPLICATION(x) ((GApplication*)(x))
#define G_CALLBACK(f) ((GCallback)(f))
GtkWidget* gtk_application_window_new(GtkApplication*);
void gtk_window_set_title(GtkWindow*, const char*);
void gtk_window_set_default_size(GtkWindow*, int, int);
GtkWidget* gtk_fixed_new(void);
void gtk_window_set_child(GtkWindow*, GtkWidget*);
void gtk_window_present(GtkWindow*);
GtkWidget* gtk_button_new_with_label(const char*);
GtkWidget* gtk_label_new(const char*);
GtkWidget* gtk_entry_new(void);
void gtk_editable_set_text(GtkEditable*, const char*);
void gtk_entry_set_placeholder_text(GtkEntry*, const char*);
GtkWidget* gtk_check_button_new_with_label(const char*);
void gtk_check_button_set_active(GtkCheckButton*, int);
GtkWidget* gtk_drop_down_new_from_strings(const char* const*);
void gtk_drop_down_set_selected(GtkDropDown*, unsigned int);
GtkWidget* gtk_progress_bar_new(void);
void gtk_progress_bar_set_fraction(GtkProgressBar*, double);
void gtk_widget_set_size_request(GtkWidget*, int, int);
void gtk_widget_set_sensitive(GtkWidget*, int);
void gtk_widget_set_visible(GtkWidget*, int);
void gtk_fixed_put(GtkFixed*, GtkWidget*, double, double);
unsigned long g_signal_connect(void*, const char*, GCallback, gpointer);
GtkApplication* gtk_application_new(const char*, int);
int g_application_run(GApplication*, int, char**);
void g_object_unref(void*);
"#,
            )
            .expect("write stub gtk.h");

            let report = write_generated_files(&dir, &cpp).expect("write cpp files");
            let status = std::process::Command::new("clang++")
                .args([
                    "-std=c++20",
                    "-Wall",
                    "-Wextra",
                    "-Werror",
                    "-fsyntax-only",
                    // GitHub's windows-latest image pairs newer MSVC STL headers with an older LLVM Clang;
                    // suppress STL1000 version mismatch while keeping strict C++20 syntax checking.
                    "-D_ALLOW_COMPILER_AND_STL_VERSION_MISMATCH",
                    "-I",
                ])
                .arg(&dir)
                .arg(&report.user_stub_path)
                .output()
                .expect("run clang++");

            let _ = fs::remove_dir_all(&dir);
            assert!(
                status.status.success(),
                "generated C++ failed clang++ syntax check:\n{}",
                String::from_utf8_lossy(&status.stderr)
            );
        }
    }

    #[test]
    fn generates_stackpanel_grid_slider_listbox_for_csharp_and_cpp() {
        let mut form = FormDesign::new_empty("DashboardForm");

        let mut stack = WidgetNode::new("stack_nav", WidgetKind::StackPanel, 16.0, 16.0);
        stack.layout_props.stack_panel.orientation = ide_designer::Orientation::Horizontal;
        stack.layout_props.stack_panel.spacing = 10.0;
        let mut sld = WidgetNode::new("sld_vol", WidgetKind::Slider, 0.0, 0.0);
        sld.min_value = 0.0;
        sld.max_value = 100.0;
        sld.value = 60.0;
        sld.events.insert(
            "on_value_changed".to_string(),
            "sld_vol_Changed".to_string(),
        );
        stack.children.push(sld);

        let mut grid = WidgetNode::new("grid_body", WidgetKind::Grid, 16.0, 100.0);
        grid.layout_props.grid.rows = vec!["Auto".into(), "*".into()];
        grid.layout_props.grid.columns = vec!["*".into(), "2*".into()];
        let mut lst = WidgetNode::new("lst_items", WidgetKind::ListBox, 0.0, 0.0);
        lst.items = vec!["Alpha".into(), "Beta".into()];
        lst.layout_props.grid_row = 1;
        lst.layout_props.grid_col = 1;
        lst.events.insert(
            "on_selection_changed".to_string(),
            "lst_items_Selected".to_string(),
        );
        grid.children.push(lst);

        form.root.children.push(stack);
        form.root.children.push(grid);

        let reg = CodegenRegistry::with_builtin_generators();

        let cs = reg
            .generate("csharp_avalonia", &form, "DashboardForm")
            .expect("cs dashboard");
        let cs_code = &cs.designer_file.content;
        assert!(cs_code.contains("private StackPanel stack_nav = null!;"));
        assert!(cs_code.contains("Orientation = Avalonia.Layout.Orientation.Horizontal"));
        assert!(cs_code.contains("private Grid grid_body = null!;"));
        assert!(cs_code.contains("RowDefinitions.Parse(\"Auto, *\")"));
        assert!(cs_code.contains("Grid.SetRow(lst_items, 1);"));
        assert!(cs_code.contains("Grid.SetColumn(lst_items, 1);"));
        assert!(cs_code.contains("private Slider sld_vol = null!;"));
        assert!(cs_code.contains("private ListBox lst_items = null!;"));

        let cpp = reg
            .generate("cpp_gtk4", &form, "DashboardForm")
            .expect("cpp dashboard");
        let hpp = &cpp.designer_file.content;
        assert!(hpp.contains("gtk_box_new(GTK_ORIENTATION_HORIZONTAL, 10)"));
        assert!(hpp.contains("gtk_box_append(GTK_BOX(stack_nav), sld_vol);"));
        assert!(
            hpp.contains("gtk_scale_new_with_range(GTK_ORIENTATION_HORIZONTAL, 0.0, 100.0, 1.0)")
        );
        assert!(hpp.contains("gtk_grid_new()"));
        assert!(hpp.contains("gtk_grid_attach(GTK_GRID(grid_body), lst_items, 1, 1, 1, 1);"));
        assert!(hpp.contains("gtk_list_box_new()"));
        assert!(hpp.contains("gtk_list_box_append(GTK_LIST_BOX(lst_items)"));
    }

    #[test]
    fn generates_python_pyside6_widgets_layouts_and_protects_user_stub() {
        let mut form = FormDesign::new_empty("MainForm");

        let mut stack = WidgetNode::new("stack_top", WidgetKind::StackPanel, 16.0, 16.0);
        stack.layout_props.stack_panel.orientation = ide_designer::Orientation::Vertical;
        stack.layout_props.stack_panel.spacing = 8.0;
        let mut lbl = WidgetNode::new("lbl_title", WidgetKind::Label, 0.0, 0.0);
        lbl.text = "Formix PySide6".to_string();
        let mut btn = WidgetNode::new("btn_run", WidgetKind::Button, 0.0, 0.0);
        btn.text = "Çalıştır".to_string();
        btn.events
            .insert("on_click".to_string(), "btn_run_Click".to_string());
        let mut sld = WidgetNode::new("sld_speed", WidgetKind::Slider, 0.0, 0.0);
        sld.min_value = 0.0;
        sld.max_value = 100.0;
        sld.value = 50.0;
        stack.children.push(lbl);
        stack.children.push(btn);
        stack.children.push(sld);

        let mut grid = WidgetNode::new("grid_main", WidgetKind::Grid, 16.0, 140.0);
        let mut cmb = WidgetNode::new("cmb_mode", WidgetKind::ComboBox, 0.0, 0.0);
        cmb.items = vec!["Fast".into(), "Safe".into()];
        cmb.layout_props.grid_row = 0;
        cmb.layout_props.grid_col = 0;
        let mut lst = WidgetNode::new("lst_logs", WidgetKind::ListBox, 0.0, 0.0);
        lst.items = vec!["Ready".into()];
        lst.layout_props.grid_row = 0;
        lst.layout_props.grid_col = 1;
        let mut prog = WidgetNode::new("prg_load", WidgetKind::ProgressBar, 0.0, 0.0);
        prog.max_value = 100.0;
        prog.value = 75.0;
        prog.layout_props.grid_row = 1;
        prog.layout_props.grid_col = 0;
        grid.children.push(cmb);
        grid.children.push(lst);
        grid.children.push(prog);

        form.root.children.push(stack);
        form.root.children.push(grid);

        let reg = CodegenRegistry::with_builtin_generators();
        assert!(reg.supports("python_pyside6"));
        let py = reg
            .generate("python_pyside6", &form, "MainForm")
            .expect("python pyside6 codegen");

        assert_eq!(
            py.designer_file.relative_path,
            PathBuf::from("main_form_ui.py")
        );
        assert_eq!(
            py.user_stub_file.relative_path,
            PathBuf::from("main_form.py")
        );

        let ui_py = &py.designer_file.content;
        assert!(ui_py.starts_with(python_pyside6::PY_AUTO_GENERATED_HEADER));
        assert!(ui_py.contains("class Ui_MainForm:"));
        assert!(ui_py.contains("QVBoxLayout(self.stack_top)"));
        assert!(ui_py.contains("QGridLayout(self.grid_main)"));
        assert!(ui_py.contains("QPushButton(\"Çalıştır\""));
        assert!(ui_py.contains("self.btn_run.clicked.connect(window.btn_run_Click)"));
        assert!(ui_py.contains("QSlider(Qt.Orientation.Horizontal"));
        assert!(ui_py.contains("QComboBox(self.grid_main)"));
        assert!(ui_py.contains("QListWidget(self.grid_main)"));
        assert!(ui_py.contains("QProgressBar(self.grid_main)"));
        assert!(ui_py.contains("self.grid_main_layout.addWidget(self.lst_logs, 0, 1)"));

        let stub_py = &py.user_stub_file.content;
        assert!(stub_py.contains("from main_form_ui import Ui_MainForm"));
        assert!(stub_py.contains("def btn_run_Click(self, *args) -> None:"));

        // Verify user stub file protection on disk.
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0);
        let dir = std::env::temp_dir().join(format!("formix_py_protect_{nanos}"));
        let _ = fs::create_dir_all(&dir);
        let r1 = write_generated_files(&dir, &py).expect("write py1");
        assert!(r1.user_stub_created);
        let custom = "# CUSTOM USER CODE\n";
        fs::write(&r1.user_stub_path, custom).expect("write custom stub");
        let r2 = write_generated_files(&dir, &py).expect("write py2");
        assert!(!r2.user_stub_created);
        assert_eq!(
            fs::read_to_string(&r2.user_stub_path).expect("read"),
            custom
        );
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn generates_code_for_all_expanded_toolbox_widgets_across_all_targets() {
        let mut form = FormDesign::new_empty("RichForm");

        let mut grp = WidgetNode::new("grp_account", WidgetKind::GroupBox, 16.0, 16.0);
        grp.text = "Account".to_string();
        let mut pwd = WidgetNode::new("pwd_secret", WidgetKind::PasswordBox, 12.0, 12.0);
        pwd.events
            .insert("on_text_changed".to_string(), "OnSecretChanged".to_string());
        let mut num = WidgetNode::new("num_age", WidgetKind::NumericUpDown, 12.0, 52.0);
        num.value = 25.0;
        num.events
            .insert("on_value_changed".to_string(), "OnAgeChanged".to_string());
        grp.children.push(pwd);
        grp.children.push(num);

        let mut tabs = WidgetNode::new("tabs_main", WidgetKind::TabControl, 300.0, 16.0);
        tabs.items = vec!["General".into(), "Advanced".into()];
        let mut tgl = WidgetNode::new("tgl_dark", WidgetKind::ToggleSwitch, 16.0, 16.0);
        tgl.checked = true;
        tgl.events.insert(
            "on_checked_changed".to_string(),
            "OnDarkToggled".to_string(),
        );
        let mut tbtn = WidgetNode::new("tbtn_pin", WidgetKind::ToggleButton, 16.0, 56.0);
        tbtn.checked = true;
        tabs.children.push(tgl);
        tabs.children.push(tbtn);

        let mut scroll = WidgetNode::new("scroll_notes", WidgetKind::ScrollViewer, 16.0, 200.0);
        scroll.children.push(WidgetNode::new(
            "txta_notes",
            WidgetKind::TextArea,
            8.0,
            8.0,
        ));

        form.root.children.push(grp);
        form.root.children.push(tabs);
        form.root.children.push(scroll);
        form.root.children.push(WidgetNode::new(
            "lnk_docs",
            WidgetKind::LinkButton,
            300.0,
            220.0,
        ));
        form.root.children.push(WidgetNode::new(
            "rad_opt",
            WidgetKind::RadioButton,
            300.0,
            256.0,
        ));
        form.root.children.push(WidgetNode::new(
            "dtp_due",
            WidgetKind::DatePicker,
            300.0,
            290.0,
        ));
        form.root
            .children
            .push(WidgetNode::new("img_logo", WidgetKind::Image, 480.0, 220.0));
        form.root.children.push(WidgetNode::new(
            "sep_div",
            WidgetKind::Separator,
            16.0,
            380.0,
        ));
        form.root.children.push(WidgetNode::new(
            "tree_nav",
            WidgetKind::TreeView,
            480.0,
            350.0,
        ));
        form.root.children.push(WidgetNode::new(
            "sts_bar",
            WidgetKind::StatusBar,
            0.0,
            394.0,
        ));

        let reg = CodegenRegistry::with_builtin_generators();

        // C# Avalonia
        let cs = reg
            .generate("csharp_avalonia", &form, "RichForm")
            .expect("cs codegen");
        let cs_code = &cs.designer_file.content;
        assert!(cs_code.contains("using Avalonia.Controls.Primitives;"));
        assert!(cs_code.contains("private Border grp_account = null!;"));
        assert!(cs_code.contains("grp_account.Child = grp_account_content;"));
        assert!(cs_code.contains("PasswordChar = '•',"));
        assert!(cs_code.contains("private NumericUpDown num_age = null!;"));
        assert!(cs_code.contains("private TabControl tabs_main = null!;"));
        assert!(cs_code.contains("private ToggleSwitch tgl_dark = null!;"));
        assert!(cs_code.contains("private ToggleButton tbtn_pin = null!;"));
        assert!(cs_code.contains("private HyperlinkButton lnk_docs = null!;"));
        assert!(cs_code.contains("private CalendarDatePicker dtp_due = null!;"));
        assert!(cs_code.contains("private TreeView tree_nav = null!;"));
        assert!(cs_code.contains("private Separator sep_div = null!;"));

        // C++ GTK4
        let cpp = reg
            .generate("cpp_gtk4", &form, "RichForm")
            .expect("cpp codegen");
        let cpp_code = &cpp.designer_file.content;
        assert!(cpp_code.contains("gtk_frame_new(\"Account\")"));
        assert!(cpp_code.contains("gtk_password_entry_new()"));
        assert!(cpp_code.contains("gtk_spin_button_new_with_range"));
        assert!(cpp_code.contains("gtk_notebook_new()"));
        assert!(cpp_code.contains("gtk_switch_new()"));
        assert!(cpp_code.contains("gtk_toggle_button_new_with_label"));
        assert!(cpp_code.contains("gtk_scrolled_window_new()"));
        assert!(cpp_code.contains("gtk_text_view_new()"));
        assert!(cpp_code.contains("gtk_link_button_new_with_label"));
        assert!(cpp_code.contains("gtk_calendar_new()"));
        assert!(cpp_code.contains("gtk_separator_new(GTK_ORIENTATION_HORIZONTAL)"));

        // Python PySide6
        let py = reg
            .generate("python_pyside6", &form, "RichForm")
            .expect("py codegen");
        let py_code = &py.designer_file.content;
        assert!(py_code.contains("QGroupBox(\"Account\""));
        assert!(py_code.contains("QLineEdit.EchoMode.Password"));
        assert!(py_code.contains("QSpinBox("));
        assert!(py_code.contains("QTabWidget("));
        assert!(py_code.contains("QScrollArea("));
        assert!(py_code.contains("QPlainTextEdit("));
        assert!(py_code.contains("QRadioButton("));
        assert!(py_code.contains("QDateEdit("));
        assert!(py_code.contains("QTreeWidget("));
        assert!(py_code.contains("QStatusBar("));

        // Rust egui / eframe
        let rs = reg
            .generate("rust_egui", &form, "RichForm")
            .expect("rust codegen");
        assert_eq!(
            rs.designer_file.relative_path,
            PathBuf::from("src/rich_form_ui.rs")
        );
        assert_eq!(
            rs.user_stub_file.relative_path,
            PathBuf::from("src/rich_form.rs")
        );
        let rs_code = &rs.designer_file.content;
        assert!(rs_code.starts_with(AUTO_GENERATED_HEADER));
        assert!(rs_code.contains("pub struct RichFormState"));
        assert!(rs_code.contains("pub trait RichFormHandlers"));
        assert!(rs_code.contains("fn on_secret_changed(&mut self) {}"));
        assert!(rs_code.contains("fn on_age_changed(&mut self) {}"));
        assert!(rs_code.contains("fn on_dark_toggled(&mut self) {}"));
        assert!(rs_code.contains(".password(true)"));
        assert!(rs_code.contains("egui::DragValue::new"));
        assert!(rs_code.contains("render_toggle_switch("));
        assert!(rs_code.contains("egui::CollapsingHeader::new"));
        assert!(rs
            .user_stub_file
            .content
            .contains("impl eframe::App for RichForm"));

        // Web HTML / CSS / JS
        let web = reg
            .generate("web_html", &form, "RichForm")
            .expect("web codegen");
        assert_eq!(
            web.designer_file.relative_path,
            PathBuf::from("rich_form.html")
        );
        assert_eq!(
            web.user_stub_file.relative_path,
            PathBuf::from("rich_form.js")
        );
        assert!(web
            .designer_file
            .content
            .contains("<fieldset id=\"grp_account\""));
        assert!(web.designer_file.content.contains("type=\"password\""));
        assert!(web.designer_file.content.contains("window.FormixHandlers"));
        assert!(web.user_stub_file.content.contains("OnSecretChanged"));
    }

    #[test]
    #[ignore = "E2E compile test that invokes `cargo check` on a generated Rust egui project"]
    fn e2e_generated_rust_egui_all_26_widgets_compiles_cleanly() {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0);
        let dir = std::env::temp_dir().join(format!("formix_rust_egui_e2e_{nanos}"));
        let _ = fs::create_dir_all(&dir);
        let created =
            create_project_from_template(&dir, "AllWidgetsApp", ProjectTemplateKind::RustEgui)
                .expect("scaffold rust egui project");

        // Build a form containing every single toolbox widget kind with bound events.
        let mut form = FormDesign::new_empty("MainForm");
        for (idx, &kind) in WidgetKind::toolbox_items().iter().enumerate() {
            let mut node = WidgetNode::new(
                format!("w_{idx}_{}", kind.id_prefix()),
                kind,
                16.0,
                16.0 + idx as f32 * 24.0,
            );
            let ev_name = match kind {
                WidgetKind::Button | WidgetKind::LinkButton => Some("on_click"),
                WidgetKind::ToggleButton
                | WidgetKind::CheckBox
                | WidgetKind::RadioButton
                | WidgetKind::ToggleSwitch => Some("on_checked_changed"),
                WidgetKind::TextBox
                | WidgetKind::TextArea
                | WidgetKind::PasswordBox
                | WidgetKind::DatePicker => Some("on_text_changed"),
                WidgetKind::Slider | WidgetKind::NumericUpDown => Some("on_value_changed"),
                WidgetKind::ComboBox | WidgetKind::ListBox | WidgetKind::TreeView => {
                    Some("on_selection_changed")
                }
                _ => None,
            };
            if let Some(ev) = ev_name {
                node.events
                    .insert(ev.to_string(), format!("on_widget_{idx}_event"));
            }
            form.root.children.push(node);
        }

        // Remove starter stub so stub is regenerated with all 26 event handlers too.
        let _ = fs::remove_file(created.project_dir.join("src/main_form.rs"));
        let reg = CodegenRegistry::with_builtin_generators();

        // Verify all 10 targets generate cleanly for all 32 toolbox widgets.
        for target in [
            "csharp_avalonia",
            "cpp_gtk4",
            "python_pyside6",
            "web_html",
            "react_tailwind",
            "svelte_tailwind",
            "rust_slint",
            "rust_egui",
            "rust_iced",
            "flutter_dart",
        ] {
            let gen_files = reg
                .generate(target, &form, "MainForm")
                .unwrap_or_else(|e| panic!("codegen failed for target '{target}': {e}"));
            assert!(
                !gen_files.designer_file.content.is_empty(),
                "empty designer output for {target}"
            );
            assert!(
                !gen_files.user_stub_file.content.is_empty(),
                "empty user stub for {target}"
            );
        }

        let files = reg
            .generate("rust_egui", &form, "MainForm")
            .expect("generate rust_egui for all widgets");
        write_generated_files(&created.project_dir, &files).expect("write generated rust files");

        let workspace_root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("..")
            .join("..");
        let _ = fs::copy(
            workspace_root.join("Cargo.lock"),
            created.project_dir.join("Cargo.lock"),
        );

        let status = std::process::Command::new("cargo")
            .args(["check", "--offline"])
            .current_dir(&created.project_dir)
            .env("CARGO_TARGET_DIR", workspace_root.join("target"))
            .output()
            .expect("run cargo check on generated rust_egui project");

        let stderr = String::from_utf8_lossy(&status.stderr);
        let _ = fs::remove_dir_all(&dir);
        assert!(
            status.status.success(),
            "Generated Rust egui project failed `cargo check`:\n{stderr}"
        );
    }

    #[test]
    fn golden_all_8_targets_emit_data_binding_validation_tokens_and_flutter_template() {
        let mut form = sample_login_form();
        form.tokens = ide_designer::DesignTokens::dark_preset();
        form.model_fields.push(ide_designer::ModelField {
            name: "email".to_string(),
            field_type: ide_designer::ModelFieldType::String,
            default_value: "user@example.com".to_string(),
        });
        if let Some(txt) = form.root.children.iter_mut().find(|w| w.id == "txt_user") {
            txt.bind_field = "email".to_string();
            txt.accessible_name = "User Email".to_string();
            txt.validation.required = true;
            txt.validation.min_length = Some(4);
            txt.validation.error_message = "Email is required".to_string();
        }

        let reg = CodegenRegistry::with_builtin_generators();
        assert_eq!(reg.available_targets().len(), 10);

        let cs = reg
            .generate("csharp_avalonia", &form, "LoginForm")
            .expect("cs");
        assert!(cs.designer_file.content.contains("INotifyPropertyChanged"));
        assert!(cs.designer_file.content.contains("SyncModelFromControls"));
        assert!(cs.designer_file.content.contains("ValidateForm"));

        let cpp = reg.generate("cpp_gtk4", &form, "LoginForm").expect("cpp");
        assert!(cpp
            .designer_file
            .content
            .contains("struct LoginFormUiModel"));
        assert!(cpp.designer_file.content.contains("validate_form"));

        let py = reg
            .generate("python_pyside6", &form, "LoginForm")
            .expect("py");
        assert!(py.designer_file.content.contains("class LoginFormModel"));
        assert!(py.designer_file.content.contains("def read_model"));
        assert!(py.designer_file.content.contains("def validate_form"));

        let rs = reg
            .generate("rust_egui", &form, "LoginForm")
            .expect("rust_egui");
        assert!(rs
            .designer_file
            .content
            .contains("pub struct LoginFormModel"));
        assert!(rs.designer_file.content.contains("pub fn validate"));
        assert!(rs.designer_file.content.contains("TOKEN_PRIMARY_RGB"));

        let slint = reg
            .generate("rust_slint", &form, "LoginForm")
            .expect("rust_slint");
        assert!(slint
            .designer_file
            .content
            .contains("export global ThemeTokens"));
        assert!(slint
            .designer_file
            .content
            .contains("in-out property <string> email"));

        let web = reg
            .generate("web_html", &form, "LoginForm")
            .expect("web_html");
        assert!(web.designer_file.content.contains("data-bind=\"email\""));
        assert!(web
            .designer_file
            .content
            .contains("aria-label=\"User Email\""));
        assert!(web.designer_file.content.contains("required"));
        assert!(web.user_stub_file.content.contains("validateFormixForm"));

        let react = reg
            .generate("react_tailwind", &form, "LoginForm")
            .expect("react_tailwind");
        assert!(react
            .designer_file
            .content
            .contains("export interface LoginFormModel"));
        assert!(react
            .designer_file
            .content
            .contains("export const LoginFormTokens"));

        let svelte = reg
            .generate("svelte_tailwind", &form, "LoginForm")
            .expect("svelte_tailwind");
        assert_eq!(
            svelte.designer_file.relative_path,
            PathBuf::from("src/LoginFormView.svelte")
        );
        assert!(svelte
            .designer_file
            .content
            .contains("$state<LoginFormModel>"));
        assert!(svelte
            .designer_file
            .content
            .contains("export const LoginFormTokens"));
        assert!(svelte.designer_file.content.contains("validateForm()"));
        assert!(svelte
            .user_stub_file
            .content
            .contains("createLoginFormHandlers"));

        let flutter = reg
            .generate("flutter_dart", &form, "LoginForm")
            .expect("flutter_dart");
        assert!(flutter
            .designer_file
            .content
            .contains("class LoginFormTokens"));
        assert!(flutter
            .designer_file
            .content
            .contains("class LoginFormModel"));
        assert!(flutter.designer_file.content.contains("validator: (v)"));
        assert!(flutter
            .designer_file
            .content
            .contains("Semantics(label: 'User Email'"));

        // Verify workspace plugins/vue3-starter.toml discovery works cleanly.
        let workspace_plugins = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("..")
            .join("..")
            .join("plugins");
        let plugins = discover_cli_plugins(&workspace_plugins);
        assert!(plugins.iter().any(|p| p.manifest().target_id == "vue3_sfc"));
        assert!(plugins
            .iter()
            .any(|p| p.manifest().target_id == "swiftui_swift"));
        assert!(plugins
            .iter()
            .any(|p| p.manifest().target_id == "kotlin_compose"));

        // Verify v1.5.0 rich widgets (Card, DataGrid, Chart, Icon) generate cleanly across all 8 targets.
        let mut rich = FormDesign::new_empty("AnalyticsForm");
        let mut card = WidgetNode::new("card_main", WidgetKind::Card, 12.0, 12.0);
        card.text = "KPI Overview".to_string();
        card.children
            .push(WidgetNode::new("ico_kpi", WidgetKind::Icon, 12.0, 36.0));
        rich.root.children.push(card);
        rich.root.children.push(WidgetNode::new(
            "tbl_sales",
            WidgetKind::DataGrid,
            12.0,
            200.0,
        ));
        rich.root
            .children
            .push(WidgetNode::new("cht_rev", WidgetKind::Chart, 390.0, 200.0));

        let iced = reg
            .generate("rust_iced", &form, "LoginForm")
            .expect("rust_iced");
        assert!(iced
            .designer_file
            .content
            .contains("pub enum LoginFormMessage"));
        assert!(iced
            .designer_file
            .content
            .contains("pub struct LoginFormTokens"));
        assert!(iced
            .designer_file
            .content
            .contains("pub fn validate(&self)"));
        assert!(iced
            .user_stub_file
            .content
            .contains("pub fn update(&mut self"));

        for target in [
            "csharp_avalonia",
            "cpp_gtk4",
            "python_pyside6",
            "rust_egui",
            "rust_iced",
            "rust_slint",
            "web_html",
            "react_tailwind",
            "svelte_tailwind",
            "flutter_dart",
        ] {
            let out = reg
                .generate(target, &rich, "AnalyticsForm")
                .unwrap_or_else(|e| panic!("target {target} failed on v1.5 widgets: {e}"));
            assert!(
                !out.designer_file.content.is_empty(),
                "empty designer file for {target}"
            );
        }

        // Verify Svelte 5 + Tailwind project template scaffolding
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0);
        let svelte_root = std::env::temp_dir().join(format!("formix_svelte_tpl_{nanos}"));
        let _ = fs::create_dir_all(&svelte_root);
        let created = create_project_from_template(
            &svelte_root,
            "SvelteDash",
            ProjectTemplateKind::SvelteTailwind,
        )
        .expect("scaffold svelte project");
        assert!(created.project_dir.join("package.json").is_file());
        assert!(created.project_dir.join("vite.config.ts").is_file());
        assert!(created.project_dir.join("src/App.svelte").is_file());
        assert!(created
            .project_dir
            .join("src/MainFormView.svelte")
            .is_file());
        assert!(created
            .project_dir
            .join("src/MainFormHandlers.ts")
            .is_file());
        let _ = fs::remove_dir_all(&svelte_root);

        // Verify Rust Iced 0.13 project template scaffolding
        let iced_root = std::env::temp_dir().join(format!("formix_iced_tpl_{nanos}"));
        let _ = fs::create_dir_all(&iced_root);
        let iced_created =
            create_project_from_template(&iced_root, "IcedDesk", ProjectTemplateKind::RustIced)
                .expect("scaffold iced project");
        assert!(iced_created.project_dir.join("Cargo.toml").is_file());
        assert!(iced_created.project_dir.join("src/main.rs").is_file());
        assert!(iced_created
            .project_dir
            .join("src/main_form_ui.rs")
            .is_file());
        assert!(iced_created.project_dir.join("src/main_form.rs").is_file());
        let _ = fs::remove_dir_all(&iced_root);
    }

    #[test]
    fn escaping_and_target_syntax_regression_for_dart_slint_svelte_and_react() {
        let mut form = FormDesign::new_empty("EscapeForm");
        let mut card = WidgetNode::new("card_price", WidgetKind::Card, 12.0, 12.0);
        card.text = "User's $128,400 Balance".to_string();
        let mut txt = WidgetNode::new("txt_note", WidgetKind::TextBox, 12.0, 48.0);
        txt.placeholder = "Type \"quoted\" & <tag>".to_string();
        card.children.push(txt);
        form.root.children.push(card);

        let reg = CodegenRegistry::with_builtin_generators();

        // Dart must escape both single quotes and `$` interpolation
        let dart = reg
            .generate("flutter_dart", &form, "EscapeForm")
            .expect("dart");
        assert!(dart
            .designer_file
            .content
            .contains(r"User\'s \$128,400 Balance"));

        // Slint Card must reference existing `ThemeTokens.border-radius` (not `ThemeTokens.radius`)
        let slint = reg
            .generate("rust_slint", &form, "EscapeForm")
            .expect("slint");
        assert!(slint
            .designer_file
            .content
            .contains("ThemeTokens.border-radius"));
        assert!(!slint.designer_file.content.contains("ThemeTokens.radius;"));

        // Svelte 5 must emit `<script module lang="ts">` and HTML-entity escaped attributes
        let svelte = reg
            .generate("svelte_tailwind", &form, "EscapeForm")
            .expect("svelte");
        assert!(svelte
            .designer_file
            .content
            .contains("<script module lang=\"ts\">"));
        assert!(svelte
            .designer_file
            .content
            .contains("placeholder=\"Type &quot;quoted&quot; &amp; &lt;tag&gt;\""));

        // React must HTML-entity escape attributes instead of emitting `\"`
        let react = reg
            .generate("react_tailwind", &form, "EscapeForm")
            .expect("react");
        assert!(react
            .designer_file
            .content
            .contains("placeholder=\"Type &quot;quoted&quot; &amp; &lt;tag&gt;\""));
    }
}
