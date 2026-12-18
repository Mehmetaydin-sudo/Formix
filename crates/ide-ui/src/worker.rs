use crossbeam_channel::{unbounded, Receiver, Sender};
use ide_core::Notification;
use ide_fs::{create_file, read_file_to_string, scan_directory, write_string_to_file, FsNode, TreeOptions};
use std::path::PathBuf;
use std::sync::Arc;
use tokio::runtime::Runtime;
use tracing::warn;

#[derive(Debug)]
pub enum WorkerCommand {
    ScanWorkspace { root: PathBuf },
    OpenFile { path: PathBuf },
    SaveFile { path: PathBuf, content: String },
    CreateFile { path: PathBuf },
}

#[derive(Debug)]
pub enum WorkerEvent {
    WorkspaceScanned { root: PathBuf, tree: FsNode },
    FileOpened { path: PathBuf, content: String },
    FileSaved { path: PathBuf },
    FileCreated { path: PathBuf },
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
                    match scan_directory(&root, &TreeOptions::default()) {
                        Ok(tree) => {
                            let _ = tx.send(WorkerEvent::WorkspaceScanned { root, tree });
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
                            let _ = tx.send(WorkerEvent::Notification(Notification::error(format!(
                                "Could not save '{}': {err}",
                                path.display()
                            ))));
                        }
                    }
                }
                WorkerCommand::CreateFile { path } => match create_file(&path) {
                    Ok(()) => {
                        let _ = tx.send(WorkerEvent::FileCreated { path });
                    }
                    Err(err) => {
                        warn!("Failed to create {:?}: {}", path, err);
                        let _ = tx.send(WorkerEvent::Notification(Notification::error(format!(
                            "Could not create '{}': {err}",
                            path.display()
                        ))));
                    }
                },
            }
            ctx.request_repaint();
        });
    }
}
