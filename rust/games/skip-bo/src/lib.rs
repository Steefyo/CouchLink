//! Skip-Bo, the sequence card game. The main screen shows the four shared
//! building piles, every player's stockpile (its count and face-up top card)
//! and their four discard piles. Each phone holds its own hand of five.
//!
//! Rules (the standard published rules):
//! - 162 cards: twelve sets of 1–12 plus 18 wild cards.
//! - Each player is dealt a face-down stockpile, 30 cards with 2–4 players
//!   and 20 with 5–6; only its top card is turned face up. The rest of the
//!   cards form the draw pile.
//! - At the start of your turn you draw up to five cards in hand.
//! - Four building piles in the middle, shared by everyone. A pile starts
//!   with a 1 (or a wild) and goes up one at a time to 12; a wild counts as
//!   whatever comes next. A pile that reaches 12 is cleared and its cards are
//!   shuffled back into the draw pile.
//! - On your turn play as many cards as you like onto the building piles,
//!   from your hand, the top of your stockpile (the next card is then turned
//!   up) and the tops of your four discard piles. Empty your hand mid-turn
//!   and you draw five more.
//! - End your turn by putting one hand card on one of your four discard
//!   piles. Discard piles are face up for everyone to see; only their top
//!   card can be played.
//! - The first player to empty their stockpile wins.
//!
//! Options picked by the first seat at the start (see [`Action::Start`]):
//! - Teams (4 or 6 players): partners sit opposite each other in the play
//!   order (seats 1 & 3 and 2 & 4; with six, 1 & 4, 2 & 5 and 3 & 6). You may
//!   also play from your partner's stockpile and discard piles (never their
//!   hand) and you still discard onto your own piles. A team wins when both
//!   stockpiles are empty.
//! - Quick game: half-size stockpiles (15, or 10 with 5–6 players).
//!
//! Simplifications: one game rather than a points match. If the draw pile is
//! empty and two whole rounds go by without a card played onto a building
//! pile, the game ends and the fewest stockpile cards left wins (a tie
//! shares the win).

use std::collections::BTreeMap;

use couchlink_core::{export_game, Game, Player, Rng};
use serde::{Deserialize, Serialize};

pub const WILD: u8 = 0;
pub const TOP: u8 = 12;
pub const HAND: usize = 5;
/// Building piles in the middle, and discard piles per player.
pub const PILES: usize = 4;
pub const DECK_SIZE: usize = 162;
const LOG: usize = 14;

pub fn full_deck() -> Vec<u8> {
    let mut d = Vec::with_capacity(DECK_SIZE);
    for _ in 0..12 {
        d.extend(1..=TOP);
    }
    d.extend(std::iter::repeat(WILD).take(18));
    d
}

/// Stockpile size for `n` players.
pub fn stock_size(n: usize, quick: bool) -> usize {
    match (n <= 4, quick) {
        (true, false) => 30,
        (false, false) => 20,
        (true, true) => 15,
        (false, true) => 10,
    }
}

pub fn teams_ok(n: usize) -> bool {
    n == 4 || n == 6
}

/// Whether `card` may go on a building pile holding `len` cards.
pub fn fits(card: u8, len: usize) -> bool {
    len < TOP as usize && (card == WILD || card as usize == len + 1)
}

// ------------------------------------------------------------------ state

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum Phase {
    /// The first seat picks the options.
    Setup,
    Play,
    Over,
}

/// Where a played card comes from.
#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Src {
    Hand,
    Stock,
    Discard,
    MateStock,
    MateDiscard,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct Seat {
    /// Face down; the last card is the face-up top.
    pub stock: Vec<u8>,
    pub hand: Vec<u8>,
    pub discards: Vec<Vec<u8>>,
}

