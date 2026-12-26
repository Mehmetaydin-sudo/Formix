# Formix v1.7.0 — Launch & Showcase Kit

Ready-to-use community announcement drafts for **Reddit**, **Hacker News**, **LinkedIn**, and **X (Twitter)**. Attach `docs/assets/demo.mp4` (or `docs/assets/demo.gif`) and `docs/assets/split-view.png`, and link the zero-install **[Online Playground](https://mehmetaydin-sudo.github.io/Formix/playground.html)**.

---

## 1. Reddit — `r/rust`

**Title:** `Formix v1.7.0 — Modular Rust IDE, Headless CLI & Visual Form Designer (32 controls, 10 built-in targets incl. Rust egui, Iced 0.13 & Slint + SwiftUI/Compose/Vue 3 plugins + Online Playground)`

**Body:**
Hi `r/rust`,

I just shipped **Formix v1.7.0**, an open-source, lightweight IDE, headless CLI (`formix-cli`), and drag-and-drop Visual Form Designer built from scratch in Rust (`eframe`/`egui`, `ropey`, `tree-sitter`, `tokio`, `portable-pty`) for **Windows, Linux (Wayland/X11), and macOS (Apple Silicon)**.

**Try it right in your browser (no install):** https://mehmetaydin-sudo.github.io/Formix/playground.html

**Why I built it:**
I wanted Visual Studio's instant visual form designer workflow without framework lock-in — and **without ever overwriting handwritten business logic**.

**How it works:**
- Visual layouts live in a language-agnostic JSON UI IR (`.uidesign.json`) with **Design Tokens**, **Data Binding**, **Validation Rules**, **Multi-Form Routing (`navigate_to`)**, **Responsive Breakpoints**, and **i18n String Tables**.
- **10 built-in `CodeGenerator` targets** strictly separate auto-generated views from protected user logic files:
  - **Rust (`egui` / `eframe`)** · **Rust (`Iced 0.13` Elm Architecture)** · **Rust (`Slint`)**
  - **C# (Avalonia UI)** · **C++ (GTK4)** · **Python (PySide6 / Qt6)**
  - **Flutter (Dart / Material 3)** · **React + Tailwind (TSX)** · **Svelte 5 + Tailwind** · **Web (HTML5/CSS3/JS)**
- **External CLI Plugin API (`plugins/*.toml`)** ships with starter plugins for **Vue 3**, **SwiftUI**, and **Jetpack Compose (Kotlin)**.

**Highlights in v1.5–v1.7:**
- **Headless `formix-cli`:** `generate`, **`watch`** (auto-regenerate while using VS Code / Neovim / Zed), **`sync`** (non-destructive Code → Canvas sync), `validate`, `tokens` (import CSS Variables / W3C & Figma Design Tokens JSON), `export` (`svg`/`md`), `import` (HTML / Qt `.ui` / Avalonia XAML), `targets --json`, and `doctor`.
- **▶ Multi-Form Live Preview** with `navigate_to` Back-stack routing, `Ready`/`Loading`/`Empty`/`Error` state simulation, Mobile/Tablet/Desktop breakpoints, and live i18n locale switching.
- **32 categorized controls** (including `Card`, `DataGrid`, `Chart`, and 25+ geometric vector `Icon` shapes) + **✨ AI Prompt & Vision-to-Form** (offline EN/TR or Ollama/Gemini/OpenAI).
- **LSP/DAP/Git/Terminal:** Async JSON-RPC LSP (`rust-analyzer`, `clangd`, `csharp-ls`, `pyright`), DAP debugger (`lldb-dap`, `netcoredbg`), built-in Git + AI commit generator, Split View (`Ctrl+\`), and 110+ automated tests.

**Repo & Releases (MIT):** https://github.com/Mehmetaydin-sudo/Formix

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
