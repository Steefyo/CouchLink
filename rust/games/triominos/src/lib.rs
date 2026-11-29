//! Triominos. Triangular tiles carry a number from 0 to 5 in each corner; a
//! tile goes next to the board only where every corner matches the corners
//! it touches. The main screen shows the board with every open spot numbered, the
//! scores and how many tiles each player holds. Each phone holds its rack
//! and, for every tile, the spots it fits (already rotated).
//!
//! Rules follow the original standalone Triominos & Dominoes game:
//! - 56 tiles (every a ≤ b ≤ c from 0 to 5, numbers rising clockwise).
//!   9 tiles each with 2 players, 7 each with 3 or 4.
//! - The player with the highest triple opens (no triples: the highest tile)
//!   and may open with any tile. Opening with a triple scores +10, 0-0-0 +40.
//! - A placed tile scores the sum of its numbers, +40 for a bridge (one side
//!   and the opposite corner touch the board), +50 / +60 / +70 for completing
//!   one / two / three hexagons.
//! - Instead of playing you may draw, up to 3 times a turn, −5 each. After 3
//!   draws (or with an empty pool) you may pass; after 3 draws that costs −10.
//! - Going out scores +25 plus every tile left in the other racks. When the
//!   pool is empty and nobody can move, the lowest rack scores the difference
//!   to every other rack.
//! - Rounds repeat until someone reaches 400 points; the highest score wins.

use std::collections::{BTreeMap, BTreeSet};

use couchlink_core::{export_game, Game, Player, Rng};
use serde::{Deserialize, Serialize};

pub type Tile = [u8; 3];

pub const TARGET: i32 = 400;
pub const DRAW_COST: i32 = 5;
pub const MAX_DRAWS: u8 = 3;
pub const PASS_COST: i32 = 10;
pub const BRIDGE: i32 = 40;
pub const OUT_BONUS: i32 = 25;
pub const TRIPLE_OPEN: i32 = 10;
pub const ZERO_TRIPLE_OPEN: i32 = 40;

pub fn hexagon_bonus(n: u8) -> i32 {
    match n {
        0 => 0,
        1 => 50,
        2 => 60,
        _ => 70,
    }
}

/// The 56 tiles, each with its numbers rising clockwise.
pub fn full_set() -> Vec<Tile> {
    let mut v = Vec::new();
    for a in 0..=5u8 {
        for b in a..=5 {
            for c in b..=5 {
                v.push([a, b, c]);
            }
        }
    }
    v
}

pub fn hand_size(players: usize) -> usize {
    if players <= 2 { 9 } else { 7 }
}

fn sum(t: &Tile) -> i32 {
    t.iter().map(|&n| n as i32).sum()
}

fn is_triple(t: &Tile) -> bool {
    t[0] == t[1] && t[1] == t[2]
}

// --------------------------------------------------------------- geometry
//
// Cell (x, y) on a triangular grid points up when x + y is even. Corners are
// lattice points (vx, vy); on screen a corner sits at (vx / 2, vy · √3 / 2).
// Corners are listed clockwise: an up tile is top, bottom right, bottom left;
// a down tile is top left, top right, bottom. A tile's numbers go on its
// corners in that order after rotating by `rot`.

pub fn up(x: i32, y: i32) -> bool {
    (x + y).rem_euclid(2) == 0
}

pub fn corners(x: i32, y: i32) -> [[i32; 2]; 3] {
    if up(x, y) {
        [[x + 1, y], [x + 2, y + 1], [x, y + 1]]
    } else {
        [[x, y], [x + 2, y], [x + 1, y + 1]]
    }
}

/// The three cells sharing a side with (x, y).
pub fn neighbours(x: i32, y: i32) -> [[i32; 2]; 3] {
    [[x - 1, y], [x + 1, y], [x, if up(x, y) { y + 1 } else { y - 1 }]]
}

/// The six cells around a corner.
fn around(v: [i32; 2]) -> [[i32; 2]; 6] {
    let [vx, vy] = v;
    [[vx - 2, vy - 1], [vx - 1, vy - 1], [vx, vy - 1], [vx - 2, vy], [vx - 1, vy], [vx, vy]]
}

pub fn rotated(t: &Tile, rot: u8) -> Tile {
    let r = rot as usize % 3;
    [t[r], t[(r + 1) % 3], t[(r + 2) % 3]]
}

