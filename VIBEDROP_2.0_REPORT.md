# Vibedrop 2.0 — Final Report

Three Editions · One Ecosystem · Complete Audio Experience

Repository (single shared workspace): `C:\Users\kolok\Downloads\vibedrop`
Original source preserved; pre-change baseline committed; **non-destructive**. Nothing deleted;
no user data touched. No destructive git used. Tech stack **unchanged**: Rust + egui/eframe +
cpal + symphonia; Cargo workspace; shared `yt-dlp`/`ffmpeg` for music; optional network sources.
No new build system introduced. No secrets in source.

---

## Follow-up fixes — 2026-12-04

* Added an English/Russian selector to the standalone **Music** and **Tab** settings. It uses the
  existing per-edition settings file, so the chosen language persists across restarts. The shared
  Russian dictionary now covers the main navigation, page headings, key settings and common Tab
  controls.
* Fixed the Music Island's dark rectangle at its source: eframe 0.29's OpenGL backend used
  `finalize_window` for transparent child viewports, which discarded Windows' transparency flag on
  affected GL paths. Vendored eframe 0.29 now creates explicitly transparent Windows child
  viewports directly, following the upstream fix. The overlay clear color stays transparent, the
  collapsed view paints only the black pill, and hover is limited to the pill/card. Experimental
  uses the same fix.
* Rebuilt all three Windows release executables and copied them to `dist/`, the Desktop root, and
  the Desktop working folder. `dist/SHA256SUMS.txt` contains the updated hashes.
* This build environment could not access the MinGW resource tools, so these local release files
  were built with `VIBEDROP_SKIP_WINDOWS_RESOURCES=1`. The apps retain their functionality, but
  these particular executables do not embed the Windows icon/version resource. The build script
  supports this opt-in fallback; normal builds still embed those resources. A Windows SDK import
  library was used locally to link the Experimental edition.
* `cargo fmt --all`, `cargo check --release` and optimized builds for all three editions completed.
  The existing Rust suite was not run in this follow-up.

---

## 1. Что было обнаружено в исходном проекте (audit, stage 1)

**Stack:** Rust 1.80+/edition 2021, **egui/eframe 0.29** desktop, **cpal 0.15**, **symphonia 0.5**
(mp3/wav/pcm/isomp4/aac/alac), `global-hotkey`, `reqwest`(rustls,blocking), `serde/serde_json`,
`uuid`, `directories`, `tracing`, `crossbeam-channel`, `rfd`, `url`, `winreg`+`winapi`(Windows),
`rfd`; **no** `windows`/WASAPI crate initially; **no** FFT; **no** lyrics; **no** playlists store.

**Architecture (original):** single package `vibedrop`, **lib + one `vibedrop` bin**; `src/main.rs`
+ a **monolithic `src/app.rs` (~240 KB)**; library `src/library.rs`; settings `src/settings.rs`;
`src/audio/{engine,mixer,routing,cache}.rs`; `src/music/{library,spotify,download,tools,player}.rs`;
`src/{paths,fsutil,errors,protocol,downloader,system,hotkeys,theme,lang,discord,cable,...}.rs`.
141 tests baseline (green).

**Audio engine (existing, kept):** software mixer (sum voices + per-sound gain + master + route
gain ramp + limiter + soft-clip, `MAX_VOICES`, `RetriggerPolicy`, seek), **two outputs** (main +
mic route), worker thread + resampling, sound cache, `Engine::play/play_with_limit/stop/...`,
device list, `configure`, route test; **mic live input** (`LiveInput`, feedback protection);
music reuses the **same engine**. No per-app mixer; no output sample tap; no FFT.

**Soundboard (existing, kept):** `SoundEntry` (id/name/path/duration/source/hotkey/favorite/
added_at/volume/content_hash), `Library`, import (`import_file`, validate WAV/MP3/MP4 + sniff,
duplicate FNV fingerprint, managed copy + never delete user original), rename/remove, favorites,
per-sound volume (0..=2), search, **per-sound global hotkeys + conflict detection + `normalize_hotkey`**,
history (soundboard), atomic JSON + recovery, `soundpad://`/`vibedrop://` safe downloads
(scheme-validated, **SSRF reject private IPs**, size limits, `.part` cleanup, never executed),
download worker. No categories/tags/collections originally.

