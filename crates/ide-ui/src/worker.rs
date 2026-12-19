use crossbeam_channel::{unbounded, Receiver, Sender};
use ide_codegen::{
    create_project_from_template, write_generated_files, CodegenRegistry, CreatedProject,
    ProjectTemplateKind, WriteReport,
};
use ide_core::Notification;
use ide_designer::FormDesign;
use ide_editor::{HighlightSpan, TabId, TextEditDelta, TreeSitterHighlighter};
use ide_fs::{
    create_file, index_workspace_files, read_file_to_string, scan_directory, search_workspace,
    write_string_to_file, FsNode, IndexedFile, SearchMatch, SearchOptions, TreeOptions,
};
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::Arc;
use tokio::runtime::Runtime;
use tracing::warn;

#[derive(Debug)]
pub enum WorkerCommand {
    ScanWorkspace {
        root: PathBuf,
    },
    OpenFile {
        path: PathBuf,
    },
    SaveFile {
        path: PathBuf,
        content: String,
    },
    CreateFile {
        path: PathBuf,
    },
    GenerateCode {
        target_id: String,
        form_name: String,
        design: Box<FormDesign>,
        output_dir: PathBuf,
        open_user_stub: bool,
    },
    CreateProject {
        parent_dir: PathBuf,
        project_name: String,
        template: ProjectTemplateKind,
    },
    SearchWorkspace {
        root: PathBuf,
        query: String,
        options: SearchOptions,
    },
}

#[derive(Debug)]
pub enum WorkerEvent {
    WorkspaceScanned {
        root: PathBuf,
        tree: FsNode,
        indexed_files: Vec<IndexedFile>,
    },
    FileOpened {
        path: PathBuf,
        content: String,
    },
    FileSaved {
        path: PathBuf,
    },
    FileCreated {
        path: PathBuf,
    },
    CodeGenerated {
        report: WriteReport,
        designer_content: String,
        open_user_stub: bool,
    },
    ProjectCreated(CreatedProject),
    SearchResults {
        matches: Vec<SearchMatch>,
        error: Option<String>,
    },
    Notification(Notification),
}

/// Offloads all filesystem scanning and I/O to a background Tokio runtime so UI never blocks.
pub struct BackgroundWorker {
    runtime: Arc<Runtime>,
    tx: Sender<WorkerEvent>,
    rx: Receiver<WorkerEvent>,
    repaint_ctx: egui::Context,
}

impl BackgroundWorker {
    pub fn new(runtime: Arc<Runtime>, repaint_ctx: egui::Context) -> Self {
        let (tx, rx) = unbounded();
        Self {
            runtime,
            tx,
            rx,
            repaint_ctx,
        }
    }

    pub fn receiver(&self) -> &Receiver<WorkerEvent> {
        &self.rx
    }

