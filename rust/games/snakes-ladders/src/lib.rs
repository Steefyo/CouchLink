//! Random Snakes & Ladders. The board is generated randomly every game:
//! snakes and ladders never touch or cross. Roll to race from the start to
//! square 100; a six rolls again; overshooting 100 bounces back (or, with the
//! "stay" option, needs an exact roll). Each player has scramble tokens that
//! reshuffle every snake and ladder before their roll, and the board can
//! also auto-scramble every few rounds.
//!
//! The main screen shows the whole board. There is no hidden information except the
//! RNG, so phones get the same table plus their own controls.

use std::collections::BTreeMap;

use couchlink_core::{export_game, Game, Player, Rng};
use serde::{Deserialize, Serialize};

pub const SIZE: u8 = 100;
/// Minimum distance (in cells) between any two snakes or ladders.
const MIN_GAP: f64 = 0.8;
pub const DENSITIES: [u8; 3] = [4, 6, 8];
pub const AUTO_EVERY: [u8; 4] = [0, 2, 3, 5];
pub const MAX_TOKENS: u8 = 3;
const LOG_LEN: usize = 10;
/// A bot spends a scramble token when the leader is this many squares ahead.
pub const BOT_SCRAMBLE_BEHIND: u8 = 30;

// ------------------------------------------------------------------ board

pub fn row_of(s: u8) -> i32 {
    (s as i32 - 1) / 10
}

pub fn col_of(s: u8) -> i32 {
    let r = row_of(s);
    let i = (s as i32 - 1) % 10;
    if r % 2 == 0 { i } else { 9 - i }
}

pub fn square_at(r: i32, c: i32) -> u8 {
    (r * 10 + if r % 2 == 0 { c } else { 9 - c } + 1) as u8
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum Kind {
    Ladder,
    Snake,
}

/// A ladder climbs from `from` up to `to`; a snake's head is at `from` and
/// its tail at `to`.
#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct Jump {
    pub kind: Kind,
    pub from: u8,
    pub to: u8,
}

fn pt(s: u8) -> (f64, f64) {
    (col_of(s) as f64, row_of(s) as f64)
}

fn pt_seg(p: (f64, f64), a: (f64, f64), b: (f64, f64)) -> f64 {
    let (dx, dy) = (b.0 - a.0, b.1 - a.1);
    let l2 = dx * dx + dy * dy;
    let t = if l2 > 0.0 { (((p.0 - a.0) * dx + (p.1 - a.1) * dy) / l2).clamp(0.0, 1.0) } else { 0.0 };
    (p.0 - a.0 - t * dx).hypot(p.1 - a.1 - t * dy)
}

fn cross(o: (f64, f64), a: (f64, f64), b: (f64, f64)) -> f64 {
    (a.0 - o.0) * (b.1 - o.1) - (a.1 - o.1) * (b.0 - o.0)
}

/// Distance between two jumps drawn as straight segments (0 if they cross).
pub fn seg_gap(j1: &Jump, j2: &Jump) -> f64 {
    let (a, b, c, d) = (pt(j1.from), pt(j1.to), pt(j2.from), pt(j2.to));
    if cross(c, d, a) * cross(c, d, b) < 0.0 && cross(a, b, c) * cross(a, b, d) < 0.0 {
        return 0.0;
    }
    pt_seg(a, c, d).min(pt_seg(b, c, d)).min(pt_seg(c, a, b)).min(pt_seg(d, a, b))
}

fn try_board(rng: &mut Rng, snakes: u8, ladders: u8) -> Option<Vec<Jump>> {
    let mut used = [false; SIZE as usize + 1];
    used[1] = true;
    used[SIZE as usize] = true;
    let mut todo: Vec<Kind> = (0..ladders).map(|_| Kind::Ladder).chain((0..snakes).map(|_| Kind::Snake)).collect();
    rng.shuffle(&mut todo);
    let mut list: Vec<Jump> = Vec::new();
    for kind in todo {
        let mut placed = false;
        for _ in 0..300 {
            let from = rng.range(2, 99) as u8;
            let dr = rng.range(1, 5) as i32;
            let dc = rng.range(0, 6) as i32 - 3;
            let r1 = if kind == Kind::Ladder { row_of(from) + dr } else { row_of(from) - dr };
            let c1 = col_of(from) + dc;
            if !(0..=9).contains(&r1) || !(0..=9).contains(&c1) {
                continue;
            }
            let to = square_at(r1, c1);
            if !(2..=99).contains(&to) || (kind == Kind::Snake && from == 99) || used[from as usize] || used[to as usize] {
                continue;
            }
            let j = Jump { kind, from, to };
            if list.iter().any(|o| seg_gap(o, &j) < MIN_GAP) {
                continue;
            }
            used[from as usize] = true;
            used[to as usize] = true;
            list.push(j);
            placed = true;
            break;
        }
        if !placed {
            return None;
        }
    }
    Some(list)
}

