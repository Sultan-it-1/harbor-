//! "Open in another player": finds the media players installed on this computer and starts one
//! with the stream Harbor is playing, at the same position when the player can do that.
//!
//! A player is always started directly with a list of arguments, never through a shell, so an
//! address with spaces, quotes, `&`, `%` or `^` reaches the player exactly as it is.

use std::collections::HashMap;
use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use serde::{Deserialize, Serialize};

use crate::stream_proxy::ProxyState;

#[cfg(windows)]
const CREATE_NO_WINDOW: u32 = 0x0800_0000;

#[derive(Clone, Copy, PartialEq, Eq)]
#[cfg_attr(not(windows), allow(dead_code))]
enum Player {
    Vlc,
    Mpv,
    PotPlayer,
    MpcHc,
}

/// The players we look for, in the order the menu lists them. PotPlayer and MPC-HC only
/// exist for Windows.
#[cfg(windows)]
const PLAYERS: &[Player] = &[Player::Vlc, Player::Mpv, Player::PotPlayer, Player::MpcHc];
#[cfg(not(windows))]
const PLAYERS: &[Player] = &[Player::Vlc, Player::Mpv];

impl Player {
    fn id(self) -> &'static str {
        match self {
            Player::Vlc => "vlc",
            Player::Mpv => "mpv",
            Player::PotPlayer => "potplayer",
            Player::MpcHc => "mpc-hc",
        }
    }

    fn name(self) -> &'static str {
        match self {
            Player::Vlc => "VLC",
            Player::Mpv => "mpv",
            Player::PotPlayer => "PotPlayer",
            Player::MpcHc => "MPC-HC",
        }
    }

    fn from_id(id: &str) -> Option<Self> {
        PLAYERS.iter().copied().find(|p| p.id() == id)
    }

    /// Whether the player has a command-line option for sending this request header.
    fn sends_header(self, name: &str) -> bool {
        match self {
            Player::Mpv => true,
            // VLC and PotPlayer only have options for these two.
            Player::Vlc | Player::PotPlayer => {
                name.eq_ignore_ascii_case("user-agent") || name.eq_ignore_ascii_case("referer")
            }
            Player::MpcHc => false,
        }
    }
}

/// The program names a player has when it is found through the PATH.
#[cfg(windows)]
fn program_names(p: Player) -> &'static [&'static str] {
    match p {
        Player::Vlc => &["vlc.exe"],
        Player::Mpv => &["mpv.exe"],
        Player::PotPlayer => &["PotPlayerMini64.exe", "PotPlayerMini.exe"],
        Player::MpcHc => &["mpc-hc64.exe", "mpc-hc.exe"],
    }
}

#[cfg(not(windows))]
fn program_names(p: Player) -> &'static [&'static str] {
    match p {
        Player::Vlc => &["vlc"],
        Player::Mpv => &["mpv"],
        Player::PotPlayer | Player::MpcHc => &[],
    }
}

fn env_dir(var: &str) -> Option<PathBuf> {
    std::env::var_os(var).filter(|v| !v.is_empty()).map(PathBuf::from)
}

/// Where the installers put each player on Windows. Checked before the PATH because the
/// installers of VLC, PotPlayer and MPC-HC don't add themselves to it.
#[cfg(windows)]
fn install_locations(p: Player) -> Vec<PathBuf> {
    // Both Program Files folders: from the environment, and at their usual place in case the
    // variables are missing.
    let mut program_dirs: Vec<PathBuf> = Vec::new();
    let usual = [PathBuf::from(r"C:\Program Files"), PathBuf::from(r"C:\Program Files (x86)")];
    let from_env = ["ProgramW6432", "ProgramFiles", "ProgramFiles(x86)"]
        .iter()
        .filter_map(|v| env_dir(v));
    for d in from_env.chain(usual) {
        if !program_dirs.iter().any(|x| x.as_os_str().eq_ignore_ascii_case(d.as_os_str())) {
            program_dirs.push(d);
        }
    }
    let local = env_dir("LOCALAPPDATA");
    let home = env_dir("USERPROFILE");
    let program_data = env_dir("ProgramData");

    let mut out = Vec::new();
    match p {
        Player::Vlc => {
            for d in &program_dirs {
                out.push(d.join(r"VideoLAN\VLC\vlc.exe"));
            }
        }
        Player::Mpv => {
            // mpv has no installer: people unpack it somewhere or use a package manager.
            for d in &program_dirs {
                out.push(d.join(r"mpv\mpv.exe"));
            }
            if let Some(l) = &local {
                out.push(l.join(r"Programs\mpv\mpv.exe"));
                out.push(l.join(r"Microsoft\WinGet\Links\mpv.exe"));
            }
            if let Some(h) = &home {
                out.push(h.join(r"scoop\apps\mpv\current\mpv.exe"));
            }
            if let Some(pd) = &program_data {
                out.push(pd.join(r"scoop\apps\mpv\current\mpv.exe"));
                out.push(pd.join(r"chocolatey\bin\mpv.exe"));
            }
        }
        Player::PotPlayer => {
            for d in &program_dirs {
                for sub in [r"DAUM\PotPlayer", "PotPlayer", r"Kakao\PotPlayer"] {
                    for exe in ["PotPlayerMini64.exe", "PotPlayerMini.exe"] {
                        out.push(d.join(sub).join(exe));
                    }
                }
            }
        }
        Player::MpcHc => {
            // Its own installer, and the copy that comes with the K-Lite Codec Pack.
            for d in &program_dirs {
                for sub in ["MPC-HC", r"K-Lite Codec Pack\MPC-HC64", r"K-Lite Codec Pack\MPC-HC"] {
                    for exe in ["mpc-hc64.exe", "mpc-hc.exe"] {
                        out.push(d.join(sub).join(exe));
                    }
                }
            }
        }
    }
    out
}

