//! UNO. The main screen shows the discard pile, the colour in play, the direction and
//! how many cards everyone holds. Each phone holds its own hand, with the
//! playable cards lit, and the UNO / Catch buttons.
//!
//! Rules (the standard published rules):
//! - 108 cards: per colour one 0, two each of 1–9, Skip, Reverse and Draw
//!   Two; plus four Wild and four Wild Draw Four. Seven cards each.
//! - Match the top card by colour, number or symbol; a Wild always fits.
//! - Skip: the next player loses their turn. Reverse: play changes
//!   direction (with two players it acts as a Skip). Draw Two: the next
//!   player draws two and loses their turn. Wild: choose the colour.
//! - Wild Draw Four: choose the colour; the next player draws four and loses
//!   their turn. It may only be played when you hold no card of the colour
//!   in play, but you may bluff: the next player can accept or challenge.
//!   A caught bluff draws the four instead (and the challenger plays on);
//!   an honest card makes the challenger draw six and lose their turn.
//! - On your turn you may draw one card instead of playing (you must when
//!   nothing fits). If the drawn card fits you may play it straight away,
//!   otherwise (or if you keep it) your turn ends.
//! - UNO: with one card left you must call UNO. Call it before playing your
//!   second-to-last card, or right after. Until the next player acts, anyone
//!   can catch a player who forgot: they draw two.
//! - The draw pile is reshuffled from the discard pile (all but the top
//!   card) when it runs out.
//! - The first player out of cards wins the round and scores the others'
//!   hands: number cards at face value, Skip / Reverse / Draw Two 20, Wilds
//!   50. A final Draw Two or Draw Four still makes the next player draw.
//! - Chosen at the start: play to 500 points, or a single round.
//!
//! Simplifications: no stacking of Draw cards (as in the official rules); a
//! Wild of either kind turned up as the first card goes back into the deck.
//!
//! House rules, each off by default, picked by the first seat at the start
//! (see [`Rules`]):
//! - Jump-in: a player holding a card identical to the top of the pile (same
//!   colour and same number or symbol; never a Wild) may play it at any
//!   moment, out of turn. It counts as if they had played it on their own
//!   turn, so play continues from them (the player who was up is passed
//!   over). Not while a Wild Draw Four waits to be challenged.
//! - +2 stacking: a Draw Two doesn't land at once. Its target may answer
//!   with any Draw Two, passing the total (+2 each) on to the next player,
//!   or tap Draw to take the whole stack and lose their turn. A Draw Two
//!   turned up as the first card starts a stack of two. Going out with a
//!   Draw card makes the next player draw the whole stack.
//! - +4 stacking (with +2 stacking only): a Wild Draw Four may also answer a
//!   stack, on a +4 or on a +2 (a +2 never goes on a +4). The player still
//!   chooses the colour. Only a fresh Wild Draw Four, not one played on a
//!   stack, can be challenged; answering with a +4 gives up the challenge.
//!   A challenge settles the four (or six) as in the standard rules.
//! - Jump-in with a +2: with both rules on, an identical Draw Two may be
//!   jumped in on a pending stack: the stack grows by two and passes to the
//!   player after the one who jumped in.
//! - Random seat order: the play order is shuffled (with the state's Rng)
//!   when the game starts, and again on Play again.
//! - Teams (4, 6 or 8 players): seats 1, 3, 5, 7 of the lobby against seats
//!   2, 4, 6, 8, alternating in the play order (with random order on, each
//!   team is shuffled and the starting team drawn). Teammates see each
//!   other's hands on their phones, never on the main screen; no one catches their
//!   own teammate. When either teammate goes out the team wins the round and
//!   scores the opponents' hands; the team score goes to 500.
//! - 0/7: a 7 swaps hands: its player picks any other player (a teammate
//!   too) and the two swap hands. A 0 passes hands on: every player gives
//!   their whole hand to the next player in the direction of play. Going out
//!   on a 7 or a 0 ends the round without a swap; a 7 or 0 turned up as the
//!   first card does nothing. A jumped-in 7 swaps like any 7 (there is one
//!   0 per colour, so a 0 can't be jumped in). No 7 or 0 answers a Draw
//!   stack. Anyone
//!   left holding one card by a swap or a pass must call UNO (an earlier
//!   call no longer counts) and can be caught until the next player acts.

use std::collections::BTreeMap;

use couchlink_core::{export_game, Game, Player, Rng};
use serde::{Deserialize, Serialize};

pub const HAND: usize = 7;
pub const GOAL: u32 = 500;
pub const DECK_SIZE: usize = 108;
const LOG: usize = 12;

pub const SKIP: u8 = 10;
pub const REVERSE: u8 = 11;
pub const DRAW2: u8 = 12;
pub const WILD: u8 = 13;
pub const WILD4: u8 = 14;

// ------------------------------------------------------------------ cards

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[serde(rename_all = "lowercase")]
pub enum Col {
    Red,
    Yellow,
    Green,
    Blue,
    Wild,
}

pub const COLOURS: [Col; 4] = [Col::Red, Col::Yellow, Col::Green, Col::Blue];

/// One card. `v` is 0–9 for numbers, then SKIP, REVERSE, DRAW2, WILD, WILD4.
#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct Card {
    pub id: u8,
    pub c: Col,
    pub v: u8,
}

impl Card {
    pub fn points(&self) -> u32 {
        match self.v {
            0..=9 => self.v as u32,
            SKIP | REVERSE | DRAW2 => 20,
            _ => 50,
        }
    }
    pub fn is_wild(&self) -> bool {
        self.c == Col::Wild
    }
    /// Whether this card may go on `top` while `colour` is in play.
    pub fn fits(&self, top: &Card, colour: Col) -> bool {
        self.is_wild() || self.c == colour || (!top.is_wild() && self.v == top.v)
    }
}

pub fn full_deck() -> Vec<Card> {
    let mut d = Vec::with_capacity(DECK_SIZE);
    let push = |c: Col, v: u8, d: &mut Vec<Card>| {
        let id = d.len() as u8;
        d.push(Card { id, c, v });
    };
    for c in COLOURS {
        push(c, 0, &mut d);
        for v in 1..=DRAW2 {
            push(c, v, &mut d);
            push(c, v, &mut d);
        }
    }
    for _ in 0..4 {
        push(Col::Wild, WILD, &mut d);
    }
    for _ in 0..4 {
        push(Col::Wild, WILD4, &mut d);
    }
    d
}

