mod ai_client;
mod git_worker;
mod highlight;

pub use git_worker::{GitCommand, GitEvent, GitWorker};
pub use highlight::HighlightWorker;

use ai_client::{call_llm_text_blocking, generate_ai_form_blocking};

use crossbeam_channel::{unbounded, Receiver, Sender};
use ide_codegen::{
    create_project_from_template, write_generated_files, CodegenRegistry, CreatedProject,
    ProjectTemplateKind, WriteReport,
};
use ide_core::{run_toolchain_doctor, AiProvider, Notification, ToolchainCheck, UiLanguage};
use ide_designer::{
    build_refine_user_prompt, generate_form_from_prompt, parse_ai_form_json,
    refine_form_from_prompt, FormDesign, AI_FORM_REFINE_SYSTEM_PROMPT, AI_FORM_SYSTEM_PROMPT,
    AI_FORM_VISION_SYSTEM_PROMPT,
};
use ide_editor::{HighlightSpan, TabId, TextEditDelta, TreeSitterHighlighter};
use ide_fs::{
    create_file, index_workspace_files, read_file_to_string, scan_directory, search_workspace,
    write_string_to_file, FsNode, IndexedFile, SearchMatch, SearchOptions, TreeOptions,
};
use ide_git::{GitBranch, GitDiff, GitError, GitStatus, GutterDiffKind};
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU8, Ordering};
use std::sync::Arc;
use tokio::runtime::Runtime;
use tracing::warn;

fn encode_lang(lang: UiLanguage) -> u8 {
    match lang {
        UiLanguage::English => 0,
        UiLanguage::Turkish => 1,
    }
}

