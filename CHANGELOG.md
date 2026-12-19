# Changelog

All notable changes to **Formix** are documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [1.3.0] - 2026-12-20

### Added
- **Official Formix App Icon Across All Platforms:** Embedded 64×64 RGBA window icon directly into the `formix` binary (`ViewportBuilder::with_icon`), bundled `formix-icon.ico` (Windows Start Menu shortcut) and `formix-icon.png` (Linux hicolor icon + macOS archive).
- **6th & 7th Built-in Codegen Targets (`react_tailwind` & `rust_slint`):**
  - **React + Tailwind (TSX):** Generates `src/<Form>View.tsx` + protected `src/<Form>.tsx` with full Vite + React + Tailwind template (`profiles/react.toml`).
  - **Rust (Slint):** Generates declarative `ui/<form>.slint` + protected `src/<form>.rs` with Cargo `build.rs` template (`profiles/slint.toml`).
- **HTML → `.uidesign.json` Reverse Importer (`ide-designer`):** Paste any HTML form markup via **`Import HTML`** in the Designer toolbar to convert inputs, selects, buttons, navbars, and footers into editable Formix widgets.
- **External CLI `CodeGenerator` Plugin Protocol (`ide-codegen` + `docs/PLUGIN_API.md`):** Drop `plugins/*.toml` manifests pointing to any executable (Python, Node, Go, Rust) reading `.uidesign.json` on `stdin` and emitting `GeneratedFiles` JSON on `stdout`.
- **Data Binding Schema (`ModelField` + `bind_field`):** Bind widgets to typed model fields right from the Properties Inspector.
- **Examples Gallery (`examples/`):** Ready-to-open **Calculator**, **Todo & Task Manager**, and **System Monitor** visual forms.
- **Release Hash Sync Automation (`scripts/sync-release-hashes.py`):** One-command sync of published GitHub Release `SHA256SUMS.txt` into Arch AUR, Windows Winget, and Homebrew manifests.

## [1.2.0] - 2026-12-20

### Added
- **AI Prompt-to-Form v2 (Local Ollama + Google Gemini + OpenAI-Compatible APIs):** Configure an optional AI provider in Settings (`Ctrl+,`) or via `GEMINI_API_KEY` / `OPENAI_API_KEY` env vars; runs asynchronously in the background with automatic graceful fallback to the built-in offline engine.
- **▶ Zero-Compile Interactive Live Preview (`ide-ui`):** Test any designed form immediately inside Formix with live editable inputs, toggles, sliders, tabs, dropdowns, and a real-time **Event Trace** log across all 28 widgets.
- **Reusable Custom Components Library (`ide-designer`):** Built-in starter components (*Search Bar*, *Login Card*, *Action Button Row*) plus **Save Selected as Component** persisted to `.formix-components.json` with automatic unique ID deduplication on insert.
- **Git Client Upgrades (`ide-git`, `ide-ui`):** Added **Create Branch** (`git checkout -b`), **Stash / Pop** (`git stash push -u` / `git stash pop`), and **`blame_file`** (`git blame --date=short`).
- **Interactive Editor Fold Markers:** Clickable gutter fold toggles (`▾` / `▸`) with visual block dimming while preserving 100% lossless text editing.
- **GitHub Pages Landing & Docs Site (`docs/site/index.html` + `.github/workflows/pages.yml`):** Responsive showcase site with interactive OS install tabs, 5-target matrix, keyboard shortcuts, and custom `CodeGenerator` guide.
- **Winget & Homebrew Packaging (`packaging/winget/`, `packaging/homebrew/formix.rb`):** Ready-to-submit manifests for Windows `winget` and macOS/Linux Homebrew taps.
- **5-Target E2E Codegen CI Step:** Added automated 28-widget, 5-target codegen + `cargo check` E2E verification to `.github/workflows/ci.yml`.

## [1.1.0] - 2026-12-19

### Added
- **5th Codegen Target — Web (`HTML5 / CSS3 / JS`, `web_html`):** Generates standalone responsive `<form>.html` alongside protected user logic `<form>.js` across all 28 widgets, plus `profiles/web.toml` and a one-click **Web App** project template.
- **28 Categorized Designer Controls:** Added `MenuBar` and `ToolBar` controls with native canvas rendering and full code generation across C# Avalonia, C++ GTK4, Python PySide6, Rust egui, and Web HTML5.
- **✨ AI Prompt-to-Form Generator (`ide-designer`):** Built-in natural-language UI builder supporting English & Turkish prompts completely offline (e.g., sidebar, search bar, tabs, inputs, status bar) plus Markdown-fenced JSON validation (`parse_ai_form_json`) for optional LLM workflows.
- **Built-in Form Templates, Multi-Form Switcher & Preview Presets:** Instant starter templates (*Login Dialog*, *Settings Window*, *App Dashboard*, *Master-Detail CRUD*, *Blank Form*), workspace `.uidesign.json` quick-switcher dropdown, Viewport size presets (*Desktop / Standard / Dialog / Compact*), and live Canvas Dark/Light surface preview toggle.
- **LSP Deepening (`ide-lsp`, `ide-ui`):** Added **Go to Definition (`F12`)**, **Rename Symbol (`F2`)** with cross-file `WorkspaceEdit` application, and **Format Document (`Shift+Alt+F`)**.
- **Code Editor Ergonomics (`ide-editor`, `ide-ui`):** Multi-line Indent/Outdent (`Tab` / `Shift+Tab`), Move Line Up/Down (`Alt+↑` / `Alt+↓`), Duplicate Line (`Shift+Alt+↓`), smart auto-closing brackets/quotes (`()`, `{}`, `[]`, `""`, `''`), and brace/indent fold-region gutter indicators (`▾`).
- **macOS (Apple Silicon `arm64`) Release & Installer:** Added `build-macos` job to `.github/workflows/release.yml`, `scripts/install-macos.sh`, macOS self-updater asset + `shasum -a 256` support, and a GitHub Social Preview banner (`docs/assets/social-preview.png`).

