//! The clue bank: original, family-friendly, factual clues in the packs
//! under content/game-show. Every clue has one right answer and three
//! plausible wrong ones. Within a category the clues get harder from the
//! first (100) to the fifth (500). Final clues come with their category.

use std::collections::HashSet;
use std::sync::OnceLock;

use serde::Deserialize;

use crate::ROWS;

couchlink_content::include_packs!();

#[derive(Clone, Debug, Deserialize, PartialEq, Eq)]
pub struct Clue {
    #[serde(rename = "clue")]
    pub q: String,
    #[serde(rename = "answer")]
    pub a: String,
    #[serde(rename = "wrong")]
    pub w: Vec<String>,
}

#[derive(Clone, Debug, Deserialize, PartialEq, Eq)]
pub struct Category {
    pub name: String,
    /// Exactly [`ROWS`], easiest first.
    pub clues: Vec<Clue>,
}

#[derive(Clone, Debug, Deserialize, PartialEq, Eq)]
pub struct FinalClue {
    #[serde(rename = "category")]
    pub cat: String,
    #[serde(flatten)]
    pub clue: Clue,
}

/// A pack's records.
#[derive(Clone, Debug, Deserialize)]
pub struct Clues {
    pub categories: Vec<Category>,
    #[serde(default)]
    pub finals: Vec<FinalClue>,
}

pub type Pack = couchlink_content::Pack<Clues>;

/// Every pack, in display order.
pub fn packs() -> &'static [Pack] {
    static PACKS: OnceLock<Vec<Pack>> = OnceLock::new();
    PACKS.get_or_init(|| couchlink_content::load(PACK_FILES))
}

pub fn default_packs() -> Vec<String> {
    couchlink_content::default_ids(packs())
}

struct Table {
    bank: Vec<Category>,
    bank_pack: Vec<usize>,
    finals: Vec<FinalClue>,
    finals_pack: Vec<usize>,
}

fn table() -> &'static Table {
    static TABLE: OnceLock<Table> = OnceLock::new();
    TABLE.get_or_init(|| {
        let mut t = Table { bank: vec![], bank_pack: vec![], finals: vec![], finals_pack: vec![] };
        for (i, p) in packs().iter().enumerate() {
            // A category without exactly five clues can't fill a column.
            for c in p.categories.iter().filter(|c| c.clues.len() == ROWS) {
                t.bank.push(c.clone());
                t.bank_pack.push(i);
            }
            for f in &p.finals {
                t.finals.push(f.clone());
                t.finals_pack.push(i);
            }
        }
        t
    })
}

/// Every built-in category, pack after pack: `Cat::Bank(k)` indexes this.
pub fn bank() -> &'static [Category] {
    &table().bank
}

/// Every built-in final clue, pack after pack: a built-in `Final::clue`
/// indexes this.
pub fn finals() -> &'static [FinalClue] {
    &table().finals
}

fn on_ids<'a>(on: &'a [String], of: &'a [usize]) -> impl Iterator<Item = usize> + 'a {
    let packs = packs();
    of.iter().enumerate().filter(move |(_, &p)| on.contains(&packs[p].id)).map(|(i, _)| i)
}

/// The categories (indices into [`bank`]) of the packs switched on, each
/// category name once.
pub fn pool_cats(on: &[String]) -> Vec<usize> {
    let mut seen = HashSet::new();
    on_ids(on, &table().bank_pack).filter(|&k| seen.insert(couchlink_content::norm(&bank()[k].name))).collect()
}

/// The final clues (indices into [`finals`]) of the packs switched on, each
/// clue once.
pub fn pool_finals(on: &[String]) -> Vec<usize> {
    let mut seen = HashSet::new();
    on_ids(on, &table().finals_pack).filter(|&k| seen.insert(couchlink_content::norm(&finals()[k].clue.q))).collect()
}