**Music (existing, kept):** **Spotify track/album link** → metadata (Web API Client Credentials
optional, else public page; covers/titles/artists/metadata; `source`), **SoundCloud first +
YouTube "official audio" fallback** matching duration ±15 s, `yt-dlp`+`ffmpeg`, per-track
status Queued/Downloading/Ready/Failed, album queue, `RepeatMode` Off/All/One, `MusicPlayer`,
`music.json`, `MusicSettings`. No shuffle, no unified multi-source queue, no custom playlists,
no music history, no lyrics, no mini-player, no visualizer, no SoundCloud-first search UI.

**Persistence (existing, kept):** per-user `AppPaths` (`ProjectDirs::from("app","VibeDrop",
"VibeDrop").data_local_dir()`, Windows `%LOCALAPPDATA%\VibeDrop\VibeDrop\data`); `settings.json`,
`library.json`, `history.json`, `music.json`, `sounds/`, `music/`, `logs/`; **atomic** writes;
**tolerant** parse + sanitize + per-field + per-entry recovery + `.corrupt-*`/`.skipped-*` side
files; settings/library/music backup/export/import.

**UI/theme (existing, kept):** classic/midnight/light themes, accent, corner radius, font scale,
panel visibility, cards, toasts, **RU/EN** localization, per-panel, responsive, **drag-and-drop**
sounds, compact-ish transport, single-instance + IPC + `soundpad://` registration, **Discord
Rich Presence**, Windows chrome. No `apply` per-edition yet.

**Hotkeys (existing, kept):** `global-hotkey`, canonical form, conflicts, rebind/remove, mic-mute,
works minimized, released on exit, per-sound + global. No media keys originally.

**Security (existing, kept):** input validation; safe audio import; no arbitrary execution; external
link validation; network error handling; no secrets in source (Spotify secret local); existing
privacy intact; downloader SSRF protection. **No fictitious API integrations.**

---

## 2. Какие архитектурные изменения проведены (stage 2–3)

**Converted to Cargo workspace** `vibedrop2`. Root package `vibedrop` is now **library-only shared
core** (original `src/app.rs` + `src/main.rs` moved out; `crate::`→`vibedrop::`). **No code
copied** between editions. **No stack change.** Safe git baseline + commits; no destructive git;
no overwriting others' uncommitted work. 

**Shared Vibedrop Core** (`src/`): Audio Engine; **new `audio::tap` `SampleRing` real-time output
tap** (`Mixer::set_tap`, `Engine::tap/output/main_tap`); Soundboard; Music; Visualizer; Lyrics;
Volume Mixer; **`edition`**; settings; **`paths` shared-root + per-edition + migration**; hotkeys;
logging/errors; protocol/downloader; system; theme/lang; discord; cable.

**Independent modules** (Cargo **feature flags** + `#[cfg(feature=...)]`; lightweight editions
**do not compile/load** unneeded modules): `soundboard`; `music`; `visualizer`; `lyrics`;
`volume-mixer`. Core features `default=[soundboard,music,visualizer,lyrics,volume-mixer]`.

**Three app crates** (`members=["crates/*"]`): `vibedrop-experimental`, `vibedrop-tab`,
`vibedrop-music`. Each `[[bin]]`, standalone. **Own information architecture** per edition (not
the same UI with hidden buttons). **`Edition`** enum + `EditionFeatures`.

**Justification for changes:** original single monolith can't build three standalone apps nor
not-load-unneeded-modules; minimal additive refactor keeps everything working (tests stayed green).

---

## 3. Какие функции реализованы

### Shared core additions
* `Edition`, `EditionFeatures`, per-edition instance name/IPC port, per-edition settings name.
* **Soundboard**: `category`, `tags`, `collections`, `Library.categories`, `SoundFilter`,
  `SoundSort`, `CompactMode`, `SoundboardExt` (add/remove tag, set category, collection CRUD,
  membership, rename/delete collection, purge), `normalize_tag`, `visible_sounds`, `all_tags`,
  `all_categories`. (Existing favorites/hotkeys/volume/import kept.)
* **Music queue**: `MusicPlayer` + **shuffle** (Fisher-Yates, keep current first), **enqueue**,
  `enqueue_next`, `enqueue_many`, `move_queue`, `remove_queue`, `queue_snapshot`, `restore_queue`,
  `queue_to_json`, repeat (existing), persistence-ready. (Unified multi-source = any track ids in
  music library + local.)
