use egui::{Align, Color32, FontId, Key, Layout, Modifiers, Pos2, RichText, ScrollArea};
use ide_core::{ThemePalette, UiLanguage};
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
    RunTests,
    Stop,
    StartDebug,
    GenerateCode,
    AuditFormDesign,
    SyncLinkedComponents,
    ImportUiMarkup,
    AiCodeAssist,
    ToolchainDoctor,
    ToggleDesignerCode,
    ToggleSplitView,
    ToggleTerminal,
    ToggleInspector,
    ShowProblems,
    ToggleTheme,
    ToggleLanguage,
    OpenSettings,
    ShowGit,
    CheckUpdates,
    RefreshWorkspace,
    GoToLine,
    GoToSymbol,
    ToggleComment,
    ToggleZenMode,
    OpenFlowGraph,
    GroupWidgets,
    UngroupWidgets,
}

pub struct PaletteCommand {
    pub id: CommandId,
    pub label_en: &'static str,
    pub label_tr: &'static str,
    pub shortcut: &'static str,
}

impl PaletteCommand {
    pub const fn label(&self, lang: UiLanguage) -> &'static str {
        lang.t(self.label_en, self.label_tr)
    }
}

pub const ALL_COMMANDS: &[PaletteCommand] = &[
    PaletteCommand {
        id: CommandId::NewProject,
        label_en: "New Project",
        label_tr: "Yeni Proje Oluştur",
        shortcut: "",
    },
    PaletteCommand {
        id: CommandId::NewFile,
        label_en: "New File",
        label_tr: "Yeni Dosya Oluştur",
        shortcut: "Ctrl+N",
    },
    PaletteCommand {
        id: CommandId::NewForm,
        label_en: "New Visual Form (.uidesign.json)",
        label_tr: "Yeni Görsel Form (.uidesign.json)",
        shortcut: "",
    },
    PaletteCommand {
        id: CommandId::QuickOpen,
        label_en: "Quick Open File",
        label_tr: "Hızlı Dosya Aç",
        shortcut: "Ctrl+P",
    },
    PaletteCommand {
        id: CommandId::SearchWorkspace,
        label_en: "Search in Workspace",
        label_tr: "Proje Geneli Metin Arama",
        shortcut: "Ctrl+Shift+F",
    },
    PaletteCommand {
        id: CommandId::SaveActive,
        label_en: "Save Active File / Form",
        label_tr: "Aktif Dosyayı / Formu Kaydet",
        shortcut: "Ctrl+S",
    },
    PaletteCommand {
        id: CommandId::Build,
        label_en: "Build Project",
        label_tr: "Projeyi Derle",
        shortcut: "F7",
    },
    PaletteCommand {
        id: CommandId::Run,
        label_en: "Build and Run",
        label_tr: "Derle ve Çalıştır",
        shortcut: "F5",
    },
    PaletteCommand {
        id: CommandId::RunTests,
        label_en: "Run Project Tests",
        label_tr: "Proje Testlerini Çalıştır",
        shortcut: "Ctrl+Shift+T",
    },
    PaletteCommand {
        id: CommandId::ToolchainDoctor,
        label_en: "Toolchain Doctor (Check SDKs & LSPs)",
        label_tr: "Ortam Kontrolü (SDK & LSP Doctor)",
        shortcut: "",
    },
    PaletteCommand {
        id: CommandId::AuditFormDesign,
        label_en: "Audit Visual Form Design",
        label_tr: "Görsel Form Tasarımını Denetle",
        shortcut: "",
    },
    PaletteCommand {
        id: CommandId::SyncLinkedComponents,
        label_en: "Sync Linked Components from Library",
        label_tr: "Bağlı Bileşenleri Kütüphaneden Eşitle",
        shortcut: "",
    },
    PaletteCommand {
        id: CommandId::ImportUiMarkup,
        label_en: "Import UI (HTML / Qt .ui / Avalonia XAML)",
        label_tr: "UI İçe Aktar (HTML / Qt .ui / Avalonia XAML)",
        shortcut: "",
    },
    PaletteCommand {
        id: CommandId::AiCodeAssist,
        label_en: "AI Code Assistant (Fix Diagnostic / Generate Handler)",
        label_tr: "AI Kod Asistanı (Hata Düzelt / Olay Kodu Üret)",
        shortcut: "",
    },
    PaletteCommand {
        id: CommandId::StartDebug,
        label_en: "Start Debugging (DAP)",
        label_tr: "Hata Ayıklamayı Başlat (DAP)",
        shortcut: "Ctrl+F5",
    },
    PaletteCommand {
        id: CommandId::Stop,
        label_en: "Stop Running Process / Debugger",
        label_tr: "Çalışan Süreci / Hata Ayıklamayı Durdur",
        shortcut: "Shift+F5",
    },
    PaletteCommand {
        id: CommandId::GenerateCode,
        label_en: "Generate Code (Designer -> C# / C++ / Python)",
        label_tr: "Kod Üret (Tasarımcı -> C# / C++ / Python)",
        shortcut: "",
    },
    PaletteCommand {
        id: CommandId::ToggleDesignerCode,
        label_en: "Toggle Designer / Code View",
        label_tr: "Tasarımcı / Kod Görünümü Geçişi",
        shortcut: "",
    },
    PaletteCommand {
        id: CommandId::ToggleSplitView,
        label_en: "Toggle Split View",
        label_tr: "Bölünmüş Ekranı Aç / Kapat",
        shortcut: "Ctrl+\\",
    },
    PaletteCommand {
        id: CommandId::ToggleTerminal,
        label_en: "Toggle Bottom Panel (Terminal)",
        label_tr: "Alt Paneli (Uçbirim) Aç / Kapat",
        shortcut: "",
    },
    PaletteCommand {
        id: CommandId::ToggleInspector,
        label_en: "Toggle Properties Inspector",
        label_tr: "Özellikler Panelini Aç / Kapat",
        shortcut: "",
    },
    PaletteCommand {
        id: CommandId::ShowProblems,
        label_en: "Show Problems Panel",
        label_tr: "Sorunlar Panelini Göster",
        shortcut: "",
    },
    PaletteCommand {
        id: CommandId::ToggleTheme,
        label_en:
            "Switch Theme (Dark / Light / Tokyo Night / Catppuccin / Dracula / Nord / Gruvbox)",
        label_tr: "Temayı Değiştir (8 Geliştirici Teması)",
        shortcut: "",
    },
    PaletteCommand {
        id: CommandId::ToggleLanguage,
        label_en: "Switch Language (English / Türkçe)",
        label_tr: "Dili Değiştir (Türkçe / English)",
        shortcut: "",
    },
    PaletteCommand {
        id: CommandId::OpenSettings,
        label_en: "Open Settings",
        label_tr: "Ayarları Aç",
        shortcut: "Ctrl+,",
    },
    PaletteCommand {
        id: CommandId::ShowGit,
        label_en: "Open Git (Source Control) Panel",
        label_tr: "Git (Kaynak Kontrolü) Panelini Aç",
        shortcut: "",
    },
    PaletteCommand {
        id: CommandId::CheckUpdates,
        label_en: "Check for Updates",
        label_tr: "Güncellemeleri Kontrol Et",
        shortcut: "",
    },
    PaletteCommand {
        id: CommandId::RefreshWorkspace,
        label_en: "Refresh Workspace",
        label_tr: "Çalışma Alanını Yenile",
        shortcut: "",
    },
    PaletteCommand {
        id: CommandId::GoToLine,
        label_en: "Go to Line:Column",
        label_tr: "Satıra Git (Satır:Sütun)",
        shortcut: "Ctrl+G",
    },
    PaletteCommand {
        id: CommandId::GoToSymbol,
        label_en: "Go to Symbol in File",
        label_tr: "Dosya İçi Sembole Git",
        shortcut: "Ctrl+Shift+O",
    },
    PaletteCommand {
        id: CommandId::ToggleComment,
        label_en: "Toggle Line Comment",
        label_tr: "Satır Yorumunu Aç / Kapat",
        shortcut: "Ctrl+/",
    },
    PaletteCommand {
        id: CommandId::ToggleZenMode,
        label_en: "Toggle Zen Mode (Distraction-Free)",
        label_tr: "Zen Modunu Aç / Kapat (Odak Modu)",
        shortcut: "F11",
    },
    PaletteCommand {
        id: CommandId::OpenFlowGraph,
        label_en: "Multi-Form Navigation Flow Graph",
        label_tr: "Çoklu Form Gezinme Akış Diyagramı",
        shortcut: "",
    },
    PaletteCommand {
        id: CommandId::GroupWidgets,
        label_en: "Designer: Group Selected into Panel",
        label_tr: "Tasarımcı: Seçilileri Panelde Grupla",
        shortcut: "Ctrl+G",
    },
    PaletteCommand {
        id: CommandId::UngroupWidgets,
        label_en: "Designer: Ungroup Selected Container",
        label_tr: "Tasarımcı: Seçili Grubu Çöz",
        shortcut: "Ctrl+Shift+G",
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
    lang: UiLanguage,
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
                if let Some(score) = fuzzy_score(&state.query, cmd.label(lang)) {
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
        PaletteMode::Commands => (
            lang.t(
                "Command Palette (Ctrl+Shift+P)",
                "Komut Paleti (Ctrl+Shift+P)",
            ),
            lang.t("Search commands...", "Komut ara..."),
        ),
        PaletteMode::QuickOpen => (
            lang.t("Quick Open (Ctrl+P)", "Hızlı Dosya Aç (Ctrl+P)"),
            lang.t("Type a file name...", "Dosya adı yazın..."),
        ),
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
                                        RichText::new(lang.t(
                                            "No matching commands found.",
                                            "Eşleşen komut bulunamadı.",
                                        ))
                                        .small()
                                        .italics()
                                        .color(muted),
                                    );
                                } else {
                                    for (idx, (_, cmd)) in matched_commands.iter().enumerate() {
                                        let is_sel = idx == state.selected;
                                        ui.horizontal(|ui| {
                                            if ui
                                                .selectable_label(is_sel, cmd.label(lang))
                                                .clicked()
                                            {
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
                                        RichText::new(lang.t(
                                            "No matching files found.",
                                            "Eşleşen dosya bulunamadı.",
                                        ))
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
