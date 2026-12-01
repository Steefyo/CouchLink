//! Wheel of Fortune, CouchLink style: spin the wheel, call letters, solve
//! the phrase.
//!
//! Each round a puzzle from the built-in list is shown on the main screen as
//! blank tiles, with its category. On your turn you either spin the wheel,
//! buy a vowel or solve:
//! - **Spin**: the wheel lands on a wedge. A cash wedge means you call a
//!   consonant: every place it shows up earns the wedge's value in round
//!   money, and you go again; none and the turn passes. Bankrupt wipes your
//!   round money and passes the turn; Lose a Turn passes it; Free Spin gives
//!   you a token and you go again.
//! - **Buy a vowel** for 250 of your round money: you keep the turn when it is
//!   in the puzzle. When only vowels are left and you can't pay, it is free.
//! - **Solve**: a right solve banks your round money (at least 1,000) and ends
//!   the round; a wrong one passes the turn. The others lose their round money.
//!
//! A Free Spin token is used up automatically to keep your turn after a
//! missed letter, a Lose a Turn or a wrong solve (never on Bankrupt). If
//! every letter is found, whoever found the last one solves it.
//!
//! The host picks 3 to 5 rounds and whether to play the bonus round: the
//! winner gets a short puzzle with R, S, T, L, N and E shown, picks three
//! more consonants and a vowel, then has one try to solve it for a prize
//! in a sealed envelope. The highest bank wins.
//!
//! Before the game any seated player can send the room's own puzzles (see
//! [`parse_puzzles`]): built-in only, theirs only, or a mix of both. The
//! host picks which puzzle packs (content/wheel-of-fortune) are dealt.

pub mod packs;

use std::collections::BTreeMap;

use couchlink_core::{export_game, Game, Player, Rng};
use serde::{Deserialize, Serialize};
pub use couchlink_content::PackInfo;
pub use packs::{categories, entry, packs, total, Category};

pub const COLS: usize = 14;
pub const ROWS: usize = 4;
pub const VOWELS: &str = "AEIOU";
pub const VOWEL_COST: u32 = 250;
/// A right solve banks at least this much.
pub const ROUND_MIN: u32 = 1000;
pub const ROUND_OPTIONS: [u32; 3] = [3, 4, 5];
/// The letters the bonus round gives away.
pub const GIVEN: &str = "RSTLNE";
/// What the bonus envelope can hold.
pub const PRIZES: [u32; 6] = [10_000, 15_000, 20_000, 25_000, 30_000, 40_000];
/// The top wedge's value in rounds 1, 2 and 3 onwards.
pub const TOP: [u32; 3] = [2500, 3500, 5000];

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(tag = "kind", rename_all = "lowercase")]
pub enum Wedge {
    Cash { value: u32 },
    /// The big wedge, worth more each round.
    Top,
    Bankrupt,
    Lose,
    Free,
}

const fn cash(value: u32) -> Wedge {
    Wedge::Cash { value }
}

/// The wheel, clockwise from the top wedge.
pub const WHEEL: [Wedge; 24] = [
    Wedge::Top, cash(600), cash(400), cash(300), Wedge::Bankrupt, cash(900), cash(500), cash(650),
    Wedge::Free, cash(700), cash(450), cash(350), cash(800), Wedge::Lose, cash(550), cash(400),
    Wedge::Bankrupt, cash(600), cash(750), cash(300), cash(500), cash(1000), cash(450), cash(650),
];

pub fn is_vowel(c: char) -> bool {
    VOWELS.contains(c)
}

pub fn is_consonant(c: char) -> bool {
    c.is_ascii_uppercase() && !is_vowel(c)
}

/// Just the letters of a text, upper-cased: what a solve is compared on.
pub fn letters(text: &str) -> String {
    text.chars().filter(|c| c.is_ascii_alphabetic()).map(|c| c.to_ascii_uppercase()).collect()
}

/// Splits a puzzle into board lines: the fewest lines of at most `COLS`
/// that fit (two for a longer phrase that would fit on one), balanced so
/// the longest line is as short as possible. `None` if it doesn't fit.
pub fn layout(text: &str) -> Option<Vec<String>> {
    let words: Vec<&str> = text.split(' ').collect();
    if words.iter().any(|w| w.is_empty() || w.len() > COLS) {
        return None;
    }
    let lines = (1..=ROWS.min(words.len())).find(|&n| balanced(&words, n).is_some())?;
    let lines = if lines == 1 && text.len() > 10 && words.len() >= 2 { 2 } else { lines };
    balanced(&words, lines)
}

fn balanced(words: &[&str], n: usize) -> Option<Vec<String>> {
    fn go(words: &[&str], n: usize, best: &mut Option<(usize, Vec<String>)>, acc: &mut Vec<String>) {
        if n == 1 {
            let line = words.join(" ");
            acc.push(line);
            let width = acc.iter().map(String::len).max().unwrap_or(0);
            if width <= COLS && best.as_ref().map_or(true, |b| width < b.0) {
                *best = Some((width, acc.clone()));
            }
            acc.pop();
            return;
        }
        for k in 1..=words.len().saturating_sub(n - 1) {
            let line = words[..k].join(" ");
            if line.len() > COLS {
                break;
            }
            acc.push(line);
            go(&words[k..], n - 1, best, acc);
            acc.pop();
        }
    }
    if words.len() < n {
        return None;
    }
    let mut best = None;
    go(words, n, &mut best, &mut vec![]);
    best.map(|b| b.1)
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Phase {
    /// The host picks the rounds and the bonus round, then starts.
    Setup,
    /// The player on turn spins, buys a vowel or solves.
    Turn,
    /// After a cash wedge: the player on turn calls a consonant.
    Call,
    /// The puzzle is solved and shown; anyone moves on.
    Solved,
    /// The bonus player picks three consonants and a vowel.
    BonusPick,
    /// The bonus player's one try.
    BonusSolve,
    Over,
}

/// The latest spin, for the wheel animation. `off` is where in the wedge
/// it stopped, from -0.5 to 0.5 of a wedge.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct Spin {
    pub seq: u32,
    pub pid: String,
    pub wedge: usize,
    pub off: f64,
    pub from: usize,
    pub from_off: f64,
    /// Whole turns before it settles (a harder flick spins longer).
    pub turns: u32,
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Kind {
    /// A cash wedge: a consonant to call.
    Cash,
    Bankrupt,
    Lose,
    Free,
    /// A consonant found (`count` places, `amount` earned).
    Hit,
    Miss,
    /// A vowel bought and found.
    Vowel,
    /// A vowel bought that isn't there.
    NoVowel,
    Solve,
    Wrong,
    /// The bonus letters are in.
    Picks,
    BonusWin,
    BonusMiss,
}

/// The latest move, for the main screen's animations and the phones' buzz.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct Event {
    pub seq: u32,
    pub pid: String,
    pub kind: Kind,
    pub letter: Option<char>,
    /// Bonus picks.
    pub letters: Vec<char>,
    pub count: u32,
    /// Wedge value, money earned, lost, paid or banked.
    pub amount: u32,
    /// A solve tried (right or wrong).
    pub text: Option<String>,
    /// A Free Spin token kept the turn.
    pub token: bool,
    /// This move ended the round.
    pub done: bool,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq, Eq)]
