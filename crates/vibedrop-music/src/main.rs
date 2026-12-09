//! Vibedrop Music — standalone **Music Player** edition.
//!
//! Own information architecture (not the soundboard UI with hidden buttons): navigation sidebar,
//! modern home with cover shelves, music search (title/artist/album/keywords + search-by-lyrics),
//! library (favorites/recent/albums/artists), custom playlists, history, unified queue, bottom
//! playback bar, lyrics panel, audio visualizer, floating mini player, a top-centre "music island"
//! overlay and global media hotkeys. No soundboard module is required.
//!
//! Real data only: covers come from the import source or from artwork files next to the cached
//! audio; lyrics come from local `.lrc`/`.txt` files or LRCLIB; downloads use `yt-dlp`/`ffmpeg`
//! on legal public sources. Nothing is fabricated and no DRM/auth/paywall is bypassed.

#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use std::sync::{Arc, Mutex};

use eframe::egui::{
    self, vec2, Align, Align2, Color32, FontId, Layout, Margin, Pos2, Rect, RichText, Rounding, Sense, Stroke,
};
use vibedrop::audio::engine::{DeviceConfig, Engine, Levels, OutputRole};
use vibedrop::edition::Edition;
use vibedrop::hotkeys::Hotkeys;
use vibedrop::lyrics::{fetch_lyrics, search_by_lyrics, LrcLib, LyricMatch, Lyrics, LyricsCache};
use vibedrop::music::download::{DownloadEvent, DownloadJob, DownloadQueue, DownloadResult};
use vibedrop::music::player::{MusicPlayer, PlaybackState, RepeatMode};
use vibedrop::music::spotify;
use vibedrop::music::tools::Tools;
use vibedrop::music::{
    MusicAlbum, MusicHistory, MusicHistoryEntry, MusicLibrary, MusicTrack, PlaylistLibrary, SearchMode, TrackStatus,
};
use vibedrop::paths::AppPaths;
use vibedrop::settings::Settings;
use vibedrop::theme::{self, Icon};
use vibedrop::visualizer::{VisualMode, Visualizer};

const MEDIA_PLAY_PAUSE: &str = "__media_play_pause";
const MEDIA_NEXT: &str = "__media_next";
const MEDIA_PREV: &str = "__media_prev";
const MEDIA_VOL_UP: &str = "__media_vol_up";
const MEDIA_VOL_DOWN: &str = "__media_vol_down";

#[derive(Clone, Copy, PartialEq, Eq)]
enum Nav {
    Home,
    Search,
    Library,
    Playlists,
    History,
    Queue,
    Settings,
}

