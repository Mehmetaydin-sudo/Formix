use crossbeam_channel::{unbounded, Receiver, Sender};
use ide_core::{
    extract_sha256_for_asset, is_newer_version, parse_latest_release_for_asset,
    platform_asset_name, ReleaseInfo, UiLanguage, CURRENT_VERSION, RELEASES_API_URL,
};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU8, Ordering};
use std::sync::Arc;
use tokio::process::Command;
use tokio::runtime::Runtime;
use tracing::{info, warn};

fn encode_lang(lang: UiLanguage) -> u8 {
    match lang {
        UiLanguage::English => 0,
        UiLanguage::Turkish => 1,
    }
}

fn decode_lang(code: u8) -> UiLanguage {
    match code {
        1 => UiLanguage::Turkish,
        _ => UiLanguage::English,
    }
}

#[derive(Debug, Clone)]
pub enum UpdateCommand {
    Check { silent: bool },
    Install(ReleaseInfo),
}

#[derive(Debug, Clone)]
pub enum UpdateEvent {
    UpToDate { silent: bool },
    UpdateAvailable { info: ReleaseInfo, silent: bool },
    Progress(String),
    ReadyToRestart(String),
    Error { message: String, silent: bool },
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub enum UpdateUiState {
    #[default]
    Idle,
    Checking,
    Available(ReleaseInfo),
    Installing(String),
}

/// Non-blocking background updater using system `curl` and OS archive tools so Formix
/// checks, verifies (SHA-256), and applies GitHub Releases without blocking the UI thread.
pub struct UpdateWorker {
    runtime: Arc<Runtime>,
    tx: Sender<UpdateEvent>,
    rx: Receiver<UpdateEvent>,
    repaint_ctx: egui::Context,
    lang: Arc<AtomicU8>,
}

impl UpdateWorker {
    pub fn new(runtime: Arc<Runtime>, repaint_ctx: egui::Context, lang: UiLanguage) -> Self {
        let (tx, rx) = unbounded();
        Self {
            runtime,
            tx,
            rx,
            repaint_ctx,
            lang: Arc::new(AtomicU8::new(encode_lang(lang))),
        }
    }

    pub fn set_language(&self, lang: UiLanguage) {
        self.lang.store(encode_lang(lang), Ordering::Relaxed);
    }

    pub fn receiver(&self) -> &Receiver<UpdateEvent> {
        &self.rx
    }

    pub fn dispatch(&self, cmd: UpdateCommand) {
        let tx = self.tx.clone();
        let ctx = self.repaint_ctx.clone();
        let lang = decode_lang(self.lang.load(Ordering::Relaxed));

        self.runtime.spawn(async move {
            match cmd {
                UpdateCommand::Check { silent } => match check_latest_release(lang).await {
                    Ok(Some(info)) => {
                        let _ = tx.send(UpdateEvent::UpdateAvailable { info, silent });
                    }
                    Ok(None) => {
                        let _ = tx.send(UpdateEvent::UpToDate { silent });
                    }
                    Err(message) => {
                        warn!("Update check failed: {}", message);
                        let _ = tx.send(UpdateEvent::Error { message, silent });
                    }
                },
                UpdateCommand::Install(info) => {
                    match download_and_install(&info, &tx, &ctx, lang).await {
                        Ok(msg) => {
                            let _ = tx.send(UpdateEvent::ReadyToRestart(msg));
                        }
                        Err(message) => {
                            warn!("Update install failed: {}", message);
                            let _ = tx.send(UpdateEvent::Error {
                                message,
                                silent: false,
                            });
                        }
                    }
                }
            }
            ctx.request_repaint();
        });
    }
}

fn silent_command(program: &str) -> Command {
    #[allow(unused_mut)]
    let mut cmd = Command::new(program);
    #[cfg(target_os = "windows")]
    {
        cmd.creation_flags(0x0800_0000);
    }
    cmd
}

async fn curl_text(url: &str, lang: UiLanguage) -> Result<String, String> {
    let curl = if cfg!(target_os = "windows") {
        "curl.exe"
    } else {
        "curl"
    };
    let output = silent_command(curl)
        .args([
            "-fsSL",
            "--connect-timeout",
            "10",
            "--max-time",
            "20",
            "-H",
            "User-Agent: Formix-IDE-Updater",
            "-H",
            "Accept: application/vnd.github+json",
            url,
        ])
        .output()
        .await
        .map_err(|err| {
            format!(
                "{}: {err}",
                lang.t("Could not run curl", "curl çalıştırılamadı")
            )
        })?;

    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr).trim().to_string();
        return Err(if stderr.is_empty() {
            match lang {
                UiLanguage::English => format!(
                    "Could not fetch GitHub release info (HTTP/curl error: {}).",
                    output.status
                ),
                UiLanguage::Turkish => format!(
                    "GitHub sürüm bilgisi alınamadı (HTTP/curl hatası: {}).",
                    output.status
                ),
            }
        } else {
            format!(
                "{}: {stderr}",
                lang.t(
                    "Could not reach update server",
                    "Güncelleme sunucusuna ulaşılamadı"
                )
            )
        });
    }

    Ok(String::from_utf8_lossy(&output.stdout).into_owned())
}

