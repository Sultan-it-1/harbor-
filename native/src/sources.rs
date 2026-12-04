//! Turns the addons' streams into a ranked list, using the same parser and scoring as the
//! Android app and the current Windows app (harbor-core).

use harbor_core::parser::parse_stream;
use harbor_core::scoring::{compute_corpus_stats, rank_and_pick, score_stream};
use harbor_core::{ScoreOptions, ScoredStream, Stream};

/// One playable source, ready to show.
#[derive(Debug, Clone)]
pub struct Source {
    pub title: String,
    /// Quality, HDR, codec, audio and size, e.g. "4K · DV · HEVC · Atmos · 21.4 GB".
    pub badges: String,
    pub addon: String,
    pub seeders: Option<u32>,
    pub target: Target,
    pub subtitles: Vec<(String, String)>,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Target {
    /// A direct link (debrid, HTTP, HLS): mpv plays it as is.
    Url(String),
    /// A torrent, played through Harbor's built-in torrent engine.
    Torrent { info_hash: String, file_idx: Option<i64>, trackers: Vec<String> },
    /// A YouTube video.
    YouTube(String),
    /// A page only a browser can open.
    External(String),
}

impl Target {
    /// What mpv is given directly. A torrent first goes through the torrent engine, which
    /// returns the address to play.
    pub fn play_url(&self) -> Option<String> {
        match self {
            Target::Url(u) => Some(u.clone()),
            Target::YouTube(id) => Some(format!("https://www.youtube.com/watch?v={id}")),
            Target::Torrent { .. } | Target::External(_) => None,
        }
    }
}

fn target_of(s: &Stream) -> Option<Target> {
    if let Some(u) = s.url.as_ref().filter(|u| !u.is_empty()) {
        return Some(Target::Url(u.clone()));
    }
    if let Some(h) = s.info_hash.as_ref().filter(|h| !h.is_empty()) {
        let trackers = crate::torrent::trackers_from_sources(s.sources.as_deref().unwrap_or_default());
        return Some(Target::Torrent { info_hash: h.clone(), file_idx: s.file_idx, trackers });
    }
    if let Some(y) = s.yt_id.as_ref().filter(|y| !y.is_empty()) {
        return Some(Target::YouTube(y.clone()));
    }
    s.external_url.as_ref().filter(|u| !u.is_empty()).map(|u| Target::External(u.clone()))
}

fn size_label(bytes: u64) -> String {
    let gb = bytes as f64 / 1_073_741_824.0;
    if gb >= 1.0 { format!("{gb:.1} GB") } else { format!("{:.0} MB", bytes as f64 / 1_048_576.0) }
}

fn json_name<T: serde::Serialize>(v: &T) -> String {
    serde_json::to_value(v).ok().and_then(|v| v.as_str().map(String::from)).unwrap_or_default()
}

fn badges(s: &ScoredStream) -> String {
    let p = &s.parsed;
    let mut out: Vec<String> = vec![json_name(&p.resolution)];
    if let Some(h) = p.hdr_format {
        out.push(json_name(&h));
    }
    let codec = json_name(&p.codec);
    if codec != "Other" {
        out.push(codec);
    }
    let audio = json_name(&p.audio.codec);
    if audio != "Other" {
        out.push(audio);
    }
    let source = json_name(&p.source);
    if source != "Other" {
        out.push(source);
    }
    if let Some(sz) = p.size {
        out.push(size_label(sz));
    }
    out.join(" · ")
}

/// Ranks streams best first. `kind` is "movie" or "series".
pub fn rank(streams: Vec<Stream>, kind: &str) -> Vec<Source> {
    if streams.is_empty() {
        return Vec::new();
    }
    let opts = ScoreOptions {
        media_kind: Some(kind.to_string()),
        // mpv decodes every audio format, so DTS and TrueHD sources are not held back.
        decodes_all_audio: true,
        ..Default::default()
    };
    let parsed: Vec<_> = streams.into_iter().map(parse_stream).collect();
    let corpus = compute_corpus_stats(&parsed, &opts);
    let mut scored: Vec<ScoredStream> =
        parsed.into_iter().map(|p| score_stream(p, &opts, &corpus)).collect();
    scored.sort_by(|a, b| b.score.total_cmp(&a.score));
    let picked = rank_and_pick(scored, &opts.active_debrids, false);
    picked
        .all
        .iter()
        .filter_map(|s| {
            let st = &s.parsed.stream;
            let target = target_of(st)?;
            let title = st
                .title
                .clone()
                .or_else(|| st.description.clone())
                .or_else(|| st.name.clone())
                .unwrap_or_default();
            let title = title.lines().next().unwrap_or_default().trim().to_string();
            Some(Source {
                title: if title.is_empty() { s.parsed.parsed_title.clone() } else { title },
                badges: badges(s),
                addon: st.addon_name.clone(),
                seeders: s.parsed.seeders,
                target,
                subtitles: st
                    .subtitles
                    .as_ref()
                    .map(|v| v.iter().map(|x| (x.url.clone(), x.lang.clone().unwrap_or_default())).collect())
                    .unwrap_or_default(),
            })
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn stream(title: &str, url: Option<&str>, hash: Option<&str>) -> Stream {
        Stream {
            title: Some(title.into()),
            url: url.map(String::from),
            info_hash: hash.map(String::from),
            addon_id: "a".into(),
            addon_name: "A".into(),
            ..Default::default()
        }
    }

    #[test]
    fn direct_links_first_then_quality() {
        // Like the current app: a link that plays at once comes before a torrent, and within
        // each group the better quality comes first.
        let out = rank(
            vec![
                stream("Movie.2020.480p.WEBRip.x264", None, Some("AAAA")),
                stream("Movie.2020.2160p.WEB-DL.DV.HEVC.Atmos", None, Some("ABCDEF")),
                stream("Movie.2020.480p.WEBRip.x264", Some("https://x/sd.mp4"), None),
                stream("Movie.2020.1080p.WEB-DL.x264", Some("https://x/hd.mp4"), None),
            ],
            "movie",
        );
        assert_eq!(out.len(), 4);
        assert_eq!(out[0].target, Target::Url("https://x/hd.mp4".into()));
        assert_eq!(out[1].target, Target::Url("https://x/sd.mp4".into()));
        assert!(out[2].badges.starts_with("4K"), "{}", out[2].badges);
        assert!(matches!(&out[2].target, Target::Torrent { info_hash, .. } if info_hash == "ABCDEF"));
    }
}
