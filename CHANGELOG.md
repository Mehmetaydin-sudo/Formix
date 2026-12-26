# Changelog

All notable changes to **Formix** are documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [1.8.0] - 2026-12-26

### Added
- **Editor & IDE Classics (`ide-editor`, `ide-fs`, `ide-core`, `ide-ui`):**
  - Added **Go to Line:Column (`Ctrl+G`)**, **Go to Symbol (`Ctrl+Shift+O`)**, **Toggle Line Comment (`Ctrl+/`)**, **Zen Mode (`F11`)**, and **Workspace Search & Replace (`Ctrl+Shift+H`)**.
  - Added **5 Developer Themes** alongside Dark/Light/High Contrast: **Tokyo Night**, **Catppuccin Mocha**, **Dracula**, **Nord**, and **Gruvbox Dark** (`ThemeMode` + `ThemePalette` + `SyntaxPalette`).
  - Added **Project-Level `.formix.toml` Workspace Configuration** (`WorkspaceConfig`) loaded automatically on workspace open.
  - Added **Explorer Right-Click CRUD** (*Rename*, *Duplicate*, *New Folder Here*, *Copy Path*, *Delete*).
- **Git Commit History (`ide-git`, `ide-ui`):**
  - Added `ide_git::log` and `ide_git::show_commit_diff` plus collapsible **📜 Commit History** in the Git panel (click any commit to inspect its colored diff).
- **Visual Designer Power Tools (`ide-designer`, `ide-ui`):**
  - Added **Group Selected into Panel (`Ctrl+G`)**, **Ungroup Container (`Ctrl+Shift+G`)**, and **Match Width / Match Height / Same Size (`=W` / `=H`)** toolbar & keyboard actions.
  - Added **Pixel Rulers** along the top and left edges of the visual form canvas (toggleable via *Rulers*).
  - Added **WCAG 2.1 Accessibility Contrast Auditor** (`wcag_contrast_ratio`, `W005`/`W006`) inside `FormDesign::audit_design()`.
  - Added **Semantic Visual Form Diff (`diff_form_designs`)** and **Multi-Form Navigation Flow Graph (`build_navigation_graph`)** with an interactive visual **🔀 Flow Graph** modal in the IDE.
- **Headless `formix-cli` Superpowers (`ide-cli`):**
  - Added `formix-cli init <ProjectName> --template <target_id>` (scaffolds any of all 10 targets from terminal), `formix-cli diff <old> <new> [--json]`, and `formix-cli graph <dir> [--json]`.

## [1.7.0] - 2026-12-26

### Added
- **10th Built-in Codegen Target — Rust `Iced 0.13` (`rust_iced`, `ide-codegen`):**
  - Added `RustIcedGenerator` generating Elm Architecture code (`Message` enum, `State`, `Tokens`, `Model`, `validate()`, `view()` across all 32 controls) in `src/<form>_ui.rs` with protected `update()` user logic in `src/<form>.rs`, plus `ProjectTemplateKind::RustIced` in the New Project Wizard.
- **`formix-cli watch` & Bidirectional Code → Canvas Sync (`ide-designer`, `ide-cli`):**
  - Added `formix-cli watch <path> --target <id> [--out <dir>] [--interval-ms <ms>] [--once]` for external editors (VS Code / Neovim / Zed) to auto-regenerate UI code on `.uidesign.json` saves.
  - Added `sync_code_to_design` (`ide-designer/src/code_sync.rs`) and `formix-cli sync <view> --form <form.uidesign.json>` to non-destructively sync edited labels, placeholders, aria-labels, and window titles from HTML/TSX/Svelte/Slint back into `.uidesign.json`.
