//! Hangman, CouchLink style: a hot-air balloon instead of a gallows.
//!
//! Rounds rotate a setter. The setter types a secret word or short phrase
//! on their phone (letters and spaces, 3 to 30 characters) or takes a
//! random one from the built-in list, whose category the main screen shows as a
//! hint. The others take turns: guess one letter, or try to solve the whole
//! thing. A right letter scores 10 points for each place it shows up; a
//! solve scores a bonus of 50 plus 10 for every letter still hidden. A
//! wrong letter or a wrong solve adds a stroke to the drawing; at the
//! seventh the balloon floats away and the setter scores 100.
//!
//! With one player there is no setter: the main screen picks every word. A bot
//! setter takes a random word too. The host seat (`order[0]`) picks how
//! many laps to play (every player sets once per lap) and starts.
//!
//! Before the first round any seated player can bring the room's own words
//! (see [`custom`]): random words then come from that list only, or from
//! both lists. The main screen only shows whose list it is and how long.
//! The host picks which word packs (content/hangman) random words come from.

pub mod custom;
pub mod packs;

use std::collections::BTreeMap;

use couchlink_core::{export_game, Game, Player, Rng};
use serde::{Deserialize, Serialize};
pub use custom::{parse_words, ListMode, OwnWord, Skip, MAX_ENTRIES, MAX_TEXT, MIN_MINE};
pub use couchlink_content::PackInfo;
pub use packs::{categories, entry, packs, total, Category};

/// Wrong guesses until the drawing is complete.
pub const LIVES: u8 = 7;
/// Points for each place a right letter shows up.
pub const LETTER_POINTS: u32 = 10;
/// Solving the whole thing scores this, plus `LETTER_POINTS` per hidden letter.
pub const SOLVE_BONUS: u32 = 50;
/// The setter's points when the drawing is completed.
pub const SETTER_POINTS: u32 = 100;
/// Laps the host can pick: every player sets once per lap.
pub const LAPS: [u32; 3] = [1, 2, 3];
/// With one player there is no setter: a lap is this many words.
pub const SOLO_LAP: u32 = 5;
pub const MIN_LEN: usize = 3;
pub const MAX_LEN: usize = 30;

/// Upper-cases a typed word or phrase and squeezes its spaces, or says why
/// it can't be used.
pub fn normalize(text: &str) -> Result<String, &'static str> {
    let words: Vec<String> = text.split_whitespace().map(|w| w.to_uppercase()).collect();
    let s = words.join(" ");
    if !s.chars().all(|c| c.is_ascii_uppercase() || c == ' ') {
        return Err("Letters A to Z and spaces only");
    }
    if s.chars().filter(|c| *c != ' ').count() < MIN_LEN {
        return Err("At least 3 letters");
    }
    if s.len() > MAX_LEN {
        return Err("At most 30 characters");
    }
    Ok(s)
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum Phase {
    /// The host picks the number of laps and starts.
    Setup,
    /// The setter types or picks the secret.
    Set,
    /// The others guess, one at a time.
    Guess,
    /// The word is shown and the round's points are in.
    Reveal,
    Over,
}

/// The word being guessed. Only the setter's phone sees `text` before the reveal.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct Secret {
    pub text: String,
    /// The list category, when the word is a random one.
    pub cat: Option<usize>,
    /// The word came from the room's own list.
    #[serde(default)]
    pub own: bool,
    /// Its category there, if it has one.
    #[serde(default)]
    pub label: Option<String>,
}

