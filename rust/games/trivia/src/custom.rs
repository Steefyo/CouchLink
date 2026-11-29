//! The room's own questions: a pasted list, one per line,
//! `Question | right answer | wrong 1 | wrong 2 | wrong 3` with 2 or 3
//! wrong answers and optionally a leading `Category |`. Lines starting
//! with `#` are comments. Parsed here (the rules are the authority) and
//! mirrored in the phone's live preview.
//!
//! Five fields can be read two ways; they are a category, a question and
//! two wrong answers when the second field ends with `?` and the first has
//! none, and otherwise a question with three wrong answers.

use std::collections::HashSet;

use serde::{Deserialize, Serialize};

/// At most this many questions are kept, from at most this much text.
pub const MAX_ENTRIES: usize = 500;
pub const MAX_TEXT: usize = 50_000;
pub const MAX_CAT: usize = 24;
pub const MAX_QUESTION: usize = 200;
pub const MAX_ANSWER: usize = 60;
/// "Mine only" needs at least this many questions (the shortest quiz).
pub const MIN_MINE: usize = 5;

/// Where the questions come from.
#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum ListMode {
    /// The built-in bank.
    #[default]
    Builtin,
    /// Only the room's own questions.
    Mine,
    /// Every other question is one of the room's own.
    Mix,
}

/// One of the room's own questions.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct OwnQ {
    pub cat: Option<String>,
    pub q: String,
    pub right: String,
    /// Two or three.
    pub wrong: Vec<String>,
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

fn check(f: &[String]) -> Result<OwnQ, &'static str> {
    let (cat, rest) = match f.len() {
        0..=3 => return Err("Needs a question, the right answer and 2 or 3 wrong ones"),
        4 => (None, f),
        5 if !f[0].contains('?') && f[1].ends_with('?') => (Some(&f[0]), &f[1..]),
        5 => (None, f),
        6 => (Some(&f[0]), &f[1..]),
        _ => return Err("At most 3 wrong answers"),
    };
    let cat = cat.filter(|c| !c.is_empty()).cloned();
    if cat.as_ref().is_some_and(|c| c.chars().count() > MAX_CAT) {
        return Err("Category over 24 characters");
    }
    let q = &rest[0];
    if q.chars().count() < 3 {
        return Err("The question is too short");
    }
    if q.chars().count() > MAX_QUESTION {
        return Err("Question over 200 characters");
    }
    let answers = &rest[1..];
    if answers.iter().any(|a| a.is_empty()) {
        return Err("An answer is empty");
    }
    if answers.iter().any(|a| a.chars().count() > MAX_ANSWER) {
        return Err("Answer over 60 characters");
    }
    let distinct: HashSet<String> = answers.iter().map(|a| a.to_lowercase()).collect();
    if distinct.len() != answers.len() {
        return Err("Two answers are the same");
    }
    Ok(OwnQ { cat, q: q.clone(), right: answers[0].clone(), wrong: answers[1..].to_vec() })
}

/// Parses a pasted list: the questions kept, in order, and the skipped lines.
pub fn parse_questions(text: &str) -> (Vec<OwnQ>, Vec<Skip>) {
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
            Ok(q) if !seen.insert(q.q.to_lowercase()) => "Already in the list",
            Ok(_) if ok.len() >= MAX_ENTRIES => "Over 500 questions",
            Ok(q) => {
                ok.push(q);
                continue;
            }
        };
        bad.push(Skip { line: i + 1, why });
    }
    (ok, bad)
}
