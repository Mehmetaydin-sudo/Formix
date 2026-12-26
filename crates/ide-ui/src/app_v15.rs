//! Modular v1.5.0 UI overlays & helpers extracted from `app.rs`:
//! - Toolchain Doctor modal (`DoctorModalState`, `render_doctor_modal`)
//! - Form Design Audit modal (`AuditModalState`, `render_audit_modal`)
//! - AI Code Assistant modal (`AiCodeModalState`, `render_ai_code_modal`)
//! - Offline Conventional Commit generator (`generate_offline_commit_message`)
//! - Clickable build/compiler output `file:line:col` parser (`parse_clickable_output_link`)

use egui::{Color32, RichText, ScrollArea};
use ide_core::{ThemePalette, ToolCategory, ToolchainCheck, UiLanguage};
use ide_designer::{DesignAuditIssue, DesignAuditSeverity};
use ide_git::GitStatus;
use std::path::{Path, PathBuf};

#[derive(Debug, Default)]
pub struct DoctorModalState {
    pub open: bool,
    pub loading: bool,
    pub checks: Vec<ToolchainCheck>,
}

pub enum DoctorModalAction {
    None,
    Rescan,
}

pub fn render_doctor_modal(
    ctx: &egui::Context,
    state: &mut DoctorModalState,
    lang: UiLanguage,
    palette: &ThemePalette,
) -> DoctorModalAction {
    if !state.open {
        return DoctorModalAction::None;
    }
    let mut action = DoctorModalAction::None;
    let mut keep_open = state.open;
    let ok_col = Color32::from_rgb(
        palette.success_color[0],
        palette.success_color[1],
        palette.success_color[2],
    );
    let warn_col = Color32::from_rgb(
        palette.warning_color[0],
        palette.warning_color[1],
        palette.warning_color[2],
    );
    let muted = Color32::from_rgb(
        palette.text_muted[0],
        palette.text_muted[1],
        palette.text_muted[2],
    );

    egui::Window::new(lang.t("Formix Toolchain Doctor", "Formix Ortam Kontrolü (Doctor)"))
        .open(&mut keep_open)
        .collapsible(false)
        .resizable(true)
        .default_width(620.0)
        .default_height(460.0)
        .anchor(egui::Align2::CENTER_CENTER, egui::vec2(0.0, 0.0))
        .show(ctx, |ui| {
            ui.horizontal(|ui| {
                let installed = state.checks.iter().filter(|c| c.installed).count();
                let total = state.checks.len();
                ui.label(
                    RichText::new(match lang {
                        UiLanguage::English => {
                            format!("Detected {installed}/{total} SDKs, language servers & debuggers")
                        }
                        UiLanguage::Turkish => {
                            format!("{installed}/{total} SDK, dil sunucusu ve hata ayıklayıcı tespit edildi")
                        }
                    })
                    .strong(),
                );
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui
                        .add_enabled(
                            !state.loading,
                            egui::Button::new(lang.t("Re-scan", "Yeniden Tara")).small(),
                        )
                        .clicked()
                    {
                        action = DoctorModalAction::Rescan;
                    }
                });
            });
            ui.separator();

            if state.loading {
                ui.add_space(16.0);
                ui.horizontal(|ui| {
                    ui.spinner();
                    ui.label(lang.t(
                        "Probing installed toolchains on PATH...",
                        "Sistemdeki kurulu araçlar taranıyor...",
                    ));
                });
                return;
            }

            ScrollArea::vertical()
                .id_salt("toolchain_doctor_scroll")
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    for category in [
                        ToolCategory::Core,
                        ToolCategory::CompilerSdk,
                        ToolCategory::LanguageServer,
                        ToolCategory::Debugger,
                    ] {
                        let cat_items: Vec<&ToolchainCheck> = state
                            .checks
                            .iter()
                            .filter(|c| c.category == category)
                            .collect();
                        if cat_items.is_empty() {
                            continue;
                        }
                        let cat_title = match lang {
                            UiLanguage::English => category.label_en(),
                            UiLanguage::Turkish => category.label_tr(),
                        };
                        ui.add_space(4.0);
                        ui.label(RichText::new(cat_title).strong().small());
                        egui::Grid::new(("doctor_cat", cat_title))
                            .num_columns(3)
                            .striped(true)
                            .spacing([12.0, 4.0])
                            .show(ui, |ui| {
                                for item in cat_items {
                                    if item.installed {
                                        ui.label(RichText::new("● OK").strong().color(ok_col));
                                    } else {
                                        ui.label(RichText::new("○ MISS").strong().color(warn_col));
                                    }
                                    ui.label(RichText::new(&item.name).strong());
                                    if let Some(ver) = &item.version {
                                        ui.label(RichText::new(ver).monospace().small().color(muted));
                                    } else {
                                        let hint = match lang {
                                            UiLanguage::English => &item.install_hint_en,
                                            UiLanguage::Turkish => &item.install_hint_tr,
                                        };
                                        ui.label(RichText::new(hint).small().color(muted));
                                    }
                                    ui.end_row();
                                }
                            });
                    }
                });
        });

    state.open = keep_open;
    action
}