/// Reads `exposed` as a list, or as the single player (or null) that states
/// saved before 0/7 held.
fn one_or_many<'de, D: serde::Deserializer<'de>>(d: D) -> Result<Vec<String>, D::Error> {
    #[derive(Deserialize)]
    #[serde(untagged)]
    enum OneOrMany {
        One(String),
        Many(Vec<String>),
    }
    Ok(match Option::<OneOrMany>::deserialize(d)? {
        None => vec![],
        Some(OneOrMany::One(x)) => vec![x],
        Some(OneOrMany::Many(v)) => v,
    })
}

fn hand_points(h: &[Card]) -> u32 {
    h.iter().map(Card::points).sum()
}

fn sort_hand(h: &mut [Card]) {
    h.sort_by_key(|c| (c.c, c.v, c.id));
}

// ------------------------------------------------------------------ rules

/// Optional house rules, all off by default.
#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(default)]
pub struct Rules {
    pub jump_in: bool,
    /// +2 stacking.
    pub stack: bool,
    /// +4 stacking as well (needs `stack`).
    pub stack4: bool,
    /// Shuffle the play order at the start.
    pub random: bool,
    pub teams: bool,
    /// 0/7: a 7 swaps hands with a chosen player, a 0 passes every hand on.
    pub seven_zero: bool,
}

impl Rules {
    /// Drops what can't apply: +4 stacking needs +2 stacking, teams need an
    /// even table of at least four.
    pub fn fixed(mut self, n: usize) -> Rules {
        if !self.stack {
            self.stack4 = false;
        }
        if !teams_ok(n) {
            self.teams = false;
        }
        self
    }
}

pub fn teams_ok(n: usize) -> bool {
    n >= 4 && n % 2 == 0
}

/// Draw cards stacked up for the current player (+2 / +4 stacking).
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct Stack {
    /// Cards to draw in all.
    pub n: u32,
    /// Who added the last card.
    pub by: String,
}

// ------------------------------------------------------------------ state

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum Phase {
    /// The first player picks: to 500 points or a single round.
    Setup,
    Play,
    /// A round is over; everyone taps Next round.
    Round,
    Over,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Seat {
    pub hand: Vec<Card>,
    /// Called UNO for the card they are about to hold alone.
    pub called: bool,
    pub score: u32,
    pub ready: bool,
    /// Bumped whenever this player is made to draw, so the phone vibrates.
    pub buzz: u32,
}

/// A Wild Draw Four waiting for its target to accept or challenge.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Pending4 {
    pub by: String,
    pub target: String,
    /// The colour in play before the card (public).
    pub prev: Col,
    /// Whether the player held a card of `prev` (hidden until challenged).
    pub bluff: bool,
}

/// Something the main screen can show: one entry per thing that happened.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct Moment {
    pub seq: u32,
    /// deal, order, play, jump, stack, draw, keep, pass, skip, reverse,
    /// draw2, wild4, challenge, uno, catch, reshuffle, win, swap (a 0/7
    /// seven: `by` and `target` swapped hands; `n` is what `by` got), rotate
    /// (a 0/7 zero: every hand moved on, the way `dir` says)
    pub kind: String,
    pub by: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub target: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub card: Option<Card>,
    /// The colour chosen after a wild.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub color: Option<Col>,
    /// Cards drawn, or points scored.
    #[serde(default)]
    pub n: u32,
    /// challenge: whether the bluff was caught.
    #[serde(default)]
    pub ok: bool,
    /// rotate: the way the hands went (1 down the order, -1 up it).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub dir: Option<i8>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct RoundResult {
    pub winner: String,
    pub points: u32,
    pub card: Card,
    /// Every hand left at the end, revealed for the scoring.
    pub hands: BTreeMap<String, Vec<Card>>,
    /// Teams: the team that won the round.
    #[serde(default)]
    pub team: Option<u8>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct State {
    pub phase: Phase,
    pub order: Vec<String>,
    pub seats: BTreeMap<String, Seat>,
    pub deck: Vec<Card>,
    pub discard: Vec<Card>,
    /// The colour in play (the chosen one after a wild).
    pub color: Col,
    pub turn: usize,
    /// 1 clockwise (down the order), -1 counter-clockwise.
    pub dir: i8,
    pub dealer: usize,
    /// None until chosen in the Setup phase.
    pub single: Option<bool>,
    /// The card the current player just drew and may still play.
    pub drawn: Option<u8>,
    pub challenge: Option<Pending4>,
    /// Hold one card without having called UNO; catchable until the next
    /// player acts. Usually one player; after a 0/7 swap or pass, several.
    #[serde(deserialize_with = "one_or_many")]
    pub exposed: Vec<String>,
    pub log: Vec<Moment>,
    pub seq: u32,
    pub round: u32,
    pub result: Option<RoundResult>,
    pub winner: Option<String>,
    pub rng: Rng,
    #[serde(default)]
    pub rules: Rules,
    /// Draw cards waiting for the current player (stacking rules).
    #[serde(default)]
    pub stack: Option<Stack>,
    /// Teams: each seat's team, 0 or 1 (empty without teams).
    #[serde(default)]
    pub team: BTreeMap<String, u8>,
    #[serde(default)]
    pub team_score: [u32; 2],
    /// Teams: the team that won the game.
    #[serde(default)]
    pub win_team: Option<u8>,
}

impl State {
    fn n(&self) -> usize {
        self.order.len()
    }
    pub fn current(&self) -> &str {
        &self.order[self.turn]
    }
    fn step(&self, from: usize, k: usize) -> usize {
        let n = self.n() as i64;
        (((from as i64 + self.dir as i64 * k as i64) % n + n) % n) as usize
    }
    fn next_pid(&self) -> String {
        self.order[self.step(self.turn, 1)].clone()
    }
    fn index(&self, pid: &str) -> Option<usize> {
        self.order.iter().position(|p| p == pid)
    }
    /// Whether `a` and `b` are teammates (never with teams off).
    pub fn mates(&self, a: &str, b: &str) -> bool {
        a != b && matches!((self.team.get(a), self.team.get(b)), (Some(x), Some(y)) if x == y)
    }
    pub fn partners(&self, pid: &str) -> Vec<String> {
        self.order.iter().filter(|p| self.mates(pid, p)).cloned().collect()
    }
    pub fn top(&self) -> &Card {
        self.discard.last().expect("a discard pile during play")
    }
    fn moment(&mut self, kind: &str, by: &str) -> &mut Moment {
        self.seq += 1;
        self.log.push(Moment {
            seq: self.seq, kind: kind.into(), by: by.into(), target: None, card: None, color: None, n: 0, ok: false, dir: None,
        });
        if self.log.len() > LOG {
            self.log.remove(0);
        }
        self.log.last_mut().unwrap()
    }

