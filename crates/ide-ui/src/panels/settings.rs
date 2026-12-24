use egui::{Color32, RichText};
use ide_core::{AiProvider, AppSettings, ThemeMode, ThemePalette, UiLanguage};

#[derive(Debug, Default)]
pub struct SettingsModalState {
    pub open: bool,
}

#[derive(Debug, Default)]
pub struct SettingsAction {
    pub changed: bool,
    pub reset_defaults: bool,
}

pub fn render_settings_modal(
    ctx: &egui::Context,
    state: &mut SettingsModalState,
    settings: &mut AppSettings,
    workspace_root: &std::path::Path,
    palette: &ThemePalette,
) -> SettingsAction {
    let mut action = SettingsAction::default();
    if !state.open {
        return action;
    }

    let lang = settings.language;
    let muted = Color32::from_rgb(
        palette.text_muted[0],
        palette.text_muted[1],
        palette.text_muted[2],
    );
    let accent = Color32::from_rgb(palette.accent[0], palette.accent[1], palette.accent[2]);

    let mut open = state.open;
    let mut close_clicked = false;
    egui::Window::new(lang.t("Settings (Ctrl+,)", "Ayarlar (Ctrl+,)"))
        .id(egui::Id::new("formix_settings_modal"))
        .open(&mut open)
        .collapsible(false)
        .resizable(true)
        .default_width(480.0)
        .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
        .show(ctx, |ui| {
            // --- Appearance ---
            ui.label(
                RichText::new(lang.t("Appearance", "Görünüm"))
                    .strong()
                    .color(accent),
            );
            ui.add_space(4.0);

            egui::Grid::new("settings_appearance_grid")
                .num_columns(2)
                .spacing([16.0, 8.0])
                .show(ui, |ui| {
                    ui.label(lang.t("Language", "Dil"));
                    ui.horizontal(|ui| {
                        for choice in UiLanguage::ALL {
                            if ui
                                .selectable_value(
                                    &mut settings.language,
                                    choice,
                                    choice.display_name(),
                                )
                                .changed()
                            {
                                action.changed = true;
                            }
                        }
                    });
                    ui.end_row();

                    ui.label(lang.t("Theme", "Tema"));
                    egui::ComboBox::from_id_salt("settings_theme_combo")
                        .selected_text(settings.theme.display_name(lang))
                        .show_ui(ui, |ui| {
                            for mode in ThemeMode::ALL {
                                if ui
                                    .selectable_value(
                                        &mut settings.theme,
                                        mode,
                                        mode.display_name(lang),
                                    )
                                    .changed()
                                {
                                    action.changed = true;
                                }
                            }
                        });
                    ui.end_row();

                    ui.label(lang.t("Editor Font Size", "Editör Yazı Tipi Boyutu"));
                    if ui
                        .add(
                            egui::Slider::new(&mut settings.editor_font_size, 10.0..=28.0)
                                .step_by(0.5)
                                .suffix(" px"),
                        )
                        .changed()
                    {
                        action.changed = true;
                    }
                    ui.end_row();

                    ui.label(lang.t("Terminal Font Size", "Uçbirim Yazı Tipi Boyutu"));
                    if ui
                        .add(
                            egui::Slider::new(&mut settings.terminal_font_size, 10.0..=24.0)
                                .step_by(0.5)
                                .suffix(" px"),
                        )
                        .changed()
                    {
                        action.changed = true;
                    }
                    ui.end_row();

                    ui.label(lang.t("UI Scale", "Arayüz Ölçeği"));
                    if ui
                        .add(
                            egui::Slider::new(&mut settings.ui_scale, 0.8..=1.75)
                                .step_by(0.05)
                                .suffix("x"),
                        )
                        .changed()
                    {
                        action.changed = true;
                    }
                    ui.end_row();
                });

            ui.add_space(8.0);
            ui.separator();
            ui.add_space(4.0);

            // --- Editor ---
            ui.label(
                RichText::new(lang.t("Editor", "Editör"))
                    .strong()
                    .color(accent),
            );
            ui.add_space(4.0);

            egui::Grid::new("settings_editor_grid")
                .num_columns(2)
                .spacing([16.0, 8.0])
                .show(ui, |ui| {
                    ui.label(lang.t("Tab Width", "Sekme Genişliği"));
                    ui.horizontal(|ui| {
                        for &w in &[2usize, 4usize] {
                            let label = format!("{w} {}", lang.t("spaces", "boşluk"));
                            if ui
                                .selectable_value(&mut settings.tab_width, w, label)
                                .changed()
                            {
                                action.changed = true;
                            }
                        }
                    });
                    ui.end_row();

                    ui.label(lang.t("Line Numbers", "Satır Numaraları"));
                    if ui
                        .checkbox(&mut settings.show_line_numbers, lang.t("Show", "Göster"))
                        .changed()
                    {
                        action.changed = true;
                    }
                    ui.end_row();

                    ui.label(lang.t("Word Wrap", "Kelime Kaydırma"));
                    if ui
                        .checkbox(&mut settings.word_wrap, lang.t("Enabled", "Etkin"))
                        .changed()
                    {
                        action.changed = true;
                    }
                    ui.end_row();

                    ui.label(lang.t("Auto-Save", "Otomatik Kaydetme"));
                    if ui
                        .checkbox(
                            &mut settings.auto_save,
                            lang.t(
                                "Save automatically after edits",
                                "Düzenleme sonrası otomatik kaydet",
                            ),
                        )
                        .changed()
                    {
                        action.changed = true;
                    }
                    ui.end_row();
                });

            ui.add_space(8.0);
            ui.separator();
            ui.add_space(4.0);

            // --- Designer ---
            ui.label(
                RichText::new(lang.t("Designer", "Tasarımcı"))
                    .strong()
                    .color(accent),
            );
            ui.add_space(4.0);

            egui::Grid::new("settings_designer_grid")
                .num_columns(2)
                .spacing([16.0, 8.0])
                .show(ui, |ui| {
                    ui.label(lang.t("Default Grid Size", "Varsayılan Izgara Boyutu"));
                    ui.horizontal(|ui| {
                        for &g in &[8.0_f32, 10.0_f32, 16.0_f32] {
                            let label = format!("{}px", g as i32);
                            if ui
                                .selectable_value(&mut settings.designer_grid_size, g, label)
                                .changed()
                            {
                                action.changed = true;
                            }
                        }
                    });
                    ui.end_row();

                    ui.label(lang.t("Snap to Grid", "Izgaraya Hizala"));
                    if ui
                        .checkbox(
                            &mut settings.designer_snap_to_grid,
                            lang.t("Enabled", "Etkin"),
                        )
                        .changed()
                    {
                        action.changed = true;
                    }
                    ui.end_row();

                    ui.label(lang.t(
                        "Auto-Generate Code on Save",
                        "Kaydederken Otomatik Kod Üret",
                    ));
                    if ui
                        .checkbox(
                            &mut settings.designer_auto_codegen_on_save,
                            lang.t("Enabled", "Etkin"),
                        )
                        .changed()
                    {
                        action.changed = true;
                    }
                    ui.end_row();
                });

            ui.add_space(10.0);
            ui.separator();
            ui.add_space(4.0);

            // --- AI Form Generator ---
            ui.label(
                RichText::new(lang.t("AI Form Generator", "AI Form Oluşturucu"))
                    .strong()
                    .color(accent),
            );
            ui.add_space(4.0);

            egui::Grid::new("settings_ai_grid")
                .num_columns(2)
                .spacing([16.0, 8.0])
                .show(ui, |ui| {
                    ui.label(lang.t("Provider", "Sağlayıcı"));
                    egui::ComboBox::from_id_salt("settings_ai_provider")
                        .width(220.0)
                        .selected_text(settings.ai_provider.display_name())
                        .show_ui(ui, |ui| {
                            for provider in AiProvider::ALL {
                                if ui
                                    .selectable_value(
                                        &mut settings.ai_provider,
                                        provider,
                                        provider.display_name(),
                                    )
                                    .changed()
                                {
                                    settings.ai_endpoint = provider.default_endpoint().to_string();
                                    settings.ai_model = provider.default_model().to_string();
                                    action.changed = true;
                                }
                            }
                        });
                    ui.end_row();

                    if settings.ai_provider != AiProvider::Offline {
                        ui.label(lang.t("Endpoint URL", "Uç Nokta URL"));
                        if ui
                            .add(
                                egui::TextEdit::singleline(&mut settings.ai_endpoint)
                                    .desired_width(280.0)
                                    .hint_text(settings.ai_provider.default_endpoint()),
                            )
                            .changed()
                        {
                            action.changed = true;
                        }
                        ui.end_row();

                        ui.label(lang.t("Model", "Model"));
                        if ui
                            .add(
                                egui::TextEdit::singleline(&mut settings.ai_model)
                                    .desired_width(220.0)
                                    .hint_text(settings.ai_provider.default_model()),
                            )
                            .changed()
                        {
                            action.changed = true;
                        }
                        ui.end_row();

                        if settings.ai_provider != AiProvider::Ollama {
                            ui.label(lang.t("API Key (optional env)", "API Anahtarı (opsiyonel)"));
                            if ui
                                .add(
                                    egui::TextEdit::singleline(&mut settings.ai_api_key)
                                        .password(true)
                                        .desired_width(240.0)
                                        .hint_text("GEMINI_API_KEY / OPENAI_API_KEY"),
                                )
                                .changed()
                            {
                                action.changed = true;
                            }
                            ui.end_row();
                        }
                    }
                });

            ui.add_space(10.0);
            ui.separator();

            ui.add_space(6.0);
            ui.separator();
            ui.label(
                RichText::new(lang.t("🔌 Codegen Plugins", "🔌 Kod Üretici Eklentiler"))
                    .strong()
                    .color(accent),
            );
            let plugins = ide_codegen::discover_cli_plugins(&workspace_root.join("plugins"));
            if plugins.is_empty() {
                ui.label(
                    RichText::new(lang.t(
                        "No external plugins found in workspace plugins/*.toml",
                        "Çalışma alanında plugins/*.toml harici eklenti bulunamadı",
                    ))
                    .small()
                    .color(muted),
                );
            } else {
                for p in &plugins {
                    ui.label(
                        RichText::new(format!(
                            "• {} ({}) — {}",
                            p.manifest().display_name,
                            p.manifest().target_id,
                            p.manifest().command
                        ))
                        .small(),
                    );
                }
            }

            if let Some(cfg_path) = AppSettings::default_config_path() {
                ui.label(
                    RichText::new(format!(
                        "{}: {}",
                        lang.t("Config", "Yapılandırma"),
                        cfg_path.display()
                    ))
                    .small()
                    .color(muted),
                );
            }

            ui.add_space(6.0);
            ui.horizontal(|ui| {
                if ui
                    .button(lang.t("Reset to Defaults", "Varsayılanlara Sıfırla"))
                    .clicked()
                {
                    action.reset_defaults = true;
                }
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui.button(lang.t("Close", "Kapat")).clicked() {
                        close_clicked = true;
                    }
                });
            });
        });

    state.open = open && !close_clicked;
    action
}
