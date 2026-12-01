//! The built-in cards: well-known songs described by their facts only
//! (title, artist, the year the original recording was first released), in
//! the packs under content/hitster, one per decade. No lyrics, no audio.
//! Songs whose first release year is open to debate (an album one year and
//! the single the next, re-recordings, a late-December single that charted
//! the next year) are left out on purpose.

use std::sync::OnceLock;

use serde::Deserialize;

couchlink_content::include_packs!();

#[derive(Clone, Debug, Deserialize, PartialEq, Eq)]
pub struct Song {
    pub title: String,
    pub artist: String,
    pub year: u16,
}

/// A pack's records.
#[derive(Clone, Debug, Deserialize)]
pub struct Songs {
    pub songs: Vec<Song>,
}

pub type Pack = couchlink_content::Pack<Songs>;

/// Every pack, in display order.
pub fn packs() -> &'static [Pack] {
    static PACKS: OnceLock<Vec<Pack>> = OnceLock::new();
    PACKS.get_or_init(|| couchlink_content::load(PACK_FILES))
}

pub fn default_packs() -> Vec<String> {
    couchlink_content::default_ids(packs())
}

/// Every built-in song, pack after pack: a card's `id` indexes this.
pub fn songs() -> &'static [Song] {
    &table().0
}

/// The pack (index into [`packs`]) of every song in [`songs`].
fn pack_of() -> &'static [usize] {
    &table().1
}

fn table() -> &'static (Vec<Song>, Vec<usize>) {
    static TABLE: OnceLock<(Vec<Song>, Vec<usize>)> = OnceLock::new();
    TABLE.get_or_init(|| {
        let mut songs = vec![];
        let mut of = vec![];
        for (i, p) in packs().iter().enumerate() {
            songs.extend(p.songs.iter().cloned());
            of.extend(std::iter::repeat(i).take(p.songs.len()));
        }
        (songs, of)
    })
}

/// The ids of the songs in the packs switched on, in order, each song
/// (title and artist) once.
pub fn pool(on: &[String]) -> Vec<u16> {
    let packs = packs();
    let mut seen = std::collections::HashSet::new();
    songs()
        .iter()
        .zip(pack_of())
        .enumerate()
        .filter(|(_, (_, &p))| on.contains(&packs[p].id))
        .filter(|(_, (s, _))| seen.insert(couchlink_content::norm(&format!("{}|{}", s.title, s.artist))))
        .map(|(i, _)| i as u16)
        .collect()
}
