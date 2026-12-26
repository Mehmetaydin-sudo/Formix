//! Modal dialog UIs for `FormixApp` (dirty close, rename symbol, AI form, import, new project/file).

use super::*;

impl FormixApp {
    pub(super) fn render_dirty_close_modal(&mut self, ctx: &egui::Context) {
        let Some((pane, tab_id)) = self.pending_close_dirty else {
            return;
        };
        let lang = self.lang();
        let title = self
            .tabs
            .tabs()
            .iter()
            .find(|t| t.id == tab_id)
            .map(|t| t.title.clone())
            .unwrap_or_else(|| lang.t("File", "Dosya").to_string());
        let has_path = self
            .tabs
            .tabs()
            .iter()
            .find(|t| t.id == tab_id)
            .is_some_and(|t| t.path.is_some());

        let mut close_modal = false;
        egui::Window::new(lang.t("Unsaved Changes", "Kaydedilmemiş Değişiklikler"))
            .id(egui::Id::new("formix_dirty_close_modal"))
            .collapsible(false)
            .resizable(false)
            .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
            .show(ctx, |ui| {
                ui.label(match lang {
                    UiLanguage::English => format!(
                        "'{title}' has unsaved changes. Would you like to save before closing?"
                    ),
                    UiLanguage::Turkish => format!(
                        "'{title}' dosyasında kaydedilmemiş değişiklikler var. Kapatmadan önce kaydetmek ister misiniz?"
                    ),
                });
                ui.add_space(10.0);
                ui.horizontal(|ui| {
                    if has_path
                        && ui
                            .button(lang.t("Save & Close", "Kaydet ve Kapat"))
                            .clicked()
                    {
                        self.split_panes
                            .set_active_in_pane(PaneId::Primary, tab_id);
                        self.tabs.set_active(tab_id);
                        self.save_active_tab();
                        self.force_close_tab_in_pane(pane, tab_id);
                        close_modal = true;
                    }
                    if ui
                        .button(lang.t("Close Without Saving", "Kaydetmeden Kapat"))
                        .clicked()
                    {
                        self.force_close_tab_in_pane(pane, tab_id);
                        close_modal = true;
                    }
                    if ui.button(lang.t("Cancel", "İptal")).clicked() {
                        close_modal = true;
                    }
                });
            });

        if close_modal {
            self.pending_close_dirty = None;
        }
    }

    pub(super) fn render_rename_symbol_modal(&mut self, ctx: &egui::Context) {
        if !self.rename_modal_open {
            return;
        }
        let lang = self.lang();
        let mut submit = false;
        let mut close = false;
        egui::Window::new(lang.t("Rename Symbol (F2)", "Sembolü Yeniden Adlandır (F2)"))
            .collapsible(false)
            .resizable(false)
            .anchor(egui::Align2::CENTER_CENTER, egui::vec2(0.0, 0.0))
            .show(ctx, |ui| {
                ui.label(lang.t("New symbol name:", "Yeni sembol adı:"));
                let resp = ui.add(
                    egui::TextEdit::singleline(&mut self.rename_modal_input).desired_width(260.0),
                );
                if self.rename_modal_focus {
                    resp.request_focus();
                    self.rename_modal_focus = false;
                }
                if resp.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) {
                    submit = true;
                }
                if ui.input(|i| i.key_pressed(egui::Key::Escape)) {
                    close = true;
                }
                ui.add_space(6.0);
                ui.horizontal(|ui| {
                    if ui.button(lang.t("Rename", "Adlandır")).clicked() {
                        submit = true;
                    }
                    if ui.button(lang.t("Cancel", "İptal")).clicked() {
                        close = true;
                    }
                });
            });