pub struct Score {
    /// Money banked from solved rounds (and the bonus).
    pub bank: u32,
    /// This round's money, lost unless you solve.
    pub cash: u32,
    pub tokens: u32,
    pub solved: u32,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct Attempt {
    pub pid: String,
    pub text: String,
}

/// A finished round, for the final screen.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct RoundResult {
    pub category: String,
    pub text: String,
    pub pid: String,
    pub banked: u32,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct Bonus {
    pub pid: String,
    pub prize: u32,
    pub picks: Vec<char>,
    pub won: Option<bool>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct State {
    pub phase: Phase,
    pub order: Vec<String>,
    pub rounds: u32,
    pub bonus_on: bool,
    /// Current round, from 0.
    pub round: u32,
    /// Index into the built-in list (all packs, see [`packs::entry`]), or
    /// `total() + i` for the room's own
    /// puzzle `i`; never in a view.
    pub puzzle: Option<usize>,
    pub called: Vec<char>,
    pub attempts: Vec<Attempt>,
    /// Index into `order` of the player on turn.
    pub turn: usize,
    pub scores: BTreeMap<String, Score>,
    /// The value of the cash wedge to call a consonant for.
    pub wedge_value: u32,
    pub spin: Option<Spin>,
    pub last: Option<Event>,
    pub solver: Option<String>,
    pub results: Vec<RoundResult>,
    pub bonus: Option<Bonus>,
    pub used: Vec<usize>,
    /// The room's own puzzles, kept across rematches. Never shown to anyone
    /// until they are played.
    #[serde(default)]
    pub custom: Vec<CustomPuzzle>,
    #[serde(default)]
    pub mode: ListMode,
    /// Who sent the list.
    #[serde(default)]
    pub list_by: Option<String>,
    /// Lines skipped from the last list sent.
    #[serde(default)]
    pub skipped: u32,
    /// Ids of the puzzle packs switched on, in display order (at least one).
    #[serde(default = "packs::default_packs")]
    pub packs: Vec<String>,
    pub game: u32,
    pub seq: u32,
    pub rng: Rng,
}

impl State {
    pub fn host(&self) -> &str {
        self.order.first().map(String::as_str).unwrap_or("")
    }

    fn seated(&self, pid: &str) -> bool {
        self.order.iter().any(|p| p == pid)
    }

    pub fn text(&self) -> Option<&str> {
        self.puzzle.map(|id| self.text_of(id))
    }

    pub fn category(&self) -> Option<&str> {
        self.puzzle.map(|id| if id < total() { categories()[entry(id).0].name.as_str() } else { self.custom[id - total()].category.as_str() })
    }

    fn text_of(&self, id: usize) -> &str {
        if id < total() { entry(id).1 } else { &self.custom[id - total()].text }
    }

    /// Whether the puzzle in play is one of the room's own.
    pub fn is_custom(&self) -> bool {
        self.puzzle.is_some_and(|id| id >= total())
    }

    /// How many puzzles the list in use can deal.
    pub fn list_size(&self) -> usize {
        match self.mode {
            ListMode::Builtin => packs::pool(&self.packs).len(),
            ListMode::Mine => self.custom.len(),
            ListMode::Mix => packs::pool(&self.packs).len() + self.custom.len(),
        }
    }

    /// Whoever acts now: the player on turn, or the bonus player.
    pub fn actor(&self) -> Option<&str> {
        match self.phase {
            Phase::Turn | Phase::Call => self.order.get(self.turn).map(String::as_str),
            Phase::BonusPick | Phase::BonusSolve => self.bonus.as_ref().map(|b| b.pid.as_str()),
            _ => None,
        }
    }

    fn open(&self) -> bool {
        matches!(self.phase, Phase::Solved) || (self.phase == Phase::Over && self.bonus.as_ref().is_some_and(|b| b.won.is_some()))
    }

    /// The board lines: each character, or `None` where a letter is hidden.
    pub fn board(&self) -> Vec<Vec<Option<char>>> {
        let Some(text) = self.text() else { return vec![] };
        let open = self.open();
        layout(text)
            .unwrap_or_default()
            .iter()
            .map(|l| l.chars().map(|c| (open || !c.is_ascii_alphabetic() || self.called.contains(&c)).then_some(c)).collect())
            .collect()
    }

    fn hidden(&self) -> Vec<char> {
        self.text().map_or(vec![], |t| t.chars().filter(|c| c.is_ascii_alphabetic() && !self.called.contains(c)).collect())
    }

    /// Consonants still hidden in the puzzle: while there are none, the wheel
    /// is closed.
    pub fn consonants_left(&self) -> bool {
        self.hidden().iter().any(|c| is_consonant(*c))
    }

    fn score(&mut self, pid: &str) -> &mut Score {
        self.scores.entry(pid.to_string()).or_default()
    }

    pub fn rank(&self, pid: &str) -> usize {
        let mine = self.scores.get(pid).map_or(0, |s| s.bank);
        1 + self.order.iter().filter(|p| self.scores.get(*p).map_or(0, |s| s.bank) > mine).count()
    }

    /// The highest banks (at the end; for the bonus pick, before it).
    pub fn leaders(&self) -> Vec<String> {
        let best = self.order.iter().map(|p| self.scores.get(p).map_or(0, |s| s.bank)).max().unwrap_or(0);
        self.order.iter().filter(|p| self.scores.get(*p).map_or(0, |s| s.bank) == best).cloned().collect()
    }

    pub fn winners(&self) -> Vec<String> {
        if self.phase == Phase::Over { self.leaders() } else { vec![] }
    }

    pub fn can_buy(&self, pid: &str) -> bool {
        self.phase == Phase::Turn
            && self.actor() == Some(pid)
            && VOWELS.chars().any(|v| !self.called.contains(&v))
            && (self.scores.get(pid).map_or(0, |s| s.cash) >= VOWEL_COST || !self.consonants_left())
    }

    /// Whether a vowel is free now (only vowels left and you can't pay).
    pub fn vowel_free(&self, pid: &str) -> bool {
        !self.consonants_left() && self.scores.get(pid).map_or(0, |s| s.cash) < VOWEL_COST
    }

    fn top_value(&self) -> u32 {
        TOP[(self.round as usize).min(TOP.len() - 1)]
    }

    pub fn wedge_value(&self, w: Wedge) -> Option<u32> {
        match w {
            Wedge::Cash { value } => Some(value),
            Wedge::Top => Some(self.top_value()),
            _ => None,
        }
    }
}

// ------------------------------------------------------------ own puzzles

/// At most this many of the room's own puzzles are kept, from at most this
/// much text.
pub const MAX_CUSTOM: usize = 500;
pub const MAX_TEXT: usize = 50_000;
/// Mine only needs enough for a whole game: five rounds and the bonus.
pub const MIN_MINE: usize = 6;
/// The category shown for a puzzle sent without one.
pub const DEFAULT_CATEGORY: &str = "Puzzle";
pub const MAX_CATEGORY: usize = 24;

/// Where puzzles are dealt from.
#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum ListMode {
    /// The built-in list.
    #[default]
    Builtin,
    /// Only the room's own (needs `MIN_MINE`).
    Mine,
    /// Both: the room's own half the time while they last.
    Mix,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct CustomPuzzle {
    pub category: String,
    pub text: String,
}

/// A line that was skipped, and why.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Skipped {
    pub line: String,
    pub why: &'static str,
}

/// Reads the room's own puzzles: one per line, `phrase` or
/// `Category | phrase`; empty lines and lines starting with `#` are
/// ignored. A phrase is letters A to Z with spaces, apostrophes, hyphens
/// and `&`, at least 3 letters, and must fit the board (four rows of 14).
/// Returns the puzzles kept (upper case, in order, no repeats) and the
/// lines skipped with the reason.
pub fn parse_puzzles(text: &str) -> (Vec<CustomPuzzle>, Vec<Skipped>) {
    let text: String = text.chars().take(MAX_TEXT).collect();
    let (mut ok, mut bad) = (Vec::new(), Vec::new());
    let mut seen = std::collections::HashSet::new();
    for raw in text.lines() {
        let line = raw.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let skip = |why| Skipped { line: line.chars().take(60).collect(), why };
        let fields: Vec<&str> = line.split('|').collect();
        let (cat, phrase) = match fields.as_slice() {
            [p] => (DEFAULT_CATEGORY.to_string(), *p),
            [c, p] => {
                let c = c.split_whitespace().collect::<Vec<_>>().join(" ");
                (if c.is_empty() { DEFAULT_CATEGORY.to_string() } else { c.chars().take(MAX_CATEGORY).collect() }, *p)
            }
            _ => {
                bad.push(skip("more than one |"));
                continue;
            }
        };
        let phrase = phrase.replace(['\u{2019}', '\u{2018}'], "'").replace(['\u{2013}', '\u{2014}'], "-");
        let phrase = phrase.split_whitespace().collect::<Vec<_>>().join(" ").to_uppercase();
        if phrase.is_empty() {
            bad.push(skip("no phrase"));
        } else if !phrase.chars().all(|c| c.is_ascii_uppercase() || " '-&".contains(c)) {
            bad.push(skip("letters A to Z only"));
        } else if letters(&phrase).len() < 3 {
            bad.push(skip("at least 3 letters"));
        } else if layout(&phrase).is_none() {
            bad.push(skip("too long for the board"));
        } else if !seen.insert(letters(&phrase)) {
            bad.push(skip("already in the list"));
        } else if ok.len() < MAX_CUSTOM {
            ok.push(CustomPuzzle { category: cat, text: phrase });
        }
    }
    (ok, bad)
}

// ------------------------------------------------------------------ rules

/// A random puzzle from `ids` that passes `ok`, preferring ones not played
/// yet (a short list starts over once it runs out), or `None`.
fn pick_from(state: &mut State, ids: impl IntoIterator<Item = usize>, ok: &impl Fn(&str) -> bool) -> Option<usize> {
    let fits: Vec<usize> = ids.into_iter().filter(|i| ok(state.text_of(*i))).collect();
    if fits.is_empty() {
        return None;
    }
    let mut open: Vec<usize> = fits.iter().copied().filter(|i| !state.used.contains(i)).collect();
    if open.is_empty() {
        state.used.retain(|i| !fits.contains(i));
        open = fits;
    }
    let id = open[state.rng.below(open.len())];
    state.used.push(id);
    Some(id)
}

/// The next puzzle from the list in use. Mine only deals the room's own
/// (built-in if none of them fits, e.g. for the bonus round); Mix deals
/// theirs half the time while there are unplayed ones. Built-in puzzles
/// come from the packs switched on.
fn pick_puzzle(state: &mut State, ok: impl Fn(&str) -> bool) -> usize {
    let n = total();
    let mine = n..n + state.custom.len();
    let custom_first = match state.mode {
        ListMode::Builtin => false,
        ListMode::Mine => true,
        ListMode::Mix => mine.clone().any(|i| !state.used.contains(&i) && ok(state.text_of(i))) && state.rng.chance(0.5),
    };
    if custom_first {
        if let Some(id) = pick_from(state, mine, &ok) {
            return id;
        }
    }
    let pool = packs::pool(&state.packs);
    pick_from(state, pool.clone(), &ok).or_else(|| pick_from(state, pool, &|_: &str| true)).unwrap_or(0)
}

fn event(state: &State, pid: &str, kind: Kind) -> Event {
    Event { seq: state.seq + 1, pid: pid.into(), kind, letter: None, letters: vec![], count: 0, amount: 0, text: None, token: false, done: false }
}

fn begin_round(state: &mut State) {
    state.puzzle = Some(pick_puzzle(state, |_| true));
    state.called.clear();
    state.attempts.clear();
    state.solver = None;
    state.last = None;
    state.wedge_value = 0;
    for s in state.scores.values_mut() {
        s.cash = 0;
    }
    state.turn = state.round as usize % state.order.len().max(1);
    state.phase = Phase::Turn;
}

fn start(state: &mut State) {
    state.game += 1;
    state.round = 0;
    state.results.clear();
    state.bonus = None;
    state.scores = state.order.iter().map(|p| (p.clone(), Score::default())).collect();
    begin_round(state);
}

/// Passes the turn, unless `savable` and the player has a Free Spin token,
/// which is used up instead. Returns whether a token was used.
fn pass_turn(state: &mut State, savable: bool) -> bool {
    state.phase = Phase::Turn;
    let pid = state.order[state.turn].clone();
    let s = state.score(&pid);
    if savable && s.tokens > 0 {
        s.tokens -= 1;
        return true;
    }
    state.turn = (state.turn + 1) % state.order.len();
    false
}

fn finish_round(state: &mut State, pid: &str) {
    let s = state.score(pid);
    let banked = s.cash.max(ROUND_MIN);
    s.bank += banked;
    s.cash = 0;
    s.solved += 1;
    state.solver = Some(pid.to_string());
    state.results.push(RoundResult {
        category: state.category().unwrap_or("").to_string(),
        text: state.text().unwrap_or("").to_string(),
        pid: pid.to_string(),
        banked,
    });
    state.phase = Phase::Solved;
    if let Some(e) = &mut state.last {
        e.done = true;
        if e.kind == Kind::Solve {
            e.amount = banked;
        }
    }
}

fn spin(state: &mut State, pid: &str, power: f64) {
    let wedge = state.rng.below(WHEEL.len());
    let off = (state.rng.f64() - 0.5) * 0.76;
    let (from, from_off) = state.spin.as_ref().map_or((0, 0.0), |s| (s.wedge, s.off));
    let seq = state.spin.as_ref().map_or(0, |s| s.seq) + 1;
    let power = if power.is_finite() { power.clamp(0.0, 1.0) } else { 0.5 };
    let turns = 2 + (power * 3.0).round() as u32;
    state.spin = Some(Spin { seq, pid: pid.into(), wedge, off, from, from_off, turns });
    match WHEEL[wedge] {
        w @ (Wedge::Cash { .. } | Wedge::Top) => {
            let value = state.wedge_value(w).unwrap_or(0);
            state.wedge_value = value;
            let mut e = event(state, pid, Kind::Cash);
            e.amount = value;
            state.last = Some(e);
            state.phase = Phase::Call;
        }
        Wedge::Bankrupt => {
            let mut e = event(state, pid, Kind::Bankrupt);
            let s = state.score(pid);
            e.amount = s.cash;
            s.cash = 0;
            state.last = Some(e);
            pass_turn(state, false);
        }
        Wedge::Lose => {
            let mut e = event(state, pid, Kind::Lose);
            e.token = pass_turn(state, true);
            state.last = Some(e);
        }
        Wedge::Free => {
            state.score(pid).tokens += 1;
            state.last = Some(event(state, pid, Kind::Free));
        }
    }
}

fn count_of(state: &State, l: char) -> u32 {
    state.text().map_or(0, |t| t.chars().filter(|c| *c == l).count()) as u32
}

fn call(state: &mut State, pid: &str, l: char) {
    state.called.push(l);
    let count = count_of(state, l);
    let amount = count * state.wedge_value;
    state.score(pid).cash += amount;
    let mut e = event(state, pid, if count > 0 { Kind::Hit } else { Kind::Miss });
    e.letter = Some(l);
    e.count = count;
    e.amount = amount;
    state.phase = Phase::Turn;
    if count == 0 {
        e.token = pass_turn(state, true);
        state.last = Some(e);
        return;
    }
    state.last = Some(e);
    if state.hidden().is_empty() {
        finish_round(state, pid);
    }
}

fn buy(state: &mut State, pid: &str, l: char) {
    let free = state.vowel_free(pid);
    let paid = if free { 0 } else { VOWEL_COST };
    state.score(pid).cash -= paid;
    state.called.push(l);
    let count = count_of(state, l);
    let mut e = event(state, pid, if count > 0 { Kind::Vowel } else { Kind::NoVowel });
    e.letter = Some(l);
    e.count = count;
    e.amount = paid;
    if count == 0 {
        e.token = pass_turn(state, true);
        state.last = Some(e);
        return;
    }
    state.last = Some(e);
    if state.hidden().is_empty() {
        finish_round(state, pid);
    }
}

fn solve(state: &mut State, pid: &str, text: String) {
    let right = state.text().is_some_and(|t| letters(t) == letters(&text));
    let mut e = event(state, pid, if right { Kind::Solve } else { Kind::Wrong });
    e.text = Some(text.clone());
    if right {
        state.last = Some(e);
        finish_round(state, pid);
        return;
    }
    state.attempts.push(Attempt { pid: pid.into(), text });
    e.token = pass_turn(state, true);
    state.last = Some(e);
}

fn begin_bonus(state: &mut State) {
    let pid = state.leaders().first().cloned().unwrap_or_else(|| state.host().to_string());
    // A short puzzle that still has a few letters to find after the givens.
    state.puzzle = Some(pick_puzzle(state, |t| {
        let l = letters(t);
        l.len() <= 16 && t.split(' ').count() <= 3 && l.chars().filter(|c| !GIVEN.contains(*c)).count() >= 3
    }));
    state.called = GIVEN.chars().collect();
    state.attempts.clear();
    state.solver = None;
    state.last = None;
    for s in state.scores.values_mut() {
        s.cash = 0;
    }
    let prize = PRIZES[state.rng.below(PRIZES.len())];
    state.bonus = Some(Bonus { pid, prize, picks: vec![], won: None });
    state.phase = Phase::BonusPick;
}

/// Three new consonants and one new vowel, or `None`.
pub fn parse_picks(state: &State, text: &str) -> Option<Vec<char>> {
    let picks: Vec<char> = text.chars().filter(|c| !c.is_whitespace()).map(|c| c.to_ascii_uppercase()).collect();
    let mut seen = picks.clone();
    seen.sort();
    seen.dedup();
    let ok = picks.len() == 4
        && seen.len() == 4
        && picks.iter().all(|c| c.is_ascii_uppercase() && !state.called.contains(c))
        && picks.iter().filter(|c| is_vowel(**c)).count() == 1;
    ok.then_some(picks)
}

fn end_bonus(state: &mut State, pid: &str, text: Option<String>) {
    let right = text.as_ref().is_some_and(|t| state.text().is_some_and(|p| letters(p) == letters(t)));
    let prize = state.bonus.as_ref().map_or(0, |b| b.prize);
    let mut e = event(state, pid, if right { Kind::BonusWin } else { Kind::BonusMiss });
    e.text = text;
    e.amount = prize;
    e.done = true;
    if right {
        state.score(pid).bank += prize;
    }
    if let Some(b) = &mut state.bonus {
        b.won = Some(right);
    }
    state.last = Some(e);
    state.phase = Phase::Over;
}

#[derive(Clone, Debug, Deserialize)]
#[serde(tag = "type", rename_all = "lowercase")]
pub enum Action {
    /// Host, during setup.
    Config {
        #[serde(default)]
        rounds: Option<u32>,
        #[serde(default)]
        bonus: Option<bool>,
    },
    /// Host, during setup: the puzzle packs switched on (at least one).
    Packs { ids: Vec<String> },
    Start,
    /// On turn. `power` (0 to 1) is how hard the flick was: it only changes
    /// how long the wheel turns, not where it lands.
    Spin {
        #[serde(default)]
        power: Option<f64>,
    },
    /// After a cash wedge.
    Call { letter: char },
    /// On turn.
    Buy { letter: char },
    /// On turn, or the bonus player's one try.
    Solve { text: String },
    /// The bonus player's three consonants and a vowel.
    Pick { letters: String },
    /// The bonus player gives up.
    Pass,
    /// Any seated player, during setup: the room's own puzzles (see
    /// [`parse_puzzles`]) and how to use them.
    Custom {
        mode: ListMode,
        #[serde(default)]
        text: String,
    },
    /// From a solved puzzle to the next round (or the bonus / the end).
    Next {
        #[serde(default)]
        round: Option<u32>,
    },
    Rematch,
}

pub struct WheelOfFortune;

impl Game for WheelOfFortune {
    type State = State;
    type Action = Action;
    type Public = Public;
    type Private = Private;

