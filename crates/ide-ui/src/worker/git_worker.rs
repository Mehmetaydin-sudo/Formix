//! Async Git background worker for status, staging, commits, diffs, branches, stash & blame.

use super::*;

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
    ShowCommit {
        repo_dir: PathBuf,
        hash: String,
    },
}

#[derive(Debug)]
pub enum GitEvent {
    StatusUpdated {
        status: GitStatus,
        branches: Vec<GitBranch>,
        commits: Vec<ide_git::GitCommitSummary>,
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
                GitCommand::ShowCommit { repo_dir, hash } => {
                    match ide_git::show_commit_diff(&repo_dir, &hash).await {
                        Ok(diff) => {
                            let _ = tx.send(GitEvent::DiffLoaded(diff));
                        }
                        Err(err) => send_git_err(err, &tx),
                    }
                }
            }
            ctx.request_repaint();
        });
    }
}

async fn send_refresh(repo_dir: &std::path::Path, tx: &Sender<GitEvent>) {
    match ide_git::status(repo_dir).await {
        Ok(status) => {
            let branches = ide_git::list_branches(repo_dir).await.unwrap_or_default();
            let commits = ide_git::log(repo_dir, 25).await.unwrap_or_default();
            let _ = tx.send(GitEvent::StatusUpdated {
                status,
                branches,
                commits,
            });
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
