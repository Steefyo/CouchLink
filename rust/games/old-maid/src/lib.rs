//! Old Maid. The main screen shows everyone's hand as fanned card backs, the pairs
//! landing face up on the pile, and the card being drawn sliding from one
//! hand to the next. Each phone holds its own hand, which its owner may
//! shuffle or rearrange to bluff, and, on your turn, the neighbour's hand as
//! backs to pick from.
//!
//! Rules (the traditional game):
//! - A 52-card deck with one queen (the queen of clubs) taken out, so one
//!   queen can never be paired: the old maid. All 51 cards are dealt, one at
//!   a time, starting with the player who draws first.
//! - Everyone discards their pairs (two cards of the same rank, any suits)
//!   face up. Three of a kind discards two and keeps one.
//! - In turn, you draw one card face down from the next player who still
//!   holds cards. If it pairs with one of yours, the pair is discarded.
//!   Then the turn passes on to the next player who still holds cards.
//! - A player whose hand runs out is safe. The last player holding a card
//!   holds the odd queen and loses the round.
//! - Chosen at the start: 1, 3 or 5 rounds. Each round's loser gets a mark;
//!   after the last round the fewest marks wins. Each round the first
//!   drawer moves one seat on.
//!
//! The holder may rearrange (move one card, sort, shuffle) their own hand
//! any time in the round except while it is being drawn from. The drawer
//! may "eye" a card first (it lifts on the main screen and on the holder's phone, so
//! the couch can watch the holder's face) and then take it.

use std::collections::{BTreeMap, BTreeSet};

use couchlink_core::{export_game, Game, Player, Rng};
use serde::{Deserialize, Serialize};

pub const DECK_SIZE: usize = 51;
pub const QUEEN: u8 = 12;
/// The queen of clubs is the one taken out.
pub const MISSING_SUIT: u8 = 3;
const LOG: usize = 24;

// ------------------------------------------------------------------ cards

/// `r`: 1 (ace) to 13 (king). `s`: 0 spades, 1 hearts, 2 diamonds, 3 clubs.
#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct Card {
    pub id: u8,
    pub r: u8,
    pub s: u8,
}

pub fn deck() -> Vec<Card> {
    let mut d = Vec::with_capacity(DECK_SIZE);
    for s in 0..4u8 {
        for r in 1..=13u8 {
            if r == QUEEN && s == MISSING_SUIT {
                continue;
            }
            d.push(Card { id: s * 13 + r - 1, r, s });
        }
    }
    d
}

/// Takes every pair out of `hand` (keeping the order of what stays) and
/// returns them.
pub fn take_pairs(hand: &mut Vec<Card>) -> Vec<[Card; 2]> {
    let mut pairs = vec![];
    loop {
        let mut found = None;
        'outer: for i in 0..hand.len() {
            for j in i + 1..hand.len() {
                if hand[i].r == hand[j].r {
                    found = Some((i, j));
                    break 'outer;
                }
            }
        }
        let Some((i, j)) = found else { break };
        let b = hand.remove(j);
        let a = hand.remove(i);
        pairs.push([a, b]);
    }
    pairs
}

