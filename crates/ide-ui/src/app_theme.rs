//! Extracted visual theme, font loading, project template metadata, and shell helpers.

use ide_codegen::ProjectTemplateKind;
use ide_core::{ThemeMode, UiLanguage};
use ide_runner::{TerminalBuffer, TerminalSession};
use std::path::{Path, PathBuf};
use tracing::warn;

pub fn spawn_terminal_for_ctx(
    cwd: &Path,
    ctx: &egui::Context,
    buffer: &mut TerminalBuffer,
) -> (Option<TerminalSession>, bool, String) {
    let repaint_ctx = ctx.clone();
    let notifier: Box<dyn Fn() + Send> = Box::new(move || {
        repaint_ctx.request_repaint();
    });

    match TerminalSession::spawn(cwd, 120, 28, Some(notifier)) {
        Ok(session) => {
            let name = session.shell().display_name.clone();
            (Some(session), true, name)
        }
        Err(err) => {
            warn!("Embedded terminal failed to start: {}", err);
            buffer.append_output(&format!("Embedded terminal failed to start:\n{err}\n"));
            (None, false, "unavailable".to_string())
        }
    }
}

pub fn apply_extension_chip(input: &mut String, ext: &str) {
    let trimmed = input.trim();
    if trimmed.is_empty() {
        *input = if ext == ".uidesign.json" {
            "MainForm.uidesign.json".to_string()
        } else {
            format!("main{ext}")
        };
        return;
    }
    let path = PathBuf::from(trimmed);
    let raw_name = path.file_name().and_then(|s| s.to_str()).unwrap_or("main");
    let stem = if let Some(s) = raw_name.strip_suffix(".uidesign.json") {
        s
    } else {
        path.file_stem()
            .and_then(|s| s.to_str())
            .filter(|s| !s.is_empty())
            .unwrap_or("main")
    };
    let stem = if stem.is_empty() { "main" } else { stem };
    let new_file = format!("{stem}{ext}");
    let updated = match path.parent() {
        Some(parent) if !parent.as_os_str().is_empty() => parent.join(new_file),
        _ => PathBuf::from(new_file),
    };
    *input = updated.to_string_lossy().into_owned();
}

