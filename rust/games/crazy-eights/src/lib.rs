//! Crazy Eights and its Dutch cousin Pesten, with a standard deck of cards.
//! The main screen shows the discard pile, the suit in play, the direction, a draw
//! stack building up and how many cards everyone holds. Each phone holds its
//! own hand, with the playable cards lit.
//!
//! The first player picks the rules at the start.
//!
//! **Crazy Eights** (the classic rules):
//! - One 52-card deck (two for 6–8 players). 7 cards each with two players,
//!   5 with more.
//! - Match the top card by suit or by rank. An eight is wild: it fits on
//!   anything and its player names the next suit.
//! - On your turn you may draw instead of playing (you must when nothing
//!   fits). Chosen at the start: draw one card (if it fits you may play it,
//!   otherwise your turn ends), or keep drawing until you draw one that fits.
//!
//! **Pesten** (the most common house rules):
//! - The same deck plus two jokers per deck. 7 cards each with up to four
//!   players, 5 with more.
//! - Match the top card by suit or by rank. Special cards:
//!   - **2**: the next player draws two. **Joker** (fits on anything): the
//!     next player draws five. Draw cards stack: a player who has to draw may
//!     put a 2 or a joker on top instead, and the next player owes the total.
//!     Whoever takes the stack draws it all and their turn ends. After a
//!     joker anything may be played.
//!   - **7**: play again (another card, or draw one).
//!   - **8**: the next player is skipped.
//!   - **Ace**: reverses the direction.
//!   - **Jack** (Boer): wild, fits on anything but a draw stack; its player
//!     names the next suit.
//! - Drawing is always one card; a drawn card that fits may be played.
//! - **Laatste kaart**: with one card left you must say "last card". Call it
//!   before playing your second-to-last card, or right after. Until the next
//!   player acts, anyone can catch a player who forgot: they draw two.
//!
//! Both:
//! - The first card turned up is never a special card (it goes back into the
//!   deck). The player left of the dealer starts.
//! - When the draw pile runs out the discard pile (all but the top card) is
//!   reshuffled. If nobody can draw or play for a whole round, the round ends
//!   blocked and the hand with the fewest points wins it.
//! - The first player out of cards wins the round and scores the cards left
//!   in the other hands: eights (Crazy Eights) and jokers 50, Jacks in Pesten
//!   20, other picture cards 10, aces 1, the rest their number. A final
//!   draw card in Pesten still lands on the next player.
//! - Chosen at the start: play to 100 points, or a single round.

use std::collections::BTreeMap;

use couchlink_core::{export_game, Game, Player, Rng};
use serde::{Deserialize, Serialize};

pub const GOAL: u32 = 100;
const LOG: usize = 14;

pub const ACE: u8 = 1;
pub const JACK: u8 = 11;
pub const QUEEN: u8 = 12;
pub const KING: u8 = 13;

// ------------------------------------------------------------------ cards

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[serde(rename_all = "lowercase")]
pub enum Suit {
    Clubs,
    Diamonds,
    Spades,
    Hearts,
    Joker,
}

pub const SUITS: [Suit; 4] = [Suit::Clubs, Suit::Diamonds, Suit::Spades, Suit::Hearts];

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum Rules {
    Eights,
    Pesten,
}

/// One card. `r` is 1 (ace) to 13 (king), 0 for a joker.
#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct Card {
    pub id: u8,
    pub s: Suit,
    pub r: u8,
}

