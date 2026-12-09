//! Soundboard module: a complete sound library on top of [`crate::library`].
//!
//! Adds **categories**, **custom collections**, **favorites**, **tags**, **search**, per-sound
//! volume, **hotkeys**, **simultaneous playback**, **import** and **drag-and-drop**-friendly
//! helpers. This module is always available (soundboard is the core of Vibedrop Tab and a pillar
//! of Vibedrop Experimental); it has no dependency on the Music module.

use crate::library::{Library, SoundEntry};
use serde::{Deserialize, Serialize};

/// A user-named collection of sounds (sound ids). Sounds may belong to several collections.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq, Default)]
pub struct Collection {
    pub id: String,
    pub name: String,
    #[serde(default)]
    pub sound_ids: Vec<String>,
}

impl Collection {
    pub fn new(name: impl Into<String>) -> Collection {
        Collection {
            id: uuid::Uuid::new_v4().to_string(),
            name: name.into(),
            sound_ids: Vec::new(),
        }
    }
}

/// Which soundboard sounds to show.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub enum SoundFilter {
    #[default]
    All,
    Favorites,
    Category(String),
    Tag(String),
    Collection(String),
}

/// Sort order for the soundboard.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum SoundSort {
    #[default]
    Name,
    AddedRecent,
    AddedOldest,
    Duration,
    MostPlayed,
    Category,
}

/// Compact mode density for small windows / lightweight editions.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum CompactMode {
    #[default]
    Off,
    /// Smaller pads, hidden labels.
    Compact,
    /// Only pads + hotkeys, minimal chrome.
    UltraCompact,
}

/// Normalize a tag: trim, lowercase-able, no empties.
pub fn normalize_tag(tag: &str) -> Option<String> {
    let t = tag.trim().trim_start_matches('#').trim();
    if t.is_empty() {
        None
    } else {
        Some(t.to_string())
    }
}

/// Apply filter + sort to produce the visible sounds. Search query matches name, category, tag.
pub fn visible_sounds<'a>(lib: &'a Library, filter: &SoundFilter, query: &str, sort: SoundSort) -> Vec<&'a SoundEntry> {
    let q = query.trim().to_lowercase();
    let mut out: Vec<&SoundEntry> = lib
        .entries
        .iter()
        .filter(|e| match filter {
            SoundFilter::All => true,
            SoundFilter::Favorites => e.favorite,
            SoundFilter::Category(c) => e.category.eq_ignore_ascii_case(c),
            SoundFilter::Tag(t) => e.tags.iter().any(|x| x.eq_ignore_ascii_case(t)),
            SoundFilter::Collection(id) => e.collections.iter().any(|x| x == id),
        })
        .filter(|e| {
            q.is_empty()
                || e.name.to_lowercase().contains(&q)
                || e.category.to_lowercase().contains(&q)
                || e.tags.iter().any(|t| t.to_lowercase().contains(&q))
        })
        .collect();

    match sort {
        SoundSort::Name => out.sort_by_key(|a| a.name.to_lowercase()),
        SoundSort::AddedRecent => out.sort_by_key(|a| std::cmp::Reverse(a.added_at)),
        SoundSort::AddedOldest => out.sort_by_key(|a| a.added_at),
        SoundSort::Duration => out.sort_by(|a, b| {
            b.duration_secs
                .partial_cmp(&a.duration_secs)
                .unwrap_or(std::cmp::Ordering::Equal)
        }),
        SoundSort::MostPlayed => {} // history order applied by caller; stable
        SoundSort::Category => out.sort_by_key(|a| a.category.to_lowercase()),
    }
    out
}

/// All known tags across the library (for tag pickers).
pub fn all_tags(lib: &Library) -> Vec<String> {
    let mut tags: Vec<String> = lib.entries.iter().flat_map(|e| e.tags.iter().cloned()).collect();
    tags.sort_by_key(|a| a.to_lowercase());
    tags.dedup_by(|a, b| a.eq_ignore_ascii_case(b));
    tags
}

/// All known categories.
pub fn all_categories(lib: &Library) -> Vec<String> {
    let mut cats: Vec<String> = lib
        .categories
        .iter()
        .cloned()
        .chain(lib.entries.iter().map(|e| e.category.clone()).filter(|c| !c.is_empty()))
        .collect();
    cats.sort_by_key(|a| a.to_lowercase());
    cats.dedup_by(|a, b| a.eq_ignore_ascii_case(b));
    cats
}

/// Operations on a [`Library`] for collections/categories/tags. (Kept here so editions share them.)
pub trait SoundboardExt {
    fn add_tag(&mut self, id: &str, tag: &str) -> bool;
    fn remove_tag(&mut self, id: &str, tag: &str) -> bool;
    fn set_category(&mut self, id: &str, category: &str) -> bool;
    fn add_category(&mut self, category: &str);
    fn add_to_collection(&mut self, id: &str, collection_id: &str) -> bool;
    fn remove_from_collection(&mut self, id: &str, collection_id: &str) -> bool;
    fn create_collection(&mut self, name: &str) -> String;
    fn rename_collection(&mut self, collection_id: &str, name: &str) -> bool;
    fn delete_collection(&mut self, collection_id: &str) -> bool;
}

impl SoundboardExt for Library {
    fn add_tag(&mut self, id: &str, tag: &str) -> bool {
        let Some(t) = normalize_tag(tag) else { return false };
        let Some(e) = self.get_mut(id) else { return false };
        if e.tags.iter().any(|x| x.eq_ignore_ascii_case(&t)) {
            return false;
        }
        e.tags.push(t);
        true
    }

