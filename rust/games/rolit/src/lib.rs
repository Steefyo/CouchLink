//! Rolit. An 8×8 tray starts with four balls in the middle (red, yellow,
//! green, blue). On your turn you place a ball of your colour on an empty
//! square touching any ball (diagonals count). Every straight line of other
//! colours closed off by one of your balls rolls over to your colour. If any
//! capture is possible you must capture; otherwise any touching square will
//! do. When the tray is full the colour with the most balls wins.
//!
//! Nothing is hidden, so the main screen and every phone see the same table. Phones
//! also get the current player's legal squares with the balls each one flips.

use std::collections::BTreeMap;

use couchlink_core::{export_game, Game, Player, Rng};
use serde::{Deserialize, Serialize};

pub const SIZE: i32 = 8;
pub const CELLS: usize = 64;
pub const EMPTY: i8 = -1;
/// Ball colours by index.
pub const COLORS: [&str; 4] = ["red", "yellow", "green", "blue"];
/// A player who loses at least this many balls in one move gets a buzz.
pub const BIG_LOSS: u32 = 3;

const DIRS: [(i32, i32); 8] = [(-1, -1), (-1, 0), (-1, 1), (0, -1), (0, 1), (1, -1), (1, 0), (1, 1)];

// ------------------------------------------------------------------ board

/// The opening tray: d4 red, e4 yellow, e5 green, d5 blue.
pub fn start_board() -> Vec<i8> {
    let mut b = vec![EMPTY; CELLS];
    b[27] = 0;
    b[28] = 1;
    b[36] = 2;
    b[35] = 3;
    b
}

fn at(r: i32, c: i32) -> Option<usize> {
    (r >= 0 && c >= 0 && r < SIZE && c < SIZE).then(|| (r * SIZE + c) as usize)
}

/// Whether an empty square touches any ball, diagonals included.
pub fn touches(board: &[i8], i: usize) -> bool {
    let (r, c) = ((i as i32) / SIZE, (i as i32) % SIZE);
    DIRS.iter().any(|&(dr, dc)| at(r + dr, c + dc).is_some_and(|j| board[j] != EMPTY))
}

