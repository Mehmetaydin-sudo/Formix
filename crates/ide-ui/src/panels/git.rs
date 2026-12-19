use egui::{Align, Color32, FontId, Layout, RichText, ScrollArea, Ui};
use ide_core::ThemePalette;
use ide_git::{DiffLineKind, GitBranch, GitDiff, GitFileStatus, GitStatus};

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub enum GitAvailability {
    #[default]
    Loading,
    Ready,
    NotARepository,
    GitNotInstalled,
    Error(String),
}

#[derive(Debug, Default)]
pub struct GitPanelState {
    pub availability: GitAvailability,
    pub status: Option<GitStatus>,
    pub branches: Vec<GitBranch>,
    pub commit_message: String,
    pub busy: bool,
    pub active_diff: Option<GitDiff>,
}

impl GitPanelState {
    pub fn branch_label(&self) -> Option<String> {
        let st = self.status.as_ref()?;
        let mut label = format!("⎇ {}", st.branch);
        if st.ahead > 0 {
            label.push_str(&format!(" ↑{}", st.ahead));
        }
        if st.behind > 0 {
            label.push_str(&format!(" ↓{}", st.behind));
        }
        Some(label)
    }
}

#[derive(Debug, Default)]
pub struct GitPanelAction {
    pub refresh: bool,
    pub init_repo: bool,
    pub stage_file: Option<String>,
    pub unstage_file: Option<String>,
    pub stage_all: bool,
    pub discard_file: Option<(String, bool)>,
    pub commit: Option<String>,
    pub push: bool,
    pub pull: bool,
    pub checkout_branch: Option<String>,
    pub open_diff: Option<(String, bool, bool)>,
}