### Fixed
- Fixed Linux-only Clippy lints (`unused_mut` and `collapsible_if`) in `crates/ide-ui/src/updater.rs` so Linux CI passes cleanly with `-D warnings`.

## [1.0.0] - 2026-12-19

### Added
- **Rust (`egui` / `eframe`) Native Code Generator & Project Template (`rust_egui`):**
  - Full 26-widget code generation producing auto-regenerated `src/<form>_ui.rs` (`State`, `Handlers` trait, `render_<form>`) alongside protected user logic `src/<form>.rs`.
  - One-click **Rust egui Desktop (eframe)** template in the New Project Wizard (`Cargo.toml` + `src/main.rs` + `MainForm.uidesign.json`).
  - Automatic `Cargo.toml` Build (`cargo build`) and Run (`cargo run`) detection in `ide-runner`.
  - Built-in `profiles/rust.toml` (`rust-analyzer`, `lldb-dap`) and incremental `tree-sitter-rust` syntax highlighting.
- **Drag-into-Container Reparenting (`ide-designer`, `ide-ui`):** Drag existing widgets directly onto `Panel`, `StackPanel`, `Grid`, `GroupBox`, `ScrollViewer`, or `TabControl` (or back out to `Window`) with live green drop-target highlights, cycle prevention, local coordinate preservation, and atomic Undo/Redo.
- **In-Editor Find & Replace (`Ctrl+F` / `Ctrl+H`):** Match counter, `Enter`/`Shift+Enter` navigation, Case-Sensitive (`Aa`) & Regex (`.*`) toggles, single Replace, and Replace All.
- **26 Categorized Toolbox Controls:** Expanded the Visual Form Designer toolbox across *Layout & Containers*, *Buttons & Actions*, *Inputs & Selection*, and *Display & Data* (`GroupBox`, `ScrollViewer`, `TabControl`, `ToggleButton`, `LinkButton`, `TextArea`, `PasswordBox`, `NumericUpDown`, `RadioButton`, `ToggleSwitch`, `DatePicker`, `Image`, `Separator`, `TreeView`, `StatusBar`) with full codegen support across C# Avalonia, C++ GTK4, Python PySide6, and Rust egui.
- **Bilingual Localization (English & Turkish):** Complete runtime UI language switching via Settings (`Ctrl+,`).
- **One-Click Self-Updater:** Background GitHub Releases update checker with top-right update button (shown only when a newer version is available) and SHA-256 verification.
- **One-Line Cross-Platform Installers:** Added `scripts/install-windows.ps1` / `uninstall-windows.ps1` (with SHA-256 verification, User PATH setup, and Start Menu shortcut) alongside `scripts/install-linux.sh` / `uninstall-linux.sh`.
- **Automated CI Pipeline (`.github/workflows/ci.yml`):** Enforces `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings`, and `cargo test --workspace --locked` on Linux and Windows.
- **README Showcase Media:** Added interactive `demo.gif`, 1080p60 `demo.mp4`, `split-view.png`, and `welcome.png` under `docs/assets/`.

### Changed
- Improved UI typography, system font loading, high-contrast palettes, toolbox cards, and two-row responsive designer toolbar.
- Hardened Git unicode/path safety, LSP/DAP bounds handling, Avalonia/GTK4 codegen edge cases, and self-updater retries.
- Synchronized workspace, Arch AUR (`PKGBUILD`, `PKGBUILD-bin`, `.SRCINFO*`), and installer scripts to `1.0.0`.

## [1.0.0-rc.1] - 2026-12-19

