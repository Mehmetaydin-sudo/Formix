use egui::{Color32, FontId, RichText, ScrollArea, Ui};
use ide_core::{ProfileRegistry, ThemePalette};
use ide_editor::{TabId, TabManager};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CenterMode {
    Code,
    DesignerPreview,
}

#[derive(Debug, Default)]
pub struct EditorAction {
    pub save_active: bool,
    pub new_untitled: bool,
    pub close_tab: Option<TabId>,
    pub select_tab: Option<TabId>,
    pub undo: bool,
    pub redo: bool,
}

pub fn render_editor_panel(
    ui: &mut Ui,
    tabs: &mut TabManager,
    profiles: &ProfileRegistry,
    center_mode: &mut CenterMode,
    show_line_numbers: bool,
    font_size: f32,
    palette: &ThemePalette,
) -> EditorAction {
    let mut action = EditorAction::default();
    let muted = Color32::from_rgb(
        palette.text_muted[0],
        palette.text_muted[1],
        palette.text_muted[2],
    );
    let accent = Color32::from_rgb(palette.accent[0], palette.accent[1], palette.accent[2]);
    let dirty_color = Color32::from_rgb(
        palette.dirty_indicator[0],
        palette.dirty_indicator[1],
        palette.dirty_indicator[2],
    );

    // Top tab strip + toolbar
    ui.horizontal(|ui| {
        ScrollArea::horizontal()
            .id_salt("editor_tab_strip")
            .max_width((ui.available_width() - 280.0).max(160.0))
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    let active_id = tabs.active_id();
                    for tab in tabs.tabs() {
                        let is_active = Some(tab.id) == active_id;
                        let title = if tab.is_dirty() {
                            format!("{} *", tab.title)
                        } else {
                            tab.title.clone()
                        };

                        let text = if tab.is_dirty() {
                            RichText::new(title).color(dirty_color)
                        } else {
                            RichText::new(title)
                        };

                        if ui.selectable_label(is_active, text).clicked() {
                            action.select_tab = Some(tab.id);
                        }
                        if ui.small_button("×").on_hover_text("Close tab").clicked() {
                            action.close_tab = Some(tab.id);
                        }
                        ui.separator();
                    }

                    if ui.small_button("+").on_hover_text("New Untitled (Ctrl+N)").clicked() {
                        action.new_untitled = true;
                    }
                });
            });

        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            ui.selectable_value(center_mode, CenterMode::DesignerPreview, "Designer");
            ui.selectable_value(center_mode, CenterMode::Code, "Code");
            ui.separator();

            let (can_save, can_undo, can_redo) = tabs
                .active_tab()
                .map(|t| (t.path.is_some() && t.is_dirty(), t.buffer.can_undo(), t.buffer.can_redo()))
                .unwrap_or((false, false, false));

            if ui
                .add_enabled(can_save, egui::Button::new("Save").small())
                .on_hover_text("Save file (Ctrl+S)")
                .clicked()
            {
                action.save_active = true;
            }
            if ui
                .add_enabled(can_redo, egui::Button::new("Redo").small())
                .on_hover_text("Redo (Ctrl+Y)")
                .clicked()
            {
                action.redo = true;
            }
            if ui
                .add_enabled(can_undo, egui::Button::new("Undo").small())
                .on_hover_text("Undo (Ctrl+Z)")
                .clicked()
            {
                action.undo = true;
            }
        });
    });

    ui.separator();

    match *center_mode {
        CenterMode::DesignerPreview => {
            ui.centered_and_justified(|ui| {
                ui.vertical_centered(|ui| {
                    ui.add_space(40.0);
                    ui.heading("Visual Form Designer (Phase 3)");
                    ui.add_space(8.0);
                    ui.label(
                        RichText::new(
                            "Drag-and-drop canvas, snap-to-grid, resizing, and .uidesign.json editing will be wired here using ide-designer.",
                        )
                        .color(muted),
                    );
                    ui.add_space(6.0);
                    ui.label(
                        RichText::new(
                            "Phase 1 already includes the universal JSON UI IR schema (FormDesign / WidgetNode) in crates/ide-designer.",
                        )
                        .small()
                        .color(accent),
                    );
                });
            });
            return action;
        }
        CenterMode::Code => {}
    }

    if let Some(tab) = tabs.active_tab_mut() {
        let matched_profile = tab
            .path
            .as_deref()
            .and_then(|p| profiles.find_for_path(p));

        ui.horizontal(|ui| {
            let path_label = tab
                .path
                .as_ref()
                .map(|p| p.display().to_string())
                .unwrap_or_else(|| "Unsaved buffer".to_string());
            ui.label(RichText::new(path_label).small().color(muted));

            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if let Some(profile) = matched_profile {
                    ui.label(
                        RichText::new(format!(
                            "{} | LSP: {} | Target: {}",
                            profile.name, profile.lsp_command, profile.codegen_target
                        ))
                        .small()
                        .color(accent),
                    );
                } else {
                    ui.label(RichText::new("Plain Text").small().color(muted));
                }
            });
        });
        ui.separator();

        let line_count = tab.line_count();
        let available_height = ui.available_height();

        ScrollArea::both()
            .id_salt(("editor_code_scroll", tab.id))
            .auto_shrink([false, false])
            .show(ui, |ui| {
                ui.horizontal_top(|ui| {
                    if show_line_numbers {
                        let digits = line_count.to_string().len().max(3);
                        let mut gutter = String::with_capacity(line_count * (digits + 2));
                        for i in 1..=line_count {
                            if i > 1 {
                                gutter.push('\n');
                            }
                            gutter.push_str(&format!("{i:>digits$}"));
                        }
                        ui.add(
                            egui::Label::new(
                                RichText::new(gutter)
                                    .font(FontId::monospace(font_size))
                                    .color(muted),
                            )
                            .selectable(false),
                        );
                        ui.separator();
                    }

                    let response = ui.add_sized(
                        [ui.available_width(), available_height.max(300.0)],
                        egui::TextEdit::multiline(&mut tab.edit_cache)
                            .font(FontId::monospace(font_size))
                            .code_editor()
                            .lock_focus(true)
                            .desired_width(f32::INFINITY),
                    );

                    if response.changed() {
                        tab.commit_cache_to_buffer();
                    }
                });
            });
    } else {
        ui.centered_and_justified(|ui| {
            ui.vertical_centered(|ui| {
                ui.add_space(48.0);
                ui.heading("Formix IDE");
                ui.add_space(8.0);
                ui.label(
                    RichText::new("Open a file from the Explorer panel or create a new untitled tab.")
                        .color(muted),
                );
                ui.add_space(12.0);
                if ui.button("New Untitled File (Ctrl+N)").clicked() {
                    action.new_untitled = true;
                }
            });
        });
    }

    action
}
