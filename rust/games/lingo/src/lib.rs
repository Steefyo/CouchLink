//! Lingo, the word quiz: guess a five-letter word (or six) whose first
//! letter is given, then draw balls for your Lingo card.
//!
//! Format: two teams (from two players), or every player for themselves.
//! Each word starts with one side, in turn. That side has five rows; in a
//! team the members take the rows in turn. A guess must be a word on the
//! list and start with the given letter, else the turn passes. Feedback per
//! letter: right place, elsewhere in the word, or not in it. Correct letters
//! carry down to the next row. After a fifth wrong row, a wrong word or a
//! time-out, the next side gets one guess with a bonus letter revealed
//! (teams: the other team; individuals: the next player; alone: yourself).
//!
//! A solve scores [`ROW_POINTS`] for the row it took (a steal scores
//! [`STEAL_POINTS`]); then the solver draws up to [`DRAWS`] balls for their
//! side's 5×5 Lingo card. Green balls mark a number, the golden ball scores
//! [`GOLD_POINTS`] and is a free draw, a red ball ends the drawing. A full
//! row, column or diagonal is "Lingo!" for [`LINGO_POINTS`] and a fresh card.
//!
//! The secret word is in the state only; views get it once the round is over
//! (or solved). The host seat (`order[0]`) picks language, length, format
//! and laps, and starts.

mod words;

use std::collections::BTreeMap;

use couchlink_core::{export_game, Game, Player, Rng};
use serde::{Deserialize, Serialize};
pub use words::{accepts, list, Lang, List};

/// Points for a solve in row 1, 2, 3, 4 or 5.
pub const ROW_POINTS: [u32; 5] = [100, 80, 60, 40, 20];
pub const STEAL_POINTS: u32 = 30;
pub const LINGO_POINTS: u32 = 100;
pub const GOLD_POINTS: u32 = 50;
/// Rows for the side that starts a word.
pub const ROWS: usize = 5;
/// Balls a solver may draw.
pub const DRAWS: u8 = 2;
/// Red balls in every pot.
pub const REDS: usize = 3;
/// Numbers already marked on a new card.
pub const PREMARKED: usize = 8;
/// Seconds per row; the countdown runs on the guesser's phone.
pub const TURN_SECS: u32 = 45;
pub const LAPS: [u32; 3] = [1, 2, 3];

/// Words in one lap: teams start two each, individuals two each, alone five.
pub fn per_lap(teams: bool, players: usize) -> u32 {
    if teams {
        4
    } else if players <= 1 {
        5
    } else {
        2 * players as u32
    }
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum Phase {
    Setup,
    Guess,
    Draw,
    Result,
    Over,
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq, PartialOrd, Ord)]
pub enum Mark {
    /// Right letter, right place.
    #[serde(rename = "c")]
    Correct,
    /// In the word, elsewhere.
    #[serde(rename = "p")]
    Present,
    #[serde(rename = "a")]
    Absent,
}