    /// Draws one card, reshuffling the discard pile into the deck if needed.
    fn draw_card(&mut self) -> Option<Card> {
        if self.deck.is_empty() && self.discard.len() > 1 {
            let top = self.discard.pop().unwrap();
            let mut rest = std::mem::replace(&mut self.discard, vec![top]);
            self.rng.shuffle(&mut rest);
            self.deck = rest;
            self.moment("reshuffle", "");
        }
        self.deck.pop()
    }

    /// `pid` draws up to `k` cards; returns how many they got.
    fn give(&mut self, pid: &str, k: usize) -> usize {
        let mut got = 0;
        for _ in 0..k {
            let Some(c) = self.draw_card() else { break };
            self.seats.get_mut(pid).unwrap().hand.push(c);
            got += 1;
        }
        if got > 0 {
            let s = self.seats.get_mut(pid).unwrap();
            s.called = false;
            self.exposed.retain(|x| x != pid);
        }
        got
    }

    /// A penalty draw: the phone buzzes.
    fn penalty(&mut self, pid: &str, k: usize) -> usize {
        let got = self.give(pid, k);
        self.seats.get_mut(pid).unwrap().buzz += 1;
        got
    }

    pub fn hand(&self, pid: &str) -> &[Card] {
        &self.seats[pid].hand
    }

    /// Cards `pid` may play right now (empty when it isn't their move).
    pub fn playable(&self, pid: &str) -> Vec<u8> {
        if self.phase != Phase::Play || self.current() != pid {
            return vec![];
        }
        let hand = self.hand(pid);
        if self.stack.is_some() || self.challenge.is_some() {
            // Answering a Draw card: only stacking, if the rules allow it.
            return hand.iter().filter(|c| self.stacks_on(c)).map(|c| c.id).collect();
        }
        let top = *self.top();
        match self.drawn {
            Some(id) => hand.iter().filter(|c| c.id == id && c.fits(&top, self.color)).map(|c| c.id).collect(),
            None => hand.iter().filter(|c| c.fits(&top, self.color)).map(|c| c.id).collect(),
        }
    }

    /// Whether card `c` may answer the pending stack.
    fn stacks_on(&self, c: &Card) -> bool {
        if self.stack.is_none() {
            return false;
        }
        match c.v {
            DRAW2 => self.rules.stack && self.top().v == DRAW2,
            WILD4 => self.rules.stack4,
            _ => false,
        }
    }

    /// Cards `pid` could jump in with right now: identical to the top card
    /// (colour and number or symbol), out of turn. Never a wild.
    pub fn jump_cards(&self, pid: &str) -> Vec<u8> {
        if !self.rules.jump_in || self.phase != Phase::Play || self.challenge.is_some() || self.current() == pid {
            return vec![];
        }
        let (Some(top), Some(seat)) = (self.discard.last(), self.seats.get(pid)) else { return vec![] };
        if top.is_wild() {
            return vec![];
        }
        seat.hand.iter().filter(|c| c.c == top.c && c.v == top.v).map(|c| c.id).collect()
    }

    pub fn can_uno(&self, pid: &str) -> bool {
        let Some(s) = self.seats.get(pid) else { return false };
        if self.phase != Phase::Play || s.called {
            return false;
        }
        s.hand.len() == 1 || (s.hand.len() == 2 && (!self.playable(pid).is_empty() || !self.jump_cards(pid).is_empty()))
    }

    /// Whether `pid` could catch `x` right now (never their own teammate).
    pub fn can_catch(&self, pid: &str, x: &str) -> bool {
        let Some(s) = self.seats.get(x) else { return false };
        self.phase == Phase::Play
            && self.seats.contains_key(pid)
            && self.exposed.iter().any(|e| e == x)
            && x != pid
            && !self.mates(pid, x)
            && s.hand.len() == 1
            && !s.called
    }

    /// The first player `pid` could catch right now.
    pub fn catchable(&self, pid: &str) -> Option<String> {
        self.exposed.iter().find(|x| self.can_catch(pid, x)).cloned()
    }

    /// Someone acted: the catch windows of everyone else close.
    fn acted(&mut self, pid: &str) {
        self.exposed.retain(|x| x == pid);
    }

    /// 0/7: whether playing `c` needs a player to swap hands with (a 7
    /// that doesn't go out).
    pub fn needs_target(&self, pid: &str, c: &Card) -> bool {
        self.rules.seven_zero && c.v == 7 && self.seats.get(pid).is_some_and(|s| s.hand.len() > 1)
    }

    /// Checks the swap target for playing `c`: Some(target) when the play is
    /// fine (None inside when no swap is needed), None when it isn't.
    fn swap_target(&self, pid: &str, c: &Card, target: Option<String>) -> Option<Option<String>> {
        if !self.needs_target(pid, c) {
            return Some(None);
        }
        match target {
            Some(t) if t != pid && self.seats.contains_key(&t) => Some(Some(t)),
            _ => None,
        }
    }

    /// 0/7: `pid` and `t` swap hands.
    fn swap(&mut self, pid: &str, t: &str) {
        let a = std::mem::take(&mut self.seats.get_mut(pid).unwrap().hand);
        let b = std::mem::replace(&mut self.seats.get_mut(t).unwrap().hand, a);
        let got = b.len() as u32;
        self.seats.get_mut(pid).unwrap().hand = b;
        let m = self.moment("swap", pid);
        m.target = Some(t.into());
        m.n = got;
        self.hands_moved(&[pid.to_string(), t.to_string()]);
    }

    /// 0/7: every hand goes to the next player in the direction of play.
    fn rotate(&mut self, pid: &str) {
        let old: Vec<Vec<Card>> =
            self.order.clone().iter().map(|p| std::mem::take(&mut self.seats.get_mut(p).unwrap().hand)).collect();
        for (i, h) in old.into_iter().enumerate() {
            let to = self.order[self.step(i, 1)].clone();
            self.seats.get_mut(&to).unwrap().hand = h;
        }
        let dir = self.dir;
        self.moment("rotate", pid).dir = Some(dir);
        let all = self.order.clone();
        self.hands_moved(&all);
    }

