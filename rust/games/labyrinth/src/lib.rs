//! Labyrinth: a shifting-maze treasure hunt for 2 to 4 players.
//!
//! The board is 7 x 7 corridor tiles (straight, corner and T-junction). The
//! 16 tiles where an odd row meets an odd column (counting from 1, i.e. even
//! indices 0, 2, 4, 6 here) are fixed; rows and columns 2, 4 and 6 slide. One spare
//! tile is left over. On your turn you rotate the spare and push it into one
//! of the 12 entry points (never straight back where the previous push came
//! out), which shifts that row or column by one and pushes the tile at the
//! far end out: it becomes the new spare, and any token on it wraps round to
//! the tile just pushed in. Then you walk your token any distance along
//! connected corridors, or stay.
//!
//! Every player has a secret stack of treasure cards (24 treasures dealt
//! out evenly) and hunts them one at a time: end your walk on your current
//! treasure to reveal it and take the next card. With every treasure found,
//! walk back to your start corner to win.
//!
//! Hidden information: each stack, and so each player's current target,
//! lives only in that player's private view. Found treasures are revealed.

use std::collections::{BTreeMap, VecDeque};

use couchlink_core::{export_game, Game, Player, Rng};
use serde::{Deserialize, Serialize};

pub const N: usize = 7;
pub const CELLS: usize = N * N;
pub const TREASURES: u8 = 24;
/// The sliding rows and columns (0-based).
pub const LINES: [u8; 3] = [1, 3, 5];
const LOG_LEN: usize = 8;

/// Corridor openings, one bit per side.
pub const NB: u8 = 1;
pub const EB: u8 = 2;
pub const SB: u8 = 4;
pub const WB: u8 = 8;

/// Turns the openings `k` quarter turns clockwise.
pub fn rotate(open: u8, k: u8) -> u8 {
    let k = k % 4;
    ((open << k) | (open >> ((4 - k) % 4))) & 15
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct Tile {
    /// Openings: N = 1, E = 2, S = 4, W = 8.
    pub open: u8,
    /// The treasure printed on this tile.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub t: Option<u8>,
    /// Glued to the board (never slides).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub fixed: bool,
}

impl Tile {
    fn new(open: u8, t: Option<u8>, fixed: bool) -> Self {
        Tile { open, t, fixed }
    }
    pub fn rotated(self, k: u8) -> Tile {
        Tile { open: rotate(self.open, k), ..self }
    }
}

/// The side of the board a tile is pushed in from.
#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq, PartialOrd, Ord)]
#[serde(rename_all = "lowercase")]
pub enum Side {
    N,
    E,
    S,
    W,
}

impl Side {
    pub const ALL: [Side; 4] = [Side::N, Side::E, Side::S, Side::W];
    pub fn opposite(self) -> Side {
        match self {
            Side::N => Side::S,
            Side::S => Side::N,
            Side::E => Side::W,
            Side::W => Side::E,
        }
    }
}

/// The cells of a sliding line, from the entry point to the far end.
pub fn line_cells(side: Side, line: u8) -> [usize; N] {
    let l = line as usize;
    let mut out = [0; N];
    for (i, slot) in out.iter_mut().enumerate() {
        *slot = match side {
            Side::N => i * N + l,
            Side::S => (N - 1 - i) * N + l,
            Side::W => l * N + i,
            Side::E => l * N + (N - 1 - i),
        };
    }
    out
}

/// Pushes `tile` in, shifting the line; returns the tile pushed out.
pub fn shift(board: &mut [Tile], tile: Tile, side: Side, line: u8) -> Tile {
    let cells = line_cells(side, line);
    let out = board[cells[N - 1]];
    for i in (1..N).rev() {
        board[cells[i]] = board[cells[i - 1]];
    }
    board[cells[0]] = tile;
    out
}

/// Where a token on `pos` ends up after that push.
pub fn shifted_pos(pos: usize, side: Side, line: u8) -> usize {
    let cells = line_cells(side, line);
    match cells.iter().position(|&c| c == pos) {
        Some(i) if i == N - 1 => cells[0],
        Some(i) => cells[i + 1],
        None => pos,
    }
}

/// Neighbouring cells reachable in one step from `cell`.
fn steps(board: &[Tile], cell: usize) -> impl Iterator<Item = usize> + '_ {
    let (r, c) = (cell / N, cell % N);
    let open = board[cell].open;
    let cand = [
        (NB, SB, r > 0, cell.wrapping_sub(N)),
        (EB, WB, c + 1 < N, cell + 1),
        (SB, NB, r + 1 < N, cell + N),
        (WB, EB, c > 0, cell.wrapping_sub(1)),
    ];
    cand.into_iter()
        .filter(move |&(mine, theirs, ok, next)| ok && open & mine != 0 && board[next].open & theirs != 0)
        .map(|x| x.3)
}

