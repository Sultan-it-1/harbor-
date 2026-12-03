use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::{Duration, Instant};

use futures_util::StreamExt;
use serde::Serialize;
use tauri::ipc::Channel;
use tauri::State;
use tokio::io::AsyncWriteExt;

pub struct DownloadState {
    tasks: Arc<Mutex<HashMap<String, Arc<AtomicBool>>>>,
    /// Every file a download was started for since the app opened: subtitles may be saved
    /// next to these (and next to a video or .part already on disk), nowhere else.
    dests: Arc<Mutex<HashSet<PathBuf>>>,
    /// A cancel that came before its download had started (pause or delete right after
    /// start): that start stops at once instead of running on unseen.
    early_cancels: Arc<Mutex<HashMap<String, Instant>>>,
}

impl DownloadState {
    pub fn new() -> Self {
        Self {
            tasks: Arc::new(Mutex::new(HashMap::new())),
            dests: Arc::new(Mutex::new(HashSet::new())),
            early_cancels: Arc::new(Mutex::new(HashMap::new())),
        }
    }

    /// Downloads transferring right now (a paused or queued one is not running here).
    pub fn running(&self) -> usize {
        lock(&self.tasks).len()
    }

    /// Stops every running download; what each one has is kept in its .part file.
    pub fn cancel_all(&self) {
        for flag in lock(&self.tasks).values() {
            flag.store(true, Ordering::Relaxed);
        }
    }
}

fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

#[derive(Clone, Serialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum DownloadEvent {
    Started { total: Option<u64>, resumed: u64 },
    Progress { received: u64, total: Option<u64> },
    Done { received: u64 },
    /// `code` says what went wrong in a way the page can act on: "expired" / "refused" (ask the
    /// source for a fresh link), "http_error", "not_media", "placeholder", "no_space", and
    /// "network" / "server" / "timeout" (worth trying again in a moment).
    Error {
        message: String,
        code: Option<String>,
        http: Option<u16>,
    },
    Canceled { received: u64 },
}

struct Failure {
    message: String,
    code: Option<&'static str>,
    http: Option<u16>,
}

enum DownloadEnd {
    Canceled(u64),
    Failed(Failure),
}

fn fail(message: impl Into<String>) -> DownloadEnd {
    DownloadEnd::Failed(Failure {
        message: message.into(),
        code: None,
        http: None,
    })
}

fn fail_coded(code: &'static str, message: impl Into<String>) -> DownloadEnd {
    DownloadEnd::Failed(Failure {
        message: message.into(),
        code: Some(code),
        http: None,
    })
}

fn is_no_space(e: &std::io::Error) -> bool {
    let code = e.raw_os_error().unwrap_or(0);
    if cfg!(windows) {
        // ERROR_HANDLE_DISK_FULL, ERROR_DISK_FULL
        code == 39 || code == 112
    } else {
        // ENOSPC
        code == 28
    }
}

fn io_fail(what: &str, e: std::io::Error) -> DownloadEnd {
    if is_no_space(&e) {
        return fail_coded("no_space", "not enough space on the disk");
    }
    fail(format!("{}: {}", what, e))
}

const EMIT_INTERVAL_MS: u128 = 250;
const EMIT_BYTES: u64 = 4 * 1024 * 1024;
/// No byte for this long: the connection is dead even if it was never closed.
const STALL_TIMEOUT: Duration = Duration::from_secs(60);

/// "bytes 100-199/1000" -> (100, Some(1000)); "bytes 100-199/*" -> (100, None);
/// "bytes */1000" (a 416 answer) -> (0, Some(1000)).
fn parse_content_range(value: &str) -> Option<(u64, Option<u64>)> {
    let rest = value.trim().strip_prefix("bytes")?.trim();
    let (range, total) = rest.split_once('/')?;
    let total = total.trim().parse::<u64>().ok();
    let range = range.trim();
    if range == "*" {
        return Some((0, total));
    }
    let start = range.split('-').next()?.trim().parse::<u64>().ok()?;
    Some((start, total))
}

/// Why a Content-Type can't be a video file, or None when it can (as the Android app checks).
fn not_media_type(content_type: &str) -> Option<&'static str> {
    let t = content_type
        .split(';')
        .next()
        .unwrap_or("")
        .trim()
        .to_ascii_lowercase();
    if t == "text/html" || t == "application/xhtml+xml" {
        Some("the server sent a web page")
    } else if t == "application/json" || t.ends_with("+json") {
        Some("the server sent an error message")
    } else if t.contains("mpegurl") {
        Some("the link is a streaming playlist (HLS), not a file")
    } else if t == "application/dash+xml" {
        Some("the link is a streaming playlist (DASH), not a file")
    } else {
        None
    }
}

