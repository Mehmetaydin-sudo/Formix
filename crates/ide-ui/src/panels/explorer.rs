use crate::panels::git::{render_git_panel, GitPanelAction, GitPanelState};
use egui::{Color32, RichText, ScrollArea, Sense, Ui};
use ide_core::{ThemePalette, UiLanguage};
use ide_designer::{DesignerDocument, ToolboxCategory, WidgetKind};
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
    pub create_new_form: bool,
    pub start_toolbox_drag: Option<WidgetKind>,
    pub quick_add_widget: Option<WidgetKind>,
    pub select_widget_id: Option<String>,
    pub toggle_lock_widget_id: Option<String>,
    pub toggle_visible_widget_id: Option<String>,
    pub run_search: Option<(String, SearchOptions)>,
    pub replace_workspace: Option<(String, String, SearchOptions)>,
    pub jump_to_search_match: Option<(PathBuf, usize, usize)>,
    pub rename_entry: Option<PathBuf>,
    pub duplicate_file: Option<PathBuf>,
    pub delete_entry: Option<PathBuf>,
    pub create_folder_in: Option<PathBuf>,
    pub git_action: GitPanelAction,
}

pub struct ExplorerPanelState {
    pub active_tab: LeftPanelTab,
    pub workspace_input: String,
    pub workspace_focus: bool,
    pub new_file_input: String,
    pub show_new_file_row: bool,
    pub toolbox_filter: String,
    pub search_query: String,
    pub replace_query: String,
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
            toolbox_filter: String::new(),
            search_query: String::new(),
            replace_query: String::new(),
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
    designer_doc: Option<&DesignerDocument>,
    lang: UiLanguage,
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
        ui.selectable_value(
            &mut state.active_tab,
            LeftPanelTab::Explorer,
            lang.t("Explorer", "Gezgin"),
        );
        ui.selectable_value(
            &mut state.active_tab,
            LeftPanelTab::Search,
            lang.t("Search", "Arama"),
        );
        ui.selectable_value(&mut state.active_tab, LeftPanelTab::Git, git_badge);
        ui.selectable_value(
            &mut state.active_tab,
            LeftPanelTab::Toolbox,
            lang.t("Toolbox", "Araç Kutusu"),
        );
    });
    ui.separator();

    match state.active_tab {
        LeftPanelTab::Git => {
            action.git_action = render_git_panel(ui, git_state, lang, palette);
        }
        LeftPanelTab::Search => {
            let err_col = Color32::from_rgb(
                palette.error_color[0],
                palette.error_color[1],
                palette.error_color[2],
            );
            ui.label(
                RichText::new(lang.t(
                    "Workspace Search (Ctrl+Shift+F)",
                    "Proje Geneli Arama (Ctrl+Shift+F)",
                ))
                .strong()
                .small(),
            );
            ui.add_space(4.0);

            ui.horizontal(|ui| {
                let input_w = (ui.available_width() - 56.0).max(60.0);
                let resp = ui.add(
                    egui::TextEdit::singleline(&mut state.search_query)
                        .desired_width(input_w)
                        .hint_text(lang.t("Text or Regex...", "Metin veya Regex...")),
                );
                if state.search_focus {
                    resp.request_focus();
                    state.search_focus = false;
                }
                let enter = resp.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
                if ui.small_button(lang.t("Find", "Ara")).clicked() || enter {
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
                let w = (ui.available_width() - 84.0).max(60.0);
                ui.add(
                    egui::TextEdit::singleline(&mut state.replace_query)
                        .desired_width(w)
                        .hint_text(lang.t("Replace with...", "Bununla değiştir...")),
                );
                if ui
                    .add_enabled(
                        !state.search_query.is_empty(),
                        egui::Button::new(lang.t("Replace All", "Tümünü Değiştir")).small(),
                    )
                    .on_hover_text(lang.t(
                        "Replace all occurrences across workspace files (Ctrl+Shift+H)",
                        "Çalışma alanındaki tüm dosyalarda eşleşmeleri değiştir (Ctrl+Shift+H)",
                    ))
                    .clicked()
                {
                    action.replace_workspace = Some((
                        state.search_query.clone(),
                        state.replace_query.clone(),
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
                    .on_hover_text(lang.t("Match Case", "Büyük/Küçük Harf Duyarlı"));
                ui.checkbox(&mut state.search_use_regex, ".*")
                    .on_hover_text(lang.t("Use Regular Expression", "Regex Kullan"));
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    let status = if state.search_running {
                        lang.t("Searching...", "Aranıyor...").to_string()
                    } else {
                        format!(
                            "{} {}",
                            state.search_results.len(),
                            lang.t("results", "sonuç")
                        )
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
                            RichText::new(lang.t(
                                "No results. Type a query and press Enter.",
                                "Sonuç yok. Aramak için yazıp Enter'a basın.",
                            ))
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
                ui.label(
                    RichText::new(lang.t("Workspace", "Çalışma Alanı"))
                        .small()
                        .color(muted),
                );
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui.small_button(lang.t("Refresh", "Yenile")).clicked() {
                        action.refresh_tree = true;
                    }
                    if ui.small_button(lang.t("+ File", "+ Dosya")).clicked() {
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
                        .hint_text(
                            lang.t("Workspace folder path...", "Çalışma alanı klasör yolu..."),
                        ),
                );
                if state.workspace_focus {
                    response.request_focus();
                    state.workspace_focus = false;
                }
                let submit = response.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
                if ui.small_button(lang.t("Open", "Aç")).clicked() || submit {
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
                            .hint_text(
                                lang.t("e.g. MainForm.uidesign.json", "ör. MainForm.uidesign.json"),
                            ),
                    );
                    let enter = resp.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
                    if ui.small_button(lang.t("Create", "Oluştur")).clicked() || enter {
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
                        render_tree_node(ui, root, active_file, true, lang, palette, &mut action);
                    } else {
                        ui.label(
                            RichText::new(
                                lang.t("Scanning workspace...", "Çalışma alanı taranıyor..."),
                            )
                            .italics()
                            .color(muted),
                        );
                    }
                });
        }
        LeftPanelTab::Toolbox => {
            let total_tools = WidgetKind::toolbox_items().len();
            let has_open_form = designer_doc.is_some();

            ui.horizontal(|ui| {
                ui.label(
                    RichText::new(format!(
                        "{} ({total_tools})",
                        lang.t("Visual Form Toolbox", "Görsel Form Araç Kutusu")
                    ))
                    .strong(),
                );
            });

            if has_open_form {
                ui.label(
                    RichText::new(lang.t(
                        "Drag onto canvas or click '+' to add.",
                        "Tuvale sürükleyip bırakın veya '+' ile ekleyin.",
                    ))
                    .small()
                    .color(muted),
                );
            } else {
                let warn_col = Color32::from_rgb(
                    palette.warning_color[0],
                    palette.warning_color[1],
                    palette.warning_color[2],
                );
                egui::Frame::NONE
                    .fill(Color32::from_rgba_unmultiplied(
                        palette.warning_color[0],
                        palette.warning_color[1],
                        palette.warning_color[2],
                        24,
                    ))
                    .stroke(egui::Stroke::new(
                        1.0_f32,
                        Color32::from_rgba_unmultiplied(
                            palette.warning_color[0],
                            palette.warning_color[1],
                            palette.warning_color[2],
                            110,
                        ),
                    ))
                    .corner_radius(egui::CornerRadius::same(4))
                    .inner_margin(egui::Margin::same(6))
                    .show(ui, |ui| {
                        ui.label(
                            RichText::new(lang.t(
                                "Open or create a .uidesign.json form before adding tools.",
                                "Araç eklemek için önce bir .uidesign.json formu açın veya oluşturun.",
                            ))
                            .small()
                            .color(warn_col),
                        );
                        ui.add_space(4.0);
                        if ui
                            .small_button(lang.t("+ New Form", "+ Yeni Form"))
                            .clicked()
                        {
                            action.create_new_form = true;
                        }
                    });
            }

            ui.add_space(4.0);
            ui.horizontal(|ui| {
                let clear_reserve = if state.toolbox_filter.is_empty() {
                    8.0
                } else {
                    32.0
                };
                let filter_w = (ui.available_width() - clear_reserve).max(80.0);
                ui.add(
                    egui::TextEdit::singleline(&mut state.toolbox_filter)
                        .desired_width(filter_w)
                        .hint_text(lang.t("Filter tools...", "Araç filtrele...")),
                );
                if !state.toolbox_filter.is_empty()
                    && ui
                        .small_button("×")
                        .on_hover_text(lang.t("Clear filter", "Filtreyi temizle"))
                        .clicked()
                {
                    state.toolbox_filter.clear();
                }
            });
            ui.separator();

            let query = state.toolbox_filter.trim().to_ascii_lowercase();
            let toolbox_h = (ui.available_height() * 0.64).clamp(180.0, 520.0);

            ScrollArea::vertical()
                .id_salt("toolbox_controls_scroll")
                .max_height(toolbox_h)
                .auto_shrink([false, true])
                .show(ui, |ui| {
                    let mut any_matched = false;
                    for category in ToolboxCategory::ALL {
                        let matching: Vec<WidgetKind> = WidgetKind::toolbox_items()
                            .iter()
                            .copied()
                            .filter(|k| k.category() == category)
                            .filter(|&k| {
                                if query.is_empty() {
                                    true
                                } else {
                                    let name_l = k.display_name().to_ascii_lowercase();
                                    let desc_l = widget_description(k, lang).to_ascii_lowercase();
                                    let en_desc_l = k.description().to_ascii_lowercase();
                                    name_l.contains(&query)
                                        || desc_l.contains(&query)
                                        || en_desc_l.contains(&query)
                                }
                            })
                            .collect();

                        if matching.is_empty() {
                            continue;
                        }
                        any_matched = true;

                        let cat_title =
                            format!("{} ({})", category_label(category, lang), matching.len());
                        let header_id = ui.make_persistent_id(("toolbox_cat", category));
                        egui::CollapsingHeader::new(RichText::new(cat_title).strong().color(muted))
                            .id_salt(header_id)
                            .default_open(true)
                            .show(ui, |ui| {
                                ui.add_enabled_ui(has_open_form, |ui| {
                                    let card_bg = Color32::from_rgba_unmultiplied(
                                        palette.panel_background[0],
                                        palette.panel_background[1],
                                        palette.panel_background[2],
                                        180,
                                    );
                                    let border_col = Color32::from_rgba_unmultiplied(
                                        palette.text_muted[0],
                                        palette.text_muted[1],
                                        palette.text_muted[2],
                                        55,
                                    );
                                    for kind in matching {
                                        let desc = widget_description(kind, lang);
                                        egui::Frame::NONE
                                            .fill(card_bg)
                                            .stroke(egui::Stroke::new(1.0_f32, border_col))
                                            .corner_radius(egui::CornerRadius::same(4))
                                            .inner_margin(egui::Margin::symmetric(8, 5))
                                            .show(ui, |ui| {
                                                ui.set_width(
                                                    (ui.available_width() - 4.0).max(120.0),
                                                );
                                                ui.horizontal(|ui| {
                                                    let btn = egui::Button::new(
                                                        RichText::new(kind.display_name())
                                                            .strong()
                                                            .color(accent),
                                                    )
                                                    .sense(Sense::click_and_drag());
                                                    let resp = ui.add(btn).on_hover_text(desc);

                                                    if has_open_form {
                                                        if resp.drag_started() {
                                                            action.start_toolbox_drag = Some(kind);
                                                        } else if resp.double_clicked() {
                                                            action.quick_add_widget = Some(kind);
                                                        }
                                                    }

                                                    ui.with_layout(
                                                        egui::Layout::right_to_left(
                                                            egui::Align::Center,
                                                        ),
                                                        |ui| {
                                                            if ui
                                                                .small_button(" + ")
                                                                .on_hover_text(format!(
                                                                    "{} {}",
                                                                    lang.t("Add", "Ekle:"),
                                                                    kind.display_name()
                                                                ))
                                                                .clicked()
                                                                && has_open_form
                                                            {
                                                                action.quick_add_widget =
                                                                    Some(kind);
                                                            }
                                                        },
                                                    );
                                                });
                                                ui.add_space(2.0);
                                                ui.add(
                                                    egui::Label::new(
                                                        RichText::new(desc).small().color(muted),
                                                    )
                                                    .wrap(),
                                                );
                                            });
                                        ui.add_space(4.0);
                                    }
                                });
                            });
                    }

                    if !any_matched {
                        ui.label(
                            RichText::new(
                                lang.t("No matching tools found.", "Eşleşen araç bulunamadı."),
                            )
                            .small()
                            .italics()
                            .color(muted),
                        );
                    }
                });

            ui.add_space(6.0);
            ui.separator();
            ui.label(
                RichText::new(lang.t("Document Outline", "Belge Anahattı"))
                    .strong()
                    .small(),
            );
            ui.add_space(2.0);

            ScrollArea::vertical()
                .id_salt("designer_outline_scroll")
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    if let Some(doc) = designer_doc {
                        let selected_id = doc.selected_id.as_deref();
                        for entry in doc.outline_entries() {
                            let indent = "  ".repeat(entry.depth);
                            let prefix = if entry.depth == 0 { "" } else { "- " };
                            let tab_tag = entry
                                .tab_index
                                .map(|i| format!(" #{i}"))
                                .unwrap_or_default();
                            let row_label = format!(
                                "{indent}{prefix}{}  [{}]{tab_tag}",
                                entry.id,
                                entry.kind.display_name()
                            );
                            let is_selected = selected_id == Some(entry.id.as_str());
                            ui.horizontal(|ui| {
                                let label_rt = if entry.visible {
                                    RichText::new(row_label).small()
                                } else {
                                    RichText::new(row_label)
                                        .small()
                                        .strikethrough()
                                        .color(muted)
                                };
                                if ui.selectable_label(is_selected, label_rt).clicked() {
                                    action.select_widget_id = Some(entry.id.clone());
                                }
                                if entry.depth > 0 {
                                    ui.with_layout(
                                        egui::Layout::right_to_left(egui::Align::Center),
                                        |ui| {
                                            let vis_icon =
                                                if entry.visible { "👁" } else { "○" };
                                            if ui
                                                .small_button(vis_icon)
                                                .on_hover_text(
                                                    lang.t(
                                                        "Toggle visibility",
                                                        "Görünürlüğü değiştir",
                                                    ),
                                                )
                                                .clicked()
                                            {
                                                action.toggle_visible_widget_id =
                                                    Some(entry.id.clone());
                                            }
                                            let lock_icon =
                                                if entry.locked { "🔒" } else { "🔓" };
                                            if ui
                                                .small_button(lock_icon)
                                                .on_hover_text(lang.t(
                                                    "Lock / Unlock widget",
                                                    "Bileşeni kilitle/aç",
                                                ))
                                                .clicked()
                                            {
                                                action.toggle_lock_widget_id =
                                                    Some(entry.id.clone());
                                            }
                                        },
                                    );
                                }
                            });
                        }
                    } else {
                        ui.label(
                            RichText::new(lang.t("No form open.", "Açık form yok."))
                                .small()
                                .italics()
                                .color(muted),
                        );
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
    lang: UiLanguage,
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
                    ui.label(
                        RichText::new(lang.t("(empty)", "(boş)"))
                            .small()
                            .italics()
                            .color(muted),
                    );
                } else {
                    for child in &node.children {
                        render_tree_node(ui, child, active_file, false, lang, palette, action);
                    }
                }
            });
    } else {
        let is_selected = active_file == Some(node.path.as_path());
        let response = ui.selectable_label(is_selected, &node.name);
        if response.clicked() {
            action.open_file = Some(node.path.clone());
        }
        response.context_menu(|ui| {
            if ui
                .button(lang.t("Rename...", "Yeniden Adlandır..."))
                .clicked()
            {
                action.rename_entry = Some(node.path.clone());
                ui.close_menu();
            }
            if ui.button(lang.t("Duplicate", "Çoğalt")).clicked() {
                action.duplicate_file = Some(node.path.clone());
                ui.close_menu();
            }
            if ui
                .button(lang.t("New Folder Here...", "Burada Yeni Klasör..."))
                .clicked()
            {
                let parent = node
                    .path
                    .parent()
                    .map(Path::to_path_buf)
                    .unwrap_or_else(|| node.path.clone());
                action.create_folder_in = Some(parent);
                ui.close_menu();
            }
            if ui.button(lang.t("Copy Path", "Yolu Kopyala")).clicked() {
                ui.ctx().copy_text(node.path.display().to_string());
                ui.close_menu();
            }
            ui.separator();
            if ui
                .button(
                    RichText::new(lang.t("Delete", "Sil")).color(Color32::from_rgb(248, 113, 113)),
                )
                .clicked()
            {
                action.delete_entry = Some(node.path.clone());
                ui.close_menu();
            }
        });
    }
}

fn category_label(category: ToolboxCategory, lang: UiLanguage) -> &'static str {
    match category {
        ToolboxCategory::Layout => lang.t("Layout & Containers", "Yerleşim ve Kapsayıcılar"),
        ToolboxCategory::Actions => lang.t("Buttons & Actions", "Butonlar ve Eylemler"),
        ToolboxCategory::Inputs => lang.t("Inputs & Selection", "Girdi ve Seçim"),
        ToolboxCategory::Display => lang.t("Display & Data", "Görüntüleme ve Veri"),
    }
}

fn widget_description(kind: WidgetKind, lang: UiLanguage) -> &'static str {
    match kind {
        WidgetKind::Window => lang.t("Top-level form window", "Üst düzey form penceresi"),
        WidgetKind::Panel => lang.t("Absolute-positioned container", "Sabit konumlu kapsayıcı"),
        WidgetKind::StackPanel => lang.t(
            "Flexible horizontal/vertical stack",
            "Esnek yatay/dikey yığın kapsayıcı",
        ),
        WidgetKind::Grid => lang.t(
            "Responsive row/column grid layout",
            "Esnek satır/sütun ızgara düzeni",
        ),
        WidgetKind::GroupBox => lang.t("Titled bordered frame", "Başlıklı çerçeve kapsayıcı"),
        WidgetKind::ScrollViewer => {
            lang.t("Scrollable viewport container", "Kaydırılabilir kapsayıcı")
        }
        WidgetKind::TabControl => lang.t("Multi-tabbed container", "Sekmeli sayfa kapsayıcı"),
        WidgetKind::Card => lang.t(
            "Elevated surface card container",
            "Yükseltilmiş kart kapsayıcı",
        ),
        WidgetKind::Button => lang.t("Clickable push button", "Tıklanabilir buton"),
        WidgetKind::ToggleButton => lang.t("Checkable toggle button", "Açılıp kapanabilir buton"),
        WidgetKind::LinkButton => lang.t("Clickable hyperlink", "Tıklanabilir bağlantı"),
        WidgetKind::TextBox => lang.t("Single-line text input", "Tek satırlı metin kutusu"),
        WidgetKind::TextArea => lang.t("Multi-line text editor", "Çok satırlı metin alanı"),
        WidgetKind::PasswordBox => lang.t("Masked password input", "Gizli parola girişi"),
        WidgetKind::NumericUpDown => lang.t("Numeric stepper input", "Sayısal değer kutusu"),
        WidgetKind::CheckBox => lang.t("Boolean toggle checkbox", "Onay kutusu"),
        WidgetKind::RadioButton => lang.t("Radio selection option", "Radyo seçim düğmesi"),
        WidgetKind::ToggleSwitch => lang.t("ON/OFF toggle switch", "Açık/Kapalı anahtar"),
        WidgetKind::ComboBox => lang.t("Dropdown selection list", "Açılır seçim listesi"),
        WidgetKind::DatePicker => lang.t("Calendar date selector", "Takvim tarih seçici"),
        WidgetKind::Label => lang.t("Static text label", "Sabit metin etiketi"),
        WidgetKind::Image => lang.t("Image / picture box", "Görsel / resim kutusu"),
        WidgetKind::Icon => lang.t("Built-in vector icon glyph", "Yerleşik vektör ikon"),
        WidgetKind::Separator => lang.t("Horizontal visual divider", "Yatay ayırıcı çizgi"),
        WidgetKind::Slider => lang.t("Numeric range slider", "Sayısal aralık kaydırıcısı"),
        WidgetKind::ProgressBar => lang.t("Horizontal progress indicator", "Yatay ilerleme çubuğu"),
        WidgetKind::ListBox => lang.t("Scrollable item list", "Kaydırılabilir öğe listesi"),
        WidgetKind::DataGrid => lang.t("Multi-column data table", "Çok sütunlu veri tablosu"),
        WidgetKind::Chart => lang.t("Bar/Line/Pie data chart", "Çubuk/Çizgi/Pasta grafik"),
        WidgetKind::TreeView => lang.t("Hierarchical tree view", "Hiyerarşik ağaç görünümü"),
        WidgetKind::StatusBar => lang.t("Status message strip", "Durum çubuğu"),
        WidgetKind::MenuBar => lang.t("Top application menu bar", "Üst uygulama menü çubuğu"),
        WidgetKind::ToolBar => lang.t("Quick-action toolbar strip", "Hızlı eylem araç çubuğu"),
    }
}
