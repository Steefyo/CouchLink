//! Blackjack. Everyone plays against the dealer on the main screen. Like a real table
//! every player's cards are dealt face up, so the main screen shows all hands; only the
//! dealer's hole card (and the shoe) stay hidden until the dealer plays.
//!
//! Rules (standard casino blackjack):
//! - A six-deck shoe with a cut card placed 60–90 cards from the end. When
//!   the cut card has come out, the shoe is reshuffled before the next deal.
//! - Everyone starts with 1000 chips. Bets are multiples of 10, from 10 to 500.
//!   Every player with chips bets and taps Deal; once all have, the cards go out.
//! - Blackjack pays 3 to 2. The dealer peeks for blackjack with an ace or a ten
//!   showing. With an ace up, players may first buy insurance (half the bet,
//!   pays 2 to 1).
//! - Players act in seat order: hit, stand, double (first two cards, one more
//!   card), split equal values (up to four hands, double after split allowed;
//!   split aces get one card each and can't be split again), or surrender the
//!   first two cards of an unsplit hand for half the bet back.
//! - The dealer stands on all 17s (soft 17 too).
//! - Under 10 chips? New game buys you back in at 1000.

use std::collections::BTreeMap;

use couchlink_core::{export_game, Game, Player, Rng};
use serde::{Deserialize, Serialize};

pub const DECKS: usize = 6;
pub const START_CHIPS: u32 = 1000;
pub const MIN_BET: u32 = 10;
pub const MAX_BET: u32 = 500;
pub const CHIPS: [u32; 4] = [10, 50, 100, 250];
pub const MAX_HANDS: usize = 4;
/// The cut card sits this many cards from the end of a fresh shoe.
pub const CUT_MIN: i64 = 60;
pub const CUT_MAX: i64 = 90;

// ------------------------------------------------------------------ cards
//
// A card is 0..52: rank = c % 13 (0 = ace, 1..=8 = two..nine, 9 = ten,
// 10..=12 = jack, queen, king), suit = c / 13 (♠ ♥ ♦ ♣).

pub fn value(card: u8) -> u8 {
    match card % 13 {
        0 => 1,
        r if r >= 9 => 10,
        r => r + 1,
    }
}

/// (total, soft): soft when an ace counts as 11.
pub fn total(cards: &[u8]) -> (u8, bool) {
    let mut t: u32 = cards.iter().map(|&c| value(c) as u32).sum();
    let ace = cards.iter().any(|&c| value(c) == 1);
    let soft = ace && t + 10 <= 21;
    if soft {
        t += 10;
    }
    (t.min(255) as u8, soft)
}

pub fn is_blackjack(cards: &[u8]) -> bool {
    cards.len() == 2 && total(cards).0 == 21
}

fn fresh_shoe(rng: &mut Rng) -> Vec<u8> {
    let mut shoe: Vec<u8> = (0..DECKS * 52).map(|i| (i % 52) as u8).collect();
    rng.shuffle(&mut shoe);
    shoe
}

// ----------------------------------------------------------- basic strategy

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum Move {
    Hit,
    Stand,
    Double,
    Split,
    Surrender,
}

