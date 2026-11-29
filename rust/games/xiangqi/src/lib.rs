//! Xiangqi (Chinese chess). No hidden information: the main screen shows the whole
//! board, the last move and the captures. Each phone shows the board from its
//! own side plus the legal moves when it is that player's turn.
//!
//! Board: 90 squares, `sq = rank * 9 + file`. Rank 0 is Red's back rank,
//! file 0 is Red's left (ICCS a..i, 0..9). In the state and the views the
//! board is a 90-character string, rank 0 first:
//! `K` general, `A` advisor, `B` elephant, `N` horse, `R` chariot,
//! `C` cannon, `P` soldier; upper case Red, lower case Black, `.` empty.
//!
//! Rules follow the original standalone Xiangqi, Chess & Go game:
//! palace, river, elephant eye, horse leg, cannon screens, soldiers turning
//! sideways after the river, flying general, check, checkmate, and having no
//! legal move (stalemate) loses. Repetition is not enforced (as in the
//! original). Players may also resign or agree a draw.

use std::collections::BTreeMap;

use couchlink_core::{export_game, Game, Player, Rng};
use serde::{Deserialize, Serialize};

pub mod bot;

// ------------------------------------------------------------- positions

pub const GENERAL: u8 = 1;
pub const ADVISOR: u8 = 2;
pub const ELEPHANT: u8 = 3;
pub const HORSE: u8 = 4;
pub const CHARIOT: u8 = 5;
pub const CANNON: u8 = 6;
pub const SOLDIER: u8 = 7;
pub const BLACK: u8 = 8;

const ORTH: [(i32, i32); 4] = [(1, 0), (-1, 0), (0, 1), (0, -1)];
const DIAG: [(i32, i32); 4] = [(1, 1), (1, -1), (-1, 1), (-1, -1)];
const HORSE_OFFSETS: [(i32, i32); 8] = [(2, 1), (2, -1), (-2, 1), (-2, -1), (1, 2), (1, -2), (-1, 2), (-1, -2)];

pub const START: &str = concat!(
    "RNBAKABNR", ".........", ".C.....C.", "P.P.P.P.P", ".........",
    ".........", "p.p.p.p.p", ".c.....c.", ".........", "rnbakabnr",
);

const fn kind(p: u8) -> u8 { p & 7 }
const fn is_black(p: u8) -> bool { p & BLACK != 0 }
const fn on_board(r: i32, f: i32) -> bool { r >= 0 && r < 10 && f >= 0 && f < 9 }
const fn sq(r: i32, f: i32) -> usize { (r * 9 + f) as usize }
const fn in_palace(r: i32, f: i32, black: bool) -> bool {
    f >= 3 && f <= 5 && if black { r >= 7 && r <= 9 } else { r >= 0 && r <= 2 }
}
const fn own_half(r: i32, black: bool) -> bool { if black { r >= 5 } else { r <= 4 } }
const fn crossed(r: i32, black: bool) -> bool { !own_half(r, black) }

pub fn piece_char(p: u8) -> char {
    let c = match kind(p) {
        GENERAL => 'K', ADVISOR => 'A', ELEPHANT => 'B', HORSE => 'N',
        CHARIOT => 'R', CANNON => 'C', SOLDIER => 'P', _ => return '.',
    };
    if is_black(p) { c.to_ascii_lowercase() } else { c }
}

pub fn piece_from_char(c: char) -> u8 {
    let k = match c.to_ascii_uppercase() {
        'K' => GENERAL, 'A' => ADVISOR, 'B' => ELEPHANT, 'N' => HORSE,
        'R' => CHARIOT, 'C' => CANNON, 'P' => SOLDIER, _ => return 0,
    };
    if c.is_ascii_lowercase() { k | BLACK } else { k }
}

/// A board plus the side to move, with move generation.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Pos {
    pub b: [u8; 90],
    pub black: bool,
}

impl Pos {
    pub fn start() -> Self { Pos::parse(START, false) }

    pub fn parse(s: &str, black: bool) -> Self {
        let mut b = [0u8; 90];
        for (i, c) in s.chars().take(90).enumerate() {
            b[i] = piece_from_char(c);
        }
        Pos { b, black }
    }

    pub fn board_string(&self) -> String { self.b.iter().map(|&p| piece_char(p)).collect() }