/// Why the first bytes can't be a video file (a web page, JSON, a playlist), or None.
fn not_media_bytes(b: &[u8]) -> Option<&'static str> {
    let skip = b
        .iter()
        .take(64)
        .take_while(|c| matches!(**c, b' ' | b'\n' | b'\r' | b'\t' | 0xEF | 0xBB | 0xBF))
        .count();
    let end = b.len().min(skip + 64);
    let head = String::from_utf8_lossy(&b[skip..end]).to_ascii_lowercase();
    if head.starts_with("<!doctype html")
        || head.starts_with("<html")
        || head.starts_with("<head")
        || head.starts_with("<body")
    {
        Some("the server sent a web page")
    } else if head.starts_with("#extm3u") {
        Some("the link is a streaming playlist (HLS), not a file")
    } else if head.starts_with("<?xml") && head.contains("mpd") {
        Some("the link is a streaming playlist (DASH), not a file")
    } else if head.starts_with("{\"") || head.starts_with("{ \"") || head.starts_with("[{") {
        Some("the server sent an error message")
    } else {
        None
    }
}

fn http_failure(status: u16) -> DownloadEnd {
    let code = match status {
        404 | 410 => "expired",
        401 | 403 => "refused",
        408 | 429 => "server",
        s if s >= 500 => "server",
        _ => "http_error",
    };
    DownloadEnd::Failed(Failure {
        message: format!("HTTP {}", status),
        code: Some(code),
        http: Some(status),
    })
}

/// The whole file is `size` bytes, less than `min_bytes`: the short "not ready" clip a debrid
/// link answers with, not the video. What is on disk of it goes too, unless the .part is bigger
/// than that (then it is a piece of the real file from a link that worked before).
async fn too_small(part: &str, min_bytes: u64, size: u64) -> DownloadEnd {
    let on_disk = tokio::fs::metadata(part).await.map(|m| m.len()).unwrap_or(0);
    if on_disk < min_bytes {
        let _ = tokio::fs::remove_file(part).await;
    }
    fail_coded("placeholder", format!("{} bytes", size))
}

async fn wait_for_cancel(cancel: &AtomicBool) {
    while !cancel.load(Ordering::Relaxed) {
        tokio::time::sleep(Duration::from_millis(200)).await;
    }
}

// ---- keeping the computer awake ----------------------------------------------------------
// While a download runs, Windows must not go to sleep (it would cut the download off). A thread
// of its own holds the request, so it doesn't depend on (or undo) what the player asks for on
// other threads; Windows keeps the computer awake while any thread asks.

#[cfg(windows)]
mod keep_awake {
    use std::sync::mpsc::{channel, Sender};
    use std::sync::{Mutex, OnceLock};

    #[link(name = "kernel32")]
    extern "system" {
        fn SetThreadExecutionState(flags: u32) -> u32;
    }

    const ES_CONTINUOUS: u32 = 0x8000_0000;
    const ES_SYSTEM_REQUIRED: u32 = 0x0000_0001;

    static TX: OnceLock<Mutex<Option<Sender<bool>>>> = OnceLock::new();

    pub fn set(on: bool) {
        let tx = TX.get_or_init(|| {
            let (tx, rx) = channel::<bool>();
            let spawned = std::thread::Builder::new()
                .name("harbor-download-awake".into())
                .spawn(move || {
                    let mut held = false;
                    while let Ok(on) = rx.recv() {
                        if on == held {
                            continue;
                        }
                        let flags = if on {
                            ES_CONTINUOUS | ES_SYSTEM_REQUIRED
                        } else {
                            ES_CONTINUOUS
                        };
                        unsafe {
                            SetThreadExecutionState(flags);
                        }
                        held = on;
                    }
                });
            Mutex::new(spawned.ok().map(|_| tx))
        });
        if let Ok(guard) = tx.lock() {
            if let Some(sender) = guard.as_ref() {
                let _ = sender.send(on);
            }
        }
    }
}

#[cfg(not(windows))]
mod keep_awake {
    pub fn set(_on: bool) {}
}

// ---- closing the window while downloads run ------------------------------------------------

static CLOSE_CONFIRMED: AtomicBool = AtomicBool::new(false);
static CLOSE_PROMPT_OPEN: AtomicBool = AtomicBool::new(false);
static CLOSE_PROMPT_SEEN: AtomicBool = AtomicBool::new(false);

