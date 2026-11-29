//! The word lists, the colour feedback and the bot's solver.
//!
//! `answers.txt` holds the hidden words (common five-letter words, no plain
//! plurals); `words.txt` every word that is accepted as a guess, answers
//! included. Both are lowercase, one word per line. A later Lingo game can
//! reuse this module as it is.

use std::sync::OnceLock;

use couchlink_core::Rng;

pub const LEN: usize = 5;
pub type Word = [u8; LEN];

const ANSWERS: &str = include_str!("answers.txt");
const WORDS: &str = include_str!("words.txt");

fn parse(list: &'static str) -> Vec<Word> {
    let mut v: Vec<Word> = list
        .split_whitespace()
        .filter(|w| w.len() == LEN && w.bytes().all(|b| b.is_ascii_lowercase()))
        .map(|w| w.as_bytes().try_into().unwrap())
        .collect();
    v.sort_unstable();
    v.dedup();
    v
}

/// The hidden words, sorted.
pub fn answers() -> &'static [Word] {
    static A: OnceLock<Vec<Word>> = OnceLock::new();
    A.get_or_init(|| parse(ANSWERS))
}

/// Every accepted guess, sorted (answers included).
pub fn words() -> &'static [Word] {
    static W: OnceLock<Vec<Word>> = OnceLock::new();
    W.get_or_init(|| {
        let mut v = parse(WORDS);
        v.extend_from_slice(answers());
        v.sort_unstable();
        v.dedup();
        v
    })
}

/// Five lowercase letters, from any case; `None` for anything else.
pub fn to_word(s: &str) -> Option<Word> {
    let s = s.trim();
    if s.len() != LEN || !s.bytes().all(|b| b.is_ascii_alphabetic()) {
        return None;
    }
    let mut w = [0u8; LEN];
    for (i, b) in s.bytes().enumerate() {
        w[i] = b.to_ascii_lowercase();
    }
    Some(w)
}

pub fn text(w: &Word) -> String {
    String::from_utf8_lossy(w).into_owned()
}

/// Whether a guess is a real word from the lists.
pub fn is_valid(w: &Word) -> bool {
    words().binary_search(w).is_ok()
}

/// The colours of one guess against the hidden word: 2 green (right letter,
/// right place), 1 yellow (in the word, elsewhere), 0 grey. A letter is
/// only yellow as often as it is left over in the answer after the greens,
/// so a guess with two Es against a word with one E gets one colour at most.
pub fn feedback(guess: &Word, answer: &Word) -> [u8; LEN] {
    let mut res = [0u8; LEN];
    let mut left = [0u8; 26];
    for i in 0..LEN {
        if guess[i] == answer[i] {
            res[i] = 2;
        } else {
            left[(answer[i] - b'a') as usize] += 1;
        }
    }
    for i in 0..LEN {
        if res[i] == 0 {
            let c = (guess[i] - b'a') as usize;
            if left[c] > 0 {
                left[c] -= 1;
                res[i] = 1;
            }
        }
    }
    res
}

/// A pattern as one number in 0..243, for counting.
pub fn code(p: &[u8; LEN]) -> usize {
    p.iter().rev().fold(0, |acc, &d| acc * 3 + d as usize)
}

/// "20110"-style text, as the views send it.
pub fn marks_text(p: &[u8; LEN]) -> String {
    p.iter().map(|d| (b'0' + d) as char).collect()
}

pub fn parse_marks(s: &str) -> Option<[u8; LEN]> {
    let b = s.as_bytes();
    if b.len() != LEN || !b.iter().all(|c| (b'0'..=b'2').contains(c)) {
        return None;
    }
    let mut p = [0u8; LEN];
    for i in 0..LEN {
        p[i] = b[i] - b'0';
    }
    Some(p)
}

// ----------------------------------------------------------------- solver

