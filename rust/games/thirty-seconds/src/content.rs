//! Word packs (content/thirty-seconds/*.json, embedded at build time) and
//! the room's own words pasted on a phone.

use std::collections::HashSet;
use std::sync::OnceLock;

use serde::{Deserialize, Serialize};

include!(concat!(env!("OUT_DIR"), "/packs.rs"));

#[derive(Clone, Debug, Deserialize)]
pub struct Category {
    pub name: String,
    pub words: Vec<String>,
}

#[derive(Clone, Debug, Deserialize)]
pub struct Pack {
    pub id: String,
    pub name: String,
    #[serde(default)]
    pub default: bool,
    /// Language code of the words ("en", "nl").
    #[serde(default)]
    pub lang: String,
    #[serde(default)]
    pub description: String,
    pub categories: Vec<Category>,
}

impl Pack {
    pub fn size(&self) -> usize {
        self.categories.iter().map(|c| c.words.len()).sum()
    }
}

/// One word on a card, with the category it came from ("" for the room's own).
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct Word {
    pub word: String,
    #[serde(default)]
    pub cat: String,
}

pub fn parse_pack(json: &str) -> Result<Pack, String> {
    serde_json::from_str(json).map_err(|e| e.to_string())
}

/// Every pack, in display order. A pack file that does not parse is a
/// build-time mistake the tests catch; here it is left out.
pub fn packs() -> &'static [Pack] {
    static PACKS: OnceLock<Vec<Pack>> = OnceLock::new();
    PACKS.get_or_init(|| PACK_FILES.iter().filter_map(|(_, json)| parse_pack(json).ok()).collect())
}

pub fn pack(id: &str) -> Option<&'static Pack> {
    packs().iter().find(|p| p.id == id)
}

pub fn default_packs() -> Vec<String> {
    let mut ids: Vec<String> = packs().iter().filter(|p| p.default).map(|p| p.id.clone()).collect();
    if ids.is_empty() {
        ids.extend(packs().first().map(|p| p.id.clone()));
    }
    ids
}

// ------------------------------------------------------------ own words

/// At most this much pasted text, and this many words, are kept.
pub const MAX_TEXT: usize = 50_000;
pub const MAX_CUSTOM: usize = 500;
pub const MAX_WORD_LEN: usize = 40;
pub const MAX_CAT_LEN: usize = 30;

/// Where the words are dealt from.
#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum Mode {
    /// Only the packs that are switched on.
    #[default]
    Builtin,
    /// Only the pasted words.
    Mine,
    /// The pasted words as one more pack.
    Mix,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Parsed {
    pub words: Vec<Word>,
    /// (line number, reason) of lines that were left out.
    pub skipped: Vec<(usize, &'static str)>,
}

fn tidy(s: &str) -> String {
    s.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// A pasted list: one word or phrase per line, optionally `Category | word`.
/// `#` starts a comment line; empty lines are ignored.
pub fn parse_custom(text: &str) -> Parsed {
    let text: String = text.chars().take(MAX_TEXT).collect();
    let mut out = Parsed::default();
    let mut seen = HashSet::new();
    for (i, raw) in text.lines().enumerate() {
        let line = tidy(raw);
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let n = i + 1;
        if out.words.len() >= MAX_CUSTOM {
            out.skipped.push((n, "too many words"));
            continue;
        }
        let fields: Vec<String> = line.split('|').map(tidy).collect();
        let (cat, word) = match fields.as_slice() {
            [w] => (String::new(), w.clone()),
            [c, w] => (c.clone(), w.clone()),
            _ => {
                out.skipped.push((n, "more than one |"));
                continue;
            }
        };
        if word.is_empty() {
            out.skipped.push((n, "no word"));
        } else if !word.chars().any(|c| c.is_alphanumeric()) {
            out.skipped.push((n, "no letters"));
        } else if word.chars().count() > MAX_WORD_LEN {
            out.skipped.push((n, "too long"));
        } else if cat.chars().count() > MAX_CAT_LEN {
            out.skipped.push((n, "category too long"));
        } else if !seen.insert(word.to_lowercase()) {
            out.skipped.push((n, "duplicate"));
        } else {
            out.words.push(Word { word, cat });
        }
    }
    out
}