fn decode_lang(code: u8) -> UiLanguage {
    match code {
        1 => UiLanguage::Turkish,
        _ => UiLanguage::English,
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AiCodeTaskTarget {
    CodeModal,
    GitCommitBox,
}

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
    GenerateAiForm {
        prompt: String,
        form_name: String,
        provider: AiProvider,
        endpoint: String,
        model: String,
        api_key: String,
        base_design: Option<Box<FormDesign>>,
        reference_image: Option<PathBuf>,
    },
    RunToolchainDoctor,
    RunAiCodeTask {
        title: String,
        system_prompt: String,
        user_prompt: String,
        provider: AiProvider,
        endpoint: String,
        model: String,
        api_key: String,
        fallback_text: String,
        target: AiCodeTaskTarget,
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
    AiFormGenerated {
        design: Box<FormDesign>,
        form_name: String,
        note: String,
    },
    ToolchainDoctorReady(Vec<ToolchainCheck>),
    AiCodeTaskFinished {
        title: String,
        result_text: String,
        target: AiCodeTaskTarget,
    },
    Notification(Notification),
}

/// Offloads all filesystem scanning and I/O to a background Tokio runtime so UI never blocks.
pub struct BackgroundWorker {
    runtime: Arc<Runtime>,
    tx: Sender<WorkerEvent>,
    rx: Receiver<WorkerEvent>,
    repaint_ctx: egui::Context,
    lang: Arc<AtomicU8>,
}

impl BackgroundWorker {
    pub fn new(runtime: Arc<Runtime>, repaint_ctx: egui::Context, lang: UiLanguage) -> Self {
        let (tx, rx) = unbounded();
        Self {
            runtime,
            tx,
            rx,
            repaint_ctx,
            lang: Arc::new(AtomicU8::new(encode_lang(lang))),
        }
    }

    pub fn set_language(&self, lang: UiLanguage) {
        self.lang.store(encode_lang(lang), Ordering::Relaxed);
    }

    pub fn receiver(&self) -> &Receiver<WorkerEvent> {
        &self.rx
    }

    pub fn dispatch(&self, cmd: WorkerCommand) {
        let tx = self.tx.clone();
        let ctx = self.repaint_ctx.clone();
        let lang = decode_lang(self.lang.load(Ordering::Relaxed));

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
                            let _ =
                                tx.send(WorkerEvent::Notification(Notification::error(format!(
                                    "{}: {err}",
                                    lang.t("Workspace scan failed", "Çalışma alanı taranamadı")
                                ))));
                        }
                    }
                }
                WorkerCommand::OpenFile { path } => match read_file_to_string(&path) {
                    Ok(content) => {
                        let _ = tx.send(WorkerEvent::FileOpened { path, content });
                    }
                    Err(err) => {
                        warn!("Failed to open {:?}: {}", path, err);
                        let _ =
                            tx.send(WorkerEvent::Notification(Notification::error(match lang {
                                UiLanguage::English => {
                                    format!("Could not open '{}': {err}", path.display())
                                }
                                UiLanguage::Turkish => {
                                    format!("'{}' açılamadı: {err}", path.display())
                                }
                            })));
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
                                match lang {
                                    UiLanguage::English => {
                                        format!("Could not save '{}': {err}", path.display())
                                    }
                                    UiLanguage::Turkish => {
                                        format!("'{}' kaydedilemedi: {err}", path.display())
                                    }
                                },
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
                                match lang {
                                    UiLanguage::English => {
                                        format!("Could not create '{}': {err}", path.display())
                                    }
                                    UiLanguage::Turkish => {
                                        format!("'{}' oluşturulamadı: {err}", path.display())
                                    }
                                },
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
                    let mut registry = CodegenRegistry::with_builtin_generators();
                    registry.load_plugins_from_dir(&output_dir.join("plugins"));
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
                                    let _ = tx.send(WorkerEvent::Notification(
                                        Notification::error(format!(
                                            "{}: {err}",
                                            lang.t(
                                                "Could not write generated code",
                                                "Kod dosyası yazılamadı"
                                            )
                                        )),
                                    ));
                                }
                            }
                        }
                        Err(err) => {
                            warn!("Codegen failed for target '{}': {}", target_id, err);
                            let _ =
                                tx.send(WorkerEvent::Notification(Notification::error(format!(
                                    "{}: {err}",
                                    lang.t("Code generation failed", "Kod üretimi başarısız")
                                ))));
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
                            "{}: {err}",
                            lang.t("Could not create project", "Proje oluşturulamadı")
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
                WorkerCommand::GenerateAiForm {
                    prompt,
                    form_name,
                    provider,
                    endpoint,
                    model,
                    api_key,
                    base_design,
                    reference_image,
                } => {
                    let (design, note) = generate_ai_form_blocking(
                        &prompt,
                        &form_name,
                        provider,
                        &endpoint,
                        &model,
                        &api_key,
                        base_design.as_deref(),
                        reference_image.as_deref(),
                        lang,
                    );
                    let _ = tx.send(WorkerEvent::AiFormGenerated {
                        design: Box::new(design),
                        form_name,
                        note,
                    });
                }
                WorkerCommand::RunToolchainDoctor => {
                    let checks = run_toolchain_doctor();
                    let _ = tx.send(WorkerEvent::ToolchainDoctorReady(checks));
                }
                WorkerCommand::RunAiCodeTask {
                    title,
                    system_prompt,
                    user_prompt,
                    provider,
                    endpoint,
                    model,
                    api_key,
                    fallback_text,
                    target,
                } => {
                    let result_text = if provider == AiProvider::Offline {
                        fallback_text
                    } else {
                        call_llm_text_blocking(
                            &system_prompt,
                            &user_prompt,
                            provider,
                            &endpoint,
                            &model,
                            &api_key,
                        )
                        .unwrap_or(fallback_text)
                    };
                    let _ = tx.send(WorkerEvent::AiCodeTaskFinished {
                        title,
                        result_text,
                        target,
                    });
                }
            }
            ctx.request_repaint();
        });
    }
}

pub fn is_uidesign_file(path: &std::path::Path) -> bool {
    path.file_name()
        .and_then(|n| n.to_str())
        .is_some_and(|name| name.to_ascii_lowercase().ends_with(".uidesign.json"))
}
