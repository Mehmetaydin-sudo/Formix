use crate::panels::split::PaneId;
use egui::text::{CCursor, CCursorRange, LayoutJob};
use egui::{Color32, FontId, Pos2, RichText, ScrollArea, Stroke, TextFormat, Ui};
use ide_core::{ProfileRegistry, SyntaxPalette, ThemePalette, UiLanguage};
use ide_editor::{
    auto_close_pair, detect_fold_regions, duplicate_lines, indent_or_outdent_lines,
    move_lines_vertical, HighlightSpan, TabId, TabManager, TextEditDelta, TokenKind,
};
use ide_git::GutterDiffKind;
use ide_lsp::{
    char_index_to_utf8_offset, lsp_to_utf8_offset, utf8_offset_to_char_index, CompletionItem,
    Diagnostic, DiagnosticSeverity, LspPosition, LspSignatureHelp,
};
use std::path::{Path, PathBuf};
use std::sync::Arc;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CenterMode {
    Code,
    Designer,
}

/// Interactive state for the in-editor Find & Replace bar (`Ctrl+F` / `Ctrl+H`).
#[derive(Debug, Default)]
pub struct EditorFindState {
    pub open: bool,
    pub show_replace: bool,
    pub focus_find: bool,
    pub query: String,
    pub replacement: String,
    pub case_sensitive: bool,
    pub use_regex: bool,
    pub active_match: usize,
}

impl EditorFindState {
    pub fn open_find(&mut self) {
        self.open = true;
        self.show_replace = false;
        self.focus_find = true;
    }

    pub fn open_replace(&mut self) {
        self.open = true;
        self.show_replace = true;
        self.focus_find = true;
    }

    pub fn close(&mut self) {
        self.open = false;
        self.focus_find = false;
    }
}

/// Finds all non-overlapping UTF-8 byte ranges `(start, end)` matching `query` in `text`.
pub fn find_matches(
    text: &str,
    query: &str,
    case_sensitive: bool,
    use_regex: bool,
) -> Result<Vec<(usize, usize)>, String> {
    if query.is_empty() {
        return Ok(Vec::new());
    }
    let pattern = if use_regex {
        query.to_string()
    } else {
        regex::escape(query)
    };
    let re = regex::RegexBuilder::new(&pattern)
        .case_insensitive(!case_sensitive)
        .build()
        .map_err(|e| e.to_string())?;
    Ok(re
        .find_iter(text)
        .filter(|m| m.start() < m.end())
        .map(|m| (m.start(), m.end()))
        .collect())
}

/// Replaces all non-overlapping matches in `text` and returns `(updated_text, replaced_count)`.
pub fn replace_all_matches(
    text: &str,
    query: &str,
    replacement: &str,
    case_sensitive: bool,
    use_regex: bool,
) -> Result<(String, usize), String> {
    let matches = find_matches(text, query, case_sensitive, use_regex)?;
    if matches.is_empty() {
        return Ok((text.to_string(), 0));
    }
    let mut out = String::with_capacity(text.len());
    let mut last = 0usize;
    for &(start, end) in &matches {
        out.push_str(&text[last..start]);
        out.push_str(replacement);
        last = end;
    }
    out.push_str(&text[last..]);
    Ok((out, matches.len()))
}

/// Interactive state for the floating LSP autocomplete popup.
#[derive(Debug, Default)]
pub struct CompletionPopupState {
    pub visible: bool,
    pub request_id: u64,
    pub items: Vec<CompletionItem>,
    pub selected: usize,
    pub anchor_pos: Pos2,
    pub cursor_char_idx: usize,
}

impl CompletionPopupState {
    pub fn close(&mut self) {
        self.visible = false;
        self.items.clear();
        self.selected = 0;
    }

    pub fn show(&mut self, request_id: u64, items: Vec<CompletionItem>) {
        if request_id != self.request_id {
            return;
        }
        if items.is_empty() {
            self.close();
        } else {
            self.items = items;
            self.selected = 0;
            self.visible = true;
        }
    }
}

#[derive(Debug, Default)]
pub struct EditorAction {
    pub focus_pane: bool,
    pub save_active: bool,
    pub new_untitled: bool,
    pub close_tab: Option<TabId>,
    pub close_others: Option<TabId>,
    pub close_all: bool,
    pub split_right: Option<TabId>,
    pub toggle_split: bool,
    pub close_secondary: bool,
    pub copied_path: Option<String>,
    pub select_tab: Option<TabId>,
    pub undo: bool,
    pub redo: bool,
    pub text_edited: Option<(TabId, Option<TextEditDelta>)>,
    pub trigger_completion: Option<usize>,
    pub toggle_breakpoint: Option<(PathBuf, u32)>,
}