/// The main window is being closed (lib.rs). With downloads running, the page first asks what
/// to do (keep downloading in the tray, close anyway, or stay): true means "hold the close".
/// A page that doesn't take up the question at once (stuck, or an older page) doesn't block
/// closing: the window then closes as it always did.
pub fn hold_close_for_downloads(window: &tauri::Window) -> bool {
    use tauri::{Emitter, Manager};
    if CLOSE_CONFIRMED.load(Ordering::SeqCst) {
        return false;
    }
    let running = window
        .try_state::<DownloadState>()
        .map(|s| s.running())
        .unwrap_or(0);
    if running == 0 {
        return false;
    }
    // Already asking: the second click waits for that answer.
    if CLOSE_PROMPT_OPEN.swap(true, Ordering::SeqCst) {
        return true;
    }
    CLOSE_PROMPT_SEEN.store(false, Ordering::SeqCst);
    let _ = window.unminimize();
    let _ = window.show();
    let _ = window.set_focus();
    // The HDR player controls float above every window, the question's dialog included: out
    // of the way until it is answered ("stay" brings them back).
    crate::hdr_overlay::main_hidden(window.app_handle());
    let _ = window.emit(
        "harbor://downloads-close-prompt",
        serde_json::json!({ "count": running }),
    );
    let w = window.clone();
    std::thread::spawn(move || {
        for _ in 0..40 {
            std::thread::sleep(Duration::from_millis(50));
            if CLOSE_PROMPT_SEEN.load(Ordering::SeqCst) {
                return;
            }
        }
        CLOSE_CONFIRMED.store(true, Ordering::SeqCst);
        CLOSE_PROMPT_OPEN.store(false, Ordering::SeqCst);
        let _ = w.close();
    });
    true
}

/// The page got the "downloads are running" question and is showing it.
#[tauri::command]
pub fn download_close_prompt_seen() {
    CLOSE_PROMPT_SEEN.store(true, Ordering::SeqCst);
}

/// The answer to that question: "background" hides the window (the tray icon brings it back,
/// downloads keep going), "close" stops the downloads (their .part files stay, to carry on
/// next time) and closes, anything else keeps the window open.
#[tauri::command]
pub async fn download_close_answer(app: tauri::AppHandle, choice: String) {
    use tauri::Manager;
    CLOSE_PROMPT_SEEN.store(true, Ordering::SeqCst);
    CLOSE_PROMPT_OPEN.store(false, Ordering::SeqCst);
    let Some(window) = app.get_webview_window("main") else {
        return;
    };
    match choice.as_str() {
        "background" => {
            let _ = window.hide();
        }
        "close" => {
            CLOSE_CONFIRMED.store(true, Ordering::SeqCst);
            if let Some(state) = app.try_state::<DownloadState>() {
                state.cancel_all();
            }
            let _ = window.close();
        }
        _ => crate::hdr_overlay::main_shown(&app),
    }
}

// ---- downloads -----------------------------------------------------------------------------

/// Starts (or carries on with) a download to `dest`. What is already in `<dest>.part` is kept
/// and the rest is asked for with a Range request, so a paused, failed or interrupted download
/// resumes with the same id and path. `headers` are the stream's own (a debrid or addon link
/// that needs them); `min_bytes` refuses a file too small to be the video; `expect_total` is the
/// size the .part was started for (a fresh link to another file starts over instead of
/// appending to it).
#[tauri::command]
#[allow(clippy::too_many_arguments)]
pub async fn download_start(
    state: State<'_, DownloadState>,
    id: String,
    url: String,
    dest: String,
    headers: Option<HashMap<String, String>>,
    min_bytes: Option<u64>,
    expect_total: Option<u64>,
    on_event: Channel<DownloadEvent>,
) -> Result<(), String> {
    // A run of the same download still winding down (paused and resumed at once) stops first:
    // two writers on one .part would ruin it.
    let previous = lock(&state.tasks).get(&id).cloned();
    if let Some(prev) = previous {
        prev.store(true, Ordering::Relaxed);
        for _ in 0..100 {
            let still_running = lock(&state.tasks)
                .get(&id)
                .is_some_and(|f| Arc::ptr_eq(f, &prev));
            if !still_running {
                break;
            }
            tokio::time::sleep(Duration::from_millis(100)).await;
        }
    }
    let canceled_early = lock(&state.early_cancels)
        .remove(&id)
        .is_some_and(|at| at.elapsed() < Duration::from_secs(10));
    if canceled_early {
        let _ = on_event.send(DownloadEvent::Canceled { received: 0 });
        return Ok(());
    }
    let cancel = Arc::new(AtomicBool::new(false));
    lock(&state.tasks).insert(id.clone(), cancel.clone());
    lock(&state.dests).insert(PathBuf::from(&dest));
    keep_awake::set(true);

    let outcome = run_download(
        &url,
        &dest,
        headers.as_ref(),
        min_bytes.unwrap_or(0),
        expect_total,
        &cancel,
        &on_event,
    )
    .await;
    let left = {
        let mut tasks = lock(&state.tasks);
        if tasks.get(&id).is_some_and(|f| Arc::ptr_eq(f, &cancel)) {
            tasks.remove(&id);
        }
        tasks.len()
    };
    keep_awake::set(left > 0);

    match outcome {
        Ok(()) => Ok(()),
        Err(DownloadEnd::Canceled(received)) => {
            let _ = on_event.send(DownloadEvent::Canceled { received });
            Ok(())
        }
        Err(DownloadEnd::Failed(f)) => {
            let _ = on_event.send(DownloadEvent::Error {
                message: f.message.clone(),
                code: f.code.map(|c| c.to_string()),
                http: f.http,
            });
            Err(f.message)
        }
    }
}