    /// Pseudo-legal moves (from, to) for `black`.
    fn pseudo(&self, black: bool, out: &mut Vec<(u8, u8)>) {
        let b = &self.b;
        for s in 0..90usize {
            let p = b[s];
            if p == 0 || is_black(p) != black {
                continue;
            }
            let (r, f) = ((s / 9) as i32, (s % 9) as i32);
            let mut add = |r2: i32, f2: i32| {
                let t = b[sq(r2, f2)];
                if t == 0 || is_black(t) != black {
                    out.push((s as u8, sq(r2, f2) as u8));
                }
            };
            match kind(p) {
                GENERAL => {
                    for (dr, df) in ORTH {
                        if in_palace(r + dr, f + df, black) { add(r + dr, f + df); }
                    }
                }
                ADVISOR => {
                    for (dr, df) in DIAG {
                        if in_palace(r + dr, f + df, black) { add(r + dr, f + df); }
                    }
                }
                ELEPHANT => {
                    for (dr, df) in DIAG {
                        let (r2, f2) = (r + 2 * dr, f + 2 * df);
                        // The "elephant eye" between must be empty, and elephants never cross the river.
                        if on_board(r2, f2) && own_half(r2, black) && b[sq(r + dr, f + df)] == 0 { add(r2, f2); }
                    }
                }
                HORSE => {
                    for (dr, df) in ORTH {
                        let (lr, lf) = (r + dr, f + df);
                        // The horse's leg must be empty.
                        if !on_board(lr, lf) || b[sq(lr, lf)] != 0 { continue; }
                        for side in [-1, 1] {
                            let (r2, f2) = if dr != 0 { (r + 2 * dr, f + side) } else { (r + side, f + 2 * df) };
                            if on_board(r2, f2) { add(r2, f2); }
                        }
                    }
                }
                CHARIOT => {
                    for (dr, df) in ORTH {
                        let (mut r2, mut f2) = (r + dr, f + df);
                        while on_board(r2, f2) {
                            add(r2, f2);
                            if b[sq(r2, f2)] != 0 { break; }
                            r2 += dr;
                            f2 += df;
                        }
                    }
                }
                CANNON => {
                    for (dr, df) in ORTH {
                        let (mut r2, mut f2) = (r + dr, f + df);
                        let mut screened = false;
                        while on_board(r2, f2) {
                            let t = b[sq(r2, f2)];
                            if !screened {
                                if t == 0 { add(r2, f2) } else { screened = true }
                            } else if t != 0 {
                                if is_black(t) != black { add(r2, f2); }
                                break;
                            }
                            r2 += dr;
                            f2 += df;
                        }
                    }
                }
                SOLDIER => {
                    let fwd = if black { -1 } else { 1 };
                    if on_board(r + fwd, f) { add(r + fwd, f); }
                    if crossed(r, black) {
                        for df in [-1, 1] {
                            if on_board(r, f + df) { add(r, f + df); }
                        }
                    }
                }
                _ => {}
            }
        }
    }

    fn general_sq(&self, black: bool) -> Option<usize> {
        let ranks = if black { 7..10 } else { 0..3 };
        for r in ranks {
            for f in 3..6 {
                let p = self.b[sq(r, f)];
                if kind(p) == GENERAL && is_black(p) == black {
                    return Some(sq(r, f));
                }
            }
        }
        None
    }

    /// Is square `s` attacked by the side `by_black`? Includes the flying
    /// general: a general "attacks" along an open file like a chariot.
    pub fn attacked(&self, s: usize, by_black: bool) -> bool {
        let b = &self.b;
        let (r, f) = ((s / 9) as i32, (s % 9) as i32);
        let enemy = |p: u8, k: u8| p != 0 && kind(p) == k && is_black(p) == by_black;
        for (dr, df) in ORTH {
            let (mut r2, mut f2) = (r + dr, f + df);
            let mut screened = false;
            while on_board(r2, f2) {
                let p = b[sq(r2, f2)];
                if p != 0 {
                    if !screened {
                        if enemy(p, CHARIOT) || (df == 0 && enemy(p, GENERAL)) { return true; }
                        screened = true;
                    } else {
                        if enemy(p, CANNON) { return true; }
                        break;
                    }
                }
                r2 += dr;
                f2 += df;
            }
        }
        for (dr, df) in HORSE_OFFSETS {
            let (hr, hf) = (r + dr, f + df);
            if !on_board(hr, hf) || !enemy(b[sq(hr, hf)], HORSE) { continue; }
            let (lr, lf) = if dr.abs() == 2 { (hr - dr.signum(), hf) } else { (hr, hf - df.signum()) };
            if b[sq(lr, lf)] == 0 { return true; }
        }
        let behind = if by_black { 1 } else { -1 };
        if on_board(r + behind, f) && enemy(b[sq(r + behind, f)], SOLDIER) { return true; }
        if crossed(r, by_black) {
            for df in [-1, 1] {
                if on_board(r, f + df) && enemy(b[sq(r, f + df)], SOLDIER) { return true; }
            }
        }
        false
    }

    /// Is the side to move in check?
    pub fn in_check(&self) -> bool {
        match self.general_sq(self.black) {
            Some(g) => self.attacked(g, !self.black),
            None => true,
        }
    }

    fn make(&mut self, (from, to): (u8, u8)) -> u8 {
        let cap = self.b[to as usize];
        self.b[to as usize] = self.b[from as usize];
        self.b[from as usize] = 0;
        self.black = !self.black;
        cap
    }

    fn unmake(&mut self, (from, to): (u8, u8), cap: u8) {
        self.b[from as usize] = self.b[to as usize];
        self.b[to as usize] = cap;
        self.black = !self.black;
    }

    /// Legal moves for the side to move.
    pub fn legal(&self) -> Vec<(u8, u8)> {
        let mut pseudo = Vec::with_capacity(64);
        self.pseudo(self.black, &mut pseudo);
        let mut p = self.clone();
        let me = self.black;
        pseudo
            .into_iter()
            .filter(|&m| {
                let cap = p.make(m);
                let ok = match p.general_sq(me) {
                    Some(g) => !p.attacked(g, !me),
                    None => false,
                };
                p.unmake(m, cap);
                ok
            })
            .collect()
    }

    pub fn perft(&mut self, depth: u32) -> u64 {
        if depth == 0 {
            return 1;
        }
        let moves = self.legal();
        if depth == 1 {
            return moves.len() as u64;
        }
        let mut n = 0;
        for m in moves {
            let cap = self.make(m);
            n += self.perft(depth - 1);
            self.unmake(m, cap);
        }
        n
    }
}

