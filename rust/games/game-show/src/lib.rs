//! Game Show: a quiz board with buzzers. The main screen is the studio board, every
//! phone is a buzzer and, once you win the buzz, your answer pad.
//!
//! Rules:
//! - A board of 6 categories × 5 clues worth 100 to 500, drawn from the clue
//!   bank. A second round with a fresh board at double values is a house rule
//!   (off by default, switchable before the first clue).
//! - The player in control picks a clue. Everyone may buzz; the first buzz
//!   (the first action to arrive) wins and answers by picking one of four
//!   options. Right: + the value, and they take control. Wrong: − the value,
//!   that option is struck, they are locked out, and the others may buzz
//!   again. When nobody is left to buzz, everyone still in passes, only the
//!   right option is left, or the controller says "Nobody knows" (or the host
//!   reveals), the answer is shown and control stays where it was.
//! - One clue per board hides a Jackpot: only the controller plays it, wagers
//!   5 up to their score or the board's top value (whichever is more) first,
//!   and wins or loses the wager.
//! - The final clue: its category is shown, everyone wagers 0 up to their
//!   score in secret, then everyone answers in secret. Wagers and answers are
//!   revealed together; the highest score wins (ties share the win).
//! - The host seat (the first human player) can always move things along:
//!   pick for an idle controller, reveal a clue's answer, or close the final
//!   wagers and answers.
//! - Buzz order is action order: the rules never read a clock.
//! - Your own clues: before the first clue any player may paste a board
//!   (see `custom`). Built-in only, Mine only (at least two full categories;
//!   a board with fewer than six shows fewer columns, and the second-round
//!   house rule needs more than six) or Mix (the room's categories first,
//!   built-in ones fill the board). A pasted final clue replaces the
//!   built-in one. The Jackpot hides among them as usual; bots can't know
//!   the room's answers and get them right only now and then.

use std::collections::BTreeMap;

use couchlink_core::{export_game, Game, Player, Rng};
use serde::{Deserialize, Serialize};

pub mod custom;
pub mod packs;
pub use couchlink_content::PackInfo;
use packs::{bank, finals, packs, Clue};
pub use custom::{ListMode, OwnCat, OwnClue, OwnFinal};

pub const COLS: usize = 6;
pub const ROWS: usize = 5;
pub const JACKPOT_MIN: i64 = 5;

/// What a clue in `row` (0-based) is worth in `round` (1 or 2).
pub fn value_of(round: u32, row: usize) -> i64 {
    (row as i64 + 1) * 100 * round as i64
}

// ----------------------------------------------------------------- state

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Phase {
    /// The controller picks a clue.
    Pick,
    /// The controller found the Jackpot and wagers.
    Wager,
    /// The clue is up and the buzzers are open.
    Buzz,
    /// Someone answers (the buzz winner, or the controller on the Jackpot).
    Answer,
    FinalWager,
    FinalAnswer,
    Over,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Seat {
    pub score: i64,
    /// Played by the main screen (from the lobby, or since it sent a bot-only action).
    pub bot: bool,
    /// The bot's general knowledge, 0..1.
    pub acc: f64,
    /// Bot: the clue clock at which it decides to buzz or pass.
    pub react: u32,
    /// Bot: whether it knows this clue.
    pub knows: bool,
    /// Bot: whether it buzzes when `react` comes round.
    pub will_buzz: bool,
    /// Bumped when this player wins the buzz (the phone vibrates).
    pub won: u32,
    /// Bumped on every wrong answer (the phone buzzes).
    pub wrong: u32,
    /// Bumped on every right answer.
    pub right: u32,
}

/// A board column: a built-in category or one of the room's own.
#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq, Hash)]
#[serde(untagged)]
pub enum Cat {
    /// Index into `BANK`.
    Bank(usize),
    /// Index into `State::own`.
    Own { own: usize },
}

/// A clue's text and answers, wherever it comes from.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Q {
    pub q: String,
    pub a: String,
    pub w: Vec<String>,
}

impl From<&Clue> for Q {
    fn from(c: &Clue) -> Self {
        Q { q: c.q.clone(), a: c.a.clone(), w: c.w.clone() }
    }
}