/// Basic strategy for a six-deck shoe, dealer stands on soft 17, double
/// after split and late surrender. `up` is the dealer's up card value
/// (1 = ace). Falls back when doubling, splitting or surrender isn't allowed.
pub fn basic_strategy(cards: &[u8], up: u8, can_double: bool, can_split: bool, can_surrender: bool) -> Move {
    let up = if up == 1 { 11 } else { up };
    let (t, soft) = total(cards);
    let dbl = |otherwise: Move| if can_double { Move::Double } else { otherwise };
    if can_split && cards.len() == 2 && value(cards[0]) == value(cards[1]) {
        let v = value(cards[0]);
        let split = match v {
            1 | 8 => true,
            9 => matches!(up, 2..=6 | 8 | 9),
            7 | 2 | 3 => (2..=7).contains(&up),
            6 => (2..=6).contains(&up),
            4 => (5..=6).contains(&up),
            _ => false,
        };
        if split {
            return Move::Split;
        }
    }
    if can_surrender && !soft && cards.len() == 2 && !(value(cards[0]) == 8 && value(cards[1]) == 8) {
        if (t == 16 && up >= 9) || (t == 15 && up == 10) {
            return Move::Surrender;
        }
    }
    if soft {
        return match t {
            20.. => Move::Stand,
            19 => if up == 6 { dbl(Move::Stand) } else { Move::Stand },
            18 => match up {
                2..=6 => dbl(Move::Stand),
                7 | 8 => Move::Stand,
                _ => Move::Hit,
            },
            17 => if (3..=6).contains(&up) { dbl(Move::Hit) } else { Move::Hit },
            15 | 16 => if (4..=6).contains(&up) { dbl(Move::Hit) } else { Move::Hit },
            _ => if (5..=6).contains(&up) { dbl(Move::Hit) } else { Move::Hit },
        };
    }
    match t {
        17.. => Move::Stand,
        13..=16 => if up <= 6 { Move::Stand } else { Move::Hit },
        12 => if (4..=6).contains(&up) { Move::Stand } else { Move::Hit },
        11 => if up == 11 { Move::Hit } else { dbl(Move::Hit) },
        10 => if up <= 9 { dbl(Move::Hit) } else { Move::Hit },
        9 => if (3..=6).contains(&up) { dbl(Move::Hit) } else { Move::Hit },
        _ => Move::Hit,
    }
}

