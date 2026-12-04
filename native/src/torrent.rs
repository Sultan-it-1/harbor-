//! The built-in torrent engine (librqbit), ported from the current Windows app: a torrent source
//! plays without the Stremio streaming server. The chosen file is served on 127.0.0.1 with
//! seeking (HTTP ranges), and mpv plays that address.

mod cache_sweep;
mod dht_boot;
mod stream_route;
mod trackers;

use std::collections::HashSet;
use std::net::SocketAddr;
use std::sync::Arc;
use std::time::Duration;

use librqbit::api::TorrentIdOrHash;
use librqbit::dht::{Dht, PersistentDhtConfig};
use librqbit::{AddTorrent, AddTorrentOptions, PeerConnectionOptions, Session, SessionOptions};
use tokio::net::TcpListener;
use tokio::sync::Mutex;
use tokio::time::timeout;

struct Engine {
    session: Arc<Session>,
    side_dht: Option<Dht>,
    port: u16,
    _server: tokio::task::JoinHandle<()>,
}

static ENGINE: Mutex<Option<Engine>> = Mutex::const_new(None);

/// Where pieces are kept. Files older than a day are removed at start.
fn engine_dir() -> std::path::PathBuf {
    directories::ProjectDirs::from("app", "harbor", "Harbor Native")
        .map(|d| d.cache_dir().join("engine"))
        .unwrap_or_else(|| std::env::temp_dir().join("harbor-native-engine"))
}

async fn new_session(dir: &std::path::Path, full: bool, dht: bool, persist_dht: bool) -> Result<Arc<Session>, String> {
    Session::new_with_opts(
        dir.to_path_buf(),
        SessionOptions {
            fastresume: true,
            persistence: None,
            disable_dht: !dht,
            disable_dht_persistence: !persist_dht,
            dht_config: persist_dht.then(|| PersistentDhtConfig {
                config_filename: Some(dir.join("dht.json")),
                dump_interval: None,
            }),
            trackers: trackers::as_url_set(),
            listen_port_range: if full { Some(16881..16931) } else { None },
            enable_upnp_port_forwarding: full,
            ..Default::default()
        },
    )
    .await
    .map_err(|e| format!("{e:#}"))
}

async fn start() -> Result<Engine, String> {
    std::env::set_var("DHT_QUERIES_PER_SECOND", "100");
    let dir = engine_dir();
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    cache_sweep::run(&dir, 24);
    // Like the current app: try the fullest setup first, then step down when the network or a
    // firewall refuses (no incoming port, then a fresh DHT, then no DHT at all).
    let session = match new_session(&dir, true, true, true).await {
        Ok(s) => s,
        Err(e1) => {
            eprintln!("[torrent] full setup unavailable ({e1})");
            match new_session(&dir, false, true, true).await {
                Ok(s) => s,
                Err(_) => match new_session(&dir, false, true, false).await {
                    Ok(s) => s,
                    Err(_) => new_session(&dir, false, false, false).await?,
                },
            }
        }
    };
    let side_dht = dht_boot::build().await;
    let listener = TcpListener::bind(SocketAddr::from(([127, 0, 0, 1], 0)))
        .await
        .map_err(|e| e.to_string())?;
    let port = listener.local_addr().map_err(|e| e.to_string())?.port();
    let router = stream_route::router(session.clone());
    let server = tokio::spawn(async move {
        if let Err(e) = axum::serve(listener, router).await {
            eprintln!("[torrent] server error: {e}");
        }
    });
    eprintln!("[torrent] ready on 127.0.0.1:{port}");
    Ok(Engine { session, side_dht, port, _server: server })
}

async fn ensure() -> Result<(Arc<Session>, Option<Dht>, u16), String> {
    let mut g = ENGINE.lock().await;
    if g.is_none() {
        *g = Some(start().await?);
    }
    let e = g.as_ref().expect("engine just started");
    Ok((e.session.clone(), e.side_dht.clone(), e.port))
}

/// Starts the engine early so the first torrent opens sooner.
pub async fn warm_up() -> Result<(), String> {
    ensure().await.map(|_| ())
}