    /// After a swap or a pass: earlier UNO calls no longer count, and anyone
    /// now holding one card must call it (and can be caught until the next
    /// player acts).
    fn hands_moved(&mut self, who: &[String]) {
        self.exposed.retain(|x| !who.contains(x));
        for p in &self.order {
            if !who.contains(p) {
                continue;
            }
            let s = self.seats.get_mut(p).unwrap();
            s.called = false;
            if s.hand.len() == 1 {
                self.exposed.push(p.clone());
            }
        }
    }

    /// Sets the play order for a new game: teams alternate, and with random
    /// order on the order is shuffled.
    fn arrange(&mut self) {
        if self.rules.teams {
            if self.team.is_empty() {
                // Lobby seats 1, 3, 5, 7 against 2, 4, 6, 8.
                self.team = self.order.iter().enumerate().map(|(i, p)| (p.clone(), (i % 2) as u8)).collect();
            }
            if self.rules.random {
                let mut sides: [Vec<String>; 2] = [vec![], vec![]];
                for p in &self.order {
                    sides[self.team[p] as usize].push(p.clone());
                }
                self.rng.shuffle(&mut sides[0]);
                self.rng.shuffle(&mut sides[1]);
                let first = self.rng.below(2);
                self.order = (0..self.n()).map(|i| sides[(first + i) % 2][i / 2].clone()).collect();
            }
        } else if self.rules.random {
            let mut o = std::mem::take(&mut self.order);
            self.rng.shuffle(&mut o);
            self.order = o;
        }
        if self.rules.random {
            self.moment("order", "");
            // The last seat deals, so the first in the new order plays first.
            self.dealer = self.n() - 1;
        }
    }

    fn deal(&mut self) {
        let mut deck = full_deck();
        self.rng.shuffle(&mut deck);
        self.deck = deck;
        self.discard.clear();
        for s in self.seats.values_mut() {
            s.hand.clear();
            s.called = false;
            s.ready = false;
        }
        for _ in 0..HAND {
            for k in 1..=self.n() {
                let pid = self.order[(self.dealer + k) % self.n()].clone();
                let c = self.deck.pop().unwrap();
                self.seats.get_mut(&pid).unwrap().hand.push(c);
            }
        }
        // A wild turned up goes back into the deck.
        loop {
            let c = self.deck.pop().unwrap();
            if !c.is_wild() {
                self.discard.push(c);
                break;
            }
            self.deck.insert(0, c);
            self.rng.shuffle(&mut self.deck);
        }
        let top = *self.top();
        self.color = top.c;
        self.dir = 1;
        self.drawn = None;
        self.challenge = None;
        self.stack = None;
        self.exposed.clear();
        self.result = None;
        self.round += 1;
        // The first card acts as if the dealer had played it.
        self.turn = self.dealer;
        let dealer = self.order[self.dealer].clone();
        let m = self.moment("deal", &dealer);
        m.card = Some(top);
        m.n = 0;
        match top.v {
            SKIP => {
                let t = self.next_pid();
                self.moment("skip", &dealer).target = Some(t);
                self.turn = self.step(self.turn, 2);
            }
            REVERSE if self.n() > 2 => {
                self.dir = -1;
                self.moment("reverse", &dealer);
                // the dealer starts, going the other way
            }
            REVERSE => {
                let t = self.next_pid();
                self.moment("skip", &dealer).target = Some(t);
                self.turn = self.step(self.turn, 2);
            }
            DRAW2 if self.rules.stack => {
                // Stacking: the first player may answer it like any +2.
                let t = self.next_pid();
                self.stack = Some(Stack { n: 2, by: dealer.clone() });
                let m = self.moment("stack", &dealer);
                m.target = Some(t);
                m.n = 2;
                self.turn = self.step(self.turn, 1);
            }
            DRAW2 => {
                let t = self.next_pid();
                let got = self.penalty(&t, 2) as u32;
                let m = self.moment("draw2", &dealer);
                m.target = Some(t);
                m.n = got;
                self.turn = self.step(self.turn, 2);
            }
            _ => self.turn = self.step(self.turn, 1),
        }
    }

    fn end_turn(&mut self, k: usize) {
        self.drawn = None;
        self.turn = self.step(self.turn, k);
    }

    /// Plays card `id` from `pid`'s hand (already checked legal); `target` is
    /// who a 0/7 seven swaps with.
    fn play(&mut self, pid: &str, id: u8, color: Col, target: Option<String>) {
        let prev = self.color;
        let seat = self.seats.get_mut(pid).unwrap();
        let idx = seat.hand.iter().position(|c| c.id == id).unwrap();
        let card = seat.hand.remove(idx);
        let bluff = seat.hand.iter().any(|c| c.c == prev);
        let left = seat.hand.len();
        let called = seat.called;
        self.discard.push(card);
        self.color = if card.is_wild() { color } else { card.c };
        self.drawn = None;
        let m = self.moment("play", pid);
        m.card = Some(card);
        m.n = left as u32;
        if card.is_wild() {
            m.color = Some(color);
        }
        if left == 1 && !called && !self.exposed.iter().any(|x| x == pid) {
            self.exposed.push(pid.into());
        }
        let stacking = (card.v == DRAW2 && self.rules.stack) || (card.v == WILD4 && self.rules.stack4);
        if stacking {
            let fresh = self.stack.is_none();
            let n = self.stack.as_ref().map_or(0, |x| x.n) + if card.v == DRAW2 { 2 } else { 4 };
            self.stack = Some(Stack { n, by: pid.into() });
            if left == 0 {
                return self.win(pid, card);
            }
            let target = self.next_pid();
            // Only a fresh Wild Draw Four can be challenged.
            self.challenge =
                (card.v == WILD4 && fresh).then(|| Pending4 { by: pid.into(), target: target.clone(), prev, bluff });
            let m = self.moment("stack", pid);
            m.target = Some(target);
            m.n = n;
            return self.end_turn(1);
        }
        if left == 0 {
            return self.win(pid, card);
        }
        if self.rules.seven_zero {
            match (card.v, target) {
                (7, Some(t)) => self.swap(pid, &t),
                (0, _) => self.rotate(pid),
                _ => {}
            }
        }
        match card.v {
            SKIP => {
                let t = self.next_pid();
                self.moment("skip", pid).target = Some(t);
                self.end_turn(2);
            }
            REVERSE if self.n() > 2 => {
                self.dir = -self.dir;
                self.moment("reverse", pid);
                self.end_turn(1);
            }
            REVERSE => {
                let t = self.next_pid();
                self.moment("skip", pid).target = Some(t);
                self.end_turn(2);
            }
            DRAW2 => {
                let t = self.next_pid();
                let got = self.penalty(&t, 2) as u32;
                let m = self.moment("draw2", pid);
                m.target = Some(t);
                m.n = got;
                self.end_turn(2);
            }
            WILD4 => {
                let target = self.next_pid();
                self.challenge = Some(Pending4 { by: pid.into(), target, prev, bluff });
                self.end_turn(1);
            }
            _ => self.end_turn(1),
        }
    }

