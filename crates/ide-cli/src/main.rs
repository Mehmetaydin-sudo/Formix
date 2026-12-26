//! `formix-cli` — Headless CLI for CI/CD pipelines and external editors.
//!
//! Subcommands:
//! - `init <ProjectName> --template <target_id> [--out <parent_dir>]`
//! - `generate <form.uidesign.json> --target <id> [--out <dir>] [--plugins <dir>]`
//! - `watch <dir-or-form> --target <id> [--out <dir>] [--plugins <dir>] [--interval-ms <ms>] [--once]`
//! - `sync <view.html|view.tsx|view.svelte|form.slint> --form <form.uidesign.json> [--out <out.uidesign.json>]`
//! - `diff <old.uidesign.json> <new.uidesign.json> [--json]`
//! - `graph <dir> [--json]`
//! - `validate <form.uidesign.json> [--json]`
//! - `export <form.uidesign.json> --format svg|md [--out <file>]`
//! - `import <file.html|file.ui|file.axaml> [--name <FormName>] [--out <file.uidesign.json>]`
//! - `tokens <tokens.css|tokens.json> --form <form.uidesign.json> [--out <out.uidesign.json>]`
//! - `targets [--plugins <dir>] [--json]`
//! - `doctor [--json]`

use anyhow::{bail, Context, Result};
use ide_codegen::{
    create_project_from_template, discover_cli_plugins, write_generated_files, CodegenRegistry,
    ProjectTemplateKind,
};
use ide_core::{run_toolchain_doctor, CURRENT_VERSION};
use ide_designer::{
    build_navigation_graph, diff_form_designs, export_design_to_markdown, export_design_to_svg,
    import_tokens_auto, import_ui_auto, sync_code_to_design, DesignAuditSeverity, FormDesign,
};
use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::time::{Duration, SystemTime};

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match run_cli(&args) {
        Ok(output) => {
            if !output.is_empty() {
                println!("{output}");
            }
            ExitCode::SUCCESS
        }
        Err(err) => {
            eprintln!("error: {err}");
            ExitCode::FAILURE
        }
    }
}

pub fn run_cli(args: &[String]) -> Result<String> {
    let Some(cmd) = args.first().map(String::as_str) else {
        return Ok(usage_text());
    };
    match cmd {
        "-h" | "--help" | "help" => Ok(usage_text()),
        "-V" | "--version" | "version" => Ok(format!("formix-cli {CURRENT_VERSION}")),
        "init" => cmd_init(&args[1..]),
        "targets" => cmd_targets(&args[1..]),
        "doctor" => cmd_doctor(&args[1..]),
        "validate" => cmd_validate(&args[1..]),
        "generate" => cmd_generate(&args[1..]),
        "watch" => cmd_watch(&args[1..]),
        "sync" => cmd_sync(&args[1..]),
        "diff" => cmd_diff(&args[1..]),
        "graph" => cmd_graph(&args[1..]),
        "export" => cmd_export(&args[1..]),
        "import" => cmd_import(&args[1..]),
        "tokens" => cmd_tokens(&args[1..]),
        other => bail!("unknown command '{other}'. Run `formix-cli --help` for usage."),
    }
}

fn usage_text() -> String {
    format!(
        "formix-cli {CURRENT_VERSION} — Headless Formix Codegen, Validation & Doctor CLI\n\n\
USAGE:\n\
  formix-cli init <ProjectName> --template <target_id> [--out <parent_dir>]\n\
  formix-cli generate <form.uidesign.json> --target <target_id> [--out <dir>] [--plugins <dir>]\n\
  formix-cli watch <dir-or-form> --target <target_id> [--out <dir>] [--plugins <dir>] [--interval-ms <ms>] [--once]\n\
  formix-cli sync <view.html|.tsx|.svelte|.slint> --form <form.uidesign.json> [--out <out.uidesign.json>]\n\
  formix-cli diff <old.uidesign.json> <new.uidesign.json> [--json]\n\
  formix-cli graph <dir> [--json]\n\
  formix-cli validate <form.uidesign.json> [--json]\n\
  formix-cli export <form.uidesign.json> --format <svg|md> [--out <file>]\n\
  formix-cli import <input.html|.ui|.axaml> [--name <FormName>] [--out <form.uidesign.json>]\n\
  formix-cli tokens <tokens.css|tokens.json> --form <form.uidesign.json> [--out <out.uidesign.json>]\n\
  formix-cli targets [--plugins <dir>] [--json]\n\
  formix-cli doctor [--json]\n"
    )
}

