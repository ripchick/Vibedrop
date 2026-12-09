//! Locations of all per-user data. Nothing is ever written to the current directory.
//!
//! Vibedrop 2.0 shares **one data root** across all three editions with **compatible formats**:
//! sounds, music library, playlists, favorites, history, hotkeys and cached media are shared;
//! **settings are per-edition**; per-edition instance locks avoid conflicts when editions run
//! simultaneously; shared files are written **atomically**; existing VibeDrop data is **migrated,
//! never discarded**. The original `settings.json` / `library.json` / `music.json` names are kept.

use crate::edition::Edition;
use directories::ProjectDirs;
use std::io;
use std::path::{Path, PathBuf};

/// Bump when on-disk schema changes; `migrate` upgrades older data in place (non-destructive).
pub const DATA_VERSION: u32 = 2;

#[derive(Debug, Clone)]
pub struct AppPaths {
    pub root: PathBuf,
    /// Per-edition settings file.
    pub settings_file: PathBuf,
    /// Shared sound library.
    pub library_file: PathBuf,
    /// Recently played sounds (shared, kept between sessions).
    pub history_file: PathBuf,
    /// Music albums and their download state (shared).
    pub music_file: PathBuf,
    /// Custom music playlists (shared).
    pub playlists_file: PathBuf,
    /// Music listening history (shared).
    pub music_history_file: PathBuf,
    /// VibeDrop-managed copies of imported and downloaded sounds (shared).
    pub sounds_dir: PathBuf,
    /// Cached audio of the Music section (shared; kept apart from soundboard sounds).
    pub music_dir: PathBuf,
    /// Cached lyrics (shared).
    pub lyrics_cache_dir: PathBuf,
    /// Cached album artwork downloaded from the import source (shared).
    pub covers_dir: PathBuf,
    pub logs_dir: PathBuf,
    /// Which edition these paths were resolved for.
    pub edition: Edition,
}

impl AppPaths {
    /// Build paths under `root` with shared data + per-edition settings (name = `edition`).
    pub fn from_root(root: impl Into<PathBuf>) -> Self {
        Self::from_root_edition(root, Edition::Experimental)
    }

    pub fn from_root_edition(root: impl Into<PathBuf>, edition: Edition) -> Self {
        let root: PathBuf = root.into();
        let shared_root = root.clone();
        Self {
            settings_file: shared_root.join(edition.settings_file_name()),
            library_file: shared_root.join("library.json"),
            history_file: shared_root.join("history.json"),
            music_file: shared_root.join("music.json"),
            playlists_file: shared_root.join("playlists.json"),
            music_history_file: shared_root.join("music_history.json"),
            sounds_dir: shared_root.join("sounds"),
            music_dir: shared_root.join("music"),
            lyrics_cache_dir: shared_root.join("lyrics_cache"),
            covers_dir: shared_root.join("covers"),
            logs_dir: shared_root.join("logs"),
            root,
            edition,
        }
    }

    /// Standard per-user location (Windows: `%LOCALAPPDATA%\VibeDrop\VibeDrop\data`).
    pub fn discover() -> Option<Self> {
        Self::discover_for_edition(Edition::Experimental)
    }

    /// Per-user location for a specific edition. Shared data root + per-edition settings file.
    pub fn discover_for_edition(edition: Edition) -> Option<Self> {
        ProjectDirs::from("app", "VibeDrop", "VibeDrop").map(|d| Self::from_root_edition(d.data_local_dir(), edition))
    }

    pub fn ensure_dirs(&self) -> io::Result<()> {
        for dir in [
            &self.root,
            &self.sounds_dir,
            &self.music_dir,
            &self.lyrics_cache_dir,
            &self.covers_dir,
            &self.logs_dir,
        ] {
            std::fs::create_dir_all(dir)?;
        }
        Ok(())
    }

    pub fn root(&self) -> &Path {
        &self.root
    }

