#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod app;
mod app_theme;
mod app_v15;
mod app_v18;
mod panels;
mod updater;
mod worker;

use anyhow::{Context, Result};
use app::FormixApp;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use tokio::runtime::Builder as TokioRuntimeBuilder;
use tracing_subscriber::EnvFilter;

fn main() -> Result<()> {
    init_tracing();

    let workspace_root = std::env::args_os()
        .nth(1)
        .map(PathBuf::from)
        .unwrap_or_else(resolve_default_workspace_root);

    let profiles_dir = resolve_profiles_dir(&workspace_root);

    let runtime = Arc::new(
        TokioRuntimeBuilder::new_multi_thread()
            .enable_all()
            .thread_name("formix-worker")
            .build()
            .context("failed to initialize Tokio background runtime")?,
    );

    let app_icon = egui::IconData {
        rgba: include_bytes!("../assets/icon_64.rgba").to_vec(),
        width: 64,
        height: 64,
    };

    let native_options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title("Formix IDE")
            .with_icon(Arc::new(app_icon))
            .with_inner_size([1360.0, 840.0])
            .with_min_inner_size([920.0, 600.0]),
        ..Default::default()
    };

    let rt_for_ui = Arc::clone(&runtime);
    eframe::run_native(
        "Formix IDE",
        native_options,
        Box::new(move |cc| {
            Ok(Box::new(FormixApp::new(
                cc,
                rt_for_ui,
                workspace_root,
                profiles_dir,
            )))
        }),
    )
    .map_err(|err| anyhow::anyhow!("eframe failed to start: {err}"))?;

    Ok(())
}

fn init_tracing() {
    let filter = EnvFilter::try_from_default_env()
        .unwrap_or_else(|_| EnvFilter::new("info,wgpu=warn,eframe=warn,egui=warn"));
    let _ = tracing_subscriber::fmt().with_env_filter(filter).try_init();
}

/// If launched directly from `target/debug` or `target/release` (e.g. double-clicking `formix.exe`),
/// resolves the project root two directories up when `Cargo.toml` and `profiles/` exist there.
fn resolve_default_workspace_root() -> PathBuf {
    let cwd = std::env::current_dir().unwrap_or_else(|_| PathBuf::from("."));
    if !cwd.join("profiles").is_dir() {
        if let Some(grandparent) = cwd.parent().and_then(Path::parent) {
            if grandparent.join("profiles").is_dir() && grandparent.join("Cargo.toml").is_file() {
                return grandparent.to_path_buf();
            }
        }
    }
    cwd
}

/// Locates `profiles/` by checking the workspace root, current directory, executable directory,
/// and their parent ancestors (e.g. `target/debug/formix.exe` -> `../../profiles`).
fn resolve_profiles_dir(workspace_root: &Path) -> PathBuf {
    let mut bases = vec![workspace_root.to_path_buf()];
    if let Ok(cwd) = std::env::current_dir() {
        bases.push(cwd);
    }
    if let Ok(exe) = std::env::current_exe() {
        if let Some(exe_dir) = exe.parent() {
            bases.push(exe_dir.to_path_buf());
        }
    }

    for base in bases {
        let mut cur: Option<&Path> = Some(base.as_path());
        for _ in 0..4 {
            let Some(dir) = cur else {
                break;
            };
            let candidate = dir.join("profiles");
            if candidate.is_dir() {
                return candidate;
            }
            cur = dir.parent();
        }
    }

    #[cfg(target_os = "linux")]
    {
        if let Some(xdg_data) = std::env::var_os("XDG_DATA_HOME").filter(|v| !v.is_empty()) {
            let candidate = PathBuf::from(xdg_data).join("formix").join("profiles");
            if candidate.is_dir() {
                return candidate;
            }
        }
        if let Some(home) = std::env::var_os("HOME").filter(|v| !v.is_empty()) {
            let candidate = PathBuf::from(home)
                .join(".local")
                .join("share")
                .join("formix")
                .join("profiles");
            if candidate.is_dir() {
                return candidate;
            }
        }
        for system_dir in [
            "/usr/local/share/formix/profiles",
            "/usr/share/formix/profiles",
        ] {
            let candidate = PathBuf::from(system_dir);
            if candidate.is_dir() {
                return candidate;
            }
        }
    }

    workspace_root.join("profiles")
}