const VIDEO_EXT: &[&str] = &["mkv", "mp4", "m4v", "avi", "mov", "webm", "ts", "m2ts", "wmv", "flv", "mpg", "mpeg"];

/// Adds the torrent, picks the file to play and returns the local address mpv opens.
/// `file_idx` is the addon's choice; without one, the largest video file is played.
pub async fn prepare(info_hash: String, file_idx: Option<i64>, extra_trackers: Vec<String>) -> Result<String, String> {
    let (session, side_dht, port) = ensure().await?;
    let magnet = format!("magnet:?xt=urn:btih:{}", info_hash.to_lowercase());
    let seed = match side_dht.as_ref() {
        Some(d) => dht_boot::seed_peers(d, &magnet, 40, Duration::from_secs(3)).await,
        None => Vec::new(),
    };
    let opts = AddTorrentOptions {
        overwrite: true,
        paused: true,
        trackers: Some(trackers::merge_into(extra_trackers)),
        initial_peers: (!seed.is_empty()).then_some(seed),
        peer_opts: Some(PeerConnectionOptions {
            connect_timeout: Some(Duration::from_secs(7)),
            read_write_timeout: Some(Duration::from_secs(10)),
            keep_alive_interval: None,
        }),
        force_tracker_interval: Some(Duration::from_secs(300)),
        ..Default::default()
    };
    let added = timeout(Duration::from_secs(60), session.add_torrent(AddTorrent::from_url(magnet.as_str()), Some(opts)))
        .await
        .map_err(|_| "no peers answered within 60 seconds".to_string())?
        .map_err(|e| format!("{e:#}"))?;
    let handle = added.into_handle().ok_or_else(|| "the torrent has no files".to_string())?;
    let files: Vec<(usize, String, u64)> = handle
        .with_metadata(|m| {
            m.file_infos
                .iter()
                .enumerate()
                .map(|(i, f)| (i, f.relative_filename.to_string_lossy().to_lowercase(), f.len))
                .collect()
        })
        .map_err(|e| format!("{e:#}"))?;
    let is_video = |name: &str| name.rsplit('.').next().is_some_and(|ext| VIDEO_EXT.contains(&ext));
    let idx = file_idx
        .and_then(|i| usize::try_from(i).ok())
        .filter(|i| *i < files.len())
        .or_else(|| files.iter().filter(|f| is_video(&f.1)).max_by_key(|f| f.2).map(|f| f.0))
        .or_else(|| files.iter().max_by_key(|f| f.2).map(|f| f.0))
        .ok_or_else(|| "the torrent has no files".to_string())?;
    timeout(Duration::from_secs(45), handle.wait_until_initialized())
        .await
        .map_err(|_| "the torrent took too long to start".to_string())?
        .map_err(|e| format!("{e:#}"))?;
    session
        .update_only_files(&handle, &HashSet::from([idx]))
        .await
        .map_err(|e| format!("{e:#}"))?;
    // Already running when it was added before.
    let _ = session.unpause(&handle).await;
    let hash = format!("{:?}", handle.info_hash());
    Ok(format!("http://127.0.0.1:{port}/stream/{hash}/{idx}"))
}

/// Stops downloading once the player closes. The pieces stay on disk for a day, so playing
/// it again resumes quickly.
pub async fn release(info_hash: String) {
    let session = match ENGINE.lock().await.as_ref() {
        Some(e) => e.session.clone(),
        None => return,
    };
    if let Ok(id) = TorrentIdOrHash::parse(&info_hash.to_lowercase()) {
        let _ = session.delete(id, false).await;
    }
}

/// The trackers an addon lists for a stream ("tracker:udp://…" in its `sources`).
pub fn trackers_from_sources(sources: &[String]) -> Vec<String> {
    sources
        .iter()
        .filter_map(|s| s.strip_prefix("tracker:"))
        .map(str::to_string)
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_trackers_from_stream_sources() {
        let t = trackers_from_sources(&[
            "tracker:udp://tracker.opentrackr.org:1337/announce".into(),
            "dht:abcdef".into(),
        ]);
        assert_eq!(t, vec!["udp://tracker.opentrackr.org:1337/announce".to_string()]);
    }
}
