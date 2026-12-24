use crate::app_theme::{
    apply_extension_chip, apply_theme, configure_fonts, spawn_terminal_for_ctx,
    template_display_and_desc,
};
use crate::app_v15::{
    generate_offline_commit_message, render_ai_code_modal, render_audit_modal, render_doctor_modal,
    AiCodeModalState, AuditModalState, DoctorModalAction, DoctorModalState,
};
use crate::panels::designer::{
    render_designer_panel, render_empty_designer_panel, DesignerCanvasState,
};
use crate::panels::editor::{
    render_editor_panel, CenterMode, CompletionPopupState, EditorAction, EditorFindState,
};
use crate::panels::explorer::{render_left_panel, ExplorerPanelState, LeftPanelTab};
use crate::panels::git::{render_diff_view, GitAvailability, GitPanelAction, GitPanelState};
use crate::panels::inspector::{render_inspector_panel, InspectorPanelState};
use crate::panels::palette::{render_palette_overlay, CommandId, PaletteState};
use crate::panels::preview::{render_live_preview_window, LivePreviewState};
use crate::panels::settings::{render_settings_modal, SettingsModalState};
use crate::panels::split::{PaneId, SplitPaneManager};
use crate::panels::status_bar::render_status_bar;
use crate::panels::terminal::{
    render_bottom_panel, BottomPanelTab, OutputLineStyle, TerminalPanelState,
};
use crate::panels::toast::ToastManager;
use crate::panels::welcome::render_welcome_view;
use crate::updater::{UpdateCommand, UpdateEvent, UpdateUiState, UpdateWorker};
use crate::worker::{
    is_uidesign_file, AiCodeTaskTarget, BackgroundWorker, GitCommand, GitEvent, GitWorker,
    HighlightWorker, WorkerCommand, WorkerEvent,
};
use crossbeam_channel::{unbounded, Receiver};
use ide_codegen::{sanitize_project_name, ProjectTemplateKind};
use ide_core::{
    AppSettings, AppState, Notification, NotificationLevel, ProfileRegistry, RecoveryManager,
    RecoverySnapshot, ThemePalette, UiLanguage, CURRENT_VERSION,
};
use ide_dap::{
    DapClient, DapCommand, DapEvent, DapLaunchConfig, DapStatus, StackFrameInfo, VariableInfo,
};
use ide_designer::{
    build_form_template, import_ui_auto, ComponentLibrary, DesignerDocument, FormTemplateKind,
};
use ide_editor::{BreakpointStore, TabId, TabManager, TextEditDelta};
use ide_fs::{FsNode, IndexedFile, WorkspaceWatcher};
use ide_lsp::{
    apply_lsp_text_edits, char_index_to_utf8_offset, normalize_diagnostic_key,
    utf8_to_lsp_position, Diagnostic, LspEvent, LspManager, LspPosition, LspStatus,
};
use ide_runner::{
    detect_project_steps, detect_test_steps, BuildTaskSpec, CommandContext, ProcessRunner,
    RunnerEvent, TerminalBuffer, TerminalEvent, TerminalSession,
};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, Instant};
use tokio::runtime::Runtime;
use tracing::{info, warn};

const LSP_CHANGE_DEBOUNCE: Duration = Duration::from_millis(200);
const AUTO_SAVE_DEBOUNCE: Duration = Duration::from_millis(1200);

pub struct FormixApp {
    workspace_root: PathBuf,
    settings: AppSettings,
    app_state: AppState,
    toasts: ToastManager,
    settings_modal: SettingsModalState,
    profiles: ProfileRegistry,
    worker: BackgroundWorker,
    git_worker: GitWorker,
    git_state: GitPanelState,
    update_worker: UpdateWorker,
    update_state: UpdateUiState,
    pending_restart_for_update: bool,
    highlighter: HighlightWorker,
    lsp_manager: LspManager,
    lsp_rx: Receiver<LspEvent>,
    lsp_statuses: HashMap<String, LspStatus>,
    diagnostics_by_file: HashMap<String, Vec<Diagnostic>>,
    pending_lsp_changes: HashMap<PathBuf, Instant>,
    pending_auto_saves: HashMap<PathBuf, Instant>,
    completion_popup: CompletionPopupState,
    pending_jump_file: Option<(PathBuf, LspPosition)>,
    pending_jump_cursor: Option<LspPosition>,
    suppress_next_open_notification: bool,
    process_runner: ProcessRunner,
    runner_rx: Receiver<RunnerEvent>,
    dap_client: DapClient,
    dap_rx: Receiver<DapEvent>,
    dap_status: DapStatus,
    dap_stack: Vec<StackFrameInfo>,
    dap_locals: Vec<VariableInfo>,
    breakpoints: BreakpointStore,
    watcher: Option<WorkspaceWatcher>,
    file_tree: Option<FsNode>,
    indexed_files: Vec<IndexedFile>,
    palette_state: PaletteState,
    tabs: TabManager,
    split_panes: SplitPaneManager,
    pending_close_dirty: Option<(PaneId, TabId)>,
    center_mode: CenterMode,
    designer_doc: Option<DesignerDocument>,
    designer_canvas: DesignerCanvasState,
    inspector_state: InspectorPanelState,
    explorer_state: ExplorerPanelState,
    terminal_state: TerminalPanelState,
    editor_find: EditorFindState,
    rename_modal_open: bool,
    rename_modal_input: String,
    rename_modal_focus: bool,
    ai_form_modal_open: bool,
    ai_form_prompt: String,
    ai_form_name: String,
    ai_form_focus: bool,
    ai_form_busy: bool,
    ai_refine_current: bool,
    ai_reference_image: String,
    html_import_modal_open: bool,
    html_import_input: String,
    html_import_name: String,
    live_preview: LivePreviewState,
    recovery_manager: RecoveryManager,
    pending_recovery_drafts: Vec<RecoverySnapshot>,
    git_gutter_by_file: HashMap<String, HashMap<usize, ide_git::GutterDiffKind>>,
    lsp_references: Vec<ide_lsp::LspLocation>,
    lsp_signature_help: Option<ide_lsp::LspSignatureHelp>,
    lsp_code_actions: Vec<ide_lsp::LspCodeAction>,
    code_actions_modal_open: bool,
    extra_terminals: Vec<(Option<TerminalSession>, TerminalBuffer, bool, String)>,
    active_terminal_idx: usize,
    component_lib: ComponentLibrary,
    doctor_modal: DoctorModalState,
    audit_modal: AuditModalState,
    ai_code_modal: AiCodeModalState,
    new_file_modal_open: bool,
    new_file_modal_input: String,
    new_file_modal_focus: bool,
    save_design_on_create: bool,
    new_project_modal_open: bool,
    new_project_name: String,
    new_project_parent_dir: String,
    new_project_template: ProjectTemplateKind,
    new_project_focus: bool,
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
        let mut settings = AppSettings::load_or_default();
        settings.profiles_dir = profiles_dir.clone();
        settings.sanitize();

        let mut app_state = AppState::load_or_default();
        app_state.record_workspace(workspace_root.clone());
        settings.show_bottom_terminal = app_state.layout.show_bottom_panel;
        settings.show_right_inspector = app_state.layout.show_right_panel;
        let _ = app_state.save();

        configure_fonts(&cc.egui_ctx);
        apply_theme(&cc.egui_ctx, settings.theme);
        cc.egui_ctx.set_zoom_factor(settings.ui_scale);

        let lang = settings.language;
        let (profiles, startup_notification) = match ProfileRegistry::load_from_dir(&profiles_dir) {
            Ok(reg) => {
                let warn_count = reg.warnings().len();
                let msg = if warn_count > 0 {
                    Notification::warning(match lang {
                        UiLanguage::English => format!(
                            "Loaded {} language profiles ({} skipped with warnings).",
                            reg.len(),
                            warn_count
                        ),
                        UiLanguage::Turkish => format!(
                            "{} dil profili yüklendi ({} uyarı nedeniyle atlandı).",
                            reg.len(),
                            warn_count
                        ),
                    })
                } else {
                    Notification::info(match lang {
                        UiLanguage::English => format!(
                            "Loaded {} language profiles from {}",
                            reg.len(),
                            profiles_dir.display()
                        ),
                        UiLanguage::Turkish => format!(
                            "{} dil profili yüklendi: {}",
                            reg.len(),
                            profiles_dir.display()
                        ),
                    })
                };
                (reg, Some(msg))
            }
            Err(err) => {
                warn!("Could not load language profiles: {}", err);
                (
                    ProfileRegistry::new(),
                    Some(Notification::warning(match lang {
                        UiLanguage::English => format!("Language profiles unavailable: {err}"),
                        UiLanguage::Turkish => format!("Dil profilleri yüklenemedi: {err}"),
                    })),
                )
            }
        };

        let worker = BackgroundWorker::new(Arc::clone(&runtime), cc.egui_ctx.clone(), lang);
        worker.dispatch(WorkerCommand::ScanWorkspace {
            root: workspace_root.clone(),
        });

        let git_worker = GitWorker::new(Arc::clone(&runtime), cc.egui_ctx.clone(), lang);
        git_worker.dispatch(GitCommand::Refresh {
            repo_dir: workspace_root.clone(),
        });

        let update_worker = UpdateWorker::new(Arc::clone(&runtime), cc.egui_ctx.clone(), lang);
        update_worker.dispatch(UpdateCommand::Check { silent: true });

        let highlighter = HighlightWorker::new(&runtime, cc.egui_ctx.clone());

        let repaint_for_lsp = cc.egui_ctx.clone();
        let lsp_repaint: Arc<dyn Fn() + Send + Sync> = Arc::new(move || {
            repaint_for_lsp.request_repaint();
        });
        let (lsp_tx, lsp_rx) = unbounded();
        let lsp_manager = LspManager::new(
            Arc::clone(&runtime),
            workspace_root.clone(),
            lsp_tx,
            Arc::clone(&lsp_repaint),
        );

        let (runner_tx, runner_rx) = unbounded();
        let process_runner =
            ProcessRunner::new(Arc::clone(&runtime), runner_tx, Arc::clone(&lsp_repaint));

        let (dap_tx, dap_rx) = unbounded();
        let dap_client = DapClient::new(Arc::clone(&runtime), dap_tx, lsp_repaint);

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
        let default_project_parent = workspace_root
            .parent()
            .map(|p| p.display().to_string())
            .unwrap_or_else(|| workspace_root.display().to_string());

        let default_codegen_target = profiles
            .profiles()
            .iter()
            .find(|p| p.supports_designer && !p.codegen_target.eq_ignore_ascii_case("none"))
            .map(|p| p.codegen_target.clone())
            .unwrap_or_else(|| "csharp_avalonia".to_string());
        let designer_canvas = DesignerCanvasState {
            selected_codegen_target: default_codegen_target,
            auto_generate_on_save: settings.designer_auto_codegen_on_save,
            ..DesignerCanvasState::default()
        };

        let component_lib = ComponentLibrary::load_for_workspace(&workspace_root);

