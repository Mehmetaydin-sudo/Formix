use crate::panels::editor::{render_editor_panel, CenterMode};
use crate::panels::explorer::{render_left_panel, ExplorerPanelState};
use crate::panels::inspector::render_inspector_panel;
use crate::panels::status_bar::render_status_bar;
use crate::panels::terminal::{render_bottom_panel, TerminalPanelState};
use crate::worker::{BackgroundWorker, WorkerCommand, WorkerEvent};
use ide_core::{IdeSettings, Notification, ProfileRegistry, ThemeMode, ThemePalette};
use ide_editor::TabManager;
use ide_fs::{FsNode, WorkspaceWatcher};
use ide_runner::{TerminalBuffer, TerminalEvent, TerminalSession};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, Instant};
use tokio::runtime::Runtime;
use tracing::{info, warn};

pub struct FormixApp {
    workspace_root: PathBuf,
    settings: IdeSettings,
    profiles: ProfileRegistry,
    worker: BackgroundWorker,
    watcher: Option<WorkspaceWatcher>,
    file_tree: Option<FsNode>,
    tabs: TabManager,
    center_mode: CenterMode,
    explorer_state: ExplorerPanelState,
    terminal_state: TerminalPanelState,
    terminal_session: Option<TerminalSession>,
    terminal_buffer: TerminalBuffer,
    terminal_running: bool,
    terminal_shell_name: String,
    last_notification: Option<Notification>,
    pending_tree_refresh: bool,
    last_tree_refresh: Instant,
    egui_ctx: egui::Context,
}

impl FormixApp {
    pub fn new(
        cc: &eframe::CreationContext<'_>,
        runtime: Arc<Runtime>,
        workspace_root: PathBuf,
        profiles_dir: PathBuf,
    ) -> Self {
        let mut settings = IdeSettings {
            profiles_dir: profiles_dir.clone(),
            ..IdeSettings::default()
        };

        apply_theme(&cc.egui_ctx, settings.theme);

        let (profiles, startup_notification) = match ProfileRegistry::load_from_dir(&profiles_dir) {
            Ok(reg) => {
                let warn_count = reg.warnings().len();
                let msg = if warn_count > 0 {
                    Notification::warning(format!(
                        "Loaded {} language profiles ({} skipped with warnings).",
                        reg.len(),
                        warn_count
                    ))
                } else {
                    Notification::info(format!(
                        "Loaded {} language profiles from {}",
                        reg.len(),
                        profiles_dir.display()
                    ))
                };
                (reg, Some(msg))
            }
            Err(err) => {
                warn!("Could not load language profiles: {}", err);
                (
                    ProfileRegistry::new(),
                    Some(Notification::warning(format!(
                        "Language profiles unavailable: {err}"
                    ))),
                )
            }
        };

        let worker = BackgroundWorker::new(runtime, cc.egui_ctx.clone());
        worker.dispatch(WorkerCommand::ScanWorkspace {
            root: workspace_root.clone(),
        });

        let watcher = match WorkspaceWatcher::new(&workspace_root) {
            Ok(w) => Some(w),
            Err(err) => {
                warn!("Workspace file watcher unavailable: {}", err);
                None
            }
        };

        let mut terminal_buffer = TerminalBuffer::default();
        let (terminal_session, terminal_running, terminal_shell_name) =
            spawn_terminal_for_ctx(&workspace_root, &cc.egui_ctx, &mut terminal_buffer);

        settings.profiles_dir = profiles_dir;
        let explorer_state = ExplorerPanelState::new(&workspace_root);

        Self {
            workspace_root,
            settings,
            profiles,
            worker,
            watcher,
            file_tree: None,
            tabs: TabManager::new(),
            center_mode: CenterMode::Code,
            explorer_state,
            terminal_state: TerminalPanelState::default(),
            terminal_session,
            terminal_buffer,
            terminal_running,
            terminal_shell_name,
            last_notification: startup_notification,
            pending_tree_refresh: false,
            last_tree_refresh: Instant::now(),
            egui_ctx: cc.egui_ctx.clone(),
        }
    }