- **IDE UI Bridges — Design Tokens Import, i18n Editor, Responsive Breakpoints & Preview States (`ide-ui`):**
  - Added inline **Import CSS Variables / Figma Tokens JSON** box inside the Inspector's *Design Tokens* section.
  - Added **Form `i18n_strings` Editor** inside the Inspector and a live **Locale Switcher** inside Live Preview.
  - Added **Responsive Breakpoint Simulation** (`Auto` / `Mobile 390` / `Tablet 768` / `Desktop`) and **UI State Switcher** (`Ready` / `Loading` / `Empty` / `Error`) in Live Preview, plus compact-hidden dimming on the visual canvas.
- **Geometric Vector Icon Renderer (`ide-ui`):**
  - Upgraded `WidgetKind::Icon` canvas painting from text badges to crisp geometric vector shapes for 25+ curated built-in icons (`search`, `home`, `user`, `settings`, `check`, `plus`, `trending-up`, `mail`, `bell`, `lock`, `play`, `pause`, `download`, `upload`, `folder`, `file`, `calendar`, `clock`, etc.).
- **SwiftUI & Jetpack Compose CLI Plugins, Online Playground & PR Audit Action:**
  - Added starter CLI plugins `plugins/swiftui-starter` (`swiftui_swift`) and `plugins/compose-starter` (`kotlin_compose`) alongside `vue3-starter`.
  - Added zero-install **Formix Online Playground** (`docs/site/playground.html`) linked from `docs/site/index.html`, reusable PR audit workflow (`docs/formix-design-audit-action.yml`), and refreshed `docs/LAUNCH_POSTS.md` for `v1.7.0`.

### Fixed
- Fixed `plugins/vue3-starter/generate.py` nested widget line flattening (`render_widget` list join).

## [1.6.0] - 2026-12-26

### Added
- **9th Built-in Codegen Target — Svelte 5 + TypeScript + Tailwind CSS (`ide-codegen`, `profiles/svelte.toml`):**
  - Added `SvelteTailwindGenerator` (`svelte_tailwind`) emitting modern Svelte 5 Runes (`$state`, `$props`), CSS custom properties from `DesignTokens`, `validateForm()`, `i18n_strings`, `navigate_to` routing, all **32 controls**, and protected user logic stub (`src/<FormName>Handlers.ts`).
  - Added `ProjectTemplateKind::SvelteTailwind` in the New Project Wizard (`Vite + Svelte 5 + TypeScript + Tailwind CSS`) and `profiles/svelte.toml` (`svelteserver` LSP).
- **Interactive Multi-Form Live Preview Navigation (`ide-ui`):**
  - Clicking `Button` or `LinkButton` controls with `navigate_to` inside **Live Preview** now resolves and loads target `.uidesign.json` forms in the workspace with a live breadcrumb trail and `← Back` navigation stack.
- **Design Tokens / CSS Variables Importer (`ide-designer`, `ide-cli`):**
  - Added `import_tokens_auto`, `import_tokens_from_css`, and `import_tokens_from_json` supporting CSS Custom Properties (`:root { --primary: ...; }`) and W3C DTCG / Figma Tokens Studio JSON (`$value` / `value`).
  - Added `formix-cli tokens <tokens.css|tokens.json> --form <form.uidesign.json> [--out <out.uidesign.json>]` and `formix-cli targets --json`.
- **Analytics Dashboard Multi-Form Example (`examples/analytics-dashboard/`):**
  - Added `MainForm.uidesign.json` and `SettingsForm.uidesign.json` showcasing `Card`, `Icon`, `Chart`, `DataGrid`, `DesignTokens`, `i18n_strings`, and bidirectional `navigate_to` routing.

### Changed
- **Deep Architecture Modularization (`ide-ui`, `ide-designer`):**
  - Split `app.rs` (`app/actions.rs`, `app/events.rs`, `app/modals.rs`), `panels/designer.rs` (`canvas.rs`, `paint.rs`), `panels/editor.rs` (`find.rs`, `layout.rs`), `panels/inspector.rs` (`code_props.rs`), `worker.rs` (`ai_client.rs`, `git_worker.rs`, `highlight.rs`), and `ide-designer/src/document.rs` (`layout.rs`, `tree_ops.rs`).