/// Something the main screen can show: one entry per thing that happened.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct Moment {
    pub seq: u32,
    /// start, draw, refill, play, complete, discard, pass, win, stalemate
    pub kind: String,
    pub by: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub card: Option<u8>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pile: Option<usize>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub from: Option<Src>,
    /// play: the value the card counts as on its pile. discard: which
    /// discard pile.
    #[serde(default)]
    pub value: u8,
    /// draw / refill: cards drawn. play from a stockpile: cards left in it.
    #[serde(default)]
    pub n: u32,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct State {
    pub phase: Phase,
    pub order: Vec<String>,
    pub seats: BTreeMap<String, Seat>,
    pub deck: Vec<u8>,
    pub build: Vec<Vec<u8>>,
    pub turn: usize,
    /// Who started this game (moves on with every rematch).
    pub first: usize,
    pub teams: bool,
    pub quick: bool,
    pub stock_size: usize,
    /// A card went onto a building pile this turn.
    pub played: bool,
    /// Turns in a row with an empty draw pile and no building-pile play.
    pub idle: usize,
    pub log: Vec<Moment>,
    pub seq: u32,
    pub winners: Vec<String>,
    pub stalemate: bool,
    pub games: u32,
    pub rng: Rng,
}

impl State {
    pub fn n(&self) -> usize {
        self.order.len()
    }
    pub fn current(&self) -> &str {
        &self.order[self.turn]
    }
    fn index(&self, pid: &str) -> Option<usize> {
        self.order.iter().position(|p| p == pid)
    }
    /// `pid`'s partner, with teams on.
    pub fn mate(&self, pid: &str) -> Option<String> {
        if !self.teams {
            return None;
        }
        let i = self.index(pid)?;
        Some(self.order[(i + self.n() / 2) % self.n()].clone())
    }
    /// Team number (0-based) of a seat, with teams on.
    pub fn team(&self, pid: &str) -> Option<usize> {
        if !self.teams {
            return None;
        }
        Some(self.index(pid)? % (self.n() / 2))
    }
    fn moment(&mut self, kind: &str, by: &str) -> &mut Moment {
        self.seq += 1;
        self.log.push(Moment { seq: self.seq, kind: kind.into(), by: by.into(), card: None, pile: None, from: None, value: 0, n: 0 });
        if self.log.len() > LOG {
            self.log.remove(0);
        }
        self.log.last_mut().unwrap()
    }

    /// `pid` draws up to `k` cards from the draw pile; returns how many.
    fn draw(&mut self, pid: &str, k: usize) -> usize {
        let take = k.min(self.deck.len());
        let at = self.deck.len() - take;
        let cards: Vec<u8> = self.deck.drain(at..).collect();
        let hand = &mut self.seats.get_mut(pid).unwrap().hand;
        hand.extend(cards);
        hand.sort_unstable_by_key(|&c| if c == WILD { 13 } else { c });
        take
    }

    fn deal(&mut self) {
        let n = self.n();
        let mut deck = full_deck();
        self.rng.shuffle(&mut deck);
        self.stock_size = stock_size(n, self.quick);
        for p in self.order.clone() {
            let stock = deck.split_off(deck.len() - self.stock_size);
            self.seats.insert(p, Seat { stock, hand: vec![], discards: vec![vec![]; PILES] });
        }
        self.deck = deck;
        self.build = vec![vec![]; PILES];
        self.winners.clear();
        self.stalemate = false;
        self.idle = 0;
        self.played = false;
        self.games += 1;
        self.turn = self.first % n;
        self.phase = Phase::Play;
        let by = self.current().to_string();
        self.moment("start", &by).n = self.stock_size as u32;
        self.begin_turn();
    }

    fn begin_turn(&mut self) {
        let pid = self.current().to_string();
        self.played = false;
        let have = self.seats[&pid].hand.len();
        if have < HAND {
            let got = self.draw(&pid, HAND - have);
            if got > 0 {
                self.moment("draw", &pid).n = got as u32;
            }
        }
    }