async fn curl_download(url: &str, dest: &Path, lang: UiLanguage) -> Result<(), String> {
    let curl = if cfg!(target_os = "windows") {
        "curl.exe"
    } else {
        "curl"
    };
    let output = silent_command(curl)
        .args([
            "-fsSL",
            "--connect-timeout",
            "15",
            "--max-time",
            "180",
            "-H",
            "User-Agent: Formix-IDE-Updater",
            "-o",
        ])
        .arg(dest)
        .arg(url)
        .output()
        .await
        .map_err(|err| {
            format!(
                "{}: {err}",
                lang.t("Could not start download", "İndirme başlatılamadı")
            )
        })?;

    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr).trim().to_string();
        return Err(format!(
            "{}: {stderr}",
            lang.t(
                "Could not download release archive",
                "Sürüm arşivi indirilemedi"
            )
        ));
    }
    Ok(())
}

async fn check_latest_release(lang: UiLanguage) -> Result<Option<ReleaseInfo>, String> {
    let body = curl_text(RELEASES_API_URL, lang).await?;
    let target_asset = platform_asset_name();
    let Some(latest) = parse_latest_release_for_asset(&body, target_asset) else {
        return Ok(None);
    };
    if is_newer_version(CURRENT_VERSION, &latest.tag_name) {
        Ok(Some(latest))
    } else {
        Ok(None)
    }
}