#[derive(Debug, Default)]
pub struct AuditModalState {
    pub open: bool,
    pub form_name: String,
    pub issues: Vec<DesignAuditIssue>,
}

/// Renders the static Form Design Audit dialog. Returns `Some(widget_id)` if the user clicks
/// an issue to select that widget on the Designer canvas.
pub fn render_audit_modal(
    ctx: &egui::Context,
    state: &mut AuditModalState,
    lang: UiLanguage,
    palette: &ThemePalette,
) -> Option<String> {
    if !state.open {
        return None;
    }
    let mut select_widget = None;
    let mut keep_open = state.open;
    let err_col = Color32::from_rgb(
        palette.error_color[0],
        palette.error_color[1],
        palette.error_color[2],
    );
    let warn_col = Color32::from_rgb(
        palette.warning_color[0],
        palette.warning_color[1],
        palette.warning_color[2],
    );
    let ok_col = Color32::from_rgb(
        palette.success_color[0],
        palette.success_color[1],
        palette.success_color[2],
    );

    egui::Window::new(format!(
        "{} — {}",
        lang.t("Form Design Audit", "Form Tasarım Denetimi"),
        state.form_name
    ))
    .open(&mut keep_open)
    .collapsible(false)
    .resizable(true)
    .default_width(540.0)
    .anchor(egui::Align2::CENTER_CENTER, egui::vec2(0.0, 0.0))
    .show(ctx, |ui| {
        if state.issues.is_empty() {
            ui.label(
                RichText::new(lang.t(
                    "All checks passed! Zero schema, accessibility, or routing issues found.",
                    "Tüm kontroller geçti! Hiçbir şema, erişilebilirlik veya yönlendirme sorunu bulunmadı.",
                ))
                .strong()
                .color(ok_col),
            );
            return;
        }
        ScrollArea::vertical()
            .id_salt("design_audit_scroll")
            .max_height(320.0)
            .show(ui, |ui| {
                for issue in &state.issues {
                    let (badge, col) = match issue.severity {
                        DesignAuditSeverity::Error => ("ERR", err_col),
                        DesignAuditSeverity::Warning => ("WRN", warn_col),
                    };
                    ui.horizontal(|ui| {
                        ui.label(RichText::new(format!("[{badge} {}]", issue.code)).monospace().strong().color(col));
                        if ui
                            .button(RichText::new(&issue.widget_id).monospace().small())
                            .clicked()
                        {
                            select_widget = Some(issue.widget_id.clone());
                        }
                        ui.label(&issue.message);
                    });
                }
            });
    });

    state.open = keep_open;
    select_widget
}

#[derive(Debug, Default)]
pub struct AiCodeModalState {
    pub open: bool,
    pub busy: bool,
    pub title: String,
    pub result_text: String,
}

