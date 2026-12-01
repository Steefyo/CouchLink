//! The survey bank: original, family-friendly questions with invented
//! "survey" answers, in the packs under content/family-feud. Every survey
//! has its question and its answers, top answer first, each with its
//! points and any other accepted wordings. Also the room's own survey.

use std::collections::HashSet;
use std::sync::OnceLock;

use serde::{Deserialize, Serialize};

use crate::matcher::{score, similarity, words};

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct Answer {
    /// What the board shows.
    pub text: String,
    pub points: u32,
    /// Every accepted wording as written, the shown one first.
    pub alts: Vec<String>,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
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
            let Some(s) = a.alts.iter().filter_map(|f| score(&input, &words(f))).min() else { continue };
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
            let sim = self.answers[i].alts.iter().map(|f| similarity(&input, &words(f).concat())).fold(0.0, f64::max);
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

// ------------------------------------------------------------ the packs

couchlink_content::include_packs!();

/// One answer as a pack writes it: the shown wording, its points and any
/// other accepted wordings.
#[derive(Clone, Debug, Deserialize)]
pub struct PackAnswer {
    pub text: String,
    pub points: u32,
    #[serde(default)]
    pub also: Vec<String>,
}

#[derive(Clone, Debug, Deserialize)]
pub struct PackSurvey {
    pub question: String,
    pub answers: Vec<PackAnswer>,
}

impl PackSurvey {
    pub fn to_question(&self) -> Question {
        Question {
            text: self.question.clone(),
            answers: self
                .answers
                .iter()
                .map(|a| Answer { text: a.text.clone(), points: a.points, alts: std::iter::once(&a.text).chain(&a.also).cloned().collect() })
                .collect(),
        }
    }
}

/// A pack's records.
#[derive(Clone, Debug, Deserialize)]
pub struct Surveys {
    pub surveys: Vec<PackSurvey>,
}

pub type Pack = couchlink_content::Pack<Surveys>;

/// Every pack, in display order.
pub fn packs() -> &'static [Pack] {
    static PACKS: OnceLock<Vec<Pack>> = OnceLock::new();
    PACKS.get_or_init(|| couchlink_content::load(PACK_FILES))
}

pub fn default_packs() -> Vec<String> {
    couchlink_content::default_ids(packs())
}

fn table() -> &'static (Vec<Question>, Vec<usize>) {
    static TABLE: OnceLock<(Vec<Question>, Vec<usize>)> = OnceLock::new();
    TABLE.get_or_init(|| {
        let (mut qs, mut of) = (vec![], vec![]);
        for (i, p) in packs().iter().enumerate() {
            for q in &p.surveys {
                qs.push(q.to_question());
                of.push(i);
            }
        }
        (qs, of)
    })
}

/// Every built-in survey, pack after pack: a built-in question id indexes
/// this.
pub fn bank() -> &'static [Question] {
    &table().0
}

/// The built-in question ids of the packs switched on, each question once.
pub fn pool(on: &[String]) -> Vec<usize> {
    let packs = packs();
    let mut seen = HashSet::new();
    table()
        .1
        .iter()
        .enumerate()
        .filter(|(_, &p)| on.contains(&packs[p].id))
        .filter(|(i, _)| seen.insert(couchlink_content::norm(&bank()[*i].text)))
        .map(|(i, _)| i)
        .collect()
}

// ------------------------------------------------------- your own survey

/// At most this many questions are kept, from at most this much text.
pub const MAX_CUSTOM: usize = 500;
pub const MAX_TEXT: usize = 50_000;
pub const MIN_ANSWERS: usize = 3;
pub const MAX_ANSWERS: usize = 8;
pub const MAX_QUESTION: usize = 150;
pub const MAX_ANSWER: usize = 40;

