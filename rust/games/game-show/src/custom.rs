//! The room's own board: categories of clues pasted on a phone, plus
//! optional final clues. One clue per line, fields separated by `|`:
//!
//! ```text
//! # comment
//! Category | Question | right answer | wrong 1 | wrong 2 | wrong 3
//! Final | Category | Question | right answer | wrong 1 | wrong 2
//! ```
//!
//! Two or three wrong answers. Clues take their value from their order in
//! the category (the first is the 100 clue). A category is used once it
//! has five clues; a sixth or later clue is skipped, as is a category that
//! stays short. `js/games/game-show.js` mirrors this for the live preview;
//! these rules are the authority.

use serde::{Deserialize, Serialize};

use crate::ROWS;

/// At most this much text is read, and this many clues (finals included) kept.
pub const MAX_TEXT: usize = 50_000;
pub const MAX_CLUES: usize = 500;
pub const MAX_CAT: usize = 40;
pub const MAX_Q: usize = 200;
pub const MAX_ANSWER: usize = 40;
/// Mine needs this many full categories (a smaller board shows fewer columns).
pub const MIN_MINE: usize = 2;

/// Where the board is dealt from.
#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum ListMode {
    /// The built-in clue bank.
    #[default]
    Builtin,
    /// Only the room's categories (at least two full ones).
    Mine,
    /// The room's categories first, built-in ones fill the rest of the board.
    Mix,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct OwnClue {
    pub q: String,
    pub a: String,
    /// Two or three wrong answers.
    pub w: Vec<String>,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct OwnCat {
    pub name: String,
    /// Exactly `ROWS`, easiest first.
    pub clues: Vec<OwnClue>,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct OwnFinal {
    pub cat: String,
    pub clue: OwnClue,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Parsed {
    /// Full categories, in the order they first appear.
    pub cats: Vec<OwnCat>,
    pub finals: Vec<OwnFinal>,
    /// Why lines (or short categories) were left out, e.g. "Line 4: needs 2 or 3 wrong answers".
    pub skipped: Vec<String>,
}

impl Parsed {
    pub fn clues(&self) -> usize {
        self.cats.len() * ROWS
    }
}

fn clean(s: &str) -> String {
    s.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// A clue from its fields (question, right, 2–3 wrong), or why not.
fn clue(f: &[String]) -> Result<OwnClue, &'static str> {
    if f.iter().any(|x| x.is_empty()) {
        return Err("a field is empty");
    }
    if f[0].chars().count() > MAX_Q {
        return Err("the question is too long");
    }
    if f[1..].iter().any(|x| x.chars().count() > MAX_ANSWER) {
        return Err("an answer is too long");
    }
    let mut low: Vec<String> = f[1..].iter().map(|x| x.to_lowercase()).collect();
    low.sort();
    low.dedup();
    if low.len() != f.len() - 1 {
        return Err("the answers must all differ");
    }
    Ok(OwnClue { q: f[0].clone(), a: f[1].clone(), w: f[2..].to_vec() })
}

pub fn parse_board(text: &str) -> Parsed {
    let text: String = text.chars().take(MAX_TEXT).collect();
    let mut out = Parsed::default();
    // All categories seen, full or not: (lower-case key, category).
    let mut cats: Vec<(String, OwnCat)> = vec![];
    let mut kept = 0usize;
    for (n, raw) in text.lines().enumerate() {
        let line = raw.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let mut skip = |why: &str| out.skipped.push(format!("Line {}: {why}", n + 1));
        let f: Vec<String> = line.split('|').map(clean).collect();
        let fin = f[0].eq_ignore_ascii_case("final");
        let body = if fin { &f[1..] } else { &f[..] };
        if !(5..=6).contains(&body.len()) {
            skip(if fin { "needs Final | Category | Question | right | 2 or 3 wrong" } else { "needs Category | Question | right | 2 or 3 wrong" });
            continue;
        }
        if kept >= MAX_CLUES {
            skip("over the 500-clue limit");
            continue;
        }
        let cat = &body[0];
        if cat.is_empty() {
            skip("the category is empty");
            continue;
        }
        if cat.chars().count() > MAX_CAT {
            skip("the category name is too long");
            continue;
        }
        let c = match clue(&body[1..]) {
            Ok(c) => c,
            Err(why) => {
                skip(why);
                continue;
            }
        };
        if fin {
            if out.finals.iter().any(|x| x.clue.q.eq_ignore_ascii_case(&c.q)) {
                skip("the same final clue twice");
                continue;
            }
            out.finals.push(OwnFinal { cat: cat.clone(), clue: c });
            kept += 1;
            continue;
        }
        let key = cat.to_lowercase();
        let i = match cats.iter().position(|(k, _)| *k == key) {
            Some(i) => i,
            None => {
                cats.push((key, OwnCat { name: cat.clone(), clues: vec![] }));
                cats.len() - 1
            }
        };
        let oc = &mut cats[i].1;
        if oc.clues.len() >= ROWS {
            skip(&format!("{} already has {ROWS} clues", oc.name));
            continue;
        }
        if oc.clues.iter().any(|x| x.q.eq_ignore_ascii_case(&c.q)) {
            skip("the same clue twice");
            continue;
        }
        oc.clues.push(c);
        kept += 1;
    }
    for (_, c) in cats {
        if c.clues.len() == ROWS {
            out.cats.push(c);
        } else {
            out.skipped.push(format!("{}: {} of {ROWS} clues, so it is left out", c.name, c.clues.len()));
        }
    }
    out
}

/// Whether a parsed list is enough for `mode`.
pub fn enough(mode: ListMode, p: &Parsed) -> bool {
    match mode {
        ListMode::Builtin => true,
        ListMode::Mine => p.cats.len() >= MIN_MINE,
        ListMode::Mix => !p.cats.is_empty() || !p.finals.is_empty(),
    }
}
