# Formix v1.2.0 — Launch & Showcase Kit

Ready-to-use community announcement drafts for **Reddit**, **Hacker News**, **LinkedIn**, and **X (Twitter)**. Attach `docs/assets/demo.mp4` (or `docs/assets/demo.gif`) and `docs/assets/split-view.png` where media uploads are supported.

---

## 1. Reddit — `r/rust`

**Title:** `Formix v1.2.0 — Modular Rust IDE & Visual Form Designer (28 controls, 5 targets: Rust egui, C# Avalonia, C++ GTK4, Python PySide6, Web HTML5 + Live Preview & AI Prompt-to-Form)`

**Body:**
Hi `r/rust`,

I just released **Formix v1.2.0**, a lightweight, modular IDE and visual drag-and-drop form designer built from scratch in Rust (`eframe`/`egui`, `ropey`, `tree-sitter`, `tokio`, `portable-pty`) for **Windows, Linux (Wayland/X11), and macOS (Apple Silicon)**.

**Why I built it:**
I missed the instant productivity of Visual Studio's drag-and-drop form designer (drop a button, double-click it, write the handler), but wanted something fast, cross-platform (Windows 11 + Wayland/X11 Linux), and not locked to a single UI framework.

**How it works:**
- Visual layouts are stored as a language-agnostic JSON UI IR (`.uidesign.json`).
- Pluggable `CodeGenerator` targets translate that IR into native code while strictly separating auto-generated designer files from handwritten user logic (your business logic file is never overwritten):
  - **Rust (`egui` / `eframe`)** → `src/main_form_ui.rs` + protected `src/main_form.rs`
  - **C# (Avalonia UI)** → `MainForm.designer.cs` + protected `MainForm.cs`
  - **C++ (GTK4)** → `main_form_ui.hpp` + protected `main_form.cpp`
  - **Python (PySide6 / Qt6)** → `main_form_ui.py` + protected `main_form.py`
  - **Web (`HTML5 / CSS3 / JS`)** → `main_form.html` + protected `main_form.js`

**New in v1.1–v1.2:**
- **▶ Zero-compile Live Interactive Preview** with real inputs, toggles, sliders, and a real-time Event Trace log.
- **✨ AI Prompt-to-Form** (works instantaneously offline in EN/TR, or connects to local **Ollama**, **Gemini**, or **OpenAI** APIs).
- **Reusable Custom Components** (`.formix-components.json`), Form Templates, Multi-Form switcher, and `MenuBar`/`ToolBar` (28 controls total).
- **LSP Go to Definition (`F12`), Rename (`F2`), Format (`Shift+Alt+F`)**, editor line ergonomics, and Git branch creation + Stash/Pop.

