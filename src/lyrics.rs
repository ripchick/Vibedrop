//! Lyrics module (feature `lyrics`).
//!
//! Displays song lyrics **next to the cover or in a panel**. Supports **synchronized (LRC)** lyrics
//! when a source provides timing, **plain-text** lyrics otherwise, **automatic lookup** and
//! **caching**. **Never invents lyrics** — if nothing is found it returns `None`.
//!
//! Legal sources only: **LRCLIB** (free, no API key, https://lrclib.net) and local sidecar
//! `.lrc`/`.txt` files next to the audio. No DRM/auth bypass.

use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

/// One line of a song. `time_ms` is `Some` for synchronized lyrics, `None` for plain.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct LyricLine {
    #[serde(default)]
    pub time_ms: Option<u64>,
    pub text: String,
}

impl LyricLine {
    pub fn synced(time_ms: u64, text: impl Into<String>) -> Self {
        LyricLine {
            time_ms: Some(time_ms),
            text: text.into(),
        }
    }
    pub fn plain(text: impl Into<String>) -> Self {
        LyricLine {
            time_ms: None,
            text: text.into(),
        }
    }
}

/// Where lyrics came from.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum LyricsSource {
    /// Embedded/local file.
    Local,
    /// LRCLIB online database.
    LrcLib,
    /// Sidecar `.lrc`.
    SidecarLrc,
    /// Sidecar plain `.txt`.
    SidecarText,
}

/// Lyrics for a track.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Lyrics {
    /// Lines; `time_ms` present => synchronized.
    pub lines: Vec<LyricLine>,
    /// Plain text version (always provided when known).
    #[serde(default)]
    pub plain: String,
    /// Whether timing is available.
    #[serde(default)]
    pub synced: bool,
    #[serde(default)]
    pub source: Option<LyricsSource>,
    /// Track title (echoed by source).
    #[serde(default)]
    pub title: String,
    /// Artist.
    #[serde(default)]
    pub artist: String,
}

impl Lyrics {
    /// Index of the active line at `position_ms` (for synced display), or `None`.
    pub fn active_line(&self, position_ms: u64) -> Option<usize> {
        if !self.synced {
            return None;
        }
        let mut idx = None;
        for (i, l) in self.lines.iter().enumerate() {
            match l.time_ms {
                Some(t) if t <= position_ms => idx = Some(i),
                _ => {}
            }
        }
        idx
    }

    /// The active synced line text at `position_ms`.
    pub fn active_text(&self, position_ms: u64) -> Option<&str> {
        self.active_line(position_ms).map(|i| self.lines[i].text.as_str())
    }

    pub fn is_empty(&self) -> bool {
        self.lines.is_empty() && self.plain.trim().is_empty()
    }
}

/// Parse an LRC string into synchronized lines. Lines without timestamps are kept as plain lines
/// appended at the end. Supports multiple timestamps per line and `[offset:ms]`.
pub fn parse_lrc(text: &str) -> Lyrics {
    let mut offset_ms: i64 = 0;
    let mut synced: Vec<LyricLine> = Vec::new();
    let mut plain_lines: Vec<String> = Vec::new();

    for raw in text.lines() {
        let line = raw.trim_end_matches('\r');
        // metadata tags
        if let Some(rest) = line.strip_prefix('[') {
            if let Some(end) = rest.find(']') {
                let tag = &rest[..end];
                if let Some(off) = tag.strip_prefix("offset:") {
                    if let Ok(v) = off.trim().parse::<i64>() {
                        offset_ms = v;
                    }
                    continue;
                }
                // [mm:ss.xx] timestamp(s)
                let after = &rest[end + 1..];
                let mut times = Vec::new();
                let mut rest_line = after;
                // collect leading consecutive timestamps
                loop {
                    if rest_line.starts_with('[') {
                        if let Some(e2) = rest_line.find(']') {
                            let t = &rest_line[1..e2];
                            if let Some(ms) = parse_time_tag(t) {
                                times.push(ms);
                                rest_line = &rest_line[e2 + 1..];
                                continue;
                            }
                        }
                    }
                    break;
                }
                // first timestamp is `tag` itself
                if let Some(first) = parse_time_tag(tag) {
                    times.insert(0, first);
                }
                if !times.is_empty() {
                    let text = rest_line.trim().to_string();
                    for t in times {
                        let adj = (t as i64 + offset_ms).max(0) as u64;
                        synced.push(LyricLine::synced(adj, text.clone()));
                    }
                    continue;
                }
                // not a timestamped line; ignore metadata like [ti:], [ar:], [al:]
                if is_metadata_tag(tag) {
                    continue;
                }
            }
        }
        let trimmed = line.trim();
        if !trimmed.is_empty() {
            plain_lines.push(trimmed.to_string());
        }
    }

    synced.sort_by_key(|l| l.time_ms.unwrap_or(0));
    let is_synced = !synced.is_empty();
    let plain = if !plain_lines.is_empty() {
        plain_lines.join("\n")
    } else {
        synced.iter().map(|l| l.text.clone()).collect::<Vec<_>>().join("\n")
    };
    let lines = if is_synced {
        synced
    } else {
        plain_lines.iter().cloned().map(LyricLine::plain).collect()
    };

    Lyrics {
        lines,
        plain,
        synced: is_synced,
        source: None,
        title: String::new(),
        artist: String::new(),
    }
}