/// A random board with `n` snakes and `n` ladders, none touching or
/// crossing, nothing on squares 1 and 100, and no snake on 99.
pub fn random_board(rng: &mut Rng, n: u8) -> Vec<Jump> {
    let mut n = n;
    loop {
        for _ in 0..5000 {
            if let Some(b) = try_board(rng, n, n) {
                return b;
            }
        }
        n -= 1; // never needed in practice; keeps generation total
    }
}

pub fn jump_at(jumps: &[Jump], sq: u8) -> Option<Jump> {
    jumps.iter().find(|j| j.from == sq).copied()
}

// ------------------------------------------------------------------ state

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct Settings {
    /// Snakes (and as many ladders): 4, 6 or 8.
    pub density: u8,
    /// Overshooting 100 bounces back (true) or needs an exact roll (false).
    pub bounce: bool,
    /// Scramble tokens per player.
    pub tokens: u8,
    /// Auto-scramble every N rounds (0 = off).
    pub every: u8,
}

impl Default for Settings {
    fn default() -> Self {
        Settings { density: 6, bounce: true, tokens: 1, every: 0 }
    }
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum Phase {
    Setup,
    Play,
    Over,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq, Default)]
pub struct Seat {
    /// 0 = waiting at the start, off the board.
    pub pos: u8,
    /// Scramble tokens left.
    pub scr: u8,
    /// Times bitten by a snake; the phone vibrates when it goes up.
    pub bites: u32,
    pub climbs: u32,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(tag = "type", rename_all = "lowercase")]
pub enum Event {
    Roll {
        seq: u32,
        by: String,
        roll: u8,
        from: u8,
        /// Squares the token hops through, in order (ends on `landed`).
        path: Vec<u8>,
        landed: u8,
        /// The snake or ladder at `landed`, if any.
        jump: Option<Jump>,
        /// Final square after the jump.
        to: u8,
        bounce: bool,
        stay: bool,
        extra: bool,
        win: bool,
    },
    Scramble {
        seq: u32,
        /// The player who spent a token, or None for an auto-scramble.
        by: Option<String>,
        /// The board before the scramble, so the main screen can animate the change.
        before: Vec<Jump>,
    },
}

