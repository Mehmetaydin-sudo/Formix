//! Workspace, editor, Git, designer, build/run/test/debug, LSP, shortcut & palette actions for `FormixApp`.

use super::*;

impl FormixApp {
    pub(super) fn apply_editor_action(&mut self, pane: PaneId, action: EditorAction) {
        if action.focus_pane {
            self.split_panes.set_focused(pane);
            if let Some(id) = self.split_panes.active_for(pane) {
                self.tabs.set_active(id);
            }
        }
        if let Some(id) = action.select_tab {
            self.split_panes.set_active_in_pane(pane, id);
            self.tabs.set_active(id);
        }
        if let Some(id) = action.close_tab {
            self.request_close_tab_in_pane(pane, id);
        }
        if let Some(keep_id) = action.close_others {
            let orphaned = self.split_panes.close_others_in_pane(pane, keep_id);
            for oid in orphaned {
                self.dispose_orphaned_tab(oid);
            }
            self.tabs.set_active(keep_id);
        }
        if action.close_all {
            let orphaned = self.split_panes.close_all_in_pane(pane);
            for oid in orphaned {
                self.dispose_orphaned_tab(oid);
            }
        }
        if let Some(id) = action.split_right {
            self.split_panes.split_right(id);
            self.tabs.set_active(id);
        }
        if action.toggle_split {
            self.split_panes.toggle_split(self.tabs.active_id());
        }
        if action.close_secondary {
            self.split_panes.close_secondary_pane();
        }
        if let Some(copied) = action.copied_path {
            let msg = format!(
                "{}: {copied}",
                self.lang().t("Path copied", "Yol kopyalandı")
            );
            self.toasts.info(msg.clone());
            self.last_notification = Some(Notification::info(msg));
        }
        if action.new_untitled {
            self.open_new_file_modal();
        }
        if action.save_active {
            if let Some(id) = self.split_panes.active_for(pane) {
                self.tabs.set_active(id);
            }
            self.save_active_tab();
        }
        if action.undo {
            if let Some(id) = self.split_panes.active_for(pane) {
                self.tabs.set_active(id);
            }
            if let Some(tab) = self.tabs.active_tab_mut() {
                if tab.undo() {
                    let id = tab.id;
                    self.on_tab_modified(id, None);
                }
            }
        }
        if action.redo {
            if let Some(id) = self.split_panes.active_for(pane) {
                self.tabs.set_active(id);
            }
            if let Some(tab) = self.tabs.active_tab_mut() {
                if tab.redo() {
                    let id = tab.id;
                    self.on_tab_modified(id, None);
                }
            }
        }
        if let Some((tab_id, delta)) = action.text_edited {
            self.on_tab_modified(tab_id, delta);
        }
        if let Some((bp_path, line_1)) = action.toggle_breakpoint {
            self.breakpoints.toggle(&bp_path, line_1);
            if self.dap_client.is_active() {
                let lines = self.breakpoints.lines_for(&bp_path);
                self.dap_client.send(DapCommand::SetBreakpoints {
                    file: bp_path,
                    lines,
                });
            }
        }
        if let Some(cursor_char_idx) = action.trigger_completion {
            if let Some(tab_id) = self.split_panes.active_for(pane) {
                if let Some(tab) = self.tabs.tabs().iter().find(|t| t.id == tab_id) {
                    if let Some(path) = tab.path.clone() {
                        if let Some(profile) = self.profiles.find_for_path(&path).cloned() {
                            let text = tab.buffer.text();
                            let version = tab.lsp_version;
                            self.pending_lsp_changes.remove(&path);
                            self.lsp_manager.did_change(
                                &profile,
                                path.clone(),
                                text.clone(),
                                version,
                            );

                            let byte_off = char_index_to_utf8_offset(&text, cursor_char_idx);
                            let pos = utf8_to_lsp_position(&text, byte_off);
                            if let Some(req_id) =
                                self.lsp_manager.request_completion(&profile, path, pos)
                            {
                                self.completion_popup.request_id = req_id;
                            }
                        }
                    }
                }
            }
        }
    }

    pub(super) fn apply_and_save_settings(&mut self, ctx: &egui::Context) {
        self.settings.sanitize();
        self.worker.set_language(self.settings.language);
        self.git_worker.set_language(self.settings.language);
        self.update_worker.set_language(self.settings.language);
        apply_theme(ctx, self.settings.theme);
        ctx.set_zoom_factor(self.settings.ui_scale);
        if let Some(doc) = &mut self.designer_doc {
            doc.design.grid_size = self.settings.designer_grid_size;
            doc.design.snap_to_grid = self.settings.designer_snap_to_grid;
        }
        self.designer_canvas.auto_generate_on_save = self.settings.designer_auto_codegen_on_save;
        if let Err(err) = self.settings.save() {
            warn!("Failed to persist settings: {}", err);
            self.last_notification = Some(Notification::warning(err));
        }
    }