/// Renders the AI Code Assistant response modal. Returns `Some(code_to_insert)` if the user clicks
/// "Insert at Cursor".
pub fn render_ai_code_modal(
    ctx: &egui::Context,
    state: &mut AiCodeModalState,
    lang: UiLanguage,
) -> Option<String> {
    if !state.open {
        return None;
    }
    let mut insert_text = None;
    let mut keep_open = state.open;

    egui::Window::new(if state.title.is_empty() {
        lang.t("AI Code Assistant", "AI Kod Asistanı").to_string()
    } else {
        state.title.clone()
    })
    .open(&mut keep_open)
    .collapsible(false)
    .resizable(true)
    .default_width(580.0)
    .anchor(egui::Align2::CENTER_CENTER, egui::vec2(0.0, 0.0))
    .show(ctx, |ui| {
        if state.busy {
            ui.horizontal(|ui| {
                ui.spinner();
                ui.label(lang.t("Generating suggestion...", "Öneri oluşturuluyor..."));
            });
            return;
        }
        ScrollArea::vertical()
            .id_salt("ai_code_assist_scroll")
            .max_height(320.0)
            .show(ui, |ui| {
                ui.add(
                    egui::TextEdit::multiline(&mut state.result_text)
                        .code_editor()
                        .desired_rows(14)
                        .desired_width(f32::INFINITY),
                );
            });
        ui.add_space(6.0);
        ui.horizontal(|ui| {
            if ui
                .button(lang.t("Insert into Active Editor", "Aktif Editöre Ekle"))
                .clicked()
            {
                insert_text = Some(state.result_text.clone());
            }
            if ui.button(lang.t("Copy", "Kopyala")).clicked() {
                ui.ctx().copy_text(state.result_text.clone());
            }
        });
    });

    if insert_text.is_some() {
        keep_open = false;
    }
    state.open = keep_open;
    insert_text
}

/// Builds a clean Conventional Commit message offline from the current Git status.
pub fn generate_offline_commit_message(status: &GitStatus) -> String {
    let mut paths: Vec<&str> = status.staged.iter().map(|e| e.path.as_str()).collect();
    if paths.is_empty() {
        paths.extend(status.unstaged.iter().map(|e| e.path.as_str()));
        paths.extend(status.untracked.iter().map(|e| e.path.as_str()));
    }
    if paths.is_empty() {
        return "chore: update workspace".to_string();
    }
    let has_design = paths.iter().any(|p| p.ends_with(".uidesign.json"));
    let has_docs = paths
        .iter()
        .all(|p| p.ends_with(".md") || p.starts_with("docs/"));
    let has_tests = paths.iter().any(|p| p.contains("test"));
    let prefix = if has_docs {
        "docs"
    } else if has_design {
        "feat(ui)"
    } else if has_tests {
        "test"
    } else {
        "feat"
    };
    let preview: Vec<&str> = paths
        .iter()
        .take(3)
        .map(|p| p.rsplit(['/', '\\']).next().unwrap_or(p))
        .collect();
    let suffix = if paths.len() > 3 {
        format!(" (+{} more)", paths.len() - 3)
    } else {
        String::new()
    };
    format!("{prefix}: update {}{suffix}", preview.join(", "))
}

/// Extracts a clickable `(PathBuf, 1-based line)` diagnostic location from a compiler/test
/// output line (supports Rust `path:line:col`, C/C++/Dart/TS `path:line:col`, C# `path(line,col)`,
/// and Python `File "path", line N`).
pub fn parse_clickable_output_link(line: &str, workspace_root: &Path) -> Option<(PathBuf, u32)> {
    let trimmed = line.trim();
    // 1. Python traceback: File "main.py", line 42
    if let Some(after_file) = trimmed.strip_prefix("File \"") {
        if let Some((path_part, rest)) = after_file.split_once("\", line ") {
            let line_str: String = rest.chars().take_while(|c| c.is_ascii_digit()).collect();
            if let Ok(line_no) = line_str.parse::<u32>() {
                return resolve_existing_or_workspace_path(path_part, workspace_root)
                    .map(|p| (p, line_no.max(1)));
            }
        }
    }

    // 2. Rust arrow `--> src/main.rs:42:10` or generic token containing `:line` or `(line,col)`
    for raw_tok in trimmed.split_whitespace() {
        let tok = raw_tok.trim_matches(|c: char| matches!(c, '(' | ')' | '[' | ']' | ',' | ';'));
        // C# / MSBuild: MainForm.cs(24,8):
        if let Some((file_part, paren_rest)) = tok.split_once('(') {
            let digits: String = paren_rest
                .chars()
                .take_while(|c| c.is_ascii_digit())
                .collect();
            if !digits.is_empty() && looks_like_source_file(file_part) {
                if let Ok(line_no) = digits.parse::<u32>() {
                    if let Some(p) = resolve_existing_or_workspace_path(file_part, workspace_root) {
                        return Some((p, line_no.max(1)));
                    }
                }
            }
        }
        // Rust / C++ / Dart / TS: crates/foo/src/lib.rs:42:10 or C:\dir\file.rs:12:5
        if let Some((file_part, line_no)) = split_path_and_line(tok) {
            if looks_like_source_file(file_part) {
                if let Some(p) = resolve_existing_or_workspace_path(file_part, workspace_root) {
                    return Some((p, line_no.max(1)));
                }
            }
        }
    }
    None
}

