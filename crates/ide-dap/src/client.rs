use crate::error::DapError;
use crate::protocol::{
    build_configuration_done_request, build_continue_request, build_disconnect_request,
    build_initialize_request, build_launch_request, build_next_request, build_scopes_request,
    build_set_breakpoints_request, build_stack_trace_request, build_step_in_request,
    build_step_out_request, build_variables_request, missing_adapter_install_hint,
    parse_first_locals_scope_ref, parse_stack_trace_response, parse_variables_response, DapEvent,
    DapStatus,
};
use crate::transport::{read_dap_message, write_dap_message};
use crossbeam_channel::Sender;
use ide_core::LanguageProfile;
use serde_json::Value;
use std::collections::HashMap;
use std::path::PathBuf;
use std::process::Stdio;
use std::sync::Arc;
use tokio::io::{AsyncBufRead, AsyncBufReadExt, AsyncWrite, BufReader};
use tokio::process::Command;
use tokio::runtime::Runtime;
use tokio::sync::mpsc;
use tracing::{debug, info, warn};

#[derive(Debug, Clone)]
pub struct DapLaunchConfig {
    pub adapter_id: String,
    pub adapter_command: String,
    pub adapter_args: Vec<String>,
    pub program: PathBuf,
    pub cwd: PathBuf,
    pub initial_breakpoints: HashMap<PathBuf, Vec<u32>>,
}

impl DapLaunchConfig {
    pub fn from_profile(
        profile: &LanguageProfile,
        program: PathBuf,
        cwd: PathBuf,
        initial_breakpoints: HashMap<PathBuf, Vec<u32>>,
    ) -> Result<Self, DapError> {
        let Some(cmd) = profile
            .dap_command
            .as_deref()
            .filter(|s| !s.trim().is_empty())
        else {
            return Err(DapError::MissingAdapterCommand(profile.name.clone()));
        };
        Ok(Self {
            adapter_id: cmd.to_string(),
            adapter_command: cmd.to_string(),
            adapter_args: profile.dap_args.clone(),
            program,
            cwd,
            initial_breakpoints,
        })
    }
}

#[derive(Debug)]
pub enum DapCommand {
    Continue,
    StepOver,
    StepIn,
    StepOut,
    SetBreakpoints {
        file: PathBuf,
        lines: Vec<u32>,
    },
    SetConditionalBreakpoints {
        file: PathBuf,
        breakpoints: Vec<(u32, Option<String>)>,
    },
    Evaluate {
        expression: String,
        frame_id: Option<i64>,
    },
    Disconnect,
}

/// Asynchronous universal Debug Adapter Protocol (DAP) client managed on the Tokio runtime.
pub struct DapClient {
    runtime: Arc<Runtime>,
    event_tx: Sender<DapEvent>,
    repaint_cb: Arc<dyn Fn() + Send + Sync>,
    active_tx: Option<mpsc::UnboundedSender<DapCommand>>,
}

impl DapClient {
    pub fn new(
        runtime: Arc<Runtime>,
        event_tx: Sender<DapEvent>,
        repaint_cb: Arc<dyn Fn() + Send + Sync>,
    ) -> Self {
        Self {
            runtime,
            event_tx,
            repaint_cb,
            active_tx: None,
        }
    }

    pub fn is_active(&self) -> bool {
        self.active_tx.is_some()
    }

    pub fn clear_terminated(&mut self) {
        self.active_tx = None;
    }

    pub fn start(&mut self, config: DapLaunchConfig) {
        self.stop();

        let (cmd_tx, cmd_rx) = mpsc::unbounded_channel();
        self.active_tx = Some(cmd_tx);

        let event_tx = self.event_tx.clone();
        let repaint_cb = Arc::clone(&self.repaint_cb);

        self.runtime.spawn(async move {
            run_dap_process(config, cmd_rx, event_tx, repaint_cb).await;
        });
    }