// ------------------------------------------------------------------ state

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct Placed {
    pub x: i32,
    pub y: i32,
    /// Numbers on the corners, in `corners(x, y)` order.
    pub v: Tile,
    pub by: String,
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum Phase {
    Play,
    Round,
    Over,
}

/// One public happening, for the main screen's "last move" line and log.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct Event {
    pub seq: u32,
    pub by: String,
    /// "place", "draw", "pass", "out" or "blocked".
    pub kind: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub tile: Option<Tile>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub at: Option<[i32; 2]>,
    pub points: i32,
    #[serde(skip_serializing_if = "std::ops::Not::not", default)]
    pub bridge: bool,
    #[serde(skip_serializing_if = "is_zero", default)]
    pub hexagons: u8,
    /// Bonus for opening with a triple.
    #[serde(skip_serializing_if = "is_zero_i", default)]
    pub opening: i32,
}

fn is_zero(n: &u8) -> bool {
    *n == 0
}
fn is_zero_i(n: &i32) -> bool {
    *n == 0
}

/// How a round ended, shown on the main screen and phones until the next round.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct RoundEnd {
    /// "out" or "blocked".
    pub kind: String,
    /// Who collected the end-of-round points.
    pub by: Vec<String>,
    pub points: i32,
    /// The numbers left in each rack (public once the round is over).
    pub left: BTreeMap<String, i32>,
    /// Points each player made this round.
    pub gained: BTreeMap<String, i32>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct State {
    pub phase: Phase,
    pub order: Vec<String>,
    pub turn: usize,
    pub hands: BTreeMap<String, Vec<Tile>>,
    pub pool: Vec<Tile>,
    pub board: Vec<Placed>,
    pub scores: BTreeMap<String, i32>,
    /// Scores when the round started, to show what each round brought.
    pub round_start: BTreeMap<String, i32>,
    /// Tiles drawn by the current player this turn.
    pub draws: u8,
    pub round: u32,
    pub seq: u32,
    pub log: Vec<Event>,
    pub round_end: Option<RoundEnd>,
    pub winners: Vec<String>,
    pub rng: Rng,
    /// Seats the main screen plays (from setup). Bots deal the next round themselves
    /// only when nobody at the table is a person.
    #[serde(default)]
    pub bots: Vec<String>,
}

impl State {
    fn current(&self) -> &str {
        &self.order[self.turn]
    }

    fn corner_values(&self) -> BTreeMap<[i32; 2], u8> {
        let mut m = BTreeMap::new();
        for p in &self.board {
            for (i, c) in corners(p.x, p.y).iter().enumerate() {
                m.insert(*c, p.v[i]);
            }
        }
        m
    }

    fn cells(&self) -> BTreeSet<[i32; 2]> {
        self.board.iter().map(|p| [p.x, p.y]).collect()
    }

    fn push(&mut self, mut e: Event) {
        self.seq += 1;
        e.seq = self.seq;
        self.log.push(e);
        if self.log.len() > 12 {
            self.log.remove(0);
        }
    }

    fn hand_total(&self, pid: &str) -> i32 {
        self.hands[pid].iter().map(sum).sum()
    }
}

/// Empty cells sharing a side with the board, in reading order (top to
/// bottom, left to right). The main screen numbers them from 1. An empty board has
/// one spot, the centre.
pub fn open_spots(state: &State) -> Vec<[i32; 2]> {
    if state.board.is_empty() {
        return vec![[0, 0]];
    }
    let cells = state.cells();
    let mut spots = BTreeSet::new();
    for p in &state.board {
        for n in neighbours(p.x, p.y) {
            if !cells.contains(&n) {
                spots.insert([n[1], n[0]]);
            }
        }
    }
    spots.into_iter().map(|[y, x]| [x, y]).collect()
}

/// What placing `tile` rotated by `rot` at (x, y) would score, or None if it
/// does not fit there.
#[derive(Clone, Debug, Serialize, PartialEq, Eq)]
pub struct Fit {
    pub points: i32,
    pub bridge: bool,
    pub hexagons: u8,
    pub opening: i32,
}

pub fn fit(state: &State, tile: &Tile, x: i32, y: i32, rot: u8) -> Option<Fit> {
    fit_in(&Table::of(state), tile, x, y, rot)
}