### Added
- Automated `SHA256SUMS.txt` generation and release asset publishing in `.github/workflows/release.yml` for Windows (`.zip`) and Linux (`.tar.gz`) builds.
- Arch Linux AUR maintenance helper (`packaging/arch/update-aur.sh`) that fetches `SHA256SUMS.txt` from GitHub Releases and updates `PKGBUILD-bin` and `.SRCINFO-bin`.
- Open-source repository standards: `CHANGELOG.md`, `CONTRIBUTING.md`, and GitHub issue templates (`bug_report.md`, `feature_request.md`).
- Resilient config/state loading (`load_from_path_or_default`) with automated tests verifying graceful recovery from empty or corrupted `settings.toml` / `state.toml` files.
- Verified end-to-end 3-template QA across C# Avalonia (`dotnet build`), C++ GTK4 (`clang++ -std=c++20`), and Python PySide6 (`python -m py_compile`).

### Changed
- Moved all phase specifications (`PHASE_2.md`–`PHASE_8.md`) into `docs/phases/` for a clean repository root.
- Synchronized workspace and Arch packaging metadata to `1.0.0-rc.1` (`1.0.0rc1`).

## [0.4.0-beta] - 2026-12-19

### Added
- **Two-Pane Split View (`Ctrl+\`):** Primary/Secondary editor panes with a draggable splitter, focus indicator bar, and simultaneous side-by-side Visual Designer + Code editing.
- **Enhanced Tab Bar UX:** Middle-click close, dirty indicator (`•`), right-click context menu (*Close*, *Close Others*, *Close All*, *Split Right*, *Copy Path*), `Ctrl+Tab` tab cycling, and unsaved-changes confirmation modal on `Ctrl+W`.
- **Welcome Screen & Recent Workspaces (`state.toml`):** Modern empty-state start page with quick-action cards, deduplicated recent workspace history (up to 10 entries with auto-pruning), and persistent panel layout widths/heights.
- **Breadcrumbs & Toast Notifications:** Clickable workspace-relative file breadcrumbs and bottom-right color-coded auto-dismissing toast notifications (`Info`, `Success`, `Warning`, `Error`).

### Fixed
- Replaced unsupported egui Unicode glyphs with cross-platform labels and crisp vector icons across Git, Designer, Explorer, Status Bar, and Terminal panels.
- Added MIT `LICENSE` file and verified zero `.unwrap()` / blocking I/O calls in `ide-ui`.

## [0.3.0-alpha] - 2026-12-19

### Added
- **Built-in Async Git Client (`ide-git`):** Asynchronous `git` CLI wrapper (`status --porcelain=v2 --branch`, `diff`, `stage`/`unstage`/`stage_all`/`discard`, `commit`, `push`, `pull`, `list_branches`, `checkout`, `init`), left-panel Source Control tab, read-only colored Diff viewer, and status-bar branch indicator.
- **Persistent Settings Panel (`Ctrl+,`):** Saved to `~/.config/formix/settings.toml` / `%APPDATA%\formix\settings.toml` with `Dark`, `Light`, and `HighContrast` themes, font sizes, UI scale, tab width, line numbers, word wrap, auto-save, and designer defaults.
- **Python (PySide6 / Qt6) Support:** `tree-sitter-python` syntax highlighting, `profiles/python.toml` (`pyright-langserver`), `PythonPySide6Generator` (`main_form_ui.py` + protected `main_form.py`), New Project Wizard template, and `python` ↔ `python3` runner fallback.
- **Arch Linux AUR Packaging:** Source (`PKGBUILD`) and prebuilt binary (`PKGBUILD-bin`) packages with `.SRCINFO` templates and `packaging/arch/README.md`.

## [0.2.0-alpha] - 2026-12-19

### Added
- **Responsive Visual Designer v2:** `StackPanel`, `Grid`, `Slider`, `ListBox`, `ComboBox.selected_index`, `LayoutProps` (`anchor`, `dock`, `grid_row`, `grid_col`, `margin`), multi-select (`Shift+Click` & marquee), group drag, `Ctrl+C`/`Ctrl+V`, alignment toolbar, and live color picker.
- **Command Palette & Instant Search:** `Ctrl+Shift+P` Command Palette, `Ctrl+P` Quick Open (background indexed), and `Ctrl+Shift+F` Regex/case-sensitive workspace search.
- **Integrated DAP Debugger (`ide-dap`):** Universal async stdio DAP client (`lldb-dap`, `netcoredbg`), clickable red breakpoint gutter, paused-line highlight, Debug toolbar (`Ctrl+F5`, `F5`, `F10`, `F11`, `Shift+F11`, `Shift+F5`), and Debug panel (Locals & Call Stack).

## [0.1.0-alpha] - 2026-12-19

### Added
- Modular Rust Cargo workspace (`ide-core`, `ide-fs`, `ide-editor`, `ide-lsp`, `ide-runner`, `ide-designer`, `ide-codegen`, `ide-ui`).
- Data-driven `profiles/*.toml` for C, C++, and C# with incremental `tree-sitter` syntax highlighting and universal async JSON-RPC 2.0 LSP (`clangd`, `csharp-ls`).
- Drag-and-drop Visual Form Designer with `.uidesign.json` IR, C# Avalonia & C++ GTK4 code generators (with strict user-file protection), double-click event binding, New Project Wizard, embedded `portable-pty` terminal, console-less Windows release binary, and GitHub Actions release CI.
