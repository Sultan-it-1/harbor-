//! The app: its state, what each action does, and how each screen looks.

use std::collections::HashMap;

use iced::widget::{button, column, container, image, scrollable, sensor, space, text, text_input, Column};
use iced::{Alignment, Element, Length, Task};

use crate::i18n::{t, Lang};
use crate::player::{self, PlayerEvent};
use crate::sources::{self, Source, Target};
use crate::torrent;
use crate::store::{self, Progress, Saved};
use crate::stremio::{self, Account, Addon, Meta, MetaPreview, Subtitle};
use crate::ui::{self, dir_row, POSTER_H, POSTER_W};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Screen {
    Home,
    Search,
    Detail,
    Streams,
    Addons,
    Settings,
}

#[derive(Debug, Clone)]
pub enum Load<T> {
    Loading,
    Ready(T),
    Failed(String),
}

enum Img {
    Loading,
    Ready(image::Handle),
    Failed,
}

struct CatalogRow {
    title: String,
    addon: Addon,
    kind: String,
    id: String,
    items: Load<Vec<MetaPreview>>,
}

struct Detail {
    kind: String,
    id: String,
    name: String,
    poster: Option<String>,
    meta: Load<Meta>,
    season: Option<i32>,
}

struct Streams {
    kind: String,
    meta_id: String,
    video_id: String,
    name: String,
    poster: Option<String>,
    episode_label: Option<String>,
    loading: bool,
    sources: Vec<Source>,
    failed: Vec<String>,
    subtitles: Vec<Subtitle>,
}

struct NowPlaying {
    /// The torrent being streamed, released when the player closes.
    torrent: Option<String>,
    video_id: String,
    meta_id: String,
    kind: String,
    name: String,
    poster: Option<String>,
    episode_label: Option<String>,
}

pub struct App {
    saved: Saved,
    screen: Screen,
    history: Vec<Screen>,
    rows: Vec<CatalogRow>,
    rows_gen: u64,
    images: HashMap<String, Img>,
    query: String,
    searched: String,
    search: Option<Load<Vec<(String, Vec<MetaPreview>)>>>,
    search_gen: u64,
    detail: Option<Detail>,
    detail_gen: u64,
    streams: Option<Streams>,
    streams_gen: u64,
    now_playing: Option<NowPlaying>,
    /// Each play gets a number, so events from a player that was replaced are ignored.
    play_gen: u64,
    /// The player request waiting for the torrent engine to return its address.
    pending_play: Option<player::Request>,
    player_status: Option<String>,
    addon_url: String,
    addon_status: Option<String>,
    email: String,
    password: String,
    account_status: Option<String>,
    busy: bool,
}

#[derive(Debug, Clone)]
pub enum Message {
    Nav(Screen),
    Back,
    DefaultAddons(Vec<Result<Addon, String>>),
    RowLoaded(u64, usize, Result<Vec<MetaPreview>, String>),
    ShowImage(String),
    ImageLoaded(String, Result<Vec<u8>, String>),
    OpenMeta { kind: String, id: String, name: String, poster: Option<String> },
    MetaLoaded(u64, Result<Meta, String>),
    Season(i32),
    PlayMovie,
    PlayEpisode { video_id: String, label: String },
    StreamsLoaded(u64, Vec<stremio::AddonStreams>),
    SubtitlesLoaded(u64, Vec<Subtitle>),
    PlaySource(usize),
    TorrentReady(u64, Result<String, String>),
    Player(u64, PlayerEvent),
    EngineStarted(Result<(), String>),
    Ignore,
    QueryChanged(String),
    Search,
    SearchLoaded(u64, Vec<(String, Result<Vec<MetaPreview>, String>)>),
    AddonUrl(String),
    AddAddon,
    AddonAdded(Result<Addon, String>),
    RemoveAddon(usize),
    Lang(Lang),
    Email(String),
    Password(String),
    SignIn,
    SignedIn(Result<(Account, Vec<Addon>), String>),
    SignOut,
    SyncAddons,
    Synced(Result<Vec<Addon>, String>),
    OpenExternal(String),
}

impl App {
    pub fn boot() -> (Self, Task<Message>) {
        let saved = store::load();
        let mut app = App {
            saved,
            screen: Screen::Home,
            history: Vec::new(),
            rows: Vec::new(),
            rows_gen: 0,
            images: HashMap::new(),
            query: String::new(),
            searched: String::new(),
            search: None,
            search_gen: 0,
            detail: None,
            detail_gen: 0,
            streams: None,
            streams_gen: 0,
            now_playing: None,
            play_gen: 0,
            pending_play: None,
            player_status: None,
            addon_url: String::new(),
            addon_status: None,
            email: String::new(),
            password: String::new(),
            account_status: None,
            busy: false,
        };
        let task = if app.saved.addons.is_empty() {
            Task::perform(
                futures::future::join_all([
                    stremio::fetch_addon(stremio::CINEMETA.into()),
                    stremio::fetch_addon(stremio::OPENSUBTITLES.into()),
                ]),
                Message::DefaultAddons,
            )
        } else if let Some(acc) = app.saved.account.clone() {
            // Show what was saved right away, then pick up changes made on the account.
            Task::batch([app.load_rows(), Task::perform(stremio::account_addons(acc.auth_key), Message::Synced)])
        } else {
            app.load_rows()
        };
        let engine = Task::perform(torrent::warm_up(), Message::EngineStarted);
        (app, Task::batch([task, engine]))
    }

    pub fn title(&self) -> String {
        t(self.saved.lang, "app.name").to_string()
    }

