# PHASE 2 — Tree-sitter, Evrensel LSP ve Derle/Çalıştır Motoru

## 1. Bağlam ve Mimari Kurallar
Faz 1 tamamlandı ve `main` dalında derlenebilir durumda. Faz 2, Formix IDE'yi **C, C++ ve C# (C ailesi)** için artımlı sözdizimi renklendirme, gerçek zamanlı tanı/otomatik tamamlama (LSP) ve tek tıkla derleme/çalıştırma yeteneklerine sahip tam işlevli bir geliştirme ortamına dönüştürür.

* **Modülerlik & Çapraz Platform:** Windows 11 geliştirme ortamı + Arch/Wayland birincil hedef ortamı; tüm yollar `PathBuf`, OS'e özgü detaylar `#[cfg(target_os = "...")]` ile soyutlanır.
* **Sıfır `.unwrap()` Disiplini:** Üretim kodunda zorunlu olmadıkça `.unwrap()` / `.expect()` kullanılmaz; hatalar kullanıcıya bildirim/durum çubuğu mesajı olarak yansıtılır.
* **UI Thread İzolasyonu:** `tree-sitter` ayrıştırma, LSP JSON-RPC I/O ve derleme/çalıştırma süreçleri `eframe`/`egui` çizim döngüsünü asla bloklamaz; tüm iletişim `tokio` görevleri ve kanallar (`crossbeam-channel` / `tokio::sync::mpsc`) üzerinden yürütülür.

---

## 2. Sözdizimi Renklendirme (`crates/ide-editor` + `crates/ide-ui`)
* `crates/ide-editor/Cargo.toml` içine `tree-sitter`, `tree-sitter-c`, `tree-sitter-cpp` ve `tree-sitter-c-sharp` bağımlılıkları eklenir.
* `profiles/{c,cpp,csharp}.toml` dosyalarına `treesitter_grammar` (`"c"`, `"cpp"`, `"csharp"`) alanı eklenir ve dosya uzantısından profil bulunarak gramer otomatik yüklenir; tanımsız uzantılarda düz metin (plain text) moduna düşülür.
* `ropey::Rope` tamponu değiştikçe değişen bayt/satır aralığı (`TextEditDelta`) hesaplanıp `tree-sitter` ağacı artımlı (`InputEdit`) güncellenir ve `HighlightSpan { start_byte, end_byte, token_kind }` üretilir.
* `ide-ui` katmanında `egui::text::LayoutJob` layouter ile koyu/açık tema renk paleti (`Keyword`, `Type`, `Function`, `String`, `Number`, `Comment`, `Operator`, `Preprocessor`, `Punctuation`) uygulanır.

---

## 3. Evrensel LSP İstemcisi (`crates/ide-lsp`)
* `tokio` üzerinde çalışan, `stdio` üzerinden `Content-Length: <N>\r\n\r\n<JSON>` başlıklarıyla JSON-RPC 2.0 konuşan genel bir LSP istemcisi (`transport.rs`, `client.rs`).
* Aktif profilin `lsp_command` değerine göre (`clangd`, `csharp-ls` vb.) sunucu başlatılır; PATH'te kurulu değilse uygulama çökmeden `LspStatus::Unavailable(String)` üretir ve durum çubuğunda sarı uyarı gösterir.
* Yaşam döngüsü ve belge senkronizasyonu: `initialize` → `initialized`, `textDocument/didOpen`, `textDocument/didChange` (150–250ms debounce), `textDocument/didSave`, `textDocument/didClose`.
* Sunucudan istemciye gelen istekler (`client/registerCapability`, `window/workDoneProgress/create`, `workspace/configuration`) standart JSON-RPC yanıtlarıyla karşılanır.
* Türkçe/çok-baytlı UTF-8 karakterler ve UTF-16 surrogate pair'ler için `utf8_to_lsp_position` ve `lsp_to_utf8_offset` dönüştürücüleri birim testlerle doğrulanır.
* Arayüz bağlantıları:
  1. `textDocument/publishDiagnostics`: Editörde kırmızı (Error) / sarı (Warning) alt çizgi + hover tooltip + alt panelde tıklanabilir **"Sorunlar (Problems)"** sekmesi.
  2. `textDocument/completion`: `.`, `->`, `::` yazıldığında veya `Ctrl+Space` basıldığında `egui::Area` tamamlama penceresi (Yukarı/Aşağı/Enter/Tab/Esc).
  3. Kapanış temizliği: IDE kapatılırken `shutdown` + `exit` ve `kill_on_drop(true)` ile zombi süreç bırakılmaz.

---

## 4. Tek Tıkla Derle ve Çalıştır (`crates/ide-runner` + `crates/ide-ui`)
* Profil komutlarında `{file}`, `{file_stem}`, `{project_dir}`, `{exe_ext}` (`".exe"` Windows / `""` Linux) yer tutucuları boşluk-güvenli argv olarak çözümlenir.
* Üst araç çubuğuna **Derle (F7)**, **Çalıştır (F5)** ve **Durdur (Shift+F5)** butonları ve kısayolları eklenir.
* `stdout` ve `stderr` satır satır okunup alt paneldeki **Çıktı (Output)** sekmesine gerçek zamanlı akıtılır; bitişte renkli çıkış kodu (`Exit code: 0` yeşil, hata kırmızı) ve geçen süre (ms) yazdırılır.
* **Durdur** butonu aktif derleme veya program sürecini Windows ve Linux uyumlu şekilde sonlandırır.

---

## 5. Doğrulama Kriterleri
* Birim testler (`cargo test --workspace`):
  * `ide-editor`: C, C++ ve C# `tree-sitter` token ve artımlı düzenleme testleri.
  * `ide-lsp`: JSON-RPC `Content-Length` framing ve Türkçe/UTF-8 ↔ UTF-16 pozisyon dönüşüm testleri.
  * `ide-runner`: `{file}`, `{file_stem}`, `{project_dir}`, `{exe_ext}` yer tutucu çözümleme testleri.
* Kalite kontrolü:
  * `cargo fmt --all -- --check` — 0 fark.
  * `cargo clippy --workspace --all-targets -- -D warnings` — 0 uyarı, 0 hata.
* Canlı doğrulama: Windows 11 üzerinde kurulu `clangd` ve `csharp-ls` ile LSP el sıkışması/tanı ve Derle/Çalıştır akışı.
