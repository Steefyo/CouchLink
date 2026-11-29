//! Ludo, played by the rules of Mensch ärgere dich nicht.
//!
//! Every player has four pawns in a yard. A 6 brings a pawn out onto that
//! player's start square; pawns then run clockwise once round the 40-square
//! track and up their own 4-square home column. Landing on an opponent's pawn
//! knocks it back to its yard; you may never land on your own pawn, nor jump
//! over your own pawns inside the home column, and the home column needs the
//! exact count. A 6 always rolls again. With no pawn on the track (and the
//! home column packed tight) you get three tries to roll a 6. The first with
//! all four pawns home wins; the others play on for the places.
//!
//! Moves are never forced beyond "you must move if you can": on a 6 you may
//! bring a pawn out or move another one, and capturing is optional.
//!
//! There is no hidden information except the RNG, so the main screen sees everything,
//! including the legal moves of the player whose turn it is.

use std::collections::BTreeMap;

use couchlink_core::{export_game, Game, Player, Rng};
use serde::{Deserialize, Serialize};

/// Squares on the shared track.
pub const TRACK: i8 = 40;
/// Squares in each home column.
pub const HOME: i8 = 4;
/// Progress of the last home square.
pub const LAST: i8 = TRACK + HOME - 1;
/// A pawn in its yard.
pub const YARD: i8 = -1;
pub const PAWNS: usize = 4;
const LOG_LEN: usize = 12;

/// Board quarters used by 2, 3 and 4 players (2 players sit opposite).
pub fn slots(n: usize) -> &'static [u8] {
    match n {
        0..=2 => &[0, 2],
        3 => &[0, 1, 2],
        _ => &[0, 1, 2, 3],
    }
}

