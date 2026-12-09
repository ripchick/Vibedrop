//! Music listening history (feature `music`).
//!
//! Records each played track with **date and time**, supports **quick replay**, persists as
//! `music_history.json`, shared across editions, non-destructive, capped. Compatible & separate
//! from the soundboard history.

use crate::errors::StorageError;
use crate::fsutil::{load_json, save_json, LoadStatus};
use serde::{Deserialize, Serialize};
use std::path::Path;

pub const HISTORY_MAX: usize = 1000;

/// One listening event.
#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq)]
pub struct MusicHistoryEntry {
    /// Track id (music library).
    pub track_id: String,
    pub title: String,
    pub artist: String,
    #[serde(default)]
    pub album: String,
    /// Unix seconds when playback started.
    pub at: u64,
    /// Source (`soundcloud`, `youtube`, `spotify`, `local`, ...).
    #[serde(default)]
    pub source: Option<String>,
    /// Cached audio path for quick replay, if available.
    #[serde(default)]
    pub path: Option<std::path::PathBuf>,
    /// Cover art URL.
    #[serde(default)]
    pub cover_url: Option<String>,
}

/// Music history list.
#[derive(Serialize, Deserialize, Clone, Debug, Default)]
pub struct MusicHistory {
    #[serde(default)]
    pub version: u32,
    #[serde(default)]
    pub entries: Vec<MusicHistoryEntry>,
}

impl MusicHistory {
    pub fn load(path: &Path) -> Result<(MusicHistory, LoadStatus), StorageError> {
        let (value, status) = load_json(path)?;
        match value {
            serde_json::Value::Object(_) => Ok((serde_json::from_value(value).unwrap_or_default(), status)),
            serde_json::Value::Null => Ok((MusicHistory::default(), status)),
            _ => Ok((MusicHistory::default(), status)),
        }
    }

    pub fn save(&self, path: &Path) -> Result<(), StorageError> {
        save_json(path, self)
    }

    /// Record a play (most recent first). Caps length. Returns nothing; caller persists.
    pub fn record(&mut self, entry: MusicHistoryEntry) {
        self.entries.insert(0, entry);
        self.entries.truncate(HISTORY_MAX);
    }

    /// Most recent first.
    pub fn recent(&self, n: usize) -> &[MusicHistoryEntry] {
        &self.entries[..self.entries.len().min(n)]
    }

    /// Quick replay target: latest occurrence of a track.
    pub fn find(&self, track_id: &str) -> Option<&MusicHistoryEntry> {
        self.entries.iter().find(|e| e.track_id == track_id)
    }

    /// Recently played tracks, deduped by track id, most recent first.
    pub fn recently_played(&self, n: usize) -> Vec<&MusicHistoryEntry> {
        let mut seen = std::collections::HashSet::new();
        let mut out = Vec::new();
        for e in &self.entries {
            if seen.insert(e.track_id.clone()) {
                out.push(e);
                if out.len() >= n {
                    break;
                }
            }
        }
        out
    }

    /// Format a unix timestamp for display. (UTC; no external tz dependency.)
    pub fn format_time(at: u64) -> String {
        // civil-from-days algorithm; honest UTC rendering.
        let days = (at / 86_400) as i64;
        let secs = at % 86_400;
        let (y, m, d) = civil_from_days(days);
        format!("{y:04}-{m:02}-{d:02} {:02}:{:02}", secs / 3600, (secs % 3600) / 60)
    }
}

fn civil_from_days(z: i64) -> (i64, u32, u32) {
    let z = z + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = (z - era * 146_097) as u64;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe as i64 + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let m = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
    (if m <= 2 { y + 1 } else { y }, m, d)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn e(id: &str, at: u64) -> MusicHistoryEntry {
        MusicHistoryEntry {
            track_id: id.into(),
            title: id.into(),
            artist: "a".into(),
            at,
            ..Default::default()
        }
    }

    #[test]
    fn records_most_recent_first_and_dedupes() {
        let mut h = MusicHistory::default();
        h.record(e("a", 1));
        h.record(e("b", 2));
        h.record(e("a", 3));
        assert_eq!(h.entries.len(), 3);
        assert_eq!(h.recent(1)[0].track_id, "a");
        let rp = h.recently_played(10);
        assert_eq!(rp.len(), 2);
        assert_eq!(rp[0].track_id, "a");
    }

    #[test]
    fn quick_replay_find() {
        let mut h = MusicHistory::default();
        h.record(e("song", 100));
        assert!(h.find("song").is_some());
        assert!(h.find("nope").is_none());
    }

    #[test]
    fn time_format() {
        // 2024-01-02 03:04 UTC = 1704164640
        assert_eq!(MusicHistory::format_time(1_704_164_640), "2024-01-02 03:04");
    }

    #[test]
    fn persistence_roundtrip() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("music_history.json");
        let mut h = MusicHistory::default();
        h.record(e("x", 1));
        h.save(&path).unwrap();
        let (loaded, _) = MusicHistory::load(&path).unwrap();
        assert_eq!(loaded.entries.len(), 1);
    }
}