/// The board's cells and corner numbers, worked out once per lookup.
struct Table {
    empty: bool,
    cells: BTreeSet<[i32; 2]>,
    vals: BTreeMap<[i32; 2], u8>,
}

impl Table {
    fn of(state: &State) -> Self {
        Table { empty: state.board.is_empty(), cells: state.cells(), vals: state.corner_values() }
    }
}

fn fit_in(t: &Table, tile: &Tile, x: i32, y: i32, rot: u8) -> Option<Fit> {
    if rot > 2 {
        return None;
    }
    let v = rotated(tile, rot);
    if t.empty {
        if [x, y] != [0, 0] {
            return None;
        }
        let opening = if *tile == [0, 0, 0] {
            ZERO_TRIPLE_OPEN
        } else if is_triple(tile) {
            TRIPLE_OPEN
        } else {
            0
        };
        return Some(Fit { points: sum(tile) + opening, bridge: false, hexagons: 0, opening });
    }
    let (cells, vals) = (&t.cells, &t.vals);
    if cells.contains(&[x, y]) {
        return None;
    }
    let sides: Vec<[i32; 2]> = neighbours(x, y).into_iter().filter(|n| cells.contains(n)).collect();
    if sides.is_empty() {
        return None;
    }
    let cs = corners(x, y);
    for (i, c) in cs.iter().enumerate() {
        if let Some(&have) = vals.get(c) {
            if have != v[i] {
                return None;
            }
        }
    }
    // Bridge: one side touches the board and so does the opposite corner.
    let mut bridge = false;
    if sides.len() == 1 {
        let shared = corners(sides[0][0], sides[0][1]);
        if let Some(opp) = cs.iter().find(|c| !shared.contains(c)) {
            bridge = vals.contains_key(opp);
        }
    }
    // Hexagons: a corner whose six cells are all filled once this tile lands.
    let mut hexagons = 0u8;
    for c in &cs {
        if around(*c).iter().all(|cell| *cell == [x, y] || cells.contains(cell)) {
            hexagons += 1;
        }
    }
    if hexagons > 0 {
        bridge = false;
    }
    let points = sum(tile) + if bridge { BRIDGE } else { 0 } + hexagon_bonus(hexagons);
    Some(Fit { points, bridge, hexagons, opening: 0 })
}

/// Every way to play one tile: (spot index, x, y, rot, fit). Rotations that
/// put the same numbers on the same corners (triples) are listed once.
pub fn moves_for(state: &State, tile: &Tile, spots: &[[i32; 2]]) -> Vec<(usize, i32, i32, u8, Fit)> {
    let table = Table::of(state);
    let mut out = Vec::new();
    for (si, &[x, y]) in spots.iter().enumerate() {
        let mut seen: Vec<Tile> = Vec::new();
        for rot in 0..3u8 {
            let v = rotated(tile, rot);
            if seen.contains(&v) {
                continue;
            }
            seen.push(v);
            if let Some(f) = fit_in(&table, tile, x, y, rot) {
                out.push((si, x, y, rot, f));
            }
            if table.empty {
                break; // the opening tile goes down as it is held
            }
        }
    }
    out
}

pub fn can_move(state: &State, pid: &str) -> bool {
    let spots = open_spots(state);
    state.hands.get(pid).is_some_and(|h| h.iter().any(|t| !moves_for(state, t, &spots).is_empty()))
}

/// Who opens a round: the highest triple, else the highest tile.
fn opener(order: &[String], hands: &BTreeMap<String, Vec<Tile>>) -> usize {
    let best = |pid: &String| -> (i32, i32) {
        let h = &hands[pid];
        let triple = h.iter().filter(|t| is_triple(t)).map(|t| t[0] as i32).max().unwrap_or(-1);
        let high = h.iter().map(sum).max().unwrap_or(-1);
        (triple, high)
    };
    let mut pick = 0;
    for i in 1..order.len() {
        if best(&order[i]) > best(&order[pick]) {
            pick = i;
        }
    }
    pick
}

fn deal(state: &mut State) {
    let mut pool = full_set();
    state.rng.shuffle(&mut pool);
    let n = hand_size(state.order.len());
    state.hands = state.order.iter().map(|p| (p.clone(), pool.drain(..n).collect())).collect();
    state.pool = pool;
    state.board.clear();
    state.draws = 0;
    state.round_end = None;
    state.round_start = state.scores.clone();
    state.turn = opener(&state.order, &state.hands);
}

