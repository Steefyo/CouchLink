//! Hong Kong (Cantonese) mahjong for four seats, with a simple faan count.
//!
//! The main screen shows the table from above: the wall as a square ring,
//! each seat's exposed sets, flowers and discards, the prevailing wind and
//! the dealer, and a banner for every claim. Each phone holds one concealed
//! hand with its claim buttons.
//!
//! Rules:
//! - 144 tiles: dots, bamboo and characters 1–9 (four of each), the four
//!   winds and three dragons (four of each), and four flowers and four
//!   seasons (one of each).
//! - Seats in `order` sit East, South, West, North at the first deal; seat 0
//!   deals first. Each hand the dealer rolls three dice to break the wall,
//!   then gets 14 tiles and everyone else 13. A flower or season is set
//!   aside face up and replaced from the back end of the wall, at once.
//! - A turn: draw from the wall, then discard. After a discard the other
//!   seats that can use it get a claim window: Mahjong beats everything (the
//!   first seat after the discarder wins a tie), then Pung or Kong, then
//!   Chow (only the next seat). A claimed set is exposed and the claimer
//!   discards next (after a replacement tile for a kong).
//! - On your own turn you may declare a concealed kong (four in hand) or add
//!   the fourth tile to an exposed pung; every kong draws a replacement
//!   tile. Another seat may rob an added kong when that tile wins for them.
//! - A winning hand is four sets and a pair, or Seven pairs (seven different
//!   pairs), or Thirteen orphans, and must reach the minimum faan (0, 1 or
//!   3; default 3). See [`faan`] for the table and the payments.
//! - If the dealer wins, they deal again; otherwise (a draw too) the next
//!   seat deals. When the deal has gone round, the prevailing wind moves on.
//!   The game is the East round only (default) or all four winds.
//! - When the wall runs out the hand is a draw (no payments).
//!
//! Simplifications: no dead wall is kept back (the last tile of the wall
//! can be drawn), concealed kongs can't be robbed, and there is no penalty
//! for false calls (the phone only offers legal ones).

use couchlink_core::{export_game, Game, Player, Rng};
use serde::{Deserialize, Serialize};

pub mod bot;
pub mod faan;
pub mod tiles;

use faan::{Score, Win};
use tiles::*;

pub const SEATS: usize = 4;
pub const STACKS: usize = 72;
pub const WINDS: [&str; 4] = ["East", "South", "West", "North"];
const LOG: usize = 8;

// ------------------------------------------------------------------ state

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum MeldKind {
    Chow,
    Pung,
    Kong,
    ConcealedKong,
}

/// An exposed set (or a concealed kong). `tile` is the lowest tile of a chow.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct Meld {
    pub kind: MeldKind,
    pub tile: Tile,
    /// The claimed tile and the seat that discarded it.
    #[serde(default)]
    pub claimed: Option<Tile>,
    #[serde(default)]
    pub from: Option<usize>,
}

impl Meld {
    pub fn tiles(&self) -> Vec<Tile> {
        match self.kind {
            MeldKind::Chow => vec![self.tile, self.tile + 1, self.tile + 2],
            MeldKind::Pung => vec![self.tile; 3],
            _ => vec![self.tile; 4],
        }
    }
    pub fn is_kong(&self) -> bool {
        matches!(self.kind, MeldKind::Kong | MeldKind::ConcealedKong)
    }
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct Discard {
    pub tile: Tile,
    /// Claimed by another seat (it now sits in their set).
    #[serde(default)]
    pub taken: bool,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq, Eq)]
pub struct Seat {
    pub hand: Vec<Tile>,
    pub melds: Vec<Meld>,
    pub flowers: Vec<Tile>,
    pub discards: Vec<Discard>,
    pub score: i64,
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(default)]
pub struct Opts {
    /// 0, 1 or 3.
    pub min_faan: u8,
    /// All four prevailing winds; otherwise the East round only.
    pub full: bool,
    /// Easy-read tile faces (big numerals and letters).
    pub easy: bool,
}