    fn tr(&self, key: &'static str) -> &'static str {
        t(self.saved.lang, key)
    }

    fn rtl(&self) -> bool {
        self.saved.lang.rtl()
    }

    fn save(&self) {
        store::save(&self.saved);
    }

    fn go(&mut self, screen: Screen) {
        if self.screen != screen {
            self.history.push(self.screen);
            self.screen = screen;
        }
    }

    fn kind_label(&self, kind: &str) -> String {
        match kind {
            "movie" => self.tr("kind.movie").to_string(),
            "series" => self.tr("kind.series").to_string(),
            other => other.to_string(),
        }
    }

    /// One Home row per catalog that needs no input, across the installed addons.
    fn load_rows(&mut self) -> Task<Message> {
        self.rows_gen += 1;
        let gen = self.rows_gen;
        self.rows.clear();
        for addon in &self.saved.addons {
            for c in addon.manifest.catalogs.iter().filter(|c| c.is_browsable()) {
                let name = c.name.clone().unwrap_or_else(|| c.id.clone());
                let title = format!("{} · {}", name, self.kind_label(&c.kind));
                self.rows.push(CatalogRow {
                    title,
                    addon: addon.clone(),
                    kind: c.kind.clone(),
                    id: c.id.clone(),
                    items: Load::Loading,
                });
            }
        }
        self.rows.truncate(16);
        Task::batch(self.rows.iter().enumerate().map(|(i, r)| {
            Task::perform(
                stremio::catalog(r.addon.clone(), r.kind.clone(), r.id.clone(), Vec::new()),
                move |res| Message::RowLoaded(gen, i, res),
            )
        }))
    }

    fn want_image(&mut self, url: &str) -> Task<Message> {
        if url.is_empty() || self.images.contains_key(url) {
            return Task::none();
        }
        self.images.insert(url.to_string(), Img::Loading);
        let u = url.to_string();
        Task::perform(async move { stremio::get_bytes(&u).await }, {
            let u = url.to_string();
            move |r| Message::ImageLoaded(u.clone(), r)
        })
    }

    fn image(&self, url: Option<&String>) -> Option<&image::Handle> {
        match url.and_then(|u| self.images.get(u)) {
            Some(Img::Ready(h)) => Some(h),
            _ => None,
        }
    }

    fn open_streams(
        &mut self,
        kind: String,
        meta_id: String,
        video_id: String,
        name: String,
        poster: Option<String>,
        episode_label: Option<String>,
    ) -> Task<Message> {
        self.streams_gen += 1;
        let gen = self.streams_gen;
        let addons = self.saved.addons.clone();
        self.streams = Some(Streams {
            kind: kind.clone(),
            meta_id,
            video_id: video_id.clone(),
            name,
            poster,
            episode_label,
            loading: true,
            sources: Vec::new(),
            failed: Vec::new(),
            subtitles: Vec::new(),
        });
        self.player_status = None;
        self.go(Screen::Streams);
        Task::batch([
            Task::perform(stremio::streams(addons.clone(), kind.clone(), video_id.clone()), move |r| {
                Message::StreamsLoaded(gen, r)
            }),
            Task::perform(stremio::subtitles(addons, kind, video_id), move |r| Message::SubtitlesLoaded(gen, r)),
        ])
    }

    fn start_player(&mut self, req: player::Request) -> Task<Message> {
        self.player_status = Some(self.tr("player.opening").to_string());
        let gen = self.play_gen;
        Task::stream(player::play(req)).map(move |ev| Message::Player(gen, ev))
    }

    /// Stops the torrent download behind the current playback, if any.
    fn release_torrent(&mut self) -> Task<Message> {
        match self.now_playing.as_mut().and_then(|n| n.torrent.take()) {
            Some(hash) => Task::perform(torrent::release(hash), |_| Message::Ignore),
            None => Task::none(),
        }
    }

    pub fn update(&mut self, message: Message) -> Task<Message> {
        match message {
            Message::Nav(screen) => {
                self.history.clear();
                self.screen = screen;
                Task::none()
            }
            Message::Back => {
                self.screen = self.history.pop().unwrap_or(Screen::Home);
                Task::none()
            }
            Message::DefaultAddons(list) => {
                self.saved.addons = list.into_iter().filter_map(Result::ok).collect();
                self.save();
                self.load_rows()
            }
            Message::RowLoaded(gen, i, res) => {
                if gen == self.rows_gen {
                    if let Some(r) = self.rows.get_mut(i) {
                        r.items = match res {
                            Ok(v) => Load::Ready(v),
                            Err(e) => Load::Failed(e),
                        };
                    }
                }
                Task::none()
            }
            Message::ShowImage(url) => self.want_image(&url),
            Message::ImageLoaded(url, res) => {
                let img = match res {
                    Ok(bytes) => Img::Ready(image::Handle::from_bytes(bytes)),
                    Err(_) => Img::Failed,
                };
                self.images.insert(url, img);
                Task::none()
            }
            Message::OpenMeta { kind, id, name, poster } => {
                self.detail_gen += 1;
                let gen = self.detail_gen;
                let addons = self.saved.addons.clone();
                self.detail = Some(Detail {
                    kind: kind.clone(),
                    id: id.clone(),
                    name,
                    poster,
                    meta: Load::Loading,
                    season: None,
                });
                self.go(Screen::Detail);
                Task::perform(stremio::meta(addons, kind, id), move |r| Message::MetaLoaded(gen, r))
            }
            Message::MetaLoaded(gen, res) => {
                if gen != self.detail_gen {
                    return Task::none();
                }
                let mut tasks = Vec::new();
                if let Some(d) = self.detail.as_mut() {
                    match res {
                        Ok(meta) => {
                            // Start on the season of the episode last watched, else the first one.
                            let last = self
                                .saved
                                .progress
                                .iter()
                                .filter(|(_, p)| p.meta_id == meta.id)
                                .max_by_key(|(_, p)| p.updated)
                                .and_then(|(vid, _)| meta.videos.iter().find(|v| &v.id == vid))
                                .and_then(|v| v.season);
                            let mut seasons: Vec<i32> = meta.videos.iter().filter_map(|v| v.season).collect();
                            seasons.sort_unstable();
                            seasons.dedup();
                            d.season = last.or_else(|| seasons.iter().copied().find(|s| *s > 0)).or(seasons.first().copied());
                            for u in [meta.background.clone(), meta.poster.clone()].into_iter().flatten() {
                                tasks.push(u);
                            }
                            if d.poster.is_none() {
                                d.poster = meta.poster.clone();
                            }
                            d.meta = Load::Ready(meta);
                        }
                        Err(e) => d.meta = Load::Failed(e),
                    }
                }
                Task::batch(tasks.into_iter().map(|u| self.want_image(&u)).collect::<Vec<_>>())
            }
            Message::Season(s) => {
                if let Some(d) = self.detail.as_mut() {
                    d.season = Some(s);
                }
                Task::none()
            }
            Message::PlayMovie => {
                let Some(d) = self.detail.as_ref() else { return Task::none() };
                let (kind, id, name, poster) = (d.kind.clone(), d.id.clone(), d.name.clone(), d.poster.clone());
                self.open_streams(kind, id.clone(), id, name, poster, None)
            }
            Message::PlayEpisode { video_id, label } => {
                let Some(d) = self.detail.as_ref() else { return Task::none() };
                let (kind, id, name, poster) = (d.kind.clone(), d.id.clone(), d.name.clone(), d.poster.clone());
                self.open_streams(kind, id, video_id, name, poster, Some(label))
            }
            Message::StreamsLoaded(gen, results) => {
                if let Some(s) = self.streams.as_mut().filter(|_| gen == self.streams_gen) {
                    let mut all = Vec::new();
                    for r in results {
                        match r.result {
                            Ok(v) => all.extend(v),
                            Err(_) => s.failed.push(r.addon_name),
                        }
                    }
                    s.sources = sources::rank(all, &s.kind);
                    s.loading = false;
                }
                Task::none()
            }
            Message::SubtitlesLoaded(gen, subs) => {
                if let Some(s) = self.streams.as_mut().filter(|_| gen == self.streams_gen) {
                    s.subtitles = subs;
                }
                Task::none()
            }
            Message::PlaySource(i) => {
                let Some(s) = self.streams.as_ref() else { return Task::none() };
                let Some(src) = s.sources.get(i) else { return Task::none() };
                if let Target::External(url) = &src.target {
                    return Task::done(Message::OpenExternal(url.clone()));
                }
                let target = src.target.clone();
                let headers = src.headers.clone();
                let start_at = self
                    .saved
                    .progress
                    .get(&s.video_id)
                    .filter(|p| !p.finished())
                    .map(|p| p.position);
                // Subtitle languages: the app's language first, then English.
                let sub_langs: Vec<String> = match self.saved.lang {
                    Lang::Ar => vec!["ar".into(), "ara".into(), "en".into(), "eng".into()],
                    Lang::En => vec!["en".into(), "eng".into()],
                };
                let wanted = |lang: &str| {
                    let l = lang.to_lowercase();
                    sub_langs.iter().any(|w| l.starts_with(w.as_str()))
                };
                // The source's own subtitles, then up to 6 addon subtitles in the wanted languages.
                let mut subtitles = src.subtitles.clone();
                subtitles.extend(
                    s.subtitles
                        .iter()
                        .filter(|x| wanted(&x.lang))
                        .take(6)
                        .map(|x| (x.url.clone(), x.lang.clone())),
                );
                let title = match &s.episode_label {
                    Some(e) => format!("{} · {}", s.name, e),
                    None => s.name.clone(),
                };
                let torrent_hash = match &target {
                    Target::Torrent { info_hash, .. } => Some(info_hash.to_lowercase()),
                    _ => None,
                };
                // A torrent playing before is no longer needed.
                let release = match self.now_playing.as_ref().and_then(|n| n.torrent.clone()) {
                    Some(old) if Some(&old) != torrent_hash.as_ref() => Task::perform(torrent::release(old), |_| Message::Ignore),
                    _ => Task::none(),
                };
                self.now_playing = Some(NowPlaying {
                    torrent: torrent_hash,
                    video_id: s.video_id.clone(),
                    meta_id: s.meta_id.clone(),
                    kind: s.kind.clone(),
                    name: s.name.clone(),
                    poster: s.poster.clone(),
                    episode_label: s.episode_label.clone(),
                });
                self.play_gen += 1;
                let gen = self.play_gen;
                let mut req = player::Request { url: String::new(), title, start_at, subtitles, sub_langs, headers };
                let play = match target {
                    Target::Torrent { info_hash, file_idx, trackers } => {
                        self.pending_play = Some(req);
                        self.player_status = Some(self.tr("torrent.connecting").to_string());
                        Task::perform(torrent::prepare(info_hash, file_idx, trackers), move |r| Message::TorrentReady(gen, r))
                    }
                    other => match other.play_url() {
                        Some(url) => {
                            req.url = url;
                            self.start_player(req)
                        }
                        None => Task::none(),
                    },
                };
                Task::batch([release, play])
            }
            Message::TorrentReady(gen, res) => {
                if gen != self.play_gen {
                    return Task::none();
                }
                match (res, self.pending_play.take()) {
                    (Ok(url), Some(mut req)) => {
                        req.url = url;
                        self.start_player(req)
                    }
                    (Err(e), _) => {
                        self.player_status = Some(format!("{}: {}", self.tr("player.failed"), e));
                        self.release_torrent()
                    }
                    _ => Task::none(),
                }
            }
            Message::EngineStarted(res) => {
                if let Err(e) = res {
                    eprintln!("[torrent] engine did not start: {e}");
                }
                Task::none()
            }
            Message::Ignore => Task::none(),
            Message::Player(gen, ev) => {
                if gen != self.play_gen {
                    return Task::none();
                }
                let mut after = Task::none();
                match ev {
                    PlayerEvent::Started => self.player_status = None,
                    PlayerEvent::Failed(e) => {
                        self.player_status = Some(format!("{}: {}", self.tr("player.failed"), e));
                        after = self.release_torrent();
                    }
                    PlayerEvent::Position { position, duration } | PlayerEvent::Stopped { position, duration } => {
                        if matches!(ev, PlayerEvent::Stopped { .. }) {
                            after = self.release_torrent();
                        }
                        if let Some(np) = &self.now_playing {
                            if duration > 0.0 && position > 0.0 {
                                self.saved.progress.insert(
                                    np.video_id.clone(),
                                    Progress {
                                        meta_id: np.meta_id.clone(),
                                        kind: np.kind.clone(),
                                        name: np.name.clone(),
                                        poster: np.poster.clone(),
                                        episode_label: np.episode_label.clone(),
                                        position,
                                        duration,
                                        updated: store::now(),
                                    },
                                );
                                self.save();
                            }
                        }
                    }
                }
                after
            }
            Message::QueryChanged(q) => {
                self.query = q;
                Task::none()
            }
            Message::Search => {
                let q = self.query.trim().to_string();
                if q.is_empty() {
                    return Task::none();
                }
                self.search_gen += 1;
                let gen = self.search_gen;
                self.searched = q.clone();
                self.search = Some(Load::Loading);
                let jobs: Vec<_> = self
                    .saved
                    .addons
                    .iter()
                    .flat_map(|a| {
                        a.manifest.catalogs.iter().filter(|c| c.is_searchable()).map(move |c| (a.clone(), c.clone()))
                    })
                    .map(|(a, c)| {
                        let label = format!(
                            "{} · {}",
                            c.name.clone().unwrap_or_else(|| a.manifest.name.clone()),
                            self.kind_label(&c.kind)
                        );
                        let q = q.clone();
                        async move { (label, stremio::catalog(a, c.kind, c.id, vec![("search", q)]).await) }
                    })
                    .collect();
                Task::perform(futures::future::join_all(jobs), move |r| Message::SearchLoaded(gen, r))
            }
            Message::SearchLoaded(gen, groups) => {
                if gen == self.search_gen {
                    let found: Vec<(String, Vec<MetaPreview>)> = groups
                        .into_iter()
                        .filter_map(|(label, r)| r.ok().filter(|v| !v.is_empty()).map(|v| (label, v)))
                        .collect();
                    self.search = Some(Load::Ready(found));
                }
                Task::none()
            }
            Message::AddonUrl(u) => {
                self.addon_url = u;
                Task::none()
            }
            Message::AddAddon => {
                let url = self.addon_url.trim().to_string();
                if url.is_empty() {
                    return Task::none();
                }
                self.addon_status = Some(self.tr("common.loading").to_string());
                Task::perform(stremio::fetch_addon(url), Message::AddonAdded)
            }
            Message::AddonAdded(res) => match res {
                Ok(addon) => {
                    self.saved.addons.retain(|a| a.manifest.id != addon.manifest.id);
                    self.saved.addons.push(addon);
                    self.addon_url.clear();
                    self.addon_status = None;
                    self.save();
                    self.load_rows()
                }
                Err(e) => {
                    self.addon_status = Some(format!("{}: {}", self.tr("common.error"), e));
                    Task::none()
                }
            },
            Message::RemoveAddon(i) => {
                if i < self.saved.addons.len() {
                    self.saved.addons.remove(i);
                    self.save();
                    return self.load_rows();
                }
                Task::none()
            }
            Message::Lang(lang) => {
                self.saved.lang = lang;
                self.save();
                // Catalog titles carry the type in the chosen language.
                let gen = self.rows_gen;
                for r in &mut self.rows {
                    let name = r
                        .addon
                        .manifest
                        .catalogs
                        .iter()
                        .find(|c| c.id == r.id && c.kind == r.kind)
                        .and_then(|c| c.name.clone())
                        .unwrap_or_else(|| r.id.clone());
                    r.title = format!("{} · {}", name, t(lang, if r.kind == "movie" { "kind.movie" } else { "kind.series" }));
                }
                let _ = gen;
                Task::none()
            }
            Message::Email(e) => {
                self.email = e;
                Task::none()
            }
            Message::Password(p) => {
                self.password = p;
                Task::none()
            }
            Message::SignIn => {
                if self.email.trim().is_empty() || self.password.is_empty() {
                    return Task::none();
                }
                self.busy = true;
                self.account_status = None;
                let (email, password) = (self.email.trim().to_string(), self.password.clone());
                Task::perform(
                    async move {
                        let acc = stremio::login(email, password).await?;
                        let addons = stremio::account_addons(acc.auth_key.clone()).await?;
                        Ok((acc, addons))
                    },
                    Message::SignedIn,
                )
            }
            Message::SignedIn(res) => {
                self.busy = false;
                match res {
                    Ok((acc, addons)) => {
                        self.password.clear();
                        self.saved.account = Some(acc);
                        if !addons.is_empty() {
                            self.saved.addons = addons;
                        }
                        self.save();
                        self.load_rows()
                    }
                    Err(e) => {
                        self.account_status = Some(e);
                        Task::none()
                    }
                }
            }
            Message::SignOut => {
                self.saved.account = None;
                self.save();
                Task::none()
            }
            Message::SyncAddons => {
                let Some(acc) = self.saved.account.clone() else { return Task::none() };
                self.busy = true;
                Task::perform(stremio::account_addons(acc.auth_key), Message::Synced)
            }
            Message::Synced(res) => {
                self.busy = false;
                match res {
                    Ok(addons) if !addons.is_empty() => {
                        let changed = addons.iter().map(|a| &a.transport_url).ne(self.saved.addons.iter().map(|a| &a.transport_url));
                        self.saved.addons = addons;
                        self.save();
                        if changed { self.load_rows() } else { Task::none() }
                    }
                    Ok(_) => Task::none(),
                    Err(e) => {
                        self.account_status = Some(e);
                        Task::none()
                    }
                }
            }
            Message::OpenExternal(url) => {
                open_in_browser(&url);
                Task::none()
            }
        }
    }

    // ------------------------------------------------------------------ view

    pub fn view(&self) -> Element<'_, Message> {
        let rtl = self.rtl();
        let content: Element<Message> = match self.screen {
            Screen::Home => self.home(),
            Screen::Search => self.search_view(),
            Screen::Detail => self.detail_view(),
            Screen::Streams => self.streams_view(),
            Screen::Addons => self.addons_view(),
            Screen::Settings => self.settings_view(),
        };
        let body = container(content).width(Length::Fill).height(Length::Fill);
        container(dir_row(rtl, vec![self.sidebar(), body.into()]))
            .style(|_| container::Style {
                background: Some(iced::Background::Color(ui::BG)),
                text_color: Some(ui::TEXT),
                ..Default::default()
            })
            .into()
    }