/// Where VLC and mpv usually are on macOS. An app started from the Dock has a short PATH, so
/// the Homebrew and MacPorts folders are listed here too.
#[cfg(target_os = "macos")]
fn install_locations(p: Player) -> Vec<PathBuf> {
    let mut apps = vec![PathBuf::from("/Applications")];
    if let Some(h) = env_dir("HOME") {
        apps.push(h.join("Applications"));
    }
    let mut out = Vec::new();
    match p {
        Player::Vlc => {
            for a in &apps {
                out.push(a.join("VLC.app/Contents/MacOS/VLC"));
            }
        }
        Player::Mpv => {
            for a in &apps {
                out.push(a.join("mpv.app/Contents/MacOS/mpv"));
            }
            for d in ["/opt/homebrew/bin", "/usr/local/bin", "/opt/local/bin"] {
                out.push(Path::new(d).join("mpv"));
            }
        }
        Player::PotPlayer | Player::MpcHc => {}
    }
    out
}

/// Where VLC and mpv usually are on Linux, including the launchers Snap and Flatpak create.
/// An app started from the desktop menu can have a short PATH, so these are listed too.
#[cfg(all(unix, not(target_os = "macos")))]
fn install_locations(p: Player) -> Vec<PathBuf> {
    let (bin, flatpak) = match p {
        Player::Vlc => ("vlc", "org.videolan.VLC"),
        Player::Mpv => ("mpv", "io.mpv.Mpv"),
        Player::PotPlayer | Player::MpcHc => return Vec::new(),
    };
    let mut out: Vec<PathBuf> = ["/usr/bin", "/usr/local/bin", "/snap/bin"]
        .iter()
        .map(|d| Path::new(d).join(bin))
        .collect();
    out.push(Path::new("/var/lib/flatpak/exports/bin").join(flatpak));
    if let Some(h) = env_dir("HOME") {
        out.push(h.join(".local/share/flatpak/exports/bin").join(flatpak));
    }
    out
}

fn usable(path: &Path) -> bool {
    match std::fs::metadata(path) {
        Ok(m) if m.is_file() => {
            #[cfg(unix)]
            {
                use std::os::unix::fs::PermissionsExt;
                m.permissions().mode() & 0o111 != 0
            }
            #[cfg(not(unix))]
            {
                true
            }
        }
        _ => false,
    }
}

fn find(p: Player) -> Option<PathBuf> {
    if let Some(found) = install_locations(p).into_iter().find(|c| usable(c)) {
        return Some(found);
    }
    let path = std::env::var_os("PATH")?;
    std::env::split_paths(&path)
        // A relative entry would mean "the current folder", which could run anything.
        .filter(|dir| dir.is_absolute())
        .flat_map(|dir| program_names(p).iter().map(move |n| dir.join(n)))
        .find(|c| usable(c))
}

/// The picture-in-picture window (its label in pip.rs).
const PIP_LABEL: &str = "harbor-pip";

/// Whether a request to start another program may come from this window and page: only
/// Harbor's own pages in the windows that play video (the main window, the controls drawn over
/// the HDR picture, picture-in-picture). Not the in-app browser, which shows other sites, and
/// not a window that went to a web address.
fn allowed_caller(label: &str, page: Option<&url::Url>) -> bool {
    let window_ok = label == "main" || label == crate::hdr_overlay::HDR_OVERLAY_LABEL || label == PIP_LABEL;
    let Some(page) = page else {
        return false;
    };
    let page_ok = match (page.scheme(), page.host_str()) {
        // The built app: tauri://localhost on macOS and Linux, http(s)://tauri.localhost on Windows.
        ("tauri", Some("localhost")) => true,
        ("http" | "https", Some("tauri.localhost")) => true,
        // `tauri dev` serves the pages from the dev server.
        ("http", Some("localhost" | "127.0.0.1")) => cfg!(debug_assertions),
        _ => false,
    };
    window_ok && page_ok
}