impl Nav {
    fn title(self) -> &'static str {
        match self {
            Nav::Home => "Home",
            Nav::Search => "Search",
            Nav::Library => "Library",
            Nav::Playlists => "Playlists",
            Nav::History => "History",
            Nav::Queue => "Queue",
            Nav::Settings => "Settings",
        }
    }

    fn icon(self) -> Icon {
        match self {
            Nav::Home => Icon::Home,
            Nav::Search => Icon::Search,
            Nav::Library => Icon::Library,
            Nav::Playlists => Icon::Music,
            Nav::History => Icon::History,
            Nav::Queue => Icon::Queue,
            Nav::Settings => Icon::Settings,
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum LibTab {
    Favorites,
    RecentlyAdded,
    Albums,
    Artists,
}

impl LibTab {
    fn label(self) -> &'static str {
        match self {
            LibTab::Favorites => "Favorites",
            LibTab::RecentlyAdded => "Recently added",
            LibTab::Albums => "Albums",
            LibTab::Artists => "Artists",
        }
    }
}

enum MiniAction {
    Toggle,
    Next,
    Prev,
    Volume(f32),
    VolUp,
    VolDown,
    Repeat,
    Seek(f32),
    CloseMini,
}

/// One row in a track list.
#[derive(Clone)]
struct TrackRow {
    id: String,
    title: String,
    artist: String,
    meta: String,
    cover: Option<String>,
    playing: bool,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum TileKind {
    Track,
    Album,
    Playlist,
}

struct Tile {
    key: String,
    title: String,
    subtitle: String,
    cover: Option<String>,
    playing: bool,
}

struct MusicApp {
    paths: AppPaths,
    settings: Settings,
    music: MusicLibrary,
    playlists: PlaylistLibrary,
    history: MusicHistory,
    engine: Arc<Engine>,
    player: MusicPlayer,
    downloads: DownloadQueue,
    hotkeys: Option<Hotkeys>,
    lyrics_provider: LrcLib,
    visualizer: Visualizer,
    // UI state
    nav: Nav,
    lib_tab: LibTab,
    query: String,
    search_mode: SearchMode,
    lyric_results: Vec<LyricMatch>,
    show_lyrics: bool,
    current_lyrics: Option<Lyrics>,
    mini_player: bool,
    always_on_top: bool,
    mini_actions: Arc<Mutex<Vec<MiniAction>>>,
    status: String,
    selected_playlist: Option<String>,
    selected_album: Option<String>,
    playlist_name: String,
    import_buf: String,
    dirty: bool,
    cover_tx: std::sync::mpsc::Sender<Vec<(String, String)>>,
    cover_rx: std::sync::mpsc::Receiver<Vec<(String, String)>>,
}

fn lock<T>(m: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|p| p.into_inner())
}

impl MusicApp {
    fn new(_cc: &eframe::CreationContext<'_>, paths: AppPaths, settings: Settings, music: MusicLibrary) -> Self {
        let levels = Levels {
            master: settings.master_volume,
            main: settings.main_volume,
            mic: settings.mic_volume,
            mic_muted: settings.mic_muted,
            voice: settings.voice_volume,
        }
        .sanitized();
        let engine = Arc::new(Engine::start(
            DeviceConfig {
                main: settings.main_output.clone(),
                secondary: None,
                secondary_enabled: false,
                voice: None,
                voice_enabled: false,
            },
            levels,
        ));
        let tools = Tools::discover(&settings.music);
        let downloads = DownloadQueue::start(paths.music_dir.clone(), tools);
        let playlists = PlaylistLibrary::load(&paths.playlists_file)
            .map(|(p, _)| p)
            .unwrap_or_default();
        let history = MusicHistory::load(&paths.music_history_file)
            .map(|(h, _)| h)
            .unwrap_or_default();

        // Cache remote artwork once in the background so covers work offline and do not depend
        // on the UI image loader reaching the CDN.
        let (cover_tx, cover_rx) = std::sync::mpsc::channel();
        {
            let snapshot = music.clone();
            let dir = paths.covers_dir.clone();
            let tx = cover_tx.clone();
            std::thread::spawn(move || {
                let updates = vibedrop::music::covers::ensure_local_covers(&snapshot, &dir);
                if !updates.is_empty() {
                    let _ = tx.send(updates);
                }
            });
        }

        let mut app = MusicApp {
            paths,
            settings,
            music,
            playlists,
            history,
            engine: engine.clone(),
            player: MusicPlayer::default(),
            downloads,
            hotkeys: None,
            lyrics_provider: LrcLib::new(),
            visualizer: Visualizer::new(None),
            nav: Nav::Home,
            lib_tab: LibTab::Favorites,
            query: String::new(),
            search_mode: SearchMode::Title,
            lyric_results: Vec::new(),
            show_lyrics: false,
            current_lyrics: None,
            mini_player: false,
            always_on_top: true,
            mini_actions: Arc::new(Mutex::new(Vec::new())),
            status: String::new(),
            selected_playlist: None,
            selected_album: None,
            playlist_name: String::new(),
            import_buf: String::new(),
            dirty: false,
            cover_tx,
            cover_rx,
        };

        // Global media hotkeys (work while the window is in the background).
        match Hotkeys::new() {
            Ok(mut hk) => {
                let mini = app.mini_actions.clone();
                hk.start_listener(move |id| {
                    let action = match id {
                        MEDIA_PLAY_PAUSE => MiniAction::Toggle,
                        MEDIA_NEXT => MiniAction::Next,
                        MEDIA_PREV => MiniAction::Prev,
                        MEDIA_VOL_UP => MiniAction::VolUp,
                        MEDIA_VOL_DOWN => MiniAction::VolDown,
                        _ => return,
                    };
                    lock(&mini).push(action);
                });
                app.register_media_hotkeys(&mut hk);
                app.hotkeys = Some(hk);
            }
            Err(e) => app.status = format!("Global media hotkeys unavailable: {e}"),
        }

        app.visualizer.set_tap(app.engine.tap(OutputRole::Main));
        app
    }

    fn register_media_hotkeys(&self, hk: &mut Hotkeys) {
        let _ = hk.register(MEDIA_PLAY_PAUSE, "Ctrl+Alt+Space");
        let _ = hk.register(MEDIA_NEXT, "Ctrl+Alt+Right");
        let _ = hk.register(MEDIA_PREV, "Ctrl+Alt+Left");
        let _ = hk.register(MEDIA_VOL_UP, "Ctrl+Alt+Up");
        let _ = hk.register(MEDIA_VOL_DOWN, "Ctrl+Alt+Down");
    }

    fn toggle(&mut self) {
        if let Err(e) = self.player.toggle(&self.music, &self.engine, &self.settings) {
            self.status = e;
        }
    }

    fn next(&mut self) {
        if let Err(e) = self.player.next(&self.music, &self.engine, &self.settings) {
            self.status = e;
        }
        self.after_track_change();
    }

    fn prev(&mut self) {
        if let Err(e) = self.player.previous(&self.music, &self.engine, &self.settings) {
            self.status = e;
        }
        self.after_track_change();
    }

    fn vol_up(&mut self) {
        self.settings.music.volume = (self.settings.music.volume + 0.05).clamp(0.0, 1.0);
        self.dirty = true;
    }

    fn vol_down(&mut self) {
        self.settings.music.volume = (self.settings.music.volume - 0.05).clamp(0.0, 1.0);
        self.dirty = true;
    }

    fn after_track_change(&mut self) {
        if let Some(track) = self.player.current_track(&self.music).cloned() {
            self.history.record(MusicHistoryEntry {
                track_id: track.id.clone(),
                title: track.title.clone(),
                artist: track.artist.clone(),
                album: track.album.clone(),
                at: vibedrop::fsutil::unix_now(),
                source: track.source.clone(),
                path: track.path.clone(),
                cover_url: self.music.album_of_track(&track.id).and_then(|a| a.cover()),
            });
            self.history.save(&self.paths.music_history_file).ok();
            self.load_lyrics_for(&track);
        }
    }

    fn load_lyrics_for(&mut self, track: &MusicTrack) {
        let provider = self.lyrics_provider.clone_for_call();
        let artist = track.artist.clone();
        let title = track.title.clone();
        let album = track.album.clone();
        let dur = if track.duration_secs > 0.0 {
            Some(track.duration_secs as u64)
        } else {
            None
        };
        let path = track.path.clone();
        let cache = LyricsCache::new(self.paths.lyrics_cache_dir.clone());
        let providers: Vec<&dyn vibedrop::lyrics::LyricsProvider> = vec![&provider];
        self.current_lyrics = fetch_lyrics(&artist, &title, &album, dur, path.as_deref(), Some(&cache), &providers);
    }

    fn search_lyrics(&mut self) {
        let provider = self.lyrics_provider.clone_for_call();
        let providers: Vec<&dyn vibedrop::lyrics::LyricsProvider> = vec![&provider];
        let query = self.query.trim().to_string();
        if query.is_empty() {
            self.status = "Type a line you remember first.".to_string();
            return;
        }
        self.lyric_results = search_by_lyrics(&query, &providers);
        if self.lyric_results.is_empty() {
            self.status = "No lyric matches found (or the provider is unreachable).".to_string();
        }
    }

    fn import_spotify(&mut self) {
        let link = match spotify::parse_link(&self.import_buf) {
            Ok(l) => l,
            Err(e) => {
                self.status = format!("Spotify link: {e}");
                return;
            }
        };
        let creds = spotify::resolve_credentials(
            &self.settings.music.spotify_client_id,
            &self.settings.music.spotify_client_secret,
        );
        match spotify::fetch(&link, creds.as_ref()) {
            Ok(entity) => {
                let album_id = uuid::Uuid::new_v4().to_string();
                let mut tracks = Vec::new();
                for t in entity.tracks {
                    tracks.push(MusicTrack::new(
                        t.title,
                        t.artist,
                        entity.title.clone(),
                        t.duration_secs,
                        t.spotify_id.clone(),
                    ));
                }
                let album = MusicAlbum {
                    id: album_id.clone(),
                    spotify_id: None,
                    title: entity.title.clone(),
                    artist: entity.artist.clone(),
                    cover_url: entity.cover_url.clone(),
                    source_url: link.canonical_url(),
                    added_at: vibedrop::fsutil::unix_now(),
                    tracks,
                };
                for track in &album.tracks {
                    let job = DownloadJob::from_track(track, self.paths.music_dir.join(format!("{}.mp3", track.id)));
                    self.downloads.enqueue(job);
                }
                self.music.add_album(album.clone());
                self.fetch_album_cover(album);
                self.dirty = true;
                self.status = format!("Imported '{}' (downloading...)", entity.title);
                self.import_buf.clear();
            }
            Err(e) => self.status = format!("Spotify fetch failed: {e}"),
        }
    }

    /// Apply `(album_id, file:// uri)` results from the background cover cache thread.
    fn apply_cover_updates(&mut self) {
        while let Ok(updates) = self.cover_rx.try_recv() {
            for (album_id, uri) in updates {
                if let Some(album) = self.music.get_mut(&album_id) {
                    if album.cover_url.as_deref() != Some(uri.as_str()) {
                        album.cover_url = Some(uri);
                        self.dirty = true;
                    }
                }
            }
        }
    }

    /// Cache one freshly imported album's remote cover in the background.
    fn fetch_album_cover(&self, album: MusicAlbum) {
        let tx = self.cover_tx.clone();
        let dir = self.paths.covers_dir.clone();
        std::thread::spawn(move || {
            if let Some(uri) = vibedrop::music::covers::ensure_local_cover(&album, &dir) {
                let _ = tx.send(vec![(album.id, uri)]);
            }
        });
    }

    fn poll_downloads(&mut self) {
        for ev in self.downloads.poll() {
            if let DownloadEvent::Finished { track_id, result } = ev {
                match result {
                    DownloadResult::Ready(dl) => {
                        self.music.set_ready(
                            &track_id,
                            dl.path,
                            Some(dl.source),
                            Some(dl.source_url),
                            dl.duration_secs,
                        );
                        self.music.set_status(&track_id, TrackStatus::Ready, None);
                    }
                    DownloadResult::Failed(message) => {
                        self.music
                            .set_status(&track_id, TrackStatus::Failed, Some(message.clone()));
                    }
                    DownloadResult::Cancelled => {}
                }
                self.dirty = true;
            }
        }
    }

    fn persist(&mut self) {
        if self.dirty {
            self.music.save(&self.paths.music_file).ok();
            self.playlists.save(&self.paths.playlists_file).ok();
            self.settings.save(&self.paths.settings_file).ok();
            self.dirty = false;
        }
    }

    // ---- Small data helpers -----------------------------------------------------------------

    fn cover_for(&self, track_id: &str) -> Option<String> {
        self.music.album_of_track(track_id).and_then(|a| a.cover())
    }

    fn playing_id(&self) -> Option<String> {
        self.player.current_track(&self.music).map(|t| t.id.clone())
    }

    fn row_for(&self, track_id: &str, playing: Option<&str>, meta: Option<String>) -> Option<TrackRow> {
        let track = self.music.track(track_id)?;
        Some(TrackRow {
            id: track.id.clone(),
            title: display_title(track),
            artist: display_artist(track),
            meta: meta.unwrap_or_else(|| fmt_time(track.duration_secs)),
            cover: self.cover_for(track_id),
            playing: playing == Some(track_id),
        })
    }

    fn rows_for_ids(&self, ids: &[String]) -> Vec<TrackRow> {
        let playing = self.playing_id();
        ids.iter()
            .filter_map(|id| self.row_for(id, playing.as_deref(), None))
            .collect()
    }

    fn favorite_rows(&self) -> Vec<TrackRow> {
        let playing = self.playing_id();
        let ids = self.settings.music.favorites.clone();
        ids.iter()
            .filter_map(|id| self.row_for(id, playing.as_deref(), None))
            .collect()
    }

    fn recent_rows(&self, limit: usize) -> Vec<TrackRow> {
        let playing = self.playing_id();
        self.history
            .recently_played(limit)
            .iter()
            .filter_map(|entry| {
                self.row_for(
                    &entry.track_id,
                    playing.as_deref(),
                    Some(MusicHistory::format_time(entry.at)),
                )
            })
            .collect()
    }

    fn recommendation_rows(&self, limit: usize) -> Vec<TrackRow> {
        let playing = self.playing_id();
        let recent: std::collections::HashSet<String> = self
            .history
            .recently_played(50)
            .iter()
            .map(|e| e.track_id.clone())
            .collect();
        let artists: std::collections::HashSet<String> = self
            .history
            .recently_played(50)
            .iter()
            .map(|e| e.artist.to_lowercase())
            .filter(|a| !a.is_empty())
            .collect();
        let mut out: Vec<TrackRow> = Vec::new();
        for album in &self.music.albums {
            for track in &album.tracks {
                if recent.contains(&track.id) {
                    continue;
                }
                if !artists.is_empty() && !artists.contains(&track.artist.to_lowercase()) {
                    continue;
                }
                if let Some(row) = self.row_for(&track.id, playing.as_deref(), None) {
                    out.push(row);
                }
                if out.len() >= limit {
                    return out;
                }
            }
        }
        if out.is_empty() {
            for album in &self.music.albums {
                for track in &album.tracks {
                    if recent.contains(&track.id) {
                        continue;
                    }
                    if let Some(row) = self.row_for(&track.id, playing.as_deref(), None) {
                        out.push(row);
                    }
                    if out.len() >= limit {
                        return out;
                    }
                }
            }
        }
        out
    }

    fn all_tracks(&self) -> Vec<(String, MusicTrack, String)> {
        let mut out = Vec::new();
        for album in &self.music.albums {
            for t in &album.tracks {
                out.push((album.id.clone(), t.clone(), album.title.clone()));
            }
        }
        out
    }

    fn new_in_library(&self, limit: usize) -> Vec<(String, String, String, usize)> {
        let mut albums: Vec<&MusicAlbum> = self.music.albums.iter().collect();
        albums.sort_by_key(|a| std::cmp::Reverse(a.added_at));
        albums
            .into_iter()
            .take(limit)
            .map(|a| (a.id.clone(), a.title.clone(), display_album_artist(a), a.tracks.len()))
            .collect()
    }

    fn toggle_favorite(&mut self, track_id: &str) {
        let favorites = &mut self.settings.music.favorites;
        if let Some(pos) = favorites.iter().position(|id| id == track_id) {
            favorites.remove(pos);
        } else {
            favorites.push(track_id.to_string());
        }
        self.dirty = true;
    }

    fn is_favorite(&self, track_id: &str) -> bool {
        self.settings.music.favorites.iter().any(|id| id == track_id)
    }

    // ---- Playback actions -------------------------------------------------------------------

    fn play_track_id(&mut self, track_id: &str) {
        let Some(album_id) = self.music.album_of_track(track_id).map(|a| a.id.clone()) else {
            return;
        };
        let engine = self.engine.clone();
        let settings = self.settings.clone();
        match self
            .player
            .play_track(&self.music, &engine, &settings, &album_id, track_id)
        {
            Ok(()) => {
                self.after_track_change();
                self.status.clear();
            }
            Err(e) => self.status = format!("Cannot play this track: {e}"),
        }
    }

    fn play_album(&mut self, album_id: &str) {
        let engine = self.engine.clone();
        let settings = self.settings.clone();
        match self.player.play_album(&self.music, &engine, &settings, album_id, 0) {
            Ok(()) => {
                self.after_track_change();
                self.status.clear();
            }
            Err(e) => self.status = format!("Cannot play this album: {e}"),
        }
    }

    fn play_playlist(&mut self, playlist_id: &str) {
        if let Some(p) = self.playlists.get(playlist_id) {
            let ids: Vec<String> = p.track_ids.clone();
            self.player.restore_queue(ids, 0);
            if let Some(first) = self.player.queue_ids().first().cloned() {
                self.play_track_id(&first);
            }
        }
    }

    // ---- Rendering: top bar -----------------------------------------------------------------

    fn render_top_bar(&mut self, ctx: &egui::Context) {
        egui::TopBottomPanel::top("topbar")
            .exact_height(66.0)
            .frame(
                egui::Frame::none()
                    .fill(theme::c_bg())
                    .inner_margin(Margin::symmetric(24.0, 14.0)),
            )
            .show(ctx, |ui| {
                ui.horizontal_centered(|ui| {
                    ui.label(
                        RichText::new(vibedrop::lang::t(&self.settings.language, self.nav.title()))
                            .size(21.0)
                            .strong()
                            .color(theme::c_text()),
                    );
                    ui.add_space(20.0);

                    let search_width = (ui.available_width() - 250.0).clamp(200.0, 460.0);
                    theme::inset().show(ui, |ui| {
                        ui.horizontal(|ui| {
                            let (icon_rect, _) = ui.allocate_exact_size(vec2(16.0, 16.0), Sense::hover());
                            theme::paint_icon(
                                ui.painter(),
                                Icon::Search,
                                icon_rect.center(),
                                15.0,
                                theme::c_text_faint(),
                            );
                            ui.add_space(2.0);
                            let resp = ui.add(
                                egui::TextEdit::singleline(&mut self.query)
                                    .frame(false)
                                    .hint_text(vibedrop::lang::t(&self.settings.language, "Songs, artists, albums..."))
                                    .desired_width((search_width - 44.0).max(120.0)),
                            );
                            if resp.changed() && !self.query.trim().is_empty() {
                                self.nav = Nav::Search;
                            }
                        });
                    });

                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if theme::icon_button(ui, Icon::Settings, 19.0, self.nav == Nav::Settings).clicked() {
                            self.nav = Nav::Settings;
                        }
                        ui.add_space(2.0);
                        ui.toggle_value(
                            &mut self.show_lyrics,
                            vibedrop::lang::t(&self.settings.language, "Lyrics"),
                        );
                        ui.add_space(2.0);
                        ui.toggle_value(
                            &mut self.mini_player,
                            vibedrop::lang::t(&self.settings.language, "Mini player"),
                        );
                    });
                });
            });
    }

    // ---- Rendering: sidebar -----------------------------------------------------------------

    fn render_sidebar(&mut self, ctx: &egui::Context) {
        egui::SidePanel::left("nav")
            .exact_width(244.0)
            .resizable(false)
            .frame(
                egui::Frame::none()
                    .fill(theme::c_sidebar())
                    .inner_margin(Margin::symmetric(12.0, 16.0)),
            )
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    let (rect, _) = ui.allocate_exact_size(vec2(34.0, 34.0), Sense::hover());
                    theme::brand_mark(ui.painter(), rect);
                    ui.add_space(4.0);
                    ui.vertical(|ui| {
                        ui.spacing_mut().item_spacing.y = 0.0;
                        ui.label(RichText::new("VibeDrop").size(18.0).strong().color(theme::c_text()));
                        ui.label(RichText::new("MUSIC").size(9.5).strong().color(theme::c_accent()));
                    });
                });
                ui.add_space(18.0);

                for nav in [
                    Nav::Home,
                    Nav::Search,
                    Nav::Library,
                    Nav::Playlists,
                    Nav::History,
                    Nav::Queue,
                ] {
                    if theme::nav_item(
                        ui,
                        nav.icon(),
                        vibedrop::lang::t(&self.settings.language, nav.title()),
                        self.nav == nav,
                        true,
                    )
                    .clicked()
                    {
                        self.nav = nav;
                    }
                }

                ui.add_space(18.0);
                ui.label(
                    RichText::new(vibedrop::lang::t(&self.settings.language, "YOUR PLAYLISTS"))
                        .size(10.0)
                        .strong()
                        .color(theme::c_text_faint()),
                );
                ui.add_space(4.0);

                let playlists: Vec<(String, String, usize)> = self
                    .playlists
                    .playlists
                    .iter()
                    .map(|p| (p.id.clone(), p.name.clone(), p.track_ids.len()))
                    .collect();
                egui::ScrollArea::vertical()
                    .id_salt("sidebar_playlists")
                    .max_height(210.0)
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        for (id, name, count) in &playlists {
                            let selected = self.selected_playlist.as_deref() == Some(id.as_str());
                            let text = format!("{}  ({})", truncate(name, 20), count);
                            if ui.selectable_label(selected, text).clicked() {
                                self.selected_playlist = Some(id.clone());
                                self.nav = Nav::Playlists;
                            }
                        }
                        if playlists.is_empty() {
                            ui.label(
                                RichText::new(vibedrop::lang::t(&self.settings.language, "No playlists yet"))
                                    .size(11.5)
                                    .color(theme::c_text_faint()),
                            );
                        }
                    });

                if theme::secondary_button(ui, vibedrop::lang::t(&self.settings.language, "+  New playlist")).clicked()
                {
                    let id = self.playlists.create("New playlist", vibedrop::fsutil::unix_now());
                    self.selected_playlist = Some(id);
                    self.nav = Nav::Playlists;
                    self.dirty = true;
                }

                ui.with_layout(Layout::bottom_up(Align::Min), |ui| {
                    if theme::nav_item(
                        ui,
                        Icon::Settings,
                        vibedrop::lang::t(&self.settings.language, "Settings"),
                        self.nav == Nav::Settings,
                        true,
                    )
                    .clicked()
                    {
                        self.nav = Nav::Settings;
                    }
                    ui.add_space(6.0);
                    let frame = self.visualizer.frame();
                    render_spectrum(ui, &frame.spectrum, 46.0);
                    ui.add_space(2.0);
                    ui.label(
                        RichText::new(vibedrop::lang::t(&self.settings.language, "LIVE AUDIO"))
                            .size(9.5)
                            .strong()
                            .color(theme::c_text_faint()),
                    );
                    ui.add_space(4.0);
                });
            });
    }

    // ---- Rendering: player bar --------------------------------------------------------------

    fn render_player_bar(&mut self, ctx: &egui::Context) {
        let playing = matches!(self.player.state(), PlaybackState::Playing);
        let current = self.player.current_track(&self.music).cloned();
        let cover = current.as_ref().and_then(|t| self.cover_for(&t.id));
        let favorite = current.as_ref().is_some_and(|t| self.is_favorite(&t.id));

        egui::TopBottomPanel::bottom("player")
            .exact_height(96.0)
            .frame(
                egui::Frame::none()
                    .fill(theme::c_sidebar())
                    .stroke(Stroke::new(1.0_f32, theme::c_border()))
                    .inner_margin(Margin::symmetric(16.0, 12.0)),
            )
            .show(ctx, |ui| {
                let total = ui.available_width();
                let left_w = 280.0_f32.min(total * 0.30);
                let right_w = 220.0_f32.min(total * 0.24);
                let center_w = (total - left_w - right_w).max(260.0);

                ui.horizontal(|ui| {
                    ui.allocate_ui_with_layout(vec2(left_w, 70.0), Layout::left_to_right(Align::Center), |ui| {
                        theme::cover(ui, cover.as_deref(), 54.0);
                        ui.add_space(10.0);
                        ui.vertical(|ui| {
                            ui.spacing_mut().item_spacing.y = 2.0;
                            if let Some(track) = &current {
                                ui.label(
                                    RichText::new(truncate(&display_title(track), 26))
                                        .size(13.5)
                                        .strong()
                                        .color(theme::c_text()),
                                );
                                ui.label(
                                    RichText::new(truncate(&display_artist(track), 30))
                                        .size(11.5)
                                        .color(theme::c_text_dim()),
                                );
                            } else {
                                ui.label(
                                    RichText::new(vibedrop::lang::t(&self.settings.language, "Nothing playing"))
                                        .size(13.0)
                                        .color(theme::c_text_dim()),
                                );
                                ui.label(
                                    RichText::new(vibedrop::lang::t(&self.settings.language, "Pick a track"))
                                        .size(11.0)
                                        .color(theme::c_text_faint()),
                                );
                            }
                        });
                        if let Some(track) = &current {
                            let track_id = track.id.clone();
                            if theme::icon_button(
                                ui,
                                if favorite { Icon::Star } else { Icon::StarOutline },
                                15.0,
                                favorite,
                            )
                            .on_hover_text(vibedrop::lang::t(&self.settings.language, "Favorite"))
                            .clicked()
                            {
                                self.toggle_favorite(&track_id);
                            }
                        }
                    });

                    ui.allocate_ui_with_layout(vec2(center_w, 70.0), Layout::top_down(Align::Center), |ui| {
                        let controls_w = 258.0;
                        ui.allocate_ui_with_layout(vec2(center_w, 34.0), Layout::left_to_right(Align::Center), |ui| {
                            ui.add_space(((center_w - controls_w) * 0.5).max(0.0));
                            if theme::icon_button(ui, Icon::Shuffle, 15.0, self.player.shuffle())
                                .on_hover_text(vibedrop::lang::t(&self.settings.language, "Shuffle"))
                                .clicked()
                            {
                                self.player.toggle_shuffle();
                            }
                            if theme::icon_button(ui, Icon::Previous, 17.0, false)
                                .on_hover_text(vibedrop::lang::t(&self.settings.language, "Previous"))
                                .clicked()
                            {
                                self.prev();
                            }
                            if theme::round_button(ui, if playing { Icon::Pause } else { Icon::Play }, 38.0, true, true)
                                .clicked()
                            {
                                self.toggle();
                            }
                            if theme::icon_button(ui, Icon::Next, 17.0, false)
                                .on_hover_text(vibedrop::lang::t(&self.settings.language, "Next"))
                                .clicked()
                            {
                                self.next();
                            }
                            let repeat_icon = match self.player.repeat() {
                                RepeatMode::One => Icon::RepeatOne,
                                _ => Icon::Repeat,
                            };
                            if theme::icon_button(
                                ui,
                                repeat_icon,
                                15.0,
                                !matches!(self.player.repeat(), RepeatMode::Off),
                            )
                            .on_hover_text(vibedrop::lang::t(&self.settings.language, "Repeat"))
                            .clicked()
                            {
                                self.player.cycle_repeat();
                            }
                        });

                        let (pos, duration) = self.player.time();
                        let mut frac = if duration > 0.0 { (pos / duration) as f32 } else { 0.0 };
                        ui.horizontal(|ui| {
                            ui.label(RichText::new(fmt_time(pos)).size(10.5).color(theme::c_text_faint()));
                            ui.spacing_mut().slider_width = (center_w - 108.0).max(120.0);
                            if ui
                                .add(egui::Slider::new(&mut frac, 0.0..=1.0).show_value(false))
                                .changed()
                            {
                                self.player.seek_frac(&self.engine, frac);
                            }
                            ui.label(
                                RichText::new(fmt_time(duration))
                                    .size(10.5)
                                    .color(theme::c_text_faint()),
                            );
                        });
                    });

                    ui.allocate_ui_with_layout(vec2(right_w, 70.0), Layout::right_to_left(Align::Center), |ui| {
                        ui.scope(|ui| {
                            ui.spacing_mut().slider_width = 84.0;
                            let mut volume = self.settings.music.volume;
                            if theme::volume_slider(ui, &mut volume, true).changed() {
                                self.settings.music.volume = volume;
                                self.dirty = true;
                            }
                        });
                        theme::paint_icon(
                            ui.painter(),
                            Icon::Volume,
                            ui.cursor().center(),
                            16.0,
                            theme::c_text_dim(),
                        );
                        ui.add_space(2.0);
                        if theme::icon_button(ui, Icon::Queue, 16.0, self.nav == Nav::Queue)
                            .on_hover_text(vibedrop::lang::t(&self.settings.language, "Queue"))
                            .clicked()
                        {
                            self.nav = Nav::Queue;
                        }
                    });
                });
            });
    }

    // ---- Rendering: lyrics panel ------------------------------------------------------------

    fn render_lyrics_panel(&mut self, ctx: &egui::Context) {
        if !self.show_lyrics {
            return;
        }
        egui::SidePanel::right("lyrics")
            .default_width(300.0)
            .min_width(240.0)
            .frame(
                egui::Frame::none()
                    .fill(theme::c_sidebar())
                    .inner_margin(Margin::symmetric(16.0, 16.0)),
            )
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    ui.label(RichText::new(vibedrop::lang::t(&self.settings.language, "Lyrics")).size(18.0).strong().color(theme::c_text()));
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if ui.small_button(vibedrop::lang::t(&self.settings.language, "Close")).clicked() {
                            self.show_lyrics = false;
                        }
                    });
                });
                if let Some(track) = self.player.current_track(&self.music).cloned() {
                    ui.label(
                        RichText::new(truncate(&display_title(&track), 34))
                            .size(12.5)
                            .color(theme::c_accent()),
                    );
                    ui.label(
                        RichText::new(truncate(&display_artist(&track), 34))
                            .size(11.0)
                            .color(theme::c_text_faint()),
                    );
                }
                ui.add_space(8.0);
                match &self.current_lyrics {
                    Some(lyrics) if !lyrics.is_empty() => {
                        let pos_ms = (self.player.time().0 * 1000.0) as u64;
                        let active = lyrics.active_line(pos_ms);
                        egui::ScrollArea::vertical()
                            .id_salt("lyrics_scroll")
                            .max_height(ui.available_height() - 190.0)
                            .auto_shrink([false, false])
                            .show(ui, |ui| {
                                for (i, line) in lyrics.lines.iter().enumerate() {
                                    let is_active = Some(i) == active;
                                    let mut text = RichText::new(&line.text)
                                        .size(if is_active { 15.0 } else { 13.0 })
                                        .color(if is_active {
                                            theme::c_accent()
                                        } else {
                                            theme::c_text_dim()
                                        });
                                    if is_active {
                                        text = text.strong();
                                    }
                                    let resp = ui.label(text);
                                    if is_active {
                                        resp.scroll_to_me(Some(Align::Center));
                                    }
                                }
                            });
                        ui.add_space(4.0);
                        ui.label(
                            RichText::new(format!(
                                "source: {:?}  ·  {}",
                                lyrics.source,
                                if lyrics.synced { "synced" } else { "plain text" }
                            ))
                            .size(10.0)
                            .color(theme::c_text_faint()),
                        );
                    }
                    _ => {
                        ui.label(RichText::new(vibedrop::lang::t(&self.settings.language, "No lyrics found.")).size(12.5).color(theme::c_text_dim()));
                        ui.label(
                            RichText::new(vibedrop::lang::t(&self.settings.language, "Vibedrop never invents lyrics; a .lrc/.txt file next to the track or LRCLIB is required."))
                                .size(10.5)
                                .color(theme::c_text_faint()),
                        );
                    }
                }

                ui.separator();
                ui.label(
                    RichText::new(vibedrop::lang::t(&self.settings.language, "FIND A SONG BY A LINE"))
                        .size(10.0)
                        .strong()
                        .color(theme::c_text_faint()),
                );
                ui.horizontal(|ui| {
                    ui.add(
                        egui::TextEdit::singleline(&mut self.query)
                            .hint_text(vibedrop::lang::t(&self.settings.language, "a line you remember..."))
                            .desired_width((ui.available_width() - 78.0).max(100.0)),
                    );
                    if ui.small_button(vibedrop::lang::t(&self.settings.language, "Search")).clicked() {
                        self.search_lyrics();
                    }
                });
                let mut add_pick: Option<LyricMatch> = None;
                for m in &self.lyric_results {
                    theme::frame_card().show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        ui.label(RichText::new(truncate(&m.title, 30)).strong().color(theme::c_text()));
                        ui.label(RichText::new(truncate(&m.artist, 30)).size(11.0).color(theme::c_text_dim()));
                        if !m.snippet.is_empty() {
                            ui.label(
                                RichText::new(truncate(&m.snippet, 54))
                                    .size(10.5)
                                    .italics()
                                    .color(theme::c_text_faint()),
                            );
                        }
                        if ui.small_button(vibedrop::lang::t(&self.settings.language, "Add to playlist")).clicked() {
                            add_pick = Some(m.clone());
                        }
                    });
                }
                if !self.lyric_results.is_empty() {
                    ui.label(
                        RichText::new(vibedrop::lang::t(&self.settings.language, "Potential matches — not guaranteed correct."))
                            .size(9.5)
                            .color(theme::c_text_faint()),
                    );
                }
                if let Some(m) = add_pick {
                    self.add_lyric_match_to_playlist(&m);
                }
            });
    }

    /// Add a lyric-search match to a playlist. A track that is already in the library is added
    /// directly; otherwise the match's source is used to queue a download, and the new track is
    /// added to the playlist right away (it becomes playable once the download finishes).
    fn add_lyric_match_to_playlist(&mut self, m: &LyricMatch) {
        let norm = |s: &str| {
            s.chars()
                .filter(|c| c.is_alphanumeric())
                .flat_map(|c| c.to_lowercase())
                .collect::<String>()
        };
        let q_title = norm(&m.title);
        let q_artist = norm(&m.artist);
        let found = self
            .all_tracks()
            .into_iter()
            .find(|(_, t, _)| norm(&t.title) == q_title && (q_artist.is_empty() || norm(&t.artist) == q_artist));
        let now = vibedrop::fsutil::unix_now();
        if let Some((_, track, _)) = found {
            let pid = self
                .selected_playlist
                .clone()
                .unwrap_or_else(|| self.playlists.create("From lyric search", now));
            self.playlists.add_track(&pid, &track.id, now);
            self.selected_playlist = Some(pid);
            self.dirty = true;
            self.status = format!("Added '{}' to a playlist", track.title);
            return;
        }
        let album_title = if m.album.trim().is_empty() {
            m.title.clone()
        } else {
            m.album.clone()
        };
        let track = MusicTrack::new(
            m.title.clone(),
            m.artist.clone(),
            album_title.clone(),
            m.duration_secs.unwrap_or(0) as f64,
            None,
        );
        let album = MusicAlbum {
            id: uuid::Uuid::new_v4().to_string(),
            spotify_id: None,
            title: album_title.clone(),
            artist: m.artist.clone(),
            cover_url: m.cover_url.clone(),
            // Lyric search providers such as LRCLIB return metadata without a source URL.
            // The downloader searches SoundCloud (then YouTube) by artist and title, so a
            // direct URL is optional here.
            source_url: m.source_url.clone().unwrap_or_default(),
            added_at: now,
            tracks: vec![track.clone()],
        };
        let _album_id = self.music.add_album(album);
        let pid = self.playlists.create("From lyric search", now);
        self.playlists.add_track(&pid, &track.id, now);
        self.selected_playlist = Some(pid);
        let dest = self.paths.music_dir.join(format!("{}.mp3", track.id));
        self.downloads
            .enqueue(vibedrop::music::download::DownloadJob::from_track(&track, dest));
        self.dirty = true;
        self.status = format!("Added '{}' to a playlist — searching SoundCloud…", track.title);
    }

    // ---- Rendering: mini player + music island ----------------------------------------------

    fn render_mini_player(&mut self, ctx: &egui::Context) {
        if !self.mini_player {
            return;
        }
        let current = self.player.current_track(&self.music).cloned();
        let playing = matches!(self.player.state(), PlaybackState::Playing);
        let cover = current.as_ref().and_then(|t| self.cover_for(&t.id));
        let title = current
            .as_ref()
            .map(display_title)
            .unwrap_or_else(|| "Nothing playing".to_string());
        let artist = current.as_ref().map(display_artist).unwrap_or_default();
        let actions = self.mini_actions.clone();
        let volume = self.settings.music.volume;
        let always_on_top = self.always_on_top;

        ctx.show_viewport_immediate(
            egui::ViewportId::from_hash_of("vibedrop_mini_player"),
            theme::overlay_viewport("Vibedrop Mini Player", 340.0, 152.0, None, always_on_top),
            move |ctx, _class| {
                if ctx.input(|i| i.viewport().close_requested()) {
                    lock(&actions).push(MiniAction::CloseMini);
                }
                egui::CentralPanel::default()
                    .frame(
                        egui::Frame::none()
                            .fill(theme::c_bg())
                            .inner_margin(Margin::symmetric(12.0, 10.0)),
                    )
                    .show(ctx, |ui| {
                        ui.horizontal(|ui| {
                            theme::cover(ui, cover.as_deref(), 68.0);
                            ui.add_space(6.0);
                            ui.vertical(|ui| {
                                ui.label(
                                    RichText::new(truncate(&title, 26))
                                        .size(14.0)
                                        .strong()
                                        .color(theme::c_text()),
                                );
                                ui.label(
                                    RichText::new(truncate(&artist, 28))
                                        .size(11.5)
                                        .color(theme::c_text_dim()),
                                );
                                ui.horizontal(|ui| {
                                    if theme::icon_button(ui, Icon::Previous, 15.0, false).clicked() {
                                        lock(&actions).push(MiniAction::Prev);
                                    }
                                    if theme::round_button(
                                        ui,
                                        if playing { Icon::Pause } else { Icon::Play },
                                        30.0,
                                        true,
                                        true,
                                    )
                                    .clicked()
                                    {
                                        lock(&actions).push(MiniAction::Toggle);
                                    }
                                    if theme::icon_button(ui, Icon::Next, 15.0, false).clicked() {
                                        lock(&actions).push(MiniAction::Next);
                                    }
                                });
                            });
                            ui.with_layout(Layout::right_to_left(Align::Min), |ui| {
                                if ui.small_button("Close").clicked() {
                                    lock(&actions).push(MiniAction::CloseMini);
                                }
                            });
                        });
                        ui.add_space(4.0);
                        ui.scope(|ui| {
                            ui.spacing_mut().slider_width = 260.0;
                            let mut volume = volume;
                            if theme::volume_slider(ui, &mut volume, true).changed() {
                                lock(&actions).push(MiniAction::Volume(volume));
                            }
                        });
                    });
            },
        );
    }

    /// Music Island: iPhone-Dynamic-Island-style overlay at the top centre of the screen.
    /// A small pill that expands on hover into a real now-playing card with transport controls.
    fn render_music_island(&mut self, ctx: &egui::Context) {
        if !self.settings.music_island_enabled {
            return;
        }
        let Some(current) = self.player.current_track(&self.music).cloned() else {
            return;
        };
        let playing = matches!(self.player.state(), PlaybackState::Playing);
        let cover = self.cover_for(&current.id);
        let title = display_title(&current);
        let artist = display_artist(&current);
        let (position, duration) = self.player.time();
        let actions = self.mini_actions.clone();
        let repeat = self.player.repeat();
        let shuffle = self.player.shuffle();
        let position_hint = theme::top_center_position(ctx, 404.0);

        ctx.show_viewport_immediate(
            egui::ViewportId::from_hash_of("vibedrop_music_island"),
            theme::overlay_viewport("Vibedrop Music Island", 404.0, 122.0, position_hint, true),
            move |ctx, _class| {
                egui::CentralPanel::default()
                    .frame(egui::Frame::none())
                    .show(ctx, |ui| {
                        let rect = ui.max_rect();
                        let expansion_id = egui::Id::new("vibedrop_music_island_expanded");
                        let was_expanded = ctx.data(|data| data.get_temp::<bool>(expansion_id).unwrap_or(false));
                        let pointer = ctx.input(|input| input.pointer.hover_pos());
                        let hit_size = if was_expanded {
                            vec2(390.0, 120.0)
                        } else {
                            vec2(180.0, 38.0)
                        };
                        let hit_rect = Rect::from_center_size(
                            Pos2::new(rect.center().x, rect.top() + if was_expanded { 64.0 } else { 19.0 }),
                            hit_size,
                        );
                        let hovered = pointer.is_some_and(|position| hit_rect.contains(position));
                        ctx.data_mut(|data| data.insert_temp(expansion_id, hovered));
                        let pill_h = if hovered { 112.0 } else { 30.0 };
                        let pill_w = if hovered { 380.0 } else { 168.0 };
                        let pill = Rect::from_center_size(
                            Pos2::new(rect.center().x, rect.top() + pill_h * 0.5 + 4.0),
                            vec2(pill_w, pill_h),
                        );
                        let rounding = Rounding::same(if hovered { 26.0 } else { 15.0 });
                        // Draw only the pill. The viewport itself is fully transparent so it
                        // cannot leave a dark square behind the notch.
                        ui.painter().rect_filled(
                            pill.expand(if hovered { 3.0 } else { 1.0 }),
                            rounding,
                            Color32::from_black_alpha(if hovered { 42 } else { 36 }),
                        );
                        ui.painter()
                            .rect_filled(pill, rounding, Color32::from_rgb(0x0C, 0x0C, 0x10));
                        ui.painter().rect_stroke(
                            pill,
                            rounding,
                            Stroke::new(1.0_f32, Color32::from_rgb(0x3A, 0x3A, 0x44)),
                        );

                        ui.allocate_new_ui(
                            egui::UiBuilder::new().max_rect(if hovered { pill.shrink2(vec2(12.0, 7.0)) } else { pill }),
                            |ui| {
                                if !hovered {
                                    // Collapsed notch: empty pill, no background, no caption.
                                    return;
                                }
                                ui.horizontal(|ui| {
                                    theme::cover(ui, cover.as_deref(), 54.0);
                                    ui.add_space(6.0);
                                    ui.vertical(|ui| {
                                        ui.spacing_mut().item_spacing.y = 0.0;
                                        ui.label(
                                            RichText::new(truncate(&title, 24))
                                                .size(14.0)
                                                .strong()
                                                .color(Color32::WHITE),
                                        );
                                        ui.label(
                                            RichText::new(truncate(&artist, 26))
                                                .size(10.5)
                                                .color(Color32::from_rgb(0xA8, 0xA8, 0xB4)),
                                        );
                                    });
                                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                        if theme::icon_button(ui, Icon::Next, 15.0, false).clicked() {
                                            lock(&actions).push(MiniAction::Next);
                                        }
                                        if theme::round_button(
                                            ui,
                                            if playing { Icon::Pause } else { Icon::Play },
                                            32.0,
                                            true,
                                            true,
                                        )
                                        .clicked()
                                        {
                                            lock(&actions).push(MiniAction::Toggle);
                                        }
                                        if theme::icon_button(ui, Icon::Previous, 15.0, false).clicked() {
                                            lock(&actions).push(MiniAction::Prev);
                                        }
                                        let repeat_icon = match repeat {
                                            RepeatMode::One => Icon::RepeatOne,
                                            _ => Icon::Repeat,
                                        };
                                        if theme::icon_button(ui, repeat_icon, 14.0, !matches!(repeat, RepeatMode::Off))
                                            .on_hover_text(if shuffle { "Shuffle on" } else { "Shuffle off" })
                                            .clicked()
                                        {
                                            lock(&actions).push(MiniAction::Repeat);
                                        }
                                    });
                                });
                                ui.add_space(2.0);
                                let mut frac = if duration > 0.0 {
                                    (position / duration) as f32
                                } else {
                                    0.0
                                };
                                ui.scope(|ui| {
                                    ui.spacing_mut().slider_width = 330.0;
                                    if ui
                                        .add(egui::Slider::new(&mut frac, 0.0..=1.0).show_value(false))
                                        .changed()
                                    {
                                        lock(&actions).push(MiniAction::Seek(frac));
                                    }
                                });
                                ui.horizontal(|ui| {
                                    ui.label(
                                        RichText::new(fmt_time(position))
                                            .size(9.5)
                                            .color(Color32::from_rgb(0x80, 0x80, 0x8C)),
                                    );
                                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                        ui.label(
                                            RichText::new(fmt_time(duration))
                                                .size(9.5)
                                                .color(Color32::from_rgb(0x80, 0x80, 0x8C)),
                                        );
                                    });
                                });
                            },
                        );
                    });
            },
        );
    }

    // ---- Rendering: pages -------------------------------------------------------------------

    fn render_home(&mut self, ui: &mut egui::Ui) {
        ui.label(
            RichText::new(vibedrop::lang::t(&self.settings.language, "Your music"))
                .size(26.0)
                .strong()
                .color(theme::c_text()),
        );
        ui.label(
            RichText::new(format!(
                "{} albums · {} tracks in your library",
                self.music.albums.len(),
                self.music.track_count()
            ))
            .size(12.5)
            .color(theme::c_text_dim()),
        );
        ui.add_space(12.0);

        let featured = self.music.albums.iter().max_by_key(|a| a.added_at).cloned();
        if let Some(album) = featured {
            let cover = album.cover();
            let h = 192.0;
            let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), h), Sense::hover());
            ui.painter()
                .rect_filled(rect, Rounding::same(18.0), Color32::from_rgb(0x1B, 0x18, 0x12));
            ui.painter().circle_filled(
                Pos2::new(rect.right() - 118.0, rect.center().y),
                118.0,
                Color32::from_rgba_unmultiplied(255, 210, 74, 10),
            );
            let mut play = false;
            let mut shuffle = false;
            let album_id = album.id.clone();
            ui.allocate_new_ui(egui::UiBuilder::new().max_rect(rect.shrink(22.0)), |ui| {
                ui.horizontal(|ui| {
                    ui.vertical(|ui| {
                        ui.label(
                            RichText::new(vibedrop::lang::t(&self.settings.language, "FEATURED ALBUM"))
                                .size(10.0)
                                .strong()
                                .color(theme::c_accent()),
                        );
                        ui.add_space(4.0);
                        ui.label(
                            RichText::new(truncate(&album.title, 42))
                                .size(27.0)
                                .strong()
                                .color(theme::c_text()),
                        );
                        ui.label(
                            RichText::new(truncate(&display_album_artist(&album), 42))
                                .size(13.0)
                                .color(theme::c_text_dim()),
                        );
                        ui.add_space(2.0);
                        ui.label(
                            RichText::new(format!(
                                "{} tracks · {}",
                                album.tracks.len(),
                                fmt_time(album.duration_secs())
                            ))
                            .size(11.0)
                            .color(theme::c_text_faint()),
                        );
                        ui.add_space(10.0);
                        ui.horizontal(|ui| {
                            if theme::primary_button(ui, vibedrop::lang::t(&self.settings.language, "Play album"))
                                .clicked()
                            {
                                play = true;
                            }
                            if theme::secondary_button(ui, vibedrop::lang::t(&self.settings.language, "Shuffle"))
                                .clicked()
                            {
                                shuffle = true;
                            }
                        });
                    });
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        theme::cover(ui, cover.as_deref(), 146.0);
                    });
                });
            });
            if play {
                self.play_album(&album_id);
            }
            if shuffle {
                self.player.set_shuffle(true);
                self.play_album(&album_id);
            }
            ui.add_space(6.0);
        } else {
            theme::frame_card().show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.vertical_centered(|ui| {
                    ui.add_space(10.0);
                    ui.label(
                        RichText::new("Your library is empty")
                            .size(20.0)
                            .strong()
                            .color(theme::c_text()),
                    );
                    ui.label(
                        RichText::new(vibedrop::lang::t(&self.settings.language, "Paste a Spotify track or album link below and Vibedrop will fetch the real metadata and download the audio."))
                            .size(12.0)
                            .color(theme::c_text_dim()),
                    );
                    ui.add_space(10.0);
                });
            });
        }

        ui.add_space(10.0);
        self.import_card(ui);

        let recent = self.recent_rows(10);
        if let Some((kind, key)) = tile_shelf(
            ui,
            vibedrop::lang::t(&self.settings.language, "Recently played"),
            TileKind::Track,
            &self.track_tiles(&recent),
        ) {
            self.handle_tile(kind, key);
        }

        let favorites = self.favorite_rows();
        if let Some((kind, key)) = tile_shelf(
            ui,
            vibedrop::lang::t(&self.settings.language, "Favorites"),
            TileKind::Track,
            &self.track_tiles(&favorites),
        ) {
            self.handle_tile(kind, key);
        }

        let new_albums = self.new_in_library(8);
        let tiles: Vec<Tile> = new_albums
            .iter()
            .map(|(id, title, artist, count)| Tile {
                key: id.clone(),
                title: title.clone(),
                subtitle: format!("{} · {} tracks", truncate(artist, 16), count),
                cover: self.music.get(id).and_then(|a| a.cover()),
                playing: false,
            })
            .collect();
        if let Some((kind, key)) = tile_shelf(
            ui,
            vibedrop::lang::t(&self.settings.language, "New in your library"),
            TileKind::Album,
            &tiles,
        ) {
            self.handle_tile(kind, key);
        }

        let recommendations = self.recommendation_rows(10);
        if let Some((kind, key)) = tile_shelf(
            ui,
            vibedrop::lang::t(&self.settings.language, "For you"),
            TileKind::Track,
            &self.track_tiles(&recommendations),
        ) {
            self.handle_tile(kind, key);
        }

        let playlists: Vec<Tile> = self
            .playlists
            .playlists
            .iter()
            .map(|p| Tile {
                key: p.id.clone(),
                title: p.name.clone(),
                subtitle: format!("{} tracks", p.track_ids.len()),
                cover: p.track_ids.first().and_then(|id| self.cover_for(id)),
                playing: false,
            })
            .collect();
        if let Some((kind, key)) = tile_shelf(
            ui,
            vibedrop::lang::t(&self.settings.language, "Your playlists"),
            TileKind::Playlist,
            &playlists,
        ) {
            self.handle_tile(kind, key);
        }

        ui.add_space(14.0);
        ui.label(
            RichText::new(
                "Recommendations are derived only from your own library, favorites and history. Nothing is fabricated.",
            )
            .size(10.0)
            .color(theme::c_text_faint()),
        );
        ui.add_space(10.0);
    }

    fn import_card(&mut self, ui: &mut egui::Ui) {
        theme::frame_card().show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.label(
                RichText::new("Add music")
                    .size(15.0)
                    .strong()
                    .color(theme::c_text()),
            );
            ui.label(
                RichText::new(
                    "Paste a Spotify track or album link. Audio is downloaded from legal public sources with yt-dlp/ffmpeg.",
                )
                .size(10.5)
                .color(theme::c_text_faint()),
            );
            ui.add_space(4.0);
            ui.horizontal(|ui| {
                let resp = ui.add(
                    egui::TextEdit::singleline(&mut self.import_buf)
                        .hint_text("https://open.spotify.com/album/...")
                        .desired_width((ui.available_width() - 110.0).max(150.0)),
                );
                let enter = resp.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
                if (ui.button("Import").clicked() || enter) && !self.import_buf.trim().is_empty() {
                    self.import_spotify();
                }
            });
        });
    }

    fn render_search(&mut self, ui: &mut egui::Ui) {
        ui.label(
            RichText::new(vibedrop::lang::t(&self.settings.language, "Search"))
                .size(24.0)
                .strong()
                .color(theme::c_text()),
        );
        ui.add_space(2.0);
        ui.label(
            RichText::new(vibedrop::lang::t(
                &self.settings.language,
                "Find a song by title, artist, album or a line of its lyrics.",
            ))
            .size(11.5)
            .color(theme::c_text_dim()),
        );
        ui.add_space(10.0);

        let mut mode = self.search_mode;
        ui.horizontal_wrapped(|ui| {
            for m in SearchMode::ALL {
                if theme::pill_button(ui, vibedrop::lang::t(&self.settings.language, m.label()), mode == m).clicked() {
                    mode = m;
                }
            }
        });
        if mode != self.search_mode {
            self.search_mode = mode;
            if mode == SearchMode::Lyrics && !self.query.trim().is_empty() {
                self.search_lyrics();
            }
        }
        ui.add_space(12.0);

        let query = self.query.trim().to_lowercase();
        match self.search_mode {
            SearchMode::Lyrics => {
                if query.is_empty() {
                    theme::frame_card().show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        ui.label(
                            RichText::new(vibedrop::lang::t(
                                &self.settings.language,
                                "Type a line you remember in the search field above, then press Search lyrics.",
                            ))
                            .size(12.0)
                            .color(theme::c_text_dim()),
                        );
                    });
                    return;
                }
                if theme::primary_button(ui, vibedrop::lang::t(&self.settings.language, "Search lyrics")).clicked() {
                    self.search_lyrics();
                }
                ui.add_space(4.0);
                let mut add_pick: Option<LyricMatch> = None;
                for m in &self.lyric_results {
                    theme::frame_card().show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        ui.horizontal(|ui| {
                            ui.vertical(|ui| {
                                ui.label(RichText::new(&m.title).size(14.0).strong().color(theme::c_text()));
                                ui.label(RichText::new(&m.artist).size(11.5).color(theme::c_text_dim()));
                                if !m.snippet.is_empty() {
                                    ui.label(
                                        RichText::new(truncate(&m.snippet, 90))
                                            .size(11.0)
                                            .italics()
                                            .color(theme::c_text_faint()),
                                    );
                                }
                            });
                            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                if ui
                                    .small_button(vibedrop::lang::t(&self.settings.language, "Add to playlist"))
                                    .clicked()
                                {
                                    add_pick = Some(m.clone());
                                }
                            });
                        });
                    });
                }
                if self.lyric_results.is_empty() {
                    ui.label(
                        RichText::new(vibedrop::lang::t(&self.settings.language, "No results yet. Potential matches are not guaranteed correct; Vibedrop never invents lyrics."))
                            .size(10.5)
                            .color(theme::c_text_faint()),
                    );
                }
                if let Some(m) = add_pick {
                    self.add_lyric_match_to_playlist(&m);
                }
            }
            _ => {
                let playing = self.playing_id();
                let mut rows: Vec<TrackRow> = Vec::new();
                for (_, track, album_title) in self.all_tracks() {
                    let matches = query.is_empty()
                        || match self.search_mode {
                            SearchMode::Title => track.title.to_lowercase().contains(&query),
                            SearchMode::Artist => track.artist.to_lowercase().contains(&query),
                            SearchMode::Album => album_title.to_lowercase().contains(&query),
                            SearchMode::Keyword => {
                                track.title.to_lowercase().contains(&query)
                                    || track.artist.to_lowercase().contains(&query)
                                    || album_title.to_lowercase().contains(&query)
                            }
                            SearchMode::Lyrics => false,
                        };
                    if matches {
                        if let Some(row) = self.row_for(&track.id, playing.as_deref(), None) {
                            rows.push(row);
                        }
                    }
                }
                if rows.is_empty() {
                    ui.label(
                        RichText::new(if self.music.albums.is_empty() {
                            vibedrop::lang::t(
                                &self.settings.language,
                                "Your library is empty. Import an album on Home or Playlists.",
                            )
                        } else {
                            vibedrop::lang::t(&self.settings.language, "Nothing matched this search.")
                        })
                        .size(12.0)
                        .color(theme::c_text_dim()),
                    );
                } else {
                    ui.label(
                        RichText::new(format!("{} result(s)", rows.len()))
                            .size(10.5)
                            .color(theme::c_text_faint()),
                    );
                    if let Some(id) = track_rows(ui, &rows) {
                        self.play_track_id(&id);
                    }
                }
            }
        }
    }

    fn render_library(&mut self, ui: &mut egui::Ui) {
        ui.label(
            RichText::new(vibedrop::lang::t(&self.settings.language, "Library"))
                .size(24.0)
                .strong()
                .color(theme::c_text()),
        );
        ui.add_space(8.0);
        let mut tab = self.lib_tab;
        ui.horizontal_wrapped(|ui| {
            for t in [
                LibTab::Favorites,
                LibTab::RecentlyAdded,
                LibTab::Albums,
                LibTab::Artists,
            ] {
                if theme::pill_button(ui, vibedrop::lang::t(&self.settings.language, t.label()), tab == t).clicked() {
                    tab = t;
                }
            }
        });
        self.lib_tab = tab;
        ui.add_space(12.0);

        match self.lib_tab {
            LibTab::Favorites => {
                let rows = self.favorite_rows();
                if rows.is_empty() {
                    empty_hint(
                        ui,
                        vibedrop::lang::t(
                            &self.settings.language,
                            "No favorites yet. Tap the star next to the current track in the player bar.",
                        ),
                    );
                } else if let Some(id) = track_rows(ui, &rows) {
                    self.play_track_id(&id);
                }
            }
            LibTab::RecentlyAdded => {
                let playing = self.playing_id();
                let mut rows: Vec<TrackRow> = Vec::new();
                for album in &self.music.albums {
                    for track in &album.tracks {
                        if let Some(row) = self.row_for(&track.id, playing.as_deref(), None) {
                            rows.push(row);
                        }
                    }
                }
                rows.truncate(100);
                if rows.is_empty() {
                    empty_hint(ui, vibedrop::lang::t(&self.settings.language, "Your library is empty."));
                } else if let Some(id) = track_rows(ui, &rows) {
                    self.play_track_id(&id);
                }
            }
            LibTab::Albums => {
                let albums: Vec<(String, String, String, Option<String>, usize)> = self
                    .music
                    .albums
                    .iter()
                    .map(|a| {
                        (
                            a.id.clone(),
                            a.title.clone(),
                            display_album_artist(a),
                            a.cover(),
                            a.tracks.len(),
                        )
                    })
                    .collect();
                if albums.is_empty() {
                    empty_hint(
                        ui,
                        vibedrop::lang::t(&self.settings.language, "No albums yet. Import one on Home."),
                    );
                } else {
                    ui.horizontal_wrapped(|ui| {
                        for (id, title, artist, cover, count) in &albums {
                            let selected = self.selected_album.as_deref() == Some(id.as_str());
                            let resp = theme::album_tile(
                                ui,
                                cover.as_deref(),
                                title,
                                &format!("{} · {} tracks", truncate(artist, 14), count),
                                158.0,
                                selected,
                            );
                            if resp.clicked() {
                                self.selected_album = Some(id.clone());
                                let album_id = id.clone();
                                self.play_album(&album_id);
                            }
                        }
                    });
                }
            }
            LibTab::Artists => {
                let mut artists: Vec<(String, usize)> = Vec::new();
                for (_, track, _) in self.all_tracks() {
                    let name = display_artist(&track);
                    if let Some(entry) = artists.iter_mut().find(|(a, _)| a == &name) {
                        entry.1 += 1;
                    } else {
                        artists.push((name, 1));
                    }
                }
                artists.sort_by_key(|a| a.0.to_lowercase());
                ui.horizontal_wrapped(|ui| {
                    for (artist, count) in artists {
                        theme::frame_card().show(ui, |ui| {
                            ui.set_width(190.0);
                            ui.label(
                                RichText::new(truncate(&artist, 22))
                                    .size(14.0)
                                    .strong()
                                    .color(theme::c_text()),
                            );
                            ui.label(
                                RichText::new(format!("{} tracks", count))
                                    .size(10.5)
                                    .color(theme::c_text_faint()),
                            );
                            if ui
                                .small_button(vibedrop::lang::t(&self.settings.language, "Show tracks"))
                                .clicked()
                            {
                                self.query = artist.clone();
                                self.search_mode = SearchMode::Artist;
                                self.nav = Nav::Search;
                            }
                        });
                    }
                });
            }
        }
    }

    fn render_playlists(&mut self, ui: &mut egui::Ui) {
        ui.label(
            RichText::new(vibedrop::lang::t(&self.settings.language, "Playlists"))
                .size(24.0)
                .strong()
                .color(theme::c_text()),
        );
        ui.add_space(8.0);
        ui.horizontal(|ui| {
            ui.add(
                egui::TextEdit::singleline(&mut self.playlist_name)
                    .hint_text(vibedrop::lang::t(&self.settings.language, "New playlist name"))
                    .desired_width(220.0),
            );
            if theme::primary_button(ui, vibedrop::lang::t(&self.settings.language, "Create")).clicked()
                && !self.playlist_name.trim().is_empty()
            {
                let name = self.playlist_name.trim().to_string();
                let id = self.playlists.create(&name, vibedrop::fsutil::unix_now());
                self.playlist_name.clear();
                self.selected_playlist = Some(id);
                self.dirty = true;
            }
        });
        ui.add_space(10.0);
        self.import_card(ui);
        ui.add_space(10.0);

        let playlists: Vec<(String, String, usize)> = self
            .playlists
            .playlists
            .iter()
            .map(|p| (p.id.clone(), p.name.clone(), p.track_ids.len()))
            .collect();
        if playlists.is_empty() {
            empty_hint(
                ui,
                vibedrop::lang::t(&self.settings.language, "No playlists yet. Create one above."),
            );
            return;
        }
        ui.horizontal_wrapped(|ui| {
            for (id, name, count) in &playlists {
                let cover = self
                    .playlists
                    .get(id)
                    .and_then(|p| p.track_ids.first().cloned())
                    .and_then(|track_id| self.cover_for(&track_id));
                let selected = self.selected_playlist.as_deref() == Some(id.as_str());
                let resp = theme::album_tile(
                    ui,
                    cover.as_deref(),
                    name,
                    &format!("{} tracks", count),
                    146.0,
                    selected,
                );
                if resp.clicked() {
                    self.selected_playlist = Some(id.clone());
                }
            }
        });

        if let Some(pid) = self.selected_playlist.clone() {
            if let Some(playlist) = self.playlists.get(&pid) {
                let name = playlist.name.clone();
                let track_ids = playlist.track_ids.clone();
                ui.add_space(12.0);
                ui.horizontal(|ui| {
                    ui.label(RichText::new(&name).size(19.0).strong().color(theme::c_text()));
                    if theme::primary_button(ui, vibedrop::lang::t(&self.settings.language, "Play")).clicked() {
                        self.play_playlist(&pid);
                    }
                    if theme::danger_button(ui, vibedrop::lang::t(&self.settings.language, "Delete")).clicked() {
                        self.playlists.delete(&pid);
                        self.selected_playlist = None;
                        self.dirty = true;
                    }
                });
                ui.add_space(6.0);
                let rows = self.rows_for_ids(&track_ids);
                if rows.is_empty() {
                    empty_hint(
                        ui,
                        vibedrop::lang::t(
                            &self.settings.language,
                            "This playlist is empty. Add tracks from Search or the lyric search.",
                        ),
                    );
                } else if let Some(id) = track_rows(ui, &rows) {
                    self.play_track_id(&id);
                }
            }
        }
    }

    fn render_history(&mut self, ui: &mut egui::Ui) {
        ui.label(
            RichText::new(vibedrop::lang::t(&self.settings.language, "History"))
                .size(24.0)
                .strong()
                .color(theme::c_text()),
        );
        ui.label(
            RichText::new(vibedrop::lang::t(
                &self.settings.language,
                "Everything you have played, newest first.",
            ))
            .size(11.5)
            .color(theme::c_text_dim()),
        );
        ui.add_space(10.0);
        let rows = self.recent_rows(200);
        if rows.is_empty() {
            empty_hint(ui, vibedrop::lang::t(&self.settings.language, "Nothing played yet."));
        } else if let Some(id) = track_rows(ui, &rows) {
            self.play_track_id(&id);
        }
    }

    fn render_queue(&mut self, ui: &mut egui::Ui) {
        ui.label(
            RichText::new(vibedrop::lang::t(&self.settings.language, "Queue"))
                .size(24.0)
                .strong()
                .color(theme::c_text()),
        );
        ui.label(
            RichText::new(vibedrop::lang::t(
                &self.settings.language,
                "Drag order with Up/Down; the queue snapshot is saved with playback.",
            ))
            .size(11.5)
            .color(theme::c_text_dim()),
        );
        ui.add_space(10.0);

        let ids = self.player.queue_ids().to_vec();
        let current_index = self.player.queue_index();
        let playing = self.playing_id();
        if ids.is_empty() {
            empty_hint(
                ui,
                vibedrop::lang::t(
                    &self.settings.language,
                    "The queue is empty. Play an album or a playlist.",
                ),
            );
        }

        let mut move_to: Option<(usize, usize)> = None;
        let mut remove_at: Option<usize> = None;
        for (i, id) in ids.iter().enumerate() {
            let Some(track) = self.music.track(id).cloned() else {
                continue;
            };
            let is_current = i == current_index;
            theme::sound_card(is_current).show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.horizontal(|ui| {
                    let (marker, _) = ui.allocate_exact_size(vec2(18.0, 18.0), Sense::hover());
                    if is_current {
                        theme::paint_icon(ui.painter(), Icon::Play, marker.center(), 12.0, theme::c_accent());
                    } else {
                        ui.label(
                            RichText::new(format!("{}", i + 1))
                                .size(10.5)
                                .color(theme::c_text_faint()),
                        );
                    }
                    theme::cover(ui, self.cover_for(id).as_deref(), 34.0);
                    ui.vertical(|ui| {
                        ui.spacing_mut().item_spacing.y = 0.0;
                        ui.label(
                            RichText::new(truncate(&display_title(&track), 40))
                                .size(12.5)
                                .strong()
                                .color(if is_current { theme::c_accent() } else { theme::c_text() }),
                        );
                        ui.label(
                            RichText::new(truncate(&display_artist(&track), 36))
                                .size(10.5)
                                .color(theme::c_text_dim()),
                        );
                    });
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if ui.small_button("Remove").clicked() {
                            remove_at = Some(i);
                        }
                        if ui.small_button("Down").clicked() && i + 1 < ids.len() {
                            move_to = Some((i, i + 1));
                        }
                        if ui.small_button("Up").clicked() && i > 0 {
                            move_to = Some((i, i - 1));
                        }
                    });
                });
            });
        }
        if let Some((from, to)) = move_to {
            self.player.move_queue(from, to);
        }
        if let Some(at) = remove_at {
            self.player.remove_queue(at);
        }
        ui.add_space(6.0);
        ui.label(
            RichText::new(format!(
                "shuffle: {}  ·  repeat: {}  ·  {} items",
                self.player.shuffle(),
                self.player.repeat().label(),
                self.player.queue_ids().len()
            ))
            .size(10.0)
            .color(theme::c_text_faint()),
        );
        let _ = playing;
    }

    fn render_settings(&mut self, ui: &mut egui::Ui) {
        ui.label(
            RichText::new(vibedrop::lang::t(&self.settings.language, "Settings"))
                .size(24.0)
                .strong()
                .color(theme::c_text()),
        );
        ui.label(
            RichText::new(vibedrop::lang::t(
                &self.settings.language,
                "Vibedrop Music keeps its own settings file; the library is shared with the other editions.",
            ))
            .size(11.5)
            .color(theme::c_text_dim()),
        );
        ui.add_space(12.0);

        theme::frame_card().show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal(|ui| {
                ui.label(RichText::new("Language / Язык").size(11.0).color(theme::c_text_dim()));
                let current = if self.settings.language == "ru" {
                    "Русский"
                } else {
                    "English"
                };
                egui::ComboBox::from_id_salt("music_language")
                    .selected_text(current)
                    .show_ui(ui, |ui| {
                        if ui
                            .selectable_value(&mut self.settings.language, "en".to_string(), "English")
                            .changed()
                        {
                            self.dirty = true;
                        }
                        if ui
                            .selectable_value(&mut self.settings.language, "ru".to_string(), "Русский")
                            .changed()
                        {
                            self.dirty = true;
                        }
                    });
            });
        });
        ui.add_space(8.0);

        theme::frame_card().show(ui, |ui| {
            ui.set_width(ui.available_width());
            theme::section_title(ui, vibedrop::lang::t(&self.settings.language, "PLAYBACK"));
            let mut volume = self.settings.music.volume;
            if ui
                .add(
                    egui::Slider::new(&mut volume, 0.0..=1.0)
                        .text(vibedrop::lang::t(&self.settings.language, "Music volume")),
                )
                .changed()
            {
                self.settings.music.volume = volume;
                self.dirty = true;
            }
            let mut master = self.settings.master_volume;
            if ui
                .add(
                    egui::Slider::new(&mut master, 0.0..=1.0)
                        .text(vibedrop::lang::t(&self.settings.language, "Master volume")),
                )
                .changed()
            {
                self.settings.master_volume = master;
                self.engine.set_master_volume(master);
                self.dirty = true;
            }
            ui.checkbox(
                &mut self.always_on_top,
                vibedrop::lang::t(&self.settings.language, "Mini player always on top"),
            );
        });

        ui.add_space(8.0);
        theme::frame_card().show(ui, |ui| {
            ui.set_width(ui.available_width());
            theme::section_title(ui, vibedrop::lang::t(&self.settings.language, "MUSIC ISLAND"));
            if ui
                .checkbox(
                    &mut self.settings.music_island_enabled,
                    vibedrop::lang::t(&self.settings.language, "Show the music island at the top centre of the screen"),
                )
                .changed()
            {
                self.dirty = true;
            }
            ui.label(
                RichText::new(vibedrop::lang::t(&self.settings.language, "A compact pill floats above other windows. Hover it to reveal the artwork, title, pause/repeat and a seek bar."))
                    .size(10.5)
                    .color(theme::c_text_faint()),
            );
        });

        ui.add_space(8.0);
        theme::frame_card().show(ui, |ui| {
            ui.set_width(ui.available_width());
            theme::section_title(ui, vibedrop::lang::t(&self.settings.language, "DOWNLOAD TOOLS"));
            ui.label(
                RichText::new(vibedrop::lang::t(&self.settings.language, "yt-dlp path"))
                    .size(11.0)
                    .color(theme::c_text_dim()),
            );
            if ui.text_edit_singleline(&mut self.settings.music.yt_dlp_path).changed() {
                self.dirty = true;
            }
            ui.label(
                RichText::new(vibedrop::lang::t(&self.settings.language, "ffmpeg path"))
                    .size(11.0)
                    .color(theme::c_text_dim()),
            );
            if ui.text_edit_singleline(&mut self.settings.music.ffmpeg_path).changed() {
                self.dirty = true;
            }
            ui.label(
                RichText::new(vibedrop::lang::t(
                    &self.settings.language,
                    "Empty = discovered on PATH. Downloads need both tools.",
                ))
                .size(10.0)
                .color(theme::c_text_faint()),
            );
        });

        ui.add_space(8.0);
        theme::frame_card().show(ui, |ui| {
            ui.set_width(ui.available_width());
            theme::section_title(
                ui,
                vibedrop::lang::t(&self.settings.language, "SPOTIFY METADATA (OPTIONAL)"),
            );
            ui.label(
                RichText::new(vibedrop::lang::t(&self.settings.language, "Client ID"))
                    .size(11.0)
                    .color(theme::c_text_dim()),
            );
            if ui
                .text_edit_singleline(&mut self.settings.music.spotify_client_id)
                .changed()
            {
                self.dirty = true;
            }
            ui.label(
                RichText::new(vibedrop::lang::t(
                    &self.settings.language,
                    "Client Secret (stored locally)",
                ))
                .size(11.0)
                .color(theme::c_text_dim()),
            );
            if ui
                .text_edit_singleline(&mut self.settings.music.spotify_client_secret)
                .changed()
            {
                self.dirty = true;
            }
        });

        ui.add_space(8.0);
        theme::frame_card().show(ui, |ui| {
            ui.set_width(ui.available_width());
            theme::section_title(ui, vibedrop::lang::t(&self.settings.language, "VISUALIZER"));
            let mut mode = self.visualizer.mode;
            egui::ComboBox::from_id_salt("music_vis_mode")
                .selected_text(vibedrop::lang::t(&self.settings.language, mode.label()))
                .show_ui(ui, |ui| {
                    for m in VisualMode::ALL {
                        ui.selectable_value(&mut mode, m, vibedrop::lang::t(&self.settings.language, m.label()));
                    }
                });
            if mode != self.visualizer.mode {
                self.visualizer.mode = mode;
            }
            ui.add(
                egui::Slider::new(&mut self.visualizer.sensitivity, 0.1..=4.0)
                    .text(vibedrop::lang::t(&self.settings.language, "Sensitivity")),
            );
            ui.label(
                RichText::new(vibedrop::lang::t(
                    &self.settings.language,
                    "Driven by the real mixed audio output, not a fake animation.",
                ))
                .size(10.0)
                .color(theme::c_text_faint()),
            );
        });

        ui.add_space(8.0);
        theme::frame_card().show(ui, |ui| {
            ui.set_width(ui.available_width());
            theme::section_title(ui, vibedrop::lang::t(&self.settings.language, "DATA"));
            ui.label(
                RichText::new(format!("Data folder: {}", self.paths.root().display()))
                    .size(10.5)
                    .color(theme::c_text_dim()),
            );
            ui.label(
                RichText::new(vibedrop::lang::t(
                    &self.settings.language,
                    "Secrets stay local; no secret is stored in the source code.",
                ))
                .size(10.0)
                .color(theme::c_text_faint()),
            );
        });

        if !self.status.is_empty() {
            ui.add_space(8.0);
            ui.label(RichText::new(&self.status).size(11.0).color(theme::c_warning()));
        }
        ui.add_space(10.0);
    }

    // ---- Tile helpers -----------------------------------------------------------------------

    fn track_tiles(&self, rows: &[TrackRow]) -> Vec<Tile> {
        rows.iter()
            .map(|row| Tile {
                key: row.id.clone(),
                title: row.title.clone(),
                subtitle: row.artist.clone(),
                cover: row.cover.clone(),
                playing: row.playing,
            })
            .collect()
    }

    fn handle_tile(&mut self, kind: TileKind, key: String) {
        match kind {
            TileKind::Track => self.play_track_id(&key),
            TileKind::Album => {
                self.selected_album = Some(key.clone());
                self.play_album(&key);
            }
            TileKind::Playlist => {
                self.selected_playlist = Some(key.clone());
                self.nav = Nav::Playlists;
                self.play_playlist(&key);
            }
        }
    }
}

