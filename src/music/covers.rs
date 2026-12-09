//! Local cover cache for imported music.
//!
//! Spotify (and other import sources) store an `http(s)` artwork URL in `music.json`. Loading that
//! URL directly from the UI works only while the network is up, adds a request per frame in the
//! worst case, and can leave a broken-image icon when a CDN is unreachable. Instead, each album
//! cover is downloaded **once** into `covers/<album-id>.<ext>` and the album is pointed at the
//! local `file://` copy. Artwork stays real (it is the exact image the source returned), works
//! offline, and never invents a cover when the download fails.
//!
//! Downloads run on a background thread; the UI receives a list of `(album_id, file_uri)` pairs.

use crate::fsutil::write_atomic;
use crate::music::library::{MusicAlbum, MusicLibrary};
use std::path::{Path, PathBuf};
use std::time::Duration;

const TIMEOUT: Duration = Duration::from_secs(10);
const MIN_BYTES: usize = 512;

/// Cache one album's remote cover and return its `file://` URI when a real image is available
/// locally. Already-local references are left untouched. Never fails the caller: unreachable
/// artwork simply returns `None`.
pub fn ensure_local_cover(album: &MusicAlbum, dir: &Path) -> Option<String> {
    let url = album.cover_url.as_deref().map(str::trim)?;
    if url.is_empty() {
        return None;
    }

    let lower = url.to_ascii_lowercase();
    if lower.starts_with("file:") || lower.starts_with("data:") {
        return None;
    }
    if !(lower.starts_with("http://") || lower.starts_with("https://")) {
        return None;
    }

    let local = find_cached(dir, &album.id).or_else(|| {
        let client = reqwest::blocking::Client::builder()
            .timeout(TIMEOUT)
            .user_agent("Vibedrop/2.0 (cover cache)")
            .build()
            .ok()?;
        download(&client, url, dir, &album.id)
    })?;

    url::Url::from_file_path(&local).ok().map(|u| u.to_string())
}

/// Download missing `http(s)` covers into `dir` and return `(album_id, file:// uri)` for every
/// album whose cover now exists locally. Albums with an existing local file are included without
/// touching the network.
pub fn ensure_local_covers(library: &MusicLibrary, dir: &Path) -> Vec<(String, String)> {
    library
        .albums
        .iter()
        .filter_map(|album| ensure_local_cover(album, dir).map(|uri| (album.id.clone(), uri)))
        .collect()
}

fn find_cached(dir: &Path, album_id: &str) -> Option<PathBuf> {
    for ext in ["jpg", "jpeg", "png", "webp", "img"] {
        let candidate = dir.join(format!("{album_id}.{ext}"));
        if candidate.is_file() {
            return Some(candidate);
        }
    }
    None
}

fn download(client: &reqwest::blocking::Client, url: &str, dir: &Path, album_id: &str) -> Option<PathBuf> {
    let response = client.get(url).send().ok()?;
    if !response.status().is_success() {
        return None;
    }
    let bytes = response.bytes().ok()?;
    if bytes.len() < MIN_BYTES {
        return None;
    }
    let ext = image_extension(&bytes)?;
    let target = dir.join(format!("{album_id}.{ext}"));
    write_atomic(&target, &bytes).ok()?;
    Some(target)
}

/// Recognise the common raster formats by magic bytes; anything else is rejected rather than
/// stored as "some file with an image extension".
fn image_extension(bytes: &[u8]) -> Option<&'static str> {
    if bytes.starts_with(&[0xFF, 0xD8, 0xFF]) {
        Some("jpg")
    } else if bytes.starts_with(b"\x89PNG\r\n\x1a\n") {
        Some("png")
    } else if bytes.len() > 12 && &bytes[0..4] == b"RIFF" && &bytes[8..12] == b"WEBP" {
        Some("webp")
    } else if bytes.starts_with(b"GIF8") {
        Some("gif")
    } else {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::music::library::MusicTrack;

    fn album(id: &str, url: Option<&str>) -> MusicAlbum {
        MusicAlbum {
            id: id.to_string(),
            spotify_id: None,
            title: "Album".into(),
            artist: "Artist".into(),
            cover_url: url.map(str::to_string),
            source_url: String::new(),
            added_at: 0,
            tracks: vec![MusicTrack::new("Track", "Artist", "Album", 1.0, None)],
        }
    }

    #[test]
    fn existing_local_cover_is_reported_without_network() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("album-1.jpg");
        std::fs::write(&file, b"\xFF\xD8\xFF\xE0fake-but-cached").unwrap();
        let mut lib = MusicLibrary::default();
        lib.add_album(album("album-1", Some("https://example.invalid/cover.jpg")));
        let updates = ensure_local_covers(&lib, dir.path());
        assert_eq!(updates.len(), 1);
        assert_eq!(updates[0].0, "album-1");
        assert!(updates[0].1.starts_with("file://"));
    }

    #[test]
    fn non_image_payload_is_rejected() {
        assert!(image_extension(b"not an image at all").is_none());
        assert_eq!(image_extension(&[0xFF, 0xD8, 0xFF, 0x00]), Some("jpg"));
        assert_eq!(image_extension(b"\x89PNG\r\n\x1a\nrest"), Some("png"));
    }

    #[test]
    fn albums_without_remote_cover_are_ignored() {
        let dir = tempfile::tempdir().unwrap();
        let mut lib = MusicLibrary::default();
        lib.add_album(album("album-2", None));
        assert!(ensure_local_covers(&lib, dir.path()).is_empty());
    }
}
