//! Locations of all per-user data. Nothing is ever written to the current directory.

use directories::ProjectDirs;
use std::ffi::OsString;
use std::io;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone)]
pub struct AppPaths {
    pub root: PathBuf,
    pub settings_file: PathBuf,
    pub library_file: PathBuf,
    /// Recently played sounds (kept between sessions).
    pub history_file: PathBuf,
    /// Music albums and their download state.
    pub music_file: PathBuf,
    /// VibeDrop-managed copies of imported and downloaded sounds.
    pub sounds_dir: PathBuf,
    /// Cached audio of the Music section (kept apart from soundboard sounds).
    pub music_dir: PathBuf,
    pub logs_dir: PathBuf,
}

impl AppPaths {
    pub fn from_root(root: impl Into<PathBuf>) -> Self {
        let root: PathBuf = root.into();
        Self {
            settings_file: root.join("settings.json"),
            library_file: root.join("library.json"),
            history_file: root.join("history.json"),
            music_file: root.join("music.json"),
            sounds_dir: root.join("sounds"),
            music_dir: root.join("music"),
            logs_dir: root.join("logs"),
            root,
        }
    }

    /// Standard per-user location (on Windows: `%LOCALAPPDATA%\VibeDrop\VibeDrop\data`).
    pub fn discover() -> Option<Self> {
        ProjectDirs::from("app", "VibeDrop", "VibeDrop").map(|d| Self::from_root(d.data_local_dir()))
    }

    pub fn ensure_dirs(&self) -> io::Result<()> {
        for dir in [&self.root, &self.sounds_dir, &self.music_dir, &self.logs_dir] {
            std::fs::create_dir_all(dir)?;
        }
        Ok(())
    }

    pub fn root(&self) -> &Path {
        &self.root
    }

    /// `--portable` keeps all data next to the executable (a `VibeDrop-data` folder), so the
    /// program can live on a USB stick without touching the user profile.
    pub fn has_portable_flag<I: IntoIterator<Item = OsString>>(args: I) -> bool {
        args.into_iter()
            .filter_map(|a| a.into_string().ok())
            .any(|a| a == "--portable" || a == "-p")
    }

    pub fn portable_root(exe: &Path) -> PathBuf {
        let dir = exe.parent().unwrap_or_else(|| Path::new("."));
        dir.join("VibeDrop-data")
    }
}
