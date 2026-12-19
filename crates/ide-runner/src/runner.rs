use crate::ansi::AnsiCleaner;
use crate::error::RunnerError;
use crate::template::{resolve_command_spec, CommandContext, ResolvedCommand};
use crossbeam_channel::Sender;
use ide_core::LanguageProfile;
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::sync::Arc;
use std::time::Instant;
use tokio::io::{AsyncBufReadExt, BufReader};
use tokio::process::Command;
use tokio::runtime::Runtime;
use tokio::sync::oneshot;
use tracing::{info, warn};

/// Resolved command invocation prepared from a `LanguageProfile`.
#[derive(Debug, Clone)]
pub struct BuildTaskSpec {
    pub language_name: String,
    pub working_dir: PathBuf,
    pub command: ResolvedCommand,
}

impl BuildTaskSpec {
    pub fn from_profile_build(
        profile: &LanguageProfile,
        ctx: &CommandContext,
    ) -> Result<Self, RunnerError> {
        let command = resolve_command_spec(&profile.build_command, ctx)?;
        Ok(Self {
            language_name: profile.name.clone(),
            working_dir: ctx.project_dir.clone(),
            command,
        })
    }

    pub fn from_profile_run(
        profile: &LanguageProfile,
        ctx: &CommandContext,
    ) -> Result<Self, RunnerError> {
        let command = resolve_command_spec(&profile.run_command, ctx)?;
        Ok(Self {
            language_name: profile.name.clone(),
            working_dir: ctx.project_dir.clone(),
            command,
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OutputStreamKind {
    Stdout,
    Stderr,
    System,
}

#[derive(Debug, Clone)]
pub enum RunnerEvent {
    Started {
        label: String,
        command_display: String,
    },
    OutputLine {
        stream: OutputStreamKind,
        line: String,
    },
    Finished {
        label: String,
        exit_code: Option<i32>,
        elapsed_ms: u128,
        stopped: bool,
        is_final: bool,
    },
    Failed {
        label: String,
        reason: String,
    },
}

/// Asynchronous Build & Run execution manager with live line streaming and clean cancellation.
pub struct ProcessRunner {
    runtime: Arc<Runtime>,
    event_tx: Sender<RunnerEvent>,
    repaint_cb: Arc<dyn Fn() + Send + Sync>,
    cancel_tx: Option<oneshot::Sender<()>>,
}

impl ProcessRunner {
    pub fn new(
        runtime: Arc<Runtime>,
        event_tx: Sender<RunnerEvent>,
        repaint_cb: Arc<dyn Fn() + Send + Sync>,
    ) -> Self {
        Self {
            runtime,
            event_tx,
            repaint_cb,
            cancel_tx: None,
        }
    }

    pub fn is_running(&self) -> bool {
        self.cancel_tx.is_some()
    }

    pub fn clear_finished(&mut self) {
        self.cancel_tx = None;
    }

    /// Cancels the currently active build or program process, if any.
    pub fn stop(&mut self) -> bool {
        if let Some(tx) = self.cancel_tx.take() {
            let _ = tx.send(());
            true
        } else {
            false
        }
    }

    /// Runs a sequence of `(label, ResolvedCommand)` steps; stops on first non-zero exit code.
    pub fn start_steps(&mut self, steps: Vec<(String, ResolvedCommand)>, cwd: PathBuf) {
        self.stop();

        let (cancel_tx, mut cancel_rx) = oneshot::channel();
        self.cancel_tx = Some(cancel_tx);

        let event_tx = self.event_tx.clone();
        let repaint_cb = Arc::clone(&self.repaint_cb);

        self.runtime.spawn(async move {
            let total_start = Instant::now();
            let total_steps = steps.len();
            for (idx, (label, cmd)) in steps.into_iter().enumerate() {
                let cmd_display = cmd.display_line();
                info!("Running step '{}' in {:?}: {}", label, cwd, cmd_display);

                let _ = event_tx.send(RunnerEvent::Started {
                    label: label.clone(),
                    command_display: cmd_display,
                });
                (repaint_cb)();

                let step_outcome = execute_single_command(
                    &label,
                    &cmd,
                    &cwd,
                    &event_tx,
                    &repaint_cb,
                    &mut cancel_rx,
                )
                .await;

                match step_outcome {
                    StepOutcome::Completed {
                        exit_code,
                        elapsed_ms,
                    } => {
                        let ok = exit_code == Some(0);
                        let is_final = !ok || idx + 1 >= total_steps;
                        let _ = event_tx.send(RunnerEvent::Finished {
                            label,
                            exit_code,
                            elapsed_ms,
                            stopped: false,
                            is_final,
                        });
                        (repaint_cb)();
                        if !ok {
                            break;
                        }
                    }
                    StepOutcome::Stopped { elapsed_ms } => {
                        let _ = event_tx.send(RunnerEvent::Finished {
                            label,
                            exit_code: None,
                            elapsed_ms: total_start.elapsed().as_millis().max(elapsed_ms),
                            stopped: true,
                            is_final: true,
                        });
                        (repaint_cb)();
                        break;
                    }
                    StepOutcome::SpawnFailed(reason) => {
                        warn!("Runner step '{}' failed to spawn: {}", label, reason);
                        let _ = event_tx.send(RunnerEvent::Failed { label, reason });
                        (repaint_cb)();
                        break;
                    }
                }
            }
        });
    }
}

impl Drop for ProcessRunner {
    fn drop(&mut self) {
        self.stop();
    }
}

enum StepOutcome {
    Completed {
        exit_code: Option<i32>,
        elapsed_ms: u128,
    },
    Stopped {
        elapsed_ms: u128,
    },
    SpawnFailed(String),
}

async fn execute_single_command(
    label: &str,
    resolved: &ResolvedCommand,
    cwd: &Path,
    event_tx: &Sender<RunnerEvent>,
    repaint_cb: &Arc<dyn Fn() + Send + Sync>,
    cancel_rx: &mut oneshot::Receiver<()>,
) -> StepOutcome {
    let start = Instant::now();

    let mut child = match spawn_command_process(&resolved.program, &resolved.args, cwd) {
        Ok(c) => c,
        Err(err) if err.kind() == std::io::ErrorKind::NotFound => {
            if let Some(fallback) = fallback_compiler(&resolved.program) {
                let _ = event_tx.send(RunnerEvent::OutputLine {
                    stream: OutputStreamKind::System,
                    line: format!(
                        "'{}' PATH içinde bulunamadı; '{}' ile devam ediliyor...",
                        resolved.program, fallback
                    ),
                });
                (repaint_cb)();
                match spawn_command_process(fallback, &resolved.args, cwd) {
                    Ok(c) => c,
                    Err(fb_err) => {
                        return StepOutcome::SpawnFailed(format!(
                            "'{}' ve '{}' PATH içinde bulunamadı ({label}): {fb_err}",
                            resolved.program, fallback
                        ));
                    }
                }
            } else {
                return StepOutcome::SpawnFailed(format!(
                    "'{}' not found in PATH ({label})",
                    resolved.program
                ));
            }
        }
        Err(err) => {
            return StepOutcome::SpawnFailed(format!(
                "failed to start '{}': {err}",
                resolved.program
            ));
        }
    };

    let stdout_handle = child.stdout.take().map(|out| {
        let tx = event_tx.clone();
        let repaint = Arc::clone(repaint_cb);
        tokio::spawn(async move {
            let mut reader = BufReader::new(out).lines();
            let mut cleaner = AnsiCleaner::new();
            while let Ok(Some(line)) = reader.next_line().await {
                let cleaned = cleaner.process(&line);
                let _ = tx.send(RunnerEvent::OutputLine {
                    stream: OutputStreamKind::Stdout,
                    line: cleaned,
                });
                (repaint)();
            }
        })
    });

    let stderr_handle = child.stderr.take().map(|err_pipe| {
        let tx = event_tx.clone();
        let repaint = Arc::clone(repaint_cb);
        tokio::spawn(async move {
            let mut reader = BufReader::new(err_pipe).lines();
            let mut cleaner = AnsiCleaner::new();
            while let Ok(Some(line)) = reader.next_line().await {
                let cleaned = cleaner.process(&line);
                let _ = tx.send(RunnerEvent::OutputLine {
                    stream: OutputStreamKind::Stderr,
                    line: cleaned,
                });
                (repaint)();
            }
        })
    });

    let outcome = tokio::select! {
        status_res = child.wait() => {
            let exit_code = status_res.ok().and_then(|s| s.code());
            StepOutcome::Completed {
                exit_code,
                elapsed_ms: start.elapsed().as_millis(),
            }
        }
        _ = &mut *cancel_rx => {
            let _ = child.kill().await;
            let _ = child.wait().await;
            StepOutcome::Stopped {
                elapsed_ms: start.elapsed().as_millis(),
            }
        }
    };

    if let Some(h) = stdout_handle {
        let _ = h.await;
    }
    if let Some(h) = stderr_handle {
        let _ = h.await;
    }

    outcome
}

fn spawn_command_process(
    program: &str,
    args: &[String],
    cwd: &Path,
) -> std::io::Result<tokio::process::Child> {
    let mut cmd = Command::new(program);
    cmd.args(args)
        .current_dir(cwd)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .kill_on_drop(true);

    #[cfg(target_os = "windows")]
    {
        cmd.creation_flags(0x0800_0000);
    }

    cmd.spawn()
}

fn fallback_compiler(program: &str) -> Option<&'static str> {
    if program.eq_ignore_ascii_case("gcc") {
        Some("clang")
    } else if program.eq_ignore_ascii_case("g++") {
        Some("clang++")
    } else if program.eq_ignore_ascii_case("python") {
        Some("python3")
    } else if program.eq_ignore_ascii_case("python3") {
        Some("python")
    } else {
        None
    }
}