    pub(super) fn handle_git_action(&mut self, action: GitPanelAction) {
        let repo_dir = self.workspace_root.clone();
        if action.refresh {
            self.git_state.busy = true;
            self.git_worker.dispatch(GitCommand::Refresh { repo_dir });
            return;
        }
        if action.init_repo {
            self.git_state.busy = true;
            self.git_worker.dispatch(GitCommand::Init { repo_dir });
            return;
        }
        if let Some(file) = action.stage_file {
            self.git_state.busy = true;
            self.git_worker
                .dispatch(GitCommand::Stage { repo_dir, file });
            return;
        }
        if let Some(file) = action.unstage_file {
            self.git_state.busy = true;
            self.git_worker
                .dispatch(GitCommand::Unstage { repo_dir, file });
            return;
        }
        if action.stage_all {
            self.git_state.busy = true;
            self.git_worker.dispatch(GitCommand::StageAll { repo_dir });
            return;
        }
        if let Some((file, untracked)) = action.discard_file {
            self.git_state.busy = true;
            self.git_worker.dispatch(GitCommand::Discard {
                repo_dir,
                file,
                untracked,
            });
            return;
        }
        if let Some(message) = action.commit {
            self.git_state.busy = true;
            self.git_worker
                .dispatch(GitCommand::Commit { repo_dir, message });
            return;
        }
        if action.ai_commit_message {
            if let Some(st) = &self.git_state.status {
                let fallback = generate_offline_commit_message(st);
                let changed_files: Vec<String> = st
                    .staged
                    .iter()
                    .chain(st.unstaged.iter())
                    .chain(st.untracked.iter())
                    .take(20)
                    .map(|e| format!("{:?}: {}", e.status, e.path))
                    .collect();
                self.worker.dispatch(WorkerCommand::RunAiCodeTask {
                    title: "AI Commit Message".to_string(),
                    system_prompt: "Write a concise single-line Conventional Commit message (e.g. feat(ui): add datagrid). Return only the commit message line without quotes or markdown.".to_string(),
                    user_prompt: format!("Changed files:\n{}", changed_files.join("\n")),
                    provider: self.settings.ai_provider,
                    endpoint: self.settings.ai_endpoint.clone(),
                    model: self.settings.ai_model.clone(),
                    api_key: self.settings.ai_api_key.clone(),
                    fallback_text: fallback,
                    target: AiCodeTaskTarget::GitCommitBox,
                });
            }
            return;
        }
        if action.push {
            self.git_state.busy = true;
            self.git_worker.dispatch(GitCommand::Push { repo_dir });
            return;
        }
        if action.pull {
            self.git_state.busy = true;
            self.git_worker.dispatch(GitCommand::Pull { repo_dir });
            return;
        }
        if let Some(branch) = action.checkout_branch {
            self.git_state.busy = true;
            self.git_worker
                .dispatch(GitCommand::Checkout { repo_dir, branch });
            return;
        }
        if let Some(branch) = action.create_branch {
            self.git_state.busy = true;
            self.git_worker
                .dispatch(GitCommand::CreateBranch { repo_dir, branch });
            return;
        }
        if action.stash_push {
            self.git_state.busy = true;
            self.git_worker.dispatch(GitCommand::StashPush { repo_dir });
            return;
        }
        if action.stash_pop {
            self.git_state.busy = true;
            self.git_worker.dispatch(GitCommand::StashPop { repo_dir });
            return;
        }
        if let Some((file, staged, untracked)) = action.open_diff {
            self.git_state.busy = true;
            self.git_worker.dispatch(GitCommand::Diff {
                repo_dir,
                file,
                staged,
                untracked,
            });
            return;
        }
        if let Some(hash) = action.open_commit_diff {
            self.git_state.busy = true;
            self.git_worker
                .dispatch(GitCommand::ShowCommit { repo_dir, hash });
        }
    }

    pub(super) fn on_tab_modified(&mut self, tab_id: TabId, delta: Option<TextEditDelta>) {
        if let Some(tab) = self.tabs.tabs().iter().find(|t| t.id == tab_id) {
            if let Some(grammar) = tab.grammar_name.clone() {
                self.highlighter.request_parse(
                    tab_id,
                    grammar,
                    tab.buffer.revision(),
                    tab.buffer.text(),
                    delta,
                );
            }
            if let Some(path) = tab.path.clone() {
                let now = Instant::now();
                let _ = self.recovery_manager.save_draft(&path, &tab.edit_cache);
                self.pending_lsp_changes.insert(path.clone(), now);
                if self.settings.auto_save {
                    self.pending_auto_saves.insert(path, now);
                }
            }
        }
    }

    pub(super) fn save_active_design(&mut self) {
        let Some(doc) = &self.designer_doc else {
            return;
        };
        let Some(path) = doc.file_path.clone() else {
            let default_name = format!("{}.uidesign.json", doc.design.name);
            self.new_file_modal_open = true;
            self.new_file_modal_input = default_name;
            self.new_file_modal_focus = true;
            self.save_design_on_create = true;
            return;
        };

        match doc.to_json_pretty() {
            Ok(json) => {
                if let Some(tab_id) = self.tabs.find_by_path(&path) {
                    if let Some(tab) = self.tabs.tab_mut(tab_id) {
                        tab.edit_cache = json.clone();
                        tab.commit_cache_to_buffer();
                    }
                }
                self.worker.dispatch(WorkerCommand::SaveFile {
                    path,
                    content: json,
                });
                if self.designer_canvas.auto_generate_on_save {
                    self.trigger_codegen(false);
                }
            }
            Err(err) => {
                self.last_notification = Some(Notification::error(format!(
                    "{}: {err}",
                    self.lang().t(
                        "Failed to serialize form design",
                        "Form tasarımı serileştirilemedi"
                    )
                )));
            }
        }
    }

