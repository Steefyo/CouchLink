//! Trivia quiz show. The main screen shows the question and four colour-coded
//! answers; every phone is a four-button buzzer. Everyone answers, then the
//! reveal lights the right answer and hands out points: 100 for a right
//! answer plus a speed bonus by answer order (the first three right answers
//! get +50, +30 and +15). The rules never read a clock: the reveal comes
//! when everyone has answered, or when the host seat says "Reveal now".
//!
//! The host seat is the first seat (`order[0]`). It sets up the quiz (how
//! many questions, mixed categories or a category pick each round, which
//! question packs from content/trivia are on), reveals early and moves the
//! show on.
//!
//! Before the quiz any seated player can bring the room's own questions
//! (see [`custom`]): the quiz then asks only those, or every other
//! question is one of them. The main screen only shows whose list it is
//! and how many questions it has, and asks them one by one like the rest.

pub mod custom;
pub mod packs;

use std::collections::BTreeMap;

pub use couchlink_content::PackInfo;
pub use packs::{bank, packs, Cat, Q, CATS};
pub use custom::{parse_questions, ListMode, OwnQ, Skip, MAX_ENTRIES, MAX_TEXT, MIN_MINE};
use couchlink_core::{export_game, Game, Player, Rng};
use serde::{Deserialize, Serialize};

/// Quiz lengths the host can pick.
pub const COUNTS: [usize; 4] = [5, 10, 15, 20];
pub const DEFAULT_COUNT: usize = 10;
/// Points for a right answer.
pub const BASE: u32 = 100;
/// Speed bonus for the first, second and third right answer.
pub const BONUS: [u32; 3] = [50, 30, 15];
/// Categories offered when players pick one each round.
pub const CHOICES: usize = 3;
/// How likely a bot gets one of the room's own questions right: it can't
/// know them, so it is a lucky guess or a good hunch.
pub const BOT_OWN: f64 = 0.4;

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum Phase {
    /// The host picks the quiz length and the category mode.
    Setup,
    /// One player picks the category of the next question.
    Pick,
    /// Everyone locks in an answer.
    Question,
    /// The right answer is lit and points are given.
    Reveal,
    /// The scoreboard between questions.
    Board,
    Over,
}

/// The question being asked, with its answers in the shuffled order.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct Asked {
    /// The bank id, or the index into the room's own questions.
    pub id: usize,
    /// For the room's own questions, `General` (unused).
    pub cat: Cat,
    /// Four for the bank; three or four for the room's own.
    pub answers: Vec<String>,
    pub correct: u8,
    /// One of the room's own questions: its text and category.
    #[serde(default)]
    pub own: Option<OwnAsked>,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct OwnAsked {
    pub q: String,
    pub label: Option<String>,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct Answer {
    pub pid: String,
    pub choice: u8,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq, Eq)]
