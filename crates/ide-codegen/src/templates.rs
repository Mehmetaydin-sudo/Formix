use crate::error::CodegenError;
use crate::util::{to_pascal_ident, to_snake_case};
use crate::{write_generated_files, CodegenRegistry};
use ide_designer::{FormDesign, WidgetKind, WidgetNode};
use std::fs;
use std::path::{Path, PathBuf};

/// Built-in runnable desktop application project templates.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ProjectTemplateKind {
    CSharpAvalonia,
    CppGtk4,
    PythonPySide6,
    RustEgui,
    RustIced,
    RustSlint,
    WebHtml,
    ReactTailwind,
    SvelteTailwind,
    FlutterDart,
}

impl ProjectTemplateKind {
    pub const ALL: [Self; 10] = [
        Self::CSharpAvalonia,
        Self::CppGtk4,
        Self::PythonPySide6,
        Self::RustEgui,
        Self::RustIced,
        Self::RustSlint,
        Self::WebHtml,
        Self::ReactTailwind,
        Self::SvelteTailwind,
        Self::FlutterDart,
    ];

    pub const fn display_name(self) -> &'static str {
        match self {
            Self::CSharpAvalonia => "C# Avalonia Desktop (.NET 8)",
            Self::CppGtk4 => "C++ GTK4 Desktop (CMake)",
            Self::PythonPySide6 => "Python PySide6 Desktop (Qt6)",
            Self::RustEgui => "Rust egui Desktop (eframe)",
            Self::RustIced => "Rust Iced Desktop (Elm Architecture)",
            Self::RustSlint => "Rust Slint Desktop (Native)",
            Self::WebHtml => "Web App (HTML5 / CSS / JS)",
            Self::ReactTailwind => "React + Tailwind Web App (TSX)",
            Self::SvelteTailwind => "Svelte 5 + Tailwind Web App (.svelte)",
            Self::FlutterDart => "Flutter Cross-Platform App (Dart)",
        }
    }

    pub const fn description(self) -> &'static str {
        match self {
            Self::CSharpAvalonia => {
                "Cross-platform .NET 8 Avalonia UI desktop app ready for F5 Build & Run."
            }
            Self::CppGtk4 => "Native C++20 GTK4 desktop app configured with CMake + PkgConfig.",
            Self::PythonPySide6 => {
                "Cross-platform Python 3 + PySide6 (Qt6) desktop app ready for F5 Run."
            }
            Self::RustEgui => {
                "Native pure-Rust eframe/egui desktop app ready for F5 Cargo Build & Run."
            }
            Self::RustIced => {
                "Pure-Rust Iced 0.13 desktop app with Elm Architecture (Message / update / view)."
            }
            Self::RustSlint => {
                "Declarative Slint + Rust native GUI app with Cargo build.rs integration."
            }
            Self::WebHtml => {
                "Zero-dependency HTML5 + CSS3 + JS web app generated directly from .uidesign.json."
            }
            Self::ReactTailwind => {
                "Modern Vite + React + TypeScript + Tailwind CSS web app from .uidesign.json."
            }
            Self::SvelteTailwind => {
                "Modern Vite + Svelte 5 (Runes) + TypeScript + Tailwind CSS web app from .uidesign.json."
            }
            Self::FlutterDart => {
                "Material 3 Flutter app for Mobile, Desktop & Web generated from .uidesign.json."
            }
        }
    }

    pub const fn codegen_target_id(self) -> &'static str {
        match self {
            Self::CSharpAvalonia => "csharp_avalonia",
            Self::CppGtk4 => "cpp_gtk4",
            Self::PythonPySide6 => "python_pyside6",
            Self::RustEgui => "rust_egui",
            Self::RustIced => "rust_iced",
            Self::RustSlint => "rust_slint",
            Self::WebHtml => "web_html",
            Self::ReactTailwind => "react_tailwind",
            Self::SvelteTailwind => "svelte_tailwind",
            Self::FlutterDart => "flutter_dart",
        }
    }
}