fn find_flag_value(args: &[String], flag: &str) -> Option<String> {
    let mut i = 0;
    while i < args.len() {
        if args[i] == flag {
            return args.get(i + 1).cloned();
        }
        if let Some(rest) = args[i].strip_prefix(&format!("{flag}=")) {
            return Some(rest.to_string());
        }
        i += 1;
    }
    None
}

fn has_flag(args: &[String], flag: &str) -> bool {
    args.iter().any(|a| a == flag)
}

/// Returns the first positional argument, skipping known flags (and values of `value_flags`).
fn find_positional_arg(args: &[String], value_flags: &[&str]) -> Option<String> {
    let mut i = 0;
    while i < args.len() {
        let arg = args[i].as_str();
        if value_flags.contains(&arg) {
            i += 2;
            continue;
        }
        if arg.starts_with("--") {
            i += 1;
            continue;
        }
        return Some(args[i].clone());
    }
    None
}

fn load_registry(plugins_dir: Option<&Path>) -> CodegenRegistry {
    let mut reg = CodegenRegistry::with_builtin_generators();
    if let Some(dir) = plugins_dir {
        for plugin in discover_cli_plugins(dir) {
            reg.register(Box::new(plugin));
        }
    }
    reg
}

fn load_form(path: &Path) -> Result<FormDesign> {
    let raw = fs::read_to_string(path)
        .with_context(|| format!("failed to read form file '{}'", path.display()))?;
    FormDesign::from_json(&raw)
        .with_context(|| format!("failed to parse .uidesign.json '{}'", path.display()))
}

fn find_positional_args(args: &[String], value_flags: &[&str]) -> Vec<String> {
    let mut out = Vec::new();
    let mut i = 0;
    while i < args.len() {
        let arg = args[i].as_str();
        if value_flags.contains(&arg) {
            i += 2;
            continue;
        }
        if arg.starts_with("--") {
            i += 1;
            continue;
        }
        out.push(args[i].clone());
        i += 1;
    }
    out
}

fn cmd_init(args: &[String]) -> Result<String> {
    let Some(name) = find_positional_arg(args, &["--template", "--out"]) else {
        bail!("missing <ProjectName> argument");
    };
    let tpl_id = find_flag_value(args, "--template").unwrap_or_else(|| "rust_egui".to_string());
    let tpl = ProjectTemplateKind::ALL
        .into_iter()
        .find(|k| k.codegen_target_id().eq_ignore_ascii_case(tpl_id.trim()))
        .ok_or_else(|| {
            let valid: Vec<&str> = ProjectTemplateKind::ALL
                .iter()
                .map(|k| k.codegen_target_id())
                .collect();
            anyhow::anyhow!(
                "unknown template '{tpl_id}'. Available templates: {}",
                valid.join(", ")
            )
        })?;
    let parent = find_flag_value(args, "--out")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("."));
    let created = create_project_from_template(&parent, &name, tpl)?;
    Ok(format!(
        "Scaffolded '{}' ({}) -> {}\n  design: {}",
        created.project_name,
        created.codegen_target,
        created.project_dir.display(),
        created.design_file.display()
    ))
}

fn cmd_diff(args: &[String]) -> Result<String> {
    let pos = find_positional_args(args, &[]);
    if pos.len() < 2 {
        bail!("usage: formix-cli diff <old.uidesign.json> <new.uidesign.json> [--json]");
    }
    let old = load_form(Path::new(&pos[0]))?;
    let new = load_form(Path::new(&pos[1]))?;
    let report = diff_form_designs(&old, &new);
    if has_flag(args, "--json") {
        return Ok(serde_json::to_string_pretty(&report)?);
    }
    Ok(report.format_text())
}