#[allow(clippy::too_many_arguments)]
pub fn render_editor_panel(
    ui: &mut Ui,
    pane_id: PaneId,
    pane_tab_ids: &[TabId],
    pane_active_id: Option<TabId>,
    is_focused: bool,
    split_open: bool,
    workspace_root: &Path,
    tabs: &mut TabManager,
    profiles: &ProfileRegistry,
    active_diagnostics: &[Diagnostic],
    active_breakpoints: &[u32],
    git_gutter: &std::collections::HashMap<usize, GutterDiffKind>,
    signature_help: Option<&LspSignatureHelp>,
    paused_line: Option<u32>,
    completion_popup: &mut CompletionPopupState,
    find_state: &mut EditorFindState,
    pending_jump: &mut Option<LspPosition>,
    center_mode: &mut CenterMode,
    show_line_numbers: bool,
    word_wrap: bool,
    font_size: f32,
    tab_width: usize,
    lang: UiLanguage,
    palette: &ThemePalette,
) -> EditorAction {
    let mut action = EditorAction::default();
    let muted = color32(palette.text_muted);
    let accent = color32(palette.accent);
    let dirty_color = color32(palette.dirty_indicator);

    // Focus indicator bar at the top of each pane when split view is active.
    if split_open {
        let bar_h = if is_focused { 2.5 } else { 1.0 };
        let bar_col = if is_focused {
            accent
        } else {
            muted.linear_multiply(0.35)
        };
        let (bar_rect, _) = ui.allocate_exact_size(
            egui::vec2(ui.available_width(), bar_h),
            egui::Sense::hover(),
        );
        ui.painter().rect_filled(bar_rect, 0.0, bar_col);
    }

    // Top tab strip + toolbar
    ui.horizontal(|ui| {
        let right_reserve = if pane_id == PaneId::Primary {
            330.0
        } else {
            220.0
        };
        ScrollArea::horizontal()
            .id_salt(("editor_tab_strip", pane_id))
            .max_width((ui.available_width() - right_reserve).max(120.0))
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    for &tid in pane_tab_ids {
                        let Some(tab) = tabs.tabs().iter().find(|t| t.id == tid) else {
                            continue;
                        };
                        let is_active = Some(tab.id) == pane_active_id;
                        let title = if tab.is_dirty() {
                            format!("• {}", tab.title)
                        } else {
                            tab.title.clone()
                        };

                        let text = if tab.is_dirty() {
                            RichText::new(title).color(dirty_color)
                        } else {
                            RichText::new(title)
                        };

                        let tab_path_opt = tab.path.clone();
                        let resp = ui.selectable_label(is_active, text);
                        if resp.clicked() {
                            action.focus_pane = true;
                            action.select_tab = Some(tab.id);
                            completion_popup.close();
                        }
                        if resp.middle_clicked() {
                            action.close_tab = Some(tab.id);
                            completion_popup.close();
                        }
                        resp.context_menu(|ui| {
                            if ui
                                .button(lang.t("Close (Ctrl+W)", "Kapat (Ctrl+W)"))
                                .clicked()
                            {
                                action.close_tab = Some(tid);
                                ui.close_menu();
                            }
                            if ui
                                .button(lang.t("Close Others", "Diğerlerini Kapat"))
                                .clicked()
                            {
                                action.close_others = Some(tid);
                                ui.close_menu();
                            }
                            if ui.button(lang.t("Close All", "Tümünü Kapat")).clicked() {
                                action.close_all = true;
                                ui.close_menu();
                            }
                            ui.separator();
                            if ui
                                .button(lang.t("Split Right (Ctrl+\\)", "Sağa Böl (Ctrl+\\)"))
                                .clicked()
                            {
                                action.split_right = Some(tid);
                                ui.close_menu();
                            }
                            if let Some(p) = &tab_path_opt {
                                if ui
                                    .button(lang.t("Copy File Path", "Dosya Yolunu Kopyala"))
                                    .clicked()
                                {
                                    let s = p.display().to_string();
                                    ui.ctx().copy_text(s.clone());
                                    action.copied_path = Some(s);
                                    ui.close_menu();
                                }
                            }
                        });
                        if ui
                            .small_button("×")
                            .on_hover_text(lang.t("Close (Middle Click)", "Kapat (Orta Tık)"))
                            .clicked()
                        {
                            action.close_tab = Some(tab.id);
                            completion_popup.close();
                        }
                        ui.separator();
                    }

                    if ui
                        .small_button("+")
                        .on_hover_text(lang.t("New File (Ctrl+N)", "Yeni Dosya (Ctrl+N)"))
                        .clicked()
                    {
                        action.focus_pane = true;
                        action.new_untitled = true;
                        completion_popup.close();
                    }
                });
            });

        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            if pane_id == PaneId::Primary {
                if ui
                    .small_button(if split_open {
                        lang.t("[|] Merge", "[|] Birleştir")
                    } else {
                        lang.t("[|] Split", "[|] Böl")
                    })
                    .on_hover_text(lang.t("Split View (Ctrl+\\)", "Bölünmüş Ekran (Ctrl+\\)"))
                    .clicked()
                {
                    action.toggle_split = true;
                }
                ui.separator();
                ui.selectable_value(
                    center_mode,
                    CenterMode::Designer,
                    lang.t("Designer", "Tasarımcı"),
                );
                ui.selectable_value(center_mode, CenterMode::Code, lang.t("Code", "Kod"));
                ui.separator();
            } else {
                if ui
                    .small_button(lang.t("× Pane", "× Bölme"))
                    .on_hover_text(
                        lang.t("Close Right Pane (Ctrl+\\)", "Sağ Bölmeyi Kapat (Ctrl+\\)"),
                    )
                    .clicked()
                {
                    action.close_secondary = true;
                }
                ui.separator();
            }

            let (can_save, can_undo, can_redo) = pane_active_id
                .and_then(|id| tabs.tabs().iter().find(|t| t.id == id))
                .map(|t| {
                    (
                        t.path.is_some() && t.is_dirty(),
                        t.buffer.can_undo(),
                        t.buffer.can_redo(),
                    )
                })
                .unwrap_or((false, false, false));

            if ui
                .add_enabled(
                    can_save,
                    egui::Button::new(lang.t("Save", "Kaydet")).small(),
                )
                .on_hover_text(lang.t("Save (Ctrl+S)", "Kaydet (Ctrl+S)"))
                .clicked()
            {
                action.focus_pane = true;
                action.save_active = true;
            }
            if ui
                .add_enabled(
                    can_redo,
                    egui::Button::new(lang.t("Redo", "Yinele")).small(),
                )
                .on_hover_text(lang.t("Redo (Ctrl+Y)", "Yinele (Ctrl+Y)"))
                .clicked()
            {
                action.focus_pane = true;
                action.redo = true;
            }
            if ui
                .add_enabled(
                    can_undo,
                    egui::Button::new(lang.t("Undo", "Geri Al")).small(),
                )
                .on_hover_text(lang.t("Undo (Ctrl+Z)", "Geri Al (Ctrl+Z)"))
                .clicked()
            {
                action.focus_pane = true;
                action.undo = true;
            }
        });
    });

    ui.separator();

    if pane_id == PaneId::Primary && *center_mode == CenterMode::Designer {
        return action;
    }

    if let Some(tab) = pane_active_id.and_then(|id| tabs.tab_mut(id)) {
        let matched_profile = tab.path.as_deref().and_then(|p| profiles.find_for_path(p));

        // Breadcrumbs bar (`Proje > src > MainForm.cs`) + language badge
        ui.horizontal(|ui| {
            let breadcrumb_text = format_breadcrumbs(tab.path.as_deref(), workspace_root, lang);
            let bc_resp = ui
                .add(
                    egui::Label::new(RichText::new(&breadcrumb_text).small().color(muted))
                        .sense(egui::Sense::click()),
                )
                .on_hover_text(lang.t(
                    "Click to copy full path",
                    "Tam yolu kopyalamak için tıklayın",
                ));
            if bc_resp.clicked() {
                if let Some(p) = &tab.path {
                    let s = p.display().to_string();
                    ui.ctx().copy_text(s.clone());
                    action.copied_path = Some(s);
                }
            }

            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if let Some(profile) = matched_profile {
                    let grammar = profile.treesitter_grammar.as_deref().unwrap_or("plain");
                    let target_label = lang.t("Target", "Hedef");
                    ui.label(
                        RichText::new(format!(
                            "{} ({grammar}) | LSP: {} | {target_label}: {}",
                            profile.name, profile.lsp_command, profile.codegen_target
                        ))
                        .small()
                        .color(accent),
                    );
                } else {
                    ui.label(
                        RichText::new(lang.t("Plain Text", "Düz Metin"))
                            .small()
                            .color(muted),
                    );
                }
            });
        });
        ui.separator();

        // In-editor Find & Replace bar (`Ctrl+F` / `Ctrl+H`) in the focused pane.
        let mut find_select_range: Option<(usize, usize)> = None;
        if is_focused && find_state.open {
            if ui.input(|i| i.key_pressed(egui::Key::Escape)) {
                find_state.close();
            } else {
                let matches_result = find_matches(
                    &tab.edit_cache,
                    &find_state.query,
                    find_state.case_sensitive,
                    find_state.use_regex,
                );
                let (matches, regex_err) = match matches_result {
                    Ok(m) => (m, None),
                    Err(e) => (Vec::new(), Some(e)),
                };
                if !matches.is_empty() {
                    find_state.active_match %= matches.len();
                } else {
                    find_state.active_match = 0;
                }

                egui::Frame::group(ui.style())
                    .inner_margin(egui::Margin::symmetric(8, 5))
                    .show(ui, |ui| {
                        ui.horizontal(|ui| {
                            let toggle_icon = if find_state.show_replace {
                                "▾"
                            } else {
                                "▸"
                            };
                            if ui
                                .small_button(toggle_icon)
                                .on_hover_text(
                                    lang.t(
                                        "Toggle Replace (Ctrl+H)",
                                        "Değiştirmeyi Aç/Kapat (Ctrl+H)",
                                    ),
                                )
                                .clicked()
                            {
                                find_state.show_replace = !find_state.show_replace;
                            }

                            let find_resp = ui.add(
                                egui::TextEdit::singleline(&mut find_state.query)
                                    .desired_width(200.0)
                                    .hint_text(lang.t("Find in file...", "Dosyada bul...")),
                            );
                            if find_state.focus_find {
                                find_resp.request_focus();
                                find_state.focus_find = false;
                            }

                            let enter_next = find_resp.has_focus()
                                && ui.input(|i| {
                                    i.key_pressed(egui::Key::Enter) && !i.modifiers.shift
                                });
                            let shift_enter_prev = find_resp.has_focus()
                                && ui.input(|i| {
                                    i.key_pressed(egui::Key::Enter) && i.modifiers.shift
                                });

                            if ui
                                .selectable_label(find_state.case_sensitive, "Aa")
                                .on_hover_text(lang.t("Match Case", "Büyük/Küçük Harf Duyarlı"))
                                .clicked()
                            {
                                find_state.case_sensitive = !find_state.case_sensitive;
                            }
                            if ui
                                .selectable_label(find_state.use_regex, ".*")
                                .on_hover_text(
                                    lang.t(
                                        "Use Regular Expression",
                                        "Düzenli İfade (Regex) Kullan",
                                    ),
                                )
                                .clicked()
                            {
                                find_state.use_regex = !find_state.use_regex;
                            }

                            if let Some(err) = &regex_err {
                                ui.label(
                                    RichText::new(lang.t("Regex error", "Regex hatası"))
                                        .small()
                                        .color(color32(palette.error_color)),
                                )
                                .on_hover_text(err);
                            } else {
                                let count_text = if find_state.query.is_empty() {
                                    String::new()
                                } else if matches.is_empty() {
                                    lang.t("No results", "Sonuç yok").to_string()
                                } else {
                                    format!("{} / {}", find_state.active_match + 1, matches.len())
                                };
                                ui.label(RichText::new(count_text).small().color(muted));
                            }

                            let prev_clicked = ui
                                .small_button("▲")
                                .on_hover_text(lang.t(
                                    "Previous Match (Shift+Enter)",
                                    "Önceki Eşleşme (Shift+Enter)",
                                ))
                                .clicked()
                                || shift_enter_prev;
                            let next_clicked = ui
                                .small_button("▼")
                                .on_hover_text(
                                    lang.t("Next Match (Enter)", "Sonraki Eşleşme (Enter)"),
                                )
                                .clicked()
                                || enter_next;

                            if !matches.is_empty() {
                                if next_clicked {
                                    find_state.active_match =
                                        (find_state.active_match + 1) % matches.len();
                                    let (s, e) = matches[find_state.active_match];
                                    find_select_range = Some((
                                        utf8_offset_to_char_index(&tab.edit_cache, s),
                                        utf8_offset_to_char_index(&tab.edit_cache, e),
                                    ));
                                } else if prev_clicked {
                                    find_state.active_match = if find_state.active_match == 0 {
                                        matches.len() - 1
                                    } else {
                                        find_state.active_match - 1
                                    };
                                    let (s, e) = matches[find_state.active_match];
                                    find_select_range = Some((
                                        utf8_offset_to_char_index(&tab.edit_cache, s),
                                        utf8_offset_to_char_index(&tab.edit_cache, e),
                                    ));
                                }
                            }

                            ui.with_layout(
                                egui::Layout::right_to_left(egui::Align::Center),
                                |ui| {
                                    if ui
                                        .small_button("✕")
                                        .on_hover_text(lang.t("Close (Esc)", "Kapat (Esc)"))
                                        .clicked()
                                    {
                                        find_state.close();
                                    }
                                },
                            );
                        });

                        if find_state.show_replace && find_state.open {
                            ui.horizontal(|ui| {
                                ui.add_space(22.0);
                                ui.add(
                                    egui::TextEdit::singleline(&mut find_state.replacement)
                                        .desired_width(200.0)
                                        .hint_text(
                                            lang.t("Replace with...", "Bununla değiştir..."),
                                        ),
                                );

                                let can_replace = !matches.is_empty();
                                if ui
                                    .add_enabled(
                                        can_replace,
                                        egui::Button::new(lang.t("Replace", "Değiştir")).small(),
                                    )
                                    .clicked()
                                {
                                    let (s, e) = matches[find_state.active_match];
                                    tab.edit_cache.replace_range(s..e, &find_state.replacement);
                                    let delta = tab.commit_cache_to_buffer();
                                    action.text_edited = Some((tab.id, delta));
                                    let new_end = s + find_state.replacement.len();
                                    find_select_range = Some((
                                        utf8_offset_to_char_index(&tab.edit_cache, s),
                                        utf8_offset_to_char_index(&tab.edit_cache, new_end),
                                    ));
                                }

                                if ui
                                    .add_enabled(
                                        can_replace,
                                        egui::Button::new(lang.t("Replace All", "Tümünü Değiştir"))
                                            .small(),
                                    )
                                    .clicked()
                                {
                                    if let Ok((updated, count)) = replace_all_matches(
                                        &tab.edit_cache,
                                        &find_state.query,
                                        &find_state.replacement,
                                        find_state.case_sensitive,
                                        find_state.use_regex,
                                    ) {
                                        if count > 0 {
                                            tab.edit_cache = updated;
                                            let delta = tab.commit_cache_to_buffer();
                                            action.text_edited = Some((tab.id, delta));
                                        }
                                    }
                                }
                            });
                        }
                    });
            }
        }

        // Intercept completion navigation keys BEFORE TextEdit processes them (focused pane only).
        let mut accept_completion_idx: Option<usize> = None;
        if is_focused && completion_popup.visible && !completion_popup.items.is_empty() {
            ui.input_mut(|i| {
                if i.consume_key(egui::Modifiers::NONE, egui::Key::ArrowDown) {
                    completion_popup.selected =
                        (completion_popup.selected + 1) % completion_popup.items.len();
                } else if i.consume_key(egui::Modifiers::NONE, egui::Key::ArrowUp) {
                    if completion_popup.selected == 0 {
                        completion_popup.selected = completion_popup.items.len() - 1;
                    } else {
                        completion_popup.selected -= 1;
                    }
                } else if i.consume_key(egui::Modifiers::NONE, egui::Key::Enter)
                    || i.consume_key(egui::Modifiers::NONE, egui::Key::Tab)
                {
                    accept_completion_idx = Some(completion_popup.selected);
                } else if i.consume_key(egui::Modifiers::NONE, egui::Key::Escape) {
                    completion_popup.close();
                }
            });
        }

        let ctrl_space_pressed = is_focused
            && ui.input_mut(|i| {
                i.consume_key(egui::Modifiers::CTRL, egui::Key::Space)
                    || i.consume_key(egui::Modifiers::COMMAND, egui::Key::Space)
            });

        let line_count = tab.line_count();
        let available_height = ui.available_height();
        let spans_snapshot = Arc::clone(&tab.highlight_spans);
        let diags_snapshot: Vec<Diagnostic> = active_diagnostics.to_vec();
        let syntax_palette = palette.syntax;
        let err_color = color32(palette.error_color);
        let warn_color = color32(palette.warning_color);
        let info_color = color32(palette.info_color);
        let editor_id = ui.make_persistent_id(("formix_code_editor", pane_id, tab.id));

        let mut layouter = move |ui: &Ui, text: &str, wrap_width: f32| {
            let mut job = build_highlighted_layout_job(
                text,
                &spans_snapshot,
                &diags_snapshot,
                paused_line,
                font_size,
                &syntax_palette,
                err_color,
                warn_color,
                info_color,
            );
            job.wrap.max_width = if word_wrap { wrap_width } else { f32::INFINITY };
            ui.fonts(|f| f.layout_job(job))
        };

        let mut cursor_to_apply: Option<usize> = None;

        // Apply accepted completion item into the buffer before rendering.
        if let Some(idx) = accept_completion_idx {
            if let Some(item) = completion_popup.items.get(idx).cloned() {
                let insert = item.insert_text.unwrap_or(item.label);
                let new_cursor = apply_completion_to_text(
                    &mut tab.edit_cache,
                    completion_popup.cursor_char_idx,
                    &insert,
                );
                let delta = tab.commit_cache_to_buffer();
                action.text_edited = Some((tab.id, delta));
                cursor_to_apply = Some(new_cursor);
            }
            completion_popup.close();
        }

        // Apply pending jump from Problems panel (focused pane only).
        if is_focused {
            if let Some(target_pos) = pending_jump.take() {
                let byte_off = lsp_to_utf8_offset(&tab.edit_cache, target_pos);
                cursor_to_apply = Some(utf8_offset_to_char_index(&tab.edit_cache, byte_off));
            }
        }

        // Ergonomic line/selection shortcuts when the code editor holds keyboard focus:
        // Shift+Alt+Down (duplicate line), Alt+Up/Down (move line), Shift+Tab / multi-line Tab (outdent/indent).
        if is_focused && !completion_popup.visible && ui.memory(|m| m.has_focus(editor_id)) {
            if let Some(te_state) = egui::text_edit::TextEditState::load(ui.ctx(), editor_id) {
                if let Some(crange) = te_state.cursor.char_range() {
                    let sel_a = crange.primary.index;
                    let sel_b = crange.secondary.index;
                    let is_multiline_sel = sel_a != sel_b
                        && tab
                            .edit_cache
                            .chars()
                            .skip(sel_a.min(sel_b))
                            .take(sel_a.abs_diff(sel_b))
                            .any(|c| c == '\n');

                    let dup_key = ui.input_mut(|i| {
                        i.consume_key(
                            egui::Modifiers::ALT | egui::Modifiers::SHIFT,
                            egui::Key::ArrowDown,
                        )
                    });
                    let move_up_key =
                        ui.input_mut(|i| i.consume_key(egui::Modifiers::ALT, egui::Key::ArrowUp));
                    let move_down_key =
                        ui.input_mut(|i| i.consume_key(egui::Modifiers::ALT, egui::Key::ArrowDown));
                    let outdent_key =
                        ui.input_mut(|i| i.consume_key(egui::Modifiers::SHIFT, egui::Key::Tab));
                    let indent_key = is_multiline_sel
                        && ui.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Tab));

                    if dup_key {
                        let (updated, na, nb) = duplicate_lines(&tab.edit_cache, sel_a, sel_b);
                        tab.edit_cache = updated;
                        let delta = tab.commit_cache_to_buffer();
                        action.text_edited = Some((tab.id, delta));
                        find_select_range = Some((na, nb));
                    } else if move_up_key {
                        if let Some((updated, na, nb)) =
                            move_lines_vertical(&tab.edit_cache, sel_a, sel_b, true)
                        {
                            tab.edit_cache = updated;
                            let delta = tab.commit_cache_to_buffer();
                            action.text_edited = Some((tab.id, delta));
                            find_select_range = Some((na, nb));
                        }
                    } else if move_down_key {
                        if let Some((updated, na, nb)) =
                            move_lines_vertical(&tab.edit_cache, sel_a, sel_b, false)
                        {
                            tab.edit_cache = updated;
                            let delta = tab.commit_cache_to_buffer();
                            action.text_edited = Some((tab.id, delta));
                            find_select_range = Some((na, nb));
                        }
                    } else if outdent_key || indent_key {
                        let (updated, na, nb) = indent_or_outdent_lines(
                            &tab.edit_cache,
                            sel_a,
                            sel_b,
                            tab_width,
                            outdent_key,
                        );
                        tab.edit_cache = updated;
                        let delta = tab.commit_cache_to_buffer();
                        action.text_edited = Some((tab.id, delta));
                        find_select_range = Some((na, nb));
                    }
                }
            }
        }

        let fold_regions = detect_fold_regions(&tab.edit_cache);
        let prev_edit_cache = tab.edit_cache.clone();

        // Optional LSP Signature Help bar & Multi-Cursor (`Ctrl+D`) bar above the editor.
        if let Some(sig) = signature_help {
            ui.horizontal(|ui| {
                ui.label(
                    RichText::new(format!("ƒ {}", sig.label))
                        .monospace()
                        .small()
                        .color(accent),
                );
            });
        }

        let mc_mem_id = egui::Id::new(("formix_multi_cursors", pane_id, tab.id));
        let mc_replace_id = egui::Id::new(("formix_multi_cursor_replace", pane_id, tab.id));
        let minimap_mem_id = egui::Id::new(("formix_minimap_enabled", pane_id));
        let mut multi_cursors: Vec<ide_editor::MultiCursorSelection> =
            ui.ctx().data(|d| d.get_temp(mc_mem_id)).unwrap_or_default();
        let mut show_minimap: bool = ui
            .ctx()
            .data(|d| d.get_temp(minimap_mem_id))
            .unwrap_or(true);

        if is_focused && ui.input_mut(|i| i.consume_key(egui::Modifiers::COMMAND, egui::Key::D)) {
            if multi_cursors.is_empty() {
                let c = completion_popup.cursor_char_idx;
                multi_cursors.push(ide_editor::MultiCursorSelection {
                    start_char: c,
                    end_char: c,
                });
            }
            if let Some(next_sel) =
                ide_editor::select_next_occurrence(&tab.edit_cache, &multi_cursors)
            {
                if multi_cursors.len() == 1
                    && multi_cursors[0].start_char == multi_cursors[0].end_char
                {
                    multi_cursors[0] = next_sel;
                } else {
                    multi_cursors.push(next_sel);
                }
                find_select_range = Some((next_sel.start_char, next_sel.end_char));
            }
            ui.ctx()
                .data_mut(|d| d.insert_temp(mc_mem_id, multi_cursors.clone()));
        }
        if is_focused
            && !multi_cursors.is_empty()
            && ui.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Escape))
        {
            multi_cursors.clear();
            ui.ctx()
                .data_mut(|d| d.insert_temp(mc_mem_id, multi_cursors.clone()));
        }

        if !multi_cursors.is_empty() {
            let mut replace_buf: String = ui
                .ctx()
                .data(|d| d.get_temp(mc_replace_id))
                .unwrap_or_default();
            let mut apply_mc = false;
            let mut clear_mc = false;
            ui.horizontal(|ui| {
                ui.label(
                    RichText::new(format!(
                        "⚡ {} {}",
                        multi_cursors.len(),
                        lang.t("cursors (Ctrl+D)", "imleç (Ctrl+D)")
                    ))
                    .small()
                    .strong()
                    .color(accent),
                );
                let resp = ui.add(
                    egui::TextEdit::singleline(&mut replace_buf)
                        .desired_width(140.0)
                        .hint_text(lang.t("Replace all cursors...", "Tüm imleçleri değiştir...")),
                );
                if ui.small_button(lang.t("Apply", "Uygula")).clicked()
                    || (resp.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)))
                {
                    apply_mc = true;
                }
                if ui.small_button("×").clicked() {
                    clear_mc = true;
                }
            });
            if apply_mc {
                let (updated, _) = ide_editor::apply_multi_cursor_replace(
                    &tab.edit_cache,
                    &multi_cursors,
                    &replace_buf,
                );
                tab.edit_cache = updated;
                let delta = tab.commit_cache_to_buffer();
                action.text_edited = Some((tab.id, delta));
                multi_cursors.clear();
                replace_buf.clear();
            } else if clear_mc {
                multi_cursors.clear();
            }
            ui.ctx().data_mut(|d| {
                d.insert_temp(mc_mem_id, multi_cursors.clone());
                d.insert_temp(mc_replace_id, replace_buf);
            });
        }

        ScrollArea::both()
            .id_salt(("editor_code_scroll", pane_id, tab.id))
            .auto_shrink([false, false])
            .show(ui, |ui| {
                ui.horizontal_top(|ui| {
                    if show_line_numbers {
                        let digits = line_count.to_string().len().max(3);
                        let tab_path = tab.path.clone();
                        let row_h = ui.fonts(|f| f.row_height(&FontId::monospace(font_size)));
                        let gutter_w = ((digits + 3) as f32 * font_size * 0.62).max(46.0);
                        let gutter_h = (line_count as f32 * row_h).max(available_height.max(300.0));
                        let (gutter_rect, gutter_resp) = ui.allocate_exact_size(
                            egui::vec2(gutter_w, gutter_h),
                            egui::Sense::click(),
                        );
                        let g_painter = ui.painter_at(gutter_rect);
                        let fold_mem_id = egui::Id::new(("formix_editor_folds", tab.id));
                        let mut folded_starts: std::collections::HashSet<usize> = ui
                            .ctx()
                            .data(|d| d.get_temp(fold_mem_id))
                            .unwrap_or_default();

                        for i in 1..=line_count {
                            let line_1 = i as u32;
                            let y = gutter_rect.min.y + (i - 1) as f32 * row_h;
                            if y > gutter_rect.max.y {
                                break;
                            }
                            let inside_folded = fold_regions.iter().any(|r| {
                                folded_starts.contains(&r.start_line)
                                    && i > r.start_line + 1
                                    && i <= r.end_line + 1
                            });
                            if let Some(diff_kind) = git_gutter.get(&i) {
                                let bar_col = match diff_kind {
                                    GutterDiffKind::Added => Color32::from_rgb(52, 211, 153),
                                    GutterDiffKind::Modified => Color32::from_rgb(251, 191, 36),
                                    GutterDiffKind::Deleted => Color32::from_rgb(248, 113, 113),
                                };
                                g_painter.rect_filled(
                                    egui::Rect::from_min_size(
                                        Pos2::new(gutter_rect.min.x + 1.0, y + 1.0),
                                        egui::vec2(2.5, (row_h - 2.0).max(2.0)),
                                    ),
                                    0.0,
                                    bar_col,
                                );
                            }
                            if active_breakpoints.contains(&line_1) {
                                g_painter.circle_filled(
                                    Pos2::new(gutter_rect.min.x + 7.0, y + row_h * 0.5),
                                    4.5,
                                    err_color,
                                );
                            }
                            if paused_line == Some(line_1) {
                                g_painter.text(
                                    Pos2::new(gutter_rect.min.x + 14.0, y + row_h * 0.5),
                                    egui::Align2::LEFT_CENTER,
                                    "▶",
                                    FontId::monospace((font_size - 2.0).max(9.0)),
                                    warn_color,
                                );
                            }
                            let num_color = if inside_folded {
                                muted.linear_multiply(0.35)
                            } else {
                                muted
                            };
                            g_painter.text(
                                Pos2::new(gutter_rect.max.x - 12.0, y + row_h * 0.5),
                                egui::Align2::RIGHT_CENTER,
                                format!("{i:>digits$}"),
                                FontId::monospace(font_size),
                                num_color,
                            );
                            if let Some(region) =
                                fold_regions.iter().find(|r| r.start_line + 1 == i)
                            {
                                let is_folded = folded_starts.contains(&region.start_line);
                                let glyph = if is_folded { "▸" } else { "▾" };
                                let glyph_col = if is_folded {
                                    accent
                                } else {
                                    muted.linear_multiply(0.8)
                                };
                                g_painter.text(
                                    Pos2::new(gutter_rect.max.x - 3.0, y + row_h * 0.5),
                                    egui::Align2::RIGHT_CENTER,
                                    glyph,
                                    FontId::monospace((font_size - 2.0).max(9.0)),
                                    glyph_col,
                                );
                            }
                        }
                        if gutter_resp.clicked() {
                            if let Some(click_pos) = gutter_resp.interact_pointer_pos() {
                                let rel_y = (click_pos.y - gutter_rect.min.y).max(0.0);
                                let clicked_line_1 =
                                    ((rel_y / row_h).floor() as usize + 1).clamp(1, line_count);
                                let clicked_fold_col = click_pos.x >= gutter_rect.max.x - 16.0;
                                if clicked_fold_col {
                                    if let Some(region) = fold_regions
                                        .iter()
                                        .find(|r| r.start_line + 1 == clicked_line_1)
                                    {
                                        if !folded_starts.remove(&region.start_line) {
                                            folded_starts.insert(region.start_line);
                                        }
                                        ui.ctx().data_mut(|d| {
                                            d.insert_temp(fold_mem_id, folded_starts.clone());
                                        });
                                    }
                                } else if let Some(path) = tab_path {
                                    action.toggle_breakpoint = Some((path, clicked_line_1 as u32));
                                }
                            }
                        }
                        ui.separator();
                    }

                    let minimap_w = if show_minimap && ui.available_width() > 320.0 {
                        58.0
                    } else {
                        0.0
                    };
                    let editor_w = (ui.available_width()
                        - minimap_w
                        - if minimap_w > 0.0 { 6.0 } else { 0.0 })
                    .max(120.0);

                    let mut output = egui::TextEdit::multiline(&mut tab.edit_cache)
                        .id(editor_id)
                        .font(FontId::monospace(font_size))
                        .code_editor()
                        .lock_focus(true)
                        .desired_width(editor_w)
                        .min_size(egui::vec2(editor_w, available_height.max(300.0)))
                        .layouter(&mut layouter)
                        .show(ui);

                    if minimap_w > 0.0 {
                        let mm_h = available_height.max(300.0);
                        let (mm_rect, mm_resp) = ui
                            .allocate_exact_size(egui::vec2(minimap_w, mm_h), egui::Sense::click());
                        let mm_painter = ui.painter_at(mm_rect);
                        mm_painter.rect_filled(
                            mm_rect,
                            2.0,
                            Color32::from_rgba_unmultiplied(128, 138, 160, 14),
                        );
                        let max_preview = 240usize;
                        let step = (line_count / max_preview).max(1);
                        let mut row_i = 0usize;
                        for (idx, line) in tab.edit_cache.lines().enumerate() {
                            if idx % step != 0 {
                                continue;
                            }
                            let y = mm_rect.min.y + row_i as f32 * 2.2;
                            if y > mm_rect.max.y - 2.0 {
                                break;
                            }
                            let indent = line
                                .bytes()
                                .take_while(|b| *b == b' ' || *b == b'\t')
                                .count();
                            let trimmed_len = line.trim().len();
                            if trimmed_len > 0 {
                                let x0 = mm_rect.min.x + (indent as f32 * 0.45).min(18.0) + 3.0;
                                let bar_w = (trimmed_len as f32 * 0.65)
                                    .min(mm_rect.max.x - x0 - 3.0)
                                    .max(2.0);
                                let col = match git_gutter.get(&(idx + 1)) {
                                    Some(GutterDiffKind::Added) => Color32::from_rgb(52, 211, 153),
                                    Some(GutterDiffKind::Modified) => {
                                        Color32::from_rgb(251, 191, 36)
                                    }
                                    Some(GutterDiffKind::Deleted) => {
                                        Color32::from_rgb(248, 113, 113)
                                    }
                                    None => muted.linear_multiply(0.55),
                                };
                                mm_painter.rect_filled(
                                    egui::Rect::from_min_size(
                                        Pos2::new(x0, y),
                                        egui::vec2(bar_w, 1.4),
                                    ),
                                    0.0,
                                    col,
                                );
                            }
                            row_i += 1;
                        }
                        if mm_resp.secondary_clicked() {
                            show_minimap = false;
                            ui.ctx()
                                .data_mut(|d| d.insert_temp(minimap_mem_id, show_minimap));
                        } else if mm_resp.clicked() {
                            if let Some(pos) = mm_resp.interact_pointer_pos() {
                                let frac = ((pos.y - mm_rect.min.y) / mm_rect.height().max(1.0))
                                    .clamp(0.0, 1.0);
                                let target_line = ((frac * line_count as f32) as u32)
                                    .min(line_count.saturating_sub(1) as u32);
                                *pending_jump = Some(LspPosition {
                                    line: target_line,
                                    character: 0,
                                });
                            }
                        }
                    }

                    // Update cursor if a jump, completion insertion, or Find match selection occurred.
                    if let Some((start_char, end_char)) = find_select_range {
                        output.state.cursor.set_char_range(Some(CCursorRange::two(
                            CCursor::new(start_char),
                            CCursor::new(end_char),
                        )));
                        output.state.clone().store(ui.ctx(), output.response.id);
                    } else if let Some(new_char_idx) = cursor_to_apply {
                        let ccursor = CCursor::new(new_char_idx);
                        output
                            .state
                            .cursor
                            .set_char_range(Some(CCursorRange::one(ccursor)));
                        output.state.clone().store(ui.ctx(), output.response.id);
                        output.response.request_focus();
                    }

                    let current_cursor_char = output
                        .cursor_range
                        .map(|r| r.primary.ccursor.index)
                        .unwrap_or(completion_popup.cursor_char_idx);

                    if let Some(range) = output.cursor_range {
                        let caret_rect = output.galley.pos_from_cursor(&range.primary);
                        let screen_pos = output.galley_pos
                            + egui::vec2(caret_rect.min.x, caret_rect.max.y + 4.0);
                        completion_popup.anchor_pos = screen_pos;
                        completion_popup.cursor_char_idx = current_cursor_char;
                    }

                    if output.response.clicked() || output.response.gained_focus() {
                        action.focus_pane = true;
                    }

                    if output.response.changed() {
                        action.focus_pane = true;
                        if let Some((closed, new_cur)) =
                            auto_close_pair(&prev_edit_cache, &tab.edit_cache, current_cursor_char)
                        {
                            tab.edit_cache = closed;
                            let ccursor = CCursor::new(new_cur);
                            output
                                .state
                                .cursor
                                .set_char_range(Some(CCursorRange::one(ccursor)));
                            output.state.store(ui.ctx(), output.response.id);
                        }
                        let delta = tab.commit_cache_to_buffer();
                        action.text_edited = Some((tab.id, delta));

                        // Trigger completion automatically on `.`, `->`, `::`.
                        let byte_pos =
                            char_index_to_utf8_offset(&tab.edit_cache, current_cursor_char);
                        let before = &tab.edit_cache[..byte_pos];
                        if before.ends_with('.') || before.ends_with("->") || before.ends_with("::")
                        {
                            action.trigger_completion = Some(current_cursor_char);
                        } else if before
                            .chars()
                            .last()
                            .is_some_and(|c| c.is_whitespace() || matches!(c, ';' | ')' | '}'))
                        {
                            completion_popup.close();
                        }
                    }

                    if ctrl_space_pressed && output.response.has_focus() {
                        action.trigger_completion = Some(current_cursor_char);
                    }

                    // Show diagnostic tooltip when hovering over an underlined diagnostic range.
                    if !active_diagnostics.is_empty() && output.response.hovered() {
                        if let Some(pointer_pos) = ui.ctx().pointer_hover_pos() {
                            let local = pointer_pos - output.galley_pos;
                            let hovered_cursor = output.galley.cursor_from_pos(local);
                            let hover_byte = char_index_to_utf8_offset(
                                &tab.edit_cache,
                                hovered_cursor.ccursor.index,
                            );

                            let matching: Vec<&Diagnostic> = active_diagnostics
                                .iter()
                                .filter(|d| {
                                    let (s, e) = diagnostic_byte_span(&tab.edit_cache, d);
                                    hover_byte >= s && hover_byte <= e
                                })
                                .collect();

                            if !matching.is_empty() {
                                egui::show_tooltip_at_pointer(
                                    ui.ctx(),
                                    ui.layer_id(),
                                    egui::Id::new("lsp_diag_tooltip"),
                                    |ui| {
                                        ui.set_max_width(440.0);
                                        for diag in matching {
                                            let (badge, col) = match diag.severity {
                                                DiagnosticSeverity::Error => {
                                                    (lang.t("Error", "Hata"), err_color)
                                                }
                                                DiagnosticSeverity::Warning => {
                                                    (lang.t("Warning", "Uyarı"), warn_color)
                                                }
                                                DiagnosticSeverity::Information
                                                | DiagnosticSeverity::Hint => {
                                                    (lang.t("Info", "Bilgi"), info_color)
                                                }
                                            };
                                            ui.horizontal_wrapped(|ui| {
                                                ui.label(
                                                    RichText::new(format!("[{badge}]"))
                                                        .strong()
                                                        .color(col),
                                                );
                                                ui.label(&diag.message);
                                            });
                                        }
                                    },
                                );
                            }
                        }
                    }
                });
            });

        // Floating autocomplete popup (`egui::Area`) for focused pane only.
        if is_focused && completion_popup.visible && !completion_popup.items.is_empty() {
            let mut clicked_idx: Option<usize> = None;
            egui::Area::new(egui::Id::new("lsp_completion_popup"))
                .order(egui::Order::Foreground)
                .fixed_pos(completion_popup.anchor_pos)
                .show(ui.ctx(), |ui| {
                    egui::Frame::popup(ui.style()).show(ui, |ui| {
                        ui.set_min_width(240.0);
                        ui.set_max_width(420.0);
                        ScrollArea::vertical()
                            .id_salt("lsp_completion_scroll")
                            .max_height(210.0)
                            .show(ui, |ui| {
                                for (idx, item) in completion_popup.items.iter().enumerate() {
                                    let is_selected = idx == completion_popup.selected;
                                    let label_text = if let Some(detail) = &item.detail {
                                        format!("{}   —   {}", item.label, detail)
                                    } else {
                                        item.label.clone()
                                    };
                                    let resp = ui.selectable_label(
                                        is_selected,
                                        RichText::new(label_text)
                                            .font(FontId::monospace(font_size - 1.0)),
                                    );
                                    if resp.clicked() {
                                        clicked_idx = Some(idx);
                                    }
                                }
                            });
                    });
                });

            if let Some(idx) = clicked_idx {
                if let Some(item) = completion_popup.items.get(idx).cloned() {
                    let insert = item.insert_text.unwrap_or(item.label);
                    let _ = apply_completion_to_text(
                        &mut tab.edit_cache,
                        completion_popup.cursor_char_idx,
                        &insert,
                    );
                    let delta = tab.commit_cache_to_buffer();
                    action.text_edited = Some((tab.id, delta));
                }
                completion_popup.close();
            }
        }
    } else {
        let empty_resp = ui.centered_and_justified(|ui| {
            ui.vertical_centered(|ui| {
                ui.add_space(48.0);
                ui.heading(if pane_id == PaneId::Secondary {
                    lang.t("Right Pane (Split View)", "Sağ Bölme (Bölünmüş Ekran)")
                } else {
                    "Formix IDE"
                });
                ui.add_space(8.0);
                ui.label(
                    RichText::new(if pane_id == PaneId::Secondary {
                        lang.t(
                            "Select a file from Explorer or right-click a tab and choose 'Split Right'.",
                            "Gezginden bir dosya seçin veya bir sekmeye sağ tıklayıp 'Sağa Böl' deyin.",
                        )
                    } else {
                        lang.t(
                            "Open a file from the Explorer panel or create a new untitled tab.",
                            "Gezgin panelinden bir dosya açın veya yeni bir sekme oluşturun.",
                        )
                    })
                    .color(muted),
                );
                ui.add_space(12.0);
                if ui
                    .button(lang.t("New File (Ctrl+N)", "Yeni Dosya (Ctrl+N)"))
                    .clicked()
                {
                    action.focus_pane = true;
                    action.new_untitled = true;
                }
            });
        });
        if empty_resp.response.clicked() {
            action.focus_pane = true;
        }
    }

    action
}

