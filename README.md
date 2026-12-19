# Formix

[![Release](https://github.com/Mehmetaydin-sudo/Formix/actions/workflows/release.yml/badge.svg)](https://github.com/Mehmetaydin-sudo/Formix/actions/workflows/release.yml)
[![License: MIT](https://img.shields.io/badge/License-MIT-blue.svg)](LICENSE)
[![Rust](https://img.shields.io/badge/Built%20with-Rust-orange.svg)](https://www.rust-lang.org/)

**Formix** is a high-performance, modular **Universal IDE & Drag-and-Drop Visual Form Designer** written from scratch in Rust. Inspired by Visual Studio's form designer workflow, Formix separates visual UI design into a language-agnostic **JSON UI Intermediate Representation (`.uidesign.json`)** and generates clean native framework code without ever overwriting your handwritten business logic.

Built for **Windows 11** and **Arch Linux (Wayland-first with automatic X11 support)**.

---

## Screenshots & Demo

> *Visual previews coming soon under `docs/assets/`.*

<!-- Replace placeholders below once screenshots/GIFs are recorded -->
<!-- ![Formix Demo](docs/assets/demo.gif) -->
<!-- ![Formix Designer & Code Editor](docs/assets/screenshot-designer.png) -->

| Visual Form Designer | Code Editor, Live LSP & Output |
| :---: | :---: |
| `docs/assets/screenshot-designer.png` | `docs/assets/screenshot-editor.png` |

---

## Key Features

* **Drag-and-Drop Visual Form Designer (`ide-designer`):**
  * Interactive canvas with `Window`, nested `Panel`, `Button`, `Label`, `TextBox`, `CheckBox`, `ComboBox`, and `ProgressBar` controls.
  * 8-handle resizing, snap-to-grid (`4 / 8 / 16 px`), smart sibling alignment guides, zoom (`50%–150%`), Undo/Redo, Duplicate, Document Outline, live `.uidesign.json` IR preview, and full **Properties & Events Inspector**.
* **Safe Code Generation & Event Binding (`ide-codegen`):**
  * Built-in **C# (Avalonia UI)** (`FormName.designer.cs` + `FormName.cs`) and **C++ (GTK4)** (`form_name_ui.hpp` + `form_name.cpp`) generators behind an extensible `CodeGenerator` trait.
  * Strictly separates auto-generated designer files from user logic files — existing user files are **never overwritten**.
  * **Visual Studio Double-Click Shortcut:** double-clicking any control on the canvas auto-binds its primary event (e.g. `btn_1_Click`), regenerates code, and opens your user code file in a tab.
* **Incremental Tree-sitter Highlighting & Ropey Editor (`ide-editor`):**
  * High-performance `ropey` text buffer with O(1) structural-sharing undo/redo and multi-tab editing.
  * Asynchronous, incremental `tree-sitter` syntax highlighting for **C, C++, and C#** configured via data-driven `profiles/*.toml`.
* **Universal Async JSON-RPC 2.0 LSP Client (`ide-lsp`):**
  * Connects seamlessly to `clangd` and `csharp-ls` over stdio with UTF-8 ↔ UTF-16 position conversion (full Unicode/Turkish/emoji support), debounced `didChange`, live red/yellow diagnostic underlines, hover tooltips, clickable **Problems** panel, and `.` / `->` / `::` / `Ctrl+Space` autocomplete popup.
  * Graceful fallback with a status-bar warning if an LSP server is not installed on `PATH`.
* **One-Click Build & Run + Embedded PTY Terminal (`ide-runner`):**
  * Automatic project detection for `.csproj` (`dotnet build` / `dotnet run`) and `CMakeLists.txt` (`cmake -B build` + `cmake --build build`), plus single-file profile commands with `{file}`, `{file_stem}`, `{project_dir}`, `{exe_ext}` templates.
  * Live `stdout`/`stderr` streaming to the **Output** tab (`F7` Build, `F5` Run, `Shift+F5` Stop) alongside an embedded cross-platform `portable-pty` shell (PowerShell/cmd on Windows, `$SHELL` on Linux).
* **New Project Wizard:**
  * One-click scaffolding for runnable **C# Avalonia Desktop (.NET 8)** and **C++ GTK4 Desktop (CMake)** apps that open directly in the Visual Form Designer.

---

## Architecture (8-Crate Modular Workspace)

```text
Formix/
├── profiles/                # Data-driven TOML language profiles (c, cpp, csharp)
├── packaging/               # Arch Linux PKGBUILD & Freedesktop .desktop entry
└── crates/
    ├── ide-core/            # Settings, themes, events, TOML ProfileRegistry
    ├── ide-fs/              # PathBuf directory tree, safe file I/O, notify watcher
    ├── ide-editor/          # Ropey buffer, undo/redo, tabs, incremental tree-sitter
    ├── ide-lsp/             # Async JSON-RPC 2.0 stdio client, UTF-16 position math
    ├── ide-runner/          # Build/Run process streamer, CMake/.csproj detection, PTY shell
    ├── ide-designer/        # UI-agnostic FormDesign IR, hit-testing, alignment guides
    ├── ide-codegen/         # CodeGenerator trait, C# Avalonia, C++ GTK4, Project Templates
    └── ide-ui/              # eframe/egui desktop shell & background Tokio workers
```

---

## Roadmap

- [x] **Phase 1:** 8-crate modular Cargo workspace, data-driven `profiles/*.toml`, file explorer (`ide-fs`), `ropey` multi-tab editor (`ide-editor`), and embedded `portable-pty` terminal (`ide-runner`).
- [x] **Phase 2:** Incremental `tree-sitter` highlighting (C/C++/C#), universal async JSON-RPC 2.0 LSP client (`clangd` & `csharp-ls`), live diagnostics/autocomplete, and one-click Build/Run/Stop.
- [x] **Phase 3:** Drag-and-drop Visual Form Designer (`ide-designer`), 8-handle resizing, snap-to-grid, alignment guides, Document Outline, Properties & Events Inspector, and `.uidesign.json` IR.
- [x] **Phase 4:** Extensible `ide-codegen` engine with **C# Avalonia UI** & **C++ GTK4** generators, strict user-file protection, Auto-Generate on Save, and double-click event binding.
- [x] **Phase 5:** Runnable **New Project Wizard** (C# Avalonia & C++ GTK4 templates), `.csproj`/`CMakeLists.txt` runner detection, console-less Windows release binary, Arch Linux `PKGBUILD` + `.desktop`, and GitHub Actions release pipeline.

---

## Installation & Quick Start

### Prerequisites
* **Rust** (stable toolchain via [rustup](https://rustup.rs/))
* **Optional toolchains for your target languages:**
  * **C / C++:** `clang` / `clangd` / `cmake` (and `gtk4` + `pkg-config` for C++ GTK4 GUI apps)
  * **C#:** `.NET 8+ SDK` (`dotnet`) and `csharp-ls` (`dotnet tool install -g csharp-ls`)

### Windows 11
```powershell
git clone https://github.com/Mehmetaydin-sudo/Formix.git
cd Formix
cargo build --release
```
Launch directly with `Formix.bat` or `target\release\formix.exe` (no console window in release mode). For development with logs enabled, run `cargo run`.

### Arch Linux (Wayland / X11)
From source:
```bash
sudo pacman -S --needed rust base-devel wayland libxkbcommon
git clone https://github.com/Mehmetaydin-sudo/Formix.git
cd Formix
cargo build --release --locked
./target/release/formix
```
Or build an Arch package using the included [`packaging/arch/PKGBUILD`](packaging/arch/PKGBUILD):
```bash
cd packaging/arch
makepkg -si
```

### Quick Start: Your First Visual Desktop App
1. Launch **Formix** and click **`+ Yeni Proje`** (`File → New Project...`).
2. Choose **C# Avalonia Desktop (.NET 8)** (or **C++ GTK4 Desktop**), pick a name & folder, and click **Oluştur**.
3. Drag controls from the left **Toolbox** onto `MainForm.uidesign.json` and customize them in the **Properties Inspector**.
4. **Double-click** any `Button` to auto-wire its click event and jump straight into `MainForm.cs` / `main_form.cpp`.
5. Press **`F5`** to build and launch your desktop window!

---

## License

Licensed under the [MIT License](Cargo.toml).
