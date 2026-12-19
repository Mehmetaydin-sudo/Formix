# PHASE 5 — Yeni Proje Sihirbazı, Çalışan Şablonlar ve `v0.1.0-alpha` Sürüm Hazırlığı

## 1. Yeni Proje Sihirbazı ve Çalışan Şablonlar (`crates/ide-codegen` + `crates/ide-runner` + `crates/ide-ui`)
* **C# Avalonia Desktop App (`csharp_avalonia`):**
  * `<ProjectName>.csproj` (`net8.0`, `WinExe`, `Avalonia`, `Avalonia.Desktop`, `Avalonia.Themes.Fluent`).
  * XAML derleme karmaşası olmadan doğrudan `MainForm` penceresini açan saf C# `Program.cs` ve `App.cs`.
  * Başlangıç `MainForm.uidesign.json` (`Label`, `TextBox`, `Button` + `on_click`) ve `ide-codegen` ile üretilen `MainForm.designer.cs` + `MainForm.cs`.
* **C++ GTK4 Desktop App (`cpp_gtk4`):**
  * C++20, `find_package(PkgConfig REQUIRED)` ve `pkg_check_modules(GTK4 REQUIRED IMPORTED_TARGET gtk4)` destekli `CMakeLists.txt`.
  * `gtk_application_new` başlatıcılı `main.cpp`, `MainForm.uidesign.json`, `main_form_ui.hpp` ve `main_form.cpp`.
* **Arayüz ("Yeni Proje" Modalı) & Runner Uyumu:**
  * Üst menü/araç çubuğunda **Yeni Proje (New Project)** modalı (Türkçe/geçersiz karakter sanitizasyonlu Proje Adı, Hedef Klasör, Şablon Türü).
  * Oluşturulan proje otomatik olarak workspace yapılır ve `MainForm.uidesign.json` doğrudan **Designer** sekmesinde açılır.
  * `ide-runner` proje kökünde `.csproj` varsa `dotnet build`/`run`, `CMakeLists.txt` varsa `cmake -B build` + `cmake --build build` adımlarını otomatik çalıştırır.

## 2. Release ve Dağıtım Paketleme (`v0.1.0-alpha`)
* **Windows Konsolsuz Release:** `crates/ide-ui/src/main.rs` başında `#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]` (ve Linux `/usr/share/formix/profiles` yol desteği).
* **Arch Linux / AUR (`packaging/`):**
  * `packaging/linux/formix.desktop` (Wayland/X11 uyumlu, `Terminal=false`, `Categories=Development;IDE;`).
  * `packaging/arch/PKGBUILD` (`cargo build --release --locked`, `/usr/bin/formix`, `/usr/share/formix/profiles/*.toml`, `/usr/share/applications/formix.desktop`).
* **GitHub Actions Release Workflow (`.github/workflows/release.yml`):**
  * `v*` tag push'unda tetiklenir; `windows-latest` (`formix-windows-x86_64.zip`) ve `ubuntu-latest` (`formix-linux-x86_64.tar.gz`) arşivlerini üretip `softprops/action-gh-release@v2` ile GitHub Releases'a yükler.

## 3. Profesyonel GitHub Vitrini (`README.md`)
* İngilizce, CI & lisans rozetli, Faz 1–5 `[x]` yol haritalı, öne çıkan özellikler, `docs/assets/` demo/ekran görüntüsü yer tutucuları ve Windows 11 + Arch Linux kurulum rehberi.

## 4. Doğrulama Kriterleri
* `ide-codegen` şablon oluşturma birim testleri (`C# Avalonia` + `C++ GTK4` tam dosya kontrolü ve `clang++ -fsyntax-only`).
* `ide-runner` `.csproj` ve `CMakeLists.txt` proje derleme adımı testleri.
* `cargo fmt --all -- --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace` ve `cargo build --release`.
