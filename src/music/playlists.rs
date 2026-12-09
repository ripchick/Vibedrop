//! Custom music playlists (feature `music`).
//!
//! Create, rename, delete; add/remove tracks; reorder. Persisted as `playlists.json`, shared
//! across editions, **compatible** and non-destructive. Playlists reference [`MusicTrack`] ids
//! from the music library (and may hold ad-hoc local tracks added from any supported source).

use crate::errors::StorageError;
use crate::fsutil::{load_json, save_json, LoadStatus};
use serde::{Deserialize, Serialize};
use std::path::Path;

/// One custom playlist.
#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq)]
pub struct Playlist {
    pub id: String,
    pub name: String,
    #[serde(default)]
    pub track_ids: Vec<String>,
    #[serde(default)]
    pub created_at: u64,
    #[serde(default)]
    pub updated_at: u64,
}

impl Playlist {
    pub fn new(name: impl Into<String>, now: u64) -> Playlist {
        Playlist {
            id: uuid::Uuid::new_v4().to_string(),
            name: name.into(),
            track_ids: Vec::new(),
            created_at: now,
            updated_at: now,
        }
    }
}

/// All custom playlists.
#[derive(Serialize, Deserialize, Clone, Debug, Default)]
pub struct PlaylistLibrary {
    #[serde(default)]
    pub version: u32,
    #[serde(default)]
    pub playlists: Vec<Playlist>,
}

impl PlaylistLibrary {
    pub fn load(path: &Path) -> Result<(PlaylistLibrary, LoadStatus), StorageError> {
        let (value, status) = load_json(path)?;
        match value {
            serde_json::Value::Object(_) => Ok((serde_json::from_value(value).unwrap_or_default(), status)),
            serde_json::Value::Null => Ok((PlaylistLibrary::default(), status)),
            _ => Ok((PlaylistLibrary::default(), status)),
        }
    }

    pub fn save(&self, path: &Path) -> Result<(), StorageError> {
        save_json(path, self)
    }

    /// Create a playlist; returns its id.
    pub fn create(&mut self, name: &str, now: u64) -> String {
        let p = Playlist::new(name.trim(), now);
        let id = p.id.clone();
        self.playlists.push(p);
        id
    }

    pub fn rename(&mut self, id: &str, name: &str, now: u64) -> bool {
        let Some(p) = self.playlists.iter_mut().find(|p| p.id == id) else {
            return false;
        };
        let n = name.trim();
        if n.is_empty() {
            return false;
        }
        p.name = n.to_string();
        p.updated_at = now;
        true
    }

    pub fn delete(&mut self, id: &str) -> bool {
        let before = self.playlists.len();
        self.playlists.retain(|p| p.id != id);
        self.playlists.len() != before
    }

    pub fn get(&self, id: &str) -> Option<&Playlist> {
        self.playlists.iter().find(|p| p.id == id)
    }

    pub fn add_track(&mut self, playlist_id: &str, track_id: &str, now: u64) -> bool {
        let Some(p) = self.playlists.iter_mut().find(|p| p.id == playlist_id) else {
            return false;
        };
        if p.track_ids.iter().any(|t| t == track_id) {
            return false;
        }
        p.track_ids.push(track_id.to_string());
        p.updated_at = now;
        true
    }

    pub fn remove_track(&mut self, playlist_id: &str, track_id: &str, now: u64) -> bool {
        let Some(p) = self.playlists.iter_mut().find(|p| p.id == playlist_id) else {
            return false;
        };
        let before = p.track_ids.len();
        p.track_ids.retain(|t| t != track_id);
        let changed = p.track_ids.len() != before;
        if changed {
            p.updated_at = now;
        }
        changed
    }

    /// Move a track within a playlist from `from` to `to` (reorder).
    pub fn move_track(&mut self, playlist_id: &str, from: usize, to: usize, now: u64) -> bool {
        let Some(p) = self.playlists.iter_mut().find(|p| p.id == playlist_id) else {
            return false;
        };
        if from >= p.track_ids.len() || to >= p.track_ids.len() || from == to {
            return false;
        }
        let t = p.track_ids.remove(from);
        p.track_ids.insert(to, t);
        p.updated_at = now;
        true
    }

    /// Remove a track id from every playlist (e.g. when a track is removed from the library).
    pub fn purge_track(&mut self, track_id: &str) {
        for p in self.playlists.iter_mut() {
            p.track_ids.retain(|t| t != track_id);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn crud_and_reorder() {
        let mut lib = PlaylistLibrary::default();
        let id = lib.create("Mix", 1);
        assert!(lib.rename(&id, "My Mix", 2));
        assert!(lib.add_track(&id, "a", 3));
        assert!(lib.add_track(&id, "b", 4));
        assert!(lib.add_track(&id, "c", 5));
        assert!(!lib.add_track(&id, "a", 6)); // dup rejected
        assert!(lib.move_track(&id, 0, 2, 7));
        assert_eq!(lib.get(&id).unwrap().track_ids, vec!["b", "c", "a"]);
        assert!(lib.remove_track(&id, "c", 8));
        assert_eq!(lib.get(&id).unwrap().track_ids, vec!["b", "a"]);
        assert!(lib.delete(&id));
        assert!(lib.playlists.is_empty());
    }

    #[test]
    fn persistence_roundtrip() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("playlists.json");
        let mut lib = PlaylistLibrary::default();
        let id = lib.create("P", 1);
        lib.add_track(&id, "t1", 2);
        lib.save(&path).unwrap();
        let (loaded, _) = PlaylistLibrary::load(&path).unwrap();
        assert_eq!(loaded.playlists.len(), 1);
        assert_eq!(loaded.get(&id).unwrap().track_ids, vec!["t1"]);
    }
}