fn cmd_graph(args: &[String]) -> Result<String> {
    let root = find_positional_arg(args, &[])
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("."));
    let mut paths = Vec::new();
    collect_uidesign_files(&root, &mut paths);
    paths.sort();
    let mut loaded = Vec::new();
    for p in paths {
        if let Ok(form) = load_form(&p) {
            loaded.push((p, form));
        }
    }
    let graph = build_navigation_graph(&loaded);
    if has_flag(args, "--json") {
        return Ok(serde_json::to_string_pretty(&graph)?);
    }
    Ok(graph.format_text())
}

fn cmd_targets(args: &[String]) -> Result<String> {
    let plugins = find_flag_value(args, "--plugins").map(PathBuf::from);
    let reg = load_registry(plugins.as_deref());
    let targets = reg.available_targets();
    if has_flag(args, "--json") {
        let items: Vec<serde_json::Value> = targets
            .into_iter()
            .map(|(id, name)| serde_json::json!({ "id": id, "name": name }))
            .collect();
        return Ok(serde_json::to_string_pretty(&items)?);
    }
    let mut lines = Vec::new();
    for (id, name) in targets {
        lines.push(format!("{id}\t{name}"));
    }
    Ok(lines.join("\n"))
}

fn cmd_doctor(args: &[String]) -> Result<String> {
    let checks = run_toolchain_doctor();
    if has_flag(args, "--json") {
        return Ok(serde_json::to_string_pretty(&checks)?);
    }
    let mut out = String::new();
    let installed_count = checks.iter().filter(|c| c.installed).count();
    out.push_str(&format!(
        "Formix Toolchain Doctor ({installed_count}/{} detected)\n",
        checks.len()
    ));
    for c in &checks {
        let icon = if c.installed { "[OK]  " } else { "[MISS]" };
        let detail = c.version.as_deref().unwrap_or(c.install_hint_en.as_str());
        out.push_str(&format!("  {icon} {:<30} {detail}\n", c.name));
    }
    Ok(out.trim_end().to_string())
}

fn cmd_validate(args: &[String]) -> Result<String> {
    let Some(file) = find_positional_arg(args, &[]) else {
        bail!("missing <form.uidesign.json> argument");
    };
    let form = load_form(Path::new(&file))?;
    let issues = form.audit_design();
    let error_count = issues
        .iter()
        .filter(|i| i.severity == DesignAuditSeverity::Error)
        .count();

    if has_flag(args, "--json") {
        let json = serde_json::to_string_pretty(&issues)?;
        if error_count > 0 {
            bail!("{json}");
        }
        return Ok(json);
    }

    if issues.is_empty() {
        return Ok(format!(
            "OK: '{}' passed schema & design audit with 0 issues.",
            form.name
        ));
    }

    let mut report = String::new();
    for issue in &issues {
        let sev = match issue.severity {
            DesignAuditSeverity::Error => "ERROR",
            DesignAuditSeverity::Warning => "WARN ",
        };
        report.push_str(&format!(
            "[{sev}] {} ({}): {}\n",
            issue.code, issue.widget_id, issue.message
        ));
    }
    if error_count > 0 {
        bail!("{}validation failed with {error_count} error(s).", report);
    }
    Ok(report.trim_end().to_string())
}

fn cmd_generate(args: &[String]) -> Result<String> {
    let Some(file) = find_positional_arg(args, &["--target", "--out", "--plugins"]) else {
        bail!("missing <form.uidesign.json> argument");
    };
    let target = find_flag_value(args, "--target")
        .ok_or_else(|| anyhow::anyhow!("missing required `--target <target_id>` option"))?;
    let out_dir = find_flag_value(args, "--out")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("."));
    let plugins_dir = find_flag_value(args, "--plugins")
        .map(PathBuf::from)
        .or_else(|| {
            let local = PathBuf::from("plugins");
            local.is_dir().then_some(local)
        });

    let form_path = Path::new(&file);
    let form = load_form(form_path)?;
    let form_name = if form.name.trim().is_empty() {
        form_path
            .file_stem()
            .and_then(|s| s.to_str())
            .unwrap_or("MainForm")
            .trim_end_matches(".uidesign")
            .to_string()
    } else {
        form.name.clone()
    };

    let reg = load_registry(plugins_dir.as_deref());
    let generated = reg
        .generate(&target, &form, &form_name)
        .with_context(|| format!("codegen failed for target '{target}'"))?;
    let report = write_generated_files(&out_dir, &generated)?;
    Ok(format!(
        "Generated ({target}):\n  designer: {}\n  user stub: {} ({})",
        report.designer_path.display(),
        report.user_stub_path.display(),
        if report.user_stub_created {
            "created"
        } else {
            "preserved"
        }
    ))
}