/// Formats a file path as clickable breadcrumbs relative to `workspace_root`
/// (e.g. `Formix > crates > ide-ui > src > app.rs`).
pub fn format_breadcrumbs(path: Option<&Path>, workspace_root: &Path, lang: UiLanguage) -> String {
    let Some(path) = path else {
        return lang.t("Unsaved Buffer", "Kaydedilmemiş Tampon").to_string();
    };
    let root_name = workspace_root
        .file_name()
        .and_then(|s| s.to_str())
        .unwrap_or_else(|| lang.t("Workspace", "Çalışma Alanı"));
    if let Ok(rel) = path.strip_prefix(workspace_root) {
        let mut parts = vec![root_name.to_string()];
        for comp in rel.components() {
            let s = comp.as_os_str().to_string_lossy();
            if !s.is_empty() {
                parts.push(s.into_owned());
            }
        }
        return parts.join(" > ");
    }
    path.components()
        .map(|c| c.as_os_str().to_string_lossy().into_owned())
        .filter(|s| !s.is_empty() && s != "/" && s != "\\")
        .collect::<Vec<_>>()
        .join(" > ")
}

#[allow(clippy::too_many_arguments)]
fn build_highlighted_layout_job(
    text: &str,
    spans: &[HighlightSpan],
    diagnostics: &[Diagnostic],
    paused_line: Option<u32>,
    font_size: f32,
    syntax: &SyntaxPalette,
    err_color: Color32,
    warn_color: Color32,
    info_color: Color32,
) -> LayoutJob {
    let mut job = LayoutJob::default();
    let font_id = FontId::monospace(font_size);

    if text.is_empty() {
        return job;
    }

    let paused_byte_range = paused_line.and_then(|line_1| line_byte_range(text, line_1));
    let paused_bg = Color32::from_rgba_unmultiplied(235, 190, 64, 65);

    // Precompute diagnostic byte spans with severity colors.
    let diag_ranges: Vec<(usize, usize, Color32)> = diagnostics
        .iter()
        .map(|d| {
            let (s, e) = diagnostic_byte_span(text, d);
            let col = match d.severity {
                DiagnosticSeverity::Error => err_color,
                DiagnosticSeverity::Warning => warn_color,
                DiagnosticSeverity::Information | DiagnosticSeverity::Hint => info_color,
            };
            (s, e, col)
        })
        .collect();

    // Collect boundary cut points from highlight spans, diagnostics, and active paused line.
    let mut cuts = Vec::with_capacity(spans.len() * 2 + diag_ranges.len() * 2 + 4);
    cuts.push(0usize);
    cuts.push(text.len());

    if let Some((ps, pe)) = paused_byte_range {
        cuts.push(clamp_char_boundary(text, ps));
        cuts.push(clamp_char_boundary(text, pe));
    }

    for span in spans {
        let s = clamp_char_boundary(text, span.start_byte);
        let e = clamp_char_boundary(text, span.end_byte);
        if s < e {
            cuts.push(s);
            cuts.push(e);
        }
    }
    for &(s, e, _) in &diag_ranges {
        let s = clamp_char_boundary(text, s);
        let e = clamp_char_boundary(text, e);
        if s < e {
            cuts.push(s);
            cuts.push(e);
        }
    }
    cuts.sort_unstable();
    cuts.dedup();

    let mut span_cursor = 0usize;
    for pair in cuts.windows(2) {
        let start = pair[0];
        let end = pair[1];
        if start >= end {
            continue;
        }

        while span_cursor < spans.len() && spans[span_cursor].end_byte <= start {
            span_cursor += 1;
        }

        let token_kind = spans
            .get(span_cursor)
            .filter(|sp| sp.start_byte <= start && sp.end_byte >= end)
            .map(|sp| sp.token_kind)
            .unwrap_or(TokenKind::Plain);

        let underline = diag_ranges
            .iter()
            .find(|&&(ds, de, _)| ds <= start && de >= end)
            .map(|&(_, _, col)| Stroke::new(1.5_f32, col))
            .unwrap_or(Stroke::NONE);

        let background = paused_byte_range
            .filter(|&(ps, pe)| ps <= start && pe >= end)
            .map(|_| paused_bg)
            .unwrap_or(Color32::TRANSPARENT);

        let fg = token_color(token_kind, syntax);
        job.append(
            &text[start..end],
            0.0,
            TextFormat {
                font_id: font_id.clone(),
                color: fg,
                background,
                underline,
                ..Default::default()
            },
        );
    }

    job
}