    fn remove_tag(&mut self, id: &str, tag: &str) -> bool {
        let Some(e) = self.get_mut(id) else { return false };
        let before = e.tags.len();
        e.tags.retain(|x| !x.eq_ignore_ascii_case(tag.trim()));
        e.tags.len() != before
    }

    fn set_category(&mut self, id: &str, category: &str) -> bool {
        let Some(e) = self.get_mut(id) else { return false };
        let cat = category.trim().to_string();
        e.category = cat.clone();
        if !cat.is_empty() && !self.categories.iter().any(|c| c.eq_ignore_ascii_case(&cat)) {
            self.categories.push(cat);
        }
        true
    }

    fn add_category(&mut self, category: &str) {
        let c = category.trim();
        if !c.is_empty() && !self.categories.iter().any(|x| x.eq_ignore_ascii_case(c)) {
            self.categories.push(c.to_string());
        }
    }

    fn add_to_collection(&mut self, id: &str, collection_id: &str) -> bool {
        let Some(e) = self.get_mut(id) else { return false };
        if e.collections.iter().any(|x| x == collection_id) {
            return false;
        }
        e.collections.push(collection_id.to_string());
        if let Some(c) = self.collections.iter_mut().find(|c| c.id == collection_id) {
            if !c.sound_ids.iter().any(|x| x == id) {
                c.sound_ids.push(id.to_string());
            }
        }
        true
    }

    fn remove_from_collection(&mut self, id: &str, collection_id: &str) -> bool {
        let mut changed = false;
        if let Some(e) = self.get_mut(id) {
            let before = e.collections.len();
            e.collections.retain(|x| x != collection_id);
            changed |= e.collections.len() != before;
        }
        if let Some(c) = self.collections.iter_mut().find(|c| c.id == collection_id) {
            let before = c.sound_ids.len();
            c.sound_ids.retain(|x| x != id);
            changed |= c.sound_ids.len() != before;
        }
        changed
    }

    fn create_collection(&mut self, name: &str) -> String {
        let c = Collection::new(name.trim());
        let id = c.id.clone();
        self.collections.push(c);
        id
    }

    fn rename_collection(&mut self, collection_id: &str, name: &str) -> bool {
        let Some(c) = self.collections.iter_mut().find(|c| c.id == collection_id) else {
            return false;
        };
        let n = name.trim();
        if n.is_empty() {
            return false;
        }
        c.name = n.to_string();
        true
    }

    fn delete_collection(&mut self, collection_id: &str) -> bool {
        let before = self.collections.len();
        self.collections.retain(|c| c.id != collection_id);
        for e in self.entries.iter_mut() {
            e.collections.retain(|x| x != collection_id);
        }
        self.collections.len() != before
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::library::{ImportSource, SoundEntry};

    fn lib_with_one() -> (Library, String) {
        let mut lib = Library::default();
        let e = SoundEntry {
            id: "s1".into(),
            name: "Boing".into(),
            path: "/x/boing.wav".into(),
            duration_secs: Some(1.0),
            source: ImportSource::Local,
            hotkey: None,
            favorite: false,
            added_at: 1,
            volume: 1.0,
            content_hash: None,
            category: String::new(),
            tags: vec![],
            collections: vec![],
        };
        lib.add_entry(e);
        (lib, "s1".to_string())
    }

    #[test]
    fn tags_added_deduped_and_removed() {
        let (mut lib, id) = lib_with_one();
        assert!(lib.add_tag(&id, "#Funny"));
        assert!(!lib.add_tag(&id, "funny")); // case-insensitive dedup
        assert!(lib.add_tag(&id, "meme"));
        assert_eq!(all_tags(&lib), vec!["Funny".to_string(), "meme".to_string()]);
        assert!(lib.remove_tag(&id, "funny"));
        assert_eq!(all_tags(&lib), vec!["meme".to_string()]);
    }

    #[test]
    fn collections_crud_and_membership() {
        let (mut lib, id) = lib_with_one();
        let cid = lib.create_collection("Reactions");
        assert!(lib.add_to_collection(&id, &cid));
        assert_eq!(
            visible_sounds(&lib, &SoundFilter::Collection(cid.clone()), "", SoundSort::Name).len(),
            1
        );
        assert!(lib.rename_collection(&cid, "Reacts"));
        assert_eq!(lib.collections[0].name, "Reacts");
        assert!(lib.remove_from_collection(&id, &cid));
        assert!(visible_sounds(&lib, &SoundFilter::Collection(cid.clone()), "", SoundSort::Name).is_empty());
        assert!(lib.delete_collection(&cid));
        assert!(lib.collections.is_empty());
    }

    #[test]
    fn category_set_and_listed() {
        let (mut lib, id) = lib_with_one();
        assert!(lib.set_category(&id, "Memes"));
        assert_eq!(all_categories(&lib), vec!["Memes".to_string()]);
        assert_eq!(
            visible_sounds(&lib, &SoundFilter::Category("memes".into()), "", SoundSort::Name).len(),
            1
        );
    }

    #[test]
    fn search_matches_name_tag_category() {
        let (mut lib, id) = lib_with_one();
        lib.add_tag(&id, "loud");
        lib.set_category(&id, "fx");
        assert_eq!(
            visible_sounds(&lib, &SoundFilter::All, "loud", SoundSort::Name).len(),
            1
        );
        assert_eq!(visible_sounds(&lib, &SoundFilter::All, "fx", SoundSort::Name).len(), 1);
        assert_eq!(visible_sounds(&lib, &SoundFilter::All, "zzz", SoundSort::Name).len(), 0);
    }
}