    fn drain_background_events(&mut self) {
        while let Ok(event) = self.worker.receiver().try_recv() {
            match event {
                WorkerEvent::WorkspaceScanned { root, tree } => {
                    if root == self.workspace_root {
                        self.file_tree = Some(tree);
                    }
                }
                WorkerEvent::FileOpened { path, content } => {
                    let language_name = self
                        .profiles
                        .find_for_path(&path)
                        .map(|p| p.name.clone());
                    self.tabs.open_file(path.clone(), content, language_name);
                    self.center_mode = CenterMode::Code;
                    self.last_notification = Some(Notification::info(format!(
                        "Opened {}",
                        path.display()
                    )));
                }
                WorkerEvent::FileSaved { path } => {
                    self.tabs.mark_saved_by_path(&path);
                    self.last_notification = Some(Notification::info(format!(
                        "Saved {}",
                        path.display()
                    )));
                }
                WorkerEvent::FileCreated { path } => {
                    self.last_notification = Some(Notification::info(format!(
                        "Created {}",
                        path.display()
                    )));
                    self.worker.dispatch(WorkerCommand::ScanWorkspace {
                        root: self.workspace_root.clone(),
                    });
                    self.worker.dispatch(WorkerCommand::OpenFile { path });
                }
                WorkerEvent::Notification(notif) => {
                    self.last_notification = Some(notif);
                }
            }
        }

        if let Some(watcher) = &self.watcher {
            while watcher.receiver().try_recv().is_ok() {
                self.pending_tree_refresh = true;
            }
        }

        if self.pending_tree_refresh
            && self.last_tree_refresh.elapsed() >= Duration::from_millis(600)
        {
            self.pending_tree_refresh = false;
            self.last_tree_refresh = Instant::now();
            self.worker.dispatch(WorkerCommand::ScanWorkspace {
                root: self.workspace_root.clone(),
            });
        }

        if let Some(session) = &self.terminal_session {
            while let Ok(event) = session.receiver().try_recv() {
                match event {
                    TerminalEvent::Output(chunk) => {
                        self.terminal_buffer.append_output(&chunk);
                    }
                    TerminalEvent::Exited(msg) => {
                        self.terminal_running = false;
                        self.terminal_buffer.append_output("\n");
                        self.terminal_buffer.append_output(&msg);
                        self.terminal_buffer.append_output("\n");
                    }
                }
            }
        }
    }

    fn save_active_tab(&mut self) {
        let Some(tab) = self.tabs.active_tab() else {
            return;
        };
        let Some(path) = tab.path.clone() else {
            self.last_notification = Some(Notification::warning(
                "Untitled buffers do not have a path yet. Create a named file in Explorer first.",
            ));
            return;
        };
        let content = tab.buffer.text();
        self.worker.dispatch(WorkerCommand::SaveFile { path, content });
    }

    fn switch_workspace(&mut self, new_root: PathBuf) {
        if !new_root.exists() || !new_root.is_dir() {
            self.last_notification = Some(Notification::error(format!(
                "Workspace directory not found: {}",
                new_root.display()
            )));
            return;
        }

        info!("Switching workspace to {:?}", new_root);
        self.workspace_root = new_root.clone();
        self.explorer_state.workspace_input = new_root.display().to_string();
        self.file_tree = None;
        self.worker
            .dispatch(WorkerCommand::ScanWorkspace { root: new_root.clone() });

        self.watcher = WorkspaceWatcher::new(&new_root).ok();
        self.restart_terminal();
        self.last_notification = Some(Notification::info(format!(
            "Workspace set to {}",
            new_root.display()
        )));
    }

    fn restart_terminal(&mut self) {
        self.terminal_session = None;
        self.terminal_buffer.clear();
        let (session, running, name) = spawn_terminal_for_ctx(
            &self.workspace_root,
            &self.egui_ctx,
            &mut self.terminal_buffer,
        );
        self.terminal_session = session;
        self.terminal_running = running;
        self.terminal_shell_name = name;
    }

