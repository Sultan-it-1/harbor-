//! Plays a source with libmpv in its own window, with mpv's on-screen controls (seek bar,
//! audio and subtitle tracks, fullscreen). Reports the position back so Harbor can resume.

use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use futures::channel::mpsc;
use libmpv2::events::{Event, EventContext, PropertyData};
use libmpv2::{Format, Mpv};

#[derive(Debug, Clone)]
pub struct Request {
    pub url: String,
    pub title: String,
    pub start_at: Option<f64>,
    /// (url, language) pairs from the source and the subtitle addons.
    pub subtitles: Vec<(String, String)>,
    /// Subtitle languages to prefer, e.g. ["ar", "en"].
    pub sub_langs: Vec<String>,
    pub headers: Vec<(String, String)>,
}

#[derive(Debug, Clone)]
pub enum PlayerEvent {
    /// The file opened and plays.
    Started,
    /// Sent every few seconds while playing.
    Position { position: f64, duration: f64 },
    /// The window was closed or the video ended.
    Stopped { position: f64, duration: f64 },
    Failed(String),
}

/// The player that is open now, so starting another one closes it first.
static CURRENT: Mutex<Option<Arc<Mpv>>> = Mutex::new(None);

#[cfg(unix)]
fn c_numeric_locale() {
    // libmpv refuses to start unless numbers are formatted the C way.
    unsafe {
        libc::setlocale(libc::LC_NUMERIC, c"C".as_ptr());
    }
}
#[cfg(not(unix))]
fn c_numeric_locale() {}

/// Runs an mpv command with its arguments passed as they are (no quoting rules to get wrong
/// for URLs or Windows paths).
fn command(mpv: &Mpv, argv: &[&str]) -> Result<(), String> {
    let owned: Vec<std::ffi::CString> = argv
        .iter()
        .map(|s| std::ffi::CString::new(*s).map_err(|e| e.to_string()))
        .collect::<Result<_, _>>()?;
    let mut ptrs: Vec<*const std::os::raw::c_char> = owned.iter().map(|c| c.as_ptr()).collect();
    ptrs.push(std::ptr::null());
    let rc = unsafe { libmpv2_sys::mpv_command(mpv.ctx.as_ptr(), ptrs.as_mut_ptr()) };
    if rc < 0 { Err(format!("mpv error {rc}")) } else { Ok(()) }
}

pub fn stop_current() {
    if let Some(mpv) = CURRENT.lock().ok().and_then(|mut g| g.take()) {
        let _ = mpv.command("quit", &[]);
    }
}

/// Starts playback on its own thread; the events come back as a stream.
pub fn play(req: Request) -> mpsc::UnboundedReceiver<PlayerEvent> {
    let (tx, rx) = mpsc::unbounded();
    stop_current();
    std::thread::spawn(move || {
        if let Err(e) = run(req, &tx) {
            let _ = tx.unbounded_send(PlayerEvent::Failed(e));
        }
    });
    rx
}

fn run(req: Request, tx: &mpsc::UnboundedSender<PlayerEvent>) -> Result<(), String> {
    c_numeric_locale();
    let mpv = Mpv::with_initializer(|init| {
        // Its own window, with mpv's controls and keyboard shortcuts.
        init.set_property("force-window", "yes")?;
        init.set_property("osc", "yes")?;
        init.set_property("input-default-bindings", "yes")?;
        init.set_property("input-vo-keyboard", "yes")?;
        init.set_property("keep-open", "no")?;
        init.set_property("window-maximized", "yes")?;
        init.set_property("title", req.title.as_str())?;
        init.set_property("hwdec", "auto-safe")?;
        init.set_property("vo", "gpu-next,gpu,")?;
        // Network sources: buffer well and reconnect after a dropped connection.
        init.set_property("cache", "yes")?;
        init.set_property("demuxer-max-bytes", "128MiB")?;
        init.set_property("demuxer-readahead-secs", "30")?;
        init.set_property("network-timeout", "60")?;
        init.set_property(
            "stream-lavf-o",
            "reconnect=1,reconnect_streamed=1,reconnect_delay_max=5,reconnect_on_network_error=1",
        )?;
        if !req.sub_langs.is_empty() {
            init.set_property("slang", req.sub_langs.join(",").as_str())?;
        }
        if let Some(t) = req.start_at.filter(|t| *t > 5.0) {
            init.set_property("start", format!("{t:.0}").as_str())?;
        }
        if !req.headers.is_empty() {
            let h: Vec<String> = req.headers.iter().map(|(k, v)| format!("{k}: {v}")).collect();
            init.set_property("http-header-fields", h.join(",").as_str())?;
        }
        Ok(())
    })
    .map_err(|e| format!("libmpv: {e}"))?;

    let mpv = Arc::new(mpv);
    if let Ok(mut g) = CURRENT.lock() {
        *g = Some(mpv.clone());
    }
    let mut events = EventContext::new(mpv.ctx);
    events
        .observe_property("time-pos", Format::Double, 1)
        .map_err(|e| e.to_string())?;
    events
        .observe_property("duration", Format::Double, 2)
        .map_err(|e| e.to_string())?;
    command(&mpv, &["loadfile", &req.url, "replace"]).map_err(|e| format!("loadfile: {e}"))?;

    let (mut position, mut duration) = (req.start_at.unwrap_or(0.0), 0.0_f64);
    let mut last_report = Instant::now() - Duration::from_secs(10);
    let mut started = false;
    let mut error: Option<String> = None;
    loop {
        match events.wait_event(0.5) {
            Some(Ok(Event::FileLoaded)) => {
                for (url, lang) in &req.subtitles {
                    let title = if lang.is_empty() { "addon".to_string() } else { lang.clone() };
                    let _ = command(&mpv, &["sub-add", url, "auto", &title, lang]);
                }
                if !started {
                    started = true;
                    let _ = tx.unbounded_send(PlayerEvent::Started);
                }
            }
            Some(Ok(Event::PropertyChange { name, change, .. })) => {
                if let PropertyData::Double(v) = change {
                    match name {
                        "time-pos" => position = v,
                        "duration" => duration = v,
                        _ => {}
                    }
                }
                if started && last_report.elapsed() >= Duration::from_secs(5) {
                    last_report = Instant::now();
                    let _ = tx.unbounded_send(PlayerEvent::Position { position, duration });
                }
            }
            Some(Ok(Event::EndFile(reason))) => {
                // An error before anything played: say so instead of closing silently.
                if !started {
                    error = Some(format!("could not open the source ({reason:?})"));
                }
                break;
            }
            Some(Ok(Event::Shutdown)) => break,
            Some(Ok(_)) | None => {}
            Some(Err(e)) => {
                if !started {
                    error = Some(e.to_string());
                    break;
                }
            }
        }
        if tx.is_closed() {
            break;
        }
    }
    if let Ok(mut g) = CURRENT.lock() {
        if g.as_ref().is_some_and(|m| Arc::ptr_eq(m, &mpv)) {
            *g = None;
        }
    }
    let _ = mpv.command("quit", &[]);
    match error {
        Some(e) => Err(e),
        None => {
            let _ = tx.unbounded_send(PlayerEvent::Stopped { position, duration });
            Ok(())
        }
    }
}
