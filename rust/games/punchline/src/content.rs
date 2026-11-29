//! Card packs (content/punchline/*.json, embedded at build time) and the
//! room's own cards pasted on a phone.

use std::collections::HashSet;
use std::sync::OnceLock;

use serde::{Deserialize, Serialize};

include!(concat!(env!("OUT_DIR"), "/packs.rs"));

/// The blank in a prompt.
pub const BLANK: &str = "___";

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct Prompt {
    pub text: String,
    /// How many answers it takes, in order: 1 or 2.
    pub pick: u8,
}

#[derive(Clone, Debug, Deserialize)]
pub struct Pack {
    pub id: String,
    pub name: String,
    #[serde(default)]
    pub default: bool,
    #[serde(default)]
    pub description: String,
    pub prompts: Vec<Prompt>,
    pub answers: Vec<String>,
}

/// How many blanks a prompt has.
pub fn blanks(text: &str) -> usize {
    text.matches(BLANK).count()
}

/// Parses one pack file.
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

// ----------------------------------------------------------- own cards

/// At most this much pasted text, and this many cards, are kept.
pub const MAX_TEXT: usize = 50_000;
pub const MAX_CUSTOM: usize = 500;
pub const MAX_PROMPT_LEN: usize = 160;
pub const MAX_ANSWER_LEN: usize = 80;

/// Where the cards are dealt from.
#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum Mode {
    /// Only the packs that are switched on.
    #[default]
    Builtin,
    /// Only the pasted cards.
    Mine,
    /// The pasted cards as one more pack.
    Mix,
}

/// A pasted list, one card per line: `? prompt with ___` is a prompt (one
/// blank per answer, at most two; none means one answer at the end),
/// anything else an answer. `#` starts a comment line.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Parsed {
    pub prompts: Vec<Prompt>,
    pub answers: Vec<String>,
    /// (line number, reason) of lines that were left out.
    pub skipped: Vec<(usize, &'static str)>,
}

/// Trims, collapses spaces, and writes every run of three or more
/// underscores as one blank.
fn tidy(line: &str) -> String {
    let words: Vec<&str> = line.split_whitespace().collect();
    let mut out = String::new();
    let mut run = 0;
    let flush = |out: &mut String, run: &mut usize| {
        if *run >= 3 {
            out.push_str(BLANK);
        } else {
            out.extend(std::iter::repeat('_').take(*run));
        }
        *run = 0;
    };
    for c in words.join(" ").chars() {
        if c == '_' {
            run += 1;
        } else {
            flush(&mut out, &mut run);
            out.push(c);
        }
    }
    flush(&mut out, &mut run);
    out
}

pub fn parse_custom(text: &str) -> Parsed {
    let text: String = text.chars().take(MAX_TEXT).collect();
    let mut out = Parsed::default();
    let mut seen = HashSet::new();
    for (i, raw) in text.lines().enumerate() {
        let line = tidy(raw);
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        if out.prompts.len() + out.answers.len() >= MAX_CUSTOM {
            out.skipped.push((i + 1, "too many cards"));
            continue;
        }
        if let Some(rest) = line.strip_prefix('?') {
            let mut t = rest.trim().to_string();
            let n = blanks(&t);
            if t.is_empty() || t == BLANK {
                out.skipped.push((i + 1, "empty prompt"));
            } else if n > 2 {
                out.skipped.push((i + 1, "more than two blanks"));
            } else if t.chars().count() > MAX_PROMPT_LEN {
                out.skipped.push((i + 1, "too long"));
            } else if !seen.insert(format!("?{}", t.to_lowercase())) {
                out.skipped.push((i + 1, "duplicate"));
            } else {
                if n == 0 {
                    t = format!("{t} {BLANK}");
                }
                out.prompts.push(Prompt { text: t, pick: n.max(1) as u8 });
            }
        } else if line.contains(BLANK) {
            out.skipped.push((i + 1, "blank in an answer (start prompts with ?)"));
        } else if line.chars().count() > MAX_ANSWER_LEN {
            out.skipped.push((i + 1, "too long"));
        } else if !seen.insert(line.to_lowercase()) {
            out.skipped.push((i + 1, "duplicate"));
        } else {
            out.answers.push(line);
        }
    }
    out
}
