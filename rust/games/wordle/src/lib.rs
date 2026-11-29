//! Wordle, the party version. Everyone hunts the same hidden five-letter
//! word at once, with six guesses each, on their own phone. Each guess
//! colours its letters: green for the right letter in the right place,
//! yellow for a letter that is in the word elsewhere, grey for one that is
//! not (repeated letters only colour as often as the word holds them).
//!
//! Guesses stay on their owner's phone. The main screen only shows each player's
//! colour rows without letters, how many guesses they used and who has
//! solved it. When everyone is done (or the host ends the round) the main screen
//! reveals the word and everyone's letters.
//!
//! Scoring per round: solving with guess n scores (7 − n) × 100, so 600
//! for a first-guess hole-in-one down to 100 on the sixth. The first three
//! players to solve, in time, get +50, +30 and +15 on top. Not solving
//! scores nothing. After 3, 5 or 10 rounds the most points win.
//!
//! The host seat (`order[0]`) picks the number of rounds, starts, moves on
//! after each reveal and may end a round early.

pub mod words;

use std::collections::BTreeMap;

use couchlink_core::{export_game, Game, Player, Rng};
use serde::{Deserialize, Serialize};
use words::{Skill, Word, LEN};

pub const ROUNDS: [u32; 3] = [3, 5, 10];
pub const DEFAULT_ROUNDS: u32 = 5;
pub const MAX_GUESSES: usize = 6;
/// Speed bonus for the first, second and third solver of a round.
pub const BONUS: [u32; 3] = [50, 30, 15];

/// Points for solving with guess `n` (1-based) as the `place`-th solver.
pub fn points_for(n: usize, place: usize) -> u32 {
    let base = (MAX_GUESSES as u32 + 1).saturating_sub(n as u32) * 100;
    base + BONUS.get(place.wrapping_sub(1)).copied().unwrap_or(0)
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum Phase {
    /// The host picks how many rounds.
    Setup,
    /// Everyone is guessing.
    Play,
    /// The word and every guess are shown.
    Reveal,
    Over,
}

/// One player's round.
#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq, Eq)]
pub struct Board {
    pub guesses: Vec<String>,
    /// One "20110"-style pattern per guess.
    pub marks: Vec<String>,
    /// Place among this round's solvers (1 = first), once solved.
    pub solved: Option<u32>,
    pub done: bool,
    /// Points from this round, set at the reveal.
    pub gain: u32,
    /// Guesses refused as not a word (the phone shakes on each).
    pub rejects: u32,
    pub last_reject: String,
    /// Bot pacing: thinking steps since the last guess.
    pub think: u32,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq, Eq)]
pub struct Score {
    pub points: u32,
    pub solved: u32,
    /// Guesses used on solved rounds, for the average.
    pub tries: u32,
}

/// A finished round, for the scoreboard.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct Past {
    pub word: String,
    pub gains: BTreeMap<String, u32>,
    /// Guesses used by each solver.
    pub tries: BTreeMap<String, u32>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct State {
    pub phase: Phase,
    pub order: Vec<String>,
    /// Seats that started as bots (for pacing).
    pub bots: Vec<String>,
    pub rounds: u32,
    /// Current round, from 1 (0 before the first start).
    pub round: u32,
    pub word: String,
    pub boards: BTreeMap<String, Board>,
    pub solvers: u32,
    pub scores: BTreeMap<String, Score>,
    pub history: Vec<Past>,
    /// Answer indices already used (kept across rematches).
    pub used: Vec<u16>,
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

    fn rows(&self, pid: &str) -> Vec<(Word, [u8; LEN])> {
        let Some(b) = self.boards.get(pid) else { return vec![] };
        b.guesses
            .iter()
            .zip(&b.marks)
            .filter_map(|(g, m)| Some((words::to_word(g)?, words::parse_marks(m)?)))
            .collect()
    }
}

// ------------------------------------------------------------------ rules

fn begin_round(state: &mut State) {
    let all = words::answers();
    let mut open: Vec<u16> = (0..all.len() as u16).filter(|i| !state.used.contains(i)).collect();
    if open.is_empty() {
        state.used.clear();
        open = (0..all.len() as u16).collect();
    }
    let id = open[state.rng.below(open.len())];
    state.used.push(id);
    state.word = words::text(&all[id as usize]);
    state.round += 1;
    state.solvers = 0;
    state.boards = state.order.iter().map(|p| (p.clone(), Board::default())).collect();
    state.phase = Phase::Play;
}