/// `LrcLib` is cheap to clone for a call.
trait CloneForCall {
    fn clone_for_call(&self) -> LrcLib;
}

impl CloneForCall for LrcLib {
    fn clone_for_call(&self) -> LrcLib {
        LrcLib::new()
    }
}

impl eframe::App for MusicApp {
    fn clear_color(&self, _visuals: &egui::Visuals) -> [f32; 4] {
        // The always-on-top island uses a transparent secondary viewport. eframe's default
        // translucent charcoal clear color becomes an opaque-looking rectangle on Windows.
        [0.0, 0.0, 0.0, 0.0]
    }

    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        theme::apply_music(ctx);
        self.poll_downloads();
        self.apply_cover_updates();

        self.player.tick(&self.music, &self.engine, &self.settings);
        let sound_id = self.player.sound_id().to_string();
        if !sound_id.is_empty() {
            self.engine.set_sound_gain(&sound_id, self.settings.music.volume);
        }

        let actions: Vec<MiniAction> = {
            let mut guard = lock(&self.mini_actions);
            std::mem::take(&mut *guard)
        };
        for action in actions {
            match action {
                MiniAction::Toggle => self.toggle(),
                MiniAction::Next => self.next(),
                MiniAction::Prev => self.prev(),
                MiniAction::Volume(v) => {
                    self.settings.music.volume = v.clamp(0.0, 1.0);
                    self.dirty = true;
                }
                MiniAction::VolUp => self.vol_up(),
                MiniAction::VolDown => self.vol_down(),
                MiniAction::Repeat => self.player.cycle_repeat(),
                MiniAction::Seek(f) => self.player.seek_frac(&self.engine, f),
                MiniAction::CloseMini => self.mini_player = false,
            }
        }