* **Custom Playlists**: `Playlist`, `PlaylistLibrary` create/rename/delete/add/remove/reorder,
  `playlists.json`, purge. (Music edition + Experimental-core.)
* **Music History**: `MusicHistory`, `MusicHistoryEntry`, timestamps, quick replay, dedup
  recently-played, `music_history.json`, `format_time`.
* **Audio Visualizer**: `Visualizer`, `VisualMode` (SpectrumBars/SpectrumFilled/Waveform/
  RadialSpectrum/VuMeter/Combined), **FFT** (radix-2), real `SampleRing` input, spectrum bands,
  waveform downsample, RMS/peak, **sensitivity**, smoothing (attack/release), cheap budget;
  **real playing signal**, not canned.
* **Lyrics**: `Lyrics`, `LyricLine`, `LyricsSource`, **LRC parser** (synced + plain + offset +
  multi-timestamp + metadata skip), `active_line`, `LyricsCache`, `LyricsProvider`, **LRCLIB**
  (legal, no key) `fetch` + `search`, `local_sidecar` (`.lrc`/`.txt`), `fetch_lyrics`
  (cache→sidecar→provider), **`search_by_lyrics`**, `LyricMatch`. **Never invents lyrics**;
  returns `None`/empty if not found. Cached.
* **Volume Mixer**: `AudioSession`, `SessionState`, `VolumeMixer`, `platform_mixer`, `clamp_volume`;
  **Windows WASAPI** adapter (`windows` 0.58): `MMDeviceEnumerator`→`IAudioSessionManager2`→
  `IAudioSessionControl(2)`→`ISimpleAudioVolume`, per-app volume + mute, list refresh, process
  exit handling, expired-session filtering; `COM` init; **non-Windows honest `Unsupported`**.
* `audio::tap::SampleRing`.
* `AppPaths::migrate`, `for_edition`, per-edition settings, shared/lock files, `DATA_VERSION=2`.

### Vibedrop Experimental (full hub; original app preserved + extended)
All original Soundboard + Music + hotkeys + history + themes + soundpad + dual output + mic +
Discord preserved. Added: **Shuffle** chip; **floating mini-player** (separate `show_viewport_immediate`
window, always-on-top, minimal resources); **Volume Mixer page** (`Page::Mixer`); **global media
hotkeys** (Ctrl+Alt+Space/→/←/↑/↓, configurable, work minimized); **Audio Visualizer** on music
(real engine tap); shared `music`,`visualizer`,`lyrics`,`volume-mixer`,`soundboard` modules
compiled in. Per-edition settings + migration + per-edition instance. 

### Vibedrop Tab (soundboard-only; lightweight)
`music`/`lyrics`/`visualizer` **not compiled**. Own IA. Full soundboard: pads; categories; custom
collections; favorites; search; tags; **global hotkeys** (+set/clear +conflict); **real rename
dialog**; delete; **simultaneous playback**; per-sound volume; **import audio**; **drag-and-drop**;
**compact/ultra-compact**; **output + input device** settings + rescan; mic-route; **per-app
Volume Mixer** (if supported); **drag files**; master; stop-all; status. Shared data root +
per-edition settings. No music player/playlists/history.

### Vibedrop Music (music-only; modern player)
Own IA. **Sidebar nav** (Home/Search/Library/Playlists/History/Queue/Settings); **modern home**
(Recently Played/Recommended/Recently Added/Your Playlists/Favorite Tracks; "Recommended" derived
from your library/history, no fabricated external data; Trending/New Discoveries represented
honestly, no external fabricated source); **music search** (title/artist/album/keywords) +
**separate search-by-lyrics**; **Spotify link import** preserved; **SoundCloud + YouTube
download** preserved; **unified queue** + shuffle + repeat + next/prev + volume + reorder +
remove + snapshot; **custom playlists**; **favorites**; **history + replay**; **artist/album
pages** (album list + artist filter); **queue**; **recommendations**; **Lyrics panel** (synced +
plain + cache + **search-by-lyrics + add-to-playlist**: a real matching local track is added
straight into the custom playlist; when only the source URL is known the match is registered as a
queued download and added to the playlist right away, becoming playable when the download
finishes; potential matches are not guaranteed; nothing invented**); **Audio Visualizer**; **floating
mini-player** (separate window,
cover when available, title/artist, play/pause, next/prev, volume, always-on-top, low resources);
**global media hotkeys**; bottom playback bar (cover/title/artist/progress/time/volume/shuffle/
repeat/lyrics/mini); **always-on-top**; no soundboard requirement; independent settings; shared
data.