    pub fn dispatch(&self, cmd: WorkerCommand) {
        let tx = self.tx.clone();
        let ctx = self.repaint_ctx.clone();

        self.runtime.spawn_blocking(move || {
            match cmd {
                WorkerCommand::ScanWorkspace { root } => {
                    let opts = TreeOptions::default();
                    match scan_directory(&root, &opts) {
                        Ok(tree) => {
                            let indexed_files = index_workspace_files(&root, &opts);
                            let _ = tx.send(WorkerEvent::WorkspaceScanned {
                                root,
                                tree,
                                indexed_files,
                            });
                        }
                        Err(err) => {
                            warn!("Workspace scan failed: {}", err);
                            let _ = tx.send(WorkerEvent::Notification(Notification::error(
                                format!("Workspace scan failed: {err}"),
                            )));
                        }
                    }
                }
                WorkerCommand::OpenFile { path } => match read_file_to_string(&path) {
                    Ok(content) => {
                        let _ = tx.send(WorkerEvent::FileOpened { path, content });
                    }
                    Err(err) => {
                        warn!("Failed to open {:?}: {}", path, err);
                        let _ = tx.send(WorkerEvent::Notification(Notification::error(format!(
                            "Could not open '{}': {err}",
                            path.display()
                        ))));
                    }
                },
                WorkerCommand::SaveFile { path, content } => {
                    match write_string_to_file(&path, &content) {
                        Ok(()) => {
                            let _ = tx.send(WorkerEvent::FileSaved { path });
                        }
                        Err(err) => {
                            warn!("Failed to save {:?}: {}", path, err);
                            let _ = tx.send(WorkerEvent::Notification(Notification::error(
                                format!("Could not save '{}': {err}", path.display()),
                            )));
                        }
                    }
                }
                WorkerCommand::CreateFile { path } => {
                    let create_res = if is_uidesign_file(&path) && !path.exists() {
                        let form_name = path
                            .file_name()
                            .and_then(|n| n.to_str())
                            .map(|n| n.trim_end_matches(".uidesign.json"))
                            .filter(|s| !s.is_empty())
                            .unwrap_or("MainForm");
                        let starter = ide_designer::FormDesign::new_empty(form_name)
                            .to_json_pretty()
                            .unwrap_or_else(|_| "{}".to_string());
                        write_string_to_file(&path, &starter)
                    } else {
                        create_file(&path)
                    };
                    match create_res {
                        Ok(()) => {
                            let _ = tx.send(WorkerEvent::FileCreated { path });
                        }
                        Err(err) => {
                            warn!("Failed to create {:?}: {}", path, err);
                            let _ = tx.send(WorkerEvent::Notification(Notification::error(
                                format!("Could not create '{}': {err}", path.display()),
                            )));
                        }
                    }
                }
                WorkerCommand::GenerateCode {
                    target_id,
                    form_name,
                    design,
                    output_dir,
                    open_user_stub,
                } => {
                    let registry = CodegenRegistry::with_builtin_generators();
                    match registry.generate(&target_id, &design, &form_name) {
                        Ok(files) => {
                            let designer_content = files.designer_file.content.clone();
                            match write_generated_files(&output_dir, &files) {
                                Ok(report) => {
                                    let _ = tx.send(WorkerEvent::CodeGenerated {
                                        report,
                                        designer_content,
                                        open_user_stub,
                                    });
                                }
                                Err(err) => {
                                    warn!(
                                        "Codegen write failed for target '{}': {}",
                                        target_id, err
                                    );
                                    let _ =
                                        tx.send(WorkerEvent::Notification(Notification::error(
                                            format!("Kod dosyası yazılamadı: {err}"),
                                        )));
                                }
                            }
                        }
                        Err(err) => {
                            warn!("Codegen failed for target '{}': {}", target_id, err);
                            let _ = tx.send(WorkerEvent::Notification(Notification::error(
                                format!("Kod üretimi başarısız: {err}"),
                            )));
                        }
                    }
                }
                WorkerCommand::CreateProject {
                    parent_dir,
                    project_name,
                    template,
                } => match create_project_from_template(&parent_dir, &project_name, template) {
                    Ok(created) => {
                        let _ = tx.send(WorkerEvent::ProjectCreated(created));
                    }
                    Err(err) => {
                        warn!("Project template creation failed: {}", err);
                        let _ = tx.send(WorkerEvent::Notification(Notification::error(format!(
                            "Proje oluşturulamadı: {err}"
                        ))));
                    }
                },
                WorkerCommand::SearchWorkspace {
                    root,
                    query,
                    options,
                } => match search_workspace(&root, &query, &options, &TreeOptions::default()) {
                    Ok(matches) => {
                        let _ = tx.send(WorkerEvent::SearchResults {
                            matches,
                            error: None,
                        });
                    }
                    Err(err) => {
                        let _ = tx.send(WorkerEvent::SearchResults {
                            matches: Vec::new(),
                            error: Some(err.to_string()),
                        });
                    }
                },
            }
            ctx.request_repaint();
        });
    }
}

