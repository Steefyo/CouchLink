//! UNO. The TV shows the discard pile, the colour in play, the direction and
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

fn hand_points(h: &[Card]) -> u32 {
    h.iter().map(Card::points).sum()
}

fn sort_hand(h: &mut [Card]) {
    h.sort_by_key(|c| (c.c, c.v, c.id));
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

/// Something the TV can show: one entry per thing that happened.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct Moment {
    pub seq: u32,
    /// deal, play, draw, keep, pass, skip, reverse, draw2, wild4,
    /// challenge, uno, catch, reshuffle, win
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
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct RoundResult {
    pub winner: String,
    pub points: u32,
    pub card: Card,
    /// Every hand left at the end, revealed for the scoring.
    pub hands: BTreeMap<String, Vec<Card>>,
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
    /// Holds one card without having called UNO; catchable until the next
    /// player acts.
    pub exposed: Option<String>,
    pub log: Vec<Moment>,
    pub seq: u32,
    pub round: u32,
    pub result: Option<RoundResult>,
    pub winner: Option<String>,
    pub rng: Rng,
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
    pub fn top(&self) -> &Card {
        self.discard.last().expect("a discard pile during play")
    }
    fn moment(&mut self, kind: &str, by: &str) -> &mut Moment {
        self.seq += 1;
        self.log.push(Moment {
            seq: self.seq, kind: kind.into(), by: by.into(), target: None, card: None, color: None, n: 0, ok: false,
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
            if self.exposed.as_deref() == Some(pid) {
                self.exposed = None;
            }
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
        if self.phase != Phase::Play || self.current() != pid || self.challenge.is_some() {
            return vec![];
        }
        let top = *self.top();
        let hand = self.hand(pid);
        match self.drawn {
            Some(id) => hand.iter().filter(|c| c.id == id && c.fits(&top, self.color)).map(|c| c.id).collect(),
            None => hand.iter().filter(|c| c.fits(&top, self.color)).map(|c| c.id).collect(),
        }
    }

    pub fn can_uno(&self, pid: &str) -> bool {
        let Some(s) = self.seats.get(pid) else { return false };
        if self.phase != Phase::Play || s.called {
            return false;
        }
        s.hand.len() == 1 || (s.hand.len() == 2 && !self.playable(pid).is_empty())
    }

    /// The player `pid` could catch right now.
    pub fn catchable(&self, pid: &str) -> Option<String> {
        let x = self.exposed.as_ref()?;
        let s = self.seats.get(x)?;
        (self.phase == Phase::Play && self.seats.contains_key(pid) && x != pid && s.hand.len() == 1 && !s.called)
            .then(|| x.clone())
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
        self.exposed = None;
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

    /// Plays card `id` from `pid`'s hand (already checked legal).
    fn play(&mut self, pid: &str, id: u8, color: Col) {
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
        if left == 1 && !called {
            self.exposed = Some(pid.into());
        }
        if left == 0 {
            return self.win(pid, card);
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
        // A final Draw Two / Draw Four still lands on the next player.
        let k = match card.v {
            DRAW2 => 2,
            WILD4 => 4,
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
        let points: u32 = hands.values().map(|h| hand_points(h)).sum();
        let seat = self.seats.get_mut(pid).unwrap();
        seat.score += points;
        let total = seat.score;
        let m = self.moment("win", pid);
        m.card = Some(card);
        m.n = points;
        self.result = Some(RoundResult { winner: pid.into(), points, card, hands });
        self.exposed = None;
        self.drawn = None;
        self.challenge = None;
        for s in self.seats.values_mut() {
            s.ready = false;
        }
        if self.single == Some(true) || total >= GOAL {
            self.phase = Phase::Over;
            self.winner = Some(pid.into());
        } else {
            self.phase = Phase::Round;
        }
    }
}

// ---------------------------------------------------------------- actions

#[derive(Clone, Debug, Deserialize)]
#[serde(tag = "type", rename_all = "lowercase")]
pub enum Action {
    /// Setup: to 500 points, or a single round.
    Mode { single: bool },
    /// Play a card; a wild needs the colour.
    Play {
        card: u8,
        #[serde(default)]
        color: Option<Col>,
    },
    /// Draw one card instead of playing.
    Draw,
    /// Keep the card just drawn and end the turn.
    Keep,
    /// Take the Wild Draw Four.
    Accept,
    /// Challenge the Wild Draw Four.
    Challenge,
    Uno,
    Catch,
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
        exposed: None,
        log: vec![],
        seq: 0,
        round: 0,
        result: None,
        winner: None,
        rng: Rng::new(seed),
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
            (Phase::Setup, Action::Mode { single }) => {
                if s.order[0] == pid {
                    s.single = Some(single);
                    s.phase = Phase::Play;
                    s.deal();
                }
            }
            (Phase::Play, Action::Uno) => {
                if s.can_uno(pid) {
                    s.seats.get_mut(pid).unwrap().called = true;
                    if s.exposed.as_deref() == Some(pid) {
                        s.exposed = None;
                    }
                    s.moment("uno", pid);
                }
            }
            (Phase::Play, Action::Catch) => {
                if let Some(x) = s.catchable(pid) {
                    s.exposed = None;
                    let got = s.penalty(&x, 2) as u32;
                    let m = s.moment("catch", pid);
                    m.target = Some(x);
                    m.n = got;
                }
            }
            (Phase::Play, Action::Play { card, color }) => {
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
                if s.exposed.as_deref() != Some(pid) {
                    s.exposed = None;
                }
                s.play(pid, card, colour);
            }
            (Phase::Play, Action::Draw) => {
                if s.current() != pid || s.challenge.is_some() || s.drawn.is_some() {
                    return;
                }
                if s.exposed.as_deref() != Some(pid) {
                    s.exposed = None;
                }
                match s.draw_card() {
                    None => {
                        s.moment("pass", pid);
                        s.end_turn(1);
                    }
                    Some(c) => {
                        s.seats.get_mut(pid).unwrap().hand.push(c);
                        s.seats.get_mut(pid).unwrap().called = false;
                        s.exposed = None;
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
                    if s.exposed.as_deref() != Some(pid) {
                        s.exposed = None;
                    }
                    s.moment("keep", pid);
                    s.end_turn(1);
                }
            }
            (Phase::Play, Action::Accept) => {
                let Some(ch) = s.challenge.clone() else { return };
                if ch.target != pid {
                    return;
                }
                s.challenge = None;
                s.exposed = None;
                let got = s.penalty(pid, 4) as u32;
                let m = s.moment("wild4", &ch.by);
                m.target = Some(pid.into());
                m.n = got;
                s.end_turn(1);
            }
            (Phase::Play, Action::Challenge) => {
                let Some(ch) = s.challenge.clone() else { return };
                if ch.target != pid {
                    return;
                }
                s.challenge = None;
                s.exposed = None;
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
                s.winner = None;
                s.round = 0;
                s.dealer = (s.dealer + 1) % s.n();
                s.phase = Phase::Play;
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
            Phase::Setup => (s.order[0] == pid).then_some(Action::Mode { single: false }),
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
                (p.clone(), PubSeat { cards: x.hand.len(), uno: x.called && x.hand.len() == 1, score: x.score, ready: x.ready })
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
                .clone()
                .filter(|x| s.phase == Phase::Play && s.seats[x].hand.len() == 1 && !s.seats[x].called),
            challenge: s.challenge.as_ref().map(|c| PubChallenge { by: c.by.clone(), target: c.target.clone(), prev: c.prev }),
            drawing: s.drawn.is_some(),
            log: s.log.clone(),
            round: s.round,
            single: s.single,
            goal: GOAL,
            chooser: s.order.first().cloned().unwrap_or_default(),
            result: s.result.clone(),
            winner: s.winner.clone(),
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
        let mine = Mine {
            me: pid.into(),
            hand,
            playable: s.playable(pid),
            my_turn,
            drawn: if my_turn { s.drawn } else { None },
            can_draw: my_turn && s.challenge.is_none() && s.drawn.is_none(),
            can_keep: my_turn && s.drawn.is_some(),
            can_uno: s.can_uno(pid),
            called: seat.called,
            catch: s.catchable(pid),
            respond: s.challenge.as_ref().filter(|c| c.target == pid).map(|c| c.by.clone()),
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

/// Plays sensibly with only its own hand and the public table:
/// - attacks (Skip, Draw Two, Draw Four) when the next player is close to
///   going out, otherwise keeps its wilds for when nothing else fits;
/// - prefers cards that keep play in the colour it holds most of, and
///   dumps high-scoring cards early;
/// - never bluffs a Draw Four, and challenges one now and then;
/// - usually calls UNO in time, sometimes late, and catches others who forget.
fn bot_play(s: &mut State, pid: &str) -> Option<Action> {
    if s.catchable(pid).is_some() && s.rng.chance(0.6) {
        return Some(Action::Catch);
    }
    let seat = &s.seats[pid];
    if seat.hand.len() == 1 && !seat.called && s.exposed.as_deref() == Some(pid) && s.rng.chance(0.5) {
        return Some(Action::Uno);
    }
    if s.current() != pid {
        return None;
    }
    if let Some(ch) = &s.challenge {
        if ch.target != pid {
            return None;
        }
        let their = s.seats[&ch.by].hand.len();
        // Bluffs are more likely from big hands; challenge only sometimes.
        let p = if their >= 5 { 0.35 } else { 0.15 };
        return Some(if s.rng.chance(p) { Action::Challenge } else { Action::Accept });
    }
    let playable = s.playable(pid);
    if playable.is_empty() {
        return Some(if s.drawn.is_some() { Action::Keep } else { Action::Draw });
    }
    let hand = s.seats[pid].hand.clone();
    if hand.len() == 2 && !s.seats[pid].called && s.rng.chance(0.85) {
        return Some(Action::Uno);
    }
    let next = s.next_pid();
    let threat = s.seats[&next].hand.len() <= 2;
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
        if matches!(c.v, SKIP | REVERSE | DRAW2 | WILD4) {
            v += if threat { 80 } else { -5 };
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
        let rest: Vec<Card> = hand.iter().copied().filter(|x| x.id != card.id).collect();
        best_colour(&rest, &mut s.rng)
    });
    Some(Action::Play { card: card.id, color })
}

// ------------------------------------------------------------------ views

#[derive(Clone, Debug, Serialize)]
pub struct PubSeat {
    pub cards: usize,
    /// Holds one card and has called UNO.
    pub uno: bool,
    pub score: u32,
    pub ready: bool,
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
    pub exposed: Option<String>,
    pub challenge: Option<PubChallenge>,
    /// The current player drew a card that fits and is deciding.
    pub drawing: bool,
    pub log: Vec<Moment>,
    pub round: u32,
    pub single: Option<bool>,
    pub goal: u32,
    pub chooser: String,
    pub result: Option<RoundResult>,
    pub winner: Option<String>,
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
