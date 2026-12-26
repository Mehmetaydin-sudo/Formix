mod actions;
mod events;
mod modals;

use crate::app_theme::{
    apply_extension_chip, apply_theme, configure_fonts, spawn_terminal_for_ctx,
    template_display_and_desc,
};
use crate::app_v15::{
    generate_offline_commit_message, render_ai_code_modal, render_audit_modal, render_doctor_modal,
    AiCodeModalState, AuditModalState, DoctorModalAction, DoctorModalState,
};
use crate::app_v18::{
    render_explorer_prompt_modal, render_flow_graph_modal, render_goto_line_modal,
    render_goto_symbol_modal, ExplorerPromptModalState, ExplorerPromptResult, FlowGraphModalState,
    GoToLineModalState, GoToSymbolModalState,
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
    RecoverySnapshot, ThemePalette, UiLanguage, WorkspaceConfig, CURRENT_VERSION,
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
    goto_line_modal: GoToLineModalState,
    goto_symbol_modal: GoToSymbolModalState,
    flow_graph_modal: FlowGraphModalState,
    explorer_prompt_modal: ExplorerPromptModalState,
    zen_mode: bool,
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
        if let Some(ws_cfg) = WorkspaceConfig::load_from_workspace(&workspace_root) {
            if let Some(grid) = ws_cfg.grid_size {
                settings.designer_grid_size = grid;
            }
            if let Some(snap) = ws_cfg.snap_to_grid {
                settings.designer_snap_to_grid = snap;
            }
            if let Some(auto_gen) = ws_cfg.auto_codegen_on_save {
                settings.designer_auto_codegen_on_save = auto_gen;
            }
            if let Some(tw) = ws_cfg.tab_width {
                settings.tab_width = tw;
            }
        }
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
            goto_line_modal: GoToLineModalState::default(),
            goto_symbol_modal: GoToSymbolModalState::default(),
            flow_graph_modal: FlowGraphModalState::default(),
            explorer_prompt_modal: ExplorerPromptModalState::default(),
            zen_mode: false,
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
        if designer_action.open_flow_graph {
            self.open_flow_graph_modal();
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
        if self.settings.show_bottom_terminal && !self.zen_mode {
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
        let explorer_action = if !self.zen_mode {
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
            left_resp.inner
        } else {
            Default::default()
        };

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
        if let Some((query, replacement, options)) = explorer_action.replace_workspace {
            match ide_fs::replace_in_workspace(
                &self.workspace_root,
                &query,
                &replacement,
                &options,
                &ide_fs::TreeOptions::default(),
            ) {
                Ok(report) => {
                    self.toasts.success(format!(
                        "Replaced {} occurrence(s) across {} file(s).",
                        report.total_replacements, report.files_modified
                    ));
                    self.worker.dispatch(WorkerCommand::ScanWorkspace {
                        root: self.workspace_root.clone(),
                    });
                }
                Err(err) => {
                    self.toasts.error(format!("Replace failed: {err}"));
                }
            }
        }
        if let Some(path) = explorer_action.rename_entry {
            self.explorer_prompt_modal.open_rename(path);
        }
        if let Some(parent) = explorer_action.create_folder_in {
            self.explorer_prompt_modal.open_new_folder(parent);
        }
        if let Some(path) = explorer_action.duplicate_file {
            match ide_fs::duplicate_file(&path) {
                Ok(new_path) => {
                    self.toasts.success(format!(
                        "{} {}",
                        lang.t("Duplicated:", "Çoğaltıldı:"),
                        new_path
                            .file_name()
                            .and_then(|s| s.to_str())
                            .unwrap_or("copy")
                    ));
                    self.worker.dispatch(WorkerCommand::ScanWorkspace {
                        root: self.workspace_root.clone(),
                    });
                }
                Err(err) => self.toasts.error(format!("Duplicate failed: {err}")),
            }
        }
        if let Some(path) = explorer_action.delete_entry {
            match ide_fs::delete_entry(&path) {
                Ok(()) => {
                    self.toasts.info(format!(
                        "{} {}",
                        lang.t("Deleted:", "Silindi:"),
                        path.file_name().and_then(|s| s.to_str()).unwrap_or("entry")
                    ));
                    self.worker.dispatch(WorkerCommand::ScanWorkspace {
                        root: self.workspace_root.clone(),
                    });
                }
                Err(err) => self.toasts.error(format!("Delete failed: {err}")),
            }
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
        if self.settings.show_right_inspector && !self.zen_mode {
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
        if let Some((line_1, col_1)) = render_goto_line_modal(ctx, &mut self.goto_line_modal, lang)
        {
            self.pending_jump_cursor = Some(LspPosition {
                line: line_1.saturating_sub(1) as u32,
                character: col_1.saturating_sub(1) as u32,
            });
        }
        if let Some(line_1) =
            render_goto_symbol_modal(ctx, &mut self.goto_symbol_modal, lang, &palette)
        {
            self.pending_jump_cursor = Some(LspPosition {
                line: line_1.saturating_sub(1) as u32,
                character: 0,
            });
        }
        if let Some(form_path) =
            render_flow_graph_modal(ctx, &mut self.flow_graph_modal, lang, &palette)
        {
            self.worker
                .dispatch(WorkerCommand::OpenFile { path: form_path });
        }
        if let Some(prompt_res) =
            render_explorer_prompt_modal(ctx, &mut self.explorer_prompt_modal, lang)
        {
            match prompt_res {
                ExplorerPromptResult::Rename { from, new_name } => {
                    let target = from
                        .parent()
                        .unwrap_or(&self.workspace_root)
                        .join(&new_name);
                    match ide_fs::rename_entry(&from, &target) {
                        Ok(()) => {
                            self.toasts.success(format!("Renamed -> {new_name}"));
                            self.worker.dispatch(WorkerCommand::ScanWorkspace {
                                root: self.workspace_root.clone(),
                            });
                        }
                        Err(err) => self.toasts.error(format!("Rename failed: {err}")),
                    }
                }
                ExplorerPromptResult::NewFolder {
                    parent,
                    folder_name,
                } => {
                    let target = parent.join(&folder_name);
                    match ide_fs::create_directory(&target) {
                        Ok(()) => {
                            self.toasts
                                .success(format!("Created folder: {folder_name}"));
                            self.worker.dispatch(WorkerCommand::ScanWorkspace {
                                root: self.workspace_root.clone(),
                            });
                        }
                        Err(err) => self.toasts.error(format!("Create folder failed: {err}")),
                    }
                }
            }
        }
        if let Some(doc) = &self.designer_doc {
            let workspace_forms: Vec<PathBuf> = self
                .indexed_files
                .iter()
                .filter(|f| is_uidesign_file(&f.path))
                .map(|f| f.path.clone())
                .collect();
            render_live_preview_window(
                ctx,
                &doc.design,
                &workspace_forms,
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