    fn win(&mut self, pid: &str, card: Card) {
        // A final Draw Two / Draw Four still lands on the next player, with
        // the whole stack when stacking.
        let k = match (self.stack.take(), card.v) {
            (Some(st), _) => st.n as usize,
            (None, DRAW2) => 2,
            (None, WILD4) => 4,
            _ => 0,
        };
        if k > 0 {
            let t = self.next_pid();
            let got = self.penalty(&t, k) as u32;
            let m = self.moment(if k == 2 { "draw2" } else { "wild4" }, pid);
            m.target = Some(t);
            m.n = got;
        }
        let hands: BTreeMap<String, Vec<Card>> = self
            .order
            .iter()
            .filter(|p| *p != pid)
            .map(|p| {
                let mut h = self.seats[p].hand.clone();
                sort_hand(&mut h);
                (p.clone(), h)
            })
            .collect();
        // With teams the partners' cards don't count.
        let points: u32 = hands.iter().filter(|(p, _)| !self.mates(pid, p)).map(|(_, h)| hand_points(h)).sum();
        let team = self.team.get(pid).copied();
        let total = match team {
            Some(t) => {
                self.team_score[t as usize] += points;
                self.team_score[t as usize]
            }
            None => {
                let seat = self.seats.get_mut(pid).unwrap();
                seat.score += points;
                seat.score
            }
        };
        let m = self.moment("win", pid);
        m.card = Some(card);
        m.n = points;
        self.result = Some(RoundResult { winner: pid.into(), points, card, hands, team });
        self.exposed.clear();
        self.drawn = None;
        self.challenge = None;
        for s in self.seats.values_mut() {
            s.ready = false;
        }
        if self.single == Some(true) || total >= GOAL {
            self.phase = Phase::Over;
            self.winner = Some(pid.into());
            self.win_team = team;
        } else {
            self.phase = Phase::Round;
        }
    }
}

// ---------------------------------------------------------------- actions

#[derive(Clone, Debug, Deserialize)]
#[serde(tag = "type", rename_all = "lowercase")]
pub enum Action {
    /// Setup, first seat: the house rules (shown on the main screen as they change).
    Rules { rules: Rules },
    /// Setup, first seat: to 500 points, or a single round. Starts the game,
    /// with `rules` if given, else the ones set so far.
    Mode {
        single: bool,
        #[serde(default)]
        rules: Option<Rules>,
    },
    /// Play a card; a wild needs the colour, a 0/7 seven who to swap with.
    Play {
        card: u8,
        #[serde(default)]
        color: Option<Col>,
        #[serde(default)]
        target: Option<String>,
    },
    /// Jump-in: play a card identical to the top card, out of turn.
    Jump {
        card: u8,
        #[serde(default)]
        target: Option<String>,
    },
    /// Draw one card instead of playing.
    Draw,
    /// Keep the card just drawn and end the turn.
    Keep,
    /// Take the Wild Draw Four, or the whole stack.
    Accept,
    /// Challenge the Wild Draw Four.
    Challenge,
    Uno,
    /// Catch `target`, or the first player this seat can catch.
    Catch {
        #[serde(default)]
        target: Option<String>,
    },
    /// Ready for the next round.
    Next,
    Rematch,
}

pub struct Uno;

fn new_state(players: &[Player], seed: u64) -> State {
    let order: Vec<String> = players.iter().map(|p| p.pid.clone()).collect();
    let seats = order
        .iter()
        .map(|p| (p.clone(), Seat { hand: vec![], called: false, score: 0, ready: false, buzz: 0 }))
        .collect();
    State {
        phase: Phase::Setup,
        order,
        seats,
        deck: vec![],
        discard: vec![],
        color: Col::Red,
        turn: 0,
        dir: 1,
        dealer: 0,
        single: None,
        drawn: None,
        challenge: None,
        exposed: vec![],
        log: vec![],
        seq: 0,
        round: 0,
        result: None,
        winner: None,
        rng: Rng::new(seed),
        rules: Rules::default(),
        stack: None,
        team: BTreeMap::new(),
        team_score: [0, 0],
        win_team: None,
    }
}

impl Game for Uno {
    type State = State;
    type Action = Action;
    type Public = Public;
    type Private = Private;

    fn setup(players: &[Player], seed: u64) -> State {
        let mut s = new_state(players, seed);
        // The last seat deals first, so the first seat plays first.
        s.dealer = s.n().saturating_sub(1);
        s
    }

