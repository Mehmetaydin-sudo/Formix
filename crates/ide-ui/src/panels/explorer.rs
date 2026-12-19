use crate::panels::git::{render_git_panel, GitPanelAction, GitPanelState};
use egui::{Color32, RichText, ScrollArea, Sense, Ui};
use ide_core::ThemePalette;
use ide_designer::{DesignerDocument, WidgetKind};
use ide_fs::{FsNode, SearchMatch, SearchOptions};
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LeftPanelTab {
    Explorer,
    Search,
    Git,
    Toolbox,
}

#[derive(Debug, Default)]
pub struct ExplorerAction {
    pub open_file: Option<PathBuf>,
    pub refresh_tree: bool,
    pub change_workspace: Option<PathBuf>,
    pub create_file_relative: Option<String>,
    pub start_toolbox_drag: Option<WidgetKind>,
    pub quick_add_widget: Option<WidgetKind>,
    pub select_widget_id: Option<String>,
    pub run_search: Option<(String, SearchOptions)>,
    pub jump_to_search_match: Option<(PathBuf, usize, usize)>,
    pub git_action: GitPanelAction,
}

pub struct ExplorerPanelState {
    pub active_tab: LeftPanelTab,
    pub workspace_input: String,
    pub workspace_focus: bool,
    pub new_file_input: String,
    pub show_new_file_row: bool,
    pub search_query: String,
    pub search_case_sensitive: bool,
    pub search_use_regex: bool,
    pub search_focus: bool,
    pub search_results: Vec<SearchMatch>,
    pub search_error: Option<String>,
    pub search_running: bool,
}

impl ExplorerPanelState {
    pub fn new(workspace_root: &Path) -> Self {
        Self {
            active_tab: LeftPanelTab::Explorer,
            workspace_input: workspace_root.display().to_string(),
            workspace_focus: false,
            new_file_input: String::new(),
            show_new_file_row: false,
            search_query: String::new(),
            search_case_sensitive: false,
            search_use_regex: false,
            search_focus: false,
            search_results: Vec::new(),
            search_error: None,
            search_running: false,
        }
    }
}

