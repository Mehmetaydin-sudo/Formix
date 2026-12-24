use egui::{Color32, FontId, RichText, ScrollArea, Ui};
use ide_core::{ThemePalette, UiLanguage};
use ide_dap::{DapStatus, StackFrameInfo, VariableInfo};
use ide_lsp::{Diagnostic, DiagnosticSeverity, LspLocation, LspPosition};
use ide_runner::{OutputStreamKind, TerminalBuffer};
use std::path::PathBuf;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BottomPanelTab {
    Terminal,
    Output,
    Problems,
    References,
    Debug,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OutputLineStyle {
    Stdout,
    Stderr,
    Info,
    Success,
    Error,
}

#[derive(Debug, Clone)]
pub struct OutputLineEntry {
    pub style: OutputLineStyle,
    pub text: String,
}

#[derive(Debug, Default)]
pub struct TerminalAction {
    pub send_line: Option<String>,
    pub send_ctrl_c: bool,
    pub clear_terminal: bool,
    pub restart_shell: bool,
    pub new_terminal_tab: bool,
    pub switch_terminal_tab: Option<usize>,
    pub close_terminal_tab: Option<usize>,
    pub clear_output: bool,
    pub jump_to_output_link: Option<(PathBuf, u32)>,
    pub jump_to_problem: Option<(PathBuf, LspPosition)>,
    pub jump_to_stack_frame: Option<(PathBuf, u32)>,
    pub evaluate_watch: Option<String>,
}

pub struct TerminalPanelState {
    pub active_tab: BottomPanelTab,
    pub command_input: String,
    pub command_history: Vec<String>,
    pub history_cursor: Option<usize>,
    pub output_lines: Vec<OutputLineEntry>,
    pub watch_input: String,
    pub watch_expressions: Vec<(String, String)>,
}

impl Default for TerminalPanelState {
    fn default() -> Self {
        Self {
            active_tab: BottomPanelTab::Terminal,
            command_input: String::new(),
            command_history: Vec::new(),
            history_cursor: None,
            output_lines: Vec::new(),
            watch_input: String::new(),
            watch_expressions: Vec::new(),
        }
    }
}

impl TerminalPanelState {
    pub fn push_output(&mut self, stream: OutputStreamKind, text: String) {
        let style = match stream {
            OutputStreamKind::Stdout => OutputLineStyle::Stdout,
            OutputStreamKind::Stderr => OutputLineStyle::Stderr,
            OutputStreamKind::System => OutputLineStyle::Info,
        };
        self.push_styled_output(style, text);
    }

    pub fn push_styled_output(&mut self, style: OutputLineStyle, text: String) {
        if self.output_lines.len() >= 4000 {
            self.output_lines.drain(0..500);
        }
        self.output_lines.push(OutputLineEntry { style, text });
    }
}

#[allow(clippy::too_many_arguments)]
pub fn render_bottom_panel(
    ui: &mut Ui,
    state: &mut TerminalPanelState,
    buffer: &TerminalBuffer,
    terminal_tab_count: usize,
    active_terminal_tab: usize,
    diagnostics: &[Diagnostic],
    references: &[LspLocation],
    dap_status: &DapStatus,
    dap_locals: &[VariableInfo],
    dap_stack: &[StackFrameInfo],
    shell_label: &str,
    terminal_running: bool,
    runner_running: bool,
    font_size: f32,
    lang: UiLanguage,
    palette: &ThemePalette,
) -> TerminalAction {
    let mut action = TerminalAction::default();
    let muted = Color32::from_rgb(
        palette.text_muted[0],
        palette.text_muted[1],
        palette.text_muted[2],
    );
    let accent = Color32::from_rgb(palette.accent[0], palette.accent[1], palette.accent[2]);
    let term_bg = Color32::from_rgb(
        palette.terminal_background[0],
        palette.terminal_background[1],
        palette.terminal_background[2],
    );
    let text_primary = Color32::from_rgb(
        palette.text_primary[0],
        palette.text_primary[1],
        palette.text_primary[2],
    );
    let err_color = Color32::from_rgb(
        palette.error_color[0],
        palette.error_color[1],
        palette.error_color[2],
    );
    let warn_color = Color32::from_rgb(
        palette.warning_color[0],
        palette.warning_color[1],
        palette.warning_color[2],
    );
    let info_color = Color32::from_rgb(
        palette.info_color[0],
        palette.info_color[1],
        palette.info_color[2],
    );
    let ok_color = Color32::from_rgb(
        palette.success_color[0],
        palette.success_color[1],
        palette.success_color[2],
    );

    let problems_label = format!("{} ({})", lang.t("Problems", "Sorunlar"), diagnostics.len());
    let output_label = if runner_running {
        lang.t("Output (running...)", "Çıktı (çalışıyor...)")
            .to_string()
    } else {
        lang.t("Output", "Çıktı").to_string()
    };

    ui.horizontal(|ui| {
        ui.selectable_value(
            &mut state.active_tab,
            BottomPanelTab::Terminal,
            lang.t("Terminal", "Uçbirim"),
        );
        ui.selectable_value(&mut state.active_tab, BottomPanelTab::Output, output_label);
        ui.selectable_value(
            &mut state.active_tab,
            BottomPanelTab::Problems,
            problems_label,
        );
        if !references.is_empty() || state.active_tab == BottomPanelTab::References {
            ui.selectable_value(
                &mut state.active_tab,
                BottomPanelTab::References,
                format!(
                    "{} ({})",
                    lang.t("References", "Referanslar"),
                    references.len()
                ),
            );
        }
        ui.selectable_value(
            &mut state.active_tab,
            BottomPanelTab::Debug,
            lang.t("Debug", "Hata Ayıkla"),
        );

        ui.separator();
        if state.active_tab == BottomPanelTab::Terminal {
            for idx in 0..terminal_tab_count.max(1) {
                let selected = idx == active_terminal_tab;
                if ui
                    .selectable_label(selected, format!("T{}", idx + 1))
                    .clicked()
                {
                    action.switch_terminal_tab = Some(idx);
                }
            }
            if ui
                .small_button("+")
                .on_hover_text(lang.t("New Terminal Tab", "Yeni Terminal Sekmesi"))
                .clicked()
            {
                action.new_terminal_tab = true;
            }
            if terminal_tab_count > 1
                && ui
                    .small_button("×")
                    .on_hover_text(lang.t("Close Terminal Tab", "Terminal Sekmesini Kapat"))
                    .clicked()
            {
                action.close_terminal_tab = Some(active_terminal_tab);
            }
            ui.label(
                RichText::new(format!(
                    "{}: {shell_label} ({})",
                    lang.t("Shell", "Kabuk"),
                    if terminal_running {
                        lang.t("running", "çalışıyor")
                    } else {
                        lang.t("stopped", "durdu")
                    }
                ))
                .small()
                .color(accent),
            );
        }

        ui.with_layout(
            egui::Layout::right_to_left(egui::Align::Center),
            |ui| match state.active_tab {
                BottomPanelTab::Terminal => {
                    if ui
                        .small_button(lang.t("Restart", "Yeniden Başlat"))
                        .clicked()
                    {
                        action.restart_shell = true;
                    }
                    if ui.small_button(lang.t("Clear", "Temizle")).clicked() {
                        action.clear_terminal = true;
                    }
                    if ui
                        .add_enabled(terminal_running, egui::Button::new("Ctrl+C").small())
                        .clicked()
                    {
                        action.send_ctrl_c = true;
                    }
                }
                BottomPanelTab::Output => {
                    if ui.small_button(lang.t("Clear", "Temizle")).clicked() {
                        action.clear_output = true;
                    }
                }
                BottomPanelTab::Problems | BottomPanelTab::References | BottomPanelTab::Debug => {}
            },
        );
    });

    ui.separator();

    match state.active_tab {
        BottomPanelTab::Terminal => {
            // Reserve height for frame margins (12px) + spacing (4px) + command input row (26px) + slack
            // so the ScrollArea never causes the resizable bottom panel to grow frame-by-frame.
            let scroll_height = (ui.available_height() - 52.0).max(40.0);

            egui::Frame::NONE
                .fill(term_bg)
                .inner_margin(egui::Margin::same(6))
                .show(ui, |ui| {
                    ScrollArea::both()
                        .id_salt("terminal_output_scroll")
                        .min_scrolled_height(scroll_height)
                        .max_height(scroll_height)
                        .auto_shrink([false, false])
                        .stick_to_bottom(true)
                        .show(ui, |ui| {
                            let content = buffer.as_text();
                            ui.add(
                                egui::Label::new(
                                    RichText::new(content)
                                        .font(FontId::monospace(font_size))
                                        .color(text_primary),
                                )
                                .selectable(true),
                            );
                        });
                });

            ui.add_space(4.0);

            ui.horizontal(|ui| {
                ui.label(
                    RichText::new(">")
                        .font(FontId::monospace(font_size))
                        .color(accent),
                );
                let resp = ui.add_enabled(
                    terminal_running,
                    egui::TextEdit::singleline(&mut state.command_input)
                        .font(FontId::monospace(font_size))
                        .desired_width(ui.available_width() - 68.0)
                        .hint_text(lang.t(
                            "Type a shell command and press Enter...",
                            "Bir kabuk komutu yazıp Enter'a basın...",
                        )),
                );

                // Navigate command history with Up/Down when input is focused.
                if resp.has_focus() && !state.command_history.is_empty() {
                    if ui.input(|i| i.key_pressed(egui::Key::ArrowUp)) {
                        let next_idx = match state.history_cursor {
                            None => state.command_history.len() - 1,
                            Some(0) => 0,
                            Some(idx) => idx - 1,
                        };
                        state.history_cursor = Some(next_idx);
                        state.command_input = state.command_history[next_idx].clone();
                    } else if ui.input(|i| i.key_pressed(egui::Key::ArrowDown)) {
                        if let Some(idx) = state.history_cursor {
                            if idx + 1 < state.command_history.len() {
                                state.history_cursor = Some(idx + 1);
                                state.command_input = state.command_history[idx + 1].clone();
                            } else {
                                state.history_cursor = None;
                                state.command_input.clear();
                            }
                        }
                    }
                }

                let enter_pressed =
                    resp.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
                let send_clicked = ui
                    .add_enabled(
                        terminal_running,
                        egui::Button::new(lang.t("Send", "Gönder")).small(),
                    )
                    .clicked();

                if enter_pressed || send_clicked {
                    let cmd = state.command_input.clone();
                    if !cmd.trim().is_empty() {
                        state.command_history.push(cmd.clone());
                    }
                    state.history_cursor = None;
                    state.command_input.clear();
                    action.send_line = Some(cmd);
                    resp.request_focus();
                }
            });
        }
        BottomPanelTab::Output => {
            let scroll_height = (ui.available_height() - 20.0).max(40.0);
            egui::Frame::NONE
                .fill(term_bg)
                .inner_margin(egui::Margin::same(6))
                .show(ui, |ui| {
                    ScrollArea::both()
                        .id_salt("build_output_scroll")
                        .min_scrolled_height(scroll_height)
                        .max_height(scroll_height)
                        .auto_shrink([false, false])
                        .stick_to_bottom(true)
                        .show(ui, |ui| {
                            if state.output_lines.is_empty() {
                                ui.label(
                                    RichText::new(lang.t(
                                        "Live build and program output from Build (F7) or Run (F5) appears here.",
                                        "Derle (F7) veya Çalıştır (F5) ile canlı derleme ve program çıktıları burada görünür.",
                                    ))
                                    .small()
                                    .italics()
                                    .color(muted),
                                );
                            } else {
                                for entry in &state.output_lines {
                                    let col = match entry.style {
                                        OutputLineStyle::Stdout => text_primary,
                                        OutputLineStyle::Stderr => warn_color,
                                        OutputLineStyle::Info => info_color,
                                        OutputLineStyle::Success => ok_color,
                                        OutputLineStyle::Error => err_color,
                                    };
                                    if let Some(link) = crate::app_v15::parse_clickable_output_link(
                                        &entry.text,
                                        std::path::Path::new(""),
                                    ) {
                                        if ui
                                            .add(
                                                egui::Label::new(
                                                    RichText::new(&entry.text)
                                                        .font(FontId::monospace(font_size))
                                                        .underline()
                                                        .color(col),
                                                )
                                                .sense(egui::Sense::click()),
                                            )
                                            .on_hover_text(lang.t(
                                                "Click to jump to file & line",
                                                "Dosya ve satıra gitmek için tıklayın",
                                            ))
                                            .clicked()
                                        {
                                            action.jump_to_output_link = Some(link);
                                        }
                                    } else {
                                        ui.add(
                                            egui::Label::new(
                                                RichText::new(&entry.text)
                                                    .font(FontId::monospace(font_size))
                                                    .color(col),
                                            )
                                            .selectable(true),
                                        );
                                    }
                                }
                            }
                        });
                });
        }
        BottomPanelTab::Problems => {
            let scroll_height = (ui.available_height() - 8.0).max(40.0);
            ScrollArea::vertical()
                .id_salt("problems_list_scroll")
                .max_height(scroll_height)
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    if diagnostics.is_empty() {
                        ui.label(
                            RichText::new(lang.t(
                                "No LSP errors or warnings.",
                                "Herhangi bir LSP hatası veya uyarısı yok.",
                            ))
                            .small()
                            .italics()
                            .color(muted),
                        );
                    } else {
                        for diag in diagnostics {
                            let (badge, col) = match diag.severity {
                                DiagnosticSeverity::Error => ("ERR", err_color),
                                DiagnosticSeverity::Warning => ("WRN", warn_color),
                                DiagnosticSeverity::Information | DiagnosticSeverity::Hint => {
                                    ("INF", info_color)
                                }
                            };
                            let file_name = diag
                                .file
                                .file_name()
                                .and_then(|n| n.to_str())
                                .unwrap_or("file");
                            let line_1 = diag.range.start.line + 1;
                            let col_1 = diag.range.start.character + 1;

                            let row_text = format!(
                                "[{badge}] {file_name}:{line_1}:{col_1}  —  {}",
                                diag.message
                            );
                            if ui
                                .selectable_label(false, RichText::new(row_text).color(col))
                                .clicked()
                            {
                                action.jump_to_problem =
                                    Some((diag.file.clone(), diag.range.start));
                            }
                        }
                    }
                });
        }
        BottomPanelTab::References => {
            let scroll_height = (ui.available_height() - 12.0).max(40.0);
            ScrollArea::vertical()
                .id_salt("lsp_references_scroll")
                .max_height(scroll_height)
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    if references.is_empty() {
                        ui.label(
                            RichText::new(lang.t(
                                "Press Shift+F12 on a symbol to find all references.",
                                "Tüm referansları bulmak için bir sembol üzerinde Shift+F12'ye basın.",
                            ))
                            .small()
                            .italics()
                            .color(muted),
                        );
                    } else {
                        for loc in references {
                            let fname = loc
                                .file
                                .file_name()
                                .and_then(|n| n.to_str())
                                .unwrap_or("file");
                            let line_1 = loc.range.start.line + 1;
                            let col_1 = loc.range.start.character + 1;
                            if ui
                                .selectable_label(
                                    false,
                                    RichText::new(format!("{fname}:{line_1}:{col_1}"))
                                        .monospace()
                                        .small()
                                        .color(accent),
                                )
                                .clicked()
                            {
                                action.jump_to_problem = Some((loc.file.clone(), loc.range.start));
                            }
                        }
                    }
                });
        }
        BottomPanelTab::Debug => {
            let scroll_height = (ui.available_height() - 10.0).max(50.0);
            let status_text = match dap_status {
                DapStatus::Idle => lang
                    .t(
                        "Ready (Press Ctrl+F5 or use the toolbar to start debugging)",
                        "Hazır (Hata ayıklama başlatmak için Ctrl+F5 veya araç çubuğunu kullanın)",
                    )
                    .to_string(),
                DapStatus::Starting(cmd) => {
                    format!("{}: {cmd}...", lang.t("Starting", "Başlatılıyor"))
                }
                DapStatus::Running => lang
                    .t(
                        "Running (Waiting for breakpoint...)",
                        "Çalışıyor (Kesme noktası bekleniyor...)",
                    )
                    .to_string(),
                DapStatus::Paused { line, .. } => {
                    format!(
                        "{} — {} {line}",
                        lang.t("Paused", "Duraklatıldı"),
                        lang.t("Line", "Satır")
                    )
                }
                DapStatus::Unavailable(msg) => format!("[!] {msg}"),
                DapStatus::Terminated => lang
                    .t("Debug session ended.", "Hata ayıklama oturumu sonlandı.")
                    .to_string(),
            };
            let status_col = match dap_status {
                DapStatus::Unavailable(_) | DapStatus::Paused { .. } => warn_color,
                DapStatus::Running => ok_color,
                _ => muted,
            };
            ui.label(RichText::new(status_text).small().color(status_col));
            ui.separator();

            ui.columns(3, |cols| {
                cols[0].label(
                    RichText::new(lang.t("Locals", "Yerel Değişkenler"))
                        .strong()
                        .small(),
                );
                ScrollArea::vertical()
                    .id_salt("dap_locals_scroll")
                    .max_height((scroll_height - 26.0).max(40.0))
                    .auto_shrink([false, false])
                    .show(&mut cols[0], |ui| {
                        if dap_locals.is_empty() {
                            ui.label(
                                RichText::new(lang.t(
                                    "Local variables appear here when execution is paused.",
                                    "Duraklatıldığında yerel değişkenler burada görünür.",
                                ))
                                .small()
                                .italics()
                                .color(muted),
                            );
                        } else {
                            egui::Grid::new("dap_locals_grid")
                                .num_columns(3)
                                .spacing([12.0, 3.0])
                                .show(ui, |ui| {
                                    for var in dap_locals {
                                        ui.label(
                                            RichText::new(&var.name)
                                                .font(FontId::monospace(font_size - 1.0))
                                                .color(accent),
                                        );
                                        ui.label(
                                            RichText::new(var.var_type.as_deref().unwrap_or(""))
                                                .font(FontId::monospace(font_size - 1.0))
                                                .color(muted),
                                        );
                                        ui.label(
                                            RichText::new(&var.value)
                                                .font(FontId::monospace(font_size - 1.0))
                                                .color(text_primary),
                                        );
                                        ui.end_row();
                                    }
                                });
                        }
                    });

                cols[1].label(
                    RichText::new(lang.t("Call Stack", "Çağrı Yığını"))
                        .strong()
                        .small(),
                );
                ScrollArea::vertical()
                    .id_salt("dap_stack_scroll")
                    .max_height((scroll_height - 26.0).max(40.0))
                    .auto_shrink([false, false])
                    .show(&mut cols[1], |ui| {
                        if dap_stack.is_empty() {
                            ui.label(
                                RichText::new(lang.t("Call stack is empty.", "Çağrı yığını boş."))
                                    .small()
                                    .italics()
                                    .color(muted),
                            );
                        } else {
                            for frame in dap_stack {
                                let loc = frame
                                    .file
                                    .as_ref()
                                    .and_then(|p| p.file_name())
                                    .and_then(|n| n.to_str())
                                    .unwrap_or("<unknown>");
                                let row = format!("{}  ({}:{})", frame.name, loc, frame.line);
                                if ui
                                    .selectable_label(
                                        false,
                                        RichText::new(row).font(FontId::monospace(font_size - 1.0)),
                                    )
                                    .clicked()
                                {
                                    if let Some(path) = &frame.file {
                                        action.jump_to_stack_frame =
                                            Some((path.clone(), frame.line));
                                    }
                                }
                            }
                        }
                    });

                cols[2].label(
                    RichText::new(lang.t("Watch Expressions", "İzleme İfadeleri"))
                        .strong()
                        .small(),
                );
                cols[2].horizontal(|ui| {
                    let resp = ui.add(
                        egui::TextEdit::singleline(&mut state.watch_input)
                            .desired_width(110.0)
                            .hint_text("expr..."),
                    );
                    if ui.small_button("+").clicked()
                        || (resp.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)))
                    {
                        let expr = state.watch_input.trim().to_string();
                        if !expr.is_empty() {
                            if !state.watch_expressions.iter().any(|(e, _)| e == &expr) {
                                state
                                    .watch_expressions
                                    .push((expr.clone(), "...".to_string()));
                            }
                            action.evaluate_watch = Some(expr);
                            state.watch_input.clear();
                        }
                    }
                });
                ScrollArea::vertical()
                    .id_salt("dap_watch_scroll")
                    .max_height((scroll_height - 52.0).max(32.0))
                    .auto_shrink([false, false])
                    .show(&mut cols[2], |ui| {
                        let mut remove_idx = None;
                        for (idx, (expr, val)) in state.watch_expressions.iter().enumerate() {
                            ui.horizontal(|ui| {
                                ui.label(
                                    RichText::new(format!("{expr} = {val}"))
                                        .monospace()
                                        .small()
                                        .color(accent),
                                );
                                if ui.small_button("×").clicked() {
                                    remove_idx = Some(idx);
                                }
                            });
                        }
                        if let Some(idx) = remove_idx {
                            state.watch_expressions.remove(idx);
                        }
                    });
            });
        }
    }

    action
}
