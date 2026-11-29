//! Backgammon for two. The main screen is the board: checkers, the bar, the borne-off
//! trays, the doubling cube and pip counts. Each phone is that player's dice
//! cup and move picker: roll, tap a checker, tap where it goes, undo, confirm.
//!
//! Standard rules: the opening roll (one die each, the higher plays both),
//! doubles move four times, a player must use both dice when possible (else
//! the larger one), hit blots go to the bar and must enter first, bearing off
//! once all fifteen are home (a higher die may bear off from the highest
//! point), gammons and backgammons, the doubling cube, and matches to N points
//! with the Crawford rule (or a single game for cube-weighted points).
//!
//! Coordinates: each side is stored from its owner's view as a [`Side`]:
//! index 0 holds borne-off checkers, 1..=24 the points (24 is the farthest
//! from home, 1..=6 is the home board) and 25 the bar. An opponent's checker
//! on their point `q` sits on my point `25 - q`. Seat 0 plays White and its
//! numbering is the "global" one the main screen draws with.
//!
//! There is no hidden information (dice are public once rolled), so phones
//! get the public table plus their own legal moves and buttons.

use std::collections::BTreeMap;

use couchlink_core::{export_game, Game, Player, Rng};
use serde::{Deserialize, Serialize};

/// Match lengths a host can pick. 0 is a single game scored with the cube.
pub const MATCH_LENGTHS: [u32; 5] = [0, 3, 5, 7, 9];
pub const DEFAULT_MATCH: u32 = 5;
pub const CHECKERS: u8 = 15;
pub const MAX_CUBE: u32 = 64;
pub const BAR: u8 = 25;
pub const OFF: u8 = 0;
const LOG_LEN: usize = 60;

/// One player's checkers from their own view: `[0]` borne off, `[1..=24]`
/// points, `[25]` the bar.
pub type Side = [u8; 26];

pub fn start_side() -> Side {
    let mut s = [0; 26];
    s[24] = 2;
    s[13] = 5;
    s[8] = 3;
    s[6] = 5;
    s
}

pub fn pips(s: &Side) -> u32 {
    (1..=25).map(|i| s[i] as u32 * i as u32).sum()
}

/// One checker moved by one die, in the mover's numbering (25 = from the
/// bar, 0 = borne off).
#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct Step {
    pub from: u8,
    pub to: u8,
    pub die: u8,
    pub hit: bool,
}

/// The board seen by the player to move.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Pos {
    pub me: Side,
    pub opp: Side,
}

impl Pos {
    pub fn all_home(&self) -> bool {
        self.me[7..=25].iter().all(|&n| n == 0)
    }

    /// Points a checker may start from now: the bar first, if anything is on it.
    pub fn sources(&self) -> Vec<u8> {
        if self.me[25] > 0 {
            return vec![BAR];
        }
        (1..=24u8).rev().filter(|&p| self.me[p as usize] > 0).collect()
    }

    /// Where a checker on `from` lands with `die`, and whether it hits.
    pub fn target(&self, from: u8, die: u8) -> Option<(u8, bool)> {
        let f = from as usize;
        if !(1..=25).contains(&f) || !(1..=6).contains(&die) || self.me[f] == 0 {
            return None;
        }
        if self.me[25] > 0 && f != 25 {
            return None;
        }
        let to = f as i32 - die as i32;
        if to >= 1 {
            let t = to as usize;
            let o = self.opp[25 - t];
            if o >= 2 { None } else { Some((t as u8, o == 1)) }
        } else {
            if !self.all_home() {
                return None;
            }
            // Exact, or a higher die from the highest occupied point.
            if to == 0 || self.me[f + 1..=6].iter().all(|&n| n == 0) {
                Some((OFF, false))
            } else {
                None
            }
        }
    }

    pub fn apply(&mut self, s: &Step) {
        self.me[s.from as usize] -= 1;
        self.me[s.to as usize] += 1;
        if s.hit {
            let q = 25 - s.to as usize;
            self.opp[q] -= 1;
            self.opp[25] += 1;
        }
    }

    /// Every single step for one die.
    pub fn steps_for(&self, die: u8) -> Vec<Step> {
        self.sources()
            .into_iter()
            .filter_map(|from| self.target(from, die).map(|(to, hit)| Step { from, to, die, hit }))
            .collect()
    }

