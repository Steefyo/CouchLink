//! The word lists, written for CouchLink: common words in lower case, a to
//! z only (Dutch IJ counts as two letters), no proper nouns. The main lists
//! hold the secret words; the extra lists hold more forms (plurals, verb
//! forms) that are accepted as guesses but never picked as the secret.

use std::sync::OnceLock;

use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq, PartialOrd, Ord)]
#[serde(rename_all = "lowercase")]
pub enum Lang {
    En,
    Nl,
}

pub struct List {
    /// Secret words, upper case.
    pub words: Vec<String>,
    /// Every accepted guess (secrets and extras), sorted.
    pub accepted: Vec<String>,
}

fn parse(texts: &[&str]) -> Vec<String> {
    let mut v: Vec<String> = texts.iter().flat_map(|t| t.split_whitespace()).map(|w| w.to_ascii_uppercase()).collect();
    v.sort();
    v.dedup();
    v
}

fn build(main: &str, extra: &str) -> List {
    let words = parse(&[main]);
    let accepted = parse(&[main, extra]);
    List { words, accepted }
}

/// The list for a language and word length (5 or 6).
pub fn list(lang: Lang, len: usize) -> &'static List {
    static LISTS: OnceLock<[List; 4]> = OnceLock::new();
    let all = LISTS.get_or_init(|| {
        [
            build(include_str!("words/en5.txt"), include_str!("words/en5-extra.txt")),
            build(include_str!("words/en6.txt"), ""),
            build(include_str!("words/nl5.txt"), include_str!("words/nl5-extra.txt")),
            build(include_str!("words/nl6.txt"), ""),
        ]
    });
    let i = match lang { Lang::En => 0, Lang::Nl => 2 } + usize::from(len == 6);
    &all[i]
}

pub fn accepts(lang: Lang, len: usize, word: &str) -> bool {
    list(lang, len).accepted.binary_search_by(|w| w.as_str().cmp(word)).is_ok()
}
