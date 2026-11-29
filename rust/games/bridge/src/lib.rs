//! Contract bridge for four seats, scored as Chicago (four deals a round).
//!
//! Seats in `order` are North, East, South, West; North–South play against
//! East–West. The main screen shows the bidding, the table, the tricks and the score;
//! every phone holds one hand. Dummy's hand is public once the opening lead
//! is down, and declarer plays it from their phone. Hands are only shown on
//! the main screen again once a deal is over.

use couchlink_core::{export_game, Game, Player, Rng};
use serde::{Deserialize, Serialize};

pub mod bid;
pub mod play;
pub mod scoring;

use scoring::{DealScore, Line};

// ------------------------------------------------------------------ cards

/// A card is 0..52: suit = id / 13 (0 clubs, 1 diamonds, 2 hearts,
/// 3 spades), rank = id % 13 + 2 (2..=14, 14 the ace).
pub type Card = u8;

pub fn suit(c: Card) -> usize {
    (c / 13) as usize
}
pub fn rank(c: Card) -> u8 {
    c % 13 + 2
}
pub fn card(suit: usize, rank: u8) -> Card {
    (suit as u8) * 13 + rank - 2
}

pub const SEATS: [&str; 4] = ["North", "East", "South", "West"];

/// Sorted for display: spades, hearts, clubs, diamonds (alternating
/// colours), high to low.
pub fn sort_hand(h: &mut [Card]) {
    let key = |c: &Card| {
        let s = match suit(*c) { 3 => 0, 2 => 1, 0 => 2, _ => 3 };
        (s, 20 - rank(*c))
    };
    h.sort_by_key(key);
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Strain {
    #[serde(rename = "C")]
    C,
    #[serde(rename = "D")]
    D,
    #[serde(rename = "H")]
    H,
    #[serde(rename = "S")]
    S,
    #[serde(rename = "N")]
    N,
}

impl Strain {
    pub const ALL: [Strain; 5] = [Strain::C, Strain::D, Strain::H, Strain::S, Strain::N];
    pub fn idx(self) -> usize {
        self as usize
    }
    pub fn from_idx(i: usize) -> Strain {
        Strain::ALL[i]
    }
    /// The trump suit, if any.
    pub fn trump(self) -> Option<usize> {
        if self == Strain::N { None } else { Some(self.idx()) }
    }
    pub fn major(self) -> bool {
        matches!(self, Strain::H | Strain::S)
    }
    pub fn sym(self) -> &'static str {
        ["♣", "♦", "♥", "♠", "NT"][self.idx()]
    }
}

/// One call in the auction.
#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(tag = "type", rename_all = "lowercase")]
pub enum Call {
    Pass,
    Bid { level: u8, strain: Strain },
    Double,
    Redouble,
}

