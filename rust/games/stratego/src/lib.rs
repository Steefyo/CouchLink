//! Stratego on a blind board. The main screen shows every piece as a blank tile in
//! its team colour; a rank only appears once the piece has fought. Each
//! phone knows its own ranks and gets its legal moves from here.
//!
//! Squares are numbered `r * 10 + c` from the main screen's point of view: the first
//! seat deploys on rows 6–9 (bottom) and moves first, the second on rows 0–3.

use std::collections::BTreeMap;

use couchlink_core::{export_game, Game, Player, Rng};
use serde::{Deserialize, Serialize};

mod bot;

pub const SIZE: usize = 10;
pub const CELLS: usize = SIZE * SIZE;

pub const FLAG: u8 = 0;
pub const SPY: u8 = 1;
pub const SCOUT: u8 = 2;
pub const MINER: u8 = 3;
pub const MARSHAL: u8 = 10;
pub const BOMB: u8 = 11;

pub const NAMES: [&str; 12] = [
    "Flag", "Spy", "Scout", "Miner", "Sergeant", "Lieutenant", "Captain", "Major", "Colonel", "General", "Marshal", "Bomb",
];

/// (rank, how many) — the classic 40-piece army.
pub const ARMY: [(u8, usize); 12] = [
    (FLAG, 1), (SPY, 1), (SCOUT, 8), (MINER, 5), (4, 4), (5, 4), (6, 4), (7, 3), (8, 2), (9, 1), (MARSHAL, 1), (BOMB, 6),
];

/// Plies in a row without a battle before the game is a draw.
pub const QUIET_LIMIT: u32 = 200;

pub fn is_lake(i: usize) -> bool {
    let (r, c) = (i / SIZE, i % SIZE);
    (r == 4 || r == 5) && (c == 2 || c == 3 || c == 6 || c == 7)
}

/// Whether square `i` is in the deployment zone of `seat`.
pub fn in_zone(seat: usize, i: usize) -> bool {
    i < CELLS && if seat == 0 { i / SIZE >= 6 } else { i / SIZE <= 3 }
}

/// The 40 squares of a seat's zone, back row first.
fn zone_cells(seat: usize) -> Vec<usize> {
    let rows: [usize; 4] = if seat == 0 { [9, 8, 7, 6] } else { [0, 1, 2, 3] };
    rows.iter().flat_map(|r| (0..SIZE).map(move |c| r * SIZE + c)).collect()
}

fn army() -> Vec<u8> {
    ARMY.iter().flat_map(|&(r, n)| std::iter::repeat(r).take(n)).collect()
}

fn neighbours(i: usize) -> Vec<usize> {
    let (r, c) = ((i / SIZE) as i32, (i % SIZE) as i32);
    [(-1, 0), (1, 0), (0, -1), (0, 1)]
        .iter()
        .map(|(dr, dc)| (r + dr, c + dc))
        .filter(|&(r, c)| r >= 0 && c >= 0 && r < SIZE as i32 && c < SIZE as i32)
        .map(|(r, c)| r as usize * SIZE + c as usize)
        .collect()
}

/// A random but sensible deployment: the Flag on the back row with Bombs
/// next to it, everything else shuffled. Returns (square, rank) pairs.
pub fn random_setup(rng: &mut Rng, seat: usize) -> Vec<(usize, u8)> {
    let cells = zone_cells(seat);
    let flag_at = cells[rng.below(SIZE)];
    let guards: Vec<usize> = neighbours(flag_at).into_iter().filter(|&n| in_zone(seat, n)).collect();
    let mut rest = army();
    rest.retain(|&r| r != FLAG);
    for _ in &guards {
        let k = rest.iter().position(|&r| r == BOMB).unwrap();
        rest.remove(k);
    }
    rng.shuffle(&mut rest);
    let mut out = vec![(flag_at, FLAG)];
    out.extend(guards.iter().map(|&g| (g, BOMB)));
    let free = cells.into_iter().filter(|c| *c != flag_at && !guards.contains(c));
    out.extend(free.zip(rest));
    out
}

