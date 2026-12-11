//! Music section: Spotify import, cascading download through yt-dlp and album playback.
//!
//! The section is intentionally separate from the soundboard library:
//! * [`library`] stores albums/tracks in `music.json` and the MP3 cache in `music/`;
//! * [`spotify`] turns a track/album link into metadata (Web API or the public page);
//! * [`download`] finds the audio on SoundCloud and falls back to YouTube, checking durations;
//! * [`player`] owns the album queue and the three repeat modes;
//! * [`tools`] locates `yt-dlp`/`ffmpeg` and runs them safely.
//!
//! Playback itself uses the existing audio engine, so music is heard on the same headphones and
//! microphone route as the soundboard, with the same master/route volumes and limiter.

pub mod covers;
pub mod download;
pub mod history;
pub mod library;
pub mod player;
pub mod playlists;
pub mod spotify;
pub mod tools;

pub use history::{MusicHistory, MusicHistoryEntry};
pub use library::{MusicAlbum, MusicLibrary, MusicTrack, TrackStatus};
pub use player::{MusicPlayer, PlaybackState, RepeatMode};
pub use playlists::{Playlist, PlaylistLibrary};
pub use spotify::{FetchedEntity, SpotifyKind, SpotifyLink};
pub use tools::Tools;

/// Search scope for the standalone Music edition.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SearchMode {
    Title,
    Artist,
    Album,
    Keyword,
    Lyrics,
}

impl SearchMode {
    pub const ALL: [Self; 5] = [Self::Title, Self::Artist, Self::Album, Self::Keyword, Self::Lyrics];

    pub fn label(self) -> &'static str {
        match self {
            Self::Title => "Title",
            Self::Artist => "Artist",
            Self::Album => "Album",
            Self::Keyword => "Keywords",
            Self::Lyrics => "Lyrics",
        }
    }
}

/// Case-insensitive substring match against a track title only. Punctuation and whitespace
/// differences are ignored so title search stays forgiving without crossing metadata fields.
pub fn title_matches(title: &str, query: &str) -> bool {
    fn compact(value: &str) -> String {
        value
            .chars()
            .filter(|c| c.is_alphanumeric())
            .flat_map(char::to_lowercase)
            .collect()
    }
    let query = compact(query);
    !query.is_empty() && compact(title).contains(&query)
}

#[cfg(test)]
mod search_tests {
    use super::title_matches;
    use crate::music::MusicTrack;

    #[test]
    fn title_search_matches_title_and_not_other_metadata() {
        let track = MusicTrack::new("A Thousand Years", "Christina Perri", "The Ongoing", 0.0, None);
        assert!(title_matches(&track.title, "thousand"));
        assert!(title_matches(&track.title, "a-thousand"));
        assert!(!title_matches(&track.title, &track.artist));
        assert!(!title_matches(&track.title, &track.album));
        assert!(!title_matches(&track.title, "lyric fragment not in title"));
        assert!(!title_matches(&track.title, "   "));
    }
}
