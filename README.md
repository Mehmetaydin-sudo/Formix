# Formix

[![CI](https://github.com/Mehmetaydin-sudo/Formix/actions/workflows/ci.yml/badge.svg)](https://github.com/Mehmetaydin-sudo/Formix/actions/workflows/ci.yml)
[![Release](https://github.com/Mehmetaydin-sudo/Formix/actions/workflows/release.yml/badge.svg)](https://github.com/Mehmetaydin-sudo/Formix/actions/workflows/release.yml)
[![Version](https://img.shields.io/badge/Version-v1.8.0-brightgreen.svg)](CHANGELOG.md)
[![License: MIT](https://img.shields.io/badge/License-MIT-blue.svg)](LICENSE)
[![Rust](https://img.shields.io/badge/Built%20with-Rust-orange.svg)](https://www.rust-lang.org/)

**Formix** is a high-performance, modular **Universal IDE & Drag-and-Drop Visual Form Designer** written from scratch in Rust. Inspired by Visual Studio's form designer workflow and Zed's keyboard-first speed, Formix separates visual UI design into a language-agnostic **JSON UI Intermediate Representation (`.uidesign.json`)** and generates clean native framework code without ever overwriting your handwritten business logic.

Built for **Windows 10/11**, **Linux (Wayland-first with X11 support)**, and **macOS (Apple Silicon)**.

---

## Screenshots & Demo

![Formix Demo](docs/assets/demo.gif)

> *Full 1080p60 recording: [`docs/assets/demo.mp4`](docs/assets/demo.mp4)*

| Split View (Designer + Live Code) | Welcome & Recent Workspaces |
| :---: | :---: |
| ![Split View](docs/assets/split-view.png) | ![Welcome Screen](docs/assets/welcome.png) |

---

## Key Features

* **Responsive Visual Form Designer v3 (`ide-designer`):**
  * **32 categorized controls** across *Layout & Containers* (`Panel`, `StackPanel`, `Grid`, `GroupBox`, `ScrollViewer`, `TabControl`, `Card`, `MenuBar`, `ToolBar`), *Buttons & Actions* (`Button`, `ToggleButton`, `LinkButton`), *Inputs & Selection* (`TextBox`, `TextArea`, `PasswordBox`, `NumericUpDown`, `CheckBox`, `RadioButton`, `ToggleSwitch`, `ComboBox`, `DatePicker`), and *Display & Data* (`Label`, `Image`, `Icon`, `Separator`, `Slider`, `ProgressBar`, `ListBox`, `DataGrid`, `Chart`, `TreeView`, `StatusBar`).
  * **✨ AI Prompt-to-Form, Iterative Refinement & Vision Image-to-Form** (works offline in English & Turkish, or connects to local **Ollama**, **Google Gemini**, or **OpenAI** APIs), **▶ Instant Live Preview** with validation & live data model inspector, **Linked Master Components** (`.formix-components.json` with one-click instance sync), **Multi-Form Routing (`navigate_to`)**, **Form-Level i18n String Tables**, **Responsive Breakpoint Rules**, **Static Design Audit**, **Multi-Format Reverse Importer (HTML / Qt `.ui` / Avalonia & WPF XAML)**, SVG/Markdown spec export, Undo/Redo, and Document Outline.
* **Multi-Language Safe Code Generation (`ide-codegen` + `formix-cli`):**
  * **10 built-in generators** behind an extensible `CodeGenerator` trait:
    * **C# (Avalonia UI):** `FormName.designer.cs` + protected `FormName.cs`
    * **C++ (GTK4):** `form_name_ui.hpp` + protected `form_name.cpp`
    * **Python (PySide6 / Qt6):** `main_form_ui.py` + protected `main_form.py`
    * **Rust (`egui` / `eframe`):** `src/main_form_ui.rs` + protected `src/main_form.rs`
    * **Rust (`Iced 0.13`):** `src/main_form_ui.rs` (`Message`/`view`) + protected `src/main_form.rs` (`update`)
    * **Rust (`Slint`):** `ui/main_form.slint` + protected `src/main_form.rs`
    * **Web (`HTML5 / CSS3 / JS`):** `main_form.html` + protected `main_form.js`
    * **React + Tailwind (`TSX`):** `src/MainFormView.tsx` + protected `src/MainForm.tsx`
    * **Svelte 5 + Tailwind (`.svelte`):** `src/MainFormView.svelte` + protected `src/MainFormHandlers.ts`
    * **Flutter (`Dart / Material 3`):** `lib/main_form_view.dart` + protected `lib/main_form.dart`
    * **External CLI Plugins (`plugins/*.toml`):** Ships with ready-to-use **Vue 3**, **SwiftUI**, and **Jetpack Compose (Kotlin)** starter plugins; add any custom target in any language ([Plugin API](docs/PLUGIN_API.md)).
  * **Headless `formix-cli` binary:** Run `formix-cli init`, `generate`, `watch`, `sync`, `diff`, `graph`, `validate`, `export`, `import`, `tokens`, `targets`, and `doctor` directly from CI/CD pipelines or external editors (VS Code / Neovim / Zed). Includes reusable [PR Design Audit GitHub Action](docs/formix-design-audit-action.yml) and [Online Playground](https://mehmetaydin-sudo.github.io/Formix/playground.html).
  * **AI Code Assistant, Toolchain Doctor & Test Runner (`Ctrl+Shift+T`):** Built-in **Toolchain Doctor** modal detects installed SDKs/LSPs/DAPs, **clickable `file:line` error links** in Build/Test output, **AI Fix Diagnostic / Handler Helper** in the editor, and **✨ AI Commit Message** generation in the Git panel.
  * Strictly separates auto-generated designer files from user logic — existing user files are **never overwritten**.
  * **Visual Studio Double-Click Shortcut:** double-clicking a control auto-binds its primary event, regenerates code, and opens your user code file in a tab.
* **Command Palette, Quick Open, Workspace Search & In-Editor Find/Replace (`ide-fs`, `ide-ui`):**
  * **`Ctrl+Shift+P` Command Palette** with fuzzy matching and shortcut labels.
  * **`Ctrl+P` Quick Open** backed by an asynchronous workspace file index (ignoring `.git`, `target`, `bin`, `obj`, `node_modules`).
  * **`Ctrl+Shift+F` Workspace Text Search** and **`Ctrl+F` / `Ctrl+H` In-Editor Find & Replace** with Case-Sensitive (`Aa`) and Regex (`.*`) support.
* **Built-in Async Git Client (`ide-git`), Bilingual i18n, Self-Updater & Persistent Settings (`ide-core`):**
  * Left-panel **Git (Source Control)** tab with branch switcher, **Create Branch**, **Stash / Pop**, Pull/Push, Commit box, Staged/Unstaged/Untracked lists (`+` Stage, `-` Unstage, `↺` Discard), read-only colored **Diff** viewer, `git init` onboarding, and status-bar branch indicator (`⎇ main`).
  * **`Ctrl+,` Settings Panel** saved to `~/.config/formix/settings.toml` / `%APPDATA%\formix\settings.toml` (Language **English / Türkçe**, Theme `Dark`/`Light`/`HighContrast`, font sizes, UI scale, tab width, line numbers, word wrap, auto-save, designer grid/snap/auto-codegen).
  * **One-Click Self-Updater:** Checks GitHub Releases in the background and upgrades with SHA-256 checksum verification when a newer release is available.
* **Incremental Tree-sitter Highlighting, Modern Ergonomics & Universal LSP/DAP (`ide-editor`, `ide-lsp`, `ide-dap`):**
  * `ropey` multi-tab buffer with incremental `tree-sitter` highlighting (**C, C++, C#, Python, Rust**), multi-line `Tab`/`Shift+Tab` indent, `Alt+↑/↓` line move, `Shift+Alt+↓` line duplicate, smart auto-closing brackets/quotes, and fold-region gutter indicators (`▾`).
  * Async JSON-RPC 2.0 LSP client (`clangd`, `csharp-ls`, `pyright-langserver`, `rust-analyzer`) with diagnostics, hover tooltips, autocomplete, **Go to Definition (`F12`)**, **Rename Symbol (`F2`)**, and **Format Document (`Shift+Alt+F`)**.
  * Integrated **DAP Debugger** (`lldb-dap`, `netcoredbg`) with clickable red breakpoint gutter, paused-line highlight, Debug toolbar (`Ctrl+F5`, `F5`, `F10`, `F11`, `Shift+F11`, `Shift+F5`), and **Debug** panel (Locals & Call Stack).
* **Split View, Modern Tab Bar, Welcome Screen & Toasts (`ide-ui`, `ide-core`):**
  * **Two-Pane Split View (`Ctrl+\`)** with resizable splitter and focus indicator — edit `MainForm.uidesign.json` visually on the left while viewing/editing `MainForm.cs`, `main_form.cpp`, `main_form.py`, or `src/main_form.rs` live on the right.
  * Middle-click close, dirty indicator (`•`), right-click tab context menu (*Close*, *Close Others*, *Close All*, *Split Right*, *Copy Path*), `Ctrl+Tab` cycling, and dirty-buffer confirmation on `Ctrl+W`.
  * **Formix Welcome Screen** with quick-action cards & **Recent Workspaces** (persisted to `state.toml` along with panel widths/heights), clickable **Breadcrumbs**, and auto-dismissing **Toast Notifications**.
* **One-Click Build & Run + Embedded PTY Terminal + New Project Wizard (`ide-runner`):**
  * Automatic project detection for `.csproj` (`dotnet build`/`run`), `CMakeLists.txt` (`cmake`), Python (`main.py`), and `Cargo.toml` (`cargo build`/`run`), plus embedded `portable-pty` shell.
  * One-click scaffolding for runnable **C# Avalonia Desktop (.NET 8)**, **C++ GTK4 Desktop (CMake)**, **Python PySide6 Desktop (Qt6)**, and **Rust egui Desktop (eframe)** projects.

---

## Architecture (11-Crate Modular Workspace)

```text
Formix/
├── profiles/                # Data-driven TOML profiles (c, cpp, csharp, flutter, python, react, rust, slint, svelte, web)
├── plugins/                 # External CLI codegen plugins (vue3-starter, swiftui-starter, compose-starter)
├── scripts/                 # One-line Windows (.ps1), Linux (.sh) & macOS (.sh) installers
├── packaging/               # Arch Linux AUR, Windows Winget, Homebrew & .desktop manifests
└── crates/
    ├── ide-core/            # Persistent AppSettings, i18n, Toolchain Doctor, Crash Recovery, updater, themes
    ├── ide-fs/              # PathBuf tree, safe I/O, notify watcher, fuzzy/Regex search
    ├── ide-editor/          # Ropey buffer, multi-cursor, breakpoints, tabs, 13-lang syntax highlighting
    ├── ide-lsp/             # Async JSON-RPC 2.0 stdio client, F12/F2/Shift+F12/Ctrl+./Format
    ├── ide-dap/             # Async Debug Adapter Protocol client (lldb-dap / netcoredbg / debugpy)
    ├── ide-git/             # Async Git CLI client (status, diff, gutter markers, branch, stash, blame)
    ├── ide-runner/          # Build/Run/Test auto-detection, VT screen buffer, multi-tab PTY terminal
    ├── ide-designer/        # FormDesign IR, 32 widgets, DataGrid/Chart/Card/Icon, i18n, routing, HTML/Qt/XAML import
    ├── ide-codegen/         # CodeGenerator trait, 10 built-in targets + CLI plugin loader
    ├── ide-cli/             # Headless `formix-cli` binary (generate, watch, sync, validate, export, import, tokens, targets, doctor)
    └── ide-ui/              # eframe/egui desktop shell, Split View, Live Preview, AI Assistant & modals
```

---

## Roadmap

- [x] **Phase 1:** Modular Cargo workspace, data-driven `profiles/*.toml`, file explorer (`ide-fs`), `ropey` multi-tab editor (`ide-editor`), and embedded `portable-pty` terminal (`ide-runner`).
- [x] **Phase 2:** Incremental `tree-sitter` highlighting (C/C++/C#), universal async JSON-RPC 2.0 LSP client (`clangd` & `csharp-ls`), live diagnostics/autocomplete, and one-click Build/Run/Stop.
- [x] **Phase 3:** Drag-and-drop Visual Form Designer (`ide-designer`), 8-handle resizing, snap-to-grid, alignment guides, Document Outline, Properties & Events Inspector, and `.uidesign.json` IR.
- [x] **Phase 4:** Extensible `ide-codegen` engine with **C# Avalonia UI** & **C++ GTK4** generators, strict user-file protection, Auto-Generate on Save, and double-click event binding.
- [x] **Phase 5:** Runnable **New Project Wizard**, `.csproj`/`CMakeLists.txt` runner detection, console-less Windows release binary, Arch Linux `PKGBUILD` + `.desktop`, and GitHub Actions release pipeline.
- [x] **Phase 6:** Responsive Designer v2 (`StackPanel`, `Grid`, `Slider`, `ListBox`, `LayoutProps`, multi-select/marquee, alignment toolbar, color picker), Command Palette (`Ctrl+Shift+P`), Quick Open (`Ctrl+P`), Workspace Search (`Ctrl+Shift+F`), and integrated DAP Debugger (`ide-dap`).
- [x] **Phase 7:** Built-in Async Git Client (`ide-git`) with colored Diff viewer, persistent `Ctrl+,` Settings Panel (`Dark`/`Light`/`HighContrast`), **Python (`tree-sitter-python` + PySide6)** profile/codegen/template, and Arch Linux AUR **`formix` & `formix-bin`** packaging.
- [x] **Phase 8 (`v0.4.0-beta`):** Two-pane **Split View (`Ctrl+\`)**, enhanced Tab Bar (middle-click, right-click menu, `Ctrl+Tab`, dirty-close confirmation `Ctrl+W`), **Welcome Screen** with **Recent Workspaces** & persistent panel layout (`state.toml`), clickable **Breadcrumbs**, and **Toast Notifications**.
- [x] **`v1.0.0-rc.1` (Release Candidate):** Automated `SHA256SUMS.txt` release checksums, AUR `update-aur.sh` helper, 3-template E2E QA (C# Avalonia, C++ GTK4, Python PySide6), resilient config/state recovery, `CHANGELOG.md`, `CONTRIBUTING.md`, and GitHub issue templates.
- [x] **`v1.0.0` (General Availability):** **Rust (`egui` / `eframe`)** codegen + template + `tree-sitter-rust` + `Cargo.toml` runner, **26 categorized designer controls**, **drag-into-container reparenting**, **in-editor Find & Replace (`Ctrl+F` / `Ctrl+H`)**, **EN/TR localization**, **one-click self-updater**, **Windows & Linux one-line installers**, and **GitHub Actions CI**.
- [x] **`v1.1.0`:** **Web (`HTML5/CSS3/JS`)** 5th codegen target, **`MenuBar` & `ToolBar`** (28 controls), **✨ AI Prompt-to-Form Generator**, **Form Templates + Multi-Form Switcher + Viewport/Theme Preview**, **LSP Go-to-Definition (`F12`) / Rename (`F2`) / Format (`Shift+Alt+F`)**, **editor ergonomics & fold indicators**, and **macOS (arm64) release & installer**.
- [x] **`v1.2.0`:** **AI Form Generator v2 (Ollama / Gemini / OpenAI)**, **▶ Zero-Compile Live Interactive Preview**, **Reusable Custom Components Library**, **Git Create Branch + Stash/Pop + Blame**, **interactive gutter fold toggles**, **GitHub Pages site**, **Winget & Homebrew manifests**, and **5-target E2E CI**.
- [x] **`v1.3.0`:** **Native Formix App Icon** (Windows/Linux/macOS), **React+Tailwind (TSX) & Rust Slint** (7 built-in targets), **HTML → `.uidesign.json` Reverse Importer**, **External CLI Codegen Plugin API**, **Data Binding (`bind_field`)**, **`examples/` Gallery**, and **automated multi-PM hash sync**.
- [x] **`v1.4.0`:** **End-to-End Data Binding, Validation & Design Tokens** across all **8 built-in targets (adding Flutter / Dart Material 3)**, **Vue 3 starter CLI plugin**, **Iterative AI Refinement & Vision Image-to-Form**, **SVG/Markdown Export**, **Tab Order / Lock / Hide**, **13-language highlighting**, **Multi-Cursor (`Ctrl+D`)**, **Git Gutter & Code Minimap**, **Multi-Tab Terminal**, **LSP References/Code Actions & DAP Watch/Conditional Breakpoints**, and **Crash Recovery**.
- [x] **`v1.5.0`:** **Headless `formix-cli`** (`generate`, `validate`, `export`, `import`, `targets`, `doctor`), **32 Designer Controls** adding **`DataGrid`**, **`Chart`** (Bar/Line/Pie), **`Card`**, and **`Icon`** across all 8 targets, **Multi-Format Reverse Importer** (**HTML + Qt `.ui` XML + Avalonia/WPF XAML**), **Multi-Form Routing (`navigate_to`)**, **Form-Level i18n String Tables**, **Linked Master Component Sync**, **Static Form Design Audit**, **Toolchain Doctor Modal**, **Project Test Runner (`Ctrl+Shift+T`)**, **Clickable `file:line` Output Links**, **AI Code Assistant**, and **AI Git Commit Message Generator**.
- [x] **`v1.6.0`:** **Svelte 5 + TypeScript + Tailwind CSS (`svelte_tailwind`)** 9th built-in target (Runes `$state`/`$props`, all 32 widgets, `ProjectTemplateKind::SvelteTailwind`, `profiles/svelte.toml`), **Interactive Multi-Form Live Preview Navigation** (`navigate_to` route resolution, breadcrumb trail & `← Back` stack), **Design Tokens Importer** (CSS Custom Properties + W3C DTCG / Figma Tokens Studio JSON + `formix-cli tokens`), **`examples/analytics-dashboard`** multi-form v1.5+ gallery, deep UI/designer modularization (`app/*`, `designer/*`, `document/*`, `editor/*`, `inspector/*`, `worker/*`), and **110+ automated tests**.
- [x] **`v1.7.0`:** **Rust `Iced 0.13` (`rust_iced`)** 10th built-in target (Elm Architecture `Message`/`update`/`view` + project template), **`formix-cli watch` & Bidirectional Code → Canvas Sync (`formix-cli sync`)**, **Inspector Design Tokens CSS/JSON Import & `i18n_strings` Editor**, **Live Preview UI States (`Ready`/`Loading`/`Empty`/`Error`), Responsive Breakpoints (`Mobile`/`Tablet`/`Desktop`) & Locale Switcher**, **Geometric Vector Icon Renderer**, **SwiftUI & Jetpack Compose CLI Plugins**, **Online Browser Playground (`docs/site/playground.html`)**, and **PR Design Audit GitHub Action**.
- [x] **`v1.8.0`:** **Go to Line (`Ctrl+G`)**, **Go to Symbol (`Ctrl+Shift+O`)**, **Toggle Comment (`Ctrl+/`)**, **Zen Mode (`F11`)**, **Workspace Search & Replace (`Ctrl+Shift+H`)**, **5 New Developer Themes** (**Tokyo Night**, **Catppuccin Mocha**, **Dracula**, **Nord**, **Gruvbox**), **`.formix.toml` Workspace Config**, **Explorer Right-Click CRUD**, **Git Commit History (`git log` + commit diff)**, **Designer Pixel Rulers**, **Group/Ungroup (`Ctrl+G`/`Ctrl+Shift+G`) & Match Width/Height**, **WCAG 2.1 Contrast Audit**, **Semantic Visual Form Diff (`formix-cli diff`)**, **Multi-Form Navigation Flow Graph (`formix-cli graph` + IDE modal)**, and **`formix-cli init`**.

---

## Installation & Quick Start

### Prerequisites
* **Rust** (stable toolchain via [rustup](https://rustup.rs/), required only when building from source)
* **Optional toolchains for your target languages:**
  * **C / C++:** `clang` / `clangd` / `lldb-dap` / `cmake` (and `gtk4` + `pkg-config` for C++ GTK4 GUI apps)
  * **C#:** `.NET 8+ SDK` (`dotnet`), `csharp-ls` (`dotnet tool install -g csharp-ls`), `netcoredbg`
  * **Python:** `python` / `python3`, `PySide6` (`pip install PySide6`), `pyright` (`pyright-langserver`)
  * **Rust:** `cargo` / `rustc`, `rust-analyzer` (for LSP diagnostics & completion)

### Windows 10 / 11
**One-line install** (PowerShell, no admin or Rust toolchain required, verifies `SHA256SUMS.txt` automatically):
```powershell
irm https://raw.githubusercontent.com/Mehmetaydin-sudo/Formix/main/scripts/install-windows.ps1 | iex
```
To uninstall later:
```powershell
irm https://raw.githubusercontent.com/Mehmetaydin-sudo/Formix/main/scripts/uninstall-windows.ps1 | iex
```

Or download `formix-windows-x86_64.zip` from [GitHub Releases](https://github.com/Mehmetaydin-sudo/Formix/releases), or build from source:
```powershell
git clone https://github.com/Mehmetaydin-sudo/Formix.git
cd Formix
cargo build --release --locked
```
Launch directly with `Formix.bat` or `target\release\formix.exe` (no console window in release mode). For development with logs enabled, run `cargo run`.

### Arch Linux & Linux (Wayland / X11)
**One-line install** (no root or Rust toolchain required, verifies `SHA256SUMS.txt` automatically):
```bash
curl -fsSL https://raw.githubusercontent.com/Mehmetaydin-sudo/Formix/main/scripts/install-linux.sh | bash
```
To uninstall later:
```bash
curl -fsSL https://raw.githubusercontent.com/Mehmetaydin-sudo/Formix/main/scripts/uninstall-linux.sh | bash
```

Or build an Arch package (`formix-bin` / `formix`) using [`packaging/arch/`](packaging/arch/README.md):
```bash
# Fast prebuilt binary package (no Rust toolchain needed)
cd packaging/arch
makepkg -p PKGBUILD-bin -si

# Or build from source
makepkg -si
```

### macOS (Apple Silicon `arm64`)
**One-line install** (verifies `SHA256SUMS.txt` automatically):
```bash
curl -fsSL https://raw.githubusercontent.com/Mehmetaydin-sudo/Formix/main/scripts/install-macos.sh | bash
```

### Quick Start: Your First Visual Desktop App
1. Launch **Formix** and click **`+ New Project`** / **`+ Yeni Proje`** (`File → New Project...`).
2. Choose **C# Avalonia Desktop (.NET 8)**, **C++ GTK4 Desktop (CMake)**, **Python PySide6 Desktop (Qt6)**, or **Rust egui Desktop (eframe)**, pick a name & folder, and click **Create**.
3. Drag controls from the left **Toolbox** onto `MainForm.uidesign.json`, nest them inside containers by dragging onto `Panel`/`StackPanel`/`Grid`, and customize layout/colors in the **Properties Inspector**.
4. **Double-click** any `Button` to auto-wire its click event and jump straight into `MainForm.cs` / `main_form.cpp` / `main_form.py` / `src/main_form.rs`.
5. Press **`F5`** to run your desktop application!

---

## Documentation & Contributing

* **Release History:** See [`CHANGELOG.md`](CHANGELOG.md) for detailed release notes across all versions (`v0.1.0-alpha` → `v1.8.0`).
* **Website & Docs:** https://mehmetaydin-sudo.github.io/Formix/ ([`docs/site/index.html`](docs/site/index.html))
* **Examples Gallery:** [`examples/`](examples/README.md) (Calculator, Todo Manager, System Monitor)
* **External CLI Plugins:** [`docs/PLUGIN_API.md`](docs/PLUGIN_API.md)
* **Packaging:** Arch Linux ([`packaging/arch/`](packaging/arch/README.md)), Windows Winget ([`packaging/winget/`](packaging/winget/)), and Homebrew ([`packaging/homebrew/formix.rb`](packaging/homebrew/formix.rb)).
* **Contributing Guide:** See [`CONTRIBUTING.md`](CONTRIBUTING.md) for local setup, code standards, adding new `profiles/*.toml` languages, and implementing new `CodeGenerator` targets.
* **Arch Linux / AUR:** See [`packaging/arch/README.md`](packaging/arch/README.md) and [`packaging/arch/update-aur.sh`](packaging/arch/update-aur.sh).
* **Launch & Showcase Kit:** See [`docs/LAUNCH_POSTS.md`](docs/LAUNCH_POSTS.md) for community announcement drafts.

## License

Licensed under the [MIT License](LICENSE).