    pub fn send(&self, cmd: DapCommand) {
        if let Some(tx) = &self.active_tx {
            let _ = tx.send(cmd);
        }
    }

    pub fn stop(&mut self) {
        if let Some(tx) = self.active_tx.take() {
            let _ = tx.send(DapCommand::Disconnect);
        }
    }
}

impl Drop for DapClient {
    fn drop(&mut self) {
        self.stop();
    }
}

async fn run_dap_process(
    config: DapLaunchConfig,
    cmd_rx: mpsc::UnboundedReceiver<DapCommand>,
    event_tx: Sender<DapEvent>,
    repaint_cb: Arc<dyn Fn() + Send + Sync>,
) {
    let emit = |ev: DapEvent| {
        let _ = event_tx.send(ev);
        (repaint_cb)();
    };

    emit(DapEvent::StatusChanged(DapStatus::Starting(
        config.adapter_command.clone(),
    )));

    let mut command = Command::new(&config.adapter_command);
    command
        .args(&config.adapter_args)
        .current_dir(&config.cwd)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .kill_on_drop(true);

    #[cfg(target_os = "windows")]
    {
        command.creation_flags(0x0800_0000);
    }

    let mut child = match command.spawn() {
        Ok(c) => c,
        Err(err) => {
            let reason = if err.kind() == std::io::ErrorKind::NotFound {
                missing_adapter_install_hint(&config.adapter_command)
            } else {
                format!(
                    "Debug adaptörü '{}' başlatılamadı: {err}",
                    config.adapter_command
                )
            };
            warn!("DAP unavailable: {}", reason);
            emit(DapEvent::StatusChanged(DapStatus::Unavailable(reason)));
            emit(DapEvent::Terminated);
            return;
        }
    };

    let Some(stdin) = child.stdin.take() else {
        emit(DapEvent::StatusChanged(DapStatus::Unavailable(
            "DAP stdin pipe unavailable".to_string(),
        )));
        emit(DapEvent::Terminated);
        return;
    };
    let Some(stdout) = child.stdout.take() else {
        emit(DapEvent::StatusChanged(DapStatus::Unavailable(
            "DAP stdout pipe unavailable".to_string(),
        )));
        emit(DapEvent::Terminated);
        return;
    };

    if let Some(stderr) = child.stderr.take() {
        let name = config.adapter_command.clone();
        tokio::spawn(async move {
            let mut lines = BufReader::new(stderr).lines();
            while let Ok(Some(line)) = lines.next_line().await {
                debug!("[DAP {name} stderr] {line}");
            }
        });
    }

    info!(
        "Started DAP adapter '{}' for {:?}",
        config.adapter_command, config.program
    );

    run_dap_over_streams(
        config,
        BufReader::new(stdout),
        stdin,
        cmd_rx,
        event_tx,
        repaint_cb,
    )
    .await;

    let _ = child.kill().await;
}