        if submit {
            let new_name = self.rename_modal_input.trim().to_string();
            if !new_name.is_empty() {
                if let Some((profile, path, pos)) = self.active_lsp_cursor_context() {
                    let _ = self
                        .lsp_manager
                        .request_rename(&profile, path, pos, new_name);
                }
            }
            self.rename_modal_open = false;
        } else if close {
            self.rename_modal_open = false;
        }
    }

    pub(super) fn render_ai_form_modal(&mut self, ctx: &egui::Context) {
        if !self.ai_form_modal_open {
            return;
        }
        let lang = self.lang();
        let mut generate = false;
        let mut close = false;

        egui::Window::new(lang.t("✨ AI Form Generator (Prompt → .uidesign.json)", "✨ AI Form Oluşturucu (Komut → .uidesign.json)"))
            .collapsible(false)
            .resizable(true)
            .default_width(520.0)
            .anchor(egui::Align2::CENTER_CENTER, egui::vec2(0.0, 0.0))
            .show(ctx, |ui| {
                ui.label(lang.t(
                    "Describe the window layout in English or Turkish (works instantly offline):",
                    "Pencere düzenini Türkçe veya İngilizce açıklayın (çevrimdışı anında çalışır):",
                ));
                ui.add_space(4.0);

                ui.horizontal(|ui| {
                    ui.label(lang.t("Form Name:", "Form Adı:"));
                    ui.add(
                        egui::TextEdit::singleline(&mut self.ai_form_name)
                            .desired_width(150.0),
                    );
                    if self.designer_doc.is_some() {
                        ui.checkbox(
                            &mut self.ai_refine_current,
                            lang.t("Refine current form", "Mevcut formu geliştir"),
                        );
                    } else {
                        self.ai_refine_current = false;
                    }
                    ui.label(
                        egui::RichText::new(format!(
                            "{}: {}",
                            lang.t("Provider", "Sağlayıcı"),
                            self.settings.ai_provider.display_name()
                        ))
                        .small(),
                    );
                });
                ui.horizontal(|ui| {
                    ui.label(lang.t("🖼 Reference Image (Vision):", "🖼 Referans Görsel (Vision):"));
                    ui.add(
                        egui::TextEdit::singleline(&mut self.ai_reference_image)
                            .desired_width(250.0)
                            .hint_text(lang.t("Optional PNG/JPG wireframe path...", "İsteğe bağlı PNG/JPG wireframe yolu...")),
                    );
                });
                ui.add_space(4.0);

                let resp = ui.add(
                    egui::TextEdit::multiline(&mut self.ai_form_prompt)
                        .desired_rows(4)
                        .desired_width(f32::INFINITY)
                        .hint_text(lang.t(
                            "e.g. Settings window with left sidebar, top search bar, dark theme toggle, and bottom status bar",
                            "örn. Sol menülü, üstte arama çubuklu, altta durum çubuklu bir ayarlar penceresi oluştur",
                        )),
                );
                if self.ai_form_focus {
                    resp.request_focus();
                    self.ai_form_focus = false;
                }

                ui.add_space(4.0);
                ui.horizontal_wrapped(|ui| {
                    ui.label(egui::RichText::new(lang.t("Examples:", "Örnekler:")).small());
                    for (label, sample) in [
                        (
                            lang.t("Settings + Sidebar", "Ayarlar + Sol Menü"),
                            lang.t(
                                "Settings window with left sidebar, top search bar, tabs, and bottom status bar",
                                "Sol menülü, üstte arama çubuklu, sekmeli ve altta durum çubuklu bir ayarlar penceresi oluştur",
                            ),
                        ),
                        (
                            lang.t("Login", "Giriş"),
                            lang.t(
                                "Login form with username, password, remember me checkbox, and sign in button",
                                "Kullanıcı adı, şifre, beni hatırla kutusu ve giriş butonu olan giriş ekranı",
                            ),
                        ),
                        (
                            lang.t("Dashboard", "Panel"),
                            lang.t(
                                "Dashboard with menu bar, toolbar, sidebar, progress bar, slider, and status bar",
                                "Menü çubuğu, araç çubuğu, sol menü, ilerleme çubuğu, kaydırıcı ve durum çubuklu panel",
                            ),
                        ),
                    ] {
                        if ui.small_button(label).clicked() {
                            self.ai_form_prompt = sample.to_string();
                        }
                    }
                });

                if ui.input(|i| i.key_pressed(egui::Key::Escape)) {
                    close = true;
                }
                ui.add_space(8.0);
                ui.horizontal(|ui| {
                    let can_run = !self.ai_form_busy && !self.ai_form_prompt.trim().is_empty();
                    let btn_label = if self.ai_form_busy {
                        lang.t("Generating...", "Oluşturuluyor...")
                    } else {
                        lang.t("✨ Generate Form", "✨ Form Oluştur")
                    };
                    if ui.add_enabled(can_run, egui::Button::new(btn_label)).clicked() {
                        generate = true;
                    }
                    if ui.button(lang.t("Cancel", "İptal")).clicked() {
                        close = true;
                    }
                });
            });

        if generate {
            let clean_name = sanitize_project_name(&self.ai_form_name);
            let base_design = if self.ai_refine_current {
                self.designer_doc
                    .as_ref()
                    .map(|d| Box::new(d.design.clone()))
            } else {
                None
            };
            let reference_image = {
                let raw = self.ai_reference_image.trim();
                if raw.is_empty() {
                    None
                } else {
                    Some(PathBuf::from(raw))
                }
            };
            self.ai_form_busy = true;
            self.worker.dispatch(WorkerCommand::GenerateAiForm {
                prompt: self.ai_form_prompt.clone(),
                form_name: clean_name,
                provider: self.settings.ai_provider,
                endpoint: self.settings.ai_endpoint.clone(),
                model: self.settings.ai_model.clone(),
                api_key: self.settings.ai_api_key.clone(),
                base_design,
                reference_image,
            });
        } else if close {
            self.ai_form_modal_open = false;
            self.ai_form_busy = false;
        }
    }

    pub(super) fn render_html_import_modal(&mut self, ctx: &egui::Context) {
        if !self.html_import_modal_open {
            return;
        }
        let lang = self.lang();
        let mut run_import = false;
        let mut close = false;
        egui::Window::new(lang.t(
            "Import UI (HTML / Qt .ui / XAML) → .uidesign.json",
            "UI İçe Aktar (HTML / Qt .ui / XAML) → .uidesign.json",
        ))
            .collapsible(false)
            .resizable(true)
            .default_width(540.0)
            .anchor(egui::Align2::CENTER_CENTER, egui::vec2(0.0, 0.0))
            .show(ctx, |ui| {
                ui.label(lang.t(
                    "Paste HTML, Qt Designer (.ui XML), or Avalonia/WPF XAML markup to auto-convert into Formix controls:",
                    "Formix bileşenlerine otomatik dönüştürmek için HTML, Qt Designer (.ui XML) veya Avalonia/WPF XAML yapıştırın:",
                ));
                ui.horizontal(|ui| {
                    ui.label(lang.t("Form Name:", "Form Adı:"));
                    ui.add(
                        egui::TextEdit::singleline(&mut self.html_import_name)
                            .desired_width(180.0),
                    );
                });
                ui.add_space(4.0);
                ui.add(
                    egui::TextEdit::multiline(&mut self.html_import_input)
                        .code_editor()
                        .desired_rows(8)
                        .desired_width(f32::INFINITY)
                        .hint_text("<form><input placeholder=\"Email\"/><button>Send</button></form>  |  <ui version=\"4.0\">...  |  <Window Title=\"App\">..."),
                );
                if ui.input(|i| i.key_pressed(egui::Key::Escape)) {
                    close = true;
                }
                ui.add_space(6.0);
                ui.horizontal(|ui| {
                    let can_run = !self.html_import_input.trim().is_empty();
                    if ui
                        .add_enabled(
                            can_run,
                            egui::Button::new(lang.t("Import to Canvas", "Tuvale Aktar")),
                        )
                        .clicked()
                    {
                        run_import = true;
                    }
                    if ui.button(lang.t("Cancel", "İptal")).clicked() {
                        close = true;
                    }
                });
            });

        if run_import {
            let clean_name = sanitize_project_name(&self.html_import_name);
            let (design, detected_fmt) = import_ui_auto(&self.html_import_input, &clean_name);
            let count = design.root.children.len();
            if let Some(doc) = &mut self.designer_doc {
                doc.push_undo_snapshot();
                doc.design = design;
                doc.select(Some(doc.design.root.id.clone()));
                doc.mark_dirty();
            } else {
                let mut doc = DesignerDocument::new_empty(&clean_name);
                doc.design = design;
                doc.file_path = Some(
                    self.workspace_root
                        .join(format!("{clean_name}.uidesign.json")),
                );
                doc.mark_dirty();
                self.designer_doc = Some(doc);
            }
            self.center_mode = CenterMode::Designer;
            self.toasts.success(match lang {
                UiLanguage::English => {
                    format!("Imported {count} widget(s) from {detected_fmt}!")
                }
                UiLanguage::Turkish => {
                    format!("{detected_fmt} kaynağından {count} bileşen içe aktarıldı!")
                }
            });
            self.html_import_modal_open = false;
        } else if close {
            self.html_import_modal_open = false;
        }
    }

    pub(super) fn open_new_project_modal(&mut self) {
        self.new_project_modal_open = true;
        self.new_project_focus = true;
        if self.new_project_parent_dir.trim().is_empty() {
            self.new_project_parent_dir = self
                .workspace_root
                .parent()
                .map(|p| p.display().to_string())
                .unwrap_or_else(|| self.workspace_root.display().to_string());
        }
    }

    pub(super) fn render_new_project_modal(&mut self, ctx: &egui::Context) {
        if !self.new_project_modal_open {
            return;
        }

        if ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
            self.new_project_modal_open = false;
            return;
        }

        let lang = self.lang();
        let mut should_create = false;
        let mut should_close = false;

        egui::Window::new(lang.t("New Project", "Yeni Proje Oluştur"))
            .id(egui::Id::new("formix_new_project_modal"))
            .collapsible(false)
            .resizable(false)
            .anchor(egui::Align2::CENTER_CENTER, egui::vec2(0.0, -30.0))
            .fixed_size(egui::vec2(460.0, 315.0))
            .show(ctx, |ui| {
                ui.label(lang.t("Project Name:", "Proje Adı:"));
                let resp = ui.add(
                    egui::TextEdit::singleline(&mut self.new_project_name)
                        .desired_width(f32::INFINITY)
                        .hint_text(lang.t("e.g. MyDesktopApp", "ör. MyDesktopApp")),
                );
                if self.new_project_focus {
                    resp.request_focus();
                    self.new_project_focus = false;
                }

                let sanitized = sanitize_project_name(&self.new_project_name);
                ui.label(
                    egui::RichText::new(format!(
                        "{}: {sanitized}",
                        lang.t("Sanitized name", "Düzenlenmiş ad")
                    ))
                    .small()
                    .italics(),
                );

                ui.add_space(6.0);
                ui.label(lang.t("Target Folder:", "Hedef Klasör:"));
                ui.add(
                    egui::TextEdit::singleline(&mut self.new_project_parent_dir)
                        .desired_width(f32::INFINITY)
                        .hint_text("C:\\Users\\...\\Desktop"),
                );

                ui.add_space(8.0);
                ui.label(lang.t("Template:", "Şablon Türü:"));
                for tpl in ProjectTemplateKind::ALL {
                    let (tpl_name, tpl_desc) = template_display_and_desc(tpl, lang);
                    let selected = self.new_project_template == tpl;
                    if ui.radio(selected, tpl_name).clicked() {
                        self.new_project_template = tpl;
                    }
                    ui.label(egui::RichText::new(format!("    {tpl_desc}")).small());
                }

                if ui.input(|i| i.key_pressed(egui::Key::Enter)) {
                    should_create = true;
                }

                ui.add_space(10.0);
                ui.horizontal(|ui| {
                    let valid = !self.new_project_name.trim().is_empty()
                        && !self.new_project_parent_dir.trim().is_empty();
                    if ui
                        .add_enabled(
                            valid,
                            egui::Button::new(lang.t("Create (Enter)", "Oluştur (Enter)")),
                        )
                        .clicked()
                    {
                        should_create = true;
                    }
                    if ui.button(lang.t("Cancel (Esc)", "İptal (Esc)")).clicked() {
                        should_close = true;
                    }
                });
            });

        if should_create {
            let parent_dir = PathBuf::from(self.new_project_parent_dir.trim());
            let project_name = self.new_project_name.trim().to_string();
            if !project_name.is_empty() && !parent_dir.as_os_str().is_empty() {
                self.worker.dispatch(WorkerCommand::CreateProject {
                    parent_dir,
                    project_name,
                    template: self.new_project_template,
                });
                self.new_project_modal_open = false;
            }
        } else if should_close {
            self.new_project_modal_open = false;
        }
    }

    pub(super) fn open_new_file_modal(&mut self) {
        self.new_file_modal_open = true;
        self.new_file_modal_input.clear();
        self.new_file_modal_focus = true;
        self.save_design_on_create = false;
    }

    pub(super) fn open_new_form_modal(&mut self) {
        self.new_file_modal_open = true;
        self.new_file_modal_input = "MainForm.uidesign.json".to_string();
        self.new_file_modal_focus = true;
        self.save_design_on_create = false;
    }

    pub(super) fn render_new_file_modal(&mut self, ctx: &egui::Context) {
        if !self.new_file_modal_open {
            return;
        }

        if ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
            self.new_file_modal_open = false;
            return;
        }

        let lang = self.lang();
        let mut should_create = false;
        let mut should_close = false;

        egui::Window::new(lang.t("New File", "Yeni Dosya Oluştur"))
            .id(egui::Id::new("formix_new_file_modal"))
            .collapsible(false)
            .resizable(false)
            .anchor(egui::Align2::CENTER_CENTER, egui::vec2(0.0, -40.0))
            .fixed_size(egui::vec2(380.0, 130.0))
            .show(ctx, |ui| {
                ui.label(format!(
                    "{}: {}",
                    lang.t("Location", "Konum"),
                    self.workspace_root.display()
                ));
                ui.add_space(4.0);

                let resp = ui.add(
                    egui::TextEdit::singleline(&mut self.new_file_modal_input)
                        .desired_width(f32::INFINITY)
                        .hint_text(lang.t(
                            "e.g. hello.c, src/main.cpp, Program.cs",
                            "ör. hello.c, src/main.cpp, Program.cs",
                        )),
                );

                if self.new_file_modal_focus {
                    resp.request_focus();
                    self.new_file_modal_focus = false;
                }

                if ui.input(|i| i.key_pressed(egui::Key::Enter)) {
                    should_create = true;
                }

                ui.add_space(6.0);
                // Data-driven quick extension chips from loaded TOML profiles + .uidesign.json.
                let mut quick_exts: Vec<String> = self
                    .profiles
                    .profiles()
                    .iter()
                    .filter_map(|p| p.extensions.first().cloned())
                    .collect();
                quick_exts.push(".uidesign.json".to_string());

                if !quick_exts.is_empty() {
                    ui.horizontal_wrapped(|ui| {
                        ui.label(
                            egui::RichText::new(lang.t("Quick ext:", "Hızlı uzantı:")).small(),
                        );
                        for ext in quick_exts {
                            if ui.small_button(&ext).clicked() {
                                apply_extension_chip(&mut self.new_file_modal_input, &ext);
                                resp.request_focus();
                            }
                        }
                    });
                }

                ui.add_space(8.0);
                ui.horizontal(|ui| {
                    let valid = !self.new_file_modal_input.trim().is_empty();
                    let label = if self.save_design_on_create {
                        lang.t("Save (Enter)", "Kaydet (Enter)")
                    } else {
                        lang.t("Create (Enter)", "Oluştur (Enter)")
                    };
                    if ui.add_enabled(valid, egui::Button::new(label)).clicked() {
                        should_create = true;
                    }
                    if ui.button(lang.t("Cancel (Esc)", "İptal (Esc)")).clicked() {
                        should_close = true;
                    }
                });
            });

        if should_create {
            let rel = self.new_file_modal_input.trim().to_string();
            if !rel.is_empty() {
                let full_path = self.workspace_root.join(rel);
                if self.save_design_on_create {
                    self.save_design_on_create = false;
                    if let Some(doc) = &mut self.designer_doc {
                        doc.file_path = Some(full_path.clone());
                    }
                    self.save_active_design();
                    self.worker.dispatch(WorkerCommand::ScanWorkspace {
                        root: self.workspace_root.clone(),
                    });
                } else {
                    self.worker
                        .dispatch(WorkerCommand::CreateFile { path: full_path });
                }
                self.new_file_modal_open = false;
            }
        } else if should_close {
            self.new_file_modal_open = false;
            self.save_design_on_create = false;
        }
    }
}