async fn verify_sha256(file: &Path, expected_hex: &str, lang: UiLanguage) -> Result<(), String> {
    #[cfg(target_os = "windows")]
    let actual = {
        let output = silent_command("certutil")
            .arg("-hashfile")
            .arg(file)
            .arg("SHA256")
            .output()
            .await
            .map_err(|err| {
                format!(
                    "{}: {err}",
                    lang.t("Could not compute SHA-256", "SHA-256 hesaplanamadı")
                )
            })?;
        if !output.status.success() {
            return Err(lang
                .t(
                    "SHA-256 verification failed.",
                    "SHA-256 doğrulaması başarısız oldu.",
                )
                .to_string());
        }
        let stdout = String::from_utf8_lossy(&output.stdout);
        stdout
            .lines()
            .map(|l| l.trim().replace(' ', ""))
            .find(|l| l.len() == 64 && l.chars().all(|c| c.is_ascii_hexdigit()))
            .map(|s| s.to_ascii_lowercase())
            .ok_or_else(|| {
                lang.t(
                    "Could not parse SHA-256 from certutil output.",
                    "certutil çıktısından SHA-256 okunamadı.",
                )
                .to_string()
            })?
    };

    #[cfg(target_os = "macos")]
    let actual = {
        let output = silent_command("shasum")
            .args(["-a", "256"])
            .arg(file)
            .output()
            .await
            .map_err(|err| {
                format!(
                    "{}: {err}",
                    lang.t("Could not compute SHA-256", "SHA-256 hesaplanamadı")
                )
            })?;
        if !output.status.success() {
            return Err(lang
                .t(
                    "SHA-256 verification failed.",
                    "SHA-256 doğrulaması başarısız oldu.",
                )
                .to_string());
        }
        String::from_utf8_lossy(&output.stdout)
            .split_whitespace()
            .next()
            .unwrap_or_default()
            .to_ascii_lowercase()
    };

    #[cfg(not(any(target_os = "windows", target_os = "macos")))]
    let actual = {
        let output = silent_command("sha256sum")
            .arg(file)
            .output()
            .await
            .map_err(|err| {
                format!(
                    "{}: {err}",
                    lang.t("Could not run sha256sum", "sha256sum çalıştırılamadı")
                )
            })?;
        if !output.status.success() {
            return Err(lang
                .t(
                    "SHA-256 verification failed.",
                    "SHA-256 doğrulaması başarısız oldu.",
                )
                .to_string());
        }
        let stdout = String::from_utf8_lossy(&output.stdout);
        stdout
            .split_whitespace()
            .next()
            .map(|s| s.to_ascii_lowercase())
            .filter(|s| s.len() == 64)
            .ok_or_else(|| {
                lang.t(
                    "Could not parse sha256sum output.",
                    "sha256sum çıktısı okunamadı.",
                )
                .to_string()
            })?
    };

    if actual != expected_hex.to_ascii_lowercase() {
        return Err(match lang {
            UiLanguage::English => format!(
                "SHA-256 checksum mismatch (expected: {expected_hex}, got: {actual})."
            ),
            UiLanguage::Turkish => format!(
                "SHA-256 güvenlik doğrulaması eşleşmedi (beklenen: {expected_hex}, bulunan: {actual})."
            ),
        });
    }
    Ok(())
}

async fn download_and_install(
    info: &ReleaseInfo,
    tx: &Sender<UpdateEvent>,
    ctx: &egui::Context,
    lang: UiLanguage,
) -> Result<String, String> {
    let report = |msg: &str| {
        let _ = tx.send(UpdateEvent::Progress(msg.to_string()));
        ctx.request_repaint();
    };

    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    let staging = std::env::temp_dir().join(format!("formix-update-{nanos}"));
    let extract_dir = staging.join("extracted");
    std::fs::create_dir_all(&extract_dir).map_err(|err| {
        format!(
            "{}: {err}",
            lang.t(
                "Could not create temporary update folder",
                "Geçici güncelleme klasörü oluşturulamadı"
            )
        )
    })?;

    let archive_path = staging.join(&info.asset_name);

    report(&match lang {
        UiLanguage::English => format!("Downloading {}...", info.tag_name),
        UiLanguage::Turkish => format!("{} indiriliyor...", info.tag_name),
    });
    curl_download(&info.asset_download_url, &archive_path, lang).await?;

    if let Some(sums_url) = &info.checksums_url {
        report(lang.t("Verifying SHA-256...", "SHA-256 doğrulanıyor..."));
        if let Ok(sums_body) = curl_text(sums_url, lang).await {
            if let Some(expected) = extract_sha256_for_asset(&sums_body, &info.asset_name) {
                verify_sha256(&archive_path, &expected, lang).await?;
            }
        }
    }

    report(lang.t("Extracting archive...", "Paket açılıyor..."));
    let tar_cmd = if cfg!(target_os = "windows") {
        "tar.exe"
    } else {
        "tar"
    };
    let tar_out = silent_command(tar_cmd)
        .arg("-xf")
        .arg(&archive_path)
        .arg("-C")
        .arg(&extract_dir)
        .output()
        .await
        .map_err(|err| {
            format!(
                "{}: {err}",
                lang.t("Could not extract archive", "Arşiv açılamadı")
            )
        })?;
    if !tar_out.status.success() {
        let stderr = String::from_utf8_lossy(&tar_out.stderr).trim().to_string();
        return Err(format!(
            "{}: {stderr}",
            lang.t("Archive extraction error", "Arşiv açma hatası")
        ));
    }

    let current_exe = std::env::current_exe().map_err(|err| {
        format!(
            "{}: {err}",
            lang.t(
                "Could not resolve current executable path",
                "Mevcut uygulama yolu bulunamadı"
            )
        )
    })?;

    report(lang.t("Applying update...", "Güncelleme uygulanıyor..."));
    apply_extracted_update(&staging, &extract_dir, &current_exe, &info.tag_name, lang)
}