fn finish_round(state: &mut State, kind: &str, by: Vec<String>, points: i32) {
    for p in &by {
        *state.scores.get_mut(p).unwrap() += points;
    }
    let left = state.order.iter().map(|p| (p.clone(), state.hand_total(p))).collect();
    let gained = state.order.iter().map(|p| (p.clone(), state.scores[p] - state.round_start[p])).collect();
    for p in by.clone() {
        state.push(Event {
            seq: 0, by: p, kind: kind.into(), tile: None, at: None, points,
            bridge: false, hexagons: 0, opening: 0,
        });
    }
    state.round_end = Some(RoundEnd { kind: kind.into(), by, points, left, gained });
    let top = state.scores.values().copied().max().unwrap_or(0);
    if top >= TARGET {
        state.phase = Phase::Over;
        state.winners = state.order.iter().filter(|p| state.scores[*p] == top).cloned().collect();
    } else {
        state.phase = Phase::Round;
    }
}

/// After every move: ends the round if the pool is empty and nobody can
/// move, otherwise passes the turn on.
fn next_turn(state: &mut State) {
    state.draws = 0;
    if state.pool.is_empty() && !state.order.iter().any(|p| can_move(state, p)) {
        let totals: Vec<(String, i32)> = state.order.iter().map(|p| (p.clone(), state.hand_total(p))).collect();
        let low = totals.iter().map(|t| t.1).min().unwrap_or(0);
        let by: Vec<String> = totals.iter().filter(|t| t.1 == low).map(|t| t.0.clone()).collect();
        let points = totals.iter().map(|t| t.1 - low).sum();
        finish_round(state, "blocked", by, points);
        return;
    }
    state.turn = (state.turn + 1) % state.order.len();
}

#[derive(Clone, Debug, Deserialize)]
#[serde(tag = "type", rename_all = "lowercase")]
pub enum Action {
    /// Play rack tile `tile` (an index) at cell (x, y), rotated by `rot`.
    Place { tile: usize, x: i32, y: i32, rot: u8 },
    Draw,
    Pass,
    /// Deal the next round.
    Next,
    /// Start a new game once one is over.
    Rematch,
}

pub struct Triominos;

impl Game for Triominos {
    type State = State;
    type Action = Action;
    type Public = Public;
    type Private = Private;

    fn setup(players: &[Player], seed: u64) -> State {
        let order: Vec<String> = players.iter().map(|p| p.pid.clone()).collect();
        let scores: BTreeMap<String, i32> = order.iter().map(|p| (p.clone(), 0)).collect();
        let mut s = State {
            phase: Phase::Play,
            order,
            turn: 0,
            hands: BTreeMap::new(),
            pool: vec![],
            board: vec![],
            round_start: scores.clone(),
            scores,
            draws: 0,
            round: 1,
            seq: 0,
            log: vec![],
            round_end: None,
            winners: vec![],
            rng: Rng::new(seed),
            bots: players.iter().filter(|p| p.bot).map(|p| p.pid.clone()).collect(),
        };
        deal(&mut s);
        s
    }

