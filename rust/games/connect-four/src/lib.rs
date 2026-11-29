//! Connect 4. Two players drop discs into a 7×6 upright grid; a disc falls
//! to the lowest free cell of its column. Four of your discs in a row,
//! across, up or diagonally, wins. A full board without four is a draw.
//!
//! Before the first game the host (the first seat) picks who starts
//! (random, or either player) and can switch on **Pop Out**: on your turn
//! you may instead pull one of your own discs out of the bottom row, and
//! everything above it drops one cell. A pop that makes four for both
//! players wins for the player who popped; one that makes four only for the
//! opponent loses. In Pop Out a full board is no draw while the player to
//! move can pop; the game is drawn when they cannot, when a position comes
//! up for the third time, or after [`POP_MOVE_LIMIT`] moves.
//!
//! Nothing is hidden: the main screen and the phones see the same board. Phones also
//! get the moves they may make (where each drop lands, which pops are open).

use std::collections::BTreeMap;

use couchlink_core::{export_game, Game, Player, Rng};
use serde::{Deserialize, Serialize};

pub mod engine;

use engine::{Level, Mv, Pos};

pub const COLS: usize = 7;
pub const ROWS: usize = 6;
pub const CELLS: usize = COLS * ROWS;
pub const EMPTY: i8 = -1;
/// A Pop Out game is drawn after this many moves.
pub const POP_MOVE_LIMIT: u32 = 200;

/// Cell index: row 0 is the top row, as on screen.
pub const fn idx(r: usize, c: usize) -> usize {
    r * COLS + c
}

// ------------------------------------------------------------------ board

/// The row a disc dropped into column `c` lands on, if the column has room.
pub fn landing(board: &[i8], c: usize) -> Option<usize> {
    (0..ROWS).rev().find(|&r| board[idx(r, c)] == EMPTY)
}

/// Pulls the bottom disc of column `c` out; the rest of the column drops.
fn pop_column(board: &mut [i8], c: usize) {
    for r in (1..ROWS).rev() {
        board[idx(r, c)] = board[idx(r - 1, c)];
    }
    board[idx(0, c)] = EMPTY;
}

/// Every cell that is part of a line of four (or more) of `seat`'s discs.
pub fn fours(board: &[i8], seat: i8) -> Vec<u8> {
    let mut hit = [false; CELLS];
    let dirs: [(i32, i32); 4] = [(0, 1), (1, 0), (1, 1), (1, -1)];
    for r in 0..ROWS as i32 {
        for c in 0..COLS as i32 {
            for (dr, dc) in dirs {
                let cells: Vec<(i32, i32)> = (0..4).map(|k| (r + dr * k, c + dc * k)).collect();
                let inside = cells.iter().all(|&(r, c)| (0..ROWS as i32).contains(&r) && (0..COLS as i32).contains(&c));
                if inside && cells.iter().all(|&(r, c)| board[idx(r as usize, c as usize)] == seat) {
                    for (r, c) in cells {
                        hit[idx(r as usize, c as usize)] = true;
                    }
                }
            }
        }
    }
    (0..CELLS).filter(|&i| hit[i]).map(|i| i as u8).collect()
}

/// The bitboard position with `seat` to move.
pub fn to_pos(board: &[i8], seat: i8, pop: bool) -> Pos {
    let (mut cur, mut mask) = (0, 0);
    for r in 0..ROWS {
        for c in 0..COLS {
            let v = board[idx(r, c)];
            if v != EMPTY {
                let b = engine::bit(c, ROWS - 1 - r);
                mask |= b;
                if v == seat {
                    cur |= b;
                }
            }
        }
    }
    Pos { cur, mask, pop }
}

/// The bot level of a seat. It follows the pid, so a seat keeps its level
/// for the whole table, and a player who leaves is replaced by a bot of a
/// fixed strength: about half the bots play Easy, half Normal.
pub fn level(pid: &str) -> Level {
    // FNV-1a
    let mut h: u32 = 0x811C_9DC5;
    for b in pid.bytes() {
        h ^= b as u32;
        h = h.wrapping_mul(0x0100_0193);
    }
    if (h >> 7) & 1 == 0 { Level::Easy } else { Level::Normal }
}

