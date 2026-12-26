//! Modular v1.8.0 IDE overlays & helpers:
//! - Go to Line:Column (`Ctrl+G`) modal (`GoToLineModalState`, `render_goto_line_modal`)
//! - Go to Symbol (`Ctrl+Shift+O`) modal (`GoToSymbolModalState`, `render_goto_symbol_modal`)
//! - Multi-Form Navigation Flow Graph modal (`FlowGraphModalState`, `render_flow_graph_modal`)
//! - Explorer Rename / New Folder modal (`ExplorerPromptModalState`, `render_explorer_prompt_modal`)

use egui::{Color32, CornerRadius, FontId, Pos2, Rect, RichText, ScrollArea, Stroke, StrokeKind};
use ide_core::{ThemePalette, UiLanguage};
use ide_designer::{build_navigation_graph, FormDesign, NavigationGraph};
use ide_editor::DocumentSymbol;
use std::path::PathBuf;

/// Parses `"42"` or `"42:8"` into `(1-based line, 1-based col)`.
pub fn parse_line_col_input(raw: &str) -> Option<(usize, usize)> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return None;
    }
    if let Some((l, c)) = trimmed.split_once(':') {
        let line = l.trim().parse::<usize>().ok()?.max(1);
        let col = c.trim().parse::<usize>().ok().unwrap_or(1).max(1);
        Some((line, col))
    } else {
        let line = trimmed.parse::<usize>().ok()?.max(1);
        Some((line, 1))
    }
}

#[derive(Debug, Default)]
pub struct GoToLineModalState {
    pub open: bool,
    pub input: String,
    pub focus: bool,
}

impl GoToLineModalState {
    pub fn show(&mut self) {
        self.open = true;
        self.input.clear();
        self.focus = true;
    }
}

pub fn render_goto_line_modal(
    ctx: &egui::Context,
    state: &mut GoToLineModalState,
    lang: UiLanguage,
) -> Option<(usize, usize)> {
    if !state.open {
        return None;
    }
    let mut jump = None;
    let mut keep_open = state.open;
    let mut close_now = false;
    egui::Window::new(lang.t("Go to Line (Ctrl+G)", "Satıra Git (Ctrl+G)"))
        .open(&mut keep_open)
        .collapsible(false)
        .resizable(false)
        .default_width(300.0)
        .anchor(egui::Align2::CENTER_TOP, egui::vec2(0.0, 80.0))
        .show(ctx, |ui| {
            ui.label(
                RichText::new(lang.t(
                    "Type line or line:column (e.g. 42 or 42:10) and press Enter:",
                    "Satır veya satır:sütun yazın (örn. 42 veya 42:10) ve Enter'a basın:",
                ))
                .small(),
            );
            let resp = ui.add(
                egui::TextEdit::singleline(&mut state.input)
                    .desired_width(f32::INFINITY)
                    .hint_text("42:1"),
            );
            if state.focus {
                resp.request_focus();
                state.focus = false;
            }
            if ui.input(|i| i.key_pressed(egui::Key::Escape)) {
                close_now = true;
            }
            let enter = resp.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
            ui.horizontal(|ui| {
                if ui.button(lang.t("Jump", "Git")).clicked() || enter {
                    if let Some(pos) = parse_line_col_input(&state.input) {
                        jump = Some(pos);
                        close_now = true;
                    }
                }
            });
        });
    state.open = keep_open && !close_now;
    jump
}

#[derive(Debug, Default)]
pub struct GoToSymbolModalState {
    pub open: bool,
    pub filter: String,
    pub focus: bool,
    pub symbols: Vec<DocumentSymbol>,
}

impl GoToSymbolModalState {
    pub fn show(&mut self, symbols: Vec<DocumentSymbol>) {
        self.open = true;
        self.filter.clear();
        self.focus = true;
        self.symbols = symbols;
    }
}

