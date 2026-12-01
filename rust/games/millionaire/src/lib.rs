//! Who Wants to Be a Millionaire, for a couch. Players take turns in the hot
//! seat: one climb each per round, up a ladder of fifteen questions of rising
//! difficulty, from 100 to 1,000,000, with safe havens at 1,000 and 32,000.
//! The climber may walk away with their winnings at any question, and has
//! three lifelines per climb: 50:50, Ask the Audience (everyone else in the
//! room votes on their phone) and Phone a Friend (another player gets the
//! question on their phone and answers it). Everyone not in the hot seat
//! also answers every question secretly for play-along points.
//!
//! Hidden information: the right answer stays in the state until the climber
//! locks in and it is revealed (or walks away). Play-along picks stay secret
//! until the reveal; the audience chart only shows counts.
//!
//! The rules never read a clock. The host seat (`order[0]`) sets up the show
//! (rounds, and which question packs from content/millionaire are on) and
//! can push it along when a climber stalls (reveal, next, close the vote,
//! hang up).

mod own;
pub mod packs;

use std::collections::BTreeMap;

pub use couchlink_content::PackInfo;
pub use packs::{bank, packs, Q};
pub use own::{parse_questions, Own, Skip, MAX_CUSTOM, MAX_TEXT};
use couchlink_core::{export_game, Game, Player, Rng};
use serde::{Deserialize, Serialize};

/// The money ladder, question 1 to 15.
pub const LADDER: [u32; 15] =
    [100, 200, 300, 500, 1_000, 2_000, 4_000, 8_000, 16_000, 32_000, 64_000, 125_000, 250_000, 500_000, 1_000_000];
/// Rungs (questions answered) that are safe: a wrong answer later still pays these.
pub const HAVENS: [usize; 2] = [5, 10];
pub const TOP: usize = 15;
/// How many climbs each player gets, as the host can pick.
pub const ROUNDS: [u32; 3] = [1, 2, 3];
/// Play-along points per question number for a right answer.
pub const PLAY_POINTS: u32 = 10;
/// How many times a bot in the hot seat waits ("thinks") per phase before
/// it moves on without everyone.
pub const MAX_PONDER: u32 = 8;
/// Studio audience size when nobody else is in the room.
pub const STUDIO: u32 = 100;
/// "Mine only" needs at least one full climb of the room's own questions.
pub const MIN_MINE: usize = 15;
/// In Mix, the chance a rung is asked from the room's own questions when
/// it has an unused one for that level.
pub const MIX_OWN: f64 = 0.5;

/// Where the questions come from.
#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum ListMode {
    #[default]
    Builtin,
    Mine,
    Mix,
}

/// Money held after `level` right answers.
pub fn money(level: usize) -> u32 {
    if level == 0 { 0 } else { LADDER[level.min(TOP) - 1] }
}

