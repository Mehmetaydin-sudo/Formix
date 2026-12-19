use egui::{Color32, RichText, Ui};
use ide_core::{Notification, NotificationLevel, ProfileRegistry, ThemePalette, UiLanguage};
use ide_dap::DapStatus;
use ide_editor::EditorTab;
use ide_lsp::LspStatus;
use std::path::Path;

#[allow(clippy::too_many_arguments)]
pub fn render_status_bar(
    ui: &mut Ui,
    workspace_root: &Path,
    git_branch: Option<&str>,
    profiles: &ProfileRegistry,
    active_tab: Option<&EditorTab>,
    active_lsp_status: Option<&LspStatus>,
    dap_status: &DapStatus,
    last_notification: Option<&Notification>,
    lang: UiLanguage,
    palette: &ThemePalette,
) {
    let muted = Color32::from_rgb(
        palette.text_muted[0],
        palette.text_muted[1],
        palette.text_muted[2],
    );
    let warn_color = Color32::from_rgb(
        palette.warning_color[0],
        palette.warning_color[1],
        palette.warning_color[2],
    );
    let ok_color = Color32::from_rgb(
        palette.success_color[0],
        palette.success_color[1],
        palette.success_color[2],
    );

    let accent = Color32::from_rgb(palette.accent[0], palette.accent[1], palette.accent[2]);

    ui.horizontal(|ui| {
        if let Some(branch) = git_branch {
            ui.label(RichText::new(branch).small().strong().color(accent));
            ui.separator();
        }
        ui.label(
            RichText::new(format!(
                "{}: {}",
                lang.t("Workspace", "Çalışma Alanı"),
                workspace_root.display()
            ))
            .small()
            .color(muted),
        );
        ui.separator();
        ui.label(
            RichText::new(format!(
                "{}: {}",
                lang.t("Profiles", "Profiller"),
                profiles.len()
            ))
            .small()
            .color(muted),
        );

        if let Some(lsp_status) = active_lsp_status {
            ui.separator();
            match lsp_status {
                LspStatus::Ready(cmd) => {
                    ui.label(RichText::new(format!("LSP: {cmd}")).small().color(ok_color));
                }
                LspStatus::Starting(cmd) => {
                    ui.label(
                        RichText::new(format!(
                            "LSP: {} {cmd}...",
                            lang.t("starting", "başlatılıyor")
                        ))
                        .small()
                        .color(muted),
                    );
                }
                LspStatus::Unavailable(msg) => {
                    ui.label(
                        RichText::new(format!("[!] LSP: {msg}"))
                            .small()
                            .color(warn_color),
                    );
                }
                LspStatus::Stopped => {
                    ui.label(
                        RichText::new(format!("LSP: {}", lang.t("stopped", "durdu")))
                            .small()
                            .color(muted),
                    );
                }
            }
        }

        match dap_status {
            DapStatus::Running => {
                ui.separator();
                ui.label(
                    RichText::new(format!("DAP: {}", lang.t("Running", "Çalışıyor")))
                        .small()
                        .color(ok_color),
                );
            }
            DapStatus::Paused { line, .. } => {
                ui.separator();
                ui.label(
                    RichText::new(format!("DAP: {} L{line}", lang.t("Paused", "Duraklatıldı")))
                        .small()
                        .color(warn_color),
                );
            }
            DapStatus::Starting(cmd) => {
                ui.separator();
                ui.label(
                    RichText::new(format!(
                        "DAP: {} {cmd}...",
                        lang.t("starting", "başlatılıyor")
                    ))
                    .small()
                    .color(muted),
                );
            }
            DapStatus::Unavailable(msg) => {
                ui.separator();
                ui.label(
                    RichText::new(format!("[!] DAP: {msg}"))
                        .small()
                        .color(warn_color),
                );
            }
            DapStatus::Idle | DapStatus::Terminated => {}
        }

        if let Some(notif) = last_notification {
            ui.separator();
            let color = match notif.level {
                NotificationLevel::Info => Color32::from_rgb(
                    palette.info_color[0],
                    palette.info_color[1],
                    palette.info_color[2],
                ),
                NotificationLevel::Warning => warn_color,
                NotificationLevel::Error => Color32::from_rgb(
                    palette.error_color[0],
                    palette.error_color[1],
                    palette.error_color[2],
                ),
            };
            ui.label(RichText::new(&notif.message).small().color(color));
        }

        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            if let Some(tab) = active_tab {
                let lang_name = tab
                    .language_name
                    .as_deref()
                    .unwrap_or_else(|| lang.t("Plain Text", "Düz Metin"));
                ui.label(
                    RichText::new(format!(
                        "{}  |  {} {}  |  UTF-8",
                        lang_name,
                        tab.line_count(),
                        lang.t("lines", "satır")
                    ))
                    .small()
                    .color(muted),
                );
            } else {
                ui.label(RichText::new(lang.t("Ready", "Hazır")).small().color(muted));
            }
        });
    });
}
