//! The survey bank: original, family-friendly questions with invented
//! "survey" answers. `survey.txt` holds one question per block: the
//! question, then one line per answer, `points Shown wording | other
//! accepted wording | …`, top answer first. Blank lines separate blocks
//! and `#` starts a comment.

use std::sync::OnceLock;

use crate::matcher::{score, similarity, words};

pub struct Answer {
    /// What the board shows.
    pub text: String,
    pub points: u32,
    /// Every accepted wording as written, the shown one first.
    pub alts: Vec<String>,
    /// Every accepted wording, the shown one first, already normalised.
    pub forms: Vec<Vec<String>>,
}

pub struct Question {
    pub text: String,
    pub answers: Vec<Answer>,
}

impl Question {
    /// The answer `typed` matches best, preferring one still hidden
    /// (`revealed[i]`) when two match equally well.
    pub fn best(&self, typed: &str, revealed: &[bool]) -> Option<usize> {
        let input = words(typed);
        let mut best: Option<(u32, bool, usize)> = None;
        for (i, a) in self.answers.iter().enumerate() {
            let Some(s) = a.forms.iter().filter_map(|f| score(&input, f)).min() else { continue };
            let key = (s, revealed.get(i).copied().unwrap_or(false), i);
            if best.map_or(true, |b| key < b) {
                best = Some(key);
            }
        }
        best.map(|b| b.2)
    }

    /// The hidden answer closest to `typed`, for when the host accepts an
    /// answer the matcher missed: the most similar wording, or the lowest
    /// answer left when nothing is alike.
    pub fn closest(&self, typed: &str, revealed: &[bool]) -> Option<usize> {
        let input = words(typed).concat();
        let hidden: Vec<usize> = (0..self.answers.len()).filter(|&i| !revealed.get(i).copied().unwrap_or(false)).collect();
        let mut best: Option<(f64, usize)> = None;
        for &i in &hidden {
            let sim = self.answers[i].forms.iter().map(|f| similarity(&input, &f.concat())).fold(0.0, f64::max);
            if best.map_or(true, |b| sim > b.0) {
                best = Some((sim, i));
            }
        }
        match best {
            Some((s, i)) if s >= 0.2 => Some(i),
            _ => hidden.last().copied(),
        }
    }
}

const SOURCE: &str = include_str!("survey.txt");

fn parse(src: &str) -> Vec<Question> {
    let mut out: Vec<Question> = vec![];
    for raw in src.lines() {
        let line = raw.split('#').next().unwrap_or("").trim();
        if line.is_empty() {
            continue;
        }
        let lead = line.split_whitespace().next().unwrap_or("");
        if let Ok(points) = lead.parse::<u32>() {
            let rest = line[lead.len()..].trim();
            let alts: Vec<&str> = rest.split('|').map(str::trim).filter(|s| !s.is_empty()).collect();
            let q = out.last_mut().expect("an answer before any question");
            q.answers.push(Answer {
                text: alts[0].to_string(),
                points,
                alts: alts.iter().map(|a| a.to_string()).collect(),
                forms: alts.iter().map(|a| words(a)).collect(),
            });
        } else {
            out.push(Question { text: line.to_string(), answers: vec![] });
        }
    }
    out
}

pub fn bank() -> &'static [Question] {
    static BANK: OnceLock<Vec<Question>> = OnceLock::new();
    BANK.get_or_init(|| parse(SOURCE))
}
