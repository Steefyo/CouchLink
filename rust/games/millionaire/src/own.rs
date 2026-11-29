//! The room's own questions, pasted on a phone during setup.
//!
//! One question per line, fields separated by `|`, `#` starts a comment:
//!
//! ```text
//! Question | right answer | wrong 1 | wrong 2 | wrong 3
//! Category | Question | right answer | wrong 1 | wrong 2 | wrong 3
//! 7 | Question | right answer | wrong 1 | wrong 2
//! ```
//!
//! Two or three wrong answers. An optional leading number 1–15 is the rung
//! the question is asked on (its difficulty); questions without one are
//! spread over the ladder in the order they were written, easiest first.
//! A five-field line is read as a question with three wrong answers, so a
//! category needs all three.

use serde::{Deserialize, Serialize};

/// At most this many questions are kept, from at most this much text.
pub const MAX_CUSTOM: usize = 500;
pub const MAX_TEXT: usize = 50_000;
pub const MAX_QUESTION: usize = 160;
pub const MAX_ANSWER: usize = 40;

/// One of the room's own questions.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct Own {
    /// The rung it is asked on, 1..=15.
    pub lv: u8,
    pub q: String,
    /// The right answer first, then two or three wrong ones.
    pub a: Vec<String>,
}

/// A line that was left out, and why.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct Skip {
    /// From 1.
    pub line: usize,
    pub why: String,
}

fn tidy(s: &str) -> String {
    s.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// Parses pasted questions: the ones kept (with their levels) and the
/// lines skipped with the reason.
pub fn parse_questions(text: &str) -> (Vec<Own>, Vec<Skip>) {
    let mut end = text.len().min(MAX_TEXT);
    while !text.is_char_boundary(end) {
        end -= 1;
    }
    let mut kept: Vec<(Option<u8>, String, Vec<String>)> = vec![];
    let mut skipped = vec![];
    let mut seen = std::collections::HashSet::new();
    for (i, raw) in text[..end].lines().enumerate() {
        let line = raw.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let skip = |why: &str| Skip { line: i + 1, why: why.to_string() };
        let mut f: Vec<String> = line.split('|').map(tidy).collect();
        while f.last().is_some_and(String::is_empty) {
            f.pop();
        }
        let mut lv = None;
        if let Some(first) = f.first() {
            if !first.is_empty() && first.chars().all(|c| c.is_ascii_digit()) {
                match first.parse::<u8>() {
                    Ok(n) if (1..=15).contains(&n) => lv = Some(n),
                    _ => {
                        skipped.push(skip("the level must be 1 to 15"));
                        continue;
                    }
                }
                f.remove(0);
            }
        }
        if f.len() == 6 {
            f.remove(0); // a category
        }
        if !(4..=5).contains(&f.len()) {
            skipped.push(skip("needs a question, the right answer and 2 or 3 wrong ones"));
            continue;
        }
        let q = f.remove(0);
        if q.chars().count() < 3 {
            skipped.push(skip("the question is missing"));
            continue;
        }
        if q.chars().count() > MAX_QUESTION {
            skipped.push(skip("the question is longer than 160 characters"));
            continue;
        }
        if f.iter().any(String::is_empty) {
            skipped.push(skip("an answer is empty"));
            continue;
        }
        if f.iter().any(|a| a.chars().count() > MAX_ANSWER) {
            skipped.push(skip("an answer is longer than 40 characters"));
            continue;
        }
        let distinct: std::collections::HashSet<String> = f.iter().map(|a| a.to_lowercase()).collect();
        if distinct.len() != f.len() {
            skipped.push(skip("two answers are the same"));
            continue;
        }
        if !seen.insert(q.to_lowercase()) {
            skipped.push(skip("the same question twice"));
            continue;
        }
        if kept.len() >= MAX_CUSTOM {
            skipped.push(skip("more than 500 questions"));
            continue;
        }
        kept.push((lv, q, f));
    }
    // Spread the questions without a level over the ladder, in order.
    let n = kept.iter().filter(|k| k.0.is_none()).count();
    let mut k = 0;
    let own = kept
        .into_iter()
        .map(|(lv, q, a)| {
            let lv = lv.unwrap_or_else(|| {
                let l = 1 + (k * 15 / n) as u8;
                k += 1;
                l
            });
            Own { lv, q, a }
        })
        .collect();
    (own, skipped)
}