/// How a bot seat plays.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Skill {
    /// Picks any word that fits what it knows, and now and then forgets
    /// older clues.
    Casual,
    /// Picks the fitting word with the most common letters.
    Steady,
    /// Picks the guess that splits the remaining words best (most
    /// information), even a word that cannot be the answer.
    Sharp,
}

/// The answers still possible after these guesses and their colours.
pub fn candidates(rows: &[(Word, [u8; LEN])]) -> Vec<Word> {
    answers().iter().copied().filter(|w| rows.iter().all(|(g, m)| feedback(g, w) == *m)).collect()
}

/// Positional letter counts over a set of words, for the frequency pick.
fn letter_score(pool: &[Word]) -> impl Fn(&Word) -> u32 {
    let mut pos = [[0u32; 26]; LEN];
    let mut any = [0u32; 26];
    for w in pool {
        let mut seen = [false; 26];
        for (i, &b) in w.iter().enumerate() {
            let c = (b - b'a') as usize;
            pos[i][c] += 1;
            if !seen[c] {
                seen[c] = true;
                any[c] += 1;
            }
        }
    }
    move |w: &Word| {
        let mut seen = [false; 26];
        let mut s = 0;
        for (i, &b) in w.iter().enumerate() {
            let c = (b - b'a') as usize;
            s += pos[i][c];
            if !seen[c] {
                seen[c] = true;
                s += any[c] * 2;
            }
        }
        s
    }
}

/// Expected information (bits) of a guess over a set of possible answers.
fn entropy(guess: &Word, pool: &[Word]) -> f64 {
    let mut counts = [0u32; 243];
    for w in pool {
        counts[code(&feedback(guess, w))] += 1;
    }
    let n = pool.len() as f64;
    counts.iter().filter(|&&c| c > 0).map(|&c| {
        let p = c as f64 / n;
        -p * p.log2()
    }).sum()
}

fn sample(rng: &mut Rng, pool: &[Word], n: usize) -> Vec<Word> {
    if pool.len() <= n {
        return pool.to_vec();
    }
    let mut v = pool.to_vec();
    rng.shuffle(&mut v);
    v.truncate(n);
    v
}

/// The bot's next guess, from its own guesses and colours only.
pub fn bot_guess(rows: &[(Word, [u8; LEN])], skill: Skill, rng: &mut Rng) -> Word {
    let rows: &[(Word, [u8; LEN])] = if skill == Skill::Casual && rows.len() > 2 && rng.chance(0.4) {
        // A casual player loses track of the early clues now and then.
        &rows[rows.len() - 2..]
    } else {
        rows
    };
    let mut cands = candidates(rows);
    if cands.is_empty() {
        cands = answers().to_vec();
    }
    if cands.len() <= 2 {
        return cands[rng.below(cands.len())];
    }
    match skill {
        Skill::Casual => {
            // Whatever fitting word comes to mind.
            cands[rng.below(cands.len())]
        }
        Skill::Steady => {
            // Of the few fitting words that come to mind, the one with the
            // most common letters.
            let score = letter_score(&cands);
            let pool = sample(rng, &cands, 8);
            *pool.iter().max_by_key(|w| score(w)).unwrap()
        }
        Skill::Sharp => {
            // Score a sample of guesses against a sample of answers; a
            // possible answer gets a small edge, since it could win outright.
            let targets = sample(rng, &cands, 300);
            let mut options = sample(rng, &cands, 150);
            if cands.len() > 3 {
                let score = letter_score(&cands);
                let mut wide = sample(rng, answers(), 400);
                wide.sort_by_key(|w| std::cmp::Reverse(score(w)));
                options.extend(wide.into_iter().take(60));
            }
            let fits = |w: &Word| cands.binary_search(w).is_ok();
            let n = cands.len() as f64;
            let mut best = (f64::MIN, options[0]);
            for g in &options {
                let bonus = if fits(g) { 1.0 / n * 2.0 + 0.02 } else { 0.0 };
                let e = entropy(g, &targets) + bonus;
                if e > best.0 {
                    best = (e, *g);
                }
            }
            best.1
        }
    }
}