    fn setup(players: &[Player], seed: u64) -> State {
        let order: Vec<String> = players.iter().map(|p| p.pid.clone()).collect();
        let scores = order.iter().map(|p| (p.clone(), Score::default())).collect();
        State {
            phase: Phase::Setup,
            order,
            rounds: 3,
            bonus_on: true,
            round: 0,
            puzzle: None,
            called: vec![],
            attempts: vec![],
            turn: 0,
            scores,
            wedge_value: 0,
            spin: None,
            last: None,
            solver: None,
            results: vec![],
            bonus: None,
            used: vec![],
            custom: vec![],
            mode: ListMode::Builtin,
            list_by: None,
            skipped: 0,
            packs: packs::default_packs(),
            game: 0,
            seq: 0,
            rng: Rng::new(seed),
        }
    }

    fn action(state: &mut State, pid: &str, a: Action) {
        if !state.seated(pid) || state.order.is_empty() {
            return;
        }
        let host = state.host() == pid;
        let mine = state.actor() == Some(pid);
        match (state.phase, a) {
            (Phase::Setup, Action::Config { rounds, bonus }) if host => {
                if let Some(r) = rounds {
                    if !ROUND_OPTIONS.contains(&r) {
                        return;
                    }
                    state.rounds = r;
                }
                match bonus {
                    Some(b) => state.bonus_on = b,
                    None if rounds.is_none() => return,
                    None => {}
                }
            }
            (Phase::Setup, Action::Packs { ids }) if host => {
                let on = couchlink_content::select(packs(), &ids);
                if on.is_empty() || packs::pool(&on).len() < MIN_MINE {
                    return;
                }
                state.packs = on;
            }
            (Phase::Setup, Action::Start) if host => start(state),
            (Phase::Setup, Action::Custom { mode, text }) => {
                let (custom, bad) = if mode == ListMode::Builtin { (vec![], vec![]) } else { parse_puzzles(&text) };
                let enough = match mode {
                    ListMode::Builtin => true,
                    ListMode::Mine => custom.len() >= MIN_MINE,
                    ListMode::Mix => !custom.is_empty(),
                };
                if !enough {
                    return;
                }
                state.list_by = (mode != ListMode::Builtin).then(|| pid.to_string());
                state.skipped = bad.len() as u32;
                state.custom = custom;
                state.mode = mode;
                state.used.retain(|i| *i < total());
            }
            (Phase::Turn, Action::Spin { power }) if mine && state.consonants_left() => spin(state, pid, power.unwrap_or(0.5)),
            (Phase::Call, Action::Call { letter }) if mine => {
                let l = letter.to_ascii_uppercase();
                if !is_consonant(l) || state.called.contains(&l) {
                    return;
                }
                call(state, pid, l);
            }
            (Phase::Turn, Action::Buy { letter }) if mine => {
                let l = letter.to_ascii_uppercase();
                if !is_vowel(l) || state.called.contains(&l) || !state.can_buy(pid) {
                    return;
                }
                buy(state, pid, l);
            }
            (Phase::Turn, Action::Solve { text }) if mine => {
                if letters(&text).is_empty() || text.len() > 80 {
                    return;
                }
                solve(state, pid, text.to_uppercase());
            }
            (Phase::Solved, Action::Next { round }) if round.map_or(true, |r| r == state.round) => {
                if state.round + 1 < state.rounds {
                    state.round += 1;
                    begin_round(state);
                } else if state.bonus_on {
                    begin_bonus(state);
                } else {
                    state.phase = Phase::Over;
                }
            }
            (Phase::BonusPick, Action::Pick { letters }) if mine => {
                let Some(picks) = parse_picks(state, &letters) else { return };
                let count = picks.iter().map(|l| count_of(state, *l)).sum();
                state.called.extend(&picks);
                let mut e = event(state, pid, Kind::Picks);
                e.letters = picks.clone();
                e.count = count;
                state.last = Some(e);
                if let Some(b) = &mut state.bonus {
                    b.picks = picks;
                }
                state.phase = Phase::BonusSolve;
            }
            (Phase::BonusSolve, Action::Solve { text }) if mine => {
                if letters(&text).is_empty() || text.len() > 80 {
                    return;
                }
                end_bonus(state, pid, Some(text.to_uppercase()));
            }
            (Phase::BonusSolve, Action::Pass) if mine => end_bonus(state, pid, None),
            (Phase::Over, Action::Rematch) => {
                state.phase = Phase::Setup;
                state.puzzle = None;
                state.called.clear();
                state.attempts.clear();
                state.solver = None;
                state.last = None;
                state.bonus = None;
                state.results.clear();
                state.round = 0;
                state.scores = state.order.iter().map(|p| (p.clone(), Score::default())).collect();
            }
            _ => return,
        }
        state.seq += 1;
    }

