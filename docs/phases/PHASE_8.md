# PHASE 8: `v0.4.0-beta` CİLASI VE PROFESYONEL UX

## HEDEF
Formix'i `alpha` aşamasından günlük kullanıma hazır `v0.4.0-beta` seviyesine taşımak: yan yana tasarım/kod çalışması (Split View), modern sekme yönetimi, son projeleri hatırlayan Hoş Geldiniz ekranı, toast bildirimleri ve kalıcı pencere/panel düzeni.

---

## AŞAMA 8A: BÖLÜNMÜŞ EKRAN (SPLIT VIEW) VE GELİŞMİŞ SEKME YÖNETİMİ (`crates/ide-ui`)

### 1. Bölünmüş Ekran (Split View — Sol/Sağ Pane)
- Orta çalışma alanını tekli görünümden **2 bölmeli (Primary / Secondary)** yapıya geçir; her bölmenin kendi açık sekme listesi ve aktif sekmesi olsun.
- **Gerçek Zamanlı Tasarım + Kod Akışı:** Kullanıcı sol bölmede `MainForm.uidesign.json` (Designer) sekmesini açıp sağ bölmede `MainForm.designer.cs` veya `MainForm.cs` dosyasını yan yana görüntüleyebilmelidir.
- **Kısayol ve Kontroller:**
  - `Ctrl+\` (veya sekme çubuğundaki "Sağa Böl" ikonu) ile aktif sekmeyi sağ bölmeye aç/kapat.
  - İki bölme arasında sürüklenebilir ayırıcı (resizable splitter) bulunsun.
  - Aktif odak (focused pane) ince bir vurgu çizgisiyle belli olsun; yeni açılan dosyalar aktif bölmeye açılsın.

### 2. Gelişmiş Sekme Çubuğu (Tab Bar UX)
- **Orta Tıkla Kapatma (Middle-click)** ve kaydedilmemiş değişiklik göstergesi (`•` / kirli dosya ikonu).
- **Sekme Sağ Tık Menüsü (Context Menu):** *Kapat (Close)*, *Diğerlerini Kapat (Close Others)*, *Tümünü Kapat (Close All)*, *Sağa Böl (Split Right)*, *Dosya Yolunu Kopyala (Copy Path)*.
- **Hızlı Sekme Geçişi:** `Ctrl+Tab` ile açık sekmeler arasında geçiş ve `Ctrl+W` ile aktif sekmeyi kapatma (kaydedilmemiş değişiklik varsa uyarı/onay ile).

---

## AŞAMA 8B: HOŞ GELDİNİZ EKRANI, SON PROJELER, TOAST VE LAYOUT HAFIZASI (`crates/ide-core` + `crates/ide-ui`)

### 1. Kalıcı Uygulama Durumu ve Son Projeler (`crates/ide-core/src/state.rs`)
- `~/.config/formix/state.toml` (Windows: `%APPDATA%\formix\state.toml`) dosyasına şunları kaydet ve açılışta geri yükle:
  - `recent_workspaces`: Son açılan en fazla 10 proje yolu (var olmayan klasörleri otomatik temizle).
  - `last_workspace`: Son açık olan çalışma alanı.
  - `layout`: Sol panel genişliği, alt panel yüksekliği, sağ inspector genişliği, alt panel açık/kapalı durumu.

### 2. Hoş Geldiniz Ekranı (Welcome View)
- Hiçbir sekme açık değilken boş gri ekran yerine temiz, modern bir **Formix Welcome** ekranı göster:
  - Hızlı eylem kartları: **+ Yeni Proje**, **Klasör Aç**, **Ayarlar (`Ctrl+,`)**, **Komut Paleti (`Ctrl+Shift+P`)**.
  - **Son Projeler (Recent Workspaces)** listesi: Tıklandığında o projeyi doğrudan çalışma alanı olarak açsın.

### 3. Breadcrumbs ve Toast Bildirimleri
- **Breadcrumbs Çubuğu:** Aktif editörün hemen üstünde ince bir satırda dosya yolunu (`Proje > src > MainForm.cs`) tıklanabilir/okunabilir şekilde göster.
- **Toast Bildirim Sistemi:** Derleme tamamlandığında, kod üretildiğinde, Git push/pull bittiğinde veya hata oluştuğunda sağ alt köşede 3.5 saniye görünüp otomatik kaybolan (veya `×` ile kapatılabilen) renk kodlu (`Info`, `Success`, `Warning`, `Error`) bildirim kartları ekle.

---

## AŞAMA 8C: BETA KARARLILIK DENETİMİ VE `v0.4.0-beta` YAYINI

### 1. UI Thread & Kararlılık Denetimi
- `crates/ide-ui` içinde dosya sistemi veya alt süreç çağıran tüm yolların arka plan worker'ından geçtiğini doğrula; olası `.unwrap()` / `.expect()` çağrılarını güvenli hata yönetimine çevir.
- Boş proje, geçersiz `.uidesign.json` veya eksik LSP/DAP araçlarında kullanıcıya temiz toast bildirimi verildiğini doğrula.

### 2. Sürüm, Paketleme ve Dokümantasyon Güncellemesi
- `Cargo.toml` (`[workspace.package]`) sürümünü `0.4.0-beta` olarak güncelle ve `Cargo.lock` dosyasını senkronize et.
- `packaging/arch/PKGBUILD`, `PKGBUILD-bin`, `.SRCINFO`, `.SRCINFO-bin` dosyalarını `0.4.0` (`v0.4.0-beta`) sürümüne göre güncelle.
- `README.md` dosyasını güncelle: Faz 8 (Beta UX: Split View, Welcome Screen, Recent Workspaces, Toast Notifications, Persistent Layout) maddelerini `[x]` olarak ekle.

---

## DOĞRULAMA, TEST VE COMMIT/PUSH
1. **Birim Testler (`cargo test --workspace`):**
   - `ide-core`: `AppState` (`recent_workspaces` en fazla 10 limit + tekilleştirme + TOML round-trip + layout boyutları) testleri.
   - `ide-ui` (veya ilgili state modülü): Split View bölme açma/kapama, sekme kapatma (`Close Others` / `Close All`) ve aktif odak geçişi testleri.
2. **Kalite Kontrolü:**
   - `cargo fmt --all -- --check`
   - `cargo clippy --workspace --all-targets -- -D warnings`
   - `cargo test --workspace`
   - `cargo build --release --locked`
3. Commit (`feat: faz 8 split view, hos geldiniz ekrani, toast bildirimleri ve v0.4.0-beta hazirligi`) + `origin/main` push + `v0.4.0-beta` tag push.