    fn end_turn(&mut self) {
        if !self.played && self.deck.is_empty() {
            self.idle += 1;
        } else {
            self.idle = 0;
        }
        if self.idle >= 2 * self.n() {
            self.stalemate();
            return;
        }
        self.turn = (self.turn + 1) % self.n();
        self.begin_turn();
    }

    fn stalemate(&mut self) {
        let left = |s: &State, p: &str| -> usize {
            s.seats[p].stock.len() + s.mate(p).map_or(0, |m| s.seats[&m].stock.len())
        };
        let best = self.order.iter().map(|p| left(self, p)).min().unwrap_or(0);
        self.winners = self.order.iter().filter(|p| left(self, p) == best).cloned().collect();
        self.stalemate = true;
        self.phase = Phase::Over;
        self.moment("stalemate", "").n = best as u32;
    }

    /// The card a source offers `pid` right now, if any.
    pub fn source(&self, pid: &str, from: Src, card: u8, i: usize) -> Option<u8> {
        let me = self.seats.get(pid)?;
        let mate = || self.mate(pid).and_then(|m| self.seats.get(&m));
        match from {
            Src::Hand => me.hand.contains(&card).then_some(card),
            Src::Stock => me.stock.last().copied(),
            Src::Discard => me.discards.get(i)?.last().copied(),
            Src::MateStock => mate()?.stock.last().copied(),
            Src::MateDiscard => mate()?.discards.get(i)?.last().copied(),
        }
    }

    fn take(&mut self, pid: &str, from: Src, card: u8, i: usize) -> u8 {
        let owner = match from {
            Src::MateStock | Src::MateDiscard => self.mate(pid).unwrap(),
            _ => pid.to_string(),
        };
        let s = self.seats.get_mut(&owner).unwrap();
        match from {
            Src::Hand => {
                let at = s.hand.iter().position(|&c| c == card).unwrap();
                s.hand.remove(at)
            }
            Src::Stock | Src::MateStock => s.stock.pop().unwrap(),
            Src::Discard | Src::MateDiscard => s.discards[i].pop().unwrap(),
        }
    }

    /// Whether `pid` may play from `from` onto building pile `pile`.
    pub fn can_play(&self, pid: &str, from: Src, card: u8, i: usize, pile: usize) -> bool {
        self.phase == Phase::Play
            && self.current() == pid
            && pile < PILES
            && self.source(pid, from, card, i).is_some_and(|c| fits(c, self.build[pile].len()))
    }

    fn play(&mut self, pid: &str, from: Src, card: u8, i: usize, pile: usize) {
        let c = self.take(pid, from, card, i);
        self.build[pile].push(c);
        self.played = true;
        let value = self.build[pile].len() as u8;
        let left = match from {
            Src::Stock => self.seats[pid].stock.len(),
            Src::MateStock => self.seats[&self.mate(pid).unwrap()].stock.len(),
            _ => 0,
        };
        let m = self.moment("play", pid);
        m.card = Some(c);
        m.pile = Some(pile);
        m.from = Some(from);
        m.value = value;
        m.n = left as u32;
        if value == TOP {
            let mut cleared = std::mem::take(&mut self.build[pile]);
            self.deck.append(&mut cleared);
            let mut deck = std::mem::take(&mut self.deck);
            self.rng.shuffle(&mut deck);
            self.deck = deck;
            let left = self.deck.len() as u32;
            let m = self.moment("complete", pid);
            m.pile = Some(pile);
            m.n = left;
        }
        if matches!(from, Src::Stock | Src::MateStock) && self.won(pid) {
            self.winners = match self.mate(pid) {
                Some(m) => {
                    let mut w = vec![pid.to_string(), m];
                    w.sort_by_key(|p| self.index(p));
                    w
                }
                None => vec![pid.to_string()],
            };
            self.phase = Phase::Over;
            self.moment("win", pid);
            return;
        }
        if self.seats[pid].hand.is_empty() {
            let got = self.draw(pid, HAND);
            if got > 0 {
                self.moment("refill", pid).n = got as u32;
            }
        }
    }

