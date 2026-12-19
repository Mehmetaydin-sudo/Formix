use egui::{Color32, RichText};
use ide_core::{AppSettings, ThemeMode, ThemePalette};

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
    palette: &ThemePalette,
) -> SettingsAction {
    let mut action = SettingsAction::default();
    if !state.open {
        return action;
    }

    let muted = Color32::from_rgb(
        palette.text_muted[0],
        palette.text_muted[1],
        palette.text_muted[2],
    );
    let accent = Color32::from_rgb(palette.accent[0], palette.accent[1], palette.accent[2]);

    let mut open = state.open;
    let mut close_clicked = false;
    egui::Window::new("Ayarlar (Settings — Ctrl+,)")
        .open(&mut open)
        .collapsible(false)
        .resizable(true)
        .default_width(480.0)
        .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
        .show(ctx, |ui| {
            // --- Görünüm ---
            ui.label(RichText::new("Görünüm").strong().color(accent));
            ui.add_space(4.0);

            egui::Grid::new("settings_appearance_grid")
                .num_columns(2)
                .spacing([16.0, 8.0])
                .show(ui, |ui| {
                    ui.label("Tema");
                    egui::ComboBox::from_id_salt("settings_theme_combo")
                        .selected_text(settings.theme.display_name())
                        .show_ui(ui, |ui| {
                            for mode in ThemeMode::ALL {
                                if ui
                                    .selectable_value(
                                        &mut settings.theme,
                                        mode,
                                        mode.display_name(),
                                    )
                                    .changed()
                                {
                                    action.changed = true;
                                }
                            }
                        });
                    ui.end_row();

                    ui.label("Editör Yazı Tipi Boyutu");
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

                    ui.label("Terminal Yazı Tipi Boyutu");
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

                    ui.label("UI Ölçeği");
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

            // --- Editör ---
            ui.label(RichText::new("Editör").strong().color(accent));
            ui.add_space(4.0);

            egui::Grid::new("settings_editor_grid")
                .num_columns(2)
                .spacing([16.0, 8.0])
                .show(ui, |ui| {
                    ui.label("Tab Genişliği");
                    ui.horizontal(|ui| {
                        for &w in &[2usize, 4usize] {
                            if ui
                                .selectable_value(&mut settings.tab_width, w, format!("{w} boşluk"))
                                .changed()
                            {
                                action.changed = true;
                            }
                        }
                    });
                    ui.end_row();

                    ui.label("Satır Numaraları");
                    if ui
                        .checkbox(&mut settings.show_line_numbers, "Göster")
                        .changed()
                    {
                        action.changed = true;
                    }
                    ui.end_row();

                    ui.label("Kelime Kaydırma (Word Wrap)");
                    if ui.checkbox(&mut settings.word_wrap, "Etkin").changed() {
                        action.changed = true;
                    }
                    ui.end_row();

                    ui.label("Otomatik Kaydetme (Auto-Save)");
                    if ui
                        .checkbox(&mut settings.auto_save, "Düzenleme sonrası otomatik kaydet")
                        .changed()
                    {
                        action.changed = true;
                    }
                    ui.end_row();
                });

            ui.add_space(8.0);
            ui.separator();
            ui.add_space(4.0);

            // --- Tasarımcı ---
            ui.label(RichText::new("Tasarımcı (Designer)").strong().color(accent));
            ui.add_space(4.0);

            egui::Grid::new("settings_designer_grid")
                .num_columns(2)
                .spacing([16.0, 8.0])
                .show(ui, |ui| {
                    ui.label("Varsayılan Izgara Boyutu");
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

                    ui.label("Izgaraya Hizala (Snap-to-Grid)");
                    if ui
                        .checkbox(&mut settings.designer_snap_to_grid, "Etkin")
                        .changed()
                    {
                        action.changed = true;
                    }
                    ui.end_row();

                    ui.label("Kaydederken Otomatik Kod Üret");
                    if ui
                        .checkbox(&mut settings.designer_auto_codegen_on_save, "Etkin")
                        .changed()
                    {
                        action.changed = true;
                    }
                    ui.end_row();
                });

            ui.add_space(10.0);
            ui.separator();

            if let Some(cfg_path) = AppSettings::default_config_path() {
                ui.label(
                    RichText::new(format!("Yapılandırma: {}", cfg_path.display()))
                        .small()
                        .color(muted),
                );
            }

            ui.add_space(6.0);
            ui.horizontal(|ui| {
                if ui.button("Varsayılanlara Sıfırla").clicked() {
                    action.reset_defaults = true;
                }
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui.button("Kapat").clicked() {
                        close_clicked = true;
                    }
                });
            });
        });

    state.open = open && !close_clicked;
    action
}