impl From<&OwnClue> for Q {
    fn from(c: &OwnClue) -> Self {
        Q { q: c.q.clone(), a: c.a.clone(), w: c.w.clone() }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Board {
    /// One per column (six, or fewer with a small board of the room's own).
    pub cats: Vec<Cat>,
    /// `used[col][row]`.
    pub used: Vec<Vec<bool>>,
    /// The hidden Jackpot cell (col, row).
    pub jackpot: (usize, usize),
}

impl Board {
    fn new(cats: Vec<Cat>, rng: &mut Rng) -> Self {
        let jackpot = (rng.below(cats.len().max(1)), 1 + rng.below(ROWS - 1));
        Board { used: vec![vec![false; ROWS]; cats.len()], cats, jackpot }
    }
    fn left(&self) -> usize {
        self.used.iter().flatten().filter(|u| !**u).count()
    }
    fn free(&self, col: usize, row: usize) -> bool {
        self.used.get(col).and_then(|c| c.get(row)).is_some_and(|u| !*u)
    }
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct Strike {
    pub pid: String,
    /// The option they picked.
    pub pick: usize,
}

/// The clue on screen.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Open {
    pub seq: u32,
    pub col: usize,
    pub row: usize,
    pub value: i64,
    pub opts: Vec<String>,
    /// Hidden until the reveal.
    pub correct: usize,
    pub jackpot: bool,
    pub wager: Option<i64>,
    pub answerer: Option<String>,
    /// Buzzes in arrival order this attempt (the first one answers).
    pub buzzes: Vec<String>,
    pub passed: Vec<String>,
    /// Locked out after a wrong answer.
    pub out: Vec<String>,
    pub struck: Vec<Strike>,
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum How {
    /// Someone got it.
    Right,
    /// The Jackpot was answered wrong.
    Wrong,
    /// Nobody got it.
    Nobody,
    /// The host skipped it.
    Skipped,
}

/// A finished clue, with its answer. Public once it happened.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Resolved {
    pub seq: u32,
    pub cat: String,
    pub value: i64,
    pub text: String,
    pub opts: Vec<String>,
    pub correct: usize,
    pub answer: String,
    pub how: How,
    pub by: Option<String>,
    pub struck: Vec<Strike>,
    pub jackpot: bool,
    pub wager: Option<i64>,
    /// The round this clue closed (a new round may follow).
    pub round_over: bool,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Final {
    /// Index into `FINALS`, or into `State::own_finals` when `own`.
    pub clue: usize,
    #[serde(default)]
    pub own: bool,
    pub opts: Vec<String>,
    /// Hidden until the end.
    pub correct: usize,
    pub wagers: BTreeMap<String, i64>,
    pub picks: BTreeMap<String, Option<usize>>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct FinalRow {
    pub pid: String,
    pub wager: i64,
    pub pick: Option<usize>,
    pub right: bool,
    pub before: i64,
    pub after: i64,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct FinalResult {
    pub cat: String,
    pub text: String,
    pub opts: Vec<String>,
    pub correct: usize,
    pub answer: String,
    pub rows: Vec<FinalRow>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct State {
    pub phase: Phase,
    pub order: Vec<String>,
    pub seats: BTreeMap<String, Seat>,
    /// The host seat: may pick for others, reveal and skip.
    pub host: String,
    /// Index into `order` of the player in control.
    pub control: usize,
    pub round: u32,
    /// 1, or 2 with the second-round house rule.
    pub rounds: u32,
    pub board: Board,
    /// Categories for the second round.
    pub next_cats: Vec<Cat>,
    pub open: Option<Open>,
    pub last: Option<Resolved>,
    pub fin: Option<Final>,
    pub result: Option<FinalResult>,
    pub winners: Vec<String>,
    /// Clues played this game.
    pub played: u32,
    pub seq: u32,
    /// Bumped on every winning buzz (the main screen flashes).
    pub buzz_seq: u32,
    /// Bot steps since the phase began: bots wait for it so people get a
    /// fair chance to buzz first.
    pub clock: u32,
    pub game: u32,
    /// The room's own categories (full ones only) and final clues, kept
    /// across rematches. Never in a view until a clue is played.
    #[serde(default)]
    pub own: Vec<OwnCat>,
    #[serde(default)]
    pub own_finals: Vec<OwnFinal>,
    #[serde(default)]
    pub mode: ListMode,
    /// Who set the room's clues.
    #[serde(default)]
    pub list_by: Option<String>,
    /// Lines left out of the last pasted board.
    #[serde(default)]
    pub skipped: u32,
    /// Players with "Your own clues" open: a bot in control holds the
    /// first pick for them (a while).
    #[serde(default)]
    pub editing: Vec<String>,
    /// Ids of the built-in clue packs switched on, in display order (at
    /// least one, with enough categories for a board and a final).
    #[serde(default = "default_packs")]
    pub packs: Vec<String>,
    pub rng: Rng,
}

/// The built-in clue packs switched on (content/game-show).
fn default_packs() -> Vec<String> {
    packs::default_packs()
}

/// Bot steps a bot controller holds the first pick while someone edits.
pub const EDIT_HOLD: u32 = 150;

fn shuffled(clue: &Q, rng: &mut Rng) -> (Vec<String>, usize) {
    let mut idx: Vec<usize> = (0..=clue.w.len()).collect();
    rng.shuffle(&mut idx);
    let opts = idx.iter().map(|&i| if i == 0 { &clue.a } else { &clue.w[i - 1] }.clone()).collect();
    let correct = idx.iter().position(|&i| i == 0).unwrap();
    (opts, correct)
}

impl State {
    fn index(&self, pid: &str) -> Option<usize> {
        self.order.iter().position(|p| p == pid)
    }
    pub fn controller(&self) -> &str {
        self.order.get(self.control).map(|s| s.as_str()).unwrap_or("")
    }
    fn is_host(&self, pid: &str) -> bool {
        self.host == pid
    }
    fn top(&self) -> i64 {
        value_of(self.round, ROWS - 1)
    }
    pub fn clue_of(&self, col: usize, row: usize) -> Q {
        match self.board.cats[col] {
            Cat::Bank(k) => (&bank()[k].clues[row]).into(),
            Cat::Own { own } => (&self.own[own].clues[row]).into(),
        }
    }
    fn cat_name(&self, col: usize) -> String {
        match self.board.cats[col] {
            Cat::Bank(k) => bank()[k].name.clone(),
            Cat::Own { own } => self.own[own].name.clone(),
        }
    }
    fn is_own(&self, col: usize) -> bool {
        matches!(self.board.cats.get(col), Some(Cat::Own { .. }))
    }
    /// The final clue's category and clue.
    fn final_clue(&self, f: &Final) -> (String, Q) {
        if f.own {
            let o = &self.own_finals[f.clue];
            (o.cat.clone(), (&o.clue).into())
        } else {
            (finals()[f.clue].cat.clone(), (&finals()[f.clue].clue).into())
        }
    }
    /// Before the first clue: rules and the room's own clues may change.
    pub fn setup_open(&self) -> bool {
        self.phase == Phase::Pick && self.round == 1 && self.played == 0
    }

    /// The chance a bot knows a clue. It can't know the room's own answers,
    /// so those it gets right only now and then.
    fn p_know(acc: f64, row: usize, own: bool) -> f64 {
        if own {
            (0.05 + 0.2 * acc - 0.02 * row as f64).clamp(0.05, 0.25)
        } else {
            (acc - 0.07 * row as f64).clamp(0.1, 0.95)
        }
    }

    /// Who may still buzz on the open clue.
    pub fn eligible(&self) -> Vec<String> {
        let Some(o) = &self.open else { return vec![] };
        self.order.iter().filter(|p| !o.out.contains(p) && !o.passed.contains(p)).cloned().collect()
    }

    pub fn jackpot_max(&self, pid: &str) -> i64 {
        self.seats.get(pid).map_or(0, |s| s.score).max(self.top())
    }

    pub fn final_max(&self, pid: &str) -> i64 {
        self.seats.get(pid).map_or(0, |s| s.score).max(0)
    }

    /// Fresh bot decisions for everyone who may buzz on the open clue.
    fn arm(&mut self) {
        let row = self.open.as_ref().map_or(0, |o| o.row);
        let own = self.open.as_ref().is_some_and(|o| self.is_own(o.col));
        let who = self.eligible();
        for p in who {
            let acc = self.seats[&p].acc;
            let p_know = Self::p_know(acc, row, own);
            let knows = self.rng.chance(p_know);
            // On the room's own clues a bot has a go more often: a guess is all it has.
            let will_buzz = if knows { self.rng.chance(0.85) } else { self.rng.chance(if own { 0.3 } else { 0.15 }) };
            let react = 2 + self.rng.below(4) as u32;
            let s = self.seats.get_mut(&p).unwrap();
            s.knows = knows;
            s.will_buzz = will_buzz;
            s.react = react;
        }
        self.clock = 0;
    }

    /// Opens a clue: Jackpot wager or buzzers.
    fn open_clue(&mut self, col: usize, row: usize) {
        let clue = self.clue_of(col, row);
        let (opts, correct) = shuffled(&clue, &mut self.rng);
        let jackpot = self.board.jackpot == (col, row);
        self.seq += 1;
        self.open = Some(Open {
            seq: self.seq,
            col,
            row,
            value: value_of(self.round, row),
            opts,
            correct,
            jackpot,
            wager: None,
            answerer: None,
            buzzes: vec![],
            passed: vec![],
            out: vec![],
            struck: vec![],
        });
        self.clock = 0;
        if jackpot {
            self.phase = Phase::Wager;
            let c = self.controller().to_string();
            let acc = self.seats[&c].acc;
            let knows = self.rng.chance(Self::p_know(acc, row, self.is_own(col)));
            self.seats.get_mut(&c).unwrap().knows = knows;
        } else {
            self.phase = Phase::Buzz;
            self.arm();
        }
    }

    /// Closes the open clue, shows its answer and moves on.
    fn resolve(&mut self, how: How, by: Option<String>) {
        let Some(o) = self.open.take() else { return };
        let clue = self.clue_of(o.col, o.row);
        self.board.used[o.col][o.row] = true;
        self.played += 1;
        let round_over = self.board.left() == 0;
        self.last = Some(Resolved {
            seq: o.seq,
            cat: self.cat_name(o.col),
            value: o.value,
            text: clue.q,
            opts: o.opts.clone(),
            correct: o.correct,
            answer: o.opts[o.correct].clone(),
            how,
            by,
            struck: o.struck,
            jackpot: o.jackpot,
            wager: o.wager,
            round_over,
        });
        self.clock = 0;
        self.phase = Phase::Pick;
        if !round_over {
            return;
        }
        if self.round < self.rounds && !self.next_cats.is_empty() {
            // Round two: a fresh board, the trailing player picks first.
            self.round += 1;
            let cats = std::mem::take(&mut self.next_cats);
            self.board = Board::new(cats, &mut self.rng);
            let low = self.order.iter().map(|p| self.seats[p].score).min().unwrap_or(0);
            self.control = self.order.iter().position(|p| self.seats[p].score == low).unwrap_or(0);
        } else {
            self.start_final();
        }
    }

    fn start_final(&mut self) {
        let own = self.mode != ListMode::Builtin && !self.own_finals.is_empty();
        let pool = packs::pool_finals(&self.packs);
        let k = self.rng.below(if own { self.own_finals.len() } else { pool.len() });
        let k = if own { k } else { pool[k] };
        let f = Final { clue: k, own, opts: vec![], correct: 0, wagers: BTreeMap::new(), picks: BTreeMap::new() };
        let (_, q) = self.final_clue(&f);
        let (opts, correct) = shuffled(&q, &mut self.rng);
        self.fin = Some(Final { opts, correct, ..f });
        self.phase = Phase::FinalWager;
        self.clock = 0;
        for p in self.order.clone() {
            let acc = self.seats[&p].acc;
            let knows = self.rng.chance(if own { Self::p_know(acc, 1, true) } else { (acc - 0.1).clamp(0.1, 0.95) });
            self.seats.get_mut(&p).unwrap().knows = knows;
        }
    }

    fn finish(&mut self) {
        let Some(f) = self.fin.take() else { return };
        let (cat, fq) = self.final_clue(&f);
        let mut rows = vec![];
        for p in &self.order {
            let wager = f.wagers.get(p).copied().unwrap_or(0);
            let pick = f.picks.get(p).copied().flatten();
            let right = pick == Some(f.correct);
            let s = self.seats.get_mut(p).unwrap();
            let before = s.score;
            s.score += if right { wager } else { -wager };
            if right { s.right += 1 } else if pick.is_some() { s.wrong += 1 }
            rows.push(FinalRow { pid: p.clone(), wager, pick, right, before, after: s.score });
        }
        self.result = Some(FinalResult {
            cat,
            text: fq.q,
            opts: f.opts.clone(),
            correct: f.correct,
            answer: f.opts[f.correct].clone(),
            rows,
        });
        let best = self.order.iter().map(|p| self.seats[p].score).max().unwrap_or(0);
        self.winners = self.order.iter().filter(|p| self.seats[*p].score == best).cloned().collect();
        self.phase = Phase::Over;
        self.seq += 1;
    }

    /// Both boards from the room's list: built-in, the room's own (up to
    /// six a board, fewer columns if short), or the room's first with
    /// built-in ones filling up.
    fn deal(&mut self) {
        let mut bank: Vec<Cat> = packs::pool_cats(&self.packs).into_iter().map(Cat::Bank).collect();
        self.rng.shuffle(&mut bank);
        let mut own: Vec<Cat> = (0..self.own.len()).map(|own| Cat::Own { own }).collect();
        self.rng.shuffle(&mut own);
        let mode = if self.mode == ListMode::Mine && own.len() < custom::MIN_MINE { ListMode::Builtin } else { self.mode };
        let (mut one, mut two) = match mode {
            ListMode::Builtin => {
                let n = bank.len().min(COLS);
                // Round two only with a full second board.
                let two = if bank.len() >= 2 * COLS { bank[COLS..2 * COLS].to_vec() } else { vec![] };
                (bank[..n].to_vec(), two)
            }
            ListMode::Mine => {
                let n = own.len().min(COLS);
                let m = (own.len() - n).min(COLS);
                // A lone leftover category is no board.
                let two = if m >= custom::MIN_MINE { own[n..n + m].to_vec() } else { vec![] };
                (own[..n].to_vec(), two)
            }
            ListMode::Mix => {
                let n = own.len().min(COLS);
                let m = (own.len() - n).min(COLS);
                let mut one = own[..n].to_vec();
                let mut two = own[n..n + m].to_vec();
                // No built-in category named like one of the room's.
                let taken: Vec<String> = self.own.iter().map(|c| c.name.to_lowercase()).collect();
                let mut fill = bank.into_iter().filter(|c| matches!(c, Cat::Bank(k) if !taken.contains(&packs::bank()[*k].name.to_lowercase())));
                one.extend(fill.by_ref().take(COLS - n));
                two.extend(fill.take(COLS - m));
                (one, two)
            }
        };
        self.rng.shuffle(&mut one);
        self.rng.shuffle(&mut two);
        self.next_cats = two;
        self.board = Board::new(one, &mut self.rng);
    }

    /// Whether a second board can be dealt (the house rule).
    fn has_round_two(&self) -> bool {
        !self.next_cats.is_empty()
    }
}

// --------------------------------------------------------------- actions

#[derive(Clone, Debug, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum Action {
    /// The controller (or the host for them) picks a clue.
    Pick { col: usize, row: usize },
    Buzz,
    /// "I don't know": sit this clue out.
    Pass,
    /// Pick option `opt` (0..4) as your answer.
    Answer { opt: usize },
    /// The Jackpot or the final wager.
    Wager { amount: i64 },
    /// The host (or, while buzzing, the controller: "Nobody knows") shows the
    /// answer; in the final it closes the wagers or answers.
    Reveal,
    /// House rule before the first clue: play a second, doubled round.
    Rule { second: bool },
    /// Before the first clue: the room's own clues. `text` is the pasted
    /// board (ignored for Builtin). Mine needs two full categories, Mix one
    /// category or a final clue.
    Custom {
        mode: ListMode,
        #[serde(default)]
        text: String,
    },
    /// Before the first clue, the host or the player in control: the
    /// built-in packs switched on (at least one, with enough categories
    /// for a board and a final clue).
    Packs { ids: Vec<String> },
    /// "Your own clues" opened or closed on a phone.
    Edit { on: bool },
    /// A bot thinking: advances the clock. Phones never send it.
    Wait,
    Rematch,
}

pub struct GameShow;

impl Game for GameShow {
    type State = State;
    type Action = Action;
    type Public = Public;
    type Private = Private;

    fn setup(players: &[Player], seed: u64) -> State {
        let mut rng = Rng::new(seed);
        let order: Vec<String> = players.iter().map(|p| p.pid.clone()).collect();
        let seats = players
            .iter()
            .map(|p| {
                let acc = 0.55 + rng.f64() * 0.3;
                (p.pid.clone(), Seat { score: 0, bot: p.bot, acc, react: 2, knows: false, will_buzz: false, won: 0, wrong: 0, right: 0 })
            })
            .collect();
        let host = players.iter().find(|p| !p.bot).or(players.first()).map(|p| p.pid.clone()).unwrap_or_default();
        let control = if order.is_empty() { 0 } else { rng.below(order.len()) };
        let mut s = State {
            phase: Phase::Pick,
            order,
            seats,
            host,
            control,
            round: 1,
            rounds: 1,
            board: Board { cats: vec![], used: vec![], jackpot: (0, 1) },
            next_cats: vec![],
            open: None,
            last: None,
            fin: None,
            result: None,
            winners: vec![],
            played: 0,
            seq: 0,
            buzz_seq: 0,
            clock: 0,
            game: 1,
            own: vec![],
            own_finals: vec![],
            mode: ListMode::Builtin,
            list_by: None,
            skipped: 0,
            editing: vec![],
            packs: default_packs(),
            rng,
        };
        s.deal();
        s
    }

    fn action(state: &mut State, pid: &str, a: Action) {
        if !state.seats.contains_key(pid) {
            return;
        }
        match (state.phase, a) {
            (_, Action::Wait) => {
                if state.phase != Phase::Over && state.clock < 1000 {
                    state.clock += 1;
                    state.seats.get_mut(pid).unwrap().bot = true;
                }
            }
            (Phase::Pick, Action::Pick { col, row }) => {
                if (state.controller() == pid || state.is_host(pid)) && state.board.free(col, row) {
                    state.editing.clear();
                    state.open_clue(col, row);
                }
            }
            (Phase::Pick, Action::Rule { second }) => {
                if state.setup_open() {
                    state.rounds = if second && state.has_round_two() { 2 } else { 1 };
                }
            }
            (Phase::Pick, Action::Custom { mode, text }) => {
                if !state.setup_open() {
                    return;
                }
                let p = if mode == ListMode::Builtin { custom::Parsed::default() } else { custom::parse_board(&text) };
                if !custom::enough(mode, &p) {
                    return;
                }
                state.list_by = (mode != ListMode::Builtin).then(|| pid.to_string());
                state.skipped = p.skipped.len() as u32;
                state.own = p.cats;
                state.own_finals = p.finals;
                state.mode = mode;
                state.editing.retain(|p| p != pid);
                state.deal();
                if !state.has_round_two() {
                    state.rounds = 1;
                }
            }
            (Phase::Pick, Action::Packs { ids }) => {
                if !state.setup_open() || !(state.is_host(pid) || state.controller() == pid) {
                    return;
                }
                let on = couchlink_content::select(packs(), &ids);
                if on.is_empty() || packs::pool_cats(&on).len() < COLS || packs::pool_finals(&on).is_empty() {
                    return;
                }
                state.packs = on;
                state.deal();
                if !state.has_round_two() {
                    state.rounds = 1;
                }
            }
            (Phase::Pick, Action::Edit { on }) => {
                let has = state.editing.iter().any(|p| p == pid);
                if on && !has && state.setup_open() {
                    state.editing.push(pid.to_string());
                } else if !on && has {
                    state.editing.retain(|p| p != pid);
                }
            }
            (Phase::Wager, Action::Wager { amount }) => {
                if state.controller() != pid || amount < JACKPOT_MIN || amount > state.jackpot_max(pid) {
                    return;
                }
                let o = state.open.as_mut().unwrap();
                o.wager = Some(amount);
                o.answerer = Some(pid.to_string());
                state.phase = Phase::Answer;
                state.clock = 0;
            }
            (Phase::Wager, Action::Reveal) => {
                if state.is_host(pid) {
                    state.resolve(How::Skipped, None);
                }
            }
            (Phase::Buzz, Action::Buzz) => {
                if !state.eligible().iter().any(|p| p == pid) {
                    return;
                }
                let o = state.open.as_mut().unwrap();
                o.answerer = Some(pid.to_string());
                o.buzzes = vec![pid.to_string()];
                state.phase = Phase::Answer;
                state.clock = 0;
                state.buzz_seq += 1;
                state.seats.get_mut(pid).unwrap().won += 1;
            }
            (Phase::Answer, Action::Buzz) => {
                // A late buzz: shown on the main screen as second, third…
                let el = state.eligible();
                let o = state.open.as_mut().unwrap();
                if !o.jackpot && el.iter().any(|p| p == pid) && !o.buzzes.iter().any(|p| p == pid) {
                    o.buzzes.push(pid.to_string());
                }
            }
            (Phase::Buzz, Action::Pass) => {
                if !state.eligible().iter().any(|p| p == pid) {
                    return;
                }
                state.open.as_mut().unwrap().passed.push(pid.to_string());
                if state.eligible().is_empty() {
                    state.resolve(How::Nobody, None);
                }
            }
            (Phase::Buzz, Action::Reveal) => {
                if state.is_host(pid) || state.controller() == pid {
                    state.resolve(How::Nobody, None);
                }
            }
            (Phase::Answer, Action::Reveal) => {
                let o = state.open.as_ref().unwrap();
                if state.is_host(pid) && o.answerer.as_deref() != Some(pid) {
                    let how = if o.jackpot { How::Skipped } else { How::Nobody };
                    state.resolve(how, None);
                }
            }
            (Phase::Answer, Action::Answer { opt }) => {
                let o = state.open.as_ref().unwrap();
                if o.answerer.as_deref() != Some(pid) || opt >= o.opts.len() || o.struck.iter().any(|s| s.pick == opt) {
                    return;
                }
                let right = opt == o.correct;
                let stake = o.wager.unwrap_or(o.value);
                let jackpot = o.jackpot;
                let seat = state.seats.get_mut(pid).unwrap();
                if right {
                    seat.score += stake;
                    seat.right += 1;
                    state.control = state.index(pid).unwrap_or(state.control);
                    state.resolve(How::Right, Some(pid.to_string()));
                    return;
                }
                seat.score -= stake;
                seat.wrong += 1;
                let o = state.open.as_mut().unwrap();
                o.struck.push(Strike { pid: pid.to_string(), pick: opt });
                if jackpot {
                    state.resolve(How::Wrong, None);
                    return;
                }
                o.out.push(pid.to_string());
                o.answerer = None;
                o.buzzes.clear();
                o.passed.clear();
                let left = o.opts.len() - o.struck.len();
                if left <= 1 || state.eligible().is_empty() {
                    state.resolve(How::Nobody, None);
                } else {
                    state.phase = Phase::Buzz;
                    state.arm();
                }
            }
            (Phase::FinalWager, Action::Wager { amount }) => {
                let max = state.final_max(pid);
                let f = state.fin.as_mut().unwrap();
                if f.wagers.contains_key(pid) || amount < 0 || amount > max {
                    return;
                }
                f.wagers.insert(pid.to_string(), amount);
                if f.wagers.len() == state.order.len() {
                    state.phase = Phase::FinalAnswer;
                    state.clock = 0;
                }
            }
            (Phase::FinalWager, Action::Reveal) => {
                if state.is_host(pid) {
                    let f = state.fin.as_mut().unwrap();
                    for p in &state.order {
                        f.wagers.entry(p.clone()).or_insert(0);
                    }
                    state.phase = Phase::FinalAnswer;
                    state.clock = 0;
                }
            }
            (Phase::FinalAnswer, Action::Answer { opt }) => {
                let f = state.fin.as_mut().unwrap();
                if f.picks.contains_key(pid) || opt >= f.opts.len() {
                    return;
                }
                f.picks.insert(pid.to_string(), Some(opt));
                if f.picks.len() == state.order.len() {
                    state.finish();
                }
            }
            (Phase::FinalAnswer, Action::Reveal) => {
                if state.is_host(pid) {
                    let f = state.fin.as_mut().unwrap();
                    for p in &state.order {
                        f.picks.entry(p.clone()).or_insert(None);
                    }
                    state.finish();
                }
            }
            (Phase::Over, Action::Rematch) => {
                for s in state.seats.values_mut() {
                    s.score = 0;
                }
                let first = state.winners.first().and_then(|w| state.index(w));
                state.control = first.unwrap_or(0);
                state.phase = Phase::Pick;
                state.round = 1;
                state.open = None;
                state.last = None;
                state.fin = None;
                state.result = None;
                state.winners.clear();
                state.played = 0;
                state.clock = 0;
                state.game += 1;
                state.deal();
            }
            _ => {}
        }
    }

    const BOTS: bool = true;

    /// Picks the lowest clue left in a random category; buzzes on a later
    /// step (a per-bot reaction drawn for each clue) and mostly when it
    /// knows the answer; answers right with its per-seat accuracy; wagers
    /// boldly on a Jackpot when it knows the subject and plays the final
    /// to protect a lead.
    fn bot(state: &mut State, pid: &str) -> Option<Action> {
        let seat = state.seats.get(pid)?.clone();
        let clock = state.clock;
        if state.editing.iter().any(|p| p == pid) {
            // A player who left with the editor open.
            return Some(Action::Edit { on: false });
        }
        match state.phase {
            Phase::Pick => {
                if state.controller() != pid {
                    return None;
                }
                let wait = if state.last.is_some() { 2 } else { 1 };
                let hold = !state.editing.is_empty() && state.setup_open() && clock < EDIT_HOLD;
                if clock < wait || hold {
                    return Some(Action::Wait);
                }
                let cols: Vec<usize> = (0..state.board.cats.len()).filter(|&c| (0..ROWS).any(|r| state.board.free(c, r))).collect();
                let col = *state.rng.pick(&cols)?;
                let row = (0..ROWS).find(|&r| state.board.free(col, r))?;
                Some(Action::Pick { col, row })
            }
            Phase::Wager => {
                if state.controller() != pid {
                    return None;
                }
                if clock < 1 {
                    return Some(Action::Wait);
                }
                let max = state.jackpot_max(pid);
                let top = state.top();
                let base = if seat.score < top { top } else { seat.score };
                let share = if seat.knows { 0.6 + state.rng.f64() * 0.4 } else { 0.2 + state.rng.f64() * 0.3 };
                let amount = (((base as f64 * share) / 100.0).round() as i64 * 100).clamp(JACKPOT_MIN, max);
                Some(Action::Wager { amount })
            }
            Phase::Buzz => {
                let el = state.eligible();
                if !el.iter().any(|p| p == pid) {
                    return None;
                }
                if clock >= seat.react {
                    return Some(if seat.will_buzz { Action::Buzz } else { Action::Pass });
                }
                // Let a bot that is already due go first.
                let due = el.iter().any(|p| p != pid && state.seats[p].bot && state.seats[p].react <= clock);
                if due { None } else { Some(Action::Wait) }
            }
            Phase::Answer => {
                let o = state.open.as_ref()?;
                if o.answerer.as_deref() != Some(pid) {
                    return None;
                }
                if clock < 1 {
                    return Some(Action::Wait);
                }
                let left: Vec<usize> = (0..o.opts.len()).filter(|i| !o.struck.iter().any(|s| s.pick == *i)).collect();
                let correct = o.correct;
                let opt = if seat.knows { correct } else { *state.rng.pick(&left)? };
                Some(Action::Answer { opt })
            }
            Phase::FinalWager => {
                let f = state.fin.as_ref()?;
                if f.wagers.contains_key(pid) {
                    return None;
                }
                let me = seat.score.max(0);
                let second = state.order.iter().filter(|p| *p != pid).map(|p| state.seats[p].score).max().unwrap_or(0);
                let amount = if me <= 0 {
                    0
                } else if me >= second {
                    // Leading: enough to stay ahead of a doubled second place.
                    (2 * second - me + 1).clamp(0, me)
                } else {
                    me
                };
                Some(Action::Wager { amount })
            }
            Phase::FinalAnswer => {
                let f = state.fin.as_ref()?;
                if f.picks.contains_key(pid) {
                    return None;
                }
                if clock < 2 {
                    return Some(Action::Wait);
                }
                let correct = f.correct;
                let n = f.opts.len();
                let opt = if seat.knows { correct } else { state.rng.below(n) };
                Some(Action::Answer { opt })
            }
            Phase::Over => None,
        }
    }

    fn public_view(state: &State) -> Public {
        let board = (0..state.board.cats.len())
            .map(|c| PubCat {
                name: state.cat_name(c),
                cells: (0..ROWS).map(|r| PubCell { value: value_of(state.round, r), used: state.board.used[c][r] }).collect(),
            })
            .collect();
        let clue = state.open.as_ref().map(|o| {
            let shown = state.phase != Phase::Wager;
            PubClue {
                seq: o.seq,
                col: o.col,
                row: o.row,
                cat: state.cat_name(o.col),
                value: o.value,
                text: if shown { state.clue_of(o.col, o.row).q.to_string() } else { String::new() },
                opts: if shown { o.opts.clone() } else { vec![] },
                jackpot: o.jackpot,
                wager: o.wager,
                answerer: o.answerer.clone(),
                buzzes: o.buzzes.clone(),
                passed: o.passed.clone(),
                out: o.out.clone(),
                struck: o.struck.clone(),
            }
        });
        let fin = state.fin.as_ref().map(|f| {
            let (cat, fq) = state.final_clue(f);
            let shown = state.phase == Phase::FinalAnswer;
            PubFinal {
                cat,
                text: if shown { fq.q } else { String::new() },
                opts: if shown { f.opts.clone() } else { vec![] },
                wagered: state.order.iter().filter(|p| f.wagers.contains_key(*p)).cloned().collect(),
                answered: state.order.iter().filter(|p| f.picks.contains_key(*p)).cloned().collect(),
            }
        });
        Public {
            phase: state.phase,
            order: state.order.clone(),
            host: state.host.clone(),
            control: state.controller().to_string(),
            round: state.round,
            rounds: state.rounds,
            board,
            left: state.board.left() as u32,
            clue,
            last: state.last.clone(),
            fin,
            result: state.result.clone(),
            scores: state.order.iter().map(|p| (p.clone(), state.seats[p].score)).collect(),
            winners: state.winners.clone(),
            played: state.played,
            seq: state.seq,
            buzz_seq: state.buzz_seq,
            game: state.game,
            can_rule: state.setup_open() && state.has_round_two(),
            can_custom: state.setup_open(),
            editing: if state.setup_open() { state.editing.clone() } else { vec![] },
            packs: couchlink_content::infos(packs(), &state.packs, |p| p.categories.iter().map(|c| c.clues.len()).sum()),
            list: ListInfo {
                builtin: packs::pool_cats(&state.packs).len() * ROWS,
                mode: state.mode,
                cats: state.own.len(),
                clues: state.own.len() * ROWS,
                finals: state.own_finals.len(),
                by: state.list_by.clone(),
                skipped: state.skipped,
            },
        }
    }

    fn private_view(state: &State, pid: &str) -> Private {
        let public = Self::public_view(state);
        let Some(seat) = state.seats.get(pid) else {
            return Private { public, spectator: true, mine: None };
        };
        let host = state.is_host(pid);
        let ctrl = state.controller() == pid;
        let eligible = state.eligible().iter().any(|p| p == pid);
        let o = state.open.as_ref();
        let answering = o.is_some_and(|o| o.answerer.as_deref() == Some(pid));
        let (can_wager, wager_min, wager_max) = match state.phase {
            Phase::Wager if ctrl => (true, JACKPOT_MIN, state.jackpot_max(pid)),
            Phase::FinalWager if !state.fin.as_ref().unwrap().wagers.contains_key(pid) => (true, 0, state.final_max(pid)),
            _ => (false, 0, 0),
        };
        let f = state.fin.as_ref();
        let can_reveal = match state.phase {
            Phase::Buzz => host || ctrl,
            Phase::Answer | Phase::Wager => host && !answering && !(state.phase == Phase::Wager && ctrl),
            Phase::FinalWager | Phase::FinalAnswer => host,
            _ => false,
        };
        Private {
            public,
            spectator: false,
            mine: Some(Mine {
                me: pid.to_string(),
                score: seat.score,
                is_host: host,
                in_control: ctrl,
                can_pick: state.phase == Phase::Pick && ctrl,
                host_pick: state.phase == Phase::Pick && host && !ctrl,
                can_buzz: (state.phase == Phase::Buzz && eligible)
                    || (state.phase == Phase::Answer && eligible && !answering && o.is_some_and(|o| !o.jackpot && !o.buzzes.iter().any(|p| p == pid))),
                buzzed: o.is_some_and(|o| o.buzzes.iter().any(|p| p == pid)),
                can_pass: state.phase == Phase::Buzz && eligible,
                passed: o.is_some_and(|o| o.passed.iter().any(|p| p == pid)),
                locked: o.is_some_and(|o| o.out.iter().any(|p| p == pid)),
                can_answer: (state.phase == Phase::Answer && answering)
                    || (state.phase == Phase::FinalAnswer && f.is_some_and(|f| !f.picks.contains_key(pid))),
                can_reveal,
                can_wager,
                wager_min,
                wager_max,
                my_wager: f.and_then(|f| f.wagers.get(pid).copied()),
                my_pick: f.and_then(|f| f.picks.get(pid).copied().flatten()),
                won: seat.won,
                wrong: seat.wrong,
                right: seat.right,
            }),
        }
    }
}

// ------------------------------------------------------------------ views

#[derive(Clone, Debug, Serialize)]
pub struct PubCell {
    pub value: i64,
    pub used: bool,
}

#[derive(Clone, Debug, Serialize)]
pub struct PubCat {
    pub name: String,
    pub cells: Vec<PubCell>,
}

/// The open clue as everyone sees it: never which option is right.
#[derive(Clone, Debug, Serialize)]
pub struct PubClue {
    pub seq: u32,
    pub col: usize,
    pub row: usize,
    pub cat: String,
    pub value: i64,
    /// Empty while the Jackpot wager is pending.
    pub text: String,
    pub opts: Vec<String>,
    pub jackpot: bool,
    pub wager: Option<i64>,
    pub answerer: Option<String>,
    pub buzzes: Vec<String>,
    pub passed: Vec<String>,
    pub out: Vec<String>,
    pub struck: Vec<Strike>,
}

#[derive(Clone, Debug, Serialize)]
pub struct PubFinal {
    pub cat: String,
    /// Empty until every wager is in.
    pub text: String,
    pub opts: Vec<String>,
    /// Who has wagered / answered (never what).
    pub wagered: Vec<String>,
    pub answered: Vec<String>,
}

#[derive(Clone, Debug, Serialize)]
pub struct Public {
    pub phase: Phase,
    pub order: Vec<String>,
    pub host: String,
    pub control: String,
    pub round: u32,
    pub rounds: u32,
    pub board: Vec<PubCat>,
    pub left: u32,
    pub clue: Option<PubClue>,
    pub last: Option<Resolved>,
    pub fin: Option<PubFinal>,
    pub result: Option<FinalResult>,
    pub scores: BTreeMap<String, i64>,
    pub winners: Vec<String>,
    pub played: u32,
    pub seq: u32,
    pub buzz_seq: u32,
    pub game: u32,
    pub can_rule: bool,
    /// "Your own clues" may be set (before the first clue).
    pub can_custom: bool,
    /// Who has "Your own clues" open.
    pub editing: Vec<String>,
    /// The built-in clue packs (names and clue counts only), and which are on.
    pub packs: Vec<PackInfo>,
    pub list: ListInfo,
}

/// Which clues are in use, without the clues.
#[derive(Clone, Debug, Serialize)]
pub struct ListInfo {
    pub mode: ListMode,
    /// Clues in the built-in packs switched on.
    pub builtin: usize,
    /// The room's full categories, their clues and final clues.
    pub cats: usize,
    pub clues: usize,
    pub finals: usize,
    pub by: Option<String>,
    pub skipped: u32,
}

#[derive(Clone, Debug, Serialize)]
pub struct Mine {
    pub me: String,
    pub score: i64,
    pub is_host: bool,
    pub in_control: bool,
    pub can_pick: bool,
    /// The host may pick for an idle controller.
    pub host_pick: bool,
    pub can_buzz: bool,
    pub buzzed: bool,
    pub can_pass: bool,
    pub passed: bool,
    pub locked: bool,
    pub can_answer: bool,
    pub can_reveal: bool,
    pub can_wager: bool,
    pub wager_min: i64,
    pub wager_max: i64,
    /// Your own final wager and answer (secret until the reveal).
    pub my_wager: Option<i64>,
    pub my_pick: Option<usize>,
    pub won: u32,
    pub wrong: u32,
    pub right: u32,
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

export_game!(GameShow);

#[cfg(test)]
mod tests;