impl Default for Opts {
    fn default() -> Self {
        Opts { min_faan: 3, full: false, easy: true }
    }
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Phase {
    /// Seat 0 picks the options.
    Setup,
    /// The dealer rolls the dice to break the wall.
    Roll,
    Play,
    /// A hand is over: the reveal, then everyone taps Next.
    Done,
    Over,
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Step {
    /// `turn` holds 3n+2 tiles and discards (or declares a kong or a win).
    Discard,
    /// Others may claim the last discard.
    Claim,
    /// Others may rob the kong being added.
    Rob,
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Call {
    Pass,
    Win,
    Pung,
    Kong,
    Chow,
}

/// What one seat may do with a discard (or a kong being added).
#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq, Eq)]
pub struct Options {
    /// The faan the win would score (only when it reaches the minimum).
    pub win: Option<u8>,
    pub pung: bool,
    pub kong: bool,
    /// Chows, by their lowest tile.
    pub chows: Vec<Tile>,
}

impl Options {
    fn any(&self) -> bool {
        self.win.is_some() || self.pung || self.kong || !self.chows.is_empty()
    }
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct Window {
    pub id: u32,
    pub tile: Tile,
    pub from: usize,
    pub rob: bool,
    pub opts: Vec<Option<Options>>,
    /// Each eligible seat's answer: the call and, for a chow, its low tile.
    pub resp: Vec<Option<(Call, Tile)>>,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct Event {
    pub seq: u32,
    pub kind: String,
    pub seat: usize,
    #[serde(default)]
    pub tile: Option<Tile>,
}

/// How a hand ended. The winning hand is public from here on.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct HandResult {
    pub hand_no: u32,
    pub winner: Option<usize>,
    /// The discarder (or the robbed seat); None when self-drawn.
    pub from: Option<usize>,
    pub tile: Option<Tile>,
    /// "self_drawn", "discard", "robbed" or "draw".
    pub how: String,
    pub hand: Vec<Tile>,
    pub melds: Vec<Meld>,
    pub flowers: Vec<Tile>,
    pub score: Option<Score>,
    pub pay: [i64; 4],
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct State {
    pub order: Vec<String>,
    pub seats: Vec<Seat>,
    pub phase: Phase,
    pub opts: Opts,
    /// 0 East … 3 North.
    pub prevailing: u8,
    pub dealer: usize,
    pub hand_no: u32,
    /// How many times in a row the dealer has dealt again.
    pub repeat: u32,
    pub wall: Vec<Tile>,
    /// Tiles taken from the front (live end) and from the back.
    pub head: usize,
    pub tail: usize,
    /// The ring stack where the live wall starts (0..72).
    pub break_at: usize,
    pub dice: [u8; 3],
    pub turn: usize,
    pub step: Step,
    /// The tile `turn` just drew (None after a claim or at the deal).
    pub drawn: Option<Tile>,
    /// That tile was a replacement (after a kong or a flower).
    pub replacement: bool,
    /// The dealer's first turn, before any discard or kong.
    pub heavenly: bool,
    pub window: Option<Window>,
    /// The last discard: (seat, tile).
    pub last: Option<(usize, Tile)>,
    pub result: Option<HandResult>,
    pub history: Vec<HandResult>,
    pub ready: [bool; 4],
    pub seq: u32,
    pub event: Option<Event>,
    pub log: Vec<Event>,
    pub rng: Rng,
}

impl State {
    pub fn seat_of(&self, pid: &str) -> Option<usize> {
        if self.order.len() != SEATS {
            return None;
        }
        self.order.iter().position(|p| p == pid)
    }

    pub fn left(&self) -> usize {
        self.wall.len().saturating_sub(self.head + self.tail)
    }

    /// The seat wind of `seat` this hand (0 East).
    pub fn wind_of(&self, seat: usize) -> u8 {
        ((seat + SEATS - self.dealer) % SEATS) as u8
    }

    pub fn rounds(&self) -> u8 {
        if self.opts.full { 4 } else { 1 }
    }

    fn concealed_sets_left(&self, seat: usize) -> usize {
        4 - self.seats[seat].melds.len()
    }

    fn event(&mut self, kind: &str, seat: usize, tile: Option<Tile>) {
        let e = Event { seq: self.seq + 1, kind: kind.into(), seat, tile };
        self.log.push(e.clone());
        if self.log.len() > LOG {
            self.log.remove(0);
        }
        self.event = Some(e);
    }

    // ------------------------------------------------------------- wall

    fn take(&mut self, back: bool) -> Option<Tile> {
        if self.left() == 0 {
            return None;
        }
        Some(if back {
            self.tail += 1;
            self.wall[self.wall.len() - self.tail]
        } else {
            self.head += 1;
            self.wall[self.head - 1]
        })
    }

    /// Draws into `seat`'s hand, setting aside flowers and replacing them
    /// from the back. False when the wall ran out.
    fn draw(&mut self, seat: usize, mut back: bool) -> bool {
        loop {
            let Some(t) = self.take(back) else { return false };
            if is_bonus(t) {
                self.seats[seat].flowers.push(t);
                self.event("flower", seat, Some(t));
                back = true;
                continue;
            }
            self.seats[seat].hand.push(t);
            self.drawn = Some(t);
            self.replacement = back;
            return true;
        }
    }

    /// The tiles left in each of the 72 stacks of the ring.
    pub fn ring(&self) -> Vec<u8> {
        let mut h = vec![2u8; STACKS];
        for i in 0..self.head {
            h[(self.break_at + i / 2) % STACKS] -= 1;
        }
        for j in 0..self.tail {
            h[(self.break_at + STACKS * 2 - 1 - j / 2) % STACKS] -= 1;
        }
        h
    }

    // ------------------------------------------------------------- hands

    fn start_hand(&mut self) {
        let d = [self.rng.d6(), self.rng.d6(), self.rng.d6()];
        self.dice = d;
        let total = (d[0] + d[1] + d[2]) as usize;
        let mut wall = full_set();
        self.rng.shuffle(&mut wall);
        self.wall = wall;
        self.head = 0;
        self.tail = 0;
        // Count the total round the seats from the dealer (counterclockwise),
        // then that many stacks into their wall. Ring side j belongs to seat
        // SIDE_SEAT[j] (the ring runs clockwise: bottom, left, top, right).
        let wall_seat = (self.dealer + total - 1) % SEATS;
        let side = SIDE_SEAT.iter().position(|&s| s == wall_seat).unwrap();
        self.break_at = (side * 18 + total) % STACKS;
        for s in &mut self.seats {
            s.hand.clear();
            s.melds.clear();
            s.flowers.clear();
            s.discards.clear();
        }
        // Four tiles at a time three times round, then one each, then the
        // dealer's fourteenth.
        for _ in 0..3 {
            for k in 0..SEATS {
                let seat = (self.dealer + k) % SEATS;
                for _ in 0..4 {
                    let t = self.take(false).unwrap();
                    self.seats[seat].hand.push(t);
                }
            }
        }
        for k in 0..SEATS {
            let seat = (self.dealer + k) % SEATS;
            let t = self.take(false).unwrap();
            self.seats[seat].hand.push(t);
        }
        let t = self.take(false).unwrap();
        self.seats[self.dealer].hand.push(t);
        // Flowers out, replacements from the back, in turn order.
        for k in 0..SEATS {
            let seat = (self.dealer + k) % SEATS;
            while let Some(i) = self.seats[seat].hand.iter().position(|&t| is_bonus(t)) {
                let f = self.seats[seat].hand.remove(i);
                self.seats[seat].flowers.push(f);
                let r = self.take(true).unwrap();
                self.seats[seat].hand.push(r);
            }
        }
        for s in &mut self.seats {
            s.hand.sort_unstable();
            s.flowers.sort_unstable();
        }
        self.turn = self.dealer;
        self.step = Step::Discard;
        self.drawn = None;
        self.replacement = false;
        self.heavenly = true;
        self.window = None;
        self.last = None;
        self.result = None;
        self.ready = [false; 4];
        self.phase = Phase::Play;
        self.event("deal", self.dealer, None);
    }

    /// `seat` draws and it is their turn to discard.
    fn start_turn(&mut self, seat: usize) {
        self.turn = seat;
        self.step = Step::Discard;
        self.window = None;
        if !self.draw(seat, false) {
            self.finish(None, None, false);
        }
    }

    fn win_ctx<'a>(&'a self, seat: usize, concealed: Counts, self_drawn: bool, robbed: bool) -> Win<'a> {
        let s = &self.seats[seat];
        Win {
            concealed,
            melds: &s.melds,
            flowers: &s.flowers,
            seat_wind: self.wind_of(seat),
            prevailing: self.prevailing,
            self_drawn,
            last_tile: self.left() == 0,
            replacement: self_drawn && self.replacement,
            robbed,
            heavenly: self_drawn && self.heavenly && seat == self.dealer,
        }
    }

    /// The score of `seat`'s hand plus `tile` (from a discard or a robbed
    /// kong), if it is complete.
    pub fn score_with(&self, seat: usize, tile: Tile, robbed: bool) -> Option<Score> {
        let mut c = counts(&self.seats[seat].hand);
        c[tile as usize] += 1;
        if !is_complete(&c, self.concealed_sets_left(seat)) {
            return None;
        }
        faan::score(&self.win_ctx(seat, c, false, robbed))
    }

    /// The score of a self-drawn win for `turn`, if their hand is complete.
    pub fn score_self(&self, seat: usize) -> Option<Score> {
        let c = counts(&self.seats[seat].hand);
        if !is_complete(&c, self.concealed_sets_left(seat)) {
            return None;
        }
        faan::score(&self.win_ctx(seat, c, true, false))
    }

    fn can_win_with(&self, seat: usize, tile: Tile, robbed: bool) -> Option<u8> {
        self.score_with(seat, tile, robbed).map(|s| s.faan).filter(|&f| f >= self.opts.min_faan)
    }

    pub fn can_self_draw(&self, seat: usize) -> Option<u8> {
        // Only after drawing (or with the dealer's first fourteen): a hand
        // completed by a claim must be won as a claim.
        if self.phase != Phase::Play || self.step != Step::Discard || self.turn != seat || (self.drawn.is_none() && !self.heavenly) {
            return None;
        }
        self.score_self(seat).map(|s| s.faan).filter(|&f| f >= self.opts.min_faan)
    }

    /// Kongs `seat` may declare now: concealed (four in hand) or added to
    /// an exposed pung.
    pub fn kong_options(&self, seat: usize) -> Vec<Tile> {
        if self.phase != Phase::Play || self.step != Step::Discard || self.turn != seat || self.left() == 0 {
            return vec![];
        }
        let s = &self.seats[seat];
        let c = counts(&s.hand);
        let mut v: Vec<Tile> = (0..KINDS as Tile).filter(|&t| c[t as usize] == 4).collect();
        for m in &s.melds {
            if m.kind == MeldKind::Pung && c[m.tile as usize] >= 1 {
                v.push(m.tile);
            }
        }
        v.sort_unstable();
        v.dedup();
        v
    }

    /// What `seat` may do with `tile` discarded by `from`.
    fn claim_options(&self, seat: usize, tile: Tile, from: usize) -> Options {
        let c = counts(&self.seats[seat].hand);
        let n = c[tile as usize];
        let mut o = Options { win: self.can_win_with(seat, tile, false), ..Default::default() };
        if self.left() > 0 {
            o.pung = n >= 2;
            o.kong = n >= 3;
            if seat == (from + 1) % SEATS && is_suit(tile) {
                let x = num(tile) as i32;
                for low in (x - 2).max(1)..=x.min(7) {
                    let lo = tile as i32 - (x - low);
                    let ok = (0..3).all(|d| {
                        let t = (lo + d) as usize;
                        t == tile as usize || c[t] > 0
                    });
                    if ok {
                        o.chows.push(lo as Tile);
                    }
                }
            }
        }
        o
    }

    fn open_window(&mut self, tile: Tile, from: usize, rob: bool) -> bool {
        let mut opts = vec![None; SEATS];
        let mut any = false;
        for (seat, slot) in opts.iter_mut().enumerate() {
            if seat == from {
                continue;
            }
            let o = if rob {
                Options { win: self.can_win_with(seat, tile, true), ..Default::default() }
            } else {
                self.claim_options(seat, tile, from)
            };
            if o.any() {
                *slot = Some(o);
                any = true;
            }
        }
        if any {
            self.window = Some(Window { id: self.seq + 1, tile, from, rob, opts, resp: vec![None; SEATS] });
            self.step = if rob { Step::Rob } else { Step::Claim };
        }
        any
    }

    fn rank(&self, w: &Window, seat: usize, call: Call) -> i32 {
        let dist = ((seat + SEATS - w.from) % SEATS) as i32;
        match call {
            Call::Win => 300 - dist,
            Call::Pung | Call::Kong => 200,
            Call::Chow => 100,
            Call::Pass => 0,
        }
    }

    fn best_possible(&self, w: &Window, seat: usize) -> i32 {
        let Some(o) = &w.opts[seat] else { return 0 };
        if o.win.is_some() {
            self.rank(w, seat, Call::Win)
        } else if o.pung || o.kong {
            200
        } else if !o.chows.is_empty() {
            100
        } else {
            0
        }
    }

    /// Settles the window once nobody still deciding could beat the best
    /// answer so far.
    fn settle(&mut self) {
        let Some(w) = self.window.clone() else { return };
        let mut best: Option<(i32, usize, Call, Tile)> = None;
        let mut pending = 0;
        for seat in 0..SEATS {
            if w.opts[seat].is_none() {
                continue;
            }
            match w.resp[seat] {
                None => pending = pending.max(self.best_possible(&w, seat)),
                Some((call, low)) => {
                    let r = self.rank(&w, seat, call);
                    if r > 0 && best.map_or(true, |b| r > b.0) {
                        best = Some((r, seat, call, low));
                    }
                }
            }
        }
        let top = best.map_or(0, |b| b.0);
        if pending > top || (pending > 0 && best.is_none()) {
            return;
        }
        self.window = None;
        let (tile, from) = (w.tile, w.from);
        let Some((_, seat, call, low)) = best else {
            if w.rob {
                self.complete_added_kong(from, tile);
            } else {
                self.start_turn((from + 1) % SEATS);
            }
            return;
        };
        if w.rob {
            // Robbed: the pung stays a pung and the tile goes to the winner.
            let h = &mut self.seats[from].hand;
            if let Some(i) = h.iter().position(|&t| t == tile) {
                h.remove(i);
            }
            self.seats[seat].hand.push(tile);
            self.finish(Some(seat), Some(from), true);
            return;
        }
        self.seats[from].discards.last_mut().unwrap().taken = true;
        match call {
            Call::Win => {
                self.seats[seat].hand.push(tile);
                self.finish(Some(seat), Some(from), false);
            }
            Call::Pung | Call::Kong => {
                let n = if call == Call::Kong { 3 } else { 2 };
                remove_n(&mut self.seats[seat].hand, tile, n);
                let kind = if call == Call::Kong { MeldKind::Kong } else { MeldKind::Pung };
                self.seats[seat].melds.push(Meld { kind, tile, claimed: Some(tile), from: Some(from) });
                self.event(if call == Call::Kong { "kong" } else { "pung" }, seat, Some(tile));
                self.turn = seat;
                self.step = Step::Discard;
                self.drawn = None;
                self.replacement = false;
                if call == Call::Kong && !self.draw(seat, true) {
                    self.finish(None, None, false);
                }
            }
            Call::Chow => {
                for d in 0..3 {
                    if low + d != tile {
                        remove_n(&mut self.seats[seat].hand, low + d, 1);
                    }
                }
                self.seats[seat].melds.push(Meld { kind: MeldKind::Chow, tile: low, claimed: Some(tile), from: Some(from) });
                self.event("chow", seat, Some(tile));
                self.turn = seat;
                self.step = Step::Discard;
                self.drawn = None;
                self.replacement = false;
            }
            Call::Pass => unreachable!(),
        }
    }

    fn complete_added_kong(&mut self, seat: usize, tile: Tile) {
        remove_n(&mut self.seats[seat].hand, tile, 1);
        if let Some(m) = self.seats[seat].melds.iter_mut().find(|m| m.kind == MeldKind::Pung && m.tile == tile) {
            m.kind = MeldKind::Kong;
        }
        self.event("added_kong", seat, Some(tile));
        self.turn = seat;
        self.step = Step::Discard;
        if !self.draw(seat, true) {
            self.finish(None, None, false);
        }
    }

    /// Ends the hand: a win (by `winner`, from a discard or robbed kong of
    /// `from`, or self-drawn) or a draw.
    fn finish(&mut self, winner: Option<usize>, from: Option<usize>, robbed: bool) {
        self.window = None;
        self.phase = Phase::Done;
        self.ready = [false; 4];
        let mut res = HandResult {
            hand_no: self.hand_no,
            winner,
            from,
            tile: None,
            how: "draw".into(),
            hand: vec![],
            melds: vec![],
            flowers: vec![],
            score: None,
            pay: [0; 4],
        };
        if let Some(w) = winner {
            let c = counts(&self.seats[w].hand);
            let self_drawn = from.is_none();
            let score = faan::score(&self.win_ctx(w, c, self_drawn, robbed)).expect("a complete hand");
            res.pay = faan::payments(w, from, score.faan);
            res.tile = if self_drawn { self.drawn } else { self.seats[w].hand.last().copied() };
            res.how = if robbed { "robbed" } else if self_drawn { "self_drawn" } else { "discard" }.into();
            let mut hand = self.seats[w].hand.clone();
            hand.sort_unstable();
            res.hand = hand;
            res.melds = self.seats[w].melds.clone();
            res.flowers = self.seats[w].flowers.clone();
            res.score = Some(score);
            for (i, p) in res.pay.iter().enumerate() {
                self.seats[i].score += p;
            }
            self.event("win", w, res.tile);
        } else {
            self.event("exhausted", self.turn, None);
        }
        self.result = Some(res.clone());
        self.history.push(res);
    }

    fn next_hand(&mut self) {
        let dealer_won = self.result.as_ref().and_then(|r| r.winner) == Some(self.dealer);
        if dealer_won {
            self.repeat += 1;
        } else {
            self.repeat = 0;
            self.dealer = (self.dealer + 1) % SEATS;
            if self.dealer == 0 {
                self.prevailing += 1;
            }
        }
        if self.prevailing >= self.rounds() {
            self.phase = Phase::Over;
            self.event("over", 0, None);
            return;
        }
        self.hand_no += 1;
        self.phase = Phase::Roll;
        self.result = None;
    }

    fn reset(&mut self) {
        for s in &mut self.seats {
            *s = Seat::default();
        }
        self.prevailing = 0;
        self.dealer = 0;
        self.hand_no = 1;
        self.repeat = 0;
        self.history.clear();
        self.result = None;
        self.window = None;
        self.last = None;
        self.wall.clear();
        self.head = 0;
        self.tail = 0;
        self.log.clear();
        self.phase = Phase::Roll;
    }
}

/// Ring side j (clockwise from the bottom of the main screen) belongs to
/// this seat: seat 0 sits at the bottom, 1 right, 2 top, 3 left.
pub const SIDE_SEAT: [usize; 4] = [0, 3, 2, 1];

fn remove_n(h: &mut Vec<Tile>, t: Tile, n: usize) {
    for _ in 0..n {
        if let Some(i) = h.iter().position(|&x| x == t) {
            h.remove(i);
        }
    }
}

// ---------------------------------------------------------------- actions

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum Action {
    /// Setup, seat 0: the options.
    Settings { min_faan: u8, full: bool },
    /// Any seat, any time: Classic or Easy-read tile faces.
    Faces { easy: bool },
    /// Setup, seat 0.
    Start,
    /// Roll, the dealer: break the wall and deal.
    Roll,
    Discard { tile: Tile },
    /// On your turn: a concealed kong or adding to an exposed pung.
    Kong { tile: Tile },
    /// On your turn: declare a self-drawn win.
    Mahjong,
    /// In a claim window. `low` is the chow's lowest tile.
    Claim {
        call: Call,
        #[serde(default)]
        low: Option<Tile>,
        #[serde(default)]
        id: Option<u32>,
    },
    /// In a claim window (also sent by the phone when its countdown ends).
    Pass {
        #[serde(default)]
        id: Option<u32>,
    },
    /// Done: ready for the next hand.
    Next,
    Rematch,
}

fn apply(s: &mut State, seat: usize, a: Action) -> bool {
    match (s.phase, a) {
        (_, Action::Faces { easy }) => {
            if s.opts.easy == easy {
                return false;
            }
            s.opts.easy = easy;
            true
        }
        (Phase::Setup, Action::Settings { min_faan, full }) if seat == 0 && [0, 1, 3].contains(&min_faan) => {
            if s.opts.min_faan == min_faan && s.opts.full == full {
                return false;
            }
            s.opts.min_faan = min_faan;
            s.opts.full = full;
            true
        }
        (Phase::Setup, Action::Start) if seat == 0 => {
            s.reset();
            true
        }
        (Phase::Roll, Action::Roll) if seat == s.dealer => {
            s.start_hand();
            true
        }
        (Phase::Play, Action::Discard { tile }) if s.step == Step::Discard && s.turn == seat => {
            let h = &mut s.seats[seat].hand;
            let Some(i) = h.iter().position(|&t| t == tile) else { return false };
            h.remove(i);
            h.sort_unstable();
            s.seats[seat].discards.push(Discard { tile, taken: false });
            s.last = Some((seat, tile));
            s.heavenly = false;
            s.drawn = None;
            s.replacement = false;
            s.event("discard", seat, Some(tile));
            if !s.open_window(tile, seat, false) {
                s.start_turn((seat + 1) % SEATS);
            }
            true
        }
        (Phase::Play, Action::Kong { tile }) if s.kong_options(seat).contains(&tile) => {
            let c = counts(&s.seats[seat].hand);
            s.heavenly = false;
            s.seats[seat].hand.sort_unstable();
            if c[tile as usize] == 4 {
                remove_n(&mut s.seats[seat].hand, tile, 4);
                s.seats[seat].melds.push(Meld { kind: MeldKind::ConcealedKong, tile, claimed: None, from: None });
                s.event("concealed_kong", seat, None);
                if !s.draw(seat, true) {
                    s.finish(None, None, false);
                }
            } else {
                s.event("adding_kong", seat, Some(tile));
                if !s.open_window(tile, seat, true) {
                    s.complete_added_kong(seat, tile);
                }
            }
            true
        }
        (Phase::Play, Action::Mahjong) if s.can_self_draw(seat).is_some() => {
            s.finish(Some(seat), None, false);
            true
        }
        (Phase::Play, Action::Claim { call, low, id }) if matches!(s.step, Step::Claim | Step::Rob) => {
            let Some(w) = &s.window else { return false };
            if id.is_some_and(|i| i != w.id) || w.resp[seat].is_some() {
                return false;
            }
            let Some(o) = &w.opts[seat] else { return false };
            let low = low.unwrap_or(0);
            let ok = match call {
                Call::Win => o.win.is_some(),
                Call::Pung => o.pung,
                Call::Kong => o.kong,
                Call::Chow => o.chows.contains(&low),
                Call::Pass => true,
            };
            if !ok {
                return false;
            }
            s.window.as_mut().unwrap().resp[seat] = Some((call, low));
            s.settle();
            true
        }
        (Phase::Play, Action::Pass { id }) if matches!(s.step, Step::Claim | Step::Rob) => {
            let Some(w) = &s.window else { return false };
            if id.is_some_and(|i| i != w.id) || w.resp[seat].is_some() || w.opts[seat].is_none() {
                return false;
            }
            s.window.as_mut().unwrap().resp[seat] = Some((Call::Pass, 0));
            s.settle();
            true
        }
        (Phase::Done, Action::Next) if !s.ready[seat] => {
            s.ready[seat] = true;
            if s.ready.iter().all(|&r| r) {
                s.next_hand();
            }
            true
        }
        (Phase::Over, Action::Rematch) => {
            s.reset();
            s.event("rematch", seat, None);
            true
        }
        _ => false,
    }
}

// ------------------------------------------------------------------ views

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct PubMeld {
    pub kind: MeldKind,
    /// Hidden (None) for a concealed kong.
    pub tile: Option<Tile>,
    pub claimed: Option<Tile>,
    pub from: Option<usize>,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct PubSeat {
    pub pid: String,
    pub wind: u8,
    pub score: i64,
    pub tiles: usize,
    pub melds: Vec<PubMeld>,
    pub flowers: Vec<Tile>,
    pub discards: Vec<Discard>,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct PubWall {
    pub left: usize,
    pub ring: Vec<u8>,
    /// The stack the next tile comes from, and the replacement end.
    pub next: usize,
    pub back: usize,
    pub dice: [u8; 3],
    pub break_at: usize,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct PubClaim {
    pub id: u32,
    pub tile: Tile,
    pub from: usize,
    pub rob: bool,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct Public {
    pub phase: Phase,
    pub opts: Opts,
    pub order: Vec<String>,
    pub seats: Vec<PubSeat>,
    pub prevailing: u8,
    pub dealer: usize,
    pub hand_no: u32,
    pub repeat: u32,
    pub rounds: u8,
    pub wall: Option<PubWall>,
    pub turn: usize,
    pub step: Step,
    pub claim: Option<PubClaim>,
    pub last: Option<(usize, Tile)>,
    pub event: Option<Event>,
    pub log: Vec<Event>,
    pub result: Option<HandResult>,
    pub history: Vec<HandResult>,
    pub ready: [bool; 4],
    pub seq: u32,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq, Eq)]
pub struct WaitTile {
    pub tile: Tile,
    /// Faan winning on a discard, and self-drawn (0 when it doesn't win).
    pub discard: u8,
    pub self_drawn: u8,
    /// Copies you can't see anywhere (still possible).
    pub left: u8,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq, Eq)]
pub struct ReadyAfter {
    pub discard: Tile,
    pub waits: Vec<Tile>,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq, Eq)]
pub struct MyClaim {
    pub id: u32,
    pub tile: Tile,
    pub from: usize,
    pub rob: bool,
    pub opts: Options,
    /// Already answered (what).
    pub answered: Option<Call>,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct Private {
    #[serde(flatten)]
    pub table: Public,
    pub spectator: bool,
    pub me: Option<usize>,
    pub hand: Vec<Tile>,
    pub drawn: Option<Tile>,
    /// Your sets, concealed kongs included.
    pub melds: Vec<Meld>,
    pub my_turn: bool,
    pub can_discard: bool,
    pub kongs: Vec<Tile>,
    /// The faan of a self-drawn win you may declare now.
    pub mahjong: Option<u8>,
    pub claim: Option<MyClaim>,
    /// With 13 tiles: the tiles that would complete your hand.
    pub waits: Vec<WaitTile>,
    /// On your turn: discards that leave you ready, and their waits.
    pub ready_after: Vec<ReadyAfter>,
    pub can_roll: bool,
    pub can_setup: bool,
    pub can_next: bool,
}

pub fn public(s: &State) -> Public {
    let seats = s
        .seats
        .iter()
        .enumerate()
        .map(|(i, x)| PubSeat {
            pid: s.order.get(i).cloned().unwrap_or_default(),
            wind: s.wind_of(i),
            score: x.score,
            tiles: x.hand.len(),
            melds: x
                .melds
                .iter()
                .map(|m| PubMeld {
                    kind: m.kind,
                    tile: (m.kind != MeldKind::ConcealedKong).then_some(m.tile),
                    claimed: m.claimed,
                    from: m.from,
                })
                .collect(),
            flowers: x.flowers.clone(),
            discards: x.discards.clone(),
        })
        .collect();
    let in_hand = matches!(s.phase, Phase::Play | Phase::Done) && !s.wall.is_empty();
    Public {
        phase: s.phase,
        opts: s.opts,
        order: s.order.clone(),
        seats,
        prevailing: s.prevailing,
        dealer: s.dealer,
        hand_no: s.hand_no,
        repeat: s.repeat,
        rounds: s.rounds(),
        wall: in_hand.then(|| PubWall {
            left: s.left(),
            ring: s.ring(),
            next: (s.break_at + s.head / 2) % STACKS,
            back: (s.break_at + STACKS * 2 - 1 - s.tail / 2) % STACKS,
            dice: s.dice,
            break_at: s.break_at,
        }),
        turn: s.turn,
        step: s.step,
        claim: s.window.as_ref().map(|w| PubClaim { id: w.id, tile: w.tile, from: w.from, rob: w.rob }),
        last: s.last,
        event: s.event.clone(),
        log: s.log.clone(),
        result: s.result.clone(),
        history: s.history.clone(),
        ready: s.ready,
        seq: s.seq,
    }
}

/// How many of each kind `seat` can't see: not in their hand or sets, not
/// in any discard pool or exposed set.
pub fn unseen(s: &State, seat: usize) -> Counts {
    let mut c = [4u8; KINDS];
    let mut see = |t: Tile| {
        if (t as usize) < KINDS {
            c[t as usize] = c[t as usize].saturating_sub(1);
        }
    };
    for &t in &s.seats[seat].hand {
        see(t);
    }
    for (i, x) in s.seats.iter().enumerate() {
        for d in &x.discards {
            if !d.taken {
                see(d.tile);
            }
        }
        for m in &x.melds {
            if m.kind != MeldKind::ConcealedKong || i == seat {
                for t in m.tiles() {
                    see(t);
                }
            }
        }
    }
    c
}

fn private(s: &State, pid: &str) -> Private {
    let table = public(s);
    let Some(me) = s.seat_of(pid) else {
        return Private {
            table,
            spectator: true,
            me: None,
            hand: vec![],
            drawn: None,
            melds: vec![],
            my_turn: false,
            can_discard: false,
            kongs: vec![],
            mahjong: None,
            claim: None,
            waits: vec![],
            ready_after: vec![],
            can_roll: false,
            can_setup: false,
            can_next: false,
        };
    };
    let seat = &s.seats[me];
    let mut hand = seat.hand.clone();
    hand.sort_unstable();
    let playing = s.phase == Phase::Play;
    let my_turn = playing && s.step == Step::Discard && s.turn == me;
    let k = 4 - seat.melds.len();
    let c = counts(&hand);
    let unseen = unseen(s, me);
    let mut waits = vec![];
    let mut ready_after = vec![];
    if playing && hand.len() == 3 * k + 1 {
        for t in tiles::waits(&c, k) {
            let mut c2 = c;
            c2[t as usize] += 1;
            let d = faan::score(&s.win_ctx(me, c2, false, false)).map_or(0, |x| x.faan);
            let mut w = s.win_ctx(me, c2, true, false);
            w.last_tile = false;
            w.replacement = false;
            w.heavenly = false;
            let sd = faan::score(&w).map_or(0, |x| x.faan);
            waits.push(WaitTile { tile: t, discard: d, self_drawn: sd, left: unseen[t as usize] });
        }
    }
    if my_turn && hand.len() == 3 * k + 2 {
        let mut kinds = hand.clone();
        kinds.dedup();
        for t in kinds {
            let mut c2 = c;
            c2[t as usize] -= 1;
            let w = tiles::waits(&c2, k);
            if !w.is_empty() {
                ready_after.push(ReadyAfter { discard: t, waits: w });
            }
        }
    }
    let claim = s.window.as_ref().and_then(|w| {
        w.opts[me].as_ref().map(|o| MyClaim {
            id: w.id,
            tile: w.tile,
            from: w.from,
            rob: w.rob,
            opts: o.clone(),
            answered: w.resp[me].map(|r| r.0),
        })
    });
    Private {
        table,
        spectator: false,
        me: Some(me),
        hand,
        drawn: if my_turn { s.drawn } else { None },
        melds: seat.melds.clone(),
        my_turn,
        can_discard: my_turn,
        kongs: s.kong_options(me),
        mahjong: s.can_self_draw(me),
        claim: if playing { claim } else { None },
        waits,
        ready_after,
        can_roll: s.phase == Phase::Roll && s.dealer == me,
        can_setup: s.phase == Phase::Setup && me == 0,
        can_next: s.phase == Phase::Done && !s.ready[me],
    }
}

// ------------------------------------------------------------------- game

pub struct Mahjong;

impl Game for Mahjong {
    type State = State;
    type Action = Action;
    type Public = Public;
    type Private = Private;

    const BOTS: bool = true;

    fn setup(players: &[Player], seed: u64) -> State {
        let order: Vec<String> = players.iter().take(SEATS).map(|p| p.pid.clone()).collect();
        State {
            order,
            seats: vec![Seat::default(); SEATS],
            phase: Phase::Setup,
            opts: Opts::default(),
            prevailing: 0,
            dealer: 0,
            hand_no: 1,
            repeat: 0,
            wall: vec![],
            head: 0,
            tail: 0,
            break_at: 0,
            dice: [0; 3],
            turn: 0,
            step: Step::Discard,
            drawn: None,
            replacement: false,
            heavenly: false,
            window: None,
            last: None,
            result: None,
            history: vec![],
            ready: [false; 4],
            seq: 0,
            event: None,
            log: vec![],
            rng: Rng::new(seed),
        }
    }

    fn action(s: &mut State, pid: &str, a: Action) {
        let Some(seat) = s.seat_of(pid) else { return };
        if apply(s, seat, a) {
            s.seq += 1;
        }
    }

    fn public_view(s: &State) -> Public {
        public(s)
    }

    fn private_view(s: &State, pid: &str) -> Private {
        private(s, pid)
    }

    fn bot(s: &mut State, pid: &str) -> Option<Action> {
        let seat = s.seat_of(pid)?;
        bot::act(s, seat)
    }
}

export_game!(Mahjong);

#[cfg(test)]
mod tests;