    fn action(state: &mut State, pid: &str, a: Action) {
        if !state.hands.contains_key(pid) {
            return;
        }
        match (state.phase, a) {
            (Phase::Play, a) if state.current() == pid => match a {
                Action::Place { tile, x, y, rot } => {
                    let Some(t) = state.hands[pid].get(tile).copied() else { return };
                    let Some(f) = fit(state, &t, x, y, rot) else { return };
                    state.hands.get_mut(pid).unwrap().remove(tile);
                    state.board.push(Placed { x, y, v: rotated(&t, rot), by: pid.into() });
                    *state.scores.get_mut(pid).unwrap() += f.points;
                    state.push(Event {
                        seq: 0, by: pid.into(), kind: "place".into(), tile: Some(t), at: Some([x, y]),
                        points: f.points, bridge: f.bridge, hexagons: f.hexagons, opening: f.opening,
                    });
                    if state.hands[pid].is_empty() {
                        let rest: i32 = state.order.iter().filter(|p| *p != pid).map(|p| state.hand_total(p)).sum();
                        finish_round(state, "out", vec![pid.into()], OUT_BONUS + rest);
                    } else {
                        next_turn(state);
                    }
                }
                Action::Draw => {
                    if state.draws >= MAX_DRAWS || state.pool.is_empty() {
                        return;
                    }
                    let t = state.pool.pop().unwrap();
                    state.hands.get_mut(pid).unwrap().push(t);
                    state.draws += 1;
                    *state.scores.get_mut(pid).unwrap() -= DRAW_COST;
                    state.push(Event {
                        seq: 0, by: pid.into(), kind: "draw".into(), tile: None, at: None,
                        points: -DRAW_COST, bridge: false, hexagons: 0, opening: 0,
                    });
                    // Drawing the last tile can leave the whole table stuck.
                    if state.pool.is_empty() && !state.order.iter().any(|p| can_move(state, p)) {
                        next_turn(state);
                    }
                }
                Action::Pass => {
                    if state.draws < MAX_DRAWS && !state.pool.is_empty() {
                        return;
                    }
                    let cost = if state.draws >= MAX_DRAWS { PASS_COST } else { 0 };
                    *state.scores.get_mut(pid).unwrap() -= cost;
                    state.push(Event {
                        seq: 0, by: pid.into(), kind: "pass".into(), tile: None, at: None,
                        points: -cost, bridge: false, hexagons: 0, opening: 0,
                    });
                    next_turn(state);
                }
                _ => {}
            },
            (Phase::Round, Action::Next) => {
                state.round += 1;
                state.log.clear();
                deal(state);
                state.phase = Phase::Play;
            }
            (Phase::Over, Action::Rematch) => {
                state.order.rotate_left(1);
                for v in state.scores.values_mut() {
                    *v = 0;
                }
                state.round = 1;
                state.log.clear();
                state.winners.clear();
                deal(state);
                state.phase = Phase::Play;
            }
            _ => {}
        }
    }

    const BOTS: bool = true;

    /// On its turn: the highest-scoring placement from its own rack
    /// ([`bot_place`]), else draw, else pass. Between rounds it deals the
    /// next one only at a table of bots (people read the round's result
    /// and tap Next); at game over the people pick the rematch.
    fn bot(state: &mut State, pid: &str) -> Option<Action> {
        if !state.hands.contains_key(pid) {
            return None;
        }
        match state.phase {
            Phase::Play if state.current() == pid => Some(match bot_place(state, pid) {
                Some((tile, x, y, rot)) => Action::Place { tile, x, y, rot },
                None if state.draws < MAX_DRAWS && !state.pool.is_empty() => Action::Draw,
                None => Action::Pass,
            }),
            Phase::Round => {
                let all_bots = state.order.iter().all(|p| state.bots.contains(p));
                (all_bots && state.order[0] == pid).then_some(Action::Next)
            }
            _ => None,
        }
    }

    fn public_view(state: &State) -> Public {
        let spots = open_spots(state);
        let players = state
            .order
            .iter()
            .map(|p| Seat { pid: p.clone(), score: state.scores[p], tiles: state.hands[p].len() })
            .collect();
        Public {
            phase: state.phase,
            order: state.order.clone(),
            turn: state.current().to_string(),
            players,
            board: state.board.iter().map(|p| BoardTile { x: p.x, y: p.y, v: p.v, up: up(p.x, p.y), by: p.by.clone() }).collect(),
            spots: spots.iter().enumerate().map(|(i, &[x, y])| Spot { n: i + 1, x, y, up: up(x, y) }).collect(),
            pool: state.pool.len(),
            draws: state.draws,
            max_draws: MAX_DRAWS,
            round: state.round,
            target: TARGET,
            seq: state.seq,
            log: state.log.clone(),
            round_end: state.round_end.clone(),
            winners: state.winners.clone(),
        }
    }