pub fn render_git_panel(
    ui: &mut Ui,
    state: &mut GitPanelState,
    palette: &ThemePalette,
) -> GitPanelAction {
    let mut action = GitPanelAction::default();
    let muted = Color32::from_rgb(
        palette.text_muted[0],
        palette.text_muted[1],
        palette.text_muted[2],
    );
    let accent = Color32::from_rgb(palette.accent[0], palette.accent[1], palette.accent[2]);
    let ok_col = Color32::from_rgb(
        palette.success_color[0],
        palette.success_color[1],
        palette.success_color[2],
    );
    let warn_col = Color32::from_rgb(
        palette.warning_color[0],
        palette.warning_color[1],
        palette.warning_color[2],
    );
    let err_col = Color32::from_rgb(
        palette.error_color[0],
        palette.error_color[1],
        palette.error_color[2],
    );

    ui.horizontal(|ui| {
        ui.label(RichText::new("Kaynak Kontrolü (Git)").strong().small());
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            if ui
                .add_enabled(!state.busy, egui::Button::new("↻").small())
                .on_hover_text("Git Durumunu Yenile")
                .clicked()
            {
                action.refresh = true;
            }
            if state.busy {
                ui.label(RichText::new("...").small().color(muted));
            }
        });
    });
    ui.separator();

    match &state.availability {
        GitAvailability::GitNotInstalled => {
            ui.label(
                RichText::new("Sistemde 'git' bulunamadı.")
                    .strong()
                    .color(warn_col),
            );
            ui.add_space(4.0);
            ui.label(
                RichText::new("Kaynak kontrolünü kullanmak için Git kurup PATH'e ekleyin.")
                    .small()
                    .color(muted),
            );
            return action;
        }
        GitAvailability::NotARepository => {
            ui.label(
                RichText::new("Bu klasör henüz bir Git deposu değil.")
                    .small()
                    .color(muted),
            );
            ui.add_space(6.0);
            if ui
                .add_enabled(
                    !state.busy,
                    egui::Button::new("Git Deposu Başlat (git init)"),
                )
                .clicked()
            {
                action.init_repo = true;
            }
            return action;
        }
        GitAvailability::Loading => {
            ui.label(
                RichText::new("Git durumu taranıyor...")
                    .small()
                    .italics()
                    .color(muted),
            );
            return action;
        }
        GitAvailability::Error(msg) => {
            ui.label(RichText::new(msg).small().color(err_col));
            ui.add_space(4.0);
            if ui.small_button("Tekrar Dene").clicked() {
                action.refresh = true;
            }
            return action;
        }
        GitAvailability::Ready => {}
    }

    let current_branch = state
        .status
        .as_ref()
        .map(|s| s.branch.clone())
        .unwrap_or_else(|| "main".to_string());

    // Branch selector + Pull / Push bar.
    ui.horizontal(|ui| {
        egui::ComboBox::from_id_salt("git_branch_selector")
            .width((ui.available_width() - 96.0).max(80.0))
            .selected_text(format!("⎇ {current_branch}"))
            .show_ui(ui, |ui| {
                for br in &state.branches {
                    let selected = br.name == current_branch;
                    if ui.selectable_label(selected, &br.name).clicked() && !selected {
                        action.checkout_branch = Some(br.name.clone());
                    }
                }
            });

        if ui
            .add_enabled(!state.busy, egui::Button::new("Pull").small())
            .on_hover_text("git pull")
            .clicked()
        {
            action.pull = true;
        }
        if ui
            .add_enabled(!state.busy, egui::Button::new("Push").small())
            .on_hover_text("git push")
            .clicked()
        {
            action.push = true;
        }
    });

    if let Some(st) = &state.status {
        if st.ahead > 0 || st.behind > 0 {
            ui.label(
                RichText::new(format!("↑{} ileride   ↓{} geride", st.ahead, st.behind))
                    .small()
                    .color(accent),
            );
        }
    }

    ui.add_space(6.0);

    // Commit box.
    ui.add(
        egui::TextEdit::multiline(&mut state.commit_message)
            .desired_rows(2)
            .desired_width(f32::INFINITY)
            .hint_text("Commit mesajı yazın..."),
    );
    ui.add_space(3.0);
    ui.horizontal(|ui| {
        let can_commit = !state.busy && !state.commit_message.trim().is_empty();
        if ui
            .add_enabled(can_commit, egui::Button::new("✓ Commit").small())
            .clicked()
        {
            action.commit = Some(state.commit_message.trim().to_string());
        }
        if ui
            .add_enabled(!state.busy, egui::Button::new("+ Tümünü Ekle").small())
            .on_hover_text("git add -A")
            .clicked()
        {
            action.stage_all = true;
        }
    });

    ui.separator();

    let Some(st) = state.status.clone() else {
        return action;
    };

    ScrollArea::vertical()
        .id_salt("git_changes_scroll")
        .auto_shrink([false, false])
        .show(ui, |ui| {
            // Staged changes
            ui.label(
                RichText::new(format!("Staged Changes ({})", st.staged.len()))
                    .strong()
                    .small()
                    .color(ok_col),
            );
            if st.staged.is_empty() {
                ui.label(
                    RichText::new("  Hazırlanmış değişiklik yok.")
                        .small()
                        .italics()
                        .color(muted),
                );
            } else {
                for entry in &st.staged {
                    render_git_entry_row(
                        ui,
                        &entry.path,
                        entry.status,
                        true,
                        false,
                        state.busy,
                        ok_col,
                        warn_col,
                        err_col,
                        &mut action,
                    );
                }
            }

            ui.add_space(8.0);

            // Unstaged + Untracked changes
            let unstaged_total = st.unstaged.len() + st.untracked.len();
            ui.label(
                RichText::new(format!("Changes ({unstaged_total})"))
                    .strong()
                    .small()
                    .color(warn_col),
            );
            if unstaged_total == 0 {
                ui.label(
                    RichText::new("  Çalışma ağacı temiz.")
                        .small()
                        .italics()
                        .color(muted),
                );
            } else {
                for entry in &st.unstaged {
                    render_git_entry_row(
                        ui,
                        &entry.path,
                        entry.status,
                        false,
                        false,
                        state.busy,
                        ok_col,
                        warn_col,
                        err_col,
                        &mut action,
                    );
                }
                for entry in &st.untracked {
                    render_git_entry_row(
                        ui,
                        &entry.path,
                        entry.status,
                        false,
                        true,
                        state.busy,
                        ok_col,
                        warn_col,
                        err_col,
                        &mut action,
                    );
                }
            }
        });

    action
}