#[tauri::command]
pub fn download_cancel(state: State<'_, DownloadState>, id: String) {
    let found = match lock(&state.tasks).get(&id) {
        Some(flag) => {
            flag.store(true, Ordering::Relaxed);
            true
        }
        None => false,
    };
    if !found {
        let mut early = lock(&state.early_cancels);
        early.retain(|_, at| at.elapsed() < Duration::from_secs(10));
        early.insert(id, Instant::now());
    }
}

async fn run_download(
    url: &str,
    dest: &str,
    headers: Option<&HashMap<String, String>>,
    min_bytes: u64,
    expect_total: Option<u64>,
    cancel: &Arc<AtomicBool>,
    on_event: &Channel<DownloadEvent>,
) -> Result<(), DownloadEnd> {
    let part = format!("{}.part", dest);
    if let Some(parent) = Path::new(dest).parent() {
        if !parent.as_os_str().is_empty() {
            tokio::fs::create_dir_all(parent)
                .await
                .map_err(|e| io_fail("folder", e))?;
        }
    }

    let client = reqwest::Client::builder()
        .user_agent("Harbor")
        .connect_timeout(Duration::from_secs(20))
        // The bytes as the server stores them: sizes and resume offsets must match the file.
        .no_gzip()
        .build()
        .map_err(|e| fail(format!("client: {}", e)))?;

    // Once: a .part the server can't carry on from (another file now, a wrong range) is
    // dropped and the download starts over.
    let mut restarted = false;
    loop {
        if cancel.load(Ordering::Relaxed) {
            return Err(DownloadEnd::Canceled(0));
        }
        let offset = match tokio::fs::metadata(&part).await {
            Ok(meta) => meta.len(),
            Err(_) => 0,
        };

        let mut req = client.get(url);
        if let Some(h) = headers {
            for (k, v) in h {
                if k.eq_ignore_ascii_case("range") {
                    continue;
                }
                req = req.header(k.as_str(), v.as_str());
            }
        }
        if offset > 0 {
            req = req.header(reqwest::header::RANGE, format!("bytes={}-", offset));
        }
        let resp = tokio::select! {
            r = tokio::time::timeout(Duration::from_secs(60), req.send()) => match r {
                Ok(Ok(resp)) => resp,
                Ok(Err(e)) => return Err(fail_coded("network", format!("request: {}", e))),
                Err(_) => return Err(fail_coded("timeout", "the server didn't answer")),
            },
            _ = wait_for_cancel(cancel) => return Err(DownloadEnd::Canceled(offset)),
        };
        let status = resp.status();

        if status == reqwest::StatusCode::RANGE_NOT_SATISFIABLE && offset > 0 {
            // Nothing left to send from there: either it is all here already, or the file on
            // the server changed. The size it reports tells which.
            let total = resp
                .headers()
                .get(reqwest::header::CONTENT_RANGE)
                .and_then(|h| h.to_str().ok())
                .and_then(parse_content_range)
                .and_then(|(_, t)| t);
            drop(resp);
            if let Some(t) = total {
                if t > 0 && t < min_bytes {
                    return Err(too_small(&part, min_bytes, t).await);
                }
            }
            if total.is_none() || total == Some(offset) {
                if offset < min_bytes {
                    return Err(too_small(&part, min_bytes, offset).await);
                }
                tokio::fs::rename(&part, dest)
                    .await
                    .map_err(|e| io_fail("rename", e))?;
                let _ = on_event.send(DownloadEvent::Started {
                    total: Some(offset),
                    resumed: offset,
                });
                let _ = on_event.send(DownloadEvent::Progress {
                    received: offset,
                    total: Some(offset),
                });
                let _ = on_event.send(DownloadEvent::Done { received: offset });
                return Ok(());
            }
            if restarted {
                return Err(fail("the server rejected the download range"));
            }
            let _ = tokio::fs::remove_file(&part).await;
            restarted = true;
            continue;
        }
        if !status.is_success() {
            return Err(http_failure(status.as_u16()));
        }

        // 206 from where we asked: carry on. 200: the server sends the whole file again.
        let range = if status == reqwest::StatusCode::PARTIAL_CONTENT {
            resp.headers()
                .get(reqwest::header::CONTENT_RANGE)
                .and_then(|h| h.to_str().ok())
                .and_then(parse_content_range)
        } else {
            None
        };
        let resuming = offset > 0 && range.is_some_and(|(start, _)| start == offset);
        let other_file = resuming
            && matches!(
                (expect_total, range.and_then(|(_, t)| t)),
                (Some(want), Some(got)) if want > 0 && want != got
            );
        if offset > 0 && status == reqwest::StatusCode::PARTIAL_CONTENT && (!resuming || other_file) {
            // A piece that doesn't start where the .part ends, or a piece of another file.
            drop(resp);
            if restarted {
                return Err(fail("the server sent the wrong range"));
            }
            let _ = tokio::fs::remove_file(&part).await;
            restarted = true;
            continue;
        }

        if let Some(ct) = resp
            .headers()
            .get(reqwest::header::CONTENT_TYPE)
            .and_then(|h| h.to_str().ok())
        {
            if let Some(why) = not_media_type(ct) {
                return Err(fail_coded("not_media", why));
            }
        }

        let length = resp.content_length();
        let total = if resuming {
            range
                .and_then(|(_, t)| t)
                .or_else(|| length.map(|l| offset + l))
        } else {
            length
        };
        // The server says how big the whole file is, and it is too small to be the video:
        // refused before a byte is written (and before a .part from a real file is touched).
        if let Some(t) = total {
            if t > 0 && t < min_bytes {
                return Err(too_small(&part, min_bytes, t).await);
            }
        }

        let mut received = if resuming { offset } else { 0 };
        let file = if resuming {
            tokio::fs::OpenOptions::new().append(true).open(&part).await
        } else {
            tokio::fs::File::create(&part).await
        }
        .map_err(|e| io_fail("open", e))?;
        let mut writer = tokio::io::BufWriter::with_capacity(1 << 20, file);

        let _ = on_event.send(DownloadEvent::Started {
            total,
            resumed: received,
        });

        let mut stream = resp.bytes_stream();
        let mut sniffed = resuming;
        let mut last_emit = Instant::now();
        let mut last_data = Instant::now();
        let mut since: u64 = 0;
        loop {
            if cancel.load(Ordering::Relaxed) {
                let _ = writer.flush().await;
                return Err(DownloadEnd::Canceled(received));
            }
            let next = match tokio::time::timeout(Duration::from_millis(500), stream.next()).await {
                Ok(next) => next,
                Err(_) => {
                    if last_data.elapsed() >= STALL_TIMEOUT {
                        let _ = writer.flush().await;
                        return Err(fail_coded("network", "the connection stalled"));
                    }
                    continue;
                }
            };
            let Some(chunk) = next else {
                break;
            };
            let bytes = match chunk {
                Ok(bytes) => bytes,
                Err(e) => {
                    let _ = writer.flush().await;
                    return Err(fail_coded("network", format!("stream: {}", e)));
                }
            };
            last_data = Instant::now();
            if !sniffed {
                sniffed = true;
                if let Some(why) = not_media_bytes(&bytes) {
                    drop(writer);
                    let _ = tokio::fs::remove_file(&part).await;
                    return Err(fail_coded("not_media", why));
                }
            }
            writer
                .write_all(&bytes)
                .await
                .map_err(|e| io_fail("write", e))?;
            received += bytes.len() as u64;
            since += bytes.len() as u64;
            if last_emit.elapsed().as_millis() >= EMIT_INTERVAL_MS || since >= EMIT_BYTES {
                let _ = on_event.send(DownloadEvent::Progress { received, total });
                last_emit = Instant::now();
                since = 0;
            }
        }

        writer.flush().await.map_err(|e| io_fail("flush", e))?;
        drop(writer);
        if let Some(t) = total {
            if received < t {
                return Err(fail_coded("network", "the connection closed early"));
            }
        }
        // The server never said the size, and what came is too small to be the video.
        if received < min_bytes {
            return Err(too_small(&part, min_bytes, received).await);
        }
        tokio::fs::rename(&part, dest)
            .await
            .map_err(|e| io_fail("rename", e))?;

        let _ = on_event.send(DownloadEvent::Progress { received, total });
        let _ = on_event.send(DownloadEvent::Done { received });
        return Ok(());
    }
}