### Search-by-lyrics (separate feature)
`lyrics::search_by_lyrics` + LRCLIB `/api/search`; real legal source; potential matches (not
guaranteed); title/artist/(album); nothing fabricated; add real matching track to custom playlist;
preview/original-source preserved where the music source provides it. **Documented limitation**
(see §6): LRCLIB provides lyrics/title/artist, not audio or cover; cover/preview come from the
music source (SoundCloud/YouTube/Spotify/local) and are not invented; full audio search requires
`yt-dlp`+`ffmpeg` + network.

### Existing **TapTone/Vibedrop** capabilities preserved
No working feature removed; all original soundboard/music/hotkey/routing/soundpad/mic/Discord/
theme/lang/data-preservation kept. `soundpad://`/`vibedrop://`, mic route, VB-CABLE, etc.

---

## 4. Какие существующие функции сохранены
See §1 + §3. Nothing deleted. Data formats backward-compatible (`serde(default)` + tolerant +
recover; `settings.json`/`library.json`/`music.json`/`history.json` names; original audio
untouched; only VibeDrop-managed copies ever removed; per-edition is additive). 

---

## 5. Какие тесты пройдены
* `cargo fmt --all` ✓; `cargo check --workspace --all-targets` ✓ exit 0; `cargo clippy
  --workspace --all-targets` ✓ exit 0 (no errors; only pre-existing core lints);
* `cargo test --workspace` ✓ **223 passed, 0 failed** (original 141 + new: edition, paths/
  migration, soundboard tags/collections, tap, visualizer FFT/spectrum/real-signal, lyrics
  LRC/cache/no-invention, volume-mixer, music playlists + history + shuffle/queue, real-cover
  resolution, local cover cache, etc.);
* `cargo build --release --workspace` ✓; **three standalone release executables** produced;
* `cargo build -p vibedrop-tab --no-default-features` equivalent ✓ (tab builds without music);
  verified `vibedrop-tab` does not compile `music`.
* Audio/mixer/routing/settings/library/downloader/protocol/lang tests unchanged & green.

## 6. Какие тесты не пройдены / ограничения (honest)
* **No real-audio hardware test on this machine**: engine logic + unit tests green, but audible
  playback / real WASAPI session listing on Windows with running audio apps was not executed here.
* **Windows WASAPI volume mixer**: implemented with `windows` 0.58 WASAPI; **not verified against
  live Windows audio sessions** on this host; non-Windows returns honest `Unsupported`.
  Requires Windows + WASAPI; processes exiting between refresh are handled best-effort.
* **Lyrics/online sources** need network; **LRCLIB** has no audio + no cover; cover/preview come
  from music source; synced lyrics only when LRCLIB/sidecar provides; **nothing invented**;
  offline → `None`.
* **Music downloads** require external `yt-dlp` + `ffmpeg`; **Spotify** full audio still via
  SoundCloud/YouTube matching (unchanged; no DRM/auth/paywall bypass); no streaming service
  secrets; `Spotify Client Secret` stored locally only.
* **"Trending"/"New Discoveries"**: shown honestly from your library/history; no fabricated
  external trending feed; recommendations derived from your data.
* **Mini-player / music island**: real separate viewport + always-on-top; verified compiling and
  launching, **not visually acceptance-tested**. The island is centered using the current
  monitor’s size; on multi-monitor setups with a non-zero monitor origin it may open on the primary
  monitor’s top centre. Hover-to-expand is the only interaction state (no drag-to-reposition).
* **Lyric search / lyrics fetch is synchronous** in the UI thread (LRCLIB request). On a slow or
  blocked network the window can freeze until the HTTP timeout; results are cached per track, and
  failures return “no lyrics” rather than invented text.
* **GUI visual quality** (spacing, contrast, DPI scaling, font rendering) was not validated on a
  real display in this environment; only compilation, unit tests and process startup were verified.
* **Simultaneous editions**: per-edition instance + per-edition settings + atomic shared writes;
  **last-writer-wins** on a shared file if two editions edit the *same* shared record at the exact
  same time (no full cross-process merge). No corruption; nothing lost on disk.
* **Performance**: not numerically profiled on hardware here (see §7); architecture designed for
  it.
* Original project's own documented limitations (Linux not runtime-tested, Android not packaged,
  etc.) remain.