impl Card {
    pub fn is_joker(&self) -> bool {
        self.s == Suit::Joker
    }
    /// A wild that names the next suit: the eight, or the jack in Pesten.
    pub fn names_suit(&self, rules: Rules) -> bool {
        !self.is_joker()
            && match rules {
                Rules::Eights => self.r == 8,
                Rules::Pesten => self.r == JACK,
            }
    }
    /// How many cards this makes the next player draw (Pesten only).
    pub fn draws(&self, rules: Rules) -> u32 {
        match rules {
            Rules::Eights => 0,
            Rules::Pesten if self.is_joker() => 5,
            Rules::Pesten if self.r == 2 => 2,
            Rules::Pesten => 0,
        }
    }
    /// A card with an effect, which may not start the discard pile.
    pub fn special(&self, rules: Rules) -> bool {
        match rules {
            Rules::Eights => self.r == 8,
            Rules::Pesten => self.is_joker() || matches!(self.r, 2 | 7 | 8 | ACE | JACK),
        }
    }
    pub fn points(&self, rules: Rules) -> u32 {
        if self.is_joker() {
            return 50;
        }
        match (rules, self.r) {
            (Rules::Eights, 8) => 50,
            (Rules::Pesten, JACK) => 20,
            (_, JACK..=KING) => 10,
            (_, r) => r as u32,
        }
    }
    /// Whether this card may go on `top` while `suit` is in play (`None`:
    /// anything goes, after a joker).
    pub fn fits(&self, top: &Card, suit: Option<Suit>, rules: Rules) -> bool {
        if self.is_joker() || self.names_suit(rules) {
            return true;
        }
        match suit {
            None => true,
            Some(s) => self.s == s || (!top.is_joker() && self.r == top.r),
        }
    }
}

pub fn deck_count(players: usize) -> usize {
    if players >= 6 {
        2
    } else {
        1
    }
}

pub fn full_deck(rules: Rules, decks: usize) -> Vec<Card> {
    let mut d = Vec::new();
    for _ in 0..decks {
        for s in SUITS {
            for r in 1..=KING {
                d.push(Card { id: d.len() as u8, s, r });
            }
        }
        if rules == Rules::Pesten {
            for _ in 0..2 {
                d.push(Card { id: d.len() as u8, s: Suit::Joker, r: 0 });
            }
        }
    }
    d
}

pub fn hand_size(rules: Rules, players: usize) -> usize {
    match rules {
        Rules::Eights if players == 2 => 7,
        Rules::Eights => 5,
        Rules::Pesten if players <= 4 => 7,
        Rules::Pesten => 5,
    }
}

fn hand_points(h: &[Card], rules: Rules) -> u32 {
    h.iter().map(|c| c.points(rules)).sum()
}

fn sort_hand(h: &mut [Card]) {
    h.sort_by_key(|c| (c.s, if c.r == ACE { 14 } else { c.r }, c.id));
}