    fn handle_shortcuts(&mut self, ctx: &egui::Context) {
        let (save, new_tab, undo, redo) = ctx.input(|i| {
            let cmd = i.modifiers.command;
            (
                cmd && i.key_pressed(egui::Key::S),
                cmd && i.key_pressed(egui::Key::N),
                cmd && !i.modifiers.shift && i.key_pressed(egui::Key::Z),
                cmd && (i.key_pressed(egui::Key::Y)
                    || (i.modifiers.shift && i.key_pressed(egui::Key::Z))),
            )
        });

        if save {
            self.save_active_tab();
        }
        if new_tab {
            self.tabs.new_untitled();
            self.center_mode = CenterMode::Code;
        }
        if undo {
            if let Some(tab) = self.tabs.active_tab_mut() {
                tab.undo();
            }
        }
        if redo {
            if let Some(tab) = self.tabs.active_tab_mut() {
                tab.redo();
            }
        }
    }
}

impl eframe::App for FormixApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.drain_background_events();
        self.handle_shortcuts(ctx);

        let palette = ThemePalette::for_mode(self.settings.theme);

        // Top menu bar
        egui::TopBottomPanel::top("formix_menu_bar").show(ctx, |ui| {
            egui::menu::bar(ui, |ui| {
                ui.menu_button("File", |ui| {
                    if ui.button("New Untitled (Ctrl+N)").clicked() {
                        self.tabs.new_untitled();
                        self.center_mode = CenterMode::Code;
                        ui.close_menu();
                    }
                    if ui.button("Save Active (Ctrl+S)").clicked() {
                        self.save_active_tab();
                        ui.close_menu();
                    }
                    if ui.button("Refresh Workspace").clicked() {
                        self.worker.dispatch(WorkerCommand::ScanWorkspace {
                            root: self.workspace_root.clone(),
                        });
                        ui.close_menu();
                    }
                    ui.separator();
                    if ui.button("Exit").clicked() {
                        ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                    }
                });

                ui.menu_button("View", |ui| {
                    ui.checkbox(&mut self.settings.show_line_numbers, "Line Numbers");
                    ui.checkbox(
                        &mut self.settings.show_right_inspector,
                        "Properties Inspector",
                    );
                    ui.checkbox(&mut self.settings.show_bottom_terminal, "Bottom Terminal");
                    ui.separator();
                    let next_theme = match self.settings.theme {
                        ThemeMode::Dark => ("Switch to Light Theme", ThemeMode::Light),
                        ThemeMode::Light => ("Switch to Dark Theme", ThemeMode::Dark),
                    };
                    if ui.button(next_theme.0).clicked() {
                        self.settings.theme = next_theme.1;
                        apply_theme(ctx, self.settings.theme);
                        ui.close_menu();
                    }
                });

                ui.menu_button("Profiles", |ui| {
                    if self.profiles.is_empty() {
                        ui.label("No profiles loaded");
                    } else {
                        for profile in self.profiles.profiles() {
                            ui.label(format!(
                                "{}  [{}]  (LSP: {})",
                                profile.name,
                                profile.extensions.join(", "),
                                profile.lsp_command
                            ));
                        }
                    }
                });
            });
        });

        // Bottom status bar (placed first so terminal panel docks cleanly above it)
        egui::TopBottomPanel::bottom("formix_status_bar")
            .exact_height(24.0)
            .show(ctx, |ui| {
                render_status_bar(
                    ui,
                    &self.workspace_root,
                    &self.profiles,
                    self.tabs.active_tab(),
                    self.last_notification.as_ref(),
                    &palette,
                );
            });

        // Bottom embedded terminal panel
        if self.settings.show_bottom_terminal {
            let term_action = egui::TopBottomPanel::bottom("formix_terminal_panel")
                .resizable(true)
                .default_height(220.0)
                .min_height(130.0)
                .show(ctx, |ui| {
                    render_bottom_panel(
                        ui,
                        &mut self.terminal_state,
                        &self.terminal_buffer,
                        &self.terminal_shell_name,
                        self.terminal_running,
                        self.settings.terminal_font_size,
                        &palette,
                    )
                })
                .inner;

            if let Some(line) = term_action.send_line {
                if let Some(session) = self.terminal_session.as_mut() {
                    if let Err(err) = session.send_line(&line) {
                        self.last_notification = Some(Notification::error(format!(
                            "Terminal write failed: {err}"
                        )));
                    }
                }
            }
            if term_action.send_ctrl_c {
                if let Some(session) = self.terminal_session.as_mut() {
                    let _ = session.send_ctrl_c();
                }
            }
            if term_action.clear_output {
                self.terminal_buffer.clear();
            }
            if term_action.restart_shell {
                self.restart_terminal();
            }
        }

        // Left Explorer / Toolbox panel
        let active_path = self.tabs.active_tab().and_then(|t| t.path.clone());
        let explorer_action = egui::SidePanel::left("formix_left_panel")
            .resizable(true)
            .default_width(250.0)
            .min_width(180.0)
            .show(ctx, |ui| {
                render_left_panel(
                    ui,
                    &mut self.explorer_state,
                    self.file_tree.as_ref(),
                    active_path.as_deref(),
                    &palette,
                )
            })
            .inner;

        if let Some(path) = explorer_action.open_file {
            if let Some(existing) = self.tabs.find_by_path(&path) {
                self.tabs.set_active(existing);
                self.center_mode = CenterMode::Code;
            } else {
                self.worker.dispatch(WorkerCommand::OpenFile { path });
            }
        }
        if explorer_action.refresh_tree {
            self.worker.dispatch(WorkerCommand::ScanWorkspace {
                root: self.workspace_root.clone(),
            });
        }
        if let Some(new_root) = explorer_action.change_workspace {
            self.switch_workspace(new_root);
        }
        if let Some(rel) = explorer_action.create_file_relative {
            let full_path = self.workspace_root.join(rel);
            self.worker
                .dispatch(WorkerCommand::CreateFile { path: full_path });
        }

        // Right Properties Inspector panel
        if self.settings.show_right_inspector {
            egui::SidePanel::right("formix_right_inspector")
                .resizable(true)
                .default_width(260.0)
                .min_width(200.0)
                .show(ctx, |ui| {
                    render_inspector_panel(
                        ui,
                        self.tabs.active_tab(),
                        &self.profiles,
                        &palette,
                    );
                });
        }

        // Center Editor / Designer panel
        let editor_action = egui::CentralPanel::default()
            .show(ctx, |ui| {
                render_editor_panel(
                    ui,
                    &mut self.tabs,
                    &self.profiles,
                    &mut self.center_mode,
                    self.settings.show_line_numbers,
                    self.settings.editor_font_size,
                    &palette,
                )
            })
            .inner;

        if let Some(id) = editor_action.select_tab {
            self.tabs.set_active(id);
        }
        if let Some(id) = editor_action.close_tab {
            self.tabs.close_tab(id);
        }
        if editor_action.new_untitled {
            self.tabs.new_untitled();
            self.center_mode = CenterMode::Code;
        }
        if editor_action.save_active {
            self.save_active_tab();
        }
        if editor_action.undo {
            if let Some(tab) = self.tabs.active_tab_mut() {
                tab.undo();
            }
        }
        if editor_action.redo {
            if let Some(tab) = self.tabs.active_tab_mut() {
                tab.redo();
            }
        }

        // Periodic gentle repaint to pick up watcher events when idle.
        ctx.request_repaint_after(Duration::from_millis(250));
    }
}

fn spawn_terminal_for_ctx(
    cwd: &Path,
    ctx: &egui::Context,
    buffer: &mut TerminalBuffer,
) -> (Option<TerminalSession>, bool, String) {
    let repaint_ctx = ctx.clone();
    let notifier: Box<dyn Fn() + Send> = Box::new(move || {
        repaint_ctx.request_repaint();
    });

    match TerminalSession::spawn(cwd, 120, 28, Some(notifier)) {
        Ok(session) => {
            let name = session.shell().display_name.clone();
            (Some(session), true, name)
        }
        Err(err) => {
            warn!("Embedded terminal failed to start: {}", err);
            buffer.append_output(&format!("Embedded terminal failed to start:\n{err}\n"));
            (None, false, "unavailable".to_string())
        }
    }
}

fn apply_theme(ctx: &egui::Context, mode: ThemeMode) {
    match mode {
        ThemeMode::Dark => ctx.set_visuals(egui::Visuals::dark()),
        ThemeMode::Light => ctx.set_visuals(egui::Visuals::light()),
    }
}