/// Summary of a newly scaffolded project on disk.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CreatedProject {
    pub project_name: String,
    pub project_dir: PathBuf,
    pub design_file: PathBuf,
    pub codegen_target: String,
}

/// Sanitizes an arbitrary project name (including Turkish characters and punctuation)
/// into a clean cross-platform folder & identifier name.
pub fn sanitize_project_name(raw: &str) -> String {
    to_pascal_ident(raw.trim(), "FormixApp")
}

/// Scaffolds a complete, immediately buildable desktop application inside `parent_dir/<ProjectName>`.
pub fn create_project_from_template(
    parent_dir: &Path,
    raw_project_name: &str,
    template: ProjectTemplateKind,
) -> Result<CreatedProject, CodegenError> {
    let project_name = sanitize_project_name(raw_project_name);
    let project_dir = parent_dir.join(&project_name);

    fs::create_dir_all(&project_dir).map_err(|source| CodegenError::CreateDir {
        path: project_dir.clone(),
        source,
    })?;

    let design = starter_main_form(&project_name);
    let design_json = design
        .to_json_pretty()
        .map_err(|err| CodegenError::InvalidDesign {
            form: "MainForm".to_string(),
            reason: err.to_string(),
        })?;

    let design_file = project_dir.join("MainForm.uidesign.json");
    write_file(&design_file, &design_json)?;

    // Generate initial designer + user stub code via `ide-codegen`.
    let registry = CodegenRegistry::with_builtin_generators();
    let generated = registry.generate(template.codegen_target_id(), &design, "MainForm")?;
    let _ = write_generated_files(&project_dir, &generated)?;

    match template {
        ProjectTemplateKind::CSharpAvalonia => {
            write_csharp_avalonia_project_files(&project_dir, &project_name)?;
        }
        ProjectTemplateKind::CppGtk4 => {
            write_cpp_gtk4_project_files(&project_dir, &project_name)?;
        }
        ProjectTemplateKind::PythonPySide6 => {
            write_python_pyside6_project_files(&project_dir)?;
        }
        ProjectTemplateKind::RustEgui => {
            write_rust_egui_project_files(&project_dir, &project_name)?;
        }
        ProjectTemplateKind::RustIced => {
            write_rust_iced_project_files(&project_dir, &project_name)?;
        }
        ProjectTemplateKind::RustSlint => {
            write_rust_slint_project_files(&project_dir, &project_name)?;
        }
        ProjectTemplateKind::WebHtml => {
            write_web_html_project_files(&project_dir, &project_name)?;
        }
        ProjectTemplateKind::ReactTailwind => {
            write_react_tailwind_project_files(&project_dir, &project_name)?;
        }
        ProjectTemplateKind::SvelteTailwind => {
            write_svelte_tailwind_project_files(&project_dir, &project_name)?;
        }
        ProjectTemplateKind::FlutterDart => {
            write_flutter_dart_project_files(&project_dir, &project_name)?;
        }
    }

    Ok(CreatedProject {
        project_name,
        project_dir,
        design_file,
        codegen_target: template.codegen_target_id().to_string(),
    })
}

fn starter_main_form(project_name: &str) -> FormDesign {
    let mut form = FormDesign::new_empty("MainForm");
    form.root.text = project_name.to_string();
    form.root.width = 520.0;
    form.root.height = 320.0;

    let mut lbl = WidgetNode::new("lbl_welcome", WidgetKind::Label, 32.0, 32.0);
    lbl.width = 360.0;
    lbl.height = 28.0;
    lbl.text = format!("Welcome to {project_name}!");
    lbl.style.font_size = 18.0;

    let mut txt = WidgetNode::new("txt_name", WidgetKind::TextBox, 32.0, 80.0);
    txt.width = 280.0;
    txt.height = 32.0;
    txt.placeholder = "Enter your name...".to_string();

    let mut btn = WidgetNode::new("btn_greet", WidgetKind::Button, 32.0, 128.0);
    btn.width = 144.0;
    btn.height = 36.0;
    btn.text = "Say Hello".to_string();
    btn.events
        .insert("on_click".to_string(), "btn_greet_Click".to_string());

    form.root.children.push(lbl);
    form.root.children.push(txt);
    form.root.children.push(btn);
    form
}