/// Why a row didn't count.
#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum Fail {
    /// Not on the word list.
    Unknown,
    /// Doesn't start with the given letter.
    Letter,
    /// Wrong length or not letters.
    Length,
    /// The countdown ran out.
    Time,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct Row {
    pub pid: String,
    pub side: usize,
    /// The guess, upper case (none on a time-out).
    pub word: Option<String>,
    pub marks: Vec<Mark>,
    pub fail: Option<Fail>,
    /// The other side's bonus guess.
    pub steal: bool,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct Card {
    pub nums: Vec<u8>,
    pub marked: Vec<bool>,
}

/// Rows, columns and diagonals of a 5×5 card, as cell indexes.
pub fn lines() -> Vec<[usize; 5]> {
    let mut v = vec![];
    for r in 0..5 {
        v.push([r * 5, r * 5 + 1, r * 5 + 2, r * 5 + 3, r * 5 + 4]);
    }
    for c in 0..5 {
        v.push([c, c + 5, c + 10, c + 15, c + 20]);
    }
    v.push([0, 6, 12, 18, 24]);
    v.push([4, 8, 12, 16, 20]);
    v
}

impl Card {
    fn deal(rng: &mut Rng, pool: &[u8]) -> Card {
        let mut nums = pool.to_vec();
        rng.shuffle(&mut nums);
        nums.truncate(25);
        loop {
            let mut cells: Vec<usize> = (0..25).collect();
            rng.shuffle(&mut cells);
            let mut marked = vec![false; 25];
            for &c in &cells[..PREMARKED] {
                marked[c] = true;
            }
            let card = Card { nums: nums.clone(), marked };
            if card.full_line().is_none() {
                return card;
            }
        }
    }

    pub fn full_line(&self) -> Option<[usize; 5]> {
        lines().into_iter().find(|l| l.iter().all(|&c| self.marked[c]))
    }

    pub fn open(&self) -> Vec<u8> {
        (0..25).filter(|&c| !self.marked[c]).map(|c| self.nums[c]).collect()
    }
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct Side {
    pub members: Vec<String>,
    pub points: u32,
    /// Points from the current round.
    pub gain: u32,
    pub solved: u32,
    pub lingos: u32,
    pub card: Card,
    /// A Lingo this round: a new card next round.
    pub renew: bool,
    /// Rotates which member types the next row.
    pub next: usize,
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(tag = "kind", rename_all = "lowercase")]
pub enum Ball {
    Num { n: u8 },
    Red,
    Gold,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct Draw {
    pub side: usize,
    pub pid: String,
    /// Draws left (the golden ball is free).
    pub left: u8,
    pub balls: Vec<Ball>,
    /// The golden ball is still in the pot.
    pub gold: bool,
    /// The full line, after a Lingo.
    pub lingo: Option<[usize; 5]>,
    pub done: bool,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(tag = "type", rename_all = "lowercase")]
pub enum Outcome {
    Solved { side: usize, pid: String, row: usize, points: u32, steal: bool },
    Missed,
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum Kind {
    /// A counted row that wasn't the word.
    Row,
    /// A row that didn't count; the turn passes (or the steal is lost).
    Fail,
    /// Five rows used up: the turn passes.
    Pass,
    Solve,
    /// Nobody got it.
    Miss,
    Ball,
    Lingo,
}

/// The latest happening, for the main screen's animations and the phones' buzz.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct Event {
    pub seq: u32,
    pub kind: Kind,
    pub pid: String,
    pub side: usize,
    pub ball: Option<Ball>,
    pub points: u32,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct State {
    pub phase: Phase,
    pub order: Vec<String>,
    pub lang: Lang,
    pub len: usize,
    pub teams: bool,
    pub laps: u32,
    /// Team picks (0 or 1) for team play.
    pub team_of: BTreeMap<String, u8>,
    pub sides: Vec<Side>,
    pub round: u32,
    /// The secret, upper case. Never in a view before the round is over.
    pub word: Option<String>,
    /// Positions shown as hints: the first letter and the bonus letter.
    pub shown: Vec<bool>,
    pub bonus: Option<usize>,
    pub rows: Vec<Row>,
    /// The side guessing now.
    pub active: usize,
    pub guesser: Option<String>,
    pub steal: bool,
    pub outcome: Option<Outcome>,
    pub draw: Option<Draw>,
    pub last: Option<Event>,
    pub used: Vec<String>,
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

    pub fn rounds(&self) -> u32 {
        self.laps * per_lap(self.teams, self.order.len())
    }

    pub fn side_of(&self, pid: &str) -> Option<usize> {
        self.sides.iter().position(|s| s.members.iter().any(|m| m == pid))
    }

    /// The first letter of the word, shown from the start.
    pub fn first(&self) -> Option<char> {
        self.word.as_ref().and_then(|w| w.chars().next())
    }

    /// Whether the views may show the word.
    pub fn open(&self) -> bool {
        matches!(self.phase, Phase::Draw | Phase::Result | Phase::Over)
    }

    /// Letters known per position: the shown hints plus every letter found
    /// in the right place in a counted row.
    pub fn known(&self) -> Vec<Option<char>> {
        let Some(w) = &self.word else { return vec![] };
        let letters: Vec<char> = w.chars().collect();
        (0..letters.len())
            .map(|i| {
                let found = self.rows.iter().any(|r| r.marks.get(i) == Some(&Mark::Correct));
                (self.shown[i] || found).then_some(letters[i])
            })
            .collect()
    }

    /// Rows the starting side has used.
    fn own_rows(&self) -> usize {
        self.rows.iter().filter(|r| !r.steal).count()
    }

    pub fn winners(&self) -> Vec<usize> {
        if self.phase != Phase::Over {
            return vec![];
        }
        let best = self.sides.iter().map(|s| s.points).max().unwrap_or(0);
        (0..self.sides.len()).filter(|&i| self.sides[i].points == best).collect()
    }

    pub fn rank(&self, side: usize) -> usize {
        let mine = self.sides.get(side).map_or(0, |s| s.points);
        1 + self.sides.iter().filter(|s| s.points > mine).count()
    }
}

/// Feedback for `guess` against `secret` (same length, upper case): exact
/// matches first, then other letters as often as they are left over.
pub fn score(guess: &str, secret: &str) -> Vec<Mark> {
    let g: Vec<u8> = guess.bytes().collect();
    let s: Vec<u8> = secret.bytes().collect();
    let mut marks = vec![Mark::Absent; g.len()];
    let mut left = [0u8; 26];
    for i in 0..g.len() {
        if s.get(i) == Some(&g[i]) {
            marks[i] = Mark::Correct;
        } else if let Some(&c) = s.get(i) {
            left[(c - b'A') as usize] += 1;
        }
    }
    for i in 0..g.len() {
        if marks[i] == Mark::Correct {
            continue;
        }
        let k = (g[i] - b'A') as usize;
        if left[k] > 0 {
            left[k] -= 1;
            marks[i] = Mark::Present;
        }
    }
    marks
}

// ------------------------------------------------------------------ rules

fn pool(teams: bool, side: usize) -> Vec<u8> {
    if teams {
        (1..=70u8).filter(|n| (n % 2 == 1) == (side == 0)).collect()
    } else {
        (1..=70u8).collect()
    }
}

fn start(state: &mut State) {
    state.game += 1;
    state.round = 0;
    state.used.clear();
    if state.order.len() < 2 {
        state.teams = false;
    }
    let members: Vec<Vec<String>> = if state.teams {
        // Nobody may be left without a team mate to play against.
        for t in 0..2u8 {
            if !state.order.iter().any(|p| state.team_of.get(p) == Some(&t)) {
                let other = state.order.iter().rev().find(|p| state.team_of.get(*p) == Some(&(1 - t))).cloned();
                if let Some(p) = other {
                    state.team_of.insert(p, t);
                }
            }
        }
        (0..2u8).map(|t| state.order.iter().filter(|p| state.team_of.get(*p) == Some(&t)).cloned().collect()).collect()
    } else {
        state.order.iter().map(|p| vec![p.clone()]).collect()
    };
    let teams = state.teams;
    state.sides = members
        .into_iter()
        .enumerate()
        .map(|(i, members)| Side {
            members,
            points: 0,
            gain: 0,
            solved: 0,
            lingos: 0,
            card: Card::deal(&mut state.rng, &pool(teams, i)),
            renew: false,
            next: 0,
        })
        .collect();
    begin_round(state);
}

fn begin_round(state: &mut State) {
    let teams = state.teams;
    for i in 0..state.sides.len() {
        if state.sides[i].renew {
            state.sides[i].card = Card::deal(&mut state.rng, &pool(teams, i));
            state.sides[i].renew = false;
        }
        state.sides[i].gain = 0;
    }
    let l = list(state.lang, state.len);
    if state.used.len() >= l.words.len() {
        state.used.clear();
    }
    let open: Vec<&String> = l.words.iter().filter(|w| !state.used.contains(w)).collect();
    let word = open[state.rng.below(open.len())].clone();
    state.used.push(word.clone());
    state.shown = (0..word.len()).map(|i| i == 0).collect();
    state.word = Some(word);
    state.bonus = None;
    state.rows.clear();
    state.steal = false;
    state.outcome = None;
    state.draw = None;
    state.last = None;
    state.active = state.round as usize % state.sides.len();
    state.guesser = take_guesser(state, state.active);
    state.phase = Phase::Guess;
}

/// The member of `side` who types the next row, and moves the rotation on.
fn take_guesser(state: &mut State, side: usize) -> Option<String> {
    let s = &mut state.sides[side];
    if s.members.is_empty() {
        return None;
    }
    let p = s.members[s.next % s.members.len()].clone();
    s.next = (s.next + 1) % s.members.len();
    Some(p)
}

fn event(state: &mut State, kind: Kind, pid: &str, side: usize, ball: Option<Ball>, points: u32) {
    state.last = Some(Event { seq: state.seq + 1, kind, pid: pid.into(), side, ball, points });
}

fn gain(state: &mut State, side: usize, points: u32) {
    state.sides[side].points += points;
    state.sides[side].gain += points;
}

/// The turn passes to the next side with a bonus letter, or, after a lost
/// steal, nobody gets the word.
fn pass(state: &mut State, pid: &str, kind: Kind) {
    let side = state.active;
    if state.steal {
        event(state, kind, pid, side, None, 0);
        miss(state);
        return;
    }
    event(state, kind, pid, side, None, 0);
    state.steal = true;
    state.active = (state.active + 1) % state.sides.len();
    let known = state.known();
    let hidden: Vec<usize> = (0..known.len()).filter(|&i| known[i].is_none()).collect();
    if hidden.len() >= 2 {
        let i = hidden[state.rng.below(hidden.len())];
        state.shown[i] = true;
        state.bonus = Some(i);
    }
    state.guesser = take_guesser(state, state.active);
}

fn miss(state: &mut State) {
    state.outcome = Some(Outcome::Missed);
    state.guesser = None;
    state.phase = Phase::Result;
    if let Some(e) = &mut state.last {
        if e.kind == Kind::Row {
            e.kind = Kind::Miss;
        }
    }
}

fn solve(state: &mut State, pid: &str) {
    let side = state.active;
    let row = state.rows.len();
    let points = if state.steal { STEAL_POINTS } else { ROW_POINTS[(row - 1).min(ROWS - 1)] };
    gain(state, side, points);
    state.sides[side].solved += 1;
    state.outcome = Some(Outcome::Solved { side, pid: pid.into(), row, points, steal: state.steal });
    event(state, Kind::Solve, pid, side, None, points);
    state.guesser = None;
    state.draw = Some(Draw { side, pid: pid.into(), left: DRAWS, balls: vec![], gold: true, lingo: None, done: false });
    state.phase = Phase::Draw;
}

/// Checks a guess the way the main screen would: the reason it can't count, if any.
pub fn check(lang: Lang, len: usize, first: char, guess: &str) -> Option<Fail> {
    if guess.len() != len || !guess.bytes().all(|b| b.is_ascii_uppercase()) {
        return Some(Fail::Length);
    }
    if !guess.starts_with(first) {
        return Some(Fail::Letter);
    }
    if !accepts(lang, len, guess) {
        return Some(Fail::Unknown);
    }
    None
}

fn guess(state: &mut State, pid: &str, text: &str) {
    let g = text.trim().to_ascii_uppercase();
    let Some(word) = state.word.clone() else { return };
    let side = state.active;
    let steal = state.steal;
    if let Some(fail) = check(state.lang, state.len, state.first().unwrap_or('A'), &g) {
        let shown = (fail != Fail::Length).then_some(g);
        state.rows.push(Row { pid: pid.into(), side, word: shown, marks: vec![], fail: Some(fail), steal });
        pass(state, pid, Kind::Fail);
        return;
    }
    let marks = score(&g, &word);
    let right = marks.iter().all(|m| *m == Mark::Correct);
    state.rows.push(Row { pid: pid.into(), side, word: Some(g), marks, fail: None, steal });
    if right {
        solve(state, pid);
    } else if steal {
        event(state, Kind::Row, pid, side, None, 0);
        miss(state);
    } else if state.own_rows() >= ROWS {
        pass(state, pid, Kind::Pass);
    } else {
        event(state, Kind::Row, pid, side, None, 0);
        state.guesser = take_guesser(state, side);
    }
}

fn draw_ball(state: &mut State) {
    let Some(d) = state.draw.clone() else { return };
    let card = &state.sides[d.side].card;
    let open: Vec<usize> = (0..25).filter(|&c| !card.marked[c]).collect();
    let total = open.len() + REDS + usize::from(d.gold);
    let k = state.rng.below(total);
    let mut d = d;
    let ball;
    if k < open.len() {
        let cell = open[k];
        ball = Ball::Num { n: state.sides[d.side].card.nums[cell] };
        state.sides[d.side].card.marked[cell] = true;
        d.left -= 1;
        if let Some(line) = state.sides[d.side].card.full_line() {
            d.lingo = Some(line);
            d.done = true;
            state.sides[d.side].lingos += 1;
            state.sides[d.side].renew = true;
            gain(state, d.side, LINGO_POINTS);
        } else if d.left == 0 {
            d.done = true;
        }
    } else if k < open.len() + REDS {
        ball = Ball::Red;
        d.done = true;
    } else {
        ball = Ball::Gold;
        d.gold = false;
        gain(state, d.side, GOLD_POINTS);
    }
    d.balls.push(ball);
    let points = match ball {
        Ball::Gold => GOLD_POINTS,
        _ if d.lingo.is_some() => LINGO_POINTS,
        _ => 0,
    };
    let kind = if d.lingo.is_some() { Kind::Lingo } else { Kind::Ball };
    let (pid, side) = (d.pid.clone(), d.side);
    let done = d.done;
    state.draw = Some(d);
    event(state, kind, &pid, side, Some(ball), points);
    if done {
        state.phase = Phase::Result;
    }
}

#[derive(Clone, Debug, Deserialize)]
#[serde(tag = "type", rename_all = "lowercase")]
pub enum Action {
    /// Host, during setup. Any field may be left out.
    Config {
        #[serde(default)]
        lang: Option<Lang>,
        #[serde(default)]
        len: Option<usize>,
        #[serde(default)]
        teams: Option<bool>,
        #[serde(default)]
        laps: Option<u32>,
    },
    /// Anyone, during setup in team play: join team 0 or 1.
    Team { team: u8 },
    Start,
    /// The guesser: a whole word.
    Guess { word: String },
    /// The guesser's countdown ran out on row `row` (0-based).
    Timeout { row: usize },
    /// The solver draws a ball.
    Ball,
    /// From the result to the next word (or the final scores).
    Next {
        #[serde(default)]
        round: Option<u32>,
    },
    Rematch,
}

pub struct Lingo;

impl Game for Lingo {
    type State = State;
    type Action = Action;
    type Public = Public;
    type Private = Private;

    fn setup(players: &[Player], seed: u64) -> State {
        let order: Vec<String> = players.iter().map(|p| p.pid.clone()).collect();
        let team_of = order.iter().enumerate().map(|(i, p)| (p.clone(), (i % 2) as u8)).collect();
        State {
            phase: Phase::Setup,
            teams: order.len() >= 4,
            order,
            lang: Lang::En,
            len: 5,
            laps: 1,
            team_of,
            sides: vec![],
            round: 0,
            word: None,
            shown: vec![],
            bonus: None,
            rows: vec![],
            active: 0,
            guesser: None,
            steal: false,
            outcome: None,
            draw: None,
            last: None,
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
        let is_guesser = state.guesser.as_deref() == Some(pid);
        match (state.phase, a) {
            (Phase::Setup, Action::Config { lang, len, teams, laps }) if host => {
                let mut changed = false;
                if let Some(l) = lang.filter(|l| *l != state.lang) {
                    state.lang = l;
                    changed = true;
                }
                if let Some(n) = len.filter(|n| (*n == 5 || *n == 6) && *n != state.len) {
                    state.len = n;
                    changed = true;
                }
                if let Some(t) = teams.filter(|t| *t != state.teams && (!*t || state.order.len() >= 2)) {
                    state.teams = t;
                    changed = true;
                }
                if let Some(n) = laps.filter(|n| LAPS.contains(n) && *n != state.laps) {
                    state.laps = n;
                    changed = true;
                }
                if !changed {
                    return;
                }
            }
            (Phase::Setup, Action::Team { team }) if state.teams && team < 2 => {
                if state.team_of.get(pid) == Some(&team) {
                    return;
                }
                state.team_of.insert(pid.into(), team);
            }
            (Phase::Setup, Action::Start) if host => start(state),
            (Phase::Guess, Action::Guess { word }) if is_guesser => guess(state, pid, &word),
            (Phase::Guess, Action::Timeout { row }) if is_guesser && row == state.rows.len() => {
                let side = state.active;
                let steal = state.steal;
                state.rows.push(Row { pid: pid.into(), side, word: None, marks: vec![], fail: Some(Fail::Time), steal });
                pass(state, pid, Kind::Fail);
            }
            (Phase::Draw, Action::Ball) if state.draw.as_ref().is_some_and(|d| d.pid == pid && !d.done) => draw_ball(state),
            (Phase::Result, Action::Next { round }) if round.map_or(true, |r| r == state.round) => {
                if state.round + 1 >= state.rounds() {
                    state.phase = Phase::Over;
                    state.guesser = None;
                } else {
                    state.round += 1;
                    begin_round(state);
                }
            }
            (Phase::Over, Action::Rematch) => {
                state.phase = Phase::Setup;
                state.word = None;
                state.rows.clear();
                state.outcome = None;
                state.draw = None;
                state.last = None;
                state.guesser = None;
                state.round = 0;
            }
            _ => return,
        }
        state.seq += 1;
    }

    const BOTS: bool = true;

    /// The host bot starts (when it is host) and moves on after each word.
    /// A bot guesser works from the main screen only (see [`bot_guess`]); a bot
    /// solver draws its balls.
    fn bot(state: &mut State, pid: &str) -> Option<Action> {
        if !state.seated(pid) {
            return None;
        }
        let host = state.host() == pid;
        match state.phase {
            Phase::Setup => host.then_some(Action::Start),
            Phase::Guess => {
                if state.guesser.as_deref() != Some(pid) {
                    return None;
                }
                let v = Self::public_view(state);
                Some(Action::Guess { word: bot_guess(&v, state.lang, state.len, pid, &mut state.rng) })
            }
            Phase::Draw => state.draw.as_ref().is_some_and(|d| d.pid == pid && !d.done).then_some(Action::Ball),
            Phase::Result => host.then_some(Action::Next { round: Some(state.round) }),
            Phase::Over => None,
        }
    }

    fn public_view(state: &State) -> Public {
        let open = state.open();
        let rounds = state.rounds();
        Public {
            phase: state.phase,
            order: state.order.clone(),
            host: state.host().to_string(),
            game: state.game,
            seq: state.seq,
            lang: state.lang,
            len: state.len,
            teams: state.teams,
            laps: state.laps,
            lap_options: LAPS.to_vec(),
            per_lap: per_lap(state.teams, state.order.len()),
            team_of: state.team_of.clone(),
            round: state.round + 1,
            rounds,
            sides: state.sides.iter().map(SideView::from).collect(),
            word: if open { state.word.clone() } else { None },
            known: state.known(),
            bonus: state.bonus,
            rows: state.rows.clone(),
            max_rows: ROWS,
            active: state.active,
            guesser: state.guesser.clone(),
            steal: state.steal,
            outcome: state.outcome.clone(),
            draw: state.draw.as_ref().map(|d| DrawView {
                side: d.side,
                pid: d.pid.clone(),
                left: d.left,
                balls: d.balls.clone(),
                gold: d.gold,
                lingo: d.lingo,
                done: d.done,
                reds: REDS,
                greens: state.sides[d.side].card.open().len(),
            }),
            last: state.last.clone(),
            winners: state.winners(),
            ranks: (0..state.sides.len()).map(|i| state.rank(i)).collect(),
            turn_secs: TURN_SECS,
            points: Points { rows: ROW_POINTS.to_vec(), steal: STEAL_POINTS, lingo: LINGO_POINTS, gold: GOLD_POINTS, draws: DRAWS },
        }
    }

    fn private_view(state: &State, pid: &str) -> Private {
        let public = Self::public_view(state);
        if !state.seated(pid) {
            return Private { public, spectator: true, mine: None };
        }
        let host = state.host() == pid;
        let mut letters: BTreeMap<char, Mark> = BTreeMap::new();
        for r in state.rows.iter().filter(|r| r.fail.is_none()) {
            let Some(w) = &r.word else { continue };
            for (c, m) in w.chars().zip(&r.marks) {
                let e = letters.entry(c).or_insert(*m);
                let rank = |m: &Mark| match m { Mark::Correct => 2, Mark::Present => 1, Mark::Absent => 0 };
                if rank(m) > rank(e) {
                    *e = *m;
                }
            }
        }
        let side = state.side_of(pid);
        Private {
            public,
            spectator: false,
            mine: Some(Mine {
                me: pid.into(),
                is_host: host,
                side,
                team: state.team_of.get(pid).copied(),
                can_config: state.phase == Phase::Setup && host,
                can_guess: state.phase == Phase::Guess && state.guesser.as_deref() == Some(pid),
                can_draw: state.phase == Phase::Draw && state.draw.as_ref().is_some_and(|d| d.pid == pid && !d.done),
                can_next: state.phase == Phase::Result,
                row: state.rows.len(),
                letters,
            }),
        }
    }
}

// -------------------------------------------------------------------- bot

fn hash(s: &str) -> u64 {
    s.bytes().fold(0xcbf2_9ce4_8422_2325u64, |h, b| (h ^ b as u64).wrapping_mul(0x0100_0000_01b3))
}

/// How well a bot seat plays: 0 (casual), 1 (good) or 2 (sharp). Fixed per
/// seat, so a table of bots differs.
pub fn bot_level(pid: &str) -> u8 {
    (hash(&format!("lingo/{pid}")) % 3) as u8
}

/// Whether a bot at `level` has `word` in its vocabulary.
pub fn knows(pid: &str, level: u8, word: &str) -> bool {
    let pct = [70, 88, 100][level as usize];
    hash(&format!("{pid}/{word}")) % 100 < pct
}

/// Secret-list words that fit everything the main screen shows: the known letters
/// (first letter, bonus letter) and the feedback of every counted row.
pub fn candidates(v: &Public, lang: Lang, len: usize) -> Vec<&'static str> {
    let rows: Vec<(&str, &[Mark])> = v.rows.iter().filter(|r| r.fail.is_none()).filter_map(|r| r.word.as_deref().map(|w| (w, r.marks.as_slice()))).collect();
    list(lang, len)
        .words
        .iter()
        .map(String::as_str)
        .filter(|w| {
            w.len() == v.known.len()
                && w.chars().zip(&v.known).all(|(c, k)| k.map_or(true, |k| k == c))
                && rows.iter().all(|(g, m)| score(g, w) == *m)
                && !v.rows.iter().any(|r| r.word.as_deref() == Some(*w))
        })
        .collect()
}

/// Sum of squared bucket sizes when `guess` is scored against every
/// candidate: lower splits the candidates better.
fn spread(guess: &str, cands: &[&str]) -> usize {
    let mut buckets: BTreeMap<Vec<Mark>, usize> = BTreeMap::new();
    for c in cands {
        *buckets.entry(score(guess, c)).or_default() += 1;
    }
    buckets.values().map(|n| n * n).sum()
}

/// A bot's guess, from the public view only. It keeps the list words that
/// fit what the main screen shows. A casual bot knows 70% of the list and picks any
/// that fits; a good one knows 88% and prefers words of common letters; a
/// sharp one knows every word and picks the one that splits the remaining
/// candidates best. Every guess is on the list and starts right.
pub fn bot_guess(v: &Public, lang: Lang, len: usize, pid: &str, rng: &mut Rng) -> String {
    let level = bot_level(pid);
    let all = candidates(v, lang, len);
    let mine: Vec<&str> = all.iter().copied().filter(|w| knows(pid, level, w)).collect();
    let pool = if mine.is_empty() { &all } else { &mine };
    if pool.is_empty() {
        // Can't happen with a list word; still answer with a legal word.
        let first = v.known.first().copied().flatten().unwrap_or('A');
        let words: Vec<&String> = list(lang, len).words.iter().filter(|w| w.starts_with(first)).collect();
        return if words.is_empty() { String::new() } else { words[rng.below(words.len())].to_string() };
    }
    match level {
        0 => pool[rng.below(pool.len())].to_string(),
        1 => {
            let mut freq = [0usize; 26];
            for w in pool.iter() {
                let mut seen = [false; 26];
                for b in w.bytes() {
                    let k = (b - b'A') as usize;
                    if !seen[k] {
                        seen[k] = true;
                        freq[k] += 1;
                    }
                }
            }
            let value = |w: &str| {
                let mut seen = [false; 26];
                w.bytes().map(|b| (b - b'A') as usize).filter(|&k| !std::mem::replace(&mut seen[k], true)).map(|k| freq[k]).sum::<usize>()
            };
            let mut ranked: Vec<&str> = pool.to_vec();
            ranked.sort_by_key(|w| std::cmp::Reverse(value(w)));
            let top = ranked.len().min(if rng.chance(0.3) { 4 } else { 1 });
            ranked[rng.below(top)].to_string()
        }
        _ => {
            if pool.len() <= 2 {
                return pool[rng.below(pool.len())].to_string();
            }
            let mut tries: Vec<&str> = pool.to_vec();
            rng.shuffle(&mut tries);
            tries.truncate(120);
            let best = tries.iter().min_by_key(|g| spread(g, pool)).copied().unwrap_or(pool[0]);
            best.to_string()
        }
    }
}

// ------------------------------------------------------------------ views

#[derive(Clone, Debug, Serialize)]
pub struct SideView {
    pub members: Vec<String>,
    pub points: u32,
    pub gain: u32,
    pub solved: u32,
    pub lingos: u32,
    pub card: Card,
}

impl From<&Side> for SideView {
    fn from(s: &Side) -> Self {
        SideView { members: s.members.clone(), points: s.points, gain: s.gain, solved: s.solved, lingos: s.lingos, card: s.card.clone() }
    }
}

#[derive(Clone, Debug, Serialize)]
pub struct DrawView {
    pub side: usize,
    pub pid: String,
    pub left: u8,
    pub balls: Vec<Ball>,
    pub gold: bool,
    pub lingo: Option<[usize; 5]>,
    pub done: bool,
    pub reds: usize,
    /// Green balls still in the pot.
    pub greens: usize,
}

#[derive(Clone, Debug, Serialize)]
pub struct Points {
    pub rows: Vec<u32>,
    pub steal: u32,
    pub lingo: u32,
    pub gold: u32,
    pub draws: u8,
}

#[derive(Clone, Debug, Serialize)]
pub struct Public {
    pub phase: Phase,
    pub order: Vec<String>,
    pub host: String,
    pub game: u32,
    pub seq: u32,
    pub lang: Lang,
    pub len: usize,
    pub teams: bool,
    pub laps: u32,
    pub lap_options: Vec<u32>,
    pub per_lap: u32,
    pub team_of: BTreeMap<String, u8>,
    /// The current word, from 1.
    pub round: u32,
    pub rounds: u32,
    pub sides: Vec<SideView>,
    /// The secret, only once the round is over or solved.
    pub word: Option<String>,
    /// One per position: the letter when it is shown or found, else null.
    pub known: Vec<Option<char>>,
    pub bonus: Option<usize>,
    pub rows: Vec<Row>,
    pub max_rows: usize,
    pub active: usize,
    pub guesser: Option<String>,
    pub steal: bool,
    pub outcome: Option<Outcome>,
    pub draw: Option<DrawView>,
    pub last: Option<Event>,
    pub winners: Vec<usize>,
    pub ranks: Vec<usize>,
    pub turn_secs: u32,
    pub points: Points,
}

#[derive(Clone, Debug, Serialize)]
pub struct Mine {
    pub me: String,
    pub is_host: bool,
    pub side: Option<usize>,
    pub team: Option<u8>,
    pub can_config: bool,
    pub can_guess: bool,
    pub can_draw: bool,
    pub can_next: bool,
    /// The row being typed (for the timeout action).
    pub row: usize,
    /// Best feedback seen per letter, for the keyboard.
    pub letters: BTreeMap<char, Mark>,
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

export_game!(Lingo);

#[cfg(test)]
mod tests;