        self.render_player_bar(ctx);
        self.render_sidebar(ctx);
        self.render_lyrics_panel(ctx);
        self.render_top_bar(ctx);

        egui::CentralPanel::default()
            .frame(
                egui::Frame::none()
                    .fill(theme::c_bg())
                    .inner_margin(Margin::symmetric(24.0, 16.0)),
            )
            .show(ctx, |ui| {
                egui::ScrollArea::vertical()
                    .id_salt("page_scroll")
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        match self.nav {
                            Nav::Home => self.render_home(ui),
                            Nav::Search => self.render_search(ui),
                            Nav::Library => self.render_library(ui),
                            Nav::Playlists => self.render_playlists(ui),
                            Nav::History => self.render_history(ui),
                            Nav::Queue => self.render_queue(ui),
                            Nav::Settings => self.render_settings(ui),
                        }
                        if !self.status.is_empty() && self.nav != Nav::Settings {
                            ui.add_space(8.0);
                            ui.label(RichText::new(&self.status).size(10.5).color(theme::c_warning()));
                        }
                    });
            });

        self.render_mini_player(ctx);
        self.render_music_island(ctx);
        self.persist();
        ctx.request_repaint_after(std::time::Duration::from_millis(80));
    }
}

// ---- Free helpers ---------------------------------------------------------------------------

