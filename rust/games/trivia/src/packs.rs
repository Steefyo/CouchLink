//! The question bank: original, family-friendly, multiple choice, in the
//! packs under content/trivia. Each question has its category, the right
//! answer and three wrong ones; the game shuffles the order.

use std::collections::HashSet;
use std::sync::OnceLock;

use serde::{Deserialize, Serialize};

couchlink_content::include_packs!();

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[serde(rename_all = "lowercase")]
pub enum Cat {
    General,
    Geography,
    Science,
    History,
    Sport,
    Music,
    Film,
    Food,
    Nature,
    Tech,
}

pub const CATS: [Cat; 10] = [
    Cat::General, Cat::Geography, Cat::Science, Cat::History, Cat::Sport,
    Cat::Music, Cat::Film, Cat::Food, Cat::Nature, Cat::Tech,
];

/// One question as a pack file has it.
#[derive(Clone, Debug, Deserialize, PartialEq, Eq)]
pub struct Question {
    pub category: Cat,
    pub question: String,
    pub answer: String,
    pub wrong: [String; 3],
}

/// A pack's records.
#[derive(Clone, Debug, Deserialize)]
pub struct Questions {
    pub questions: Vec<Question>,
}

pub type Pack = couchlink_content::Pack<Questions>;

/// A question as the game asks it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Q {
    pub cat: Cat,
    pub q: String,
    /// The right answer first, then three wrong ones.
    pub a: [String; 4],
}

/// Every pack, in display order.
pub fn packs() -> &'static [Pack] {
    static PACKS: OnceLock<Vec<Pack>> = OnceLock::new();
    PACKS.get_or_init(|| couchlink_content::load(PACK_FILES))
}

pub fn default_packs() -> Vec<String> {
    couchlink_content::default_ids(packs())
}

/// Every built-in question, pack after pack: a bank id indexes this.
pub fn bank() -> &'static [Q] {
    &table().0
}

/// The pack (index into [`packs`]) of every question in [`bank`].
fn pack_of() -> &'static [usize] {
    &table().1
}

fn table() -> &'static (Vec<Q>, Vec<usize>) {
    static TABLE: OnceLock<(Vec<Q>, Vec<usize>)> = OnceLock::new();
    TABLE.get_or_init(|| {
        let mut bank = vec![];
        let mut of = vec![];
        for (i, p) in packs().iter().enumerate() {
            for x in &p.questions {
                let [w0, w1, w2] = x.wrong.clone();
                bank.push(Q { cat: x.category, q: x.question.clone(), a: [x.answer.clone(), w0, w1, w2] });
                of.push(i);
            }
        }
        (bank, of)
    })
}

/// Bank ids of the questions in the packs switched on, in order, each
/// question once.
pub fn pool(on: &[String]) -> Vec<usize> {
    let packs = packs();
    let mut seen = HashSet::new();
    bank()
        .iter()
        .zip(pack_of())
        .enumerate()
        .filter(|(_, (_, &p))| on.contains(&packs[p].id))
        .filter(|(_, (q, _))| seen.insert(couchlink_content::norm(&q.q)))
        .map(|(i, _)| i)
        .collect()
}