impl Secret {
    /// The category shown as a hint, from either list.
    pub fn hint(&self) -> Option<String> {
        match self.cat {
            Some(c) => categories().get(c).map(|c| c.name.clone()),
            None => self.label.clone(),
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum Kind {
    /// A right letter.
    Hit,
    /// A wrong letter.
    Miss,
    /// The whole thing solved.
    Solve,
    /// A wrong solve.
    Wrong,
}

/// The latest guess, for the main screen's animations and the phones' buzz.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct Event {
    pub seq: u32,
    pub pid: String,
    pub kind: Kind,
    /// The letter guessed (hit or miss).
    pub letter: Option<char>,
    /// How often the letter shows up.
    pub count: u32,
    /// Text tried (solve or wrong solve).
    pub text: Option<String>,
    pub points: u32,
    /// The round ended with this guess.
    pub last: bool,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(tag = "type", rename_all = "lowercase")]
pub enum Outcome {
    /// Guessed: the solver is whoever solved it or found its last letter.
    Solved { pid: String },
    /// The drawing completed: the balloon floated away.
    Away,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq, Eq)]
pub struct Score {
    pub points: u32,
    /// Points from the current round.
    pub gain: u32,
    /// Words this player solved (or finished).
    pub solved: u32,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct Attempt {
    pub pid: String,
    pub text: String,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct State {
    pub phase: Phase,
    pub order: Vec<String>,
    pub laps: u32,
    /// Current round, from 0.
    pub round: u32,
    pub setter: Option<String>,
    pub secret: Option<Secret>,
    /// Letters guessed this round, in order.
    pub guessed: Vec<char>,
    /// Wrong solves this round.
    pub attempts: Vec<Attempt>,
    pub wrong: u8,
    /// Index into `order` of the player guessing now.
    pub turn: usize,
    pub scores: BTreeMap<String, Score>,
    pub outcome: Option<Outcome>,
    pub last: Option<Event>,
    /// List ids already played, so random words don't repeat.
    pub used: Vec<usize>,
    /// The room's own words, kept across rematches. Never shown to anyone
    /// until one is in play.
    #[serde(default)]
    pub own: Vec<OwnWord>,
    #[serde(default)]
    pub mode: ListMode,
    /// Who brought the list.
    #[serde(default)]
    pub list_by: Option<String>,
    /// Lines skipped from the last pasted list.
    #[serde(default)]
    pub skipped: u32,
    /// Own-list indices already played.
    #[serde(default)]
    pub used_own: Vec<usize>,
    /// Ids of the word packs switched on, in display order (at least one).
    #[serde(default = "packs::default_packs")]
    pub packs: Vec<String>,
    /// Bumped by every start.
    pub game: u32,
    /// Bumped by every change.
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

    pub fn rounds(&self) -> u32 {
        let per_lap = if self.order.len() >= 2 { self.order.len() as u32 } else { SOLO_LAP };
        self.laps * per_lap
    }

    /// Who guesses now, in the guess phase.
    pub fn guesser(&self) -> Option<&str> {
        (self.phase == Phase::Guess).then(|| self.order.get(self.turn).map(String::as_str)).flatten()
    }

    /// The board: each character of the secret, or `None` where a letter is
    /// still hidden. Spaces always show.
    pub fn slots(&self) -> Vec<Option<char>> {
        let Some(s) = &self.secret else { return vec![] };
        let open = self.phase == Phase::Reveal || self.phase == Phase::Over;
        s.text.chars().map(|c| (open || c == ' ' || self.guessed.contains(&c)).then_some(c)).collect()
    }

    fn hidden(&self) -> u32 {
        let Some(s) = &self.secret else { return 0 };
        s.text.chars().filter(|c| *c != ' ' && !self.guessed.contains(c)).count() as u32
    }

    pub fn rank(&self, pid: &str) -> usize {
        let mine = self.scores.get(pid).map_or(0, |s| s.points);
        1 + self.order.iter().filter(|p| self.scores.get(*p).map_or(0, |s| s.points) > mine).count()
    }

    pub fn winners(&self) -> Vec<String> {
        if self.phase != Phase::Over {
            return vec![];
        }
        let best = self.order.iter().map(|p| self.scores[p].points).max().unwrap_or(0);
        self.order.iter().filter(|p| self.scores[*p].points == best).cloned().collect()
    }

    /// The next seat after `i` that guesses this round.
    fn next_guesser(&self, i: usize) -> usize {
        let n = self.order.len();
        for k in 1..=n {
            let j = (i + k) % n;
            if self.setter.as_deref() != Some(self.order[j].as_str()) {
                return j;
            }
        }
        i
    }
}

// ------------------------------------------------------------------ rules

fn random_secret(state: &mut State) {
    let own = match state.mode {
        ListMode::Builtin => false,
        ListMode::Mine => !state.own.is_empty(),
        ListMode::Mix => !state.own.is_empty() && state.rng.chance(0.5),
    };
    if own {
        return own_secret(state);
    }
    let pool = packs::pool(&state.packs);
    if pool.iter().all(|i| state.used.contains(i)) {
        state.used.clear();
    }
    let open: Vec<usize> = pool.into_iter().filter(|i| !state.used.contains(i)).collect();
    let id = open[state.rng.below(open.len())];
    state.used.push(id);
    let (cat, word) = entry(id);
    state.secret = Some(Secret { text: word.to_uppercase(), cat: Some(cat), own: false, label: None });
    state.phase = Phase::Guess;
}

fn own_secret(state: &mut State) {
    let n = state.own.len();
    if state.used_own.len() >= n {
        state.used_own.clear();
    }
    let open: Vec<usize> = (0..n).filter(|i| !state.used_own.contains(i)).collect();
    let id = open[state.rng.below(open.len())];
    state.used_own.push(id);
    let w = &state.own[id];
    state.secret = Some(Secret { text: w.text.clone(), cat: None, own: true, label: w.cat.clone() });
    state.phase = Phase::Guess;
}

/// Switches word packs on: at least one, with enough words.
fn set_packs(state: &mut State, ids: &[String]) {
    let on = couchlink_content::select(packs(), ids);
    if on.is_empty() || packs::pool(&on).len() < MIN_MINE {
        return;
    }
    state.packs = on;
    state.seq += 1;
}

/// Sets the room's list, or changes nothing if it is too short for `mode`.
fn set_list(state: &mut State, pid: &str, mode: ListMode, text: &str) {
    let (own, bad) = if mode == ListMode::Builtin { (vec![], vec![]) } else { parse_words(text) };
    let enough = match mode {
        ListMode::Builtin => true,
        ListMode::Mine => own.len() >= MIN_MINE,
        ListMode::Mix => !own.is_empty(),
    };
    if !enough {
        return;
    }
    state.list_by = (mode != ListMode::Builtin).then(|| pid.to_string());
    state.skipped = bad.len() as u32;
    state.own = own;
    state.used_own.clear();
    state.mode = mode;
    state.seq += 1;
}

fn begin_round(state: &mut State) {
    state.secret = None;
    state.guessed.clear();
    state.attempts.clear();
    state.wrong = 0;
    state.outcome = None;
    state.last = None;
    for s in state.scores.values_mut() {
        s.gain = 0;
    }
    let n = state.order.len();
    if n >= 2 {
        let si = state.round as usize % n;
        state.setter = Some(state.order[si].clone());
        state.turn = state.next_guesser(si);
        state.phase = Phase::Set;
    } else {
        state.setter = None;
        state.turn = 0;
        random_secret(state);
    }
}

fn start(state: &mut State) {
    state.round = 0;
    state.game += 1;
    state.scores = state.order.iter().map(|p| (p.clone(), Score::default())).collect();
    begin_round(state);
}

fn gain(state: &mut State, pid: &str, points: u32) {
    if let Some(s) = state.scores.get_mut(pid) {
        s.points += points;
        s.gain += points;
    }
}

fn finish(state: &mut State, outcome: Outcome) {
    match &outcome {
        Outcome::Solved { pid } => {
            if let Some(s) = state.scores.get_mut(pid) {
                s.solved += 1;
            }
        }
        Outcome::Away => {
            if let Some(setter) = state.setter.clone() {
                gain(state, &setter, SETTER_POINTS);
            }
        }
    }
    state.outcome = Some(outcome);
    state.phase = Phase::Reveal;
    if let Some(e) = &mut state.last {
        e.last = true;
    }
}

fn guess_letter(state: &mut State, pid: &str, l: char) {
    state.guessed.push(l);
    let count = state.secret.as_ref().map_or(0, |s| s.text.chars().filter(|c| *c == l).count()) as u32;
    let points = count * LETTER_POINTS;
    gain(state, pid, points);
    let kind = if count > 0 { Kind::Hit } else { Kind::Miss };
    state.last = Some(Event { seq: state.seq + 1, pid: pid.into(), kind, letter: Some(l), count, text: None, points, last: false });
    if count > 0 {
        if state.hidden() == 0 {
            finish(state, Outcome::Solved { pid: pid.into() });
            return;
        }
    } else {
        state.wrong += 1;
        if state.wrong >= LIVES {
            finish(state, Outcome::Away);
            return;
        }
    }
    state.turn = state.next_guesser(state.turn);
}

fn guess_solve(state: &mut State, pid: &str, text: String) {
    let right = state.secret.as_ref().is_some_and(|s| s.text == text);
    if right {
        let points = SOLVE_BONUS + state.hidden() * LETTER_POINTS;
        gain(state, pid, points);
        state.last = Some(Event { seq: state.seq + 1, pid: pid.into(), kind: Kind::Solve, letter: None, count: 0, text: Some(text), points, last: false });
        finish(state, Outcome::Solved { pid: pid.into() });
        return;
    }
    state.attempts.push(Attempt { pid: pid.into(), text: text.clone() });
    state.wrong += 1;
    state.last = Some(Event { seq: state.seq + 1, pid: pid.into(), kind: Kind::Wrong, letter: None, count: 0, text: Some(text), points: 0, last: false });
    if state.wrong >= LIVES {
        finish(state, Outcome::Away);
        return;
    }
    state.turn = state.next_guesser(state.turn);
}

#[derive(Clone, Debug, Deserialize)]
#[serde(tag = "type", rename_all = "lowercase")]
pub enum Action {
    /// Host, during setup.
    Config { laps: u32 },
    /// Host, during setup: the word packs switched on (at least one).
    Packs { ids: Vec<String> },
    /// Host, during setup.
    Start,
    /// Anyone, during setup: the room's own words. `text` is the pasted
    /// list (ignored for Builtin, which forgets it). Mine needs
    /// [`MIN_MINE`] good words, Mix at least one.
    Custom {
        mode: ListMode,
        #[serde(default)]
        text: String,
    },
    /// The setter's own word or phrase.
    Set { text: String },
    /// The setter takes a random word from the list.
    Random,
    /// The guesser on turn: one letter.
    Letter { letter: char },
    /// The guesser on turn: the whole thing.
    Solve { text: String },
    /// From the reveal to the next round (or the final scores).
    Next {
        #[serde(default)]
        round: Option<u32>,
    },
    /// After the end: back to setup.
    Rematch,
}

pub struct Hangman;

impl Game for Hangman {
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
            laps: 1,
            round: 0,
            setter: None,
            secret: None,
            guessed: vec![],
            attempts: vec![],
            wrong: 0,
            turn: 0,
            scores,
            outcome: None,
            last: None,
            used: vec![],
            own: vec![],
            mode: ListMode::Builtin,
            list_by: None,
            skipped: 0,
            used_own: vec![],
            packs: packs::default_packs(),
            game: 0,
            seq: 0,
            rng: Rng::new(seed),
        }
    }

