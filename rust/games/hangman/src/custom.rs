//! The room's own words: a pasted list, one entry per line, either
//! `word or phrase` or `Category | word or phrase`. Lines starting with `#`
//! are comments. Parsed here (the rules are the authority) and mirrored in
//! the phone's live preview.

use std::collections::HashSet;

use serde::{Deserialize, Serialize};

use crate::normalize;

/// At most this many entries are kept, from at most this much text.
pub const MAX_ENTRIES: usize = 500;
pub const MAX_TEXT: usize = 50_000;
/// A category is at most this long.
pub const MAX_CAT: usize = 24;
/// "Mine only" needs at least this many words (a solo lap).
pub const MIN_MINE: usize = 5;

/// Where random words come from.
#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum ListMode {
    /// The built-in list.
    #[default]
    Builtin,
    /// Only the room's own words.
    Mine,
    /// Both: each random word is the room's own about half the time.
    Mix,
}

/// One of the room's own words, upper case, with its category if given.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct OwnWord {
    pub cat: Option<String>,
    pub text: String,
}

/// A line that was not used, and why (1-based line number).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Skip {
    pub line: usize,
    pub why: &'static str,
}

fn squeeze(s: &str) -> String {
    s.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// Parses a pasted list: the words kept, in order, and the skipped lines.
pub fn parse_words(text: &str) -> (Vec<OwnWord>, Vec<Skip>) {
    let text: String = text.chars().take(MAX_TEXT).collect();
    let (mut ok, mut bad) = (Vec::new(), Vec::new());
    let mut seen = HashSet::new();
    for (i, raw) in text.lines().enumerate() {
        let line = raw.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let mut skip = |why| bad.push(Skip { line: i + 1, why });
        let fields: Vec<String> = line.split('|').map(squeeze).collect();
        let (cat, word) = match fields.as_slice() {
            [w] => (None, w.as_str()),
            [c, w] => ((!c.is_empty()).then(|| c.clone()), w.as_str()),
            _ => {
                skip("Use: word, or Category | word");
                continue;
            }
        };
        if cat.as_ref().is_some_and(|c| c.chars().count() > MAX_CAT) {
            skip("Category over 24 characters");
            continue;
        }
        let text = match normalize(word) {
            Ok(t) => t,
            Err(why) => {
                skip(why);
                continue;
            }
        };
        if !seen.insert(text.clone()) {
            skip("Already in the list");
        } else if ok.len() >= MAX_ENTRIES {
            skip("Over 500 entries");
        } else {
            ok.push(OwnWord { cat, text });
        }
    }
    (ok, bad)
}