/// Collapses runs of white space.
fn tidy(s: &str) -> String {
    s.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// Points for answers that come without them: descending, about 100 in all.
pub fn default_points(n: usize) -> Vec<u32> {
    let total: usize = (1..=n).sum();
    (0..n).map(|i| (((n - i) * 100) as f64 / total as f64).round().max(1.0) as u32).collect()
}

/// One pasted line: `Question | answer = 38 | answer / other wording = 24 | …`.
fn parse_line(line: &str) -> Result<Question, String> {
    let parts: Vec<String> = line.split('|').map(tidy).collect();
    let text = parts[0].clone();
    if text.is_empty() {
        return Err("no question before the first |".into());
    }
    if text.chars().count() > MAX_QUESTION {
        return Err(format!("question longer than {MAX_QUESTION} characters"));
    }
    let raw: Vec<&String> = parts[1..].iter().filter(|a| !a.is_empty()).collect();
    if raw.len() < MIN_ANSWERS {
        return Err(format!("needs at least {MIN_ANSWERS} answers"));
    }
    if raw.len() > MAX_ANSWERS {
        return Err(format!("more than {MAX_ANSWERS} answers"));
    }
    let defaults = default_points(raw.len());
    let mut answers = vec![];
    let mut seen = HashSet::new();
    for (i, a) in raw.iter().enumerate() {
        let (body, points) = match a.rsplit_once('=') {
            Some((b, p)) => match p.trim().parse::<u32>() {
                Ok(n) if (1..=100).contains(&n) => (b.trim(), n),
                _ => return Err(format!("\"{a}\": points must be a number from 1 to 100")),
            },
            None => (a.as_str(), defaults[i]),
        };
        let mut alts: Vec<String> = body.split('/').map(tidy).filter(|x| !x.is_empty()).collect();
        // Wordings of one answer that read the same are simply merged.
        let mut mine = HashSet::new();
        alts.retain(|x| mine.insert(words(x).concat()));
        if alts.is_empty() {
            return Err("an empty answer".into());
        }
        for x in &alts {
            if x.chars().count() > MAX_ANSWER {
                return Err(format!("answer longer than {MAX_ANSWER} characters"));
            }
            let key = words(x).concat();
            if key.is_empty() {
                return Err(format!("\"{x}\" has no letters or digits"));
            }
            if !seen.insert(key) {
                return Err(format!("\"{x}\" is in there twice"));
            }
        }
        answers.push(Answer { text: alts[0].clone(), points, alts });
    }
    // Most popular first; equal points keep their order.
    answers.sort_by(|a, b| b.points.cmp(&a.points));
    let q = Question { text, answers };
    // Every wording must find its own answer, or the board can't be fair.
    let none = vec![false; q.answers.len()];
    for (i, a) in q.answers.iter().enumerate() {
        for x in &a.alts {
            if q.best(x, &none) != Some(i) {
                return Err(format!("\"{x}\" is too close to another answer"));
            }
        }
    }
    Ok(q)
}

/// A pasted survey: the questions kept, in order, and every skipped line
/// with its number (1-based) and the reason. Empty lines and `#` comments
/// are ignored.
pub fn parse_survey(text: &str) -> (Vec<Question>, Vec<(usize, String)>) {
    let text: String = text.chars().take(MAX_TEXT).collect();
    let (mut ok, mut bad) = (vec![], vec![]);
    let mut seen = HashSet::new();
    for (n, line) in text.lines().enumerate() {
        let line = line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        if ok.len() >= MAX_CUSTOM {
            bad.push((n + 1, format!("more than {MAX_CUSTOM} questions")));
            continue;
        }
        match parse_line(line) {
            Ok(q) => {
                if seen.insert(words(&q.text).concat()) {
                    ok.push(q);
                } else {
                    bad.push((n + 1, "the same question twice".into()));
                }
            }
            Err(e) => bad.push((n + 1, e)),
        }
    }
    (ok, bad)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_a_survey() {
        let text = "# my party\n\
            Name a fruit | Apple = 40 | Banana / bananas / plantain = 30 | Orange = 20\n\
            \n\
            Name a colour |  Red | Blue | Green | Yellow\n\
            Too few | one | two\n\
            Bad points | a = 0 | b = x | c = 5\n\
            Twice | cat | Cats | dog\n\
            Name a fruit | Pear | Plum | Fig\n\
            | a | b | c\n";
        let (ok, bad) = parse_survey(text);
        assert_eq!(ok.len(), 2, "{bad:?}");
        assert_eq!(ok[0].text, "Name a fruit");
        assert_eq!(ok[0].answers[1].alts, vec!["Banana", "plantain"]);
        assert_eq!(ok[1].answers.iter().map(|a| a.points).collect::<Vec<_>>(), vec![40, 30, 20, 10]);
        let lines: Vec<usize> = bad.iter().map(|b| b.0).collect();
        assert_eq!(lines, vec![5, 6, 7, 8, 9]);
        assert!(bad[0].1.contains("at least 3"));
        assert!(bad[2].1.contains("twice"));
        assert!(bad[3].1.contains("twice"));
    }

    #[test]
    fn sorts_by_points_and_fills_defaults() {
        let (ok, _) = parse_survey("Q | low = 5 | high = 60 | mid = 20 | none");
        let q = &ok[0];
        assert_eq!(q.answers[0].text, "high");
        assert_eq!(q.answers.last().unwrap().text, "low");
        assert_eq!(default_points(5).iter().sum::<u32>(), 100);
        assert!(default_points(8).windows(2).all(|w| w[0] >= w[1]));
    }

    #[test]
    fn caps_sizes() {
        let text: String = (0..600).map(|i| format!("Question {i} | a | b | c\n")).collect();
        let (ok, bad) = parse_survey(&text);
        assert_eq!(ok.len(), MAX_CUSTOM);
        assert_eq!(bad.len(), 100);
        let (ok, bad) = parse_survey(&format!("Q | {} | b | c", "x".repeat(60)));
        assert!(ok.is_empty() && bad[0].1.contains("longer"));
        let (ok, _) = parse_survey("Q | a | b | c | d | e | f | g | h | i");
        assert!(ok.is_empty());
    }
}