/// Bids ordered 0..35: 1♣ = 0 … 7NT = 34.
pub fn bid_rank(level: u8, strain: Strain) -> usize {
    (level as usize - 1) * 5 + strain.idx()
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct Contract {
    pub level: u8,
    pub strain: Strain,
    /// 0 undoubled, 1 doubled, 2 redoubled.
    pub dbl: u8,
    pub declarer: usize,
}

impl Contract {
    pub fn dummy(&self) -> usize {
        (self.declarer + 2) % 4
    }
}

// ---------------------------------------------------------------- auction

/// The seat that made call `i`.
pub fn caller(dealer: usize, i: usize) -> usize {
    (dealer + i) % 4
}

/// The last bid: (index in the auction, level, strain).
pub fn last_bid(calls: &[Call]) -> Option<(usize, u8, Strain)> {
    calls.iter().enumerate().rev().find_map(|(i, c)| match *c {
        Call::Bid { level, strain } => Some((i, level, strain)),
        _ => None,
    })
}

/// Whether `call` may be made next by the seat whose turn it is.
pub fn legal_call(calls: &[Call], dealer: usize, call: Call) -> bool {
    if auction_over(calls) {
        return false;
    }
    let me = caller(dealer, calls.len());
    // The last call that was not a pass, and who made it.
    let last_real = calls.iter().enumerate().rev().find(|(_, c)| **c != Call::Pass);
    match call {
        Call::Pass => true,
        Call::Bid { level, strain } => {
            (1..=7).contains(&level)
                && last_bid(calls).map_or(true, |(_, l, s)| bid_rank(level, strain) > bid_rank(l, s))
        }
        Call::Double => matches!(last_real, Some((i, Call::Bid { .. })) if caller(dealer, i) % 2 != me % 2),
        Call::Redouble => matches!(last_real, Some((i, Call::Double)) if caller(dealer, i) % 2 != me % 2),
    }
}

/// Four passes, or three passes after a bid.
pub fn auction_over(calls: &[Call]) -> bool {
    let passes_at_end = calls.iter().rev().take_while(|c| **c == Call::Pass).count();
    if last_bid(calls).is_none() {
        calls.len() >= 4
    } else {
        passes_at_end >= 3
    }
}

/// The final contract of a finished auction (None when passed out).
/// Declarer is the first player of the winning side to name the strain.
pub fn final_contract(calls: &[Call], dealer: usize) -> Option<Contract> {
    let (bi, level, strain) = last_bid(calls)?;
    let side = caller(dealer, bi) % 2;
    let declarer = calls
        .iter()
        .enumerate()
        .find(|(i, c)| caller(dealer, *i) % 2 == side && matches!(c, Call::Bid { strain: s, .. } if *s == strain))
        .map(|(i, _)| caller(dealer, i))
        .unwrap_or(caller(dealer, bi));
    let mut dbl = 0;
    for c in &calls[bi + 1..] {
        match c {
            Call::Double => dbl = 1,
            Call::Redouble => dbl = 2,
            _ => {}
        }
    }
    Some(Contract { level, strain, dbl, declarer })
}

/// What the bidding box on a phone needs.
#[derive(Clone, Debug, Serialize, PartialEq, Eq)]
pub struct BidBox {
    /// The lowest legal bid as 0..35 (35 = none left).
    pub min: usize,
    pub double: bool,
    pub redouble: bool,
}

pub fn bid_box(calls: &[Call], dealer: usize) -> BidBox {
    let min = last_bid(calls).map_or(0, |(_, l, s)| bid_rank(l, s) + 1);
    BidBox {
        min,
        double: legal_call(calls, dealer, Call::Double),
        redouble: legal_call(calls, dealer, Call::Redouble),
    }
}

// ------------------------------------------------------------------- play

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct Played {
    pub seat: usize,
    pub card: Card,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct Trick {
    pub leader: usize,
    pub cards: Vec<Played>,
    pub winner: usize,
}

/// The winner of a (possibly partial) trick so far.
pub fn trick_winner(cards: &[Played], trump: Option<usize>) -> Option<Played> {
    let first = *cards.first()?;
    let led = suit(first.card);
    let mut best = first;
    for p in &cards[1..] {
        if beats(p.card, best.card, led, trump) {
            best = *p;
        }
    }
    Some(best)
}

/// Whether card `a` beats card `b` in a trick led in suit `led`.
pub fn beats(a: Card, b: Card, led: usize, trump: Option<usize>) -> bool {
    let (sa, sb) = (suit(a), suit(b));
    if sa == sb {
        return rank(a) > rank(b);
    }
    if Some(sa) == trump {
        return true;
    }
    if Some(sb) == trump {
        return false;
    }
    sa == led
}

/// Cards from `hand` that may be played to the trick `cur`.
pub fn legal_cards(hand: &[Card], cur: &[Played]) -> Vec<Card> {
    match cur.first() {
        Some(f) if cur.len() < 4 => {
            let led = suit(f.card);
            let follow: Vec<Card> = hand.iter().copied().filter(|c| suit(*c) == led).collect();
            if follow.is_empty() { hand.to_vec() } else { follow }
        }
        _ => hand.to_vec(),
    }
}

pub fn hcp(hand: &[Card]) -> u8 {
    hand.iter().map(|c| rank(*c).saturating_sub(10)).sum()
}

// ------------------------------------------------------------------ state

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum Phase {
    Auction,
    Play,
    /// A deal is over: its result is on the main screen until everyone taps Next.
    Done,
    /// The four deals of a Chicago round are over.
    Over,
}

/// One finished deal in this round's score sheet.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct Record {
    pub deal: u8,
    pub dealer: usize,
    pub vul: [bool; 2],
    pub contract: Option<Contract>,
    /// Tricks taken by declarer's side.
    pub tricks: u8,
    pub made: bool,
    pub diff: i32,
    /// Points to North–South and to East–West.
    pub pts: [u32; 2],
    pub game: bool,
    pub lines: Vec<Line>,
    /// Who scored the lines: 0 NS, 1 EW.
    pub to: usize,
}

/// A big moment for the main screen and the phones.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct Moment {
    pub seq: u32,
    /// contract | passout | lead | trick | result
    pub kind: String,
    pub seat: usize,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct State {
    pub order: Vec<String>,
    pub phase: Phase,
    /// Chicago round number, from 1.
    pub round: u32,
    /// Deal 1..=4 within the round.
    pub deal: u8,
    pub dealer: usize,
    pub hands: [Vec<Card>; 4],
    /// The hands as dealt, shown once the deal is over.
    pub dealt: [Vec<Card>; 4],
    pub auction: Vec<Call>,
    pub contract: Option<Contract>,
    /// Whose call or card it is (for dummy: declarer plays it).
    pub turn: usize,
    /// The trick on the table. A full trick stays until the next lead.
    pub trick: Vec<Played>,
    pub tricks: Vec<Trick>,
    /// Tricks won by NS and by EW this deal.
    pub won: [u8; 2],
    /// Part scores carried within the round.
    pub part: [u32; 2],
    pub history: Vec<Record>,
    pub ready: [bool; 4],
    pub seq: u32,
    pub moment: Option<Moment>,
    /// Totals of earlier rounds: NS, EW.
    pub match_total: [u32; 2],
    pub rng: Rng,
}

/// Chicago vulnerability for a deal: none, dealer's side, dealer's side, both.
pub fn vulnerability(deal: u8, dealer: usize) -> [bool; 2] {
    match deal {
        1 => [false, false],
        4 => [true, true],
        _ => {
            let mut v = [false, false];
            v[dealer % 2] = true;
            v
        }
    }
}

impl State {
    pub fn seat_of(&self, pid: &str) -> Option<usize> {
        self.order.iter().position(|p| p == pid)
    }

    pub fn vul(&self) -> [bool; 2] {
        vulnerability(self.deal, self.dealer)
    }

    /// The seat whose phone acts when it is `seat`'s turn.
    pub fn controller(&self, seat: usize) -> usize {
        match self.contract {
            Some(c) if self.phase == Phase::Play && seat == c.dummy() => c.declarer,
            _ => seat,
        }
    }

    /// Dummy is face up once the opening lead is made.
    pub fn dummy_visible(&self) -> bool {
        self.phase == Phase::Play && (!self.trick.is_empty() || !self.tricks.is_empty())
    }

    /// The cards of the trick still being played (empty after a full trick).
    pub fn open_trick(&self) -> &[Played] {
        if self.trick.len() == 4 { &[] } else { &self.trick }
    }

    pub fn totals(&self) -> [u32; 2] {
        let mut t = [0, 0];
        for r in &self.history {
            t[0] += r.pts[0];
            t[1] += r.pts[1];
        }
        t
    }

    fn bump(&mut self, kind: &str, seat: usize) {
        self.seq += 1;
        self.moment = Some(Moment { seq: self.seq, kind: kind.into(), seat });
    }

    fn deal_cards(&mut self) {
        let mut deck: Vec<Card> = (0..52).collect();
        self.rng.shuffle(&mut deck);
        for s in 0..4 {
            let mut h = deck[s * 13..s * 13 + 13].to_vec();
            sort_hand(&mut h);
            self.hands[s] = h.clone();
            self.dealt[s] = h;
        }
        self.auction.clear();
        self.contract = None;
        self.trick.clear();
        self.tricks.clear();
        self.won = [0, 0];
        self.ready = [false; 4];
        self.phase = Phase::Auction;
        self.turn = self.dealer;
    }

    fn call(&mut self, seat: usize, call: Call) {
        if self.phase != Phase::Auction || seat != self.turn || !legal_call(&self.auction, self.dealer, call) {
            return;
        }
        self.auction.push(call);
        self.seq += 1;
        if !auction_over(&self.auction) {
            self.turn = (self.turn + 1) % 4;
            return;
        }
        match final_contract(&self.auction, self.dealer) {
            None => {
                // Passed out: Chicago redeals with the same dealer.
                self.phase = Phase::Done;
                self.bump("passout", self.dealer);
            }
            Some(c) => {
                self.contract = Some(c);
                self.phase = Phase::Play;
                self.turn = (c.declarer + 1) % 4;
                self.bump("contract", c.declarer);
            }
        }
    }

    fn play(&mut self, seat: usize, card: Card) {
        if self.phase != Phase::Play || self.controller(self.turn) != seat {
            return;
        }
        let t = self.turn;
        if !legal_cards(&self.hands[t], self.open_trick()).contains(&card) {
            return;
        }
        let c = self.contract.expect("contract in play");
        if self.trick.len() == 4 {
            self.trick.clear();
        }
        let first = self.trick.is_empty() && self.tricks.is_empty();
        self.hands[t].retain(|x| *x != card);
        self.trick.push(Played { seat: t, card });
        self.seq += 1;
        if first {
            self.bump("lead", t);
        }
        if self.trick.len() < 4 {
            self.turn = (t + 1) % 4;
            return;
        }
        let w = trick_winner(&self.trick, c.strain.trump()).unwrap().seat;
        self.tricks.push(Trick { leader: self.trick[0].seat, cards: self.trick.clone(), winner: w });
        self.won[w % 2] += 1;
        self.turn = w;
        self.bump("trick", w);
        if self.tricks.len() == 13 {
            self.finish_deal();
        }
    }

    fn finish_deal(&mut self) {
        let c = self.contract.expect("contract");
        let side = c.declarer % 2;
        let vul = self.vul();
        let last = self.deal == 4;
        let tricks = self.won[side];
        let (sc, after): (DealScore, u32) =
            scoring::score(c.level, c.strain, c.dbl, vul[side], tricks, self.part[side], last);
        let mut pts = [0, 0];
        if sc.made {
            pts[side] = sc.declarer_total();
            if sc.game {
                self.part = [0, 0];
            } else {
                self.part[side] = after;
            }
        } else {
            pts[1 - side] = sc.penalty;
        }
        self.history.push(Record {
            deal: self.deal,
            dealer: self.dealer,
            vul,
            contract: Some(c),
            tricks,
            made: sc.made,
            diff: sc.diff,
            pts,
            game: sc.game,
            lines: sc.lines,
            to: if sc.made { side } else { 1 - side },
        });
        self.phase = Phase::Done;
        self.bump("result", c.declarer);
    }

    fn next(&mut self, seat: usize) {
        if self.phase != Phase::Done || self.ready[seat] {
            return;
        }
        self.ready[seat] = true;
        self.seq += 1;
        if !self.ready.iter().all(|r| *r) {
            return;
        }
        let passed_out = self.contract.is_none();
        if !passed_out {
            self.dealer = (self.dealer + 1) % 4;
            if self.deal == 4 {
                self.phase = Phase::Over;
                self.ready = [false; 4];
                self.bump("over", 0);
                return;
            }
            self.deal += 1;
        }
        self.deal_cards();
        self.moment = None;
    }

    fn rematch(&mut self) {
        if self.phase != Phase::Over {
            return;
        }
        let t = self.totals();
        self.match_total[0] += t[0];
        self.match_total[1] += t[1];
        self.history.clear();
        self.part = [0, 0];
        self.round += 1;
        self.deal = 1;
        self.dealer = 0;
        self.deal_cards();
        self.seq += 1;
        self.moment = None;
    }
}

#[derive(Clone, Debug, Deserialize)]
#[serde(tag = "type", rename_all = "lowercase")]
pub enum Action {
    Pass,
    Bid { level: u8, strain: Strain },
    Double,
    Redouble,
    Play { card: Card },
    Next,
    Rematch,
}

pub struct Bridge;

impl Game for Bridge {
    type State = State;
    type Action = Action;
    type Public = Public;
    type Private = Private;

    fn setup(players: &[Player], seed: u64) -> State {
        let order: Vec<String> = players.iter().take(4).map(|p| p.pid.clone()).collect();
        let mut s = State {
            order,
            phase: Phase::Auction,
            round: 1,
            deal: 1,
            dealer: 0,
            hands: Default::default(),
            dealt: Default::default(),
            auction: vec![],
            contract: None,
            turn: 0,
            trick: vec![],
            tricks: vec![],
            won: [0, 0],
            part: [0, 0],
            history: vec![],
            ready: [false; 4],
            seq: 0,
            moment: None,
            match_total: [0, 0],
            rng: Rng::new(seed),
        };
        s.deal_cards();
        s
    }

    fn action(state: &mut State, pid: &str, a: Action) {
        let Some(seat) = state.seat_of(pid) else { return };
        if state.order.len() != 4 {
            return;
        }
        match a {
            Action::Pass => state.call(seat, Call::Pass),
            Action::Bid { level, strain } => state.call(seat, Call::Bid { level, strain }),
            Action::Double => state.call(seat, Call::Double),
            Action::Redouble => state.call(seat, Call::Redouble),
            Action::Play { card } => state.play(seat, card),
            Action::Next => state.next(seat),
            Action::Rematch => state.rematch(),
        }
    }

    const BOTS: bool = true;

    fn bot(state: &mut State, pid: &str) -> Option<Action> {
        let seat = state.seat_of(pid)?;
        if state.order.len() != 4 {
            return None;
        }
        match state.phase {
            Phase::Auction if state.turn == seat => Some(match bid::choose(state, seat) {
                Call::Pass => Action::Pass,
                Call::Bid { level, strain } => Action::Bid { level, strain },
                Call::Double => Action::Double,
                Call::Redouble => Action::Redouble,
            }),
            Phase::Play if state.controller(state.turn) == seat => {
                Some(Action::Play { card: play::choose(state, state.turn) })
            }
            Phase::Done if !state.ready[seat] => Some(Action::Next),
            // A bot in North's seat starts the next round when everyone is a bot;
            // otherwise the people at the table decide.
            _ => None,
        }
    }

    fn public_view(state: &State) -> Public {
        public(state)
    }

    fn private_view(state: &State, pid: &str) -> Private {
        let public = public(state);
        let Some(seat) = state.seat_of(pid) else {
            return Private { public, spectator: true, mine: None };
        };
        let my_turn = match state.phase {
            Phase::Auction => state.turn == seat,
            Phase::Play => state.controller(state.turn) == seat,
            _ => false,
        };
        let from_dummy = state.phase == Phase::Play && my_turn && state.turn != seat;
        let legal = if state.phase == Phase::Play && my_turn {
            legal_cards(&state.hands[state.turn], state.open_trick())
        } else {
            vec![]
        };
        let role = match state.contract {
            Some(c) if matches!(state.phase, Phase::Play | Phase::Done) => {
                if c.declarer == seat { "declarer" } else if c.dummy() == seat { "dummy" } else { "defender" }
            }
            _ => "",
        };
        Private {
            public,
            spectator: false,
            mine: Some(Mine {
                me: seat,
                hand: state.hands[seat].clone(),
                hcp: hcp(&state.dealt[seat]),
                my_turn,
                from_dummy,
                legal,
                bidbox: (state.phase == Phase::Auction && my_turn).then(|| bid_box(&state.auction, state.dealer)),
                role: role.into(),
                ready: state.ready[seat],
            }),
        }
    }
}

// ------------------------------------------------------------------ views

#[derive(Clone, Debug, Serialize)]
pub struct Public {
    pub order: Vec<String>,
    pub phase: Phase,
    pub round: u32,
    pub deal: u8,
    pub dealer: usize,
    pub vul: [bool; 2],
    pub auction: Vec<Call>,
    pub contract: Option<Contract>,
    pub turn: usize,
    pub trick: Vec<Played>,
    /// The winner of the trick on the table, once it is full.
    pub trick_winner: Option<usize>,
    pub tricks_played: usize,
    pub won: [u8; 2],
    /// Cards left in each hand.
    pub counts: [usize; 4],
    /// Dummy's seat and cards, once the opening lead is made.
    pub dummy: Option<usize>,
    pub dummy_hand: Vec<Card>,
    /// Every hand as dealt, once the deal is over.
    pub dealt: Option<[Vec<Card>; 4]>,
    pub part: [u32; 2],
    pub history: Vec<Record>,
    pub totals: [u32; 2],
    pub match_total: [u32; 2],
    pub ready: [bool; 4],
    pub moment: Option<Moment>,
    pub seq: u32,
}

fn public(state: &State) -> Public {
    let dummy = state.contract.filter(|_| state.dummy_visible()).map(|c| c.dummy());
    let reveal = state.phase == Phase::Done && state.contract.is_some();
    Public {
        order: state.order.clone(),
        phase: state.phase,
        round: state.round,
        deal: state.deal,
        dealer: state.dealer,
        vul: state.vul(),
        auction: state.auction.clone(),
        contract: state.contract,
        turn: state.turn,
        trick: state.trick.clone(),
        trick_winner: (state.trick.len() == 4).then(|| state.tricks.last().map(|t| t.winner)).flatten(),
        tricks_played: state.tricks.len(),
        won: state.won,
        counts: [0, 1, 2, 3].map(|s| state.hands[s].len()),
        dummy,
        dummy_hand: dummy.map(|d| state.hands[d].clone()).unwrap_or_default(),
        dealt: reveal.then(|| state.dealt.clone()),
        part: state.part,
        history: state.history.clone(),
        totals: state.totals(),
        match_total: state.match_total,
        ready: state.ready,
        moment: state.moment.clone(),
        seq: state.seq,
    }
}

#[derive(Clone, Debug, Serialize)]
pub struct Mine {
    pub me: usize,
    pub hand: Vec<Card>,
    pub hcp: u8,
    pub my_turn: bool,
    /// Declarer is choosing a card from dummy.
    pub from_dummy: bool,
    pub legal: Vec<Card>,
    pub bidbox: Option<BidBox>,
    /// declarer | dummy | defender, during play.
    pub role: String,
    pub ready: bool,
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

export_game!(Bridge);

#[cfg(test)]
mod tests;
