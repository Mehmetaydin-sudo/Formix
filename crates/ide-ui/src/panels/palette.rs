use egui::{Align, Color32, FontId, Key, Layout, Modifiers, Pos2, RichText, ScrollArea};
use ide_core::ThemePalette;
use ide_fs::{fuzzy_score, IndexedFile};
use std::path::PathBuf;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CommandId {
    NewProject,
    NewFile,
    NewForm,
    QuickOpen,
    SearchWorkspace,
    SaveActive,
    Build,
    Run,
    Stop,
    StartDebug,
    GenerateCode,
    ToggleDesignerCode,
    ToggleSplitView,
    ToggleTerminal,
    ToggleInspector,
    ShowProblems,
    ToggleTheme,
    OpenSettings,
    ShowGit,
    CheckUpdates,
    RefreshWorkspace,
}

pub struct PaletteCommand {
    pub id: CommandId,
    pub label: &'static str,
    pub shortcut: &'static str,
}

pub const ALL_COMMANDS: &[PaletteCommand] = &[
    PaletteCommand {
        id: CommandId::NewProject,
        label: "Yeni Proje Oluştur (New Project)",
        shortcut: "",
    },
    PaletteCommand {
        id: CommandId::NewFile,
        label: "Yeni Dosya Oluştur (New File)",
        shortcut: "Ctrl+N",
    },
    PaletteCommand {
        id: CommandId::NewForm,
        label: "Yeni Görsel Form (.uidesign.json)",
        shortcut: "",
    },
    PaletteCommand {
        id: CommandId::QuickOpen,
        label: "Hızlı Dosya Aç (Quick Open)",
        shortcut: "Ctrl+P",
    },
    PaletteCommand {
        id: CommandId::SearchWorkspace,
        label: "Proje Geneli Metin Arama (Search)",
        shortcut: "Ctrl+Shift+F",
    },
    PaletteCommand {
        id: CommandId::SaveActive,
        label: "Aktif Dosyayı / Formu Kaydet (Save)",
        shortcut: "Ctrl+S",
    },
    PaletteCommand {
        id: CommandId::Build,
        label: "Derle (Build)",
        shortcut: "F7",
    },
    PaletteCommand {
        id: CommandId::Run,
        label: "Çalıştır (Run)",
        shortcut: "F5",
    },
    PaletteCommand {
        id: CommandId::StartDebug,
        label: "Debug Başlat (DAP Debugger)",
        shortcut: "Ctrl+F5",
    },
    PaletteCommand {
        id: CommandId::Stop,
        label: "Çalışan Süreci / Debug'ı Durdur (Stop)",
        shortcut: "Shift+F5",
    },
    PaletteCommand {
        id: CommandId::GenerateCode,
        label: "Kod Üret (Designer -> C# / C++ / Python)",
        shortcut: "",
    },
    PaletteCommand {
        id: CommandId::ToggleDesignerCode,
        label: "Tasarım / Kaynak Kod Geçişi",
        shortcut: "",
    },
    PaletteCommand {
        id: CommandId::ToggleSplitView,
        label: "Bölünmüş Ekranı Aç / Kapat (Split View)",
        shortcut: "Ctrl+\\",
    },
    PaletteCommand {
        id: CommandId::ToggleTerminal,
        label: "Alt Paneli (Terminal) Aç / Kapat",
        shortcut: "",
    },
    PaletteCommand {
        id: CommandId::ToggleInspector,
        label: "Özellikler Panelini (Inspector) Aç / Kapat",
        shortcut: "",
    },
    PaletteCommand {
        id: CommandId::ShowProblems,
        label: "Sorunlar (Problems) Panelini Göster",
        shortcut: "",
    },
    PaletteCommand {
        id: CommandId::ToggleTheme,
        label: "Temayı Değiştir (Koyu / Açık / Yüksek Kontrast)",
        shortcut: "",
    },
    PaletteCommand {
        id: CommandId::OpenSettings,
        label: "Ayarlar (Settings)",
        shortcut: "Ctrl+,",
    },
    PaletteCommand {
        id: CommandId::ShowGit,
        label: "Git (Kaynak Kontrolü) Panelini Aç",
        shortcut: "",
    },
    PaletteCommand {
        id: CommandId::CheckUpdates,
        label: "Güncellemeleri Kontrol Et (Check for Updates)",
        shortcut: "",
    },
    PaletteCommand {
        id: CommandId::RefreshWorkspace,
        label: "Çalışma Alanını Yenile (Refresh)",
        shortcut: "",
    },
];

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum PaletteMode {
    #[default]
    Closed,
    Commands,
    QuickOpen,
}