fn cmd_export(args: &[String]) -> Result<String> {
    let Some(file) = find_positional_arg(args, &["--format", "--out"]) else {
        bail!("missing <form.uidesign.json> argument");
    };
    let format = find_flag_value(args, "--format").unwrap_or_else(|| "svg".to_string());
    let form = load_form(Path::new(&file))?;
    let content = match format.to_ascii_lowercase().as_str() {
        "svg" => export_design_to_svg(&form),
        "md" | "markdown" => export_design_to_markdown(&form),
        other => bail!("unsupported export format '{other}' (expected 'svg' or 'md')"),
    };
    if let Some(out_path) = find_flag_value(args, "--out") {
        let p = PathBuf::from(out_path);
        if let Some(parent) = p.parent() {
            if !parent.as_os_str().is_empty() {
                fs::create_dir_all(parent)?;
            }
        }
        fs::write(&p, &content)?;
        Ok(format!("Exported {format} to {}", p.display()))
    } else {
        Ok(content)
    }
}

fn cmd_import(args: &[String]) -> Result<String> {
    let Some(file) = find_positional_arg(args, &["--name", "--out"]) else {
        bail!("missing <input_file> argument");
    };
    let raw =
        fs::read_to_string(&file).with_context(|| format!("failed to read input file '{file}'"))?;
    let name = find_flag_value(args, "--name").unwrap_or_else(|| {
        Path::new(&file)
            .file_stem()
            .and_then(|s| s.to_str())
            .unwrap_or("ImportedForm")
            .to_string()
    });
    let (form, detected) = import_ui_auto(&raw, &name);
    let json = form.to_json_pretty()?;
    if let Some(out_path) = find_flag_value(args, "--out") {
        let p = PathBuf::from(out_path);
        if let Some(parent) = p.parent() {
            if !parent.as_os_str().is_empty() {
                fs::create_dir_all(parent)?;
            }
        }
        fs::write(&p, &json)?;
        Ok(format!(
            "Imported {detected} ({} widgets) -> {}",
            form.root.children.len(),
            p.display()
        ))
    } else {
        Ok(json)
    }
}

fn cmd_tokens(args: &[String]) -> Result<String> {
    let Some(token_file) = find_positional_arg(args, &["--form", "--out"]) else {
        bail!("missing <tokens.css|tokens.json> argument");
    };
    let form_file = find_flag_value(args, "--form")
        .ok_or_else(|| anyhow::anyhow!("missing required `--form <form.uidesign.json>` option"))?;
    let raw_tokens = fs::read_to_string(&token_file)
        .with_context(|| format!("failed to read token file '{token_file}'"))?;
    let mut form = load_form(Path::new(&form_file))?;
    let (updated_tokens, detected, count) = import_tokens_auto(&raw_tokens, &form.tokens)?;
    form.tokens = updated_tokens;
    let out_path = find_flag_value(args, "--out")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(&form_file));
    if let Some(parent) = out_path.parent() {
        if !parent.as_os_str().is_empty() {
            fs::create_dir_all(parent)?;
        }
    }
    fs::write(&out_path, form.to_json_pretty()?)?;
    Ok(format!(
        "Applied {count} token(s) from {detected} -> {}",
        out_path.display()
    ))
}

fn cmd_sync(args: &[String]) -> Result<String> {
    let Some(code_file) = find_positional_arg(args, &["--form", "--out"]) else {
        bail!("missing <view.html|.tsx|.svelte|.slint> argument");
    };
    let form_file = find_flag_value(args, "--form")
        .ok_or_else(|| anyhow::anyhow!("missing required `--form <form.uidesign.json>` option"))?;
    let code = fs::read_to_string(&code_file)
        .with_context(|| format!("failed to read source file '{code_file}'"))?;
    let mut form = load_form(Path::new(&form_file))?;
    let report = sync_code_to_design(&code, &mut form);
    let out_path = find_flag_value(args, "--out")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(&form_file));
    if let Some(parent) = out_path.parent() {
        if !parent.as_os_str().is_empty() {
            fs::create_dir_all(parent)?;
        }
    }
    fs::write(&out_path, form.to_json_pretty()?)?;
    Ok(format!(
        "Synced {} field(s) across {} widget(s) -> {}",
        report.updated_fields,
        report.updated_widgets.len(),
        out_path.display()
    ))
}