- **Expanded Workspace Test Suite & 9-Target E2E Verification:**
  - Expanded automated coverage across `ide-cli`, `ide-codegen`, `ide-core`, `ide-dap`, `ide-designer`, `ide-fs`, `ide-git`, and `ide-ui`, including `examples/` validation regression tests and 9-target 32-widget E2E verification.

## [1.5.0] - 2026-12-24

### Added
- **Headless `formix-cli` Binary (`crates/ide-cli`):**
  - Full CI/CD and external-editor command-line tool: `formix-cli generate`, `validate`, `export` (`svg`/`md`), `import` (auto-detecting HTML / Qt `.ui` / XAML), `targets`, and `doctor`, bundled alongside `formix` in Windows, Linux, and macOS release archives.
- **Designer v3 — 32 Controls, Multi-Form Routing, Form i18n, Responsive Rules & Linked Components (`ide-designer`, `ide-codegen`, `ide-ui`):**
  - Added 4 data & presentation controls across the visual canvas, Live Preview, SVG/Markdown export, and **all 8 built-in code generators**: **`Card`** (elevated container), **`DataGrid`** (multi-column table), **`Chart`** (Bar/Line/Pie series), and **`Icon`** (25 curated built-in vector icon names).
  - Added **`navigate_to`** multi-form routing, **`ResponsiveRules`** (`hide_on_compact`, min bounds, flex grow), **Form-Level `i18n_strings`** string tables, **Linked Master Component Sync** (`component_ref` + `sync_instances_in_doc`), and **`FormDesign::audit_design()`** static schema/accessibility/routing audit with click-to-select modal.
- **Multi-Format Reverse UI Importer (`ide-designer`, `ide-ui`):**
  - Expanded reverse import to auto-detect and convert **HTML**, **Qt Designer `.ui` (XML)**, and **Avalonia / WPF `.axaml` / `.xaml`** layouts into editable `.uidesign.json` forms.