#[derive(Debug, Default)]
pub struct PaletteState {
    pub mode: PaletteMode,
    pub query: String,
    pub selected: usize,
    pub just_opened: bool,
}

impl PaletteState {
    pub fn open_commands(&mut self) {
        self.mode = PaletteMode::Commands;
        self.query.clear();
        self.selected = 0;
        self.just_opened = true;
    }

    pub fn open_quick_open(&mut self) {
        self.mode = PaletteMode::QuickOpen;
        self.query.clear();
        self.selected = 0;
        self.just_opened = true;
    }

    pub fn close(&mut self) {
        self.mode = PaletteMode::Closed;
        self.query.clear();
        self.selected = 0;
    }

    pub fn is_open(&self) -> bool {
        self.mode != PaletteMode::Closed
    }
}

#[derive(Debug, Default)]
pub struct PaletteAction {
    pub run_command: Option<CommandId>,
    pub open_file: Option<PathBuf>,
}

pub fn render_palette_overlay(
    ctx: &egui::Context,
    state: &mut PaletteState,
    indexed_files: &[IndexedFile],
    palette: &ThemePalette,
) -> PaletteAction {
    let mut action = PaletteAction::default();
    if !state.is_open() {
        return action;
    }

    let muted = Color32::from_rgb(
        palette.text_muted[0],
        palette.text_muted[1],
        palette.text_muted[2],
    );
    let accent = Color32::from_rgb(palette.accent[0], palette.accent[1], palette.accent[2]);

    // Filter items according to mode.
    let mut matched_commands: Vec<(i32, &PaletteCommand)> = Vec::new();
    let mut matched_files: Vec<(i32, &IndexedFile)> = Vec::new();

    match state.mode {
        PaletteMode::Commands => {
            for cmd in ALL_COMMANDS {
                if let Some(score) = fuzzy_score(&state.query, cmd.label) {
                    matched_commands.push((score, cmd));
                }
            }
            if !state.query.trim().is_empty() {
                matched_commands.sort_by_key(|a| std::cmp::Reverse(a.0));
            }
        }
        PaletteMode::QuickOpen => {
            for file in indexed_files {
                if let Some(score) = fuzzy_score(&state.query, &file.relative) {
                    matched_files.push((score, file));
                }
            }
            matched_files.sort_by_key(|a| std::cmp::Reverse(a.0));
            matched_files.truncate(60);
        }
        PaletteMode::Closed => return action,
    }

    let total_len = match state.mode {
        PaletteMode::Commands => matched_commands.len(),
        PaletteMode::QuickOpen => matched_files.len(),
        PaletteMode::Closed => 0,
    };

    if total_len == 0 {
        state.selected = 0;
    } else if state.selected >= total_len {
        state.selected = total_len - 1;
    }

    // Intercept Escape / Up / Down / Enter cleanly before TextEdit consumes them.
    let mut submit = false;
    ctx.input_mut(|i| {
        if i.consume_key(Modifiers::NONE, Key::Escape) {
            state.close();
        } else if total_len > 0 && i.consume_key(Modifiers::NONE, Key::ArrowDown) {
            state.selected = (state.selected + 1) % total_len;
        } else if total_len > 0 && i.consume_key(Modifiers::NONE, Key::ArrowUp) {
            if state.selected == 0 {
                state.selected = total_len - 1;
            } else {
                state.selected -= 1;
            }
        } else if i.consume_key(Modifiers::NONE, Key::Enter) {
            submit = true;
        }
    });

    if !state.is_open() {
        return action;
    }

    let screen = ctx.screen_rect();
    let width = 540.0_f32.min(screen.width() - 40.0);
    let pos = Pos2::new((screen.width() - width) * 0.5, 46.0);

    let (title, hint) = match state.mode {
        PaletteMode::Commands => ("Komut Paleti (Ctrl+Shift+P)", "Komut ara..."),
        PaletteMode::QuickOpen => ("Hızlı Dosya Aç (Ctrl+P)", "Dosya adı yazın..."),
        PaletteMode::Closed => ("", ""),
    };

    egui::Area::new(egui::Id::new("formix_command_palette"))
        .order(egui::Order::Foreground)
        .fixed_pos(pos)
        .show(ctx, |ui| {
            egui::Frame::popup(ui.style())
                .inner_margin(egui::Margin::same(10))
                .show(ui, |ui| {
                    ui.set_width(width);
                    ui.horizontal(|ui| {
                        ui.label(RichText::new(title).strong().small().color(accent));
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            if ui.small_button("×").clicked() {
                                state.close();
                            }
                        });
                    });
                    ui.add_space(4.0);

                    let resp = ui.add(
                        egui::TextEdit::singleline(&mut state.query)
                            .desired_width(f32::INFINITY)
                            .font(FontId::proportional(14.0))
                            .hint_text(hint),
                    );
                    if state.just_opened {
                        resp.request_focus();
                        state.just_opened = false;
                    }
                    if resp.changed() {
                        state.selected = 0;
                    }

                    ui.separator();

                    ScrollArea::vertical()
                        .id_salt("palette_results_scroll")
                        .max_height(310.0)
                        .auto_shrink([false, true])
                        .show(ui, |ui| match state.mode {
                            PaletteMode::Commands => {
                                if matched_commands.is_empty() {
                                    ui.label(
                                        RichText::new("Eşleşen komut bulunamadı.")
                                            .small()
                                            .italics()
                                            .color(muted),
                                    );
                                } else {
                                    for (idx, (_, cmd)) in matched_commands.iter().enumerate() {
                                        let is_sel = idx == state.selected;
                                        ui.horizontal(|ui| {
                                            if ui.selectable_label(is_sel, cmd.label).clicked() {
                                                action.run_command = Some(cmd.id);
                                                state.close();
                                            }
                                            if !cmd.shortcut.is_empty() {
                                                ui.with_layout(
                                                    Layout::right_to_left(Align::Center),
                                                    |ui| {
                                                        ui.label(
                                                            RichText::new(cmd.shortcut)
                                                                .font(FontId::monospace(11.0))
                                                                .color(muted),
                                                        );
                                                    },
                                                );
                                            }
                                        });
                                    }
                                }
                            }
                            PaletteMode::QuickOpen => {
                                if matched_files.is_empty() {
                                    ui.label(
                                        RichText::new("Eşleşen dosya bulunamadı.")
                                            .small()
                                            .italics()
                                            .color(muted),
                                    );
                                } else {
                                    for (idx, (_, file)) in matched_files.iter().enumerate() {
                                        let is_sel = idx == state.selected;
                                        if ui
                                            .selectable_label(
                                                is_sel,
                                                RichText::new(&file.relative)
                                                    .font(FontId::monospace(12.5)),
                                            )
                                            .clicked()
                                        {
                                            action.open_file = Some(file.path.clone());
                                            state.close();
                                        }
                                    }
                                }
                            }
                            PaletteMode::Closed => {}
                        });
                });
        });

    if submit && total_len > 0 {
        match state.mode {
            PaletteMode::Commands => {
                if let Some((_, cmd)) = matched_commands.get(state.selected) {
                    action.run_command = Some(cmd.id);
                    state.close();
                }
            }
            PaletteMode::QuickOpen => {
                if let Some((_, file)) = matched_files.get(state.selected) {
                    action.open_file = Some(file.path.clone());
                    state.close();
                }
            }
            PaletteMode::Closed => {}
        }
    }

    action
}