fn cmd_watch(args: &[String]) -> Result<String> {
    let watch_root =
        find_positional_arg(args, &["--target", "--out", "--plugins", "--interval-ms"])
            .map(PathBuf::from)
            .unwrap_or_else(|| PathBuf::from("."));
    let target = find_flag_value(args, "--target")
        .ok_or_else(|| anyhow::anyhow!("missing required `--target <target_id>` option"))?;
    let out_dir = find_flag_value(args, "--out")
        .map(PathBuf::from)
        .unwrap_or_else(|| {
            if watch_root.is_dir() {
                watch_root.clone()
            } else {
                watch_root
                    .parent()
                    .map(Path::to_path_buf)
                    .unwrap_or_else(|| PathBuf::from("."))
            }
        });
    let plugins_dir = find_flag_value(args, "--plugins")
        .map(PathBuf::from)
        .or_else(|| {
            let local = PathBuf::from("plugins");
            local.is_dir().then_some(local)
        });
    let interval_ms: u64 = find_flag_value(args, "--interval-ms")
        .and_then(|v| v.parse::<u64>().ok())
        .unwrap_or(500)
        .clamp(100, 10_000);
    let once = has_flag(args, "--once");

    let reg = load_registry(plugins_dir.as_deref());
    let mut stamps: HashMap<PathBuf, (SystemTime, u64)> = HashMap::new();

    if once {
        let count = run_watch_cycle(&watch_root, &target, &out_dir, &reg, &mut stamps)?;
        return Ok(format!(
            "Watch (--once): generated {count} form(s) for '{target}' -> {}",
            out_dir.display()
        ));
    }

    println!(
        "Watching '{}' for .uidesign.json changes (target: {target}, interval: {interval_ms}ms). Press Ctrl+C to stop.",
        watch_root.display()
    );
    loop {
        if let Err(err) = run_watch_cycle(&watch_root, &target, &out_dir, &reg, &mut stamps) {
            eprintln!("watch error: {err}");
        }
        std::thread::sleep(Duration::from_millis(interval_ms));
    }
}

fn run_watch_cycle(
    watch_root: &Path,
    target: &str,
    out_dir: &Path,
    reg: &CodegenRegistry,
    stamps: &mut HashMap<PathBuf, (SystemTime, u64)>,
) -> Result<usize> {
    let mut forms = Vec::new();
    collect_uidesign_files(watch_root, &mut forms);
    let mut generated_count = 0usize;

    for form_path in forms {
        let Ok(meta) = fs::metadata(&form_path) else {
            continue;
        };
        let stamp = (
            meta.modified().unwrap_or(SystemTime::UNIX_EPOCH),
            meta.len(),
        );
        if stamps.get(&form_path) == Some(&stamp) {
            continue;
        }
        let form = load_form(&form_path)?;
        let form_name = if form.name.trim().is_empty() {
            form_path
                .file_stem()
                .and_then(|s| s.to_str())
                .unwrap_or("MainForm")
                .trim_end_matches(".uidesign")
                .to_string()
        } else {
            form.name.clone()
        };
        let generated = reg
            .generate(target, &form, &form_name)
            .with_context(|| format!("codegen failed for '{}' ({target})", form_path.display()))?;
        let report = write_generated_files(out_dir, &generated)?;
        println!(
            "[watch] {} -> {}",
            form_path.display(),
            report.designer_path.display()
        );
        stamps.insert(form_path, stamp);
        generated_count += 1;
    }

    Ok(generated_count)
}

