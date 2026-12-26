//! Background tree-sitter syntax highlighting worker thread.

use super::*;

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
