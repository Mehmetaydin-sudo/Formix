use egui::{Color32, FontId, RichText, ScrollArea, Ui};
use ide_core::ThemePalette;
use ide_runner::TerminalBuffer;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BottomPanelTab {
    Terminal,
    BuildOutput,
}

#[derive(Debug, Default)]
pub struct TerminalAction {
    pub send_line: Option<String>,
    pub send_ctrl_c: bool,
    pub clear_output: bool,
    pub restart_shell: bool,
}

pub struct TerminalPanelState {
    pub active_tab: BottomPanelTab,
    pub command_input: String,
    pub command_history: Vec<String>,
    pub history_cursor: Option<usize>,
}

impl Default for TerminalPanelState {
    fn default() -> Self {
        Self {
            active_tab: BottomPanelTab::Terminal,
            command_input: String::new(),
            command_history: Vec::new(),
            history_cursor: None,
        }
    }
}

pub fn render_bottom_panel(
    ui: &mut Ui,
    state: &mut TerminalPanelState,
    buffer: &TerminalBuffer,
    shell_label: &str,
    terminal_running: bool,
    font_size: f32,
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

    ui.horizontal(|ui| {
        ui.selectable_value(&mut state.active_tab, BottomPanelTab::Terminal, "Terminal");
        ui.selectable_value(
            &mut state.active_tab,
            BottomPanelTab::BuildOutput,
            "Build Output",
        );

        ui.separator();
        ui.label(
            RichText::new(format!(
                "Shell: {shell_label} ({})",
                if terminal_running { "running" } else { "stopped" }
            ))
            .small()
            .color(accent),
        );

        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            if ui.small_button("Restart").clicked() {
                action.restart_shell = true;
            }
            if ui.small_button("Clear").clicked() {
                action.clear_output = true;
            }
            if ui
                .add_enabled(terminal_running, egui::Button::new("Ctrl+C").small())
                .clicked()
            {
                action.send_ctrl_c = true;
            }
        });
    });

    ui.separator();

    match state.active_tab {
        BottomPanelTab::Terminal => {
            let output_height = (ui.available_height() - 32.0).max(60.0);

            egui::Frame::NONE
                .fill(term_bg)
                .inner_margin(egui::Margin::same(6))
                .show(ui, |ui| {
                    ScrollArea::both()
                        .id_salt("terminal_output_scroll")
                        .max_height(output_height)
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
                ui.label(RichText::new(">").font(FontId::monospace(font_size)).color(accent));
                let resp = ui.add_enabled(
                    terminal_running,
                    egui::TextEdit::singleline(&mut state.command_input)
                        .font(FontId::monospace(font_size))
                        .desired_width(ui.available_width() - 60.0)
                        .hint_text("Type a shell command and press Enter..."),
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
                    .add_enabled(terminal_running, egui::Button::new("Send").small())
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
        BottomPanelTab::BuildOutput => {
            ui.label(
                RichText::new(
                    "One-click Build & Run output (gcc / g++ / cmake / dotnet) will appear here in Phase 2.",
                )
                .small()
                .italics()
                .color(muted),
            );
        }
    }

    action
}