pub fn render_goto_symbol_modal(
    ctx: &egui::Context,
    state: &mut GoToSymbolModalState,
    lang: UiLanguage,
    palette: &ThemePalette,
) -> Option<usize> {
    if !state.open {
        return None;
    }
    let mut jump_line = None;
    let mut keep_open = state.open;
    let mut close_now = false;
    let accent = Color32::from_rgb(palette.accent[0], palette.accent[1], palette.accent[2]);
    let muted = Color32::from_rgb(
        palette.text_muted[0],
        palette.text_muted[1],
        palette.text_muted[2],
    );

    egui::Window::new(lang.t("Go to Symbol (Ctrl+Shift+O)", "Sembole Git (Ctrl+Shift+O)"))
        .open(&mut keep_open)
        .collapsible(false)
        .resizable(true)
        .default_width(420.0)
        .default_height(320.0)
        .anchor(egui::Align2::CENTER_TOP, egui::vec2(0.0, 80.0))
        .show(ctx, |ui| {
            let resp = ui.add(
                egui::TextEdit::singleline(&mut state.filter)
                    .desired_width(f32::INFINITY)
                    .hint_text(lang.t("Filter symbols...", "Sembolleri filtrele...")),
            );
            if state.focus {
                resp.request_focus();
                state.focus = false;
            }
            if ui.input(|i| i.key_pressed(egui::Key::Escape)) {
                close_now = true;
            }
            let needle = state.filter.trim().to_ascii_lowercase();
            let filtered: Vec<&DocumentSymbol> = state
                .symbols
                .iter()
                .filter(|s| needle.is_empty() || s.name.to_ascii_lowercase().contains(&needle))
                .collect();

            if resp.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) {
                if let Some(first) = filtered.first() {
                    jump_line = Some(first.line_1);
                    close_now = true;
                }
            }

            ui.separator();
            ScrollArea::vertical()
                .id_salt("goto_symbol_scroll")
                .max_height(240.0)
                .show(ui, |ui| {
                    if filtered.is_empty() {
                        ui.label(
                            RichText::new(lang.t("No matching symbols.", "Eşleşen sembol yok."))
                                .small()
                                .color(muted),
                        );
                    }
                    for sym in filtered {
                        let resp = ui.horizontal(|ui| {
                            ui.label(
                                RichText::new(format!("[{}]", sym.kind))
                                    .monospace()
                                    .small()
                                    .color(accent),
                            );
                            let btn = ui.selectable_label(false, RichText::new(&sym.name).strong());
                            ui.label(
                                RichText::new(format!(":{}", sym.line_1))
                                    .monospace()
                                    .small()
                                    .color(muted),
                            );
                            btn.clicked()
                        });
                        if resp.inner {
                            jump_line = Some(sym.line_1);
                            close_now = true;
                        }
                    }
                });
        });

    state.open = keep_open && !close_now;
    jump_line
}

#[derive(Debug, Default)]
pub struct FlowGraphModalState {
    pub open: bool,
    pub graph: NavigationGraph,
}

impl FlowGraphModalState {
    pub fn open_for_workspace(&mut self, form_paths: &[PathBuf]) {
        let mut loaded = Vec::new();
        for p in form_paths {
            if let Ok(raw) = std::fs::read_to_string(p) {
                if let Ok(form) = FormDesign::from_json(&raw) {
                    loaded.push((p.clone(), form));
                }
            }
        }
        self.graph = build_navigation_graph(&loaded);
        self.open = true;
    }
}