fn is_metadata_tag(tag: &str) -> bool {
    let t = tag.split(':').next().unwrap_or("").to_ascii_lowercase();
    matches!(
        t.as_str(),
        "ti" | "ar" | "al" | "au" | "by" | "re" | "ve" | "offset" | "length" | "language" | "lang"
    )
}

/// Parse `[mm:ss.xx]` / `mm:ss.xx` / `mm:ss` into milliseconds.
fn parse_time_tag(tag: &str) -> Option<u64> {
    let tag = tag.trim();
    let mut parts = tag.split(':');
    let min: u64 = parts.next()?.trim().parse().ok()?;
    let sec_part = parts.next()?.trim();
    if parts.next().is_some() {
        return None;
    }
    let (sec, frac_ms) = match sec_part.split_once('.') {
        Some((s, f)) => {
            let s: u64 = s.parse().ok()?;
            // fractional seconds: 1 digit=tenths, 2=hundredths, 3=millis
            let mut f = f.to_string();
            while f.len() < 3 {
                f.push('0');
            }
            let f: u64 = f.chars().take(3).collect::<String>().parse().ok()?;
            (s, f)
        }
        None => (sec_part.parse().ok()?, 0),
    };
    Some(min * 60_000 + sec * 1000 + frac_ms)
}

/// On-disk lyrics cache keyed by `artist\ntitle` (and duration bucket). Never stores invented text.
pub struct LyricsCache {
    dir: PathBuf,
}

impl LyricsCache {
    pub fn new(dir: impl Into<PathBuf>) -> Self {
        let dir = dir.into();
        let _ = std::fs::create_dir_all(&dir);
        LyricsCache { dir }
    }

    fn key(artist: &str, title: &str) -> String {
        let norm = |s: &str| {
            s.chars()
                .filter(|c| c.is_alphanumeric())
                .flat_map(|c| c.to_lowercase())
                .collect::<String>()
        };
        format!("{}__{}", norm(artist), norm(title))
    }

    fn path(&self, artist: &str, title: &str) -> PathBuf {
        self.dir.join(format!("{}.json", Self::key(artist, title)))
    }

    pub fn get(&self, artist: &str, title: &str) -> Option<Lyrics> {
        let data = std::fs::read_to_string(self.path(artist, title)).ok()?;
        serde_json::from_str(&data).ok()
    }

    pub fn put(&self, artist: &str, title: &str, lyrics: &Lyrics) {
        if let Ok(json) = serde_json::to_vec_pretty(lyrics) {
            let _ = std::fs::write(self.path(artist, title), json);
        }
    }

    pub fn contains(&self, artist: &str, title: &str) -> bool {
        self.path(artist, title).exists()
    }
}

/// Read a local sidecar lyrics file next to an audio file (`.lrc` synced or `.txt` plain).
pub fn local_sidecar(audio_path: &Path) -> Option<Lyrics> {
    let stem = audio_path.with_extension("");
    for (ext, synced_kind) in [("lrc", true), ("LRC", true), ("txt", false)] {
        let cand = stem.with_extension(ext);
        if let Ok(text) = std::fs::read_to_string(&cand) {
            let mut l = if synced_kind {
                parse_lrc(&text)
            } else {
                Lyrics::from_plain(text)
            };
            l.source = Some(if synced_kind {
                LyricsSource::SidecarLrc
            } else {
                LyricsSource::SidecarText
            });
            if !l.is_empty() {
                return Some(l);
            }
        }
    }
    None
}

impl Lyrics {
    pub fn from_plain(text: String) -> Lyrics {
        let plain = text.trim().to_string();
        let lines = plain.lines().map(LyricLine::plain).collect();
        Lyrics {
            lines,
            plain,
            synced: false,
            source: None,
            title: String::new(),
            artist: String::new(),
        }
    }
}