/// The safe haven reached after `level` right answers (0 if none).
pub fn safe_level(level: usize) -> usize {
    HAVENS.iter().copied().filter(|&h| h <= level).max().unwrap_or(0)
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum Phase {
    /// The host picks the number of rounds.
    Setup,
    /// The next climber takes the hot seat.
    Seat,
    /// The question is up; the climber thinks, uses lifelines, locks in or walks.
    Question,
    /// Ask the Audience: everyone else votes.
    Audience,
    /// Phone a Friend: the friend answers on their phone.
    Phone,
    /// Final answer! The pause before the reveal.
    Locked,
    /// The right answer is shown.
    Reveal,
    Over,
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum Outcome {
    /// Right, and the climb goes on.
    Right,
    /// Wrong: down to the last safe haven.
    Wrong,
    /// Walked away with the winnings.
    Walked,
    /// Right on question 15.
    Million,
}

impl Outcome {
    pub fn ends_climb(self) -> bool {
        self != Outcome::Right
    }
}

/// The question being asked, with its answers in the shuffled order.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct Asked {
    /// Index in [`bank`], or in the room's own questions when `own`.
    pub id: usize,
    #[serde(default)]
    pub own: bool,
    pub text: String,
    /// Three or four answers (the room's own questions may have three).
    pub answers: Vec<String>,
    pub correct: u8,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct Call {
    pub friend: String,
    /// What the friend said (None: no idea, or no answer yet).
    pub said: Option<u8>,
    /// The call is over.
    pub done: bool,
}

/// One finished climb.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct Climb {
    pub pid: String,
    pub round: u32,
    /// Right answers given.
    pub level: usize,
    pub won: u32,
    pub outcome: Outcome,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct State {
    pub phase: Phase,
    pub order: Vec<String>,
    /// Seats that started as bots (a bot climber doesn't wait for these).
    pub bots: Vec<String>,
    pub rounds: u32,
    /// Current round, from 0.
    pub round: u32,
    /// Index in `order` of the climber.
    pub seat: usize,
    /// Right answers so far in this climb.
    pub level: usize,
    pub cur: Option<Asked>,
    /// Answers taken away by 50:50.
    pub removed: Vec<u8>,
    pub used_fifty: bool,
    pub used_audience: bool,
    pub used_phone: bool,
    /// The audience chart, once the vote is closed.
    pub votes: Option<[u32; 4]>,
    /// The chart came from the studio audience (nobody else in the room).
    pub studio: bool,
    pub call: Option<Call>,
    pub locked: Option<u8>,
    pub outcome: Option<Outcome>,
    /// Secret play-along answers to the current question.
    pub plays: BTreeMap<String, u8>,
    /// Play-along points from the latest reveal.
    pub gains: BTreeMap<String, u32>,
    /// How often a bot climber has waited in this phase.
    pub ponder: u32,
    /// Total money won per player.
    pub banked: BTreeMap<String, u32>,
    /// Play-along points per player.
    pub points: BTreeMap<String, u32>,
    pub climbs: Vec<Climb>,
    /// Bank ids already asked (kept across rematches).
    pub used: Vec<usize>,
    /// Bumped by every question asked; actions may carry it as `q`.
    pub ask: u32,
    /// Bumped by every start.
    pub game: u32,
    /// Bumped by every change.
    pub seq: u32,
    /// The room's own questions, kept across rematches. Never in any view.
    #[serde(default)]
    pub custom: Vec<Own>,
    #[serde(default)]
    pub mode: ListMode,
    /// Who set the list.
    #[serde(default)]
    pub list_by: Option<String>,
    /// Lines dropped from the last pasted list.
    #[serde(default)]
    pub skipped: u32,
    /// Own questions already asked.
    #[serde(default)]
    pub used_own: Vec<usize>,
    /// Ids of the question packs switched on, in display order (at least
    /// one, with a question for every rung).
    #[serde(default = "packs::default_packs")]
    pub packs: Vec<String>,
    pub rng: Rng,
}

impl State {
    pub fn host(&self) -> &str {
        self.order.first().map(String::as_str).unwrap_or("")
    }

    fn seated(&self, pid: &str) -> bool {
        self.order.iter().any(|p| p == pid)
    }

    /// The player in the hot seat, while a climb is on.
    pub fn climber(&self) -> Option<&str> {
        match self.phase {
            Phase::Setup | Phase::Over => None,
            _ => self.order.get(self.seat).map(String::as_str),
        }
    }

    fn is_climber(&self, pid: &str) -> bool {
        self.climber() == Some(pid)
    }

    /// Everyone but the climber.
    pub fn audience(&self) -> Vec<String> {
        let c = self.climber().unwrap_or("");
        self.order.iter().filter(|p| *p != c).cloned().collect()
    }

    fn all_played(&self) -> bool {
        self.audience().iter().all(|p| self.plays.contains_key(p))
    }

    /// How many answers the current question has.
    pub fn n_answers(&self) -> u8 {
        self.cur.as_ref().map_or(4, |c| c.answers.len() as u8)
    }

    fn open(&self, choice: u8) -> bool {
        choice < self.n_answers() && !self.removed.contains(&choice)
    }

    /// How many different questions the current list can ask.
    pub fn list_size(&self) -> usize {
        match self.mode {
            ListMode::Builtin => packs::pool(&self.packs).len(),
            ListMode::Mine => self.custom.len(),
            ListMode::Mix => packs::pool(&self.packs).len() + self.custom.len(),
        }
    }

    /// Final standings: most money, then most play-along points.
    pub fn rank(&self, pid: &str) -> usize {
        let key = |p: &str| (self.banked.get(p).copied().unwrap_or(0), self.points.get(p).copied().unwrap_or(0));
        let mine = key(pid);
        1 + self.order.iter().filter(|p| key(p) > mine).count()
    }

    pub fn winners(&self) -> Vec<String> {
        if self.phase != Phase::Over {
            return vec![];
        }
        self.order.iter().filter(|p| self.rank(p) == 1).cloned().collect()
    }
}

// ------------------------------------------------------------------ rules

/// Bank ids of one difficulty level, in the packs switched on.
fn ids_of(state: &State, lv: usize) -> Vec<usize> {
    packs::pool(&state.packs).into_iter().filter(|&i| bank()[i].lv as usize == lv).collect()
}

fn reset_question(state: &mut State) {
    state.cur = None;
    state.removed.clear();
    state.votes = None;
    state.studio = false;
    state.call = None;
    state.locked = None;
    state.outcome = None;
    state.plays.clear();
    state.gains.clear();
    state.ponder = 0;
}

/// Draws an unused question for the next rung and shuffles its answers.
fn ask(state: &mut State) {
    reset_question(state);
    let lv = state.level + 1;
    let own = match state.mode {
        ListMode::Builtin => None,
        ListMode::Mine => pick_own(state, lv, true),
        ListMode::Mix => {
            let any = state.custom.iter().enumerate().any(|(i, q)| q.lv as usize == lv && !state.used_own.contains(&i));
            if any && state.rng.chance(MIX_OWN) { pick_own(state, lv, false) } else { None }
        }
    };
    let (id, text, raw): (usize, String, Vec<String>) = match own {
        Some(i) => {
            state.used_own.push(i);
            (i, state.custom[i].q.clone(), state.custom[i].a.clone())
        }
        None => {
            let all = ids_of(state, lv);
            let mut open: Vec<usize> = all.iter().copied().filter(|i| !state.used.contains(i)).collect();
            if open.is_empty() {
                state.used.retain(|i| bank()[*i].lv as usize != lv);
                open = all;
            }
            let id = open[state.rng.below(open.len())];
            state.used.push(id);
            (id, bank()[id].q.to_string(), bank()[id].a.iter().map(|a| a.to_string()).collect())
        }
    };
    let mut perm: Vec<usize> = (0..raw.len()).collect();
    state.rng.shuffle(&mut perm);
    let answers = perm.iter().map(|&i| raw[i].clone()).collect();
    let correct = perm.iter().position(|&i| i == 0).unwrap() as u8;
    state.cur = Some(Asked { id, own: own.is_some(), text, answers, correct });
    state.ask += 1;
    state.phase = Phase::Question;
}

/// An unused own question for rung `lv`: of that level, or (`nearest`)
/// of the closest level that has one. Starts the list over when all were
/// asked.
fn pick_own(state: &mut State, lv: usize, nearest: bool) -> Option<usize> {
    if state.custom.is_empty() {
        return None;
    }
    if nearest && state.used_own.len() >= state.custom.len() {
        state.used_own.clear();
    }
    let open: Vec<usize> = (0..state.custom.len()).filter(|i| !state.used_own.contains(i)).collect();
    let dist = |i: &usize| (state.custom[*i].lv as i64 - lv as i64).unsigned_abs();
    let best = open.iter().map(dist).min()?;
    if !nearest && best != 0 {
        return None;
    }
    let pool: Vec<usize> = open.into_iter().filter(|i| dist(i) == best).collect();
    Some(pool[state.rng.below(pool.len())])
}

fn begin_climb(state: &mut State) {
    state.level = 0;
    state.used_fifty = false;
    state.used_audience = false;
    state.used_phone = false;
    ask(state);
}

fn close_vote(state: &mut State) {
    let mut counts = [0u32; 4];
    for p in state.audience() {
        if let Some(&c) = state.plays.get(&p) {
            counts[c as usize] += 1;
        }
    }
    state.votes = Some(counts);
    state.studio = false;
    state.ponder = 0;
    state.phase = Phase::Question;
}

/// The studio audience (when nobody else is in the room): a hundred people
/// who mostly know the easy ones.
fn studio_votes(state: &mut State) {
    let cur = state.cur.clone().unwrap();
    let lv = state.level + 1;
    let share = (0.92 - 0.045 * (lv as f64 - 1.0) + (state.rng.f64() - 0.5) * 0.2).clamp(0.22, 0.97);
    let right = (STUDIO as f64 * share).round() as u32;
    let wrong: Vec<u8> = (0..state.n_answers()).filter(|&i| i != cur.correct && state.open(i)).collect();
    let weights: Vec<f64> = wrong.iter().map(|_| 0.2 + state.rng.f64()).collect();
    let total: f64 = weights.iter().sum();
    let mut counts = [0u32; 4];
    counts[cur.correct as usize] = right;
    let mut left = STUDIO - right;
    for (k, &i) in wrong.iter().enumerate() {
        let n = if k + 1 == wrong.len() { left } else { ((STUDIO - right) as f64 * weights[k] / total).floor() as u32 };
        let n = n.min(left);
        counts[i as usize] = n;
        left -= n;
    }
    counts[cur.correct as usize] += left;
    state.votes = Some(counts);
    state.studio = true;
}

fn reveal(state: &mut State, outcome_if_walked: bool) {
    let cur = state.cur.clone().unwrap();
    let q = state.level + 1;
    state.gains.clear();
    let plays: Vec<(String, u8)> = state.plays.iter().map(|(p, c)| (p.clone(), *c)).collect();
    for (p, c) in plays {
        if c == cur.correct {
            let g = PLAY_POINTS * q as u32;
            *state.points.entry(p.clone()).or_default() += g;
            state.gains.insert(p, g);
        }
    }
    let outcome = if outcome_if_walked {
        Outcome::Walked
    } else if state.locked == Some(cur.correct) {
        state.level += 1;
        if state.level == TOP { Outcome::Million } else { Outcome::Right }
    } else {
        Outcome::Wrong
    };
    if outcome.ends_climb() {
        let won = match outcome {
            Outcome::Wrong => money(safe_level(state.level)),
            _ => money(state.level),
        };
        let pid = state.order[state.seat].clone();
        *state.banked.entry(pid.clone()).or_default() += won;
        state.climbs.push(Climb { pid, round: state.round, level: state.level, won, outcome });
    }
    state.outcome = Some(outcome);
    state.ponder = 0;
    state.phase = Phase::Reveal;
}

/// After a climb: the next seat, the next round, or the end.
fn next_climber(state: &mut State) {
    reset_question(state);
    state.level = 0;
    state.seat += 1;
    if state.seat >= state.order.len() {
        state.seat = 0;
        state.round += 1;
    }
    state.phase = if state.round >= state.rounds { Phase::Over } else { Phase::Seat };
}

fn start(state: &mut State) {
    state.game += 1;
    state.round = 0;
    state.seat = 0;
    state.level = 0;
    state.climbs.clear();
    state.banked = state.order.iter().map(|p| (p.clone(), 0)).collect();
    state.points = state.order.iter().map(|p| (p.clone(), 0)).collect();
    reset_question(state);
    state.phase = Phase::Seat;
}

#[derive(Clone, Debug, Deserialize)]
#[serde(tag = "type", rename_all = "lowercase")]
pub enum Action {
    /// Host, during setup.
    Config { rounds: u32 },
    /// Host, during setup: the question packs switched on (at least one,
    /// with a question for every rung).
    Packs { ids: Vec<String> },
    /// Host, during setup.
    Start,
    /// Anyone seated, during setup: the room's own questions.
    Custom {
        mode: ListMode,
        #[serde(default)]
        text: String,
    },
    /// The climber (or the host) starts the climb.
    Begin,
    /// Lifeline: take away two wrong answers.
    Fifty {
        #[serde(default)]
        q: Option<u32>,
    },
    /// Lifeline: everyone else votes.
    Audience {
        #[serde(default)]
        q: Option<u32>,
    },
    /// The climber (or the host) closes the audience vote.
    Close {
        #[serde(default)]
        q: Option<u32>,
    },
    /// Lifeline: call another player.
    Phone {
        friend: String,
        #[serde(default)]
        q: Option<u32>,
    },
    /// The friend answers the call (None: "no idea").
    Advise {
        #[serde(default)]
        choice: Option<u8>,
        #[serde(default)]
        q: Option<u32>,
    },
    /// The climber (or the host) ends the call.
    Hangup {
        #[serde(default)]
        q: Option<u32>,
    },
    /// Final answer!
    Final {
        choice: u8,
        #[serde(default)]
        q: Option<u32>,
    },
    /// Walk away with the winnings.
    Walk {
        #[serde(default)]
        q: Option<u32>,
    },
    /// After the lock-in: show the right answer.
    Reveal {
        #[serde(default)]
        q: Option<u32>,
    },
    /// After the reveal: the next question, or the next climber.
    Next {
        #[serde(default)]
        q: Option<u32>,
    },
    /// Play along (and vote, when the audience is asked).
    Play {
        choice: u8,
        #[serde(default)]
        q: Option<u32>,
    },
    /// A bot climber thinks it over (waits for the room).
    Ponder,
    /// After the end: back to setup.
    Rematch,
}

pub struct Millionaire;

impl Game for Millionaire {
    type State = State;
    type Action = Action;
    type Public = Public;
    type Private = Private;

    fn setup(players: &[Player], seed: u64) -> State {
        let order: Vec<String> = players.iter().map(|p| p.pid.clone()).collect();
        State {
            phase: Phase::Setup,
            bots: players.iter().filter(|p| p.bot).map(|p| p.pid.clone()).collect(),
            banked: order.iter().map(|p| (p.clone(), 0)).collect(),
            points: order.iter().map(|p| (p.clone(), 0)).collect(),
            order,
            rounds: 1,
            round: 0,
            seat: 0,
            level: 0,
            cur: None,
            removed: vec![],
            used_fifty: false,
            used_audience: false,
            used_phone: false,
            votes: None,
            studio: false,
            call: None,
            locked: None,
            outcome: None,
            plays: BTreeMap::new(),
            gains: BTreeMap::new(),
            ponder: 0,
            climbs: vec![],
            used: vec![],
            ask: 0,
            game: 0,
            seq: 0,
            custom: vec![],
            mode: ListMode::Builtin,
            list_by: None,
            skipped: 0,
            used_own: vec![],
            packs: packs::default_packs(),
            rng: Rng::new(seed),
        }
    }

    fn action(state: &mut State, pid: &str, a: Action) {
        if !state.seated(pid) {
            return;
        }
        let host = state.host() == pid;
        let climber = state.is_climber(pid);
        let here = |q: Option<u32>, ask: u32| q.map_or(true, |q| q == ask);
        let ask_no = state.ask;
        match (state.phase, a) {
            (Phase::Setup, Action::Config { rounds }) if host => {
                if !ROUNDS.contains(&rounds) || rounds == state.rounds {
                    return;
                }
                state.rounds = rounds;
            }
            (Phase::Setup, Action::Packs { ids }) if host => {
                let on = couchlink_content::select(packs(), &ids);
                if on.is_empty() || on == state.packs || !packs::covers_ladder(&on) {
                    return;
                }
                state.packs = on;
            }
            (Phase::Setup, Action::Start) if host => start(state),
            (Phase::Setup, Action::Custom { mode, text }) => {
                let (own, bad) = if mode == ListMode::Builtin { (vec![], vec![]) } else { parse_questions(&text) };
                let enough = match mode {
                    ListMode::Builtin => true,
                    ListMode::Mine => own.len() >= MIN_MINE,
                    ListMode::Mix => !own.is_empty(),
                };
                if !enough || (mode == ListMode::Builtin && state.mode == ListMode::Builtin) {
                    return;
                }
                state.list_by = (mode != ListMode::Builtin).then(|| pid.to_string());
                state.skipped = bad.len() as u32;
                state.custom = own;
                state.used_own.clear();
                state.mode = mode;
            }
            (Phase::Seat, Action::Begin) if climber || host => begin_climb(state),
            (Phase::Question, Action::Fifty { q }) if climber && here(q, ask_no) && !state.used_fifty => {
                let correct = state.cur.as_ref().unwrap().correct;
                let mut wrong: Vec<u8> = (0..state.n_answers()).filter(|&i| i != correct).collect();
                state.rng.shuffle(&mut wrong);
                // Two of three wrong answers; one of two.
                wrong.truncate(wrong.len() - 1);
                wrong.sort();
                state.removed = wrong;
                state.used_fifty = true;
                let removed = state.removed.clone();
                state.plays.retain(|_, c| !removed.contains(c));
                if let Some(call) = &mut state.call {
                    if call.said.is_some_and(|s| removed.contains(&s)) {
                        call.said = None;
                    }
                }
            }
            (Phase::Question, Action::Audience { q }) if climber && here(q, ask_no) && !state.used_audience => {
                state.used_audience = true;
                if state.audience().is_empty() {
                    studio_votes(state);
                } else if state.all_played() {
                    close_vote(state);
                } else {
                    state.ponder = 0;
                    state.phase = Phase::Audience;
                }
            }
            (Phase::Audience, Action::Close { q }) if (climber || host) && here(q, ask_no) => close_vote(state),
            (Phase::Question, Action::Phone { friend, q }) if climber && here(q, ask_no) && !state.used_phone => {
                if friend == pid || !state.seated(&friend) {
                    return;
                }
                state.used_phone = true;
                state.call = Some(Call { friend, said: None, done: false });
                state.ponder = 0;
                state.phase = Phase::Phone;
            }
            (Phase::Phone, Action::Advise { choice, q }) if here(q, ask_no) => {
                if state.call.as_ref().map(|c| c.friend.as_str()) != Some(pid) {
                    return;
                }
                if let Some(c) = choice {
                    if !state.open(c) {
                        return;
                    }
                }
                let call = state.call.as_mut().unwrap();
                call.said = choice;
                call.done = true;
                state.ponder = 0;
                state.phase = Phase::Question;
            }
            (Phase::Phone, Action::Hangup { q }) if (climber || host) && here(q, ask_no) => {
                if let Some(call) = &mut state.call {
                    call.done = true;
                }
                state.ponder = 0;
                state.phase = Phase::Question;
            }
            (Phase::Question, Action::Final { choice, q }) if climber && here(q, ask_no) => {
                if !state.open(choice) {
                    return;
                }
                state.locked = Some(choice);
                state.ponder = 0;
                state.phase = Phase::Locked;
            }
            (Phase::Question, Action::Walk { q }) if climber && here(q, ask_no) => reveal(state, true),
            (Phase::Locked, Action::Reveal { q }) if (climber || host) && here(q, ask_no) => reveal(state, false),
            (Phase::Reveal, Action::Next { q }) if (climber || host) && here(q, ask_no) => {
                if state.outcome == Some(Outcome::Right) {
                    ask(state);
                } else {
                    next_climber(state);
                }
            }
            (Phase::Question | Phase::Audience | Phase::Phone, Action::Play { choice, q }) if !climber && here(q, ask_no) => {
                if !state.open(choice) || state.plays.contains_key(pid) {
                    return;
                }
                state.plays.insert(pid.to_string(), choice);
                if state.phase == Phase::Audience && state.all_played() {
                    close_vote(state);
                }
            }
            (Phase::Question | Phase::Audience | Phase::Phone, Action::Ponder) if climber => {
                if state.ponder >= MAX_PONDER {
                    return;
                }
                state.ponder += 1;
            }
            (Phase::Over, Action::Rematch) => {
                reset_question(state);
                state.phase = Phase::Setup;
            }
            _ => return,
        }
        state.seq += 1;
    }

    const BOTS: bool = true;

    /// See [`bot_move`].
    fn bot(state: &mut State, pid: &str) -> Option<Action> {
        bot_move(state, pid)
    }

    fn public_view(state: &State) -> Public {
        let asking = matches!(state.phase, Phase::Question | Phase::Audience | Phase::Phone | Phase::Locked | Phase::Reveal);
        let question = state.cur.as_ref().filter(|_| asking).map(|c| PubQuestion {
            text: c.text.clone(),
            answers: c.answers.clone(),
        });
        let reveal = match (&state.cur, state.phase) {
            (Some(cur), Phase::Reveal) => Some(PubReveal {
                correct: cur.correct,
                outcome: state.outcome.unwrap_or(Outcome::Wrong),
                won: state.climbs.last().filter(|_| state.outcome.is_some_and(|o| o.ends_climb())).map(|c| c.won),
                picks: state.plays.clone(),
                gains: state.gains.clone(),
            }),
            _ => None,
        };
        let audience = state.audience();
        Public {
            phase: state.phase,
            order: state.order.clone(),
            host: state.host().to_string(),
            climber: state.climber().map(str::to_string),
            round: state.round + 1,
            rounds: state.rounds,
            rounds_options: ROUNDS.to_vec(),
            level: state.level,
            q: state.level + 1,
            ask: state.ask,
            ladder: LADDER.to_vec(),
            havens: HAVENS.to_vec(),
            holding: money(state.level),
            safe: money(safe_level(state.level)),
            question,
            removed: state.removed.clone(),
            lifelines: Lifelines {
                fifty: state.used_fifty,
                audience: state.used_audience,
                phone: state.used_phone,
                can_call: audience.len() > 0,
            },
            answered: audience.iter().filter(|p| state.plays.contains_key(*p)).cloned().collect(),
            audience,
            votes: state.votes,
            studio: state.studio,
            call: state.call.clone(),
            locked: state.locked,
            reveal,
            ponder: state.ponder,
            banked: state.banked.clone(),
            points: state.points.clone(),
            climbs: state.climbs.clone(),
            ranks: state.order.iter().map(|p| (p.clone(), state.rank(p))).collect(),
            winners: state.winners(),
            game: state.game,
            seq: state.seq,
            packs: couchlink_content::infos(packs(), &state.packs, |p| p.questions.len()),
            list: ListInfo {
                mode: state.mode,
                size: state.list_size(),
                custom: state.custom.len(),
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
        let climber = state.is_climber(pid);
        let phase = state.phase;
        let q = phase == Phase::Question;
        let friend = state.call.as_ref().is_some_and(|c| c.friend == pid && !c.done) && phase == Phase::Phone;
        let playing = matches!(phase, Phase::Question | Phase::Audience | Phase::Phone);
        Private {
            public,
            spectator: false,
            mine: Some(Mine {
                me: pid.into(),
                is_host: host,
                is_climber: climber,
                my_play: state.plays.get(pid).copied(),
                can_play: playing && !climber && !state.plays.contains_key(pid),
                can_final: q && climber,
                can_walk: q && climber,
                can_fifty: q && climber && !state.used_fifty,
                can_audience: q && climber && !state.used_audience,
                can_phone: q && climber && !state.used_phone && state.order.len() > 1,
                friends: if climber { state.audience() } else { vec![] },
                can_close: phase == Phase::Audience && (climber || host),
                can_hangup: phase == Phase::Phone && (climber || host),
                is_friend: friend,
                can_reveal: phase == Phase::Locked && (climber || host),
                can_next: phase == Phase::Reveal && (climber || host),
                can_begin: phase == Phase::Seat && (climber || host),
                can_config: phase == Phase::Setup && host,
                can_custom: phase == Phase::Setup,
                banked: state.banked.get(pid).copied().unwrap_or(0),
                points: state.points.get(pid).copied().unwrap_or(0),
                rank: state.rank(pid),
            }),
        }
    }
}

// -------------------------------------------------------------------- bots

fn hash(s: &str) -> u64 {
    s.bytes().fold(0xcbf2_9ce4_8422_2325u64, |h, b| (h ^ b as u64).wrapping_mul(0x0100_0000_01b3))
}

/// A stable number in [0, 1) for this bot, question and purpose.
fn roll(pid: &str, state: &State, what: &str) -> f64 {
    let id = state.cur.as_ref().map_or(0, |c| c.id);
    let h = hash(&format!("{pid}/{}/{}/{id}/{what}", state.game, state.ask));
    // Mix the bits once more so nearby strings spread out.
    let mut z = h.wrapping_add(0x9E37_79B9_7F4A_7C15);
    z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    ((z ^ (z >> 31)) >> 11) as f64 / (1u64 << 53) as f64
}

/// Each bot seat's own general knowledge, -0.08..0.08.
pub fn bot_skill(pid: &str) -> f64 {
    (hash(pid) % 1000) as f64 / 1000.0 * 0.16 - 0.08
}

/// How likely a bot knows the answer to a question of level `lv` (1..=15).
pub fn knows_chance(pid: &str, lv: usize) -> f64 {
    (0.98 - 0.048 * (lv as f64 - 1.0) + bot_skill(pid)).clamp(0.05, 0.99)
}

/// The room's own questions can be about anything (their family, their
/// street), so a bot only sometimes knows those.
pub fn own_chance(pid: &str, lv: usize) -> f64 {
    (0.6 - 0.02 * (lv as f64 - 1.0) + bot_skill(pid) / 2.0).clamp(0.2, 0.7)
}

/// What this bot makes of the current question: whether it knows, and its
/// hunch (a better-than-chance guess) if it doesn't.
fn knowledge(state: &State, pid: &str) -> (bool, u8) {
    let cur = state.cur.as_ref().unwrap();
    let lv = state.level + 1;
    let chance = if cur.own { own_chance(pid, lv) } else { knows_chance(pid, lv) };
    let knows = roll(pid, state, "know") < chance;
    let hunch = if roll(pid, state, "hunch") < 0.45 {
        cur.correct
    } else {
        let wrong: Vec<u8> = (0..cur.answers.len() as u8).filter(|&i| i != cur.correct).collect();
        wrong[(roll(pid, state, "which") * wrong.len() as f64) as usize % wrong.len()]
    };
    (knows, hunch)
}

/// A bot's answer for playing along or voting.
fn bot_guess(state: &State, pid: &str) -> u8 {
    let cur = state.cur.as_ref().unwrap();
    let (knows, hunch) = knowledge(state, pid);
    if knows {
        return cur.correct;
    }
    if state.open(hunch) {
        return hunch;
    }
    let open: Vec<u8> = (0..4).filter(|&i| state.open(i)).collect();
    open[(roll(pid, state, "fallback") * open.len() as f64) as usize % open.len()]
}

/// The climber bot's belief over the four answers, from what it knows plus
/// whatever the lifelines showed.
pub fn beliefs(state: &State, pid: &str) -> [f64; 4] {
    let cur = state.cur.as_ref().unwrap();
    let (knows, hunch) = knowledge(state, pid);
    let mut w = [1.0f64; 4];
    if knows {
        w = [0.02; 4];
        w[cur.correct as usize] = 1.0;
    } else {
        w[hunch as usize] *= 2.2;
    }
    for i in 0..4u8 {
        if !state.open(i) {
            w[i as usize] = 0.0;
        }
    }
    if let Some(v) = state.votes {
        let total: u32 = v.iter().sum();
        if total > 0 {
            for i in 0..4 {
                w[i] *= (0.08 + v[i] as f64 / total as f64).powf(1.5);
            }
        }
    }
    if let Some(Call { said: Some(s), .. }) = &state.call {
        w[*s as usize] *= 3.0;
    }
    let sum: f64 = w.iter().sum();
    if sum > 0.0 {
        for x in &mut w {
            *x /= sum;
        }
    }
    w
}

fn utility(m: u32) -> f64 {
    (m as f64 + 2_000.0).sqrt()
}

/// The climber's move on a question: lock in when fairly sure, use a
/// lifeline when not, and with none left, weigh answering against walking.
fn climber_move(state: &State, pid: &str) -> Action {
    let q = Some(state.ask);
    let w = beliefs(state, pid);
    let (best, conf) = w.iter().enumerate().fold((0usize, -1.0f64), |b, (i, &x)| if x > b.1 { (i, x) } else { b });
    let best = best as u8;
    if conf >= 0.72 {
        return Action::Final { choice: best, q };
    }
    let lv = state.level + 1;
    let others = state.audience();
    let fifty = !state.used_fifty;
    let audience = !state.used_audience;
    let phone = !state.used_phone && !others.is_empty();
    // The crowd is good on easier questions; a friend or 50:50 later on.
    let prefs: [u8; 3] = if lv <= 8 { [1, 0, 2] } else { [0, 2, 1] };
    for l in prefs {
        match l {
            0 if fifty => return Action::Fifty { q },
            1 if audience => return Action::Audience { q },
            2 if phone => {
                // Call whoever has played along best so far.
                let friend = others
                    .iter()
                    .max_by_key(|p| (state.points.get(*p).copied().unwrap_or(0), std::cmp::Reverse(state.order.iter().position(|o| o == *p))))
                    .unwrap()
                    .clone();
                return Action::Phone { friend, q };
            }
            _ => {}
        }
    }
    if state.level == 0 {
        return Action::Final { choice: best, q };
    }
    let now = money(state.level);
    let next = LADDER[state.level];
    let fall = money(safe_level(state.level));
    let go = conf * utility(next) + (1.0 - conf) * utility(fall);
    if go >= utility(now) { Action::Final { choice: best, q } } else { Action::Walk { q } }
}

/// One bot step for seat `pid`:
/// - The host bot starts the show; a bot climber takes the hot seat itself.
/// - In the hot seat it waits ("ponders") a little while people still play
///   along, then plays [`climber_move`]; with the audience or a friend on
///   the line it waits for them (up to [`MAX_PONDER`] steps) and then
///   closes the vote or hangs up. It reveals after locking in and moves on.
/// - Everyone else plays along (which is also the audience vote) with
///   knowledge that falls with difficulty, and a called friend says what
///   it knows, its hunch, or "no idea".
pub fn bot_move(state: &State, pid: &str) -> Option<Action> {
    if !state.seated(pid) {
        return None;
    }
    let host = state.host() == pid;
    let climber = state.is_climber(pid);
    let q = Some(state.ask);
    match state.phase {
        Phase::Setup => host.then_some(Action::Start),
        Phase::Seat => climber.then_some(Action::Begin),
        Phase::Question | Phase::Audience | Phase::Phone if !climber => {
            if state.phase == Phase::Phone {
                if let Some(call) = &state.call {
                    if call.friend == pid && !call.done {
                        let cur = state.cur.as_ref().unwrap();
                        let (knows, hunch) = knowledge(state, pid);
                        let choice = if knows {
                            Some(cur.correct)
                        } else if roll(pid, state, "say") < 0.6 && state.open(hunch) {
                            Some(hunch)
                        } else {
                            None
                        };
                        return Some(Action::Advise { choice, q });
                    }
                }
            }
            if state.plays.contains_key(pid) {
                return None;
            }
            Some(Action::Play { choice: bot_guess(state, pid), q })
        }
        Phase::Question => {
            let humans_waiting = state.audience().iter().any(|p| !state.bots.contains(p) && !state.plays.contains_key(p));
            if humans_waiting && state.ponder < 5 {
                return Some(Action::Ponder);
            }
            Some(climber_move(state, pid))
        }
        Phase::Audience => Some(if state.ponder < MAX_PONDER { Action::Ponder } else { Action::Close { q } }),
        Phase::Phone => Some(if state.ponder < MAX_PONDER { Action::Ponder } else { Action::Hangup { q } }),
        Phase::Locked => climber.then_some(Action::Reveal { q }),
        Phase::Reveal => climber.then_some(Action::Next { q }),
        Phase::Over => None,
    }
}

// ------------------------------------------------------------------ views

#[derive(Clone, Debug, Serialize)]
pub struct PubQuestion {
    pub text: String,
    pub answers: Vec<String>,
}

#[derive(Clone, Debug, Serialize)]
pub struct Lifelines {
    /// Used already.
    pub fifty: bool,
    pub audience: bool,
    pub phone: bool,
    /// There is someone to call.
    pub can_call: bool,
}

/// Only present in the reveal.
#[derive(Clone, Debug, Serialize)]
pub struct PubReveal {
    pub correct: u8,
    pub outcome: Outcome,
    /// What the climb paid, when it ended.
    pub won: Option<u32>,
    /// Play-along picks, now public.
    pub picks: BTreeMap<String, u8>,
    pub gains: BTreeMap<String, u32>,
}

#[derive(Clone, Debug, Serialize)]
pub struct Public {
    pub phase: Phase,
    pub order: Vec<String>,
    pub host: String,
    pub climber: Option<String>,
    /// From 1.
    pub round: u32,
    pub rounds: u32,
    pub rounds_options: Vec<u32>,
    /// Right answers so far in this climb.
    pub level: usize,
    /// The question number being played, from 1.
    pub q: usize,
    pub ask: u32,
    pub ladder: Vec<u32>,
    pub havens: Vec<usize>,
    /// Money held now, and what a wrong answer would leave.
    pub holding: u32,
    pub safe: u32,
    pub question: Option<PubQuestion>,
    pub removed: Vec<u8>,
    pub lifelines: Lifelines,
    pub audience: Vec<String>,
    /// Who has played along on this question (not what).
    pub answered: Vec<String>,
    pub votes: Option<[u32; 4]>,
    pub studio: bool,
    pub call: Option<Call>,
    pub locked: Option<u8>,
    pub reveal: Option<PubReveal>,
    pub ponder: u32,
    pub banked: BTreeMap<String, u32>,
    pub points: BTreeMap<String, u32>,
    pub climbs: Vec<Climb>,
    pub ranks: BTreeMap<String, usize>,
    pub winners: Vec<String>,
    pub game: u32,
    pub seq: u32,
    /// The question packs (names and counts only), and which are on.
    pub packs: Vec<PackInfo>,
    pub list: ListInfo,
}

/// Which questions are in use, without the questions.
#[derive(Clone, Debug, Serialize)]
pub struct ListInfo {
    pub mode: ListMode,
    /// How many different questions it can ask.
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
    pub is_climber: bool,
    pub my_play: Option<u8>,
    pub can_play: bool,
    pub can_final: bool,
    pub can_walk: bool,
    pub can_fifty: bool,
    pub can_audience: bool,
    pub can_phone: bool,
    pub friends: Vec<String>,
    pub can_close: bool,
    pub can_hangup: bool,
    pub is_friend: bool,
    pub can_reveal: bool,
    pub can_next: bool,
    pub can_begin: bool,
    pub can_config: bool,
    pub can_custom: bool,
    pub banked: u32,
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

export_game!(Millionaire);

#[cfg(test)]
mod tests;