fn write_csharp_avalonia_project_files(
    project_dir: &Path,
    project_name: &str,
) -> Result<(), CodegenError> {
    let csproj = format!(
        r#"<Project Sdk="Microsoft.NET.Sdk">
  <PropertyGroup>
    <OutputType>WinExe</OutputType>
    <TargetFramework>net8.0</TargetFramework>
    <Nullable>enable</Nullable>
    <ImplicitUsings>enable</ImplicitUsings>
    <BuiltInComInteropSupport>true</BuiltInComInteropSupport>
    <RootNamespace>FormixApp</RootNamespace>
    <AssemblyName>{project_name}</AssemblyName>
  </PropertyGroup>

  <ItemGroup>
    <PackageReference Include="Avalonia" Version="11.2.3" />
    <PackageReference Include="Avalonia.Desktop" Version="11.2.3" />
    <PackageReference Include="Avalonia.Themes.Fluent" Version="11.2.3" />
  </ItemGroup>
</Project>
"#
    );

    let program_cs = r#"using System;
using Avalonia;

namespace FormixApp;

internal static class Program
{
    [STAThread]
    public static void Main(string[] args)
    {
        BuildAvaloniaApp().StartWithClassicDesktopLifetime(args);
    }

    public static AppBuilder BuildAvaloniaApp()
        => AppBuilder.Configure<App>()
            .UsePlatformDetect()
            .LogToTrace();
}
"#;

    let app_cs = r#"using Avalonia;
using Avalonia.Controls.ApplicationLifetimes;
using Avalonia.Themes.Fluent;

namespace FormixApp;

public sealed class App : Application
{
    public override void Initialize()
    {
        Styles.Add(new FluentTheme());
    }

    public override void OnFrameworkInitializationCompleted()
    {
        if (ApplicationLifetime is IClassicDesktopStyleApplicationLifetime desktop)
        {
            desktop.MainWindow = new MainForm();
        }

        base.OnFrameworkInitializationCompleted();
    }
}
"#;

    write_file(&project_dir.join(format!("{project_name}.csproj")), &csproj)?;
    write_file(&project_dir.join("Program.cs"), program_cs)?;
    write_file(&project_dir.join("App.cs"), app_cs)?;
    Ok(())
}

fn write_cpp_gtk4_project_files(
    project_dir: &Path,
    project_name: &str,
) -> Result<(), CodegenError> {
    let exe_name = to_snake_case(project_name, "formix_app");
    let app_id = format!("com.formix.{exe_name}");

    let cmake = format!(
        r#"cmake_minimum_required(VERSION 3.16)
project({project_name} LANGUAGES CXX)

set(CMAKE_CXX_STANDARD 20)
set(CMAKE_CXX_STANDARD_REQUIRED ON)
set(CMAKE_CXX_EXTENSIONS OFF)

find_package(PkgConfig REQUIRED)
pkg_check_modules(GTK4 REQUIRED IMPORTED_TARGET gtk4)

add_executable({exe_name}
    main.cpp
    main_form.cpp
)

target_link_libraries({exe_name} PRIVATE PkgConfig::GTK4)
"#
    );

    let main_cpp = format!(
        r#"#include "main_form_ui.hpp"

extern void main_form_activate(GtkApplication* app, gpointer user_data);

int main(int argc, char** argv) {{
    GtkApplication* app = gtk_application_new("{app_id}", G_APPLICATION_DEFAULT_FLAGS);
    g_signal_connect(app, "activate", G_CALLBACK(main_form_activate), nullptr);
    int status = g_application_run(G_APPLICATION(app), argc, argv);
    g_object_unref(app);
    return status;
}}
"#
    );

    write_file(&project_dir.join("CMakeLists.txt"), &cmake)?;
    write_file(&project_dir.join("main.cpp"), &main_cpp)?;
    Ok(())
}