    fn action(s: &mut State, pid: &str, a: Action) {
        if !s.seats.contains_key(pid) || s.order.len() < 2 {
            return;
        }
        match (s.phase, a) {
            (Phase::Setup, Action::Rules { rules }) => {
                if s.order[0] == pid {
                    s.rules = rules.fixed(s.n());
                }
            }
            (Phase::Setup, Action::Mode { single, rules }) => {
                if s.order[0] == pid {
                    if let Some(r) = rules {
                        s.rules = r.fixed(s.n());
                    }
                    s.single = Some(single);
                    s.phase = Phase::Play;
                    s.arrange();
                    s.deal();
                }
            }
            (Phase::Play, Action::Uno) => {
                if s.can_uno(pid) {
                    s.seats.get_mut(pid).unwrap().called = true;
                    s.exposed.retain(|x| x != pid);
                    s.moment("uno", pid);
                }
            }
            (Phase::Play, Action::Catch { target }) => {
                let x = match target {
                    Some(t) => s.can_catch(pid, &t).then_some(t),
                    None => s.catchable(pid),
                };
                if let Some(x) = x {
                    s.exposed.retain(|e| *e != x);
                    let got = s.penalty(&x, 2) as u32;
                    let m = s.moment("catch", pid);
                    m.target = Some(x);
                    m.n = got;
                }
            }
            (Phase::Play, Action::Play { card, color, target }) => {
                if !s.playable(pid).contains(&card) {
                    return;
                }
                let c = *s.hand(pid).iter().find(|c| c.id == card).unwrap();
                let colour = if c.is_wild() {
                    match color {
                        Some(x) if x != Col::Wild => x,
                        _ => return,
                    }
                } else {
                    c.c
                };
                let Some(target) = s.swap_target(pid, &c, target) else { return };
                s.acted(pid);
                s.play(pid, card, colour, target);
            }
            (Phase::Play, Action::Jump { card, target }) => {
                if !s.jump_cards(pid).contains(&card) {
                    return;
                }
                let c = *s.hand(pid).iter().find(|c| c.id == card).unwrap();
                let Some(target) = s.swap_target(pid, &c, target) else { return };
                s.acted(pid);
                let passed = s.current().to_string();
                let m = s.moment("jump", pid);
                m.target = Some(passed);
                m.card = Some(c);
                // As if it were their turn: play goes on from them.
                s.turn = s.index(pid).unwrap();
                s.drawn = None;
                s.play(pid, card, c.c, target);
            }
            (Phase::Play, Action::Draw) => {
                if s.current() != pid || s.challenge.is_some() || s.stack.is_some() || s.drawn.is_some() {
                    return;
                }
                s.acted(pid);
                match s.draw_card() {
                    None => {
                        s.moment("pass", pid);
                        s.end_turn(1);
                    }
                    Some(c) => {
                        s.seats.get_mut(pid).unwrap().hand.push(c);
                        s.seats.get_mut(pid).unwrap().called = false;
                        s.exposed.clear();
                        s.moment("draw", pid).n = 1;
                        if c.fits(s.top(), s.color) {
                            s.drawn = Some(c.id);
                        } else {
                            s.end_turn(1);
                        }
                    }
                }
            }
            (Phase::Play, Action::Keep) => {
                if s.current() == pid && s.drawn.is_some() {
                    s.acted(pid);
                    s.moment("keep", pid);
                    s.end_turn(1);
                }
            }
            (Phase::Play, Action::Accept) => {
                if s.current() != pid || (s.challenge.is_none() && s.stack.is_none()) {
                    return;
                }
                if s.challenge.as_ref().is_some_and(|c| c.target != pid) {
                    return;
                }
                let ch = s.challenge.take();
                let st = s.stack.take();
                let by = st.as_ref().map(|x| x.by.clone()).or(ch.map(|c| c.by)).unwrap_or_default();
                let n = st.map_or(4, |x| x.n) as usize;
                s.exposed.clear();
                let got = s.penalty(pid, n) as u32;
                let kind = if s.top().v == DRAW2 { "draw2" } else { "wild4" };
                let m = s.moment(kind, &by);
                m.target = Some(pid.into());
                m.n = got;
                s.end_turn(1);
            }
            (Phase::Play, Action::Challenge) => {
                let Some(ch) = s.challenge.clone() else { return };
                if ch.target != pid || s.current() != pid {
                    return;
                }
                s.challenge = None;
                s.stack = None;
                s.exposed.clear();
                if ch.bluff {
                    // Caught: the bluffer draws four and the challenger plays on.
                    let got = s.penalty(&ch.by, 4) as u32;
                    let m = s.moment("challenge", pid);
                    m.target = Some(ch.by.clone());
                    m.ok = true;
                    m.n = got;
                } else {
                    let got = s.penalty(pid, 6) as u32;
                    let m = s.moment("challenge", pid);
                    m.target = Some(ch.by.clone());
                    m.ok = false;
                    m.n = got;
                    s.end_turn(1);
                }
            }
            (Phase::Round, Action::Next) => {
                s.seats.get_mut(pid).unwrap().ready = true;
                if s.seats.values().all(|x| x.ready) {
                    s.dealer = (s.dealer + 1) % s.n();
                    s.phase = Phase::Play;
                    s.deal();
                }
            }
            (Phase::Over, Action::Rematch) => {
                for x in s.seats.values_mut() {
                    x.score = 0;
                }
                s.team_score = [0, 0];
                s.winner = None;
                s.win_team = None;
                s.round = 0;
                s.dealer = (s.dealer + 1) % s.n();
                s.phase = Phase::Play;
                s.arrange();
                s.deal();
            }
            _ => {}
        }
    }

    const BOTS: bool = true;

    fn bot(s: &mut State, pid: &str) -> Option<Action> {
        if !s.seats.contains_key(pid) {
            return None;
        }
        match s.phase {
            Phase::Setup => (s.order[0] == pid).then(|| {
                // An all-bot table tries the house rules now and then.
                let rules = Rules {
                    jump_in: s.rng.chance(0.5),
                    stack: s.rng.chance(0.5),
                    stack4: s.rng.chance(0.5),
                    random: s.rng.chance(0.5),
                    teams: s.rng.chance(0.5),
                    seven_zero: s.rng.chance(0.5),
                };
                Action::Mode { single: false, rules: Some(rules.fixed(s.n())) }
            }),
            Phase::Round => (!s.seats[pid].ready).then_some(Action::Next),
            Phase::Over => None,
            Phase::Play => bot_play(s, pid),
        }
    }

    fn public_view(s: &State) -> Public {
        let players = s
            .order
            .iter()
            .map(|p| {
                let x = &s.seats[p];
                (
                    p.clone(),
                    PubSeat {
                        cards: x.hand.len(),
                        uno: x.called && x.hand.len() == 1,
                        score: x.score,
                        ready: x.ready,
                        team: s.team.get(p).copied(),
                    },
                )
            })
            .collect();
        Public {
            phase: s.phase,
            order: s.order.clone(),
            turn: s.order.get(s.turn).cloned().unwrap_or_default(),
            dir: s.dir,
            color: s.color,
            top: s.discard.last().copied(),
            deck: s.deck.len(),
            discard: s.discard.len(),
            players,
            exposed: s
                .exposed
                .iter()
                .filter(|x| s.phase == Phase::Play && s.seats[*x].hand.len() == 1 && !s.seats[*x].called)
                .cloned()
                .collect(),
            challenge: s.challenge.as_ref().map(|c| PubChallenge { by: c.by.clone(), target: c.target.clone(), prev: c.prev }),
            stack: s.stack.clone(),
            drawing: s.drawn.is_some(),
            log: s.log.clone(),
            round: s.round,
            single: s.single,
            goal: GOAL,
            chooser: s.order.first().cloned().unwrap_or_default(),
            rules: s.rules,
            teams_ok: teams_ok(s.n()),
            team_score: s.rules.teams.then_some(s.team_score),
            result: s.result.clone(),
            winner: s.winner.clone(),
            win_team: s.win_team,
        }
    }