    fn won(&self, pid: &str) -> bool {
        self.seats[pid].stock.is_empty() && self.mate(pid).map_or(true, |m| self.seats[&m].stock.is_empty())
    }
}

// ---------------------------------------------------------------- actions

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum Action {
    /// Setup, first seat: the options; deals.
    Start {
        #[serde(default)]
        teams: bool,
        #[serde(default)]
        quick: bool,
    },
    /// A card onto building pile `pile`: from the hand (`card` names it),
    /// a stockpile, or discard pile `i`.
    Play {
        from: Src,
        #[serde(default)]
        card: u8,
        #[serde(default)]
        i: usize,
        pile: usize,
    },
    /// Ends the turn: hand card `card` onto discard pile `pile`.
    Discard { card: u8, pile: usize },
    /// Ends the turn with an empty hand (only when the draw pile is empty).
    Pass,
    /// Game over: deal again with the same options.
    Rematch,
    /// Game over, first seat: back to the options.
    Rules,
}

pub struct SkipBo;

fn new_state(players: &[Player], seed: u64) -> State {
    let order: Vec<String> = players.iter().map(|p| p.pid.clone()).collect();
    let seats = order
        .iter()
        .map(|p| (p.clone(), Seat { stock: vec![], hand: vec![], discards: vec![vec![]; PILES] }))
        .collect();
    State {
        phase: Phase::Setup,
        stock_size: stock_size(order.len(), false),
        order,
        seats,
        deck: vec![],
        build: vec![vec![]; PILES],
        turn: 0,
        first: 0,
        teams: false,
        quick: false,
        played: false,
        idle: 0,
        log: vec![],
        seq: 0,
        winners: vec![],
        stalemate: false,
        games: 0,
        rng: Rng::new(seed),
    }
}

impl Game for SkipBo {
    type State = State;
    type Action = Action;
    type Public = Public;
    type Private = Private;

    fn setup(players: &[Player], seed: u64) -> State {
        new_state(players, seed)
    }

    fn action(s: &mut State, pid: &str, a: Action) {
        if !s.seats.contains_key(pid) || s.n() < 2 {
            return;
        }
        match (s.phase, a) {
            (Phase::Setup, Action::Start { teams, quick }) => {
                if s.order[0] == pid {
                    s.teams = teams && teams_ok(s.n());
                    s.quick = quick;
                    s.deal();
                }
            }
            (Phase::Play, Action::Play { from, card, i, pile }) => {
                if s.can_play(pid, from, card, i, pile) {
                    s.play(pid, from, card, i, pile);
                }
            }
            (Phase::Play, Action::Discard { card, pile }) => {
                if s.current() == pid && pile < PILES && s.seats[pid].hand.contains(&card) {
                    let seat = s.seats.get_mut(pid).unwrap();
                    let at = seat.hand.iter().position(|&c| c == card).unwrap();
                    seat.hand.remove(at);
                    seat.discards[pile].push(card);
                    let m = s.moment("discard", pid);
                    m.card = Some(card);
                    m.pile = Some(pile);
                    s.end_turn();
                }
            }
            (Phase::Play, Action::Pass) => {
                if s.current() == pid && s.seats[pid].hand.is_empty() {
                    s.moment("pass", pid);
                    s.end_turn();
                }
            }
            (Phase::Over, Action::Rematch) => {
                s.first = (s.first + 1) % s.n();
                s.deal();
            }
            (Phase::Over, Action::Rules) => {
                if s.order[0] == pid {
                    for x in s.seats.values_mut() {
                        *x = Seat { stock: vec![], hand: vec![], discards: vec![vec![]; PILES] };
                    }
                    s.deck.clear();
                    s.build = vec![vec![]; PILES];
                    s.winners.clear();
                    s.stalemate = false;
                    s.phase = Phase::Setup;
                }
            }
            _ => {}
        }
    }

    const BOTS: bool = true;