    const BOTS: bool = true;

    /// See [`bot_move`].
    fn bot(state: &mut State, pid: &str) -> Option<Action> {
        if !state.seated(pid) {
            return None;
        }
        let host = state.host() == pid;
        match state.phase {
            Phase::Setup => host.then_some(Action::Start),
            Phase::Solved => host.then_some(Action::Next { round: Some(state.round) }),
            Phase::Over => None,
            _ if state.actor() != Some(pid) => None,
            _ => {
                let view = Self::private_view(state, pid);
                if let Some(a) = bot_guess_custom(state, &view) {
                    return Some(a);
                }
                Some(bot_move(&view, pid, &mut state.rng))
            }
        }
    }

    fn public_view(state: &State) -> Public {
        let text = state.text();
        let hits: Vec<char> = state.called.iter().copied().filter(|l| text.is_some_and(|t| t.contains(*l))).collect();
        let misses: Vec<char> = state.called.iter().copied().filter(|l| !hits.contains(l)).collect();
        let bonus = state.bonus.as_ref().map(|b| BonusView {
            pid: b.pid.clone(),
            picks: b.picks.clone(),
            won: b.won,
            prize: b.won.map(|_| b.prize),
        });
        Public {
            phase: state.phase,
            order: state.order.clone(),
            host: state.host().to_string(),
            game: state.game,
            seq: state.seq,
            rounds: state.rounds,
            round_options: ROUND_OPTIONS.to_vec(),
            bonus_on: state.bonus_on,
            round: state.round + 1,
            in_bonus: state.bonus.is_some(),
            category: state.category().map(str::to_string),
            board: state.board(),
            solution: if state.open() { text.map(str::to_string) } else { None },
            called: state.called.clone(),
            hits,
            misses,
            consonants_left: state.puzzle.is_some() && state.consonants_left(),
            vowel_cost: VOWEL_COST,
            round_min: ROUND_MIN,
            turn: state.actor().map(str::to_string),
            wheel: WHEEL.iter().map(|w| WedgeView::of(state, *w)).collect(),
            wedge_value: (state.phase == Phase::Call).then_some(state.wedge_value),
            spin: state.spin.clone(),
            scores: state.order.iter().map(|p| (p.clone(), state.scores.get(p).cloned().unwrap_or_default())).collect(),
            ranks: state.order.iter().map(|p| (p.clone(), state.rank(p))).collect(),
            attempts: state.attempts.clone(),
            last: state.last.clone(),
            solver: state.solver.clone(),
            results: state.results.clone(),
            bonus,
            given: GIVEN.to_string(),
            packs: couchlink_content::infos(packs(), &state.packs, packs::count),
            list: ListInfo {
                mode: state.mode,
                size: state.list_size(),
                custom: state.custom.len(),
                by: state.list_by.clone(),
                skipped: state.skipped,
            },
            winners: state.winners(),
        }
    }