    fn private_view(s: &State, pid: &str) -> Private {
        let public = Self::public_view(s);
        let Some(seat) = s.seats.get(pid) else {
            return Private { public, spectator: true, mine: None };
        };
        let mut hand = seat.hand.clone();
        sort_hand(&mut hand);
        let my_turn = s.phase == Phase::Play && s.current() == pid;
        // Teammates see each other's hands, on their own phones only.
        let partners = s
            .partners(pid)
            .into_iter()
            .map(|p| {
                let mut hand = s.seats[&p].hand.clone();
                sort_hand(&mut hand);
                Partner { pid: p, hand }
            })
            .collect();
        let mine = Mine {
            me: pid.into(),
            hand,
            playable: s.playable(pid),
            my_turn,
            drawn: if my_turn { s.drawn } else { None },
            can_draw: my_turn && s.challenge.is_none() && s.stack.is_none() && s.drawn.is_none(),
            can_keep: my_turn && s.drawn.is_some(),
            can_uno: s.can_uno(pid),
            called: seat.called,
            catch: s.catchable(pid),
            respond: s.challenge.as_ref().filter(|c| c.target == pid).map(|c| c.by.clone()),
            facing: s.stack.as_ref().filter(|_| my_turn).map(|x| x.n),
            jump: s.jump_cards(pid).first().copied(),
            team: s.team.get(pid).copied(),
            partners,
            choose: s.phase == Phase::Setup && s.order[0] == pid,
            can_next: s.phase == Phase::Round && !seat.ready,
            can_rematch: s.phase == Phase::Over,
            buzz: seat.buzz,
        };
        Private { public, spectator: false, mine: Some(mine) }
    }
}

// -------------------------------------------------------------------- bot

/// The colour a hand would most like to call (most cards, then most points).
fn best_colour(hand: &[Card], rng: &mut Rng) -> Col {
    let mut best = *rng.pick(&COLOURS).unwrap();
    let mut score = 0;
    for c in COLOURS {
        let v: u32 = hand.iter().filter(|x| x.c == c).map(|x| 10 + x.points()).sum();
        if v > score {
            score = v;
            best = c;
        }
    }
    best
}

/// Plays sensibly with only its own hand, its teammates' hands and the
/// public table:
/// - attacks (Skip, Draw Two, Draw Four) when the next player is close to
///   going out, otherwise keeps its wilds for when nothing else fits;
/// - prefers cards that keep play in the colour it holds most of, and
///   dumps high-scoring cards early;
/// - never bluffs a Draw Four, and challenges one now and then;
/// - usually calls UNO in time, sometimes late, and catches others who forget;
/// - jump-in: jumps in about half the times it can, so people get their
///   chance first (the main screen asks bots only about once a second);
/// - stacking: answers a +2 / +4 with its own when it holds one, saving
///   +4s for when it has no +2;
/// - teams: never hits a teammate with a Skip or a Draw card, skips to a
///   teammate close to going out, calls a wild in the colour a teammate
///   about to go out holds, and doesn't jump in on a teammate's turn
///   (except to take a stack off them);
/// - 0/7: likes a 7 or a 0 when the hand it would get is smaller than its
///   own, swaps with the player holding the fewest cards (in teams, with a
///   teammate when no opponent holds fewer cards than it does).
fn bot_play(s: &mut State, pid: &str) -> Option<Action> {
    if s.catchable(pid).is_some() && s.rng.chance(0.6) {
        return Some(Action::Catch { target: None });
    }
    let seat = &s.seats[pid];
    if seat.hand.len() == 1 && !seat.called && s.exposed.iter().any(|x| x == pid) && s.rng.chance(0.5) {
        return Some(Action::Uno);
    }
    if s.current() != pid {
        return bot_jump(s, pid);
    }
    let playable = s.playable(pid);
    let hand = s.seats[pid].hand.clone();
    if !playable.is_empty() && hand.len() == 2 && !s.seats[pid].called && s.rng.chance(0.85) {
        return Some(Action::Uno);
    }
    let next = s.next_pid();
    if s.stack.is_some() || s.challenge.is_some() {
        // Pass the stack on, unless it would land on a teammate.
        if !playable.is_empty() && !s.mates(pid, &next) && s.rng.chance(0.9) {
            let pick = |v: u8| playable.iter().copied().find(|id| hand.iter().any(|c| c.id == *id && c.v == v));
            let id = pick(DRAW2).or_else(|| pick(WILD4)).unwrap();
            let c = *hand.iter().find(|x| x.id == id).unwrap();
            let color = c.is_wild().then(|| {
                let rest: Vec<Card> = hand.iter().copied().filter(|x| x.id != id).collect();
                best_colour(&rest, &mut s.rng)
            });
            return Some(Action::Play { card: id, color, target: None });
        }
        if let Some(ch) = &s.challenge {
            let their = s.seats[&ch.by].hand.len();
            // Bluffs are more likely from big hands; challenge only sometimes.
            let p = if their >= 5 { 0.35 } else { 0.15 };
            return Some(if s.rng.chance(p) { Action::Challenge } else { Action::Accept });
        }
        return Some(Action::Accept);
    }
    if playable.is_empty() {
        return Some(if s.drawn.is_some() { Action::Keep } else { Action::Draw });
    }
    let mate_next = s.mates(pid, &next);
    let threat = !mate_next && s.seats[&next].hand.len() <= 2;
    // Who plays after a Skip: a teammate close to going out is worth it.
    let after = s.order[s.step(s.turn, 2)].clone();
    let mate_after = s.mates(pid, &after) && s.seats[&after].hand.len() <= 3;
    let holds_colour = hand.iter().any(|c| c.c == s.color);
    let mut best: Option<(i64, Card)> = None;
    for id in &playable {
        let c = *hand.iter().find(|x| x.id == *id).unwrap();
        if c.v == WILD4 && holds_colour {
            continue; // honest bot
        }
        let rest: Vec<Card> = hand.iter().copied().filter(|x| x.id != c.id).collect();
        let mut v: i64 = c.points() as i64;
        if c.is_wild() {
            v -= if rest.len() <= 1 { 0 } else { 70 };
        } else {
            // Following cards of the same colour stay playable.
            v += 8 * rest.iter().filter(|x| x.c == c.c).count() as i64;
        }
        if s.rules.seven_zero && !rest.is_empty() {
            // 0/7: worth it when the hand coming in is smaller than ours.
            v += 12 * match c.v {
                7 => {
                    let t = swap_pick(s, pid, rest.len());
                    if s.mates(pid, &t) { 0 } else { rest.len() as i64 - s.seats[&t].hand.len() as i64 }
                }
                0 => {
                    let from = &s.order[s.step(s.index(pid).unwrap(), s.n() - 1)];
                    rest.len() as i64 - s.seats[from].hand.len() as i64
                }
                _ => 0,
            };
        }
        if matches!(c.v, SKIP | REVERSE | DRAW2 | WILD4) {
            v += if mate_next && c.v != REVERSE {
                -200 // never on your own teammate
            } else if threat {
                80
            } else if mate_after && matches!(c.v, SKIP | DRAW2) {
                60
            } else {
                -5
            };
        }
        v += s.rng.below(6) as i64;
        if best.map_or(true, |(b, _)| v > b) {
            best = Some((v, c));
        }
    }
    let Some((_, card)) = best else {
        // Only a dishonest Draw Four fits: draw instead.
        return Some(if s.drawn.is_some() { Action::Keep } else { Action::Draw });
    };
    let color = card.is_wild().then(|| {
        // Help a teammate about to go out, else the colour it holds most of.
        let close = s.partners(pid).into_iter().filter(|p| s.seats[p].hand.len() <= 2).min_by_key(|p| s.seats[p].hand.len());
        match close {
            Some(p) => {
                let theirs = s.seats[&p].hand.clone();
                best_colour(&theirs, &mut s.rng)
            }
            None => {
                let rest: Vec<Card> = hand.iter().copied().filter(|x| x.id != card.id).collect();
                best_colour(&rest, &mut s.rng)
            }
        }
    });
    let target = s.needs_target(pid, &card).then(|| swap_pick(s, pid, hand.len() - 1));
    Some(Action::Play { card: card.id, color, target })
}

