//! `formix-cli` — Headless CLI for CI/CD pipelines and external editors.
//!
//! Subcommands:
//! - `generate <form.uidesign.json> --target <id> [--out <dir>] [--plugins <dir>]`
//! - `validate <form.uidesign.json> [--json]`
//! - `export <form.uidesign.json> --format svg|md [--out <file>]`
//! - `import <file.html|file.ui|file.axaml> [--name <FormName>] [--out <file.uidesign.json>]`
//! - `targets [--plugins <dir>]`
//! - `doctor [--json]`

use anyhow::{bail, Context, Result};
use ide_codegen::{discover_cli_plugins, write_generated_files, CodegenRegistry};
use ide_core::{run_toolchain_doctor, CURRENT_VERSION};
use ide_designer::{
    export_design_to_markdown, export_design_to_svg, import_ui_auto, DesignAuditSeverity,
    FormDesign,
};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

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
        "targets" => cmd_targets(&args[1..]),
        "doctor" => cmd_doctor(&args[1..]),
        "validate" => cmd_validate(&args[1..]),
        "generate" => cmd_generate(&args[1..]),
        "export" => cmd_export(&args[1..]),
        "import" => cmd_import(&args[1..]),
        other => bail!("unknown command '{other}'. Run `formix-cli --help` for usage."),
    }
}

fn usage_text() -> String {
    format!(
        "formix-cli {CURRENT_VERSION} — Headless Formix Codegen, Validation & Doctor CLI\n\n\
USAGE:\n\
  formix-cli generate <form.uidesign.json> --target <target_id> [--out <dir>] [--plugins <dir>]\n\
  formix-cli validate <form.uidesign.json> [--json]\n\
  formix-cli export <form.uidesign.json> --format <svg|md> [--out <file>]\n\
  formix-cli import <input.html|.ui|.axaml> [--name <FormName>] [--out <form.uidesign.json>]\n\
  formix-cli targets [--plugins <dir>]\n\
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

fn cmd_targets(args: &[String]) -> Result<String> {
    let plugins = find_flag_value(args, "--plugins").map(PathBuf::from);
    let reg = load_registry(plugins.as_deref());
    let mut lines = Vec::new();
    for (id, name) in reg.available_targets() {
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
    let Some(file) = args.first() else {
        bail!("missing <form.uidesign.json> argument");
    };
    let form = load_form(Path::new(file))?;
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
    let Some(file) = args.first() else {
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

    let form_path = Path::new(file);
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
    let Some(file) = args.first() else {
        bail!("missing <form.uidesign.json> argument");
    };
    let format = find_flag_value(args, "--format").unwrap_or_else(|| "svg".to_string());
    let form = load_form(Path::new(file))?;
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
    let Some(file) = args.first() else {
        bail!("missing <input_file> argument");
    };
    let raw =
        fs::read_to_string(file).with_context(|| format!("failed to read input file '{file}'"))?;
    let name = find_flag_value(args, "--name").unwrap_or_else(|| {
        Path::new(file)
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
}