**Architecture (10-crate Cargo workspace):**
- `ide-designer` — 26 categorized controls, `StackPanel` / `Grid`, snap-to-grid, alignment guides, multi-select/marquee, drag-into-container reparenting, Undo/Redo.
- `ide-codegen` — `CodeGenerator` trait + runnable project templates for all 4 targets.
- `ide-editor` — `ropey` multi-tab buffer, incremental `tree-sitter` highlighting (C, C++, C#, Python, Rust), Find & Replace (`Ctrl+F` / `Ctrl+H`), Split View (`Ctrl+\`).
- `ide-lsp` / `ide-dap` — async JSON-RPC 2.0 LSP (`rust-analyzer`, `clangd`, `csharp-ls`, `pyright`) & DAP (`lldb-dap`, `netcoredbg`) clients.
- `ide-git` / `ide-runner` — async Git client + diff viewer, one-click `F5` Build & Run, embedded PTY terminal.

**Repo & Releases (MIT):** https://github.com/Mehmetaydin-sudo/Formix

Feedback, bug reports, and ideas for new `CodeGenerator` targets (`iced`, `slint`, HTML/CSS, etc.) are very welcome!

---

## 2. Reddit — `r/AvaloniaUI` / `r/dotnet`

**Title:** `Formix v1.0.0 — Fast cross-platform Visual Form Designer & IDE with C# Avalonia code generation (safe designer.cs separation + double-click events)`

**Body:**
Hi everyone,

I built **Formix** (MIT-licensed, written in Rust) to bring back the classic WinForms/Visual Studio drag-and-drop workflow for cross-platform desktop UI — including **C# Avalonia UI (.NET 8)**.

Key highlights for Avalonia developers:
- **New Project Wizard** scaffolds a runnable `.csproj` + `Program.cs` + `App.cs` + `MainForm.uidesign.json` in one click.
- **26 categorized controls** (`StackPanel`, `Grid`, `TabControl`, `GroupBox`, `ToggleSwitch`, `NumericUpDown`, `CalendarDatePicker`, `TreeView`, etc.) with drag-into-container nesting, snap guides, and a live Properties/Events Inspector.
- **Safe code separation:** Regenerates `MainForm.designer.cs` automatically on save while **never overwriting** your handwritten `MainForm.cs`.
- **Double-click a control** in Split View to bind its primary event and jump straight to the handler in `MainForm.cs`.
- Built-in `csharp-ls` LSP diagnostics/completion, `netcoredbg` DAP debugging, Git diff viewer, and `F5` `dotnet run`.

GitHub: https://github.com/Mehmetaydin-sudo/Formix

Would love feedback from Avalonia users on which controls or layout behaviors you'd want refined next!

---

## 3. Hacker News — `Show HN`

**Title:** `Show HN: Formix – Modular Rust IDE and multi-target visual form designer`

**Comment (post immediately after submitting URL `https://github.com/Mehmetaydin-sudo/Formix`):**
Hi HN,

I'm the author of Formix, an open-source IDE and drag-and-drop visual form designer written in Rust (MIT license, Windows 11 + Linux Wayland/X11).

The core design idea is separating visual UI authoring into a framework-agnostic JSON intermediate representation (`.uidesign.json`) and generating clean, idiomatic native code behind a `CodeGenerator` trait without ever touching user logic files. Right now it ships with 4 codegen targets and runnable project templates:

- C# (Avalonia UI / .NET 8)
- C++ (GTK4 / CMake)
- Python (PySide6 / Qt6)
- Rust (`egui` / `eframe`)

Around the designer, the 10-crate workspace includes a `ropey` + incremental `tree-sitter` editor, split view (`Ctrl+\`), Find & Replace (`Ctrl+F`/`Ctrl+H`), async LSP/DAP clients, an async Git client with diff viewer, an embedded PTY terminal, and one-line installers with SHA-256 verification.

Happy to answer questions about the architecture, `egui` performance/layout trade-offs, or how the IR maps across four very different widget toolkits.

---

## 4. LinkedIn / X (Türkçe)

**LinkedIn:**
Sıfırdan **Rust** ile geliştirdiğim açık kaynaklı IDE ve görsel form tasarımcısı **Formix v1.2.0** (Windows, Linux & macOS) yayında!

Visual Studio'nun sürükle-bırak form tasarımı hızını tek bir dile/platforma bağlı kalmadan modern masaüstü geliştirme araçlarıyla birleştirmeyi hedefledim.

Öne çıkan özellikler:
- **Tek `.uidesign.json` tasarımı → 5 farklı hedef dilde yerel kod üretimi:** Rust (`egui`/`eframe`), C# (Avalonia UI), C++ (GTK4), Python (PySide6 / Qt6) ve **Web (HTML5/CSS/JS)**
- **Güvenli kod ayrımı:** Tasarımcı dosyası otomatik güncellenirken kendi yazdığınız kod dosyası asla ezilmez
- **28 kategorili bileşen + container içine sürükle-bırak**, **▶ Canlı Önizleme**, **✨ AI Prompt-to-Form** (çevrimdışı + yerel Ollama / Gemini / OpenAI), **Yeniden Kullanılabilir Bileşenler**, Split View ve çift tıklayıp event koduna atlama
- `tree-sitter` sözdizimi renklendirme (C, C++, C#, Python, Rust), **LSP (`F12`/`F2`/`Shift+Alt+F`)**, **DAP Debugger**, yerleşik **Git (Dal/Stash/Diff)**, **Find & Replace** ve **Türkçe / İngilizce** arayüz
- Windows, Linux ve macOS için SHA-256 doğrulamalı tek satır kurulum + tek tıkla güncelleyici

GitHub (MIT): https://github.com/Mehmetaydin-sudo/Formix

Görüş, öneri ve katkılarınızı bekliyorum! #Rust #OpenSource #IDE #GUI #Avalonia #GTK4 #PySide6 #egui

---

**X / Twitter (Kısa gönderi):**
Sıfırdan Rust ile yazdığım görsel form tasarımcılı IDE **Formix v1.0.0** yayında!

- 26 sürükle-bırak bileşen + container içi yerleştirme
- Tek tasarımdan **C# Avalonia, C++ GTK4, Python PySide6 ve Rust egui** kodu
- LSP, DAP, Git, Split View, Türkçe/İngilizce arayüz

GitHub: https://github.com/Mehmetaydin-sudo/Formix #rustlang #opensource
