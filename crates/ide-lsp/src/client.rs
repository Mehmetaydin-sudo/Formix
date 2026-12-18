use crate::error::LspError;
use crate::position::{LspPosition, LspRange};
use crate::transport::{read_message, write_message};
use crate::uri::{file_uri_to_path, path_to_file_uri};
use crossbeam_channel::Sender;
use ide_core::LanguageProfile;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::sync::Arc;
use tokio::io::{AsyncBufReadExt, BufReader};
use tokio::process::Command;
use tokio::runtime::Runtime;
use tokio::sync::mpsc;
use tracing::{debug, info, warn};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LspServerConfig {
    pub language_name: String,
    pub language_id: String,
    pub command: String,
    pub args: Vec<String>,
    pub workspace_root: PathBuf,
}

impl LspServerConfig {
    pub fn from_profile(
        profile: &LanguageProfile,
        workspace_root: PathBuf,
    ) -> Result<Self, LspError> {
        if profile.lsp_command.trim().is_empty() {
            return Err(LspError::MissingServerCommand(profile.name.clone()));
        }
        let language_id = profile
            .treesitter_grammar
            .clone()
            .unwrap_or_else(|| profile.name.to_ascii_lowercase());
        Ok(Self {
            language_name: profile.name.clone(),
            language_id,
            command: profile.lsp_command.clone(),
            args: profile.lsp_args.clone(),
            workspace_root,
        })
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LspStatus {
    Stopped,
    Starting(String),
    Ready(String),
    Unavailable(String),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum DiagnosticSeverity {
    Error,
    Warning,
    Information,
    Hint,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Diagnostic {
    pub file: PathBuf,
    pub range: LspRange,
    pub severity: DiagnosticSeverity,
    pub message: String,
    pub source: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CompletionItem {
    pub label: String,
    pub detail: Option<String>,
    pub insert_text: Option<String>,
    pub kind: Option<u32>,
}

/// Asynchronous events pushed from LSP server tasks back to the UI thread.
#[derive(Debug, Clone)]
pub enum LspEvent {
    StatusChanged {
        language: String,
        status: LspStatus,
    },
    Diagnostics {
        file: PathBuf,
        diagnostics: Vec<Diagnostic>,
    },
    Completions {
        request_id: u64,
        file: PathBuf,
        items: Vec<CompletionItem>,
    },
}

enum ServerCommand {
    DidOpen {
        path: PathBuf,
        language_id: String,
        text: String,
        version: i32,
    },
    DidChange {
        path: PathBuf,
        text: String,
        version: i32,
    },
    DidSave {
        path: PathBuf,
        text: String,
    },
    DidClose {
        path: PathBuf,
    },
    Completion {
        request_id: u64,
        path: PathBuf,
        position: LspPosition,
    },
    Shutdown,
}

/// Manages one background LSP server task per active language profile.
pub struct LspManager {
    runtime: Arc<Runtime>,
    workspace_root: PathBuf,
    event_tx: Sender<LspEvent>,
    repaint_cb: Arc<dyn Fn() + Send + Sync>,
    servers: HashMap<String, mpsc::UnboundedSender<ServerCommand>>,
    next_completion_id: u64,
}

impl LspManager {
    pub fn new(
        runtime: Arc<Runtime>,
        workspace_root: PathBuf,
        event_tx: Sender<LspEvent>,
        repaint_cb: Arc<dyn Fn() + Send + Sync>,
    ) -> Self {
        Self {
            runtime,
            workspace_root,
            event_tx,
            repaint_cb,
            servers: HashMap::new(),
            next_completion_id: 0,
        }
    }

    pub fn set_workspace_root(&mut self, new_root: PathBuf) {
        self.shutdown_all();
        self.workspace_root = new_root;
    }

    fn ensure_server(
        &mut self,
        profile: &LanguageProfile,
    ) -> Option<&mpsc::UnboundedSender<ServerCommand>> {
        let key = profile.name.to_ascii_lowercase();
        if !self.servers.contains_key(&key) {
            let config = match LspServerConfig::from_profile(profile, self.workspace_root.clone()) {
                Ok(cfg) => cfg,
                Err(err) => {
                    let _ = self.event_tx.send(LspEvent::StatusChanged {
                        language: profile.name.clone(),
                        status: LspStatus::Unavailable(err.to_string()),
                    });
                    (self.repaint_cb)();
                    return None;
                }
            };

            let (cmd_tx, cmd_rx) = mpsc::unbounded_channel();
            let event_tx = self.event_tx.clone();
            let repaint_cb = Arc::clone(&self.repaint_cb);

            self.runtime.spawn(async move {
                run_lsp_server_task(config, cmd_rx, event_tx, repaint_cb).await;
            });

            self.servers.insert(key.clone(), cmd_tx);
        }

        self.servers.get(&key)
    }

    pub fn did_open(
        &mut self,
        profile: &LanguageProfile,
        path: PathBuf,
        text: String,
        version: i32,
    ) {
        let language_id = profile
            .treesitter_grammar
            .clone()
            .unwrap_or_else(|| profile.name.to_ascii_lowercase());
        if let Some(tx) = self.ensure_server(profile) {
            let _ = tx.send(ServerCommand::DidOpen {
                path,
                language_id,
                text,
                version,
            });
        }
    }

    pub fn did_change(
        &mut self,
        profile: &LanguageProfile,
        path: PathBuf,
        text: String,
        version: i32,
    ) {
        if let Some(tx) = self.ensure_server(profile) {
            let _ = tx.send(ServerCommand::DidChange {
                path,
                text,
                version,
            });
        }
    }

    pub fn did_save(&mut self, profile: &LanguageProfile, path: PathBuf, text: String) {
        if let Some(tx) = self.ensure_server(profile) {
            let _ = tx.send(ServerCommand::DidSave { path, text });
        }
    }

    pub fn did_close(&mut self, profile: &LanguageProfile, path: PathBuf) {
        let key = profile.name.to_ascii_lowercase();
        if let Some(tx) = self.servers.get(&key) {
            let _ = tx.send(ServerCommand::DidClose { path });
        }
    }

    pub fn request_completion(
        &mut self,
        profile: &LanguageProfile,
        path: PathBuf,
        position: LspPosition,
    ) -> Option<u64> {
        self.next_completion_id = self.next_completion_id.wrapping_add(1);
        let request_id = self.next_completion_id;
        let tx = self.ensure_server(profile)?;
        if tx
            .send(ServerCommand::Completion {
                request_id,
                path,
                position,
            })
            .is_ok()
        {
            Some(request_id)
        } else {
            None
        }
    }

    /// Sends graceful `shutdown` + `exit` to all running servers.
    pub fn shutdown_all(&mut self) {
        for (_, tx) in self.servers.drain() {
            let _ = tx.send(ServerCommand::Shutdown);
        }
    }
}

impl Drop for LspManager {
    fn drop(&mut self) {
        self.shutdown_all();
    }
}

async fn run_lsp_server_task(
    config: LspServerConfig,
    mut cmd_rx: mpsc::UnboundedReceiver<ServerCommand>,
    event_tx: Sender<LspEvent>,
    repaint_cb: Arc<dyn Fn() + Send + Sync>,
) {
    let emit_status = |status: LspStatus| {
        let _ = event_tx.send(LspEvent::StatusChanged {
            language: config.language_name.clone(),
            status,
        });
        (repaint_cb)();
    };

    emit_status(LspStatus::Starting(config.command.clone()));

    let mut command = Command::new(&config.command);
    command
        .args(&config.args)
        .current_dir(&config.workspace_root)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .kill_on_drop(true);

    #[cfg(target_os = "windows")]
    {
        // CREATE_NO_WINDOW prevents flashing an empty console window on Windows.
        command.creation_flags(0x0800_0000);
    }

    let mut child = match command.spawn() {
        Ok(c) => c,
        Err(err) => {
            let msg = if err.kind() == std::io::ErrorKind::NotFound {
                format!(
                    "'{}' not found in PATH ({})",
                    config.command, config.language_name
                )
            } else {
                format!("failed to start '{}': {err}", config.command)
            };
            warn!("LSP unavailable: {}", msg);
            emit_status(LspStatus::Unavailable(msg));
            return;
        }
    };

    let Some(mut stdin) = child.stdin.take() else {
        emit_status(LspStatus::Unavailable(format!(
            "'{}' stdin pipe unavailable",
            config.command
        )));
        return;
    };
    let Some(stdout) = child.stdout.take() else {
        emit_status(LspStatus::Unavailable(format!(
            "'{}' stdout pipe unavailable",
            config.command
        )));
        return;
    };

    // Drain stderr quietly to logs so child processes never block on a full stderr pipe.
    if let Some(stderr) = child.stderr.take() {
        let server_name = config.command.clone();
        tokio::spawn(async move {
            let mut lines = BufReader::new(stderr).lines();
            while let Ok(Some(line)) = lines.next_line().await {
                debug!("[LSP {server_name} stderr] {line}");
            }
        });
    }

    let (msg_tx, mut msg_rx) = mpsc::unbounded_channel::<Value>();
    let server_cmd_name = config.command.clone();
    tokio::spawn(async move {
        let mut reader = BufReader::new(stdout);
        loop {
            match read_message(&mut reader).await {
                Ok(Some(val)) => {
                    if msg_tx.send(val).is_err() {
                        break;
                    }
                }
                Ok(None) => {
                    info!("LSP server '{}' closed stdout", server_cmd_name);
                    break;
                }
                Err(err) => {
                    warn!("LSP server '{}' read error: {}", server_cmd_name, err);
                    break;
                }
            }
        }
    });

    // Send `initialize` handshake.
    let init_id: i64 = 1;
    let root_uri = path_to_file_uri(&config.workspace_root);
    let init_request = json!({
        "jsonrpc": "2.0",
        "id": init_id,
        "method": "initialize",
        "params": {
            "processId": std::process::id(),
            "rootUri": root_uri,
            "workspaceFolders": [{
                "uri": root_uri,
                "name": config.workspace_root
                    .file_name()
                    .and_then(|n| n.to_str())
                    .unwrap_or("workspace")
            }],
            "capabilities": {
                "textDocument": {
                    "synchronization": {
                        "didSave": true,
                        "willSave": false,
                        "willSaveWaitUntil": false
                    },
                    "publishDiagnostics": {
                        "relatedInformation": false
                    },
                    "completion": {
                        "completionItem": {
                            "snippetSupport": false
                        }
                    }
                }
            }
        }
    });

    if let Err(err) = write_message(&mut stdin, &init_request).await {
        emit_status(LspStatus::Unavailable(format!(
            "LSP initialize failed: {err}"
        )));
        return;
    }

    let mut next_rpc_id: i64 = 2;
    let mut initialized = false;
    let mut queued_commands: Vec<ServerCommand> = Vec::new();
    let mut pending_completions: HashMap<i64, (u64, PathBuf)> = HashMap::new();

    loop {
        tokio::select! {
            maybe_msg = msg_rx.recv() => {
                let Some(msg) = maybe_msg else {
                    emit_status(LspStatus::Stopped);
                    break;
                };

                // Handle JSON-RPC response (`id` present, `method` absent).
                if let Some(id_val) = msg.get("id").and_then(Value::as_i64) {
                    if !initialized && id_val == init_id {
                        let initialized_notif = json!({
                            "jsonrpc": "2.0",
                            "method": "initialized",
                            "params": {}
                        });
                        if write_message(&mut stdin, &initialized_notif).await.is_err() {
                            emit_status(LspStatus::Stopped);
                            break;
                        }
                        initialized = true;
                        info!("LSP '{}' initialized for {}", config.command, config.language_name);
                        emit_status(LspStatus::Ready(config.command.clone()));

                        for queued in queued_commands.drain(..) {
                            if handle_server_command(
                                queued,
                                &mut stdin,
                                &mut next_rpc_id,
                                &mut pending_completions,
                            ).await {
                                let _ = graceful_shutdown(&mut stdin, &mut next_rpc_id).await;
                                return;
                            }
                        }
                    } else if let Some((req_id, file)) = pending_completions.remove(&id_val) {
                        let items = parse_completion_response(&msg);
                        let _ = event_tx.send(LspEvent::Completions {
                            request_id: req_id,
                            file,
                            items,
                        });
                        (repaint_cb)();
                    }
                    continue;
                }

                // Handle server notification (`method` present).
                if let Some(method) = msg.get("method").and_then(Value::as_str) {
                    if method == "textDocument/publishDiagnostics" {
                        if let Some((file, diagnostics)) = parse_publish_diagnostics(&msg) {
                            let _ = event_tx.send(LspEvent::Diagnostics { file, diagnostics });
                            (repaint_cb)();
                        }
                    }
                }
            }
            maybe_cmd = cmd_rx.recv() => {
                let Some(cmd) = maybe_cmd else {
                    let _ = graceful_shutdown(&mut stdin, &mut next_rpc_id).await;
                    break;
                };

                if matches!(cmd, ServerCommand::Shutdown) {
                    let _ = graceful_shutdown(&mut stdin, &mut next_rpc_id).await;
                    emit_status(LspStatus::Stopped);
                    break;
                }

                if !initialized {
                    queued_commands.push(cmd);
                } else if handle_server_command(
                    cmd,
                    &mut stdin,
                    &mut next_rpc_id,
                    &mut pending_completions,
                ).await {
                    let _ = graceful_shutdown(&mut stdin, &mut next_rpc_id).await;
                    break;
                }
            }
        }
    }

    let _ = child.kill().await;
}

/// Returns `true` when the transport failed and the loop should terminate.
async fn handle_server_command(
    cmd: ServerCommand,
    stdin: &mut tokio::process::ChildStdin,
    next_rpc_id: &mut i64,
    pending_completions: &mut HashMap<i64, (u64, PathBuf)>,
) -> bool {
    let payload = match cmd {
        ServerCommand::DidOpen {
            path,
            language_id,
            text,
            version,
        } => json!({
            "jsonrpc": "2.0",
            "method": "textDocument/didOpen",
            "params": {
                "textDocument": {
                    "uri": path_to_file_uri(&path),
                    "languageId": language_id,
                    "version": version,
                    "text": text
                }
            }
        }),
        ServerCommand::DidChange {
            path,
            text,
            version,
        } => json!({
            "jsonrpc": "2.0",
            "method": "textDocument/didChange",
            "params": {
                "textDocument": {
                    "uri": path_to_file_uri(&path),
                    "version": version
                },
                "contentChanges": [{ "text": text }]
            }
        }),
        ServerCommand::DidSave { path, text } => json!({
            "jsonrpc": "2.0",
            "method": "textDocument/didSave",
            "params": {
                "textDocument": { "uri": path_to_file_uri(&path) },
                "text": text
            }
        }),
        ServerCommand::DidClose { path } => json!({
            "jsonrpc": "2.0",
            "method": "textDocument/didClose",
            "params": {
                "textDocument": { "uri": path_to_file_uri(&path) }
            }
        }),
        ServerCommand::Completion {
            request_id,
            path,
            position,
        } => {
            let rpc_id = *next_rpc_id;
            *next_rpc_id = next_rpc_id.saturating_add(1);
            pending_completions.insert(rpc_id, (request_id, path.clone()));
            json!({
                "jsonrpc": "2.0",
                "id": rpc_id,
                "method": "textDocument/completion",
                "params": {
                    "textDocument": { "uri": path_to_file_uri(&path) },
                    "position": {
                        "line": position.line,
                        "character": position.character
                    }
                }
            })
        }
        ServerCommand::Shutdown => return true,
    };

    write_message(stdin, &payload).await.is_err()
}

async fn graceful_shutdown(
    stdin: &mut tokio::process::ChildStdin,
    next_rpc_id: &mut i64,
) -> Result<(), LspError> {
    let shutdown_id = *next_rpc_id;
    *next_rpc_id = next_rpc_id.saturating_add(1);
    let shutdown_req = json!({
        "jsonrpc": "2.0",
        "id": shutdown_id,
        "method": "shutdown",
        "params": Value::Null
    });
    let _ = write_message(stdin, &shutdown_req).await;

    let exit_notif = json!({
        "jsonrpc": "2.0",
        "method": "exit",
        "params": Value::Null
    });
    let _ = write_message(stdin, &exit_notif).await;
    Ok(())
}

fn parse_publish_diagnostics(msg: &Value) -> Option<(PathBuf, Vec<Diagnostic>)> {
    let params = msg.get("params")?;
    let uri = params.get("uri")?.as_str()?;
    let file = file_uri_to_path(uri)?;
    let raw_list = params.get("diagnostics")?.as_array()?;

    let mut out = Vec::with_capacity(raw_list.len());
    for item in raw_list {
        let range = parse_range(item.get("range")?).unwrap_or_default();
        let severity = match item.get("severity").and_then(Value::as_u64) {
            Some(1) => DiagnosticSeverity::Error,
            Some(2) => DiagnosticSeverity::Warning,
            Some(3) => DiagnosticSeverity::Information,
            Some(4) => DiagnosticSeverity::Hint,
            _ => DiagnosticSeverity::Error,
        };
        let message = item
            .get("message")
            .and_then(Value::as_str)
            .unwrap_or("Diagnostic")
            .to_string();
        let source = item
            .get("source")
            .and_then(Value::as_str)
            .map(ToString::to_string);

        out.push(Diagnostic {
            file: file.clone(),
            range,
            severity,
            message,
            source,
        });
    }

    Some((file, out))
}

fn parse_range(val: &Value) -> Option<LspRange> {
    let start = val.get("start")?;
    let end = val.get("end")?;
    Some(LspRange {
        start: LspPosition {
            line: start.get("line")?.as_u64()? as u32,
            character: start.get("character")?.as_u64()? as u32,
        },
        end: LspPosition {
            line: end.get("line")?.as_u64()? as u32,
            character: end.get("character")?.as_u64()? as u32,
        },
    })
}

fn parse_completion_response(msg: &Value) -> Vec<CompletionItem> {
    let Some(result) = msg.get("result") else {
        return Vec::new();
    };

    let raw_items = if let Some(arr) = result.as_array() {
        arr
    } else if let Some(arr) = result.get("items").and_then(Value::as_array) {
        arr
    } else {
        return Vec::new();
    };

    raw_items
        .iter()
        .filter_map(|item| {
            let label = item.get("label")?.as_str()?.to_string();
            let detail = item
                .get("detail")
                .and_then(Value::as_str)
                .map(ToString::to_string);
            let insert_text = item
                .get("insertText")
                .and_then(Value::as_str)
                .map(ToString::to_string);
            let kind = item.get("kind").and_then(Value::as_u64).map(|k| k as u32);
            Some(CompletionItem {
                label,
                detail,
                insert_text,
                kind,
            })
        })
        .take(50)
        .collect()
}

/// Normalizes a filesystem path string for case-insensitive matching on Windows.
pub fn normalize_diagnostic_key(path: &Path) -> String {
    let raw = path.to_string_lossy().replace('\\', "/");
    #[cfg(target_os = "windows")]
    {
        raw.to_ascii_lowercase()
    }
    #[cfg(not(target_os = "windows"))]
    {
        raw
    }
}