pub struct Score {
    pub points: u32,
    /// Right answers so far.
    pub right: u32,
    /// Points from the latest reveal.
    pub gain: u32,
    /// Place before the latest reveal, so the scoreboard can reshuffle.
    pub prev_rank: usize,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct State {
    pub phase: Phase,
    pub order: Vec<String>,
    /// Seats that started as bots; they answer one after another in a
    /// shuffled order so they don't all buzz at once.
    pub bots: Vec<String>,
    pub count: usize,
    pub pick_mode: bool,
    /// Index of the current question (0-based).
    pub qi: usize,
    pub cur: Option<Asked>,
    /// Answers to the current question, in the order they came in.
    pub answers: Vec<Answer>,
    pub revealed: bool,
    pub picker: Option<String>,
    pub choices: Vec<Cat>,
    pub scores: BTreeMap<String, Score>,
    /// Bank ids already asked (across rematches, so they bring fresh questions).
    pub used: Vec<usize>,
    pub last_cat: Option<Cat>,
    pub bot_queue: Vec<String>,
    /// The room's own questions, kept across rematches. Never shown to
    /// anyone until one is asked.
    #[serde(default)]
    pub own: Vec<OwnQ>,
    #[serde(default)]
    pub mode: ListMode,
    /// Who brought the list.
    #[serde(default)]
    pub list_by: Option<String>,
    /// Lines skipped from the last pasted list.
    #[serde(default)]
    pub skipped: u32,
    /// Own questions already asked (across rematches).
    #[serde(default)]
    pub used_own: Vec<usize>,
    /// Ids of the question packs switched on, in display order (at least one).
    #[serde(default = "packs::default_packs")]
    pub packs: Vec<String>,
    /// Bumped by every start, so renderers know a new quiz began.
    pub game: u32,
    /// Bumped by every change, for renderers.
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

    fn has_answered(&self, pid: &str) -> bool {
        self.answers.iter().any(|a| a.pid == pid)
    }

    pub fn rank(&self, pid: &str) -> usize {
        let mine = self.scores.get(pid).map_or(0, |s| s.points);
        1 + self.order.iter().filter(|p| self.scores.get(*p).map_or(0, |s| s.points) > mine).count()
    }

    /// Quiz lengths the host may pick: with only the room's own
    /// questions, no longer than the list.
    pub fn counts(&self) -> Vec<usize> {
        COUNTS.iter().copied().filter(|&n| self.mode != ListMode::Mine || n <= self.own.len()).collect()
    }

    /// Whether players pick a category before built-in questions.
    pub fn picking(&self) -> bool {
        self.pick_mode && self.mode != ListMode::Mine
    }

    pub fn winners(&self) -> Vec<String> {
        if self.phase != Phase::Over {
            return vec![];
        }
        let best = self.order.iter().map(|p| self.scores[p].points).max().unwrap_or(0);
        self.order.iter().filter(|p| self.scores[*p].points == best).cloned().collect()
    }
}

// ------------------------------------------------------------------ rules

/// Bank ids of one category, in the packs switched on.
fn ids_of(state: &State, cat: Cat) -> Vec<usize> {
    packs::pool(&state.packs).into_iter().filter(|&i| bank()[i].cat == cat).collect()
}

/// Categories with questions in the packs switched on.
fn live_cats(state: &State) -> Vec<Cat> {
    let pool = packs::pool(&state.packs);
    CATS.iter().copied().filter(|&c| pool.iter().any(|&i| bank()[i].cat == c)).collect()
}

/// Categories other than the last one, so mixed questions keep changing
/// (unless the packs on have only that one).
fn fresh_cats(state: &State) -> Vec<Cat> {
    let live = live_cats(state);
    let fresh: Vec<Cat> = live.iter().copied().filter(|c| Some(*c) != state.last_cat).collect();
    if fresh.is_empty() { live } else { fresh }
}

fn begin_question(state: &mut State) {
    state.cur = None;
    state.answers.clear();
    state.revealed = false;
    for s in state.scores.values_mut() {
        s.gain = 0;
    }
    let own = match state.mode {
        ListMode::Builtin => false,
        ListMode::Mine => true,
        ListMode::Mix => state.qi % 2 == 1,
    };
    if own && !state.own.is_empty() {
        ask_own(state);
    } else if state.pick_mode {
        let mut cats = fresh_cats(state);
        state.rng.shuffle(&mut cats);
        cats.truncate(CHOICES);
        state.choices = cats;
        state.picker = Some(state.order[state.qi % state.order.len()].clone());
        state.phase = Phase::Pick;
    } else {
        ask(state, None);
    }
}

/// Draws an unused question (from `cat`, or a category that differs from
/// the last one) and shuffles its answers.
fn ask(state: &mut State, cat: Option<Cat>) {
    let cat = match cat {
        Some(c) => c,
        None => {
            let cats = fresh_cats(state);
            cats[state.rng.below(cats.len())]
        }
    };
    let all = ids_of(state, cat);
    let mut open: Vec<usize> = all.iter().copied().filter(|i| !state.used.contains(i)).collect();
    if open.is_empty() {
        // Every question of this category has been asked: start it over.
        state.used.retain(|i| bank()[*i].cat != cat);
        open = all;
    }
    let id = open[state.rng.below(open.len())];
    state.used.push(id);
    let mut perm = [0usize, 1, 2, 3];
    state.rng.shuffle(&mut perm);
    let answers = perm.map(|i| bank()[id].a[i].to_string()).to_vec();
    let correct = perm.iter().position(|&i| i == 0).unwrap() as u8;
    state.cur = Some(Asked { id, cat, answers, correct, own: None });
    state.last_cat = Some(cat);
    open_question(state);
}

/// Draws one of the room's own questions not asked yet (all of them
/// before any repeats) and shuffles its answers.
fn ask_own(state: &mut State) {
    let n = state.own.len();
    if state.used_own.len() >= n {
        state.used_own.clear();
    }
    let open: Vec<usize> = (0..n).filter(|i| !state.used_own.contains(i)).collect();
    let id = open[state.rng.below(open.len())];
    state.used_own.push(id);
    let q = &state.own[id];
    let all: Vec<String> = std::iter::once(q.right.clone()).chain(q.wrong.iter().cloned()).collect();
    let mut perm: Vec<usize> = (0..all.len()).collect();
    state.rng.shuffle(&mut perm);
    let answers = perm.iter().map(|&i| all[i].clone()).collect();
    let correct = perm.iter().position(|&i| i == 0).unwrap() as u8;
    let own = OwnAsked { q: q.q.clone(), label: q.cat.clone() };
    state.cur = Some(Asked { id, cat: Cat::General, answers, correct, own: Some(own) });
    open_question(state);
}

fn open_question(state: &mut State) {
    state.picker = None;
    state.choices.clear();
    let mut queue: Vec<String> = state.bots.iter().filter(|b| state.seated(b)).cloned().collect();
    state.rng.shuffle(&mut queue);
    state.bot_queue = queue;
    state.phase = Phase::Question;
}

/// Points for each answer of the current question, in answer order.
pub fn gains(state: &State) -> Vec<(String, u32)> {
    let Some(cur) = &state.cur else { return vec![] };
    let mut rank = 0;
    state
        .answers
        .iter()
        .map(|a| {
            if a.choice == cur.correct {
                let g = BASE + BONUS.get(rank).copied().unwrap_or(0);
                rank += 1;
                (a.pid.clone(), g)
            } else {
                (a.pid.clone(), 0)
            }
        })
        .collect()
}

fn reveal(state: &mut State) {
    let ranks: Vec<(String, usize)> = state.order.iter().map(|p| (p.clone(), state.rank(p))).collect();
    for (p, r) in ranks {
        let s = state.scores.get_mut(&p).unwrap();
        s.prev_rank = r;
        s.gain = 0;
    }
    for (p, g) in gains(state) {
        if let Some(s) = state.scores.get_mut(&p) {
            s.points += g;
            s.gain = g;
            if g > 0 {
                s.right += 1;
            }
        }
    }
    state.revealed = true;
    state.phase = Phase::Reveal;
}

fn start(state: &mut State) {
    state.qi = 0;
    state.game += 1;
    state.scores = state.order.iter().map(|p| (p.clone(), Score { prev_rank: 1, ..Score::default() })).collect();
    state.last_cat = None;
    begin_question(state);
}

/// How likely a bot seat knows the answer to a question in `cat`: a skill
/// of its own between 55% and 75%, give or take 10% by category.
/// Switches question packs on: at least one, with enough questions for a quiz.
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
    let (own, bad) = if mode == ListMode::Builtin { (vec![], vec![]) } else { parse_questions(text) };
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
    // A quiz of only these can't be longer than the list.
    let counts = state.counts();
    if !counts.contains(&state.count) {
        state.count = counts.iter().copied().filter(|&n| n <= state.count).max().unwrap_or(COUNTS[0]);
    }
    state.seq += 1;
}