// ------------------------------------------------------------------ state

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum Phase {
    Setup,
    Play,
    Over,
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum Kind {
    Drop,
    Pop,
}

/// Why a game ended.
#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum End {
    /// Four in a row.
    Four,
    /// The board is full (or, in Pop Out, full with no pop to make).
    Full,
    /// Pop Out: the same position for the third time.
    Repeat,
    /// Pop Out: the move limit.
    Limit,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct Settings {
    /// "random", or the pid of the player who starts the first game.
    pub starter: String,
    pub pop_out: bool,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct Last {
    pub seq: u32,
    pub by: String,
    pub seat: u8,
    pub kind: Kind,
    pub col: u8,
    /// Where a dropped disc landed; for a pop the bottom row.
    pub row: u8,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct State {
    pub phase: Phase,
    /// The two seats; seat 0 is the host who picks the options.
    pub order: Vec<String>,
    pub settings: Settings,
    /// 42 cells row by row from the top: -1 empty, else the seat (0 or 1).
    pub board: Vec<i8>,
    pub turn: usize,
    /// The seat that moved first this game.
    pub first: usize,
    pub moves: u32,
    pub last: Option<Last>,
    /// Bumped on every move and every new game, for the renderers.
    pub seq: u32,
    pub winner: Option<String>,
    /// The winning cells.
    pub line: Vec<u8>,
    pub end: Option<End>,
    /// Games won by each pid at this table, and drawn games.
    pub wins: BTreeMap<String, u32>,
    pub draws: u32,
    pub round: u32,
    /// Pop Out: the positions so far, for the repetition draw.
    pub history: Vec<String>,
    pub rng: Rng,
}

impl State {
    fn seat(&self, pid: &str) -> Option<usize> {
        self.order.iter().position(|p| p == pid)
    }

    fn host(&self) -> &str {
        self.order.first().map(|s| s.as_str()).unwrap_or("")
    }

    pub fn pos(&self) -> Pos {
        to_pos(&self.board, self.turn as i8, self.settings.pop_out)
    }

    fn key(&self) -> String {
        let mut k: String = self.board.iter().map(|&v| match v { 0 => 'x', 1 => 'o', _ => '.' }).collect();
        k.push(if self.turn == 0 { 'a' } else { 'b' });
        k
    }

    /// A fresh board with `first` to move.
    fn new_game(&mut self, first: usize) {
        self.phase = Phase::Play;
        self.board = vec![EMPTY; CELLS];
        self.first = first;
        self.turn = first;
        self.moves = 0;
        self.last = None;
        self.winner = None;
        self.line.clear();
        self.end = None;
        self.history.clear();
        if self.settings.pop_out {
            self.history.push(self.key());
        }
        self.seq += 1;
    }

    fn finish(&mut self, winner: Option<usize>, end: End) {
        self.phase = Phase::Over;
        self.end = Some(end);
        match winner {
            Some(w) => {
                let pid = self.order[w].clone();
                *self.wins.entry(pid.clone()).or_default() += 1;
                self.line = fours(&self.board, w as i8);
                self.winner = Some(pid);
            }
            None => self.draws += 1,
        }
    }

    fn can_pop(&self, seat: usize, c: usize) -> bool {
        self.settings.pop_out && c < COLS && self.board[idx(ROWS - 1, c)] == seat as i8
    }

    /// Plays a legal move for the seat to move.
    fn play(&mut self, kind: Kind, c: usize) {
        let me = self.turn;
        let row = match kind {
            Kind::Drop => {
                let r = landing(&self.board, c).expect("legal drop");
                self.board[idx(r, c)] = me as i8;
                r
            }
            Kind::Pop => {
                pop_column(&mut self.board, c);
                ROWS - 1
            }
        };
        self.moves += 1;
        self.seq += 1;
        self.last = Some(Last { seq: self.seq, by: self.order[me].clone(), seat: me as u8, kind, col: c as u8, row: row as u8 });
        let other = 1 - me;
        let mine = !fours(&self.board, me as i8).is_empty();
        let theirs = !fours(&self.board, other as i8).is_empty();
        if mine {
            return self.finish(Some(me), End::Four);
        }
        if theirs {
            return self.finish(Some(other), End::Four);
        }
        self.turn = other;
        let full = self.board.iter().all(|&v| v != EMPTY);
        if !self.settings.pop_out {
            if full {
                self.finish(None, End::Full);
            }
            return;
        }
        if full && !(0..COLS).any(|c| self.can_pop(other, c)) {
            return self.finish(None, End::Full);
        }
        let key = self.key();
        let seen = self.history.iter().filter(|k| **k == key).count();
        self.history.push(key);
        if seen >= 2 {
            return self.finish(None, End::Repeat);
        }
        if self.moves >= POP_MOVE_LIMIT {
            self.finish(None, End::Limit);
        }
    }
}

#[derive(Clone, Debug, Deserialize)]
#[serde(tag = "type", rename_all = "lowercase")]
pub enum Action {
    /// Host, before the game: change the options.
    Config { starter: Option<String>, pop_out: Option<bool> },
    /// Host, before the game: start playing.
    Start,
    /// Player to move: drop a disc into column `col` (0..=6, left to right).
    Drop { col: i64 },
    /// Player to move, Pop Out only: pull your disc out of the bottom of `col`.
    Pop { col: i64 },
    /// Anyone, after a game: another game, the other player starts.
    Rematch,
    /// Host, after a game: back to the options.
    Settings,
}

pub struct ConnectFour;

impl Game for ConnectFour {
    type State = State;
    type Action = Action;
    type Public = Public;
    type Private = Private;

    fn setup(players: &[Player], seed: u64) -> State {
        let order: Vec<String> = players.iter().take(2).map(|p| p.pid.clone()).collect();
        let wins = order.iter().map(|p| (p.clone(), 0)).collect();
        State {
            phase: Phase::Setup,
            order,
            settings: Settings { starter: "random".into(), pop_out: false },
            board: vec![EMPTY; CELLS],
            turn: 0,
            first: 0,
            moves: 0,
            last: None,
            seq: 0,
            winner: None,
            line: vec![],
            end: None,
            wins,
            draws: 0,
            round: 1,
            history: vec![],
            rng: Rng::new(seed),
        }
    }

    fn action(s: &mut State, pid: &str, a: Action) {
        let Some(seat) = s.seat(pid) else { return };
        if s.order.len() < 2 {
            return;
        }
        let host = s.host() == pid;
        match (s.phase, a) {
            (Phase::Setup, Action::Config { starter, pop_out }) if host => {
                if let Some(st) = starter {
                    if st != "random" && s.seat(&st).is_none() {
                        return;
                    }
                    s.settings.starter = st;
                }
                if let Some(p) = pop_out {
                    s.settings.pop_out = p;
                }
                s.seq += 1;
            }
            (Phase::Setup, Action::Start) if host => {
                let first = match s.seat(&s.settings.starter) {
                    Some(i) => i,
                    None => s.rng.below(2),
                };
                s.new_game(first);
            }
            (Phase::Play, Action::Drop { col }) if seat == s.turn => {
                if !(0..COLS as i64).contains(&col) || landing(&s.board, col as usize).is_none() {
                    return;
                }
                s.play(Kind::Drop, col as usize);
            }
            (Phase::Play, Action::Pop { col }) if seat == s.turn => {
                if !(0..COLS as i64).contains(&col) || !s.can_pop(seat, col as usize) {
                    return;
                }
                s.play(Kind::Pop, col as usize);
            }
            (Phase::Over, Action::Rematch) => {
                s.round += 1;
                let next = 1 - s.first;
                s.new_game(next);
            }
            (Phase::Over, Action::Settings) if host => {
                s.round += 1;
                s.phase = Phase::Setup;
                s.board = vec![EMPTY; CELLS];
                s.last = None;
                s.winner = None;
                s.line.clear();
                s.end = None;
                s.moves = 0;
                s.seq += 1;
            }
            _ => {}
        }
    }

    const BOTS: bool = true;

    /// A bot host starts with the options as they are. On its turn it
    /// searches for a move at its seat's level. After the game the people
    /// pick what comes next.
    fn bot(s: &mut State, pid: &str) -> Option<Action> {
        let seat = s.seat(pid)?;
        if s.order.len() < 2 {
            return None;
        }
        match s.phase {
            Phase::Setup if seat == 0 => Some(Action::Start),
            Phase::Play if seat == s.turn => {
                let pos = s.pos();
                match engine::choose(&pos, level(pid), &mut s.rng)? {
                    Mv::Drop(c) => Some(Action::Drop { col: c as i64 }),
                    Mv::Pop(c) => Some(Action::Pop { col: c as i64 }),
                }
            }
            _ => None,
        }
    }

    fn public_view(s: &State) -> Public {
        let playing = s.phase == Phase::Play;
        Public {
            phase: s.phase,
            order: s.order.clone(),
            host: s.host().to_string(),
            settings: s.settings.clone(),
            board: s.board.clone(),
            turn: playing.then(|| s.order[s.turn].clone()),
            first: (s.phase != Phase::Setup).then(|| s.order[s.first].clone()),
            moves: s.moves,
            last: s.last.clone(),
            seq: s.seq,
            winner: s.winner.clone(),
            line: s.line.clone(),
            end: s.end,
            wins: s.wins.clone(),
            draws: s.draws,
            round: s.round,
            levels: s.order.iter().map(|p| (p.clone(), level(p).name().to_string())).collect(),
        }
    }

    fn private_view(s: &State, pid: &str) -> Private {
        let public = Self::public_view(s);
        let Some(seat) = s.seat(pid) else {
            return Private { public, spectator: true, mine: None };
        };
        let my_turn = s.phase == Phase::Play && seat == s.turn;
        let drops = if my_turn {
            (0..COLS).filter_map(|c| landing(&s.board, c).map(|r| DropTo { col: c as u8, row: r as u8 })).collect()
        } else {
            vec![]
        };
        let pops = if my_turn { (0..COLS).filter(|&c| s.can_pop(seat, c)).map(|c| c as u8).collect() } else { vec![] };
        Private {
            public,
            spectator: false,
            mine: Some(Mine { me: pid.into(), seat: seat as u8, is_host: seat == 0, my_turn, drops, pops }),
        }
    }
}

// ------------------------------------------------------------------ views

#[derive(Clone, Debug, Serialize)]
pub struct Public {
    pub phase: Phase,
    pub order: Vec<String>,
    pub host: String,
    pub settings: Settings,
    pub board: Vec<i8>,
    pub turn: Option<String>,
    pub first: Option<String>,
    pub moves: u32,
    pub last: Option<Last>,
    pub seq: u32,
    pub winner: Option<String>,
    pub line: Vec<u8>,
    pub end: Option<End>,
    pub wins: BTreeMap<String, u32>,
    pub draws: u32,
    pub round: u32,
    /// The level each seat plays at when a bot holds it.
    pub levels: BTreeMap<String, String>,
}

#[derive(Clone, Debug, Serialize)]
pub struct DropTo {
    pub col: u8,
    pub row: u8,
}

#[derive(Clone, Debug, Serialize)]
pub struct Mine {
    pub me: String,
    pub seat: u8,
    pub is_host: bool,
    pub my_turn: bool,
    /// On your turn: the open columns and the row a disc would land on.
    pub drops: Vec<DropTo>,
    /// On your turn in Pop Out: columns whose bottom disc is yours.
    pub pops: Vec<u8>,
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

export_game!(ConnectFour);

#[cfg(test)]
mod tests;