    fn bot(s: &mut State, pid: &str) -> Option<Action> {
        if !s.seats.contains_key(pid) || s.n() < 2 {
            return None;
        }
        match s.phase {
            Phase::Setup => (s.order[0] == pid).then(|| Action::Start {
                teams: teams_ok(s.n()) && s.rng.chance(0.3),
                quick: false,
            }),
            Phase::Over => None,
            Phase::Play => (s.current() == pid).then(|| bot::turn(s, pid)),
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
                        stock: x.stock.len(),
                        top: x.stock.last().copied(),
                        hand: x.hand.len(),
                        discards: x.discards.clone(),
                        team: s.team(p),
                        mate: s.mate(p),
                    },
                )
            })
            .collect();
        Public {
            phase: s.phase,
            order: s.order.clone(),
            turn: s.order.get(s.turn).cloned().unwrap_or_default(),
            build: s
                .build
                .iter()
                .map(|b| PubPile { len: b.len(), top: b.last().copied(), need: b.len() as u8 + 1 })
                .collect(),
            deck: s.deck.len(),
            players,
            teams: s.teams,
            quick: s.quick,
            can_teams: teams_ok(s.n()),
            stock_size: s.stock_size,
            log: s.log.clone(),
            seq: s.seq,
            winners: s.winners.clone(),
            stalemate: s.stalemate,
            chooser: s.order.first().cloned().unwrap_or_default(),
            games: s.games,
        }
    }

    fn private_view(s: &State, pid: &str) -> Private {
        let public = Self::public_view(s);
        let Some(seat) = s.seats.get(pid) else {
            return Private { public, spectator: true, mine: None };
        };
        let my_turn = s.phase == Phase::Play && s.current() == pid;
        let mine = Mine {
            me: pid.into(),
            hand: seat.hand.clone(),
            my_turn,
            can_pass: my_turn && seat.hand.is_empty(),
            my_mate: s.mate(pid),
            choose: s.phase == Phase::Setup && s.order[0] == pid,
            can_rematch: s.phase == Phase::Over,
            can_rules: s.phase == Phase::Over && s.order[0] == pid,
        };
        Private { public, spectator: false, mine: Some(mine) }
    }
}

// ------------------------------------------------------------------ views

#[derive(Clone, Debug, Serialize)]
pub struct PubPile {
    /// Cards on the pile, which is also the value it has reached.
    pub len: usize,
    pub top: Option<u8>,
    /// The value that goes on next.
    pub need: u8,
}

#[derive(Clone, Debug, Serialize)]
pub struct PubSeat {
    /// Cards left in the stockpile.
    pub stock: usize,
    /// Its face-up top card.
    pub top: Option<u8>,
    /// Cards in hand (a count only).
    pub hand: usize,
    /// The four discard piles, face up (the last card is the top).
    pub discards: Vec<Vec<u8>>,
    pub team: Option<usize>,
    pub mate: Option<String>,
}

#[derive(Clone, Debug, Serialize)]
pub struct Public {
    pub phase: Phase,
    pub order: Vec<String>,
    pub turn: String,
    pub build: Vec<PubPile>,
    pub deck: usize,
    pub players: BTreeMap<String, PubSeat>,
    pub teams: bool,
    pub quick: bool,
    pub can_teams: bool,
    pub stock_size: usize,
    pub log: Vec<Moment>,
    pub seq: u32,
    pub winners: Vec<String>,
    pub stalemate: bool,
    pub chooser: String,
    pub games: u32,
}

#[derive(Clone, Debug, Serialize)]
pub struct Mine {
    pub me: String,
    /// Sorted, wilds last.
    pub hand: Vec<u8>,
    pub my_turn: bool,
    pub can_pass: bool,
    pub my_mate: Option<String>,
    pub choose: bool,
    pub can_rematch: bool,
    pub can_rules: bool,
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

mod bot;

export_game!(SkipBo);

#[cfg(test)]
mod tests;