fn split_path_and_line(tok: &str) -> Option<(&str, u32)> {
    // Handle Windows drive letter prefix like `C:\...` by searching colons after index 2.
    let search_start =
        if tok.len() >= 2 && tok.as_bytes()[0].is_ascii_alphabetic() && tok.as_bytes()[1] == b':' {
            2
        } else {
            0
        };
    let rel_colon = tok[search_start..].find(':')?;
    let colon_idx = search_start + rel_colon;
    let file_part = &tok[..colon_idx];
    let after = &tok[colon_idx + 1..];
    let digits: String = after.chars().take_while(|c| c.is_ascii_digit()).collect();
    if digits.is_empty() {
        return None;
    }
    let line_no = digits.parse::<u32>().ok()?;
    Some((file_part, line_no))
}

fn looks_like_source_file(s: &str) -> bool {
    let lower = s.to_ascii_lowercase();
    [
        ".rs", ".cs", ".cpp", ".hpp", ".c", ".h", ".py", ".ts", ".tsx", ".js", ".jsx", ".dart",
        ".slint", ".html", ".css", ".json", ".toml", ".vue",
    ]
    .iter()
    .any(|ext| lower.ends_with(ext))
}

fn resolve_existing_or_workspace_path(raw: &str, workspace_root: &Path) -> Option<PathBuf> {
    let p = PathBuf::from(raw);
    if p.is_absolute() {
        Some(p)
    } else {
        Some(workspace_root.join(p))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_rust_csharp_cpp_and_python_output_links() {
        let root = PathBuf::from("/workspace");
        let rust = parse_clickable_output_link("   --> crates/ide-ui/src/app.rs:142:9", &root)
            .expect("rust link");
        assert_eq!(rust.1, 142);
        assert!(rust.0.ends_with("crates/ide-ui/src/app.rs"));

        let cs = parse_clickable_output_link("MainForm.cs(28,12): error CS0103", &root)
            .expect("cs link");
        assert_eq!(cs.1, 28);
        assert!(cs.0.ends_with("MainForm.cs"));

        let py = parse_clickable_output_link("  File \"src/main.py\", line 19, in <module>", &root)
            .expect("py link");
        assert_eq!(py.1, 19);
        assert!(py.0.ends_with("src/main.py"));

        let win =
            parse_clickable_output_link(r"error: C:\src\main.rs:55:12 something broke", &root)
                .expect("win link");
        assert_eq!(win.1, 55);
        assert!(win.0.to_string_lossy().ends_with(r"C:\src\main.rs"));

        assert!(parse_clickable_output_link("Compiling ide-ui v1.5.0", &root).is_none());
    }

    #[test]
    fn generates_offline_commit_messages_by_change_category() {
        use ide_git::{GitFileEntry, GitFileStatus};

        assert_eq!(
            generate_offline_commit_message(&GitStatus::default()),
            "chore: update workspace"
        );

        let docs_only = GitStatus {
            staged: vec![GitFileEntry {
                path: "README.md".into(),
                status: GitFileStatus::Modified,
                staged: true,
            }],
            ..Default::default()
        };
        assert_eq!(
            generate_offline_commit_message(&docs_only),
            "docs: update README.md"
        );

        let ui_change = GitStatus {
            unstaged: vec![
                GitFileEntry {
                    path: "forms/Login.uidesign.json".into(),
                    status: GitFileStatus::Modified,
                    staged: false,
                },
                GitFileEntry {
                    path: "src/login.rs".into(),
                    status: GitFileStatus::Modified,
                    staged: false,
                },
            ],
            ..Default::default()
        };
        assert_eq!(
            generate_offline_commit_message(&ui_change),
            "feat(ui): update Login.uidesign.json, login.rs"
        );

        let many_tests = GitStatus {
            staged: (1..=5)
                .map(|i| GitFileEntry {
                    path: format!("tests/case_{i}_test.rs"),
                    status: GitFileStatus::Added,
                    staged: true,
                })
                .collect(),
            ..Default::default()
        };
        let msg = generate_offline_commit_message(&many_tests);
        assert!(msg.starts_with("test: update "));
        assert!(msg.ends_with("(+2 more)"));
    }
}