    fn private_view(state: &State, pid: &str) -> Private {
        let public = Self::public_view(state);
        if !state.seated(pid) {
            return Private { public, spectator: true, mine: None };
        }
        let mine = state.actor() == Some(pid);
        let s = state.scores.get(pid).cloned().unwrap_or_default();
        Private {
            public,
            spectator: false,
            mine: Some(Mine {
                me: pid.into(),
                is_host: state.host() == pid,
                can_config: state.phase == Phase::Setup && state.host() == pid,
                can_spin: state.phase == Phase::Turn && mine && state.consonants_left(),
                can_buy: state.can_buy(pid),
                vowel_free: state.phase == Phase::Turn && mine && state.vowel_free(pid),
                can_solve: matches!(state.phase, Phase::Turn | Phase::BonusSolve) && mine,
                can_call: state.phase == Phase::Call && mine,
                can_pick: state.phase == Phase::BonusPick && mine,
                can_next: state.phase == Phase::Solved,
                is_bonus: state.bonus.as_ref().is_some_and(|b| b.pid == pid),
                cash: s.cash,
                bank: s.bank,
                tokens: s.tokens,
                rank: state.rank(pid),
            }),
        }
    }
}

// -------------------------------------------------------------------- bot

/// Consonants and vowels from most to least common in English text.
const CONSONANT_FREQ: &str = "TNSRHLDCMGYPWFBVKJXQZ";
const VOWEL_FREQ: &str = "EAOIU";

fn hash(s: &str) -> u64 {
    s.bytes().fold(0xcbf2_9ce4_8422_2325u64, |h, b| (h ^ b as u64).wrapping_mul(0x0100_0000_01b3))
}

/// Percentage of the list a bot knows well enough to spot.
pub const BOT_VOCABULARY: u64 = 70;

/// Whether bot `pid` would recognise this puzzle at all.
pub fn knows(pid: &str, text: &str) -> bool {
    hash(&format!("{pid}/{text}")) % 100 < BOT_VOCABULARY
}

/// How much of a puzzle must show before bot `pid` starts to recognise it:
/// between a quarter and a half of its letters.
pub fn insight(pid: &str) -> f64 {
    0.25 + (hash(pid) % 26) as f64 / 100.0
}

/// List puzzles in the shown category that fit the board: the same lines,
/// the shown letters in place, no called letter in a hidden place, and not
/// a wrong solve already tried. Only the ones `pid` knows, when given.
pub fn candidates(v: &Public, pid: Option<&str>) -> Vec<&'static str> {
    let Some(name) = v.category.as_deref() else { return vec![] };
    let on: Vec<String> = v.packs.iter().filter(|p| p.on).map(|p| p.id.clone()).collect();
    packs::categories_on(&on)
        .into_iter()
        .map(|c| &categories()[c])
        .filter(|c| c.name == name)
        .flat_map(|c| c.puzzles.iter().map(String::as_str))
        .filter(|t| pid.map_or(true, |p| knows(p, t)))
        .filter(|t| !v.attempts.iter().any(|a| letters(&a.text) == letters(t)))
        .filter(|t| {
            let Some(lines) = layout(t) else { return false };
            lines.len() == v.board.len()
                && lines.iter().zip(&v.board).all(|(l, row)| {
                    l.len() == row.len()
                        && l.chars().zip(row).all(|(c, s)| match s {
                            Some(s) => *s == c,
                            None => c.is_ascii_alphabetic() && !v.called.contains(&c),
                        })
                })
        })
        .collect()
}