/// Absolute track square (0..40) of a pawn `progress` steps from the start
/// of quarter `slot`, or None off the track (yard or home column).
pub fn abs_square(slot: u8, progress: i8) -> Option<i8> {
    (0..TRACK).contains(&progress).then(|| (slot as i8 * 10 + progress) % TRACK)
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum Phase {
    Play,
    Over,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct Seat {
    /// Board quarter 0..4: where the yard, start square and home column are.
    pub slot: u8,
    /// Progress of each pawn: -1 in the yard, 0..=39 on the track counted
    /// from the start square, 40..=43 in the home column.
    pub pawns: [i8; PAWNS],
    /// Finishing place (1 = winner) once all four pawns are home.
    pub place: Option<u8>,
    /// Opponent pawns this player knocked out.
    pub captures: u32,
    /// Times this player's pawns were knocked out (the phone buzzes when it goes up).
    pub knocked: u32,
}

impl Seat {
    fn new(slot: u8) -> Self {
        Seat { slot, pawns: [YARD; PAWNS], place: None, captures: 0, knocked: 0 }
    }

    pub fn home_count(&self) -> usize {
        self.pawns.iter().filter(|&&p| p >= TRACK).count()
    }

    pub fn done(&self) -> bool {
        self.home_count() == PAWNS
    }

    /// No pawn on the track and the home column packed at the far end, so no
    /// roll but a 6 could move anything: the player gets three tries.
    pub fn three_tries(&self) -> bool {
        if self.pawns.iter().any(|&p| (0..TRACK).contains(&p)) {
            return false;
        }
        let k = self.home_count() as i8;
        (0..k).all(|i| self.pawns.contains(&(LAST - i)))
    }
}

/// One legal move for the current roll.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct Move {
    pub pawn: u8,
    pub from: i8,
    pub to: i8,
    /// "out" (yard to start square), "move" (along the track), "home" (into
    /// the home column) or "up" (further up the home column).
    pub kind: String,
    /// The opponent whose pawn this move knocks out.
    pub capture: Option<String>,
    /// This move brings the player's last pawn home.
    pub finish: bool,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct Knock {
    pub pid: String,
    pub pawn: u8,
    pub from: i8,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(tag = "type", rename_all = "lowercase")]
pub enum Event {
    Roll {
        seq: u32,
        by: String,
        roll: u8,
        /// How many legal moves the roll gave.
        moves: usize,
        /// The try number (1..=3) when rolling for a 6 with everyone at home, else 0.
        #[serde(rename = "try")]
        try_no: u8,
        /// No move: the same player rolls again (a 6, or tries left).
        again: bool,
        /// No move and no tries left: the turn passes.
        pass: bool,
    },
    Move {
        seq: u32,
        by: String,
        pawn: u8,
        roll: u8,
        from: i8,
        to: i8,
        kind: String,
        capture: Option<Knock>,
        /// All four of this player's pawns are home now.
        finish: bool,
        place: Option<u8>,
        /// A 6: the same player rolls again.
        extra: bool,
        /// The game ended with this move.
        over: bool,
    },
}

impl Event {
    pub fn seq(&self) -> u32 {
        match self {
            Event::Roll { seq, .. } | Event::Move { seq, .. } => *seq,
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct State {
    pub phase: Phase,
    pub order: Vec<String>,
    pub seats: BTreeMap<String, Seat>,
    pub turn: usize,
    /// Who started this game (a rematch moves it on one seat).
    pub starter: usize,
    /// The roll waiting for a move, if any.
    pub rolled: Option<u8>,
    /// Tries used this turn while rolling for a 6.
    pub tries: u8,
    /// Pids in finishing order.
    pub finished: Vec<String>,
    pub turns: u32,
    pub log: Vec<Event>,
    pub seq: u32,
    pub game: u32,
    pub rng: Rng,
}

impl State {
    pub fn current(&self) -> &str {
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

    fn reset(&mut self) {
        let sl = slots(self.order.len());
        self.seats = self.order.iter().enumerate().map(|(i, p)| (p.clone(), Seat::new(sl[i % sl.len()]))).collect();
        self.phase = Phase::Play;
        self.turn = self.starter % self.order.len().max(1);
        self.rolled = None;
        self.tries = 0;
        self.finished.clear();
        self.turns = 1;
        self.log.clear();
    }

    /// The pid of the opponent pawn standing on absolute track square `sq`.
    fn pawn_at(&self, sq: i8) -> Option<(String, u8)> {
        for (pid, seat) in &self.seats {
            for (i, &p) in seat.pawns.iter().enumerate() {
                if abs_square(seat.slot, p) == Some(sq) {
                    return Some((pid.clone(), i as u8));
                }
            }
        }
        None
    }

    /// Every legal move for `pid` with `roll`. Pawns in the yard all make the
    /// same move, so only the first of them is offered.
    pub fn legal(&self, pid: &str, roll: u8) -> Vec<Move> {
        let Some(seat) = self.seats.get(pid) else { return vec![] };
        let roll = roll as i8;
        let mut out = vec![];
        let mut yard_offered = false;
        for (i, &p) in seat.pawns.iter().enumerate() {
            let to = if p == YARD {
                if roll != 6 || yard_offered {
                    continue;
                }
                yard_offered = true;
                0
            } else {
                p + roll
            };
            if to > LAST || seat.pawns.contains(&to) {
                continue;
            }
            // No jumping over your own pawns inside the home column.
            if to >= TRACK && seat.pawns.iter().any(|&q| q >= TRACK && q > p && q < to) {
                continue;
            }
            let capture = abs_square(seat.slot, to)
                .and_then(|sq| self.pawn_at(sq))
                .filter(|(owner, _)| owner != pid)
                .map(|(owner, _)| owner);
            let kind = if p == YARD {
                "out"
            } else if p >= TRACK {
                "up"
            } else if to >= TRACK {
                "home"
            } else {
                "move"
            };
            let finish = to >= TRACK && seat.home_count() + usize::from(p < TRACK) == PAWNS;
            out.push(Move { pawn: i as u8, from: p, to, kind: kind.into(), capture, finish });
        }
        out
    }

    /// The legal moves for the roll that is waiting, if any.
    pub fn pending_moves(&self) -> Vec<Move> {
        match (self.phase, self.rolled) {
            (Phase::Play, Some(r)) => self.legal(self.current(), r),
            _ => vec![],
        }
    }

    fn advance(&mut self) {
        self.rolled = None;
        self.tries = 0;
        let n = self.order.len();
        for k in 1..=n {
            let t = (self.turn + k) % n;
            if self.seats[&self.order[t]].place.is_none() {
                self.turn = t;
                self.turns += 1;
                return;
            }
        }
    }

    fn roll(&mut self, pid: &str) {
        let eligible = self.seats[pid].three_tries();
        if eligible {
            self.tries += 1;
        }
        let roll = self.rng.d6();
        let moves = self.legal(pid, roll).len();
        let try_no = if eligible { self.tries } else { 0 };
        let (mut again, mut pass) = (false, false);
        if moves > 0 {
            self.rolled = Some(roll);
        } else if roll == 6 || (eligible && self.tries < 3) {
            again = true;
            if roll == 6 {
                self.tries = 0;
            }
        } else {
            pass = true;
        }
        let seq = self.next_seq();
        self.push(Event::Roll { seq, by: pid.into(), roll, moves, try_no, again, pass });
        if pass {
            self.advance();
        }
    }

    fn apply(&mut self, pid: &str, m: Move, roll: u8) {
        let capture = m.capture.as_ref().map(|owner| {
            let sq = abs_square(self.seats[pid].slot, m.to).unwrap();
            let victim = self.seats.get_mut(owner).unwrap();
            let i = (0..PAWNS).find(|&i| abs_square(victim.slot, victim.pawns[i]) == Some(sq)).unwrap();
            let from = victim.pawns[i];
            victim.pawns[i] = YARD;
            victim.knocked += 1;
            Knock { pid: owner.clone(), pawn: i as u8, from }
        });
        let seat = self.seats.get_mut(pid).unwrap();
        seat.pawns[m.pawn as usize] = m.to;
        if capture.is_some() {
            seat.captures += 1;
        }
        let mut place = None;
        if seat.done() && seat.place.is_none() {
            let p = self.finished.len() as u8 + 1;
            self.seats.get_mut(pid).unwrap().place = Some(p);
            self.finished.push(pid.into());
            place = Some(p);
        }
        // The game ends when one player (or none) is still playing.
        let left: Vec<String> = self.order.iter().filter(|p| self.seats[*p].place.is_none()).cloned().collect();
        let over = left.len() <= 1;
        if over {
            for p in left {
                let n = self.finished.len() as u8 + 1;
                self.seats.get_mut(&p).unwrap().place = Some(n);
                self.finished.push(p);
            }
            self.phase = Phase::Over;
            self.rolled = None;
        }
        let extra = !over && roll == 6 && place.is_none();
        let seq = self.next_seq();
        self.push(Event::Move {
            seq,
            by: pid.into(),
            pawn: m.pawn,
            roll,
            from: m.from,
            to: m.to,
            kind: m.kind,
            capture,
            finish: m.finish,
            place,
            extra,
            over,
        });
        if over {
            return;
        }
        if extra {
            self.rolled = None;
            self.tries = 0;
        } else {
            self.advance();
        }
    }
}

// ---------------------------------------------------------------- actions

#[derive(Clone, Debug, Deserialize)]
#[serde(tag = "type", rename_all = "lowercase")]
pub enum Action {
    /// Current player: roll the die.
    Roll,
    /// Current player, after a roll: move this pawn.
    Move { pawn: u8 },
    /// Anyone seated, after the game: play again, the next player starts.
    Rematch,
}

pub struct Ludo;

// ------------------------------------------------------------------- bots

/// Opponent pawns that could reach absolute square `sq` with one roll.
fn threats(s: &State, me: &str, sq: i8) -> usize {
    let mut n = 0;
    for (pid, seat) in &s.seats {
        if pid == me {
            continue;
        }
        for &p in &seat.pawns {
            if let Some(a) = abs_square(seat.slot, p) {
                let d = (sq - a).rem_euclid(TRACK);
                if (1..=6).contains(&d) && p + d < TRACK {
                    n += 1;
                }
            }
        }
        // A pawn waiting in a yard threatens that player's start square.
        if seat.pawns.contains(&YARD) && abs_square(seat.slot, 0) == Some(sq) {
            n += 1;
        }
    }
    n
}

fn score(s: &State, me: &str, m: &Move) -> i32 {
    let slot = s.seats[me].slot;
    let mut v = 0i32;
    if let Some(owner) = &m.capture {
        // Knock out the pawn that got furthest.
        let sq = abs_square(slot, m.to).unwrap();
        let far = s.seats[owner].pawns.iter().copied().filter(|&p| abs_square(s.seats[owner].slot, p) == Some(sq)).max().unwrap_or(0);
        v += 1000 + far as i32 * 4;
    }
    if m.kind == "out" {
        v += 600;
    }
    if m.finish {
        v += 900;
    } else if m.kind == "home" {
        v += 500;
    }
    let before = abs_square(slot, m.from).map(|sq| threats(s, me, sq)).unwrap_or(0) as i32;
    let after = abs_square(slot, m.to).map(|sq| threats(s, me, sq)).unwrap_or(0) as i32;
    v += before * 120 - after * 150;
    // Don't sit on your own start square with pawns still waiting behind it.
    if m.from == 0 && s.seats[me].pawns.contains(&YARD) {
        v += 80;
    }
    // Otherwise push the leading pawn home.
    v + m.to as i32 * 3
}

impl Game for Ludo {
    type State = State;
    type Action = Action;
    type Public = Public;
    type Private = Private;

    const BOTS: bool = true;

    fn setup(players: &[Player], seed: u64) -> State {
        let order: Vec<String> = players.iter().take(4).map(|p| p.pid.clone()).collect();
        let mut s = State {
            phase: Phase::Play,
            order,
            seats: BTreeMap::new(),
            turn: 0,
            starter: 0,
            rolled: None,
            tries: 0,
            finished: vec![],
            turns: 1,
            log: vec![],
            seq: 0,
            game: 1,
            rng: Rng::new(seed),
        };
        s.reset();
        s
    }

    fn action(s: &mut State, pid: &str, a: Action) {
        if !s.seats.contains_key(pid) {
            return;
        }
        match (s.phase, a) {
            (Phase::Play, Action::Roll) if s.current() == pid && s.rolled.is_none() => s.roll(pid),
            (Phase::Play, Action::Move { pawn }) if s.current() == pid => {
                let Some(roll) = s.rolled else { return };
                let Some(m) = s.legal(pid, roll).into_iter().find(|m| m.pawn == pawn) else { return };
                s.apply(pid, m, roll);
            }
            (Phase::Over, Action::Rematch) => {
                s.starter = (s.starter + 1) % s.order.len();
                s.game += 1;
                s.reset();
            }
            _ => {}
        }
    }

    fn bot(s: &mut State, pid: &str) -> Option<Action> {
        if s.phase != Phase::Play || !s.seats.contains_key(pid) || s.current() != pid {
            return None;
        }
        let Some(roll) = s.rolled else { return Some(Action::Roll) };
        let moves = s.legal(pid, roll);
        let best = moves.iter().map(|m| score(s, pid, m)).max()?;
        let top: Vec<u8> = moves.iter().filter(|m| score(s, pid, m) == best).map(|m| m.pawn).collect();
        let pawn = *s.rng.pick(&top)?;
        Some(Action::Move { pawn })
    }

    fn public_view(s: &State) -> Public {
        let cur = s.order.get(s.turn).cloned().unwrap_or_default();
        Public {
            phase: s.phase,
            order: s.order.clone(),
            seats: s.seats.clone(),
            turn: cur.clone(),
            rolled: s.rolled,
            tries: s.tries,
            three_tries: s.phase == Phase::Play && s.seats.get(&cur).is_some_and(Seat::three_tries),
            moves: s.pending_moves(),
            finished: s.finished.clone(),
            winner: s.finished.first().cloned(),
            turns: s.turns,
            log: s.log.clone(),
            seq: s.seq,
            game: s.game,
        }
    }

    fn private_view(s: &State, pid: &str) -> Private {
        let public = Self::public_view(s);
        if !s.seats.contains_key(pid) {
            return Private { public, spectator: true, mine: None };
        }
        let my_turn = s.phase == Phase::Play && s.current() == pid;
        Private {
            public,
            spectator: false,
            mine: Some(Mine {
                me: pid.into(),
                my_turn,
                can_roll: my_turn && s.rolled.is_none(),
                must_move: my_turn && s.rolled.is_some(),
                my_moves: if my_turn { s.pending_moves() } else { vec![] },
            }),
        }
    }
}

// ------------------------------------------------------------------ views

#[derive(Clone, Debug, Serialize)]
pub struct Public {
    pub phase: Phase,
    pub order: Vec<String>,
    pub seats: BTreeMap<String, Seat>,
    pub turn: String,
    pub rolled: Option<u8>,
    pub tries: u8,
    /// The current player is rolling for a 6 with three tries.
    pub three_tries: bool,
    /// The current player's legal moves for the waiting roll (the main screen lights them up).
    pub moves: Vec<Move>,
    pub finished: Vec<String>,
    pub winner: Option<String>,
    pub turns: u32,
    pub log: Vec<Event>,
    pub seq: u32,
    pub game: u32,
}

#[derive(Clone, Debug, Serialize)]
pub struct Mine {
    pub me: String,
    pub my_turn: bool,
    pub can_roll: bool,
    pub must_move: bool,
    pub my_moves: Vec<Move>,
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

export_game!(Ludo);

#[cfg(test)]
mod tests;
