//! VibeDrop 2.0 shared core library ("Vibedrop Core").
//!
//! One shared technological foundation for all three editions (Vibedrop Experimental, Vibedrop Tab,
//! Vibedrop Music). Non-UI infrastructure lives here; the editions are thin app crates that compose
//! independent functional modules.
//!
//! Module map (independent functional modules):
//! * **Audio Engine** — [`audio`] (mixer, routing, cache, engine) + [`audio::tap`].
//! * **Soundboard** — [`library`] (+ [`soundboard`] helpers) and `vibedrop-soundboard`-style apps.
//! * **Music Player** — [`music`] (feature `music`): library, Spotify, SoundCloud/YouTube download,
//!   unified queue with shuffle/repeat, playlists, history.
//! * **Audio Visualizer** — [`visualizer`] (feature `visualizer`): real-signal spectrum/waveform.
//! * **Lyrics** — [`lyrics`] (feature `lyrics`): current-track lookup, synced (LRC) + plain lyrics and cache.
//! * **Volume Mixer** — [`volume_mixer`] (feature `volume-mixer`): per-app session control.
//!
//! Shared infrastructure: settings ([`settings`]), persistence ([`fsutil`] + [`paths`]),
//! input/output device management ([`audio::engine`] + [`audio::routing`]), global hotkeys
//! ([`hotkeys`]), logging/errors ([`errors`] + tracing), editions ([`edition`]).

pub mod audio;
pub mod cable;
pub mod discord;
pub mod downloader;
pub mod edition;
pub mod errors;
pub mod fsutil;
pub mod hotkeys;
pub mod lang;
pub mod library;
pub mod paths;
pub mod protocol;
pub mod settings;
pub mod soundboard;
pub mod system;
pub mod theme;

/// Music Player module (feature `music`). Not compiled into soundboard-only editions.
#[cfg(feature = "music")]
pub mod music;

/// Audio Visualizer module (feature `visualizer`).
#[cfg(feature = "visualizer")]
pub mod visualizer;

/// Lyrics module (feature `lyrics`).
#[cfg(feature = "lyrics")]
pub mod lyrics;

/// Per-application Volume Mixer module (feature `volume-mixer`).
#[cfg(feature = "volume-mixer")]
pub mod volume_mixer;
