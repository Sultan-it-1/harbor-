//! Updates for the Windows app, from this repository's releases on GitHub. The web UI finds the
//! newest release (src/lib/updater/use-update.ts); this downloads its installer, checks it against
//! the SHA-256 written in the release's notes, and runs it in passive mode (a progress window, no
//! questions): it installs over this copy where it is installed, then starts Harbor again.
//!
//! Only `harbor-windows-setup.exe` from this repository's releases is downloaded, and only the
//! copy downloaded here is run.

use futures_util::StreamExt;
use serde::Serialize;
use sha2::{Digest, Sha256};
use std::path::{Path, PathBuf};
use std::sync::atomic::Ordering;
use std::time::Duration;
use tauri::ipc::Channel;
use tokio::io::AsyncWriteExt;

const RELEASES: &str = "https://github.com/Sultan-it-1/harbor-/releases/download/";
const INSTALLER: &str = "harbor-windows-setup.exe";

fn update_dir() -> PathBuf {
    std::env::temp_dir().join("harbor-update")
}

fn installer_path() -> PathBuf {
    update_dir().join(INSTALLER)
}

/// The installer an update ran (or a download left unfinished) isn't needed once Harbor starts
/// again. Done off the startup path; a file still in use stays until the next start.
pub fn remove_old_download() {
    let dir = update_dir();
    if dir.exists() {
        std::thread::spawn(move || {
            let _ = std::fs::remove_dir_all(dir);
        });
    }
}

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DownloadProgress {
    downloaded: u64,
    /// 0 when the server didn't say.
    total: u64,
}

/// A release's installer URL: `<RELEASES><tag>/harbor-windows-setup.exe`, the tag one plain path
/// segment.
fn is_release_installer(url: &str) -> bool {
    let Some(rest) = url.strip_prefix(RELEASES) else {
        return false;
    };
    let Some(tag) = rest.strip_suffix(&format!("/{INSTALLER}")) else {
        return false;
    };
    !tag.is_empty()
        && tag
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'.' || b == b'-' || b == b'_')
        && !tag.contains("..")
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

/// Downloads the installer at [url] and keeps it only if its SHA-256 is [sha256].
#[tauri::command]
pub async fn app_update_download(
    url: String,
    sha256: String,
    on_progress: Channel<DownloadProgress>,
) -> Result<(), String> {
    if !is_release_installer(&url) {
        return Err("Not an installer from Harbor's releases.".into());
    }
    let want = sha256.trim().to_ascii_lowercase();
    if want.len() != 64 || !want.bytes().all(|b| b.is_ascii_hexdigit()) {
        return Err("The release has no SHA-256 to check the download against.".into());
    }
    let dir = update_dir();
    tokio::fs::create_dir_all(&dir)
        .await
        .map_err(|e| format!("Couldn't make the download folder: {e}"))?;
    let part = dir.join(format!("{INSTALLER}.part"));
    let res = download_to(&url, &part, &on_progress).await;
    let have = match res {
        Ok(have) => have,
        Err(e) => {
            let _ = tokio::fs::remove_file(&part).await;
            return Err(e);
        }
    };
    if have != want {
        let _ = tokio::fs::remove_file(&part).await;
        return Err("The download doesn't match the release's SHA-256, so it wasn't kept.".into());
    }
    let dest = installer_path();
    let _ = tokio::fs::remove_file(&dest).await;
    tokio::fs::rename(&part, &dest)
        .await
        .map_err(|e| format!("Couldn't keep the download: {e}"))
}

/// Streams [url] to [path]; returns the file's SHA-256 (lowercase hex).
async fn download_to(
    url: &str,
    path: &Path,
    on_progress: &Channel<DownloadProgress>,
) -> Result<String, String> {
    let client = reqwest::Client::builder()
        .user_agent(concat!("Harbor-App/", env!("CARGO_PKG_VERSION")))
        .connect_timeout(Duration::from_secs(20))
        .read_timeout(Duration::from_secs(60))
        .build()
        .map_err(|e| format!("Download failed: {e}"))?;
    let res = client
        .get(url)
        .send()
        .await
        .map_err(|e| format!("Download failed: {e}"))?;
    if !res.status().is_success() {
        return Err(format!("Download failed: HTTP {}", res.status().as_u16()));
    }
    let total = res.content_length().unwrap_or(0);
    let mut file = tokio::fs::File::create(path)
        .await
        .map_err(|e| format!("Couldn't save the download: {e}"))?;
    let mut hasher = Sha256::new();
    let mut got: u64 = 0;
    let mut reported: u64 = 0;
    let _ = on_progress.send(DownloadProgress { downloaded: 0, total });
    let mut stream = res.bytes_stream();
    while let Some(chunk) = stream.next().await {
        let chunk = chunk.map_err(|e| format!("Download failed: {e}"))?;
        hasher.update(&chunk);
        file.write_all(&chunk)
            .await
            .map_err(|e| format!("Couldn't save the download: {e}"))?;
        got += chunk.len() as u64;
        if got - reported >= 256 * 1024 {
            reported = got;
            let _ = on_progress.send(DownloadProgress { downloaded: got, total });
        }
    }
    file.flush()
        .await
        .map_err(|e| format!("Couldn't save the download: {e}"))?;
    drop(file);
    if total > 0 && got != total {
        return Err("The download stopped before the end.".into());
    }
    let _ = on_progress.send(DownloadProgress { downloaded: got, total });
    Ok(hex(&hasher.finalize()))
}