/// The balls that roll over if `color` is placed on `i`.
pub fn flips(board: &[i8], i: usize, color: i8) -> Vec<u8> {
    let (r0, c0) = ((i as i32) / SIZE, (i as i32) % SIZE);
    let mut out = Vec::new();
    for (dr, dc) in DIRS {
        let mut line = Vec::new();
        let (mut r, mut c) = (r0 + dr, c0 + dc);
        while let Some(j) = at(r, c) {
            let v = board[j];
            if v == EMPTY {
                break;
            }
            if v == color {
                out.extend(line.iter().copied());
                break;
            }
            line.push(j as u8);
            r += dr;
            c += dc;
        }
    }
    out.sort_unstable();
    out
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct Move {
    pub at: u8,
    pub flips: Vec<u8>,
}

/// Legal moves for a colour and whether they are captures. If any square
/// captures, only capturing squares are legal; otherwise every empty square
/// touching a ball is.
pub fn legal_moves(board: &[i8], color: i8) -> (Vec<Move>, bool) {
    let mut touching = Vec::new();
    let mut capturing = Vec::new();
    for i in 0..CELLS {
        if board[i] != EMPTY || !touches(board, i) {
            continue;
        }
        let f = flips(board, i, color);
        if f.is_empty() {
            touching.push(Move { at: i as u8, flips: f });
        } else {
            capturing.push(Move { at: i as u8, flips: f });
        }
    }
    if capturing.is_empty() { (touching, false) } else { (capturing, true) }
}

pub fn counts(board: &[i8]) -> [u32; 4] {
    let mut n = [0; 4];
    for &v in board {
        if v >= 0 {
            n[v as usize] += 1;
        }
    }
    n
}

/// The ball colour a CouchLink player colour leans towards.
fn preferred(color: &str) -> Option<u8> {
    match color {
        "red" | "pink" => Some(0),
        "yellow" | "orange" => Some(1),
        "green" | "teal" => Some(2),
        "blue" | "purple" => Some(3),
        _ => None,
    }
}

/// Gives every seat a ball colour, matching their CouchLink colour where it
/// can. Two players take a diagonal pair (red + green or yellow + blue), as
/// in the boxed game; the other two colours stay on the tray as neutrals.
pub fn assign_colors(players: &[Player]) -> Vec<u8> {
    let prefs: Vec<Option<u8>> = players.iter().map(|p| preferred(&p.color)).collect();
    if players.len() == 2 {
        let fits = |pair: [u8; 2]| prefs.iter().filter(|p| p.is_some_and(|x| pair.contains(&x))).count();
        let pair = if fits([1, 3]) > fits([0, 2]) { [1, 3] } else { [0, 2] };
        let swap = prefs[0] == Some(pair[1]) || prefs[1] == Some(pair[0]);
        return if swap { vec![pair[1], pair[0]] } else { pair.to_vec() };
    }
    let mut out: Vec<Option<u8>> = vec![None; players.len()];
    let mut used = [false; 4];
    for (i, p) in prefs.iter().enumerate() {
        if let Some(x) = *p {
            if !used[x as usize] {
                used[x as usize] = true;
                out[i] = Some(x);
            }
        }
    }
    out.into_iter()
        .enumerate()
        .map(|(i, x)| {
            x.unwrap_or_else(|| {
                // Wrap past 4 only for out-of-range tables; the lobby caps it at 4.
                let free = (0..4u8).find(|&k| !used[k as usize]).unwrap_or((i % 4) as u8);
                used[free as usize] = true;
                free
            })
        })
        .collect()
}

// ------------------------------------------------------------------ state

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum Phase {
    Play,
    Over,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct Last {
    pub seq: u32,
    pub by: String,
    pub color: u8,
    pub at: u8,
    /// The balls that rolled over, and their colours before the move.
    pub flipped: Vec<u8>,
    pub from: Vec<i8>,
    /// How many balls each seated player lost.
    pub lost: BTreeMap<String, u32>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct State {
    pub phase: Phase,
    pub order: Vec<String>,
    /// Ball colour of each seat, parallel to `order`.
    pub colors: Vec<u8>,
    pub board: Vec<i8>,
    pub turn: usize,
    /// Seat that moved first this round.
    pub first: usize,
    pub last: Option<Last>,
    pub seq: u32,
    /// Bumped when a player loses `BIG_LOSS` or more balls at once.
    pub buzz: BTreeMap<String, u32>,
    pub winners: Vec<String>,
    pub round: u32,
    pub rng: Rng,
}

impl State {
    fn seat(&self, pid: &str) -> Option<usize> {
        self.order.iter().position(|p| p == pid)
    }
    fn owner(&self, color: i8) -> Option<&String> {
        self.colors.iter().position(|&c| c as i8 == color).map(|i| &self.order[i])
    }
    fn turn_color(&self) -> i8 {
        self.colors[self.turn] as i8
    }
    fn new_round(&mut self, first: usize) {
        self.phase = Phase::Play;
        self.board = start_board();
        self.first = first;
        self.turn = first;
        self.last = None;
        self.winners.clear();
    }
}

fn winners(state: &State) -> Vec<String> {
    let n = counts(&state.board);
    let best = state.colors.iter().map(|&c| n[c as usize]).max().unwrap_or(0);
    state.order.iter().zip(&state.colors).filter(|(_, &c)| n[c as usize] == best).map(|(p, _)| p.clone()).collect()
}

#[derive(Clone, Debug, Deserialize)]
#[serde(tag = "type", rename_all = "lowercase")]
pub enum Action {
    /// Place a ball on square `at` (row * 8 + column).
    Place { at: i64 },
    /// Start a new game on the same table once this one is over.
    Rematch,
}

pub struct Rolit;

impl Game for Rolit {
    type State = State;
    type Action = Action;
    type Public = Public;
    type Private = Private;

    fn setup(players: &[Player], seed: u64) -> State {
        let mut rng = Rng::new(seed);
        let order: Vec<String> = players.iter().map(|p| p.pid.clone()).collect();
        let colors = assign_colors(players);
        let first = if order.is_empty() { 0 } else { rng.below(order.len()) };
        let buzz = order.iter().map(|p| (p.clone(), 0)).collect();
        let mut s = State {
            phase: Phase::Play,
            order,
            colors,
            board: start_board(),
            turn: first,
            first,
            last: None,
            seq: 0,
            buzz,
            winners: vec![],
            round: 1,
            rng,
        };
        s.new_round(first);
        s
    }

    fn action(state: &mut State, pid: &str, a: Action) {
        let Some(seat) = state.seat(pid) else { return };
        match (state.phase, a) {
            (Phase::Play, Action::Place { at }) => {
                if seat != state.turn || !(0..CELLS as i64).contains(&at) {
                    return;
                }
                let color = state.turn_color();
                let (moves, _) = legal_moves(&state.board, color);
                let Some(m) = moves.into_iter().find(|m| m.at as i64 == at) else { return };
                let from: Vec<i8> = m.flips.iter().map(|&j| state.board[j as usize]).collect();
                let mut lost: BTreeMap<String, u32> = BTreeMap::new();
                for &c in &from {
                    if let Some(owner) = state.owner(c).cloned() {
                        *lost.entry(owner).or_default() += 1;
                    }
                }
                for (who, &n) in &lost {
                    if n >= BIG_LOSS {
                        *state.buzz.entry(who.clone()).or_default() += 1;
                    }
                }
                state.board[m.at as usize] = color;
                for &j in &m.flips {
                    state.board[j as usize] = color;
                }
                state.seq += 1;
                state.last = Some(Last {
                    seq: state.seq, by: pid.into(), color: color as u8, at: m.at, flipped: m.flips, from, lost,
                });
                if state.board.iter().all(|&v| v != EMPTY) {
                    state.phase = Phase::Over;
                    state.winners = winners(state);
                } else {
                    state.turn = (state.turn + 1) % state.order.len();
                }
            }
            (Phase::Over, Action::Rematch) => {
                let next = (state.first + 1) % state.order.len();
                state.new_round(next);
                state.round += 1;
            }
            _ => {}
        }
    }

    const BOTS: bool = true;

    /// On its turn, places the ball [`bot_square`] picks; otherwise (and
    /// once the tray is full) it waits, so people pick the rematch.
    fn bot(state: &mut State, pid: &str) -> Option<Action> {
        let seat = state.seat(pid)?;
        if state.phase != Phase::Play || seat != state.turn {
            return None;
        }
        bot_square(state).map(|at| Action::Place { at: at as i64 })
    }

    fn public_view(state: &State) -> Public {
        let n = counts(&state.board);
        let seats = state
            .order
            .iter()
            .zip(&state.colors)
            .map(|(pid, &color)| SeatView { pid: pid.clone(), color, count: n[color as usize] })
            .collect();
        let playing = state.phase == Phase::Play;
        let (moves, capture) = if playing { legal_moves(&state.board, state.turn_color()) } else { (vec![], false) };
        Public {
            phase: state.phase,
            order: state.order.clone(),
            seats,
            board: state.board.clone(),
            turn: playing.then(|| state.order[state.turn].clone()),
            turn_color: playing.then(|| state.colors[state.turn]),
            moves: moves.iter().map(|m| m.at).collect(),
            capture,
            empty: state.board.iter().filter(|&&v| v == EMPTY).count(),
            last: state.last.clone(),
            winners: state.winners.clone(),
            round: state.round,
        }
    }

    fn private_view(state: &State, pid: &str) -> Private {
        let public = Self::public_view(state);
        let Some(seat) = state.seat(pid) else {
            return Private { public, spectator: true, mine: None };
        };
        let color = state.colors[seat];
        let my_turn = state.phase == Phase::Play && seat == state.turn;
        let legal = if my_turn { legal_moves(&state.board, color as i8).0 } else { vec![] };
        Private {
            public,
            spectator: false,
            mine: Some(Mine { me: pid.into(), color, my_turn, legal, buzz: state.buzz.get(pid).copied().unwrap_or(0) }),
        }
    }
}

// ------------------------------------------------------------------ views

#[derive(Clone, Debug, Serialize)]
pub struct SeatView {
    pub pid: String,
    pub color: u8,
    pub count: u32,
}

#[derive(Clone, Debug, Serialize)]
pub struct Public {
    pub phase: Phase,
    pub order: Vec<String>,
    pub seats: Vec<SeatView>,
    /// 64 squares, row by row: -1 empty, else a ball colour 0..=3.
    pub board: Vec<i8>,
    pub turn: Option<String>,
    pub turn_color: Option<u8>,
    /// The current player's legal squares.
    pub moves: Vec<u8>,
    /// Whether those squares capture (if not, no capture was possible).
    pub capture: bool,
    pub empty: usize,
    pub last: Option<Last>,
    pub winners: Vec<String>,
    pub round: u32,
}

#[derive(Clone, Debug, Serialize)]
pub struct Mine {
    pub me: String,
    pub color: u8,
    pub my_turn: bool,
    /// On your turn: every legal square with the balls it would flip.
    pub legal: Vec<Move>,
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

// ------------------------------------------------------------------- bot

const CORNERS: [usize; 4] = [0, 7, 56, 63];

fn is_corner(i: usize) -> bool {
    CORNERS.contains(&i)
}

/// For a square diagonally next to a corner, that corner.
fn x_square_corner(i: usize) -> Option<usize> {
    match i {
        9 => Some(0),
        14 => Some(7),
        49 => Some(56),
        54 => Some(63),
        _ => None,
    }
}

/// The square the player to move should take: the most balls rolled, a big
/// bonus for a corner, a penalty for handing any opponent a corner on their
/// next turn or for sitting diagonally next to an empty corner, and a coin
/// toss between equal moves.
pub fn bot_square(state: &mut State) -> Option<u8> {
    let color = state.turn_color();
    let others: Vec<i8> = state.colors.iter().map(|&c| c as i8).filter(|&c| c != color).collect();
    let (moves, _) = legal_moves(&state.board, color);
    let mut best: Option<(i32, u8)> = None;
    for m in &moves {
        let at = m.at as usize;
        let mut score = 10 * m.flips.len() as i32;
        let edge = at % 8 == 0 || at % 8 == 7 || at < 8 || at >= 56;
        if is_corner(at) {
            score += 60;
        } else if edge {
            score += 4;
        }
        if x_square_corner(at).is_some_and(|c| state.board[c] == EMPTY) {
            score -= 15;
        }
        let mut board = state.board.clone();
        board[at] = color;
        for &j in &m.flips {
            board[j as usize] = color;
        }
        let gives_corner = others.iter().any(|&c| {
            let (theirs, capture) = legal_moves(&board, c);
            capture && theirs.iter().any(|t| is_corner(t.at as usize))
        });
        if gives_corner {
            score -= 45;
        }
        let score = score * 4 + state.rng.below(4) as i32;
        if best.is_none_or(|(b, _)| score > b) {
            best = Some((score, m.at));
        }
    }
    best.map(|(_, at)| at)
}

export_game!(Rolit);

#[cfg(test)]
mod tests {
    use super::*;
    use couchlink_core::{json_action, json_private_view, json_public_view, json_setup, players};
    use serde_json::{json, Value};

    fn sq(name: &str) -> i64 {
        // "d4" -> column d, row 4 (rows numbered from the top, as on the main screen).
        let b = name.as_bytes();
        ((b[1] - b'1') as i64) * 8 + (b[0] - b'a') as i64
    }

    fn act(s: &mut State, pid: &str, a: Value) {
        Rolit::action(s, pid, serde_json::from_value(a).unwrap());
    }

    fn place(s: &mut State, pid: &str, at: i64) {
        act(s, pid, json!({"type": "place", "at": at}));
    }

    fn table(n: usize, colors: &[&str]) -> Vec<Player> {
        let mut ps = players(n);
        for (p, c) in ps.iter_mut().zip(colors) {
            p.color = c.to_string();
        }
        ps
    }

    /// A game where seat 0 ("a") moves first.
    fn fresh(n: usize) -> State {
        let mut s = Rolit::setup(&players(n), 1);
        s.new_round(0);
        s
    }

    fn current(s: &State) -> String {
        s.order[s.turn].clone()
    }

    #[test]
    fn opening_tray_has_four_balls_in_the_middle() {
        let s = fresh(4);
        assert_eq!(s.board[sq("d4") as usize], 0);
        assert_eq!(s.board[sq("e4") as usize], 1);
        assert_eq!(s.board[sq("e5") as usize], 2);
        assert_eq!(s.board[sq("d5") as usize], 3);
        assert_eq!(s.board.iter().filter(|&&v| v != EMPTY).count(), 4);
        assert_eq!(s.phase, Phase::Play);
        assert_eq!(s.round, 1);
    }

    #[test]
    fn seats_get_distinct_colours() {
        for n in 2..=4 {
            let s = Rolit::setup(&players(n), 5);
            let mut c = s.colors.clone();
            c.sort();
            c.dedup();
            assert_eq!(c.len(), n);
            assert_eq!(s.order.len(), n);
        }
        // Without colour hints two players play red and green, like the boxed game.
        assert_eq!(Rolit::setup(&players(2), 5).colors, vec![0, 2]);
        assert_eq!(Rolit::setup(&players(3), 5).colors, vec![0, 1, 2]);
    }

    #[test]
    fn colours_follow_player_colours() {
        assert_eq!(assign_colors(&table(2, &["blue", "yellow"])), vec![3, 1]);
        assert_eq!(assign_colors(&table(2, &["green", "orange"])), vec![2, 0], "diagonal pair, green kept");
        assert_eq!(assign_colors(&table(2, &["purple", "blue"])), vec![3, 1]);
        assert_eq!(assign_colors(&table(3, &["blue", "red", "teal"])), vec![3, 0, 2]);
        assert_eq!(assign_colors(&table(4, &["blue", "purple", "red", "pink"])), vec![3, 1, 0, 2]);
    }

    #[test]
    fn first_player_is_drawn_from_the_rng() {
        let firsts: std::collections::BTreeSet<usize> = (0..40).map(|seed| Rolit::setup(&players(4), seed).turn).collect();
        assert!(firsts.len() > 1);
        let s = Rolit::setup(&players(3), 9);
        assert_eq!(s.turn, s.first);
    }

    #[test]
    fn flips_follow_straight_lines_closed_by_your_colour() {
        let b = start_board();
        // Red on f4 encloses yellow e4 against red d4.
        assert_eq!(flips(&b, sq("f4") as usize, 0), vec![sq("e4") as u8]);
        // Red on f6 encloses green e5 diagonally.
        assert_eq!(flips(&b, sq("f6") as usize, 0), vec![sq("e5") as u8]);
        // Red on c4 encloses nothing.
        assert!(flips(&b, sq("c4") as usize, 0).is_empty());
        // A line that runs into an empty square or the edge captures nothing.
        let mut b2 = vec![EMPTY; CELLS];
        b2[0] = 1;
        b2[1] = 1;
        assert!(flips(&b2, 2, 0).is_empty());
    }

    #[test]
    fn flips_in_several_directions_and_long_lines() {
        let mut b = vec![EMPTY; CELLS];
        // Row 1: R Y G B _  -> red on e1 flips three.
        b[0] = 0;
        b[1] = 1;
        b[2] = 2;
        b[3] = 3;
        // Column e: e3 red, e2 blue -> red on e1 also flips e2.
        b[sq("e3") as usize] = 0;
        b[sq("e2") as usize] = 3;
        let f = flips(&b, sq("e1") as usize, 0);
        assert_eq!(f, vec![1, 2, 3, sq("e2") as u8]);
    }

    #[test]
    fn must_capture_when_possible() {
        let s = fresh(4);
        let (moves, capture) = legal_moves(&s.board, 0);
        assert!(capture);
        assert!(moves.iter().all(|m| !m.flips.is_empty()));
        assert!(moves.iter().any(|m| m.at as i64 == sq("f4")));
        // c4 touches d4 but captures nothing, so it is not allowed now.
        assert!(moves.iter().all(|m| m.at as i64 != sq("c4")));
        let mut s2 = s.clone();
        place(&mut s2, "a", sq("c4"));
        assert_eq!(s2.board, s.board, "non-capturing move refused while a capture exists");
    }

    #[test]
    fn any_touching_square_when_no_capture_exists() {
        let mut b = vec![EMPTY; CELLS];
        b[sq("d4") as usize] = 0;
        let (moves, capture) = legal_moves(&b, 1);
        assert!(!capture);
        let mut at: Vec<i64> = moves.iter().map(|m| m.at as i64).collect();
        at.sort();
        let mut want = vec![sq("c3"), sq("d3"), sq("e3"), sq("c4"), sq("e4"), sq("c5"), sq("d5"), sq("e5")];
        want.sort();
        assert_eq!(at, want);

        let mut s = fresh(2);
        s.board = b;
        s.turn = 1; // b plays green: no green ball on the tray, so no capture
        place(&mut s, "b", sq("a1"));
        assert_eq!(s.board[0], EMPTY, "squares not touching a ball are refused");
        place(&mut s, "b", sq("c3"));
        assert_eq!(s.board[sq("c3") as usize], 2);
        assert_eq!(s.turn, 0);
    }

    #[test]
    fn placing_flips_and_passes_the_turn_in_seat_order() {
        let mut s = fresh(3);
        assert_eq!(current(&s), "a");
        place(&mut s, "a", sq("f4"));
        assert_eq!(s.board[sq("f4") as usize], 0);
        assert_eq!(s.board[sq("e4") as usize], 0, "yellow rolled over to red");
        let last = s.last.clone().unwrap();
        assert_eq!(last.by, "a");
        assert_eq!(last.flipped, vec![sq("e4") as u8]);
        assert_eq!(last.from, vec![1]);
        assert_eq!(last.lost.get("b"), Some(&1), "b plays yellow");
        assert_eq!(last.seq, 1);
        assert_eq!(current(&s), "b");
        let (m, _) = legal_moves(&s.board, 1);
        place(&mut s, "b", m[0].at as i64);
        assert_eq!(current(&s), "c");
        let (m, _) = legal_moves(&s.board, 2);
        place(&mut s, "c", m[0].at as i64);
        assert_eq!(current(&s), "a");
        assert_eq!(s.seq, 3);
    }

    #[test]
    fn neutral_balls_count_for_nobody_but_can_be_captured() {
        let mut s = fresh(2); // a red, b green; yellow and blue are neutral
        place(&mut s, "a", sq("f4"));
        let last = s.last.clone().unwrap();
        assert!(last.lost.is_empty(), "yellow belongs to no one");
        let v = serde_json::to_value(Rolit::public_view(&s)).unwrap();
        assert_eq!(v["seats"][0]["count"], 3);
        assert_eq!(v["seats"][1]["count"], 1);
    }

    #[test]
    fn illegal_and_out_of_turn_actions_change_nothing() {
        let s = fresh(2);
        let snapshot = serde_json::to_string(&s).unwrap();
        let mut t = s.clone();
        place(&mut t, "b", sq("f4")); // not b's turn
        place(&mut t, "zz", sq("f4")); // not seated
        place(&mut t, "a", sq("d4")); // occupied
        place(&mut t, "a", -1);
        place(&mut t, "a", 64);
        place(&mut t, "a", 9999);
        place(&mut t, "a", sq("a1")); // not touching
        act(&mut t, "a", json!({"type": "rematch"})); // game not over
        assert_eq!(serde_json::to_string(&t).unwrap(), snapshot);
    }

    #[test]
    fn a_big_loss_buzzes_the_loser() {
        let mut s = fresh(2); // a red (0), b green (2)
        let mut b = vec![EMPTY; CELLS];
        b[0] = 0;
        b[1] = 2;
        b[2] = 2;
        b[3] = 2;
        b[8] = 2;
        s.board = b;
        place(&mut s, "a", 4);
        assert_eq!(s.last.as_ref().unwrap().lost.get("b"), Some(&3));
        assert_eq!(s.buzz["b"], 1);
        assert_eq!(s.buzz["a"], 0);
        let v = serde_json::to_value(Rolit::private_view(&s, "b")).unwrap();
        assert_eq!(v["buzz"], 1);
    }

    fn play_out(s: &mut State) -> usize {
        let mut moves = 0;
        while s.phase == Phase::Play {
            let pid = current(s);
            let me = serde_json::to_value(Rolit::private_view(s, &pid)).unwrap();
            assert_eq!(me["my_turn"], true);
            let legal = me["legal"].as_array().unwrap();
            assert!(!legal.is_empty(), "a legal move always exists while the tray has room");
            // Greedy: take the move flipping the most balls.
            let best = legal.iter().max_by_key(|m| m["flips"].as_array().unwrap().len()).unwrap();
            place(s, &pid, best["at"].as_i64().unwrap());
            moves += 1;
            assert!(moves <= 60);
        }
        moves
    }

    #[test]
    fn full_game_ends_when_the_tray_is_full() {
        for n in 2..=4 {
            let mut s = Rolit::setup(&players(n), 11 + n as u64);
            assert_eq!(play_out(&mut s), 60);
            assert_eq!(s.phase, Phase::Over);
            assert!(s.board.iter().all(|&v| v != EMPTY));
            let v = serde_json::to_value(Rolit::public_view(&s)).unwrap();
            let seats = v["seats"].as_array().unwrap();
            let best = seats.iter().map(|x| x["count"].as_u64().unwrap()).max().unwrap();
            let want: Vec<&str> =
                seats.iter().filter(|x| x["count"].as_u64().unwrap() == best).map(|x| x["pid"].as_str().unwrap()).collect();
            let got: Vec<&str> = v["winners"].as_array().unwrap().iter().map(|x| x.as_str().unwrap()).collect();
            assert_eq!(got, want);
            assert!(v["turn"].is_null());
            assert!(v["moves"].as_array().unwrap().is_empty());
            if n == 4 {
                assert_eq!(seats.iter().map(|x| x["count"].as_u64().unwrap()).sum::<u64>(), 64);
            }
            // No more moves once it's over.
            let before = s.board.clone();
            let p0 = s.order[0].clone();
            place(&mut s, &p0, 0);
            assert_eq!(s.board, before);
        }
    }

    /// 31 red, 32 green, h8 empty; g8, h7 and g7 are red.
    fn last_square() -> Vec<i8> {
        let mut b = vec![2i8; CELLS];
        for v in b.iter_mut().take(28) {
            *v = 0;
        }
        for i in [54, 55, 62] {
            b[i] = 0;
        }
        b[63] = EMPTY;
        b
    }

    #[test]
    fn a_tie_is_shared() {
        let mut s = fresh(2);
        s.board = last_square();
        assert_eq!(counts(&s.board), [31, 0, 32, 0]);
        // Every line from h8 starts with a red ball, so red flips nothing: 32 all.
        assert!(flips(&s.board, 63, 0).is_empty());
        place(&mut s, "a", 63);
        assert_eq!(s.phase, Phase::Over);
        assert_eq!(s.winners, vec!["a".to_string(), "b".to_string()]);
    }

    #[test]
    fn most_balls_wins() {
        let mut s = fresh(2);
        s.board = last_square();
        s.turn = 1;
        place(&mut s, "b", 63); // green rolls g8 (f8 is green), h7 and g7
        assert_eq!(s.phase, Phase::Over);
        assert_eq!(s.winners, vec!["b".to_string()]);
        assert!(counts(&s.board)[2] > 32);
    }

    #[test]
    fn rematch_resets_and_rotates_the_first_player() {
        let mut s = Rolit::setup(&players(3), 4);
        let first = s.first;
        play_out(&mut s);
        act(&mut s, "zz", json!({"type": "rematch"}));
        assert_eq!(s.phase, Phase::Over, "spectators can't restart");
        act(&mut s, "b", json!({"type": "rematch"}));
        assert_eq!(s.phase, Phase::Play);
        assert_eq!(s.board, start_board());
        assert_eq!(s.round, 2);
        assert_eq!(s.first, (first + 1) % 3);
        assert_eq!(s.turn, s.first);
        assert!(s.last.is_none());
        assert!(s.winners.is_empty());
    }

    #[test]
    fn phones_get_legal_moves_with_flips_only_on_their_turn() {
        let s = fresh(2);
        let a = serde_json::to_value(Rolit::private_view(&s, "a")).unwrap();
        assert_eq!(a["me"], "a");
        assert_eq!(a["color"], 0);
        assert_eq!(a["my_turn"], true);
        let legal = a["legal"].as_array().unwrap();
        assert!(!legal.is_empty());
        let f4 = legal.iter().find(|m| m["at"] == sq("f4")).unwrap();
        assert_eq!(f4["flips"], json!([sq("e4")]));
        assert_eq!(a["moves"].as_array().unwrap().len(), legal.len());
        let b = serde_json::to_value(Rolit::private_view(&s, "b")).unwrap();
        assert_eq!(b["my_turn"], false);
        assert!(b["legal"].as_array().unwrap().is_empty());
        let spect = serde_json::to_value(Rolit::private_view(&s, "zz")).unwrap();
        assert_eq!(spect["spectator"], true);
        assert!(spect.get("legal").is_none());
        assert!(spect.get("me").is_none());
        assert_eq!(spect["board"].as_array().unwrap().len(), 64);
    }

    #[test]
    fn public_view_holds_no_hidden_or_private_data() {
        let mut s = fresh(3);
        place(&mut s, "a", sq("f4"));
        let v = serde_json::to_value(Rolit::public_view(&s)).unwrap();
        let text = v.to_string();
        for k in ["rng", "buzz", "legal", "\"me\"", "my_turn", "spectator"] {
            assert!(!text.contains(k), "public view leaks {k}");
        }
        assert_eq!(v["board"].as_array().unwrap().len(), 64);
        assert_eq!(v["turn"], "b");
        assert_eq!(v["turn_color"], 1);
        assert_eq!(v["empty"], 59);
        // Rolit has no secrets: the public view is the private view minus that phone's extras.
        let mut p = serde_json::to_value(Rolit::private_view(&s, "b")).unwrap();
        for k in ["me", "color", "my_turn", "legal", "buzz"] {
            p.as_object_mut().unwrap().remove(k);
        }
        assert_eq!(p, v);
    }

    #[test]
    fn json_bridge_round_trip() {
        let st = json_setup::<Rolit>(r#"[{"pid":"a","name":"A","color":"red"},{"pid":"b","color":"green"}]"#, 3).unwrap();
        let mut s: State = serde_json::from_str(&st).unwrap();
        s.new_round(0);
        let st = serde_json::to_string(&s).unwrap();
        let st = json_action::<Rolit>(&st, "a", &format!(r#"{{"type":"place","at":{}}}"#, sq("f4"))).unwrap();
        assert!(json_action::<Rolit>(&st, "a", r#"{"type":"nonsense"}"#).is_err());
        assert!(json_action::<Rolit>(&st, "a", r#"{"type":"place"}"#).is_err());
        let pv: Value = serde_json::from_str(&json_public_view::<Rolit>(&st).unwrap()).unwrap();
        assert_eq!(pv["board"][sq("e4") as usize], 0);
        assert_eq!(pv["turn"], "b");
        let me: Value = serde_json::from_str(&json_private_view::<Rolit>(&st, "b").unwrap()).unwrap();
        assert_eq!(me["my_turn"], true);
        assert_eq!(me["color"], 2);
        let back: State = serde_json::from_str(&st).unwrap();
        assert_eq!(serde_json::to_string(&back).unwrap(), st);
    }

    // ---------------------------------------------------------------- bots

    /// Plays bots until nobody acts, checking every bot action changes something.
    fn checked_playout(s: &mut State, max: usize) -> usize {
        let pids = s.order.clone();
        let mut steps = 0;
        loop {
            let mut acted = false;
            for pid in &pids {
                if let Some(a) = Rolit::bot(s, pid) {
                    let before = serde_json::to_string(&*s).unwrap();
                    Rolit::action(s, pid, a);
                    assert_ne!(serde_json::to_string(&*s).unwrap(), before, "bot {pid} stalled");
                    steps += 1;
                    acted = true;
                }
            }
            if !acted || steps >= max {
                return steps;
            }
        }
    }

    #[test]
    fn bots_play_whole_games() {
        for n in 2..=4 {
            for seed in 0..6 {
                let mut s = Rolit::setup(&players(n), seed);
                let mut other = s.clone();
                let steps = checked_playout(&mut s, 200);
                assert_eq!(s.phase, Phase::Over, "{n} players seed {seed}");
                assert_eq!(steps, 60, "one ball per empty square");
                assert!(!s.winners.is_empty());
                let pids = other.order.clone();
                couchlink_core::bot_playout::<Rolit>(&mut other, &pids, 200);
                assert_eq!(other.phase, Phase::Over);
            }
        }
    }

    #[test]
    fn bot_waits_for_its_turn() {
        let mut s = fresh(3);
        let json = serde_json::to_string(&s).unwrap();
        assert!(couchlink_core::json_bot_step::<Rolit>(&json, "b").unwrap().is_none());
        assert!(Rolit::bot(&mut s, "c").is_none());
        assert!(Rolit::bot(&mut s, "zz").is_none());
        assert!(matches!(Rolit::bot(&mut s, "a"), Some(Action::Place { .. })));
        // A full tray: the people pick the rematch.
        let pids = s.order.clone();
        couchlink_core::bot_playout::<Rolit>(&mut s, &pids, 200);
        assert_eq!(s.phase, Phase::Over);
        assert!(pids.iter().all(|p| Rolit::bot(&mut s, p).is_none()));
    }

    /// A two-player tray with only the given balls; Red ("a") to move.
    fn tray(red: &[&str], green: &[&str]) -> State {
        let mut s = fresh(2);
        s.board = vec![EMPTY; CELLS];
        for c in red {
            s.board[sq(c) as usize] = s.colors[0] as i8;
        }
        for c in green {
            s.board[sq(c) as usize] = s.colors[1] as i8;
        }
        s
    }

    #[test]
    fn bot_takes_a_corner() {
        // a1 rolls one ball (b2); c5 would roll three (d5 e5 f5).
        let mut s = tray(&["c3", "g5"], &["b2", "d5", "e5", "f5"]);
        let (moves, _) = legal_moves(&s.board, s.colors[0] as i8);
        assert!(moves.iter().any(|m| m.at as i64 == sq("c5") && m.flips.len() == 3));
        for seed in 0..10 {
            s.rng = Rng::new(seed);
            assert_eq!(bot_square(&mut s), Some(sq("a1") as u8), "seed {seed}");
        }
    }

    #[test]
    fn bot_rolls_the_most_balls() {
        // c4 rolls d4; c5 rolls d5 e5 f5.
        let mut s = tray(&["e4", "g5"], &["d4", "d5", "e5", "f5"]);
        for seed in 0..10 {
            s.rng = Rng::new(seed);
            assert_eq!(bot_square(&mut s), Some(sq("c5") as u8), "seed {seed}");
        }
    }

    #[test]
    fn bot_does_not_hand_out_corners() {
        // c3 rolls d3, but then b2 c3 are red next to green d4 and Green
        // takes a1. g6 rolls f6 just as well and gives nothing away.
        let mut s = tray(&["b2", "e3", "e6"], &["d3", "d4", "f6"]);
        let (moves, _) = legal_moves(&s.board, s.colors[0] as i8);
        assert!(moves.iter().any(|m| m.at as i64 == sq("c3")));
        assert!(moves.iter().any(|m| m.at as i64 == sq("g6")));
        for seed in 0..10 {
            s.rng = Rng::new(seed);
            assert_ne!(bot_square(&mut s).map(|x| x as i64), Some(sq("c3")), "seed {seed}");
        }
    }
}