pub fn template_display_and_desc(
    tpl: ProjectTemplateKind,
    lang: UiLanguage,
) -> (&'static str, &'static str) {
    match tpl {
        ProjectTemplateKind::CSharpAvalonia => (
            lang.t("C# Avalonia Desktop App", "C# Avalonia Masaüstü Uygulaması"),
            lang.t(
                ".NET 8 + Avalonia UI cross-platform desktop app with visual form designer",
                ".NET 8 + Avalonia UI görsel form tasarımcılı çapraz platform masaüstü uygulaması",
            ),
        ),
        ProjectTemplateKind::CppGtk4 => (
            lang.t("C++ GTK4 Desktop App", "C++ GTK4 Masaüstü Uygulaması"),
            lang.t(
                "C++20 + CMake + GTK4 native Linux/cross-platform desktop app",
                "C++20 + CMake + GTK4 yerel Linux/çapraz platform masaüstü uygulaması",
            ),
        ),
        ProjectTemplateKind::PythonPySide6 => (
            lang.t("Python PySide6 Desktop App", "Python PySide6 Masaüstü Uygulaması"),
            lang.t(
                "Python 3 + PySide6 (Qt 6) cross-platform desktop app with visual form designer",
                "Python 3 + PySide6 (Qt 6) görsel form tasarımcılı çapraz platform masaüstü uygulaması",
            ),
        ),
        ProjectTemplateKind::RustEgui => (
            lang.t("Rust egui Desktop App", "Rust egui Masaüstü Uygulaması"),
            lang.t(
                "Pure-Rust native eframe/egui desktop app ready for F5 Cargo Build & Run",
                "F5 Cargo Derle ve Çalıştır için hazır saf Rust eframe/egui masaüstü uygulaması",
            ),
        ),
        ProjectTemplateKind::RustIced => (
            lang.t("Rust Iced Desktop App (0.13)", "Rust Iced Masaüstü Uygulaması (0.13)"),
            lang.t(
                "Pure-Rust Elm-architecture Iced app (Message / update / view) from .uidesign.json",
                ".uidesign.json üzerinden saf Rust Elm mimarili Iced (Message / update / view) uygulaması",
            ),
        ),
        ProjectTemplateKind::RustSlint => (
            lang.t("Rust Slint Desktop App", "Rust Slint Masaüstü Uygulaması"),
            lang.t(
                "Declarative Slint UI + Rust native GUI app with Cargo build.rs integration",
                "Cargo build.rs entegrasyonlu bildirimsel Slint UI + Rust yerel GUI uygulaması",
            ),
        ),
        ProjectTemplateKind::WebHtml => (
            lang.t("Web App (HTML5 / CSS / JS)", "Web Uygulaması (HTML5 / CSS / JS)"),
            lang.t(
                "Zero-dependency modern HTML5 + CSS3 + JS web app from .uidesign.json",
                ".uidesign.json üzerinden bağımlılıksız modern HTML5 + CSS3 + JS web uygulaması",
            ),
        ),
        ProjectTemplateKind::ReactTailwind => (
            lang.t("React + Tailwind Web App (TSX)", "React + Tailwind Web Uygulaması (TSX)"),
            lang.t(
                "Vite + React + TypeScript + Tailwind CSS web app generated from .uidesign.json",
                ".uidesign.json dosyasından üretilen Vite + React + TypeScript + Tailwind CSS uygulaması",
            ),
        ),
        ProjectTemplateKind::SvelteTailwind => (
            lang.t("Svelte 5 + Tailwind Web App (.svelte)", "Svelte 5 + Tailwind Web Uygulaması (.svelte)"),
            lang.t(
                "Vite + Svelte 5 (Runes) + TypeScript + Tailwind CSS app from .uidesign.json",
                ".uidesign.json dosyasından Vite + Svelte 5 (Runes) + TypeScript + Tailwind CSS uygulaması",
            ),
        ),
        ProjectTemplateKind::FlutterDart => (
            lang.t("Flutter App (Dart / Material 3)", "Flutter Uygulaması (Dart / Material 3)"),
            lang.t(
                "Cross-platform Material 3 Flutter app for mobile, desktop & web from .uidesign.json",
                ".uidesign.json dosyasından mobil, masaüstü ve web için Material 3 Flutter uygulaması",
            ),
        ),
    }
}

pub fn configure_fonts(ctx: &egui::Context) {
    let mut fonts = egui::FontDefinitions::default();

    let proportional_candidates: &[&str] = if cfg!(target_os = "windows") {
        &[
            r"C:\Windows\Fonts\segoeui.ttf",
            r"C:\Windows\Fonts\arial.ttf",
            r"C:\Windows\Fonts\tahoma.ttf",
        ]
    } else if cfg!(target_os = "macos") {
        &[
            "/System/Library/Fonts/SFNS.ttf",
            "/Library/Fonts/Arial.ttf",
            "/System/Library/Fonts/Supplemental/Arial.ttf",
        ]
    } else {
        &[
            "/usr/share/fonts/TTF/DejaVuSans.ttf",
            "/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf",
            "/usr/share/fonts/noto/NotoSans-Regular.ttf",
            "/usr/share/fonts/Adwaita/AdwaitaSans-Regular.ttf",
            "/usr/share/fonts/gnu-free/FreeSans.ttf",
        ]
    };

    if let Some(bytes) = load_first_existing_font(proportional_candidates) {
        fonts.font_data.insert(
            "system_sans".to_owned(),
            egui::FontData::from_owned(bytes).into(),
        );
        if let Some(family) = fonts.families.get_mut(&egui::FontFamily::Proportional) {
            family.insert(0, "system_sans".to_owned());
        }
    }

    let mono_candidates: &[&str] = if cfg!(target_os = "windows") {
        &[
            r"C:\Windows\Fonts\CascadiaMono.ttf",
            r"C:\Windows\Fonts\consola.ttf",
            r"C:\Windows\Fonts\lucon.ttf",
        ]
    } else if cfg!(target_os = "macos") {
        &[
            "/System/Library/Fonts/SFNSMono.ttf",
            "/System/Library/Fonts/Menlo.ttc",
        ]
    } else {
        &[
            "/usr/share/fonts/TTF/JetBrainsMono-Regular.ttf",
            "/usr/share/fonts/TTF/DejaVuSansMono.ttf",
            "/usr/share/fonts/truetype/dejavu/DejaVuSansMono.ttf",
            "/usr/share/fonts/noto/NotoSansMono-Regular.ttf",
        ]
    };

    if let Some(bytes) = load_first_existing_font(mono_candidates) {
        fonts.font_data.insert(
            "system_mono".to_owned(),
            egui::FontData::from_owned(bytes).into(),
        );
        if let Some(family) = fonts.families.get_mut(&egui::FontFamily::Monospace) {
            family.insert(0, "system_mono".to_owned());
        }
    }

    ctx.set_fonts(fonts);
}