#[allow(clippy::too_many_arguments)]
pub fn render_left_panel(
    ui: &mut Ui,
    state: &mut ExplorerPanelState,
    git_state: &mut GitPanelState,
    tree: Option<&FsNode>,
    active_file: Option<&Path>,
    designer_doc: &DesignerDocument,
    palette: &ThemePalette,
) -> ExplorerAction {
    let mut action = ExplorerAction::default();
    let muted = Color32::from_rgb(
        palette.text_muted[0],
        palette.text_muted[1],
        palette.text_muted[2],
    );
    let accent = Color32::from_rgb(palette.accent[0], palette.accent[1], palette.accent[2]);

    let git_badge = git_state
        .status
        .as_ref()
        .map(|s| s.total_changes())
        .filter(|&n| n > 0)
        .map(|n| format!("Git ({n})"))
        .unwrap_or_else(|| "Git".to_string());

    ui.horizontal_wrapped(|ui| {
        ui.selectable_value(&mut state.active_tab, LeftPanelTab::Explorer, "Explorer");
        ui.selectable_value(&mut state.active_tab, LeftPanelTab::Search, "Arama");
        ui.selectable_value(&mut state.active_tab, LeftPanelTab::Git, git_badge);
        ui.selectable_value(&mut state.active_tab, LeftPanelTab::Toolbox, "Toolbox");
    });
    ui.separator();

    match state.active_tab {
        LeftPanelTab::Git => {
            action.git_action = render_git_panel(ui, git_state, palette);
        }
        LeftPanelTab::Search => {
            let err_col = Color32::from_rgb(
                palette.error_color[0],
                palette.error_color[1],
                palette.error_color[2],
            );
            ui.label(
                RichText::new("Proje Geneli Arama (Ctrl+Shift+F)")
                    .strong()
                    .small(),
            );
            ui.add_space(4.0);

            ui.horizontal(|ui| {
                let input_w = (ui.available_width() - 56.0).max(60.0);
                let resp = ui.add(
                    egui::TextEdit::singleline(&mut state.search_query)
                        .desired_width(input_w)
                        .hint_text("Metin veya Regex..."),
                );
                if state.search_focus {
                    resp.request_focus();
                    state.search_focus = false;
                }
                let enter = resp.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
                if ui.small_button("Ara").clicked() || enter {
                    state.search_running = true;
                    state.search_error = None;
                    action.run_search = Some((
                        state.search_query.clone(),
                        SearchOptions {
                            case_sensitive: state.search_case_sensitive,
                            use_regex: state.search_use_regex,
                            max_results: 400,
                        },
                    ));
                }
            });

            ui.horizontal(|ui| {
                ui.checkbox(&mut state.search_case_sensitive, "Aa")
                    .on_hover_text("Büyük/Küçük Harf Duyarlı");
                ui.checkbox(&mut state.search_use_regex, ".*")
                    .on_hover_text("Regex Kullan");
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    let status = if state.search_running {
                        "Aranıyor...".to_string()
                    } else {
                        format!("{} sonuç", state.search_results.len())
                    };
                    ui.label(RichText::new(status).small().color(muted));
                });
            });

            if let Some(err) = &state.search_error {
                ui.label(RichText::new(err).small().color(err_col));
            }

            ui.separator();

            ScrollArea::both()
                .id_salt("workspace_search_results_scroll")
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    if state.search_results.is_empty() && !state.search_running {
                        ui.label(
                            RichText::new("Sonuç yok. Aramak için yazıp Enter'a basın.")
                                .small()
                                .italics()
                                .color(muted),
                        );
                    } else {
                        for m in &state.search_results {
                            let label = format!(
                                "{}:{} — {}",
                                m.relative_path, m.line_number, m.line_preview
                            );
                            if ui
                                .selectable_label(false, RichText::new(label).small())
                                .clicked()
                            {
                                action.jump_to_search_match =
                                    Some((m.path.clone(), m.line_number, m.column));
                            }
                        }
                    }
                });
        }
        LeftPanelTab::Explorer => {
            ui.horizontal(|ui| {
                ui.label(RichText::new("Workspace").small().color(muted));
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui.small_button("Refresh").clicked() {
                        action.refresh_tree = true;
                    }
                    if ui.small_button("+ File").clicked() {
                        state.show_new_file_row = !state.show_new_file_row;
                    }
                });
            });

            ui.horizontal(|ui| {
                // Leave generous room for TextEdit padding + spacing + "Open" button so the
                // resizable left panel never grows horizontally frame-by-frame.
                let input_w = (ui.available_width() - 72.0).max(60.0);
                let response = ui.add(
                    egui::TextEdit::singleline(&mut state.workspace_input)
                        .desired_width(input_w)
                        .hint_text("Workspace folder path..."),
                );
                if state.workspace_focus {
                    response.request_focus();
                    state.workspace_focus = false;
                }
                let submit = response.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
                if ui.small_button("Open").clicked() || submit {
                    let trimmed = state.workspace_input.trim();
                    if !trimmed.is_empty() {
                        action.change_workspace = Some(PathBuf::from(trimmed));
                    }
                }
            });

            if state.show_new_file_row {
                ui.add_space(4.0);
                ui.horizontal(|ui| {
                    let input_w = (ui.available_width() - 80.0).max(60.0);
                    let resp = ui.add(
                        egui::TextEdit::singleline(&mut state.new_file_input)
                            .desired_width(input_w)
                            .hint_text("e.g. MainForm.uidesign.json"),
                    );
                    let enter = resp.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
                    if ui.small_button("Create").clicked() || enter {
                        let rel = state.new_file_input.trim().to_string();
                        if !rel.is_empty() {
                            action.create_file_relative = Some(rel);
                            state.new_file_input.clear();
                            state.show_new_file_row = false;
                        }
                    }
                });
            }

            ui.separator();

            ScrollArea::both()
                .id_salt("explorer_tree_scroll")
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    if let Some(root) = tree {
                        render_tree_node(ui, root, active_file, true, palette, &mut action);
                    } else {
                        ui.label(
                            RichText::new("Scanning workspace...")
                                .italics()
                                .color(muted),
                        );
                    }
                });
        }
        LeftPanelTab::Toolbox => {
            ui.label(RichText::new("Visual Form Toolbox").strong());
            ui.label(
                RichText::new("Tuvale sürükleyip bırakın veya '+' ile ekleyin.")
                    .small()
                    .color(muted),
            );
            ui.separator();

            ScrollArea::vertical()
                .id_salt("toolbox_controls_scroll")
                .max_height(250.0)
                .auto_shrink([false, true])
                .show(ui, |ui| {
                    for &kind in WidgetKind::toolbox_items() {
                        ui.horizontal(|ui| {
                            let label = format!("[{}]", kind.display_name());
                            let btn = egui::Button::new(RichText::new(label).color(accent))
                                .sense(Sense::click_and_drag());
                            let resp = ui.add(btn).on_hover_text(kind.description());

                            if resp.drag_started() {
                                action.start_toolbox_drag = Some(kind);
                            } else if resp.double_clicked() {
                                action.quick_add_widget = Some(kind);
                            }

                            ui.label(RichText::new(kind.description()).small().color(muted));

                            ui.with_layout(
                                egui::Layout::right_to_left(egui::Align::Center),
                                |ui| {
                                    if ui
                                        .small_button("+")
                                        .on_hover_text(format!("Add {}", kind.display_name()))
                                        .clicked()
                                    {
                                        action.quick_add_widget = Some(kind);
                                    }
                                },
                            );
                        });
                        ui.add_space(2.0);
                    }
                });

            ui.add_space(6.0);
            ui.separator();
            ui.label(RichText::new("Document Outline").strong().small());
            ui.add_space(2.0);

            ScrollArea::vertical()
                .id_salt("designer_outline_scroll")
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    let selected_id = designer_doc.selected_id.as_deref();
                    for entry in designer_doc.outline_entries() {
                        let indent = "  ".repeat(entry.depth);
                        let prefix = if entry.depth == 0 { "" } else { "- " };
                        let row_label = format!(
                            "{indent}{prefix}{}  [{}]",
                            entry.id,
                            entry.kind.display_name()
                        );
                        let is_selected = selected_id == Some(entry.id.as_str());
                        if ui.selectable_label(is_selected, row_label).clicked() {
                            action.select_widget_id = Some(entry.id);
                        }
                    }
                });
        }
    }

    action
}

fn render_tree_node(
    ui: &mut Ui,
    node: &FsNode,
    active_file: Option<&Path>,
    default_open: bool,
    palette: &ThemePalette,
    action: &mut ExplorerAction,
) {
    if node.is_dir() {
        let id = ui.make_persistent_id(&node.path);
        let accent = Color32::from_rgb(palette.accent[0], palette.accent[1], palette.accent[2]);
        egui::CollapsingHeader::new(RichText::new(format!("{}/", node.name)).color(accent))
            .id_salt(id)
            .default_open(default_open)
            .show(ui, |ui| {
                if node.children.is_empty() {
                    let muted = Color32::from_rgb(
                        palette.text_muted[0],
                        palette.text_muted[1],
                        palette.text_muted[2],
                    );
                    ui.label(RichText::new("(empty)").small().italics().color(muted));
                } else {
                    for child in &node.children {
                        render_tree_node(ui, child, active_file, false, palette, action);
                    }
                }
            });
    } else {
        let is_selected = active_file == Some(node.path.as_path());
        let response = ui.selectable_label(is_selected, &node.name);
        if response.clicked() {
            action.open_file = Some(node.path.clone());
        }
    }
}