/// Core stream-based DAP state machine — shared between live adapters and deterministic mock tests.
pub async fn run_dap_over_streams<R, W>(
    config: DapLaunchConfig,
    mut reader: R,
    mut writer: W,
    mut cmd_rx: mpsc::UnboundedReceiver<DapCommand>,
    event_tx: Sender<DapEvent>,
    repaint_cb: Arc<dyn Fn() + Send + Sync>,
) where
    R: AsyncBufRead + Unpin + Send + 'static,
    W: AsyncWrite + Unpin + Send,
{
    let emit = |ev: DapEvent| {
        let _ = event_tx.send(ev);
        (repaint_cb)();
    };

    let (msg_tx, mut msg_rx) = mpsc::unbounded_channel::<Value>();
    tokio::spawn(async move {
        while let Ok(Some(msg)) = read_dap_message(&mut reader).await {
            if msg_tx.send(msg).is_err() {
                break;
            }
        }
    });

    let mut seq: i64 = 1;
    let init_seq = seq;
    seq += 1;
    if write_dap_message(
        &mut writer,
        &build_initialize_request(init_seq, &config.adapter_id),
    )
    .await
    .is_err()
    {
        emit(DapEvent::StatusChanged(DapStatus::Terminated));
        emit(DapEvent::Terminated);
        return;
    }

    let mut configured = false;
    let mut active_thread_id: i64 = 1;
    let mut pending_stack_seq: Option<i64> = None;
    let mut pending_scopes_seq: Option<i64> = None;
    let mut pending_vars_seq: Option<i64> = None;
    let mut pending_evals: HashMap<i64, String> = HashMap::new();

    loop {
        tokio::select! {
            maybe_msg = msg_rx.recv() => {
                let Some(msg) = maybe_msg else {
                    break;
                };
                let msg_type = msg.get("type").and_then(Value::as_str).unwrap_or("");
                match msg_type {
                    "response" => {
                        let req_seq = msg.get("request_seq").and_then(Value::as_i64).unwrap_or(0);
                        let command = msg.get("command").and_then(Value::as_str).unwrap_or("");
                        let success = msg.get("success").and_then(Value::as_bool).unwrap_or(true);

                        if !success {
                            let err_text = msg
                                .get("message")
                                .and_then(Value::as_str)
                                .unwrap_or("DAP request failed");
                            emit(DapEvent::Output {
                                category: "stderr".to_string(),
                                text: format!("[DAP {command}] {err_text}\n"),
                            });
                            continue;
                        }

                        if req_seq == init_seq {
                            let launch_seq = seq;
                            seq += 1;
                            if write_dap_message(
                                &mut writer,
                                &build_launch_request(launch_seq, &config.program, &config.cwd),
                            ).await.is_err() {
                                break;
                            }
                        } else if let Some(expr) = pending_evals.remove(&req_seq) {
                            let body = msg.get("body");
                            let result = body
                                .and_then(|b| b.get("result"))
                                .and_then(Value::as_str)
                                .unwrap_or("<no value>")
                                .to_string();
                            let var_type = body
                                .and_then(|b| b.get("type"))
                                .and_then(Value::as_str)
                                .map(ToString::to_string);
                            emit(DapEvent::EvaluateResult {
                                expression: expr,
                                result,
                                var_type,
                            });
                        } else if Some(req_seq) == pending_stack_seq {
                            pending_stack_seq = None;
                            let frames = parse_stack_trace_response(&msg);
                            if let Some(top) = frames.first() {
                                emit(DapEvent::StatusChanged(DapStatus::Paused {
                                    file: top.file.clone(),
                                    line: top.line,
                                    thread_id: active_thread_id,
                                }));
                                let sc_seq = seq;
                                seq += 1;
                                pending_scopes_seq = Some(sc_seq);
                                let _ = write_dap_message(
                                    &mut writer,
                                    &build_scopes_request(sc_seq, top.id),
                                ).await;
                            }
                            emit(DapEvent::StackTrace(frames));
                        } else if Some(req_seq) == pending_scopes_seq {
                            pending_scopes_seq = None;
                            if let Some(var_ref) = parse_first_locals_scope_ref(&msg) {
                                let v_seq = seq;
                                seq += 1;
                                pending_vars_seq = Some(v_seq);
                                let _ = write_dap_message(
                                    &mut writer,
                                    &build_variables_request(v_seq, var_ref),
                                ).await;
                            }
                        } else if Some(req_seq) == pending_vars_seq {
                            pending_vars_seq = None;
                            let vars = parse_variables_response(&msg);
                            emit(DapEvent::Locals(vars));
                        }
                    }
                    "event" => {
                        let event_name = msg.get("event").and_then(Value::as_str).unwrap_or("");
                        match event_name {
                            "initialized" => {
                                if !configured {
                                    for (file, lines) in &config.initial_breakpoints {
                                        if !lines.is_empty() {
                                            let bp_seq = seq;
                                            seq += 1;
                                            let _ = write_dap_message(
                                                &mut writer,
                                                &build_set_breakpoints_request(bp_seq, file, lines),
                                            ).await;
                                        }
                                    }
                                    let done_seq = seq;
                                    seq += 1;
                                    let _ = write_dap_message(
                                        &mut writer,
                                        &build_configuration_done_request(done_seq),
                                    ).await;
                                    configured = true;
                                    emit(DapEvent::StatusChanged(DapStatus::Running));
                                }
                            }
                            "stopped" => {
                                let thread_id = msg
                                    .get("body")
                                    .and_then(|b| b.get("threadId"))
                                    .and_then(Value::as_i64)
                                    .unwrap_or(1);
                                active_thread_id = thread_id;
                                let st_seq = seq;
                                seq += 1;
                                pending_stack_seq = Some(st_seq);
                                let _ = write_dap_message(
                                    &mut writer,
                                    &build_stack_trace_request(st_seq, thread_id),
                                ).await;
                            }
                            "continued" => {
                                emit(DapEvent::StatusChanged(DapStatus::Running));
                            }
                            "output" => {
                                if let Some(body) = msg.get("body") {
                                    let category = body
                                        .get("category")
                                        .and_then(Value::as_str)
                                        .unwrap_or("console")
                                        .to_string();
                                    let text = body
                                        .get("output")
                                        .and_then(Value::as_str)
                                        .unwrap_or("")
                                        .to_string();
                                    if !text.is_empty() {
                                        emit(DapEvent::Output { category, text });
                                    }
                                }
                            }
                            "terminated" | "exited" => {
                                break;
                            }
                            _ => {}
                        }
                    }
                    _ => {}
                }
            }
            maybe_cmd = cmd_rx.recv() => {
                let Some(cmd) = maybe_cmd else {
                    break;
                };
                match cmd {
                    DapCommand::Continue => {
                        let s = seq;
                        seq += 1;
                        let _ = write_dap_message(&mut writer, &build_continue_request(s, active_thread_id)).await;
                        emit(DapEvent::StatusChanged(DapStatus::Running));
                    }
                    DapCommand::StepOver => {
                        let s = seq;
                        seq += 1;
                        let _ = write_dap_message(&mut writer, &build_next_request(s, active_thread_id)).await;
                    }
                    DapCommand::StepIn => {
                        let s = seq;
                        seq += 1;
                        let _ = write_dap_message(&mut writer, &build_step_in_request(s, active_thread_id)).await;
                    }
                    DapCommand::StepOut => {
                        let s = seq;
                        seq += 1;
                        let _ = write_dap_message(&mut writer, &build_step_out_request(s, active_thread_id)).await;
                    }
                    DapCommand::SetBreakpoints { file, lines } => {
                        let s = seq;
                        seq += 1;
                        let _ = write_dap_message(&mut writer, &build_set_breakpoints_request(s, &file, &lines)).await;
                    }
                    DapCommand::SetConditionalBreakpoints { file, breakpoints } => {
                        let s = seq;
                        seq += 1;
                        let _ = write_dap_message(
                            &mut writer,
                            &crate::protocol::build_set_conditional_breakpoints_request(s, &file, &breakpoints),
                        )
                        .await;
                    }
                    DapCommand::Evaluate { expression, frame_id } => {
                        let s = seq;
                        seq += 1;
                        pending_evals.insert(s, expression.clone());
                        let _ = write_dap_message(
                            &mut writer,
                            &crate::protocol::build_evaluate_request(s, &expression, frame_id),
                        )
                        .await;
                    }
                    DapCommand::Disconnect => {
                        let s = seq;
                        let _ = write_dap_message(&mut writer, &build_disconnect_request(s)).await;
                        break;
                    }
                }
            }
        }
    }

    emit(DapEvent::StatusChanged(DapStatus::Terminated));
    emit(DapEvent::Terminated);
}