fn check_caller(webview: &tauri::Webview) -> Result<(), String> {
    // Read back as text, so it doesn't matter which copy of the url crate Tauri's type is from.
    let page = webview.url().ok().and_then(|u| url::Url::parse(u.as_str()).ok());
    if allowed_caller(webview.label(), page.as_ref()) {
        Ok(())
    } else {
        Err(format!("not allowed from the {} window", webview.label()))
    }
}

#[derive(Serialize)]
pub struct ExternalPlayer {
    id: &'static str,
    name: &'static str,
    path: String,
    /// "system" only: whether the system's default app can be given a network stream.
    #[serde(skip_serializing_if = "Option::is_none")]
    streams: Option<bool>,
}

/// The supported players that are installed, in menu order. On Windows the system's default
/// app comes last, saying whether it can open a stream; elsewhere it is not in the list and
/// the page always offers it.
#[tauri::command]
pub async fn external_players_list(webview: tauri::Webview) -> Result<Vec<ExternalPlayer>, String> {
    check_caller(&webview)?;
    tauri::async_runtime::spawn_blocking(|| {
        #[allow(unused_mut)]
        let mut list: Vec<ExternalPlayer> = PLAYERS
            .iter()
            .filter_map(|&p| {
                find(p).map(|path| ExternalPlayer {
                    id: p.id(),
                    name: p.name(),
                    path: path.to_string_lossy().into_owned(),
                    streams: None,
                })
            })
            .collect();
        #[cfg(windows)]
        {
            // No path: for a file Windows picks the app by that file's own type.
            list.push(ExternalPlayer {
                id: "system",
                name: "",
                path: String::new(),
                streams: Some(default_video_app(None).is_some()),
            });
        }
        list
    })
    .await
    .map_err(|e| e.to_string())
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct OpenArgs {
    /// A player id from the list, or "system" for the system's default app.
    pub player: String,
    pub url: String,
    #[serde(default)]
    pub title: Option<String>,
    #[serde(default)]
    pub start_sec: Option<f64>,
    #[serde(default)]
    pub headers: HashMap<String, String>,
}

enum Target {
    File(PathBuf),
    Url(String),
}

/// Network addresses a player may get. Anything else (javascript:, magnet:, ...) is refused.
const URL_SCHEMES: &[&str] = &["http", "https", "rtmp", "rtmps", "rtsp", "rtp", "udp", "mms", "mmsh", "srt"];

/// Video and audio file types. The system's default app is only given a local file of one of
/// these types: for anything else (a program, a script, a shortcut, an .hta page) the default
/// app would run it.
const MEDIA_EXTENSIONS: &[&str] = &[
    "mkv", "mp4", "m4v", "avi", "mov", "webm", "ts", "m2ts", "mts", "wmv", "flv", "mpg", "mpeg", "ogv", "3gp",
    "mka", "mp3", "flac", "m4a", "aac", "opus", "wav", "ogg",
];

fn has_media_extension(p: &Path) -> bool {
    #[cfg(windows)]
    {
        // "a.hta:x.mkv" is a hidden stream inside a.hta, not a video file.
        if p.file_name().is_some_and(|n| n.to_string_lossy().contains(':')) {
            return false;
        }
    }
    p.extension()
        .and_then(|e| e.to_str())
        .is_some_and(|e| MEDIA_EXTENSIONS.iter().any(|m| e.eq_ignore_ascii_case(m)))
}

/// A path on another computer: a network share ("\\server\share\...") or a WebDAV folder
/// ("\\host@SSL\DavWWWRoot\..."). Even looking at one reaches out to that computer.
fn looks_remote(p: &Path) -> bool {
    let s = p.as_os_str().to_string_lossy();
    let lower = s.to_ascii_lowercase();
    s.starts_with(r"\\") || s.starts_with("//") || lower.contains("@ssl") || lower.contains("davwwwroot")
}

/// Whether a local file may be handed on. The system's default app only gets video and audio
/// files. A player only gets the path as an argument and never runs it, so it may have any
/// file on this computer, but nothing other than video or audio from another computer.
/// Checked before the file is looked at.
fn check_file(p: &Path, for_system: bool) -> Result<(), String> {
    if has_media_extension(p) {
        return Ok(());
    }
    if for_system || looks_remote(p) {
        return Err(format!("not a video or audio file: {}", p.display()));
    }
    Ok(())
}

/// `for_system`: the address is for the system's default app rather than a player.
fn parse_target(input: &str, for_system: bool) -> Result<Target, String> {
    let s = input.trim();
    if s.is_empty() {
        return Err("nothing is playing".into());
    }
    let file = |raw: PathBuf| -> Result<Target, String> {
        // Rebuilt from its parts, so "C:/a/b.mkv" becomes "C:\a\b.mkv" on Windows: not every
        // player there takes forward slashes.
        let p: PathBuf = raw.components().collect();
        // Both as given and rebuilt: rebuilding can turn "//server/x" into "/server/x".
        check_file(&raw, for_system)?;
        check_file(&p, for_system)?;
        if p.exists() {
            Ok(Target::File(p))
        } else {
            Err(format!("the file is not there any more: {}", p.display()))
        }
    };
    if s.get(..7).is_some_and(|head| head.eq_ignore_ascii_case("file://")) {
        let path = url::Url::parse(s)
            .ok()
            .and_then(|u| u.to_file_path().ok())
            .ok_or_else(|| "not a file address".to_string())?;
        return file(path);
    }
    // A local file the player view got as a plain path ("C:\..." or "\\server\share\..." on
    // Windows, "/..." elsewhere). Checked before parsing as a URL: "C:\x" parses as scheme "c".
    let as_path = Path::new(s);
    if as_path.is_absolute() {
        return file(as_path.to_path_buf());
    }
    match stream_url_check(s) {
        Ok(()) => Ok(Target::Url(s.to_string())),
        Err(e) => Err(e),
    }
}

/// Whether a stream address can be handed to a player as it is: a URL with one of the schemes
/// players open, nothing a URL parser would quietly drop, so nothing a player could read as one
/// of its own options ("--config=...") or a file.
fn stream_url_check(s: &str) -> Result<(), String> {
    if s.chars().any(|c| c.is_control()) {
        return Err("not a stream address".into());
    }
    let parsed = url::Url::parse(s).map_err(|_| "not a stream address".to_string())?;
    if !URL_SCHEMES.contains(&parsed.scheme()) {
        return Err(format!("can't open {} addresses", parsed.scheme()));
    }
    Ok(())
}

/// A title for the player's window, without characters that don't belong in one.
fn clean_title(title: Option<String>) -> Option<String> {
    let t: String = title?.chars().filter(|c| !c.is_control()).take(200).collect();
    let t = t.trim();
    (!t.is_empty()).then(|| t.to_string())
}

/// Request headers worth passing on. Ones a player sets itself for each request (Range,
/// Host, ...) are dropped, as are names or values that would not make a valid header.
fn clean_headers(headers: impl IntoIterator<Item = (String, String)>) -> Vec<(String, String)> {
    const PER_REQUEST: &[&str] = &["host", "range", "connection", "content-length", "transfer-encoding"];
    let mut out: Vec<(String, String)> = Vec::new();
    for (k, v) in headers {
        let k = k.trim().to_string();
        let v = v.trim().to_string();
        let name_ok = !k.is_empty() && k.bytes().all(|b| b.is_ascii_graphic() && b != b':');
        if !name_ok || v.is_empty() || v.chars().any(|c| c.is_control()) {
            continue;
        }
        if PER_REQUEST.iter().any(|h| k.eq_ignore_ascii_case(h)) {
            continue;
        }
        // A later value for the same header wins, whatever its letter case.
        out.retain(|(ek, _)| !ek.eq_ignore_ascii_case(&k));
        out.push((k, v));
    }
    out
}

/// The address the player opens and the headers it is given.
///
/// A stream behind Harbor's local proxy is opened at its source when the player can send the
/// headers the proxy adds, so it keeps playing after Harbor closes. When the player can't send
/// them, it goes through the proxy, which adds them for it (that needs Harbor running). It gets
/// a local address of its own rather than the one Harbor's player uses, which Harbor drops when
/// it moves on to another video.
async fn pick_address(
    url: String,
    page_headers: HashMap<String, String>,
    sends: impl Fn(&str) -> bool,
    proxy: &ProxyState,
) -> (String, Vec<(String, String)>) {
    let (source, proxy_headers, proxied) = match proxy.upstream_of(&url).await {
        // The address an addon gave, which Harbor's proxy fetches: handed to a player only when
        // it passes the same check as the page's own address; otherwise the player gets the
        // proxy's address.
        Some((up, _)) if stream_url_check(&up).is_err() => return (url, Vec::new()),
        Some((up, h)) => (up, h, true),
        None => (url.clone(), HashMap::new(), false),
    };
    let headers = clean_headers(proxy_headers.into_iter().chain(page_headers));
    if headers.iter().all(|(k, _)| sends(k)) {
        return (source, headers);
    }
    match proxy.local_address(&source, headers.iter().cloned().collect()).await {
        Some(local) => (local, Vec::new()),
        // Can't happen (the address came from the proxy, so it is running), but the page's
        // address still works while Harbor plays it.
        None if proxied => (url, Vec::new()),
        // No proxy: the player gets what it can send and may still manage without the rest.
        None => (source, headers.into_iter().filter(|(k, _)| sends(k)).collect()),
    }
}

/// Video types for which Windows is asked which app plays them, when a stream's address ends
/// in one. Types that are also something else to Windows are left out (".ts" and ".mts" are
/// TypeScript to a code editor).
#[cfg_attr(not(windows), allow(dead_code))]
const STREAM_VIDEO_EXTENSIONS: &[&str] = &[
    "mkv", "mp4", "m4v", "avi", "mov", "webm", "wmv", "flv", "mpg", "mpeg", "ogv", "3gp", "m2ts",
];

/// The video type a stream's address names in its path ("…/Movie.2024.mkv?token=…" is "mkv").
#[cfg_attr(not(windows), allow(dead_code))]
fn url_video_extension(address: &str) -> Option<String> {
    let parsed = url::Url::parse(address).ok()?;
    let name = parsed.path_segments()?.next_back()?;
    let (_, ext) = name.rsplit_once('.')?;
    let ext = ext.to_ascii_lowercase();
    STREAM_VIDEO_EXTENSIONS.contains(&ext.as_str()).then_some(ext)
}

/// Whether a program Windows opens video files with can be given a stream's address: an .exe
/// that isn't a web browser (which can't play MKV, HEVC or AC3 sound), one of Windows' own
/// helpers, or a Store app (Windows doesn't let those be started from their program file).
#[cfg_attr(not(windows), allow(dead_code))]
fn stream_capable_program(exe: &Path) -> bool {
    const NOT_PLAYERS: &[&str] = &[
        "msedge.exe", "chrome.exe", "chromium.exe", "firefox.exe", "brave.exe", "opera.exe",
        "vivaldi.exe", "iexplore.exe", "browser.exe", "waterfox.exe", "librewolf.exe", "arc.exe",
        "openwith.exe", "rundll32.exe", "explorer.exe", "dllhost.exe", "applicationframehost.exe",
        "wwahost.exe", "launchwinapp.exe", "cmd.exe", "powershell.exe", "pwsh.exe", "wscript.exe",
        "cscript.exe", "mshta.exe",
    ];
    // Taken apart as text, so it reads a Windows path the same way everywhere.
    let full = exe.to_string_lossy().replace('/', "\\").to_ascii_lowercase();
    let mut parts = full.rsplit('\\');
    let name = parts.next().unwrap_or_default();
    let folder = parts.next().unwrap_or_default();
    if !name.ends_with(".exe") || NOT_PLAYERS.contains(&name) {
        return false;
    }
    // Opera starts from a "launcher.exe" in its own folder.
    let opera = name == "launcher.exe" && folder.starts_with("opera");
    !opera && !full.contains(r"\windowsapps\")
}

/// COM set up on this thread while this lives, as the `open` crate does before it asks the
/// shell anything: Windows' file type lookups can go through COM.
#[cfg(windows)]
struct ComOnThisThread(bool);

#[cfg(windows)]
mod com {
    #[link(name = "ole32")]
    extern "system" {
        pub fn CoInitialize(reserved: *const core::ffi::c_void) -> i32;
        pub fn CoUninitialize();
    }
}

#[cfg(windows)]
impl ComOnThisThread {
    fn enter() -> Self {
        // S_OK, or S_FALSE when it already was: both are undone by one CoUninitialize. A
        // failure means COM is set up another way on this thread and is usable as it is.
        ComOnThisThread(unsafe { com::CoInitialize(std::ptr::null()) } >= 0)
    }
}

#[cfg(windows)]
impl Drop for ComOnThisThread {
    fn drop(&mut self) {
        if self.0 {
            unsafe { com::CoUninitialize() }
        }
    }
}

/// What Windows has on record for a file type (".mkv"): its program or its ProgID.
#[cfg(windows)]
fn assoc_query(ext: &str, what: windows::Win32::UI::Shell::ASSOCSTR) -> Option<String> {
    use windows::core::{PCWSTR, PWSTR};
    use windows::Win32::UI::Shell::{AssocQueryStringW, ASSOCF_INIT_IGNOREUNKNOWN, ASSOCF_NOTRUNCATE};

    let assoc: Vec<u16> = ext.encode_utf16().chain(std::iter::once(0)).collect();
    // A type with no app fails rather than naming the "Open with" picker.
    let flags = ASSOCF_NOTRUNCATE | ASSOCF_INIT_IGNOREUNKNOWN;
    let mut len: u32 = 0;
    // First the length it needs (with the closing 0), then the text.
    let hr = unsafe { AssocQueryStringW(flags, what, PCWSTR(assoc.as_ptr()), PCWSTR::null(), None, &mut len) };
    if hr.is_err() || len == 0 || len > 32_768 {
        return None;
    }
    let mut buf = vec![0u16; len as usize];
    let hr = unsafe {
        AssocQueryStringW(
            flags,
            what,
            PCWSTR(assoc.as_ptr()),
            PCWSTR::null(),
            Some(PWSTR(buf.as_mut_ptr())),
            &mut len,
        )
    };
    if hr.is_err() {
        return None;
    }
    let end = buf.iter().position(|&c| c == 0).unwrap_or(buf.len());
    let text = String::from_utf16(&buf[..end]).ok()?;
    let text = text.trim();
    (!text.is_empty()).then(|| text.to_string())
}

/// The program Windows opens files of this type ("mkv") with, when it can be given a stream.
#[cfg(windows)]
fn associated_player(ext: &str) -> Option<PathBuf> {
    use windows::Win32::UI::Shell::{ASSOCSTR_EXECUTABLE, ASSOCSTR_PROGID};

    let dotted = format!(".{ext}");
    // A Store app's file types have "AppX…" ProgIDs.
    let store_app = assoc_query(&dotted, ASSOCSTR_PROGID)
        .is_some_and(|id| id.get(..4).is_some_and(|head| head.eq_ignore_ascii_case("appx")));
    if store_app {
        return None;
    }
    let exe = PathBuf::from(assoc_query(&dotted, ASSOCSTR_EXECUTABLE)?);
    (exe.is_absolute() && stream_capable_program(&exe) && usable(&exe)).then_some(exe)
}

/// The app Windows plays videos with, for a stream: the one for the stream's own type when it
/// names one, else the one for MP4 or MKV files. None when none of them can take an address.
#[cfg(windows)]
fn default_video_app(hint: Option<&str>) -> Option<PathBuf> {
    let _com = ComOnThisThread::enter();
    let mut exts: Vec<&str> = Vec::new();
    if let Some(h) = hint {
        exts.push(h);
    }
    for e in ["mp4", "mkv"] {
        if !exts.contains(&e) {
            exts.push(e);
        }
    }
    exts.into_iter().find_map(associated_player)
}

/// Opens a stream in the system's default app.
///
/// On Windows it goes to the app Windows plays videos with: handing Windows the address itself
/// would open the web browser, which can't play most streams (MKV, HEVC, AC3 sound…).
#[cfg(windows)]
async fn open_stream_in_default_app(
    url: String,
    headers: HashMap<String, String>,
    proxy: &ProxyState,
) -> Result<(), String> {
    // The type comes from the source's address: a local proxy address has none.
    let source = proxy.upstream_of(&url).await.map(|(s, _)| s).unwrap_or_else(|| url.clone());
    let hint = url_video_extension(&source);
    let exe = tauri::async_runtime::spawn_blocking(move || default_video_app(hint.as_deref()))
        .await
        .map_err(|e| e.to_string())?
        .ok_or_else(|| "Windows has no default video app that can open a stream".to_string())?;
    let (address, _) = pick_address(url, headers, |_| false, proxy).await;
    launch(&exe, vec![OsString::from(address)])
}

#[cfg(not(windows))]
async fn open_stream_in_default_app(
    url: String,
    headers: HashMap<String, String>,
    proxy: &ProxyState,
) -> Result<(), String> {
    let (address, _) = pick_address(url, headers, |_| false, proxy).await;
    tauri_plugin_opener::open_url(&address, None::<&str>).map_err(|e| e.to_string())
}

fn header<'a>(headers: &'a [(String, String)], name: &str) -> Option<&'a str> {
    headers
        .iter()
        .find(|(k, _)| k.eq_ignore_ascii_case(name))
        .map(|(_, v)| v.as_str())
}

