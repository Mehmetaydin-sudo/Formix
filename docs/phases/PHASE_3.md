# PHASE 3 — Sürükle-Bırak Görsel Form Tasarımcısı (`ide-designer` + `ide-ui`)

## 1. Hedef ve Mimari
Faz 3, Visual Studio'nun `.Designer` deneyimini modern ve tamamen dil-bağımsız **Evrensel JSON UI IR (`.uidesign.json`)** mimarisiyle Formix IDE'ye kazandırır.

* **Katı İzolasyon:** Tüm form verisi, hit-testing, snap-to-grid, akıllı hizalama kılavuzları (alignment guides), 8 yönlü boyutlandırma, z-order ve undo/redo mantığı `crates/ide-designer` içinde UI bağımsız olarak yaşar (`egui` bağımlılığı yoktur).
* **Çift Yönlü `.uidesign.json` Akışı:** Explorer'dan açılan her `.uidesign.json` dosyası görsel tasarımcıda açılır; kullanıcı **Code** / **Designer** geçişiyle ham JSON'u inceleyebilir ve `Ctrl+S` ile arka plan çalışanı üzerinden diske kaydeder.

## 2. Bileşenler ve Özellikler
* **Evrensel IR (`schema.rs`):** `Window`, `Panel` (iç içe konteyner), `Button`, `Label`, `TextBox`, `CheckBox`, `ComboBox`, `ProgressBar`; `id`, `type`, `x`, `y`, `width`, `height`, `text`, `placeholder`, `checked`, `progress`, `items`, `style` (renk, font, enabled, visible), `events` (`on_click`, `on_text_changed`, `on_checked_changed`, `on_load` vb.) ve `children`.
* **Etkileşimli Tuval (`panels/designer.rs`):**
  * Sol **Toolbox** panelinden sürükle-bırak (ghost önizleme ile) veya çift tıklama ile bileşen ekleme.
  * Izgara çizimi (`4px` / `8px` / `16px`), **Snap-to-Grid**, kardeş bileşen kenar/merkezlerine **Akıllı Hizalama Kılavuzları (Alignment Guides)** ve yakınlaştırma (**Zoom %50–%150**).
  * 8 boyutlandırma tutamacı (`NW`, `N`, `NE`, `E`, `SE`, `S`, `SW`, `W`), OS yeniden boyutlandırma imleçleri, canlı `X, Y | W × H` koordinat rozeti.
  * Kısayollar: `Ctrl+Z` / `Ctrl+Y` (Undo/Redo), `Ctrl+D` (Duplicate), `Delete` (Sil), `Ok Tuşları` (ızgara adımıyla kaydırma; `Shift+Ok` 1px ince ayar), `Ctrl+S` (Kaydet).
* **Document Outline & Properties Inspector:**
  * Sol **Toolbox** altında canlı **Bileşen Hiyerarşisi (Document Outline)** ağacı.
  * Sağ **Properties Inspector** panelinde kimlik (`ID` doğrulamalı), yerleşim (`X/Y/W/H`), görünüm (metin, placeholder, checked, progress, font boyutu, renk seçiciler, enabled/visible), form ayarları ve tek tıkla otomatik adlandırmalı **Olaylar (Events)** editörü.