/// 0/7: who to swap with, holding `mine` cards after the 7. Without teams,
/// the player with the fewest cards. With teams, the swap that leaves the
/// bot's side with the smallest hand, then the opponents with the biggest:
/// an opponent with fewer cards than the bot, else a teammate (a swap
/// inside the team costs it nothing, one with a bigger opponent hand would).
fn swap_pick(s: &State, pid: &str, mine: usize) -> String {
    let len = |p: &str| if p == pid { mine } else { s.seats[p].hand.len() };
    let i = s.index(pid).unwrap();
    let mut best: Option<((usize, i64, i64), String)> = None;
    // Others in play order from the bot, so ties go to whoever plays next.
    for k in 1..s.n() {
        let t = s.order[s.step(i, k)].clone();
        let after = |p: &str| if p == pid { len(&t) } else if p == t { mine } else { len(p) };
        let side = |p: &str| p == pid || s.mates(pid, p);
        let ours = s.order.iter().filter(|p| side(p)).map(|p| after(p)).min().unwrap_or(0);
        let theirs: Vec<usize> = s.order.iter().filter(|p| !side(p)).map(|p| after(p)).collect();
        let key = (
            ours,
            -(theirs.iter().copied().min().unwrap_or(0) as i64),
            -(theirs.iter().sum::<usize>() as i64),
        );
        if best.as_ref().map_or(true, |(b, _)| key < *b) {
            best = Some((key, t));
        }
    }
    best.unwrap().1
}

/// Out of turn: jump in now and then.
fn bot_jump(s: &mut State, pid: &str) -> Option<Action> {
    let id = *s.jump_cards(pid).first()?;
    let up = s.current().to_string();
    let i = s.index(pid)?;
    let after = s.order[s.step(i, 1)].clone();
    let p = if s.mates(pid, &up) {
        // Don't take a teammate's turn, but do take a stack off them.
        if s.stack.is_some() { 0.9 } else { return None }
    } else if s.stack.is_some() && s.mates(pid, &after) {
        return None; // the stack would land on a teammate
    } else {
        0.45
    };
    if !s.rng.chance(p) {
        return None;
    }
    let c = *s.hand(pid).iter().find(|c| c.id == id)?;
    let target = s.needs_target(pid, &c).then(|| swap_pick(s, pid, s.hand(pid).len() - 1));
    Some(Action::Jump { card: id, target })
}

// ------------------------------------------------------------------ views

#[derive(Clone, Debug, Serialize)]
pub struct PubSeat {
    pub cards: usize,
    /// Holds one card and has called UNO.
    pub uno: bool,
    pub score: u32,
    pub ready: bool,
    /// Teams: 0 or 1.
    pub team: Option<u8>,
}

#[derive(Clone, Debug, Serialize)]
pub struct PubChallenge {
    pub by: String,
    pub target: String,
    pub prev: Col,
}

#[derive(Clone, Debug, Serialize)]
pub struct Public {
    pub phase: Phase,
    pub order: Vec<String>,
    pub turn: String,
    pub dir: i8,
    pub color: Col,
    pub top: Option<Card>,
    pub deck: usize,
    pub discard: usize,
    pub players: BTreeMap<String, PubSeat>,
    /// Forgot to call UNO and can be caught.
    pub exposed: Vec<String>,
    pub challenge: Option<PubChallenge>,
    /// The running Draw stack the current player faces.
    pub stack: Option<Stack>,
    /// The current player drew a card that fits and is deciding.
    pub drawing: bool,
    pub log: Vec<Moment>,
    pub round: u32,
    pub single: Option<bool>,
    pub goal: u32,
    pub chooser: String,
    pub rules: Rules,
    /// Whether this table can play in teams (4, 6 or 8 players).
    pub teams_ok: bool,
    /// Teams: the two team scores.
    pub team_score: Option<[u32; 2]>,
    pub result: Option<RoundResult>,
    pub winner: Option<String>,
    pub win_team: Option<u8>,
}

/// A teammate's hand, for that teammate's phone only.
#[derive(Clone, Debug, Serialize)]
pub struct Partner {
    pub pid: String,
    pub hand: Vec<Card>,
}

#[derive(Clone, Debug, Serialize)]
pub struct Mine {
    pub me: String,
    pub hand: Vec<Card>,
    pub playable: Vec<u8>,
    pub my_turn: bool,
    pub drawn: Option<u8>,
    pub can_draw: bool,
    pub can_keep: bool,
    pub can_uno: bool,
    pub called: bool,
    /// Who this phone can catch right now.
    pub catch: Option<String>,
    /// Who played the Wild Draw Four this phone must answer.
    pub respond: Option<String>,
    /// The Draw stack this phone must answer or take.
    pub facing: Option<u32>,
    /// A card this phone can jump in with right now.
    pub jump: Option<u8>,
    pub team: Option<u8>,
    pub partners: Vec<Partner>,
    pub choose: bool,
    pub can_next: bool,
    pub can_rematch: bool,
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

export_game!(Uno);

#[cfg(test)]
mod tests;