// ------------------------------------------------------------------ state

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum Phase {
    /// The first player picks the rules and the length.
    Setup,
    Play,
    /// A round is over; everyone taps Next round.
    Round,
    Over,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Seat {
    pub hand: Vec<Card>,
    /// Called "last card" for the card they are about to hold alone.
    pub called: bool,
    pub score: u32,
    pub ready: bool,
    /// Bumped whenever this player is made to draw, so the phone vibrates.
    pub buzz: u32,
}

/// Something the main screen can show: one entry per thing that happened.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct Moment {
    pub seq: u32,
    /// deal, play, draw, keep, pass, skip, reverse, again, stack, take,
    /// last, catch, reshuffle, win, blocked
    pub kind: String,
    pub by: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub target: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub card: Option<Card>,
    /// The suit named with a wild.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub suit: Option<Suit>,
    /// Cards drawn, cards owed on a stack, cards left, or points scored.
    #[serde(default)]
    pub n: u32,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct RoundResult {
    pub winner: String,
    pub points: u32,
    /// The winning card (none when the round was blocked).
    pub card: Option<Card>,
    pub blocked: bool,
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
    pub rules: Rules,
    /// None until chosen in the Setup phase.
    pub single: Option<bool>,
    /// Crazy Eights: keep drawing until a card fits.
    pub until: bool,
    /// The suit in play; None means anything goes (after a joker).
    pub suit: Option<Suit>,
    pub turn: usize,
    /// 1 down the order, -1 the other way.
    pub dir: i8,
    pub dealer: usize,
    /// Cards the current player owes unless they stack another draw card.
    pub stack: u32,
    /// The card the current player just drew and may still play.
    pub drawn: Option<u8>,
    /// Cards drawn this turn (draw-until mode).
    pub drew: u32,
    /// The current player plays again after a 7.
    pub again: bool,
    /// Holds one card without having called it; catchable until the next
    /// player acts.
    pub exposed: Option<String>,
    /// Turns in a row passed with nothing left to draw.
    pub passes: usize,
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
    pub fn hand(&self, pid: &str) -> &[Card] {
        &self.seats[pid].hand
    }
    fn moment(&mut self, kind: &str, by: &str) -> &mut Moment {
        self.seq += 1;
        self.log.push(Moment { seq: self.seq, kind: kind.into(), by: by.into(), target: None, card: None, suit: None, n: 0 });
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
            self.seats.get_mut(pid).unwrap().called = false;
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

    /// Cards `pid` may play right now (empty when it isn't their move).
    pub fn playable(&self, pid: &str) -> Vec<u8> {
        if self.phase != Phase::Play || self.current() != pid {
            return vec![];
        }
        let top = *self.top();
        let hand = self.hand(pid);
        if self.stack > 0 {
            return hand.iter().filter(|c| c.draws(self.rules) > 0).map(|c| c.id).collect();
        }
        hand.iter()
            .filter(|c| self.drawn.map_or(true, |id| c.id == id))
            .filter(|c| c.fits(&top, self.suit, self.rules))
            .map(|c| c.id)
            .collect()
    }

    pub fn can_draw(&self, pid: &str) -> bool {
        self.phase == Phase::Play && self.current() == pid && self.stack == 0 && self.drawn.is_none()
    }

    pub fn can_last(&self, pid: &str) -> bool {
        let Some(s) = self.seats.get(pid) else { return false };
        if self.phase != Phase::Play || self.rules != Rules::Pesten || s.called {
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
        let n = self.n();
        let mut deck = full_deck(self.rules, deck_count(n));
        self.rng.shuffle(&mut deck);
        self.deck = deck;
        self.discard.clear();
        for s in self.seats.values_mut() {
            s.hand.clear();
            s.called = false;
            s.ready = false;
        }
        for _ in 0..hand_size(self.rules, n) {
            for k in 1..=n {
                let pid = self.order[(self.dealer + k) % n].clone();
                let c = self.deck.pop().unwrap();
                self.seats.get_mut(&pid).unwrap().hand.push(c);
            }
        }
        // A special card turned up goes back into the deck.
        loop {
            let c = self.deck.pop().unwrap();
            if !c.special(self.rules) {
                self.discard.push(c);
                break;
            }
            self.deck.insert(0, c);
            self.rng.shuffle(&mut self.deck);
        }
        let top = *self.top();
        self.suit = Some(top.s);
        self.dir = 1;
        self.stack = 0;
        self.drawn = None;
        self.drew = 0;
        self.again = false;
        self.exposed = None;
        self.passes = 0;
        self.result = None;
        self.round += 1;
        self.turn = (self.dealer + 1) % n;
        let dealer = self.order[self.dealer].clone();
        self.moment("deal", &dealer).card = Some(top);
    }

    fn end_turn(&mut self, k: usize) {
        self.drawn = None;
        self.drew = 0;
        self.again = false;
        self.turn = self.step(self.turn, k);
    }

    /// Someone other than the exposed player acts: the catch window closes.
    fn acted(&mut self, pid: &str) {
        if self.exposed.as_deref() != Some(pid) {
            self.exposed = None;
        }
    }

    /// Plays card `id` from `pid`'s hand (already checked legal).
    fn play(&mut self, pid: &str, id: u8, named: Option<Suit>) {
        let rules = self.rules;
        let seat = self.seats.get_mut(pid).unwrap();
        let idx = seat.hand.iter().position(|c| c.id == id).unwrap();
        let card = seat.hand.remove(idx);
        let left = seat.hand.len();
        let called = seat.called;
        self.discard.push(card);
        self.suit = if card.is_joker() {
            None
        } else if card.names_suit(rules) {
            named
        } else {
            Some(card.s)
        };
        self.drawn = None;
        self.drew = 0;
        self.passes = 0;
        let m = self.moment("play", pid);
        m.card = Some(card);
        m.n = left as u32;
        if card.names_suit(rules) {
            m.suit = named;
        }
        if rules == Rules::Pesten && left == 1 && !called {
            self.exposed = Some(pid.into());
        }
        if left == 0 {
            return self.win(pid, card);
        }
        if rules == Rules::Eights {
            return self.end_turn(1);
        }
        let k = card.draws(rules);
        if k > 0 {
            self.stack += k;
            let t = self.next_pid();
            let total = self.stack;
            let m = self.moment("stack", pid);
            m.target = Some(t.clone());
            m.card = Some(card);
            m.n = total;
            self.seats.get_mut(&t).unwrap().buzz += 1;
            return self.end_turn(1);
        }
        match card.r {
            7 => {
                self.moment("again", pid);
                self.drawn = None;
                self.again = true;
            }
            8 => {
                let t = self.next_pid();
                self.moment("skip", pid).target = Some(t);
                self.end_turn(2);
            }
            ACE => {
                self.dir = -self.dir;
                self.moment("reverse", pid);
                self.end_turn(1);
            }
            _ => self.end_turn(1),
        }
    }

    fn win(&mut self, pid: &str, card: Card) {
        // A final draw card still lands on the next player.
        let k = card.draws(self.rules) + self.stack;
        if k > 0 && card.draws(self.rules) > 0 {
            let t = self.next_pid();
            let got = self.penalty(&t, k as usize) as u32;
            let m = self.moment("take", &t);
            m.n = got;
        }
        self.stack = 0;
        self.finish(pid, Some(card));
    }

    /// Nobody could draw or play for a whole round: the fewest points win.
    fn blocked(&mut self) {
        let rules = self.rules;
        let pid = (0..self.n())
            .map(|k| self.order[self.step(self.turn, k)].clone())
            .min_by_key(|p| hand_points(&self.seats[p].hand, rules))
            .unwrap();
        self.moment("blocked", &pid);
        self.finish(&pid, None);
    }

    fn finish(&mut self, pid: &str, card: Option<Card>) {
        let rules = self.rules;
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
        let points: u32 = hands.values().map(|h| hand_points(h, rules)).sum();
        let seat = self.seats.get_mut(pid).unwrap();
        seat.score += points;
        let total = seat.score;
        let m = self.moment("win", pid);
        m.card = card;
        m.n = points;
        self.result = Some(RoundResult { winner: pid.into(), points, card, blocked: card.is_none(), hands });
        self.exposed = None;
        self.drawn = None;
        self.drew = 0;
        self.again = false;
        self.stack = 0;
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
    /// Setup: the rules and the length (and, for Crazy Eights, draw-until).
    Start {
        rules: Rules,
        single: bool,
        #[serde(default)]
        until: bool,
    },
    /// Play a card; an eight (or a jack in Pesten) needs the suit.
    Play {
        card: u8,
        #[serde(default)]
        suit: Option<Suit>,
    },
    /// Draw one card instead of playing.
    Draw,
    /// Keep the card just drawn and end the turn.
    Keep,
    /// Take the draw stack (Pesten).
    Take,
    /// "Last card!" (Pesten).
    Last,
    Catch,
    /// Ready for the next round.
    Next,
    /// Play again with the same rules.
    Rematch,
    /// Back to the rules screen.
    Rules,
}

pub struct CrazyEights;

fn new_state(players: &[Player], seed: u64) -> State {
    let order: Vec<String> = players.iter().map(|p| p.pid.clone()).collect();
    let seats = order
        .iter()
        .map(|p| (p.clone(), Seat { hand: vec![], called: false, score: 0, ready: false, buzz: 0 }))
        .collect();
    State {
        phase: Phase::Setup,
        dealer: order.len().saturating_sub(1),
        order,
        seats,
        deck: vec![],
        discard: vec![],
        rules: Rules::Eights,
        single: None,
        until: false,
        suit: None,
        turn: 0,
        dir: 1,
        stack: 0,
        drawn: None,
        drew: 0,
        again: false,
        exposed: None,
        passes: 0,
        log: vec![],
        seq: 0,
        round: 0,
        result: None,
        winner: None,
        rng: Rng::new(seed),
    }
}

impl Game for CrazyEights {
    type State = State;
    type Action = Action;
    type Public = Public;
    type Private = Private;

    fn setup(players: &[Player], seed: u64) -> State {
        // The last seat deals first, so the first seat plays first.
        new_state(players, seed)
    }

    fn action(s: &mut State, pid: &str, a: Action) {
        if !s.seats.contains_key(pid) || s.order.len() < 2 {
            return;
        }
        match (s.phase, a) {
            (Phase::Setup, Action::Start { rules, single, until }) => {
                if s.order[0] == pid {
                    s.rules = rules;
                    s.single = Some(single);
                    s.until = until && rules == Rules::Eights;
                    s.phase = Phase::Play;
                    s.deal();
                }
            }
            (Phase::Play, Action::Last) => {
                if s.can_last(pid) {
                    s.seats.get_mut(pid).unwrap().called = true;
                    if s.exposed.as_deref() == Some(pid) {
                        s.exposed = None;
                    }
                    s.moment("last", pid);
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
            (Phase::Play, Action::Play { card, suit }) => {
                if !s.playable(pid).contains(&card) {
                    return;
                }
                let c = *s.hand(pid).iter().find(|c| c.id == card).unwrap();
                let named = if c.names_suit(s.rules) {
                    match suit {
                        Some(x) if x != Suit::Joker => Some(x),
                        _ => return,
                    }
                } else {
                    None
                };
                s.acted(pid);
                s.play(pid, card, named);
            }
            (Phase::Play, Action::Draw) => {
                if !s.can_draw(pid) {
                    return;
                }
                s.acted(pid);
                match s.draw_card() {
                    None => {
                        s.moment("pass", pid);
                        s.passes += 1;
                        if s.passes >= s.n() {
                            s.blocked();
                        } else {
                            s.end_turn(1);
                        }
                    }
                    Some(c) => {
                        s.passes = 0;
                        let seat = s.seats.get_mut(pid).unwrap();
                        seat.hand.push(c);
                        seat.called = false;
                        s.exposed = None;
                        s.drew += 1;
                        // Draw-until: one growing entry rather than one per card.
                        let merge = s.drew > 1
                            && s.log.last().is_some_and(|m| m.kind == "draw" && m.by == pid);
                        if merge {
                            s.seq += 1;
                            let seq = s.seq;
                            let m = s.log.last_mut().unwrap();
                            m.seq = seq;
                            m.n += 1;
                        } else {
                            s.moment("draw", pid).n = 1;
                        }
                        if c.fits(s.top(), s.suit, s.rules) {
                            s.drawn = Some(c.id);
                        } else if !s.until {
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
            (Phase::Play, Action::Take) => {
                if s.current() == pid && s.stack > 0 {
                    s.acted(pid);
                    let k = s.stack as usize;
                    s.stack = 0;
                    let got = s.penalty(pid, k) as u32;
                    s.moment("take", pid).n = got;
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
            (Phase::Over, Action::Rules) => {
                if s.order[0] == pid {
                    for x in s.seats.values_mut() {
                        x.score = 0;
                        x.hand.clear();
                    }
                    s.winner = None;
                    s.result = None;
                    s.round = 0;
                    s.single = None;
                    s.deck.clear();
                    s.discard.clear();
                    s.phase = Phase::Setup;
                }
            }
            _ => {}
        }
    }

    const BOTS: bool = true;

    fn bot(s: &mut State, pid: &str) -> Option<Action> {
        if !s.seats.contains_key(pid) || s.order.len() < 2 {
            return None;
        }
        match s.phase {
            Phase::Setup => (s.order[0] == pid).then(|| {
                let pesten = s.rng.chance(0.5);
                Action::Start { rules: if pesten { Rules::Pesten } else { Rules::Eights }, single: false, until: false }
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
                (p.clone(), PubSeat { cards: x.hand.len(), last: x.called && x.hand.len() == 1, score: x.score, ready: x.ready })
            })
            .collect();
        Public {
            phase: s.phase,
            order: s.order.clone(),
            turn: s.order.get(s.turn).cloned().unwrap_or_default(),
            dir: s.dir,
            rules: s.rules,
            until: s.until,
            suit: s.suit,
            top: s.discard.last().copied(),
            deck: s.deck.len(),
            discard: s.discard.len(),
            players,
            exposed: s
                .exposed
                .clone()
                .filter(|x| s.phase == Phase::Play && s.seats[x].hand.len() == 1 && !s.seats[x].called),
            stack: s.stack,
            again: s.again,
            drawing: s.drawn.is_some(),
            drew: s.drew,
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
            can_draw: s.can_draw(pid),
            can_keep: my_turn && s.drawn.is_some(),
            can_take: my_turn && s.stack > 0,
            can_last: s.can_last(pid),
            called: seat.called,
            catch: s.catchable(pid),
            choose: s.phase == Phase::Setup && s.order[0] == pid,
            can_next: s.phase == Phase::Round && !seat.ready,
            can_rematch: s.phase == Phase::Over,
            can_rules: s.phase == Phase::Over && s.order[0] == pid,
            buzz: seat.buzz,
        };
        Private { public, spectator: false, mine: Some(mine) }
    }
}

// -------------------------------------------------------------------- bot

/// The suit a hand would most like to name (most cards, then most points).
fn best_suit(hand: &[Card], rules: Rules, rng: &mut Rng) -> Suit {
    let mut best = *rng.pick(&SUITS).unwrap();
    let mut score = 0;
    for s in SUITS {
        let v: u32 = hand.iter().filter(|x| x.s == s && !x.names_suit(rules)).map(|x| 20 + x.points(rules)).sum();
        if v > score {
            score = v;
            best = s;
        }
    }
    best
}

/// Plays sensibly with only its own hand and the public table:
/// - keeps its wilds (eights, jacks, jokers) for when nothing else fits or
///   it is about to go out;
/// - prefers cards that keep play in the suit it holds most of, and sheds
///   high-scoring cards early;
/// - in Pesten stacks a 2 or a joker rather than draw, attacks with draw
///   cards and skips when the next player is close to out, and plays a 7
///   when it has a card to follow it;
/// - names the suit it holds most of;
/// - usually calls "last card" in time (sometimes late, so it can be
///   caught) and catches others who forget.
fn bot_play(s: &mut State, pid: &str) -> Option<Action> {
    let rules = s.rules;
    if s.catchable(pid).is_some() && s.rng.chance(0.6) {
        return Some(Action::Catch);
    }
    let seat = &s.seats[pid];
    if seat.hand.len() == 1 && !seat.called && s.exposed.as_deref() == Some(pid) && s.rng.chance(0.5) {
        return Some(Action::Last);
    }
    if s.current() != pid {
        return None;
    }
    let playable = s.playable(pid);
    let hand = s.seats[pid].hand.clone();
    let find = |id: u8| *hand.iter().find(|x| x.id == id).unwrap();
    if s.stack > 0 {
        // Pass the stack on with the cheapest draw card, or take it.
        return Some(match playable.iter().map(|&id| find(id)).min_by_key(|c| c.draws(rules)) {
            Some(c) => {
                if hand.len() == 2 && s.can_last(pid) && s.rng.chance(0.85) {
                    return Some(Action::Last);
                }
                Action::Play { card: c.id, suit: None }
            }
            None => Action::Take,
        });
    }
    if playable.is_empty() {
        return Some(if s.drawn.is_some() { Action::Keep } else { Action::Draw });
    }
    if hand.len() == 2 && s.can_last(pid) && s.rng.chance(0.85) {
        return Some(Action::Last);
    }
    let next = s.next_pid();
    let threat = s.seats[&next].hand.len() <= 2;
    let mut best: Option<(i64, Card)> = None;
    for &id in &playable {
        let c = find(id);
        let rest: Vec<Card> = hand.iter().copied().filter(|x| x.id != c.id).collect();
        let mut v: i64 = c.points(rules) as i64;
        let wild = c.names_suit(rules) || c.is_joker();
        if wild {
            v -= if rest.len() <= 1 { 0 } else { 90 };
        } else {
            // Following cards of the same suit stay playable.
            v += 8 * rest.iter().filter(|x| x.s == c.s).count() as i64;
            v += 3 * rest.iter().filter(|x| x.r == c.r).count() as i64;
        }
        if rules == Rules::Pesten {
            if c.draws(rules) > 0 {
                v += if threat { 90 } else if c.is_joker() { 0 } else { 10 };
            }
            match c.r {
                8 if !c.is_joker() => v += if threat { 60 } else { 4 },
                7 if !c.is_joker() => {
                    // Worth it when another card can follow.
                    let follow = rest.iter().any(|x| x.fits(&c, Some(c.s), rules));
                    v += if follow { 30 } else { -15 };
                }
                _ => {}
            }
        }
        v += s.rng.below(6) as i64;
        if best.map_or(true, |(b, _)| v > b) {
            best = Some((v, c));
        }
    }
    let (_, card) = best?;
    // A drawn wild is worth keeping while the hand is still big.
    if s.drawn == Some(card.id) && card.names_suit(rules) && hand.len() > 3 {
        return Some(Action::Keep);
    }
    let suit = card.names_suit(rules).then(|| {
        let rest: Vec<Card> = hand.iter().copied().filter(|x| x.id != card.id).collect();
        best_suit(&rest, rules, &mut s.rng)
    });
    Some(Action::Play { card: card.id, suit })
}

// ------------------------------------------------------------------ views

#[derive(Clone, Debug, Serialize)]
pub struct PubSeat {
    pub cards: usize,
    /// Holds one card and has called it.
    pub last: bool,
    pub score: u32,
    pub ready: bool,
}

#[derive(Clone, Debug, Serialize)]
pub struct Public {
    pub phase: Phase,
    pub order: Vec<String>,
    pub turn: String,
    pub dir: i8,
    pub rules: Rules,
    pub until: bool,
    pub suit: Option<Suit>,
    pub top: Option<Card>,
    pub deck: usize,
    pub discard: usize,
    pub players: BTreeMap<String, PubSeat>,
    /// Forgot to call "last card" and can be caught.
    pub exposed: Option<String>,
    /// Cards the current player owes unless they stack.
    pub stack: u32,
    /// The current player plays again after a 7.
    pub again: bool,
    /// The current player drew a card that fits and is deciding.
    pub drawing: bool,
    /// Cards the current player drew this turn.
    pub drew: u32,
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
    pub can_take: bool,
    pub can_last: bool,
    pub called: bool,
    /// Who this phone can catch right now.
    pub catch: Option<String>,
    pub choose: bool,
    pub can_next: bool,
    pub can_rematch: bool,
    pub can_rules: bool,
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

export_game!(CrazyEights);

#[cfg(test)]
mod tests;