fn line_byte_range(text: &str, line_1: u32) -> Option<(usize, usize)> {
    if line_1 == 0 {
        return None;
    }
    let target = (line_1 - 1) as usize;
    let mut cur_line = 0usize;
    let mut start = 0usize;
    for (idx, ch) in text.char_indices() {
        if ch == '\n' {
            if cur_line == target {
                return Some((start, idx));
            }
            cur_line += 1;
            start = idx + 1;
        }
    }
    if cur_line == target {
        Some((start, text.len()))
    } else {
        None
    }
}

fn diagnostic_byte_span(text: &str, diag: &Diagnostic) -> (usize, usize) {
    let start = clamp_char_boundary(text, lsp_to_utf8_offset(text, diag.range.start));
    let mut end = clamp_char_boundary(text, lsp_to_utf8_offset(text, diag.range.end));

    if end <= start && start < text.len() {
        // Expand zero-width diagnostic to the next token/character on the same line.
        let mut iter = text[start..].char_indices();
        if let Some((_, first_ch)) = iter.next() {
            if first_ch == '\n' {
                end = start;
            } else {
                end = start + first_ch.len_utf8();
                for (rel, ch) in iter {
                    if ch.is_alphanumeric() || ch == '_' {
                        end = start + rel + ch.len_utf8();
                    } else {
                        break;
                    }
                }
            }
        }
    }

    (start, end.max(start))
}

