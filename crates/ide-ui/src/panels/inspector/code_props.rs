//! Code document properties, LSP/DAP status & formatting helpers for the right Inspector panel.

use super::*;

pub(super) fn render_code_document_properties(
    ui: &mut Ui,
    active_tab: Option<&EditorTab>,
    profiles: &ProfileRegistry,
    lang: UiLanguage,
    muted: Color32,
    accent: Color32,
) {
    if let Some(tab) = active_tab {
        ui.label(
            RichText::new(lang.t("Active Document", "Aktif Belge"))
                .strong()
                .small(),
        );
        ui.add_space(4.0);

        egui::Grid::new("doc_properties_grid")
            .num_columns(2)
            .spacing([12.0, 4.0])
            .show(ui, |ui| {
                ui.label(
                    RichText::new(lang.t("Title", "Başlık"))
                        .small()
                        .color(muted),
                );
                ui.label(RichText::new(&tab.title).small());
                ui.end_row();

                ui.label(RichText::new(lang.t("Lines", "Satır")).small().color(muted));
                ui.label(RichText::new(tab.line_count().to_string()).small());
                ui.end_row();

                ui.label(
                    RichText::new(lang.t("Chars", "Karakter"))
                        .small()
                        .color(muted),
                );
                ui.label(RichText::new(tab.buffer.len_chars().to_string()).small());
                ui.end_row();

                ui.label(
                    RichText::new(lang.t("Modified", "Değiştirildi"))
                        .small()
                        .color(muted),
                );
                ui.label(
                    RichText::new(if tab.is_dirty() {
                        lang.t("Yes", "Evet")
                    } else {
                        lang.t("No", "Hayır")
                    })
                    .small(),
                );
                ui.end_row();
            });

        ui.add_space(10.0);
        ui.separator();
        ui.label(
            RichText::new(lang.t("Matched Language Profile", "Eşleşen Dil Profili"))
                .strong()
                .small(),
        );
        ui.add_space(4.0);

        if let Some(profile) = tab.path.as_deref().and_then(|p| profiles.find_for_path(p)) {
            egui::Grid::new("profile_properties_grid")
                .num_columns(2)
                .spacing([12.0, 4.0])
                .show(ui, |ui| {
                    ui.label(
                        RichText::new(lang.t("Language", "Dil"))
                            .small()
                            .color(muted),
                    );
                    ui.label(RichText::new(&profile.name).small().color(accent));
                    ui.end_row();

                    ui.label(
                        RichText::new(lang.t("Extensions", "Uzantılar"))
                            .small()
                            .color(muted),
                    );
                    ui.label(RichText::new(profile.extensions.join(", ")).small());
                    ui.end_row();

                    ui.label(RichText::new("LSP").small().color(muted));
                    ui.label(RichText::new(&profile.lsp_command).small());
                    ui.end_row();

                    ui.label(RichText::new(lang.t("Build", "Derle")).small().color(muted));
                    ui.label(RichText::new(profile.build_command.as_display_string()).small());
                    ui.end_row();

                    ui.label(
                        RichText::new(lang.t("Run", "Çalıştır"))
                            .small()
                            .color(muted),
                    );
                    ui.label(RichText::new(profile.run_command.as_display_string()).small());
                    ui.end_row();

                    ui.label(
                        RichText::new(lang.t("Designer", "Tasarımcı"))
                            .small()
                            .color(muted),
                    );
                    ui.label(
                        RichText::new(if profile.supports_designer {
                            lang.t("Supported", "Destekleniyor")
                        } else {
                            lang.t("Disabled", "Devre Dışı")
                        })
                        .small(),
                    );
                    ui.end_row();

                    ui.label(
                        RichText::new(lang.t("Codegen", "Kod Üretimi"))
                            .small()
                            .color(muted),
                    );
                    ui.label(RichText::new(&profile.codegen_target).small());
                    ui.end_row();
                });
        } else {
            ui.label(
                RichText::new(lang.t(
                    "No TOML language profile matched this file extension.",
                    "Bu dosya uzantısıyla eşleşen bir TOML dil profili yok.",
                ))
                .small()
                .italics()
                .color(muted),
            );
        }
    } else {
        ui.label(
            RichText::new(lang.t(
                "Select a file or form widget to inspect its properties.",
                "Özelliklerini incelemek için bir dosya veya form bileşeni seçin.",
            ))
            .small()
            .italics()
            .color(muted),
        );
    }

    ui.add_space(12.0);
    ui.separator();
    ui.label(
        RichText::new(lang.t("Loaded Profiles", "Yüklü Profiller"))
            .strong()
            .small(),
    );
    ui.add_space(4.0);
    if profiles.is_empty() {
        ui.label(
            RichText::new(lang.t(
                "No profiles loaded from profiles/*.toml",
                "profiles/*.toml klasöründen profil yüklenmedi",
            ))
            .small()
            .color(muted),
        );
    } else {
        for profile in profiles.profiles() {
            ui.label(
                RichText::new(format!(
                    "• {} ({})",
                    profile.name,
                    profile.extensions.join(", ")
                ))
                .small(),
            );
        }
    }
}

pub(super) fn dock_mode_label(mode: DockMode, lang: UiLanguage) -> &'static str {
    match mode {
        DockMode::None => lang.t("None", "Yok"),
        DockMode::Top => lang.t("Top", "Üst"),
        DockMode::Bottom => lang.t("Bottom", "Alt"),
        DockMode::Left => lang.t("Left", "Sol"),
        DockMode::Right => lang.t("Right", "Sağ"),
        DockMode::Fill => lang.t("Fill", "Doldur"),
    }
}

pub(super) fn color32(rgb: [u8; 3]) -> Color32 {
    Color32::from_rgb(rgb[0], rgb[1], rgb[2])
}