fn write_python_pyside6_project_files(project_dir: &Path) -> Result<(), CodegenError> {
    let requirements = "PySide6>=6.7\n";
    let main_py = r#"from __future__ import annotations

import sys
from PySide6.QtWidgets import QApplication
from main_form import MainForm


def main() -> int:
    app = QApplication(sys.argv)
    window = MainForm()
    window.show()
    return app.exec()


if __name__ == "__main__":
    raise SystemExit(main())
"#;

    write_file(&project_dir.join("requirements.txt"), requirements)?;
    write_file(&project_dir.join("main.py"), main_py)?;
    Ok(())
}

fn write_rust_egui_project_files(
    project_dir: &Path,
    project_name: &str,
) -> Result<(), CodegenError> {
    let crate_name = to_snake_case(project_name, "formix_app");
    let cargo_toml = format!(
        r#"[package]
name = "{crate_name}"
version = "0.1.0"
edition = "2021"

[dependencies]
eframe = "0.31"
"#
    );

    let main_rs = r#"#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod main_form;
mod main_form_ui;

fn main() -> eframe::Result<()> {
    let options = eframe::NativeOptions {
        viewport: eframe::egui::ViewportBuilder::default()
            .with_inner_size(main_form_ui::MainFormState::WINDOW_SIZE),
        ..Default::default()
    };
    eframe::run_native(
        main_form_ui::MainFormState::WINDOW_TITLE,
        options,
        Box::new(|_cc| Ok(Box::new(main_form::MainForm::default()))),
    )
}
"#;

    let src_dir = project_dir.join("src");
    fs::create_dir_all(&src_dir).map_err(|source| CodegenError::CreateDir {
        path: src_dir.clone(),
        source,
    })?;
    write_file(&project_dir.join("Cargo.toml"), &cargo_toml)?;
    write_file(&src_dir.join("main.rs"), main_rs)?;
    Ok(())
}

fn write_rust_iced_project_files(
    project_dir: &Path,
    project_name: &str,
) -> Result<(), CodegenError> {
    let crate_name = to_snake_case(project_name, "formix_iced_app");
    let cargo_toml = format!(
        r#"[package]
name = "{crate_name}"
version = "0.1.0"
edition = "2021"

[dependencies]
iced = "0.13"
"#
    );
    let main_rs = r#"mod main_form;
mod main_form_ui;

fn main() -> iced::Result {
    iced::application(
        main_form::MainForm::title,
        main_form::MainForm::update,
        main_form::MainForm::view,
    )
    .run()
}
"#;
    let src_dir = project_dir.join("src");
    fs::create_dir_all(&src_dir).map_err(|source| CodegenError::CreateDir {
        path: src_dir.clone(),
        source,
    })?;
    write_file(&project_dir.join("Cargo.toml"), &cargo_toml)?;
    write_file(&src_dir.join("main.rs"), main_rs)?;
    Ok(())
}

fn write_web_html_project_files(
    project_dir: &Path,
    project_name: &str,
) -> Result<(), CodegenError> {
    let readme = format!(
        "# {project_name}\n\nOpen `main_form.html` in any browser to preview your Formix Web UI.\nEdit `main_form.js` for your event handlers — Formix never overwrites it.\n"
    );
    write_file(&project_dir.join("README.md"), &readme)?;
    Ok(())
}

fn write_rust_slint_project_files(
    project_dir: &Path,
    project_name: &str,
) -> Result<(), CodegenError> {
    let crate_name = to_snake_case(project_name, "formix_slint_app");
    let cargo_toml = format!(
        r#"[package]
name = "{crate_name}"
version = "0.1.0"
edition = "2021"

[dependencies]
slint = "1.9"

[build-dependencies]
slint-build = "1.9"
"#
    );
    let build_rs = "fn main() {\n    slint_build::compile(\"ui/main_form.slint\").unwrap();\n}\n";
    let main_rs = "mod main_form;\n\nfn main() -> Result<(), slint::PlatformError> {\n    main_form::run_main_form()\n}\n";
    let src_dir = project_dir.join("src");
    fs::create_dir_all(&src_dir).map_err(|source| CodegenError::CreateDir {
        path: src_dir.clone(),
        source,
    })?;
    write_file(&project_dir.join("Cargo.toml"), &cargo_toml)?;
    write_file(&project_dir.join("build.rs"), build_rs)?;
    write_file(&src_dir.join("main.rs"), main_rs)?;
    Ok(())
}