fn display_title(track: &MusicTrack) -> String {
    if track.title.trim().is_empty() {
        "Unknown track".to_string()
    } else {
        track.title.clone()
    }
}

fn display_artist(track: &MusicTrack) -> String {
    if track.artist.trim().is_empty() {
        "Unknown artist".to_string()
    } else {
        track.artist.clone()
    }
}

fn display_album_artist(album: &MusicAlbum) -> String {
    if album.artist.trim().is_empty() {
        "Unknown artist".to_string()
    } else {
        album.artist.clone()
    }
}

fn empty_hint(ui: &mut egui::Ui, text: &str) {
    theme::frame_card().show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.vertical_centered(|ui| {
            ui.add_space(8.0);
            ui.label(RichText::new(text).size(12.0).color(theme::c_text_dim()));
            ui.add_space(8.0);
        });
    });
}

fn track_rows(ui: &mut egui::Ui, rows: &[TrackRow]) -> Option<String> {
    let mut clicked = None;
    for row in rows {
        let (rect, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 54.0), Sense::click());
        let hovered = ui.rect_contains_pointer(rect) || resp.hovered();
        if hovered || row.playing {
            ui.painter().rect_filled(
                rect,
                Rounding::same(10.0),
                if row.playing {
                    theme::c_accent_fill()
                } else {
                    theme::c_card()
                },
            );
        }
        let art = Rect::from_min_size(rect.min + vec2(6.0, 6.0), vec2(42.0, 42.0));
        match theme::resolve_cover_uri(row.cover.as_deref()) {
            Some(uri) => {
                ui.painter().rect_filled(art, Rounding::same(7.0), theme::c_card());
                ui.put(
                    art,
                    egui::Image::from_uri(uri)
                        .max_width(42.0)
                        .max_height(42.0)
                        .rounding(Rounding::same(7.0)),
                );
            }
            None => theme::paint_cover_placeholder(ui.painter(), art, Rounding::same(7.0)),
        }
        let painter = ui.painter();
        painter.text(
            Pos2::new(rect.left() + 58.0, rect.center().y - 9.0),
            Align2::LEFT_CENTER,
            truncate(&row.title, 54),
            FontId::proportional(13.5),
            if row.playing {
                theme::c_accent()
            } else {
                theme::c_text()
            },
        );
        painter.text(
            Pos2::new(rect.left() + 58.0, rect.center().y + 10.0),
            Align2::LEFT_CENTER,
            truncate(&row.artist, 64),
            FontId::proportional(11.0),
            theme::c_text_dim(),
        );
        painter.text(
            Pos2::new(rect.right() - 20.0, rect.center().y),
            Align2::RIGHT_CENTER,
            &row.meta,
            FontId::proportional(11.0),
            theme::c_text_faint(),
        );
        if hovered {
            theme::paint_icon(
                painter,
                Icon::Play,
                Pos2::new(rect.right() - 74.0, rect.center().y),
                14.0,
                theme::c_accent(),
            );
        }
        if resp.clicked() {
            clicked = Some(row.id.clone());
        }
    }
    clicked
}