// ------------------------------------------------------------------ state

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum Phase {
    /// Players place their bets and tap Deal. After a round the last hands
    /// and their results stay on the table until the next deal.
    Bet,
    /// The dealer shows an ace: players decide on insurance.
    Insurance,
    /// Players act on their hands in seat order.
    Play,
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum Outcome {
    Blackjack,
    Win,
    Push,
    Lose,
    Bust,
    Surrender,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Hand {
    pub cards: Vec<u8>,
    pub bet: u32,
    pub doubled: bool,
    /// Came from a split (so 21 in two cards is not a blackjack).
    pub split: bool,
    /// A split ace: one card only.
    pub aces: bool,
    /// No more actions on this hand.
    pub done: bool,
    pub outcome: Option<Outcome>,
    /// Chips won (+) or lost (−) once settled.
    pub net: i32,
}

impl Hand {
    fn new(bet: u32) -> Self {
        Hand { cards: vec![], bet, doubled: false, split: false, aces: false, done: false, outcome: None, net: 0 }
    }
    fn natural(&self) -> bool {
        !self.split && is_blackjack(&self.cards)
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Seat {
    pub chips: u32,
    /// The bet for the next deal (not yet taken from the chips).
    pub bet: u32,
    pub ready: bool,
    /// Dealt into the current (or last) round.
    pub in_round: bool,
    pub hands: Vec<Hand>,
    /// Insurance stake this round (0 = none).
    pub insurance: u32,
    /// Decided on insurance this round (only asked with an ace up).
    pub insured: Option<bool>,
    pub ins_net: Option<i32>,
    /// Net result of the last round over all hands and insurance.
    pub round_net: Option<i32>,
    /// Times bought back in with New game.
    pub buyins: u32,
    pub best: u32,
    /// Bumped on a blackjack or a bust so the phone vibrates.
    pub buzz: u32,
    pub buzz_kind: Option<Outcome>,
}

impl Seat {
    fn fresh() -> Self {
        Seat {
            chips: START_CHIPS,
            bet: 0,
            ready: false,
            in_round: false,
            hands: vec![],
            insurance: 0,
            insured: None,
            ins_net: None,
            round_net: None,
            buyins: 0,
            best: START_CHIPS,
            buzz: 0,
            buzz_kind: None,
        }
    }
    fn buzz(&mut self, kind: Outcome) {
        self.buzz += 1;
        self.buzz_kind = Some(kind);
    }
}

/// The latest thing that happened, for the main screen's banner.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Event {
    pub seq: u32,
    /// The player, or "" for the dealer.
    pub pid: String,
    pub hand: usize,
    /// deal, hit, stand, double, split, surrender, bust, twentyone, insure,
    /// noinsure, peek, dealer, shuffle
    pub kind: String,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct State {
    pub phase: Phase,
    pub order: Vec<String>,
    pub seats: BTreeMap<String, Seat>,
    pub dealer: Vec<u8>,
    /// The hole card has been turned over.
    pub revealed: bool,
    /// The dealer peeked and had blackjack.
    pub dealer_bj: bool,
    /// Cards still in the shoe; the next card is the last one.
    pub shoe: Vec<u8>,
    /// Reshuffle before a deal once the shoe holds this many cards or fewer.
    pub cut: usize,
    /// The round the current shoe was first used in.
    pub shoe_from: u32,
    /// Whose turn: index into `order`, and hand index.
    pub turn: Option<(usize, usize)>,
    pub hand_no: u32,
    pub seq: u32,
    pub last: Option<Event>,
    /// Chips the house won (+) or paid out (−) over the whole game.
    pub house: i64,
    pub rng: Rng,
}

impl State {
    fn event(&mut self, pid: &str, hand: usize, kind: &str) {
        self.seq += 1;
        self.last = Some(Event { seq: self.seq, pid: pid.into(), hand, kind: kind.into() });
    }

    fn draw(&mut self) -> u8 {
        if self.shoe.is_empty() {
            // Only in a freak round: a new shoe without the cards on the table.
            let mut out: Vec<u8> = self.dealer.clone();
            for s in self.seats.values() {
                for h in &s.hands {
                    out.extend(&h.cards);
                }
            }
            let mut shoe = fresh_shoe(&mut self.rng);
            for c in out {
                if let Some(i) = shoe.iter().position(|&x| x == c) {
                    shoe.swap_remove(i);
                }
            }
            self.rng.shuffle(&mut shoe);
            self.shoe = shoe;
        }
        self.shoe.pop().expect("a fresh shoe is never empty")
    }

    fn up_value(&self) -> u8 {
        self.dealer.first().map_or(0, |&c| value(c))
    }

    fn eligible(&self, pid: &str) -> bool {
        self.seats[pid].chips >= MIN_BET
    }

    fn try_deal(&mut self) {
        let eligible: Vec<String> = self.order.iter().filter(|p| self.eligible(p)).cloned().collect();
        if eligible.is_empty() || !eligible.iter().all(|p| self.seats[p].ready) {
            return;
        }
        let mut shuffled = false;
        if self.shoe.len() <= self.cut {
            self.shoe = fresh_shoe(&mut self.rng);
            self.cut = self.rng.range(CUT_MIN, CUT_MAX) as usize;
            self.shoe_from = self.hand_no + 1;
            shuffled = true;
        }
        self.hand_no += 1;
        self.dealer.clear();
        self.revealed = false;
        self.dealer_bj = false;
        for (p, s) in self.seats.iter_mut() {
            s.hands.clear();
            s.insurance = 0;
            s.insured = None;
            s.ins_net = None;
            s.round_net = None;
            s.in_round = eligible.contains(p);
            s.ready = false;
            if s.in_round {
                s.chips -= s.bet;
                s.hands.push(Hand::new(s.bet));
            }
        }
        // Round-robin: everyone, the dealer's up card, everyone, the hole card.
        for _ in 0..2 {
            for p in &eligible {
                let c = self.draw();
                self.seats.get_mut(p).unwrap().hands[0].cards.push(c);
            }
            let c = self.draw();
            self.dealer.push(c);
        }
        for p in &eligible {
            let s = self.seats.get_mut(p).unwrap();
            if s.hands[0].natural() {
                s.hands[0].done = true;
                s.buzz(Outcome::Blackjack);
            }
        }
        self.event("", 0, if shuffled { "shuffle" } else { "deal" });
        if self.up_value() == 1 {
            for p in &eligible {
                let s = self.seats.get_mut(p).unwrap();
                if s.chips < s.hands[0].bet / 2 {
                    s.insured = Some(false);
                }
            }
            self.phase = Phase::Insurance;
            self.try_peek();
        } else {
            self.peek();
        }
    }

    /// Once everyone has decided on insurance, the dealer peeks.
    fn try_peek(&mut self) {
        if self.seats.values().filter(|s| s.in_round).all(|s| s.insured.is_some()) {
            self.peek();
        }
    }

    fn peek(&mut self) {
        let ins = self.up_value() == 1;
        let checks = ins || self.up_value() == 10;
        let bj = checks && is_blackjack(&self.dealer);
        for s in self.seats.values_mut().filter(|s| s.in_round) {
            if ins {
                let stake = s.insurance as i64;
                if bj {
                    s.chips += s.insurance * 3;
                    self.house -= 2 * stake;
                } else {
                    self.house += stake;
                }
                s.ins_net = (s.insurance > 0).then(|| if bj { 2 * stake as i32 } else { -(stake as i32) });
            }
            let h = &mut s.hands[0];
            if bj {
                h.done = true;
                if h.natural() {
                    h.outcome = Some(Outcome::Push);
                    s.chips += h.bet;
                } else {
                    h.outcome = Some(Outcome::Lose);
                    h.net = -(h.bet as i32);
                    self.house += h.bet as i64;
                }
            } else if h.natural() {
                let win = h.bet * 3 / 2;
                h.outcome = Some(Outcome::Blackjack);
                h.net = win as i32;
                s.chips += h.bet + win;
                self.house -= win as i64;
            }
        }
        if bj {
            self.dealer_bj = true;
            self.event("", 0, "peek");
            self.finish();
        } else {
            self.phase = Phase::Play;
            self.turn = None;
            self.advance();
        }
    }

    /// Moves the turn to the next hand that still needs to act, or lets the
    /// dealer play.
    fn advance(&mut self) {
        let start = self.turn.unwrap_or((0, 0));
        for i in start.0..self.order.len() {
            let s = &self.seats[&self.order[i]];
            if !s.in_round {
                continue;
            }
            let from = if i == start.0 { start.1 } else { 0 };
            if let Some(j) = (from..s.hands.len()).find(|&j| !s.hands[j].done) {
                self.turn = Some((i, j));
                return;
            }
        }
        self.turn = None;
        self.dealer_play();
    }

    fn dealer_play(&mut self) {
        let live = self.seats.values().any(|s| s.in_round && s.hands.iter().any(|h| h.outcome.is_none()));
        if live {
            while total(&self.dealer).0 < 17 {
                let c = self.draw();
                self.dealer.push(c);
            }
        }
        let (d, _) = total(&self.dealer);
        for s in self.seats.values_mut().filter(|s| s.in_round) {
            for h in s.hands.iter_mut().filter(|h| h.outcome.is_none()) {
                let (t, _) = total(&h.cards);
                let bet = h.bet;
                let (o, back, net) = if d > 21 || t > d {
                    (Outcome::Win, 2 * bet, bet as i32)
                } else if t == d {
                    (Outcome::Push, bet, 0)
                } else {
                    (Outcome::Lose, 0, -(bet as i32))
                };
                h.outcome = Some(o);
                h.net = net;
                h.done = true;
                s.chips += back;
                self.house -= net as i64;
            }
        }
        self.event("", 0, "dealer");
        self.finish();
    }

    fn finish(&mut self) {
        self.revealed = true;
        self.turn = None;
        self.phase = Phase::Bet;
        for s in self.seats.values_mut() {
            if s.in_round {
                let net: i32 = s.hands.iter().map(|h| h.net).sum::<i32>() + s.ins_net.unwrap_or(0);
                s.round_net = Some(net);
                // Bet the same again, if you still can.
                let last = s.hands.first().map_or(0, |h| h.bet);
                s.bet = last.min(s.chips / 10 * 10).min(MAX_BET);
                if s.bet < MIN_BET {
                    s.bet = 0;
                }
            }
            s.best = s.best.max(s.chips);
        }
    }

    /// The seat and hand to act, if it is `pid`'s turn.
    fn my_turn(&self, pid: &str) -> Option<(usize, usize)> {
        let (i, j) = self.turn?;
        (self.phase == Phase::Play && self.order[i] == pid).then_some((i, j))
    }

    fn can(&self, pid: &str, m: Move) -> bool {
        let Some((_, j)) = self.my_turn(pid) else { return false };
        let s = &self.seats[pid];
        let h = &s.hands[j];
        let two = h.cards.len() == 2;
        match m {
            Move::Hit | Move::Stand => true,
            Move::Double => two && s.chips >= h.bet,
            Move::Split => {
                two && s.chips >= h.bet
                    && s.hands.len() < MAX_HANDS
                    && value(h.cards[0]) == value(h.cards[1])
                    && !h.aces
            }
            Move::Surrender => two && s.hands.len() == 1 && !h.split,
        }
    }

    /// Ends a hand after a card: bust, or 21 stands by itself.
    fn after_card(&mut self, pid: &str, j: usize) {
        let s = self.seats.get_mut(pid).unwrap();
        let h = &mut s.hands[j];
        let (t, _) = total(&h.cards);
        if t > 21 {
            h.done = true;
            h.outcome = Some(Outcome::Bust);
            h.net = -(h.bet as i32);
            self.house += h.bet as i64;
            s.buzz(Outcome::Bust);
            self.event(pid, j, "bust");
        } else if t == 21 {
            h.done = true;
            self.event(pid, j, "twentyone");
        }
    }

    fn play(&mut self, pid: &str, m: Move) -> bool {
        if !self.can(pid, m) {
            return false;
        }
        let (_, j) = self.turn.unwrap();
        match m {
            Move::Hit => {
                let c = self.draw();
                self.seats.get_mut(pid).unwrap().hands[j].cards.push(c);
                self.event(pid, j, "hit");
                self.after_card(pid, j);
            }
            Move::Stand => {
                self.seats.get_mut(pid).unwrap().hands[j].done = true;
                self.event(pid, j, "stand");
            }
            Move::Double => {
                let c = self.draw();
                let s = self.seats.get_mut(pid).unwrap();
                let bet = s.hands[j].bet;
                s.chips -= bet;
                let h = &mut s.hands[j];
                h.bet *= 2;
                h.doubled = true;
                h.cards.push(c);
                h.done = true;
                self.event(pid, j, "double");
                self.after_card(pid, j);
            }
            Move::Split => {
                let (a, b) = (self.draw(), self.draw());
                let s = self.seats.get_mut(pid).unwrap();
                let bet = s.hands[j].bet;
                s.chips -= bet;
                let second = s.hands[j].cards.pop().unwrap();
                let aces = value(second) == 1;
                let mut other = Hand::new(bet);
                other.cards = vec![second, b];
                let h = &mut s.hands[j];
                h.cards.push(a);
                for h in [&mut *h, &mut other] {
                    h.split = true;
                    h.aces = aces;
                    h.done = aces || total(&h.cards).0 == 21;
                }
                s.hands.insert(j + 1, other);
                self.event(pid, j, "split");
            }
            Move::Surrender => {
                let s = self.seats.get_mut(pid).unwrap();
                let h = &mut s.hands[j];
                let half = h.bet / 2;
                h.done = true;
                h.outcome = Some(Outcome::Surrender);
                h.net = -((h.bet - half) as i32);
                s.chips += half;
                self.house += (h.bet - half) as i64;
                self.event(pid, j, "surrender");
            }
        }
        if self.seats[pid].hands[j].done {
            self.advance();
        }
        true
    }

    /// Basic strategy for the hand `pid` is playing now.
    fn advice(&self, pid: &str) -> Option<Move> {
        let (_, j) = self.my_turn(pid)?;
        let h = &self.seats[pid].hands[j];
        Some(basic_strategy(
            &h.cards,
            self.up_value(),
            self.can(pid, Move::Double),
            self.can(pid, Move::Split),
            self.can(pid, Move::Surrender),
        ))
    }
}

#[derive(Clone, Debug, Deserialize)]
#[serde(tag = "type", rename_all = "lowercase")]
pub enum Action {
    /// Add a chip of value `v` to the bet.
    Chip { v: u32 },
    /// Set the bet outright (a multiple of 10).
    Bet { amount: u32 },
    /// Take the bet back.
    Clear,
    /// Lock in the bet; the cards go out once everyone has.
    Deal,
    /// Under the minimum bet: buy back in at 1000.
    Newgame,
    /// Insurance with the dealer's ace up: yes or no.
    Insure { yes: bool },
    Hit,
    Stand,
    Double,
    Split,
    Surrender,
}

pub struct Blackjack;

impl Game for Blackjack {
    type State = State;
    type Action = Action;
    type Public = Public;
    type Private = Private;

    fn setup(players: &[Player], seed: u64) -> State {
        let order: Vec<String> = players.iter().map(|p| p.pid.clone()).collect();
        let seats = order.iter().map(|p| (p.clone(), Seat::fresh())).collect();
        let mut rng = Rng::new(seed);
        let shoe = fresh_shoe(&mut rng);
        let cut = rng.range(CUT_MIN, CUT_MAX) as usize;
        State {
            phase: Phase::Bet,
            order,
            seats,
            dealer: vec![],
            revealed: false,
            dealer_bj: false,
            shoe,
            cut,
            shoe_from: 1,
            turn: None,
            hand_no: 0,
            seq: 0,
            last: None,
            house: 0,
            rng,
        }
    }

    fn action(state: &mut State, pid: &str, a: Action) {
        let Some(seat) = state.seats.get_mut(pid) else { return };
        let betting = state.phase == Phase::Bet && !seat.ready && seat.chips >= MIN_BET;
        let cap = seat.chips.min(MAX_BET);
        match a {
            Action::Chip { v } => {
                if betting && CHIPS.contains(&v) && seat.bet + v <= cap {
                    seat.bet += v;
                    state.seq += 1;
                }
            }
            Action::Bet { amount } => {
                if betting && amount % 10 == 0 && (MIN_BET..=cap).contains(&amount) && amount != seat.bet {
                    seat.bet = amount;
                    state.seq += 1;
                }
            }
            Action::Clear => {
                if betting && seat.bet > 0 {
                    seat.bet = 0;
                    state.seq += 1;
                }
            }
            Action::Deal => {
                if betting && seat.bet >= MIN_BET && seat.bet <= cap {
                    seat.ready = true;
                    state.seq += 1;
                    state.try_deal();
                }
            }
            Action::Newgame => {
                if state.phase == Phase::Bet && seat.chips < MIN_BET {
                    state.house -= START_CHIPS as i64 - seat.chips as i64; // the house banks the stub
                    seat.chips = START_CHIPS;
                    seat.buyins += 1;
                    seat.bet = 0;
                    seat.ready = false;
                    seat.in_round = false;
                    seat.hands.clear();
                    seat.round_net = None;
                    state.seq += 1;
                }
            }
            Action::Insure { yes } => {
                if state.phase == Phase::Insurance && seat.in_round && seat.insured.is_none() {
                    let stake = seat.hands[0].bet / 2;
                    if yes && seat.chips < stake {
                        return;
                    }
                    if yes {
                        seat.chips -= stake;
                        seat.insurance = stake;
                    }
                    seat.insured = Some(yes);
                    state.event(pid, 0, if yes { "insure" } else { "noinsure" });
                    state.try_peek();
                }
            }
            Action::Hit => { state.play(pid, Move::Hit); }
            Action::Stand => { state.play(pid, Move::Stand); }
            Action::Double => { state.play(pid, Move::Double); }
            Action::Split => { state.play(pid, Move::Split); }
            Action::Surrender => { state.play(pid, Move::Surrender); }
        }
    }

    const BOTS: bool = true;

    /// Bets 10–50 (more with a big stack), never takes insurance and plays
    /// basic strategy.
    fn bot(state: &mut State, pid: &str) -> Option<Action> {
        let s = state.seats.get(pid)?;
        match state.phase {
            Phase::Bet if s.chips < MIN_BET => Some(Action::Newgame),
            Phase::Bet if !s.ready => {
                let seat_no = state.order.iter().position(|p| p == pid).unwrap_or(0) as u32;
                let units = 1 + (state.hand_no * 7 + seat_no * 3) % 5;
                let scale = if s.chips >= 2 * START_CHIPS { 2 } else { 1 };
                let target = (units * scale * 10).min(s.chips / 10 * 10).min(MAX_BET);
                Some(if s.bet == target { Action::Deal } else { Action::Bet { amount: target } })
            }
            Phase::Insurance if s.in_round && s.insured.is_none() => Some(Action::Insure { yes: false }),
            Phase::Play => Some(match state.advice(pid)? {
                Move::Hit => Action::Hit,
                Move::Stand => Action::Stand,
                Move::Double => Action::Double,
                Move::Split => Action::Split,
                Move::Surrender => Action::Surrender,
            }),
            _ => None,
        }
    }

    fn public_view(state: &State) -> Public {
        let seats = state.order.iter().map(|p| (p.clone(), pub_seat(state, p))).collect();
        let shown: Vec<u8> = if state.revealed { state.dealer.clone() } else { state.dealer.iter().take(1).copied().collect() };
        let (t, soft) = total(&shown);
        let dealer = DealerView {
            hole: !state.dealer.is_empty() && !state.revealed,
            total: if shown.is_empty() { 0 } else { t },
            soft,
            blackjack: state.revealed && is_blackjack(&state.dealer),
            bust: state.revealed && t > 21,
            drew: if state.revealed { state.dealer.len().saturating_sub(2) } else { 0 },
            cards: shown,
        };
        let waiting = match state.phase {
            Phase::Bet => state.order.iter().filter(|p| state.eligible(p) && !state.seats[*p].ready).cloned().collect(),
            Phase::Insurance => {
                state.order.iter().filter(|p| state.seats[*p].in_round && state.seats[*p].insured.is_none()).cloned().collect()
            }
            Phase::Play => state.turn.map(|(i, _)| state.order[i].clone()).into_iter().collect(),
        };
        Public {
            phase: state.phase,
            order: state.order.clone(),
            hand_no: state.hand_no,
            seq: state.seq,
            seats,
            dealer,
            turn: state.turn.map(|(i, j)| Turn { pid: state.order[i].clone(), hand: j }),
            waiting,
            last: state.last.clone(),
            shoe_left: state.shoe.len(),
            shoe_size: DECKS * 52,
            cut: state.cut,
            new_shoe: state.hand_no > 0 && state.shoe_from == state.hand_no,
            min_bet: MIN_BET,
            max_bet: MAX_BET,
            chips: CHIPS.to_vec(),
            decks: DECKS,
        }
    }

    fn private_view(state: &State, pid: &str) -> Private {
        let public = Self::public_view(state);
        let Some(s) = state.seats.get(pid) else {
            return Private { public, spectator: true, mine: None };
        };
        let betting = state.phase == Phase::Bet && !s.ready && s.chips >= MIN_BET;
        let cap = s.chips.min(MAX_BET);
        let turn = state.my_turn(pid).map(|(_, j)| j);
        let insure_cost = s.hands.first().map_or(0, |h| h.bet / 2);
        Private {
            public,
            spectator: false,
            mine: Some(Mine {
                me: pid.into(),
                my_chips: s.chips,
                my_bet: s.bet,
                my_turn: turn,
                hint: state.advice(pid),
                buzz: s.buzz,
                buzz_kind: s.buzz_kind,
                insure_cost,
                can_chip: if betting { CHIPS.iter().copied().filter(|&v| s.bet + v <= cap).collect() } else { vec![] },
                can_clear: betting && s.bet > 0,
                can_deal: betting && s.bet >= MIN_BET && s.bet <= cap,
                can_newgame: state.phase == Phase::Bet && s.chips < MIN_BET,
                can_insure: state.phase == Phase::Insurance && s.in_round && s.insured.is_none() && s.chips >= insure_cost,
                can_decline: state.phase == Phase::Insurance && s.in_round && s.insured.is_none(),
                can_hit: state.can(pid, Move::Hit),
                can_stand: state.can(pid, Move::Stand),
                can_double: state.can(pid, Move::Double),
                can_split: state.can(pid, Move::Split),
                can_surrender: state.can(pid, Move::Surrender),
            }),
        }
    }
}

// ------------------------------------------------------------------ views

fn pub_seat(state: &State, pid: &str) -> PubSeat {
    let s = &state.seats[pid];
    PubSeat {
        chips: s.chips,
        bet: s.bet,
        ready: s.ready,
        in_round: s.in_round,
        hands: s
            .hands
            .iter()
            .map(|h| {
                let (t, soft) = total(&h.cards);
                HandView {
                    cards: h.cards.clone(),
                    total: t,
                    soft,
                    bet: h.bet,
                    doubled: h.doubled,
                    split: h.split,
                    blackjack: h.natural(),
                    done: h.done,
                    outcome: h.outcome,
                    net: h.net,
                }
            })
            .collect(),
        insurance: s.insurance,
        insured: s.insured,
        ins_net: s.ins_net,
        round_net: s.round_net,
        broke: s.chips < MIN_BET,
        buyins: s.buyins,
        best: s.best,
    }
}

#[derive(Clone, Debug, Serialize)]
pub struct HandView {
    pub cards: Vec<u8>,
    pub total: u8,
    pub soft: bool,
    pub bet: u32,
    pub doubled: bool,
    pub split: bool,
    pub blackjack: bool,
    pub done: bool,
    pub outcome: Option<Outcome>,
    pub net: i32,
}

#[derive(Clone, Debug, Serialize)]
pub struct PubSeat {
    pub chips: u32,
    pub bet: u32,
    pub ready: bool,
    pub in_round: bool,
    pub hands: Vec<HandView>,
    pub insurance: u32,
    pub insured: Option<bool>,
    pub ins_net: Option<i32>,
    pub round_net: Option<i32>,
    pub broke: bool,
    pub buyins: u32,
    pub best: u32,
}

#[derive(Clone, Debug, Serialize)]
pub struct DealerView {
    /// Visible cards only: the up card, or every card once revealed.
    pub cards: Vec<u8>,
    /// A face-down hole card sits next to the up card.
    pub hole: bool,
    pub total: u8,
    pub soft: bool,
    pub blackjack: bool,
    pub bust: bool,
    /// Cards the dealer drew after turning the hole card.
    pub drew: usize,
}

#[derive(Clone, Debug, Serialize)]
pub struct Turn {
    pub pid: String,
    pub hand: usize,
}

#[derive(Clone, Debug, Serialize)]
pub struct Public {
    pub phase: Phase,
    pub order: Vec<String>,
    pub hand_no: u32,
    pub seq: u32,
    pub seats: BTreeMap<String, PubSeat>,
    pub dealer: DealerView,
    pub turn: Option<Turn>,
    pub waiting: Vec<String>,
    pub last: Option<Event>,
    pub shoe_left: usize,
    pub shoe_size: usize,
    pub cut: usize,
    /// This round was dealt from a freshly shuffled shoe.
    pub new_shoe: bool,
    pub min_bet: u32,
    pub max_bet: u32,
    pub chips: Vec<u32>,
    pub decks: usize,
}

#[derive(Clone, Debug, Serialize)]
pub struct Mine {
    pub me: String,
    pub my_chips: u32,
    pub my_bet: u32,
    /// The hand you are playing now, on your turn.
    pub my_turn: Option<usize>,
    /// Basic strategy for that hand.
    pub hint: Option<Move>,
    pub buzz: u32,
    pub buzz_kind: Option<Outcome>,
    pub insure_cost: u32,
    /// Chip values you can still add to your bet.
    pub can_chip: Vec<u32>,
    pub can_clear: bool,
    pub can_deal: bool,
    pub can_newgame: bool,
    pub can_insure: bool,
    pub can_decline: bool,
    pub can_hit: bool,
    pub can_stand: bool,
    pub can_double: bool,
    pub can_split: bool,
    pub can_surrender: bool,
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

export_game!(Blackjack);

#[cfg(test)]
mod tests;