// ---- subtitles saved next to a download ----------------------------------------------------

/// Largest subtitle accepted, downloaded or unpacked (a real one is well under 1 MB).
const MAX_SUB_BYTES: usize = 8 * 1024 * 1024;

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SavedSubtitle {
    path: String,
    /// Named "<video>.<lang>.<ext>" (or "<video>.<ext>"): mpv loads it with the video by itself.
    auto_load: bool,
}

/// Downloads a subtitle (gzip / zip unpacked, an Arabic/Persian/Urdu legacy code page turned
/// into UTF-8) and saves it next to a download's video as "<video name>.<lang>.<srt|vtt|ass>",
/// so it plays with the file offline. Only next to a download of this app: a video started in
/// this session, or a video / .part on disk; the name is always built here.
#[tauri::command]
pub async fn download_save_subtitle(
    state: State<'_, DownloadState>,
    url: String,
    video: String,
    lang: Option<String>,
) -> Result<SavedSubtitle, String> {
    let video_path = PathBuf::from(&video);
    if !video_path.is_absolute() {
        return Err("not a download".into());
    }
    let known = lock(&state.dests).contains(&video_path);
    let part_path = PathBuf::from(format!("{}.part", video));
    if !known && !video_path.is_file() && !part_path.is_file() {
        return Err("not a download".into());
    }
    let dir = video_path
        .parent()
        .filter(|d| d.is_dir())
        .ok_or("the download's folder is missing")?
        .to_path_buf();
    let stem = video_path
        .file_stem()
        .and_then(|s| s.to_str())
        .filter(|s| !s.is_empty())
        .ok_or("not a download")?
        .to_string();
    let lower = url.to_ascii_lowercase();
    if !lower.starts_with("http://") && !lower.starts_with("https://") {
        return Err("unsupported subtitle address".into());
    }

    let raw = fetch_subtitle(&url).await?;
    let unpacked = unpack_subtitle(&raw)?;
    let tag = clean_lang_tag(lang.as_deref());
    let text = to_utf8(unpacked, &tag);
    let ext = sniff_subtitle(&text).ok_or("not a subtitle file")?;

    let mut chosen: Option<(PathBuf, bool)> = None;
    for n in 1..100u32 {
        let name = match (tag.is_empty(), n) {
            (false, 1) => format!("{}.{}.{}", stem, tag, ext),
            (false, _) => format!("{}.{}.{}.{}", stem, tag, n, ext),
            (true, 1) => format!("{}.{}", stem, ext),
            (true, _) => format!("{}.{}.{}", stem, n, ext),
        };
        let candidate = dir.join(&name);
        if !candidate.exists() {
            chosen = Some((candidate, n == 1));
            break;
        }
    }
    let (path, auto_load) = chosen.ok_or("too many subtitles")?;
    if path.parent() != Some(dir.as_path()) {
        return Err("bad subtitle name".into());
    }
    tokio::fs::write(&path, &text)
        .await
        .map_err(|e| format!("write: {}", e))?;
    Ok(SavedSubtitle {
        path: path.to_string_lossy().to_string(),
        auto_load,
    })
}

