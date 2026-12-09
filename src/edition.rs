//! Editions: Vibedrop 2.0 ships as **one shared codebase** built into **three standalone apps**.
//!
//! * [`Edition::Experimental`] — full Audio Hub: Soundboard + Music + Visualizer + Lyrics +
//!   Volume Mixer + Mini Player + history + playlists + global media hotkeys.
//! * [`Edition::Tab`] — lightweight standalone **Soundboard only**; no music modules are compiled.
//! * [`Edition::Music`] — standalone **Music Player**; no soundboard-only extras required.
//!
//! The three apps share compatible user-data formats and a shared data root; settings are
//! per-edition; per-edition instance locks allow simultaneous launch; data is migrated, never
//! discarded. See [`crate::paths::AppPaths`].

use serde::{Deserialize, Serialize};

/// Which standalone edition this binary is.
#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Edition {
    /// Full Audio Hub: Soundboard + Music + everything.
    #[default]
    Experimental,
    /// Lightweight Soundboard-only edition.
    Tab,
    /// Standalone Music Player edition.
    Music,
}

impl Edition {
    /// Human-facing app title.
    pub fn title(self) -> &'static str {
        match self {
            Edition::Experimental => "Vibedrop Experimental",
            Edition::Tab => "Vibedrop Tab",
            Edition::Music => "Vibedrop Music",
        }
    }

    /// Stable short id used for settings file names, instance locks and logs.
    pub fn id(self) -> &'static str {
        match self {
            Edition::Experimental => "experimental",
            Edition::Tab => "tab",
            Edition::Music => "music",
        }
    }

    /// Window title (also used to find the window for Windows chrome).
    pub fn window_title(self) -> &'static str {
        self.title()
    }

    /// Read edition from `VIBEDROP_EDITION` env or `--edition <id>`; default `Experimental`.
    pub fn from_args_env() -> Edition {
        if let Ok(v) = std::env::var("VIBEDROP_EDITION") {
            if let Some(e) = Edition::parse(&v) {
                return e;
            }
        }
        let mut args = std::env::args().skip(1);
        while let Some(a) = args.next() {
            if a == "--edition" {
                if let Some(v) = args.next() {
                    if let Some(e) = Edition::parse(&v) {
                        return e;
                    }
                }
            } else if let Some(v) = a.strip_prefix("--edition=") {
                if let Some(e) = Edition::parse(v) {
                    return e;
                }
            }
        }
        Edition::Experimental
    }

    pub fn parse(s: &str) -> Option<Edition> {
        match s.trim().to_ascii_lowercase().as_str() {
            "experimental" | "vibedrop-experimental" | "hub" => Some(Edition::Experimental),
            "tab" | "vibedrop-tab" | "soundboard" => Some(Edition::Tab),
            "music" | "vibedrop-music" => Some(Edition::Music),
            _ => None,
        }
    }

    /// What this edition includes. Lightweight editions do **not** load unneeded modules.
    pub fn features(self) -> EditionFeatures {
        match self {
            Edition::Experimental => EditionFeatures {
                soundboard: true,
                music: true,
                visualizer: true,
                lyrics: true,
                volume_mixer: true,
                mini_player: true,
                music_history: true,
                custom_playlists: true,
                global_media_hotkeys: true,
                compact_mode: true,
                discord_presence: true,
                microphone_route: true,
            },
            Edition::Tab => EditionFeatures {
                soundboard: true,
                music: false,
                visualizer: false,
                lyrics: false,
                volume_mixer: true, // "audio sessions, if supported by the OS"
                mini_player: false,
                music_history: false,
                custom_playlists: false, // soundboard collections, not music playlists
                global_media_hotkeys: false,
                compact_mode: true,
                discord_presence: true,
                microphone_route: true,
            },
            Edition::Music => EditionFeatures {
                soundboard: false,
                music: true,
                visualizer: true,
                lyrics: true,
                volume_mixer: false,
                mini_player: true,
                music_history: true,
                custom_playlists: true,
                global_media_hotkeys: true,
                compact_mode: false,
                discord_presence: true,
                microphone_route: false,
            },
        }
    }

    /// Single-instance lock name; distinct per edition so editions can run simultaneously.
    pub fn instance_name(self) -> String {
        format!("vibedrop-{}", self.id())
    }

    /// Per-edition settings file name; shared data lives at the data root.
    pub fn settings_file_name(self) -> String {
        match self {
            // Backwards compatible: the original single app used `settings.json`.
            Edition::Experimental => "settings.json".to_string(),
            other => format!("settings.{}.json", other.id()),
        }
    }
}

/// Feature set of an edition (compile-time modules + runtime surfaces).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct EditionFeatures {
    pub soundboard: bool,
    pub music: bool,
    pub visualizer: bool,
    pub lyrics: bool,
    pub volume_mixer: bool,
    pub mini_player: bool,
    pub music_history: bool,
    pub custom_playlists: bool,
    pub global_media_hotkeys: bool,
    pub compact_mode: bool,
    pub discord_presence: bool,
    pub microphone_route: bool,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tab_has_no_music() {
        assert!(!Edition::Tab.features().music);
        assert!(Edition::Tab.features().soundboard);
    }

    #[test]
    fn music_has_no_soundboard_requirement() {
        assert!(Edition::Music.features().music);
    }

    #[test]
    fn experimental_has_everything() {
        let f = Edition::Experimental.features();
        assert!(f.soundboard && f.music && f.visualizer && f.lyrics && f.volume_mixer && f.mini_player);
    }

    #[test]
    fn distinct_instance_names() {
        assert_ne!(Edition::Tab.instance_name(), Edition::Music.instance_name());
        assert_ne!(Edition::Experimental.instance_name(), Edition::Tab.instance_name());
    }

    #[test]
    fn experimental_keeps_settings_json_name() {
        assert_eq!(Edition::Experimental.settings_file_name(), "settings.json");
    }

    #[test]
    fn parse_roundtrip() {
        assert_eq!(Edition::parse("tab"), Some(Edition::Tab));
        assert_eq!(Edition::parse("VIBEDROP-MUSIC"), Some(Edition::Music));
        assert_eq!(Edition::parse("nope"), None);
    }
}
