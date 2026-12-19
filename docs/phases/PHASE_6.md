# PHASE 6 — Esnek Layout Tasarımcı v2, Komut Paleti / Anlık Arama ve Entegre DAP Debugger

## Hedef
Visual Studio'nun yüksek DPI / sabit piksel hantallığını, menü kalabalığını ve yavaş aramasını ortadan kaldırıp; Formix'i esnek yerleşimli (responsive) tasarım, Zed hızında komut/arama deneyimi ve gerçek adım adım hata ayıklama (DAP) sunan eksiksiz bir IDE'ye dönüştürmek.

---

## Aşama 6A: Esnek Layout Konteynerleri ve Tasarımcı v2 (`ide-designer` + `ide-codegen` + `ide-ui`)
* **JSON UI Şeması (`schema.rs`):**
  * Konteynerler: `StackPanel` (`orientation: Horizontal | Vertical`, `spacing`, `padding`), `Grid` (`rows`, `columns`, `row_spacing`, `col_spacing`).
  * Bileşenler: `ComboBox` (`items`, `selected_index`), `Slider` (`min`, `max`, `value`), `ProgressBar` (`value`, `max`), `ListBox` (`items`).
  * `LayoutProps`: `anchor` (`Left | Top | Right | Bottom`), `dock` (`None | Top | Bottom | Left | Right | Fill`), `grid_row`, `grid_col`, `margin: [f32; 4]`.
  * Geriye dönük uyumluluk: Eski `.uidesign.json` dosyaları `#[serde(default)]` ile hatasız açılır.
* **Tasarımcı Tuvali v2:**
  * Çoklu seçim (`Shift+Click` ve marquee seçim kutusu), toplu taşıma, `Ctrl+C` / `Ctrl+V` kopyala-yapıştır (+16px ofset + benzersiz ID).
  * Hizalama yardımcıları (sola/ortaya/sağa hizalama, eşit aralıkla dağıtma), canlı renk seçiciler (`bg_color` / `fg_color`), `StackPanel` ve `Grid` esnek yerleşim önizlemesi.
* **Kod Üretici v2 (`ide-codegen`):**
  * `csharp_avalonia`: `StackPanel`, `Grid` (`RowDefinitions`, `ColumnDefinitions`, `Grid.SetRow/SetColumn`), `ComboBox`, `Slider`, `ProgressBar`, `ListBox`.
  * `cpp_gtk4`: `GtkBox`, `GtkGrid` (`gtk_grid_attach`), `GtkDropDown`, `GtkScale`, `GtkProgressBar`, `GtkListBox`.

---

## Aşama 6B: Komut Paleti ve Rust Hızında Anlık Arama (`ide-fs` + `ide-ui`)
* **Komut Paleti (`Ctrl+Shift+P`):** Üst ortada açılan fuzzy eşleştirmeli `egui::Area` modalı, klavye navigasyonu ve kısayol etiketleri.
* **Hızlı Dosya Açma (`Ctrl+P`):** Arka planda indekslenen çalışma alanı dosyalarında anlık fuzzy filtreleme.
* **Proje Geneli Metin Arama (`Ctrl+Shift+F`):** `ide-fs` arka plan arama motoru (büyük/küçük harf duyarlılığı + Regex) ve tıklanabilir **Arama (Search)** sekmesi.

---

## Aşama 6C: Entegre Hata Ayıklayıcı — DAP Debugger (`crates/ide-dap` + `crates/ide-ui`)
* **Yeni Workspace Crate (`crates/ide-dap`):** `tokio` + `stdio` `Content-Length` çerçevelemeli evrensel DAP istemcisi (`initialize`, `launch`, `setBreakpoints`, `configurationDone`, `continue`, `next`, `stepIn`, `stepOut`, `stackTrace`, `scopes`, `variables`, `disconnect`).
* **Profil Desteği (`profiles/*.toml`):** `dap_command` ve `dap_args` (`cpp.toml` → `lldb-dap`, `csharp.toml` → `netcoredbg`), eksik adaptörde çökmeden kurulum önerili durum uyarısı.
* **Editör & Debug Arayüzü:** Satır numarası solunda tıklanabilir kırmızı breakpoint gutter'ı, Debug araç çubuğu (`F5` / `F10` / `F11` / `Shift+F11` / `Shift+F5`), duraklanan satırda sarı vurgu, canlı **Locals** ve **Call Stack** paneli.

---

## Doğrulama Kriterleri
* `ide-designer`, `ide-codegen`, `ide-fs` ve `ide-dap` için kapsamlı birim testler (`cargo test --workspace`).
* `cargo fmt --all -- --check`, `cargo clippy --workspace --all-targets -- -D warnings` ve konsolsuz `cargo build --release`.