/// How many hidden places of the candidates `l` fills, over all of them.
fn fills(cands: &[&str], v: &Public, l: char) -> usize {
    let hidden: Vec<char> = v.board.iter().flatten().map(|c| c.unwrap_or('_')).collect();
    cands
        .iter()
        .map(|t| {
            let flat: Vec<char> = layout(t).unwrap_or_default().concat().chars().collect();
            flat.iter().zip(&hidden).filter(|(c, h)| **h == '_' && **c == l).count()
        })
        .sum()
}

/// The best letter of `pool` to call: the one filling most hidden places
/// in the candidates, or by English frequency (now and then the second or
/// third best) when there are none.
fn best_letter(v: &Public, cands: &[&str], pool: &str, rng: &mut Rng) -> Option<char> {
    let open: Vec<char> = pool.chars().filter(|c| !v.called.contains(c)).collect();
    if open.is_empty() {
        return None;
    }
    if !cands.is_empty() {
        let mut ranked: Vec<(char, usize)> = open.iter().map(|&l| (l, fills(cands, v, l))).collect();
        ranked.sort_by(|a, b| b.1.cmp(&a.1));
        if ranked[0].1 > 0 {
            return Some(ranked[0].0);
        }
    }
    let pick = if rng.chance(0.3) { rng.below(open.len().min(3)) } else { 0 };
    Some(open[pick])
}