fn collect_uidesign_files(root: &Path, out: &mut Vec<PathBuf>) {
    if root.is_file() {
        if root
            .file_name()
            .and_then(|s| s.to_str())
            .is_some_and(|n| n.to_ascii_lowercase().ends_with(".uidesign.json"))
        {
            out.push(root.to_path_buf());
        }
        return;
    }
    let Ok(entries) = fs::read_dir(root) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        let name = entry.file_name().to_string_lossy().to_string();
        if path.is_dir() {
            if matches!(
                name.as_str(),
                ".git" | "target" | "node_modules" | "dist" | "build"
            ) {
                continue;
            }
            collect_uidesign_files(&path, out);
        } else if name.to_ascii_lowercase().ends_with(".uidesign.json") {
            out.push(path);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ide_designer::{build_form_template, FormTemplateKind};
    use std::time::{SystemTime, UNIX_EPOCH};

    #[test]
    fn cli_end_to_end_validate_generate_export_import_and_targets() {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0);
        let dir = std::env::temp_dir().join(format!("formix_cli_test_{nanos}"));
        fs::create_dir_all(&dir).expect("mkdir");

        let form = build_form_template(FormTemplateKind::LoginForm, "LoginForm");
        let form_path = dir.join("LoginForm.uidesign.json");
        fs::write(&form_path, form.to_json_pretty().expect("json")).expect("write form");

        // targets
        let targets_out = run_cli(&["targets".into()]).expect("targets");
        assert!(targets_out.contains("flutter_dart"));
        assert!(targets_out.contains("rust_egui"));

        // validate
        let val_out =
            run_cli(&["validate".into(), form_path.display().to_string()]).expect("validate");
        assert!(val_out.contains("LoginForm"));

        // generate
        let gen_dir = dir.join("out");
        let gen_out = run_cli(&[
            "generate".into(),
            form_path.display().to_string(),
            "--target".into(),
            "react_tailwind".into(),
            "--out".into(),
            gen_dir.display().to_string(),
        ])
        .expect("generate");
        assert!(gen_out.contains("react_tailwind"));
        assert!(gen_dir.join("src").join("LoginFormView.tsx").is_file());

        // export svg & md
        let svg_path = dir.join("login.svg");
        run_cli(&[
            "export".into(),
            form_path.display().to_string(),
            "--format".into(),
            "svg".into(),
            "--out".into(),
            svg_path.display().to_string(),
        ])
        .expect("export svg");
        assert!(fs::read_to_string(&svg_path)
            .expect("read svg")
            .starts_with("<svg "));

        // import html
        let html_path = dir.join("sample.html");
        fs::write(
            &html_path,
            "<title>Demo</title><input id=\"txt_a\" placeholder=\"Name\" /><button>Go</button>",
        )
        .expect("write html");
        let imported_path = dir.join("Imported.uidesign.json");
        let imp_out = run_cli(&[
            "import".into(),
            html_path.display().to_string(),
            "--out".into(),
            imported_path.display().to_string(),
        ])
        .expect("import");
        assert!(imp_out.contains("HTML"));
        assert!(imported_path.is_file());

        // doctor
        let doc_out = run_cli(&["doctor".into()]).expect("doctor");
        assert!(doc_out.contains("Rust / Cargo"));

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn cli_help_version_and_unknown_command_handling() {
        let empty = run_cli(&[]).expect("empty args shows usage");
        assert!(empty.contains("USAGE:"));
        let help = run_cli(&["--help".into()]).expect("--help");
        assert!(help.contains("formix-cli"));
        let ver = run_cli(&["--version".into()]).expect("--version");
        assert!(ver.contains(CURRENT_VERSION));
        let err = run_cli(&["nonexistent-cmd".into()]).expect_err("unknown cmd must fail");
        assert!(err.to_string().contains("unknown command"));
    }

    #[test]
    fn cli_supports_flags_before_positional_and_json_targets() {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0);
        let dir = std::env::temp_dir().join(format!("formix_cli_flags_{nanos}"));
        fs::create_dir_all(&dir).expect("mkdir");

        // targets --json returns all 10 built-in targets as JSON array
        let targets_json = run_cli(&["targets".into(), "--json".into()]).expect("targets --json");
        let parsed: serde_json::Value = serde_json::from_str(&targets_json).expect("valid json");
        let arr = parsed.as_array().expect("json array");
        assert!(arr.len() >= 10);
        assert!(targets_json.contains("svelte_tailwind"));
        assert!(targets_json.contains("rust_iced"));

        // watch --once generates code for discovered .uidesign.json files
        let watch_out = dir.join("watch_out");
        let watch_msg = run_cli(&[
            "watch".into(),
            "--once".into(),
            "--target".into(),
            "rust_iced".into(),
            "--out".into(),
            watch_out.display().to_string(),
            dir.display().to_string(),
        ])
        .expect("watch --once");
        assert!(watch_msg.contains("rust_iced"));

        // sync pulls edited HTML labels back into .uidesign.json
        let sync_form_path = dir.join("SyncTarget.uidesign.json");
        let mut sync_form = FormDesign::new_empty("SyncTarget");
        let mut b =
            ide_designer::WidgetNode::new("btn_go", ide_designer::WidgetKind::Button, 12.0, 12.0);
        b.text = "Old".to_string();
        sync_form.root.children.push(b);
        fs::write(&sync_form_path, sync_form.to_json_pretty().expect("json"))
            .expect("write sync form");
        let edited_html = dir.join("edited.html");
        fs::write(&edited_html, "<button id=\"btn_go\">Launch Now</button>").expect("write html");
        let sync_msg = run_cli(&[
            "sync".into(),
            "--form".into(),
            sync_form_path.display().to_string(),
            edited_html.display().to_string(),
        ])
        .expect("sync");
        assert!(sync_msg.contains("1 field(s)"));
        let reloaded = FormDesign::from_json(&fs::read_to_string(&sync_form_path).expect("read"))
            .expect("parse");
        assert_eq!(reloaded.root.children[0].text, "Launch Now");

        // tokens subcommand applies CSS custom properties onto a form
        let css_path = dir.join("brand.css");
        fs::write(
            &css_path,
            ":root { --primary: #2563EB; --border-radius: 12px; }",
        )
        .expect("write css");
        let form = build_form_template(FormTemplateKind::LoginForm, "FlagOrderForm");
        let form_path = dir.join("FlagOrderForm.uidesign.json");
        fs::write(&form_path, form.to_json_pretty().expect("json")).expect("write");

        let themed_path = dir.join("ThemedForm.uidesign.json");
        let tok_out = run_cli(&[
            "tokens".into(),
            "--form".into(),
            form_path.display().to_string(),
            "--out".into(),
            themed_path.display().to_string(),
            css_path.display().to_string(),
        ])
        .expect("tokens css");
        assert!(tok_out.contains("CSS Variables"));
        let themed_loaded =
            FormDesign::from_json(&fs::read_to_string(&themed_path).expect("read themed"))
                .expect("parse themed");
        assert_eq!(themed_loaded.tokens.primary_color, [37, 99, 235]);
        assert!((themed_loaded.tokens.border_radius - 12.0).abs() < 0.01);

        // init scaffolds a project from CLI
        let init_out = dir.join("init_projects");
        let init_msg = run_cli(&[
            "init".into(),
            "CliDemoApp".into(),
            "--template".into(),
            "rust_iced".into(),
            "--out".into(),
            init_out.display().to_string(),
        ])
        .expect("init");
        assert!(init_msg.contains("rust_iced"));
        assert!(init_out.join("CliDemoApp/Cargo.toml").is_file());

        // diff compares two .uidesign.json files semantically
        let diff_out = run_cli(&[
            "diff".into(),
            form_path.display().to_string(),
            themed_path.display().to_string(),
        ])
        .expect("diff");
        assert!(diff_out.contains("DesignTokens updated"));

        // graph builds navigation graph across examples/analytics-dashboard
        let workspace_root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("..")
            .join("..");
        let graph_out = run_cli(&[
            "graph".into(),
            workspace_root
                .join("examples/analytics-dashboard")
                .display()
                .to_string(),
        ])
        .expect("graph");
        assert!(graph_out.contains("AnalyticsDashboardForm"));
        assert!(graph_out.contains("DashboardSettingsForm [OK]"));

        // validate --json <file> (flag before positional)
        let val_json = run_cli(&[
            "validate".into(),
            "--json".into(),
            form_path.display().to_string(),
        ])
        .expect("validate --json");
        let issues: serde_json::Value = serde_json::from_str(&val_json).expect("valid json");
        assert!(issues.as_array().expect("array").is_empty());

        // export --format md <file> (stdout, flag before positional)
        let md_out = run_cli(&[
            "export".into(),
            "--format".into(),
            "md".into(),
            form_path.display().to_string(),
        ])
        .expect("export md stdout");
        assert!(md_out.contains("FlagOrderForm"));

        // Unsupported export format returns error
        assert!(run_cli(&[
            "export".into(),
            "--format".into(),
            "pdf".into(),
            form_path.display().to_string(),
        ])
        .is_err());

        // generate --target rust_egui --out <dir> <file>
        let out_dir = dir.join("gen");
        let gen_out = run_cli(&[
            "generate".into(),
            "--target".into(),
            "rust_egui".into(),
            "--out".into(),
            out_dir.display().to_string(),
            form_path.display().to_string(),
        ])
        .expect("generate flag-first");
        assert!(gen_out.contains("rust_egui"));
        assert!(out_dir.join("src").join("flag_order_form_ui.rs").is_file());

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn cli_validate_fails_on_duplicate_ids_and_imports_qt_and_xaml() {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0);
        let dir = std::env::temp_dir().join(format!("formix_cli_val_imp_{nanos}"));
        fs::create_dir_all(&dir).expect("mkdir");

        // Duplicate widget ID must fail validate in both text and --json modes
        let mut bad = FormDesign::new_empty("BrokenForm");
        bad.root.children.push(ide_designer::WidgetNode::new(
            "dup_btn",
            ide_designer::WidgetKind::Button,
            10.0,
            10.0,
        ));
        bad.root.children.push(ide_designer::WidgetNode::new(
            "dup_btn",
            ide_designer::WidgetKind::Button,
            10.0,
            50.0,
        ));
        let bad_path = dir.join("BrokenForm.uidesign.json");
        fs::write(&bad_path, bad.to_json_pretty().expect("json")).expect("write bad");
        assert!(run_cli(&["validate".into(), bad_path.display().to_string()]).is_err());
        assert!(run_cli(&[
            "validate".into(),
            "--json".into(),
            bad_path.display().to_string()
        ])
        .is_err());

        // Import Qt Designer .ui XML to stdout
        let qt_path = dir.join("dialog.ui");
        fs::write(
            &qt_path,
            r#"<?xml version="1.0" encoding="UTF-8"?>
<ui version="4.0">
  <class>QtDialog</class>
  <widget class="QDialog" name="QtDialog">
    <widget class="QPushButton" name="btn_ok"><property name="text"><string>OK</string></property></widget>
  </widget>
</ui>"#,
        )
        .expect("write qt ui");
        let qt_json = run_cli(&[
            "import".into(),
            "--name".into(),
            "QtDialog".into(),
            qt_path.display().to_string(),
        ])
        .expect("import qt");
        assert!(qt_json.contains("QtDialog"));
        assert!(qt_json.contains("btn_ok"));

        // Import Avalonia XAML to file
        let xaml_path = dir.join("MainWindow.axaml");
        fs::write(
            &xaml_path,
            r#"<Window xmlns="https://github.com/avaloniaui" Title="HelloXAML">
  <StackPanel>
    <TextBox Name="txt_name" Watermark="Your name" />
    <Button Name="btn_save" Content="Save" />
  </StackPanel>
</Window>"#,
        )
        .expect("write xaml");
        let xaml_out = dir.join("XamlOut.uidesign.json");
        let xaml_msg = run_cli(&[
            "import".into(),
            xaml_path.display().to_string(),
            "--out".into(),
            xaml_out.display().to_string(),
        ])
        .expect("import xaml");
        assert!(xaml_msg.contains("XAML"));
        assert!(xaml_out.is_file());

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn workspace_examples_pass_cli_validation_with_zero_issues() {
        let workspace_root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("..")
            .join("..");
        let examples = [
            "examples/analytics-dashboard/MainForm.uidesign.json",
            "examples/analytics-dashboard/SettingsForm.uidesign.json",
            "examples/calculator/MainForm.uidesign.json",
            "examples/system-monitor/MainForm.uidesign.json",
            "examples/todo-manager/MainForm.uidesign.json",
        ];
        for rel in examples {
            let full = workspace_root.join(rel);
            let out = run_cli(&["validate".into(), full.display().to_string()])
                .unwrap_or_else(|e| panic!("example '{rel}' failed validation: {e}"));
            assert!(
                out.contains("0 issues"),
                "expected 0 issues for '{rel}', got: {out}"
            );
        }
    }
}