fn start(state: &mut State) {
    state.round = 0;
    state.game += 1;
    state.history.clear();
    state.scores = state.order.iter().map(|p| (p.clone(), Score::default())).collect();
    begin_round(state);
}

fn end_round(state: &mut State) {
    let mut past = Past { word: state.word.clone(), gains: BTreeMap::new(), tries: BTreeMap::new() };
    for p in state.order.clone() {
        let b = state.boards.entry(p.clone()).or_default();
        b.done = true;
        b.think = 0;
        let gain = b.solved.map_or(0, |place| points_for(b.guesses.len(), place as usize));
        b.gain = gain;
        let s = state.scores.entry(p.clone()).or_default();
        s.points += gain;
        if b.solved.is_some() {
            s.solved += 1;
            s.tries += b.guesses.len() as u32;
            past.tries.insert(p.clone(), b.guesses.len() as u32);
        }
        past.gains.insert(p, gain);
    }
    state.history.push(past);
    state.phase = Phase::Reveal;
}

fn guess(state: &mut State, pid: &str, raw: &str) {
    let Some(w) = words::to_word(raw) else { return };
    let answer = match words::to_word(&state.word) {
        Some(a) => a,
        None => return,
    };
    let solvers = state.solvers;
    let Some(b) = state.boards.get_mut(pid) else { return };
    if b.done {
        return;
    }
    if !words::is_valid(&w) {
        b.rejects += 1;
        b.last_reject = words::text(&w);
        return;
    }
    let m = words::feedback(&w, &answer);
    b.guesses.push(words::text(&w));
    b.marks.push(words::marks_text(&m));
    b.think = 0;
    if m == [2; LEN] {
        b.solved = Some(solvers + 1);
        b.done = true;
        state.solvers += 1;
    } else if b.guesses.len() >= MAX_GUESSES {
        b.done = true;
    }
    if state.order.iter().all(|p| state.boards.get(p).map_or(true, |b| b.done)) {
        end_round(state);
    }
}

#[derive(Clone, Debug, Deserialize)]
#[serde(tag = "type", rename_all = "lowercase")]
pub enum Action {
    /// Host, during setup: how many rounds.
    Config { rounds: u32 },
    /// Host, during setup.
    Start,
    /// A guess for round `round` (from 1). Words that aren't in the list
    /// don't count; the phone shakes.
    Guess {
        word: String,
        #[serde(default)]
        round: Option<u32>,
    },
    /// A bot seat mulls its next guess (keeps bots at a human pace).
    Think,
    /// Host: end the round now; whoever hasn't solved it scores nothing.
    End {
        #[serde(default)]
        round: Option<u32>,
    },
    /// Host, after a reveal: the next round, or the final scores.
    Next {
        #[serde(default)]
        round: Option<u32>,
    },
    /// After the end: back to setup for a new game with fresh words.
    Rematch,
}

pub struct Wordle;

/// A stable hash, for per-seat bot traits.
fn hash(s: &str) -> u64 {
    s.bytes().fold(0xcbf2_9ce4_8422_2325u64, |h, b| (h ^ b as u64).wrapping_mul(0x0100_0000_01b3))
}

/// Each bot seat has its own strength.
pub fn bot_skill(pid: &str) -> Skill {
    match hash(pid) % 3 {
        0 => Skill::Casual,
        1 => Skill::Steady,
        _ => Skill::Sharp,
    }
}

/// Milliseconds the main screen waits between two bot moves (js `botDelay` default).
const BOT_TICK_MS: u64 = 1100;

/// Thinking steps a bot takes before guess number `n` (0-based): about
/// 6–20 seconds of play (half that at a table of only bots), split over the
/// bots still guessing, which share the main screen's one-move-per-tick bot loop.
pub fn think_steps(state: &State, pid: &str, n: usize) -> u32 {
    let base_ms: u64 = match bot_skill(pid) {
        Skill::Sharp => 11_000,
        Skill::Steady => 13_000,
        Skill::Casual => 15_000,
    };
    let jitter = hash(&format!("{pid}/{}/{}/{n}", state.game, state.round)) % 1000; // 0..1000
    let mut ms = base_ms * (650 + jitter) / 1000;
    if n == 0 {
        ms = ms * 6 / 10;
    }
    // A table of only bots (the main screen's demo) has nobody to wait for.
    if state.order.iter().all(|p| state.bots.contains(p)) {
        ms /= 2;
    }
    let active = state
        .bots
        .iter()
        .filter(|b| state.boards.get(*b).map_or(false, |x| !x.done))
        .count()
        .max(1) as u64;
    (ms / (BOT_TICK_MS * active)) as u32
}