        Self {
            workspace_root,
            settings,
            app_state,
            toasts: ToastManager::new(),
            settings_modal: SettingsModalState::default(),
            profiles,
            worker,
            git_worker,
            git_state: GitPanelState::default(),
            update_worker,
            update_state: UpdateUiState::Idle,
            pending_restart_for_update: false,
            highlighter,
            lsp_manager,
            lsp_rx,
            lsp_statuses: HashMap::new(),
            diagnostics_by_file: HashMap::new(),
            pending_lsp_changes: HashMap::new(),
            pending_auto_saves: HashMap::new(),
            completion_popup: CompletionPopupState::default(),
            pending_jump_file: None,
            pending_jump_cursor: None,
            suppress_next_open_notification: false,
            process_runner,
            runner_rx,
            dap_client,
            dap_rx,
            dap_status: DapStatus::Idle,
            dap_stack: Vec::new(),
            dap_locals: Vec::new(),
            breakpoints: BreakpointStore::new(),
            watcher,
            file_tree: None,
            indexed_files: Vec::new(),
            palette_state: PaletteState::default(),
            tabs: TabManager::new(),
            split_panes: SplitPaneManager::new(),
            pending_close_dirty: None,
            center_mode: CenterMode::Code,
            designer_doc: None,
            designer_canvas,
            inspector_state: InspectorPanelState::default(),
            explorer_state,
            terminal_state: TerminalPanelState::default(),
            editor_find: EditorFindState::default(),
            rename_modal_open: false,
            rename_modal_input: String::new(),
            rename_modal_focus: false,
            ai_form_modal_open: false,
            ai_form_prompt: String::new(),
            ai_form_name: "GeneratedForm".to_string(),
            ai_form_focus: false,
            ai_form_busy: false,
            ai_refine_current: false,
            ai_reference_image: String::new(),
            html_import_modal_open: false,
            html_import_input: String::new(),
            html_import_name: "ImportedForm".to_string(),
            live_preview: LivePreviewState::default(),
            pending_recovery_drafts: RecoveryManager::default_location().list_pending_drafts(),
            recovery_manager: RecoveryManager::default_location(),
            git_gutter_by_file: HashMap::new(),
            lsp_references: Vec::new(),
            lsp_signature_help: None,
            lsp_code_actions: Vec::new(),
            code_actions_modal_open: false,
            extra_terminals: Vec::new(),
            active_terminal_idx: 0,
            component_lib,
            doctor_modal: DoctorModalState::default(),
            audit_modal: AuditModalState::default(),
            ai_code_modal: AiCodeModalState::default(),
            new_file_modal_open: false,
            new_file_modal_input: String::new(),
            new_file_modal_focus: false,
            save_design_on_create: false,
            new_project_modal_open: false,
            new_project_name: "MyDesktopApp".to_string(),
            new_project_parent_dir: default_project_parent,
            new_project_template: ProjectTemplateKind::CSharpAvalonia,
            new_project_focus: false,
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

    fn lang(&self) -> UiLanguage {
        self.settings.language
    }

    fn drain_background_events(&mut self) {
        let lang = self.lang();
        // 1. Filesystem background worker events.
        while let Ok(event) = self.worker.receiver().try_recv() {
            match event {
                WorkerEvent::WorkspaceScanned {
                    root,
                    tree,
                    indexed_files,
                } => {
                    if root == self.workspace_root {
                        self.file_tree = Some(tree);
                        self.indexed_files = indexed_files;
                    }
                }
                WorkerEvent::FileOpened { path, content } => {
                    let profile_opt = self.profiles.find_for_path(&path).cloned();
                    let language_name = profile_opt.as_ref().map(|p| p.name.clone());
                    let grammar_name = profile_opt
                        .as_ref()
                        .and_then(|p| p.treesitter_grammar.clone());

                    let tab_id = self.tabs.open_file(
                        path.clone(),
                        content.clone(),
                        language_name,
                        grammar_name.clone(),
                    );

                    if is_uidesign_file(&path) {
                        self.split_panes.set_active_in_pane(PaneId::Primary, tab_id);
                        match DesignerDocument::from_json(&content, Some(path.clone())) {
                            Ok(doc) => {
                                self.designer_doc = Some(doc);
                                self.center_mode = CenterMode::Designer;
                                self.explorer_state.active_tab = LeftPanelTab::Toolbox;
                            }
                            Err(err) => {
                                self.center_mode = CenterMode::Code;
                                let msg = match lang {
                                    UiLanguage::English => {
                                        format!("Invalid .uidesign.json (opened as text): {err}")
                                    }
                                    UiLanguage::Turkish => format!(
                                        "Geçersiz .uidesign.json (metin olarak açıldı): {err}"
                                    ),
                                };
                                self.toasts.warning(msg.clone());
                                self.last_notification = Some(Notification::warning(msg));
                            }
                        }
                    } else {
                        self.split_panes.open_in_focused(tab_id);
                        if !self.split_panes.secondary_open
                            || self.split_panes.focused == PaneId::Primary
                        {
                            self.center_mode = CenterMode::Code;
                        }
                    }

                    let effective_grammar = grammar_name.or_else(|| {
                        path.extension()
                            .and_then(|e| e.to_str())
                            .filter(|e| ide_editor::GrammarId::from_extension(e).is_some())
                            .map(|e| e.to_ascii_lowercase())
                    });
                    if let Some(grammar) = effective_grammar {
                        if let Some(t) = self.tabs.tab_mut(tab_id) {
                            t.grammar_name = Some(grammar.clone());
                        }
                        let rev = self
                            .tabs
                            .active_tab()
                            .map(|t| t.buffer.revision())
                            .unwrap_or(0);
                        self.highlighter
                            .request_parse(tab_id, grammar, rev, content.clone(), None);
                    }

                    if let Ok(rel) = path.strip_prefix(&self.workspace_root) {
                        self.git_worker.dispatch(GitCommand::GutterDiff {
                            repo_dir: self.workspace_root.clone(),
                            file: rel.to_string_lossy().replace('\\', "/"),
                        });
                    }

                    if let Some(profile) = profile_opt {
                        self.lsp_manager
                            .did_open(&profile, path.clone(), content, 1);
                    }

                    if let Some((jump_path, pos)) = self.pending_jump_file.take() {
                        if normalize_diagnostic_key(&jump_path) == normalize_diagnostic_key(&path) {
                            self.pending_jump_cursor = Some(pos);
                        } else {
                            self.pending_jump_file = Some((jump_path, pos));
                        }
                    }

                    if self.suppress_next_open_notification {
                        self.suppress_next_open_notification = false;
                    } else {
                        self.last_notification = Some(Notification::info(format!(
                            "{} {}",
                            lang.t("Opened", "Açıldı:"),
                            path.display()
                        )));
                    }
                }
                WorkerEvent::FileSaved { path } => {
                    self.recovery_manager.clear_draft(&path);
                    self.tabs.mark_saved_by_path(&path);
                    if let Ok(rel) = path.strip_prefix(&self.workspace_root) {
                        self.git_worker.dispatch(GitCommand::GutterDiff {
                            repo_dir: self.workspace_root.clone(),
                            file: rel.to_string_lossy().replace('\\', "/"),
                        });
                    }
                    if let Some(doc) = &mut self.designer_doc {
                        if doc.file_path.as_deref() == Some(path.as_path()) {
                            doc.mark_saved();
                        }
                    }
                    if let Some(profile) = self.profiles.find_for_path(&path).cloned() {
                        if let Some(tab_id) = self.tabs.find_by_path(&path) {
                            if let Some(tab) = self.tabs.tabs().iter().find(|t| t.id == tab_id) {
                                self.lsp_manager.did_save(
                                    &profile,
                                    path.clone(),
                                    tab.buffer.text(),
                                );
                            }
                        }
                    }
                    self.last_notification = Some(Notification::info(format!(
                        "{} {}",
                        lang.t("Saved", "Kaydedildi:"),
                        path.display()
                    )));
                }
                WorkerEvent::FileCreated { path } => {
                    self.last_notification = Some(Notification::info(format!(
                        "{} {}",
                        lang.t("Created", "Oluşturuldu:"),
                        path.display()
                    )));
                    self.worker.dispatch(WorkerCommand::ScanWorkspace {
                        root: self.workspace_root.clone(),
                    });
                    self.worker.dispatch(WorkerCommand::OpenFile { path });
                }
                WorkerEvent::CodeGenerated {
                    report,
                    designer_content,
                    open_user_stub,
                } => {
                    // Refresh any open editor tab for the regenerated designer file so memory stays in sync with disk.
                    if let Some(designer_tab_id) = self.tabs.find_by_path(&report.designer_path) {
                        if let Some(tab) = self.tabs.tab_mut(designer_tab_id) {
                            tab.edit_cache = designer_content.clone();
                            let delta = tab.commit_cache_to_buffer();
                            tab.buffer.mark_saved();
                            let rev = tab.buffer.revision();
                            let version = tab.lsp_version;
                            if let Some(grammar) = tab.grammar_name.clone() {
                                self.highlighter.request_parse(
                                    designer_tab_id,
                                    grammar,
                                    rev,
                                    designer_content.clone(),
                                    delta,
                                );
                            }
                            if let Some(profile) =
                                self.profiles.find_for_path(&report.designer_path).cloned()
                            {
                                self.lsp_manager.did_change(
                                    &profile,
                                    report.designer_path.clone(),
                                    designer_content,
                                    version,
                                );
                            }
                        }
                    }

                    let stub_note = if report.user_stub_created {
                        let stub_name = report
                            .user_stub_path
                            .file_name()
                            .and_then(|n| n.to_str())
                            .unwrap_or("stub");
                        match lang {
                            UiLanguage::English => format!(" (+ {stub_name} created)"),
                            UiLanguage::Turkish => format!(" (+ {stub_name} oluşturuldu)"),
                        }
                    } else {
                        lang.t(" (user code preserved)", " (kullanıcı kodu korundu)")
                            .to_string()
                    };
                    let gen_msg = format!(
                        "{}: {}{stub_note}",
                        lang.t("Code generated", "Kod üretildi"),
                        report.designer_path.display()
                    );
                    self.toasts.success(gen_msg.clone());
                    self.last_notification = Some(Notification::info(gen_msg));
                    self.worker.dispatch(WorkerCommand::ScanWorkspace {
                        root: self.workspace_root.clone(),
                    });
                    if open_user_stub {
                        let stub_path = report.user_stub_path;
                        if let Some(existing_id) = self.tabs.find_by_path(&stub_path) {
                            if self.center_mode == CenterMode::Designer {
                                self.split_panes.split_right(existing_id);
                                self.tabs.set_active(existing_id);
                            } else {
                                self.activate_tab_in_focused(existing_id);
                                self.center_mode = CenterMode::Code;
                            }
                        } else {
                            if self.center_mode == CenterMode::Designer {
                                self.split_panes.secondary_open = true;
                                self.split_panes.focused = PaneId::Secondary;
                            }
                            self.suppress_next_open_notification = true;
                            self.worker
                                .dispatch(WorkerCommand::OpenFile { path: stub_path });
                        }
                    }
                }
                WorkerEvent::ProjectCreated(created) => {
                    self.designer_canvas.selected_codegen_target = created.codegen_target;
                    self.switch_workspace(created.project_dir.clone());
                    self.suppress_next_open_notification = true;
                    self.worker.dispatch(WorkerCommand::OpenFile {
                        path: created.design_file,
                    });
                    self.last_notification = Some(Notification::info(format!(
                        "{}: {} ({})",
                        lang.t("New project created", "Yeni proje oluşturuldu"),
                        created.project_name,
                        created.project_dir.display()
                    )));
                }
                WorkerEvent::SearchResults { matches, error } => {
                    self.explorer_state.search_running = false;
                    self.explorer_state.search_results = matches;
                    self.explorer_state.search_error = error;
                }
                WorkerEvent::AiFormGenerated {
                    design,
                    form_name,
                    note,
                } => {
                    self.ai_form_busy = false;
                    self.ai_form_modal_open = false;
                    if let Some(doc) = &mut self.designer_doc {
                        doc.push_undo_snapshot();
                        doc.design = *design;
                        doc.select(Some(doc.design.root.id.clone()));
                        doc.mark_dirty();
                    } else {
                        let mut doc = DesignerDocument::new_empty(&form_name);
                        doc.design = *design;
                        doc.file_path = Some(
                            self.workspace_root
                                .join(format!("{form_name}.uidesign.json")),
                        );
                        doc.mark_dirty();
                        self.designer_doc = Some(doc);
                    }
                    self.center_mode = CenterMode::Designer;
                    self.toasts.success(note);
                }
                WorkerEvent::ToolchainDoctorReady(checks) => {
                    self.doctor_modal.loading = false;
                    self.doctor_modal.checks = checks;
                }
                WorkerEvent::AiCodeTaskFinished {
                    title,
                    result_text,
                    target,
                } => match target {
                    AiCodeTaskTarget::CodeModal => {
                        self.ai_code_modal.busy = false;
                        self.ai_code_modal.title = title;
                        self.ai_code_modal.result_text = result_text;
                    }
                    AiCodeTaskTarget::GitCommitBox => {
                        self.git_state.commit_message = result_text
                            .lines()
                            .next()
                            .unwrap_or(&result_text)
                            .trim()
                            .trim_matches('"')
                            .trim_matches('`')
                            .to_string();
                        self.toasts.success(lang.t(
                            "Commit message generated!",
                            "Commit mesajı önerisi hazırlandı!",
                        ));
                    }
                },
                WorkerEvent::Notification(notif) => {
                    match notif.level {
                        NotificationLevel::Error => self.toasts.error(notif.message.clone()),
                        NotificationLevel::Warning => self.toasts.warning(notif.message.clone()),
                        NotificationLevel::Info => {}
                    }
                    self.last_notification = Some(notif);
                }
            }
        }

        // 2. Tree-sitter background highlight results.
        while let Ok(res) = self.highlighter.receiver().try_recv() {
            if let Some(tab) = self.tabs.tab_mut(res.tab_id) {
                tab.set_highlight_spans(res.revision, res.spans);
            }
        }

        // 3. LSP events (status, diagnostics, completions).
        while let Ok(ev) = self.lsp_rx.try_recv() {
            match ev {
                LspEvent::StatusChanged { language, status } => {
                    if let LspStatus::Unavailable(ref msg) = status {
                        self.toasts.warning(format!("LSP ({language}): {msg}"));
                    }
                    self.lsp_statuses
                        .insert(language.to_ascii_lowercase(), status);
                }
                LspEvent::Diagnostics { file, diagnostics } => {
                    let key = normalize_diagnostic_key(&file);
                    if diagnostics.is_empty() {
                        self.diagnostics_by_file.remove(&key);
                    } else {
                        self.diagnostics_by_file.insert(key, diagnostics);
                    }
                }
                LspEvent::Completions {
                    request_id,
                    file,
                    items,
                } => {
                    let active_matches = self
                        .tabs
                        .active_tab()
                        .and_then(|t| t.path.as_deref())
                        .is_some_and(|p| {
                            normalize_diagnostic_key(p) == normalize_diagnostic_key(&file)
                        });
                    if active_matches {
                        self.completion_popup.show(request_id, items);
                    }
                }
                LspEvent::Definition { locations } => {
                    if let Some(loc) = locations.first() {
                        let path = loc.file.clone();
                        let pos = loc.range.start;
                        if let Some(existing_id) = self.tabs.find_by_path(&path) {
                            self.activate_tab_in_focused(existing_id);
                            if !self.split_panes.secondary_open
                                || self.split_panes.focused == PaneId::Primary
                            {
                                self.center_mode = CenterMode::Code;
                            }
                            self.pending_jump_cursor = Some(pos);
                        } else {
                            self.pending_jump_file = Some((path.clone(), pos));
                            self.worker.dispatch(WorkerCommand::OpenFile { path });
                        }
                    } else {
                        self.toasts.info(self.lang().t(
                            "No definition found at cursor.",
                            "İmleç konumunda tanım bulunamadı.",
                        ));
                    }
                }
                LspEvent::RenameEdits { edit } => {
                    if edit.changes.is_empty() {
                        self.toasts.info(self.lang().t(
                            "LSP returned no rename edits.",
                            "LSP yeniden adlandırma düzenlemesi döndürmedi.",
                        ));
                    } else {
                        let mut touched_files = 0usize;
                        for (file_path, edits) in edit.changes {
                            if edits.is_empty() {
                                continue;
                            }
                            if let Some(tab_id) = self.tabs.find_by_path(&file_path) {
                                if let Some(tab) = self.tabs.tab_mut(tab_id) {
                                    tab.edit_cache = apply_lsp_text_edits(&tab.edit_cache, &edits);
                                    let delta = tab.commit_cache_to_buffer();
                                    self.on_tab_modified(tab_id, delta);
                                    touched_files += 1;
                                }
                            } else if let Ok(raw) = std::fs::read_to_string(&file_path) {
                                let updated = apply_lsp_text_edits(&raw, &edits);
                                if std::fs::write(&file_path, updated).is_ok() {
                                    touched_files += 1;
                                }
                            }
                        }
                        self.toasts.success(match self.lang() {
                            UiLanguage::English => {
                                format!("Renamed symbol across {touched_files} file(s).")
                            }
                            UiLanguage::Turkish => {
                                format!("Sembol {touched_files} dosyada yeniden adlandırıldı.")
                            }
                        });
                    }
                }
                LspEvent::FormatEdits { file, edits } => {
                    if edits.is_empty() {
                        self.toasts.info(self.lang().t(
                            "Document is already formatted.",
                            "Belge zaten biçimlendirilmiş.",
                        ));
                    } else if let Some(tab_id) = self.tabs.find_by_path(&file) {
                        if let Some(tab) = self.tabs.tab_mut(tab_id) {
                            tab.edit_cache = apply_lsp_text_edits(&tab.edit_cache, &edits);
                            let delta = tab.commit_cache_to_buffer();
                            self.on_tab_modified(tab_id, delta);
                            self.toasts.success(self.lang().t(
                                "Formatted document via LSP.",
                                "Belge LSP ile biçimlendirildi.",
                            ));
                        }
                    }
                }
                LspEvent::References { locations } => {
                    self.lsp_references = locations;
                    self.settings.show_bottom_terminal = true;
                    self.terminal_state.active_tab = BottomPanelTab::References;
                    if self.lsp_references.is_empty() {
                        self.toasts.info(self.lang().t(
                            "No references found for symbol.",
                            "Sembol için referans bulunamadı.",
                        ));
                    }
                }
                LspEvent::CodeActions { actions, .. } => {
                    self.lsp_code_actions = actions;
                    if self.lsp_code_actions.is_empty() {
                        self.toasts.info(self.lang().t(
                            "No quick fixes / code actions available here.",
                            "Burada kullanılabilir hızlı düzeltme / kod eylemi yok.",
                        ));
                    } else {
                        self.code_actions_modal_open = true;
                    }
                }
                LspEvent::SignatureHelp { help } => {
                    self.lsp_signature_help = help;
                }
            }
        }

        // 4. Flush debounced LSP `didChange` notifications (200ms).
        let ready_paths: Vec<PathBuf> = self
            .pending_lsp_changes
            .iter()
            .filter(|(_, ts)| ts.elapsed() >= LSP_CHANGE_DEBOUNCE)
            .map(|(p, _)| p.clone())
            .collect();

        for path in ready_paths {
            self.pending_lsp_changes.remove(&path);
            if let Some(profile) = self.profiles.find_for_path(&path).cloned() {
                if let Some(tab_id) = self.tabs.find_by_path(&path) {
                    if let Some(tab) = self.tabs.tabs().iter().find(|t| t.id == tab_id) {
                        self.lsp_manager.did_change(
                            &profile,
                            path,
                            tab.buffer.text(),
                            tab.lsp_version,
                        );
                    }
                }
            }
        }

        // 5. Build & Run runner output stream events.
        while let Ok(ev) = self.runner_rx.try_recv() {
            match ev {
                RunnerEvent::Started {
                    label,
                    command_display,
                } => {
                    self.terminal_state.push_styled_output(
                        OutputLineStyle::Info,
                        format!("=== [{label}] $ {command_display} ==="),
                    );
                }
                RunnerEvent::OutputLine { stream, line } => {
                    self.terminal_state.push_output(stream, line);
                }
                RunnerEvent::Finished {
                    label,
                    exit_code,
                    elapsed_ms,
                    stopped,
                    is_final,
                } => {
                    if is_final {
                        self.process_runner.clear_finished();
                    }
                    if stopped {
                        self.terminal_state.push_styled_output(
                            OutputLineStyle::Stderr,
                            format!(
                                "=== [{label}] {} ({elapsed_ms} ms) ===",
                                lang.t("Stopped", "Durduruldu")
                            ),
                        );
                        self.toasts
                            .warning(format!("{label} {}.", lang.t("stopped", "durduruldu")));
                    } else {
                        let code = exit_code.unwrap_or(-1);
                        let style = if code == 0 {
                            OutputLineStyle::Success
                        } else {
                            OutputLineStyle::Error
                        };
                        self.terminal_state.push_styled_output(
                            style,
                            format!(
                                "=== [{label}] {}: {code} ({elapsed_ms} ms) ===",
                                lang.t("Exit code", "Çıkış kodu")
                            ),
                        );
                        if is_final {
                            if code == 0 {
                                self.toasts.success(format!(
                                    "{label} {} ({elapsed_ms} ms).",
                                    lang.t("completed", "tamamlandı")
                                ));
                            } else {
                                self.toasts.error(format!(
                                    "{label} {} ({}: {code}).",
                                    lang.t("failed", "başarısız"),
                                    lang.t("Exit code", "Çıkış kodu")
                                ));
                            }
                        }
                    }
                }
                RunnerEvent::Failed { label, reason } => {
                    self.process_runner.clear_finished();
                    self.terminal_state.push_styled_output(
                        OutputLineStyle::Error,
                        format!(
                            "=== [{label}] {}: {reason} ===",
                            lang.t("Failed to start", "Başlatılamadı")
                        ),
                    );
                    self.toasts.error(format!("{label}: {reason}"));
                    self.last_notification = Some(Notification::error(reason));
                }
            }
        }

        // 6. DAP debugger events.
        while let Ok(ev) = self.dap_rx.try_recv() {
            match ev {
                DapEvent::StatusChanged(status) => {
                    if let DapStatus::Paused {
                        file: Some(ref path),
                        line,
                        ..
                    } = status
                    {
                        let pos = LspPosition {
                            line: line.saturating_sub(1),
                            character: 0,
                        };
                        if let Some(existing_id) = self.tabs.find_by_path(path) {
                            self.activate_tab_in_focused(existing_id);
                            if !self.split_panes.secondary_open
                                || self.split_panes.focused == PaneId::Primary
                            {
                                self.center_mode = CenterMode::Code;
                            }
                            self.pending_jump_cursor = Some(pos);
                        } else if path.is_file() {
                            self.pending_jump_file = Some((path.clone(), pos));
                            self.worker
                                .dispatch(WorkerCommand::OpenFile { path: path.clone() });
                        }
                    }
                    if let DapStatus::Unavailable(ref msg) = status {
                        self.toasts.warning(msg.clone());
                        self.last_notification = Some(Notification::warning(msg.clone()));
                    }
                    self.dap_status = status;
                }
                DapEvent::Output { category, text } => {
                    let style = if category == "stderr" {
                        OutputLineStyle::Stderr
                    } else {
                        OutputLineStyle::Stdout
                    };
                    for line in text.lines() {
                        self.terminal_state
                            .push_styled_output(style, format!("[DAP] {line}"));
                    }
                }
                DapEvent::StackTrace(frames) => {
                    self.dap_stack = frames;
                }
                DapEvent::Locals(vars) => {
                    self.dap_locals = vars;
                }
                DapEvent::EvaluateResult {
                    expression, result, ..
                } => {
                    if let Some((_, val)) = self
                        .terminal_state
                        .watch_expressions
                        .iter_mut()
                        .find(|(e, _)| e == &expression)
                    {
                        *val = result;
                    } else {
                        self.terminal_state
                            .watch_expressions
                            .push((expression, result));
                    }
                }
                DapEvent::Terminated => {
                    self.dap_client.clear_terminated();
                    self.dap_stack.clear();
                    self.dap_locals.clear();
                }
            }
        }

        // 7. Workspace file watcher.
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

        // 7. Embedded PTY terminal events (primary + extra tabs).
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
        for (sess_opt, buf, running, _) in &mut self.extra_terminals {
            if let Some(session) = sess_opt {
                while let Ok(event) = session.receiver().try_recv() {
                    match event {
                        TerminalEvent::Output(chunk) => buf.append_output(&chunk),
                        TerminalEvent::Exited(msg) => {
                            *running = false;
                            buf.append_output("\n");
                            buf.append_output(&msg);
                            buf.append_output("\n");
                        }
                    }
                }
            }
        }

        // 8. Background Git worker events.
        while let Ok(ev) = self.git_worker.receiver().try_recv() {
            self.git_state.busy = false;
            match ev {
                GitEvent::StatusUpdated { status, branches } => {
                    self.git_state.availability = GitAvailability::Ready;
                    self.git_state.status = Some(status);
                    self.git_state.branches = branches;
                }
                GitEvent::NotARepository => {
                    self.git_state.availability = GitAvailability::NotARepository;
                    self.git_state.status = None;
                    self.git_state.branches.clear();
                }
                GitEvent::GitNotInstalled => {
                    self.git_state.availability = GitAvailability::GitNotInstalled;
                    self.git_state.status = None;
                    self.git_state.branches.clear();
                }
                GitEvent::DiffLoaded(diff) => {
                    self.git_state.active_diff = Some(diff);
                    self.center_mode = CenterMode::Code;
                }
                GitEvent::GutterDiffLoaded { file, markers } => {
                    self.git_gutter_by_file.insert(file, markers);
                }
                GitEvent::CommitSucceeded(summary) => {
                    self.git_state.commit_message.clear();
                    self.git_state.active_diff = None;
                    self.toasts.success(summary.clone());
                    self.last_notification = Some(Notification::info(summary));
                }
                GitEvent::OperationMessage(notif) => {
                    self.toasts.success(notif.message.clone());
                    self.last_notification = Some(notif);
                }
                GitEvent::Error(msg) => {
                    if self.git_state.status.is_none() {
                        self.git_state.availability = GitAvailability::Error(msg.clone());
                    }
                    self.toasts.error(msg.clone());
                    self.last_notification = Some(Notification::error(msg));
                }
            }
        }

        // 9. Background self-updater events.
        while let Ok(ev) = self.update_worker.receiver().try_recv() {
            match ev {
                UpdateEvent::UpToDate { silent } => {
                    self.update_state = UpdateUiState::Idle;
                    if !silent {
                        let msg = match lang {
                            UiLanguage::English => {
                                format!("Formix is up to date (v{CURRENT_VERSION}).")
                            }
                            UiLanguage::Turkish => {
                                format!("Formix güncel (v{CURRENT_VERSION}).")
                            }
                        };
                        self.toasts.info(msg.clone());
                        self.last_notification = Some(Notification::info(msg));
                    }
                }
                UpdateEvent::UpdateAvailable { info, silent } => {
                    let msg = match lang {
                        UiLanguage::English => format!(
                            "New release available: {}! Click 'Update' at the top right.",
                            info.tag_name
                        ),
                        UiLanguage::Turkish => format!(
                            "Yeni sürüm hazır: {}! Sağ üstteki 'Güncelle' butonuna tıklayın.",
                            info.tag_name
                        ),
                    };
                    self.update_state = UpdateUiState::Available(info);
                    if !silent {
                        self.toasts.success(msg.clone());
                    } else {
                        self.toasts.info(msg.clone());
                    }
                    self.last_notification = Some(Notification::info(msg));
                }
                UpdateEvent::Progress(step) => {
                    self.update_state = UpdateUiState::Installing(step);
                }
                UpdateEvent::ReadyToRestart(msg) => {
                    self.toasts.success(msg.clone());
                    self.last_notification = Some(Notification::info(msg));
                    self.pending_restart_for_update = true;
                }
                UpdateEvent::Error { message, silent } => {
                    self.update_state = UpdateUiState::Idle;
                    if !silent {
                        self.toasts.error(message.clone());
                        self.last_notification = Some(Notification::error(message));
                    }
                }
            }
        }

        // 10. Debounced auto-save for modified tabs when enabled in settings.
        if self.settings.auto_save && !self.pending_auto_saves.is_empty() {
            let now = Instant::now();
            let ready: Vec<PathBuf> = self
                .pending_auto_saves
                .iter()
                .filter_map(|(p, t)| {
                    if now.duration_since(*t) >= AUTO_SAVE_DEBOUNCE {
                        Some(p.clone())
                    } else {
                        None
                    }
                })
                .collect();
            for path in ready {
                self.pending_auto_saves.remove(&path);
                if let Some(tab_id) = self.tabs.find_by_path(&path) {
                    if let Some(tab) = self.tabs.tabs().iter().find(|t| t.id == tab_id) {
                        if tab.is_dirty() {
                            self.worker.dispatch(WorkerCommand::SaveFile {
                                path,
                                content: tab.buffer.text(),
                            });
                        }
                    }
                }
            }
        }
    }

    fn activate_tab_in_focused(&mut self, id: TabId) {
        self.split_panes.open_in_focused(id);
        self.tabs.set_active(id);
    }

    fn dispose_orphaned_tab(&mut self, id: TabId) {
        if let Some(closed) = self.tabs.close_tab(id) {
            self.highlighter.remove_tab(id);
            if let Some(path) = closed.path {
                if self
                    .designer_doc
                    .as_ref()
                    .and_then(|d| d.file_path.as_deref())
                    == Some(path.as_path())
                {
                    self.designer_doc = None;
                    self.designer_canvas.dragging_toolbox_kind = None;
                    if self.center_mode == CenterMode::Designer {
                        self.center_mode = CenterMode::Code;
                    }
                }
                self.pending_lsp_changes.remove(&path);
                self.pending_auto_saves.remove(&path);
                if let Some(profile) = self.profiles.find_for_path(&path).cloned() {
                    self.lsp_manager.did_close(&profile, path);
                }
            }
        }
    }

    fn force_close_tab_in_pane(&mut self, pane: PaneId, id: TabId) {
        let orphaned = self.split_panes.close_tab_in_pane(pane, id);
        if orphaned {
            self.dispose_orphaned_tab(id);
        }
        if let Some(next_id) = self.split_panes.focused_active() {
            self.tabs.set_active(next_id);
        }
    }

    fn request_close_tab_in_pane(&mut self, pane: PaneId, id: TabId) {
        let other = match pane {
            PaneId::Primary => PaneId::Secondary,
            PaneId::Secondary => PaneId::Primary,
        };
        let also_in_other = self.split_panes.tabs_for(other).contains(&id);
        let is_dirty = self
            .tabs
            .tabs()
            .iter()
            .find(|t| t.id == id)
            .is_some_and(|t| t.is_dirty());

        if !also_in_other && is_dirty {
            self.pending_close_dirty = Some((pane, id));
        } else {
            self.force_close_tab_in_pane(pane, id);
        }
    }

    fn render_dirty_close_modal(&mut self, ctx: &egui::Context) {
        let Some((pane, tab_id)) = self.pending_close_dirty else {
            return;
        };
        let lang = self.lang();
        let title = self
            .tabs
            .tabs()
            .iter()
            .find(|t| t.id == tab_id)
            .map(|t| t.title.clone())
            .unwrap_or_else(|| lang.t("File", "Dosya").to_string());
        let has_path = self
            .tabs
            .tabs()
            .iter()
            .find(|t| t.id == tab_id)
            .is_some_and(|t| t.path.is_some());

        let mut close_modal = false;
        egui::Window::new(lang.t("Unsaved Changes", "Kaydedilmemiş Değişiklikler"))
            .id(egui::Id::new("formix_dirty_close_modal"))
            .collapsible(false)
            .resizable(false)
            .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
            .show(ctx, |ui| {
                ui.label(match lang {
                    UiLanguage::English => format!(
                        "'{title}' has unsaved changes. Would you like to save before closing?"
                    ),
                    UiLanguage::Turkish => format!(
                        "'{title}' dosyasında kaydedilmemiş değişiklikler var. Kapatmadan önce kaydetmek ister misiniz?"
                    ),
                });
                ui.add_space(10.0);
                ui.horizontal(|ui| {
                    if has_path
                        && ui
                            .button(lang.t("Save & Close", "Kaydet ve Kapat"))
                            .clicked()
                    {
                        self.split_panes
                            .set_active_in_pane(PaneId::Primary, tab_id);
                        self.tabs.set_active(tab_id);
                        self.save_active_tab();
                        self.force_close_tab_in_pane(pane, tab_id);
                        close_modal = true;
                    }
                    if ui
                        .button(lang.t("Close Without Saving", "Kaydetmeden Kapat"))
                        .clicked()
                    {
                        self.force_close_tab_in_pane(pane, tab_id);
                        close_modal = true;
                    }
                    if ui.button(lang.t("Cancel", "İptal")).clicked() {
                        close_modal = true;
                    }
                });
            });

        if close_modal {
            self.pending_close_dirty = None;
        }
    }

    fn render_designer_in_ui(&mut self, ui: &mut egui::Ui, palette: &ThemePalette) {
        let workspace_forms: Vec<PathBuf> = self
            .indexed_files
            .iter()
            .filter(|f| is_uidesign_file(&f.path))
            .map(|f| f.path.clone())
            .collect();

        let designer_action = if let Some(doc) = &mut self.designer_doc {
            render_designer_panel(
                ui,
                doc,
                &mut self.designer_canvas,
                &self.profiles,
                &workspace_forms,
                &self.component_lib,
                self.settings.theme,
                self.settings.language,
                palette,
            )
        } else {
            render_empty_designer_panel(ui, self.settings.language, palette)
        };

        if designer_action.switch_to_code {
            self.sync_designer_to_code_tab();
            self.center_mode = CenterMode::Code;
        }
        if designer_action.save_design {
            self.save_active_design();
        }
        if designer_action.new_form {
            self.open_new_form_modal();
        }
        if let Some(tpl) = designer_action.apply_template {
            self.apply_designer_template(tpl);
        }
        if let Some(path) = designer_action.open_form_path {
            self.worker.dispatch(WorkerCommand::OpenFile { path });
        }
        if designer_action.open_ai_prompt {
            self.ai_form_modal_open = true;
            self.ai_form_focus = true;
        }
        if designer_action.open_html_import {
            self.html_import_modal_open = true;
        }
        if designer_action.open_live_preview {
            if let Some(doc) = &self.designer_doc {
                self.live_preview.open_for(&doc.design);
            }
        }
        if designer_action.export_svg {
            if let Some(doc) = &self.designer_doc {
                let svg = ide_designer::export_design_to_svg(&doc.design);
                let out_path = doc
                    .file_path
                    .as_deref()
                    .and_then(|p| p.parent())
                    .unwrap_or(&self.workspace_root)
                    .join(format!("{}.svg", doc.design.name));
                match std::fs::write(&out_path, &svg) {
                    Ok(()) => {
                        self.toasts.success(format!(
                            "{} {}",
                            self.lang().t("Exported SVG:", "SVG dışa aktarıldı:"),
                            out_path.display()
                        ));
                    }
                    Err(err) => {
                        self.toasts.error(format!("SVG export failed: {err}"));
                    }
                }
            }
        }
        if designer_action.export_markdown {
            if let Some(doc) = &self.designer_doc {
                let md = ide_designer::export_design_to_markdown(&doc.design);
                let out_path = doc
                    .file_path
                    .as_deref()
                    .and_then(|p| p.parent())
                    .unwrap_or(&self.workspace_root)
                    .join(format!("{}_spec.md", doc.design.name));
                match std::fs::write(&out_path, &md) {
                    Ok(()) => {
                        self.toasts.success(format!(
                            "{} {}",
                            self.lang()
                                .t("Exported Spec:", "Spesifikasyon dışa aktarıldı:"),
                            out_path.display()
                        ));
                        self.worker
                            .dispatch(WorkerCommand::OpenFile { path: out_path });
                    }
                    Err(err) => {
                        self.toasts.error(format!("Markdown export failed: {err}"));
                    }
                }
            }
        }
        if let Some(idx) = designer_action.insert_component_idx {
            if let Some(doc) = &mut self.designer_doc {
                let offset = 24.0 + (doc.design.root.children.len() as f32 % 5.0) * 16.0;
                if let Some(new_id) = self
                    .component_lib
                    .instantiate_into(doc, idx, offset, offset)
                {
                    self.toasts.success(match self.lang() {
                        UiLanguage::English => format!("Inserted component ({new_id})."),
                        UiLanguage::Turkish => format!("Bileşen eklendi ({new_id})."),
                    });
                }
            }
        }
        if designer_action.save_selected_as_component {
            if let Some(doc) = &self.designer_doc {
                if let Some(node) = doc.selected_widget().cloned() {
                    let comp_name = if !node.text.trim().is_empty() {
                        format!("{} ({})", node.text.trim(), node.id)
                    } else {
                        node.id.clone()
                    };
                    self.component_lib.save_from_widget(
                        comp_name.clone(),
                        format!("Saved from {}", doc.design.name),
                        &node,
                    );
                    let _ = self.component_lib.save_for_workspace(&self.workspace_root);
                    self.toasts.success(match self.lang() {
                        UiLanguage::English => format!("Saved reusable component '{comp_name}'."),
                        UiLanguage::Turkish => {
                            format!("Yeniden kullanılabilir bileşen kaydedildi: '{comp_name}'.")
                        }
                    });
                }
            }
        }
        if designer_action.generate_code {
            self.trigger_codegen(false);
        }
        if designer_action.generate_and_open_stub {
            if let Some(doc) = &self.designer_doc {
                if let Some(path) = doc.file_path.clone() {
                    if let Ok(json) = doc.to_json_pretty() {
                        self.worker.dispatch(WorkerCommand::SaveFile {
                            path,
                            content: json,
                        });
                    }
                }
            }
            self.trigger_codegen(true);
        }
        if let Some(err) = designer_action.notification_error {
            self.last_notification = Some(Notification::warning(err));
        }
    }

    fn render_code_pane(&mut self, ui: &mut egui::Ui, pane: PaneId, palette: &ThemePalette) {
        let pane_tabs: Vec<TabId> = self.split_panes.tabs_for(pane).to_vec();
        let pane_active = self.split_panes.active_for(pane);
        let is_focused = self.split_panes.focused == pane;
        let split_open = self.split_panes.secondary_open;

        let pane_path = pane_active
            .and_then(|id| self.tabs.tabs().iter().find(|t| t.id == id))
            .and_then(|t| t.path.clone());

        let active_diags: Vec<Diagnostic> = pane_path
            .as_deref()
            .and_then(|p| self.diagnostics_by_file.get(&normalize_diagnostic_key(p)))
            .cloned()
            .unwrap_or_default();

        let active_breakpoints: Vec<u32> = pane_path
            .as_deref()
            .map(|p| self.breakpoints.lines_for(p))
            .unwrap_or_default();
        let paused_line: Option<u32> = match (&self.dap_status, pane_path.as_deref()) {
            (
                DapStatus::Paused {
                    file: Some(paused_file),
                    line,
                    ..
                },
                Some(cur_path),
            ) if normalize_diagnostic_key(paused_file) == normalize_diagnostic_key(cur_path) => {
                Some(*line)
            }
            _ => None,
        };

        let empty_gutter = HashMap::new();
        let pane_git_gutter = pane_path
            .as_deref()
            .and_then(|p| p.strip_prefix(&self.workspace_root).ok())
            .map(|rel| rel.to_string_lossy().replace('\\', "/"))
            .and_then(|rel| self.git_gutter_by_file.get(&rel))
            .unwrap_or(&empty_gutter);

        let prev_mode = self.center_mode;
        let editor_action = render_editor_panel(
            ui,
            pane,
            &pane_tabs,
            pane_active,
            is_focused,
            split_open,
            &self.workspace_root,
            &mut self.tabs,
            &self.profiles,
            &active_diags,
            &active_breakpoints,
            pane_git_gutter,
            if is_focused {
                self.lsp_signature_help.as_ref()
            } else {
                None
            },
            paused_line,
            &mut self.completion_popup,
            &mut self.editor_find,
            &mut self.pending_jump_cursor,
            &mut self.center_mode,
            self.settings.show_line_numbers,
            self.settings.word_wrap,
            self.settings.editor_font_size,
            self.settings.tab_width,
            self.settings.language,
            palette,
        );

        if pane == PaneId::Primary
            && prev_mode == CenterMode::Code
            && self.center_mode == CenterMode::Designer
        {
            self.sync_code_tab_to_designer();
            self.explorer_state.active_tab = LeftPanelTab::Toolbox;
        }

        self.apply_editor_action(pane, editor_action);
    }

    fn apply_editor_action(&mut self, pane: PaneId, action: EditorAction) {
        if action.focus_pane {
            self.split_panes.set_focused(pane);
            if let Some(id) = self.split_panes.active_for(pane) {
                self.tabs.set_active(id);
            }
        }
        if let Some(id) = action.select_tab {
            self.split_panes.set_active_in_pane(pane, id);
            self.tabs.set_active(id);
        }
        if let Some(id) = action.close_tab {
            self.request_close_tab_in_pane(pane, id);
        }
        if let Some(keep_id) = action.close_others {
            let orphaned = self.split_panes.close_others_in_pane(pane, keep_id);
            for oid in orphaned {
                self.dispose_orphaned_tab(oid);
            }
            self.tabs.set_active(keep_id);
        }
        if action.close_all {
            let orphaned = self.split_panes.close_all_in_pane(pane);
            for oid in orphaned {
                self.dispose_orphaned_tab(oid);
            }
        }
        if let Some(id) = action.split_right {
            self.split_panes.split_right(id);
            self.tabs.set_active(id);
        }
        if action.toggle_split {
            self.split_panes.toggle_split(self.tabs.active_id());
        }
        if action.close_secondary {
            self.split_panes.close_secondary_pane();
        }
        if let Some(copied) = action.copied_path {
            let msg = format!(
                "{}: {copied}",
                self.lang().t("Path copied", "Yol kopyalandı")
            );
            self.toasts.info(msg.clone());
            self.last_notification = Some(Notification::info(msg));
        }
        if action.new_untitled {
            self.open_new_file_modal();
        }
        if action.save_active {
            if let Some(id) = self.split_panes.active_for(pane) {
                self.tabs.set_active(id);
            }
            self.save_active_tab();
        }
        if action.undo {
            if let Some(id) = self.split_panes.active_for(pane) {
                self.tabs.set_active(id);
            }
            if let Some(tab) = self.tabs.active_tab_mut() {
                if tab.undo() {
                    let id = tab.id;
                    self.on_tab_modified(id, None);
                }
            }
        }
        if action.redo {
            if let Some(id) = self.split_panes.active_for(pane) {
                self.tabs.set_active(id);
            }
            if let Some(tab) = self.tabs.active_tab_mut() {
                if tab.redo() {
                    let id = tab.id;
                    self.on_tab_modified(id, None);
                }
            }
        }
        if let Some((tab_id, delta)) = action.text_edited {
            self.on_tab_modified(tab_id, delta);
        }
        if let Some((bp_path, line_1)) = action.toggle_breakpoint {
            self.breakpoints.toggle(&bp_path, line_1);
            if self.dap_client.is_active() {
                let lines = self.breakpoints.lines_for(&bp_path);
                self.dap_client.send(DapCommand::SetBreakpoints {
                    file: bp_path,
                    lines,
                });
            }
        }
        if let Some(cursor_char_idx) = action.trigger_completion {
            if let Some(tab_id) = self.split_panes.active_for(pane) {
                if let Some(tab) = self.tabs.tabs().iter().find(|t| t.id == tab_id) {
                    if let Some(path) = tab.path.clone() {
                        if let Some(profile) = self.profiles.find_for_path(&path).cloned() {
                            let text = tab.buffer.text();
                            let version = tab.lsp_version;
                            self.pending_lsp_changes.remove(&path);
                            self.lsp_manager.did_change(
                                &profile,
                                path.clone(),
                                text.clone(),
                                version,
                            );

                            let byte_off = char_index_to_utf8_offset(&text, cursor_char_idx);
                            let pos = utf8_to_lsp_position(&text, byte_off);
                            if let Some(req_id) =
                                self.lsp_manager.request_completion(&profile, path, pos)
                            {
                                self.completion_popup.request_id = req_id;
                            }
                        }
                    }
                }
            }
        }
    }

    fn apply_and_save_settings(&mut self, ctx: &egui::Context) {
        self.settings.sanitize();
        self.worker.set_language(self.settings.language);
        self.git_worker.set_language(self.settings.language);
        self.update_worker.set_language(self.settings.language);
        apply_theme(ctx, self.settings.theme);
        ctx.set_zoom_factor(self.settings.ui_scale);
        if let Some(doc) = &mut self.designer_doc {
            doc.design.grid_size = self.settings.designer_grid_size;
            doc.design.snap_to_grid = self.settings.designer_snap_to_grid;
        }
        self.designer_canvas.auto_generate_on_save = self.settings.designer_auto_codegen_on_save;
        if let Err(err) = self.settings.save() {
            warn!("Failed to persist settings: {}", err);
            self.last_notification = Some(Notification::warning(err));
        }
    }

    fn handle_git_action(&mut self, action: GitPanelAction) {
        let repo_dir = self.workspace_root.clone();
        if action.refresh {
            self.git_state.busy = true;
            self.git_worker.dispatch(GitCommand::Refresh { repo_dir });
            return;
        }
        if action.init_repo {
            self.git_state.busy = true;
            self.git_worker.dispatch(GitCommand::Init { repo_dir });
            return;
        }
        if let Some(file) = action.stage_file {
            self.git_state.busy = true;
            self.git_worker
                .dispatch(GitCommand::Stage { repo_dir, file });
            return;
        }
        if let Some(file) = action.unstage_file {
            self.git_state.busy = true;
            self.git_worker
                .dispatch(GitCommand::Unstage { repo_dir, file });
            return;
        }
        if action.stage_all {
            self.git_state.busy = true;
            self.git_worker.dispatch(GitCommand::StageAll { repo_dir });
            return;
        }
        if let Some((file, untracked)) = action.discard_file {
            self.git_state.busy = true;
            self.git_worker.dispatch(GitCommand::Discard {
                repo_dir,
                file,
                untracked,
            });
            return;
        }
        if let Some(message) = action.commit {
            self.git_state.busy = true;
            self.git_worker
                .dispatch(GitCommand::Commit { repo_dir, message });
            return;
        }
        if action.ai_commit_message {
            if let Some(st) = &self.git_state.status {
                let fallback = generate_offline_commit_message(st);
                let changed_files: Vec<String> = st
                    .staged
                    .iter()
                    .chain(st.unstaged.iter())
                    .chain(st.untracked.iter())
                    .take(20)
                    .map(|e| format!("{:?}: {}", e.status, e.path))
                    .collect();
                self.worker.dispatch(WorkerCommand::RunAiCodeTask {
                    title: "AI Commit Message".to_string(),
                    system_prompt: "Write a concise single-line Conventional Commit message (e.g. feat(ui): add datagrid). Return only the commit message line without quotes or markdown.".to_string(),
                    user_prompt: format!("Changed files:\n{}", changed_files.join("\n")),
                    provider: self.settings.ai_provider,
                    endpoint: self.settings.ai_endpoint.clone(),
                    model: self.settings.ai_model.clone(),
                    api_key: self.settings.ai_api_key.clone(),
                    fallback_text: fallback,
                    target: AiCodeTaskTarget::GitCommitBox,
                });
            }
            return;
        }
        if action.push {
            self.git_state.busy = true;
            self.git_worker.dispatch(GitCommand::Push { repo_dir });
            return;
        }
        if action.pull {
            self.git_state.busy = true;
            self.git_worker.dispatch(GitCommand::Pull { repo_dir });
            return;
        }
        if let Some(branch) = action.checkout_branch {
            self.git_state.busy = true;
            self.git_worker
                .dispatch(GitCommand::Checkout { repo_dir, branch });
            return;
        }
        if let Some(branch) = action.create_branch {
            self.git_state.busy = true;
            self.git_worker
                .dispatch(GitCommand::CreateBranch { repo_dir, branch });
            return;
        }
        if action.stash_push {
            self.git_state.busy = true;
            self.git_worker.dispatch(GitCommand::StashPush { repo_dir });
            return;
        }
        if action.stash_pop {
            self.git_state.busy = true;
            self.git_worker.dispatch(GitCommand::StashPop { repo_dir });
            return;
        }
        if let Some((file, staged, untracked)) = action.open_diff {
            self.git_state.busy = true;
            self.git_worker.dispatch(GitCommand::Diff {
                repo_dir,
                file,
                staged,
                untracked,
            });
        }
    }

    fn on_tab_modified(&mut self, tab_id: TabId, delta: Option<TextEditDelta>) {
        if let Some(tab) = self.tabs.tabs().iter().find(|t| t.id == tab_id) {
            if let Some(grammar) = tab.grammar_name.clone() {
                self.highlighter.request_parse(
                    tab_id,
                    grammar,
                    tab.buffer.revision(),
                    tab.buffer.text(),
                    delta,
                );
            }
            if let Some(path) = tab.path.clone() {
                let now = Instant::now();
                let _ = self.recovery_manager.save_draft(&path, &tab.edit_cache);
                self.pending_lsp_changes.insert(path.clone(), now);
                if self.settings.auto_save {
                    self.pending_auto_saves.insert(path, now);
                }
            }
        }
    }

    fn save_active_design(&mut self) {
        let Some(doc) = &self.designer_doc else {
            return;
        };
        let Some(path) = doc.file_path.clone() else {
            let default_name = format!("{}.uidesign.json", doc.design.name);
            self.new_file_modal_open = true;
            self.new_file_modal_input = default_name;
            self.new_file_modal_focus = true;
            self.save_design_on_create = true;
            return;
        };

        match doc.to_json_pretty() {
            Ok(json) => {
                if let Some(tab_id) = self.tabs.find_by_path(&path) {
                    if let Some(tab) = self.tabs.tab_mut(tab_id) {
                        tab.edit_cache = json.clone();
                        tab.commit_cache_to_buffer();
                    }
                }
                self.worker.dispatch(WorkerCommand::SaveFile {
                    path,
                    content: json,
                });
                if self.designer_canvas.auto_generate_on_save {
                    self.trigger_codegen(false);
                }
            }
            Err(err) => {
                self.last_notification = Some(Notification::error(format!(
                    "{}: {err}",
                    self.lang().t(
                        "Failed to serialize form design",
                        "Form tasarımı serileştirilemedi"
                    )
                )));
            }
        }
    }

    fn trigger_codegen(&mut self, open_user_stub: bool) {
        let Some(doc) = &self.designer_doc else {
            let msg = self
                .lang()
                .t(
                    "Open or create a .uidesign.json form before generating code.",
                    "Kod üretmeden önce bir .uidesign.json formu açın veya oluşturun.",
                )
                .to_string();
            self.toasts.warning(msg.clone());
            self.last_notification = Some(Notification::warning(msg));
            return;
        };

        let output_dir = doc
            .file_path
            .as_deref()
            .and_then(Path::parent)
            .filter(|p| !p.as_os_str().is_empty())
            .map(Path::to_path_buf)
            .unwrap_or_else(|| self.workspace_root.clone());

        let form_name = if doc.design.name.trim().is_empty() {
            "MainForm".to_string()
        } else {
            doc.design.name.clone()
        };

        self.worker.dispatch(WorkerCommand::GenerateCode {
            target_id: self.designer_canvas.selected_codegen_target.clone(),
            form_name,
            design: Box::new(doc.design.clone()),
            output_dir,
            open_user_stub,
        });
    }

    fn sync_designer_to_code_tab(&mut self) {
        if let Some(doc) = &self.designer_doc {
            if let Some(path) = doc.file_path.clone() {
                if let Ok(json) = doc.to_json_pretty() {
                    if let Some(tab_id) = self.tabs.find_by_path(&path) {
                        if let Some(tab) = self.tabs.tab_mut(tab_id) {
                            tab.edit_cache = json;
                            tab.commit_cache_to_buffer();
                        }
                        self.split_panes.set_active_in_pane(PaneId::Primary, tab_id);
                        self.tabs.set_active(tab_id);
                    }
                }
            }
        }
    }

    fn sync_code_tab_to_designer(&mut self) {
        if let Some(tab) = self.tabs.active_tab() {
            if let Some(path) = tab.path.as_deref() {
                if is_uidesign_file(path) {
                    let raw = tab.buffer.text();
                    if let Ok(doc) = DesignerDocument::from_json(&raw, Some(path.to_path_buf())) {
                        self.designer_doc = Some(doc);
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
            self.last_notification = Some(Notification::warning(self.lang().t(
                "Untitled buffers do not have a path yet. Create a named file in Explorer first.",
                "Adsız tamponların henüz bir dosya yolu yok. Önce Gezginden adlandırılmış bir dosya oluşturun.",
            )));
            return;
        };
        let content = tab.buffer.text();
        self.worker
            .dispatch(WorkerCommand::SaveFile { path, content });
    }

    fn trigger_build(&mut self, also_run: bool) {
        let lang = self.lang();
        // Auto-save active Designer form (and regenerate designer code) before building/running.
        if self.center_mode == CenterMode::Designer {
            if let Some(doc) = &mut self.designer_doc {
                if doc.is_dirty() {
                    if let Some(path) = doc.file_path.clone() {
                        if let Ok(json) = doc.to_json_pretty() {
                            if let Err(err) = ide_fs::write_string_to_file(&path, &json) {
                                self.last_notification = Some(Notification::error(format!(
                                    "{}: {err}",
                                    lang.t(
                                        "Could not save form before build",
                                        "Derleme öncesi form kaydedilemedi"
                                    )
                                )));
                                return;
                            }
                            doc.mark_saved();
                        }
                        let output_dir = path
                            .parent()
                            .filter(|p| !p.as_os_str().is_empty())
                            .map(Path::to_path_buf)
                            .unwrap_or_else(|| self.workspace_root.clone());
                        let reg = ide_codegen::CodegenRegistry::with_builtin_generators();
                        if let Ok(files) = reg.generate(
                            &self.designer_canvas.selected_codegen_target,
                            &doc.design,
                            &doc.design.name,
                        ) {
                            let _ = ide_codegen::write_generated_files(&output_dir, &files);
                        }
                    }
                }
            }
        }

        // Save dirty active code tab synchronously before launching compiler.
        if let Some(tab) = self.tabs.active_tab() {
            if let Some(path) = tab.path.clone() {
                if tab.is_dirty() {
                    let content = tab.buffer.text();
                    if let Err(err) = ide_fs::write_string_to_file(&path, &content) {
                        self.last_notification = Some(Notification::error(format!(
                            "{}: {err}",
                            lang.t(
                                "Could not save file before build",
                                "Derleme öncesi dosya kaydedilemedi"
                            )
                        )));
                        return;
                    }
                    self.tabs.mark_saved_by_path(&path);
                }
            }
        }

        // 1. Project-level build systems (`.csproj` or `CMakeLists.txt`) work even from Designer tab!
        match detect_project_steps(&self.workspace_root, also_run) {
            Ok(Some(steps)) => {
                self.settings.show_bottom_terminal = true;
                self.terminal_state.active_tab = BottomPanelTab::Output;
                self.process_runner
                    .start_steps(steps, self.workspace_root.clone());
                return;
            }
            Ok(None) => {}
            Err(err) => {
                self.last_notification = Some(Notification::error(err.to_string()));
                return;
            }
        }

        // 2. Fall back to single-file language profile commands.
        let Some(tab) = self.tabs.active_tab() else {
            self.last_notification = Some(Notification::warning(lang.t(
                "Open a project or source file before building.",
                "Derlemek için önce bir proje veya kaynak dosya açın.",
            )));
            return;
        };
        let Some(path) = tab.path.clone() else {
            self.last_notification = Some(Notification::warning(lang.t(
                "Cannot build an unsaved tab. Create a file in Explorer first.",
                "Kaydedilmemiş sekme derlenemez. Önce Gezginden bir dosya oluşturun.",
            )));
            return;
        };
        let Some(profile) = self.profiles.find_for_path(&path).cloned() else {
            self.last_notification = Some(Notification::warning(match lang {
                UiLanguage::English => format!("No language profile matched '{}'.", path.display()),
                UiLanguage::Turkish => format!(
                    "'{}' uzantısı için tanımlı dil profili bulunamadı.",
                    path.display()
                ),
            }));
            return;
        };

        let ctx = CommandContext::new(self.workspace_root.clone(), Some(path));
        let mut steps = Vec::new();
        let build_word = lang.t("Build", "Derle");
        let run_word = lang.t("Run", "Çalıştır");

        if also_run {
            let run_spec = match BuildTaskSpec::from_profile_run(&profile, &ctx) {
                Ok(s) => s,
                Err(err) => {
                    self.last_notification = Some(Notification::error(err.to_string()));
                    return;
                }
            };

            // `dotnet run` builds automatically; for C/C++ build first then execute binary.
            let is_self_building_run = run_spec.command.program.eq_ignore_ascii_case("dotnet");
            if !is_self_building_run {
                match BuildTaskSpec::from_profile_build(&profile, &ctx) {
                    Ok(build_spec) => {
                        steps.push((
                            format!("{build_word} ({})", profile.name),
                            build_spec.command,
                        ));
                    }
                    Err(err) => {
                        self.last_notification = Some(Notification::error(err.to_string()));
                        return;
                    }
                }
            }
            steps.push((format!("{run_word} ({})", profile.name), run_spec.command));
        } else {
            match BuildTaskSpec::from_profile_build(&profile, &ctx) {
                Ok(build_spec) => {
                    steps.push((
                        format!("{build_word} ({})", profile.name),
                        build_spec.command,
                    ));
                }
                Err(err) => {
                    self.last_notification = Some(Notification::error(err.to_string()));
                    return;
                }
            }
        }

        self.settings.show_bottom_terminal = true;
        self.terminal_state.active_tab = BottomPanelTab::Output;
        self.process_runner
            .start_steps(steps, self.workspace_root.clone());
    }

    fn stop_running_process(&mut self) {
        let lang = self.lang();
        if self.dap_client.is_active() {
            self.dap_client.stop();
            self.dap_status = DapStatus::Terminated;
            self.dap_stack.clear();
            self.dap_locals.clear();
            self.last_notification = Some(Notification::info(lang.t(
                "Debug session stopped.",
                "Hata ayıklama oturumu durduruldu.",
            )));
            return;
        }
        if self.process_runner.stop() {
            self.last_notification = Some(Notification::info(lang.t(
                "Stopping running process...",
                "Çalışan süreç durduruluyor...",
            )));
        }
    }

    fn start_debug_session(&mut self) {
        let lang = self.lang();
        let active_path = self.tabs.active_tab().and_then(|t| t.path.clone());
        let profile_opt = active_path
            .as_deref()
            .and_then(|p| self.profiles.find_for_path(p))
            .cloned()
            .or_else(|| {
                self.profiles
                    .profiles()
                    .iter()
                    .find(|p| p.dap_command.is_some())
                    .cloned()
            });

        let Some(profile) = profile_opt else {
            self.last_notification = Some(Notification::warning(lang.t(
                "No DAP-enabled language profile found for the active file or workspace.",
                "Aktif dosya veya çalışma alanı için DAP destekli dil profili bulunamadı.",
            )));
            return;
        };

        let ctx = CommandContext::new(self.workspace_root.clone(), active_path.clone());
        let program_path = active_path
            .as_deref()
            .and_then(|p| p.file_stem().and_then(|s| s.to_str()))
            .map(|stem| {
                self.workspace_root
                    .join(format!("{stem}{}", ide_runner::default_exe_ext()))
            })
            .or_else(|| {
                BuildTaskSpec::from_profile_run(&profile, &ctx)
                    .ok()
                    .map(|s| PathBuf::from(s.command.program))
            })
            .unwrap_or_else(|| self.workspace_root.clone());

        match DapLaunchConfig::from_profile(
            &profile,
            program_path,
            self.workspace_root.clone(),
            self.breakpoints.all_map(),
        ) {
            Ok(cfg) => {
                self.dap_stack.clear();
                self.dap_locals.clear();
                self.settings.show_bottom_terminal = true;
                self.terminal_state.active_tab = BottomPanelTab::Debug;
                self.dap_client.start(cfg);
            }
            Err(err) => {
                self.dap_status = DapStatus::Unavailable(err.to_string());
                self.last_notification = Some(Notification::warning(err.to_string()));
            }
        }
    }

    fn switch_workspace(&mut self, new_root: PathBuf) {
        let lang = self.lang();
        if !new_root.exists() || !new_root.is_dir() {
            let msg = format!(
                "{}: {}",
                lang.t(
                    "Workspace folder not found",
                    "Çalışma alanı klasörü bulunamadı"
                ),
                new_root.display()
            );
            self.toasts.error(msg.clone());
            self.last_notification = Some(Notification::error(msg));
            return;
        }

        info!("Switching workspace to {:?}", new_root);
        self.workspace_root = new_root.clone();
        self.app_state.record_workspace(new_root.clone());
        let _ = self.app_state.save();
        self.explorer_state.workspace_input = new_root.display().to_string();
        self.explorer_state.search_results.clear();
        self.explorer_state.search_error = None;
        self.explorer_state.search_running = false;
        self.file_tree = None;
        self.designer_doc = None;
        self.designer_canvas.dragging_toolbox_kind = None;
        self.center_mode = CenterMode::Code;
        self.indexed_files.clear();
        self.diagnostics_by_file.clear();
        self.lsp_statuses.clear();
        self.lsp_manager.set_workspace_root(new_root.clone());
        self.worker.dispatch(WorkerCommand::ScanWorkspace {
            root: new_root.clone(),
        });
        self.git_state = GitPanelState::default();
        self.git_worker.dispatch(GitCommand::Refresh {
            repo_dir: new_root.clone(),
        });

        self.watcher = WorkspaceWatcher::new(&new_root).ok();
        self.restart_terminal();
        let msg = format!(
            "{}: {}",
            lang.t("Workspace opened", "Çalışma alanı açıldı"),
            new_root.display()
        );
        self.toasts.info(msg.clone());
        self.last_notification = Some(Notification::info(msg));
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
        let (
            cmd_palette,
            quick_open,
            search_ws,
            find_in_file,
            replace_in_file,
            open_settings,
            toggle_split,
            cycle_tab,
            close_tab_key,
            save,
            new_tab,
            undo,
            redo,
            build_key,
            debug_start_key,
            run_key,
            stop_key,
            step_over_key,
            step_in_key,
            step_out_key,
            goto_def_key,
            rename_key,
            format_doc_key,
        ) = ctx.input(|i| {
            let cmd = i.modifiers.command;
            let shift = i.modifiers.shift;
            let alt = i.modifiers.alt;
            (
                cmd && shift && i.key_pressed(egui::Key::P),
                cmd && !shift && i.key_pressed(egui::Key::P),
                cmd && shift && i.key_pressed(egui::Key::F),
                cmd && !shift && i.key_pressed(egui::Key::F),
                cmd && !shift && i.key_pressed(egui::Key::H),
                cmd && i.key_pressed(egui::Key::Comma),
                cmd && i.key_pressed(egui::Key::Backslash),
                cmd && !shift && i.key_pressed(egui::Key::Tab),
                cmd && !shift && i.key_pressed(egui::Key::W),
                cmd && i.key_pressed(egui::Key::S),
                cmd && i.key_pressed(egui::Key::N),
                cmd && !shift && i.key_pressed(egui::Key::Z),
                cmd && (i.key_pressed(egui::Key::Y) || (shift && i.key_pressed(egui::Key::Z))),
                i.key_pressed(egui::Key::F7),
                cmd && !shift && i.key_pressed(egui::Key::F5),
                !cmd && !shift && i.key_pressed(egui::Key::F5),
                shift && i.key_pressed(egui::Key::F5),
                i.key_pressed(egui::Key::F10),
                !shift && i.key_pressed(egui::Key::F11),
                shift && i.key_pressed(egui::Key::F11),
                !cmd && !shift && i.key_pressed(egui::Key::F12),
                !cmd && !shift && i.key_pressed(egui::Key::F2),
                shift && alt && i.key_pressed(egui::Key::F),
            )
        });

        if cmd_palette {
            self.palette_state.open_commands();
            return;
        }
        if quick_open {
            self.palette_state.open_quick_open();
            return;
        }
        if search_ws {
            self.explorer_state.active_tab = LeftPanelTab::Search;
            self.explorer_state.search_focus = true;
            return;
        }
        if find_in_file {
            self.center_mode = CenterMode::Code;
            self.editor_find.open_find();
            return;
        }
        if replace_in_file {
            self.center_mode = CenterMode::Code;
            self.editor_find.open_replace();
            return;
        }
        if open_settings {
            self.settings_modal.open = !self.settings_modal.open;
            return;
        }
        if toggle_split {
            self.split_panes.toggle_split(self.tabs.active_id());
            return;
        }
        if cycle_tab {
            let pane = self.split_panes.focused;
            if let Some(next_id) = self.split_panes.cycle_next_tab(pane) {
                self.tabs.set_active(next_id);
            }
            return;
        }
        if close_tab_key {
            let pane = self.split_panes.focused;
            if let Some(active_id) = self.split_panes.active_for(pane) {
                self.request_close_tab_in_pane(pane, active_id);
            }
            return;
        }

        if self.palette_state.is_open() {
            return;
        }

        if save {
            match self.center_mode {
                CenterMode::Designer => self.save_active_design(),
                CenterMode::Code => self.save_active_tab(),
            }
        }
        if new_tab {
            self.open_new_file_modal();
        }
        if undo {
            match self.center_mode {
                CenterMode::Designer => {
                    if let Some(doc) = &mut self.designer_doc {
                        doc.undo();
                    }
                }
                CenterMode::Code => {
                    if let Some(tab) = self.tabs.active_tab_mut() {
                        if tab.undo() {
                            let id = tab.id;
                            self.on_tab_modified(id, None);
                        }
                    }
                }
            }
        }
        if redo {
            match self.center_mode {
                CenterMode::Designer => {
                    if let Some(doc) = &mut self.designer_doc {
                        doc.redo();
                    }
                }
                CenterMode::Code => {
                    if let Some(tab) = self.tabs.active_tab_mut() {
                        if tab.redo() {
                            let id = tab.id;
                            self.on_tab_modified(id, None);
                        }
                    }
                }
            }
        }
        if build_key {
            self.trigger_build(false);
        }
        if debug_start_key {
            self.start_debug_session();
        }
        if run_key {
            if self.dap_client.is_active() {
                self.dap_client.send(DapCommand::Continue);
            } else {
                self.trigger_build(true);
            }
        }
        if ctx.input_mut(|i| {
            i.consume_key(
                egui::Modifiers::COMMAND | egui::Modifiers::SHIFT,
                egui::Key::T,
            )
        }) {
            self.trigger_run_tests();
        }
        if stop_key {
            self.stop_running_process();
        }
        if self.dap_client.is_active() {
            if step_over_key {
                self.dap_client.send(DapCommand::StepOver);
            }
            if step_in_key {
                self.dap_client.send(DapCommand::StepIn);
            }
            if step_out_key {
                self.dap_client.send(DapCommand::StepOut);
            }
        }
        if goto_def_key && self.center_mode == CenterMode::Code {
            self.request_lsp_definition();
        }
        if rename_key && self.center_mode == CenterMode::Code {
            self.open_rename_symbol_modal();
        }
        if format_doc_key && self.center_mode == CenterMode::Code {
            self.request_lsp_format_document();
        }
        if self.center_mode == CenterMode::Code {
            let find_refs_key =
                ctx.input_mut(|i| i.consume_key(egui::Modifiers::SHIFT, egui::Key::F12));
            let code_action_key =
                ctx.input_mut(|i| i.consume_key(egui::Modifiers::COMMAND, egui::Key::Period));
            if find_refs_key {
                if let Some((profile, path, pos)) = self.active_lsp_cursor_context() {
                    let _ = self.lsp_manager.request_references(&profile, path, pos);
                }
            }
            if code_action_key {
                if let Some((profile, path, pos)) = self.active_lsp_cursor_context() {
                    let range = ide_lsp::LspRange {
                        start: pos,
                        end: pos,
                    };
                    let _ = self.lsp_manager.request_code_actions(&profile, path, range);
                }
            }
        }
    }

    fn active_lsp_cursor_context(
        &self,
    ) -> Option<(ide_core::LanguageProfile, PathBuf, LspPosition)> {
        let tab = self.tabs.active_tab()?;
        let path = tab.path.clone()?;
        let profile = self.profiles.find_for_path(&path)?.clone();
        let byte_off =
            char_index_to_utf8_offset(&tab.edit_cache, self.completion_popup.cursor_char_idx);
        let pos = utf8_to_lsp_position(&tab.edit_cache, byte_off);
        Some((profile, path, pos))
    }

    fn request_lsp_definition(&mut self) {
        let Some((profile, path, pos)) = self.active_lsp_cursor_context() else {
            return;
        };
        if !self.lsp_manager.request_definition(&profile, path, pos) {
            self.toasts.warning(self.lang().t(
                "LSP server is not available for this file.",
                "Bu dosya için LSP sunucusu etkin değil.",
            ));
        }
    }

    fn open_rename_symbol_modal(&mut self) {
        if self.active_lsp_cursor_context().is_none() {
            return;
        }
        self.rename_modal_open = true;
        self.rename_modal_input.clear();
        self.rename_modal_focus = true;
    }

    fn request_lsp_format_document(&mut self) {
        let Some((profile, path, _)) = self.active_lsp_cursor_context() else {
            return;
        };
        let tab_size = self.settings.tab_width.max(1) as u32;
        if !self
            .lsp_manager
            .request_formatting(&profile, path, tab_size)
        {
            self.toasts.warning(self.lang().t(
                "LSP formatting is not available for this file.",
                "Bu dosya için LSP biçimlendirme etkin değil.",
            ));
        }
    }

    fn render_rename_symbol_modal(&mut self, ctx: &egui::Context) {
        if !self.rename_modal_open {
            return;
        }
        let lang = self.lang();
        let mut submit = false;
        let mut close = false;
        egui::Window::new(lang.t("Rename Symbol (F2)", "Sembolü Yeniden Adlandır (F2)"))
            .collapsible(false)
            .resizable(false)
            .anchor(egui::Align2::CENTER_CENTER, egui::vec2(0.0, 0.0))
            .show(ctx, |ui| {
                ui.label(lang.t("New symbol name:", "Yeni sembol adı:"));
                let resp = ui.add(
                    egui::TextEdit::singleline(&mut self.rename_modal_input).desired_width(260.0),
                );
                if self.rename_modal_focus {
                    resp.request_focus();
                    self.rename_modal_focus = false;
                }
                if resp.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) {
                    submit = true;
                }
                if ui.input(|i| i.key_pressed(egui::Key::Escape)) {
                    close = true;
                }
                ui.add_space(6.0);
                ui.horizontal(|ui| {
                    if ui.button(lang.t("Rename", "Adlandır")).clicked() {
                        submit = true;
                    }
                    if ui.button(lang.t("Cancel", "İptal")).clicked() {
                        close = true;
                    }
                });
            });

        if submit {
            let new_name = self.rename_modal_input.trim().to_string();
            if !new_name.is_empty() {
                if let Some((profile, path, pos)) = self.active_lsp_cursor_context() {
                    let _ = self
                        .lsp_manager
                        .request_rename(&profile, path, pos, new_name);
                }
            }
            self.rename_modal_open = false;
        } else if close {
            self.rename_modal_open = false;
        }
    }

    fn apply_designer_template(&mut self, tpl: FormTemplateKind) {
        let form_name = self
            .designer_doc
            .as_ref()
            .map(|d| d.design.name.clone())
            .unwrap_or_else(|| tpl.default_form_name().to_string());
        let design = build_form_template(tpl, &form_name);

        if let Some(doc) = &mut self.designer_doc {
            doc.push_undo_snapshot();
            doc.design = design;
            doc.select(Some(doc.design.root.id.clone()));
            doc.mark_dirty();
        } else {
            let mut doc = DesignerDocument::new_empty(&form_name);
            doc.design = design;
            doc.file_path = Some(
                self.workspace_root
                    .join(format!("{}.uidesign.json", tpl.default_form_name())),
            );
            doc.mark_dirty();
            self.designer_doc = Some(doc);
        }
        self.center_mode = CenterMode::Designer;
        self.toasts.success(match self.lang() {
            UiLanguage::English => format!("Loaded template: {}", tpl.display_name()),
            UiLanguage::Turkish => format!("Şablon yüklendi: {}", tpl.display_name()),
        });
    }

    fn render_ai_form_modal(&mut self, ctx: &egui::Context) {
        if !self.ai_form_modal_open {
            return;
        }
        let lang = self.lang();
        let mut generate = false;
        let mut close = false;

        egui::Window::new(lang.t("✨ AI Form Generator (Prompt → .uidesign.json)", "✨ AI Form Oluşturucu (Komut → .uidesign.json)"))
            .collapsible(false)
            .resizable(true)
            .default_width(520.0)
            .anchor(egui::Align2::CENTER_CENTER, egui::vec2(0.0, 0.0))
            .show(ctx, |ui| {
                ui.label(lang.t(
                    "Describe the window layout in English or Turkish (works instantly offline):",
                    "Pencere düzenini Türkçe veya İngilizce açıklayın (çevrimdışı anında çalışır):",
                ));
                ui.add_space(4.0);

                ui.horizontal(|ui| {
                    ui.label(lang.t("Form Name:", "Form Adı:"));
                    ui.add(
                        egui::TextEdit::singleline(&mut self.ai_form_name)
                            .desired_width(150.0),
                    );
                    if self.designer_doc.is_some() {
                        ui.checkbox(
                            &mut self.ai_refine_current,
                            lang.t("Refine current form", "Mevcut formu geliştir"),
                        );
                    } else {
                        self.ai_refine_current = false;
                    }
                    ui.label(
                        egui::RichText::new(format!(
                            "{}: {}",
                            lang.t("Provider", "Sağlayıcı"),
                            self.settings.ai_provider.display_name()
                        ))
                        .small(),
                    );
                });
                ui.horizontal(|ui| {
                    ui.label(lang.t("🖼 Reference Image (Vision):", "🖼 Referans Görsel (Vision):"));
                    ui.add(
                        egui::TextEdit::singleline(&mut self.ai_reference_image)
                            .desired_width(250.0)
                            .hint_text(lang.t("Optional PNG/JPG wireframe path...", "İsteğe bağlı PNG/JPG wireframe yolu...")),
                    );
                });
                ui.add_space(4.0);

                let resp = ui.add(
                    egui::TextEdit::multiline(&mut self.ai_form_prompt)
                        .desired_rows(4)
                        .desired_width(f32::INFINITY)
                        .hint_text(lang.t(
                            "e.g. Settings window with left sidebar, top search bar, dark theme toggle, and bottom status bar",
                            "örn. Sol menülü, üstte arama çubuklu, altta durum çubuklu bir ayarlar penceresi oluştur",
                        )),
                );
                if self.ai_form_focus {
                    resp.request_focus();
                    self.ai_form_focus = false;
                }

                ui.add_space(4.0);
                ui.horizontal_wrapped(|ui| {
                    ui.label(egui::RichText::new(lang.t("Examples:", "Örnekler:")).small());
                    for (label, sample) in [
                        (
                            lang.t("Settings + Sidebar", "Ayarlar + Sol Menü"),
                            lang.t(
                                "Settings window with left sidebar, top search bar, tabs, and bottom status bar",
                                "Sol menülü, üstte arama çubuklu, sekmeli ve altta durum çubuklu bir ayarlar penceresi oluştur",
                            ),
                        ),
                        (
                            lang.t("Login", "Giriş"),
                            lang.t(
                                "Login form with username, password, remember me checkbox, and sign in button",
                                "Kullanıcı adı, şifre, beni hatırla kutusu ve giriş butonu olan giriş ekranı",
                            ),
                        ),
                        (
                            lang.t("Dashboard", "Panel"),
                            lang.t(
                                "Dashboard with menu bar, toolbar, sidebar, progress bar, slider, and status bar",
                                "Menü çubuğu, araç çubuğu, sol menü, ilerleme çubuğu, kaydırıcı ve durum çubuklu panel",
                            ),
                        ),
                    ] {
                        if ui.small_button(label).clicked() {
                            self.ai_form_prompt = sample.to_string();
                        }
                    }
                });

                if ui.input(|i| i.key_pressed(egui::Key::Escape)) {
                    close = true;
                }
                ui.add_space(8.0);
                ui.horizontal(|ui| {
                    let can_run = !self.ai_form_busy && !self.ai_form_prompt.trim().is_empty();
                    let btn_label = if self.ai_form_busy {
                        lang.t("Generating...", "Oluşturuluyor...")
                    } else {
                        lang.t("✨ Generate Form", "✨ Form Oluştur")
                    };
                    if ui.add_enabled(can_run, egui::Button::new(btn_label)).clicked() {
                        generate = true;
                    }
                    if ui.button(lang.t("Cancel", "İptal")).clicked() {
                        close = true;
                    }
                });
            });

        if generate {
            let clean_name = sanitize_project_name(&self.ai_form_name);
            let base_design = if self.ai_refine_current {
                self.designer_doc
                    .as_ref()
                    .map(|d| Box::new(d.design.clone()))
            } else {
                None
            };
            let reference_image = {
                let raw = self.ai_reference_image.trim();
                if raw.is_empty() {
                    None
                } else {
                    Some(PathBuf::from(raw))
                }
            };
            self.ai_form_busy = true;
            self.worker.dispatch(WorkerCommand::GenerateAiForm {
                prompt: self.ai_form_prompt.clone(),
                form_name: clean_name,
                provider: self.settings.ai_provider,
                endpoint: self.settings.ai_endpoint.clone(),
                model: self.settings.ai_model.clone(),
                api_key: self.settings.ai_api_key.clone(),
                base_design,
                reference_image,
            });
        } else if close {
            self.ai_form_modal_open = false;
            self.ai_form_busy = false;
        }
    }

    fn render_html_import_modal(&mut self, ctx: &egui::Context) {
        if !self.html_import_modal_open {
            return;
        }
        let lang = self.lang();
        let mut run_import = false;
        let mut close = false;
        egui::Window::new(lang.t(
            "Import UI (HTML / Qt .ui / XAML) → .uidesign.json",
            "UI İçe Aktar (HTML / Qt .ui / XAML) → .uidesign.json",
        ))
            .collapsible(false)
            .resizable(true)
            .default_width(540.0)
            .anchor(egui::Align2::CENTER_CENTER, egui::vec2(0.0, 0.0))
            .show(ctx, |ui| {
                ui.label(lang.t(
                    "Paste HTML, Qt Designer (.ui XML), or Avalonia/WPF XAML markup to auto-convert into Formix controls:",
                    "Formix bileşenlerine otomatik dönüştürmek için HTML, Qt Designer (.ui XML) veya Avalonia/WPF XAML yapıştırın:",
                ));
                ui.horizontal(|ui| {
                    ui.label(lang.t("Form Name:", "Form Adı:"));
                    ui.add(
                        egui::TextEdit::singleline(&mut self.html_import_name)
                            .desired_width(180.0),
                    );
                });
                ui.add_space(4.0);
                ui.add(
                    egui::TextEdit::multiline(&mut self.html_import_input)
                        .code_editor()
                        .desired_rows(8)
                        .desired_width(f32::INFINITY)
                        .hint_text("<form><input placeholder=\"Email\"/><button>Send</button></form>  |  <ui version=\"4.0\">...  |  <Window Title=\"App\">..."),
                );
                if ui.input(|i| i.key_pressed(egui::Key::Escape)) {
                    close = true;
                }
                ui.add_space(6.0);
                ui.horizontal(|ui| {
                    let can_run = !self.html_import_input.trim().is_empty();
                    if ui
                        .add_enabled(
                            can_run,
                            egui::Button::new(lang.t("Import to Canvas", "Tuvale Aktar")),
                        )
                        .clicked()
                    {
                        run_import = true;
                    }
                    if ui.button(lang.t("Cancel", "İptal")).clicked() {
                        close = true;
                    }
                });
            });

        if run_import {
            let clean_name = sanitize_project_name(&self.html_import_name);
            let (design, detected_fmt) = import_ui_auto(&self.html_import_input, &clean_name);
            let count = design.root.children.len();
            if let Some(doc) = &mut self.designer_doc {
                doc.push_undo_snapshot();
                doc.design = design;
                doc.select(Some(doc.design.root.id.clone()));
                doc.mark_dirty();
            } else {
                let mut doc = DesignerDocument::new_empty(&clean_name);
                doc.design = design;
                doc.file_path = Some(
                    self.workspace_root
                        .join(format!("{clean_name}.uidesign.json")),
                );
                doc.mark_dirty();
                self.designer_doc = Some(doc);
            }
            self.center_mode = CenterMode::Designer;
            self.toasts.success(match lang {
                UiLanguage::English => {
                    format!("Imported {count} widget(s) from {detected_fmt}!")
                }
                UiLanguage::Turkish => {
                    format!("{detected_fmt} kaynağından {count} bileşen içe aktarıldı!")
                }
            });
            self.html_import_modal_open = false;
        } else if close {
            self.html_import_modal_open = false;
        }
    }

    fn trigger_run_tests(&mut self) {
        let lang = self.lang();
        self.settings.show_bottom_terminal = true;
        self.terminal_state.active_tab = BottomPanelTab::Output;
        let Some(steps) = detect_test_steps(&self.workspace_root) else {
            self.toasts.warning(lang.t(
                "No recognized test runner found in workspace (Cargo / .NET / Flutter / npm / pytest / CTest).",
                "Çalışma alanında tanınan test çalıştırıcı bulunamadı (Cargo / .NET / Flutter / npm / pytest / CTest).",
            ));
            return;
        };
        self.terminal_state.output_lines.clear();
        self.terminal_state.push_styled_output(
            OutputLineStyle::Info,
            format!(
                "=== {} ({}) ===",
                lang.t("Running Project Tests", "Proje Testleri Çalıştırılıyor"),
                self.workspace_root.display()
            ),
        );
        self.process_runner
            .start_steps(steps, self.workspace_root.clone());
    }

    fn open_toolchain_doctor(&mut self) {
        self.doctor_modal.open = true;
        self.doctor_modal.loading = true;
        self.worker.dispatch(WorkerCommand::RunToolchainDoctor);
    }

    fn trigger_ai_code_assist(&mut self) {
        let lang = self.lang();
        let active_tab = self.tabs.active_tab();
        let (file_name, code_snippet, first_diag) = if let Some(tab) = active_tab {
            let diag_msg = tab.path.as_deref().and_then(|p| {
                let key = normalize_diagnostic_key(p);
                self.diagnostics_by_file
                    .get(&key)
                    .and_then(|v| v.first())
                    .map(|d| format!("Line {}: {}", d.range.start.line + 1, d.message))
            });
            let snippet: String = tab.edit_cache.chars().take(1800).collect();
            (tab.title.clone(), snippet, diag_msg)
        } else {
            ("untitled".to_string(), String::new(), None)
        };
        let form_ctx = self
            .designer_doc
            .as_ref()
            .map(|d| {
                let ids: Vec<String> = d
                    .design
                    .root
                    .children
                    .iter()
                    .map(|w| format!("{}({:?})", w.id, w.kind))
                    .collect();
                format!("Active Form '{}': [{}]", d.design.name, ids.join(", "))
            })
            .unwrap_or_default();

        let (title, user_prompt, fallback) = if let Some(diag) = first_diag {
            (
                format!("✨ AI Fix — {file_name}"),
                format!(
                    "Fix this compiler/LSP diagnostic in `{file_name}`:\nDiagnostic: {diag}\n{form_ctx}\n\nCode:\n{code_snippet}"
                ),
                format!(
                    "// Suggested check for `{file_name}`:\n// Diagnostic: {diag}\n// Tip: Configure Ollama / Gemini / OpenAI in Settings (Ctrl+,) for live LLM fixes."
                ),
            )
        } else {
            (
                format!("✨ AI Handler Helper — {file_name}"),
                format!(
                    "Implement clean event handler logic for `{file_name}` using the form context below. Return only concise code.\n{form_ctx}\n\nCode:\n{code_snippet}"
                ),
                format!(
                    "// AI Event Handler Template for {file_name}\n// {form_ctx}\n// 1. Validate form fields before submitting.\n// 2. Update bound data model and status label.\n// Tip: Configure Ollama / Gemini / OpenAI in Settings (Ctrl+,) for full code synthesis."
                ),
            )
        };

        self.ai_code_modal.open = true;
        self.ai_code_modal.busy = true;
        self.ai_code_modal.title = title.clone();
        self.ai_code_modal.result_text.clear();
        self.worker.dispatch(WorkerCommand::RunAiCodeTask {
            title,
            system_prompt: "You are Formix AI Code Assistant. Return concise, idiomatic code or fix directly without lengthy prose.".to_string(),
            user_prompt,
            provider: self.settings.ai_provider,
            endpoint: self.settings.ai_endpoint.clone(),
            model: self.settings.ai_model.clone(),
            api_key: self.settings.ai_api_key.clone(),
            fallback_text: fallback,
            target: AiCodeTaskTarget::CodeModal,
        });
        let _ = lang;
    }

    fn execute_palette_command(&mut self, cmd: CommandId, ctx: &egui::Context) {
        match cmd {
            CommandId::NewProject => self.open_new_project_modal(),
            CommandId::NewFile => self.open_new_file_modal(),
            CommandId::NewForm => self.open_new_form_modal(),
            CommandId::QuickOpen => self.palette_state.open_quick_open(),
            CommandId::SearchWorkspace => {
                self.explorer_state.active_tab = LeftPanelTab::Search;
                self.explorer_state.search_focus = true;
            }
            CommandId::SaveActive => match self.center_mode {
                CenterMode::Designer => self.save_active_design(),
                CenterMode::Code => self.save_active_tab(),
            },
            CommandId::Build => self.trigger_build(false),
            CommandId::Run => self.trigger_build(true),
            CommandId::RunTests => self.trigger_run_tests(),
            CommandId::Stop => self.stop_running_process(),
            CommandId::StartDebug => self.start_debug_session(),
            CommandId::GenerateCode => self.trigger_codegen(false),
            CommandId::ToolchainDoctor => self.open_toolchain_doctor(),
            CommandId::AuditFormDesign => {
                if let Some(doc) = &self.designer_doc {
                    self.audit_modal.form_name = doc.design.name.clone();
                    self.audit_modal.issues = doc.design.audit_design();
                    self.audit_modal.open = true;
                } else {
                    self.toasts.warning(self.lang().t(
                        "Open a .uidesign.json form first to audit it.",
                        "Denetlemek için önce bir .uidesign.json formu açın.",
                    ));
                }
            }
            CommandId::SyncLinkedComponents => {
                if let Some(doc) = &mut self.designer_doc {
                    let count = self.component_lib.sync_instances_in_doc(doc);
                    self.toasts.info(match self.lang() {
                        UiLanguage::English => {
                            format!("Synced {count} linked component instance(s).")
                        }
                        UiLanguage::Turkish => format!("{count} bağlı bileşen örneği eşitlendi."),
                    });
                }
            }
            CommandId::ImportUiMarkup => {
                self.html_import_modal_open = true;
            }
            CommandId::AiCodeAssist => self.trigger_ai_code_assist(),
            CommandId::ToggleDesignerCode => match self.center_mode {
                CenterMode::Code => {
                    self.sync_code_tab_to_designer();
                    self.center_mode = CenterMode::Designer;
                    self.explorer_state.active_tab = LeftPanelTab::Toolbox;
                }
                CenterMode::Designer => {
                    self.sync_designer_to_code_tab();
                    self.center_mode = CenterMode::Code;
                }
            },
            CommandId::ToggleSplitView => {
                self.split_panes.toggle_split(self.tabs.active_id());
            }
            CommandId::ToggleTerminal => {
                self.settings.show_bottom_terminal = !self.settings.show_bottom_terminal;
            }
            CommandId::ToggleInspector => {
                self.settings.show_right_inspector = !self.settings.show_right_inspector;
            }
            CommandId::ShowProblems => {
                self.settings.show_bottom_terminal = true;
                self.terminal_state.active_tab = BottomPanelTab::Problems;
            }
            CommandId::ToggleTheme => {
                self.settings.theme = self.settings.theme.next();
                self.apply_and_save_settings(ctx);
            }
            CommandId::ToggleLanguage => {
                self.settings.language = self.settings.language.toggle();
                self.apply_and_save_settings(ctx);
            }
            CommandId::OpenSettings => {
                self.settings_modal.open = true;
            }
            CommandId::ShowGit => {
                self.explorer_state.active_tab = LeftPanelTab::Git;
                self.git_worker.dispatch(GitCommand::Refresh {
                    repo_dir: self.workspace_root.clone(),
                });
            }
            CommandId::CheckUpdates => {
                self.update_state = UpdateUiState::Checking;
                self.update_worker
                    .dispatch(UpdateCommand::Check { silent: false });
            }
            CommandId::RefreshWorkspace => {
                self.worker.dispatch(WorkerCommand::ScanWorkspace {
                    root: self.workspace_root.clone(),
                });
                self.git_worker.dispatch(GitCommand::Refresh {
                    repo_dir: self.workspace_root.clone(),
                });
            }
        }
    }

    fn open_new_project_modal(&mut self) {
        self.new_project_modal_open = true;
        self.new_project_focus = true;
        if self.new_project_parent_dir.trim().is_empty() {
            self.new_project_parent_dir = self
                .workspace_root
                .parent()
                .map(|p| p.display().to_string())
                .unwrap_or_else(|| self.workspace_root.display().to_string());
        }
    }

    fn render_new_project_modal(&mut self, ctx: &egui::Context) {
        if !self.new_project_modal_open {
            return;
        }

        if ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
            self.new_project_modal_open = false;
            return;
        }

        let lang = self.lang();
        let mut should_create = false;
        let mut should_close = false;

        egui::Window::new(lang.t("New Project", "Yeni Proje Oluştur"))
            .id(egui::Id::new("formix_new_project_modal"))
            .collapsible(false)
            .resizable(false)
            .anchor(egui::Align2::CENTER_CENTER, egui::vec2(0.0, -30.0))
            .fixed_size(egui::vec2(460.0, 315.0))
            .show(ctx, |ui| {
                ui.label(lang.t("Project Name:", "Proje Adı:"));
                let resp = ui.add(
                    egui::TextEdit::singleline(&mut self.new_project_name)
                        .desired_width(f32::INFINITY)
                        .hint_text(lang.t("e.g. MyDesktopApp", "ör. MyDesktopApp")),
                );
                if self.new_project_focus {
                    resp.request_focus();
                    self.new_project_focus = false;
                }

                let sanitized = sanitize_project_name(&self.new_project_name);
                ui.label(
                    egui::RichText::new(format!(
                        "{}: {sanitized}",
                        lang.t("Sanitized name", "Düzenlenmiş ad")
                    ))
                    .small()
                    .italics(),
                );

                ui.add_space(6.0);
                ui.label(lang.t("Target Folder:", "Hedef Klasör:"));
                ui.add(
                    egui::TextEdit::singleline(&mut self.new_project_parent_dir)
                        .desired_width(f32::INFINITY)
                        .hint_text("C:\\Users\\...\\Desktop"),
                );

                ui.add_space(8.0);
                ui.label(lang.t("Template:", "Şablon Türü:"));
                for tpl in ProjectTemplateKind::ALL {
                    let (tpl_name, tpl_desc) = template_display_and_desc(tpl, lang);
                    let selected = self.new_project_template == tpl;
                    if ui.radio(selected, tpl_name).clicked() {
                        self.new_project_template = tpl;
                    }
                    ui.label(egui::RichText::new(format!("    {tpl_desc}")).small());
                }

                if ui.input(|i| i.key_pressed(egui::Key::Enter)) {
                    should_create = true;
                }

                ui.add_space(10.0);
                ui.horizontal(|ui| {
                    let valid = !self.new_project_name.trim().is_empty()
                        && !self.new_project_parent_dir.trim().is_empty();
                    if ui
                        .add_enabled(
                            valid,
                            egui::Button::new(lang.t("Create (Enter)", "Oluştur (Enter)")),
                        )
                        .clicked()
                    {
                        should_create = true;
                    }
                    if ui.button(lang.t("Cancel (Esc)", "İptal (Esc)")).clicked() {
                        should_close = true;
                    }
                });
            });

        if should_create {
            let parent_dir = PathBuf::from(self.new_project_parent_dir.trim());
            let project_name = self.new_project_name.trim().to_string();
            if !project_name.is_empty() && !parent_dir.as_os_str().is_empty() {
                self.worker.dispatch(WorkerCommand::CreateProject {
                    parent_dir,
                    project_name,
                    template: self.new_project_template,
                });
                self.new_project_modal_open = false;
            }
        } else if should_close {
            self.new_project_modal_open = false;
        }
    }

    fn open_new_file_modal(&mut self) {
        self.new_file_modal_open = true;
        self.new_file_modal_input.clear();
        self.new_file_modal_focus = true;
        self.save_design_on_create = false;
    }

    fn open_new_form_modal(&mut self) {
        self.new_file_modal_open = true;
        self.new_file_modal_input = "MainForm.uidesign.json".to_string();
        self.new_file_modal_focus = true;
        self.save_design_on_create = false;
    }

    fn render_new_file_modal(&mut self, ctx: &egui::Context) {
        if !self.new_file_modal_open {
            return;
        }

        if ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
            self.new_file_modal_open = false;
            return;
        }

        let lang = self.lang();
        let mut should_create = false;
        let mut should_close = false;

        egui::Window::new(lang.t("New File", "Yeni Dosya Oluştur"))
            .id(egui::Id::new("formix_new_file_modal"))
            .collapsible(false)
            .resizable(false)
            .anchor(egui::Align2::CENTER_CENTER, egui::vec2(0.0, -40.0))
            .fixed_size(egui::vec2(380.0, 130.0))
            .show(ctx, |ui| {
                ui.label(format!(
                    "{}: {}",
                    lang.t("Location", "Konum"),
                    self.workspace_root.display()
                ));
                ui.add_space(4.0);

                let resp = ui.add(
                    egui::TextEdit::singleline(&mut self.new_file_modal_input)
                        .desired_width(f32::INFINITY)
                        .hint_text(lang.t(
                            "e.g. hello.c, src/main.cpp, Program.cs",
                            "ör. hello.c, src/main.cpp, Program.cs",
                        )),
                );

                if self.new_file_modal_focus {
                    resp.request_focus();
                    self.new_file_modal_focus = false;
                }

                if ui.input(|i| i.key_pressed(egui::Key::Enter)) {
                    should_create = true;
                }

                ui.add_space(6.0);
                // Data-driven quick extension chips from loaded TOML profiles + .uidesign.json.
                let mut quick_exts: Vec<String> = self
                    .profiles
                    .profiles()
                    .iter()
                    .filter_map(|p| p.extensions.first().cloned())
                    .collect();
                quick_exts.push(".uidesign.json".to_string());

                if !quick_exts.is_empty() {
                    ui.horizontal_wrapped(|ui| {
                        ui.label(
                            egui::RichText::new(lang.t("Quick ext:", "Hızlı uzantı:")).small(),
                        );
                        for ext in quick_exts {
                            if ui.small_button(&ext).clicked() {
                                apply_extension_chip(&mut self.new_file_modal_input, &ext);
                                resp.request_focus();
                            }
                        }
                    });
                }

                ui.add_space(8.0);
                ui.horizontal(|ui| {
                    let valid = !self.new_file_modal_input.trim().is_empty();
                    let label = if self.save_design_on_create {
                        lang.t("Save (Enter)", "Kaydet (Enter)")
                    } else {
                        lang.t("Create (Enter)", "Oluştur (Enter)")
                    };
                    if ui.add_enabled(valid, egui::Button::new(label)).clicked() {
                        should_create = true;
                    }
                    if ui.button(lang.t("Cancel (Esc)", "İptal (Esc)")).clicked() {
                        should_close = true;
                    }
                });
            });

        if should_create {
            let rel = self.new_file_modal_input.trim().to_string();
            if !rel.is_empty() {
                let full_path = self.workspace_root.join(rel);
                if self.save_design_on_create {
                    self.save_design_on_create = false;
                    if let Some(doc) = &mut self.designer_doc {
                        doc.file_path = Some(full_path.clone());
                    }
                    self.save_active_design();
                    self.worker.dispatch(WorkerCommand::ScanWorkspace {
                        root: self.workspace_root.clone(),
                    });
                } else {
                    self.worker
                        .dispatch(WorkerCommand::CreateFile { path: full_path });
                }
                self.new_file_modal_open = false;
            }
        } else if should_close {
            self.new_file_modal_open = false;
            self.save_design_on_create = false;
        }
    }

    fn active_lsp_status(&self) -> Option<&LspStatus> {
        let active_lang = self
            .tabs
            .active_tab()
            .and_then(|t| t.language_name.as_deref())
            .map(str::to_ascii_lowercase);
        if let Some(lang) = active_lang {
            if let Some(st) = self.lsp_statuses.get(&lang) {
                return Some(st);
            }
        }
        // Surface any Unavailable warning even if another tab is selected.
        self.lsp_statuses
            .values()
            .find(|s| matches!(s, LspStatus::Unavailable(_)))
            .or_else(|| self.lsp_statuses.values().next())
    }

    fn all_diagnostics_flat(&self) -> Vec<Diagnostic> {
        let mut all = Vec::new();
        for list in self.diagnostics_by_file.values() {
            all.extend(list.iter().cloned());
        }
        all.sort_by(|a, b| {
            a.file
                .cmp(&b.file)
                .then(a.range.start.line.cmp(&b.range.start.line))
                .then(a.range.start.character.cmp(&b.range.start.character))
        });
        all
    }
}

impl eframe::App for FormixApp {
    fn on_exit(&mut self, _gl: Option<&eframe::glow::Context>) {
        info!("Shutting down Formix IDE background servers and processes...");
        self.app_state.layout.show_bottom_panel = self.settings.show_bottom_terminal;
        self.app_state.layout.show_right_panel = self.settings.show_right_inspector;
        let _ = self.app_state.save();
        self.dap_client.stop();
        self.process_runner.stop();
        self.lsp_manager.shutdown_all();
        self.terminal_session = None;
        self.extra_terminals.clear();
        self.recovery_manager.clear_all();
    }

    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.drain_background_events();
        if self.pending_restart_for_update {
            self.pending_restart_for_update = false;
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            return;
        }
        self.handle_shortcuts(ctx);