    pub(super) fn trigger_codegen(&mut self, open_user_stub: bool) {
        let Some(doc) = &self.designer_doc else {
            let msg = self
                .lang()
                .t(
                    "Open or create a .uidesign.json form before generating code.",
                    "Kod üretmeden önce bir .uidesign.json formu açın veya oluşturun.",
                )
                .to_string();
            self.toasts.warning(msg.clone());
            self.last_notification = Some(Notification::warning(msg));
            return;
        };

        let output_dir = doc
            .file_path
            .as_deref()
            .and_then(Path::parent)
            .filter(|p| !p.as_os_str().is_empty())
            .map(Path::to_path_buf)
            .unwrap_or_else(|| self.workspace_root.clone());

        let form_name = if doc.design.name.trim().is_empty() {
            "MainForm".to_string()
        } else {
            doc.design.name.clone()
        };

        self.worker.dispatch(WorkerCommand::GenerateCode {
            target_id: self.designer_canvas.selected_codegen_target.clone(),
            form_name,
            design: Box::new(doc.design.clone()),
            output_dir,
            open_user_stub,
        });
    }

    pub(super) fn sync_designer_to_code_tab(&mut self) {
        if let Some(doc) = &self.designer_doc {
            if let Some(path) = doc.file_path.clone() {
                if let Ok(json) = doc.to_json_pretty() {
                    if let Some(tab_id) = self.tabs.find_by_path(&path) {
                        if let Some(tab) = self.tabs.tab_mut(tab_id) {
                            tab.edit_cache = json;
                            tab.commit_cache_to_buffer();
                        }
                        self.split_panes.set_active_in_pane(PaneId::Primary, tab_id);
                        self.tabs.set_active(tab_id);
                    }
                }
            }
        }
    }

    pub(super) fn sync_code_tab_to_designer(&mut self) {
        if let Some(tab) = self.tabs.active_tab() {
            if let Some(path) = tab.path.as_deref() {
                if is_uidesign_file(path) {
                    let raw = tab.buffer.text();
                    if let Ok(doc) = DesignerDocument::from_json(&raw, Some(path.to_path_buf())) {
                        self.designer_doc = Some(doc);
                    }
                }
            }
        }
    }

    pub(super) fn save_active_tab(&mut self) {
        let Some(tab) = self.tabs.active_tab() else {
            return;
        };
        let Some(path) = tab.path.clone() else {
            self.last_notification = Some(Notification::warning(self.lang().t(
                "Untitled buffers do not have a path yet. Create a named file in Explorer first.",
                "Adsız tamponların henüz bir dosya yolu yok. Önce Gezginden adlandırılmış bir dosya oluşturun.",
            )));
            return;
        };
        let content = tab.buffer.text();
        self.worker
            .dispatch(WorkerCommand::SaveFile { path, content });
    }

    pub(super) fn trigger_build(&mut self, also_run: bool) {
        let lang = self.lang();
        // Auto-save active Designer form (and regenerate designer code) before building/running.
        if self.center_mode == CenterMode::Designer {
            if let Some(doc) = &mut self.designer_doc {
                if doc.is_dirty() {
                    if let Some(path) = doc.file_path.clone() {
                        if let Ok(json) = doc.to_json_pretty() {
                            if let Err(err) = ide_fs::write_string_to_file(&path, &json) {
                                self.last_notification = Some(Notification::error(format!(
                                    "{}: {err}",
                                    lang.t(
                                        "Could not save form before build",
                                        "Derleme öncesi form kaydedilemedi"
                                    )
                                )));
                                return;
                            }
                            doc.mark_saved();
                        }
                        let output_dir = path
                            .parent()
                            .filter(|p| !p.as_os_str().is_empty())
                            .map(Path::to_path_buf)
                            .unwrap_or_else(|| self.workspace_root.clone());
                        let reg = ide_codegen::CodegenRegistry::with_builtin_generators();
                        if let Ok(files) = reg.generate(
                            &self.designer_canvas.selected_codegen_target,
                            &doc.design,
                            &doc.design.name,
                        ) {
                            let _ = ide_codegen::write_generated_files(&output_dir, &files);
                        }
                    }
                }
            }
        }

        // Save dirty active code tab synchronously before launching compiler.
        if let Some(tab) = self.tabs.active_tab() {
            if let Some(path) = tab.path.clone() {
                if tab.is_dirty() {
                    let content = tab.buffer.text();
                    if let Err(err) = ide_fs::write_string_to_file(&path, &content) {
                        self.last_notification = Some(Notification::error(format!(
                            "{}: {err}",
                            lang.t(
                                "Could not save file before build",
                                "Derleme öncesi dosya kaydedilemedi"
                            )
                        )));
                        return;
                    }
                    self.tabs.mark_saved_by_path(&path);
                }
            }
        }

        // 1. Project-level build systems (`.csproj` or `CMakeLists.txt`) work even from Designer tab!
        match detect_project_steps(&self.workspace_root, also_run) {
            Ok(Some(steps)) => {
                self.settings.show_bottom_terminal = true;
                self.terminal_state.active_tab = BottomPanelTab::Output;
                self.process_runner
                    .start_steps(steps, self.workspace_root.clone());
                return;
            }
            Ok(None) => {}
            Err(err) => {
                self.last_notification = Some(Notification::error(err.to_string()));
                return;
            }
        }

        // 2. Fall back to single-file language profile commands.
        let Some(tab) = self.tabs.active_tab() else {
            self.last_notification = Some(Notification::warning(lang.t(
                "Open a project or source file before building.",
                "Derlemek için önce bir proje veya kaynak dosya açın.",
            )));
            return;
        };
        let Some(path) = tab.path.clone() else {
            self.last_notification = Some(Notification::warning(lang.t(
                "Cannot build an unsaved tab. Create a file in Explorer first.",
                "Kaydedilmemiş sekme derlenemez. Önce Gezginden bir dosya oluşturun.",
            )));
            return;
        };
        let Some(profile) = self.profiles.find_for_path(&path).cloned() else {
            self.last_notification = Some(Notification::warning(match lang {
                UiLanguage::English => format!("No language profile matched '{}'.", path.display()),
                UiLanguage::Turkish => format!(
                    "'{}' uzantısı için tanımlı dil profili bulunamadı.",
                    path.display()
                ),
            }));
            return;
        };

        let ctx = CommandContext::new(self.workspace_root.clone(), Some(path));
        let mut steps = Vec::new();
        let build_word = lang.t("Build", "Derle");
        let run_word = lang.t("Run", "Çalıştır");

        if also_run {
            let run_spec = match BuildTaskSpec::from_profile_run(&profile, &ctx) {
                Ok(s) => s,
                Err(err) => {
                    self.last_notification = Some(Notification::error(err.to_string()));
                    return;
                }
            };

            // `dotnet run` builds automatically; for C/C++ build first then execute binary.
            let is_self_building_run = run_spec.command.program.eq_ignore_ascii_case("dotnet");
            if !is_self_building_run {
                match BuildTaskSpec::from_profile_build(&profile, &ctx) {
                    Ok(build_spec) => {
                        steps.push((
                            format!("{build_word} ({})", profile.name),
                            build_spec.command,
                        ));
                    }
                    Err(err) => {
                        self.last_notification = Some(Notification::error(err.to_string()));
                        return;
                    }
                }
            }
            steps.push((format!("{run_word} ({})", profile.name), run_spec.command));
        } else {
            match BuildTaskSpec::from_profile_build(&profile, &ctx) {
                Ok(build_spec) => {
                    steps.push((
                        format!("{build_word} ({})", profile.name),
                        build_spec.command,
                    ));
                }
                Err(err) => {
                    self.last_notification = Some(Notification::error(err.to_string()));
                    return;
                }
            }
        }

        self.settings.show_bottom_terminal = true;
        self.terminal_state.active_tab = BottomPanelTab::Output;
        self.process_runner
            .start_steps(steps, self.workspace_root.clone());
    }