fn write_react_tailwind_project_files(
    project_dir: &Path,
    project_name: &str,
) -> Result<(), CodegenError> {
    let pkg_name = to_snake_case(project_name, "formix_react_app").replace('_', "-");
    let pkg_json = format!(
        r#"{{
  "name": "{pkg_name}",
  "private": true,
  "version": "0.1.0",
  "type": "module",
  "scripts": {{
    "dev": "vite",
    "build": "vite build"
  }},
  "dependencies": {{
    "react": "^19.0.0",
    "react-dom": "^19.0.0"
  }},
  "devDependencies": {{
    "@types/react": "^19.0.0",
    "@types/react-dom": "^19.0.0",
    "@vitejs/plugin-react": "^4.3.0",
    "tailwindcss": "^4.0.0",
    "typescript": "^5.7.0",
    "vite": "^6.0.0"
  }}
}}
"#
    );
    let index_html = format!(
        r#"<!DOCTYPE html>
<html lang="en">
  <head>
    <meta charset="UTF-8" />
    <meta name="viewport" content="width=device-width, initial-scale=1.0" />
    <title>{project_name}</title>
  </head>
  <body class="bg-slate-950 text-slate-100 p-6">
    <div id="root"></div>
    <script type="module" src="/src/main.tsx"></script>
  </body>
</html>
"#
    );
    let main_tsx = r#"import React from "react";
import ReactDOM from "react-dom/client";
import { MainForm } from "./MainForm";

ReactDOM.createRoot(document.getElementById("root")!).render(
  <React.StrictMode>
    <MainForm />
  </React.StrictMode>
);
"#;
    let src_dir = project_dir.join("src");
    fs::create_dir_all(&src_dir).map_err(|source| CodegenError::CreateDir {
        path: src_dir.clone(),
        source,
    })?;
    write_file(&project_dir.join("package.json"), &pkg_json)?;
    write_file(&project_dir.join("index.html"), &index_html)?;
    write_file(&src_dir.join("main.tsx"), main_tsx)?;
    Ok(())
}

fn write_svelte_tailwind_project_files(
    project_dir: &Path,
    project_name: &str,
) -> Result<(), CodegenError> {
    let pkg_name = to_snake_case(project_name, "formix_svelte_app").replace('_', "-");
    let pkg_json = format!(
        r#"{{
  "name": "{pkg_name}",
  "private": true,
  "version": "0.1.0",
  "type": "module",
  "scripts": {{
    "dev": "vite",
    "build": "vite build"
  }},
  "devDependencies": {{
    "@sveltejs/vite-plugin-svelte": "^5.0.0",
    "svelte": "^5.19.0",
    "tailwindcss": "^4.0.0",
    "typescript": "^5.7.0",
    "vite": "^6.0.0"
  }}
}}
"#
    );
    let index_html = format!(
        r#"<!DOCTYPE html>
<html lang="en">
  <head>
    <meta charset="UTF-8" />
    <meta name="viewport" content="width=device-width, initial-scale=1.0" />
    <title>{project_name}</title>
  </head>
  <body class="bg-slate-950 text-slate-100 p-6">
    <div id="app"></div>
    <script type="module" src="/src/main.ts"></script>
  </body>
</html>
"#
    );
    let vite_config = r#"import { defineConfig } from "vite";
import { svelte } from "@sveltejs/vite-plugin-svelte";

export default defineConfig({
  plugins: [svelte()],
});
"#;
    let app_svelte = r#"<script lang="ts">
  import MainFormView from "./MainFormView.svelte";
</script>

<MainFormView />
"#;
    let main_ts = r#"import { mount } from "svelte";
import App from "./App.svelte";

