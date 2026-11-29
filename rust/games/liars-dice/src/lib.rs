//! Liar's Dice (Perudo rules). Every phone is a cup over five hidden dice;
//! the main screen shows the cups, how many dice each holds, the bid and the bidding
//! history. A challenge lifts every cup on the main screen.
//!
//! Rules:
//! - Everyone starts with five dice. Each round every player still in rolls
//!   their cup (a tap or a shake on the phone); bidding starts once all have.
//! - On your turn either raise the bid or challenge the previous one:
//!   **Liar!** says there are fewer dice than bid; **Spot on** (a house rule,
//!   on by default, switchable before the first round) says the count is exact.
//! - A bid is "at least `q` dice showing `face`" across ALL dice in play.
//!   Ones are wild: they count towards every other face. A bid on ones counts
//!   ones only.
//! - Raising (the bid must stay at most the number of dice in play):
//!   - face to face: a higher quantity, or the same quantity of a higher face;
//!   - ones to ones: a higher quantity;
//!   - face to ones: at least half the quantity, rounded up (5 × ⚃ → 3 × ⚀);
//!   - ones to face: more than double the quantity (2 × ⚀ → 5 × any face);
//!   - the opening bid of a round may not be on ones.
//! - Liar!: if the dice hold at least the bid, the challenger loses a die,
//!   otherwise the bidder does. Spot on: exactly right and the caller wins a
//!   die back (never above five), otherwise the caller loses a die.
//! - The player who lost (or won back) a die opens the next round; if they are
//!   out, the next player still in does. A player with no dice is out, and the
//!   last player with dice wins.

use std::collections::BTreeMap;

use couchlink_core::{export_game, Game, Player, Rng};
use serde::{Deserialize, Serialize};

pub const START_DICE: usize = 5;

// ------------------------------------------------------------------ bids

/// "At least `q` dice showing `face`".
#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct Bid {
    pub q: u32,
    pub face: u8,
}

/// The smallest quantity of `face` that raises `prev`, if one fits in `total` dice.
pub fn min_raise(prev: Option<Bid>, face: u8, total: u32) -> Option<u32> {
    if !(1..=6).contains(&face) {
        return None;
    }
    let q = match prev {
        None if face == 1 => return None,
        None => 1,
        Some(p) => match (p.face == 1, face == 1) {
            (false, false) => if face > p.face { p.q } else { p.q + 1 },
            (true, true) => p.q + 1,
            (false, true) => p.q.div_ceil(2),
            (true, false) => 2 * p.q + 1,
        },
    };
    (q >= 1 && q <= total).then_some(q)
}

/// Whether `b` is a legal bid after `prev` with `total` dice in play.
pub fn is_raise(prev: Option<Bid>, b: Bid, total: u32) -> bool {
    b.q <= total && min_raise(prev, b.face, total).is_some_and(|m| b.q >= m)
}

/// How many of `dice` count towards a bid on `face` (ones are wild).
pub fn matches(dice: &[u8], face: u8) -> u32 {
    dice.iter().filter(|&&d| d == face || (face != 1 && d == 1)).count() as u32
}