/// "1:02:03" style time for PotPlayer's /seek option.
fn hms(sec: f64) -> String {
    let s = sec.max(0.0).floor() as u64;
    format!("{:02}:{:02}:{:02}", s / 3600, (s / 60) % 60, s % 60)
}

fn player_args(
    p: Player,
    media: OsString,
    title: Option<&str>,
    start: Option<f64>,
    headers: &[(String, String)],
) -> Vec<OsString> {
    let mut a: Vec<OsString> = Vec::new();
    match p {
        Player::Vlc => {
            // VLC reads options for one item after its address, each starting with ":".
            a.push(media);
            if let Some(s) = start {
                a.push(format!(":start-time={}", s.floor() as u64).into());
            }
            if let Some(t) = title {
                a.push(format!(":meta-title={t}").into());
            }
            if let Some(ua) = header(headers, "user-agent") {
                a.push(format!(":http-user-agent={ua}").into());
            }
            if let Some(r) = header(headers, "referer") {
                a.push(format!(":http-referrer={r}").into());
            }
        }
        Player::Mpv => {
            // Open the window at once, so something shows while a network stream connects.
            a.push("--force-window=immediate".into());
            if let Some(s) = start {
                a.push(format!("--start={s:.3}").into());
            }
            if let Some(t) = title {
                a.push(format!("--force-media-title={t}").into());
            }
            for (k, v) in headers {
                if k.eq_ignore_ascii_case("user-agent") {
                    a.push(format!("--user-agent={v}").into());
                } else if k.eq_ignore_ascii_case("referer") {
                    a.push(format!("--referrer={v}").into());
                } else {
                    // "-append" adds one header as it is: a comma in the value is not taken
                    // as the start of another header.
                    a.push(format!("--http-header-fields-append={k}: {v}").into());
                }
            }
            // Everything after "--" is the file or address, even if it starts with "-".
            a.push("--".into());
            a.push(media);
        }
        Player::PotPlayer => {
            a.push(media);
            if let Some(s) = start {
                a.push(format!("/seek={}", hms(s)).into());
            }
            if let Some(ua) = header(headers, "user-agent") {
                a.push(format!("/user_agent={ua}").into());
            }
            if let Some(r) = header(headers, "referer") {
                a.push(format!("/referer={r}").into());
            }
        }
        Player::MpcHc => {
            a.push(media);
            a.push("/play".into());
            if let Some(s) = start {
                // MPC-HC takes the start position in milliseconds.
                a.push("/start".into());
                a.push(format!("{}", (s * 1000.0).floor() as u64).into());
            }
        }
    }
    a
}