const target = document.getElementById("app")!;
mount(App, { target });
"#;
    let src_dir = project_dir.join("src");
    fs::create_dir_all(&src_dir).map_err(|source| CodegenError::CreateDir {
        path: src_dir.clone(),
        source,
    })?;
    write_file(&project_dir.join("package.json"), &pkg_json)?;
    write_file(&project_dir.join("index.html"), &index_html)?;
    write_file(&project_dir.join("vite.config.ts"), vite_config)?;
    write_file(&src_dir.join("App.svelte"), app_svelte)?;
    write_file(&src_dir.join("main.ts"), main_ts)?;
    Ok(())
}

fn write_flutter_dart_project_files(
    project_dir: &Path,
    project_name: &str,
) -> Result<(), CodegenError> {
    let pkg = to_snake_case(project_name, "formix_flutter_app");
    let pubspec = format!(
        r#"name: {pkg}
description: Flutter Material 3 application scaffolded by Formix.
publish_to: 'none'
version: 0.1.0+1

environment:
  sdk: '>=3.2.0 <4.0.0'

dependencies:
  flutter:
    sdk: flutter

flutter:
  uses-material-design: true
"#
    );
    let main_dart = format!(
        r#"import 'package:flutter/material.dart';
import 'main_form.dart';

void main() {{
  runApp(const FormixFlutterApp());
}}

class FormixFlutterApp extends StatelessWidget {{
  const FormixFlutterApp({{super.key}});

  @override
  Widget build(BuildContext context) {{
    return MaterialApp(
      title: '{project_name}',
      theme: ThemeData(colorSchemeSeed: Colors.blue, useMaterial3: true),
      home: const MainForm(),
    );
  }}
}}
"#
    );
    let lib_dir = project_dir.join("lib");
    fs::create_dir_all(&lib_dir).map_err(|source| CodegenError::CreateDir {
        path: lib_dir.clone(),
        source,
    })?;
    write_file(&project_dir.join("pubspec.yaml"), &pubspec)?;
    write_file(&lib_dir.join("main.dart"), &main_dart)?;
    Ok(())
}