/// A real track found by searching remembered lyric text. Never invented.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LyricMatch {
    pub title: String,
    pub artist: String,
    pub album: String,
    pub duration_secs: Option<u64>,
    pub cover_url: Option<String>,
    pub source_url: Option<String>,
    /// A short excerpt around the matched line.
    pub snippet: String,
}

/// A lyrics provider. Implementations must **not fabricate** lyrics.
pub trait LyricsProvider {
    fn name(&self) -> &str;
    /// Lookup lyrics for a track; `None` when not found / unreachable. Blocking (call off-thread).
    fn fetch(&self, artist: &str, title: &str, album: &str, duration_secs: Option<u64>) -> Option<Lyrics>;
    /// Search by a remembered lyric line. Providers without a search endpoint return no results.
    fn search(&self, _query: &str) -> Vec<LyricMatch> {
        Vec::new()
    }
}

/// Search lyrics across the given providers. Deduped by title + artist.
pub fn search_by_lyrics(query: &str, providers: &[&dyn LyricsProvider]) -> Vec<LyricMatch> {
    let query = query.trim();
    if query.is_empty() {
        return Vec::new();
    }
    let mut results = Vec::new();
    for provider in providers {
        for hit in provider.search(query) {
            if !results.iter().any(|old: &LyricMatch| {
                old.title.eq_ignore_ascii_case(&hit.title) && old.artist.eq_ignore_ascii_case(&hit.artist)
            }) {
                results.push(hit);
            }
        }
    }
    results
}

/// LRCLIB provider — free, legal, no API key. https://lrclib.net
pub struct LrcLib {
    base: String,
    user_agent: String,
    timeout_secs: u64,
}

impl Default for LrcLib {
    fn default() -> Self {
        LrcLib {
            base: "https://lrclib.net".to_string(),
            user_agent: "Vibedrop/2.0 (https://github.com/ripchick/Vibedrop)".to_string(),
            timeout_secs: 15,
        }
    }
}

impl LrcLib {
    pub fn new() -> Self {
        Self::default()
    }

    fn client(&self) -> Option<reqwest::blocking::Client> {
        reqwest::blocking::Client::builder()
            .user_agent(self.user_agent.clone())
            .timeout(std::time::Duration::from_secs(self.timeout_secs))
            .build()
            .ok()
    }
}

#[derive(Deserialize)]
struct LrcLibEntry {
    #[serde(default, rename = "trackName")]
    track_name: String,
    #[serde(default, rename = "artistName")]
    artist_name: String,
    #[serde(default, rename = "albumName")]
    album_name: String,
    #[serde(default)]
    duration: Option<u64>,
    #[serde(default, rename = "plainLyrics")]
    plain_lyrics: Option<String>,
    #[serde(default, rename = "syncedLyrics")]
    synced_lyrics: Option<String>,
}

impl LrcLibEntry {
    fn into_lyrics(self) -> Option<Lyrics> {
        if let Some(synced) = self.synced_lyrics.filter(|s| !s.trim().is_empty()) {
            let mut l = parse_lrc(&synced);
            l.source = Some(LyricsSource::LrcLib);
            l.title = self.track_name;
            l.artist = self.artist_name;
            return Some(l);
        }
        if let Some(plain) = self.plain_lyrics.filter(|s| !s.trim().is_empty()) {
            let mut l = Lyrics::from_plain(plain);
            l.source = Some(LyricsSource::LrcLib);
            l.title = self.track_name;
            l.artist = self.artist_name;
            return Some(l);
        }
        None
    }
}

impl LyricsProvider for LrcLib {
    fn name(&self) -> &str {
        "LRCLIB"
    }

    fn fetch(&self, artist: &str, title: &str, album: &str, duration_secs: Option<u64>) -> Option<Lyrics> {
        let client = self.client()?;
        let mut req = client.get(format!("{}/api/get", self.base)).query(&[
            ("artist_name", artist),
            ("track_name", title),
            ("album_name", album),
        ]);
        if let Some(d) = duration_secs {
            req = req.query(&[("duration", d.to_string())]);
        }
        let resp = req.send().ok()?;
        if !resp.status().is_success() {
            return None;
        }
        let entry: LrcLibEntry = resp.json().ok()?;
        entry.into_lyrics()
    }