fn launch(exe: &Path, args: Vec<OsString>) -> Result<(), String> {
    let mut cmd = Command::new(exe);
    cmd.args(&args)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    // Started from its own folder, as a shortcut would start it.
    if let Some(dir) = exe.parent() {
        cmd.current_dir(dir);
    }
    #[cfg(windows)]
    {
        // Only matters for a console launcher such as a Scoop shim: no black window pops up.
        // The player's own window is not affected.
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(CREATE_NO_WINDOW);
    }
    #[cfg(unix)]
    {
        // Its own process group, so a Ctrl+C in a terminal that runs Harbor doesn't close it.
        use std::os::unix::process::CommandExt;
        cmd.process_group(0);
    }
    let mut child = cmd
        .spawn()
        .map_err(|e| format!("could not start {}: {e}", exe.display()))?;
    // Collect its exit status when it closes, so it doesn't stay behind as a zombie process.
    std::thread::spawn(move || {
        let _ = child.wait();
    });
    Ok(())
}

#[tauri::command]
pub async fn external_player_open(
    webview: tauri::Webview,
    args: OpenArgs,
    proxy: tauri::State<'_, ProxyState>,
) -> Result<(), String> {
    check_caller(&webview)?;
    let for_system = args.player == "system";
    let target = parse_target(&args.url, for_system)?;
    let title = clean_title(args.title);
    let start = args.start_sec.filter(|s| s.is_finite() && *s >= 1.0);

    if for_system {
        // The system's default app can't be given a position or headers.
        return match target {
            Target::File(p) => {
                if !p.is_file() {
                    return Err(format!("not a file: {}", p.display()));
                }
                tauri_plugin_opener::open_path(&p, None::<&str>).map_err(|e| e.to_string())
            }
            Target::Url(u) => open_stream_in_default_app(u, args.headers, &proxy).await,
        };
    }

    // Looked up again here rather than taken from the page, so only a known player's program
    // can be started.
    let player = Player::from_id(&args.player).ok_or_else(|| format!("unknown player: {}", args.player))?;
    let exe = tauri::async_runtime::spawn_blocking(move || find(player))
        .await
        .map_err(|e| e.to_string())?
        .ok_or_else(|| format!("{} is not installed", player.name()))?;

    let (media, headers) = match target {
        // A local file plays from its path; headers mean nothing there.
        Target::File(p) => (p.into_os_string(), Vec::new()),
        Target::Url(u) => {
            let (u, h) = pick_address(u, args.headers, |name| player.sends_header(name), &proxy).await;
            (OsString::from(u), h)
        }
    };
    launch(&exe, player_args(player, media, title.as_deref(), start, &headers))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn headers_are_cleaned() {
        let h = clean_headers(vec![
            ("User-Agent".to_string(), "UA 1".to_string()),
            ("user-agent".to_string(), "UA 2".to_string()),
            ("Range".to_string(), "bytes=0-".to_string()),
            ("Bad Name".to_string(), "x".to_string()),
            ("X-Evil".to_string(), "a\r\nInjected: 1".to_string()),
            ("Referer".to_string(), "https://example.com/a,b".to_string()),
        ]);
        assert_eq!(
            h,
            vec![
                ("user-agent".to_string(), "UA 2".to_string()),
                ("Referer".to_string(), "https://example.com/a,b".to_string()),
            ]
        );
    }

    #[test]
    fn targets() {
        assert!(matches!(parse_target("https://x.test/a b?c=1&d=%20", false), Ok(Target::Url(_))));
        assert!(matches!(parse_target("https://x.test/a.mkv", true), Ok(Target::Url(_))));
        assert!(parse_target("javascript:alert(1)", false).is_err());
        assert!(parse_target("magnet:?xt=urn:btih:abc", false).is_err());
        assert!(parse_target("   ", false).is_err());
        assert!(parse_target("\u{1}https://x.test/a.mkv", false).is_err());
        #[cfg(unix)]
        {
            assert!(matches!(parse_target("file:///", false), Ok(Target::File(_))));
            // The system's default app only gets video and audio files.
            assert!(parse_target("file:///", true).is_err());
            assert!(parse_target("/bin/sh", true).is_err());
            // Nothing but video or audio from another computer, and it isn't even looked at.
            assert!(parse_target("//server/share/tool.exe", false).is_err());
        }
    }

    #[test]
    fn local_files() {
        assert!(check_file(Path::new("/m/Movie.MKV"), true).is_ok());
        assert!(check_file(Path::new("/m/song.flac"), true).is_ok());
        for bad in ["/m/x.hta", "/m/x.cmd", "/m/x.lnk", "/m/x.exe", "/m/x.url", "/m/noext"] {
            assert!(check_file(Path::new(bad), true).is_err(), "{bad}");
            assert!(check_file(Path::new(bad), false).is_ok(), "{bad}");
        }
        assert!(looks_remote(Path::new(r"\\attacker@SSL\DavWWWRoot\x.hta")));
        assert!(looks_remote(Path::new(r"\\server\share\x.cmd")));
        assert!(!looks_remote(Path::new(r"C:\Videos\x.mkv")));
        assert!(check_file(Path::new(r"\\server\share\x.cmd"), false).is_err());
        assert!(check_file(Path::new(r"\\nas\media\Movie.mkv"), false).is_ok());
    }

    #[test]
    fn callers() {
        let app = url::Url::parse("http://tauri.localhost/index.html?harbor-overlay=1").unwrap();
        let mac = url::Url::parse("tauri://localhost/").unwrap();
        let site = url::Url::parse("https://evil.test/").unwrap();
        assert!(allowed_caller("main", Some(&app)));
        assert!(allowed_caller("main", Some(&mac)));
        assert!(allowed_caller(crate::hdr_overlay::HDR_OVERLAY_LABEL, Some(&app)));
        assert!(allowed_caller("harbor-pip", Some(&app)));
        assert!(!allowed_caller("harbor-browser", Some(&app)));
        assert!(!allowed_caller("harbor-modal-overlay", Some(&app)));
        assert!(!allowed_caller("main", Some(&site)));
        assert!(!allowed_caller("main", None));
    }

    #[test]
    fn stream_types_and_programs() {
        assert_eq!(url_video_extension("https://x.test/a/Movie.2024.MKV?t=1").as_deref(), Some("mkv"));
        assert_eq!(url_video_extension("https://x.test/live/index.m3u8"), None);
        assert_eq!(url_video_extension("https://x.test/seg.ts"), None);
        assert_eq!(url_video_extension("http://127.0.0.1:5000/s/abc"), None);
        assert!(stream_capable_program(Path::new(r"C:\Program Files\VideoLAN\VLC\vlc.exe")));
        assert!(stream_capable_program(Path::new(r"C:\Program Files (x86)\Windows Media Player\wmplayer.exe")));
        assert!(!stream_capable_program(Path::new(
            r"C:\Program Files (x86)\Microsoft\Edge\Application\msedge.exe"
        )));
        assert!(!stream_capable_program(Path::new(r"C:\Users\a\AppData\Local\Programs\Opera GX\launcher.exe")));
        assert!(!stream_capable_program(Path::new(
            r"C:\Program Files\WindowsApps\Microsoft.ZuneMusic_11.0_x64__8wekyb3d8bbwe\Microsoft.Media.Player.exe"
        )));
        assert!(!stream_capable_program(Path::new(r"C:\Windows\System32\OpenWith.exe")));
        assert!(!stream_capable_program(Path::new(r"C:\x\player.dll")));
    }

    #[test]
    fn mpv_args_keep_the_address_last() {
        let a = player_args(
            Player::Mpv,
            OsString::from("-weird"),
            Some("A, B"),
            Some(61.5),
            &[("Cookie".to_string(), "a=1, b=2".to_string())],
        );
        let a: Vec<String> = a.into_iter().map(|s| s.into_string().unwrap()).collect();
        assert_eq!(
            a,
            vec![
                "--force-window=immediate",
                "--start=61.500",
                "--force-media-title=A, B",
                "--http-header-fields-append=Cookie: a=1, b=2",
                "--",
                "-weird",
            ]
        );
        assert_eq!(hms(3723.9), "01:02:03");
    }
}
