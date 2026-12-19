use egui::{Color32, FontId, RichText, ScrollArea, Stroke, Ui};
use ide_core::{ThemePalette, UiLanguage};
use std::path::PathBuf;

#[derive(Debug, Default)]
pub struct WelcomeAction {
    pub new_project: bool,
    pub open_folder_focus: bool,
    pub open_settings: bool,
    pub open_palette: bool,
    pub new_file: bool,
    pub open_recent_workspace: Option<PathBuf>,
}

pub fn render_welcome_view(
    ui: &mut Ui,
    recent_workspaces: &[PathBuf],
    lang: UiLanguage,
    palette: &ThemePalette,
) -> WelcomeAction {
    let mut action = WelcomeAction::default();
    let accent = Color32::from_rgb(palette.accent[0], palette.accent[1], palette.accent[2]);
    let muted = Color32::from_rgb(
        palette.text_muted[0],
        palette.text_muted[1],
        palette.text_muted[2],
    );
    let card_bg = Color32::from_rgb(
        palette.panel_background[0],
        palette.panel_background[1],
        palette.panel_background[2],
    );
    let primary = Color32::from_rgb(
        palette.text_primary[0],
        palette.text_primary[1],
        palette.text_primary[2],
    );

    ScrollArea::vertical()
        .id_salt("formix_welcome_scroll")
        .auto_shrink([false, false])
        .show(ui, |ui| {
            let content_w = 560.0_f32.min((ui.available_width() - 32.0).max(280.0));
            let side_pad = ((ui.available_width() - content_w) * 0.5).max(16.0);

            ui.add_space(36.0);
            ui.horizontal(|ui| {
                ui.add_space(side_pad);
                ui.vertical(|ui| {
                    ui.set_width(content_w);

                    ui.label(
                        RichText::new("Formix IDE")
                            .font(FontId::proportional(28.0))
                            .strong()
                            .color(primary),
                    );
                    ui.label(
                        RichText::new(lang.t(
                            "Universal Rust IDE & Visual Form Designer — C, C++, C#, Python, Rust",
                            "Evrensel Rust IDE ve Görsel Form Tasarımcısı — C, C++, C#, Python, Rust",
                        ))
                        .color(muted),
                    );

                    ui.add_space(22.0);
                    ui.label(
                        RichText::new(lang.t("Quick Start", "Hızlı Başlangıç"))
                            .strong()
                            .color(accent),
                    );
                    ui.add_space(8.0);

                    let card_w = ((content_w - 12.0) * 0.5).max(130.0);
                    egui::Grid::new("welcome_quick_cards")
                        .num_columns(2)
                        .spacing([12.0, 10.0])
                        .show(ui, |ui| {
                            if quick_action_card(
                                ui,
                                card_w,
                                lang.t("+ New Project", "+ Yeni Proje"),
                                lang.t(
                                    "C# Avalonia, C++ GTK4, Python PySide6, Rust egui, or Web HTML5",
                                    "C# Avalonia, C++ GTK4, Python PySide6, Rust egui veya Web HTML5",
                                ),
                                card_bg,
                                accent,
                                muted,
                            ) {
                                action.new_project = true;
                            }
                            if quick_action_card(
                                ui,
                                card_w,
                                lang.t("Open Folder", "Klasör Aç"),
                                lang.t(
                                    "Open an existing project workspace",
                                    "Mevcut bir proje çalışma alanını aç",
                                ),
                                card_bg,
                                accent,
                                muted,
                            ) {
                                action.open_folder_focus = true;
                            }
                            ui.end_row();

                            if quick_action_card(
                                ui,
                                card_w,
                                lang.t("Settings (Ctrl+,)", "Ayarlar (Ctrl+,)"),
                                lang.t(
                                    "Language, theme, font, editor, and designer settings",
                                    "Dil, tema, yazı tipi, editör ve tasarımcı ayarları",
                                ),
                                card_bg,
                                accent,
                                muted,
                            ) {
                                action.open_settings = true;
                            }
                            if quick_action_card(
                                ui,
                                card_w,
                                lang.t(
                                    "Command Palette (Ctrl+Shift+P)",
                                    "Komut Paleti (Ctrl+Shift+P)",
                                ),
                                lang.t(
                                    "Instant access to all IDE commands and files",
                                    "Tüm IDE komutlarına ve dosyalara anında eriş",
                                ),
                                card_bg,
                                accent,
                                muted,
                            ) {
                                action.open_palette = true;
                            }
                            ui.end_row();
                        });

                    ui.add_space(10.0);
                    ui.horizontal(|ui| {
                        if ui
                            .small_button(lang.t("+ New File (Ctrl+N)", "+ Yeni Dosya (Ctrl+N)"))
                            .clicked()
                        {
                            action.new_file = true;
                        }
                        ui.label(
                            RichText::new(lang.t(
                                "Tip: Ctrl+P Quick Open, Ctrl+\\ Split View, Ctrl+Shift+F Search",
                                "İpucu: Ctrl+P Hızlı Aç, Ctrl+\\ Bölünmüş Ekran, Ctrl+Shift+F Arama",
                            ))
                            .small()
                            .color(muted),
                        );
                    });

                    ui.add_space(24.0);
                    ui.label(
                        RichText::new(lang.t("Recent Workspaces", "Son Projeler"))
                            .strong()
                            .color(accent),
                    );
                    ui.add_space(6.0);

                    if recent_workspaces.is_empty() {
                        ui.label(
                            RichText::new(lang.t(
                                "No recent workspaces yet. Use '+ New Project' to create your first app.",
                                "Henüz kayıtlı son proje yok. '+ Yeni Proje' ile ilk uygulamanızı oluşturabilirsiniz.",
                            ))
                            .small()
                            .italics()
                            .color(muted),
                        );
                    } else {
                        egui::Frame::NONE
                            .fill(card_bg)
                            .stroke(Stroke::new(1.0_f32, muted.linear_multiply(0.3)))
                            .corner_radius(egui::CornerRadius::same(6))
                            .inner_margin(egui::Margin::same(10))
                            .show(ui, |ui| {
                                ui.set_width(content_w - 20.0);
                                for path in recent_workspaces {
                                    let name = path
                                        .file_name()
                                        .and_then(|s| s.to_str())
                                        .unwrap_or_else(|| lang.t("Project", "Proje"));
                                    let path_str = path.display().to_string();
                                    ui.horizontal(|ui| {
                                        if ui
                                            .selectable_label(
                                                false,
                                                RichText::new(name).strong().color(accent),
                                            )
                                            .clicked()
                                        {
                                            action.open_recent_workspace = Some(path.clone());
                                        }
                                        ui.label(RichText::new(path_str).small().color(muted));
                                    });
                                }
                            });
                    }
                });
            });
        });

    action
}

fn quick_action_card(
    ui: &mut Ui,
    width: f32,
    title: &str,
    subtitle: &str,
    bg: Color32,
    accent: Color32,
    muted: Color32,
) -> bool {
    let mut clicked = false;
    let resp = egui::Frame::NONE
        .fill(bg)
        .stroke(Stroke::new(1.0_f32, muted.linear_multiply(0.35)))
        .corner_radius(egui::CornerRadius::same(6))
        .inner_margin(egui::Margin::same(12))
        .show(ui, |ui| {
            ui.set_width(width - 24.0);
            ui.set_min_height(46.0);
            ui.vertical(|ui| {
                ui.label(RichText::new(title).strong().color(accent));
                ui.add_space(2.0);
                ui.label(RichText::new(subtitle).small().color(muted));
            });
        })
        .response
        .interact(egui::Sense::click());
    if resp.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    if resp.clicked() {
        clicked = true;
    }
    clicked
}
