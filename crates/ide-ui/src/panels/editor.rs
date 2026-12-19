use egui::text::{CCursor, CCursorRange, LayoutJob};
use egui::{Color32, FontId, Pos2, RichText, ScrollArea, Stroke, TextFormat, Ui};
use ide_core::{ProfileRegistry, SyntaxPalette, ThemePalette};
use ide_editor::{HighlightSpan, TabId, TabManager, TextEditDelta, TokenKind};
use ide_lsp::{
    char_index_to_utf8_offset, lsp_to_utf8_offset, utf8_offset_to_char_index, CompletionItem,
    Diagnostic, DiagnosticSeverity, LspPosition,
};
use std::path::PathBuf;
use std::sync::Arc;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CenterMode {
    Code,
    Designer,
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
    pub save_active: bool,
    pub new_untitled: bool,
    pub close_tab: Option<TabId>,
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
    tabs: &mut TabManager,
    profiles: &ProfileRegistry,
    active_diagnostics: &[Diagnostic],
    active_breakpoints: &[u32],
    paused_line: Option<u32>,
    completion_popup: &mut CompletionPopupState,
    pending_jump: &mut Option<LspPosition>,
    center_mode: &mut CenterMode,
    show_line_numbers: bool,
    word_wrap: bool,
    font_size: f32,
    palette: &ThemePalette,
) -> EditorAction {
    let mut action = EditorAction::default();
    let muted = color32(palette.text_muted);
    let accent = color32(palette.accent);
    let dirty_color = color32(palette.dirty_indicator);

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
                            completion_popup.close();
                        }
                        if ui.small_button("×").on_hover_text("Close tab").clicked() {
                            action.close_tab = Some(tab.id);
                            completion_popup.close();
                        }
                        ui.separator();
                    }

                    if ui
                        .small_button("+")
                        .on_hover_text("New File (Ctrl+N)")
                        .clicked()
                    {
                        action.new_untitled = true;
                        completion_popup.close();
                    }
                });
            });

        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            ui.selectable_value(center_mode, CenterMode::Designer, "Designer");
            ui.selectable_value(center_mode, CenterMode::Code, "Code");
            ui.separator();

            let (can_save, can_undo, can_redo) = tabs
                .active_tab()
                .map(|t| {
                    (
                        t.path.is_some() && t.is_dirty(),
                        t.buffer.can_undo(),
                        t.buffer.can_redo(),
                    )
                })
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

    if *center_mode == CenterMode::Designer {
        return action;
    }

    if let Some(tab) = tabs.active_tab_mut() {
        let matched_profile = tab.path.as_deref().and_then(|p| profiles.find_for_path(p));

        ui.horizontal(|ui| {
            let path_label = tab
                .path
                .as_ref()
                .map(|p| p.display().to_string())
                .unwrap_or_else(|| "Unsaved buffer".to_string());
            ui.label(RichText::new(path_label).small().color(muted));

            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if let Some(profile) = matched_profile {
                    let grammar = profile.treesitter_grammar.as_deref().unwrap_or("plain");
                    ui.label(
                        RichText::new(format!(
                            "{} ({grammar}) | LSP: {} | Target: {}",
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

        // Intercept completion navigation keys BEFORE TextEdit processes them.
        let mut accept_completion_idx: Option<usize> = None;
        if completion_popup.visible && !completion_popup.items.is_empty() {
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

        let ctrl_space_pressed = ui.input_mut(|i| {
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
        let editor_id = ui.make_persistent_id(("formix_code_editor", tab.id));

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

        // Apply pending jump from Problems panel.
        if let Some(target_pos) = pending_jump.take() {
            let byte_off = lsp_to_utf8_offset(&tab.edit_cache, target_pos);
            cursor_to_apply = Some(utf8_offset_to_char_index(&tab.edit_cache, byte_off));
        }

        ScrollArea::both()
            .id_salt(("editor_code_scroll", tab.id))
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
                        for i in 1..=line_count {
                            let line_1 = i as u32;
                            let y = gutter_rect.min.y + (i - 1) as f32 * row_h;
                            if y > gutter_rect.max.y {
                                break;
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
                            g_painter.text(
                                Pos2::new(gutter_rect.max.x - 4.0, y + row_h * 0.5),
                                egui::Align2::RIGHT_CENTER,
                                format!("{i:>digits$}"),
                                FontId::monospace(font_size),
                                muted,
                            );
                        }
                        if gutter_resp.clicked() {
                            if let (Some(click_pos), Some(path)) =
                                (gutter_resp.interact_pointer_pos(), tab_path)
                            {
                                let rel_y = (click_pos.y - gutter_rect.min.y).max(0.0);
                                let clicked_line = ((rel_y / row_h).floor() as usize + 1)
                                    .clamp(1, line_count)
                                    as u32;
                                action.toggle_breakpoint = Some((path, clicked_line));
                            }
                        }
                        ui.separator();
                    }

                    let mut output = egui::TextEdit::multiline(&mut tab.edit_cache)
                        .id(editor_id)
                        .font(FontId::monospace(font_size))
                        .code_editor()
                        .lock_focus(true)
                        .desired_width(f32::INFINITY)
                        .min_size(egui::vec2(
                            ui.available_width(),
                            available_height.max(300.0),
                        ))
                        .layouter(&mut layouter)
                        .show(ui);

                    // Update cursor if a jump or completion insertion occurred.
                    if let Some(new_char_idx) = cursor_to_apply {
                        let ccursor = CCursor::new(new_char_idx);
                        output
                            .state
                            .cursor
                            .set_char_range(Some(CCursorRange::one(ccursor)));
                        output.state.store(ui.ctx(), output.response.id);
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

                    if output.response.changed() {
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
                                                DiagnosticSeverity::Error => ("Error", err_color),
                                                DiagnosticSeverity::Warning => {
                                                    ("Warning", warn_color)
                                                }
                                                DiagnosticSeverity::Information
                                                | DiagnosticSeverity::Hint => ("Info", info_color),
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

        // Floating autocomplete popup (`egui::Area`).
        if completion_popup.visible && !completion_popup.items.is_empty() {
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
        ui.centered_and_justified(|ui| {
            ui.vertical_centered(|ui| {
                ui.add_space(48.0);
                ui.heading("Formix IDE");
                ui.add_space(8.0);
                ui.label(
                    RichText::new(
                        "Open a file from the Explorer panel or create a new untitled tab.",
                    )
                    .color(muted),
                );
                ui.add_space(12.0);
                if ui.button("New File (Ctrl+N)").clicked() {
                    action.new_untitled = true;
                }
            });
        });
    }

    action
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