async fn fetch_subtitle(url: &str) -> Result<Vec<u8>, String> {
    let client = reqwest::Client::builder()
        .connect_timeout(Duration::from_secs(10))
        .timeout(Duration::from_secs(30))
        .gzip(true)
        .build()
        .map_err(|e| format!("client: {}", e))?;
    let res = client
        .get(url)
        .header(
            reqwest::header::USER_AGENT,
            "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/120 Safari/537.36",
        )
        .header(reqwest::header::ACCEPT, "*/*")
        .send()
        .await
        .map_err(|e| format!("fetch: {}", e))?;
    if !res.status().is_success() {
        return Err(format!("HTTP {}", res.status().as_u16()));
    }
    if res
        .content_length()
        .is_some_and(|n| n > MAX_SUB_BYTES as u64)
    {
        return Err("subtitle too large".into());
    }
    let mut out: Vec<u8> = Vec::new();
    let mut stream = res.bytes_stream();
    while let Some(chunk) = stream.next().await {
        let chunk = chunk.map_err(|e| format!("read: {}", e))?;
        if out.len() + chunk.len() > MAX_SUB_BYTES {
            return Err("subtitle too large".into());
        }
        out.extend_from_slice(&chunk);
    }
    Ok(out)
}

/// gzip / zip unpacking with a size cap: a tiny archive must not inflate into gigabytes.
fn unpack_subtitle(raw: &[u8]) -> Result<Vec<u8>, String> {
    use std::io::Read;
    if raw.len() > 2 && raw[0] == 0x1f && raw[1] == 0x8b {
        let mut out = Vec::new();
        flate2::read::GzDecoder::new(raw)
            .take(MAX_SUB_BYTES as u64 + 1)
            .read_to_end(&mut out)
            .map_err(|e| format!("gunzip: {}", e))?;
        if out.len() > MAX_SUB_BYTES {
            return Err("subtitle too large after unpacking".into());
        }
        return Ok(out);
    }
    if raw.len() > 30 && raw[..4] == [b'P', b'K', 3, 4] {
        return unzip_subtitle(raw);
    }
    Ok(raw.to_vec())
}