---

## 7. Результаты проверки производительности
Not numerically measured on this hardware; **not claimed**. Design ensures low cost:
* Lightweight editions **compile out + don't load** unneeded modules; no extra processes;
  Tab binary smallest (~6.9 MB) < Music (~9.7 MB) < Experimental (~11.1 MB).
* Single shared audio engine; no per-track extra threads; bounded voice count; small sound cache;
  `LIVE` primed; mixing allocation-free.
* Visualizer: one FFT (≤1024) per frame + downsample + smoothing; separate cheap render budget;
  idle apps request slow repaint (Experimental `33/250 ms`, Tab `100 ms`, Music `80 ms`); no
  prepared animation.
* Mini-player minimal; no extra window when off; lyrics/visualizer no busy loop.
* Persistence atomic; no memory leaks (no `mem::forget`, bounded rings/caches, `Arc`; cleanup;
  no unbounded background ops); `cargo clippy` clean.
* (Honest: numbers like CPU/RSS/fps not measured on a target device.)

---

## 8. SHA256 итоговых сборок + расположение

Built `cargo build --release --workspace`. Location: **`C:\Users\kolok\Downloads\vibedrop\dist\`**
(also `target\release\`). `dist\SHA256SUMS.txt`.

```
SHA256                                                             FILE
BAD7742E3AA11DD8F8E633478340BE2B73626F2F6F926718C3C7E479149358B0   vibedrop-experimental.exe
6A15DA9FC31E96CE605E5DD0FA73152D469C1E2DCA9F44081CE61515BD79C40A   vibedrop-tab.exe
D36F5E3B5DA95A4826D061FACBE21339218ED70BE908779A5E9B93EC79C06180   vibedrop-music.exe
```

**Apps:** `vibedrop-experimental.exe`, `vibedrop-tab.exe`, `vibedrop-music.exe`. 
**Source:** `C:\Users\kolok\Downloads\vibedrop`. 
**Architecture:** `docs/ARCHITECTURE.md`. 
**Baseline safe point:** git `a2feafc`; modernized `bd7ce2c`.

---

## 9. Order of work done
Stage 1 audit (repo/docs/source/tests) → Stage 2 architecture plan → Stage 3 workspace refactor +
shared Vibedrop Core + non-destructive migration → Stage 4 three editions → Stage 5 new features
(unified queue/shuffle/mini-player/visualizer/lyrics/playlists/history/media hotkeys/search-by-
lyrics/volume mixer/soundboard categories+tags+collections) → Stage 6 `fmt`/`clippy`/`test`/
release/3 executables/SHA256 → Stage 7 UI rework (covers, edition identities, music island,
title + lyric search, Tab/Music information architecture) and a fresh release of all three
executables. Nothing was left as a stub; unfinished items are honestly listed in §6.

---

## 10. UI rework (stage 7) — what actually changed

### Real cover art (no placeholders pretending to be art)
* `MusicAlbum::cover()` resolution order: stored `cover_url` → `<track-id>.jpg/.png/.webp` written
  by `yt-dlp` → conventional artwork names (`cover`, `folder`, `front`, `artwork`, `album`, `thumb`)
  → the only image in the folder → neutral “music note” placeholder.
* Bare Windows paths are converted to `file://` URIs (`theme::resolve_cover_uri`); `http(s)`,
  `data:` and `file:` references pass through unchanged. `egui_extras` image loaders are installed
  in all three editions.
* Local cover cache: missing remote artwork downloaded once into the shared `data/covers/` dir
  and stored as a local `file://` URI (`src/music/covers.rs` + new `AppPaths.covers_dir`); `egui_extras`
  `file` loader + JPEG/WebP/GIF decoders enabled in all editions (bare `image` default decoded PNG only,
  so JPEG covers failed into the red broken-image icon); `theme::cover` falls back to the neutral
  placeholder when the loader reports an error (never fabricates art).
* `yt-dlp` downloads now include `--write-thumbnail --convert-thumbnails jpg`, so newly imported
  albums get real artwork next to the cached MP3.
* Covers are used in: Experimental album list + selected-album header + player card + island;
  Music home hero/shelves, track rows, player bar, queue, lyrics panel, mini player, island;
  Tab intentionally has no music covers (it does not compile the music module).