- **Toolchain Doctor, Project Test Runner & Clickable Compiler Links (`ide-core`, `ide-runner`, `ide-ui`):**
  - Added **Toolchain Doctor** (`Tools → Toolchain Doctor...` / `formix-cli doctor`) probing 14 SDKs, LSP servers, and DAP debuggers with detected versions and bilingual install hints.
  - Added **`Ctrl+Shift+T` Test Runner** auto-detecting `cargo test`, `dotnet test`, `flutter test`, `npm test`, `pytest`, and `ctest`.
  - Made `file:line:col` compiler/test diagnostics in the **Output** panel clickable to jump directly to the file and line in the editor (supporting Rust, C/C++, C#, Python, Dart, and TS formats).
- **AI Code Assistant & AI Git Commit Generator (`ide-ui`):**
  - Added **`Tools → AI Code Assistant...`** (uses active LSP diagnostic + active `.uidesign.json` widget context to propose fixes or event handler logic with one-click insert/copy).
  - Added **`✨ AI`** button in the Git panel to generate Conventional Commit messages from current changes (instant offline fallback + live Ollama/Gemini/OpenAI support).
- **UI Modularization (`app_v15.rs`) & Documentation Sync:**
  - Extracted v1.5.0 modals, output link parser, and offline commit heuristics into `crates/ide-ui/src/app_v15.rs`, and synchronized `README.md`, `docs/PLUGIN_API.md`, and `docs/site/index.html`.

### Fixed
- Suppressed MSVC `STL1000` compiler/STL version mismatch during Windows `clang++` C++20 syntax-check tests (`-D_ALLOW_COMPILER_AND_STL_VERSION_MISMATCH`) so Windows CI passes cleanly on Visual Studio 18 + Clang 20 runners.

## [1.4.0] - 2026-12-24

### Added
- **End-to-End Data Binding, Validation & Design Tokens Across All 8 Targets:**
  - Added `DesignTokens` (Primary, Surface, Text, Accent, Danger colors, border radius, font scale, Dark/Light presets), `ValidationRule` (`required`, `min_length`, `max_length`, `pattern`, `error_message`), `accessible_name`, `locked`, `tab_index`, and `image_path` to `.uidesign.json`.
  - Wired typed Data Models (`model_fields` + `bind_field`), validation helpers, and design tokens into **all 8 built-in code generators** (C# Avalonia `INotifyPropertyChanged`, C++ GTK4, Python PySide6 `@dataclass`, Rust egui, Rust Slint `ThemeTokens` + `in-out property`, Web HTML5/CSS3/JS, React+Tailwind, and Flutter).
- **8th Built-in Target — Flutter (Dart / Material 3) (`ide-codegen` + `profiles/flutter.toml`):**
  - Generates `lib/<form>_view.dart` + protected `lib/<form>.dart`, Material 3 `ThemeData` tokens, `TextFormField` validators, `Semantics` accessibility wrappers, and a runnable `Flutter Cross-Platform App` template in the New Project Wizard.
- **Reference External CLI Codegen Plugin (`plugins/vue3-starter.toml` + `plugins/vue3-starter/generate.py`):**
  - Ready-to-use Vue 3 `<script setup>` plugin demonstrating Formix's external CLI plugin protocol, plus an **Installed Codegen Plugins** viewer inside Settings (`Ctrl+,`).
- **Iterative AI Form Refinement & Vision Image-to-Form (`ide-designer` + `ide-ui`):**
  - Refine the currently open form iteratively (*Refine current form* mode) both offline and via Ollama/Gemini/OpenAI without losing existing widgets or event handlers, plus attach PNG/JPG/WebP wireframes for multimodal Vision generation.
- **Vector SVG & Markdown Spec Export + Canvas Layer Controls (`ide-designer` + `ide-ui`):**
  - One-click **SVG** vector export and **MD** form specification export directly from the Designer toolbar, **Tab Order** visual overlay + auto-assignment, Document Outline **Lock (`🔒`) / Visibility (`👁`)** toggles, and Z-order stepping.
- **Live Preview v2 (`ide-ui`):**
  - Added live **✓ Validate** button with inline validation error banners and a real-time **Live Data Model** state inspector.
- **13-Language Syntax Highlighting, Multi-Cursor (`Ctrl+D`), Git Gutter & Code Minimap (`ide-editor`, `ide-git`, `ide-ui`):**
  - Added fast O(n) lexical highlighting for **TypeScript/TSX, JavaScript/JSX, HTML, CSS, JSON, TOML, Slint, and Dart** alongside incremental tree-sitter for C/C++/C#/Python/Rust.
  - Added `Ctrl+D` multi-cursor selection & batch replacement, per-line **Git Gutter** diff markers, and a clickable right-hand **Code Minimap**.
- **Runner Parity, Multi-Tab Terminal & VT Screen Buffer (`ide-runner`, `ide-ui`):**
  - Added `F5` Build/Run auto-detection for **React/Node (`package.json`)**, **Flutter (`pubspec.yaml`)**, and **Static Web (`index.html`)**, plus multi-tab PTY terminals (`+` / `×`) and `VtScreenBuffer`.
- **LSP & DAP Extensions (`ide-lsp`, `ide-dap`, `ide-editor`):**
  - Added LSP **Find All References (`Shift+F12`)**, **Code Actions (`Ctrl+.`)**, and **Signature Help**; DAP **Watch Expressions (`evaluate`)**, **Conditional Breakpoints**, and Python `debugpy` profile support.
- **Automatic Crash Recovery (`ide-core`) & UI Modularization (`app_theme.rs`):**
  - Atomic draft snapshots for unsaved code buffers with one-click startup recovery after unexpected shutdowns, plus golden snapshot codegen tests across all 8 targets.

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