impl Game for Wordle {
    type State = State;
    type Action = Action;
    type Public = Public;
    type Private = Private;

    fn setup(players: &[Player], seed: u64) -> State {
        let order: Vec<String> = players.iter().map(|p| p.pid.clone()).collect();
        State {
            phase: Phase::Setup,
            bots: players.iter().filter(|p| p.bot).map(|p| p.pid.clone()).collect(),
            scores: order.iter().map(|p| (p.clone(), Score::default())).collect(),
            boards: BTreeMap::new(),
            order,
            rounds: DEFAULT_ROUNDS,
            round: 0,
            word: String::new(),
            solvers: 0,
            history: vec![],
            used: vec![],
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
        let here = |r: Option<u32>, round: u32| r.map_or(true, |r| r == round);
        let before = serde_json::to_string(&*state).unwrap_or_default();
        match (state.phase, a) {
            (Phase::Setup, Action::Config { rounds }) if host && ROUNDS.contains(&rounds) => state.rounds = rounds,
            (Phase::Setup, Action::Start) if host => start(state),
            (Phase::Play, Action::Guess { word, round }) if here(round, state.round) => guess(state, pid, &word),
            (Phase::Play, Action::Think) => {
                if let Some(b) = state.boards.get_mut(pid) {
                    if !b.done {
                        b.think += 1;
                    }
                }
            }
            (Phase::Play, Action::End { round }) if host && here(round, state.round) => end_round(state),
            (Phase::Reveal, Action::Next { round }) if host && here(round, state.round) => {
                if state.round >= state.rounds {
                    state.phase = Phase::Over;
                } else {
                    begin_round(state);
                }
            }
            (Phase::Over, Action::Rematch) => {
                state.phase = Phase::Setup;
                state.round = 0;
                state.word.clear();
                state.boards.clear();
            }
            _ => return,
        }
        if serde_json::to_string(&*state).unwrap_or_default() != before {
            state.seq += 1;
        }
    }

    const BOTS: bool = true;

    /// The host bot starts and moves on after each reveal. While guessing,
    /// a bot thinks for a few steps (see [`think_steps`]) and then guesses
    /// with its seat's skill (see [`words::bot_guess`]), using only its
    /// own guesses and colours.
    fn bot(state: &mut State, pid: &str) -> Option<Action> {
        if !state.seated(pid) {
            return None;
        }
        let host = state.host() == pid;
        match state.phase {
            Phase::Setup => host.then_some(Action::Start),
            Phase::Play => {
                let b = state.boards.get(pid)?;
                if b.done {
                    return None;
                }
                if b.think < think_steps(state, pid, b.guesses.len()) {
                    return Some(Action::Think);
                }
                let rows = state.rows(pid);
                let w = words::bot_guess(&rows, bot_skill(pid), &mut state.rng);
                Some(Action::Guess { word: words::text(&w), round: Some(state.round) })
            }
            Phase::Reveal => host.then_some(Action::Next { round: Some(state.round) }),
            Phase::Over => None,
        }
    }

    fn public_view(state: &State) -> Public {
        let open = matches!(state.phase, Phase::Reveal | Phase::Over);
        let boards = state
            .order
            .iter()
            .map(|p| {
                let b = state.boards.get(p).cloned().unwrap_or_default();
                (
                    p.clone(),
                    PubBoard {
                        used: b.guesses.len(),
                        marks: b.marks,
                        solved: b.solved,
                        done: b.done,
                        gain: if open { b.gain } else { 0 },
                        letters: if open { Some(b.guesses) } else { None },
                    },
                )
            })
            .collect();
        let scores = state
            .order
            .iter()
            .map(|p| {
                let s = state.scores.get(p).cloned().unwrap_or_default();
                (p.clone(), PubScore { points: s.points, solved: s.solved, tries: s.tries, rank: state.rank(p) })
            })
            .collect();
        Public {
            phase: state.phase,
            order: state.order.clone(),
            host: state.host().to_string(),
            rounds: state.rounds,
            round_options: ROUNDS.to_vec(),
            round: state.round,
            max_guesses: MAX_GUESSES,
            word: if open && !state.word.is_empty() { Some(state.word.clone()) } else { None },
            boards,
            solvers: state.solvers,
            scores,
            history: state.history.iter().map(|h| PubPast { word: h.word.clone(), gains: h.gains.clone(), tries: h.tries.clone() }).collect(),
            winners: state.winners(),
            game: state.game,
            seq: state.seq,
        }
    }

    fn private_view(state: &State, pid: &str) -> Private {
        let public = Self::public_view(state);
        if !state.seated(pid) {
            return Private { public, spectator: true, mine: None };
        }
        let host = state.host() == pid;
        let b = state.boards.get(pid).cloned().unwrap_or_default();
        // Best colour seen for each letter: '-' unknown, then 0 / 1 / 2.
        let mut keys = [b'-'; 26];
        for (g, m) in b.guesses.iter().zip(&b.marks) {
            for (c, d) in g.bytes().zip(m.bytes()) {
                if c.is_ascii_lowercase() {
                    let k = &mut keys[(c - b'a') as usize];
                    if *k == b'-' || d > *k {
                        *k = d;
                    }
                }
            }
        }
        let phase = state.phase;
        let done_count = state.order.iter().filter(|p| state.boards.get(*p).map_or(false, |x| x.done)).count();
        Private {
            public,
            spectator: false,
            mine: Some(Mine {
                me: pid.into(),
                is_host: host,
                rows: b.guesses.iter().zip(&b.marks).map(|(g, m)| Row { word: g.clone(), marks: m.clone() }).collect(),
                keys: String::from_utf8_lossy(&keys).into_owned(),
                can_guess: phase == Phase::Play && !b.done,
                solved: b.solved,
                done: b.done,
                rejects: b.rejects,
                last_reject: b.last_reject,
                can_config: phase == Phase::Setup && host,
                can_end: phase == Phase::Play && host && done_count > 0,
                can_next: phase == Phase::Reveal && host,
                points: state.scores.get(pid).map_or(0, |s| s.points),
                rank: state.rank(pid),
            }),
        }
    }
}

// ------------------------------------------------------------------ views

#[derive(Clone, Debug, Serialize)]
pub struct PubBoard {
    pub used: usize,
    /// Colour rows, no letters.
    pub marks: Vec<String>,
    pub solved: Option<u32>,
    pub done: bool,
    pub gain: u32,
    /// The guesses themselves, only once the round is over.
    pub letters: Option<Vec<String>>,
}

#[derive(Clone, Debug, Serialize)]
pub struct PubScore {
    pub points: u32,
    pub solved: u32,
    pub tries: u32,
    pub rank: usize,
}

#[derive(Clone, Debug, Serialize)]
pub struct PubPast {
    pub word: String,
    pub gains: BTreeMap<String, u32>,
    pub tries: BTreeMap<String, u32>,
}

#[derive(Clone, Debug, Serialize)]
pub struct Public {
    pub phase: Phase,
    pub order: Vec<String>,
    pub host: String,
    pub rounds: u32,
    pub round_options: Vec<u32>,
    pub round: u32,
    pub max_guesses: usize,
    /// The hidden word, only once the round is over.
    pub word: Option<String>,
    pub boards: BTreeMap<String, PubBoard>,
    pub solvers: u32,
    pub scores: BTreeMap<String, PubScore>,
    pub history: Vec<PubPast>,
    pub winners: Vec<String>,
    pub game: u32,
    pub seq: u32,
}

#[derive(Clone, Debug, Serialize)]
pub struct Row {
    pub word: String,
    pub marks: String,
}

#[derive(Clone, Debug, Serialize)]
pub struct Mine {
    pub me: String,
    pub is_host: bool,
    pub rows: Vec<Row>,
    /// 26 characters, a–z: '-' not tried, '0' not in the word, '1' in it
    /// elsewhere, '2' placed.
    pub keys: String,
    pub can_guess: bool,
    pub solved: Option<u32>,
    pub done: bool,
    pub rejects: u32,
    pub last_reject: String,
    pub can_config: bool,
    pub can_end: bool,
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

export_game!(Wordle);

#[cfg(test)]
mod tests;
