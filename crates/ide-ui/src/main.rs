mod app;
mod panels;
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
        .unwrap_or_else(|| std::env::current_dir().unwrap_or_else(|_| PathBuf::from(".")));

    let profiles_dir = resolve_profiles_dir(&workspace_root);

    let runtime = Arc::new(
        TokioRuntimeBuilder::new_multi_thread()
            .enable_all()
            .thread_name("formix-worker")
            .build()
            .context("failed to initialize Tokio background runtime")?,
    );

    let native_options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title("Formix IDE")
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

/// Locates `profiles/` relative to the workspace root, current directory, or executable directory.
fn resolve_profiles_dir(workspace_root: &Path) -> PathBuf {
    let candidates = [
        Some(workspace_root.join("profiles")),
        std::env::current_dir().ok().map(|d| d.join("profiles")),
        std::env::current_exe()
            .ok()
            .and_then(|exe| exe.parent().map(|p| p.join("profiles"))),
    ];

    for candidate in candidates.into_iter().flatten() {
        if candidate.is_dir() {
            return candidate;
        }
    }

    workspace_root.join("profiles")
}
