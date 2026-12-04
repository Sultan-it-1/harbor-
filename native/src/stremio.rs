//! The Stremio addon protocol (manifest, catalog, meta, stream, subtitles) and the Stremio
//! account API (sign-in and the account's addon collection).

use std::time::Duration;

use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

const API: &str = "https://api.strem.io/api";
pub const CINEMETA: &str = "https://v3-cinemeta.strem.io/manifest.json";
pub const OPENSUBTITLES: &str = "https://opensubtitles-v3.strem.io/manifest.json";

fn client() -> &'static reqwest::Client {
    use std::sync::OnceLock;
    static CLIENT: OnceLock<reqwest::Client> = OnceLock::new();
    CLIENT.get_or_init(|| {
        reqwest::Client::builder()
            .user_agent(concat!("Harbor/", env!("CARGO_PKG_VERSION")))
            .timeout(Duration::from_secs(20))
            .connect_timeout(Duration::from_secs(8))
            .build()
            .expect("http client")
    })
}

pub async fn get_json<T: for<'de> Deserialize<'de>>(url: &str) -> Result<T, String> {
    let res = client().get(url).send().await.map_err(|e| e.to_string())?;
    if !res.status().is_success() {
        return Err(format!("HTTP {}", res.status().as_u16()));
    }
    res.json::<T>().await.map_err(|e| e.to_string())
}

pub async fn get_bytes(url: &str) -> Result<Vec<u8>, String> {
    let res = client().get(url).send().await.map_err(|e| e.to_string())?;
    if !res.status().is_success() {
        return Err(format!("HTTP {}", res.status().as_u16()));
    }
    Ok(res.bytes().await.map_err(|e| e.to_string())?.to_vec())
}