    fn action(state: &mut State, pid: &str, a: Action) {
        if !state.seated(pid) {
            return;
        }
        let host = state.host() == pid;
        let setter = state.setter.as_deref() == Some(pid);
        match (state.phase, a) {
            (Phase::Setup, Action::Config { laps }) if host && LAPS.contains(&laps) => state.laps = laps,
            (Phase::Setup, Action::Packs { ids }) if host => return set_packs(state, &ids),
            (Phase::Setup, Action::Start) if host => start(state),
            (Phase::Setup, Action::Custom { mode, text }) => return set_list(state, pid, mode, &text),
            (Phase::Set, Action::Set { text }) if setter => {
                let Ok(text) = normalize(&text) else { return };
                state.secret = Some(Secret { text, cat: None, own: false, label: None });
                state.phase = Phase::Guess;
            }
            (Phase::Set, Action::Random) if setter => random_secret(state),
            (Phase::Guess, Action::Letter { letter }) if state.guesser() == Some(pid) => {
                let l = letter.to_ascii_uppercase();
                if !l.is_ascii_uppercase() || state.guessed.contains(&l) {
                    return;
                }
                guess_letter(state, pid, l);
            }
            (Phase::Guess, Action::Solve { text }) if state.guesser() == Some(pid) => {
                let Ok(text) = normalize(&text) else { return };
                if state.attempts.iter().any(|a| a.text == text) {
                    return;
                }
                guess_solve(state, pid, text);
            }
            (Phase::Reveal, Action::Next { round }) if round.map_or(true, |r| r == state.round) => {
                if state.round + 1 >= state.rounds() {
                    state.phase = Phase::Over;
                } else {
                    state.round += 1;
                    begin_round(state);
                }
            }
            (Phase::Over, Action::Rematch) => {
                state.phase = Phase::Setup;
                state.setter = None;
                state.secret = None;
                state.guessed.clear();
                state.attempts.clear();
                state.wrong = 0;
                state.outcome = None;
                state.last = None;
                state.round = 0;
            }
            _ => return,
        }
        state.seq += 1;
    }