pub fn bot_skill(pid: &str, cat: Cat) -> f64 {
    fn hash(s: &str) -> u64 {
        s.bytes().fold(0xcbf2_9ce4_8422_2325u64, |h, b| (h ^ b as u64).wrapping_mul(0x0100_0000_01b3))
    }
    let base = 0.55 + (hash(pid) % 1000) as f64 / 1000.0 * 0.20;
    let tilt = ((hash(&format!("{pid}/{cat:?}")) % 1000) as f64 / 1000.0 - 0.5) * 0.20;
    (base + tilt).clamp(0.35, 0.9)
}

#[derive(Clone, Debug, Deserialize)]
#[serde(tag = "type", rename_all = "lowercase")]
pub enum Action {
    /// Host, during setup: the quiz length and/or the category mode.
    Config {
        #[serde(default)]
        count: Option<usize>,
        #[serde(default)]
        pick: Option<bool>,
    },
    /// Host, during setup: the question packs switched on (at least one).
    Packs { ids: Vec<String> },
    /// Host, during setup.
    Start,
    /// Anyone, during setup: the room's own questions. `text` is the
    /// pasted list (ignored for Builtin, which forgets it). Mine needs
    /// [`MIN_MINE`] good questions, Mix at least one.
    Custom {
        mode: ListMode,
        #[serde(default)]
        text: String,
    },
    /// The picker (or the host) chooses the next category.
    Pick { cat: Cat },
    /// Lock in an answer. `q` is the question index it was meant for.
    Answer {
        choice: u8,
        #[serde(default)]
        q: Option<usize>,
    },
    /// Host: reveal now, without waiting for everyone.
    Reveal {
        #[serde(default)]
        q: Option<usize>,
    },
    /// Host: from the reveal to the scoreboard, from the scoreboard to the
    /// next question.
    Next {
        #[serde(default)]
        q: Option<usize>,
    },
    /// After the end: a new quiz with fresh questions.
    Rematch,
}

