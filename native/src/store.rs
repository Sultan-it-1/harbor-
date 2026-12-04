//! What Harbor keeps between runs: language, installed addons, the Stremio sign-in and where
//! each title was left off. One JSON file in the app's data folder.

use std::collections::HashMap;
use std::path::PathBuf;

use serde::{Deserialize, Serialize};

use crate::i18n::Lang;
use crate::stremio::{Account, Addon};

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Saved {
    pub lang: Lang,
    pub addons: Vec<Addon>,
    pub account: Option<Account>,
    /// Keyed by the video id that was played (a movie id, or `tt…:season:episode`).
    pub progress: HashMap<String, Progress>,
}

impl Default for Saved {
    fn default() -> Self {
        Saved { lang: Lang::En, addons: Vec::new(), account: None, progress: HashMap::new() }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Progress {
    /// The title (movie or series) the video belongs to.
    pub meta_id: String,
    pub kind: String,
    pub name: String,
    pub poster: Option<String>,
    /// Shown under the poster for an episode, e.g. "S1 · E3".
    pub episode_label: Option<String>,
    pub position: f64,
    pub duration: f64,
    /// Seconds since 1970, for ordering Continue watching.
    pub updated: u64,
}

impl Progress {
    pub fn fraction(&self) -> f32 {
        if self.duration > 0.0 { (self.position / self.duration).clamp(0.0, 1.0) as f32 } else { 0.0 }
    }
    /// Close enough to the end to count as watched.
    pub fn finished(&self) -> bool {
        self.duration > 0.0 && self.position >= self.duration * 0.92
    }
}

pub fn data_dir() -> PathBuf {
    directories::ProjectDirs::from("app", "harbor", "Harbor Native")
        .map(|d| d.data_dir().to_path_buf())
        .unwrap_or_else(|| std::env::temp_dir().join("harbor-native"))
}

fn file() -> PathBuf {
    data_dir().join("harbor.json")
}

pub fn load() -> Saved {
    std::fs::read(file())
        .ok()
        .and_then(|b| serde_json::from_slice(&b).ok())
        .unwrap_or_default()
}

/// Written to a temporary file first, so a crash mid-write never leaves a broken file.
pub fn save(saved: &Saved) {
    let path = file();
    if let Some(dir) = path.parent() {
        let _ = std::fs::create_dir_all(dir);
    }
    let Ok(bytes) = serde_json::to_vec_pretty(saved) else { return };
    let tmp = path.with_extension("json.tmp");
    if std::fs::write(&tmp, bytes).is_ok() {
        let _ = std::fs::rename(&tmp, &path);
    }
}

pub fn now() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}