    fn align(&self) -> Alignment {
        if self.rtl() { Alignment::End } else { Alignment::Start }
    }

    fn sidebar(&self) -> Element<'_, Message> {
        let active = |s: Screen| match self.screen {
            Screen::Detail | Screen::Streams => s == Screen::Home && self.history.first().is_none_or(|h| *h == Screen::Home)
                || self.history.first() == Some(&s),
            cur => cur == s,
        };
        let item = |s: Screen, key: &'static str| {
            button(text(self.tr(key)).size(16).width(Length::Fill).align_x(if self.rtl() {
                iced::alignment::Horizontal::Right
            } else {
                iced::alignment::Horizontal::Left
            }))
            .width(Length::Fill)
            .padding([10, 14])
            .style(ui::nav_style(active(s)))
            .on_press(Message::Nav(s))
        };
        container(
            column![
                text(self.tr("app.name")).size(26).color(ui::TEXT),
                space().height(18),
                item(Screen::Home, "nav.home"),
                item(Screen::Search, "nav.search"),
                item(Screen::Addons, "nav.addons"),
                item(Screen::Settings, "nav.settings"),
            ]
            .spacing(4)
            .align_x(self.align()),
        )
        .width(200)
        .height(Length::Fill)
        .padding(18)
        .style(|_| container::Style { background: Some(iced::Background::Color(ui::PANEL)), ..Default::default() })
        .into()
    }

    fn back_bar(&self) -> Element<'_, Message> {
        let arrow = if self.rtl() { "→" } else { "←" };
        dir_row(
            self.rtl(),
            vec![
                button(text(format!("{arrow}  {}", self.tr("common.back"))).size(15))
                    .style(ui::ghost_style)
                    .padding([6, 12])
                    .on_press(Message::Back)
                    .into(),
                space().width(Length::Fill).into(),
            ],
        )
        .into()
    }

    fn card<'a>(&'a self, m: &'a MetaPreview) -> Element<'a, Message> {
        let poster_url = m.poster.clone().unwrap_or_default();
        let pic = sensor(ui::poster(self.image(m.poster.as_ref()), &m.name, POSTER_W, POSTER_H))
            .key(poster_url.clone())
            .on_show(move |_| Message::ShowImage(poster_url.clone()));
        let year = m.release_info.clone().unwrap_or_default();
        button(
            column![
                pic,
                text(&m.name).size(14).width(POSTER_W).wrapping(text::Wrapping::WordOrGlyph),
                text(year).size(12).color(ui::MUTED),
            ]
            .spacing(6)
            .width(POSTER_W),
        )
        .padding(4)
        .style(ui::ghost_style)
        .on_press(Message::OpenMeta {
            kind: m.kind.clone(),
            id: m.id.clone(),
            name: m.name.clone(),
            poster: m.poster.clone(),
        })
        .into()
    }

    fn shelf<'a>(&self, cards: Vec<Element<'a, Message>>) -> Element<'a, Message> {
        let mut s = scrollable(dir_row(self.rtl(), cards).spacing(10).padding(iced::padding::bottom(12))).direction(ui::thin_horizontal());
        if self.rtl() {
            s = s.anchor_right();
        }
        s.into()
    }

    fn continue_row(&self) -> Option<Element<'_, Message>> {
        let mut items: Vec<(&String, &Progress)> =
            self.saved.progress.iter().filter(|(_, p)| !p.finished()).collect();
        if items.is_empty() {
            return None;
        }
        items.sort_by(|a, b| b.1.updated.cmp(&a.1.updated));
        // One card per title: its most recent video.
        let mut seen = std::collections::HashSet::new();
        let cards: Vec<Element<Message>> = items
            .into_iter()
            .filter(|(_, p)| seen.insert(p.meta_id.clone()))
            .take(20)
            .map(|(_, p)| {
                let url = p.poster.clone().unwrap_or_default();
                let pic = sensor(ui::poster(self.image(p.poster.as_ref()), &p.name, POSTER_W, POSTER_H))
                    .key(url.clone())
                    .on_show(move |_| Message::ShowImage(url.clone()));
                button(
                    column![
                        pic,
                        ui::progress_bar(p.fraction(), POSTER_W),
                        text(&p.name).size(14).width(POSTER_W),
                        text(p.episode_label.clone().unwrap_or_default()).size(12).color(ui::MUTED),
                    ]
                    .spacing(6)
                    .width(POSTER_W),
                )
                .padding(4)
                .style(ui::ghost_style)
                .on_press(Message::OpenMeta {
                    kind: p.kind.clone(),
                    id: p.meta_id.clone(),
                    name: p.name.clone(),
                    poster: p.poster.clone(),
                })
                .into()
            })
            .collect();
        Some(
            column![text(self.tr("home.continue")).size(20), self.shelf(cards)]
                .spacing(10)
                .align_x(self.align())
                .into(),
        )
    }

    fn home(&self) -> Element<'_, Message> {
        let mut col = Column::new().spacing(26).padding(24).align_x(self.align()).width(Length::Fill);
        if let Some(c) = self.continue_row() {
            col = col.push(c);
        }
        if self.rows.is_empty() {
            col = col.push(ui::muted(self.tr("home.empty")));
        }
        for r in &self.rows {
            let body: Element<Message> = match &r.items {
                Load::Loading => ui::spinner_text(self.tr("common.loading")),
                Load::Failed(e) => ui::muted(format!("{} ({})", self.tr("common.error"), e)),
                Load::Ready(items) if items.is_empty() => continue,
                Load::Ready(items) => self.shelf(items.iter().take(30).map(|m| self.card(m)).collect()),
            };
            col = col.push(column![text(&r.title).size(20), body].spacing(10).align_x(self.align()));
        }
        scrollable(col).height(Length::Fill).into()
    }

    fn search_view(&self) -> Element<'_, Message> {
        let input = text_input(self.tr("search.placeholder"), &self.query)
            .on_input(Message::QueryChanged)
            .on_submit(Message::Search)
            .padding(12)
            .size(17)
            .align_x(if self.rtl() { iced::alignment::Horizontal::Right } else { iced::alignment::Horizontal::Left });
        let mut col = Column::new().spacing(22).padding(24).align_x(self.align()).width(Length::Fill).push(input);
        match &self.search {
            None => col = col.push(ui::muted(self.tr("search.hint"))),
            Some(Load::Loading) => col = col.push(ui::spinner_text(self.tr("common.loading"))),
            Some(Load::Failed(e)) => col = col.push(ui::muted(e.as_str())),
            Some(Load::Ready(groups)) if groups.is_empty() => col = col.push(ui::muted(self.tr("search.none"))),
            Some(Load::Ready(groups)) => {
                for (label, items) in groups {
                    col = col.push(
                        column![text(label).size(20), self.shelf(items.iter().map(|m| self.card(m)).collect())]
                            .spacing(10)
                            .align_x(self.align()),
                    );
                }
            }
        }
        scrollable(col).height(Length::Fill).into()
    }

    fn detail_view(&self) -> Element<'_, Message> {
        let Some(d) = self.detail.as_ref() else { return space().into() };
        let rtl = self.rtl();
        let mut col = Column::new().spacing(20).padding(24).width(Length::Fill).align_x(self.align());
        col = col.push(self.back_bar());
        let meta = match &d.meta {
            Load::Loading => {
                col = col.push(ui::title(d.name.as_str())).push(ui::spinner_text(self.tr("common.loading")));
                return scrollable(col).into();
            }
            Load::Failed(e) => {
                col = col.push(ui::title(d.name.as_str())).push(ui::muted(format!("{} ({e})", self.tr("common.error"))));
                return scrollable(col).into();
            }
            Load::Ready(m) => m,
        };

        let mut facts: Vec<String> = Vec::new();
        if let Some(y) = meta.release_info.clone().filter(|s| !s.is_empty()) {
            facts.push(y);
        }
        if let Some(r) = meta.runtime.clone().filter(|s| !s.is_empty()) {
            facts.push(r);
        }
        if let Some(r) = meta.imdb_rating.clone().filter(|s| !s.is_empty()) {
            facts.push(format!("★ {r}"));
        }
        if !meta.genres.is_empty() {
            facts.push(meta.genres.join(", "));
        }

        let mut info = Column::new().spacing(12).width(Length::Fill).align_x(self.align());
        info = info.push(text(&meta.name).size(32));
        info = info.push(ui::muted(facts.join("  ·  ")));
        if let Some(desc) = meta.description.as_ref() {
            info = info.push(text(desc).size(15).width(Length::Fill));
        }
        if meta.kind != "series" || meta.videos.is_empty() {
            let resume = self.saved.progress.get(&meta.id).filter(|p| !p.finished());
            let label = if resume.is_some() { self.tr("detail.resume") } else { self.tr("detail.play") };
            info = info.push(
                button(text(format!("▶  {label}")).size(17))
                    .padding([10, 22])
                    .style(ui::primary_style)
                    .on_press(Message::PlayMovie),
            );
            if let Some(p) = resume {
                info = info.push(ui::progress_bar(p.fraction(), 220.0));
            }
        }
        if !meta.cast.is_empty() {
            info = info.push(ui::muted(format!("{}: {}", self.tr("detail.cast"), meta.cast.iter().take(8).cloned().collect::<Vec<_>>().join(", "))));
        }
        if !meta.director.is_empty() {
            info = info.push(ui::muted(format!("{}: {}", self.tr("detail.director"), meta.director.join(", "))));
        }
        let poster = ui::poster(self.image(d.poster.as_ref()), &d.name, 220.0, 330.0);
        col = col.push(dir_row(rtl, vec![poster, info.into()]).spacing(28));

        if meta.kind == "series" && !meta.videos.is_empty() {
            let mut seasons: Vec<i32> = meta.videos.iter().filter_map(|v| v.season).collect();
            seasons.sort_unstable();
            seasons.dedup();
            // Specials (season 0) last.
            seasons.sort_by_key(|s| if *s == 0 { i32::MAX } else { *s });
            let tabs: Vec<Element<Message>> = seasons
                .iter()
                .map(|s| {
                    let label = if *s == 0 {
                        self.tr("detail.specials").to_string()
                    } else {
                        format!("{} {}", self.tr("detail.season"), s)
                    };
                    button(text(label).size(15))
                        .padding([8, 14])
                        .style(if d.season == Some(*s) { ui::primary_style } else { ui::secondary_style })
                        .on_press(Message::Season(*s))
                        .into()
                })
                .collect();
            let mut tabs_scroll = scrollable(dir_row(rtl, tabs).spacing(8).padding(iced::padding::bottom(10))).direction(ui::thin_horizontal());
            if rtl {
                tabs_scroll = tabs_scroll.anchor_right();
            }
            col = col.push(tabs_scroll);

            let mut eps: Vec<&stremio::Video> = meta.videos.iter().filter(|v| v.season == d.season).collect();
            eps.sort_by_key(|v| v.ep().unwrap_or(0));
            let mut list = Column::new().spacing(8).width(Length::Fill);
            for v in eps {
                let n = v.ep().unwrap_or(0);
                let label = format!("S{} · E{}", v.season.unwrap_or(0), n);
                let date = v.released.as_deref().map(|r| r.get(..10).unwrap_or(r)).unwrap_or("").to_string();
                let progress = self.saved.progress.get(&v.id);
                let mut lines = Column::new().spacing(4).width(Length::Fill).align_x(self.align());
                lines = lines.push(text(format!("{}  {}", label, v.label())).size(16));
                if let Some(o) = v.overview.as_ref().filter(|o| !o.is_empty()) {
                    lines = lines.push(text(o).size(13).color(ui::MUTED));
                }
                lines = lines.push(text(date).size(12).color(ui::MUTED));
                if let Some(p) = progress {
                    lines = lines.push(ui::progress_bar(if p.finished() { 1.0 } else { p.fraction() }, 160.0));
                }
                list = list.push(
                    button(lines)
                        .width(Length::Fill)
                        .padding(12)
                        .style(ui::secondary_style)
                        .on_press(Message::PlayEpisode { video_id: v.id.clone(), label }),
                );
            }
            col = col.push(list);
        }
        scrollable(col).height(Length::Fill).into()
    }

    fn streams_view(&self) -> Element<'_, Message> {
        let Some(s) = self.streams.as_ref() else { return space().into() };
        let mut col = Column::new().spacing(14).padding(24).width(Length::Fill).align_x(self.align());
        col = col.push(self.back_bar());
        let heading = match &s.episode_label {
            Some(e) => format!("{} · {}", s.name, e),
            None => s.name.clone(),
        };
        col = col.push(ui::title(heading)).push(ui::muted(self.tr("streams.title")));
        if let Some(st) = &self.player_status {
            col = col.push(text(st).size(15).color(ui::ACCENT));
        }
        if s.loading {
            col = col.push(ui::spinner_text(self.tr("streams.loading")));
            return scrollable(col).into();
        }
        if !s.failed.is_empty() {
            col = col.push(ui::muted(format!("{} {}", s.failed.join(", "), self.tr("streams.failed"))));
        }
        if s.sources.is_empty() {
            col = col.push(ui::muted(self.tr("streams.none")));
            return scrollable(col).into();
        }
        if s.sources.iter().any(|x| matches!(x.target, Target::Torrent { .. })) {
            col = col.push(ui::muted(self.tr("streams.torrent")));
        }
        for (i, src) in s.sources.iter().enumerate() {
            let mut lines = Column::new().spacing(4).width(Length::Fill).align_x(self.align());
            let head = if i == 0 { format!("{}   ·   {}", self.tr("streams.best"), src.badges) } else { src.badges.clone() };
            lines = lines.push(text(head).size(16).color(if i == 0 { ui::ACCENT } else { ui::TEXT }));
            lines = lines.push(text(&src.title).size(13).color(ui::MUTED).wrapping(text::Wrapping::WordOrGlyph));
            let mut foot = src.addon.clone();
            if let Some(n) = src.seeders {
                foot.push_str(&format!("  ·  👤 {n}"));
            }
            match &src.target {
                Target::Torrent { .. } => foot.push_str("  ·  Torrent"),
                Target::External(_) => foot.push_str(&format!("  ·  {}", self.tr("player.external"))),
                _ => {}
            }
            lines = lines.push(text(foot).size(12).color(ui::MUTED));
            col = col.push(
                button(lines)
                    .width(Length::Fill)
                    .padding(12)
                    .style(ui::secondary_style)
                    .on_press(Message::PlaySource(i)),
            );
        }
        scrollable(col).height(Length::Fill).into()
    }

    fn addons_view(&self) -> Element<'_, Message> {
        let rtl = self.rtl();
        let mut col = Column::new().spacing(16).padding(24).width(Length::Fill).align_x(self.align());
        col = col.push(ui::title(self.tr("nav.addons")));
        let input = text_input(self.tr("addons.url"), &self.addon_url)
            .on_input(Message::AddonUrl)
            .on_submit(Message::AddAddon)
            .padding(10)
            .width(Length::Fill);
        let add = button(text(self.tr("addons.add"))).padding([10, 18]).style(ui::primary_style).on_press(Message::AddAddon);
        col = col.push(dir_row(rtl, vec![input.into(), add.into()]).spacing(10));
        if let Some(st) = &self.addon_status {
            col = col.push(ui::muted(st.as_str()));
        }
        if self.saved.account.is_some() {
            col = col.push(ui::muted(self.tr("addons.fromAccount")));
        }
        col = col.push(text(self.tr("addons.installed")).size(18));
        for (i, a) in self.saved.addons.iter().enumerate() {
            let mut info = Column::new().spacing(4).width(Length::Fill).align_x(self.align());
            info = info.push(text(format!("{}  {}", a.manifest.name, a.manifest.version)).size(16));
            if let Some(d) = a.manifest.description.as_ref() {
                info = info.push(text(d).size(13).color(ui::MUTED));
            }
            let remove = button(text(self.tr("addons.remove")).size(14))
                .padding([8, 14])
                .style(ui::danger_style)
                .on_press(Message::RemoveAddon(i));
            col = col.push(ui::panel(dir_row(rtl, vec![info.into(), remove.into()]).spacing(12).align_y(Alignment::Center)).width(Length::Fill));
        }
        scrollable(col).height(Length::Fill).into()
    }

    fn settings_view(&self) -> Element<'_, Message> {
        let rtl = self.rtl();
        let mut col = Column::new().spacing(18).padding(24).width(Length::Fill).align_x(self.align());
        col = col.push(ui::title(self.tr("nav.settings")));

        let lang_btn = |l: Lang, label: &'static str| {
            button(text(label).size(15))
                .padding([8, 16])
                .style(if self.saved.lang == l { ui::primary_style } else { ui::secondary_style })
                .on_press(Message::Lang(l))
                .into()
        };
        col = col.push(ui::panel(
            column![
                text(self.tr("settings.language")).size(18),
                dir_row(rtl, vec![lang_btn(Lang::En, "English"), lang_btn(Lang::Ar, "العربية")]).spacing(10),
            ]
            .spacing(12)
            .align_x(self.align()),
        ).width(Length::Fill));

        let mut acc = Column::new().spacing(12).align_x(self.align()).width(Length::Fill);
        acc = acc.push(text(self.tr("settings.account")).size(18));
        match &self.saved.account {
            Some(a) => {
                acc = acc.push(ui::muted(format!("{} {}", self.tr("settings.signedIn"), a.email)));
                let mut sync = button(text(self.tr("settings.syncAddons"))).padding([8, 16]).style(ui::secondary_style);
                if !self.busy {
                    sync = sync.on_press(Message::SyncAddons);
                }
                let out = button(text(self.tr("settings.signOut"))).padding([8, 16]).style(ui::danger_style).on_press(Message::SignOut);
                acc = acc.push(dir_row(rtl, vec![sync.into(), out.into()]).spacing(10));
            }
            None => {
                acc = acc.push(text_input(self.tr("settings.email"), &self.email).on_input(Message::Email).padding(10).width(360));
                acc = acc.push(
                    text_input(self.tr("settings.password"), &self.password)
                        .on_input(Message::Password)
                        .on_submit(Message::SignIn)
                        .secure(true)
                        .padding(10)
                        .width(360),
                );
                let mut sign = button(text(self.tr("settings.signIn"))).padding([10, 20]).style(ui::primary_style);
                if !self.busy {
                    sign = sign.on_press(Message::SignIn);
                }
                acc = acc.push(sign);
            }
        }
        if let Some(st) = &self.account_status {
            acc = acc.push(text(st).size(14).color(ui::DANGER));
        }
        col = col.push(ui::panel(acc).width(Length::Fill));
        col = col.push(ui::muted(self.tr("settings.about")));
        scrollable(col).height(Length::Fill).into()
    }
}

fn open_in_browser(url: &str) {
    if !(url.starts_with("https://") || url.starts_with("http://")) {
        return;
    }
    #[cfg(windows)]
    let _ = std::process::Command::new("rundll32").args(["url.dll,FileProtocolHandler", url]).spawn();
    #[cfg(target_os = "macos")]
    let _ = std::process::Command::new("open").arg(url).spawn();
    #[cfg(all(unix, not(target_os = "macos")))]
    let _ = std::process::Command::new("xdg-open").arg(url).spawn();
}