    const BOTS: bool = true;

    /// The host bot starts and moves on after each reveal. A bot setter
    /// takes a random word. A bot guesser works from what the main screen shows: the
    /// pattern, the letters tried, the wrong solves and the category hint.
    /// It keeps the list words it knows that still fit, guesses the letter
    /// most of them contain, and solves once one is left (see [`bot_guess`]).
    /// The room's own words are never in its vocabulary: for those it goes
    /// by letter frequency, like for a typed word. Bots never bring a list.
    fn bot(state: &mut State, pid: &str) -> Option<Action> {
        if !state.seated(pid) {
            return None;
        }
        let host = state.host() == pid;
        match state.phase {
            Phase::Setup => host.then_some(Action::Start),
            Phase::Set => (state.setter.as_deref() == Some(pid)).then_some(Action::Random),
            Phase::Guess => {
                if state.guesser() != Some(pid) {
                    return None;
                }
                let view = Self::public_view(state);
                Some(bot_guess(&view, pid, &mut state.rng))
            }
            Phase::Reveal => host.then_some(Action::Next { round: Some(state.round) }),
            Phase::Over => None,
        }
    }

    fn public_view(state: &State) -> Public {
        let open = matches!(state.phase, Phase::Reveal | Phase::Over);
        let secret = state.secret.as_ref();
        let hits: Vec<char> = state.guessed.iter().copied().filter(|l| secret.is_some_and(|s| s.text.contains(*l))).collect();
        let misses: Vec<char> = state.guessed.iter().copied().filter(|l| !hits.contains(l)).collect();
        let built = packs::pool(&state.packs).len();
        Public {
            phase: state.phase,
            order: state.order.clone(),
            host: state.host().to_string(),
            game: state.game,
            seq: state.seq,
            laps: state.laps,
            lap_options: LAPS.to_vec(),
            round: state.round + 1,
            rounds: state.rounds(),
            setter: state.setter.clone(),
            hint: secret.and_then(Secret::hint),
            custom: secret.is_some_and(|s| s.cat.is_none() && !s.own),
            own: secret.is_some_and(|s| s.own),
            slots: state.slots(),
            word: if open { secret.map(|s| s.text.clone()) } else { None },
            guessed: state.guessed.clone(),
            hits,
            misses,
            attempts: state.attempts.clone(),
            wrong: state.wrong,
            lives: LIVES,
            turn: state.guesser().map(str::to_string),
            scores: state.order.iter().map(|p| (p.clone(), state.scores.get(p).cloned().unwrap_or_default())).collect(),
            ranks: state.order.iter().map(|p| (p.clone(), state.rank(p))).collect(),
            outcome: state.outcome.clone(),
            last: state.last.clone(),
            winners: state.winners(),
            packs: couchlink_content::infos(packs(), &state.packs, packs::count),
            list: ListInfo {
                mode: state.mode,
                size: match state.mode {
                    ListMode::Builtin => built,
                    ListMode::Mine => state.own.len(),
                    ListMode::Mix => built + state.own.len(),
                },
                custom: state.own.len(),
                by: state.list_by.clone(),
                skipped: state.skipped,
            },
        }
    }