/// Distance (in steps) from `from` to every reachable cell, or None.
pub fn distances(board: &[Tile], from: usize) -> [Option<u8>; CELLS] {
    let mut d = [None; CELLS];
    d[from] = Some(0);
    let mut q = VecDeque::from([from]);
    while let Some(x) = q.pop_front() {
        let dx = d[x].unwrap();
        for y in steps(board, x) {
            if d[y].is_none() {
                d[y] = Some(dx + 1);
                q.push_back(y);
            }
        }
    }
    d
}

pub fn reachable(board: &[Tile], from: usize) -> Vec<u8> {
    distances(board, from).iter().enumerate().filter(|(_, d)| d.is_some()).map(|(i, _)| i as u8).collect()
}

/// A shortest walk from `from` to `to` (both included), if there is one.
pub fn path(board: &[Tile], from: usize, to: usize) -> Option<Vec<u8>> {
    let mut prev = [usize::MAX; CELLS];
    prev[from] = from;
    let mut q = VecDeque::from([from]);
    while let Some(x) = q.pop_front() {
        if x == to {
            break;
        }
        for y in steps(board, x) {
            if prev[y] == usize::MAX {
                prev[y] = x;
                q.push_back(y);
            }
        }
    }
    if prev[to] == usize::MAX {
        return None;
    }
    let mut p = vec![to as u8];
    let mut x = to;
    while x != from {
        x = prev[x];
        p.push(x as u8);
    }
    p.reverse();
    Some(p)
}

const fn cell(r: usize, c: usize) -> usize {
    r * N + c
}

/// The four start corners, clockwise from the top left.
pub const CORNERS: [usize; 4] = [cell(0, 0), cell(0, 6), cell(6, 6), cell(6, 0)];

/// Start corners used by 2, 3 and 4 players (2 players sit opposite).
pub fn slots(n: usize) -> &'static [u8] {
    match n {
        0..=2 => &[0, 2],
        3 => &[0, 1, 2],
        _ => &[0, 1, 2, 3],
    }
}

/// A fresh board and spare tile.
pub fn new_board(rng: &mut Rng) -> (Vec<Tile>, Tile) {
    let mut ids: Vec<u8> = (0..TREASURES).collect();
    rng.shuffle(&mut ids);
    let mut ids = ids.into_iter();
    let mut board = vec![Tile::new(0, None, true); CELLS];
    // Fixed tiles: corners turn inwards; the other twelve are T-junctions
    // that each hold a treasure.
    let fixed: [(usize, usize, u8); 16] = [
        (0, 0, EB | SB), (0, 6, SB | WB), (6, 6, NB | WB), (6, 0, NB | EB),
        (0, 2, EB | SB | WB), (0, 4, EB | SB | WB),
        (6, 2, NB | EB | WB), (6, 4, NB | EB | WB),
        (2, 0, NB | EB | SB), (4, 0, NB | EB | SB),
        (2, 6, NB | SB | WB), (4, 6, NB | SB | WB),
        (2, 2, NB | EB | SB), (2, 4, EB | SB | WB),
        (4, 2, NB | EB | WB), (4, 4, NB | SB | WB),
    ];
    for (k, &(r, c, open)) in fixed.iter().enumerate() {
        let t = if k < 4 { None } else { ids.next() };
        board[cell(r, c)] = Tile::new(open, t, true);
    }
    // 34 loose tiles: 12 straights, 16 corners (6 with treasures) and
    // 6 T-junctions (all with treasures), in random spots and turns.
    let mut loose: Vec<Tile> = Vec::new();
    for _ in 0..12 {
        loose.push(Tile::new(NB | SB, None, false));
    }
    for k in 0..16 {
        loose.push(Tile::new(NB | EB, if k < 6 { ids.next() } else { None }, false));
    }
    for _ in 0..6 {
        loose.push(Tile::new(NB | EB | SB, ids.next(), false));
    }
    rng.shuffle(&mut loose);
    let mut loose = loose.into_iter().map(|t| {
        let k = rng.below(4) as u8;
        t.rotated(k)
    });
    for (i, slot) in board.iter_mut().enumerate() {
        let (r, c) = (i / N, i % N);
        if r % 2 == 1 || c % 2 == 1 {
            *slot = loose.next().unwrap();
        }
    }
    let spare = loose.next().unwrap();
    (board, spare)
}