/// A bot's move, from what its phone shows (the board, letters called,
/// wrong solves, the category and its own money):
/// - once enough of the puzzle shows (see [`insight`]) it thinks of the
///   list puzzles it knows that fit, and solves when only one is left and
///   most of it shows (or little is hidden);
/// - it buys a vowel when it is rich, or when only vowels are left;
/// - otherwise it spins and calls the consonant that fills most blanks in
///   the puzzles it has in mind, or the most common one left;
/// - in the bonus round it picks letters the same way, then solves if it
///   has the answer in mind, or passes.
pub fn bot_move(v: &Private, pid: &str, rng: &mut Rng) -> Action {
    let p = &v.public;
    let cells: Vec<&Option<char>> = p.board.iter().flatten().filter(|c| !matches!(c, Some(c) if !c.is_ascii_alphabetic())).collect();
    let total = cells.len().max(1);
    let hidden = cells.iter().filter(|c| c.is_none()).count();
    let shown = (total - hidden) as f64 / total as f64;
    let cands = if shown >= insight(pid) || hidden <= 3 { candidates(p, Some(pid)) } else { vec![] };
    let mine = v.mine.as_ref();
    let cash = mine.map_or(0, |m| m.cash);
    match p.phase {
        Phase::Call => {
            let l = best_letter(p, &cands, CONSONANT_FREQ, rng).unwrap_or('T');
            Action::Call { letter: l }
        }
        Phase::BonusPick => {
            let mut picks = String::new();
            let mut view = p.clone();
            for _ in 0..3 {
                let l = best_letter(&view, &cands, CONSONANT_FREQ, rng).unwrap_or('Z');
                picks.push(l);
                view.called.push(l);
            }
            picks.push(best_letter(&view, &cands, "AOIU", rng).unwrap_or('A'));
            Action::Pick { letters: picks }
        }
        // Under the bonus lights a bot blanks now and then, even on one it knows.
        Phase::BonusSolve => match rng.pick(&cands).filter(|t| knows(&format!("{pid}/bonus"), t) || cands.len() == 1 && hidden <= 2) {
            Some(t) => Action::Solve { text: t.to_string() },
            None => Action::Pass,
        },
        _ => {
            let can_buy = mine.is_some_and(|m| m.can_buy);
            let can_spin = mine.is_some_and(|m| m.can_spin);
            if cands.len() == 1 && (shown >= 0.6 || hidden <= 3 || !can_spin || (shown >= 0.45 && rng.chance(0.5))) {
                return Action::Solve { text: cands[0].to_string() };
            }
            if can_buy {
                let vowel = best_letter(p, &cands, VOWEL_FREQ, rng);
                let useful = vowel.is_some_and(|l| cands.is_empty() || fills(&cands, p, l) > 0);
                let rich = cash >= 1500 || (cash >= 600 && !cands.is_empty());
                if let Some(l) = vowel {
                    if !can_spin || (useful && rich && rng.chance(0.7)) {
                        return Action::Buy { letter: l };
                    }
                }
            }
            if can_spin {
                return Action::Spin { power: Some(0.3 + rng.f64() * 0.7) };
            }
            // Nothing to spin for and no vowel to buy: guess.
            let text = cands.first().map(|t| t.to_string()).unwrap_or_else(|| {
                p.board.iter().map(|l| l.iter().map(|c| c.unwrap_or('E')).collect::<String>()).collect::<Vec<_>>().join(" ")
            });
            Action::Solve { text }
        }
    }
}