fn write_file(path: &Path, content: &str) -> Result<(), CodegenError> {
    fs::write(path, content).map_err(|source| CodegenError::WriteFile {
        path: path.to_path_buf(),
        source,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{SystemTime, UNIX_EPOCH};

    fn unique_temp_dir(prefix: &str) -> PathBuf {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0);
        let dir = std::env::temp_dir().join(format!("formix_tpl_{prefix}_{nanos}"));
        let _ = fs::create_dir_all(&dir);
        dir
    }

    #[test]
    fn scaffolds_complete_csharp_avalonia_desktop_project() {
        let root = unique_temp_dir("csharp");
        let created = create_project_from_template(
            &root,
            "Örnek Masaüstü!",
            ProjectTemplateKind::CSharpAvalonia,
        )
        .expect("create csharp project");

        assert_eq!(created.project_name, "OrnekMasaustu");
        assert_eq!(created.codegen_target, "csharp_avalonia");
        assert!(created.project_dir.join("OrnekMasaustu.csproj").is_file());
        assert!(created.project_dir.join("Program.cs").is_file());
        assert!(created.project_dir.join("App.cs").is_file());
        assert!(created.project_dir.join("MainForm.uidesign.json").is_file());
        assert!(created.project_dir.join("MainForm.designer.cs").is_file());
        assert!(created.project_dir.join("MainForm.cs").is_file());

        let csproj = fs::read_to_string(created.project_dir.join("OrnekMasaustu.csproj"))
            .expect("read csproj");
        assert!(csproj.contains("<TargetFramework>net8.0</TargetFramework>"));
        assert!(csproj.contains("<OutputType>WinExe</OutputType>"));
        assert!(csproj.contains("Avalonia.Desktop"));
        assert!(csproj.contains("Avalonia.Themes.Fluent"));

        let designer = fs::read_to_string(created.project_dir.join("MainForm.designer.cs"))
            .expect("read designer");
        assert!(designer.contains("private Button btn_greet = null!;"));
        assert!(designer.contains("btn_greet.Click += btn_greet_Click;"));

        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn scaffolds_complete_cpp_gtk4_desktop_project() {
        let root = unique_temp_dir("cpp");
        let created = create_project_from_template(&root, "Gtk4Demo", ProjectTemplateKind::CppGtk4)
            .expect("create cpp project");

        assert_eq!(created.project_name, "Gtk4Demo");
        assert_eq!(created.codegen_target, "cpp_gtk4");
        assert!(created.project_dir.join("CMakeLists.txt").is_file());
        assert!(created.project_dir.join("main.cpp").is_file());
        assert!(created.project_dir.join("MainForm.uidesign.json").is_file());
        assert!(created.project_dir.join("main_form_ui.hpp").is_file());
        assert!(created.project_dir.join("main_form.cpp").is_file());

        let cmake = fs::read_to_string(created.project_dir.join("CMakeLists.txt"))
            .expect("read CMakeLists");
        assert!(cmake.contains("CMAKE_CXX_STANDARD 20"));
        assert!(cmake.contains("find_package(PkgConfig REQUIRED)"));
        assert!(cmake.contains("pkg_check_modules(GTK4 REQUIRED IMPORTED_TARGET gtk4)"));

        let hpp =
            fs::read_to_string(created.project_dir.join("main_form_ui.hpp")).expect("read hpp");
        assert!(hpp.contains("gtk_button_new_with_label(\"Say Hello\")"));
        assert!(hpp.contains("g_signal_connect(btn_greet, \"clicked\""));

        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn scaffolds_complete_python_pyside6_desktop_project() {
        let root = unique_temp_dir("python");
        let created =
            create_project_from_template(&root, "PyDesktopApp", ProjectTemplateKind::PythonPySide6)
                .expect("create python project");

        assert_eq!(created.project_name, "PyDesktopApp");
        assert_eq!(created.codegen_target, "python_pyside6");
        assert!(created.project_dir.join("requirements.txt").is_file());
        assert!(created.project_dir.join("main.py").is_file());
        assert!(created.project_dir.join("MainForm.uidesign.json").is_file());
        assert!(created.project_dir.join("main_form_ui.py").is_file());
        assert!(created.project_dir.join("main_form.py").is_file());

        let req = fs::read_to_string(created.project_dir.join("requirements.txt"))
            .expect("read requirements");
        assert!(req.contains("PySide6>=6.7"));

        let main_py = fs::read_to_string(created.project_dir.join("main.py")).expect("read main");
        assert!(main_py.contains("QApplication"));
        assert!(main_py.contains("MainForm"));

        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn scaffolds_complete_rust_egui_desktop_project() {
        let root = unique_temp_dir("rust");
        let created =
            create_project_from_template(&root, "RustDesktopApp", ProjectTemplateKind::RustEgui)
                .expect("create rust project");

        assert_eq!(created.project_name, "RustDesktopApp");
        assert_eq!(created.codegen_target, "rust_egui");
        assert!(created.project_dir.join("Cargo.toml").is_file());
        assert!(created.project_dir.join("src/main.rs").is_file());
        assert!(created.project_dir.join("MainForm.uidesign.json").is_file());
        assert!(created.project_dir.join("src/main_form_ui.rs").is_file());
        assert!(created.project_dir.join("src/main_form.rs").is_file());

        let cargo =
            fs::read_to_string(created.project_dir.join("Cargo.toml")).expect("read Cargo.toml");
        assert!(cargo.contains("name = \"rust_desktop_app\""));
        assert!(cargo.contains("eframe = \"0.31\""));

        let main_rs =
            fs::read_to_string(created.project_dir.join("src/main.rs")).expect("read main.rs");
        assert!(main_rs.contains("eframe::run_native"));
        assert!(main_rs.contains("main_form::MainForm::default()"));

        let ui_rs = fs::read_to_string(created.project_dir.join("src/main_form_ui.rs"))
            .expect("read main_form_ui.rs");
        assert!(ui_rs.contains("pub struct MainFormState"));
        assert!(ui_rs.contains("form.btn_greet_click();"));

        let _ = fs::remove_dir_all(&root);
    }
}