        let lang = self.lang();
        let palette = ThemePalette::for_mode(self.settings.theme);

        // Top menu bar + Build/Run/Stop toolbar
        egui::TopBottomPanel::top("formix_menu_bar").show(ctx, |ui| {
            egui::menu::bar(ui, |ui| {
                ui.menu_button(lang.t("File", "Dosya"), |ui| {
                    if ui
                        .button(lang.t("New Project...", "Yeni Proje..."))
                        .clicked()
                    {
                        self.open_new_project_modal();
                        ui.close_menu();
                    }
                    if ui
                        .button(lang.t("New File... (Ctrl+N)", "Yeni Dosya... (Ctrl+N)"))
                        .clicked()
                    {
                        self.open_new_file_modal();
                        ui.close_menu();
                    }
                    if ui
                        .button(lang.t(
                            "New Form (.uidesign.json)...",
                            "Yeni Form (.uidesign.json)...",
                        ))
                        .clicked()
                    {
                        self.open_new_form_modal();
                        ui.close_menu();
                    }
                    if ui
                        .button(lang.t("New Scratch Tab", "Yeni Boş Sekme"))
                        .clicked()
                    {
                        let id = self.tabs.new_untitled();
                        self.activate_tab_in_focused(id);
                        if !self.split_panes.secondary_open
                            || self.split_panes.focused == PaneId::Primary
                        {
                            self.center_mode = CenterMode::Code;
                        }
                        ui.close_menu();
                    }
                    if ui
                        .button(lang.t("Save Active (Ctrl+S)", "Aktif Dosyayı Kaydet (Ctrl+S)"))
                        .clicked()
                    {
                        match self.center_mode {
                            CenterMode::Designer => self.save_active_design(),
                            CenterMode::Code => self.save_active_tab(),
                        }
                        ui.close_menu();
                    }
                    if ui
                        .button(lang.t("Refresh Workspace", "Çalışma Alanını Yenile"))
                        .clicked()
                    {
                        self.worker.dispatch(WorkerCommand::ScanWorkspace {
                            root: self.workspace_root.clone(),
                        });
                        self.git_worker.dispatch(GitCommand::Refresh {
                            repo_dir: self.workspace_root.clone(),
                        });
                        ui.close_menu();
                    }
                    if ui
                        .button(lang.t("Settings (Ctrl+,)...", "Ayarlar (Ctrl+,)..."))
                        .clicked()
                    {
                        self.settings_modal.open = true;
                        ui.close_menu();
                    }
                    ui.separator();
                    if ui.button(lang.t("Exit", "Çıkış")).clicked() {
                        ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                    }
                });

                ui.menu_button(lang.t("View", "Görünüm"), |ui| {
                    ui.checkbox(
                        &mut self.settings.show_line_numbers,
                        lang.t("Line Numbers", "Satır Numaraları"),
                    );
                    ui.checkbox(
                        &mut self.settings.show_right_inspector,
                        lang.t("Properties Inspector", "Özellikler Paneli"),
                    );
                    ui.checkbox(
                        &mut self.settings.show_bottom_terminal,
                        lang.t("Bottom Panel", "Alt Panel"),
                    );
                    ui.separator();
                    let next = self.settings.theme.next();
                    if ui
                        .button(format!(
                            "{}: {}",
                            lang.t("Theme", "Tema"),
                            next.display_name(lang)
                        ))
                        .clicked()
                    {
                        self.settings.theme = next;
                        self.apply_and_save_settings(ctx);
                        ui.close_menu();
                    }
                    let next_lang = self.settings.language.toggle();
                    if ui
                        .button(format!(
                            "{}: {}",
                            lang.t("Language", "Dil"),
                            next_lang.display_name()
                        ))
                        .clicked()
                    {
                        self.settings.language = next_lang;
                        self.apply_and_save_settings(ctx);
                        ui.close_menu();
                    }
                    if ui
                        .button(lang.t("Settings (Ctrl+,)...", "Ayarlar (Ctrl+,)..."))
                        .clicked()
                    {
                        self.settings_modal.open = true;
                        ui.close_menu();
                    }
                });

                ui.menu_button(lang.t("Tools", "Araçlar"), |ui| {
                    if ui
                        .button(lang.t("Run Tests (Ctrl+Shift+T)", "Testleri Çalıştır (Ctrl+Shift+T)"))
                        .clicked()
                    {
                        self.trigger_run_tests();
                        ui.close_menu();
                    }
                    if ui
                        .button(lang.t("Toolchain Doctor...", "Ortam Kontrolü (Doctor)..."))
                        .clicked()
                    {
                        self.open_toolchain_doctor();
                        ui.close_menu();
                    }
                    ui.separator();
                    if ui
                        .button(lang.t("AI Code Assistant...", "AI Kod Asistanı..."))
                        .clicked()
                    {
                        self.trigger_ai_code_assist();
                        ui.close_menu();
                    }
                    if ui
                        .button(lang.t(
                            "Import UI (HTML / Qt .ui / XAML)...",
                            "UI İçe Aktar (HTML / Qt .ui / XAML)...",
                        ))
                        .clicked()
                    {
                        self.html_import_modal_open = true;
                        ui.close_menu();
                    }
                    if ui
                        .button(lang.t("Audit Form Design", "Form Tasarımını Denetle"))
                        .clicked()
                    {
                        self.execute_palette_command(CommandId::AuditFormDesign, ctx);
                        ui.close_menu();
                    }
                    if ui
                        .button(lang.t("Sync Linked Components", "Bağlı Bileşenleri Eşitle"))
                        .clicked()
                    {
                        self.execute_palette_command(CommandId::SyncLinkedComponents, ctx);
                        ui.close_menu();
                    }
                });

                ui.menu_button(lang.t("Profiles", "Profiller"), |ui| {
                    if self.profiles.is_empty() {
                        ui.label(lang.t("No profiles loaded", "Yüklü profil yok"));
                    } else {
                        let grammar_word = lang.t("Grammar", "Gramer");
                        let none_word = lang.t("none", "yok");
                        for profile in self.profiles.profiles() {
                            ui.label(format!(
                                "{}  [{}]  ({grammar_word}: {}, LSP: {})",
                                profile.name,
                                profile.extensions.join(", "),
                                profile.treesitter_grammar.as_deref().unwrap_or(none_word),
                                profile.lsp_command
                            ));
                        }
                    }
                });

                ui.separator();

                if ui
                    .small_button(lang.t("+ New Project", "+ Yeni Proje"))
                    .clicked()
                {
                    self.open_new_project_modal();
                }

                ui.separator();

                let has_project_manifest = self.file_tree.as_ref().is_some_and(|root| {
                    root.children.iter().any(|c| {
                        c.is_file()
                            && (c.name.eq_ignore_ascii_case("CMakeLists.txt")
                                || c.name.eq_ignore_ascii_case("requirements.txt")
                                || c.name.eq_ignore_ascii_case("main.py")
                                || c.name.to_ascii_lowercase().ends_with(".csproj"))
                    })
                });
                let has_build_target = has_project_manifest
                    || self
                        .tabs
                        .active_tab()
                        .and_then(|t| t.path.as_deref())
                        .is_some();
                let is_running = self.process_runner.is_running();
                let is_debugging = self.dap_client.is_active();

                if ui
                    .add_enabled(
                        has_build_target && !is_running && !is_debugging,
                        egui::Button::new(lang.t("Build (F7)", "Derle (F7)")).small(),
                    )
                    .clicked()
                {
                    self.trigger_build(false);
                }
                if !is_debugging {
                    if ui
                        .add_enabled(
                            has_build_target && !is_running,
                            egui::Button::new(lang.t("▶ Run (F5)", "▶ Çalıştır (F5)")).small(),
                        )
                        .clicked()
                    {
                        self.trigger_build(true);
                    }
                    if ui
                        .add_enabled(
                            has_build_target && !is_running,
                            egui::Button::new(lang.t(
                                "Debug (Ctrl+F5)",
                                "Hata Ayıkla (Ctrl+F5)",
                            ))
                            .small(),
                        )
                        .clicked()
                    {
                        self.start_debug_session();
                    }
                } else {
                    if ui
                        .small_button(lang.t("▶ Continue (F5)", "▶ Devam (F5)"))
                        .clicked()
                    {
                        self.dap_client.send(DapCommand::Continue);
                    }
                    if ui
                        .small_button(lang.t("Step Over (F10)", "Adım Atla (F10)"))
                        .clicked()
                    {
                        self.dap_client.send(DapCommand::StepOver);
                    }
                    if ui
                        .small_button(lang.t("Step In (F11)", "İçine Gir (F11)"))
                        .clicked()
                    {
                        self.dap_client.send(DapCommand::StepIn);
                    }
                    if ui
                        .small_button(lang.t("Step Out (Shift+F11)", "Dışına Çık (Shift+F11)"))
                        .clicked()
                    {
                        self.dap_client.send(DapCommand::StepOut);
                    }
                }
                if ui
                    .add_enabled(
                        is_running || is_debugging,
                        egui::Button::new(lang.t("■ Stop (Shift+F5)", "■ Durdur (Shift+F5)"))
                            .small(),
                    )
                    .clicked()
                {
                    self.stop_running_process();
                }

                // Top-right one-click Update button (shown only when an update is available, checking, or installing)
                if !matches!(self.update_state, UpdateUiState::Idle) {
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        let ok_col = egui::Color32::from_rgb(
                            palette.success_color[0],
                            palette.success_color[1],
                            palette.success_color[2],
                        );
                        let muted = egui::Color32::from_rgb(
                            palette.text_muted[0],
                            palette.text_muted[1],
                            palette.text_muted[2],
                        );
                        match self.update_state.clone() {
                            UpdateUiState::Idle => {}
                            UpdateUiState::Checking => {
                                ui.add_enabled(
                                    false,
                                    egui::Button::new(
                                        egui::RichText::new(
                                            lang.t("Checking...", "Kontrol ediliyor..."),
                                        )
                                        .color(muted),
                                    )
                                    .small(),
                                );
                            }
                            UpdateUiState::Available(info) => {
                                let label = egui::RichText::new(format!(
                                    "{}: {}",
                                    lang.t("Update", "Güncelle"),
                                    info.tag_name
                                ))
                                .strong()
                                .color(ok_col);
                                if ui
                                    .add(egui::Button::new(label).small())
                                    .on_hover_text(lang.t(
                                        "One-click download, SHA-256 verify, and restart to update",
                                        "Tek tıkla yeni sürümü indir, SHA-256 doğrula ve yeniden başlat",
                                    ))
                                    .clicked()
                                {
                                    self.update_state = UpdateUiState::Installing(format!(
                                        "{} {}",
                                        info.tag_name,
                                        lang.t("preparing...", "hazırlanıyor...")
                                    ));
                                    self.update_worker.dispatch(UpdateCommand::Install(info));
                                }
                            }
                            UpdateUiState::Installing(step) => {
                                ui.add_enabled(
                                    false,
                                    egui::Button::new(egui::RichText::new(step).color(ok_col))
                                        .small(),
                                );
                            }
                        }
                    });
                }
            });
        });

        // Bottom status bar (placed first so terminal panel docks cleanly above it)
        let active_lsp = self.active_lsp_status().cloned();
        let git_branch = self.git_state.branch_label();
        egui::TopBottomPanel::bottom("formix_status_bar")
            .exact_height(24.0)
            .show(ctx, |ui| {
                render_status_bar(
                    ui,
                    &self.workspace_root,
                    git_branch.as_deref(),
                    &self.profiles,
                    self.tabs.active_tab(),
                    active_lsp.as_ref(),
                    &self.dap_status,
                    self.last_notification.as_ref(),
                    lang,
                    &palette,
                );
            });

        // Bottom panel (Terminal / Output / Problems / References / Debug)
        if self.settings.show_bottom_terminal {
            let all_diags = self.all_diagnostics_flat();
            let term_tab_count = 1 + self.extra_terminals.len();
            if self.active_terminal_idx >= term_tab_count {
                self.active_terminal_idx = 0;
            }
            let (cur_buf, cur_running, cur_shell) = if self.active_terminal_idx == 0 {
                (
                    &self.terminal_buffer,
                    self.terminal_running,
                    self.terminal_shell_name.as_str(),
                )
            } else {
                let (_, b, r, s) = &self.extra_terminals[self.active_terminal_idx - 1];
                (b, *r, s.as_str())
            };
            let max_bottom_h = (ctx.screen_rect().height() * 0.5).max(160.0);
            let bottom_resp = egui::TopBottomPanel::bottom("formix_terminal_panel")
                .resizable(true)
                .default_height(self.app_state.layout.bottom_panel_height)
                .min_height(120.0)
                .max_height(max_bottom_h)
                .show(ctx, |ui| {
                    render_bottom_panel(
                        ui,
                        &mut self.terminal_state,
                        cur_buf,
                        term_tab_count,
                        self.active_terminal_idx,
                        &all_diags,
                        &self.lsp_references,
                        &self.dap_status,
                        &self.dap_locals,
                        &self.dap_stack,
                        cur_shell,
                        cur_running,
                        self.process_runner.is_running(),
                        self.settings.terminal_font_size,
                        lang,
                        &palette,
                    )
                });
            self.app_state.layout.bottom_panel_height = bottom_resp.response.rect.height();
            let term_action = bottom_resp.inner;

            if term_action.new_terminal_tab && self.extra_terminals.len() < 7 {
                let mut new_buf = TerminalBuffer::default();
                let (sess, running, shell_name) =
                    spawn_terminal_for_ctx(&self.workspace_root, ctx, &mut new_buf);
                self.extra_terminals
                    .push((sess, new_buf, running, shell_name));
                self.active_terminal_idx = self.extra_terminals.len();
            }
            if let Some(idx) = term_action.switch_terminal_tab {
                if idx < 1 + self.extra_terminals.len() {
                    self.active_terminal_idx = idx;
                }
            }
            if let Some(idx) = term_action.close_terminal_tab {
                if idx > 0 && idx - 1 < self.extra_terminals.len() {
                    self.extra_terminals.remove(idx - 1);
                    self.active_terminal_idx =
                        self.active_terminal_idx.min(self.extra_terminals.len());
                }
            }
            if let Some(expr) = term_action.evaluate_watch {
                if self.dap_client.is_active() {
                    let frame_id = self.dap_stack.first().map(|f| f.id);
                    self.dap_client.send(DapCommand::Evaluate {
                        expression: expr,
                        frame_id,
                    });
                }
            }
            if let Some(line) = term_action.send_line {
                let target_sess = if self.active_terminal_idx == 0 {
                    self.terminal_session.as_mut()
                } else {
                    self.extra_terminals
                        .get_mut(self.active_terminal_idx - 1)
                        .and_then(|(s, _, _, _)| s.as_mut())
                };
                if let Some(session) = target_sess {
                    if let Err(err) = session.send_line(&line) {
                        self.last_notification = Some(Notification::error(format!(
                            "{}: {err}",
                            lang.t("Terminal write failed", "Uçbirime yazılamadı")
                        )));
                    }
                }
            }
            if term_action.send_ctrl_c {
                let target_sess = if self.active_terminal_idx == 0 {
                    self.terminal_session.as_mut()
                } else {
                    self.extra_terminals
                        .get_mut(self.active_terminal_idx - 1)
                        .and_then(|(s, _, _, _)| s.as_mut())
                };
                if let Some(session) = target_sess {
                    let _ = session.send_ctrl_c();
                }
            }
            if term_action.clear_terminal {
                if self.active_terminal_idx == 0 {
                    self.terminal_buffer.clear();
                } else if let Some((_, buf, _, _)) =
                    self.extra_terminals.get_mut(self.active_terminal_idx - 1)
                {
                    buf.clear();
                }
            }
            if term_action.clear_output {
                self.terminal_state.output_lines.clear();
            }
            if term_action.restart_shell {
                self.restart_terminal();
            }
            if let Some((raw_path, line_1)) = term_action.jump_to_output_link {
                let target_path = if raw_path.is_absolute() {
                    raw_path
                } else {
                    self.workspace_root.join(raw_path)
                };
                let pos = LspPosition {
                    line: line_1.saturating_sub(1),
                    character: 0,
                };
                if let Some(existing_id) = self.tabs.find_by_path(&target_path) {
                    self.activate_tab_in_focused(existing_id);
                    if !self.split_panes.secondary_open
                        || self.split_panes.focused == PaneId::Primary
                    {
                        self.center_mode = CenterMode::Code;
                    }
                    self.pending_jump_cursor = Some(pos);
                } else if target_path.is_file() {
                    self.pending_jump_file = Some((target_path.clone(), pos));
                    self.worker
                        .dispatch(WorkerCommand::OpenFile { path: target_path });
                }
            }
            if let Some((file, pos)) = term_action.jump_to_problem {
                if let Some(existing_id) = self.tabs.find_by_path(&file) {
                    self.activate_tab_in_focused(existing_id);
                    if !self.split_panes.secondary_open
                        || self.split_panes.focused == PaneId::Primary
                    {
                        self.center_mode = CenterMode::Code;
                    }
                    self.pending_jump_cursor = Some(pos);
                } else {
                    self.pending_jump_file = Some((file.clone(), pos));
                    self.worker.dispatch(WorkerCommand::OpenFile { path: file });
                }
            }
            if let Some((file, line_1)) = term_action.jump_to_stack_frame {
                let pos = LspPosition {
                    line: line_1.saturating_sub(1),
                    character: 0,
                };
                if let Some(existing_id) = self.tabs.find_by_path(&file) {
                    self.activate_tab_in_focused(existing_id);
                    if !self.split_panes.secondary_open
                        || self.split_panes.focused == PaneId::Primary
                    {
                        self.center_mode = CenterMode::Code;
                    }
                    self.pending_jump_cursor = Some(pos);
                } else {
                    self.pending_jump_file = Some((file.clone(), pos));
                    self.worker.dispatch(WorkerCommand::OpenFile { path: file });
                }
            }
        }

        // Left Explorer / Toolbox panel
        let active_path = self.tabs.active_tab().and_then(|t| t.path.clone());
        let max_side_w = (ctx.screen_rect().width() * 0.35).max(240.0);
        let left_resp = egui::SidePanel::left("formix_left_panel")
            .resizable(true)
            .default_width(self.app_state.layout.left_panel_width.max(260.0))
            .min_width(220.0)
            .max_width(max_side_w)
            .show(ctx, |ui| {
                render_left_panel(
                    ui,
                    &mut self.explorer_state,
                    &mut self.git_state,
                    self.file_tree.as_ref(),
                    active_path.as_deref(),
                    self.designer_doc.as_ref(),
                    lang,
                    &palette,
                )
            });
        self.app_state.layout.left_panel_width = left_resp.response.rect.width();
        let explorer_action = left_resp.inner;

        self.handle_git_action(explorer_action.git_action);

        if let Some(path) = explorer_action.open_file {
            self.git_state.active_diff = None;
            if let Some(existing) = self.tabs.find_by_path(&path) {
                if is_uidesign_file(&path) {
                    self.split_panes
                        .set_active_in_pane(PaneId::Primary, existing);
                    self.tabs.set_active(existing);
                    self.sync_code_tab_to_designer();
                    self.center_mode = CenterMode::Designer;
                    self.explorer_state.active_tab = LeftPanelTab::Toolbox;
                } else {
                    self.activate_tab_in_focused(existing);
                    if !self.split_panes.secondary_open
                        || self.split_panes.focused == PaneId::Primary
                    {
                        self.center_mode = CenterMode::Code;
                    }
                }
            } else {
                self.worker.dispatch(WorkerCommand::OpenFile { path });
            }
        }
        if explorer_action.create_new_form {
            self.open_new_form_modal();
        }
        if let Some(kind) = explorer_action.start_toolbox_drag {
            if self.designer_doc.is_some() {
                self.center_mode = CenterMode::Designer;
                self.designer_canvas.dragging_toolbox_kind = Some(kind);
            }
        }
        if let Some(kind) = explorer_action.quick_add_widget {
            if let Some(doc) = &mut self.designer_doc {
                self.center_mode = CenterMode::Designer;
                doc.quick_add_widget(kind);
            }
        }
        if let Some(widget_id) = explorer_action.select_widget_id {
            if let Some(doc) = &mut self.designer_doc {
                self.center_mode = CenterMode::Designer;
                doc.select(Some(widget_id));
            }
        }
        if let Some(widget_id) = explorer_action.toggle_lock_widget_id {
            if let Some(doc) = &mut self.designer_doc {
                doc.toggle_lock(&widget_id);
            }
        }
        if let Some(widget_id) = explorer_action.toggle_visible_widget_id {
            if let Some(doc) = &mut self.designer_doc {
                doc.toggle_visibility(&widget_id);
            }
        }
        if let Some((query, options)) = explorer_action.run_search {
            self.worker.dispatch(WorkerCommand::SearchWorkspace {
                root: self.workspace_root.clone(),
                query,
                options,
            });
        }
        if let Some((path, line_1, col)) = explorer_action.jump_to_search_match {
            let pos = LspPosition {
                line: line_1.saturating_sub(1) as u32,
                character: col as u32,
            };
            if let Some(existing_id) = self.tabs.find_by_path(&path) {
                self.activate_tab_in_focused(existing_id);
                if !self.split_panes.secondary_open || self.split_panes.focused == PaneId::Primary {
                    self.center_mode = CenterMode::Code;
                }
                self.pending_jump_cursor = Some(pos);
            } else {
                self.pending_jump_file = Some((path.clone(), pos));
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
            let right_resp = egui::SidePanel::right("formix_right_inspector")
                .resizable(true)
                .default_width(self.app_state.layout.right_panel_width.max(270.0))
                .min_width(235.0)
                .max_width(max_side_w)
                .show(ctx, |ui| {
                    render_inspector_panel(
                        ui,
                        &mut self.inspector_state,
                        self.center_mode,
                        self.tabs.active_tab(),
                        self.designer_doc.as_mut(),
                        &self.profiles,
                        lang,
                        &palette,
                    );
                });
            self.app_state.layout.right_panel_width = right_resp.response.rect.width();
        }

        // Center Editor / Visual Designer panel (single or Split View Primary + Secondary)
        egui::CentralPanel::default().show(ctx, |ui| {
            if let Some(diff_snapshot) = self.git_state.active_diff.clone() {
                if render_diff_view(
                    ui,
                    &diff_snapshot,
                    lang,
                    &palette,
                    self.settings.editor_font_size,
                ) {
                    self.git_state.active_diff = None;
                }
                return;
            }

            if self.split_panes.secondary_open {
                let total_rect = ui.available_rect_before_wrap();
                let total_w = total_rect.width().max(360.0);
                let splitter_w = 6.0_f32;
                let left_w = ((total_w - splitter_w) * self.split_panes.split_ratio)
                    .clamp(200.0, (total_w - 200.0).max(200.0));
                let right_w = (total_w - splitter_w - left_w).max(180.0);

                ui.horizontal_top(|ui| {
                    ui.allocate_ui_with_layout(
                        egui::vec2(left_w, total_rect.height()),
                        egui::Layout::top_down(egui::Align::Min),
                        |ui| {
                            ui.set_clip_rect(ui.max_rect());
                            match self.center_mode {
                                CenterMode::Designer => self.render_designer_in_ui(ui, &palette),
                                CenterMode::Code => {
                                    self.render_code_pane(ui, PaneId::Primary, &palette);
                                }
                            }
                        },
                    );

                    // Resizable draggable splitter between Primary and Secondary panes.
                    let (split_rect, split_resp) = ui.allocate_exact_size(
                        egui::vec2(splitter_w, total_rect.height()),
                        egui::Sense::drag(),
                    );
                    let splitter_col = if split_resp.hovered() || split_resp.dragged() {
                        egui::Color32::from_rgb(
                            palette.accent[0],
                            palette.accent[1],
                            palette.accent[2],
                        )
                    } else {
                        egui::Color32::from_rgb(
                            palette.text_muted[0],
                            palette.text_muted[1],
                            palette.text_muted[2],
                        )
                        .linear_multiply(0.35)
                    };
                    ui.painter().vline(
                        split_rect.center().x,
                        split_rect.y_range(),
                        egui::Stroke::new(1.5_f32, splitter_col),
                    );
                    if split_resp.hovered() || split_resp.dragged() {
                        ui.ctx().set_cursor_icon(egui::CursorIcon::ResizeHorizontal);
                    }
                    if split_resp.dragged() && total_w > splitter_w {
                        let delta_ratio = split_resp.drag_delta().x / (total_w - splitter_w);
                        self.split_panes.split_ratio =
                            (self.split_panes.split_ratio + delta_ratio).clamp(0.2, 0.8);
                    }

                    ui.allocate_ui_with_layout(
                        egui::vec2(right_w, total_rect.height()),
                        egui::Layout::top_down(egui::Align::Min),
                        |ui| {
                            ui.set_clip_rect(ui.max_rect());
                            self.render_code_pane(ui, PaneId::Secondary, &palette);
                        },
                    );
                });
            } else {
                match self.center_mode {
                    CenterMode::Designer => self.render_designer_in_ui(ui, &palette),
                    CenterMode::Code => {
                        if self.split_panes.tabs_for(PaneId::Primary).is_empty() {
                            let recent = self.app_state.recent_workspaces.clone();
                            let w_action = render_welcome_view(ui, &recent, lang, &palette);
                            if w_action.new_project {
                                self.open_new_project_modal();
                            }
                            if w_action.open_folder_focus {
                                self.explorer_state.active_tab = LeftPanelTab::Explorer;
                                self.explorer_state.workspace_focus = true;
                            }
                            if w_action.open_settings {
                                self.settings_modal.open = true;
                            }
                            if w_action.open_palette {
                                self.palette_state.open_commands();
                            }
                            if w_action.new_file {
                                self.open_new_file_modal();
                            }
                            if let Some(ws) = w_action.open_recent_workspace {
                                self.switch_workspace(ws);
                            }
                        } else {
                            self.render_code_pane(ui, PaneId::Primary, &palette);
                        }
                    }
                }
            }
        });

        self.render_dirty_close_modal(ctx);
        self.render_new_file_modal(ctx);
        self.render_new_project_modal(ctx);
        self.render_rename_symbol_modal(ctx);
        self.render_ai_form_modal(ctx);
        self.render_html_import_modal(ctx);
        if matches!(
            render_doctor_modal(ctx, &mut self.doctor_modal, lang, &palette),
            DoctorModalAction::Rescan
        ) {
            self.open_toolchain_doctor();
        }
        if let Some(widget_id) = render_audit_modal(ctx, &mut self.audit_modal, lang, &palette) {
            if let Some(doc) = &mut self.designer_doc {
                doc.select(Some(widget_id));
                self.center_mode = CenterMode::Designer;
            }
        }
        if let Some(snippet) = render_ai_code_modal(ctx, &mut self.ai_code_modal, lang) {
            if let Some(tab_id) = self.tabs.active_id() {
                if let Some(tab) = self.tabs.tab_mut(tab_id) {
                    if !tab.edit_cache.ends_with('\n') && !tab.edit_cache.is_empty() {
                        tab.edit_cache.push('\n');
                    }
                    tab.edit_cache.push_str(&snippet);
                    tab.edit_cache.push('\n');
                    let delta = tab.commit_cache_to_buffer();
                    self.on_tab_modified(tab_id, delta);
                }
            }
        }
        if let Some(doc) = &self.designer_doc {
            render_live_preview_window(
                ctx,
                &doc.design,
                &mut self.live_preview,
                self.settings.language,
            );
        }

        let settings_action = render_settings_modal(
            ctx,
            &mut self.settings_modal,
            &mut self.settings,
            &self.workspace_root,
            &palette,
        );
        if settings_action.reset_defaults {
            let profiles_dir = self.settings.profiles_dir.clone();
            self.settings = AppSettings {
                profiles_dir,
                ..AppSettings::default()
            };
            self.apply_and_save_settings(ctx);
        } else if settings_action.changed {
            self.apply_and_save_settings(ctx);
        }

        // Crash Recovery prompt modal when unsaved drafts were found from a previous session.
        if !self.pending_recovery_drafts.is_empty() {
            let mut restore_all = false;
            let mut discard_all = false;
            egui::Window::new(lang.t(
                "🔄 Crash Recovery — Unsaved Drafts",
                "🔄 Çökme Kurtarma — Kaydedilmemiş Taslaklar",
            ))
            .collapsible(false)
            .anchor(egui::Align2::CENTER_CENTER, egui::vec2(0.0, 0.0))
            .show(ctx, |ui| {
                ui.label(lang.t(
                    "Formix found unsaved drafts from a previous session:",
                    "Formix önceki oturumdan kaydedilmemiş taslaklar buldu:",
                ));
                for snap in &self.pending_recovery_drafts {
                    ui.label(
                        egui::RichText::new(format!("• {}", snap.original_path.display()))
                            .monospace()
                            .small(),
                    );
                }
                ui.add_space(6.0);
                ui.horizontal(|ui| {
                    if ui
                        .button(lang.t("Restore Drafts", "Taslakları Geri Yükle"))
                        .clicked()
                    {
                        restore_all = true;
                    }
                    if ui.button(lang.t("Discard", "Yoksay")).clicked() {
                        discard_all = true;
                    }
                });
            });
            if restore_all {
                let drafts = std::mem::take(&mut self.pending_recovery_drafts);
                for snap in drafts {
                    let _ = std::fs::write(&snap.original_path, &snap.content);
                    self.worker.dispatch(WorkerCommand::OpenFile {
                        path: snap.original_path,
                    });
                }
                self.recovery_manager.clear_all();
                self.toasts.success(lang.t(
                    "Recovered unsaved drafts!",
                    "Kaydedilmemiş taslaklar geri yüklendi!",
                ));
            } else if discard_all {
                self.pending_recovery_drafts.clear();
                self.recovery_manager.clear_all();
            }
        }

        // LSP Code Actions (`Ctrl+.`) quick-fix picker modal.
        if self.code_actions_modal_open {
            let mut chosen_edit: Option<ide_lsp::LspWorkspaceEdit> = None;
            let mut close_ca = false;
            egui::Window::new(lang.t("💡 Code Actions (Ctrl+.)", "💡 Kod Eylemleri (Ctrl+.)"))
                .collapsible(false)
                .anchor(egui::Align2::CENTER_CENTER, egui::vec2(0.0, 0.0))
                .show(ctx, |ui| {
                    for act in &self.lsp_code_actions {
                        if ui.selectable_label(false, &act.title).clicked() {
                            chosen_edit = act.edit.clone();
                            close_ca = true;
                        }
                    }
                    if ui.button(lang.t("Close", "Kapat")).clicked() {
                        close_ca = true;
                    }
                });
            if let Some(ws_edit) = chosen_edit {
                for (file, edits) in ws_edit.changes {
                    if let Some(tab_id) = self.tabs.find_by_path(&file) {
                        if let Some(tab) = self.tabs.tab_mut(tab_id) {
                            tab.edit_cache = apply_lsp_text_edits(&tab.edit_cache, &edits);
                            let delta = tab.commit_cache_to_buffer();
                            self.on_tab_modified(tab_id, delta);
                        }
                    }
                }
                self.toasts
                    .success(lang.t("Applied code action.", "Kod eylemi uygulandı."));
            }
            if close_ca {
                self.code_actions_modal_open = false;
            }
        }

        let pal_action = render_palette_overlay(
            ctx,
            &mut self.palette_state,
            &self.indexed_files,
            self.settings.language,
            &palette,
        );
        if let Some(cmd) = pal_action.run_command {
            self.execute_palette_command(cmd, ctx);
        }
        if let Some(path) = pal_action.open_file {
            if let Some(existing_id) = self.tabs.find_by_path(&path) {
                if is_uidesign_file(&path) {
                    self.split_panes
                        .set_active_in_pane(PaneId::Primary, existing_id);
                    self.tabs.set_active(existing_id);
                    self.center_mode = CenterMode::Designer;
                } else {
                    self.activate_tab_in_focused(existing_id);
                    if !self.split_panes.secondary_open
                        || self.split_panes.focused == PaneId::Primary
                    {
                        self.center_mode = CenterMode::Code;
                    }
                }
            } else {
                self.worker.dispatch(WorkerCommand::OpenFile { path });
            }
        }

        self.toasts.render(ctx, self.settings.language, &palette);

        // Periodic gentle repaint to flush debounced LSP edits and file watcher events.
        ctx.request_repaint_after(Duration::from_millis(120));
    }
}