    fn search(&self, query: &str) -> Vec<LyricMatch> {
        let client = match self.client() {
            Some(c) => c,
            None => return Vec::new(),
        };
        let response = match client
            .get(format!("{}/api/search", self.base))
            .query(&[("q", query)])
            .send()
        {
            Ok(r) => r,
            Err(_) => return Vec::new(),
        };
        if !response.status().is_success() {
            return Vec::new();
        }
        let entries: Vec<LrcLibEntry> = match response.json() {
            Ok(v) => v,
            Err(_) => return Vec::new(),
        };
        let needle = query.to_lowercase();
        entries
            .into_iter()
            .filter_map(|entry| {
                let title = entry.track_name.clone();
                let artist = entry.artist_name.clone();
                let album = entry.album_name.clone();
                let duration_secs = entry.duration;
                let text = entry
                    .plain_lyrics
                    .as_deref()
                    .or(entry.synced_lyrics.as_deref())?
                    .to_string();
                let pos = text.to_lowercase().find(&needle)?;
                let start = text[..pos].rfind('\n').map(|i| i + 1).unwrap_or(0);
                let line = &text[start..];
                let end = line.find('\n').unwrap_or(line.len());
                Some(LyricMatch {
                    title,
                    artist,
                    album,
                    duration_secs,
                    cover_url: None,
                    source_url: None,
                    snippet: line[..end].trim().chars().take(90).collect(),
                })
            })
            .collect()
    }
}

/// Fetch lyrics trying local sidecar first, then providers, caching successes. **Never invents.**
pub fn fetch_lyrics(
    artist: &str,
    title: &str,
    album: &str,
    duration_secs: Option<u64>,
    audio_path: Option<&Path>,
    cache: Option<&LyricsCache>,
    providers: &[&dyn LyricsProvider],
) -> Option<Lyrics> {
    if let Some(c) = cache {
        if let Some(l) = c.get(artist, title) {
            return Some(l);
        }
    }
    if let Some(p) = audio_path {
        if let Some(l) = local_sidecar(p) {
            if let Some(c) = cache {
                c.put(artist, title, &l);
            }
            return Some(l);
        }
    }
    for p in providers {
        if let Some(l) = p.fetch(artist, title, album, duration_secs) {
            if let Some(c) = cache {
                c.put(artist, title, &l);
            }
            return Some(l);
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_lrc_synced() {
        let lrc = "[00:12.00]Hello\n[00:15.50]World\n[01:00.00]End";
        let l = parse_lrc(lrc);
        assert!(l.synced);
        assert_eq!(l.lines.len(), 3);
        assert_eq!(l.lines[0].time_ms, Some(12000));
        assert_eq!(l.lines[1].time_ms, Some(15500));
        assert_eq!(l.active_text(13000), Some("Hello"));
        assert_eq!(l.active_text(16000), Some("World"));
        assert_eq!(l.active_text(70000), Some("End"));
    }

    #[test]
    fn parse_lrc_plain_when_no_timestamps() {
        let l = parse_lrc("line one\nline two");
        assert!(!l.synced);
        assert_eq!(l.lines.len(), 2);
        assert_eq!(l.plain, "line one\nline two");
    }

    #[test]
    fn parse_lrc_skips_metadata() {
        let l = parse_lrc("[ti:Song]\n[ar:Artist]\n[00:00.00]real");
        assert_eq!(l.lines.len(), 1);
        assert_eq!(l.lines[0].text, "real");
    }

    #[test]
    fn parse_lrc_offset() {
        let l = parse_lrc("[offset:+500]\n[00:01.00]x");
        assert_eq!(l.lines[0].time_ms, Some(1500));
    }

    #[test]
    fn parse_lrc_multiple_timestamps() {
        let l = parse_lrc("[00:10.00][00:20.00]repeat");
        assert_eq!(l.lines.len(), 2);
        assert_eq!(l.lines[0].time_ms, Some(10000));
        assert_eq!(l.lines[1].time_ms, Some(20000));
    }

    #[test]
    fn cache_roundtrip_and_no_invention() {
        let dir = tempfile::tempdir().unwrap();
        let cache = LyricsCache::new(dir.path());
        assert!(cache.get("a", "b").is_none());
        let l = parse_lrc("[00:01.00]hello");
        cache.put("Artist", "Title", &l);
        let got = cache.get("artist", "title").unwrap(); // key normalization
        assert_eq!(got.lines[0].text, "hello");
    }

    #[test]
    fn no_provider_returns_none_not_fabricated() {
        let providers: Vec<&dyn LyricsProvider> = vec![];
        assert!(fetch_lyrics("a", "t", "", None, None, None, &providers).is_none());
    }

    #[test]
    fn sidecar_lrc_loaded() {
        let dir = tempfile::tempdir().unwrap();
        let audio = dir.path().join("song.mp3");
        std::fs::write(&audio, b"x").unwrap();
        std::fs::write(dir.path().join("song.lrc"), "[00:01.00]hi").unwrap();
        let l = local_sidecar(&audio).unwrap();
        assert!(l.synced);
        assert_eq!(l.source, Some(LyricsSource::SidecarLrc));
    }
}