#[allow(clippy::too_many_arguments)]
fn render_git_entry_row(
    ui: &mut Ui,
    path: &str,
    status: GitFileStatus,
    staged: bool,
    untracked: bool,
    busy: bool,
    ok_col: Color32,
    warn_col: Color32,
    err_col: Color32,
    action: &mut GitPanelAction,
) {
    let badge_col = match status {
        GitFileStatus::Added | GitFileStatus::Untracked => ok_col,
        GitFileStatus::Deleted | GitFileStatus::Conflicted => err_col,
        _ => warn_col,
    };

    ui.horizontal(|ui| {
        ui.label(
            RichText::new(status.short_code())
                .font(FontId::monospace(11.5))
                .strong()
                .color(badge_col),
        );

        let display_name = path.rsplit('/').next().unwrap_or(path);
        if ui
            .selectable_label(false, RichText::new(display_name).small())
            .on_hover_text(format!("{path} (Diff görmek için tıklayın)"))
            .clicked()
        {
            action.open_diff = Some((path.to_string(), staged, untracked));
        }

        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            if staged {
                if ui
                    .add_enabled(!busy, egui::Button::new("-").small())
                    .on_hover_text("Unstage")
                    .clicked()
                {
                    action.unstage_file = Some(path.to_string());
                }
            } else {
                if ui
                    .add_enabled(!busy, egui::Button::new("↺").small())
                    .on_hover_text("Değişikliği Geri Al (Discard)")
                    .clicked()
                {
                    action.discard_file = Some((path.to_string(), untracked));
                }
                if ui
                    .add_enabled(!busy, egui::Button::new("+").small())
                    .on_hover_text("Stage")
                    .clicked()
                {
                    action.stage_file = Some(path.to_string());
                }
            }
        });
    });
}

/// Renders a read-only colored Git diff view in the central editor area.
/// Returns `true` if the user clicked the Close button.
pub fn render_diff_view(
    ui: &mut Ui,
    diff: &GitDiff,
    palette: &ThemePalette,
    font_size: f32,
) -> bool {
    let mut close_requested = false;
    let muted = Color32::from_rgb(
        palette.text_muted[0],
        palette.text_muted[1],
        palette.text_muted[2],
    );
    let accent = Color32::from_rgb(palette.accent[0], palette.accent[1], palette.accent[2]);
    let add_fg = Color32::from_rgb(
        palette.success_color[0],
        palette.success_color[1],
        palette.success_color[2],
    );
    let del_fg = Color32::from_rgb(
        palette.error_color[0],
        palette.error_color[1],
        palette.error_color[2],
    );
    let text_fg = Color32::from_rgb(
        palette.text_primary[0],
        palette.text_primary[1],
        palette.text_primary[2],
    );
    let editor_bg = Color32::from_rgb(
        palette.editor_background[0],
        palette.editor_background[1],
        palette.editor_background[2],
    );

    ui.horizontal(|ui| {
        let mode_badge = if diff.staged {
            "Staged Diff"
        } else {
            "Working Diff"
        };
        ui.label(
            RichText::new(format!("Diff: {}  [{mode_badge}]", diff.file_path))
                .strong()
                .color(accent),
        );
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            if ui.small_button("× Kapat").clicked() {
                close_requested = true;
            }
        });
    });
    ui.separator();

    egui::Frame::NONE
        .fill(editor_bg)
        .inner_margin(egui::Margin::same(8))
        .show(ui, |ui| {
            ScrollArea::both()
                .id_salt("git_diff_viewer_scroll")
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    if diff.lines.is_empty() {
                        ui.label(
                            RichText::new("Bu dosya için gösterilecek metin farkı yok.")
                                .italics()
                                .color(muted),
                        );
                    } else {
                        let mono = FontId::monospace(font_size);
                        for line in &diff.lines {
                            let (fg, bg) = match line.kind {
                                DiffLineKind::Added => {
                                    (add_fg, Color32::from_rgba_unmultiplied(46, 160, 67, 36))
                                }
                                DiffLineKind::Removed => {
                                    (del_fg, Color32::from_rgba_unmultiplied(248, 81, 73, 36))
                                }
                                DiffLineKind::Header => {
                                    (accent, Color32::from_rgba_unmultiplied(86, 156, 214, 24))
                                }
                                DiffLineKind::Meta => (muted, Color32::TRANSPARENT),
                                DiffLineKind::Context => (text_fg, Color32::TRANSPARENT),
                            };
                            let text = if line.text.is_empty() {
                                " ".to_string()
                            } else {
                                line.text.clone()
                            };
                            ui.label(
                                RichText::new(text)
                                    .font(mono.clone())
                                    .color(fg)
                                    .background_color(bg),
                            );
                        }
                    }
                });
        });

    close_requested
}