impl Event {
    pub fn seq(&self) -> u32 {
        match self {
            Event::Roll { seq, .. } | Event::Scramble { seq, .. } => *seq,
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct State {
    pub phase: Phase,
    pub order: Vec<String>,
    /// The player who picks the settings (first seated).
    pub host: String,
    pub turn: usize,
    pub settings: Settings,
    pub jumps: Vec<Jump>,
    pub seats: BTreeMap<String, Seat>,
    pub round: u32,
    pub scrambles: u32,
    pub winner: Option<String>,
    pub log: Vec<Event>,
    pub seq: u32,
    pub game: u32,
    pub rng: Rng,
}

impl State {
    fn current(&self) -> &str {
        &self.order[self.turn]
    }

    fn push(&mut self, e: Event) {
        self.log.push(e);
        if self.log.len() > LOG_LEN {
            self.log.remove(0);
        }
    }

    fn next_seq(&mut self) -> u32 {
        self.seq += 1;
        self.seq
    }

    fn reset_seats(&mut self) {
        let tokens = self.settings.tokens;
        self.seats = self.order.iter().map(|p| (p.clone(), Seat { scr: tokens, ..Seat::default() })).collect();
    }

    /// Back to square one with a fresh board; `phase` decides whether play starts.
    fn new_board(&mut self, phase: Phase) {
        self.jumps = random_board(&mut self.rng, self.settings.density);
        self.reset_seats();
        self.phase = phase;
        self.turn = 0;
        self.round = 1;
        self.scrambles = 0;
        self.winner = None;
        self.log.clear();
    }

    fn scramble(&mut self, by: Option<String>) {
        let before = std::mem::take(&mut self.jumps);
        self.jumps = random_board(&mut self.rng, self.settings.density);
        self.scrambles += 1;
        let seq = self.next_seq();
        self.push(Event::Scramble { seq, by, before });
    }

    fn roll(&mut self, pid: &str) {
        let roll = self.rng.d6();
        let o = outcome(&self.jumps, self.settings.bounce, self.seats[pid].pos, roll);
        let seat = self.seats.get_mut(pid).unwrap();
        seat.pos = o.to;
        match o.jump.map(|j| j.kind) {
            Some(Kind::Snake) => seat.bites += 1,
            Some(Kind::Ladder) => seat.climbs += 1,
            None => {}
        }
        let win = o.to == SIZE;
        let extra = !win && roll == 6;
        let seq = self.next_seq();
        self.push(Event::Roll {
            seq,
            by: pid.into(),
            roll,
            from: o.from,
            path: o.path,
            landed: o.landed,
            jump: o.jump,
            to: o.to,
            bounce: o.bounce,
            stay: o.stay,
            extra,
            win,
        });
        if win {
            self.phase = Phase::Over;
            self.winner = Some(pid.into());
            return;
        }
        if !extra {
            self.turn = (self.turn + 1) % self.order.len();
            if self.turn == 0 {
                let every = self.settings.every as u32;
                if every > 0 && self.round % every == 0 {
                    self.scramble(None);
                }
                self.round += 1;
            }
        }
    }
}

/// Where a roll takes a token, before it happens.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Outcome {
    pub from: u8,
    pub path: Vec<u8>,
    pub landed: u8,
    pub jump: Option<Jump>,
    pub to: u8,
    pub bounce: bool,
    pub stay: bool,
}

pub fn outcome(jumps: &[Jump], bounce: bool, from: u8, roll: u8) -> Outcome {
    let target = from + roll;
    let (landed, path, bounced, stay) = if target <= SIZE {
        (target, (from + 1..=target).collect(), false, false)
    } else if bounce {
        let landed = 2 * SIZE - target;
        let path = (from + 1..=SIZE).chain((landed..SIZE).rev()).collect();
        (landed, path, true, false)
    } else {
        (from, vec![], false, true)
    };
    let jump = if stay { None } else { jump_at(jumps, landed) };
    let to = jump.map(|j| j.to).unwrap_or(landed);
    Outcome { from, path, landed, jump, to, bounce: bounced, stay }
}

// ---------------------------------------------------------------- actions

#[derive(Clone, Debug, Deserialize)]
#[serde(tag = "type", rename_all = "lowercase")]
pub enum Action {
    /// Host only, before the game: change any of the options.
    Config {
        density: Option<u8>,
        bounce: Option<bool>,
        tokens: Option<u8>,
        every: Option<u8>,
    },
    /// Host only, before the game: draw another board.
    Shuffle,
    /// Host only: start playing on the shown board.
    Start,
    /// Current player: roll the die.
    Roll,
    /// Current player: spend a token to reshuffle the board, then roll.
    Scramble,
    /// Anyone, after the game: same options, new board, next player starts.
    Rematch,
    /// Host only, after the game: back to the options.
    Settings,
}

pub struct SnakesLadders;

impl Game for SnakesLadders {
    type State = State;
    type Action = Action;
    type Public = Public;
    type Private = Private;

    fn setup(players: &[Player], seed: u64) -> State {
        let order: Vec<String> = players.iter().map(|p| p.pid.clone()).collect();
        let mut s = State {
            phase: Phase::Setup,
            host: order.first().cloned().unwrap_or_default(),
            order,
            turn: 0,
            settings: Settings::default(),
            jumps: vec![],
            seats: BTreeMap::new(),
            round: 1,
            scrambles: 0,
            winner: None,
            log: vec![],
            seq: 0,
            game: 1,
            rng: Rng::new(seed),
        };
        s.new_board(Phase::Setup);
        s
    }

    fn action(s: &mut State, pid: &str, a: Action) {
        if !s.seats.contains_key(pid) {
            return;
        }
        let host = s.host == pid;
        match (s.phase, a) {
            (Phase::Setup, Action::Config { density, bounce, tokens, every }) if host => {
                let mut next = s.settings;
                if let Some(d) = density {
                    if !DENSITIES.contains(&d) {
                        return;
                    }
                    next.density = d;
                }
                if let Some(t) = tokens {
                    if t > MAX_TOKENS {
                        return;
                    }
                    next.tokens = t;
                }
                if let Some(e) = every {
                    if !AUTO_EVERY.contains(&e) {
                        return;
                    }
                    next.every = e;
                }
                if let Some(b) = bounce {
                    next.bounce = b;
                }
                let redraw = next.density != s.settings.density;
                s.settings = next;
                if redraw {
                    s.jumps = random_board(&mut s.rng, next.density);
                }
                s.reset_seats();
            }
            (Phase::Setup, Action::Shuffle) if host => {
                s.jumps = random_board(&mut s.rng, s.settings.density);
            }
            (Phase::Setup, Action::Start) if host => {
                s.reset_seats();
                s.phase = Phase::Play;
            }
            (Phase::Play, Action::Roll) if s.current() == pid => s.roll(pid),
            (Phase::Play, Action::Scramble) if s.current() == pid && s.seats[pid].scr > 0 => {
                s.seats.get_mut(pid).unwrap().scr -= 1;
                s.scramble(Some(pid.into()));
                s.roll(pid);
            }
            (Phase::Over, Action::Rematch) => {
                s.order.rotate_left(1); // the next player starts
                s.game += 1;
                s.new_board(Phase::Play);
            }
            (Phase::Over, Action::Settings) if host => {
                s.game += 1;
                s.new_board(Phase::Setup);
            }
            _ => {}
        }
    }

    const BOTS: bool = true;

    /// Starts the game with the options as they are when it holds the host
    /// seat, then rolls; spends a scramble token only when it is far behind
    /// the leader. After the game the people choose what comes next.
    fn bot(s: &mut State, pid: &str) -> Option<Action> {
        let me = s.seats.get(pid)?;
        match s.phase {
            Phase::Setup if s.host == pid => Some(Action::Start),
            Phase::Play if s.current() == pid => {
                let lead = s.seats.values().map(|x| x.pos).max().unwrap_or(0);
                if me.scr > 0 && lead >= me.pos + BOT_SCRAMBLE_BEHIND {
                    Some(Action::Scramble)
                } else {
                    Some(Action::Roll)
                }
            }
            _ => None,
        }
    }

    fn public_view(s: &State) -> Public {
        Public {
            phase: s.phase,
            order: s.order.clone(),
            host: s.host.clone(),
            turn: s.order.get(s.turn).cloned().unwrap_or_default(),
            settings: s.settings,
            jumps: s.jumps.clone(),
            seats: s.seats.clone(),
            round: s.round,
            scrambles: s.scrambles,
            winner: s.winner.clone(),
            log: s.log.clone(),
            seq: s.seq,
            game: s.game,
        }
    }

    fn private_view(s: &State, pid: &str) -> Private {
        let public = Self::public_view(s);
        let Some(seat) = s.seats.get(pid) else {
            return Private { public, spectator: true, mine: None };
        };
        let my_turn = s.phase == Phase::Play && s.current() == pid;
        let outcomes = (1..=6)
            .map(|roll| {
                let o = outcome(&s.jumps, s.settings.bounce, seat.pos, roll);
                let effect = if o.to == SIZE {
                    "win"
                } else if let Some(j) = o.jump {
                    if j.kind == Kind::Snake { "snake" } else { "ladder" }
                } else if o.stay {
                    "stay"
                } else if o.bounce {
                    "bounce"
                } else {
                    "move"
                };
                Choice { roll, to: o.to, effect: effect.into() }
            })
            .collect();
        Private {
            public,
            spectator: false,
            mine: Some(Mine {
                me: pid.into(),
                is_host: s.host == pid,
                my_turn,
                can_roll: my_turn,
                can_scramble: my_turn && seat.scr > 0,
                pos: seat.pos,
                scr: seat.scr,
                bites: seat.bites,
                climbs: seat.climbs,
                outcomes,
            }),
        }
    }
}

// ------------------------------------------------------------------ views

#[derive(Clone, Debug, Serialize)]
pub struct Public {
    pub phase: Phase,
    pub order: Vec<String>,
    pub host: String,
    pub turn: String,
    pub settings: Settings,
    pub jumps: Vec<Jump>,
    pub seats: BTreeMap<String, Seat>,
    pub round: u32,
    pub scrambles: u32,
    pub winner: Option<String>,
    pub log: Vec<Event>,
    pub seq: u32,
    pub game: u32,
}

/// What one die face would do for this player right now.
#[derive(Clone, Debug, Serialize)]
pub struct Choice {
    pub roll: u8,
    pub to: u8,
    /// "move", "ladder", "snake", "bounce", "stay" or "win".
    pub effect: String,
}

#[derive(Clone, Debug, Serialize)]
pub struct Mine {
    pub me: String,
    pub is_host: bool,
    pub my_turn: bool,
    pub can_roll: bool,
    pub can_scramble: bool,
    pub pos: u8,
    pub scr: u8,
    pub bites: u32,
    pub climbs: u32,
    pub outcomes: Vec<Choice>,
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

export_game!(SnakesLadders);

#[cfg(test)]
mod tests {
    use super::*;
    use couchlink_core::{json_action, json_private_view, json_public_view, json_setup, players};
    use serde_json::{json, Value};

    fn act(s: &mut State, pid: &str, a: Value) {
        SnakesLadders::action(s, pid, serde_json::from_value(a).unwrap());
    }

    fn fresh(n: usize) -> State {
        SnakesLadders::setup(&players(n), 42)
    }

    fn playing(n: usize) -> State {
        let mut s = fresh(n);
        act(&mut s, "a", json!({"type": "start"}));
        s
    }

    fn last_roll(s: &State) -> (String, u8, u8, u8, bool) {
        for e in s.log.iter().rev() {
            if let Event::Roll { by, roll, from, to, extra, .. } = e {
                return (by.clone(), *roll, *from, *to, *extra);
            }
        }
        panic!("no roll yet");
    }

    fn board_ok(b: &[Jump], n: usize) {
        assert_eq!(b.iter().filter(|j| j.kind == Kind::Snake).count(), n);
        assert_eq!(b.iter().filter(|j| j.kind == Kind::Ladder).count(), n);
        let mut used = std::collections::HashSet::new();
        for j in b {
            assert!((2..=99).contains(&j.from) && (2..=99).contains(&j.to), "{j:?}");
            assert!(used.insert(j.from) && used.insert(j.to), "squares shared: {j:?}");
            match j.kind {
                Kind::Ladder => assert!(row_of(j.to) > row_of(j.from)),
                Kind::Snake => {
                    assert!(row_of(j.to) < row_of(j.from));
                    assert_ne!(j.from, 99);
                }
            }
            let dr = (row_of(j.to) - row_of(j.from)).abs();
            let dc = (col_of(j.to) - col_of(j.from)).abs();
            assert!((1..=5).contains(&dr) && dc <= 3, "{j:?}");
        }
        for (i, x) in b.iter().enumerate() {
            for y in &b[i + 1..] {
                assert!(seg_gap(x, y) >= MIN_GAP, "{x:?} too close to {y:?}");
            }
        }
    }

    #[test]
    fn squares_snake_back_and_forth() {
        assert_eq!((row_of(1), col_of(1)), (0, 0));
        assert_eq!((row_of(10), col_of(10)), (0, 9));
        assert_eq!((row_of(11), col_of(11)), (1, 9));
        assert_eq!((row_of(20), col_of(20)), (1, 0));
        assert_eq!((row_of(100), col_of(100)), (9, 0));
        for s in 1..=100u8 {
            assert_eq!(square_at(row_of(s), col_of(s)), s);
        }
    }

    #[test]
    fn random_boards_follow_the_constraints() {
        let mut rng = Rng::new(5);
        for &d in &DENSITIES {
            for _ in 0..150 {
                board_ok(&random_board(&mut rng, d), d as usize);
            }
        }
    }

    #[test]
    fn crossing_segments_have_no_gap() {
        // Ladder (col 1, row 0) -> (col 3, row 3); snake (col 1, row 3) -> (col 3, row 0).
        let l = Jump { kind: Kind::Ladder, from: 2, to: 37 };
        let s = Jump { kind: Kind::Snake, from: 39, to: 4 };
        assert_eq!(seg_gap(&l, &s), 0.0);
        let far = Jump { kind: Kind::Snake, from: 90, to: 71 };
        assert!(seg_gap(&l, &far) > 3.0);
    }

    #[test]
    fn setup_starts_with_options_and_a_preview_board() {
        let s = fresh(3);
        assert_eq!(s.phase, Phase::Setup);
        assert_eq!(s.order, vec!["a", "b", "c"]);
        assert_eq!(s.host, "a");
        assert_eq!(s.settings, Settings::default());
        board_ok(&s.jumps, 6);
        assert!(s.seats.values().all(|x| x.pos == 0 && x.scr == 1));
    }

    #[test]
    fn only_the_host_changes_options_and_bad_values_are_ignored() {
        let mut s = fresh(2);
        act(&mut s, "b", json!({"type": "config", "density": 8}));
        assert_eq!(s.settings.density, 6);
        act(&mut s, "b", json!({"type": "start"}));
        assert_eq!(s.phase, Phase::Setup);
        act(&mut s, "a", json!({"type": "config", "density": 7}));
        assert_eq!(s.settings.density, 6);
        act(&mut s, "a", json!({"type": "config", "tokens": 9}));
        assert_eq!(s.settings.tokens, 1);
        act(&mut s, "a", json!({"type": "config", "every": 4}));
        assert_eq!(s.settings.every, 0);
        act(&mut s, "a", json!({"type": "config", "density": 8, "bounce": false, "tokens": 3, "every": 2}));
        assert_eq!(s.settings, Settings { density: 8, bounce: false, tokens: 3, every: 2 });
        board_ok(&s.jumps, 8);
        assert!(s.seats.values().all(|x| x.scr == 3));
        let before = s.jumps.clone();
        act(&mut s, "a", json!({"type": "shuffle"}));
        assert_ne!(s.jumps, before);
        act(&mut s, "a", json!({"type": "start"}));
        assert_eq!(s.phase, Phase::Play);
        // No more config once playing.
        act(&mut s, "a", json!({"type": "config", "density": 4}));
        assert_eq!(s.settings.density, 8);
    }

    #[test]
    fn rolling_before_the_start_or_out_of_turn_changes_nothing() {
        let mut s = fresh(2);
        act(&mut s, "a", json!({"type": "roll"}));
        assert!(s.log.is_empty());
        let mut s = playing(3);
        act(&mut s, "b", json!({"type": "roll"}));
        act(&mut s, "zz", json!({"type": "roll"}));
        act(&mut s, "a", json!({"type": "rematch"}));
        assert!(s.log.is_empty());
        assert_eq!(s.turn, 0);
        assert_eq!(s.seq, 0);
    }

    #[test]
    fn turns_rotate_and_six_rolls_again() {
        let mut s = playing(3);
        let mut saw_six = false;
        for _ in 0..60 {
            if s.phase != Phase::Play {
                break;
            }
            let cur = s.order[s.turn].clone();
            let round = s.round;
            act(&mut s, &cur, json!({"type": "roll"}));
            let (by, roll, from, to, extra) = last_roll(&s);
            assert_eq!(by, cur);
            assert!((1..=6).contains(&roll));
            assert_eq!(s.seats[&cur].pos, to);
            assert!(from < 100);
            if s.phase == Phase::Over {
                break;
            }
            if roll == 6 {
                saw_six = true;
                assert!(extra);
                assert_eq!(s.order[s.turn], cur, "a six rolls again");
            } else {
                assert!(!extra);
                let i = s.order.iter().position(|p| *p == cur).unwrap();
                assert_eq!(s.turn, (i + 1) % 3);
                if i == 2 {
                    assert_eq!(s.round, round + 1);
                }
            }
        }
        assert!(saw_six, "60 rolls without a six is very unlikely with this seed");
    }

    fn rig(s: &mut State, pid: &str, pos: u8, jumps: Vec<Jump>) {
        s.jumps = jumps;
        s.seats.get_mut(pid).unwrap().pos = pos;
    }

    #[test]
    fn outcomes_walk_bounce_and_stay() {
        let jumps = vec![
            Jump { kind: Kind::Ladder, from: 4, to: 25 },
            Jump { kind: Kind::Snake, from: 97, to: 78 },
        ];
        let o = outcome(&jumps, true, 0, 4);
        assert_eq!(o.path, vec![1, 2, 3, 4]);
        assert_eq!((o.landed, o.to), (4, 25));
        let o = outcome(&jumps, true, 98, 5); // 99, 100, back to 99, 98, 97
        assert_eq!(o.path, vec![99, 100, 99, 98, 97]);
        assert!(o.bounce);
        assert_eq!((o.landed, o.to), (97, 78));
        let o = outcome(&jumps, true, 95, 5);
        assert_eq!((o.to, o.bounce), (100, false));
        let o = outcome(&jumps, false, 98, 5);
        assert!(o.stay);
        assert_eq!((o.path.len(), o.to), (0, 98));
        let o = outcome(&jumps, false, 98, 2);
        assert_eq!(o.to, 100);
    }

    #[test]
    fn snakes_bite_and_ladders_climb() {
        // Find a seed position whose next roll we can predict.
        let mut s = playing(2);
        let mut probe = s.rng.clone();
        let roll = probe.d6();
        let land = 10 + roll;
        rig(&mut s, "a", 10, vec![Jump { kind: Kind::Snake, from: land, to: 2 }]);
        act(&mut s, "a", json!({"type": "roll"}));
        assert_eq!(s.seats["a"].pos, 2);
        assert_eq!(s.seats["a"].bites, 1);
        match s.log.last().unwrap() {
            Event::Roll { jump: Some(j), landed, .. } => {
                assert_eq!(j.kind, Kind::Snake);
                assert_eq!(*landed, land);
            }
            e => panic!("{e:?}"),
        }

        let cur = s.order[s.turn].clone();
        let mut probe = s.rng.clone();
        let roll = probe.d6();
        rig(&mut s, &cur, 30, vec![Jump { kind: Kind::Ladder, from: 30 + roll, to: 88 }]);
        act(&mut s, &cur, json!({"type": "roll"}));
        assert_eq!(s.seats[&cur].pos, 88);
        assert_eq!(s.seats[&cur].climbs, 1);
    }

    #[test]
    fn exact_finish_wins_and_ends_the_game() {
        let mut s = playing(2);
        let roll = s.rng.clone().d6();
        rig(&mut s, "a", 100 - roll, vec![]);
        act(&mut s, "a", json!({"type": "roll"}));
        assert_eq!(s.phase, Phase::Over);
        assert_eq!(s.winner.as_deref(), Some("a"));
        assert_eq!(s.seats["a"].pos, 100);
        let (_, _, _, _, extra) = last_roll(&s);
        assert!(!extra, "no extra roll after winning, even on a six");
        // Nothing moves after the end.
        act(&mut s, "b", json!({"type": "roll"}));
        assert_eq!(s.seats["b"].pos, 0);
    }

    #[test]
    fn scramble_spends_a_token_reshuffles_and_rolls() {
        let mut s = playing(2);
        let before = s.jumps.clone();
        act(&mut s, "b", json!({"type": "scramble"}));
        assert_eq!(s.seats["b"].scr, 1, "out of turn");
        act(&mut s, "a", json!({"type": "scramble"}));
        assert_eq!(s.seats["a"].scr, 0);
        assert_eq!(s.scrambles, 1);
        assert_ne!(s.jumps, before);
        board_ok(&s.jumps, 6);
        assert!(matches!(&s.log[0], Event::Scramble { by: Some(p), before: b, .. } if p == "a" && *b == before));
        assert!(matches!(&s.log[1], Event::Roll { by, .. } if by == "a"));
        // Out of tokens: scrambling does nothing (if it is a's turn again).
        if s.order[s.turn] == "a" {
            let n = s.log.len();
            act(&mut s, "a", json!({"type": "scramble"}));
            assert_eq!(s.log.len(), n);
        }
    }

    #[test]
    fn auto_scramble_every_n_rounds() {
        let mut s = fresh(2);
        act(&mut s, "a", json!({"type": "config", "every": 2}));
        act(&mut s, "a", json!({"type": "start"}));
        while s.round < 3 && s.phase == Phase::Play {
            let cur = s.order[s.turn].clone();
            act(&mut s, &cur, json!({"type": "roll"}));
        }
        if s.phase == Phase::Play {
            assert_eq!(s.scrambles, 1);
            assert!(s.log.iter().any(|e| matches!(e, Event::Scramble { by: None, .. })));
        }
    }

    #[test]
    fn full_game_then_rematch_and_settings() {
        for seed in 0..20 {
            let mut s = SnakesLadders::setup(&players(4), seed);
            act(&mut s, "a", json!({"type": "start"}));
            let mut rolls = 0;
            while s.phase == Phase::Play {
                let cur = s.order[s.turn].clone();
                act(&mut s, &cur, json!({"type": "roll"}));
                rolls += 1;
                assert!(rolls < 5000, "game never ended");
                assert!(s.seats.values().all(|x| x.pos <= 100));
            }
            let w = s.winner.clone().unwrap();
            assert_eq!(s.seats[&w].pos, 100);
            assert_eq!(s.seats.values().filter(|x| x.pos == 100).count(), 1);
            let seq = s.seq;

            act(&mut s, "c", json!({"type": "rematch"}));
            assert_eq!(s.phase, Phase::Play);
            assert_eq!(s.order, vec!["b", "c", "d", "a"], "next player starts");
            assert!(s.seats.values().all(|x| x.pos == 0 && x.scr == 1));
            assert!(s.log.is_empty() && s.winner.is_none() && s.round == 1);
            assert_eq!(s.seq, seq, "seq keeps counting so screens never replay");
            assert_eq!(s.game, 2);

            while s.phase == Phase::Play {
                let cur = s.order[s.turn].clone();
                act(&mut s, &cur, json!({"type": "roll"}));
            }
            act(&mut s, "b", json!({"type": "settings"}));
            assert_eq!(s.phase, Phase::Over, "only the host goes back to the options");
            act(&mut s, "a", json!({"type": "settings"}));
            assert_eq!(s.phase, Phase::Setup);
        }
    }

    #[test]
    fn six_players_supported() {
        let mut s = SnakesLadders::setup(&players(6), 3);
        act(&mut s, "a", json!({"type": "start"}));
        for _ in 0..30 {
            if s.phase != Phase::Play {
                break;
            }
            let cur = s.order[s.turn].clone();
            act(&mut s, &cur, json!({"type": "roll"}));
        }
        assert!(s.seats.values().filter(|x| x.pos > 0).count() >= 5);
    }

    #[test]
    fn log_is_capped() {
        let mut s = playing(2);
        for _ in 0..40 {
            if s.phase != Phase::Play {
                break;
            }
            let cur = s.order[s.turn].clone();
            act(&mut s, &cur, json!({"type": "roll"}));
        }
        assert!(s.log.len() <= LOG_LEN);
        assert_eq!(s.log.last().unwrap().seq(), s.seq);
    }

    #[test]
    fn public_view_holds_no_hidden_information() {
        let mut s = playing(3);
        act(&mut s, "a", json!({"type": "roll"}));
        let v = serde_json::to_value(SnakesLadders::public_view(&s)).unwrap();
        assert!(v.get("rng").is_none());
        let text = v.to_string();
        // The RNG state is the only secret: it would predict every roll.
        let rng_state = serde_json::to_value(&s.rng).unwrap()["s"].to_string();
        assert!(!text.contains("\"rng\""));
        assert!(!text.contains(&rng_state));
        assert!(!text.contains("outcomes") && !text.contains("can_roll"));
        assert_eq!(v["jumps"].as_array().unwrap().len(), 12);
        assert_eq!(v["seats"].as_object().unwrap().len(), 3);
    }

    #[test]
    fn private_view_has_controls_and_spectators_get_none() {
        let s = playing(2);
        let a = serde_json::to_value(SnakesLadders::private_view(&s, "a")).unwrap();
        assert_eq!(a["me"], "a");
        assert_eq!(a["my_turn"], true);
        assert_eq!(a["can_roll"], true);
        assert_eq!(a["can_scramble"], true);
        assert_eq!(a["is_host"], true);
        assert_eq!(a["outcomes"].as_array().unwrap().len(), 6);
        assert!(a.get("rng").is_none() && a.get("spectator").is_none());
        let b = serde_json::to_value(SnakesLadders::private_view(&s, "b")).unwrap();
        assert_eq!(b["my_turn"], false);
        assert_eq!(b["can_scramble"], false);
        assert_eq!(b["is_host"], false);
        let z = serde_json::to_value(SnakesLadders::private_view(&s, "zz")).unwrap();
        assert_eq!(z["spectator"], true);
        assert!(z.get("outcomes").is_none() && z.get("me").is_none());
        // Outcomes match what the roll actually does.
        let mut s2 = s.clone();
        let roll = s2.rng.clone().d6();
        let want = a["outcomes"][roll as usize - 1]["to"].as_u64().unwrap() as u8;
        act(&mut s2, "a", json!({"type": "roll"}));
        assert_eq!(s2.seats["a"].pos, want);
    }

    #[test]
    fn json_bridge_round_trip() {
        let st = json_setup::<SnakesLadders>(r#"[{"pid":"a","name":"A","color":"blue"},{"pid":"b"}]"#, 9).unwrap();
        let st = json_action::<SnakesLadders>(&st, "a", r#"{"type":"config","bounce":false}"#).unwrap();
        let st = json_action::<SnakesLadders>(&st, "a", r#"{"type":"start"}"#).unwrap();
        let st = json_action::<SnakesLadders>(&st, "a", r#"{"type":"roll"}"#).unwrap();
        assert!(json_action::<SnakesLadders>(&st, "a", r#"{"type":"nonsense"}"#).is_err());
        let state: State = serde_json::from_str(&st).unwrap();
        assert_eq!(serde_json::to_string(&state).unwrap(), st, "state survives a round trip");
        let pv: Value = serde_json::from_str(&json_public_view::<SnakesLadders>(&st).unwrap()).unwrap();
        assert_eq!(pv["phase"], "play");
        assert_eq!(pv["settings"]["bounce"], false);
        assert_eq!(pv["log"][0]["type"], "roll");
        let me: Value = serde_json::from_str(&json_private_view::<SnakesLadders>(&st, "b").unwrap()).unwrap();
        assert_eq!(me["me"], "b");
    }

    // ---- bots

    #[test]
    fn bots_play_whole_games_at_every_table_size() {
        for n in 2..=6 {
            for seed in 0..10 {
                let mut s = SnakesLadders::setup(&players(n), seed);
                let pids = s.order.clone();
                let steps = couchlink_core::bot_playout::<SnakesLadders>(&mut s, &pids, 20_000);
                assert_eq!(s.phase, Phase::Over, "n {n} seed {seed}: stalled after {steps} steps");
                let w = s.winner.clone().unwrap();
                assert_eq!(s.seats[&w].pos, SIZE);
                // Game over: the bots leave the rematch to people.
                for p in &pids {
                    assert!(SnakesLadders::bot(&mut s, p).is_none());
                }
            }
        }
    }

    #[test]
    fn bots_play_with_every_option() {
        for (seed, (bounce, tokens, every)) in [(true, 3, 2), (false, 2, 3), (false, 0, 5)].into_iter().enumerate() {
            let mut s = fresh(4);
            act(&mut s, "a", json!({"type": "config", "density": 8, "bounce": bounce, "tokens": tokens, "every": every}));
            s.rng = Rng::new(seed as u64);
            let pids = s.order.clone();
            couchlink_core::bot_playout::<SnakesLadders>(&mut s, &pids, 20_000);
            assert_eq!(s.phase, Phase::Over);
            assert_eq!(s.settings.density, 8, "the bot host starts with the options as set");
        }
    }

    #[test]
    fn only_the_host_bot_starts_and_bots_wait_their_turn() {
        let mut s = fresh(3);
        for p in ["b", "c", "zz"] {
            assert!(SnakesLadders::bot(&mut s, p).is_none());
        }
        assert!(matches!(SnakesLadders::bot(&mut s, "a"), Some(Action::Start)));
        act(&mut s, "a", json!({"type": "start"}));
        for p in ["b", "c"] {
            let json = serde_json::to_string(&s).unwrap();
            assert!(couchlink_core::json_bot_step::<SnakesLadders>(&json, p).unwrap().is_none());
        }
        assert!(matches!(SnakesLadders::bot(&mut s, "a"), Some(Action::Roll)));
    }

    #[test]
    fn bot_scrambles_only_when_far_behind() {
        let mut s = playing(2);
        s.seats.get_mut("b").unwrap().pos = 20;
        s.seats.get_mut("a").unwrap().pos = 5;
        assert!(matches!(SnakesLadders::bot(&mut s, "a"), Some(Action::Roll)));
        s.seats.get_mut("b").unwrap().pos = 60;
        assert!(matches!(SnakesLadders::bot(&mut s, "a"), Some(Action::Scramble)));
        let json = serde_json::to_string(&s).unwrap();
        let next: State = serde_json::from_str(&couchlink_core::json_bot_step::<SnakesLadders>(&json, "a").unwrap().unwrap()).unwrap();
        assert_eq!(next.seats["a"].scr, 0);
        assert_eq!(next.scrambles, 1);
        // No token left: roll.
        s.seats.get_mut("a").unwrap().scr = 0;
        assert!(matches!(SnakesLadders::bot(&mut s, "a"), Some(Action::Roll)));
    }
}