#[cfg(target_os = "windows")]
fn escape_cmd_percent(path: &Path) -> String {
    path.to_string_lossy().replace('%', "%%")
}

#[cfg(target_os = "windows")]
fn apply_extracted_update(
    staging: &Path,
    extract_dir: &Path,
    current_exe: &Path,
    tag_name: &str,
    lang: UiLanguage,
) -> Result<String, String> {
    let new_exe = find_file_recursive(extract_dir, "formix.exe").ok_or_else(|| {
        lang.t(
            "formix.exe not found in downloaded archive.",
            "İndirilen pakette formix.exe bulunamadı.",
        )
        .to_string()
    })?;
    let new_profiles = new_exe
        .parent()
        .map(|p| p.join("profiles"))
        .filter(|p| p.is_dir());

    let target_dir = current_exe.parent().ok_or_else(|| {
        lang.t(
            "Could not determine target installation folder.",
            "Hedef kurulum klasörü belirlenemedi.",
        )
        .to_string()
    })?;
    let target_profiles = target_dir.join("profiles");

    let src_exe_s = escape_cmd_percent(&new_exe);
    let dst_exe_s = escape_cmd_percent(current_exe);
    let staging_s = escape_cmd_percent(staging);

    let script_path = staging.join("apply_update.cmd");
    let mut script = String::new();
    script.push_str("@echo off\r\n");
    script.push_str("setlocal\r\n");
    // Retry copying up to 10 times so Windows releases the running executable file lock cleanly.
    script.push_str("for /L %%i in (1,1,10) do (\r\n");
    script.push_str("  timeout /t 1 /nobreak >nul\r\n");
    script.push_str(&format!(
        "  copy /y \"{src_exe_s}\" \"{dst_exe_s}\" >nul 2>&1 && goto :copied\r\n"
    ));
    script.push_str(")\r\n");
    script.push_str(":copied\r\n");
    if let Some(src_prof) = new_profiles {
        let src_prof_s = escape_cmd_percent(&src_prof);
        let dst_prof_s = escape_cmd_percent(&target_profiles);
        script.push_str(&format!(
            "xcopy /e /i /y \"{src_prof_s}\" \"{dst_prof_s}\" >nul 2>&1\r\n"
        ));
    }
    script.push_str(&format!("start \"\" \"{dst_exe_s}\"\r\n"));
    script.push_str(&format!(
        "start \"\" /b cmd /c \"timeout /t 2 /nobreak >nul & rmdir /s /q \\\"{staging_s}\\\"\"\r\n"
    ));

    std::fs::write(&script_path, script).map_err(|err| {
        format!(
            "{}: {err}",
            lang.t(
                "Could not write update script",
                "Güncelleme betiği yazılamadı"
            )
        )
    })?;

    use std::os::windows::process::CommandExt;
    const DETACHED_PROCESS: u32 = 0x0000_0008;
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    std::process::Command::new("cmd.exe")
        .args(["/C"])
        .arg(&script_path)
        .creation_flags(DETACHED_PROCESS | CREATE_NO_WINDOW)
        .spawn()
        .map_err(|err| {
            format!(
                "{}: {err}",
                lang.t(
                    "Could not launch update helper",
                    "Güncelleme yardımcısı başlatılamadı"
                )
            )
        })?;

    info!("Scheduled Windows self-update to {}", tag_name);
    Ok(match lang {
        UiLanguage::English => format!("Formix {tag_name} is ready! Restarting application..."),
        UiLanguage::Turkish => format!("Formix {tag_name} hazır! Uygulama yeniden başlatılıyor..."),
    })
}