// ------------------------------------------------------------------ state

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum Phase {
    Push,
    Move,
    Over,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct Seat {
    /// Start corner 0..4 (clockwise from the top left).
    pub slot: u8,
    pub home: u8,
    pub pos: u8,
    /// The secret treasure cards, in the order they are hunted.
    pub stack: Vec<u8>,
    /// How many of the stack are found.
    pub found: usize,
}

impl Seat {
    pub fn target(&self) -> Option<u8> {
        self.stack.get(self.found).copied()
    }
    pub fn going_home(&self) -> bool {
        self.found >= self.stack.len()
    }
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct Entry {
    pub side: Side,
    pub line: u8,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(tag = "type", rename_all = "lowercase")]
pub enum Event {
    Push {
        seq: u32,
        by: String,
        side: Side,
        line: u8,
        /// The tile pushed in (as turned) and the one pushed out.
        tile: Tile,
        out: Tile,
        /// Tokens that rode the pushed-out tile round to the other end.
        wrapped: Vec<String>,
    },
    Move {
        seq: u32,
        by: String,
        /// The walk, from start to finish (one cell when staying put).
        path: Vec<u8>,
        /// A treasure revealed at the end of the walk.
        found: Option<u8>,
        /// Treasures this player has found so far.
        count: usize,
        /// That was the last treasure: now back to the start corner.
        last: bool,
        /// Back home with every treasure: the game is won.
        won: bool,
    },
}

impl Event {
    pub fn seq(&self) -> u32 {
        match self {
            Event::Push { seq, .. } | Event::Move { seq, .. } => *seq,
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct State {
    pub phase: Phase,
    pub order: Vec<String>,
    pub turn: usize,
    pub board: Vec<Tile>,
    pub spare: Tile,
    /// The previous push, which may not be undone straight away.
    pub last_push: Option<Entry>,
    pub seats: BTreeMap<String, Seat>,
    pub log: Vec<Event>,
    pub seq: u32,
    pub winner: Option<String>,
    /// Completed turns.
    pub turns: u32,
    pub round: u32,
    pub game: u32,
    pub rng: Rng,
}

impl State {
    fn current(&self) -> &str {
        &self.order[self.turn]
    }

    pub fn forbidden(&self) -> Option<Entry> {
        self.last_push.map(|e| Entry { side: e.side.opposite(), line: e.line })
    }

    pub fn legal_entries(&self) -> Vec<Entry> {
        let no = self.forbidden();
        let mut v = Vec::new();
        for side in Side::ALL {
            for line in LINES {
                let e = Entry { side, line };
                if Some(e) != no {
                    v.push(e);
                }
            }
        }
        v
    }

    fn push_log(&mut self, e: Event) {
        self.log.push(e);
        if self.log.len() > LOG_LEN {
            self.log.remove(0);
        }
    }

    fn deal(order: &[String], rng: &mut Rng) -> (Vec<Tile>, Tile, BTreeMap<String, Seat>) {
        let (board, spare) = new_board(rng);
        let mut deck: Vec<u8> = (0..TREASURES).collect();
        rng.shuffle(&mut deck);
        let n = order.len().clamp(1, 4);
        let each = TREASURES as usize / n.max(2);
        let sl = slots(order.len());
        let seats = order
            .iter()
            .enumerate()
            .map(|(i, p)| {
                let slot = sl[i % sl.len()];
                let home = CORNERS[slot as usize] as u8;
                let stack = deck.iter().skip(i * each).take(each).copied().collect();
                (p.clone(), Seat { slot, home, pos: home, stack, found: 0 })
            })
            .collect();
        (board, spare, seats)
    }
}

/// Where a seat's current goal is on `board`: its treasure, or its start
/// corner once every treasure is found. None while the treasure is on the spare.
pub fn goal_cell(board: &[Tile], seat: &Seat) -> Option<usize> {
    match seat.target() {
        Some(t) => board.iter().position(|x| x.t == Some(t)),
        None => Some(seat.home as usize),
    }
}

fn manhattan(a: usize, b: usize) -> u32 {
    ((a / N).abs_diff(b / N) + (a % N).abs_diff(b % N)) as u32
}

// ---------------------------------------------------------------- actions

#[derive(Clone, Debug, Deserialize)]
#[serde(tag = "type", rename_all = "lowercase")]
pub enum Action {
    /// Turn the spare `rot` quarter turns clockwise and push it in.
    Push {
        side: Side,
        line: u8,
        #[serde(default)]
        rot: u8,
    },
    /// Walk to `cell` (your own cell to stay).
    Move { cell: u8 },
    Rematch,
}

pub struct Labyrinth;

impl Labyrinth {
    fn do_push(state: &mut State, pid: &str, side: Side, line: u8, rot: u8) {
        let e = Entry { side, line };
        if !state.legal_entries().contains(&e) {
            return;
        }
        let tile = state.spare.rotated(rot);
        let out = shift(&mut state.board, tile, side, line);
        let far = line_cells(side, line)[N - 1];
        let mut wrapped = Vec::new();
        for p in state.order.clone() {
            let s = state.seats.get_mut(&p).unwrap();
            if s.pos as usize == far {
                wrapped.push(p.clone());
            }
            s.pos = shifted_pos(s.pos as usize, side, line) as u8;
        }
        state.spare = out;
        state.last_push = Some(e);
        state.phase = Phase::Move;
        state.seq += 1;
        let seq = state.seq;
        state.push_log(Event::Push { seq, by: pid.into(), side, line, tile, out, wrapped });
    }

    fn do_move(state: &mut State, pid: &str, to: usize) {
        let seat = &state.seats[pid];
        let Some(walk) = path(&state.board, seat.pos as usize, to) else { return };
        let seat = state.seats.get_mut(pid).unwrap();
        seat.pos = to as u8;
        let mut found = None;
        let mut won = false;
        if let Some(t) = seat.target() {
            if state.board[to].t == Some(t) {
                seat.found += 1;
                found = Some(t);
            }
        } else if to == seat.home as usize {
            won = true;
        }
        let count = seat.found;
        let last = found.is_some() && seat.going_home();
        state.seq += 1;
        let seq = state.seq;
        state.push_log(Event::Move { seq, by: pid.into(), path: walk, found, count, last, won });
        state.turns += 1;
        if won {
            state.phase = Phase::Over;
            state.winner = Some(pid.into());
        } else {
            state.phase = Phase::Push;
            state.turn = (state.turn + 1) % state.order.len();
            if state.turn == 0 {
                state.round += 1;
            }
        }
    }

    /// The bot's push: every rotation at every entry point, scored by how
    /// close the reachable squares come to its goal (reaching it beats all),
    /// a little mobility, and not opening the way home for an opponent who
    /// has found everything.
    fn bot_push(state: &mut State, pid: &str) -> Option<Action> {
        let me = state.seats.get(pid)?.clone();
        let mut rots: Vec<u8> = Vec::new();
        for k in 0..4u8 {
            if !rots.iter().any(|&r| rotate(state.spare.open, r) == rotate(state.spare.open, k)) {
                rots.push(k);
            }
        }
        let rivals: Vec<Seat> = state.order.iter().filter(|p| *p != pid).map(|p| state.seats[p].clone()).filter(|s| s.going_home()).collect();
        let mut best: Vec<(Side, u8, u8)> = Vec::new();
        let mut best_score = i64::MIN;
        let mut board = state.board.clone();
        for e in state.legal_entries() {
            for &k in &rots {
                board.copy_from_slice(&state.board);
                shift(&mut board, state.spare.rotated(k), e.side, e.line);
                let pos = shifted_pos(me.pos as usize, e.side, e.line);
                let d = distances(&board, pos);
                let reach = d.iter().filter(|x| x.is_some()).count() as i64;
                let mut score = match goal_cell(&board, &me) {
                    Some(g) if d[g].is_some() => 100_000,
                    Some(g) => {
                        let near = (0..CELLS).filter(|&i| d[i].is_some()).map(|i| manhattan(i, g)).min().unwrap_or(14);
                        -(near as i64) * 1_000
                    }
                    None => -8_000,
                };
                score += reach * 10;
                for r in &rivals {
                    let rp = shifted_pos(r.pos as usize, e.side, e.line);
                    if distances(&board, rp)[r.home as usize].is_some() {
                        score -= 20_000;
                    }
                }
                if score > best_score {
                    best_score = score;
                    best.clear();
                }
                if score == best_score {
                    best.push((e.side, e.line, k));
                }
            }
        }
        let &(side, line, rot) = state.rng.pick(&best)?;
        Some(Action::Push { side, line, rot })
    }

    /// The bot's walk: onto its goal when it can, else the reachable square
    /// nearest to it (the middle of the board while the goal is on the spare).
    fn bot_move(state: &mut State, pid: &str) -> Option<Action> {
        let me = state.seats.get(pid)?;
        let d = distances(&state.board, me.pos as usize);
        let goal = goal_cell(&state.board, me).unwrap_or(cell(3, 3));
        let mut best = Vec::new();
        let mut best_score = u32::MAX;
        for i in 0..CELLS {
            let Some(steps) = d[i] else { continue };
            // Nearest to the goal first; fewer steps break ties.
            let score = manhattan(i, goal) * 100 + steps as u32;
            if score < best_score {
                best_score = score;
                best.clear();
            }
            if score == best_score {
                best.push(i as u8);
            }
        }
        let &cell = state.rng.pick(&best)?;
        Some(Action::Move { cell })
    }
}

impl Game for Labyrinth {
    type State = State;
    type Action = Action;
    type Public = Public;
    type Private = Private;

    fn setup(players: &[Player], seed: u64) -> State {
        let mut rng = Rng::new(seed);
        let order: Vec<String> = players.iter().take(4).map(|p| p.pid.clone()).collect();
        let (board, spare, seats) = State::deal(&order, &mut rng);
        State {
            phase: Phase::Push,
            order,
            turn: 0,
            board,
            spare,
            last_push: None,
            seats,
            log: vec![],
            seq: 0,
            winner: None,
            turns: 0,
            round: 1,
            game: 1,
            rng,
        }
    }

    fn action(state: &mut State, pid: &str, a: Action) {
        if !state.seats.contains_key(pid) || state.order.is_empty() {
            return;
        }
        match (state.phase, a) {
            (Phase::Push, Action::Push { side, line, rot }) if state.current() == pid => {
                Self::do_push(state, pid, side, line, rot)
            }
            (Phase::Move, Action::Move { cell }) if state.current() == pid && (cell as usize) < CELLS => {
                Self::do_move(state, pid, cell as usize)
            }
            (Phase::Over, Action::Rematch) => {
                // The next player round the table starts the new game.
                state.order.rotate_left(1);
                let (board, spare, seats) = State::deal(&state.order, &mut state.rng);
                state.board = board;
                state.spare = spare;
                state.seats = seats;
                state.phase = Phase::Push;
                state.turn = 0;
                state.last_push = None;
                state.log.clear();
                state.winner = None;
                state.turns = 0;
                state.round = 1;
                state.game += 1;
            }
            _ => {}
        }
    }

    const BOTS: bool = true;

    fn bot(state: &mut State, pid: &str) -> Option<Action> {
        if !state.seats.contains_key(pid) || state.order.get(state.turn).map(String::as_str) != Some(pid) {
            return None;
        }
        match state.phase {
            Phase::Push => Self::bot_push(state, pid),
            Phase::Move => Self::bot_move(state, pid),
            Phase::Over => None,
        }
    }

    fn public_view(state: &State) -> Public {
        let seats = state
            .seats
            .iter()
            .map(|(p, s)| {
                (p.clone(), PublicSeat {
                    slot: s.slot,
                    home: s.home,
                    pos: s.pos,
                    found: s.stack[..s.found].to_vec(),
                    total: s.stack.len(),
                    going_home: s.going_home(),
                })
            })
            .collect();
        Public {
            phase: state.phase,
            order: state.order.clone(),
            turn: state.order.get(state.turn).cloned().unwrap_or_default(),
            board: state.board.clone(),
            spare: state.spare,
            forbidden: state.forbidden(),
            seats,
            log: state.log.clone(),
            seq: state.seq,
            winner: state.winner.clone(),
            turns: state.turns,
            round: state.round,
            game: state.game,
        }
    }

    fn private_view(state: &State, pid: &str) -> Private {
        let public = Self::public_view(state);
        let Some(seat) = state.seats.get(pid) else {
            return Private { public, spectator: true, mine: None };
        };
        let my_turn = state.current() == pid;
        let mut previews = Vec::new();
        if my_turn && state.phase == Phase::Push {
            let mut board = state.board.clone();
            for e in state.legal_entries() {
                for rot in 0..4u8 {
                    board.copy_from_slice(&state.board);
                    shift(&mut board, state.spare.rotated(rot), e.side, e.line);
                    let at = shifted_pos(seat.pos as usize, e.side, e.line);
                    previews.push(Preview { side: e.side, line: e.line, rot, at: at as u8, reach: reachable(&board, at) });
                }
            }
        }
        let reach = if my_turn && state.phase == Phase::Move { reachable(&state.board, seat.pos as usize) } else { vec![] };
        Private {
            public,
            spectator: false,
            mine: Some(Mine {
                me: pid.into(),
                target: seat.target(),
                left: seat.stack.len() - seat.found,
                previews,
                reach,
            }),
        }
    }
}

// ------------------------------------------------------------------ views

#[derive(Clone, Debug, Serialize)]
pub struct PublicSeat {
    pub slot: u8,
    pub home: u8,
    pub pos: u8,
    /// Treasures found so far (revealed, in the order found).
    pub found: Vec<u8>,
    /// Treasure cards dealt to this player.
    pub total: usize,
    pub going_home: bool,
}

#[derive(Clone, Debug, Serialize)]
pub struct Public {
    pub phase: Phase,
    pub order: Vec<String>,
    pub turn: String,
    pub board: Vec<Tile>,
    pub spare: Tile,
    /// The entry point that would undo the previous push.
    pub forbidden: Option<Entry>,
    pub seats: BTreeMap<String, PublicSeat>,
    pub log: Vec<Event>,
    pub seq: u32,
    pub winner: Option<String>,
    pub turns: u32,
    pub round: u32,
    pub game: u32,
}

/// One push the phone can preview: where my token ends up and where it
/// could walk afterwards.
#[derive(Clone, Debug, Serialize)]
pub struct Preview {
    pub side: Side,
    pub line: u8,
    pub rot: u8,
    pub at: u8,
    pub reach: Vec<u8>,
}

#[derive(Clone, Debug, Serialize)]
pub struct Mine {
    pub me: String,
    /// The treasure I am hunting now; None once every one is found.
    pub target: Option<u8>,
    /// Cards left in my stack, the current one included.
    pub left: usize,
    /// My turn, push phase: every legal push and rotation.
    pub previews: Vec<Preview>,
    /// My turn, move phase: the squares I can walk to.
    pub reach: Vec<u8>,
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

export_game!(Labyrinth);

#[cfg(test)]
mod tests;
