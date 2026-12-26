//! Background worker, LSP, DAP, Git, Runner, Updater & Terminal event draining for `FormixApp`.

use super::*;

impl FormixApp {
    pub(super) fn drain_background_events(&mut self) {
        let lang = self.lang();
        // 1. Filesystem background worker events.
        while let Ok(event) = self.worker.receiver().try_recv() {
            match event {
                WorkerEvent::WorkspaceScanned {
                    root,
                    tree,
                    indexed_files,
                } => {
                    if root == self.workspace_root {
                        self.file_tree = Some(tree);
                        self.indexed_files = indexed_files;
                    }
                }
                WorkerEvent::FileOpened { path, content } => {
                    let profile_opt = self.profiles.find_for_path(&path).cloned();
                    let language_name = profile_opt.as_ref().map(|p| p.name.clone());
                    let grammar_name = profile_opt
                        .as_ref()
                        .and_then(|p| p.treesitter_grammar.clone());

                    let tab_id = self.tabs.open_file(
                        path.clone(),
                        content.clone(),
                        language_name,
                        grammar_name.clone(),
                    );

                    if is_uidesign_file(&path) {
                        self.split_panes.set_active_in_pane(PaneId::Primary, tab_id);
                        match DesignerDocument::from_json(&content, Some(path.clone())) {
                            Ok(doc) => {
                                self.designer_doc = Some(doc);
                                self.center_mode = CenterMode::Designer;
                                self.explorer_state.active_tab = LeftPanelTab::Toolbox;
                            }
                            Err(err) => {
                                self.center_mode = CenterMode::Code;
                                let msg = match lang {
                                    UiLanguage::English => {
                                        format!("Invalid .uidesign.json (opened as text): {err}")
                                    }
                                    UiLanguage::Turkish => format!(
                                        "Geçersiz .uidesign.json (metin olarak açıldı): {err}"
                                    ),
                                };
                                self.toasts.warning(msg.clone());
                                self.last_notification = Some(Notification::warning(msg));
                            }
                        }
                    } else {
                        self.split_panes.open_in_focused(tab_id);
                        if !self.split_panes.secondary_open
                            || self.split_panes.focused == PaneId::Primary
                        {
                            self.center_mode = CenterMode::Code;
                        }
                    }

                    let effective_grammar = grammar_name.or_else(|| {
                        path.extension()
                            .and_then(|e| e.to_str())
                            .filter(|e| ide_editor::GrammarId::from_extension(e).is_some())
                            .map(|e| e.to_ascii_lowercase())
                    });
                    if let Some(grammar) = effective_grammar {
                        if let Some(t) = self.tabs.tab_mut(tab_id) {
                            t.grammar_name = Some(grammar.clone());
                        }
                        let rev = self
                            .tabs
                            .active_tab()
                            .map(|t| t.buffer.revision())
                            .unwrap_or(0);
                        self.highlighter
                            .request_parse(tab_id, grammar, rev, content.clone(), None);
                    }

                    if let Ok(rel) = path.strip_prefix(&self.workspace_root) {
                        self.git_worker.dispatch(GitCommand::GutterDiff {
                            repo_dir: self.workspace_root.clone(),
                            file: rel.to_string_lossy().replace('\\', "/"),
                        });
                    }

                    if let Some(profile) = profile_opt {
                        self.lsp_manager
                            .did_open(&profile, path.clone(), content, 1);
                    }

                    if let Some((jump_path, pos)) = self.pending_jump_file.take() {
                        if normalize_diagnostic_key(&jump_path) == normalize_diagnostic_key(&path) {
                            self.pending_jump_cursor = Some(pos);
                        } else {
                            self.pending_jump_file = Some((jump_path, pos));
                        }
                    }

                    if self.suppress_next_open_notification {
                        self.suppress_next_open_notification = false;
                    } else {
                        self.last_notification = Some(Notification::info(format!(
                            "{} {}",
                            lang.t("Opened", "Açıldı:"),
                            path.display()
                        )));
                    }
                }
                WorkerEvent::FileSaved { path } => {
                    self.recovery_manager.clear_draft(&path);
                    self.tabs.mark_saved_by_path(&path);
                    if let Ok(rel) = path.strip_prefix(&self.workspace_root) {
                        self.git_worker.dispatch(GitCommand::GutterDiff {
                            repo_dir: self.workspace_root.clone(),
                            file: rel.to_string_lossy().replace('\\', "/"),
                        });
                    }
                    if let Some(doc) = &mut self.designer_doc {
                        if doc.file_path.as_deref() == Some(path.as_path()) {
                            doc.mark_saved();
                        }
                    }
                    if let Some(profile) = self.profiles.find_for_path(&path).cloned() {
                        if let Some(tab_id) = self.tabs.find_by_path(&path) {
                            if let Some(tab) = self.tabs.tabs().iter().find(|t| t.id == tab_id) {
                                self.lsp_manager.did_save(
                                    &profile,
                                    path.clone(),
                                    tab.buffer.text(),
                                );
                            }
                        }
                    }
                    self.last_notification = Some(Notification::info(format!(
                        "{} {}",
                        lang.t("Saved", "Kaydedildi:"),
                        path.display()
                    )));
                }
                WorkerEvent::FileCreated { path } => {
                    self.last_notification = Some(Notification::info(format!(
                        "{} {}",
                        lang.t("Created", "Oluşturuldu:"),
                        path.display()
                    )));
                    self.worker.dispatch(WorkerCommand::ScanWorkspace {
                        root: self.workspace_root.clone(),
                    });
                    self.worker.dispatch(WorkerCommand::OpenFile { path });
                }
                WorkerEvent::CodeGenerated {
                    report,
                    designer_content,
                    open_user_stub,
                } => {
                    // Refresh any open editor tab for the regenerated designer file so memory stays in sync with disk.
                    if let Some(designer_tab_id) = self.tabs.find_by_path(&report.designer_path) {
                        if let Some(tab) = self.tabs.tab_mut(designer_tab_id) {
                            tab.edit_cache = designer_content.clone();
                            let delta = tab.commit_cache_to_buffer();
                            tab.buffer.mark_saved();
                            let rev = tab.buffer.revision();
                            let version = tab.lsp_version;
                            if let Some(grammar) = tab.grammar_name.clone() {
                                self.highlighter.request_parse(
                                    designer_tab_id,
                                    grammar,
                                    rev,
                                    designer_content.clone(),
                                    delta,
                                );
                            }
                            if let Some(profile) =
                                self.profiles.find_for_path(&report.designer_path).cloned()
                            {
                                self.lsp_manager.did_change(
                                    &profile,
                                    report.designer_path.clone(),
                                    designer_content,
                                    version,
                                );
                            }
                        }
                    }

                    let stub_note = if report.user_stub_created {
                        let stub_name = report
                            .user_stub_path
                            .file_name()
                            .and_then(|n| n.to_str())
                            .unwrap_or("stub");
                        match lang {
                            UiLanguage::English => format!(" (+ {stub_name} created)"),
                            UiLanguage::Turkish => format!(" (+ {stub_name} oluşturuldu)"),
                        }
                    } else {
                        lang.t(" (user code preserved)", " (kullanıcı kodu korundu)")
                            .to_string()
                    };
                    let gen_msg = format!(
                        "{}: {}{stub_note}",
                        lang.t("Code generated", "Kod üretildi"),
                        report.designer_path.display()
                    );
                    self.toasts.success(gen_msg.clone());
                    self.last_notification = Some(Notification::info(gen_msg));
                    self.worker.dispatch(WorkerCommand::ScanWorkspace {
                        root: self.workspace_root.clone(),
                    });
                    if open_user_stub {
                        let stub_path = report.user_stub_path;
                        if let Some(existing_id) = self.tabs.find_by_path(&stub_path) {
                            if self.center_mode == CenterMode::Designer {
                                self.split_panes.split_right(existing_id);
                                self.tabs.set_active(existing_id);
                            } else {
                                self.activate_tab_in_focused(existing_id);
                                self.center_mode = CenterMode::Code;
                            }
                        } else {
                            if self.center_mode == CenterMode::Designer {
                                self.split_panes.secondary_open = true;
                                self.split_panes.focused = PaneId::Secondary;
                            }
                            self.suppress_next_open_notification = true;
                            self.worker
                                .dispatch(WorkerCommand::OpenFile { path: stub_path });
                        }
                    }
                }
                WorkerEvent::ProjectCreated(created) => {
                    self.designer_canvas.selected_codegen_target = created.codegen_target;
                    self.switch_workspace(created.project_dir.clone());
                    self.suppress_next_open_notification = true;
                    self.worker.dispatch(WorkerCommand::OpenFile {
                        path: created.design_file,
                    });
                    self.last_notification = Some(Notification::info(format!(
                        "{}: {} ({})",
                        lang.t("New project created", "Yeni proje oluşturuldu"),
                        created.project_name,
                        created.project_dir.display()
                    )));
                }
                WorkerEvent::SearchResults { matches, error } => {
                    self.explorer_state.search_running = false;
                    self.explorer_state.search_results = matches;
                    self.explorer_state.search_error = error;
                }
                WorkerEvent::AiFormGenerated {
                    design,
                    form_name,
                    note,
                } => {
                    self.ai_form_busy = false;
                    self.ai_form_modal_open = false;
                    if let Some(doc) = &mut self.designer_doc {
                        doc.push_undo_snapshot();
                        doc.design = *design;
                        doc.select(Some(doc.design.root.id.clone()));
                        doc.mark_dirty();
                    } else {
                        let mut doc = DesignerDocument::new_empty(&form_name);
                        doc.design = *design;
                        doc.file_path = Some(
                            self.workspace_root
                                .join(format!("{form_name}.uidesign.json")),
                        );
                        doc.mark_dirty();
                        self.designer_doc = Some(doc);
                    }
                    self.center_mode = CenterMode::Designer;
                    self.toasts.success(note);
                }
                WorkerEvent::ToolchainDoctorReady(checks) => {
                    self.doctor_modal.loading = false;
                    self.doctor_modal.checks = checks;
                }
                WorkerEvent::AiCodeTaskFinished {
                    title,
                    result_text,
                    target,
                } => match target {
                    AiCodeTaskTarget::CodeModal => {
                        self.ai_code_modal.busy = false;
                        self.ai_code_modal.title = title;
                        self.ai_code_modal.result_text = result_text;
                    }
                    AiCodeTaskTarget::GitCommitBox => {
                        self.git_state.commit_message = result_text
                            .lines()
                            .next()
                            .unwrap_or(&result_text)
                            .trim()
                            .trim_matches('"')
                            .trim_matches('`')
                            .to_string();
                        self.toasts.success(lang.t(
                            "Commit message generated!",
                            "Commit mesajı önerisi hazırlandı!",
                        ));
                    }
                },
                WorkerEvent::Notification(notif) => {
                    match notif.level {
                        NotificationLevel::Error => self.toasts.error(notif.message.clone()),
                        NotificationLevel::Warning => self.toasts.warning(notif.message.clone()),
                        NotificationLevel::Info => {}
                    }
                    self.last_notification = Some(notif);
                }
            }
        }

        // 2. Tree-sitter background highlight results.
        while let Ok(res) = self.highlighter.receiver().try_recv() {
            if let Some(tab) = self.tabs.tab_mut(res.tab_id) {
                tab.set_highlight_spans(res.revision, res.spans);
            }
        }

        // 3. LSP events (status, diagnostics, completions).
        while let Ok(ev) = self.lsp_rx.try_recv() {
            match ev {
                LspEvent::StatusChanged { language, status } => {
                    if let LspStatus::Unavailable(ref msg) = status {
                        self.toasts.warning(format!("LSP ({language}): {msg}"));
                    }
                    self.lsp_statuses
                        .insert(language.to_ascii_lowercase(), status);
                }
                LspEvent::Diagnostics { file, diagnostics } => {
                    let key = normalize_diagnostic_key(&file);
                    if diagnostics.is_empty() {
                        self.diagnostics_by_file.remove(&key);
                    } else {
                        self.diagnostics_by_file.insert(key, diagnostics);
                    }
                }
                LspEvent::Completions {
                    request_id,
                    file,
                    items,
                } => {
                    let active_matches = self
                        .tabs
                        .active_tab()
                        .and_then(|t| t.path.as_deref())
                        .is_some_and(|p| {
                            normalize_diagnostic_key(p) == normalize_diagnostic_key(&file)
                        });
                    if active_matches {
                        self.completion_popup.show(request_id, items);
                    }
                }
                LspEvent::Definition { locations } => {
                    if let Some(loc) = locations.first() {
                        let path = loc.file.clone();
                        let pos = loc.range.start;
                        if let Some(existing_id) = self.tabs.find_by_path(&path) {
                            self.activate_tab_in_focused(existing_id);
                            if !self.split_panes.secondary_open
                                || self.split_panes.focused == PaneId::Primary
                            {
                                self.center_mode = CenterMode::Code;
                            }
                            self.pending_jump_cursor = Some(pos);
                        } else {
                            self.pending_jump_file = Some((path.clone(), pos));
                            self.worker.dispatch(WorkerCommand::OpenFile { path });
                        }
                    } else {
                        self.toasts.info(self.lang().t(
                            "No definition found at cursor.",
                            "İmleç konumunda tanım bulunamadı.",
                        ));
                    }
                }
                LspEvent::RenameEdits { edit } => {
                    if edit.changes.is_empty() {
                        self.toasts.info(self.lang().t(
                            "LSP returned no rename edits.",
                            "LSP yeniden adlandırma düzenlemesi döndürmedi.",
                        ));
                    } else {
                        let mut touched_files = 0usize;
                        for (file_path, edits) in edit.changes {
                            if edits.is_empty() {
                                continue;
                            }
                            if let Some(tab_id) = self.tabs.find_by_path(&file_path) {
                                if let Some(tab) = self.tabs.tab_mut(tab_id) {
                                    tab.edit_cache = apply_lsp_text_edits(&tab.edit_cache, &edits);
                                    let delta = tab.commit_cache_to_buffer();
                                    self.on_tab_modified(tab_id, delta);
                                    touched_files += 1;
                                }
                            } else if let Ok(raw) = std::fs::read_to_string(&file_path) {
                                let updated = apply_lsp_text_edits(&raw, &edits);
                                if std::fs::write(&file_path, updated).is_ok() {
                                    touched_files += 1;
                                }
                            }
                        }
                        self.toasts.success(match self.lang() {
                            UiLanguage::English => {
                                format!("Renamed symbol across {touched_files} file(s).")
                            }
                            UiLanguage::Turkish => {
                                format!("Sembol {touched_files} dosyada yeniden adlandırıldı.")
                            }
                        });
                    }
                }
                LspEvent::FormatEdits { file, edits } => {
                    if edits.is_empty() {
                        self.toasts.info(self.lang().t(
                            "Document is already formatted.",
                            "Belge zaten biçimlendirilmiş.",
                        ));
                    } else if let Some(tab_id) = self.tabs.find_by_path(&file) {
                        if let Some(tab) = self.tabs.tab_mut(tab_id) {
                            tab.edit_cache = apply_lsp_text_edits(&tab.edit_cache, &edits);
                            let delta = tab.commit_cache_to_buffer();
                            self.on_tab_modified(tab_id, delta);
                            self.toasts.success(self.lang().t(
                                "Formatted document via LSP.",
                                "Belge LSP ile biçimlendirildi.",
                            ));
                        }
                    }
                }
                LspEvent::References { locations } => {
                    self.lsp_references = locations;
                    self.settings.show_bottom_terminal = true;
                    self.terminal_state.active_tab = BottomPanelTab::References;
                    if self.lsp_references.is_empty() {
                        self.toasts.info(self.lang().t(
                            "No references found for symbol.",
                            "Sembol için referans bulunamadı.",
                        ));
                    }
                }
                LspEvent::CodeActions { actions, .. } => {
                    self.lsp_code_actions = actions;
                    if self.lsp_code_actions.is_empty() {
                        self.toasts.info(self.lang().t(
                            "No quick fixes / code actions available here.",
                            "Burada kullanılabilir hızlı düzeltme / kod eylemi yok.",
                        ));
                    } else {
                        self.code_actions_modal_open = true;
                    }
                }
                LspEvent::SignatureHelp { help } => {
                    self.lsp_signature_help = help;
                }
            }
        }

        // 4. Flush debounced LSP `didChange` notifications (200ms).
        let ready_paths: Vec<PathBuf> = self
            .pending_lsp_changes
            .iter()
            .filter(|(_, ts)| ts.elapsed() >= LSP_CHANGE_DEBOUNCE)
            .map(|(p, _)| p.clone())
            .collect();

        for path in ready_paths {
            self.pending_lsp_changes.remove(&path);
            if let Some(profile) = self.profiles.find_for_path(&path).cloned() {
                if let Some(tab_id) = self.tabs.find_by_path(&path) {
                    if let Some(tab) = self.tabs.tabs().iter().find(|t| t.id == tab_id) {
                        self.lsp_manager.did_change(
                            &profile,
                            path,
                            tab.buffer.text(),
                            tab.lsp_version,
                        );
                    }
                }
            }
        }

        // 5. Build & Run runner output stream events.
        while let Ok(ev) = self.runner_rx.try_recv() {
            match ev {
                RunnerEvent::Started {
                    label,
                    command_display,
                } => {
                    self.terminal_state.push_styled_output(
                        OutputLineStyle::Info,
                        format!("=== [{label}] $ {command_display} ==="),
                    );
                }
                RunnerEvent::OutputLine { stream, line } => {
                    self.terminal_state.push_output(stream, line);
                }
                RunnerEvent::Finished {
                    label,
                    exit_code,
                    elapsed_ms,
                    stopped,
                    is_final,
                } => {
                    if is_final {
                        self.process_runner.clear_finished();
                    }
                    if stopped {
                        self.terminal_state.push_styled_output(
                            OutputLineStyle::Stderr,
                            format!(
                                "=== [{label}] {} ({elapsed_ms} ms) ===",
                                lang.t("Stopped", "Durduruldu")
                            ),
                        );
                        self.toasts
                            .warning(format!("{label} {}.", lang.t("stopped", "durduruldu")));
                    } else {
                        let code = exit_code.unwrap_or(-1);
                        let style = if code == 0 {
                            OutputLineStyle::Success
                        } else {
                            OutputLineStyle::Error
                        };
                        self.terminal_state.push_styled_output(
                            style,
                            format!(
                                "=== [{label}] {}: {code} ({elapsed_ms} ms) ===",
                                lang.t("Exit code", "Çıkış kodu")
                            ),
                        );
                        if is_final {
                            if code == 0 {
                                self.toasts.success(format!(
                                    "{label} {} ({elapsed_ms} ms).",
                                    lang.t("completed", "tamamlandı")
                                ));
                            } else {
                                self.toasts.error(format!(
                                    "{label} {} ({}: {code}).",
                                    lang.t("failed", "başarısız"),
                                    lang.t("Exit code", "Çıkış kodu")
                                ));
                            }
                        }
                    }
                }
                RunnerEvent::Failed { label, reason } => {
                    self.process_runner.clear_finished();
                    self.terminal_state.push_styled_output(
                        OutputLineStyle::Error,
                        format!(
                            "=== [{label}] {}: {reason} ===",
                            lang.t("Failed to start", "Başlatılamadı")
                        ),
                    );
                    self.toasts.error(format!("{label}: {reason}"));
                    self.last_notification = Some(Notification::error(reason));
                }
            }
        }

        // 6. DAP debugger events.
        while let Ok(ev) = self.dap_rx.try_recv() {
            match ev {
                DapEvent::StatusChanged(status) => {
                    if let DapStatus::Paused {
                        file: Some(ref path),
                        line,
                        ..
                    } = status
                    {
                        let pos = LspPosition {
                            line: line.saturating_sub(1),
                            character: 0,
                        };
                        if let Some(existing_id) = self.tabs.find_by_path(path) {
                            self.activate_tab_in_focused(existing_id);
                            if !self.split_panes.secondary_open
                                || self.split_panes.focused == PaneId::Primary
                            {
                                self.center_mode = CenterMode::Code;
                            }
                            self.pending_jump_cursor = Some(pos);
                        } else if path.is_file() {
                            self.pending_jump_file = Some((path.clone(), pos));
                            self.worker
                                .dispatch(WorkerCommand::OpenFile { path: path.clone() });
                        }
                    }
                    if let DapStatus::Unavailable(ref msg) = status {
                        self.toasts.warning(msg.clone());
                        self.last_notification = Some(Notification::warning(msg.clone()));
                    }
                    self.dap_status = status;
                }
                DapEvent::Output { category, text } => {
                    let style = if category == "stderr" {
                        OutputLineStyle::Stderr
                    } else {
                        OutputLineStyle::Stdout
                    };
                    for line in text.lines() {
                        self.terminal_state
                            .push_styled_output(style, format!("[DAP] {line}"));
                    }
                }
                DapEvent::StackTrace(frames) => {
                    self.dap_stack = frames;
                }
                DapEvent::Locals(vars) => {
                    self.dap_locals = vars;
                }
                DapEvent::EvaluateResult {
                    expression, result, ..
                } => {
                    if let Some((_, val)) = self
                        .terminal_state
                        .watch_expressions
                        .iter_mut()
                        .find(|(e, _)| e == &expression)
                    {
                        *val = result;
                    } else {
                        self.terminal_state
                            .watch_expressions
                            .push((expression, result));
                    }
                }
                DapEvent::Terminated => {
                    self.dap_client.clear_terminated();
                    self.dap_stack.clear();
                    self.dap_locals.clear();
                }
            }
        }

        // 7. Workspace file watcher.
        if let Some(watcher) = &self.watcher {
            while watcher.receiver().try_recv().is_ok() {
                self.pending_tree_refresh = true;
            }
        }

        if self.pending_tree_refresh
            && self.last_tree_refresh.elapsed() >= Duration::from_millis(600)
        {
            self.pending_tree_refresh = false;
            self.last_tree_refresh = Instant::now();
            self.worker.dispatch(WorkerCommand::ScanWorkspace {
                root: self.workspace_root.clone(),
            });
        }

        // 7. Embedded PTY terminal events (primary + extra tabs).
        if let Some(session) = &self.terminal_session {
            while let Ok(event) = session.receiver().try_recv() {
                match event {
                    TerminalEvent::Output(chunk) => {
                        self.terminal_buffer.append_output(&chunk);
                    }
                    TerminalEvent::Exited(msg) => {
                        self.terminal_running = false;
                        self.terminal_buffer.append_output("\n");
                        self.terminal_buffer.append_output(&msg);
                        self.terminal_buffer.append_output("\n");
                    }
                }
            }
        }
        for (sess_opt, buf, running, _) in &mut self.extra_terminals {
            if let Some(session) = sess_opt {
                while let Ok(event) = session.receiver().try_recv() {
                    match event {
                        TerminalEvent::Output(chunk) => buf.append_output(&chunk),
                        TerminalEvent::Exited(msg) => {
                            *running = false;
                            buf.append_output("\n");
                            buf.append_output(&msg);
                            buf.append_output("\n");
                        }
                    }
                }
            }
        }

        // 8. Background Git worker events.
        while let Ok(ev) = self.git_worker.receiver().try_recv() {
            self.git_state.busy = false;
            match ev {
                GitEvent::StatusUpdated {
                    status,
                    branches,
                    commits,
                } => {
                    self.git_state.availability = GitAvailability::Ready;
                    self.git_state.status = Some(status);
                    self.git_state.branches = branches;
                    self.git_state.commits = commits;
                }
                GitEvent::NotARepository => {
                    self.git_state.availability = GitAvailability::NotARepository;
                    self.git_state.status = None;
                    self.git_state.branches.clear();
                    self.git_state.commits.clear();
                }
                GitEvent::GitNotInstalled => {
                    self.git_state.availability = GitAvailability::GitNotInstalled;
                    self.git_state.status = None;
                    self.git_state.branches.clear();
                }
                GitEvent::DiffLoaded(diff) => {
                    self.git_state.active_diff = Some(diff);
                    self.center_mode = CenterMode::Code;
                }
                GitEvent::GutterDiffLoaded { file, markers } => {
                    self.git_gutter_by_file.insert(file, markers);
                }
                GitEvent::CommitSucceeded(summary) => {
                    self.git_state.commit_message.clear();
                    self.git_state.active_diff = None;
                    self.toasts.success(summary.clone());
                    self.last_notification = Some(Notification::info(summary));
                }
                GitEvent::OperationMessage(notif) => {
                    self.toasts.success(notif.message.clone());
                    self.last_notification = Some(notif);
                }
                GitEvent::Error(msg) => {
                    if self.git_state.status.is_none() {
                        self.git_state.availability = GitAvailability::Error(msg.clone());
                    }
                    self.toasts.error(msg.clone());
                    self.last_notification = Some(Notification::error(msg));
                }
            }
        }

        // 9. Background self-updater events.
        while let Ok(ev) = self.update_worker.receiver().try_recv() {
            match ev {
                UpdateEvent::UpToDate { silent } => {
                    self.update_state = UpdateUiState::Idle;
                    if !silent {
                        let msg = match lang {
                            UiLanguage::English => {
                                format!("Formix is up to date (v{CURRENT_VERSION}).")
                            }
                            UiLanguage::Turkish => {
                                format!("Formix güncel (v{CURRENT_VERSION}).")
                            }
                        };
                        self.toasts.info(msg.clone());
                        self.last_notification = Some(Notification::info(msg));
                    }
                }
                UpdateEvent::UpdateAvailable { info, silent } => {
                    let msg = match lang {
                        UiLanguage::English => format!(
                            "New release available: {}! Click 'Update' at the top right.",
                            info.tag_name
                        ),
                        UiLanguage::Turkish => format!(
                            "Yeni sürüm hazır: {}! Sağ üstteki 'Güncelle' butonuna tıklayın.",
                            info.tag_name
                        ),
                    };
                    self.update_state = UpdateUiState::Available(info);
                    if !silent {
                        self.toasts.success(msg.clone());
                    } else {
                        self.toasts.info(msg.clone());
                    }
                    self.last_notification = Some(Notification::info(msg));
                }
                UpdateEvent::Progress(step) => {
                    self.update_state = UpdateUiState::Installing(step);
                }
                UpdateEvent::ReadyToRestart(msg) => {
                    self.toasts.success(msg.clone());
                    self.last_notification = Some(Notification::info(msg));
                    self.pending_restart_for_update = true;
                }
                UpdateEvent::Error { message, silent } => {
                    self.update_state = UpdateUiState::Idle;
                    if !silent {
                        self.toasts.error(message.clone());
                        self.last_notification = Some(Notification::error(message));
                    }
                }
            }
        }

        // 10. Debounced auto-save for modified tabs when enabled in settings.
        if self.settings.auto_save && !self.pending_auto_saves.is_empty() {
            let now = Instant::now();
            let ready: Vec<PathBuf> = self
                .pending_auto_saves
                .iter()
                .filter_map(|(p, t)| {
                    if now.duration_since(*t) >= AUTO_SAVE_DEBOUNCE {
                        Some(p.clone())
                    } else {
                        None
                    }
                })
                .collect();
            for path in ready {
                self.pending_auto_saves.remove(&path);
                if let Some(tab_id) = self.tabs.find_by_path(&path) {
                    if let Some(tab) = self.tabs.tabs().iter().find(|t| t.id == tab_id) {
                        if tab.is_dirty() {
                            self.worker.dispatch(WorkerCommand::SaveFile {
                                path,
                                content: tab.buffer.text(),
                            });
                        }
                    }
                }
            }
        }
    }
}