fn tile_shelf(ui: &mut egui::Ui, title: &str, kind: TileKind, tiles: &[Tile]) -> Option<(TileKind, String)> {
    if tiles.is_empty() {
        return None;
    }
    ui.add_space(12.0);
    ui.horizontal(|ui| {
        ui.label(RichText::new(title).size(18.0).strong().color(theme::c_text()));
        ui.label(
            RichText::new(format!("{}", tiles.len()))
                .size(11.0)
                .color(theme::c_text_faint()),
        );
    });
    ui.add_space(2.0);
    let mut clicked = None;
    egui::ScrollArea::horizontal()
        .id_salt(("shelf", title))
        .auto_shrink([false, true])
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 2.0;
                for tile in tiles {
                    let resp = theme::album_tile(
                        ui,
                        tile.cover.as_deref(),
                        &tile.title,
                        &tile.subtitle,
                        146.0,
                        tile.playing,
                    );
                    if resp.clicked() {
                        clicked = Some((kind, tile.key.clone()));
                    }
                }
            });
        });
    clicked
}

fn render_spectrum(ui: &mut egui::Ui, spectrum: &[f32], height: f32) {
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), height), Sense::hover());
    ui.painter().rect_filled(rect, Rounding::same(6.0), theme::c_input_bg());
    let n = spectrum.len().max(1);
    let bar_width = rect.width() / n as f32;
    for (i, value) in spectrum.iter().enumerate() {
        let h = value.clamp(0.0, 1.0) * (rect.height() - 4.0);
        let bar = Rect::from_min_max(
            Pos2::new(rect.left() + i as f32 * bar_width, rect.bottom() - h - 2.0),
            Pos2::new(rect.left() + (i as f32 + 0.8) * bar_width, rect.bottom() - 2.0),
        );
        ui.painter().rect_filled(bar, 1.0, theme::c_accent());
    }
}