/// The room's own puzzles aren't in any bot's head, so a bot can't work
/// them out from a list. Instead, once most of one shows, it now and then
/// "gets it" (as a person reading the board would): about a third of the
/// time with a quarter or fewer of the letters hidden, always with one
/// hidden. In the bonus round it gets one in three. Otherwise it plays on
/// letters.
fn bot_guess_custom(state: &mut State, v: &Private) -> Option<Action> {
    if !state.is_custom() || !matches!(state.phase, Phase::Turn | Phase::BonusSolve) {
        return None;
    }
    let cells: Vec<&Option<char>> = v.public.board.iter().flatten().filter(|c| !matches!(c, Some(c) if !c.is_ascii_alphabetic())).collect();
    let hidden = cells.iter().filter(|c| c.is_none()).count();
    let text = state.text()?.to_string();
    let gets_it = match state.phase {
        Phase::BonusSolve => state.rng.chance(0.35),
        _ => hidden <= 1 || (hidden * 4 <= cells.len() && state.rng.chance(0.35)),
    };
    if gets_it {
        Some(Action::Solve { text })
    } else if state.phase == Phase::BonusSolve {
        Some(Action::Pass)
    } else {
        None
    }
}

// ------------------------------------------------------------------ views

#[derive(Clone, Debug, Serialize)]
pub struct WedgeView {
    pub kind: &'static str,
    pub value: Option<u32>,
}

impl WedgeView {
    fn of(state: &State, w: Wedge) -> Self {
        let kind = match w {
            Wedge::Cash { .. } => "cash",
            Wedge::Top => "top",
            Wedge::Bankrupt => "bankrupt",
            Wedge::Lose => "lose",
            Wedge::Free => "free",
        };
        WedgeView { kind, value: state.wedge_value(w) }
    }
}

#[derive(Clone, Debug, Serialize)]
pub struct BonusView {
    pub pid: String,
    pub picks: Vec<char>,
    pub won: Option<bool>,
    /// The envelope, once it is opened.
    pub prize: Option<u32>,
}

#[derive(Clone, Debug, Serialize)]
pub struct Public {
    pub phase: Phase,
    pub order: Vec<String>,
    pub host: String,
    pub game: u32,
    pub seq: u32,
    pub rounds: u32,
    pub round_options: Vec<u32>,
    pub bonus_on: bool,
    /// The current round, from 1.
    pub round: u32,
    pub in_bonus: bool,
    pub category: Option<String>,
    /// The board lines: a letter once called (spaces and punctuation always),
    /// `null` while hidden.
    pub board: Vec<Vec<Option<char>>>,
    /// The whole puzzle, once solved.
    pub solution: Option<String>,
    pub called: Vec<char>,
    pub hits: Vec<char>,
    pub misses: Vec<char>,
    pub consonants_left: bool,
    pub vowel_cost: u32,
    pub round_min: u32,
    /// Who acts now.
    pub turn: Option<String>,
    pub wheel: Vec<WedgeView>,
    /// The cash wedge to call a consonant for.
    pub wedge_value: Option<u32>,
    pub spin: Option<Spin>,
    pub scores: BTreeMap<String, Score>,
    pub ranks: BTreeMap<String, usize>,
    pub attempts: Vec<Attempt>,
    pub last: Option<Event>,
    pub solver: Option<String>,
    pub results: Vec<RoundResult>,
    pub bonus: Option<BonusView>,
    pub given: String,
    /// The puzzle packs (names and counts only), and which are on.
    pub packs: Vec<PackInfo>,
    /// Which puzzle list is in use, without its puzzles.
    pub list: ListInfo,
    pub winners: Vec<String>,
}

/// Which puzzle list is in use: never the puzzles themselves.
#[derive(Clone, Debug, Serialize)]
pub struct ListInfo {
    pub mode: ListMode,
    /// How many puzzles it can deal.
    pub size: usize,
    /// How many of those are the room's own.
    pub custom: usize,
    pub by: Option<String>,
    pub skipped: u32,
}

#[derive(Clone, Debug, Serialize)]
pub struct Mine {
    pub me: String,
    pub is_host: bool,
    pub can_config: bool,
    pub can_spin: bool,
    pub can_buy: bool,
    pub vowel_free: bool,
    pub can_solve: bool,
    pub can_call: bool,
    pub can_pick: bool,
    pub can_next: bool,
    pub is_bonus: bool,
    pub cash: u32,
    pub bank: u32,
    pub tokens: u32,
    pub rank: usize,
}

#[derive(Clone, Debug, Serialize)]
pub struct Private {
    #[serde(flatten)]
    pub public: Public,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub spectator: bool,
    #[serde(flatten)]
    pub mine: Option<Mine>,
}

export_game!(WheelOfFortune);

#[cfg(test)]
mod tests;