fn clamp_char_boundary(text: &str, byte_idx: usize) -> usize {
    let mut idx = byte_idx.min(text.len());
    while idx > 0 && !text.is_char_boundary(idx) {
        idx -= 1;
    }
    idx
}

fn apply_completion_to_text(text: &mut String, cursor_char_idx: usize, insert: &str) -> usize {
    let byte_pos = char_index_to_utf8_offset(text, cursor_char_idx);
    let prefix = &text[..byte_pos];

    // Replace any partially typed identifier immediately before the cursor.
    let mut replace_start = byte_pos;
    for (idx, ch) in prefix.char_indices().rev() {
        if ch.is_alphanumeric() || ch == '_' {
            replace_start = idx;
        } else {
            break;
        }
    }

    text.replace_range(replace_start..byte_pos, insert);
    utf8_offset_to_char_index(text, replace_start + insert.len())
}

fn token_color(kind: TokenKind, syntax: &SyntaxPalette) -> Color32 {
    let rgb = match kind {
        TokenKind::Plain => syntax.plain,
        TokenKind::Keyword => syntax.keyword,
        TokenKind::Type => syntax.type_name,
        TokenKind::Function => syntax.function,
        TokenKind::String => syntax.string,
        TokenKind::Number => syntax.number,
        TokenKind::Comment => syntax.comment,
        TokenKind::Operator => syntax.operator,
        TokenKind::Preprocessor => syntax.preprocessor,
        TokenKind::Punctuation => syntax.punctuation,
    };
    color32(rgb)
}

fn color32(rgb: [u8; 3]) -> Color32 {
    Color32::from_rgb(rgb[0], rgb[1], rgb[2])
}

#[cfg(test)]
mod find_tests {
    use super::*;

    #[test]
    fn finds_and_replaces_case_insensitive_and_regex() {
        let src = "Hello world, hello Rust, HELLO Formix!";
        let ci = find_matches(src, "hello", false, false).expect("ci find");
        assert_eq!(ci.len(), 3);

        let cs = find_matches(src, "hello", true, false).expect("cs find");
        assert_eq!(cs.len(), 1);
        assert_eq!(&src[cs[0].0..cs[0].1], "hello");

        let rx = find_matches(src, r"H\w+", true, true).expect("regex find");
        assert_eq!(rx.len(), 2);

        let (replaced, count) =
            replace_all_matches(src, "hello", "Hi", false, false).expect("replace all");
        assert_eq!(count, 3);
        assert_eq!(replaced, "Hi world, Hi Rust, Hi Formix!");
    }
}