/// The first .srt / .vtt / .ass / .ssa in a zip (walking its local file headers).
fn unzip_subtitle(raw: &[u8]) -> Result<Vec<u8>, String> {
    use std::io::Read;
    let u16_at = |i: usize| -> usize {
        raw.get(i..i + 2)
            .map(|b| u16::from_le_bytes([b[0], b[1]]) as usize)
            .unwrap_or(0)
    };
    let u32_at = |i: usize| -> usize {
        raw.get(i..i + 4)
            .map(|b| u32::from_le_bytes([b[0], b[1], b[2], b[3]]) as usize)
            .unwrap_or(0)
    };
    let mut pos = 0usize;
    while pos + 30 <= raw.len() && raw[pos..pos + 4] == [b'P', b'K', 3, 4] {
        let flags = u16_at(pos + 6);
        let method = u16_at(pos + 8);
        let compressed = u32_at(pos + 18);
        let name_len = u16_at(pos + 26);
        let extra_len = u16_at(pos + 28);
        let name_start = pos + 30;
        let data_start = name_start + name_len + extra_len;
        if data_start > raw.len() {
            break;
        }
        // Bit 3: the sizes come after the data, so only the entry's own end tells where it stops.
        let sized = flags & 0x08 == 0;
        let name = String::from_utf8_lossy(&raw[name_start..name_start + name_len]).to_ascii_lowercase();
        let is_sub = [".srt", ".vtt", ".ass", ".ssa"]
            .iter()
            .any(|e| name.ends_with(e));
        if is_sub {
            let data = if sized {
                raw.get(data_start..data_start + compressed)
                    .ok_or("broken zip")?
            } else {
                &raw[data_start..]
            };
            let mut out = Vec::new();
            match method {
                0 if sized => out.extend_from_slice(data),
                8 => {
                    flate2::read::DeflateDecoder::new(data)
                        .take(MAX_SUB_BYTES as u64 + 1)
                        .read_to_end(&mut out)
                        .map_err(|e| format!("unzip: {}", e))?;
                }
                _ => return Err("unsupported zip".into()),
            }
            if out.len() > MAX_SUB_BYTES {
                return Err("subtitle too large after unpacking".into());
            }
            return Ok(out);
        }
        if !sized {
            break;
        }
        pos = data_start + compressed;
    }
    Err("no subtitle in the zip".into())
}

/// A language tag mpv reads from a file name ("en", "ara", "pt-br"); empty when there is none.
fn clean_lang_tag(lang: Option<&str>) -> String {
    let raw = lang.unwrap_or("").trim().to_ascii_lowercase().replace('_', "-");
    let mut parts = raw.split('-');
    let primary: String = parts.next().unwrap_or("").to_string();
    if !(2..=3).contains(&primary.len()) || !primary.chars().all(|c| c.is_ascii_lowercase()) {
        return String::new();
    }
    let mut tag = primary;
    if let Some(region) = parts.next() {
        if (2..=8).contains(&region.len()) && region.chars().all(|c| c.is_ascii_lowercase()) {
            tag.push('-');
            tag.push_str(region);
        }
    }
    if tag == "und" {
        return String::new();
    }
    tag
}

/// Turns a UTF-16 file, or an Arabic / Persian / Urdu file in windows-1256, into UTF-8. Other
/// text is kept as it is (mpv works out the code page of the rest itself).
fn to_utf8(bytes: Vec<u8>, lang: &str) -> Vec<u8> {
    if bytes.len() >= 2 && bytes[0] == 0xFF && bytes[1] == 0xFE {
        return utf16_to_utf8(&bytes[2..], true);
    }
    if bytes.len() >= 2 && bytes[0] == 0xFE && bytes[1] == 0xFF {
        return utf16_to_utf8(&bytes[2..], false);
    }
    if std::str::from_utf8(&bytes).is_ok() {
        return bytes;
    }
    let primary = lang.split('-').next().unwrap_or("");
    if matches!(
        primary,
        "ar" | "ara" | "fa" | "fas" | "per" | "ur" | "urd" | "ku" | "kur" | "ps" | "pus"
    ) {
        return cp1256_to_utf8(&bytes);
    }
    bytes
}

fn utf16_to_utf8(b: &[u8], little_endian: bool) -> Vec<u8> {
    let units: Vec<u16> = b
        .chunks_exact(2)
        .map(|c| {
            if little_endian {
                u16::from_le_bytes([c[0], c[1]])
            } else {
                u16::from_be_bytes([c[0], c[1]])
            }
        })
        .collect();
    String::from_utf16_lossy(&units).into_bytes()
}