// ---------------------------------------------------------------- manifest

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Manifest {
    pub id: String,
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub version: String,
    #[serde(default)]
    pub description: Option<String>,
    #[serde(default)]
    pub logo: Option<String>,
    #[serde(default)]
    pub types: Vec<String>,
    #[serde(default, deserialize_with = "lenient::list")]
    pub catalogs: Vec<CatalogDef>,
    /// Either plain names ("stream") or objects ({ name, types, idPrefixes }).
    #[serde(default)]
    pub resources: Vec<Value>,
    #[serde(default)]
    pub id_prefixes: Option<Vec<String>>,
    #[serde(default)]
    pub behavior_hints: Option<Value>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CatalogDef {
    #[serde(rename = "type")]
    pub kind: String,
    pub id: String,
    #[serde(default)]
    pub name: Option<String>,
    #[serde(default)]
    pub extra: Vec<ExtraDef>,
    /// Older manifests list extra names here instead.
    #[serde(default)]
    pub extra_supported: Vec<String>,
    #[serde(default)]
    pub extra_required: Vec<String>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ExtraDef {
    pub name: String,
    #[serde(default)]
    pub is_required: bool,
    #[serde(default)]
    pub options: Vec<String>,
}

impl CatalogDef {
    pub fn supports(&self, extra: &str) -> bool {
        self.extra.iter().any(|e| e.name == extra) || self.extra_supported.iter().any(|e| e == extra)
    }
    fn requires_anything(&self) -> bool {
        self.extra.iter().any(|e| e.is_required) || !self.extra_required.is_empty()
    }
    /// Shown on Home: needs nothing the user has to type or pick.
    pub fn is_browsable(&self) -> bool {
        !self.requires_anything()
    }
    pub fn is_searchable(&self) -> bool {
        self.supports("search")
            && self.extra.iter().all(|e| !e.is_required || e.name == "search")
            && self.extra_required.iter().all(|e| e == "search")
    }
}

impl Manifest {
    /// Whether the addon answers `resource` for this type and id.
    pub fn serves(&self, resource: &str, kind: &str, id: &str) -> bool {
        let top_prefixes = self.id_prefixes.as_deref();
        for r in &self.resources {
            match r {
                Value::String(name) if name == resource => {
                    let type_ok = self.types.is_empty() || self.types.iter().any(|t| t == kind);
                    return type_ok && prefix_ok(top_prefixes, id);
                }
                Value::Object(o) if o.get("name").and_then(Value::as_str) == Some(resource) => {
                    let types: Vec<&str> = o
                        .get("types")
                        .and_then(Value::as_array)
                        .map(|a| a.iter().filter_map(Value::as_str).collect())
                        .unwrap_or_else(|| self.types.iter().map(String::as_str).collect());
                    let prefixes: Option<Vec<String>> = o
                        .get("idPrefixes")
                        .and_then(Value::as_array)
                        .map(|a| a.iter().filter_map(Value::as_str).map(String::from).collect());
                    let type_ok = types.is_empty() || types.contains(&kind);
                    let p = prefixes.as_deref().or(top_prefixes);
                    return type_ok && prefix_ok(p, id);
                }
                _ => {}
            }
        }
        false
    }
}

fn prefix_ok(prefixes: Option<&[String]>, id: &str) -> bool {
    match prefixes {
        None => true,
        Some(p) if p.is_empty() => true,
        Some(p) => p.iter().any(|pre| id.starts_with(pre.as_str())),
    }
}

/// An installed addon: where it lives and what it said about itself.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Addon {
    pub transport_url: String,
    pub manifest: Manifest,
}

impl Addon {
    /// The addon's base URL, the manifest URL without `/manifest.json`.
    pub fn base(&self) -> String {
        let u = self.transport_url.trim_end_matches('/');
        u.strip_suffix("/manifest.json").unwrap_or(u).to_string()
    }
}

/// Accepts `stremio://` links and URLs with or without `/manifest.json`.
pub fn normalize_manifest_url(input: &str) -> String {
    let s = input.trim();
    let s = if let Some(rest) = s.strip_prefix("stremio://") { format!("https://{rest}") } else { s.to_string() };
    if s.ends_with("/manifest.json") {
        s
    } else {
        format!("{}/manifest.json", s.trim_end_matches('/'))
    }
}

pub async fn fetch_addon(url: String) -> Result<Addon, String> {
    let url = normalize_manifest_url(&url);
    let manifest: Manifest = get_json(&url).await?;
    if manifest.id.is_empty() {
        return Err("not an addon manifest".into());
    }
    Ok(Addon { transport_url: url, manifest })
}

// ---------------------------------------------------------------- catalog / meta

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MetaPreview {
    pub id: String,
    #[serde(rename = "type", default)]
    pub kind: String,
    #[serde(default, deserialize_with = "lenient::string")]
    pub name: String,
    #[serde(default, deserialize_with = "lenient::text")]
    pub poster: Option<String>,
    #[serde(default, deserialize_with = "lenient::text")]
    pub background: Option<String>,
    #[serde(default, deserialize_with = "lenient::text")]
    pub release_info: Option<String>,
    #[serde(default, deserialize_with = "lenient::text")]
    pub imdb_rating: Option<String>,
    #[serde(default, deserialize_with = "lenient::text")]
    pub description: Option<String>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Meta {
    pub id: String,
    #[serde(rename = "type", default)]
    pub kind: String,
    #[serde(default, deserialize_with = "lenient::string")]
    pub name: String,
    #[serde(default, deserialize_with = "lenient::text")]
    pub poster: Option<String>,
    #[serde(default, deserialize_with = "lenient::text")]
    pub background: Option<String>,
    #[serde(default, deserialize_with = "lenient::text")]
    pub logo: Option<String>,
    #[serde(default, deserialize_with = "lenient::text")]
    pub description: Option<String>,
    #[serde(default, deserialize_with = "lenient::text")]
    pub release_info: Option<String>,
    #[serde(default, deserialize_with = "lenient::text")]
    pub runtime: Option<String>,
    #[serde(default, deserialize_with = "lenient::text")]
    pub imdb_rating: Option<String>,
    #[serde(default, deserialize_with = "lenient::list")]
    pub genres: Vec<String>,
    #[serde(default, deserialize_with = "lenient::list")]
    pub cast: Vec<String>,
    #[serde(default, deserialize_with = "lenient::list")]
    pub director: Vec<String>,
    #[serde(default, deserialize_with = "lenient::text")]
    pub released: Option<String>,
    #[serde(default, deserialize_with = "lenient::list")]
    pub videos: Vec<Video>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Video {
    pub id: String,
    #[serde(default, deserialize_with = "lenient::text")]
    pub title: Option<String>,
    #[serde(default, deserialize_with = "lenient::text")]
    pub name: Option<String>,
    #[serde(default, deserialize_with = "lenient::num")]
    pub season: Option<i32>,
    #[serde(default, deserialize_with = "lenient::num")]
    pub episode: Option<i32>,
    /// Older addons send the episode number here instead (Cinemeta sends both).
    #[serde(default, deserialize_with = "lenient::num")]
    pub number: Option<i32>,
    #[serde(default, deserialize_with = "lenient::text")]
    pub released: Option<String>,
    #[serde(default, deserialize_with = "lenient::text")]
    pub thumbnail: Option<String>,
    #[serde(default, deserialize_with = "lenient::text")]
    pub overview: Option<String>,
}

impl Video {
    pub fn ep(&self) -> Option<i32> {
        self.episode.or(self.number)
    }

    pub fn label(&self) -> String {
        self.title.clone().or_else(|| self.name.clone()).unwrap_or_default()
    }
}

/// Addons send messy JSON: a number where text is expected, null for a list, one broken item in
/// a list. These read what they can and fall back to empty, instead of failing the whole response.
mod lenient {
    use serde::de::DeserializeOwned;
    use serde::{Deserialize, Deserializer};
    use serde_json::Value;

    pub fn text<'de, D: Deserializer<'de>>(d: D) -> Result<Option<String>, D::Error> {
        Ok(match Value::deserialize(d)? {
            Value::String(s) if !s.trim().is_empty() => Some(s),
            Value::Number(n) => Some(n.to_string()),
            _ => None,
        })
    }

    pub fn string<'de, D: Deserializer<'de>>(d: D) -> Result<String, D::Error> {
        Ok(text(d)?.unwrap_or_default())
    }

    pub fn num<'de, D: Deserializer<'de>>(d: D) -> Result<Option<i32>, D::Error> {
        Ok(match Value::deserialize(d)? {
            Value::Number(n) => n.as_i64().or_else(|| n.as_f64().map(|f| f as i64)).map(|n| n as i32),
            Value::String(s) => s.trim().parse().ok(),
            _ => None,
        })
    }

    pub fn list<'de, D: Deserializer<'de>, T: DeserializeOwned>(d: D) -> Result<Vec<T>, D::Error> {
        Ok(match Value::deserialize(d)? {
            Value::Array(items) => items.into_iter().filter_map(|i| serde_json::from_value(i).ok()).collect(),
            _ => Vec::new(),
        })
    }
}

fn extra_path(extra: &[(&str, String)]) -> String {
    if extra.is_empty() {
        return String::new();
    }
    let parts: Vec<String> = extra
        .iter()
        .map(|(k, v)| format!("{}={}", k, urlencoding::encode(v)))
        .collect();
    format!("/{}", parts.join("&"))
}

pub async fn catalog(
    addon: Addon,
    kind: String,
    id: String,
    extra: Vec<(&'static str, String)>,
) -> Result<Vec<MetaPreview>, String> {
    #[derive(Deserialize)]
    struct R {
        #[serde(default, deserialize_with = "lenient::list")]
        metas: Vec<MetaPreview>,
    }
    let url = format!(
        "{}/catalog/{}/{}{}.json",
        addon.base(),
        kind,
        urlencoding::encode(&id),
        extra_path(&extra)
    );
    let r: R = get_json(&url).await?;
    Ok(r.metas.into_iter().filter(|m| !m.id.is_empty()).collect())
}

pub async fn meta(addons: Vec<Addon>, kind: String, id: String) -> Result<Meta, String> {
    #[derive(Deserialize)]
    struct R {
        meta: Option<Meta>,
    }
    let mut last = "no addon has details for this title".to_string();
    for a in addons.iter().filter(|a| a.manifest.serves("meta", &kind, &id)) {
        let url = format!("{}/meta/{}/{}.json", a.base(), kind, urlencoding::encode(&id));
        match get_json::<R>(&url).await {
            Ok(R { meta: Some(m) }) => return Ok(m),
            Ok(_) => {}
            Err(e) => last = e,
        }
    }
    Err(last)
}

// ---------------------------------------------------------------- streams / subtitles

#[derive(Debug, Clone)]
pub struct AddonStreams {
    pub addon_name: String,
    pub result: Result<Vec<harbor_core::Stream>, String>,
}

/// Asks every addon that serves streams for this id, all at once.
pub async fn streams(addons: Vec<Addon>, kind: String, id: String) -> Vec<AddonStreams> {
    #[derive(Deserialize)]
    struct R {
        #[serde(default, deserialize_with = "lenient::list")]
        streams: Vec<Value>,
    }
    let jobs = addons
        .into_iter()
        .enumerate()
        .filter(|(_, a)| a.manifest.serves("stream", &kind, &id))
        .map(|(i, a)| {
            let url = format!("{}/stream/{}/{}.json", a.base(), kind, urlencoding::encode(&id));
            async move {
                let result = get_json::<R>(&url).await.map(|r| {
                    r.streams
                        .into_iter()
                        .filter_map(|mut v| {
                            let o = v.as_object_mut()?;
                            o.insert("addonId".into(), json!(a.manifest.id));
                            o.insert("addonName".into(), json!(a.manifest.name));
                            o.insert("addonPriority".into(), json!(i as u32));
                            serde_json::from_value::<harbor_core::Stream>(v).ok()
                        })
                        .collect()
                });
                AddonStreams { addon_name: a.manifest.name.clone(), result }
            }
        });
    futures::future::join_all(jobs).await
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Subtitle {
    #[serde(default, deserialize_with = "lenient::text")]
    pub id: Option<String>,
    pub url: String,
    #[serde(default, deserialize_with = "lenient::string")]
    pub lang: String,
}

pub async fn subtitles(addons: Vec<Addon>, kind: String, id: String) -> Vec<Subtitle> {
    #[derive(Deserialize)]
    struct R {
        #[serde(default, deserialize_with = "lenient::list")]
        subtitles: Vec<Subtitle>,
    }
    let jobs = addons
        .into_iter()
        .filter(|a| a.manifest.serves("subtitles", &kind, &id))
        .map(|a| {
            let url = format!("{}/subtitles/{}/{}.json", a.base(), kind, urlencoding::encode(&id));
            async move { get_json::<R>(&url).await.map(|r| r.subtitles).unwrap_or_default() }
        });
    futures::future::join_all(jobs).await.into_iter().flatten().collect()
}

// ---------------------------------------------------------------- account

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Account {
    pub auth_key: String,
    pub email: String,
}

async fn call(method: &str, body: Value) -> Result<Value, String> {
    let res = client()
        .post(format!("{API}/{method}"))
        .json(&body)
        .send()
        .await
        .map_err(|e| e.to_string())?;
    let v: Value = res.json().await.map_err(|e| e.to_string())?;
    if let Some(err) = v.get("error") {
        let msg = err.get("message").and_then(Value::as_str).unwrap_or("sign-in failed");
        return Err(msg.to_string());
    }
    v.get("result").cloned().ok_or_else(|| "unexpected reply".to_string())
}

pub async fn login(email: String, password: String) -> Result<Account, String> {
    let r = call("login", json!({ "type": "Login", "email": email, "password": password, "facebook": false })).await?;
    let auth_key = r.get("authKey").and_then(Value::as_str).ok_or("no auth key")?.to_string();
    let email = r
        .pointer("/user/email")
        .and_then(Value::as_str)
        .unwrap_or(&email)
        .to_string();
    Ok(Account { auth_key, email })
}

/// The addons installed on the Stremio account, in the account's order.
pub async fn account_addons(auth_key: String) -> Result<Vec<Addon>, String> {
    let r = call("addonCollectionGet", json!({ "type": "AddonCollectionGet", "authKey": auth_key, "update": true })).await?;
    let list = r.get("addons").and_then(Value::as_array).cloned().unwrap_or_default();
    Ok(list
        .into_iter()
        .filter_map(|v| serde_json::from_value::<Addon>(v).ok())
        .collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn manifest_urls() {
        assert_eq!(normalize_manifest_url("stremio://a.b/x/manifest.json"), "https://a.b/x/manifest.json");
        assert_eq!(normalize_manifest_url("https://a.b/x/"), "https://a.b/x/manifest.json");
        let a = Addon { transport_url: "https://a.b/x/manifest.json".into(), manifest: Manifest::default() };
        assert_eq!(a.base(), "https://a.b/x");
    }

    #[test]
    fn serves_by_prefix_and_type() {
        let m: Manifest = serde_json::from_value(json!({
            "id": "t", "name": "T", "types": ["movie", "series"],
            "resources": ["catalog", { "name": "stream", "types": ["movie"], "idPrefixes": ["tt"] }]
        }))
        .unwrap();
        assert!(m.serves("stream", "movie", "tt123"));
        assert!(!m.serves("stream", "series", "tt123"));
        assert!(!m.serves("stream", "movie", "kitsu:1"));
        assert!(!m.serves("meta", "movie", "tt1"));
    }

    #[test]
    fn extra_path_encodes() {
        assert_eq!(extra_path(&[("search", "the office".into())]), "/search=the%20office");
        assert_eq!(extra_path(&[]), "");
    }

    #[test]
    fn reads_cinemeta_episodes_and_messy_fields() {
        let m: Meta = serde_json::from_value(serde_json::json!({
            "id": "tt1", "type": "series", "name": "S", "director": null, "imdbRating": 6.8,
            "genres": ["Drama", 3],
            "videos": [
                {"id": "tt1:1:1", "season": 1, "number": 1, "episode": 1, "name": "Pilot"},
                {"id": "tt1:1:2", "season": "1", "number": 2},
                {"season": 1, "number": 3}
            ]
        }))
        .unwrap();
        assert_eq!(m.videos.len(), 2, "the video without an id is skipped");
        assert_eq!(m.videos[0].ep(), Some(1));
        assert_eq!(m.videos[1].season, Some(1));
        assert_eq!(m.videos[1].ep(), Some(2));
        assert_eq!(m.imdb_rating.as_deref(), Some("6.8"));
        assert_eq!(m.genres, vec!["Drama".to_string()]);
        assert!(m.director.is_empty());
    }
}