    fn private_view(state: &State, pid: &str) -> Private {
        let public = Self::public_view(state);
        if !state.seated(pid) {
            return Private { public, spectator: true, mine: None };
        }
        let host = state.host() == pid;
        let setter = state.setter.as_deref() == Some(pid);
        Private {
            public,
            spectator: false,
            mine: Some(Mine {
                me: pid.into(),
                is_host: host,
                is_setter: setter,
                secret: if setter { state.secret.as_ref().map(|s| s.text.clone()) } else { None },
                can_config: state.phase == Phase::Setup && host,
                can_list: state.phase == Phase::Setup,
                can_set: state.phase == Phase::Set && setter,
                can_guess: state.guesser() == Some(pid),
                can_next: state.phase == Phase::Reveal,
                points: state.scores.get(pid).map_or(0, |s| s.points),
                rank: state.rank(pid),
            }),
        }
    }
}

// -------------------------------------------------------------------- bot

/// English letters from most to least common, for words not on the list.
const FREQ: &str = "ETAOINSRHLDCUMFPGWYBVKXJQZ";

/// Whether a bot seat has `word` in its vocabulary: each bot knows its own
/// two thirds or so of the list, so bots can be fooled and differ.
pub fn knows(pid: &str, word: &str) -> bool {
    let h = format!("{pid}/{word}").bytes().fold(0xcbf2_9ce4_8422_2325u64, |h, b| (h ^ b as u64).wrapping_mul(0x0100_0000_01b3));
    h % 100 < BOT_VOCABULARY
}

/// Percentage of the list a bot knows.
pub const BOT_VOCABULARY: u64 = 65;

/// List words (upper case) that fit what the main screen shows: the pattern, the
/// letters tried and the wrong solves; within the hinted category when
/// `use_hint` is set; only the words `pid` knows, when given.
pub fn candidates(v: &Public, use_hint: bool, pid: Option<&str>) -> Vec<String> {
    let on: Vec<String> = v.packs.iter().filter(|p| p.on).map(|p| p.id.clone()).collect();
    let cats: Vec<usize> = match (&v.hint, use_hint) {
        (Some(h), true) => packs::categories_on(&on).into_iter().filter(|&c| categories()[c].name == *h).collect(),
        _ => packs::categories_on(&on),
    };
    let mut out = vec![];
    for ci in cats {
        for w in &categories()[ci].words {
            if w.len() != v.slots.len() || pid.is_some_and(|p| !knows(p, w)) {
                continue;
            }
            let w = w.to_uppercase();
            let fits = w.chars().zip(&v.slots).all(|(c, s)| match s {
                Some(s) => *s == c,
                None => c != ' ' && !v.guessed.contains(&c),
            });
            if fits && !v.attempts.iter().any(|a| a.text == w) {
                out.push(w);
            }
        }
    }
    out
}

/// A bot's guess from the public view, played like a person who knows a
/// lot of words (see [`knows`]) but can't scan a whole list in their head:
/// - it solves when only one list word fits and enough of it shows (half
///   the letters within the hinted category, a third across the list);
/// - otherwise it guesses the letter found in most of the list words that
///   fit the pattern (any category), now and then the second or third best;
/// - for a typed word that is not on the list, English letter frequency.
pub fn bot_guess(v: &Public, pid: &str, rng: &mut Rng) -> Action {
    let letters = v.slots.iter().filter(|c| **c != Some(' ')).count().max(1);
    let shown = v.slots.iter().filter(|c| matches!(c, Some(c) if *c != ' ')).count();
    let in_hint = candidates(v, true, Some(pid));
    let all = candidates(v, false, Some(pid));
    if in_hint.len() == 1 && shown * 2 >= letters {
        return Action::Solve { text: in_hint[0].clone() };
    }
    if all.len() == 1 && shown * 3 >= letters {
        return Action::Solve { text: all[0].clone() };
    }
    let open: Vec<char> = FREQ.chars().filter(|l| !v.guessed.contains(l)).collect();
    let mut ranked: Vec<(char, usize)> = open.iter().map(|&l| (l, all.iter().filter(|w| w.contains(l)).count())).collect();
    // Stable sort keeps the frequency order between equal counts.
    ranked.sort_by(|a, b| b.1.cmp(&a.1));
    let useful = if all.is_empty() { ranked.len() } else { ranked.iter().filter(|r| r.1 > 0).count().max(1) };
    let pick = if rng.chance(0.25) { rng.below(useful.min(3)) } else { 0 };
    Action::Letter { letter: ranked[pick].0 }
}

// ------------------------------------------------------------------ views

#[derive(Clone, Debug, Serialize)]
pub struct Public {
    pub phase: Phase,
    pub order: Vec<String>,
    pub host: String,
    pub game: u32,
    pub seq: u32,
    pub laps: u32,
    pub lap_options: Vec<u32>,
    /// The current round, from 1.
    pub round: u32,
    pub rounds: u32,
    pub setter: Option<String>,
    /// The list category of a random word.
    pub hint: Option<String>,
    /// The setter typed this one.
    pub custom: bool,
    /// A random word from the room's own list.
    pub own: bool,
    /// One per character: the letter once found, `null` while hidden.
    pub slots: Vec<Option<char>>,
    /// The whole word, once the round is over.
    pub word: Option<String>,
    pub guessed: Vec<char>,
    pub hits: Vec<char>,
    pub misses: Vec<char>,
    pub attempts: Vec<Attempt>,
    pub wrong: u8,
    pub lives: u8,
    /// Who guesses now.
    pub turn: Option<String>,
    pub scores: BTreeMap<String, Score>,
    pub ranks: BTreeMap<String, usize>,
    pub outcome: Option<Outcome>,
    pub last: Option<Event>,
    pub winners: Vec<String>,
    /// The word packs (names and counts only), and which are on.
    pub packs: Vec<PackInfo>,
    pub list: ListInfo,
}

/// Which word list random words come from, without the words.
#[derive(Clone, Debug, Serialize)]
pub struct ListInfo {
    pub mode: ListMode,
    /// How many different words it can pick from.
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
    pub is_setter: bool,
    /// The setter's own secret.
    pub secret: Option<String>,
    pub can_config: bool,
    /// May bring the room's own words now.
    pub can_list: bool,
    pub can_set: bool,
    pub can_guess: bool,
    pub can_next: bool,
    pub points: u32,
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

export_game!(Hangman);

#[cfg(test)]
mod tests;