fn load_first_existing_font(paths: &[&str]) -> Option<Vec<u8>> {
    for path in paths {
        if let Ok(bytes) = std::fs::read(path) {
            if !bytes.is_empty() {
                return Some(bytes);
            }
        }
    }
    None
}

pub fn apply_theme(ctx: &egui::Context, mode: ThemeMode) {
    match mode {
        ThemeMode::Dark => {
            ctx.set_theme(egui::ThemePreference::Dark);
            let mut visuals = egui::Visuals::dark();
            visuals.override_text_color = Some(egui::Color32::from_rgb(232, 236, 244));
            visuals.panel_fill = egui::Color32::from_rgb(26, 29, 36);
            visuals.window_fill = egui::Color32::from_rgb(30, 34, 42);
            visuals.extreme_bg_color = egui::Color32::from_rgb(17, 19, 25);
            visuals.widgets.noninteractive.fg_stroke.color = egui::Color32::from_rgb(220, 226, 236);
            visuals.widgets.inactive.fg_stroke.color = egui::Color32::from_rgb(228, 232, 240);
            ctx.set_visuals(visuals);
        }
        ThemeMode::Light => {
            ctx.set_theme(egui::ThemePreference::Light);
            let mut visuals = egui::Visuals::light();
            visuals.override_text_color = Some(egui::Color32::from_rgb(26, 30, 38));
            visuals.widgets.noninteractive.fg_stroke.color = egui::Color32::from_rgb(36, 42, 52);
            visuals.widgets.inactive.fg_stroke.color = egui::Color32::from_rgb(28, 32, 42);
            ctx.set_visuals(visuals);
        }
        ThemeMode::HighContrast => {
            ctx.set_theme(egui::ThemePreference::Dark);
            let mut visuals = egui::Visuals::dark();
            visuals.override_text_color = Some(egui::Color32::WHITE);
            visuals.panel_fill = egui::Color32::from_rgb(10, 10, 14);
            visuals.extreme_bg_color = egui::Color32::BLACK;
            visuals.widgets.noninteractive.bg_stroke =
                egui::Stroke::new(1.2_f32, egui::Color32::from_rgb(140, 160, 190));
            ctx.set_visuals(visuals);
        }
    }

    ctx.style_mut(|style| {
        style.text_styles.insert(
            egui::TextStyle::Small,
            egui::FontId::new(12.0, egui::FontFamily::Proportional),
        );
        style.text_styles.insert(
            egui::TextStyle::Body,
            egui::FontId::new(14.0, egui::FontFamily::Proportional),
        );
        style.text_styles.insert(
            egui::TextStyle::Button,
            egui::FontId::new(13.5, egui::FontFamily::Proportional),
        );
        style.text_styles.insert(
            egui::TextStyle::Monospace,
            egui::FontId::new(13.5, egui::FontFamily::Monospace),
        );
        style.text_styles.insert(
            egui::TextStyle::Heading,
            egui::FontId::new(19.0, egui::FontFamily::Proportional),
        );
        style.spacing.item_spacing = egui::vec2(8.0, 5.0);
        style.spacing.button_padding = egui::vec2(7.0, 3.0);
    });
}