pub struct Trivia;

impl Game for Trivia {
    type State = State;
    type Action = Action;
    type Public = Public;
    type Private = Private;

    fn setup(players: &[Player], seed: u64) -> State {
        let order: Vec<String> = players.iter().map(|p| p.pid.clone()).collect();
        let bots = players.iter().filter(|p| p.bot).map(|p| p.pid.clone()).collect();
        let scores = order.iter().map(|p| (p.clone(), Score { prev_rank: 1, ..Score::default() })).collect();
        State {
            phase: Phase::Setup,
            order,
            bots,
            count: DEFAULT_COUNT,
            pick_mode: false,
            qi: 0,
            cur: None,
            answers: vec![],
            revealed: false,
            picker: None,
            choices: vec![],
            scores,
            used: vec![],
            last_cat: None,
            bot_queue: vec![],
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
        let here = |q: Option<usize>, qi: usize| q.map_or(true, |q| q == qi);
        match (state.phase, a) {
            (Phase::Setup, Action::Config { count, pick }) if host => {
                if let Some(n) = count {
                    if !state.counts().contains(&n) {
                        return;
                    }
                    state.count = n;
                }
                if let Some(p) = pick {
                    state.pick_mode = p;
                }
            }
            (Phase::Setup, Action::Packs { ids }) if host => return set_packs(state, &ids),
            (Phase::Setup, Action::Start) if host => start(state),
            (Phase::Setup, Action::Custom { mode, text }) => return set_list(state, pid, mode, &text),
            (Phase::Pick, Action::Pick { cat }) => {
                let may = host || state.picker.as_deref() == Some(pid);
                if !may || !state.choices.contains(&cat) {
                    return;
                }
                ask(state, Some(cat));
            }
            (Phase::Question, Action::Answer { choice, q }) => {
                let n = state.cur.as_ref().map_or(0, |c| c.answers.len());
                if choice as usize >= n || !here(q, state.qi) || state.has_answered(pid) {
                    return;
                }
                state.answers.push(Answer { pid: pid.into(), choice });
                if state.order.iter().all(|p| state.has_answered(p)) {
                    reveal(state);
                }
            }
            (Phase::Question, Action::Reveal { q }) if host && here(q, state.qi) => reveal(state),
            (Phase::Reveal, Action::Next { q }) if host && here(q, state.qi) => {
                if state.qi + 1 >= state.count {
                    state.phase = Phase::Over;
                } else {
                    state.phase = Phase::Board;
                }
            }
            (Phase::Board, Action::Next { q }) if host && here(q, state.qi) => {
                state.qi += 1;
                begin_question(state);
            }
            (Phase::Over, Action::Rematch) => {
                state.phase = Phase::Setup;
                state.cur = None;
                state.answers.clear();
                state.revealed = false;
                state.qi = 0;
            }
            _ => return,
        }
        state.seq += 1;
    }

    const BOTS: bool = true;

    /// The host bot starts the quiz and moves it on after each reveal. A
    /// picking bot picks a random category. When answering, each bot knows
    /// the answer with its own skill per category (see [`bot_skill`]) and
    /// otherwise guesses a wrong one. The room's own questions they get
    /// right with [`BOT_OWN`] only. Bots that started as bots answer one
    /// at a time in a shuffled order. Bots never bring a list.
    fn bot(state: &mut State, pid: &str) -> Option<Action> {
        if !state.seated(pid) {
            return None;
        }
        let host = state.host() == pid;
        match state.phase {
            Phase::Setup => host.then_some(Action::Start),
            Phase::Pick => {
                if state.picker.as_deref() != Some(pid) || state.choices.is_empty() {
                    return None;
                }
                let cat = state.choices[state.rng.below(state.choices.len())];
                Some(Action::Pick { cat })
            }
            Phase::Question => {
                if state.has_answered(pid) {
                    return None;
                }
                if let Some(pos) = state.bot_queue.iter().position(|b| b == pid) {
                    if state.bot_queue[..pos].iter().any(|b| !state.has_answered(b)) {
                        return None;
                    }
                }
                let cur = state.cur.as_ref()?;
                let (correct, n) = (cur.correct, cur.answers.len() as u8);
                let skill = if cur.own.is_some() { BOT_OWN } else { bot_skill(pid, cur.cat) };
                let choice = if state.rng.chance(skill) {
                    correct
                } else {
                    let wrong: Vec<u8> = (0..n).filter(|&i| i != correct).collect();
                    wrong[state.rng.below(wrong.len())]
                };
                Some(Action::Answer { choice, q: Some(state.qi) })
            }
            Phase::Reveal | Phase::Board => host.then_some(Action::Next { q: Some(state.qi) }),
            Phase::Over => None,
        }
    }

    fn public_view(state: &State) -> Public {
        let question = state.cur.as_ref().map(|c| PubQuestion {
            text: c.own.as_ref().map_or_else(|| bank()[c.id].q.to_string(), |o| o.q.clone()),
            cat: c.cat,
            answers: c.answers.clone(),
            own: c.own.is_some(),
            label: c.own.as_ref().and_then(|o| o.label.clone()),
        });
        let reveal = match (&state.cur, state.revealed) {
            (Some(cur), true) => {
                let mut counts = [0u32; 4];
                for a in &state.answers {
                    counts[a.choice as usize] += 1;
                }
                Some(PubReveal {
                    correct: cur.correct,
                    picks: state.answers.iter().map(|a| (a.pid.clone(), a.choice)).collect(),
                    gains: gains(state).into_iter().collect(),
                    counts,
                })
            }
            _ => None,
        };
        let scores = state
            .order
            .iter()
            .map(|p| {
                let s = &state.scores[p];
                (p.clone(), PubScore { points: s.points, right: s.right, gain: s.gain, rank: state.rank(p), prev_rank: s.prev_rank })
            })
            .collect();
        let built = packs::pool(&state.packs).len();
        Public {
            phase: state.phase,
            order: state.order.clone(),
            host: state.host().to_string(),
            game: state.game,
            seq: state.seq,
            count: state.count,
            counts: state.counts(),
            pick_mode: state.pick_mode,
            picking: state.picking(),
            q: state.qi + 1,
            question,
            answered: state.answers.iter().map(|a| a.pid.clone()).collect(),
            reveal,
            scores,
            picker: state.picker.clone(),
            choices: state.choices.clone(),
            winners: state.winners(),
            packs: couchlink_content::infos(packs(), &state.packs, |p| p.questions.len()),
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
        let answered = state.has_answered(pid);
        let phase = state.phase;
        Private {
            public,
            spectator: false,
            mine: Some(Mine {
                me: pid.into(),
                is_host: host,
                my_choice: state.answers.iter().find(|a| a.pid == pid).map(|a| a.choice),
                can_answer: phase == Phase::Question && !answered,
                can_reveal: phase == Phase::Question && host,
                can_next: matches!(phase, Phase::Reveal | Phase::Board) && host,
                can_pick: phase == Phase::Pick && (host || state.picker.as_deref() == Some(pid)),
                can_config: phase == Phase::Setup && host,
                can_list: phase == Phase::Setup,
                points: state.scores.get(pid).map_or(0, |s| s.points),
                rank: state.rank(pid),
            }),
        }
    }
}

// ------------------------------------------------------------------ views

#[derive(Clone, Debug, Serialize)]
pub struct PubQuestion {
    pub text: String,
    pub cat: Cat,
    pub answers: Vec<String>,
    /// One of the room's own questions; `cat` is then meaningless.
    pub own: bool,
    /// Its own category, if it has one.
    pub label: Option<String>,
}

/// Only present once the answer is revealed.
#[derive(Clone, Debug, Serialize)]
pub struct PubReveal {
    pub correct: u8,
    pub picks: BTreeMap<String, u8>,
    pub gains: BTreeMap<String, u32>,
    /// How many picked each answer.
    pub counts: [u32; 4],
}

#[derive(Clone, Debug, Serialize)]
pub struct PubScore {
    pub points: u32,
    pub right: u32,
    pub gain: u32,
    pub rank: usize,
    pub prev_rank: usize,
}

#[derive(Clone, Debug, Serialize)]
pub struct Public {
    pub phase: Phase,
    pub order: Vec<String>,
    pub host: String,
    pub game: u32,
    pub seq: u32,
    pub count: usize,
    pub counts: Vec<usize>,
    pub pick_mode: bool,
    /// Players pick categories (not with only the room's own questions).
    pub picking: bool,
    /// The current question's number, from 1.
    pub q: usize,
    pub question: Option<PubQuestion>,
    /// Who has locked in, in order (not what they picked).
    pub answered: Vec<String>,
    pub reveal: Option<PubReveal>,
    pub scores: BTreeMap<String, PubScore>,
    pub picker: Option<String>,
    pub choices: Vec<Cat>,
    pub winners: Vec<String>,
    /// The question packs (names and counts only), and which are on.
    pub packs: Vec<PackInfo>,
    pub list: ListInfo,
}

/// Which questions the quiz asks, without the questions.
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
    pub my_choice: Option<u8>,
    pub can_answer: bool,
    pub can_reveal: bool,
    pub can_next: bool,
    pub can_pick: bool,
    pub can_config: bool,
    /// May bring the room's own questions now.
    pub can_list: bool,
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

export_game!(Trivia);

#[cfg(test)]
mod tests;