### Two edition identities (both inside the shared design system)
* **Music** — near-black surfaces (`#0A0A0D`), warm amber accent (`#FFD24A`), green secondary
  (`#1ED760`), 12 px corner radius, 15 pt base font (`theme::apply_music`). Yandex Music warmth +
  Spotify familiarity without copying either product.
* **Tab** — deep midnight blue (`#0A101D`), violet accent (`#8B7CFF`), teal secondary
  (`#4FD1C5`), 14 px radius (`theme::apply_tab`). Personal, not a recolored soundboard.
* Experimental keeps the existing user-selected palette; only the shared helpers were extended.

### Vibedrop Music — own information architecture
Sidebar 244 px (Home, Search, Library, Playlists, History, Queue, Settings, playlist list, live
spectrum); top bar with global search + Lyrics/Mini toggles; Home (featured hero, recently played,
favorites, new albums, “for you”, playlists); Search with Title/Artist/Album/Keywords/Lyrics modes;
Library (Favorites, Recently added, Albums grid, Artists); Playlists (create/play/delete, track
rows); History; Queue (reorder/remove); Settings (playback, island, yt-dlp/ffmpeg, Spotify
credentials, visualizer, data); 96 px player bar with real cover, shuffle/prev/play/next/repeat,
seek, volume, favorite star, queue shortcut; collapsible lyrics panel with synchronized active
line; borderless always-on-top mini player.

### Vibedrop Tab — simply beautiful soundboard
Sidebar (All sounds, Favorites, collections, categories, tag chips, New collection), header with
search, master volume, sort (Name/Newest/Oldest/Duration/Most played/Category), Add sounds, Stop
all, Mixer/Settings toggles and compact modes; painted pad tiles with play/pause badge, favorite
star, hotkey chip, category, right-click menu (play, favorite, rename, hotkey, tags, per-sound
volume, delete); mixer and settings side panels; 30 px status strip. No music modules compiled.

### Music island (Experimental + Music)
Borderless, transparent, always-on-top, taskbar-hidden viewport positioned at the top centre of
the monitor (`theme::top_center_position` + `theme::overlay_viewport`), 404×122. Collapsed state is now
just a hairline notch (~168×30, transparent fill, no caption, no background) that opens on hover
to the 380×112 expanded pill (real artwork + artist, previous/play-pause/next, repeat, seek);
hidden when nothing is playing; enabled in Settings (Music + Experimental; user setting restored
to off after smoke test). The drag-over drop overlay no longer paints a full-screen black scrim
(accent frame + hint only); the collapsed notch shadow was softened to hairline-level alpha so no
dark rectangle stays behind the transparent notch.

### Search
* **By title** — filters the library on every page (album/track/artist), including Experimental’s
  album list and Music’s search modes.
* **By lyric fragment** — LRCLIB `search_by_lyrics` from Experimental (Music page search card) and
  Music (Search page + lyrics panel). Results are honest provider matches; “Play” only appears when
  the exact title+artist exists locally, otherwise “not in your library”; nothing is invented.

### Experimental additions
Real covers everywhere in the Music page, selected-album artwork, a Lyrics toggle with synced/
plain panel + cache + provenance, title/lyric search, Mini toggle, and the shared music island.
The Experimental soundboard also exposes smart-library controls: search across names/categories/tags,
filter by favorites/category/tag/collection, sort by name/date/duration/play count/category, create
collections, and assign categories, tags, and collection membership per sound. The visualizer now
keeps its smoothing state between frames, and closing the floating mini-player disables its window
instead of reopening it on the next frame.
Local cover cache downloads missing remote artwork once to `%LOCALAPPDATA%\VibeDrop\VibeDrop\data\covers/<album-id>.jpg`
and stores it as a local `file://` URI (`src/music/covers.rs` + `AppPaths.covers_dir`); `egui_extras`
file loader + JPEG/WebP/GIF decoders enabled (bare `image` default decoded PNG only, which made JPEG
covers fail into the red broken-image icon); `theme::cover` falls back to the neutral placeholder on
loader error (no fabricated art).

### Verification of this stage
`cargo fmt --all`; `cargo check --workspace --all-targets`; `cargo clippy --workspace
--all-targets` (exit 0); `cargo test --workspace` (223 passed); `cargo build --release
--workspace`; all three release executables launched and stayed alive for a 5-second smoke test
(window creation, fonts, image loaders, data load). Visual acceptance (pixel-level layout on a
real monitor) was **not** performed — see §6.
