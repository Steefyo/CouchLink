//! The room's own cards: a pasted list, one per line, `Title | Artist | Year`.
//! Lines starting with `#` are comments. Parsed here (the rules are the
//! authority) and mirrored in the phone's live preview.

use std::collections::HashSet;

use serde::{Deserialize, Serialize};

/// At most this many cards are kept, from at most this much text.
pub const MAX_ENTRIES: usize = 500;
pub const MAX_TEXT: usize = 50_000;
pub const MAX_TITLE: usize = 80;
pub const MAX_ARTIST: usize = 60;
/// Years a card may have (also the ends of a timeline).
pub const YEAR_MIN: u16 = 1900;
pub const YEAR_MAX: u16 = 2030;
/// "Mine only" needs at least this many cards: a starting card each and
/// enough to play a short game.
pub const MIN_MINE: usize = 20;

/// Where the cards come from.
#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum ListMode {
    /// The built-in songs.
    #[default]
    Builtin,
    /// Only the room's own cards.
    Mine,
    /// Every other card drawn is one of the room's own.
    Mix,
}

/// One of the room's own cards.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct OwnCard {
    pub title: String,
    pub artist: String,
    pub year: u16,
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

fn check(f: &[String]) -> Result<OwnCard, &'static str> {
    if f.len() < 3 {
        return Err("Needs Title | Artist | Year");
    }
    if f.len() > 3 {
        return Err("Too many | (Title | Artist | Year)");
    }
    let (title, artist, year) = (&f[0], &f[1], &f[2]);
    if title.is_empty() {
        return Err("The title is empty");
    }
    if artist.is_empty() {
        return Err("The artist is empty");
    }
    if title.chars().count() > MAX_TITLE {
        return Err("Title over 80 characters");
    }
    if artist.chars().count() > MAX_ARTIST {
        return Err("Artist over 60 characters");
    }
    if year.len() != 4 || !year.bytes().all(|b| b.is_ascii_digit()) {
        return Err("The year must be four digits, like 1985");
    }
    let y: u16 = year.parse().map_err(|_| "The year must be four digits, like 1985")?;
    if !(YEAR_MIN..=YEAR_MAX).contains(&y) {
        return Err("Year outside 1900–2030");
    }
    Ok(OwnCard { title: title.clone(), artist: artist.clone(), year: y })
}

/// Parses a pasted list: the cards kept, in order, and the skipped lines.
pub fn parse_cards(text: &str) -> (Vec<OwnCard>, Vec<Skip>) {
    let text: String = text.chars().take(MAX_TEXT).collect();
    let (mut ok, mut bad) = (Vec::new(), Vec::new());
    let mut seen = HashSet::new();
    for (i, raw) in text.lines().enumerate() {
        let line = raw.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let fields: Vec<String> = line.split('|').map(squeeze).collect();
        let why = match check(&fields) {
            Err(why) => why,
            Ok(c) if !seen.insert(format!("{}|{}", c.title.to_lowercase(), c.artist.to_lowercase())) => "Already in the list",
            Ok(_) if ok.len() >= MAX_ENTRIES => "Over 500 cards",
            Ok(c) => {
                ok.push(c);
                continue;
            }
        };
        bad.push(Skip { line: i + 1, why });
    }
    (ok, bad)
}
