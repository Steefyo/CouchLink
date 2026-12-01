//! The built-in puzzles: original, family-friendly phrases in categories,
//! in the packs under content/wheel-of-fortune. Upper case; letters A to Z,
//! spaces, apostrophes, hyphens and `&`. Every puzzle fits the board (four
//! rows of fourteen, see `layout`), and the category is always shown on the
//! main screen.

use std::sync::OnceLock;

use serde::Deserialize;

couchlink_content::include_packs!();

#[derive(Clone, Debug, Deserialize, PartialEq, Eq)]
pub struct Category {
    pub name: String,
    pub puzzles: Vec<String>,
}

/// A pack's records.
#[derive(Clone, Debug, Deserialize)]
pub struct Puzzles {
    pub categories: Vec<Category>,
}

pub type Pack = couchlink_content::Pack<Puzzles>;

/// Every pack, in display order.
pub fn packs() -> &'static [Pack] {
    static PACKS: OnceLock<Vec<Pack>> = OnceLock::new();
    PACKS.get_or_init(|| couchlink_content::load(PACK_FILES))
}

pub fn default_packs() -> Vec<String> {
    couchlink_content::default_ids(packs())
}

/// How many puzzles a pack has.
pub fn count(p: &Pack) -> usize {
    p.categories.iter().map(|c| c.puzzles.len()).sum()
}

/// Every category of every pack, pack after pack: a puzzle id's category indexes this.
pub fn categories() -> &'static [Category] {
    &table().0
}

/// The pack (index into [`packs`]) of every category in [`categories`].
pub fn pack_of() -> &'static [usize] {
    &table().1
}

fn table() -> &'static (Vec<Category>, Vec<usize>) {
    static TABLE: OnceLock<(Vec<Category>, Vec<usize>)> = OnceLock::new();
    TABLE.get_or_init(|| {
        let mut cats = vec![];
        let mut of = vec![];
        for (i, p) in packs().iter().enumerate() {
            cats.extend(p.categories.iter().cloned());
            of.extend(std::iter::repeat(i).take(p.categories.len()));
        }
        (cats, of)
    })
}

/// How many puzzles all packs hold.
pub fn total() -> usize {
    categories().iter().map(|c| c.puzzles.len()).sum()
}

/// Puzzle `id` (0-based across all packs and categories): its category index and text.
pub fn entry(id: usize) -> (usize, &'static str) {
    let mut i = id;
    for (ci, c) in categories().iter().enumerate() {
        if i < c.puzzles.len() {
            return (ci, &c.puzzles[i]);
        }
        i -= c.puzzles.len();
    }
    panic!("no puzzle {id}");
}

/// Indices into [`categories`] of the packs switched on.
pub fn categories_on(on: &[String]) -> Vec<usize> {
    let packs = packs();
    (0..categories().len()).filter(|&c| on.contains(&packs[pack_of()[c]].id)).collect()
}

/// The puzzle ids of the packs switched on, in order, each puzzle once.
pub fn pool(on: &[String]) -> Vec<usize> {
    let packs = packs();
    let mut seen = std::collections::HashSet::new();
    let mut out = vec![];
    let mut id = 0;
    for (ci, c) in categories().iter().enumerate() {
        let lit = on.contains(&packs[pack_of()[ci]].id);
        for w in &c.puzzles {
            if lit && seen.insert(couchlink_content::norm(w)) {
                out.push(id);
            }
            id += 1;
        }
    }
    out
}