#[derive(Debug)]
pub enum HighlightCommand {
    Parse {
        tab_id: TabId,
        grammar_name: String,
        revision: u64,
        text: String,
        delta: Option<TextEditDelta>,
    },
    RemoveTab {
        tab_id: TabId,
    },
}

#[derive(Debug)]
pub struct HighlightResult {
    pub tab_id: TabId,
    pub revision: u64,
    pub spans: Vec<HighlightSpan>,
}

/// Runs incremental `tree-sitter` parsing on a dedicated background task so large files never
/// stall the `egui` frame loop.
pub struct HighlightWorker {
    cmd_tx: Sender<HighlightCommand>,
    res_rx: Receiver<HighlightResult>,
}

impl HighlightWorker {
    pub fn new(runtime: &Arc<Runtime>, repaint_ctx: egui::Context) -> Self {
        let (cmd_tx, cmd_rx) = unbounded::<HighlightCommand>();
        let (res_tx, res_rx) = unbounded::<HighlightResult>();

        runtime.spawn_blocking(move || {
            let mut highlighters: HashMap<TabId, (String, TreeSitterHighlighter)> = HashMap::new();

            while let Ok(first_cmd) = cmd_rx.recv() {
                // Drain queued commands so rapid typing coalesces stale full parses gracefully.
                let mut batch = vec![first_cmd];
                while let Ok(next) = cmd_rx.try_recv() {
                    batch.push(next);
                }

                for cmd in batch {
                    match cmd {
                        HighlightCommand::RemoveTab { tab_id } => {
                            highlighters.remove(&tab_id);
                        }
                        HighlightCommand::Parse {
                            tab_id,
                            grammar_name,
                            revision,
                            text,
                            delta,
                        } => {
                            let needs_reinit = highlighters
                                .get(&tab_id)
                                .is_none_or(|(name, _)| name != &grammar_name);

                            if needs_reinit {
                                match TreeSitterHighlighter::from_grammar_name(&grammar_name) {
                                    Ok(Some(hl)) => {
                                        highlighters.insert(tab_id, (grammar_name.clone(), hl));
                                    }
                                    Ok(None) => {
                                        highlighters.remove(&tab_id);
                                        let _ = res_tx.send(HighlightResult {
                                            tab_id,
                                            revision,
                                            spans: Vec::new(),
                                        });
                                        repaint_ctx.request_repaint();
                                        continue;
                                    }
                                    Err(err) => {
                                        warn!(
                                            "Tree-sitter init failed for '{}': {}",
                                            grammar_name, err
                                        );
                                        continue;
                                    }
                                }
                            }

                            if let Some((_, hl)) = highlighters.get_mut(&tab_id) {
                                let spans = hl.parse_incremental(&text, delta.as_ref());
                                let _ = res_tx.send(HighlightResult {
                                    tab_id,
                                    revision,
                                    spans,
                                });
                                repaint_ctx.request_repaint();
                            }
                        }
                    }
                }
            }
        });

        Self { cmd_tx, res_rx }
    }

    pub fn receiver(&self) -> &Receiver<HighlightResult> {
        &self.res_rx
    }

    pub fn request_parse(
        &self,
        tab_id: TabId,
        grammar_name: String,
        revision: u64,
        text: String,
        delta: Option<TextEditDelta>,
    ) {
        let _ = self.cmd_tx.send(HighlightCommand::Parse {
            tab_id,
            grammar_name,
            revision,
            text,
            delta,
        });
    }

    pub fn remove_tab(&self, tab_id: TabId) {
        let _ = self.cmd_tx.send(HighlightCommand::RemoveTab { tab_id });
    }
}

pub fn is_uidesign_file(path: &std::path::Path) -> bool {
    path.file_name()
        .and_then(|n| n.to_str())
        .is_some_and(|name| name.to_ascii_lowercase().ends_with(".uidesign.json"))
}