    pub(super) fn stop_running_process(&mut self) {
        let lang = self.lang();
        if self.dap_client.is_active() {
            self.dap_client.stop();
            self.dap_status = DapStatus::Terminated;
            self.dap_stack.clear();
            self.dap_locals.clear();
            self.last_notification = Some(Notification::info(lang.t(
                "Debug session stopped.",
                "Hata ayıklama oturumu durduruldu.",
            )));
            return;
        }
        if self.process_runner.stop() {
            self.last_notification = Some(Notification::info(lang.t(
                "Stopping running process...",
                "Çalışan süreç durduruluyor...",
            )));
        }
    }

    pub(super) fn start_debug_session(&mut self) {
        let lang = self.lang();
        let active_path = self.tabs.active_tab().and_then(|t| t.path.clone());
        let profile_opt = active_path
            .as_deref()
            .and_then(|p| self.profiles.find_for_path(p))
            .cloned()
            .or_else(|| {
                self.profiles
                    .profiles()
                    .iter()
                    .find(|p| p.dap_command.is_some())
                    .cloned()
            });

        let Some(profile) = profile_opt else {
            self.last_notification = Some(Notification::warning(lang.t(
                "No DAP-enabled language profile found for the active file or workspace.",
                "Aktif dosya veya çalışma alanı için DAP destekli dil profili bulunamadı.",
            )));
            return;
        };

        let ctx = CommandContext::new(self.workspace_root.clone(), active_path.clone());
        let program_path = active_path
            .as_deref()
            .and_then(|p| p.file_stem().and_then(|s| s.to_str()))
            .map(|stem| {
                self.workspace_root
                    .join(format!("{stem}{}", ide_runner::default_exe_ext()))
            })
            .or_else(|| {
                BuildTaskSpec::from_profile_run(&profile, &ctx)
                    .ok()
                    .map(|s| PathBuf::from(s.command.program))
            })
            .unwrap_or_else(|| self.workspace_root.clone());

        match DapLaunchConfig::from_profile(
            &profile,
            program_path,
            self.workspace_root.clone(),
            self.breakpoints.all_map(),
        ) {
            Ok(cfg) => {
                self.dap_stack.clear();
                self.dap_locals.clear();
                self.settings.show_bottom_terminal = true;
                self.terminal_state.active_tab = BottomPanelTab::Debug;
                self.dap_client.start(cfg);
            }
            Err(err) => {
                self.dap_status = DapStatus::Unavailable(err.to_string());
                self.last_notification = Some(Notification::warning(err.to_string()));
            }
        }
    }

    pub(super) fn switch_workspace(&mut self, new_root: PathBuf) {
        let lang = self.lang();
        if !new_root.exists() || !new_root.is_dir() {
            let msg = format!(
                "{}: {}",
                lang.t(
                    "Workspace folder not found",
                    "Çalışma alanı klasörü bulunamadı"
                ),
                new_root.display()
            );
            self.toasts.error(msg.clone());
            self.last_notification = Some(Notification::error(msg));
            return;
        }

        info!("Switching workspace to {:?}", new_root);
        self.workspace_root = new_root.clone();
        self.app_state.record_workspace(new_root.clone());
        let _ = self.app_state.save();
        self.explorer_state.workspace_input = new_root.display().to_string();
        self.explorer_state.search_results.clear();
        self.explorer_state.search_error = None;
        self.explorer_state.search_running = false;
        self.file_tree = None;
        self.designer_doc = None;
        self.designer_canvas.dragging_toolbox_kind = None;
        self.center_mode = CenterMode::Code;
        self.indexed_files.clear();
        self.diagnostics_by_file.clear();
        self.lsp_statuses.clear();
        self.lsp_manager.set_workspace_root(new_root.clone());
        self.worker.dispatch(WorkerCommand::ScanWorkspace {
            root: new_root.clone(),
        });
        self.git_state = GitPanelState::default();
        self.git_worker.dispatch(GitCommand::Refresh {
            repo_dir: new_root.clone(),
        });

        self.watcher = WorkspaceWatcher::new(&new_root).ok();
        self.restart_terminal();
        let msg = format!(
            "{}: {}",
            lang.t("Workspace opened", "Çalışma alanı açıldı"),
            new_root.display()
        );
        self.toasts.info(msg.clone());
        self.last_notification = Some(Notification::info(msg));
    }