// ------------------------------------------------------------------ state

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct Piece {
    /// Seat index into `order`.
    pub owner: usize,
    pub rank: u8,
    /// Known to both players because it has fought.
    pub revealed: bool,
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum Phase {
    Setup,
    Play,
    Over,
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum Outcome {
    /// The attacker won and took the square.
    Attacker,
    /// The defender held; the attacker is removed.
    Defender,
    /// Equal ranks: both are removed.
    Both,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct Battle {
    pub attacker: String,
    pub defender: String,
    /// Attacker's rank.
    pub a: u8,
    /// Defender's rank.
    pub d: u8,
    pub result: Outcome,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct Last {
    pub seq: u32,
    pub by: String,
    pub from: usize,
    pub to: usize,
    pub battle: Option<Battle>,
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum EndReason {
    /// The winner captured the Flag.
    Flag,
    /// The loser had no movable pieces left.
    Stuck,
    /// Too long without a battle: draw.
    Quiet,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct State {
    pub phase: Phase,
    pub order: Vec<String>,
    /// Seat to move.
    pub turn: usize,
    pub board: Vec<Option<Piece>>,
    pub ready: Vec<bool>,
    pub last: Option<Last>,
    /// The most recent move that was a battle (stays on the main screen's side panel).
    #[serde(default)]
    pub last_battle: Option<Last>,
    pub seq: u32,
    /// Ranks each seat has lost, in the order they fell.
    pub lost: Vec<Vec<u8>>,
    pub plies: u32,
    /// Plies since the last battle.
    pub quiet: u32,
    pub winner: Option<String>,
    pub reason: Option<EndReason>,
    pub round: u32,
    pub rng: Rng,
    /// Each seat's last move, as the bot remembers it (not shown anywhere).
    #[serde(default)]
    pub bot_prev: Vec<Option<[usize; 2]>>,
}

impl State {
    fn seat(&self, pid: &str) -> Option<usize> {
        self.order.iter().position(|p| p == pid)
    }

    fn deploy(&mut self, seat: usize) {
        for i in 0..CELLS {
            if self.board[i].as_ref().is_some_and(|p| p.owner == seat) {
                self.board[i] = None;
            }
        }
        for (i, rank) in random_setup(&mut self.rng, seat) {
            self.board[i] = Some(Piece { owner: seat, rank, revealed: false });
        }
    }

    fn new_round(&mut self) {
        self.board = vec![None; CELLS];
        self.deploy(0);
        self.deploy(1);
        self.phase = Phase::Setup;
        self.turn = 0;
        self.ready = vec![false; 2];
        self.last = None;
        self.last_battle = None;
        self.lost = vec![vec![]; 2];
        self.plies = 0;
        self.quiet = 0;
        self.winner = None;
        self.reason = None;
        self.bot_prev = vec![None; 2];
    }
}

// ------------------------------------------------------------------ rules

/// Every legal (from, to) for `seat`, ignoring whose turn it is.
pub fn legal_moves(board: &[Option<Piece>], seat: usize) -> Vec<[usize; 2]> {
    let mut out = vec![];
    for from in 0..CELLS {
        let Some(p) = &board[from] else { continue };
        if p.owner != seat || p.rank == FLAG || p.rank == BOMB {
            continue;
        }
        let (r, c) = ((from / SIZE) as i32, (from % SIZE) as i32);
        for (dr, dc) in [(-1, 0), (1, 0), (0, -1), (0, 1)] {
            let mut k = 1;
            loop {
                let (nr, nc) = (r + dr * k, c + dc * k);
                if nr < 0 || nc < 0 || nr >= SIZE as i32 || nc >= SIZE as i32 {
                    break;
                }
                let to = nr as usize * SIZE + nc as usize;
                if is_lake(to) {
                    break;
                }
                match &board[to] {
                    Some(q) if q.owner == seat => break,
                    Some(_) => {
                        out.push([from, to]);
                        break;
                    }
                    None => out.push([from, to]),
                }
                if p.rank != SCOUT {
                    break;
                }
                k += 1;
            }
        }
    }
    out
}

/// Who wins when rank `a` attacks rank `d`.
pub fn fight(a: u8, d: u8) -> Outcome {
    match (a, d) {
        (_, FLAG) => Outcome::Attacker,
        (MINER, BOMB) => Outcome::Attacker,
        (_, BOMB) => Outcome::Defender,
        (SPY, MARSHAL) => Outcome::Attacker,
        _ if a > d => Outcome::Attacker,
        _ if a < d => Outcome::Defender,
        _ => Outcome::Both,
    }
}

#[derive(Clone, Debug, Deserialize)]
#[serde(tag = "type", rename_all = "lowercase")]
pub enum Action {
    /// Setup: a fresh random deployment.
    Shuffle,
    /// Setup: swap two of your pieces.
    Swap { a: usize, b: usize },
    /// Setup: lock in (or unlock) your deployment.
    Ready,
    /// Play: move a piece; moving onto an enemy attacks it.
    Move { from: usize, to: usize },
    /// Over: new round, the other player moves first.
    Rematch,
}

fn play_move(s: &mut State, seat: usize, pid: &str, from: usize, to: usize) {
    if !legal_moves(&s.board, seat).contains(&[from, to]) {
        return;
    }
    let mover = s.board[from].take().unwrap();
    let mut battle = None;
    let mut flag_taken = false;
    match s.board[to].take() {
        None => s.board[to] = Some(mover),
        Some(def) => {
            let result = fight(mover.rank, def.rank);
            battle = Some(Battle {
                attacker: pid.into(),
                defender: s.order[def.owner].clone(),
                a: mover.rank,
                d: def.rank,
                result,
            });
            match result {
                Outcome::Attacker => {
                    flag_taken = def.rank == FLAG;
                    s.lost[def.owner].push(def.rank);
                    s.board[to] = Some(Piece { revealed: true, ..mover });
                }
                Outcome::Defender => {
                    s.lost[mover.owner].push(mover.rank);
                    s.board[to] = Some(Piece { revealed: true, ..def });
                }
                Outcome::Both => {
                    s.lost[mover.owner].push(mover.rank);
                    s.lost[def.owner].push(def.rank);
                }
            }
        }
    }
    s.plies += 1;
    s.quiet = if battle.is_some() { 0 } else { s.quiet + 1 };
    s.seq += 1;
    let last = Last { seq: s.seq, by: pid.into(), from, to, battle };
    if last.battle.is_some() {
        s.last_battle = Some(last.clone());
    }
    s.last = Some(last);

    let other = 1 - seat;
    if flag_taken {
        return finish(s, Some(seat), EndReason::Flag);
    }
    let they_can = !legal_moves(&s.board, other).is_empty();
    let we_can = !legal_moves(&s.board, seat).is_empty();
    if !they_can {
        return finish(s, if we_can { Some(seat) } else { None }, EndReason::Stuck);
    }
    if s.quiet >= QUIET_LIMIT {
        return finish(s, None, EndReason::Quiet);
    }
    s.turn = other;
}

fn finish(s: &mut State, winner: Option<usize>, reason: EndReason) {
    s.phase = Phase::Over;
    s.winner = winner.map(|w| s.order[w].clone());
    s.reason = Some(reason);
}

pub struct Stratego;

impl Game for Stratego {
    type State = State;
    type Action = Action;
    type Public = Public;
    type Private = Private;

    fn setup(players: &[Player], seed: u64) -> State {
        let order: Vec<String> = players.iter().take(2).map(|p| p.pid.clone()).collect();
        let mut s = State {
            phase: Phase::Setup,
            order,
            turn: 0,
            board: vec![None; CELLS],
            ready: vec![false; 2],
            last: None,
            last_battle: None,
            seq: 0,
            lost: vec![vec![]; 2],
            plies: 0,
            quiet: 0,
            winner: None,
            reason: None,
            round: 1,
            rng: Rng::new(seed),
            bot_prev: vec![None; 2],
        };
        s.new_round();
        s
    }

    fn action(s: &mut State, pid: &str, a: Action) {
        let Some(seat) = s.seat(pid) else { return };
        if s.order.len() != 2 {
            return;
        }
        match (s.phase, a) {
            (Phase::Setup, Action::Shuffle) => {
                if !s.ready[seat] {
                    s.deploy(seat);
                }
            }
            (Phase::Setup, Action::Swap { a, b }) => {
                if s.ready[seat] || a == b || !in_zone(seat, a) || !in_zone(seat, b) {
                    return;
                }
                if s.board[a].is_some() && s.board[b].is_some() {
                    s.board.swap(a, b);
                }
            }
            (Phase::Setup, Action::Ready) => {
                s.ready[seat] = !s.ready[seat];
                if s.ready.iter().all(|&r| r) {
                    s.phase = Phase::Play;
                    s.turn = 0;
                }
            }
            (Phase::Play, Action::Move { from, to }) => {
                if s.turn == seat && from < CELLS && to < CELLS {
                    play_move(s, seat, pid, from, to);
                }
            }
            (Phase::Over, Action::Rematch) => {
                s.order.reverse();
                s.round += 1;
                s.new_round();
            }
            _ => {}
        }
    }

    const BOTS: bool = true;

    /// Keeps its random deployment (Flag on the back row, bombed in) and
    /// readies up, then plays the best move by `bot::choose`. After the game
    /// it waits for the humans to ask for a rematch.
    fn bot(s: &mut State, pid: &str) -> Option<Action> {
        let seat = s.seat(pid)?;
        if s.order.len() != 2 {
            return None;
        }
        match s.phase {
            Phase::Setup => (!s.ready[seat]).then_some(Action::Ready),
            Phase::Play if s.turn == seat => bot::choose(s, seat).map(|[from, to]| Action::Move { from, to }),
            _ => None,
        }
    }

    fn public_view(s: &State) -> Public {
        let reveal_all = s.phase == Phase::Over;
        let board = s
            .board
            .iter()
            .map(|cell| {
                cell.as_ref().map(|p| PubPiece {
                    owner: s.order[p.owner].clone(),
                    rank: (p.revealed || reveal_all).then_some(p.rank),
                    revealed: p.revealed,
                })
            })
            .collect();
        let per_seat = |f: &dyn Fn(usize) -> usize| -> BTreeMap<String, usize> {
            s.order.iter().enumerate().map(|(i, p)| (p.clone(), f(i))).collect()
        };
        Public {
            phase: s.phase,
            order: s.order.clone(),
            turn: s.order.get(s.turn).cloned().unwrap_or_default(),
            board,
            ready: s.order.iter().enumerate().map(|(i, p)| (p.clone(), s.ready[i])).collect(),
            last: s.last.clone(),
            last_battle: s.last_battle.clone(),
            lost: s.order.iter().enumerate().map(|(i, p)| (p.clone(), s.lost[i].clone())).collect(),
            alive: per_seat(&|i| s.board.iter().flatten().filter(|p| p.owner == i).count()),
            plies: s.plies,
            quiet: s.quiet,
            quiet_limit: QUIET_LIMIT,
            winner: s.winner.clone(),
            reason: s.reason,
            round: s.round,
        }
    }

    fn private_view(s: &State, pid: &str) -> Private {
        let public = Self::public_view(s);
        let Some(seat) = s.seat(pid) else {
            return Private { public, spectator: true, mine: None };
        };
        let ranks = s
            .board
            .iter()
            .map(|cell| cell.as_ref().filter(|p| p.owner == seat).map(|p| p.rank))
            .collect();
        let moves = if s.phase == Phase::Play && s.turn == seat { legal_moves(&s.board, seat) } else { vec![] };
        Private {
            public,
            spectator: false,
            mine: Some(Mine {
                me: pid.into(),
                opp: s.order.get(1 - seat).cloned().unwrap_or_default(),
                seat,
                flip: seat == 1,
                ranks,
                ready: s.ready[seat],
                zone: (0..CELLS).filter(|&i| in_zone(seat, i)).collect(),
                moves,
            }),
        }
    }
}

// ------------------------------------------------------------------ views

#[derive(Clone, Debug, Serialize)]
pub struct PubPiece {
    pub owner: String,
    /// Only once the piece has fought (or the game is over).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub rank: Option<u8>,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub revealed: bool,
}

#[derive(Clone, Debug, Serialize)]
pub struct Public {
    pub phase: Phase,
    pub order: Vec<String>,
    pub turn: String,
    pub board: Vec<Option<PubPiece>>,
    pub ready: BTreeMap<String, bool>,
    pub last: Option<Last>,
    pub last_battle: Option<Last>,
    pub lost: BTreeMap<String, Vec<u8>>,
    pub alive: BTreeMap<String, usize>,
    pub plies: u32,
    pub quiet: u32,
    pub quiet_limit: u32,
    pub winner: Option<String>,
    pub reason: Option<EndReason>,
    pub round: u32,
}

#[derive(Clone, Debug, Serialize)]
pub struct Mine {
    pub me: String,
    pub opp: String,
    pub seat: usize,
    /// Draw the board upside down so this player's army is at the bottom.
    pub flip: bool,
    /// This player's own ranks per square (enemy squares are null).
    pub ranks: Vec<Option<u8>>,
    pub ready: bool,
    /// Squares this player deploys on.
    pub zone: Vec<usize>,
    /// Legal (from, to) pairs, only on this player's turn.
    pub moves: Vec<[usize; 2]>,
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

export_game!(Stratego);

#[cfg(test)]
mod tests {
    use super::*;
    use couchlink_core::{json_action, json_private_view, json_public_view, json_setup, players};
    use serde_json::{json, Value};

    fn act(s: &mut State, pid: &str, a: Value) {
        Stratego::action(s, pid, serde_json::from_value(a).unwrap());
    }

    fn fresh() -> State {
        Stratego::setup(&players(2), 42)
    }

    fn playing() -> State {
        let mut s = fresh();
        act(&mut s, "a", json!({"type": "ready"}));
        act(&mut s, "b", json!({"type": "ready"}));
        s
    }

    /// A game in play with only the given pieces: (seat, square, rank).
    fn custom(pieces: &[(usize, usize, u8)]) -> State {
        let mut s = playing();
        s.board = vec![None; CELLS];
        for &(o, i, r) in pieces {
            s.board[i] = Some(Piece { owner: o, rank: r, revealed: false });
        }
        s
    }

    fn mv(s: &mut State, pid: &str, from: usize, to: usize) {
        act(s, pid, json!({"type": "move", "from": from, "to": to}));
    }

    fn sq(r: usize, c: usize) -> usize {
        r * SIZE + c
    }

    // ---------------------------------------------------------------- setup

    #[test]
    fn army_is_the_classic_forty() {
        let a = army();
        assert_eq!(a.len(), 40);
        assert_eq!(a.iter().filter(|&&r| r == SCOUT).count(), 8);
        assert_eq!(a.iter().filter(|&&r| r == BOMB).count(), 6);
        assert_eq!(a.iter().filter(|&&r| r == FLAG).count(), 1);
    }

    #[test]
    fn random_setups_fill_the_zone_with_the_whole_army() {
        let mut rng = Rng::new(5);
        for seat in [0, 1] {
            for _ in 0..300 {
                let d = random_setup(&mut rng, seat);
                assert_eq!(d.len(), 40);
                let mut sq: Vec<usize> = d.iter().map(|x| x.0).collect();
                sq.sort();
                sq.dedup();
                assert_eq!(sq.len(), 40, "no square used twice");
                assert!(d.iter().all(|&(i, _)| in_zone(seat, i) && !is_lake(i)));
                let mut ranks: Vec<u8> = d.iter().map(|x| x.1).collect();
                ranks.sort();
                assert_eq!(ranks, army());
                let flag = d.iter().find(|x| x.1 == FLAG).unwrap().0;
                assert_eq!(flag / SIZE, if seat == 0 { 9 } else { 0 }, "flag on the back row");
                for n in neighbours(flag).into_iter().filter(|&n| in_zone(seat, n)) {
                    assert_eq!(d.iter().find(|x| x.0 == n).unwrap().1, BOMB, "flag is bombed in");
                }
            }
        }
    }

    #[test]
    fn starts_in_setup_with_both_armies_deployed() {
        let s = fresh();
        assert_eq!(s.phase, Phase::Setup);
        assert_eq!(s.order, vec!["a", "b"]);
        for seat in [0, 1] {
            let n = (0..CELLS).filter(|&i| s.board[i].as_ref().is_some_and(|p| p.owner == seat && in_zone(seat, i))).count();
            assert_eq!(n, 40);
        }
        assert_eq!(s.board.iter().flatten().count(), 80);
        assert!((0..CELLS).filter(|&i| (4..6).contains(&(i / SIZE))).all(|i| s.board[i].is_none()));
    }

    #[test]
    fn swap_within_your_zone_only() {
        let mut s = fresh();
        let (x, y) = (sq(9, 0), sq(6, 5));
        let (rx, ry) = (s.board[x].clone(), s.board[y].clone());
        act(&mut s, "a", json!({"type": "swap", "a": x, "b": y}));
        assert_eq!(s.board[x], ry);
        assert_eq!(s.board[y], rx);

        let before = s.board.clone();
        act(&mut s, "a", json!({"type": "swap", "a": sq(6, 0), "b": sq(3, 0)}));
        act(&mut s, "b", json!({"type": "swap", "a": sq(9, 0), "b": sq(9, 1)}));
        act(&mut s, "a", json!({"type": "swap", "a": 500, "b": sq(9, 1)}));
        act(&mut s, "zz", json!({"type": "swap", "a": sq(9, 0), "b": sq(9, 1)}));
        assert_eq!(s.board, before);
    }

    #[test]
    fn shuffle_redeploys_only_your_army() {
        let mut s = fresh();
        let b_before: Vec<_> = (0..40).map(|i| s.board[i].clone()).collect();
        let a_before: Vec<_> = (60..100).map(|i| s.board[i].clone()).collect();
        act(&mut s, "a", json!({"type": "shuffle"}));
        assert_eq!((0..40).map(|i| s.board[i].clone()).collect::<Vec<_>>(), b_before);
        assert_ne!((60..100).map(|i| s.board[i].clone()).collect::<Vec<_>>(), a_before);
        assert_eq!(s.board.iter().flatten().count(), 80);
    }

    #[test]
    fn ready_locks_the_army_and_both_ready_starts_play() {
        let mut s = fresh();
        act(&mut s, "a", json!({"type": "ready"}));
        let before = s.board.clone();
        act(&mut s, "a", json!({"type": "shuffle"}));
        act(&mut s, "a", json!({"type": "swap", "a": sq(9, 0), "b": sq(9, 1)}));
        assert_eq!(s.board, before, "locked in");
        act(&mut s, "a", json!({"type": "ready"}));
        assert!(!s.ready[0], "ready toggles back");
        act(&mut s, "a", json!({"type": "ready"}));
        assert_eq!(s.phase, Phase::Setup);
        act(&mut s, "b", json!({"type": "ready"}));
        assert_eq!(s.phase, Phase::Play);
        assert_eq!(s.turn, 0);
    }

    #[test]
    fn no_moves_during_setup() {
        let mut s = fresh();
        let before = s.board.clone();
        let m = legal_moves(&s.board, 0)[0];
        mv(&mut s, "a", m[0], m[1]);
        assert_eq!(s.board, before);
    }

    // ------------------------------------------------------------- movement

    #[test]
    fn first_seat_moves_first_and_turns_alternate() {
        let mut s = playing();
        let mb = legal_moves(&s.board, 1)[0];
        mv(&mut s, "b", mb[0], mb[1]);
        assert_eq!(s.plies, 0, "out of turn");
        let ma = legal_moves(&s.board, 0)[0];
        mv(&mut s, "a", ma[0], ma[1]);
        assert_eq!(s.plies, 1);
        assert_eq!(s.turn, 1);
        let ma2 = legal_moves(&s.board, 0)[0];
        mv(&mut s, "a", ma2[0], ma2[1]);
        assert_eq!(s.plies, 1, "a cannot move twice");
        mv(&mut s, "b", mb[0], mb[1]);
        assert_eq!(s.plies, 2);
        assert_eq!(s.turn, 0);
    }

    #[test]
    fn only_front_row_pieces_can_move_at_the_start() {
        let s = playing();
        for [from, to] in legal_moves(&s.board, 0) {
            assert_eq!(from / SIZE, 6);
            assert!(!is_lake(to));
            assert!(to / SIZE <= 5);
        }
    }

    #[test]
    fn ordinary_pieces_step_one_square_orthogonally() {
        let s = custom(&[(0, sq(7, 0), 5), (1, sq(0, 9), 5), (1, sq(1, 9), BOMB)]);
        let mut m: Vec<usize> = legal_moves(&s.board, 0).iter().map(|m| m[1]).collect();
        m.sort();
        assert_eq!(m, vec![sq(6, 0), sq(7, 1), sq(8, 0)]);
    }

    #[test]
    fn bombs_and_flags_never_move_and_lakes_block() {
        let s = custom(&[(0, sq(6, 2), 5), (0, sq(9, 0), BOMB), (0, sq(9, 9), FLAG), (1, sq(0, 0), 4)]);
        let m = legal_moves(&s.board, 0);
        assert!(m.iter().all(|m| m[0] == sq(6, 2)));
        assert!(!m.iter().any(|m| m[1] == sq(5, 2)), "lake");
        let mut s2 = s.clone();
        mv(&mut s2, "a", sq(9, 0), sq(8, 0));
        mv(&mut s2, "a", sq(6, 2), sq(5, 2));
        mv(&mut s2, "a", sq(6, 2), sq(5, 3));
        mv(&mut s2, "a", sq(6, 2), sq(4, 2));
        assert_eq!(s2.board, s.board);
    }

    #[test]
    fn cannot_move_onto_your_own_piece() {
        let s = custom(&[(0, sq(7, 0), 5), (0, sq(6, 0), 4), (1, sq(0, 9), 5)]);
        assert!(!legal_moves(&s.board, 0).contains(&[sq(7, 0), sq(6, 0)]));
    }

    #[test]
    fn scouts_run_straight_but_not_through_pieces_or_lakes() {
        let s = custom(&[(0, sq(9, 4), SCOUT), (0, sq(9, 7), 4), (1, sq(2, 4), 6), (1, sq(0, 0), FLAG)]);
        let m: Vec<usize> = legal_moves(&s.board, 0).iter().filter(|m| m[0] == sq(9, 4)).map(|m| m[1]).collect();
        for r in 3..9 {
            assert!(m.contains(&sq(r, 4)));
        }
        assert!(m.contains(&sq(2, 4)), "may attack at the end of a run");
        assert!(!m.contains(&sq(1, 4)), "not past an enemy");
        assert!(m.contains(&sq(9, 5)) && m.contains(&sq(9, 6)) && !m.contains(&sq(9, 7)) && !m.contains(&sq(9, 8)));
        assert!(m.contains(&sq(9, 0)));

        let s = custom(&[(0, sq(6, 2), SCOUT), (1, sq(0, 0), 4)]);
        let m: Vec<usize> = legal_moves(&s.board, 0).iter().map(|m| m[1]).collect();
        assert!(!m.contains(&sq(5, 2)) && !m.contains(&sq(3, 2)), "lakes block a scout");
    }

    #[test]
    fn scout_long_attack_is_played() {
        let mut s = custom(&[(0, sq(9, 4), SCOUT), (0, sq(9, 0), 4), (1, sq(2, 4), 1), (1, sq(0, 0), 4)]);
        mv(&mut s, "a", sq(9, 4), sq(2, 4));
        let b = s.last.as_ref().unwrap().battle.as_ref().unwrap();
        assert_eq!((b.a, b.d, b.result), (SCOUT, SPY, Outcome::Attacker));
        assert_eq!(s.board[sq(2, 4)].as_ref().unwrap().rank, SCOUT);
        assert!(s.board[sq(9, 4)].is_none());
    }

    // -------------------------------------------------------------- battles

    #[test]
    fn battle_table() {
        assert_eq!(fight(7, 5), Outcome::Attacker);
        assert_eq!(fight(5, 7), Outcome::Defender);
        assert_eq!(fight(6, 6), Outcome::Both);
        assert_eq!(fight(SPY, MARSHAL), Outcome::Attacker, "spy assassinates the marshal");
        assert_eq!(fight(MARSHAL, SPY), Outcome::Attacker);
        assert_eq!(fight(SPY, 9), Outcome::Defender);
        assert_eq!(fight(MINER, BOMB), Outcome::Attacker);
        assert_eq!(fight(MARSHAL, BOMB), Outcome::Defender);
        assert_eq!(fight(SCOUT, BOMB), Outcome::Defender);
        assert_eq!(fight(SCOUT, FLAG), Outcome::Attacker);
        assert_eq!(fight(SPY, SPY), Outcome::Both);
    }

    #[test]
    fn winner_takes_the_square_and_stays_revealed() {
        let mut s = custom(&[(0, sq(5, 0), 7), (0, sq(9, 9), 4), (1, sq(4, 0), 5), (1, sq(0, 0), 4)]);
        mv(&mut s, "a", sq(5, 0), sq(4, 0));
        let p = s.board[sq(4, 0)].clone().unwrap();
        assert_eq!((p.owner, p.rank, p.revealed), (0, 7, true));
        assert_eq!(s.lost[1], vec![5]);
        assert_eq!(s.quiet, 0);
        let v = serde_json::to_value(Stratego::public_view(&s)).unwrap();
        assert_eq!(v["board"][sq(4, 0)]["rank"], 7, "known to the table from now on");
        assert_eq!(v["last"]["battle"]["result"], "attacker");
        // It moves on and stays known.
        mv(&mut s, "b", sq(0, 0), sq(0, 1));
        mv(&mut s, "a", sq(4, 0), sq(3, 0));
        assert!(s.board[sq(3, 0)].as_ref().unwrap().revealed);
        assert!(s.last.as_ref().unwrap().battle.is_none());
        assert_eq!(s.last_battle.as_ref().unwrap().battle.as_ref().unwrap().a, 7, "the last battle is kept");
    }

    #[test]
    fn defender_holds_and_attacker_is_removed() {
        let mut s = custom(&[(0, sq(5, 0), 4), (0, sq(9, 9), 4), (1, sq(4, 0), 9), (1, sq(0, 0), 4)]);
        mv(&mut s, "a", sq(5, 0), sq(4, 0));
        assert!(s.board[sq(5, 0)].is_none());
        let p = s.board[sq(4, 0)].clone().unwrap();
        assert_eq!((p.owner, p.rank, p.revealed), (1, 9, true));
        assert_eq!(s.lost[0], vec![4]);
    }

    #[test]
    fn equal_ranks_both_fall() {
        let mut s = custom(&[(0, sq(5, 0), 6), (0, sq(9, 9), 4), (1, sq(4, 0), 6), (1, sq(0, 0), 4)]);
        mv(&mut s, "a", sq(5, 0), sq(4, 0));
        assert!(s.board[sq(5, 0)].is_none() && s.board[sq(4, 0)].is_none());
        assert_eq!((s.lost[0].clone(), s.lost[1].clone()), (vec![6], vec![6]));
    }

    #[test]
    fn bomb_stays_and_miner_defuses() {
        let mut s = custom(&[(0, sq(5, 0), 8), (0, sq(5, 1), MINER), (0, sq(9, 9), 4), (1, sq(4, 0), BOMB), (1, sq(0, 0), 4)]);
        mv(&mut s, "a", sq(5, 0), sq(4, 0));
        let p = s.board[sq(4, 0)].clone().unwrap();
        assert_eq!((p.rank, p.revealed), (BOMB, true));
        mv(&mut s, "b", sq(0, 0), sq(0, 1));
        mv(&mut s, "a", sq(5, 1), sq(4, 1));
        mv(&mut s, "b", sq(0, 1), sq(0, 0));
        mv(&mut s, "a", sq(4, 1), sq(4, 0));
        assert_eq!(s.board[sq(4, 0)].as_ref().unwrap().rank, MINER);
        assert_eq!(s.lost[1], vec![BOMB]);
    }

    #[test]
    fn spy_only_beats_the_marshal_when_attacking() {
        let mut s = custom(&[(0, sq(5, 0), SPY), (0, sq(9, 9), 4), (1, sq(4, 0), MARSHAL), (1, sq(0, 0), 4)]);
        mv(&mut s, "a", sq(5, 0), sq(4, 0));
        assert_eq!(s.board[sq(4, 0)].as_ref().unwrap().rank, SPY);

        let mut s = custom(&[(0, sq(5, 0), SPY), (0, sq(9, 9), 4), (1, sq(4, 0), MARSHAL), (1, sq(0, 0), 4)]);
        mv(&mut s, "a", sq(9, 9), sq(8, 9));
        mv(&mut s, "b", sq(4, 0), sq(5, 0));
        assert_eq!(s.board[sq(5, 0)].as_ref().unwrap().rank, MARSHAL);
        assert_eq!(s.lost[0], vec![SPY]);
    }

    // ------------------------------------------------------------ game ends

    #[test]
    fn capturing_the_flag_wins() {
        let mut s = custom(&[(0, sq(5, 0), SCOUT), (0, sq(9, 9), 4), (1, sq(4, 0), FLAG), (1, sq(0, 0), 4)]);
        mv(&mut s, "a", sq(5, 0), sq(4, 0));
        assert_eq!(s.phase, Phase::Over);
        assert_eq!(s.winner.as_deref(), Some("a"));
        assert_eq!(s.reason, Some(EndReason::Flag));
        let before = s.board.clone();
        mv(&mut s, "b", sq(0, 0), sq(0, 1));
        assert_eq!(s.board, before, "no moves once it is over");
    }

    #[test]
    fn no_movable_pieces_loses() {
        // b only has a bomb-locked flag left after losing its last mover.
        let mut s = custom(&[(0, sq(5, 0), 9), (0, sq(9, 9), 4), (1, sq(4, 0), 5), (1, sq(0, 0), FLAG), (1, sq(0, 1), BOMB)]);
        mv(&mut s, "a", sq(5, 0), sq(4, 0));
        assert_eq!(s.phase, Phase::Over);
        assert_eq!(s.winner.as_deref(), Some("a"));
        assert_eq!(s.reason, Some(EndReason::Stuck));
    }

    #[test]
    fn both_stuck_is_a_draw() {
        let mut s = custom(&[(0, sq(5, 0), 6), (0, sq(9, 9), FLAG), (1, sq(4, 0), 6), (1, sq(0, 0), FLAG)]);
        mv(&mut s, "a", sq(5, 0), sq(4, 0));
        assert_eq!(s.phase, Phase::Over);
        assert_eq!(s.winner, None);
        assert_eq!(s.reason, Some(EndReason::Stuck));
    }

    #[test]
    fn long_quiet_spell_is_a_draw() {
        let mut s = custom(&[(0, sq(9, 0), 4), (0, sq(9, 9), FLAG), (1, sq(0, 9), 4), (1, sq(0, 0), FLAG)]);
        let mut k = 0;
        while s.phase == Phase::Play {
            let (pid, a, b) = if s.turn == 0 { ("a", sq(9, 0), sq(8, 0)) } else { ("b", sq(0, 9), sq(1, 9)) };
            let (from, to) = if k % 4 < 2 { (a, b) } else { (b, a) };
            mv(&mut s, pid, from, to);
            k += 1;
            assert!(k <= QUIET_LIMIT as usize);
        }
        assert_eq!(s.plies, QUIET_LIMIT);
        assert_eq!(s.winner, None);
        assert_eq!(s.reason, Some(EndReason::Quiet));
    }

    #[test]
    fn full_random_game_ends_and_rematch_swaps_sides() {
        for seed in 1..15 {
            let mut s = Stratego::setup(&players(2), seed);
            act(&mut s, "a", json!({"type": "ready"}));
            act(&mut s, "b", json!({"type": "ready"}));
            let mut rng = Rng::new(seed * 7);
            let mut guard = 0;
            while s.phase == Phase::Play {
                let pid = s.order[s.turn].clone();
                let moves = legal_moves(&s.board, s.turn);
                // Prefer attacks so games finish.
                let attacks: Vec<_> = moves.iter().filter(|m| s.board[m[1]].is_some()).cloned().collect();
                let pick = if !attacks.is_empty() && rng.chance(0.7) { *rng.pick(&attacks).unwrap() } else { *rng.pick(&moves).unwrap() };
                let plies = s.plies;
                mv(&mut s, &pid, pick[0], pick[1]);
                assert_eq!(s.plies, plies + 1, "legal move is played");
                let pieces = s.board.iter().flatten().count();
                let fallen: usize = s.lost.iter().map(|l| l.len()).sum();
                assert_eq!(pieces + fallen, 80);
                guard += 1;
                assert!(guard < 20_000);
            }
            assert_eq!(s.phase, Phase::Over);
            assert!(s.reason.is_some());
            let v = serde_json::to_value(Stratego::public_view(&s)).unwrap();
            assert!(v["board"].as_array().unwrap().iter().filter(|c| !c.is_null()).all(|c| c.get("rank").is_some()), "all revealed at the end");

            act(&mut s, "a", json!({"type": "rematch"}));
            assert_eq!(s.phase, Phase::Setup);
            assert_eq!(s.order, vec!["b", "a"], "other player moves first");
            assert_eq!(s.round, 2);
            assert_eq!(s.board.iter().flatten().count(), 80);
            assert!(s.last.is_none() && s.last_battle.is_none() && s.winner.is_none() && s.lost.iter().all(|l| l.is_empty()));
        }
    }

    #[test]
    fn rematch_only_when_over() {
        let mut s = playing();
        act(&mut s, "a", json!({"type": "rematch"}));
        assert_eq!(s.phase, Phase::Play);
        assert_eq!(s.round, 1);
    }

    // ---------------------------------------------------- hidden information

    #[test]
    fn public_view_holds_no_hidden_ranks() {
        let mut s = playing();
        // Play until a battle has happened so some ranks are known.
        let mut rng = Rng::new(3);
        while s.phase == Phase::Play && s.lost.iter().all(|l| l.is_empty()) {
            let moves = legal_moves(&s.board, s.turn);
            let attacks: Vec<_> = moves.iter().filter(|m| s.board[m[1]].is_some()).cloned().collect();
            let m = if attacks.is_empty() {
                // Head forward to make contact.
                let fwd: Vec<_> = moves.iter().filter(|m| if s.turn == 0 { m[1] < m[0] } else { m[1] > m[0] }).cloned().collect();
                *rng.pick(if fwd.is_empty() { &moves } else { &fwd }).unwrap()
            } else {
                attacks[0]
            };
            let pid = s.order[s.turn].clone();
            mv(&mut s, &pid, m[0], m[1]);
        }
        assert_eq!(s.phase, Phase::Play);
        let v = serde_json::to_value(Stratego::public_view(&s)).unwrap();
        let text = v.to_string();
        for key in ["\"ranks\"", "\"moves\"", "\"rng\"", "\"zone\""] {
            assert!(!text.contains(key), "public view leaks {key}");
        }
        let revealed = s.board.iter().flatten().filter(|p| p.revealed).count();
        let with_rank = v["board"].as_array().unwrap().iter().filter(|c| c.get("rank").is_some()).count();
        assert_eq!(with_rank, revealed);
        for (i, cell) in s.board.iter().enumerate() {
            if let Some(p) = cell {
                assert_eq!(v["board"][i].get("rank").is_some(), p.revealed);
            }
        }
    }

    #[test]
    fn swapping_hidden_pieces_does_not_change_the_tv() {
        let mut s = playing();
        let tv = serde_json::to_string(&Stratego::public_view(&s)).unwrap();
        // Two b pieces with different ranks, both unrevealed.
        let marshal = (0..CELLS).find(|&i| s.board[i].as_ref().is_some_and(|p| p.owner == 1 && p.rank == MARSHAL)).unwrap();
        let flag = (0..CELLS).find(|&i| s.board[i].as_ref().is_some_and(|p| p.owner == 1 && p.rank == FLAG)).unwrap();
        s.board.swap(marshal, flag);
        assert_eq!(serde_json::to_string(&Stratego::public_view(&s)).unwrap(), tv);

        let mut s = fresh();
        let tv = serde_json::to_string(&Stratego::public_view(&s)).unwrap();
        act(&mut s, "a", json!({"type": "shuffle"}));
        act(&mut s, "b", json!({"type": "swap", "a": 0, "b": 39}));
        assert_eq!(serde_json::to_string(&Stratego::public_view(&s)).unwrap(), tv, "deployment is invisible to the main screen");
    }

    #[test]
    fn phone_sees_only_its_own_ranks() {
        let s = playing();
        let v = serde_json::to_value(Stratego::private_view(&s, "b")).unwrap();
        assert_eq!(v["me"], "b");
        assert_eq!(v["opp"], "a");
        assert_eq!(v["flip"], true);
        let ranks = v["ranks"].as_array().unwrap();
        for i in 0..CELLS {
            let own = s.board[i].as_ref().filter(|p| p.owner == 1);
            assert_eq!(ranks[i].as_u64(), own.map(|p| p.rank as u64));
        }
        assert_eq!(v["moves"].as_array().unwrap().len(), 0, "not b's turn");
        let a = serde_json::to_value(Stratego::private_view(&s, "a")).unwrap();
        assert_eq!(a["flip"], false);
        assert_eq!(a["moves"].as_array().unwrap().len(), legal_moves(&s.board, 0).len());
        assert_eq!(a["zone"].as_array().unwrap().len(), 40);
        let spect = serde_json::to_value(Stratego::private_view(&s, "zz")).unwrap();
        assert_eq!(spect["spectator"], true);
        assert!(spect.get("ranks").is_none());
        assert!(v.get("spectator").is_none());
    }

    #[test]
    fn json_bridge_round_trip() {
        let st = json_setup::<Stratego>(r#"[{"pid":"a","name":"A","color":"blue"},{"pid":"b"}]"#, 9).unwrap();
        let st = json_action::<Stratego>(&st, "a", r#"{"type":"ready"}"#).unwrap();
        let st = json_action::<Stratego>(&st, "b", r#"{"type":"ready"}"#).unwrap();
        assert!(json_action::<Stratego>(&st, "a", r#"{"type":"nonsense"}"#).is_err());
        let me: Value = serde_json::from_str(&json_private_view::<Stratego>(&st, "a").unwrap()).unwrap();
        let m = &me["moves"][0];
        let st2 = json_action::<Stratego>(&st, "a", &json!({"type": "move", "from": m[0], "to": m[1]}).to_string()).unwrap();
        let pv: Value = serde_json::from_str(&json_public_view::<Stratego>(&st2).unwrap()).unwrap();
        assert_eq!(pv["phase"], "play");
        assert_eq!(pv["turn"], "b");
        assert_eq!(pv["last"]["from"], m[0]);
        let back: State = serde_json::from_str(&st2).unwrap();
        assert_eq!(serde_json::to_string(&back).unwrap(), st2);
    }

    // ---------------------------------------------------------------- bots

    fn bot_move(s: &mut State) -> [usize; 2] {
        let pid = s.order[s.turn].clone();
        match Stratego::bot(s, &pid) {
            Some(Action::Move { from, to }) => [from, to],
            other => panic!("expected a move, got {other:?}"),
        }
    }

    #[test]
    fn bots_play_whole_games() {
        let mut decided = 0;
        for seed in 0..12 {
            let mut s = Stratego::setup(&players(2), seed);
            let pids = s.order.clone();
            let steps = couchlink_core::bot_playout::<Stratego>(&mut s, &pids, 5000);
            // bot_playout stops early if a bot's action changed nothing, so
            // reaching the end means every bot action was legal.
            assert_eq!(s.phase, Phase::Over, "seed {seed} after {steps} steps");
            assert_eq!(steps as u32, s.plies + 2, "two readies, then one move per ply");
            decided += s.winner.is_some() as u32;
            assert!(pids.iter().all(|p| Stratego::bot(&mut s, p).is_none()), "humans pick the rematch");
        }
        // Bots fight it out rather than drifting into a draw.
        assert!(decided >= 8, "only {decided} of 12 games had a winner");
    }

    #[test]
    fn bot_readies_once_and_waits_for_its_turn() {
        let mut s = fresh();
        assert!(matches!(Stratego::bot(&mut s, "b"), Some(Action::Ready)));
        act(&mut s, "b", json!({"type": "ready"}));
        assert!(Stratego::bot(&mut s, "b").is_none(), "already ready");
        act(&mut s, "a", json!({"type": "ready"}));
        assert_eq!(s.phase, Phase::Play);
        let json = serde_json::to_string(&s).unwrap();
        assert!(couchlink_core::json_bot_step::<Stratego>(&json, "b").unwrap().is_none());
        assert!(couchlink_core::json_bot_step::<Stratego>(&json, "zz").unwrap().is_none());
        assert!(couchlink_core::json_bot_step::<Stratego>(&json, "a").unwrap().is_some());
    }

    #[test]
    fn bot_attacks_a_revealed_weaker_piece_and_flees_a_stronger_one() {
        let mut s = custom(&[(0, sq(6, 0), 8), (1, sq(5, 0), 6), (0, sq(9, 9), FLAG), (1, sq(0, 9), FLAG)]);
        s.board[sq(5, 0)].as_mut().unwrap().revealed = true;
        assert_eq!(bot_move(&mut s), [sq(6, 0), sq(5, 0)]);
        // A revealed General next to our known Captain: step away, don't attack.
        for seed in 0..10 {
            let mut s = custom(&[(0, sq(6, 0), 6), (1, sq(5, 0), 9), (0, sq(9, 9), FLAG), (1, sq(0, 9), FLAG)]);
            s.rng = Rng::new(seed);
            s.board[sq(5, 0)].as_mut().unwrap().revealed = true;
            s.board[sq(6, 0)].as_mut().unwrap().revealed = true;
            let m = bot_move(&mut s);
            assert_ne!(m[1], sq(5, 0));
            assert!(!neighbours(m[1]).contains(&sq(5, 0)), "seed {seed}: {m:?}");
        }
    }

    #[test]
    fn miner_goes_for_a_revealed_bomb_and_others_leave_it() {
        let mut s = custom(&[(0, sq(6, 4), MINER), (0, sq(7, 0), 5), (1, sq(5, 4), BOMB), (0, sq(9, 9), FLAG), (1, sq(0, 9), FLAG)]);
        s.board[sq(5, 4)].as_mut().unwrap().revealed = true;
        assert_eq!(bot_move(&mut s), [sq(6, 4), sq(5, 4)]);
        let mut s = custom(&[(0, sq(6, 4), 7), (1, sq(5, 4), BOMB), (0, sq(9, 9), FLAG), (1, sq(0, 9), FLAG)]);
        s.board[sq(5, 4)].as_mut().unwrap().revealed = true;
        for _ in 0..10 {
            assert_ne!(bot_move(&mut s)[1], sq(5, 4));
        }
    }

    #[test]
    fn marshal_keeps_away_from_a_possible_spy() {
        // An unknown piece that has moved (out of its zone) might be the Spy.
        for seed in 0..10 {
            let mut s = custom(&[
                (0, sq(6, 5), MARSHAL),
                (1, sq(5, 4), SPY),
                (1, sq(1, 0), 4),
                (0, sq(9, 9), FLAG),
                (1, sq(0, 9), FLAG),
            ]);
            s.rng = Rng::new(seed);
            // Late in the game: of the enemy's movable pieces only the Spy and a Sergeant are left.
            s.lost[1] = army().into_iter().filter(|&r| r != SPY && r != FLAG && r != BOMB).collect();
            let k = s.lost[1].iter().position(|&r| r == 4).unwrap();
            s.lost[1].remove(k);
            let m = bot_move(&mut s);
            assert!(!neighbours(m[1]).contains(&sq(5, 4)) || m[1] == sq(5, 4), "seed {seed}: {m:?}");
        }
    }

    #[test]
    fn bot_never_peeks_at_hidden_ranks() {
        // Shuffling the hidden enemy ranks must not change what the bot does.
        for seed in 0..6 {
            let mut s = Stratego::setup(&players(2), seed);
            let pids = s.order.clone();
            couchlink_core::bot_playout::<Stratego>(&mut s, &pids, 60);
            assert_eq!(s.phase, Phase::Play);
            let me = s.turn;
            let mut other = s.clone();
            let hidden: Vec<usize> = (0..CELLS).filter(|&i| other.board[i].as_ref().is_some_and(|p| p.owner != me && !p.revealed)).collect();
            let mut ranks: Vec<u8> = hidden.iter().map(|&i| other.board[i].as_ref().unwrap().rank).collect();
            ranks.rotate_left(1);
            for (&i, r) in hidden.iter().zip(ranks) {
                other.board[i].as_mut().unwrap().rank = r;
            }
            let pid = s.order[me].clone();
            let a = format!("{:?}", Stratego::bot(&mut s, &pid));
            let b = format!("{:?}", Stratego::bot(&mut other, &pid));
            assert_eq!(a, b, "seed {seed}");
        }
    }
}