/// ICCS name of a square, e.g. `e0`.
pub fn square_name(s: u8) -> String {
    format!("{}{}", (b'a' + s % 9) as char, s / 9)
}

// ------------------------------------------------------------------ state

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum Phase {
    Play,
    Over,
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum Reason {
    Checkmate,
    Stalemate,
    Resign,
    Draw,
}

/// One move in the game record.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct Mv {
    pub from: u8,
    pub to: u8,
    /// The moving piece, as a board letter.
    pub piece: char,
    pub captured: Option<char>,
    /// The move gave check.
    pub check: bool,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct Last {
    pub seq: u32,
    pub by: String,
    #[serde(flatten)]
    pub mv: Mv,
    pub mate: bool,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct State {
    pub phase: Phase,
    /// `order[0]` plays Red (moves first), `order[1]` plays Black.
    pub order: Vec<String>,
    pub board: String,
    /// 0 = Red to move, 1 = Black.
    pub turn: usize,
    pub moves: Vec<Mv>,
    pub last: Option<Last>,
    pub seq: u32,
    pub winner: Option<String>,
    pub reason: Option<Reason>,
    pub draw_offer: Option<String>,
    /// Bumped whenever a player is put in check, so their phone vibrates.
    pub buzz: BTreeMap<String, u32>,
    pub round: u32,
    /// Xiangqi has no chance; the bots use it to vary their play.
    pub rng: Rng,
    /// How many moves had been played when a bot last offered a draw.
    #[serde(default)]
    pub bot_offer: Option<usize>,
}

impl State {
    pub fn pos(&self) -> Pos { Pos::parse(&self.board, self.turn == 1) }
    fn seat(&self, pid: &str) -> Option<usize> { self.order.iter().position(|p| p == pid) }
    fn other(&self, pid: &str) -> String { self.order.iter().find(|p| *p != pid).cloned().unwrap_or_default() }
    fn end(&mut self, winner: Option<String>, reason: Reason) {
        self.phase = Phase::Over;
        self.winner = winner;
        self.reason = Some(reason);
        self.draw_offer = None;
    }
}

#[derive(Clone, Debug, Deserialize)]
#[serde(tag = "type", rename_all = "lowercase")]
pub enum Action {
    Move { from: u8, to: u8 },
    Resign,
    /// Offer a draw, or accept the opponent's offer.
    Draw,
    /// Decline (or withdraw) a draw offer.
    Decline,
    Rematch,
}

pub struct Xiangqi;

impl Game for Xiangqi {
    type State = State;
    type Action = Action;
    type Public = Public;
    type Private = Private;

    fn setup(players: &[Player], seed: u64) -> State {
        let order: Vec<String> = players.iter().take(2).map(|p| p.pid.clone()).collect();
        let buzz = order.iter().map(|p| (p.clone(), 0)).collect();
        State {
            phase: Phase::Play,
            order,
            board: START.to_string(),
            turn: 0,
            moves: vec![],
            last: None,
            seq: 0,
            winner: None,
            reason: None,
            draw_offer: None,
            buzz,
            round: 1,
            rng: Rng::new(seed),
            bot_offer: None,
        }
    }

    fn action(state: &mut State, pid: &str, a: Action) {
        let Some(seat) = state.seat(pid) else { return };
        if state.order.len() != 2 {
            return;
        }
        match (state.phase, a) {
            (Phase::Play, Action::Move { from, to }) => {
                if seat != state.turn || from >= 90 || to >= 90 {
                    return;
                }
                let mut pos = state.pos();
                if !pos.legal().contains(&(from, to)) {
                    return;
                }
                let piece = piece_char(pos.b[from as usize]);
                let cap = pos.make((from, to));
                let check = pos.in_check();
                let stuck = pos.legal().is_empty();
                let mv = Mv { from, to, piece, captured: (cap != 0).then(|| piece_char(cap)), check };
                state.board = pos.board_string();
                state.turn = 1 - state.turn;
                state.moves.push(mv.clone());
                state.seq += 1;
                state.draw_offer = None;
                let opp = state.other(pid);
                if check {
                    *state.buzz.entry(opp.clone()).or_insert(0) += 1;
                }
                state.last = Some(Last { seq: state.seq, by: pid.into(), mv, mate: stuck && check });
                if stuck {
                    // No legal move loses, whether in check or not.
                    state.end(Some(pid.into()), if check { Reason::Checkmate } else { Reason::Stalemate });
                }
            }
            (Phase::Play, Action::Resign) => {
                let opp = state.other(pid);
                state.end(Some(opp), Reason::Resign);
            }
            (Phase::Play, Action::Draw) => match &state.draw_offer {
                Some(by) if by != pid => state.end(None, Reason::Draw),
                Some(_) => {}
                None => state.draw_offer = Some(pid.into()),
            },
            (Phase::Play, Action::Decline) => state.draw_offer = None,
            (Phase::Over, Action::Rematch) => {
                state.order.reverse(); // swap colours: the other player takes Red
                state.phase = Phase::Play;
                state.board = START.to_string();
                state.turn = 0;
                state.moves.clear();
                state.last = None;
                state.winner = None;
                state.reason = None;
                state.draw_offer = None;
                state.bot_offer = None;
                state.round += 1;
            }
            _ => {}
        }
    }

    const BOTS: bool = true;

    /// Searches for a move on its turn. Draw offers are declined unless the
    /// game has gone dead (long, with no capture for a while), and in a dead
    /// game the bot offers a draw itself while the opponent thinks.
    /// After the game it waits for the humans to ask for a rematch.
    fn bot(state: &mut State, pid: &str) -> Option<Action> {
        let seat = state.seat(pid)?;
        if state.phase != Phase::Play || state.order.len() != 2 {
            return None;
        }
        let dead = dead_game(&state.moves);
        match state.draw_offer.as_deref() {
            Some(by) if by != pid => return Some(if dead { Action::Draw } else { Action::Decline }),
            Some(_) => {}
            None if dead && seat != state.turn => {
                let n = state.moves.len();
                if state.bot_offer.is_none_or(|at| n >= at + 20) {
                    state.bot_offer = Some(n);
                    return Some(Action::Draw);
                }
            }
            None => {}
        }
        if seat != state.turn {
            return None;
        }
        let pos = state.pos();
        let (from, to) = bot::choose(&pos, &history(&pos, &state.moves), &mut state.rng)?;
        Some(Action::Move { from, to })
    }

    fn public_view(state: &State) -> Public {
        let pos = state.pos();
        let mut lost_red = String::new();
        let mut lost_black = String::new();
        for m in &state.moves {
            if let Some(c) = m.captured {
                if c.is_ascii_uppercase() { lost_red.push(c) } else { lost_black.push(c) }
            }
        }
        let check = state.phase == Phase::Play && pos.in_check();
        Public {
            phase: state.phase,
            order: state.order.clone(),
            red: state.order.first().cloned().unwrap_or_default(),
            black: state.order.get(1).cloned().unwrap_or_default(),
            turn: state.order.get(state.turn).cloned().unwrap_or_default(),
            board: state.board.clone(),
            check: check || state.reason == Some(Reason::Checkmate),
            moves: state.moves.clone(),
            last: state.last.clone(),
            lost_red,
            lost_black,
            winner: state.winner.clone(),
            reason: state.reason,
            draw_offer: state.draw_offer.clone(),
            round: state.round,
        }
    }

    fn private_view(state: &State, pid: &str) -> Private {
        let public = Self::public_view(state);
        let Some(seat) = state.seat(pid) else {
            return Private { public, spectator: true, mine: None };
        };
        let my_turn = state.phase == Phase::Play && seat == state.turn;
        let legal = if my_turn { state.pos().legal().into_iter().map(|(a, b)| [a, b]).collect() } else { vec![] };
        Private {
            public,
            spectator: false,
            mine: Some(Mine {
                me: pid.into(),
                opp: state.other(pid),
                side: if seat == 0 { "red" } else { "black" },
                my_turn,
                legal,
                buzz: state.buzz.get(pid).copied().unwrap_or(0),
            }),
        }
    }
}

/// A long game where nothing has been taken for a while: bots agree to a draw.
fn dead_game(moves: &[Mv]) -> bool {
    moves.len() >= 160 && moves.iter().rev().take(60).all(|m| m.captured.is_none())
}

/// Every board of the game so far, oldest first, found by taking the moves
/// back from the current position (so it also works for set-up positions).
fn history(pos: &Pos, moves: &[Mv]) -> Vec<[u8; 90]> {
    let mut b = pos.b;
    let mut out = vec![b];
    for m in moves.iter().rev() {
        b[m.from as usize] = piece_from_char(m.piece);
        b[m.to as usize] = m.captured.map(piece_from_char).unwrap_or(0);
        out.push(b);
    }
    out.reverse();
    out
}

// ------------------------------------------------------------------ views

#[derive(Clone, Debug, Serialize)]
pub struct Public {
    pub phase: Phase,
    pub order: Vec<String>,
    pub red: String,
    pub black: String,
    pub turn: String,
    pub board: String,
    /// The side to move is in check (or was checkmated).
    pub check: bool,
    pub moves: Vec<Mv>,
    pub last: Option<Last>,
    /// Pieces Red has lost, and pieces Black has lost.
    pub lost_red: String,
    pub lost_black: String,
    pub winner: Option<String>,
    pub reason: Option<Reason>,
    pub draw_offer: Option<String>,
    pub round: u32,
}

#[derive(Clone, Debug, Serialize)]
pub struct Mine {
    pub me: String,
    pub opp: String,
    pub side: &'static str,
    pub my_turn: bool,
    /// Legal moves as [from, to] pairs (only on your turn).
    pub legal: Vec<[u8; 2]>,
    pub buzz: u32,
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

export_game!(Xiangqi);

#[cfg(test)]
mod tests {
    use super::*;
    use couchlink_core::{json_action, json_private_view, json_public_view, json_setup, players};
    use serde_json::{json, Value};

    fn act(s: &mut State, pid: &str, a: Value) {
        Xiangqi::action(s, pid, serde_json::from_value(a).unwrap());
    }

    /// Parses an ICCS square like "e0".
    fn at(name: &str) -> u8 {
        let b = name.as_bytes();
        (b[1] - b'0') * 9 + (b[0] - b'a')
    }

    fn mv(s: &mut State, pid: &str, from: &str, to: &str) {
        act(s, pid, json!({"type": "move", "from": at(from), "to": at(to)}));
    }

    fn fresh() -> State { Xiangqi::setup(&players(2), 42) }

    /// A position from a list of (square, letter); everything else empty.
    fn custom(pieces: &[(&str, char)], black: bool) -> Pos {
        let mut b = [0u8; 90];
        for &(s, c) in pieces {
            b[at(s) as usize] = piece_from_char(c);
        }
        Pos { b, black }
    }

    fn targets(p: &Pos, from: &str) -> Vec<String> {
        let f = at(from);
        let mut v: Vec<String> = p.legal().into_iter().filter(|m| m.0 == f).map(|m| square_name(m.1)).collect();
        v.sort();
        v
    }

    fn state_with(pos: &Pos) -> State {
        let mut s = fresh();
        s.board = pos.board_string();
        s.turn = pos.black as usize;
        s
    }

    #[test]
    fn perft_from_the_start() {
        let mut p = Pos::start();
        assert_eq!(p.perft(1), 44);
        assert_eq!(p.perft(2), 1920);
        assert_eq!(p.perft(3), 79666);
        assert_eq!(p, Pos::start(), "make/unmake restores the board");
    }

    #[test]
    fn setup_is_the_standard_array() {
        let s = fresh();
        assert_eq!(s.phase, Phase::Play);
        assert_eq!(s.order, vec!["a", "b"]);
        assert_eq!(s.turn, 0);
        assert_eq!(&s.board[0..9], "RNBAKABNR");
        assert_eq!(&s.board[81..90], "rnbakabnr");
        assert_eq!(s.board.chars().filter(|c| *c != '.').count(), 32);
        assert_eq!(s.pos().board_string(), START);
    }

    #[test]
    fn horse_leg_blocks() {
        // Free horse in the middle: 8 targets.
        let p = custom(&[("e4", 'N'), ("e0", 'K'), ("d9", 'k')], false);
        assert_eq!(targets(&p, "e4").len(), 8);
        // A piece on the leg above blocks both forward jumps.
        let p = custom(&[("e4", 'N'), ("e5", 'p'), ("e0", 'K'), ("d9", 'k')], false);
        let t = targets(&p, "e4");
        assert_eq!(t.len(), 6);
        assert!(!t.contains(&"d6".to_string()) && !t.contains(&"f6".to_string()));
        // From the start, the horse on b0 can reach a2 and c2 only.
        assert_eq!(targets(&Pos::start(), "b0"), vec!["a2", "c2"]);
    }

    #[test]
    fn elephant_eye_and_river() {
        let p = Pos::start();
        assert_eq!(targets(&p, "c0"), vec!["a2", "e2"]);
        // Blocked eye.
        let p = custom(&[("c0", 'B'), ("d1", 'A'), ("e0", 'K'), ("d9", 'k')], false);
        assert_eq!(targets(&p, "c0"), vec!["a2"]);
        // An elephant on the river bank may not cross.
        let p = custom(&[("c4", 'B'), ("e0", 'K'), ("d9", 'k')], false);
        assert_eq!(targets(&p, "c4"), vec!["a2", "e2"]);
    }

    #[test]
    fn general_and_advisor_stay_in_the_palace() {
        let p = custom(&[("d0", 'K'), ("f2", 'A'), ("e9", 'k'), ("e8", 'p')], false);
        assert_eq!(targets(&p, "d0"), vec!["d1", "e0"]);
        assert_eq!(targets(&p, "f2"), vec!["e1"]);
    }

    #[test]
    fn cannon_needs_a_screen_to_capture() {
        let p = Pos::start();
        let t = targets(&p, "b2");
        assert!(t.contains(&"b9".to_string()), "captures the horse over the black cannon");
        assert!(!t.contains(&"b7".to_string()), "cannot capture without a screen");
        assert!(t.contains(&"b6".to_string()) && t.contains(&"e2".to_string()) && t.contains(&"b1".to_string()));
        assert!(!t.contains(&"b0".to_string()), "own horse");
        // Cannot jump two screens.
        let p = custom(&[("a0", 'C'), ("a3", 'P'), ("a5", 'p'), ("a7", 'p'), ("e0", 'K'), ("d9", 'k')], false);
        assert!(targets(&p, "a0").contains(&"a5".to_string()));
        assert!(!targets(&p, "a0").contains(&"a7".to_string()));
    }

    #[test]
    fn soldiers_turn_sideways_after_the_river() {
        let p = Pos::start();
        assert_eq!(targets(&p, "e3"), vec!["e4"]);
        let p = custom(&[("c5", 'P'), ("e0", 'K'), ("d9", 'k')], false);
        assert_eq!(targets(&p, "c5"), vec!["b5", "c6", "d5"]);
        let p = custom(&[("c9", 'P'), ("e0", 'K'), ("f9", 'k')], false);
        assert_eq!(targets(&p, "c9"), vec!["b9", "d9"], "never backwards, and not off the last rank");
        let p = custom(&[("c4", 'p'), ("e0", 'K'), ("d9", 'k')], true);
        assert_eq!(targets(&p, "c4"), vec!["b4", "c3", "d4"], "black soldiers mirror");
    }

    #[test]
    fn flying_general() {
        // Generals on the same file with one piece between: that piece is pinned to the file.
        let p = custom(&[("e0", 'K'), ("e4", 'R'), ("e9", 'k')], false);
        let t = targets(&p, "e4");
        assert!(t.iter().all(|s| s.starts_with('e')), "the chariot may not leave the file: {t:?}");
        // A general may not step onto the open file of the other general.
        let p = custom(&[("d0", 'K'), ("e9", 'k')], false);
        assert_eq!(targets(&p, "d0"), vec!["d1"]);
        // Facing generals count as check.
        let p = custom(&[("e0", 'K'), ("e9", 'k')], false);
        assert!(p.in_check());
    }

    #[test]
    fn cannot_move_into_check_or_ignore_it() {
        // Red is in check from a chariot; only answers to the check are legal.
        let p = custom(&[("e0", 'K'), ("a0", 'r'), ("i5", 'R'), ("d9", 'k')], false);
        assert!(p.in_check());
        for (f, t) in p.legal() {
            let mut q = p.clone();
            q.make((f, t));
            q.black = false;
            assert!(!q.in_check(), "{} {} leaves the general in check", square_name(f), square_name(t));
        }
        let only: Vec<(u8, u8)> = vec![(at("e0"), at("e1"))];
        assert_eq!(p.legal(), only, "the chariot cannot help; the general must step up");
    }

    #[test]
    fn turn_order_and_illegal_moves() {
        let mut s = fresh();
        let before = s.board.clone();
        mv(&mut s, "b", "b7", "e7"); // black first: out of turn
        assert_eq!(s.board, before);
        mv(&mut s, "a", "b0", "b2"); // onto own cannon
        mv(&mut s, "a", "e3", "e5"); // soldier two steps
        mv(&mut s, "a", "e0", "e2"); // general two steps
        mv(&mut s, "zz", "b2", "e2"); // not seated
        act(&mut s, "a", json!({"type": "move", "from": 200, "to": 3}));
        assert_eq!(s.board, before);
        assert!(s.moves.is_empty());
        mv(&mut s, "a", "b2", "e2");
        assert_eq!(s.turn, 1);
        assert_eq!(s.moves.len(), 1);
        mv(&mut s, "a", "h2", "e2"); // red again
        assert_eq!(s.moves.len(), 1);
        mv(&mut s, "b", "h9", "g7");
        assert_eq!(s.turn, 0);
        assert_eq!(s.last.as_ref().unwrap().by, "b");
        assert_eq!(s.last.as_ref().unwrap().seq, 2);
    }

    #[test]
    fn captures_are_recorded() {
        let mut s = fresh();
        mv(&mut s, "a", "b2", "b9"); // cannon takes horse
        let v = Xiangqi::public_view(&s);
        assert_eq!(v.lost_black, "n");
        assert_eq!(v.lost_red, "");
        assert_eq!(s.last.as_ref().unwrap().mv.captured, Some('n'));
        mv(&mut s, "b", "a9", "b9"); // chariot takes cannon back
        let v = Xiangqi::public_view(&s);
        assert_eq!(v.lost_red, "C");
    }

    #[test]
    fn check_buzzes_the_checked_phone() {
        // A chariot swings onto the black general's file.
        let p = custom(&[("e0", 'K'), ("a5", 'R'), ("d9", 'k'), ("e8", 'a')], false);
        let mut s = state_with(&p);
        mv(&mut s, "a", "a5", "d5");
        assert!(s.last.as_ref().unwrap().mv.check);
        assert_eq!(s.buzz["b"], 1);
        assert_eq!(s.buzz["a"], 0);
        assert!(Xiangqi::public_view(&s).check);
        let me: Value = serde_json::to_value(Xiangqi::private_view(&s, "b")).unwrap();
        assert_eq!(me["buzz"], 1);
        assert!(me["legal"].as_array().unwrap().len() > 0);
    }

    #[test]
    fn checkmate_wins() {
        // Black general on d9; the red general guards the e-file, a chariot rank 8.
        let p = custom(&[("e0", 'K'), ("a7", 'R'), ("i8", 'R'), ("d9", 'k')], false);
        let mut s = state_with(&p);
        mv(&mut s, "a", "a7", "a9");
        assert_eq!(s.phase, Phase::Over);
        assert_eq!(s.winner.as_deref(), Some("a"));
        assert_eq!(s.reason, Some(Reason::Checkmate));
        assert!(s.last.as_ref().unwrap().mate);
        assert_eq!(s.buzz["b"], 1);
        // Nothing moves after the end.
        let board = s.board.clone();
        mv(&mut s, "b", "d9", "d8");
        assert_eq!(s.board, board);
    }

    #[test]
    fn stalemate_loses() {
        let p = custom(&[("e0", 'K'), ("i7", 'R'), ("d9", 'k')], false);
        let mut s = state_with(&p);
        mv(&mut s, "a", "i7", "i8");
        assert!(!s.last.as_ref().unwrap().mv.check);
        assert_eq!(s.phase, Phase::Over);
        assert_eq!(s.reason, Some(Reason::Stalemate));
        assert_eq!(s.winner.as_deref(), Some("a"), "the side with no legal move loses");
    }

    #[test]
    fn resign_draw_and_rematch() {
        let mut s = fresh();
        act(&mut s, "b", json!({"type": "draw"}));
        assert_eq!(s.draw_offer.as_deref(), Some("b"));
        act(&mut s, "b", json!({"type": "draw"})); // can't accept your own offer
        assert_eq!(s.phase, Phase::Play);
        mv(&mut s, "a", "b2", "e2"); // a move declines it
        assert_eq!(s.draw_offer, None);
        act(&mut s, "a", json!({"type": "draw"}));
        act(&mut s, "b", json!({"type": "decline"}));
        assert_eq!(s.draw_offer, None);
        act(&mut s, "a", json!({"type": "draw"}));
        act(&mut s, "b", json!({"type": "draw"}));
        assert_eq!(s.phase, Phase::Over);
        assert_eq!(s.reason, Some(Reason::Draw));
        assert_eq!(s.winner, None);

        act(&mut s, "zz", json!({"type": "rematch"}));
        assert_eq!(s.phase, Phase::Over);
        act(&mut s, "a", json!({"type": "rematch"}));
        assert_eq!(s.phase, Phase::Play);
        assert_eq!(s.order, vec!["b", "a"], "colours swap");
        assert_eq!(s.board, START);
        assert!(s.moves.is_empty());
        assert_eq!(s.round, 2);

        act(&mut s, "b", json!({"type": "resign"}));
        assert_eq!(s.winner.as_deref(), Some("a"));
        assert_eq!(s.reason, Some(Reason::Resign));
    }

    #[test]
    fn random_games_stay_consistent() {
        let mut rng = Rng::new(5);
        let mut finished = 0;
        for g in 0..20 {
            let mut s = Xiangqi::setup(&players(2), g);
            for _ in 0..400 {
                if s.phase == Phase::Over {
                    break;
                }
                let pid = s.order[s.turn].clone();
                let v = Xiangqi::private_view(&s, &pid);
                let legal = v.mine.unwrap().legal;
                assert!(!legal.is_empty());
                // Prefer captures so games end.
                let caps: Vec<_> = legal.iter().filter(|m| s.board.as_bytes()[m[1] as usize] != b'.').collect();
                let m = if !caps.is_empty() && rng.chance(0.7) { *caps[rng.below(caps.len())] } else { legal[rng.below(legal.len())] };
                let n = s.moves.len();
                act(&mut s, &pid, json!({"type": "move", "from": m[0], "to": m[1]}));
                assert_eq!(s.moves.len(), n + 1);
                // Both generals are always on the board.
                assert_eq!(s.board.matches('K').count(), 1);
                assert_eq!(s.board.matches('k').count(), 1);
                let other = s.order[s.turn].clone();
                let ov = Xiangqi::private_view(&s, &other).mine.unwrap();
                assert_eq!(ov.legal.is_empty(), s.phase == Phase::Over);
            }
            if s.phase == Phase::Over {
                finished += 1;
                assert!(s.winner.is_some());
                assert!(matches!(s.reason, Some(Reason::Checkmate) | Some(Reason::Stalemate)));
            }
        }
        assert!(finished > 0, "some random games end in mate");
    }

    #[test]
    fn views_and_spectators() {
        let s = fresh();
        let red: Value = serde_json::to_value(Xiangqi::private_view(&s, "a")).unwrap();
        assert_eq!(red["side"], "red");
        assert_eq!(red["my_turn"], true);
        assert_eq!(red["legal"].as_array().unwrap().len(), 44);
        let black: Value = serde_json::to_value(Xiangqi::private_view(&s, "b")).unwrap();
        assert_eq!(black["side"], "black");
        assert_eq!(black["my_turn"], false);
        assert_eq!(black["legal"].as_array().unwrap().len(), 0);
        let spect: Value = serde_json::to_value(Xiangqi::private_view(&s, "zz")).unwrap();
        assert_eq!(spect["spectator"], true);
        assert!(spect.get("legal").is_none());
        assert_eq!(spect["board"], START);
    }

    #[test]
    fn public_view_holds_only_the_table() {
        let mut s = fresh();
        mv(&mut s, "a", "b2", "e2");
        let v = serde_json::to_value(Xiangqi::public_view(&s)).unwrap();
        let obj = v.as_object().unwrap();
        for k in ["legal", "rng", "buzz", "me", "side"] {
            assert!(!obj.contains_key(k), "public view leaks {k}");
        }
        assert_eq!(v["turn"], "b");
        assert_eq!(v["red"], "a");
        assert_eq!(v["last"]["from"], at("b2"));
        assert_eq!(v["last"]["piece"], "C");
    }

    #[test]
    fn json_bridge_round_trip() {
        let st = json_setup::<Xiangqi>(r#"[{"pid":"a","name":"A","color":"blue"},{"pid":"b"}]"#, 9).unwrap();
        let st = json_action::<Xiangqi>(&st, "a", &format!(r#"{{"type":"move","from":{},"to":{}}}"#, at("h2"), at("e2"))).unwrap();
        assert!(json_action::<Xiangqi>(&st, "a", r#"{"type":"nonsense"}"#).is_err());
        let back: State = serde_json::from_str(&st).unwrap();
        assert_eq!(serde_json::to_string(&back).unwrap(), st);
        let pv: Value = serde_json::from_str(&json_public_view::<Xiangqi>(&st).unwrap()).unwrap();
        assert_eq!(pv["turn"], "b");
        assert_eq!(pv["moves"].as_array().unwrap().len(), 1);
        let me: Value = serde_json::from_str(&json_private_view::<Xiangqi>(&st, "b").unwrap()).unwrap();
        assert_eq!(me["my_turn"], true);
        assert!(me["legal"].as_array().unwrap().len() > 30);
    }

    // ---------------------------------------------------------------- bots

    /// Plays like the main screen: each tick, the first seat whose bot acts moves the
    /// game on. Returns the number of actions.
    fn tv_playout(s: &mut State, max: usize) -> usize {
        let pids = s.order.clone();
        let mut steps = 0;
        while steps < max {
            let json = serde_json::to_string(&*s).unwrap();
            let Some(next) = pids.iter().find_map(|p| couchlink_core::json_bot_step::<Xiangqi>(&json, p).unwrap()) else {
                break;
            };
            *s = serde_json::from_str(&next).unwrap();
            steps += 1;
        }
        steps
    }

    fn bot_move(s: &mut State) -> (String, String) {
        let pid = s.order[s.turn].clone();
        match Xiangqi::bot(s, &pid) {
            Some(Action::Move { from, to }) => (square_name(from), square_name(to)),
            other => panic!("expected a move, got {other:?}"),
        }
    }

    #[test]
    fn bots_play_whole_games() {
        for seed in 0..4 {
            let mut s = Xiangqi::setup(&players(2), seed);
            let steps = tv_playout(&mut s, 2000);
            // The playout stops early if a bot's action changed nothing.
            assert_eq!(s.phase, Phase::Over, "seed {seed} after {steps} steps");
            assert!(s.reason.is_some());
            let pids = s.order.clone();
            assert!(pids.iter().all(|p| Xiangqi::bot(&mut s, p).is_none()), "humans pick the rematch");
        }
        // The core's playout (no draw offers there) only ever sees legal moves.
        let mut s = Xiangqi::setup(&players(2), 9);
        let pids = s.order.clone();
        let steps = couchlink_core::bot_playout::<Xiangqi>(&mut s, &pids, 300);
        assert_eq!(steps, s.moves.len());
        assert!(steps == 300 || s.phase == Phase::Over);
    }

    #[test]
    fn bot_waits_for_its_turn() {
        let mut s = fresh();
        let json = serde_json::to_string(&s).unwrap();
        assert!(couchlink_core::json_bot_step::<Xiangqi>(&json, "b").unwrap().is_none());
        assert!(couchlink_core::json_bot_step::<Xiangqi>(&json, "zz").unwrap().is_none());
        assert!(matches!(Xiangqi::bot(&mut s, "a"), Some(Action::Move { .. })));
    }

    #[test]
    fn bot_declines_draws_unless_the_game_is_dead() {
        let mut s = fresh();
        act(&mut s, "a", json!({"type": "draw"}));
        assert!(matches!(Xiangqi::bot(&mut s, "b"), Some(Action::Decline)));
        // A long game with no capture in the last 60 moves: shuffle chariots.
        let mut s = fresh();
        for i in 0..160 {
            let (pid, from, to) = match i % 4 {
                0 => ("a", "a0", "a1"),
                1 => ("b", "a9", "a8"),
                2 => ("a", "a1", "a0"),
                _ => ("b", "a8", "a9"),
            };
            mv(&mut s, pid, from, to);
        }
        assert_eq!(s.moves.len(), 160);
        // Red to move; Black's bot offers while Red thinks, and only once.
        assert!(matches!(Xiangqi::bot(&mut s, "b"), Some(Action::Draw)));
        act(&mut s, "b", json!({"type": "draw"}));
        assert!(Xiangqi::bot(&mut s, "b").is_none());
        act(&mut s, "a", json!({"type": "decline"}));
        assert_eq!(s.bot_offer, Some(160));
        let json = serde_json::to_string(&s).unwrap();
        assert!(couchlink_core::json_bot_step::<Xiangqi>(&json, "b").unwrap().is_none(), "no second offer yet");
        // A bot accepts an offer in a dead game.
        act(&mut s, "b", json!({"type": "draw"}));
        assert!(matches!(Xiangqi::bot(&mut s, "a"), Some(Action::Draw)));
    }

    #[test]
    fn bot_takes_a_free_chariot() {
        let p = custom(&[("e0", 'K'), ("a4", 'R'), ("e9", 'k'), ("e8", 'a'), ("a7", 'r'), ("h7", 'p')], false);
        let mut s = state_with(&p);
        assert_eq!(bot_move(&mut s), ("a4".into(), "a7".into()));
    }

    #[test]
    fn bot_mates_in_one() {
        let p = custom(&[("e0", 'K'), ("e1", 'P'), ("g5", 'N'), ("f9", 'k'), ("a5", 'r'), ("h7", 'p')], true);
        let mut s = state_with(&p);
        assert_eq!(bot_move(&mut s), ("a5".into(), "a0".into()));
    }

    #[test]
    fn bot_avoids_a_mate_in_one() {
        // Ra0 mates unless Red does something about it; Nxh7 is bait.
        for seed in 0..8 {
            let p = custom(&[("e0", 'K'), ("e1", 'P'), ("g5", 'N'), ("f9", 'k'), ("a5", 'r'), ("h7", 'p')], false);
            let mut s = state_with(&p);
            s.rng = Rng::new(seed);
            let a = Xiangqi::bot(&mut s, "a").unwrap();
            Xiangqi::action(&mut s, "a", a);
            assert_eq!(s.moves.len(), 1);
            let mut pos = s.pos();
            for m in pos.legal() {
                let cap = pos.make(m);
                assert!(!(pos.in_check() && pos.legal().is_empty()), "seed {seed}: {:?} allows mate", s.moves[0]);
                pos.unmake(m, cap);
            }
        }
    }

}