// ------------------------------------------------------------------ state

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum Phase {
    /// The chooser picks how many rounds.
    Setup,
    Play,
    /// A round is over; everyone taps Next.
    Round,
    Over,
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum Kind {
    /// The cards are dealt (a new round).
    Deal,
    /// `by` discards the pairs dealt to them.
    Pairs,
    /// `by` draws the card at `pos` from `from`.
    Draw,
    /// `by` shuffles their hand.
    Shuffle,
    /// `by` has no cards left.
    Safe,
    /// `by` is left holding the odd queen (`card`).
    Lose,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct Moment {
    pub seq: u32,
    pub kind: Kind,
    pub by: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub from: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pos: Option<usize>,
    /// Pairs discarded face up (public).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub pairs: Vec<[Card; 2]>,
    /// The card drawn: secret unless it made a pair, or the final queen.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub card: Option<Card>,
    /// The round this happened in.
    pub round: u8,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct Seat {
    pub hand: Vec<Card>,
    pub lost: u32,
    /// 1 for the first player out this round, 2 for the next…
    pub safe: Option<u8>,
    pub ready: bool,
    /// Bots shuffle at most once per turn.
    #[serde(default)]
    pub shuffled: bool,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct RoundResult {
    pub round: u8,
    pub loser: String,
    pub card: Card,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct State {
    pub phase: Phase,
    pub order: Vec<String>,
    pub seats: BTreeMap<String, Seat>,
    /// Who picks the number of rounds: the first human seat.
    pub chooser: String,
    pub rounds: u8,
    pub round: u8,
    /// Index in `order` of the drawer.
    pub turn: usize,
    /// The card the drawer is eyeing in the target's hand.
    pub eye: Option<usize>,
    /// How often the drawer changed their mind this turn (bots).
    pub eyes: u8,
    /// The discarded pairs this round, oldest first.
    pub pile: Vec<[Card; 2]>,
    pub log: Vec<Moment>,
    pub seq: u32,
    pub results: Vec<RoundResult>,
    pub rng: Rng,
}

impl State {
    pub fn n(&self) -> usize {
        self.order.len()
    }

    pub fn hand(&self, pid: &str) -> &[Card] {
        self.seats.get(pid).map(|s| s.hand.as_slice()).unwrap_or(&[])
    }

    fn active(&self, i: usize) -> bool {
        !self.seats[&self.order[i]].hand.is_empty()
    }

    /// The next seat after `i` that still holds cards (not `i` itself).
    fn next_active(&self, i: usize) -> Option<usize> {
        (1..self.n()).map(|k| (i + k) % self.n()).find(|&j| self.active(j))
    }

    pub fn drawer(&self) -> Option<&str> {
        (self.phase == Phase::Play).then(|| self.order[self.turn].as_str())
    }

    pub fn target(&self) -> Option<&str> {
        if self.phase != Phase::Play {
            return None;
        }
        self.next_active(self.turn).map(|j| self.order[j].as_str())
    }

    fn push(&mut self, kind: Kind, by: &str) -> &mut Moment {
        self.seq += 1;
        self.log.push(Moment {
            seq: self.seq,
            kind,
            by: by.into(),
            from: String::new(),
            pos: None,
            pairs: vec![],
            card: None,
            round: self.round,
        });
        if self.log.len() > LOG {
            let cut = self.log.len() - LOG;
            self.log.drain(..cut);
        }
        self.log.last_mut().unwrap()
    }

    /// Deals a new round: everyone discards their pairs, the drawer moves on.
    fn deal(&mut self) {
        self.round += 1;
        self.phase = Phase::Play;
        self.pile.clear();
        self.eye = None;
        self.eyes = 0;
        let n = self.n();
        self.turn = (self.round as usize - 1) % n;
        let mut d = deck();
        self.rng.shuffle(&mut d);
        for s in self.seats.values_mut() {
            s.hand.clear();
            s.safe = None;
            s.ready = false;
            s.shuffled = false;
        }
        for (k, c) in d.into_iter().enumerate() {
            let p = &self.order[(self.turn + k) % n];
            self.seats.get_mut(p).unwrap().hand.push(c);
        }
        let first = self.order[self.turn].clone();
        self.push(Kind::Deal, &first);
        for i in 0..n {
            let p = self.order[(self.turn + i) % n].clone();
            let pairs = take_pairs(&mut self.seats.get_mut(&p).unwrap().hand);
            self.pile.extend(pairs.iter().copied());
            self.push(Kind::Pairs, &p).pairs = pairs;
        }
        self.settle();
        if self.phase == Phase::Play && !self.active(self.turn) {
            self.turn = self.next_active(self.turn).unwrap();
        }
    }

    /// Marks players whose hand ran out as safe and ends the round when only
    /// one hand is left.
    fn settle(&mut self) {
        let mut place = self.seats.values().filter(|s| s.safe.is_some()).count() as u8;
        for i in 0..self.n() {
            let p = self.order[(self.turn + i) % self.n()].clone();
            let seat = &self.seats[&p];
            if seat.hand.is_empty() && seat.safe.is_none() {
                place += 1;
                self.seats.get_mut(&p).unwrap().safe = Some(place);
                self.push(Kind::Safe, &p);
            }
        }
        let left: Vec<String> = self.order.iter().filter(|p| !self.seats[*p].hand.is_empty()).cloned().collect();
        if left.len() <= 1 {
            let loser = left.first().cloned().unwrap_or_default();
            let card = self.seats.get(&loser).and_then(|s| s.hand.first().copied()).unwrap_or(Card { id: 0, r: QUEEN, s: 0 });
            if let Some(s) = self.seats.get_mut(&loser) {
                s.lost += 1;
            }
            self.push(Kind::Lose, &loser).card = Some(card);
            self.results.push(RoundResult { round: self.round, loser, card });
            self.eye = None;
            self.phase = if self.round >= self.rounds { Phase::Over } else { Phase::Round };
            for s in self.seats.values_mut() {
                s.ready = false;
            }
        }
    }

    fn can_arrange(&self, pid: &str) -> bool {
        self.phase == Phase::Play && self.hand(pid).len() > 1 && self.target() != Some(pid)
    }

    fn draw(&mut self, pos: usize) {
        let me = self.order[self.turn].clone();
        let Some(from) = self.target().map(str::to_string) else { return };
        let card = self.seats.get_mut(&from).unwrap().hand.remove(pos);
        let hand = &mut self.seats.get_mut(&me).unwrap().hand;
        let pair = hand.iter().position(|c| c.r == card.r).map(|i| [hand.remove(i), card]);
        if pair.is_none() {
            hand.push(card);
        }
        if let Some(p) = pair {
            self.pile.push(p);
        }
        let m = self.push(Kind::Draw, &me);
        m.from = from;
        m.pos = Some(pos);
        m.card = Some(card);
        m.pairs = pair.into_iter().collect();
        self.eye = None;
        self.eyes = 0;
        for s in self.seats.values_mut() {
            s.shuffled = false;
        }
        self.settle();
        if self.phase == Phase::Play {
            self.turn = self.next_active(self.turn).unwrap();
        }
    }

    fn start(&mut self) {
        for s in self.seats.values_mut() {
            s.lost = 0;
        }
        self.round = 0;
        self.results.clear();
        self.deal();
    }
}

// ---------------------------------------------------------------- actions

#[derive(Clone, Debug, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum Action {
    /// Setup: play this many rounds (1, 3 or 5).
    Rounds { n: u8 },
    /// The drawer lifts the card at `pos` of the target's hand.
    Eye { pos: usize },
    /// The drawer takes the card at `pos` of the target's hand.
    Draw { pos: usize },
    /// Rearrange your own hand.
    Shuffle,
    Sort,
    Move { from: usize, to: usize },
    /// Ready for the next round.
    Next,
    Rematch,
}

pub struct OldMaid;

impl Game for OldMaid {
    type State = State;
    type Action = Action;
    type Public = Public;
    type Private = Private;

    fn setup(players: &[Player], seed: u64) -> State {
        let order: Vec<String> = players.iter().map(|p| p.pid.clone()).collect();
        let seats = order
            .iter()
            .map(|p| (p.clone(), Seat { hand: vec![], lost: 0, safe: None, ready: false, shuffled: false }))
            .collect();
        let chooser = players.iter().find(|p| !p.bot).or(players.first()).map(|p| p.pid.clone()).unwrap_or_default();
        State {
            phase: Phase::Setup,
            order,
            seats,
            chooser,
            rounds: 3,
            round: 0,
            turn: 0,
            eye: None,
            eyes: 0,
            pile: vec![],
            log: vec![],
            seq: 0,
            results: vec![],
            rng: Rng::new(seed),
        }
    }

    fn action(s: &mut State, pid: &str, a: Action) {
        if !s.seats.contains_key(pid) || s.n() < 2 {
            return;
        }
        match (s.phase, a) {
            (Phase::Setup, Action::Rounds { n }) => {
                if pid == s.chooser && [1, 3, 5].contains(&n) {
                    s.rounds = n;
                    s.start();
                }
            }
            (Phase::Play, Action::Eye { pos }) => {
                if s.drawer() == Some(pid) && pos < s.target().map_or(0, |t| s.hand(t).len()) && s.eye != Some(pos) {
                    s.eye = Some(pos);
                    s.eyes = s.eyes.saturating_add(1);
                }
            }
            (Phase::Play, Action::Draw { pos }) => {
                if s.drawer() == Some(pid) && pos < s.target().map_or(0, |t| s.hand(t).len()) {
                    s.draw(pos);
                }
            }
            (Phase::Play, Action::Shuffle) => {
                if s.can_arrange(pid) {
                    let mut h = std::mem::take(&mut s.seats.get_mut(pid).unwrap().hand);
                    let before: Vec<u8> = h.iter().map(|c| c.id).collect();
                    // Make sure something visibly moves.
                    for _ in 0..8 {
                        s.rng.shuffle(&mut h);
                        if h.iter().map(|c| c.id).collect::<Vec<_>>() != before {
                            break;
                        }
                    }
                    let seat = s.seats.get_mut(pid).unwrap();
                    seat.hand = h;
                    seat.shuffled = true;
                    s.push(Kind::Shuffle, pid);
                }
            }
            (Phase::Play, Action::Sort) => {
                if s.can_arrange(pid) {
                    s.seats.get_mut(pid).unwrap().hand.sort_by_key(|c| (c.r, c.s));
                }
            }
            (Phase::Play, Action::Move { from, to }) => {
                let len = s.hand(pid).len();
                if s.can_arrange(pid) && from < len && to < len && from != to {
                    let h = &mut s.seats.get_mut(pid).unwrap().hand;
                    let c = h.remove(from);
                    h.insert(to, c);
                }
            }
            (Phase::Round, Action::Next) => {
                s.seats.get_mut(pid).unwrap().ready = true;
                if s.seats.values().all(|x| x.ready) {
                    s.deal();
                }
            }
            (Phase::Over, Action::Rematch) => s.start(),
            _ => {}
        }
    }

    const BOTS: bool = true;

    fn bot(s: &mut State, pid: &str) -> Option<Action> {
        if !s.seats.contains_key(pid) {
            return None;
        }
        match s.phase {
            Phase::Setup => (pid == s.chooser).then_some(Action::Rounds { n: 3 }),
            Phase::Round => (!s.seats[pid].ready).then_some(Action::Next),
            Phase::Over => None,
            Phase::Play => bot_play(s, pid),
        }
    }

    fn public_view(s: &State) -> Public {
        let seats = s
            .order
            .iter()
            .map(|p| {
                let x = &s.seats[p];
                (p.clone(), PubSeat { cards: x.hand.len(), lost: x.lost, safe: x.safe, ready: x.ready })
            })
            .collect();
        Public {
            phase: s.phase,
            order: s.order.clone(),
            chooser: s.chooser.clone(),
            rounds: s.rounds,
            round: s.round,
            turn: s.drawer().unwrap_or_default().to_string(),
            target: s.target().unwrap_or_default().to_string(),
            eye: s.eye,
            seats,
            pile: s.pile.clone(),
            log: s.log.iter().filter(|m| m.round == s.round).map(public_moment).collect(),
            results: s.results.iter().map(|r| PubResult { round: r.round, loser: r.loser.clone() }).collect(),
        }
    }

    fn private_view(s: &State, pid: &str) -> Private {
        let public = Self::public_view(s);
        let Some(seat) = s.seats.get(pid) else {
            return Private { public, spectator: true, mine: None };
        };
        let my_turn = s.drawer() == Some(pid);
        // The last draw this seat was part of: the card is known to both ends.
        let news = s
            .log
            .iter()
            .rev()
            .filter(|m| m.round == s.round)
            .find(|m| m.kind == Kind::Draw && (m.by == pid || m.from == pid))
            .map(|m| News {
                seq: m.seq,
                took: m.by == pid,
                other: if m.by == pid { m.from.clone() } else { m.by.clone() },
                card: m.card.unwrap(),
                paired: !m.pairs.is_empty(),
            });
        let mine = Mine {
            me: pid.into(),
            hand: seat.hand.clone(),
            my_turn,
            offer: if my_turn { s.target().map_or(0, |t| s.hand(t).len()) } else { 0 },
            drawn_from: s.target().is_some_and(|t| t == pid),
            can_arrange: s.can_arrange(pid),
            news,
            choose: s.phase == Phase::Setup && pid == s.chooser,
            can_next: s.phase == Phase::Round && !seat.ready,
            can_rematch: s.phase == Phase::Over,
        };
        Private { public, spectator: false, mine: Some(mine) }
    }
}

fn public_moment(m: &Moment) -> Moment {
    let mut m = m.clone();
    if m.kind == Kind::Draw && m.pairs.is_empty() {
        m.card = None;
    }
    m
}

// -------------------------------------------------------------------- bot

/// There is only one real choice in Old Maid, which card to take, and the
/// backs give nothing away, so the bot takes a random one. It first eyes a
/// card (and now and then changes its mind once) so the table gets its
/// moment of suspense. A bot shuffles its own hand now and then, more often
/// while it holds the odd queen. It never looks at another hand.
fn bot_play(s: &mut State, pid: &str) -> Option<Action> {
    if s.drawer() != Some(pid) {
        return None;
    }
    let offer = s.target().map_or(0, |t| s.hand(t).len());
    if offer == 0 {
        return None;
    }
    let seat = &s.seats[pid];
    if s.eye.is_none() && s.eyes == 0 && !seat.shuffled && seat.hand.len() > 2 {
        let holds_queen = seat.hand.iter().any(|c| c.r == QUEEN);
        if s.rng.chance(if holds_queen { 0.5 } else { 0.2 }) {
            return Some(Action::Shuffle);
        }
    }
    match s.eye {
        None => Some(Action::Eye { pos: s.rng.below(offer) }),
        Some(e) if offer > 1 && s.eyes < 2 && s.rng.chance(0.3) => {
            let mut p = s.rng.below(offer - 1);
            if p >= e {
                p += 1;
            }
            Some(Action::Eye { pos: p })
        }
        Some(e) => Some(Action::Draw { pos: e }),
    }
}

// ------------------------------------------------------------------ views

#[derive(Serialize)]
pub struct PubSeat {
    pub cards: usize,
    pub lost: u32,
    pub safe: Option<u8>,
    pub ready: bool,
}

#[derive(Serialize)]
pub struct Public {
    pub phase: Phase,
    pub order: Vec<String>,
    pub chooser: String,
    pub rounds: u8,
    pub round: u8,
    /// The drawer ("" outside play).
    pub turn: String,
    /// Whose hand is drawn from.
    pub target: String,
    pub eye: Option<usize>,
    pub seats: BTreeMap<String, PubSeat>,
    pub pile: Vec<[Card; 2]>,
    pub log: Vec<Moment>,
    /// Who lost each round so far (the queen itself is in this round's log).
    pub results: Vec<PubResult>,
}

#[derive(Serialize)]
pub struct PubResult {
    pub round: u8,
    pub loser: String,
}

#[derive(Serialize)]
pub struct News {
    pub seq: u32,
    /// You took the card (else it was taken from you).
    pub took: bool,
    pub other: String,
    pub card: Card,
    pub paired: bool,
}

#[derive(Serialize)]
pub struct Mine {
    pub me: String,
    /// In the order you hold it, which is the order others draw from.
    pub hand: Vec<Card>,
    pub my_turn: bool,
    /// On your turn: how many backs the target offers.
    pub offer: usize,
    /// Your hand is the one being drawn from.
    pub drawn_from: bool,
    pub can_arrange: bool,
    pub news: Option<News>,
    pub choose: bool,
    pub can_next: bool,
    pub can_rematch: bool,
}

#[derive(Serialize)]
pub struct Private {
    #[serde(flatten)]
    pub public: Public,
    pub spectator: bool,
    #[serde(flatten)]
    pub mine: Option<Mine>,
}

/// The set of card ids a seat may know: its own hand plus everything public.
pub fn known_ids(s: &State, pid: &str) -> BTreeSet<u8> {
    let mut k: BTreeSet<u8> = s.hand(pid).iter().map(|c| c.id).collect();
    for p in &s.pile {
        k.insert(p[0].id);
        k.insert(p[1].id);
    }
    k
}

export_game!(OldMaid);

#[cfg(test)]
mod tests;
