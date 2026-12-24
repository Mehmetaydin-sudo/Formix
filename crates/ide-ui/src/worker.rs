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

#[allow(clippy::too_many_arguments)]
fn generate_ai_form_blocking(
    prompt: &str,
    form_name: &str,
    provider: AiProvider,
    endpoint: &str,
    model: &str,
    api_key: &str,
    base_design: Option<&FormDesign>,
    reference_image: Option<&std::path::Path>,
    lang: UiLanguage,
) -> (FormDesign, String) {
    let offline_fallback = || match base_design {
        Some(existing) => refine_form_from_prompt(existing, prompt),
        None => generate_form_from_prompt(prompt, form_name),
    };

    if provider == AiProvider::Offline {
        let design = offline_fallback();
        let note = if base_design.is_some() {
            lang.t(
                "Refined current form offline! Review changes or press Undo (Ctrl+Z).",
                "Mevcut form çevrimdışı güncellendi! Değişiklikleri inceleyin veya Geri Al (Ctrl+Z) yapın.",
            )
            .to_string()
        } else {
            lang.t(
                "Generated visual form offline! Save or press Generate Code to export.",
                "Çevrimdışı görsel form oluşturuldu! Kodu üretmek için kaydedin veya Kod Üret'e basın.",
            )
            .to_string()
        };
        return (design, note);
    }

    match call_llm_for_form_blocking(
        prompt,
        form_name,
        provider,
        endpoint,
        model,
        api_key,
        base_design,
        reference_image,
    ) {
        Ok(design) => {
            let note = match lang {
                UiLanguage::English => {
                    format!("Generated visual form via {}!", provider.display_name())
                }
                UiLanguage::Turkish => {
                    format!("{} ile görsel form oluşturuldu!", provider.display_name())
                }
            };
            (design, note)
        }
        Err(err) => {
            warn!(
                "AI provider {:?} failed ({err}); falling back to offline form generator",
                provider
            );
            let design = offline_fallback();
            let note = match lang {
                UiLanguage::English => {
                    format!("LLM unavailable ({err}); applied built-in offline engine.")
                }
                UiLanguage::Turkish => {
                    format!("LLM kullanılamadı ({err}); yerleşik çevrimdışı motor uygulandı.")
                }
            };
            (design, note)
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn call_llm_for_form_blocking(
    prompt: &str,
    form_name: &str,
    provider: AiProvider,
    endpoint: &str,
    model: &str,
    api_key: &str,
    base_design: Option<&FormDesign>,
    reference_image: Option<&std::path::Path>,
) -> Result<FormDesign, String> {
    let curl = if cfg!(target_os = "windows") {
        "curl.exe"
    } else {
        "curl"
    };
    let effective_model = if model.trim().is_empty() {
        provider.default_model()
    } else {
        model.trim()
    };
    let effective_endpoint = if endpoint.trim().is_empty() {
        provider.default_endpoint()
    } else {
        endpoint.trim()
    };

    let encoded_img: Option<(String, String)> = reference_image.and_then(|img_path| {
        let bytes = std::fs::read(img_path).ok()?;
        if bytes.is_empty() || bytes.len() > 8 * 1024 * 1024 {
            return None;
        }
        let mime = match img_path
            .extension()
            .and_then(|s| s.to_str())
            .map(|s| s.to_ascii_lowercase())
            .as_deref()
        {
            Some("jpg") | Some("jpeg") => "image/jpeg",
            Some("webp") => "image/webp",
            _ => "image/png",
        };
        Some((mime.to_string(), encode_base64(&bytes)))
    });

    let system_prompt = if encoded_img.is_some() {
        AI_FORM_VISION_SYSTEM_PROMPT
    } else if base_design.is_some() {
        AI_FORM_REFINE_SYSTEM_PROMPT
    } else {
        AI_FORM_SYSTEM_PROMPT
    };

    let user_prompt = if let Some(existing) = base_design {
        build_refine_user_prompt(existing, prompt)
    } else {
        format!("Create a Formix FormDesign JSON named \"{form_name}\" for this request: {prompt}")
    };

    let (url, body_json, auth_header) = match provider {
        AiProvider::Ollama => {
            let mut body = serde_json::json!({
                "model": effective_model,
                "system": system_prompt,
                "prompt": user_prompt,
                "format": "json",
                "stream": false
            });
            if let Some((_, b64)) = &encoded_img {
                body["images"] = serde_json::json!([b64]);
            }
            (effective_endpoint.to_string(), body.to_string(), None)
        }
        AiProvider::Gemini => {
            let key = if !api_key.trim().is_empty() {
                api_key.trim().to_string()
            } else {
                std::env::var("GEMINI_API_KEY").map_err(|_| {
                    "Missing Gemini API key (set in Settings or GEMINI_API_KEY)".to_string()
                })?
            };
            let base = effective_endpoint.trim_end_matches('/');
            let url = format!("{base}/{effective_model}:generateContent?key={key}");
            let mut parts = vec![serde_json::json!({ "text": user_prompt })];
            if let Some((mime, b64)) = &encoded_img {
                parts.push(serde_json::json!({
                    "inlineData": { "mimeType": mime, "data": b64 }
                }));
            }
            let body = serde_json::json!({
                "systemInstruction": { "parts": [{ "text": system_prompt }] },
                "contents": [{ "parts": parts }],
                "generationConfig": { "responseMimeType": "application/json" }
            });
            (url, body.to_string(), None)
        }
        AiProvider::OpenAi => {
            let key = if !api_key.trim().is_empty() {
                api_key.trim().to_string()
            } else {
                std::env::var("OPENAI_API_KEY").map_err(|_| {
                    "Missing OpenAI API key (set in Settings or OPENAI_API_KEY)".to_string()
                })?
            };
            let user_content = if let Some((mime, b64)) = &encoded_img {
                serde_json::json!([
                    { "type": "text", "text": user_prompt },
                    { "type": "image_url", "image_url": { "url": format!("data:{mime};base64,{b64}") } }
                ])
            } else {
                serde_json::json!(user_prompt)
            };
            let body = serde_json::json!({
                "model": effective_model,
                "response_format": { "type": "json_object" },
                "messages": [
                    { "role": "system", "content": system_prompt },
                    { "role": "user", "content": user_content }
                ]
            });
            (
                effective_endpoint.to_string(),
                body.to_string(),
                Some(format!("Authorization: Bearer {key}")),
            )
        }
        AiProvider::Offline => return Err("offline".to_string()),
    };

    #[allow(unused_mut)]
    let mut cmd = std::process::Command::new(curl);
    #[cfg(target_os = "windows")]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x0800_0000);
    }
    cmd.args([
        "-fsSL",
        "--connect-timeout",
        "10",
        "--max-time",
        "45",
        "-X",
        "POST",
        "-H",
        "Content-Type: application/json",
    ]);
    if let Some(auth) = auth_header {
        cmd.arg("-H").arg(auth);
    }
    cmd.arg("-d").arg(&body_json).arg(&url);

    let output = cmd.output().map_err(|e| format!("curl failed: {e}"))?;
    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        return Err(format!("HTTP error: {}", stderr.trim()));
    }

    let raw_resp = String::from_utf8_lossy(&output.stdout);
    let parsed: serde_json::Value =
        serde_json::from_str(&raw_resp).map_err(|e| format!("Invalid API JSON: {e}"))?;

    let content_text = match provider {
        AiProvider::Ollama => parsed
            .get("response")
            .and_then(|v| v.as_str())
            .unwrap_or_default(),
        AiProvider::Gemini => parsed
            .pointer("/candidates/0/content/parts/0/text")
            .and_then(|v| v.as_str())
            .unwrap_or_default(),
        AiProvider::OpenAi => parsed
            .pointer("/choices/0/message/content")
            .and_then(|v| v.as_str())
            .unwrap_or_default(),
        AiProvider::Offline => "",
    };

    parse_ai_form_json(content_text).map_err(|e| format!("Invalid FormDesign JSON: {e}"))
}

fn call_llm_text_blocking(
    system_prompt: &str,
    user_prompt: &str,
    provider: AiProvider,
    endpoint: &str,
    model: &str,
    api_key: &str,
) -> Result<String, String> {
    let curl = if cfg!(target_os = "windows") {
        "curl.exe"
    } else {
        "curl"
    };
    let effective_model = if model.trim().is_empty() {
        provider.default_model()
    } else {
        model.trim()
    };
    let effective_endpoint = if endpoint.trim().is_empty() {
        provider.default_endpoint()
    } else {
        endpoint.trim()
    };

    let (url, body_json, auth_header): (String, String, Option<String>) = match provider {
        AiProvider::Ollama => {
            let body = serde_json::json!({
                "model": effective_model,
                "system": system_prompt,
                "prompt": user_prompt,
                "stream": false
            });
            (effective_endpoint.to_string(), body.to_string(), None)
        }
        AiProvider::Gemini => {
            let key = if !api_key.trim().is_empty() {
                api_key.trim().to_string()
            } else {
                std::env::var("GEMINI_API_KEY").map_err(|_| "Missing GEMINI_API_KEY".to_string())?
            };
            let base = effective_endpoint.trim_end_matches('/');
            let url = format!("{base}/{effective_model}:generateContent?key={key}");
            let body = serde_json::json!({
                "systemInstruction": { "parts": [{ "text": system_prompt }] },
                "contents": [{ "parts": [{ "text": user_prompt }] }]
            });
            (url, body.to_string(), None)
        }
        AiProvider::OpenAi => {
            let key = if !api_key.trim().is_empty() {
                api_key.trim().to_string()
            } else {
                std::env::var("OPENAI_API_KEY").map_err(|_| "Missing OPENAI_API_KEY".to_string())?
            };
            let body = serde_json::json!({
                "model": effective_model,
                "messages": [
                    { "role": "system", "content": system_prompt },
                    { "role": "user", "content": user_prompt }
                ]
            });
            (
                effective_endpoint.to_string(),
                body.to_string(),
                Some(format!("Authorization: Bearer {key}")),
            )
        }
        AiProvider::Offline => return Err("offline".to_string()),
    };

    #[allow(unused_mut)]
    let mut cmd = std::process::Command::new(curl);
    #[cfg(target_os = "windows")]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x0800_0000);
    }
    cmd.args([
        "-fsSL",
        "--connect-timeout",
        "10",
        "--max-time",
        "35",
        "-X",
        "POST",
        "-H",
        "Content-Type: application/json",
    ]);
    if let Some(auth) = auth_header {
        cmd.arg("-H").arg(auth);
    }
    cmd.arg("-d").arg(&body_json).arg(&url);

    let output = cmd.output().map_err(|e| format!("curl failed: {e}"))?;
    if !output.status.success() {
        return Err(String::from_utf8_lossy(&output.stderr).trim().to_string());
    }
    let parsed: serde_json::Value =
        serde_json::from_slice(&output.stdout).map_err(|e| format!("Invalid API JSON: {e}"))?;
    let content = match provider {
        AiProvider::Ollama => parsed
            .get("response")
            .and_then(|v| v.as_str())
            .unwrap_or_default(),
        AiProvider::Gemini => parsed
            .pointer("/candidates/0/content/parts/0/text")
            .and_then(|v| v.as_str())
            .unwrap_or_default(),
        AiProvider::OpenAi => parsed
            .pointer("/choices/0/message/content")
            .and_then(|v| v.as_str())
            .unwrap_or_default(),
        AiProvider::Offline => "",
    };
    let trimmed = content.trim();
    if trimmed.is_empty() {
        Err("empty LLM response".to_string())
    } else {
        Ok(trimmed.to_string())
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

#[derive(Debug)]
pub enum GitCommand {
    Refresh {
        repo_dir: PathBuf,
    },
    Init {
        repo_dir: PathBuf,
    },
    Stage {
        repo_dir: PathBuf,
        file: String,
    },
    Unstage {
        repo_dir: PathBuf,
        file: String,
    },
    StageAll {
        repo_dir: PathBuf,
    },
    Discard {
        repo_dir: PathBuf,
        file: String,
        untracked: bool,
    },
    Commit {
        repo_dir: PathBuf,
        message: String,
    },
    Push {
        repo_dir: PathBuf,
    },
    Pull {
        repo_dir: PathBuf,
    },
    Checkout {
        repo_dir: PathBuf,
        branch: String,
    },
    CreateBranch {
        repo_dir: PathBuf,
        branch: String,
    },
    StashPush {
        repo_dir: PathBuf,
    },
    StashPop {
        repo_dir: PathBuf,
    },
    Diff {
        repo_dir: PathBuf,
        file: String,
        staged: bool,
        untracked: bool,
    },
    GutterDiff {
        repo_dir: PathBuf,
        file: String,
    },
}

#[derive(Debug)]
pub enum GitEvent {
    StatusUpdated {
        status: GitStatus,
        branches: Vec<GitBranch>,
    },
    NotARepository,
    GitNotInstalled,
    DiffLoaded(GitDiff),
    GutterDiffLoaded {
        file: String,
        markers: HashMap<usize, GutterDiffKind>,
    },
    CommitSucceeded(String),
    OperationMessage(Notification),
    Error(String),
}

/// Asynchronous background Git runner backed by Tokio so Git CLI calls never stall the UI.
pub struct GitWorker {
    runtime: Arc<Runtime>,
    tx: Sender<GitEvent>,
    rx: Receiver<GitEvent>,
    repaint_ctx: egui::Context,
    lang: Arc<AtomicU8>,
}

impl GitWorker {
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

    pub fn receiver(&self) -> &Receiver<GitEvent> {
        &self.rx
    }

    pub fn dispatch(&self, cmd: GitCommand) {
        let tx = self.tx.clone();
        let ctx = self.repaint_ctx.clone();
        let lang = decode_lang(self.lang.load(Ordering::Relaxed));

        self.runtime.spawn(async move {
            match cmd {
                GitCommand::Refresh { repo_dir } => {
                    send_refresh(&repo_dir, &tx).await;
                }
                GitCommand::Init { repo_dir } => match ide_git::init(&repo_dir).await {
                    Ok(()) => {
                        let _ = tx.send(GitEvent::OperationMessage(Notification::info(
                            lang.t("Git repository initialized.", "Git deposu başlatıldı."),
                        )));
                        send_refresh(&repo_dir, &tx).await;
                    }
                    Err(err) => send_git_err(err, &tx),
                },
                GitCommand::Stage { repo_dir, file } => {
                    match ide_git::stage(&repo_dir, &file).await {
                        Ok(()) => send_refresh(&repo_dir, &tx).await,
                        Err(err) => send_git_err(err, &tx),
                    }
                }
                GitCommand::Unstage { repo_dir, file } => {
                    match ide_git::unstage(&repo_dir, &file).await {
                        Ok(()) => send_refresh(&repo_dir, &tx).await,
                        Err(err) => send_git_err(err, &tx),
                    }
                }
                GitCommand::StageAll { repo_dir } => match ide_git::stage_all(&repo_dir).await {
                    Ok(()) => send_refresh(&repo_dir, &tx).await,
                    Err(err) => send_git_err(err, &tx),
                },
                GitCommand::Discard {
                    repo_dir,
                    file,
                    untracked,
                } => match ide_git::discard(&repo_dir, &file, untracked).await {
                    Ok(()) => {
                        let _ = tx.send(GitEvent::OperationMessage(Notification::info(format!(
                            "{}: {file}",
                            lang.t("Discarded changes", "Değişiklik geri alındı")
                        ))));
                        send_refresh(&repo_dir, &tx).await;
                    }
                    Err(err) => send_git_err(err, &tx),
                },
                GitCommand::Commit { repo_dir, message } => {
                    match ide_git::commit(&repo_dir, &message).await {
                        Ok(out) => {
                            let first_line = out.lines().next().unwrap_or_else(|| {
                                lang.t("Commit completed.", "Commit tamamlandı.")
                            });
                            let _ = tx.send(GitEvent::CommitSucceeded(first_line.to_string()));
                            send_refresh(&repo_dir, &tx).await;
                        }
                        Err(err) => send_git_err(err, &tx),
                    }
                }
                GitCommand::Push { repo_dir } => match ide_git::push(&repo_dir).await {
                    Ok(_) => {
                        let _ = tx.send(GitEvent::OperationMessage(Notification::info(
                            lang.t("Git push completed.", "Git push tamamlandı."),
                        )));
                        send_refresh(&repo_dir, &tx).await;
                    }
                    Err(err) => send_git_err(err, &tx),
                },
                GitCommand::Pull { repo_dir } => match ide_git::pull(&repo_dir).await {
                    Ok(_) => {
                        let _ = tx.send(GitEvent::OperationMessage(Notification::info(
                            lang.t("Git pull completed.", "Git pull tamamlandı."),
                        )));
                        send_refresh(&repo_dir, &tx).await;
                    }
                    Err(err) => send_git_err(err, &tx),
                },
                GitCommand::Checkout { repo_dir, branch } => {
                    match ide_git::checkout(&repo_dir, &branch).await {
                        Ok(()) => {
                            let _ =
                                tx.send(GitEvent::OperationMessage(Notification::info(format!(
                                    "{}: {branch}",
                                    lang.t("Switched to branch", "Dal değiştirildi")
                                ))));
                            send_refresh(&repo_dir, &tx).await;
                        }
                        Err(err) => send_git_err(err, &tx),
                    }
                }
                GitCommand::CreateBranch { repo_dir, branch } => {
                    match ide_git::create_branch(&repo_dir, &branch).await {
                        Ok(()) => {
                            let _ =
                                tx.send(GitEvent::OperationMessage(Notification::info(format!(
                                    "{}: {branch}",
                                    lang.t("Created & switched to branch", "Yeni dal oluşturuldu")
                                ))));
                            send_refresh(&repo_dir, &tx).await;
                        }
                        Err(err) => send_git_err(err, &tx),
                    }
                }
                GitCommand::StashPush { repo_dir } => {
                    match ide_git::stash_push(&repo_dir, None).await {
                        Ok(_) => {
                            let _ = tx.send(GitEvent::OperationMessage(Notification::info(
                                lang.t("Working changes stashed.", "Değişiklikler stash edildi."),
                            )));
                            send_refresh(&repo_dir, &tx).await;
                        }
                        Err(err) => send_git_err(err, &tx),
                    }
                }
                GitCommand::StashPop { repo_dir } => match ide_git::stash_pop(&repo_dir).await {
                    Ok(_) => {
                        let _ = tx.send(GitEvent::OperationMessage(Notification::info(
                            lang.t("Stash popped onto working tree.", "Stash geri yüklendi."),
                        )));
                        send_refresh(&repo_dir, &tx).await;
                    }
                    Err(err) => send_git_err(err, &tx),
                },
                GitCommand::Diff {
                    repo_dir,
                    file,
                    staged,
                    untracked,
                } => match ide_git::diff(&repo_dir, &file, staged, untracked).await {
                    Ok(diff) => {
                        let _ = tx.send(GitEvent::DiffLoaded(diff));
                    }
                    Err(err) => send_git_err(err, &tx),
                },
                GitCommand::GutterDiff { repo_dir, file } => {
                    if let Ok(markers) = ide_git::file_gutter_diff(&repo_dir, &file).await {
                        let _ = tx.send(GitEvent::GutterDiffLoaded { file, markers });
                    }
                }
            }
            ctx.request_repaint();
        });
    }
}

fn encode_base64(input: &[u8]) -> String {
    const TABLE: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(input.len().div_ceil(3) * 4);
    for chunk in input.chunks(3) {
        let b0 = chunk[0] as u32;
        let b1 = if chunk.len() > 1 { chunk[1] as u32 } else { 0 };
        let b2 = if chunk.len() > 2 { chunk[2] as u32 } else { 0 };
        let triple = (b0 << 16) | (b1 << 8) | b2;
        out.push(TABLE[((triple >> 18) & 0x3F) as usize] as char);
        out.push(TABLE[((triple >> 12) & 0x3F) as usize] as char);
        if chunk.len() > 1 {
            out.push(TABLE[((triple >> 6) & 0x3F) as usize] as char);
        } else {
            out.push('=');
        }
        if chunk.len() > 2 {
            out.push(TABLE[(triple & 0x3F) as usize] as char);
        } else {
            out.push('=');
        }
    }
    out
}

async fn send_refresh(repo_dir: &std::path::Path, tx: &Sender<GitEvent>) {
    match ide_git::status(repo_dir).await {
        Ok(status) => {
            let branches = ide_git::list_branches(repo_dir).await.unwrap_or_default();
            let _ = tx.send(GitEvent::StatusUpdated { status, branches });
        }
        Err(err) => send_git_err(err, tx),
    }
}

fn send_git_err(err: GitError, tx: &Sender<GitEvent>) {
    match err {
        GitError::GitNotInstalled => {
            let _ = tx.send(GitEvent::GitNotInstalled);
        }
        GitError::NotARepository => {
            let _ = tx.send(GitEvent::NotARepository);
        }
        other => {
            let _ = tx.send(GitEvent::Error(other.to_string()));
        }
    }
}