// ----------------------------------------------------------------- state

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum Phase {
    /// Everyone still in rolls their cup.
    Roll,
    Bid,
    Over,
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum Call {
    Liar,
    Spot,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Seat {
    /// The dice under this cup. Only meaningful once `rolled` this round.
    pub dice: Vec<u8>,
    pub rolled: bool,
    /// Bumped whenever this player loses a die, so the phone knows to vibrate.
    pub buzz: u32,
}

impl Seat {
    fn fresh() -> Self {
        Seat { dice: vec![1; START_DICE], rolled: false, buzz: 0 }
    }
    fn alive(&self) -> bool {
        !self.dice.is_empty()
    }
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct Placed {
    pub pid: String,
    #[serde(flatten)]
    pub bid: Bid,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct Hand {
    pub pid: String,
    pub faces: Vec<u8>,
}

/// The last challenge, with every cup lifted. Public once it happened.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Reveal {
    pub seq: u32,
    pub round: u32,
    pub call: Call,
    pub caller: String,
    pub bidder: String,
    pub bid: Bid,
    /// The round's bids, oldest first.
    pub bids: Vec<Placed>,
    /// Every cup that was in play, in seat order.
    pub hands: Vec<Hand>,
    pub count: u32,
    /// Liar: the bid stood (count ≥ q). Spot on: the count was exact.
    pub holds: bool,
    pub loser: Option<String>,
    pub gainer: Option<String>,
    /// The loser had no dice left.
    pub out: bool,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct State {
    pub phase: Phase,
    pub order: Vec<String>,
    pub seats: BTreeMap<String, Seat>,
    /// Whose turn it is to bid (in the roll phase: who opens).
    pub turn: usize,
    pub round: u32,
    /// Bids of the current round, oldest first.
    pub bids: Vec<Placed>,
    pub reveal: Option<Reveal>,
    pub seq: u32,
    pub winner: Option<String>,
    pub spot_on: bool,
    /// Counts games at this table (bumped by a rematch).
    pub game: u32,
    pub rng: Rng,
}

impl State {
    pub fn total(&self) -> u32 {
        self.seats.values().map(|s| s.dice.len() as u32).sum()
    }
    fn alive(&self, i: usize) -> bool {
        self.seats[&self.order[i]].alive()
    }
    fn alive_count(&self) -> usize {
        self.seats.values().filter(|s| s.alive()).count()
    }
    /// The first seat at or after `i` (clockwise) that still has dice.
    fn alive_from(&self, i: usize) -> usize {
        let n = self.order.len();
        (0..n).map(|k| (i + k) % n).find(|&j| self.alive(j)).unwrap_or(i % n)
    }
    fn index(&self, pid: &str) -> Option<usize> {
        self.order.iter().position(|p| p == pid)
    }
    fn current(&self) -> Option<Bid> {
        self.bids.last().map(|p| p.bid)
    }
    fn is_turn(&self, pid: &str) -> bool {
        self.order.get(self.turn).is_some_and(|p| p == pid)
    }

    /// Starts a round: everyone still in rolls again, `opener` bids first.
    fn new_round(&mut self, opener: usize) {
        self.round += 1;
        self.phase = Phase::Roll;
        self.bids.clear();
        for s in self.seats.values_mut() {
            s.rolled = false;
        }
        self.turn = self.alive_from(opener);
    }

    fn resolve(&mut self, caller: &str, call: Call) {
        let Some(last) = self.bids.last().cloned() else { return };
        let bid = last.bid;
        let hands: Vec<Hand> = self
            .order
            .iter()
            .filter(|p| self.seats[*p].alive())
            .map(|p| Hand { pid: p.clone(), faces: self.seats[p].dice.clone() })
            .collect();
        let count: u32 = hands.iter().map(|h| matches(&h.faces, bid.face)).sum();
        let (holds, loser, gainer) = match call {
            Call::Liar => {
                let holds = count >= bid.q;
                (holds, Some(if holds { caller.to_string() } else { last.pid.clone() }), None)
            }
            Call::Spot => {
                let holds = count == bid.q;
                if holds {
                    let full = self.seats[caller].dice.len() >= START_DICE;
                    (true, None, (!full).then(|| caller.to_string()))
                } else {
                    (false, Some(caller.to_string()), None)
                }
            }
        };
        let mut out = false;
        if let Some(l) = &loser {
            let s = self.seats.get_mut(l).unwrap();
            s.dice.pop();
            s.buzz += 1;
            out = s.dice.is_empty();
        }
        if let Some(g) = &gainer {
            self.seats.get_mut(g).unwrap().dice.push(1);
        }
        self.seq += 1;
        self.reveal = Some(Reveal {
            seq: self.seq,
            round: self.round,
            call,
            caller: caller.to_string(),
            bidder: last.pid.clone(),
            bid,
            bids: self.bids.clone(),
            hands,
            count,
            holds,
            loser: loser.clone(),
            gainer,
            out,
        });
        if self.alive_count() <= 1 {
            self.phase = Phase::Over;
            self.winner = self.order.iter().find(|p| self.seats[*p].alive()).cloned();
            self.bids.clear();
            return;
        }
        let opener = self.index(loser.as_deref().unwrap_or(caller)).unwrap_or(0);
        self.new_round(opener);
    }
}

// --------------------------------------------------------------- actions

#[derive(Clone, Debug, Deserialize)]
#[serde(tag = "type", rename_all = "lowercase")]
pub enum Action {
    /// Roll your cup for this round.
    Roll,
    Bid { q: u32, face: u8 },
    Liar,
    Spot,
    /// House rule, before the first round of a game only.
    Rule { spot_on: bool },
    Rematch,
}

pub struct LiarsDice;

impl Game for LiarsDice {
    type State = State;
    type Action = Action;
    type Public = Public;
    type Private = Private;

    fn setup(players: &[Player], seed: u64) -> State {
        let mut rng = Rng::new(seed);
        let order: Vec<String> = players.iter().map(|p| p.pid.clone()).collect();
        let seats = order.iter().map(|p| (p.clone(), Seat::fresh())).collect();
        let turn = if order.is_empty() { 0 } else { rng.below(order.len()) };
        State {
            phase: Phase::Roll,
            order,
            seats,
            turn,
            round: 1,
            bids: vec![],
            reveal: None,
            seq: 0,
            winner: None,
            spot_on: true,
            game: 1,
            rng,
        }
    }

    fn action(state: &mut State, pid: &str, a: Action) {
        let Some(seat) = state.seats.get(pid) else { return };
        let alive = seat.alive();
        match (state.phase, a) {
            (Phase::Roll, Action::Roll) => {
                if !alive || seat.rolled {
                    return;
                }
                let n = seat.dice.len();
                let dice: Vec<u8> = (0..n).map(|_| state.rng.d6()).collect();
                let s = state.seats.get_mut(pid).unwrap();
                s.dice = dice;
                s.rolled = true;
                if state.seats.values().all(|s| !s.alive() || s.rolled) {
                    state.phase = Phase::Bid;
                }
            }
            (Phase::Roll, Action::Rule { spot_on }) => {
                if state.round == 1 && state.reveal.is_none() {
                    state.spot_on = spot_on;
                }
            }
            (Phase::Bid, Action::Bid { q, face }) => {
                let bid = Bid { q, face };
                if !state.is_turn(pid) || !is_raise(state.current(), bid, state.total()) {
                    return;
                }
                state.bids.push(Placed { pid: pid.to_string(), bid });
                state.turn = state.alive_from(state.turn + 1);
            }
            (Phase::Bid, Action::Liar) => {
                if state.is_turn(pid) && !state.bids.is_empty() {
                    state.resolve(pid, Call::Liar);
                }
            }
            (Phase::Bid, Action::Spot) => {
                if state.spot_on && state.is_turn(pid) && !state.bids.is_empty() {
                    state.resolve(pid, Call::Spot);
                }
            }
            (Phase::Over, Action::Rematch) => {
                for s in state.seats.values_mut() {
                    s.dice = vec![1; START_DICE];
                    s.rolled = false;
                }
                // The winner opens the rematch.
                let opener = state.winner.as_deref().and_then(|w| state.index(w)).unwrap_or(0);
                state.phase = Phase::Roll;
                state.round = 1;
                state.bids.clear();
                state.reveal = None;
                state.winner = None;
                state.game += 1;
                state.turn = opener;
            }
            _ => {}
        }
    }

    const BOTS: bool = true;

    /// Rolls straight away, then bids on probabilities: its own dice are
    /// known, every other die matches a face with chance 1/3 (1/6 for ones).
    fn bot(state: &mut State, pid: &str) -> Option<Action> {
        let seat = state.seats.get(pid)?;
        if !seat.alive() {
            return None;
        }
        match state.phase {
            Phase::Roll => (!seat.rolled).then_some(Action::Roll),
            Phase::Bid if state.is_turn(pid) => Some(bot_bid(state, pid)),
            _ => None,
        }
    }

    fn public_view(state: &State) -> Public {
        let seats = state
            .order
            .iter()
            .map(|p| {
                let s = &state.seats[p];
                (p.clone(), PubSeat { dice: s.dice.len() as u32, rolled: s.rolled, out: !s.alive() })
            })
            .collect();
        let waiting = if state.phase == Phase::Roll {
            state.order.iter().filter(|p| state.seats[*p].alive() && !state.seats[*p].rolled).cloned().collect()
        } else {
            vec![]
        };
        Public {
            phase: state.phase,
            order: state.order.clone(),
            seats,
            turn: state.order.get(state.turn).cloned().unwrap_or_default(),
            round: state.round,
            bid: state.bids.last().cloned(),
            bids: state.bids.clone(),
            total: state.total(),
            wild: true,
            spot_on: state.spot_on,
            reveal: state.reveal.clone(),
            seq: state.seq,
            winner: state.winner.clone(),
            waiting,
            game: state.game,
            start_dice: START_DICE as u32,
        }
    }

    fn private_view(state: &State, pid: &str) -> Private {
        let public = Self::public_view(state);
        let Some(seat) = state.seats.get(pid) else {
            return Private { public, spectator: true, mine: None };
        };
        let alive = seat.alive();
        let my_turn = state.phase == Phase::Bid && state.is_turn(pid) && alive;
        let total = state.total();
        let legal: Vec<Option<u32>> = (1..=6)
            .map(|f| if my_turn { min_raise(state.current(), f, total) } else { None })
            .collect();
        let has_bid = !state.bids.is_empty();
        let show = alive && seat.rolled;
        Private {
            public,
            spectator: false,
            mine: Some(Mine {
                me: pid.to_string(),
                dice: if show { seat.dice.clone() } else { vec![] },
                rolled: seat.rolled,
                alive,
                can_roll: state.phase == Phase::Roll && alive && !seat.rolled,
                my_turn,
                can_bid: my_turn && legal.iter().any(|x| x.is_some()),
                can_liar: my_turn && has_bid,
                can_spot: my_turn && has_bid && state.spot_on,
                can_rule: state.phase == Phase::Roll && state.round == 1 && state.reveal.is_none(),
                legal,
                max_q: total,
                buzz: seat.buzz,
            }),
        }
    }
}

// ------------------------------------------------------------------ bots

fn binom_pmf(n: u32, p: f64, k: u32) -> f64 {
    if k > n {
        return 0.0;
    }
    let mut c = 1.0;
    for i in 0..k {
        c = c * (n - i) as f64 / (i + 1) as f64;
    }
    c * p.powi(k as i32) * (1.0 - p).powi((n - k) as i32)
}

/// P(X ≥ k) for X ~ Binomial(n, p).
pub fn at_least(n: u32, p: f64, k: i64) -> f64 {
    if k <= 0 {
        return 1.0;
    }
    (k as u32..=n).map(|i| binom_pmf(n, p, i)).sum()
}

/// P(X = k) for X ~ Binomial(n, p).
fn exactly(n: u32, p: f64, k: i64) -> f64 {
    if k < 0 { 0.0 } else { binom_pmf(n, p, k as u32) }
}

const fn face_p(face: u8) -> f64 {
    if face == 1 { 1.0 / 6.0 } else { 1.0 / 3.0 }
}

/// The bot's turn: a raise, Liar! or Spot on. Uses only its own dice and
/// the number of dice under the other cups.
fn bot_bid(state: &mut State, pid: &str) -> Action {
    let mine = state.seats[pid].dice.clone();
    let total = state.total();
    let unknown = total - mine.len() as u32;
    // Bids carry a hint: assume each other player who bid a face this round
    // holds one of it.
    let hint = |face: u8| {
        let mut who: Vec<&str> = state.bids.iter().filter(|x| x.pid != pid && x.bid.face == face).map(|x| x.pid.as_str()).collect();
        who.dedup();
        (who.len() as u32).min(unknown)
    };
    let hints: Vec<u32> = (1..=6).map(hint).collect();
    let prob = |b: Bid| {
        let h = hints[b.face as usize - 1];
        at_least(unknown - h, face_p(b.face), b.q as i64 - matches(&mine, b.face) as i64 - h as i64)
    };
    let prev = state.current();

    // Every face at its smallest raise, and one more.
    let mut cands: Vec<(Bid, f64)> = vec![];
    for face in 1..=6u8 {
        if let Some(q) = min_raise(prev, face, total) {
            for q in q..=(q + 1).min(total) {
                let b = Bid { q, face };
                cands.push((b, prob(b)));
            }
        }
    }

    let Some(p) = prev else {
        // Opening: the face it holds most of (a bluff now and then), as many
        // as is still likely.
        let bluff = state.rng.chance(0.15);
        let jitter: Vec<f64> = (0..6).map(|_| state.rng.f64() * 0.5).collect();
        let face = if bluff {
            2 + state.rng.below(5) as u8
        } else {
            (2..=6u8)
                .max_by(|&a, &b| {
                    let ka = matches(&mine, a) as f64 + jitter[a as usize - 1];
                    let kb = matches(&mine, b) as f64 + jitter[b as usize - 1];
                    ka.total_cmp(&kb)
                })
                .unwrap()
        };
        let want = if bluff { 0.45 } else { 0.6 };
        let q = (1..=total).rev().find(|&q| prob(Bid { q, face }) >= want).unwrap_or(1);
        return Action::Bid { q, face };
    };

    let p_true = prob(p);
    if state.spot_on {
        let h = hints[p.face as usize - 1];
        let k = p.q as i64 - matches(&mine, p.face) as i64 - h as i64;
        let exact = exactly(unknown - h, face_p(p.face), k);
        if exact > 0.45 && exact > 1.0 - p_true && state.rng.chance(0.6) {
            return Action::Spot;
        }
    }
    let best = cands
        .iter()
        .copied()
        .max_by(|a, b| a.1.total_cmp(&b.1).then(b.0.q.cmp(&a.0.q)));
    let Some((best_bid, best_p)) = best else { return Action::Liar };
    // Call when the challenge is more likely to win than our best raise is
    // to be true, give or take a little nerve.
    let nerve = (state.rng.f64() - 0.5) * 0.2;
    if p_true < 0.5 && 1.0 - p_true > best_p + nerve {
        return Action::Liar;
    }
    if state.rng.chance(0.12) {
        let bluffs: Vec<Bid> = cands.iter().filter(|c| c.1 >= 0.2).map(|c| c.0).collect();
        if let Some(&b) = state.rng.pick(&bluffs) {
            return Action::Bid { q: b.q, face: b.face };
        }
    }
    Action::Bid { q: best_bid.q, face: best_bid.face }
}

// ------------------------------------------------------------------ views

#[derive(Clone, Debug, Serialize)]
pub struct PubSeat {
    /// How many dice are under the cup (never their faces).
    pub dice: u32,
    pub rolled: bool,
    pub out: bool,
}

#[derive(Clone, Debug, Serialize)]
pub struct Public {
    pub phase: Phase,
    pub order: Vec<String>,
    pub seats: BTreeMap<String, PubSeat>,
    pub turn: String,
    pub round: u32,
    pub bid: Option<Placed>,
    pub bids: Vec<Placed>,
    pub total: u32,
    pub wild: bool,
    pub spot_on: bool,
    pub reveal: Option<Reveal>,
    pub seq: u32,
    pub winner: Option<String>,
    /// In the roll phase: who still has to roll.
    pub waiting: Vec<String>,
    pub game: u32,
    pub start_dice: u32,
}

#[derive(Clone, Debug, Serialize)]
pub struct Mine {
    pub me: String,
    /// Your dice this round (empty until you rolled).
    pub dice: Vec<u8>,
    pub rolled: bool,
    pub alive: bool,
    pub can_roll: bool,
    pub my_turn: bool,
    pub can_bid: bool,
    pub can_liar: bool,
    pub can_spot: bool,
    pub can_rule: bool,
    /// The smallest legal quantity for faces 1..=6, or null.
    pub legal: Vec<Option<u32>>,
    pub max_q: u32,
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

export_game!(LiarsDice);

#[cfg(test)]
mod tests;