    pub fn swap(&self) -> Pos {
        Pos { me: self.opp, opp: self.me }
    }
}

fn without(dice: &[u8], die: u8) -> Vec<u8> {
    let mut v = dice.to_vec();
    if let Some(i) = v.iter().position(|&d| d == die) {
        v.remove(i);
    }
    v
}

fn distinct(dice: &[u8]) -> Vec<u8> {
    let mut v = dice.to_vec();
    v.sort_unstable();
    v.dedup();
    v.reverse();
    v
}

/// The most dice that can be played from `pos` with `dice` left.
pub fn max_depth(pos: &Pos, dice: &[u8]) -> usize {
    if dice.is_empty() {
        return 0;
    }
    let mut best = 0;
    for d in distinct(dice) {
        let rest = without(dice, d);
        for s in pos.steps_for(d) {
            let mut p = *pos;
            p.apply(&s);
            let k = 1 + max_depth(&p, &rest);
            if k > best {
                best = k;
                if best == dice.len() {
                    return best;
                }
            }
        }
    }
    best
}

/// The single steps that keep a turn legal: after `played` of `need` dice,
/// with `left` still to use. `rolled` is the turn's two dice, for the
/// "play the larger die" rule.
pub fn legal_steps(pos: &Pos, left: &[u8], need: usize, played: usize, rolled: [u8; 2]) -> Vec<Step> {
    if played >= need {
        return vec![];
    }
    let want = need - played;
    let mut out = Vec::new();
    for d in distinct(left) {
        let rest = without(left, d);
        for s in pos.steps_for(d) {
            let mut p = *pos;
            p.apply(&s);
            if 1 + max_depth(&p, &rest) >= want {
                out.push(s);
            }
        }
    }
    // Only one die can be played: it must be the larger one if possible.
    if need == 1 && rolled[0] != rolled[1] {
        let hi = rolled[0].max(rolled[1]);
        if out.iter().any(|s| s.die == hi) {
            out.retain(|s| s.die == hi);
        }
    }
    out
}