#[cfg(not(target_os = "windows"))]
fn apply_extracted_update(
    staging: &Path,
    extract_dir: &Path,
    current_exe: &Path,
    tag_name: &str,
    lang: UiLanguage,
) -> Result<String, String> {
    use std::os::unix::fs::PermissionsExt;

    let new_bin = find_file_recursive(extract_dir, "formix").ok_or_else(|| {
        lang.t(
            "formix binary not found in downloaded archive.",
            "İndirilen pakette formix ikili dosyası bulunamadı.",
        )
        .to_string()
    })?;
    let target_dir = current_exe.parent().ok_or_else(|| {
        lang.t(
            "Could not determine target installation folder.",
            "Hedef kurulum klasörü belirlenemedi.",
        )
        .to_string()
    })?;

    let tmp_target = target_dir.join(".formix.update.tmp");
    if let Err(err) = std::fs::copy(&new_bin, &tmp_target) {
        let _ = std::fs::remove_dir_all(staging);
        return Err(match lang {
            UiLanguage::English => format!(
                "No write permission for target folder ({}): {err}. For system packages use 'yay -Syu formix-bin' or install-linux.sh.",
                target_dir.display()
            ),
            UiLanguage::Turkish => format!(
                "Hedef dizine yazma izni yok ({}): {err}. Sistem paketi için 'yay -Syu formix-bin' veya install-linux.sh kullanın.",
                target_dir.display()
            ),
        });
    }

    let _ = std::fs::set_permissions(&tmp_target, std::fs::Permissions::from_mode(0o755));
    std::fs::rename(&tmp_target, current_exe).map_err(|err| {
        format!(
            "{}: {err}",
            lang.t("Could not replace executable", "Yeni sürüm taşınamadı")
        )
    })?;

    if let Some(src_profiles) = new_bin
        .parent()
        .map(|p| p.join("profiles"))
        .filter(|p| p.is_dir())
    {
        let dst_profiles = target_dir.join("profiles");
        let _ = std::fs::create_dir_all(&dst_profiles);
        if let Ok(entries) = std::fs::read_dir(&src_profiles) {
            for entry in entries.flatten() {
                let path = entry.path();
                if let Some(name) = path.file_name().filter(|_| path.is_file()) {
                    let _ = std::fs::copy(&path, dst_profiles.join(name));
                }
            }
        }
    }

    let _ = std::fs::remove_dir_all(staging);
    let _ = std::process::Command::new(current_exe).spawn();

    info!("Applied Linux self-update to {}", tag_name);
    Ok(match lang {
        UiLanguage::English => format!("Formix {tag_name} installed! Launching new version..."),
        UiLanguage::Turkish => format!("Formix {tag_name} kuruldu! Yeni sürüm başlatılıyor..."),
    })
}

fn find_file_recursive(dir: &Path, filename: &str) -> Option<PathBuf> {
    let entries = std::fs::read_dir(dir).ok()?;
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_file()
            && path
                .file_name()
                .and_then(|s| s.to_str())
                .is_some_and(|n| n.eq_ignore_ascii_case(filename))
        {
            return Some(path);
        }
        if path.is_dir() {
            if let Some(found) = find_file_recursive(&path, filename) {
                return Some(found);
            }
        }
    }
    None
}
