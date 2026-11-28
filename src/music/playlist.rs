//! Reading and writing `.m3u` playlists in the Music section.
//!
//! The format is deliberately simple: `#EXTM3U`, `#EXTINF:<seconds>,<artist> - <title>` and one
//! path per line. No external service and no network access is involved.

use super::library::MusicTrack;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

/// Write the tracks of one album as an M3U file. Cached files are preferred; tracks that have
/// not been downloaded yet are written as their source page address (a URL), which yt-dlp can
/// read when the playlist is imported again.
pub fn export_m3u(tracks: &[MusicTrack], path: &Path) -> io::Result<()> {
    let mut text = String::from("#EXTM3U\n");
    for track in tracks {
        let seconds = track.duration_secs.round().max(0.0) as u64;
        text.push_str(&format!(
            "#EXTINF:{},{}{}\n",
            seconds,
            track.artist,
            if track.title.is_empty() {
                String::new()
            } else {
                format!(" - {}", track.title)
            }
        ));
        let location = track
            .path
            .as_ref()
            .filter(|p| p.exists())
            .map(|p| p.to_string_lossy().into_owned())
            .or_else(|| track.source_url.clone())
            .unwrap_or_default();
        if !location.is_empty() {
            text.push_str(&location);
            text.push('\n');
        }
    }
    fs::write(path, text)
}

/// Read the audio locations from an M3U file. Relative paths are resolved against the folder the
/// playlist lives in. Comment lines and blank lines are skipped.
pub fn import_m3u(path: &Path) -> io::Result<Vec<PathBuf>> {
    let text = fs::read_to_string(path)?;
    let base = path.parent().unwrap_or_else(|| Path::new("."));
    Ok(text
        .lines()
        .map(str::trim)
        .filter(|line| !line.is_empty() && !line.starts_with('#'))
        .map(|line| {
            let p = Path::new(line);
            if p.is_absolute() {
                p.to_path_buf()
            } else {
                base.join(p)
            }
        })
        .collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn comments_and_relative_paths_are_read() {
        let dir = tempfile::tempdir().expect("temp dir");
        let file = dir.path().join("list.m3u");
        fs::write(&file, "#EXTM3U\n#EXTINF:42,Artist - Title\nsong.mp3\n\nsong2.mp3\n").expect("write");
        let paths = import_m3u(&file).expect("read");
        assert_eq!(paths, vec![dir.path().join("song.mp3"), dir.path().join("song2.mp3")]);
    }
}