// ------------------------------------------------------------------ state

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum Phase {
    /// The host picks the match length.
    Setup,
    /// Each player rolls one die; the higher plays both.
    Opening,
    /// The player to move may double, then rolls.
    Roll,
    /// The cube was offered; the other player takes or drops.
    Doubled,
    /// Moving checkers: step, undo, confirm.
    Move,
    /// A game is over (and maybe the match).
    Over,
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum Kind {
    Single,
    Gammon,
    Backgammon,
    Drop,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(tag = "type", rename_all = "lowercase")]
pub enum Ev {
    /// One opening die.
    Opening { by: String, die: u8 },
    /// Both opening dice matched: roll again.
    Tie { die: u8 },
    /// The opening winner plays both opening dice.
    Start { by: String, dice: [u8; 2] },
    /// A normal roll; `blocked` when no move was possible and the turn passed.
    Roll { by: String, dice: [u8; 2], blocked: bool },
    Step { by: String, step: Step },
    Undo { by: String, step: Step },
    /// A confirmed turn.
    Play { by: String, steps: Vec<Step>, dice: [u8; 2] },
    Double { by: String, cube: u32 },
    Take { by: String, cube: u32 },
    Drop { by: String },
    Win { by: String, points: u32, kind: Kind },
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct Entry {
    pub seq: u32,
    #[serde(flatten)]
    pub ev: Ev,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct GameResult {
    pub winner: usize,
    pub points: u32,
    pub kind: Kind,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct State {
    pub phase: Phase,
    /// Seat 0 plays White, seat 1 Black.
    pub order: Vec<String>,
    pub host: String,
    /// Seats the main screen played from the start (only all-bot tables move on alone).
    pub bots: [bool; 2],
    pub match_to: u32,
    pub score: [u32; 2],
    pub game_no: u32,
    /// This game is the Crawford game: no doubling.
    pub crawford: bool,
    pub crawford_next: bool,
    pub crawford_done: bool,
    pub board: [Side; 2],
    pub turn: usize,
    /// The roll being played (empty when not moving).
    pub dice: Vec<u8>,
    /// Dice still to use.
    pub left: Vec<u8>,
    /// Steps played this turn, in order.
    pub steps: Vec<Step>,
    /// How many dice this turn must use.
    pub need: u8,
    /// The board when the roll landed, for undo.
    pub start: [Side; 2],
    pub opening: [Option<u8>; 2],
    pub cube: u32,
    pub cube_owner: Option<usize>,
    pub result: Option<GameResult>,
    pub match_winner: Option<usize>,
    /// Bumped when a seat's checker is hit, so its phone vibrates.
    pub buzz: [u32; 2],
    pub seq: u32,
    pub log: Vec<Entry>,
    pub rng: Rng,
}

impl State {
    pub fn seat(&self, pid: &str) -> Option<usize> {
        self.order.iter().position(|p| p == pid)
    }

    pub fn pos(&self, seat: usize) -> Pos {
        Pos { me: self.board[seat], opp: self.board[1 - seat] }
    }

    fn set_pos(&mut self, seat: usize, p: Pos) {
        self.board[seat] = p.me;
        self.board[1 - seat] = p.opp;
    }

    fn rolled(&self) -> [u8; 2] {
        [self.dice.first().copied().unwrap_or(0), self.dice.get(1).copied().unwrap_or(0)]
    }

    fn push(&mut self, ev: Ev) {
        self.seq += 1;
        self.log.push(Entry { seq: self.seq, ev });
        if self.log.len() > LOG_LEN {
            let cut = self.log.len() - LOG_LEN;
            self.log.drain(..cut);
        }
    }

    /// Single steps the player to move may take now.
    pub fn next_steps(&self) -> Vec<Step> {
        if self.phase != Phase::Move {
            return vec![];
        }
        legal_steps(&self.pos(self.turn), &self.left, self.need as usize, self.steps.len(), self.rolled())
    }

    pub fn can_double(&self) -> bool {
        self.phase == Phase::Roll
            && !self.crawford
            && self.cube < MAX_CUBE
            && self.cube_owner.map_or(true, |o| o == self.turn)
    }

    fn new_game(&mut self) {
        self.board = [start_side(), start_side()];
        self.start = self.board;
        self.phase = Phase::Opening;
        self.opening = [None, None];
        self.cube = 1;
        self.cube_owner = None;
        self.dice.clear();
        self.left.clear();
        self.steps.clear();
        self.need = 0;
        self.result = None;
        self.game_no += 1;
        self.crawford = self.crawford_next;
        self.crawford_next = false;
    }

    fn new_match(&mut self) {
        self.score = [0, 0];
        self.game_no = 0;
        self.crawford = false;
        self.crawford_next = false;
        self.crawford_done = false;
        self.match_winner = None;
        self.new_game();
    }

    /// The roll lands: the player moves, or passes if nothing is playable.
    fn start_turn(&mut self, seat: usize, dice: [u8; 2], opening: bool) {
        self.turn = seat;
        self.dice = dice.to_vec();
        self.left = if dice[0] == dice[1] { vec![dice[0]; 4] } else { dice.to_vec() };
        self.steps.clear();
        self.start = self.board;
        self.need = max_depth(&self.pos(seat), &self.left) as u8;
        let by = self.order[seat].clone();
        if opening {
            self.push(Ev::Start { by, dice });
        } else {
            self.push(Ev::Roll { by, dice, blocked: self.need == 0 });
        }
        if self.need == 0 {
            self.end_turn();
        } else {
            self.phase = Phase::Move;
        }
    }

    fn end_turn(&mut self) {
        self.turn = 1 - self.turn;
        self.phase = Phase::Roll;
        self.dice.clear();
        self.left.clear();
        self.steps.clear();
        self.need = 0;
    }

    fn finish(&mut self, w: usize, dropped: bool) {
        let l = 1 - w;
        let lo = self.board[l];
        let (mult, kind) = if dropped {
            (1, Kind::Drop)
        } else if lo[0] > 0 {
            (1, Kind::Single)
        } else if lo[25] > 0 || lo[19..=24].iter().any(|&n| n > 0) {
            (3, Kind::Backgammon)
        } else {
            (2, Kind::Gammon)
        };
        let points = self.cube * mult;
        self.score[w] += points;
        self.phase = Phase::Over;
        self.result = Some(GameResult { winner: w, points, kind });
        self.dice.clear();
        self.left.clear();
        self.steps.clear();
        self.need = 0;
        let by = self.order[w].clone();
        self.push(Ev::Win { by, points, kind });
        if self.match_to == 0 || self.score[w] >= self.match_to {
            self.match_winner = Some(w);
        } else if !self.crawford_done && self.score[w] == self.match_to - 1 && self.score[l] < self.match_to - 1 {
            self.crawford_next = true;
            self.crawford_done = true;
        }
    }

    fn replay(&mut self) {
        self.board = self.start;
        self.left = if self.dice[0] == self.dice[1] { vec![self.dice[0]; 4] } else { self.dice.clone() };
        let mut p = self.pos(self.turn);
        for s in self.steps.clone() {
            p.apply(&s);
            self.left = without(&self.left, s.die);
        }
        self.set_pos(self.turn, p);
    }
}

#[derive(Clone, Debug, Deserialize)]
#[serde(tag = "type", rename_all = "lowercase")]
pub enum Action {
    /// Host, before the match: 0 for a single game, else points to win.
    Config { match_to: u32 },
    Start,
    Roll,
    /// Move the checker on `from` (25 = bar) by `die`, in your own numbering.
    Move { from: u8, die: u8 },
    Undo,
    Confirm,
    Double,
    Take,
    Drop,
    /// After a game: the next game, or a new match once it is decided.
    Next,
    /// Host, after a match: back to the match length.
    Settings,
}

pub struct Backgammon;

impl Game for Backgammon {
    type State = State;
    type Action = Action;
    type Public = Public;
    type Private = Private;

    fn setup(players: &[Player], seed: u64) -> State {
        let order: Vec<String> = players.iter().take(2).map(|p| p.pid.clone()).collect();
        let bots = [players.first().is_some_and(|p| p.bot), players.get(1).is_some_and(|p| p.bot)];
        State {
            phase: Phase::Setup,
            host: order.first().cloned().unwrap_or_default(),
            order,
            bots,
            match_to: DEFAULT_MATCH,
            score: [0, 0],
            game_no: 0,
            crawford: false,
            crawford_next: false,
            crawford_done: false,
            board: [start_side(), start_side()],
            turn: 0,
            dice: vec![],
            left: vec![],
            steps: vec![],
            need: 0,
            start: [start_side(), start_side()],
            opening: [None, None],
            cube: 1,
            cube_owner: None,
            result: None,
            match_winner: None,
            buzz: [0, 0],
            seq: 0,
            log: vec![],
            rng: Rng::new(seed),
        }
    }

    fn action(s: &mut State, pid: &str, a: Action) {
        let Some(me) = s.seat(pid) else { return };
        if s.order.len() != 2 {
            return;
        }
        let host = s.host == pid;
        match (s.phase, a) {
            (Phase::Setup, Action::Config { match_to }) if host => {
                if MATCH_LENGTHS.contains(&match_to) {
                    s.match_to = match_to;
                }
            }
            (Phase::Setup, Action::Start) if host => s.new_match(),
            (Phase::Opening, Action::Roll) if s.opening[me].is_none() => {
                let die = s.rng.d6();
                s.opening[me] = Some(die);
                s.push(Ev::Opening { by: pid.into(), die });
                if let [Some(a), Some(b)] = s.opening {
                    if a == b {
                        s.opening = [None, None];
                        s.push(Ev::Tie { die: a });
                    } else {
                        let w = if a > b { 0 } else { 1 };
                        let dice = if w == 0 { [a, b] } else { [b, a] };
                        s.start_turn(w, dice, true);
                    }
                }
            }
            (Phase::Roll, Action::Roll) if s.turn == me => {
                let dice = [s.rng.d6(), s.rng.d6()];
                s.start_turn(me, dice, false);
            }
            (Phase::Roll, Action::Double) if s.turn == me && s.can_double() => {
                s.phase = Phase::Doubled;
                let cube = s.cube * 2;
                s.push(Ev::Double { by: pid.into(), cube });
            }
            (Phase::Doubled, Action::Take) if s.turn != me => {
                s.cube *= 2;
                s.cube_owner = Some(me);
                s.phase = Phase::Roll;
                let cube = s.cube;
                s.push(Ev::Take { by: pid.into(), cube });
            }
            (Phase::Doubled, Action::Drop) if s.turn != me => {
                s.push(Ev::Drop { by: pid.into() });
                let w = s.turn;
                s.finish(w, true);
            }
            (Phase::Move, Action::Move { from, die }) if s.turn == me => {
                let Some(step) = s.next_steps().into_iter().find(|x| x.from == from && x.die == die) else { return };
                let mut p = s.pos(me);
                p.apply(&step);
                s.set_pos(me, p);
                s.left = without(&s.left, die);
                s.steps.push(step);
                if step.hit {
                    s.buzz[1 - me] += 1;
                }
                s.push(Ev::Step { by: pid.into(), step });
            }
            (Phase::Move, Action::Undo) if s.turn == me && !s.steps.is_empty() => {
                let step = s.steps.pop().unwrap();
                s.replay();
                s.push(Ev::Undo { by: pid.into(), step });
            }
            (Phase::Move, Action::Confirm) if s.turn == me && s.steps.len() == s.need as usize => {
                let dice = s.rolled();
                let steps = s.steps.clone();
                s.push(Ev::Play { by: pid.into(), steps, dice });
                if s.board[me][0] == CHECKERS {
                    s.finish(me, false);
                } else {
                    s.end_turn();
                }
            }
            (Phase::Over, Action::Next) => {
                if s.match_winner.is_some() {
                    s.new_match();
                } else {
                    s.new_game();
                }
            }
            (Phase::Over, Action::Settings) if host && s.match_winner.is_some() => {
                s.phase = Phase::Setup;
                s.score = [0, 0];
                s.match_winner = None;
                s.result = None;
                s.board = [start_side(), start_side()];
            }
            _ => {}
        }
    }

    const BOTS: bool = true;

    /// Rolls, weighs every way to play the whole roll with a heuristic (pips,
    /// blots in reach, points made, primes, home board, hits) and plays the
    /// best one step by step, with a little noise. Doubles and takes from a
    /// rough winning chance and the match score.
    fn bot(s: &mut State, pid: &str) -> Option<Action> {
        let me = s.seat(pid)?;
        match s.phase {
            Phase::Setup => (s.host == pid).then_some(Action::Start),
            Phase::Opening => s.opening[me].is_none().then_some(Action::Roll),
            Phase::Roll if s.turn == me => Some(if s.can_double() && bot_doubles(s, me) { Action::Double } else { Action::Roll }),
            Phase::Doubled if s.turn != me => Some(if bot_takes(s, me) { Action::Take } else { Action::Drop }),
            Phase::Move if s.turn == me => {
                if s.steps.len() >= s.need as usize {
                    return Some(Action::Confirm);
                }
                let step = best_first_step(s)?;
                Some(Action::Move { from: step.from, die: step.die })
            }
            // Between games only an all-bot table moves on by itself; people
            // tap Next on their phones when they have seen the result.
            Phase::Over if s.bots[0] && s.bots[1] && s.match_winner.is_none() => Some(Action::Next),
            _ => None,
        }
    }

    fn public_view(s: &State) -> Public {
        let mut points = vec![0i8; 24];
        for g in 1..=24usize {
            let w = s.board[0][g] as i8;
            let b = s.board[1][25 - g] as i8;
            points[g - 1] = w - b;
        }
        let pid = |i: usize| s.order.get(i).cloned().unwrap_or_default();
        Public {
            phase: s.phase,
            order: s.order.clone(),
            host: s.host.clone(),
            match_to: s.match_to,
            score: s.score,
            game_no: s.game_no,
            crawford: s.crawford,
            points,
            bar: [s.board[0][25], s.board[1][25]],
            off: [s.board[0][0], s.board[1][0]],
            pips: [pips(&s.board[0]), pips(&s.board[1])],
            turn: pid(s.turn),
            seat: s.turn,
            dice: s.dice.clone(),
            left: s.left.clone(),
            steps: s.steps.clone(),
            need: s.need,
            opening: s.opening,
            cube: s.cube,
            cube_owner: s.cube_owner,
            can_double: s.can_double(),
            result: s.result.clone(),
            match_winner: s.match_winner,
            seq: s.seq,
            log: s.log.clone(),
        }
    }

    fn private_view(s: &State, pid: &str) -> Private {
        let public = Self::public_view(s);
        let Some(me) = s.seat(pid) else {
            return Private { public, spectator: true, mine: None };
        };
        let my_turn = s.turn == me && matches!(s.phase, Phase::Roll | Phase::Move);
        let moves = if s.turn == me { s.next_steps() } else { vec![] };
        Private {
            public,
            spectator: false,
            mine: Some(Mine {
                me: pid.into(),
                my_seat: me,
                opp: s.order[1 - me].clone(),
                my_turn,
                moves,
                can_roll: (s.phase == Phase::Opening && s.opening[me].is_none()) || (s.phase == Phase::Roll && s.turn == me),
                my_double: s.turn == me && s.can_double(),
                can_undo: s.phase == Phase::Move && s.turn == me && !s.steps.is_empty(),
                can_confirm: s.phase == Phase::Move && s.turn == me && s.steps.len() == s.need as usize,
                answer: s.phase == Phase::Doubled && s.turn != me,
                buzz: s.buzz[me],
                is_host: s.host == pid,
            }),
        }
    }
}

// ------------------------------------------------------------------ bot

fn contact(p: &Pos) -> bool {
    let my_back = (1..=25).rev().find(|&i| p.me[i] > 0).unwrap_or(0);
    let opp_back = (1..=25).rev().find(|&q| p.opp[q] > 0).map_or(25, |q| 25 - q);
    my_back > opp_back
}

fn made(s: &Side, i: usize) -> bool {
    s[i] >= 2
}

/// Expected pips lost to a hit next roll, averaged over the 36 rolls. The
/// opponent moves towards my higher point numbers; its bar is my point 0.
fn hit_risk(p: &Pos) -> f64 {
    let blots: Vec<usize> = (1..=24).filter(|&b| p.me[b] == 1).collect();
    if blots.is_empty() {
        return 0.0;
    }
    let shooters: Vec<usize> = if p.opp[25] > 0 {
        vec![0]
    } else {
        (1..=24).filter(|&q| p.opp[q] > 0).map(|q| 25 - q).collect()
    };
    let open = |x: usize| x > 24 || !made(&p.me, x);
    let mut total = 0.0;
    for d1 in 1..=6usize {
        for d2 in 1..=6usize {
            let mut worst = 0.0f64;
            for &b in &blots {
                let reach = shooters.iter().any(|&x| {
                    if x >= b {
                        return false;
                    }
                    let dist = b - x;
                    if d1 == d2 {
                        (1..=4).any(|k| dist == d1 * k && (1..k).all(|j| open(x + d1 * j)))
                    } else {
                        dist == d1 || dist == d2 || (dist == d1 + d2 && (open(x + d1) || open(x + d2)))
                    }
                });
                if reach {
                    worst = worst.max((25 - b) as f64 + 6.0);
                }
            }
            total += worst;
        }
    }
    total / 36.0
}

const POINT_VALUE: [f64; 25] = [
    0.0, 0.6, 1.0, 1.6, 2.2, 3.4, 3.0, 2.6, 1.6, 1.0, 0.8, 0.6, 0.5, 0.6, 0.3, 0.3, 0.3, 0.4, 1.0, 0.9,
    1.6, 1.5, 0.8, 0.6, 0.5,
];

/// How good `p` is for `me` right after my move, with the opponent to roll.
/// Roughly in pips.
pub fn evaluate(p: &Pos) -> f64 {
    let mp = pips(&p.me) as f64;
    let op = pips(&p.opp) as f64;
    let mut v = op - mp;
    if !contact(p) {
        // A race: pips, checkers off, and no tall stacks.
        v += p.me[0] as f64 * 2.0;
        for i in 1..=6 {
            v -= (p.me[i] as f64 - 3.0).max(0.0) * 0.4;
        }
        return v;
    }
    v += p.me[0] as f64;
    let mut run = 0;
    let mut best_run = 0;
    for i in 1..=24 {
        if made(&p.me, i) {
            v += POINT_VALUE[i] * 2.0;
            run += 1;
            best_run = best_run.max(run);
        } else {
            run = 0;
        }
        if p.me[i] > 3 {
            v -= (p.me[i] - 3) as f64 * 0.6;
        }
    }
    if best_run >= 3 {
        v += (best_run * best_run) as f64 * 0.8;
    }
    let home = (1..=6).filter(|&i| made(&p.me, i)).count() as f64;
    let opp_home = (1..=6).filter(|&i| made(&p.opp, i)).count() as f64;
    v += p.opp[25] as f64 * (3.0 + home * 2.0);
    v -= p.me[25] as f64 * (2.0 + opp_home * 2.0);
    v -= hit_risk(p) * (1.0 + opp_home * 0.15) * 1.2;
    v
}

fn sigmoid(x: f64) -> f64 {
    1.0 / (1.0 + (-x).exp())
}

/// Rough chance that `seat`, about to roll, wins this game.
pub fn win_chance(s: &State, seat: usize) -> f64 {
    // The other player's view right after "their" move is exactly this moment.
    let other = s.pos(1 - seat);
    if !contact(&other) {
        let mine = pips(&s.board[seat]).max(1) as f64;
        let theirs = pips(&s.board[1 - seat]) as f64;
        let lead = (theirs - mine) / mine;
        return sigmoid(7.0 * (lead + 0.04));
    }
    sigmoid(-evaluate(&other) / 18.0)
}

fn bot_doubles(s: &State, me: usize) -> bool {
    let opp = 1 - me;
    if s.match_to > 0 {
        // A dead cube: I already win the match at this value.
        if s.score[me] + s.cube >= s.match_to {
            return false;
        }
        // Behind after the Crawford game: double at once.
        if s.score[opp] + 1 == s.match_to {
            return true;
        }
    }
    let p = win_chance(s, me);
    p > 0.68
}

fn bot_takes(s: &State, me: usize) -> bool {
    let doubler = 1 - me;
    if s.match_to > 0 {
        // Dropping would lose the match anyway, or the cube means nothing to me.
        if s.score[doubler] + s.cube >= s.match_to || s.score[me] + 1 == s.match_to {
            return true;
        }
    }
    win_chance(s, doubler) < 0.77
}

fn collect(p: &Pos, left: &[u8], need: usize, first: Step, out: &mut BTreeMap<Pos, Step>) {
    if need == 0 {
        out.entry(*p).or_insert(first);
        return;
    }
    for d in distinct(left) {
        let rest = without(left, d);
        for s in p.steps_for(d) {
            let mut q = *p;
            q.apply(&s);
            collect(&q, &rest, need - 1, first, out);
        }
    }
}

/// Every distinct way to finish the turn, with the step that starts it.
pub fn finishes(s: &State) -> BTreeMap<Pos, Step> {
    let mut out = BTreeMap::new();
    let pos = s.pos(s.turn);
    let need = (s.need as usize).saturating_sub(s.steps.len());
    for st in s.next_steps() {
        let mut p = pos;
        p.apply(&st);
        collect(&p, &without(&s.left, st.die), need - 1, st, &mut out);
    }
    out
}

fn best_first_step(s: &mut State) -> Option<Step> {
    let options = finishes(s);
    let mut best: Option<(f64, Step)> = None;
    for (p, step) in options {
        let score = evaluate(&p) + s.rng.f64() * 1.5;
        if best.map_or(true, |(b, _)| score > b) {
            best = Some((score, step));
        }
    }
    best.map(|(_, st)| st)
}

// ------------------------------------------------------------------ views

#[derive(Clone, Debug, Serialize)]
pub struct Public {
    pub phase: Phase,
    pub order: Vec<String>,
    pub host: String,
    pub match_to: u32,
    pub score: [u32; 2],
    pub game_no: u32,
    pub crawford: bool,
    /// Points 1..=24 in White's numbering: + White checkers, - Black.
    pub points: Vec<i8>,
    pub bar: [u8; 2],
    pub off: [u8; 2],
    pub pips: [u32; 2],
    /// The player to move (pid) and their seat.
    pub turn: String,
    pub seat: usize,
    pub dice: Vec<u8>,
    pub left: Vec<u8>,
    /// Steps played so far this turn, in the mover's numbering.
    pub steps: Vec<Step>,
    pub need: u8,
    pub opening: [Option<u8>; 2],
    pub cube: u32,
    pub cube_owner: Option<usize>,
    pub can_double: bool,
    pub result: Option<GameResult>,
    pub match_winner: Option<usize>,
    pub seq: u32,
    pub log: Vec<Entry>,
}

#[derive(Clone, Debug, Serialize)]
pub struct Mine {
    pub me: String,
    pub my_seat: usize,
    pub opp: String,
    pub my_turn: bool,
    /// Legal single steps now, in my numbering.
    pub moves: Vec<Step>,
    pub can_roll: bool,
    pub my_double: bool,
    pub can_undo: bool,
    pub can_confirm: bool,
    /// The cube was offered to me: take or drop.
    pub answer: bool,
    pub buzz: u32,
    pub is_host: bool,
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

export_game!(Backgammon);

#[cfg(test)]
mod tests;