    pub(super) fn restart_terminal(&mut self) {
        self.terminal_session = None;
        self.terminal_buffer.clear();
        let (session, running, name) = spawn_terminal_for_ctx(
            &self.workspace_root,
            &self.egui_ctx,
            &mut self.terminal_buffer,
        );
        self.terminal_session = session;
        self.terminal_running = running;
        self.terminal_shell_name = name;
    }

    pub(super) fn handle_shortcuts(&mut self, ctx: &egui::Context) {
        let (
            cmd_palette,
            quick_open,
            search_ws,
            find_in_file,
            replace_in_file,
            open_settings,
            toggle_split,
            cycle_tab,
            close_tab_key,
            save,
            new_tab,
            undo,
            redo,
            build_key,
            debug_start_key,
            run_key,
            stop_key,
            step_over_key,
            step_in_key,
            step_out_key,
            goto_def_key,
            rename_key,
            format_doc_key,
        ) = ctx.input(|i| {
            let cmd = i.modifiers.command;
            let shift = i.modifiers.shift;
            let alt = i.modifiers.alt;
            (
                cmd && shift && i.key_pressed(egui::Key::P),
                cmd && !shift && i.key_pressed(egui::Key::P),
                cmd && shift && i.key_pressed(egui::Key::F),
                cmd && !shift && i.key_pressed(egui::Key::F),
                cmd && !shift && i.key_pressed(egui::Key::H),
                cmd && i.key_pressed(egui::Key::Comma),
                cmd && i.key_pressed(egui::Key::Backslash),
                cmd && !shift && i.key_pressed(egui::Key::Tab),
                cmd && !shift && i.key_pressed(egui::Key::W),
                cmd && i.key_pressed(egui::Key::S),
                cmd && i.key_pressed(egui::Key::N),
                cmd && !shift && i.key_pressed(egui::Key::Z),
                cmd && (i.key_pressed(egui::Key::Y) || (shift && i.key_pressed(egui::Key::Z))),
                i.key_pressed(egui::Key::F7),
                cmd && !shift && i.key_pressed(egui::Key::F5),
                !cmd && !shift && i.key_pressed(egui::Key::F5),
                shift && i.key_pressed(egui::Key::F5),
                i.key_pressed(egui::Key::F10),
                !shift && i.key_pressed(egui::Key::F11),
                shift && i.key_pressed(egui::Key::F11),
                !cmd && !shift && i.key_pressed(egui::Key::F12),
                !cmd && !shift && i.key_pressed(egui::Key::F2),
                shift && alt && i.key_pressed(egui::Key::F),
            )
        });

        if cmd_palette {
            self.palette_state.open_commands();
            return;
        }
        if quick_open {
            self.palette_state.open_quick_open();
            return;
        }
        if search_ws {
            self.explorer_state.active_tab = LeftPanelTab::Search;
            self.explorer_state.search_focus = true;
            return;
        }
        if find_in_file {
            self.center_mode = CenterMode::Code;
            self.editor_find.open_find();
            return;
        }
        if replace_in_file {
            self.center_mode = CenterMode::Code;
            self.editor_find.open_replace();
            return;
        }
        if open_settings {
            self.settings_modal.open = !self.settings_modal.open;
            return;
        }
        if toggle_split {
            self.split_panes.toggle_split(self.tabs.active_id());
            return;
        }
        if cycle_tab {
            let pane = self.split_panes.focused;
            if let Some(next_id) = self.split_panes.cycle_next_tab(pane) {
                self.tabs.set_active(next_id);
            }
            return;
        }
        if close_tab_key {
            let pane = self.split_panes.focused;
            if let Some(active_id) = self.split_panes.active_for(pane) {
                self.request_close_tab_in_pane(pane, active_id);
            }
            return;
        }

        if self.palette_state.is_open() {
            return;
        }

        if save {
            match self.center_mode {
                CenterMode::Designer => self.save_active_design(),
                CenterMode::Code => self.save_active_tab(),
            }
        }
        if new_tab {
            self.open_new_file_modal();
        }
        if undo {
            match self.center_mode {
                CenterMode::Designer => {
                    if let Some(doc) = &mut self.designer_doc {
                        doc.undo();
                    }
                }
                CenterMode::Code => {
                    if let Some(tab) = self.tabs.active_tab_mut() {
                        if tab.undo() {
                            let id = tab.id;
                            self.on_tab_modified(id, None);
                        }
                    }
                }
            }
        }
        if redo {
            match self.center_mode {
                CenterMode::Designer => {
                    if let Some(doc) = &mut self.designer_doc {
                        doc.redo();
                    }
                }
                CenterMode::Code => {
                    if let Some(tab) = self.tabs.active_tab_mut() {
                        if tab.redo() {
                            let id = tab.id;
                            self.on_tab_modified(id, None);
                        }
                    }
                }
            }
        }
        if build_key {
            self.trigger_build(false);
        }
        if debug_start_key {
            self.start_debug_session();
        }
        if run_key {
            if self.dap_client.is_active() {
                self.dap_client.send(DapCommand::Continue);
            } else {
                self.trigger_build(true);
            }
        }
        if ctx.input_mut(|i| {
            i.consume_key(
                egui::Modifiers::COMMAND | egui::Modifiers::SHIFT,
                egui::Key::T,
            )
        }) {
            self.trigger_run_tests();
        }
        if stop_key {
            self.stop_running_process();
        }
        if self.dap_client.is_active() {
            if step_over_key {
                self.dap_client.send(DapCommand::StepOver);
            }
            if step_in_key {
                self.dap_client.send(DapCommand::StepIn);
            }
            if step_out_key {
                self.dap_client.send(DapCommand::StepOut);
            }
        }
        if goto_def_key && self.center_mode == CenterMode::Code {
            self.request_lsp_definition();
        }
        if rename_key && self.center_mode == CenterMode::Code {
            self.open_rename_symbol_modal();
        }
        if format_doc_key && self.center_mode == CenterMode::Code {
            self.request_lsp_format_document();
        }
        if self.center_mode == CenterMode::Code {
            let find_refs_key =
                ctx.input_mut(|i| i.consume_key(egui::Modifiers::SHIFT, egui::Key::F12));
            let code_action_key =
                ctx.input_mut(|i| i.consume_key(egui::Modifiers::COMMAND, egui::Key::Period));
            if find_refs_key {
                if let Some((profile, path, pos)) = self.active_lsp_cursor_context() {
                    let _ = self.lsp_manager.request_references(&profile, path, pos);
                }
            }
            if code_action_key {
                if let Some((profile, path, pos)) = self.active_lsp_cursor_context() {
                    let range = ide_lsp::LspRange {
                        start: pos,
                        end: pos,
                    };
                    let _ = self.lsp_manager.request_code_actions(&profile, path, range);
                }
            }
            if ctx.input_mut(|i| i.consume_key(egui::Modifiers::COMMAND, egui::Key::G)) {
                self.goto_line_modal.show();
            }
            if ctx.input_mut(|i| {
                i.consume_key(
                    egui::Modifiers::COMMAND | egui::Modifiers::SHIFT,
                    egui::Key::O,
                )
            }) {
                self.open_goto_symbol_modal();
            }
            if ctx.input_mut(|i| i.consume_key(egui::Modifiers::COMMAND, egui::Key::Slash)) {
                self.toggle_active_tab_comment();
            }
        } else {
            if ctx.input_mut(|i| {
                i.consume_key(
                    egui::Modifiers::COMMAND | egui::Modifiers::SHIFT,
                    egui::Key::G,
                )
            }) {
                if let Some(doc) = &mut self.designer_doc {
                    doc.ungroup_selected();
                }
            } else if ctx.input_mut(|i| i.consume_key(egui::Modifiers::COMMAND, egui::Key::G)) {
                if let Some(doc) = &mut self.designer_doc {
                    doc.group_selected_into(ide_designer::WidgetKind::Panel);
                }
            }
        }
        if ctx.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::F11)) {
            self.zen_mode = !self.zen_mode;
        }
        if ctx.input_mut(|i| {
            i.consume_key(
                egui::Modifiers::COMMAND | egui::Modifiers::SHIFT,
                egui::Key::H,
            )
        }) {
            self.zen_mode = false;
            self.explorer_state.active_tab = LeftPanelTab::Search;
            self.explorer_state.search_focus = true;
        }
    }

    pub(super) fn open_goto_symbol_modal(&mut self) {
        if let Some(tab) = self.tabs.active_tab() {
            let syms = ide_editor::extract_document_symbols(&tab.edit_cache);
            self.goto_symbol_modal.show(syms);
        }
    }

    pub(super) fn open_flow_graph_modal(&mut self) {
        let form_paths: Vec<PathBuf> = self
            .indexed_files
            .iter()
            .filter(|f| is_uidesign_file(&f.path))
            .map(|f| f.path.clone())
            .collect();
        self.flow_graph_modal.open_for_workspace(&form_paths);
    }

    pub(super) fn toggle_active_tab_comment(&mut self) {
        let Some(tab_id) = self.tabs.active_id() else {
            return;
        };
        let Some(tab) = self.tabs.tab_mut(tab_id) else {
            return;
        };
        let ext = tab
            .path
            .as_deref()
            .and_then(|p| p.extension())
            .and_then(|e| e.to_str())
            .unwrap_or("rs");
        let prefix = ide_editor::comment_prefix_for_extension(ext);
        let char_pos = self.completion_popup.cursor_char_idx;
        let (updated, new_start, _) =
            ide_editor::toggle_line_comments(&tab.edit_cache, char_pos, char_pos, prefix);
        if updated != tab.edit_cache {
            tab.edit_cache = updated;
            self.completion_popup.cursor_char_idx = new_start;
            let delta = tab.commit_cache_to_buffer();
            self.on_tab_modified(tab_id, delta);
        }
    }

    pub(super) fn active_lsp_cursor_context(
        &self,
    ) -> Option<(ide_core::LanguageProfile, PathBuf, LspPosition)> {
        let tab = self.tabs.active_tab()?;
        let path = tab.path.clone()?;
        let profile = self.profiles.find_for_path(&path)?.clone();
        let byte_off =
            char_index_to_utf8_offset(&tab.edit_cache, self.completion_popup.cursor_char_idx);
        let pos = utf8_to_lsp_position(&tab.edit_cache, byte_off);
        Some((profile, path, pos))
    }

    pub(super) fn request_lsp_definition(&mut self) {
        let Some((profile, path, pos)) = self.active_lsp_cursor_context() else {
            return;
        };
        if !self.lsp_manager.request_definition(&profile, path, pos) {
            self.toasts.warning(self.lang().t(
                "LSP server is not available for this file.",
                "Bu dosya için LSP sunucusu etkin değil.",
            ));
        }
    }

    pub(super) fn open_rename_symbol_modal(&mut self) {
        if self.active_lsp_cursor_context().is_none() {
            return;
        }
        self.rename_modal_open = true;
        self.rename_modal_input.clear();
        self.rename_modal_focus = true;
    }

    pub(super) fn request_lsp_format_document(&mut self) {
        let Some((profile, path, _)) = self.active_lsp_cursor_context() else {
            return;
        };
        let tab_size = self.settings.tab_width.max(1) as u32;
        if !self
            .lsp_manager
            .request_formatting(&profile, path, tab_size)
        {
            self.toasts.warning(self.lang().t(
                "LSP formatting is not available for this file.",
                "Bu dosya için LSP biçimlendirme etkin değil.",
            ));
        }
    }

    pub(super) fn apply_designer_template(&mut self, tpl: FormTemplateKind) {
        let form_name = self
            .designer_doc
            .as_ref()
            .map(|d| d.design.name.clone())
            .unwrap_or_else(|| tpl.default_form_name().to_string());
        let design = build_form_template(tpl, &form_name);

        if let Some(doc) = &mut self.designer_doc {
            doc.push_undo_snapshot();
            doc.design = design;
            doc.select(Some(doc.design.root.id.clone()));
            doc.mark_dirty();
        } else {
            let mut doc = DesignerDocument::new_empty(&form_name);
            doc.design = design;
            doc.file_path = Some(
                self.workspace_root
                    .join(format!("{}.uidesign.json", tpl.default_form_name())),
            );
            doc.mark_dirty();
            self.designer_doc = Some(doc);
        }
        self.center_mode = CenterMode::Designer;
        self.toasts.success(match self.lang() {
            UiLanguage::English => format!("Loaded template: {}", tpl.display_name()),
            UiLanguage::Turkish => format!("Şablon yüklendi: {}", tpl.display_name()),
        });
    }

    pub(super) fn trigger_run_tests(&mut self) {
        let lang = self.lang();
        self.settings.show_bottom_terminal = true;
        self.terminal_state.active_tab = BottomPanelTab::Output;
        let Some(steps) = detect_test_steps(&self.workspace_root) else {
            self.toasts.warning(lang.t(
                "No recognized test runner found in workspace (Cargo / .NET / Flutter / npm / pytest / CTest).",
                "Çalışma alanında tanınan test çalıştırıcı bulunamadı (Cargo / .NET / Flutter / npm / pytest / CTest).",
            ));
            return;
        };
        self.terminal_state.output_lines.clear();
        self.terminal_state.push_styled_output(
            OutputLineStyle::Info,
            format!(
                "=== {} ({}) ===",
                lang.t("Running Project Tests", "Proje Testleri Çalıştırılıyor"),
                self.workspace_root.display()
            ),
        );
        self.process_runner
            .start_steps(steps, self.workspace_root.clone());
    }

    pub(super) fn open_toolchain_doctor(&mut self) {
        self.doctor_modal.open = true;
        self.doctor_modal.loading = true;
        self.worker.dispatch(WorkerCommand::RunToolchainDoctor);
    }

    pub(super) fn trigger_ai_code_assist(&mut self) {
        let lang = self.lang();
        let active_tab = self.tabs.active_tab();
        let (file_name, code_snippet, first_diag) = if let Some(tab) = active_tab {
            let diag_msg = tab.path.as_deref().and_then(|p| {
                let key = normalize_diagnostic_key(p);
                self.diagnostics_by_file
                    .get(&key)
                    .and_then(|v| v.first())
                    .map(|d| format!("Line {}: {}", d.range.start.line + 1, d.message))
            });
            let snippet: String = tab.edit_cache.chars().take(1800).collect();
            (tab.title.clone(), snippet, diag_msg)
        } else {
            ("untitled".to_string(), String::new(), None)
        };
        let form_ctx = self
            .designer_doc
            .as_ref()
            .map(|d| {
                let ids: Vec<String> = d
                    .design
                    .root
                    .children
                    .iter()
                    .map(|w| format!("{}({:?})", w.id, w.kind))
                    .collect();
                format!("Active Form '{}': [{}]", d.design.name, ids.join(", "))
            })
            .unwrap_or_default();

        let (title, user_prompt, fallback) = if let Some(diag) = first_diag {
            (
                format!("✨ AI Fix — {file_name}"),
                format!(
                    "Fix this compiler/LSP diagnostic in `{file_name}`:\nDiagnostic: {diag}\n{form_ctx}\n\nCode:\n{code_snippet}"
                ),
                format!(
                    "// Suggested check for `{file_name}`:\n// Diagnostic: {diag}\n// Tip: Configure Ollama / Gemini / OpenAI in Settings (Ctrl+,) for live LLM fixes."
                ),
            )
        } else {
            (
                format!("✨ AI Handler Helper — {file_name}"),
                format!(
                    "Implement clean event handler logic for `{file_name}` using the form context below. Return only concise code.\n{form_ctx}\n\nCode:\n{code_snippet}"
                ),
                format!(
                    "// AI Event Handler Template for {file_name}\n// {form_ctx}\n// 1. Validate form fields before submitting.\n// 2. Update bound data model and status label.\n// Tip: Configure Ollama / Gemini / OpenAI in Settings (Ctrl+,) for full code synthesis."
                ),
            )
        };

        self.ai_code_modal.open = true;
        self.ai_code_modal.busy = true;
        self.ai_code_modal.title = title.clone();
        self.ai_code_modal.result_text.clear();
        self.worker.dispatch(WorkerCommand::RunAiCodeTask {
            title,
            system_prompt: "You are Formix AI Code Assistant. Return concise, idiomatic code or fix directly without lengthy prose.".to_string(),
            user_prompt,
            provider: self.settings.ai_provider,
            endpoint: self.settings.ai_endpoint.clone(),
            model: self.settings.ai_model.clone(),
            api_key: self.settings.ai_api_key.clone(),
            fallback_text: fallback,
            target: AiCodeTaskTarget::CodeModal,
        });
        let _ = lang;
    }

    pub(super) fn execute_palette_command(&mut self, cmd: CommandId, ctx: &egui::Context) {
        match cmd {
            CommandId::NewProject => self.open_new_project_modal(),
            CommandId::NewFile => self.open_new_file_modal(),
            CommandId::NewForm => self.open_new_form_modal(),
            CommandId::QuickOpen => self.palette_state.open_quick_open(),
            CommandId::SearchWorkspace => {
                self.explorer_state.active_tab = LeftPanelTab::Search;
                self.explorer_state.search_focus = true;
            }
            CommandId::SaveActive => match self.center_mode {
                CenterMode::Designer => self.save_active_design(),
                CenterMode::Code => self.save_active_tab(),
            },
            CommandId::Build => self.trigger_build(false),
            CommandId::Run => self.trigger_build(true),
            CommandId::RunTests => self.trigger_run_tests(),
            CommandId::Stop => self.stop_running_process(),
            CommandId::StartDebug => self.start_debug_session(),
            CommandId::GenerateCode => self.trigger_codegen(false),
            CommandId::ToolchainDoctor => self.open_toolchain_doctor(),
            CommandId::AuditFormDesign => {
                if let Some(doc) = &self.designer_doc {
                    self.audit_modal.form_name = doc.design.name.clone();
                    self.audit_modal.issues = doc.design.audit_design();
                    self.audit_modal.open = true;
                } else {
                    self.toasts.warning(self.lang().t(
                        "Open a .uidesign.json form first to audit it.",
                        "Denetlemek için önce bir .uidesign.json formu açın.",
                    ));
                }
            }
            CommandId::SyncLinkedComponents => {
                if let Some(doc) = &mut self.designer_doc {
                    let count = self.component_lib.sync_instances_in_doc(doc);
                    self.toasts.info(match self.lang() {
                        UiLanguage::English => {
                            format!("Synced {count} linked component instance(s).")
                        }
                        UiLanguage::Turkish => format!("{count} bağlı bileşen örneği eşitlendi."),
                    });
                }
            }
            CommandId::ImportUiMarkup => {
                self.html_import_modal_open = true;
            }
            CommandId::AiCodeAssist => self.trigger_ai_code_assist(),
            CommandId::ToggleDesignerCode => match self.center_mode {
                CenterMode::Code => {
                    self.sync_code_tab_to_designer();
                    self.center_mode = CenterMode::Designer;
                    self.explorer_state.active_tab = LeftPanelTab::Toolbox;
                }
                CenterMode::Designer => {
                    self.sync_designer_to_code_tab();
                    self.center_mode = CenterMode::Code;
                }
            },
            CommandId::ToggleSplitView => {
                self.split_panes.toggle_split(self.tabs.active_id());
            }
            CommandId::ToggleTerminal => {
                self.settings.show_bottom_terminal = !self.settings.show_bottom_terminal;
            }
            CommandId::ToggleInspector => {
                self.settings.show_right_inspector = !self.settings.show_right_inspector;
            }
            CommandId::ShowProblems => {
                self.settings.show_bottom_terminal = true;
                self.terminal_state.active_tab = BottomPanelTab::Problems;
            }
            CommandId::ToggleTheme => {
                self.settings.theme = self.settings.theme.next();
                self.apply_and_save_settings(ctx);
            }
            CommandId::ToggleLanguage => {
                self.settings.language = self.settings.language.toggle();
                self.apply_and_save_settings(ctx);
            }
            CommandId::OpenSettings => {
                self.settings_modal.open = true;
            }
            CommandId::ShowGit => {
                self.explorer_state.active_tab = LeftPanelTab::Git;
                self.git_worker.dispatch(GitCommand::Refresh {
                    repo_dir: self.workspace_root.clone(),
                });
            }
            CommandId::CheckUpdates => {
                self.update_state = UpdateUiState::Checking;
                self.update_worker
                    .dispatch(UpdateCommand::Check { silent: false });
            }
            CommandId::RefreshWorkspace => {
                self.worker.dispatch(WorkerCommand::ScanWorkspace {
                    root: self.workspace_root.clone(),
                });
                self.git_worker.dispatch(GitCommand::Refresh {
                    repo_dir: self.workspace_root.clone(),
                });
            }
            CommandId::GoToLine => {
                self.center_mode = CenterMode::Code;
                self.goto_line_modal.show();
            }
            CommandId::GoToSymbol => {
                self.center_mode = CenterMode::Code;
                self.open_goto_symbol_modal();
            }
            CommandId::ToggleComment => {
                self.toggle_active_tab_comment();
            }
            CommandId::ToggleZenMode => {
                self.zen_mode = !self.zen_mode;
            }
            CommandId::OpenFlowGraph => {
                self.open_flow_graph_modal();
            }
            CommandId::GroupWidgets => {
                if let Some(doc) = &mut self.designer_doc {
                    doc.group_selected_into(ide_designer::WidgetKind::Panel);
                }
            }
            CommandId::UngroupWidgets => {
                if let Some(doc) = &mut self.designer_doc {
                    doc.ungroup_selected();
                }
            }
        }
    }
}