/// Runs the downloaded installer and quits Harbor, the way the tray's Quit does (the web UI saves
/// what it has to first). The installer, in passive mode, installs over this copy and starts the
/// new one.
#[tauri::command]
pub async fn app_update_install(app: tauri::AppHandle) -> Result<(), String> {
    let path = installer_path();
    if !path.is_file() {
        return Err("The update hasn't been downloaded.".into());
    }
    if let Some(w) = tauri::Manager::get_webview_window(&app, "main") {
        use tauri::Emitter;
        crate::CLOSE_FLUSH_DONE.store(false, Ordering::SeqCst);
        let _ = w.emit("harbor://app-closing", ());
        for _ in 0..16 {
            if crate::CLOSE_FLUSH_DONE.load(Ordering::SeqCst) {
                break;
            }
            tokio::time::sleep(Duration::from_millis(50)).await;
        }
    }
    run_installer(&path)?;
    crate::shutdown_services(&app);
    app.exit(0);
    Ok(())
}

/// `/P`: passive (a progress window, no questions; it closes Harbor if it still runs). `/R`:
/// start Harbor when done. `/UPDATE`: an update of an installed copy. The same arguments Tauri's
/// own updater gives the installer.
#[cfg(windows)]
fn run_installer(path: &Path) -> Result<(), String> {
    use windows::core::{HSTRING, PCWSTR};
    use windows::Win32::UI::Shell::ShellExecuteW;
    use windows::Win32::UI::WindowsAndMessaging::SW_SHOW;
    let file = HSTRING::from(path.as_os_str());
    let params = HSTRING::from("/P /R /UPDATE");
    let verb = HSTRING::from("open");
    // ShellExecute (not CreateProcess) so Windows can ask for permission if the installer needs it.
    let code = unsafe {
        ShellExecuteW(
            None,
            PCWSTR(verb.as_ptr()),
            PCWSTR(file.as_ptr()),
            PCWSTR(params.as_ptr()),
            PCWSTR::null(),
            SW_SHOW,
        )
    };
    // Success is a value above 32.
    if code.0 as usize > 32 {
        Ok(())
    } else {
        Err(format!("Couldn't start the installer (error {}).", code.0 as usize))
    }
}

#[cfg(not(windows))]
fn run_installer(_path: &Path) -> Result<(), String> {
    Err("Updates install by themselves on Windows only.".into())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_this_repositorys_installers() {
        assert!(is_release_installer(
            "https://github.com/Sultan-it-1/harbor-/releases/download/windows-v1.3.0-15/harbor-windows-setup.exe"
        ));
        for url in [
            "https://github.com/someone/harbor-/releases/download/windows-v1.3.0-15/harbor-windows-setup.exe",
            "https://github.com/Sultan-it-1/harbor-/releases/download/windows-v1.3.0-15/other.exe",
            "https://github.com/Sultan-it-1/harbor-/releases/download/a/b/harbor-windows-setup.exe",
            "https://github.com/Sultan-it-1/harbor-/releases/download/../x/harbor-windows-setup.exe",
            "https://github.com/Sultan-it-1/harbor-/releases/download//harbor-windows-setup.exe",
            "http://github.com/Sultan-it-1/harbor-/releases/download/windows-v1.3.0-15/harbor-windows-setup.exe",
        ] {
            assert!(!is_release_installer(url), "{url}");
        }
    }

    #[test]
    fn hex_is_lowercase() {
        assert_eq!(hex(&[0x00, 0xab, 0xff]), "00abff");
    }
}
