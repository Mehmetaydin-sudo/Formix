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

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LspLocation {
    pub file: PathBuf,
    pub range: LspRange,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LspTextEdit {
    pub range: LspRange,
    pub new_text: String,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct LspWorkspaceEdit {
    pub changes: HashMap<PathBuf, Vec<LspTextEdit>>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LspCodeAction {
    pub title: String,
    pub kind: Option<String>,
    pub edit: Option<LspWorkspaceEdit>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LspSignatureHelp {
    pub label: String,
    pub active_parameter: Option<usize>,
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
    Definition {
        locations: Vec<LspLocation>,
    },
    References {
        locations: Vec<LspLocation>,
    },
    CodeActions {
        file: PathBuf,
        actions: Vec<LspCodeAction>,
    },
    SignatureHelp {
        help: Option<LspSignatureHelp>,
    },
    RenameEdits {
        edit: LspWorkspaceEdit,
    },
    FormatEdits {
        file: PathBuf,
        edits: Vec<LspTextEdit>,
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
    Definition {
        path: PathBuf,
        position: LspPosition,
    },
    References {
        path: PathBuf,
        position: LspPosition,
    },
    CodeAction {
        path: PathBuf,
        range: LspRange,
    },
    SignatureHelp {
        path: PathBuf,
        position: LspPosition,
    },
    Rename {
        path: PathBuf,
        position: LspPosition,
        new_name: String,
    },
    Formatting {
        path: PathBuf,
        tab_size: u32,
    },
    Shutdown,
}

enum PendingRequest {
    Completion { request_id: u64, file: PathBuf },
    Definition,
    References,
    CodeAction { file: PathBuf },
    SignatureHelp,
    Rename,
    Formatting { file: PathBuf },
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

    pub fn request_definition(
        &mut self,
        profile: &LanguageProfile,
        path: PathBuf,
        position: LspPosition,
    ) -> bool {
        let Some(tx) = self.ensure_server(profile) else {
            return false;
        };
        tx.send(ServerCommand::Definition { path, position })
            .is_ok()
    }

    pub fn request_rename(
        &mut self,
        profile: &LanguageProfile,
        path: PathBuf,
        position: LspPosition,
        new_name: String,
    ) -> bool {
        let Some(tx) = self.ensure_server(profile) else {
            return false;
        };
        tx.send(ServerCommand::Rename {
            path,
            position,
            new_name,
        })
        .is_ok()
    }

    pub fn request_formatting(
        &mut self,
        profile: &LanguageProfile,
        path: PathBuf,
        tab_size: u32,
    ) -> bool {
        let Some(tx) = self.ensure_server(profile) else {
            return false;
        };
        tx.send(ServerCommand::Formatting { path, tab_size })
            .is_ok()
    }

    pub fn request_references(
        &mut self,
        profile: &LanguageProfile,
        path: PathBuf,
        position: LspPosition,
    ) -> bool {
        let Some(tx) = self.ensure_server(profile) else {
            return false;
        };
        tx.send(ServerCommand::References { path, position })
            .is_ok()
    }

    pub fn request_code_actions(
        &mut self,
        profile: &LanguageProfile,
        path: PathBuf,
        range: LspRange,
    ) -> bool {
        let Some(tx) = self.ensure_server(profile) else {
            return false;
        };
        tx.send(ServerCommand::CodeAction { path, range }).is_ok()
    }

    pub fn request_signature_help(
        &mut self,
        profile: &LanguageProfile,
        path: PathBuf,
        position: LspPosition,
    ) -> bool {
        let Some(tx) = self.ensure_server(profile) else {
            return false;
        };
        tx.send(ServerCommand::SignatureHelp { path, position })
            .is_ok()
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
                "workspace": {
                    "workspaceFolders": true,
                    "configuration": true
                },
                "textDocument": {
                    "synchronization": {
                        "dynamicRegistration": false,
                        "didSave": true,
                        "willSave": false,
                        "willSaveWaitUntil": false
                    },
                    "publishDiagnostics": {
                        "relatedInformation": true
                    },
                    "completion": {
                        "dynamicRegistration": false,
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
    let mut pending_requests: HashMap<i64, PendingRequest> = HashMap::new();

    loop {
        tokio::select! {
            maybe_msg = msg_rx.recv() => {
                let Some(msg) = maybe_msg else {
                    emit_status(LspStatus::Stopped);
                    break;
                };

                let msg_id = msg.get("id");
                let msg_method = msg.get("method").and_then(Value::as_str);

                // 1. Handle server-to-client requests (`id` AND `method` both present).
                // Servers like `csharp-ls` and `clangd` expect replies to capability/config requests.
                if let (Some(id_json), Some(method)) = (msg_id, msg_method) {
                    let reply = build_server_request_reply(id_json, method, msg.get("params"));
                    if write_message(&mut stdin, &reply).await.is_err() {
                        emit_status(LspStatus::Stopped);
                        break;
                    }
                    continue;
                }

                // 2. Handle JSON-RPC response (`id` present, `method` absent).
                if let Some(id_val) = msg_id.and_then(Value::as_i64) {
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
                                &mut pending_requests,
                            ).await {
                                let _ = graceful_shutdown(&mut stdin, &mut next_rpc_id).await;
                                return;
                            }
                        }
                    } else if let Some(pending) = pending_requests.remove(&id_val) {
                        match pending {
                            PendingRequest::Completion { request_id, file } => {
                                let items = parse_completion_response(&msg);
                                let _ = event_tx.send(LspEvent::Completions {
                                    request_id,
                                    file,
                                    items,
                                });
                            }
                            PendingRequest::Definition => {
                                let locations = parse_definition_response(&msg);
                                let _ = event_tx.send(LspEvent::Definition { locations });
                            }
                            PendingRequest::References => {
                                let locations = parse_definition_response(&msg);
                                let _ = event_tx.send(LspEvent::References { locations });
                            }
                            PendingRequest::CodeAction { file } => {
                                let actions = parse_code_actions_response(&msg);
                                let _ = event_tx.send(LspEvent::CodeActions { file, actions });
                            }
                            PendingRequest::SignatureHelp => {
                                let help = parse_signature_help_response(&msg);
                                let _ = event_tx.send(LspEvent::SignatureHelp { help });
                            }
                            PendingRequest::Rename => {
                                let edit = parse_workspace_edit_response(&msg);
                                let _ = event_tx.send(LspEvent::RenameEdits { edit });
                            }
                            PendingRequest::Formatting { file } => {
                                let edits = parse_text_edits_response(&msg);
                                let _ = event_tx.send(LspEvent::FormatEdits { file, edits });
                            }
                        }
                        (repaint_cb)();
                    }
                    continue;
                }

                // 3. Handle server notification (`method` present, `id` absent).
                if let Some(method) = msg_method {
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
                    &mut pending_requests,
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
    pending_requests: &mut HashMap<i64, PendingRequest>,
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
            pending_requests.insert(
                rpc_id,
                PendingRequest::Completion {
                    request_id,
                    file: path.clone(),
                },
            );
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
        ServerCommand::Definition { path, position } => {
            let rpc_id = *next_rpc_id;
            *next_rpc_id = next_rpc_id.saturating_add(1);
            pending_requests.insert(rpc_id, PendingRequest::Definition);
            json!({
                "jsonrpc": "2.0",
                "id": rpc_id,
                "method": "textDocument/definition",
                "params": {
                    "textDocument": { "uri": path_to_file_uri(&path) },
                    "position": {
                        "line": position.line,
                        "character": position.character
                    }
                }
            })
        }
        ServerCommand::Rename {
            path,
            position,
            new_name,
        } => {
            let rpc_id = *next_rpc_id;
            *next_rpc_id = next_rpc_id.saturating_add(1);
            pending_requests.insert(rpc_id, PendingRequest::Rename);
            json!({
                "jsonrpc": "2.0",
                "id": rpc_id,
                "method": "textDocument/rename",
                "params": {
                    "textDocument": { "uri": path_to_file_uri(&path) },
                    "position": {
                        "line": position.line,
                        "character": position.character
                    },
                    "newName": new_name
                }
            })
        }
        ServerCommand::Formatting { path, tab_size } => {
            let rpc_id = *next_rpc_id;
            *next_rpc_id = next_rpc_id.saturating_add(1);
            pending_requests.insert(rpc_id, PendingRequest::Formatting { file: path.clone() });
            json!({
                "jsonrpc": "2.0",
                "id": rpc_id,
                "method": "textDocument/formatting",
                "params": {
                    "textDocument": { "uri": path_to_file_uri(&path) },
                    "options": {
                        "tabSize": tab_size.max(1),
                        "insertSpaces": true
                    }
                }
            })
        }
        ServerCommand::References { path, position } => {
            let rpc_id = *next_rpc_id;
            *next_rpc_id = next_rpc_id.saturating_add(1);
            pending_requests.insert(rpc_id, PendingRequest::References);
            json!({
                "jsonrpc": "2.0",
                "id": rpc_id,
                "method": "textDocument/references",
                "params": {
                    "textDocument": { "uri": path_to_file_uri(&path) },
                    "position": { "line": position.line, "character": position.character },
                    "context": { "includeDeclaration": true }
                }
            })
        }
        ServerCommand::CodeAction { path, range } => {
            let rpc_id = *next_rpc_id;
            *next_rpc_id = next_rpc_id.saturating_add(1);
            pending_requests.insert(rpc_id, PendingRequest::CodeAction { file: path.clone() });
            json!({
                "jsonrpc": "2.0",
                "id": rpc_id,
                "method": "textDocument/codeAction",
                "params": {
                    "textDocument": { "uri": path_to_file_uri(&path) },
                    "range": {
                        "start": { "line": range.start.line, "character": range.start.character },
                        "end": { "line": range.end.line, "character": range.end.character }
                    },
                    "context": { "diagnostics": [] }
                }
            })
        }
        ServerCommand::SignatureHelp { path, position } => {
            let rpc_id = *next_rpc_id;
            *next_rpc_id = next_rpc_id.saturating_add(1);
            pending_requests.insert(rpc_id, PendingRequest::SignatureHelp);
            json!({
                "jsonrpc": "2.0",
                "id": rpc_id,
                "method": "textDocument/signatureHelp",
                "params": {
                    "textDocument": { "uri": path_to_file_uri(&path) },
                    "position": { "line": position.line, "character": position.character }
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

fn parse_single_location(item: &Value) -> Option<LspLocation> {
    // Supports both `Location` (`uri` + `range`) and `LocationLink` (`targetUri` + `targetSelectionRange`/`targetRange`).
    let uri = item
        .get("uri")
        .or_else(|| item.get("targetUri"))
        .and_then(Value::as_str)?;
    let range_val = item
        .get("range")
        .or_else(|| item.get("targetSelectionRange"))
        .or_else(|| item.get("targetRange"))?;
    let file = file_uri_to_path(uri)?;
    let range = parse_range(range_val)?;
    Some(LspLocation { file, range })
}

fn parse_definition_response(msg: &Value) -> Vec<LspLocation> {
    let Some(result) = msg.get("result") else {
        return Vec::new();
    };
    if let Some(arr) = result.as_array() {
        arr.iter().filter_map(parse_single_location).collect()
    } else if let Some(loc) = parse_single_location(result) {
        vec![loc]
    } else {
        Vec::new()
    }
}

fn parse_text_edit(item: &Value) -> Option<LspTextEdit> {
    let range = parse_range(item.get("range")?)?;
    let new_text = item.get("newText")?.as_str()?.to_string();
    Some(LspTextEdit { range, new_text })
}

fn parse_text_edits_response(msg: &Value) -> Vec<LspTextEdit> {
    let Some(arr) = msg.get("result").and_then(Value::as_array) else {
        return Vec::new();
    };
    arr.iter().filter_map(parse_text_edit).collect()
}

fn parse_workspace_edit_response(msg: &Value) -> LspWorkspaceEdit {
    let mut edit = LspWorkspaceEdit::default();
    let Some(result) = msg.get("result") else {
        return edit;
    };

    if let Some(changes) = result.get("changes").and_then(Value::as_object) {
        for (uri, raw_edits) in changes {
            if let (Some(file), Some(arr)) = (file_uri_to_path(uri), raw_edits.as_array()) {
                let parsed: Vec<LspTextEdit> = arr.iter().filter_map(parse_text_edit).collect();
                if !parsed.is_empty() {
                    edit.changes.entry(file).or_default().extend(parsed);
                }
            }
        }
    }

    if let Some(doc_changes) = result.get("documentChanges").and_then(Value::as_array) {
        for entry in doc_changes {
            let Some(uri) = entry
                .get("textDocument")
                .and_then(|td| td.get("uri"))
                .and_then(Value::as_str)
            else {
                continue;
            };
            if let (Some(file), Some(arr)) = (
                file_uri_to_path(uri),
                entry.get("edits").and_then(Value::as_array),
            ) {
                let parsed: Vec<LspTextEdit> = arr.iter().filter_map(parse_text_edit).collect();
                if !parsed.is_empty() {
                    edit.changes.entry(file).or_default().extend(parsed);
                }
            }
        }
    }

    edit
}

fn parse_workspace_edit_value(result: &Value) -> LspWorkspaceEdit {
    let wrapped = json!({ "result": result });
    parse_workspace_edit_response(&wrapped)
}

fn parse_code_actions_response(msg: &Value) -> Vec<LspCodeAction> {
    let Some(arr) = msg.get("result").and_then(Value::as_array) else {
        return Vec::new();
    };
    arr.iter()
        .filter_map(|item| {
            let title = item.get("title")?.as_str()?.to_string();
            let kind = item
                .get("kind")
                .and_then(Value::as_str)
                .map(ToString::to_string);
            let edit = item.get("edit").map(parse_workspace_edit_value);
            Some(LspCodeAction { title, kind, edit })
        })
        .collect()
}

fn parse_signature_help_response(msg: &Value) -> Option<LspSignatureHelp> {
    let result = msg.get("result")?;
    let sigs = result.get("signatures")?.as_array()?;
    let active_sig = result
        .get("activeSignature")
        .and_then(Value::as_u64)
        .unwrap_or(0) as usize;
    let sig = sigs.get(active_sig).or_else(|| sigs.first())?;
    let label = sig.get("label")?.as_str()?.to_string();
    let active_parameter = result
        .get("activeParameter")
        .or_else(|| sig.get("activeParameter"))
        .and_then(Value::as_u64)
        .map(|n| n as usize);
    Some(LspSignatureHelp {
        label,
        active_parameter,
    })
}

/// Applies a set of LSP `TextEdit`s to `source` in reverse offset order so earlier ranges
/// stay valid throughout the batch.
pub fn apply_lsp_text_edits(source: &str, edits: &[LspTextEdit]) -> String {
    if edits.is_empty() {
        return source.to_string();
    }
    let mut spans: Vec<(usize, usize, &str)> = edits
        .iter()
        .map(|e| {
            let start = crate::position::lsp_to_utf8_offset(source, e.range.start);
            let end = crate::position::lsp_to_utf8_offset(source, e.range.end);
            let (s, en) = if start <= end {
                (start, end)
            } else {
                (end, start)
            };
            (s, en, e.new_text.as_str())
        })
        .collect();

    spans.sort_by(|a, b| b.0.cmp(&a.0).then_with(|| b.1.cmp(&a.1)));

    let mut out = source.to_string();
    let mut last_start = usize::MAX;
    for (start, end, replacement) in spans {
        if end <= last_start && end <= out.len() && start <= end {
            out.replace_range(start..end, replacement);
            last_start = start;
        }
    }
    out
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

/// Builds a JSON-RPC 2.0 response for server-to-client requests so servers such as
/// `clangd` and `csharp-ls` never block waiting on capability or configuration replies.
fn build_server_request_reply(id: &Value, method: &str, params: Option<&Value>) -> Value {
    let result = match method {
        "workspace/configuration" => {
            let count = params
                .and_then(|p| p.get("items"))
                .and_then(Value::as_array)
                .map_or(0, Vec::len);
            Value::Array(vec![Value::Null; count])
        }
        _ => Value::Null,
    };

    json!({
        "jsonrpc": "2.0",
        "id": id,
        "result": result
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn builds_replies_for_server_to_client_requests() {
        let cfg_reply = build_server_request_reply(
            &json!(7),
            "workspace/configuration",
            Some(&json!({ "items": [{ "section": "csharp" }, { "section": "dotnet" }] })),
        );
        assert_eq!(cfg_reply["id"], json!(7));
        assert_eq!(cfg_reply["result"], json!([null, null]));

        let cap_reply =
            build_server_request_reply(&json!("req-1"), "client/registerCapability", None);
        assert_eq!(cap_reply["id"], json!("req-1"));
        assert_eq!(cap_reply["result"], Value::Null);
    }

    #[test]
    fn live_clangd_reports_ready_and_diagnostics_when_installed() {
        let clangd_ok = std::process::Command::new("clangd")
            .arg("--version")
            .output()
            .is_ok_and(|o| o.status.success());
        if !clangd_ok {
            return;
        }

        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0);
        let dir = std::env::temp_dir().join(format!("formix_live_clangd_{nanos}"));
        let _ = std::fs::create_dir_all(&dir);
        let file = dir.join("broken.c");
        let code = "int main(void) {\n    return undeclared_symbol;\n}\n";
        std::fs::write(&file, code).expect("write broken.c");

        let profile = ide_core::LanguageProfile {
            name: "C".to_string(),
            extensions: vec![".c".to_string()],
            treesitter_grammar: Some("c".to_string()),
            lsp_command: "clangd".to_string(),
            lsp_args: vec![],
            dap_command: None,
            dap_args: vec![],
            build_command: ide_core::CommandSpec::Shell("gcc {file}".to_string()),
            run_command: ide_core::CommandSpec::Shell("{output}".to_string()),
            supports_designer: false,
            codegen_target: "none".to_string(),
        };

        let rt = Arc::new(
            tokio::runtime::Builder::new_multi_thread()
                .enable_all()
                .build()
                .expect("tokio rt"),
        );
        let (tx, rx) = crossbeam_channel::unbounded();
        let mut mgr = LspManager::new(rt, dir.clone(), tx, Arc::new(|| {}));
        mgr.did_open(&profile, file.clone(), code.to_string(), 1);

        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(10);
        let mut saw_ready = false;
        let mut saw_diag = false;

        while std::time::Instant::now() < deadline && !(saw_ready && saw_diag) {
            if let Ok(ev) = rx.recv_timeout(std::time::Duration::from_millis(200)) {
                match ev {
                    LspEvent::StatusChanged {
                        status: LspStatus::Ready(_),
                        ..
                    } => saw_ready = true,
                    LspEvent::Diagnostics { diagnostics, .. } if !diagnostics.is_empty() => {
                        saw_diag = true;
                    }
                    _ => {}
                }
            }
        }

        mgr.shutdown_all();
        let _ = std::fs::remove_dir_all(&dir);

        assert!(saw_ready, "expected clangd to reach LspStatus::Ready");
        assert!(
            saw_diag,
            "expected clangd to publish diagnostics for undeclared_symbol"
        );
    }

    #[test]
    fn live_csharp_ls_completes_initialize_handshake_when_installed() {
        let cs_ok = std::process::Command::new("csharp-ls")
            .arg("--version")
            .output()
            .is_ok_and(|o| o.status.success());
        if !cs_ok {
            return;
        }

        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0);
        let dir = std::env::temp_dir().join(format!("formix_live_csharpls_{nanos}"));
        let _ = std::fs::create_dir_all(&dir);
        let file = dir.join("Program.cs");
        let code =
            "using System;\nclass Program { static void Main() { Console.WriteLine(\"hi\"); } }\n";
        std::fs::write(&file, code).expect("write Program.cs");

        let profile = ide_core::LanguageProfile {
            name: "C#".to_string(),
            extensions: vec![".cs".to_string()],
            treesitter_grammar: Some("csharp".to_string()),
            lsp_command: "csharp-ls".to_string(),
            lsp_args: vec![],
            dap_command: None,
            dap_args: vec![],
            build_command: ide_core::CommandSpec::Shell("dotnet build".to_string()),
            run_command: ide_core::CommandSpec::Shell("dotnet run".to_string()),
            supports_designer: true,
            codegen_target: "csharp-avalonia".to_string(),
        };

        let rt = Arc::new(
            tokio::runtime::Builder::new_multi_thread()
                .enable_all()
                .build()
                .expect("tokio rt"),
        );
        let (tx, rx) = crossbeam_channel::unbounded();
        let mut mgr = LspManager::new(rt, dir.clone(), tx, Arc::new(|| {}));
        mgr.did_open(&profile, file, code.to_string(), 1);

        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(12);
        let mut saw_ready = false;

        while std::time::Instant::now() < deadline && !saw_ready {
            if let Ok(ev) = rx.recv_timeout(std::time::Duration::from_millis(200)) {
                if matches!(
                    ev,
                    LspEvent::StatusChanged {
                        status: LspStatus::Ready(_),
                        ..
                    }
                ) {
                    saw_ready = true;
                }
            }
        }

        mgr.shutdown_all();
        let _ = std::fs::remove_dir_all(&dir);

        assert!(saw_ready, "expected csharp-ls to reach LspStatus::Ready");
    }

    #[test]
    fn parses_definition_workspace_edit_and_applies_text_edits() {
        let def_msg = json!({
            "jsonrpc": "2.0",
            "id": 2,
            "result": [{
                "targetUri": "file:///C:/work/main.rs",
                "targetSelectionRange": {
                    "start": { "line": 4, "character": 8 },
                    "end": { "line": 4, "character": 13 }
                }
            }]
        });
        let locs = parse_definition_response(&def_msg);
        assert_eq!(locs.len(), 1);
        assert_eq!(locs[0].range.start.line, 4);
        assert_eq!(locs[0].range.start.character, 8);

        let rename_msg = json!({
            "jsonrpc": "2.0",
            "id": 3,
            "result": {
                "changes": {
                    "file:///C:/work/main.rs": [
                        {
                            "range": {
                                "start": { "line": 0, "character": 3 },
                                "end": { "line": 0, "character": 6 }
                            },
                            "newText": "greet"
                        },
                        {
                            "range": {
                                "start": { "line": 1, "character": 4 },
                                "end": { "line": 1, "character": 7 }
                            },
                            "newText": "greet"
                        }
                    ]
                }
            }
        });
        let ws_edit = parse_workspace_edit_response(&rename_msg);
        assert_eq!(ws_edit.changes.len(), 1);
        let edits = ws_edit.changes.values().next().expect("edits");
        let src = "fn foo() {}\n    foo();\n";
        let updated = apply_lsp_text_edits(src, edits);
        assert_eq!(updated, "fn greet() {}\n    greet();\n");
    }
}