    /// One-time, **non-destructive** migration from a pre-2.0 (single-app) data folder.
    ///
    /// * shared `library.json` / `music.json` / `history.json` / `sounds` / `music` are reused
    ///   as-is (compatible formats);
    /// * per-edition `settings.<edition>.json` is seeded from `settings.json` if absent;
    /// * a `.vibedrop2-migrated` marker is written; nothing is ever deleted.
    pub fn migrate(&self) -> io::Result<MigrationReport> {
        let mut report = MigrationReport::default();
        std::fs::create_dir_all(&self.root)?;
        let marker = self.root.join(".vibedrop2-migrated");

        // Seed per-edition settings from the shared legacy settings.json (do not remove source).
        let legacy_settings = self.root.join("settings.json");
        if self.settings_file != legacy_settings && !self.settings_file.exists() && legacy_settings.exists() {
            match std::fs::copy(&legacy_settings, &self.settings_file) {
                Ok(_) => report.settings_seeded = true,
                Err(e) => return Err(e),
            }
        }

        // Shared data files: they already use compatible names; nothing to move. Record presence.
        report.library_present = self.library_file.exists();
        report.music_present = self.music_file.exists();
        report.sounds_present = self.sounds_dir.is_dir();

        if !marker.exists() {
            // First migration: write marker. Non-destructive.
            let _ = std::fs::write(&marker, format!("vibedrop2 data version {DATA_VERSION}\n"));
            report.first_migration = true;
        }
        Ok(report)
    }

    /// Switch edition view over the SAME shared root (for "move between editions" without
    /// re-importing). Returns new `AppPaths` with the other edition's settings file.
    pub fn for_edition(&self, edition: Edition) -> AppPaths {
        AppPaths::from_root_edition(&self.root, edition)
    }

    /// Shared root for advisory locking across simultaneously running editions.
    pub fn shared_lock_file(&self) -> PathBuf {
        self.root.join(".vibedrop-shared.lock")
    }

    /// Per-edition instance lock file.
    pub fn edition_lock_file(&self) -> PathBuf {
        self.root.join(format!(".{}.lock", self.edition.instance_name()))
    }
}

/// Result of [`AppPaths::migrate`].
#[derive(Debug, Clone, Default)]
pub struct MigrationReport {
    pub first_migration: bool,
    pub settings_seeded: bool,
    pub library_present: bool,
    pub music_present: bool,
    pub sounds_present: bool,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn per_edition_settings_shared_data() {
        let tmp = tempfile::tempdir().unwrap();
        let p = AppPaths::from_root_edition(tmp.path(), Edition::Tab);
        assert!(p.settings_file.ends_with("settings.tab.json"));
        assert!(p.library_file.ends_with("library.json"));
        assert!(p.music_file.ends_with("music.json"));
        assert_eq!(p.edition, Edition::Tab);
    }

    #[test]
    fn experimental_uses_legacy_settings_name() {
        let tmp = tempfile::tempdir().unwrap();
        let p = AppPaths::from_root_edition(tmp.path(), Edition::Experimental);
        assert!(p.settings_file.ends_with("settings.json"));
    }

    #[test]
    fn migration_seeds_per_edition_settings_and_is_nondestructive() {
        let tmp = tempfile::tempdir().unwrap();
        std::fs::write(tmp.path().join("settings.json"), b"{}").unwrap();
        std::fs::write(tmp.path().join("library.json"), b"{\"version\":1,\"entries\":[]}").unwrap();
        let p = AppPaths::from_root_edition(tmp.path(), Edition::Music);
        p.ensure_dirs().unwrap();
        let report = p.migrate().unwrap();
        assert!(report.settings_seeded);
        assert!(report.library_present);
        assert!(p.settings_file.exists()); // settings.music.json created
        assert!(tmp.path().join("settings.json").exists()); // source kept
        assert!(tmp.path().join("library.json").exists());
        // second run idempotent
        let report2 = p.migrate().unwrap();
        assert!(!report2.settings_seeded);
    }

    #[test]
    fn switching_edition_shares_root() {
        let tmp = tempfile::tempdir().unwrap();
        let a = AppPaths::from_root_edition(tmp.path(), Edition::Tab);
        let b = a.for_edition(Edition::Experimental);
        assert_eq!(a.root, b.root);
        assert_eq!(a.library_file, b.library_file);
        assert_ne!(a.settings_file, b.settings_file);
    }
}
