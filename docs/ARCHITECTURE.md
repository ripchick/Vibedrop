# Vibedrop 2.0 — Architecture

## One shared codebase, three standalone editions

Vibedrop 2.0 is a **Cargo workspace** (`resolver = "2"`). A single shared core crate plus three
thin application crates. No code is copied between editions.

```
vibedrop2 (workspace root)
├── src/                         -> crate `vibedrop` (library-only shared core, "Vibedrop Core")
│   ├── audio/                   Audio Engine: mixer, routing, cache, engine, tap
│   │   ├── engine.rs            two outputs (main + mic route), worker thread, resampling, voices
│   │   ├── mixer.rs            software mixer: sum voices, master/route gain, limiter, soft-clip
│   │   ├── routing.rs          virtual-cable pairing, feedback protection, route test
│   │   ├── cache.rs            decoded-sample cache
│   │   └── tap.rs              real-time output sample ring for the visualizer
│   ├── soundboard.rs           Soundboard module helpers + custom collections
│   ├── library.rs              Soundboard library (entries, tags, category, collections, hotkeys)
│   ├── music/  (feature `music`)
│   │   ├── library.rs           music library (albums/tracks/status), persistence
│   │   ├── spotify.rs           Spotify link parsing + metadata (Web API or public page)
│   │   ├── download.rs          SoundCloud-first / YouTube fallback via yt-dlp+ffmpeg, duration check
│   │   ├── tools.rs             locate yt-dlp/ffmpeg, run safely
│   │   ├── player.rs            unified queue + repeat + shuffle + queue snapshot/restore
│   │   ├── playlists.rs         custom playlists (create/rename/delete/add/remove/reorder)
│   │   └── history.rs           music listening history + quick replay
│   ├── visualizer.rs (feature `visualizer`)   real-signal spectrum + waveform, FFT, modes
│   ├── lyrics.rs    (feature `lyrics`)        LRC synced + plain, cache, LRCLIB, search-by-lyrics
│   ├── volume_mixer.rs (feature `volume-mixer`) per-app volume; Windows WASAPI adapter
│   ├── edition.rs               Edition enum + per-edition feature sets
│   ├── settings.rs             shared settings schema (tolerant, sanitized, per-edition file)
│   ├── paths.rs                shared data root + per-edition settings + migration
│   ├── hotkeys.rs               global hotkeys (per-sound + global media)
│   ├── fsutil.rs / errors.rs    atomic JSON persistence + error handling
│   ├── protocol.rs / downloader.rs  soundpad:// + vibedrop:// safe downloads (SSRF-checked)
│   ├── system.rs                single instance per edition, IPC, protocol registration
│   ├── theme.rs / lang.rs       shared UI kit + RU/EN localization
│   ├── discord.rs / cable.rs    Discord presence + virtual-cable detection
│   └── fsutil.rs ...
├── crates/vibedrop-experimental  app `vibedrop-experimental`  (Edition::Experimental; full hub)
├── crates/vibedrop-tab           app `vibedrop-tab`           (Edition::Tab; soundboard only)
└── crates/vibedrop-music         app `vibedrop-music`         (Edition::Music; music only)
```

## Editions

* **Vibedrop Experimental** — full Audio Hub. `vibedrop` core with `soundboard` + `music` +
  `visualizer` + `lyrics` + `volume-mixer`. Original full UI (Library / Favorites / **Music** /
  History / **Volume Mixer** / Settings), now with real cover art, album header artwork, a
  lyrics panel (sidecar/cache/LRCLIB), title + lyric-fragment search and the top-centre music
  island; shuffle + mini-player + global media hotkeys.
* **Vibedrop Tab** — soundboard only. `vibedrop` with `default-features = false`,
  `features = ["soundboard","volume-mixer"]`. The `music`, `lyrics`, `visualizer` modules are
  **not compiled**. Own midnight-blue/violet identity and information architecture: painted sound
  pads, collections/categories/tags sidebar, search + sort, compact/ultra modes, per-app mixer.
* **Vibedrop Music** — music only. `vibedrop` with `default-features = false`,
  `features = ["music","visualizer","lyrics"]`. Own near-black/amber identity and information
  architecture: nav sidebar, home hero + shelves, search (title/artist/album/keywords/lyrics),
  library (favorites/recent/albums/artists), playlists, history, queue, bottom player, lyrics
  panel, visualizer, frameless mini-player, music island.

**Edition identity vs user theme:** Experimental honours the user-selected palette/corner/font;
Music and Tab install fixed brand palettes (`theme::apply_music`, `theme::apply_tab`) on top of
the same shared design system and helpers (cards, buttons, sliders, icons, cover resolution).

**Lightweight editions do not hide unneeded buttons on a shared binary; they do not compile or
load unneeded modules.** Cargo feature flags + `#[cfg(feature=...)]`.

## Shared vs independent

Shared (common infrastructure): Audio Engine; settings schema; user-data persistence; input/output
device management; shared UI kit; global hotkey system; logging/error handling.

Independent functional modules: Soundboard; Music Player; Audio Visualizer; Lyrics; Volume Mixer.

## Build configurations

* `cargo build --release -p vibedrop-experimental`
* `cargo build --release -p vibedrop-tab`
* `cargo build --release -p vibedrop-music`
* `cargo build --release --workspace`

Three standalone executables are emitted (no shared runtime process; no external service required
except optional `yt-dlp`/`ffmpeg` for music downloads and optional network lyrics/music sources).

## Data model & compatibility

See `src/paths.rs`. One shared data root (unchanged location for back-compat:
`%LOCALAPPDATA%\VibeDrop\VibeDrop\data` on Windows). Original file names preserved
(`settings.json`, `library.json`, `music.json`, `history.json`, `sounds/`, `music/`, `covers/`, `logs/`).
Per-edition `settings.<edition>.json`. New shared `playlists.json`, `music_history.json`,
`lyrics_cache/`. Serde `#[serde(default)]` + per-field tolerant parsing + sanitize → older/partial
files still load; damaged entries are skipped to a `.skipped-*`/`.corrupt-*` side file; **nothing
is deleted**. `AppPaths::migrate()` seeds per-edition settings from `settings.json`, writes a
non-destructive marker. `AppPaths::for_edition()` switches edition view over the same root.
```

### Simultaneous launch
Per-edition single-instance lock + per-edition loopback IPC port (no port collision); shared files
written **atomically** (`write_atomic`, temp + rename); per-edition settings; no destructive ops.
