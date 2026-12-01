//! The question bank: original, family friendly, factual and not tied to
//! the news, in the packs under content/millionaire. Fifteen difficulty
//! levels, one per rung of the money ladder, from "a child knows this" (1)
//! to "a quiz champion hesitates" (15). Each question has its level, the
//! right answer and three wrong ones; the game shuffles them.

use std::collections::HashSet;
use std::sync::OnceLock;

use serde::Deserialize;

couchlink_content::include_packs!();

/// The difficulty levels, one per rung.
pub const LEVELS: usize = 15;

/// One question as a pack file has it.
#[derive(Clone, Debug, Deserialize, PartialEq, Eq)]
pub struct Question {
    /// Difficulty, 1..=15: the rung it is asked on.
    pub level: u8,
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
    /// Difficulty, 1..=15: the rung it is asked on.
    pub lv: u8,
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
                bank.push(Q { lv: x.level, q: x.question.clone(), a: [x.answer.clone(), w0, w1, w2] });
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

/// Whether these packs have a question for every rung of the ladder.
pub fn covers_ladder(on: &[String]) -> bool {
    let pool = pool(on);
    (1..=LEVELS).all(|lv| pool.iter().any(|&i| bank()[i].lv as usize == lv))
}