/// windows-1256, bytes 0x80-0xFF.
const CP1256_HIGH: [u16; 128] = [
    0x20AC, 0x067E, 0x201A, 0x0192, 0x201E, 0x2026, 0x2020, 0x2021,
    0x02C6, 0x2030, 0x0679, 0x2039, 0x0152, 0x0686, 0x0698, 0x0688,
    0x06AF, 0x2018, 0x2019, 0x201C, 0x201D, 0x2022, 0x2013, 0x2014,
    0x06A9, 0x2122, 0x0691, 0x203A, 0x0153, 0x200C, 0x200D, 0x06BA,
    0x00A0, 0x060C, 0x00A2, 0x00A3, 0x00A4, 0x00A5, 0x00A6, 0x00A7,
    0x00A8, 0x00A9, 0x06BE, 0x00AB, 0x00AC, 0x00AD, 0x00AE, 0x00AF,
    0x00B0, 0x00B1, 0x00B2, 0x00B3, 0x00B4, 0x00B5, 0x00B6, 0x00B7,
    0x00B8, 0x00B9, 0x061B, 0x00BB, 0x00BC, 0x00BD, 0x00BE, 0x061F,
    0x06C1, 0x0621, 0x0622, 0x0623, 0x0624, 0x0625, 0x0626, 0x0627,
    0x0628, 0x0629, 0x062A, 0x062B, 0x062C, 0x062D, 0x062E, 0x062F,
    0x0630, 0x0631, 0x0632, 0x0633, 0x0634, 0x0635, 0x0636, 0x00D7,
    0x0637, 0x0638, 0x0639, 0x063A, 0x0640, 0x0641, 0x0642, 0x0643,
    0x00E0, 0x0644, 0x00E2, 0x0645, 0x0646, 0x0647, 0x0648, 0x00E7,
    0x00E8, 0x00E9, 0x00EA, 0x00EB, 0x0649, 0x064A, 0x00EE, 0x00EF,
    0x064B, 0x064C, 0x064D, 0x064E, 0x00F4, 0x064F, 0x0650, 0x00F7,
    0x0651, 0x00F9, 0x0652, 0x00FB, 0x00FC, 0x200E, 0x200F, 0x06D2,
];

fn cp1256_to_utf8(b: &[u8]) -> Vec<u8> {
    let mut s = String::with_capacity(b.len() * 2);
    for &c in b {
        if c < 0x80 {
            s.push(c as char);
        } else {
            let cp = CP1256_HIGH[(c - 0x80) as usize] as u32;
            s.push(char::from_u32(cp).unwrap_or('\u{FFFD}'));
        }
    }
    s.into_bytes()
}

/// SRT / VTT / ASS from the text itself (addon subtitle addresses often have no extension).
fn sniff_subtitle(text: &[u8]) -> Option<&'static str> {
    let head = String::from_utf8_lossy(&text[..text.len().min(256 * 1024)]);
    let trimmed = head.trim_start_matches('\u{feff}').trim_start();
    if trimmed.starts_with("WEBVTT") {
        return Some("vtt");
    }
    let lower = head.to_ascii_lowercase();
    if lower.contains("[script info]") || lower.contains("[events]") {
        return Some("ass");
    }
    if head.contains("-->") {
        return Some("srt");
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn content_range() {
        assert_eq!(parse_content_range("bytes 100-199/1000"), Some((100, Some(1000))));
        assert_eq!(parse_content_range("bytes 100-199/*"), Some((100, None)));
        assert_eq!(parse_content_range("bytes */1000"), Some((0, Some(1000))));
        assert_eq!(parse_content_range("garbage"), None);
    }

    #[test]
    fn lang_tags() {
        assert_eq!(clean_lang_tag(Some("en")), "en");
        assert_eq!(clean_lang_tag(Some("pt-br")), "pt-br");
        assert_eq!(clean_lang_tag(Some("es-419")), "es");
        assert_eq!(clean_lang_tag(Some("English")), "");
        assert_eq!(clean_lang_tag(Some("und")), "");
        assert_eq!(clean_lang_tag(None), "");
    }

    #[test]
    fn arabic_code_page() {
        // "سلام" in windows-1256
        let out = to_utf8(vec![0xD3, 0xE1, 0xC7, 0xE3], "ar");
        assert_eq!(String::from_utf8(out).unwrap(), "سلام");
        // UTF-8 stays as it is
        let utf8 = "مرحبا".as_bytes().to_vec();
        assert_eq!(to_utf8(utf8.clone(), "ar"), utf8);
    }

    #[test]
    fn sniffing() {
        assert_eq!(sniff_subtitle(b"WEBVTT\n\n00:01.000 --> 00:02.000\nhi"), Some("vtt"));
        assert_eq!(sniff_subtitle(b"1\n00:00:01,000 --> 00:00:02,000\nhi"), Some("srt"));
        assert_eq!(sniff_subtitle(b"[Script Info]\nTitle: x"), Some("ass"));
        assert_eq!(sniff_subtitle(b"<html>"), None);
        assert_eq!(not_media_bytes(b"  <!DOCTYPE html><html>"), Some("the server sent a web page"));
        assert_eq!(not_media_bytes(&[0x1A, 0x45, 0xDF, 0xA3]), None);
    }
}