pub fn render_flow_graph_modal(
    ctx: &egui::Context,
    state: &mut FlowGraphModalState,
    lang: UiLanguage,
    palette: &ThemePalette,
) -> Option<PathBuf> {
    if !state.open {
        return None;
    }
    let mut open_form: Option<PathBuf> = None;
    let mut keep_open = state.open;
    let mut close_now = false;
    let accent = Color32::from_rgb(palette.accent[0], palette.accent[1], palette.accent[2]);
    let ok_col = Color32::from_rgb(
        palette.success_color[0],
        palette.success_color[1],
        palette.success_color[2],
    );
    let err_col = Color32::from_rgb(
        palette.error_color[0],
        palette.error_color[1],
        palette.error_color[2],
    );
    let fg = Color32::from_rgb(
        palette.text_primary[0],
        palette.text_primary[1],
        palette.text_primary[2],
    );
    let muted = Color32::from_rgb(
        palette.text_muted[0],
        palette.text_muted[1],
        palette.text_muted[2],
    );

    egui::Window::new(lang.t(
        "🔀 Multi-Form Navigation Flow Graph",
        "🔀 Çoklu Form Gezinme Akış Diyagramı",
    ))
    .open(&mut keep_open)
    .collapsible(false)
    .resizable(true)
    .default_width(680.0)
    .default_height(460.0)
    .anchor(egui::Align2::CENTER_CENTER, egui::vec2(0.0, 0.0))
    .show(ctx, |ui| {
        let broken = state.graph.broken_edges().len();
        ui.horizontal(|ui| {
            ui.label(
                RichText::new(format!(
                    "{} {} · {} {} · {} {}",
                    state.graph.nodes.len(),
                    lang.t("forms", "form"),
                    state.graph.edges.len(),
                    lang.t("routes", "rota"),
                    broken,
                    lang.t("unresolved", "çözülemeyen")
                ))
                .strong(),
            );
        });
        ui.separator();

        if state.graph.nodes.is_empty() {
            ui.label(
                RichText::new(lang.t(
                    "No .uidesign.json forms found in the current workspace.",
                    "Mevcut çalışma alanında .uidesign.json formu bulunamadı.",
                ))
                .color(muted),
            );
            return;
        }

        // Interactive node-and-arrow visual canvas
        let canvas_h = 240.0;
        let (rect, _) = ui.allocate_exact_size(
            egui::vec2(ui.available_width().max(420.0), canvas_h),
            egui::Sense::hover(),
        );
        let painter = ui.painter_at(rect);
        painter.rect_filled(
            rect,
            CornerRadius::same(6),
            Color32::from_rgb(
                palette.editor_background[0],
                palette.editor_background[1],
                palette.editor_background[2],
            ),
        );

        let cols = state.graph.nodes.len().clamp(1, 3);
        let mut node_rects: std::collections::HashMap<String, Rect> =
            std::collections::HashMap::new();
        for (idx, node) in state.graph.nodes.iter().enumerate() {
            let col = idx % cols;
            let row = idx / cols;
            let cell_w = rect.width() / (cols as f32);
            let cx = rect.min.x + cell_w * (col as f32 + 0.5);
            let cy = rect.min.y + 52.0 + (row as f32) * 94.0;
            let nr = Rect::from_center_size(Pos2::new(cx, cy), egui::vec2(170.0, 56.0));
            node_rects.insert(node.form_name.clone(), nr);
        }

        // Draw directed edges first
        for edge in &state.graph.edges {
            if let Some(&from_r) = node_rects.get(&edge.from_form) {
                if let Some(target_name) = &edge.resolved_form {
                    if let Some(&to_r) = node_rects.get(target_name) {
                        let start = from_r.center();
                        let end = to_r.center();
                        painter.line_segment([start, end], Stroke::new(1.8_f32, ok_col));
                        let mid = Pos2::new((start.x + end.x) * 0.5, (start.y + end.y) * 0.5 - 8.0);
                        painter.text(
                            mid,
                            egui::Align2::CENTER_CENTER,
                            &edge.via_widget_id,
                            FontId::monospace(10.0),
                            ok_col,
                        );
                    }
                }
            }
        }

        // Draw clickable form nodes
        for node in &state.graph.nodes {
            if let Some(&nr) = node_rects.get(&node.form_name) {
                let resp = ui.interact(
                    nr,
                    ui.make_persistent_id(("fg_node", &node.form_name)),
                    egui::Sense::click(),
                );
                let stroke = if resp.hovered() {
                    Stroke::new(2.0_f32, ok_col)
                } else {
                    Stroke::new(1.4_f32, accent)
                };
                painter.rect_filled(
                    nr,
                    CornerRadius::same(8),
                    Color32::from_rgb(
                        palette.panel_background[0],
                        palette.panel_background[1],
                        palette.panel_background[2],
                    ),
                );
                painter.rect_stroke(nr, CornerRadius::same(8), stroke, StrokeKind::Inside);
                painter.text(
                    Pos2::new(nr.center().x, nr.min.y + 20.0),
                    egui::Align2::CENTER_CENTER,
                    &node.form_name,
                    FontId::proportional(13.0),
                    fg,
                );
                painter.text(
                    Pos2::new(nr.center().x, nr.min.y + 39.0),
                    egui::Align2::CENTER_CENTER,
                    format!("{} widgets", node.widget_count),
                    FontId::monospace(10.5),
                    muted,
                );
                if resp.clicked() {
                    open_form = Some(node.path.clone());
                    close_now = true;
                }
            }
        }

        ui.separator();
        ScrollArea::vertical()
            .id_salt("flow_graph_edges_scroll")
            .max_height(130.0)
            .show(ui, |ui| {
                for edge in &state.graph.edges {
                    let (badge, col) = match &edge.resolved_form {
                        Some(t) => (format!("→ {t} ✓"), ok_col),
                        None => (format!("→ {} (unresolved)", edge.target_route), err_col),
                    };
                    ui.horizontal(|ui| {
                        ui.label(RichText::new(&edge.from_form).strong().small());
                        ui.label(
                            RichText::new(format!("[{}]", edge.via_widget_id))
                                .monospace()
                                .small()
                                .color(muted),
                        );
                        ui.label(RichText::new(badge).small().color(col));
                    });
                }
            });
    });

    state.open = keep_open && !close_now;
    open_form
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ExplorerPromptMode {
    Rename(PathBuf),
    NewFolder(PathBuf),
}

#[derive(Debug, Default)]
pub struct ExplorerPromptModalState {
    pub mode: Option<ExplorerPromptMode>,
    pub input: String,
    pub focus: bool,
}

impl ExplorerPromptModalState {
    pub fn open_rename(&mut self, path: PathBuf) {
        self.input = path
            .file_name()
            .and_then(|s| s.to_str())
            .unwrap_or_default()
            .to_string();
        self.mode = Some(ExplorerPromptMode::Rename(path));
        self.focus = true;
    }

    pub fn open_new_folder(&mut self, parent_dir: PathBuf) {
        self.input.clear();
        self.mode = Some(ExplorerPromptMode::NewFolder(parent_dir));
        self.focus = true;
    }
}

pub enum ExplorerPromptResult {
    Rename {
        from: PathBuf,
        new_name: String,
    },
    NewFolder {
        parent: PathBuf,
        folder_name: String,
    },
}

pub fn render_explorer_prompt_modal(
    ctx: &egui::Context,
    state: &mut ExplorerPromptModalState,
    lang: UiLanguage,
) -> Option<ExplorerPromptResult> {
    let mode = state.mode.clone()?;
    let title = match &mode {
        ExplorerPromptMode::Rename(_) => lang.t("Rename Entry", "Yeniden Adlandır"),
        ExplorerPromptMode::NewFolder(_) => lang.t("New Folder", "Yeni Klasör"),
    };
    let mut keep_open = true;
    let mut close_now = false;
    let mut result = None;

    egui::Window::new(title)
        .open(&mut keep_open)
        .collapsible(false)
        .resizable(false)
        .default_width(340.0)
        .anchor(egui::Align2::CENTER_CENTER, egui::vec2(0.0, 0.0))
        .show(ctx, |ui| {
            let resp = ui.add(
                egui::TextEdit::singleline(&mut state.input)
                    .desired_width(f32::INFINITY)
                    .hint_text(lang.t("Enter name...", "Ad girin...")),
            );
            if state.focus {
                resp.request_focus();
                state.focus = false;
            }
            let enter = resp.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
            ui.horizontal(|ui| {
                if (ui.button(lang.t("Confirm", "Onayla")).clicked() || enter)
                    && !state.input.trim().is_empty()
                {
                    let clean = state.input.trim().to_string();
                    result = Some(match &mode {
                        ExplorerPromptMode::Rename(p) => ExplorerPromptResult::Rename {
                            from: p.clone(),
                            new_name: clean,
                        },
                        ExplorerPromptMode::NewFolder(dir) => ExplorerPromptResult::NewFolder {
                            parent: dir.clone(),
                            folder_name: clean,
                        },
                    });
                    close_now = true;
                }
                if ui.button(lang.t("Cancel", "İptal")).clicked() {
                    close_now = true;
                }
            });
        });

    if !keep_open || close_now {
        state.mode = None;
    }
    result
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_goto_line_and_line_col_inputs() {
        assert_eq!(parse_line_col_input("42"), Some((42, 1)));
        assert_eq!(parse_line_col_input("12:9"), Some((12, 9)));
        assert_eq!(parse_line_col_input("0:0"), Some((1, 1)));
        assert_eq!(parse_line_col_input(""), None);
        assert_eq!(parse_line_col_input("abc"), None);
    }
}