fn fmt_time(secs: f64) -> String {
    if !secs.is_finite() || secs < 0.0 {
        return "0:00".into();
    }
    let s = secs as u64;
    format!("{}:{:02}", s / 60, s % 60)
}

fn truncate(s: &str, n: usize) -> String {
    if s.chars().count() <= n {
        s.to_string()
    } else {
        format!("{}…", s.chars().take(n.saturating_sub(1)).collect::<String>())
    }
}

fn main() -> eframe::Result<()> {
    let edition = Edition::Music;
    let paths = AppPaths::discover_for_edition(edition)
        .unwrap_or_else(|| AppPaths::from_root_edition(std::env::temp_dir().join("VibeDrop"), edition));
    let _ = paths.ensure_dirs();
    let _ = paths.migrate();
    let settings = Settings::load(&paths.settings_file).map(|(s, _)| s).unwrap_or_default();
    let mut music = MusicLibrary::load(&paths.music_file)
        .map(|(m, _)| m)
        .unwrap_or_default();
    music.refresh();

    let log_path = paths.logs_dir.join("vibedrop-music.log");
    if let Ok(f) = std::fs::OpenOptions::new().create(true).append(true).open(log_path) {
        let _ = tracing_subscriber::fmt()
            .with_ansi(false)
            .with_writer(Mutex::new(f))
            .try_init();
    }

    let title = edition.title().to_string();
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title(title.clone())
            .with_inner_size([1180.0, 760.0])
            .with_min_inner_size([860.0, 560.0])
            .with_icon(
                eframe::icon_data::from_png_bytes(include_bytes!("../../../assets/icon.png"))
                    .expect("icon.png is a valid PNG"),
            ),
        ..Default::default()
    };
    eframe::run_native(
        &title,
        options,
        Box::new(move |cc| {
            egui_extras::install_image_loaders(&cc.egui_ctx);
            Ok(Box::new(MusicApp::new(cc, paths, settings, music)))
        }),
    )
}