    fn private_view(state: &State, pid: &str) -> Private {
        let public = Self::public_view(state);
        let Some(hand) = state.hands.get(pid) else {
            return Private { public, spectator: true, mine: None };
        };
        let spots = open_spots(state);
        let rack: Vec<RackTile> = hand
            .iter()
            .enumerate()
            .map(|(i, t)| RackTile {
                i,
                v: *t,
                fits: moves_for(state, t, &spots)
                    .into_iter()
                    .map(|(si, x, y, rot, f)| Move {
                        spot: si + 1,
                        x,
                        y,
                        rot,
                        v: rotated(t, rot),
                        up: up(x, y),
                        points: f.points,
                        bridge: f.bridge,
                        hexagons: f.hexagons,
                        opening: f.opening,
                    })
                    .collect(),
            })
            .collect();
        let my_turn = state.phase == Phase::Play && state.current() == pid;
        let can_play = rack.iter().any(|t| !t.fits.is_empty());
        let can_draw = my_turn && state.draws < MAX_DRAWS && !state.pool.is_empty();
        let can_pass = my_turn && (state.draws >= MAX_DRAWS || state.pool.is_empty());
        let pass_cost = if state.draws >= MAX_DRAWS { PASS_COST } else { 0 };
        Private {
            public,
            spectator: false,
            mine: Some(Mine {
                me: pid.into(),
                rack,
                my_turn,
                can_play,
                can_draw,
                can_pass,
                draw_cost: DRAW_COST,
                pass_cost,
            }),
        }
    }
}

// ------------------------------------------------------------------ views

#[derive(Clone, Debug, Serialize)]
pub struct Seat {
    pub pid: String,
    pub score: i32,
    /// How many tiles this player holds (never which).
    pub tiles: usize,
}

#[derive(Clone, Debug, Serialize)]
pub struct BoardTile {
    pub x: i32,
    pub y: i32,
    pub v: Tile,
    pub up: bool,
    pub by: String,
}

#[derive(Clone, Debug, Serialize)]
pub struct Spot {
    /// The number the main screen shows, from 1.
    pub n: usize,
    pub x: i32,
    pub y: i32,
    pub up: bool,
}

#[derive(Clone, Debug, Serialize)]
pub struct Public {
    pub phase: Phase,
    pub order: Vec<String>,
    pub turn: String,
    pub players: Vec<Seat>,
    pub board: Vec<BoardTile>,
    pub spots: Vec<Spot>,
    /// Tiles left in the pool (a count only).
    pub pool: usize,
    pub draws: u8,
    pub max_draws: u8,
    pub round: u32,
    pub target: i32,
    pub seq: u32,
    pub log: Vec<Event>,
    pub round_end: Option<RoundEnd>,
    pub winners: Vec<String>,
}

#[derive(Clone, Debug, Serialize)]
pub struct Move {
    pub spot: usize,
    pub x: i32,
    pub y: i32,
    pub rot: u8,
    /// The tile's numbers as they would land, in corner order.
    pub v: Tile,
    pub up: bool,
    pub points: i32,
    pub bridge: bool,
    pub hexagons: u8,
    pub opening: i32,
}

#[derive(Clone, Debug, Serialize)]
pub struct RackTile {
    pub i: usize,
    pub v: Tile,
    pub fits: Vec<Move>,
}

#[derive(Clone, Debug, Serialize)]
pub struct Mine {
    pub me: String,
    pub rack: Vec<RackTile>,
    pub my_turn: bool,
    pub can_play: bool,
    pub can_draw: bool,
    pub can_pass: bool,
    pub draw_cost: i32,
    pub pass_cost: i32,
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

// ------------------------------------------------------------------- bot

/// The best placement for `pid` from its own rack and the open board:
/// (rack index, x, y, rot) of the highest score, bonuses included, with
/// ties broken at random. None when no tile fits.
pub fn bot_place(state: &mut State, pid: &str) -> Option<(usize, i32, i32, u8)> {
    let spots = open_spots(state);
    let hand = state.hands.get(pid)?.clone();
    let mut best: Option<(i32, (usize, i32, i32, u8))> = None;
    let mut ties = 0;
    for (i, t) in hand.iter().enumerate() {
        for (_, x, y, rot, f) in moves_for(state, t, &spots) {
            let mv = (i, x, y, rot);
            match best {
                Some((b, _)) if f.points < b => {}
                Some((b, _)) if f.points == b => {
                    ties += 1;
                    if state.rng.below(ties + 1) == 0 {
                        best = Some((b, mv));
                    }
                }
                _ => {
                    best = Some((f.points, mv));
                    ties = 0;
                }
            }
        }
    }
    best.map(|(_, mv)| mv)
}

export_game!(Triominos);

#[cfg(test)]
mod tests;
