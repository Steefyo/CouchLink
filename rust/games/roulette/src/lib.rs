//! Roulette. One European single-zero wheel on the main screen, a betting mat on
//! every phone. Everyone bets at the same time; the ball goes in once every
//! seated player with chips has tapped Ready or passed.
//!
//! Rules:
//! - Numbers 0–36. Red: 1 3 5 7 9 12 14 16 18 19 21 23 25 27 30 32 34 36.
//! - Inside bets: straight up 35:1, split 17:1, street 11:1 (also the trios
//!   0-1-2 and 0-2-3), corner 8:1 (also the first four 0-1-2-3), six line 5:1.
//! - Outside bets: dozens and columns 2:1; red/black, odd/even, 1–18/19–36 1:1.
//! - Zero loses every outside bet, except "la partage": even-money bets get
//!   half their stake back (rounded down).
//! - Chips start at 1000. Chips on the felt leave your stack when placed; a
//!   winning bet returns its stake plus the payout. Out of chips with nothing
//!   on the felt: rebuy for another 1000.
//!
//! A round: everyone places chips and taps Ready (or passes). When every
//! seated player who is not broke has, the wheel spins, bets pay out and the
//! next round opens straight away. The main screen hands away players to bots, so the
//! table never waits forever.

use std::collections::BTreeMap;

use couchlink_core::{export_game, Game, Player, Rng};
use serde::{Deserialize, Serialize};

pub const START_CHIPS: u32 = 1000;
/// Pockets clockwise from the zero.
pub const WHEEL: [u8; 37] = [
    0, 32, 15, 19, 4, 21, 2, 25, 17, 34, 6, 27, 13, 36, 11, 30, 8, 23, 10, 5, 24, 16, 33, 1, 20, 14, 31, 9, 22, 18, 29,
    7, 28, 12, 35, 3, 26,
];
pub const REDS: [u8; 18] = [1, 3, 5, 7, 9, 12, 14, 16, 18, 19, 21, 23, 25, 27, 30, 32, 34, 36];
/// Recent numbers kept for the main screen.
pub const HISTORY: usize = 24;
/// Most separate chip placements one player can have on the felt at once.
pub const MAX_PLACEMENTS: usize = 200;
/// Chip denominations the phones and bots use (the rules accept any amount).
pub const CHIPS: [u32; 5] = [5, 25, 100, 500, 1000];

pub fn is_red(n: u8) -> bool {
    REDS.contains(&n)
}

pub fn color_of(n: u8) -> &'static str {
    if n == 0 {
        "green"
    } else if is_red(n) {
        "red"
    } else {
        "black"
    }
}

// ------------------------------------------------------------------ spots

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum Kind {
    Straight,
    Split,
    Street,
    Corner,
    Line,
    Dozen,
    Column,
    Red,
    Black,
    Odd,
    Even,
    Low,
    High,
}

impl Kind {
    /// Winnings per chip staked (the stake comes back on top).
    pub fn payout(self) -> u32 {
        match self {
            Kind::Straight => 35,
            Kind::Split => 17,
            Kind::Street => 11,
            Kind::Corner => 8,
            Kind::Line => 5,
            Kind::Dozen | Kind::Column => 2,
            _ => 1,
        }
    }

    pub fn even_money(self) -> bool {
        self.payout() == 1
    }

    fn name(self) -> &'static str {
        match self {
            Kind::Straight => "straight",
            Kind::Split => "split",
            Kind::Street => "street",
            Kind::Corner => "corner",
            Kind::Line => "line",
            Kind::Dozen => "dozen",
            Kind::Column => "column",
            Kind::Red => "red",
            Kind::Black => "black",
            Kind::Odd => "odd",
            Kind::Even => "even",
            Kind::Low => "low",
            Kind::High => "high",
        }
    }
}

/// A place on the felt: its key ("split:1-2", "dozen:3", "red"), its kind
/// and the numbers it covers.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Spot {
    pub key: String,
    pub kind: Kind,
    pub nums: Vec<u8>,
}

impl Spot {
    fn inside(kind: Kind, mut nums: Vec<u8>) -> Spot {
        nums.sort_unstable();
        let key = format!("{}:{}", kind.name(), nums.iter().map(|n| n.to_string()).collect::<Vec<_>>().join("-"));
        Spot { key, kind, nums }
    }

    fn outside(kind: Kind, which: Option<u8>, nums: Vec<u8>) -> Spot {
        let key = match which {
            Some(w) => format!("{}:{w}", kind.name()),
            None => kind.name().to_string(),
        };
        Spot { key, kind, nums }
    }

    pub fn covers(&self, n: u8) -> bool {
        self.nums.contains(&n)
    }

    /// What a bet of `amount` here returns when `n` comes up: stake plus
    /// winnings, half the stake on an even-money bet when zero hits, or 0.
    pub fn returns(&self, n: u8, amount: u32) -> u32 {
        if self.covers(n) {
            amount + amount * self.kind.payout()
        } else if n == 0 && self.kind.even_money() {
            amount / 2
        } else {
            0
        }
    }
}

/// Every legal spot on a European table (157 of them).
pub fn all_spots() -> &'static [Spot] {
    static SPOTS: std::sync::OnceLock<Vec<Spot>> = std::sync::OnceLock::new();
    SPOTS.get_or_init(build_spots)
}

fn build_spots() -> Vec<Spot> {
    let mut v = Vec::new();
    for n in 0..=36u8 {
        v.push(Spot::inside(Kind::Straight, vec![n]));
    }
    for z in 1..=3u8 {
        v.push(Spot::inside(Kind::Split, vec![0, z]));
    }
    for n in 1..=36u8 {
        if (n - 1) % 3 < 2 {
            v.push(Spot::inside(Kind::Split, vec![n, n + 1]));
        }
        if n <= 33 {
            v.push(Spot::inside(Kind::Split, vec![n, n + 3]));
        }
    }
    v.push(Spot::inside(Kind::Street, vec![0, 1, 2]));
    v.push(Spot::inside(Kind::Street, vec![0, 2, 3]));
    for s in 0..12u8 {
        let a = 3 * s + 1;
        v.push(Spot::inside(Kind::Street, vec![a, a + 1, a + 2]));
    }
    v.push(Spot::inside(Kind::Corner, vec![0, 1, 2, 3]));
    for n in 1..=32u8 {
        if (n - 1) % 3 < 2 {
            v.push(Spot::inside(Kind::Corner, vec![n, n + 1, n + 3, n + 4]));
        }
    }
    for s in 0..11u8 {
        let a = 3 * s + 1;
        v.push(Spot::inside(Kind::Line, (a..a + 6).collect()));
    }
    for d in 1..=3u8 {
        v.push(Spot::outside(Kind::Dozen, Some(d), (12 * (d - 1) + 1..=12 * d).collect()));
    }
    for c in 1..=3u8 {
        v.push(Spot::outside(Kind::Column, Some(c), (0..12).map(|k| 3 * k + c).collect()));
    }
    v.push(Spot::outside(Kind::Red, None, REDS.to_vec()));
    v.push(Spot::outside(Kind::Black, None, (1..=36).filter(|&n| !is_red(n)).collect()));
    v.push(Spot::outside(Kind::Odd, None, (1..=36).filter(|n| n % 2 == 1).collect()));
    v.push(Spot::outside(Kind::Even, None, (1..=36).filter(|n| n % 2 == 0).collect()));
    v.push(Spot::outside(Kind::Low, None, (1..=18).collect()));
    v.push(Spot::outside(Kind::High, None, (19..=36).collect()));
    v
}

/// Looks a spot up by its key; `None` for anything that is not a legal bet.
pub fn spot(key: &str) -> Option<&'static Spot> {
    all_spots().iter().find(|s| s.key == key)
}

// ------------------------------------------------------------------ state

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct Bet {
    pub spot: String,
    pub amount: u32,
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum Status {
    Betting,
    Ready,
    Passed,
}

/// One player's spin: what they had on the felt and what came back.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct SeatResult {
    pub staked: u32,
    pub returned: u32,
    pub net: i64,
    /// At least one bet won outright (not just la partage).
    pub won: bool,
    /// The biggest single win: its spot and what it returned.
    pub best: Option<Bet>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Seat {
    /// Chips in front of the player, not counting what is on the felt.
    pub chips: u32,
    /// Placements in the order they were made (for undo).
    pub bets: Vec<Bet>,
    pub status: Status,
    /// The last round's bets, for "repeat".
    pub prev: Vec<Bet>,
    pub rebuys: u32,
    /// Net result over the whole session.
    pub net: i64,
    pub best: u32,
    pub result: Option<SeatResult>,
    /// Bumped on every winning spin so the phone knows to vibrate.
    pub buzz: u32,
}

impl Seat {
    fn fresh() -> Self {
        Seat {
            chips: START_CHIPS,
            bets: vec![],
            status: Status::Betting,
            prev: vec![],
            rebuys: 0,
            net: 0,
            best: START_CHIPS,
            result: None,
            buzz: 0,
        }
    }

    pub fn on_table(&self) -> u32 {
        self.bets.iter().map(|b| b.amount).sum()
    }

    /// Out of chips with nothing on the felt: sits out until a rebuy.
    pub fn broke(&self) -> bool {
        self.chips == 0 && self.bets.is_empty()
    }

    fn refund(&mut self) {
        self.chips += self.on_table();
        self.bets.clear();
    }
}

/// Placements merged per spot, in the order each spot was first used.
pub fn stacked(bets: &[Bet]) -> Vec<Bet> {
    let mut out: Vec<Bet> = Vec::new();
    for b in bets {
        match out.iter_mut().find(|x| x.spot == b.spot) {
            Some(x) => x.amount += b.amount,
            None => out.push(b.clone()),
        }
    }
    out
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct PaidBet {
    pub pid: String,
    pub spot: String,
    pub amount: u32,
    /// Stake plus winnings, half the stake on la partage, or 0.
    pub returned: u32,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Spin {
    /// Counts spins from 1; a new one means "animate".
    pub seq: u32,
    pub number: u8,
    pub bets: Vec<PaidBet>,
    pub results: BTreeMap<String, SeatResult>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct State {
    pub order: Vec<String>,
    pub seats: BTreeMap<String, Seat>,
    /// The round now open for bets, from 1.
    pub round: u32,
    /// Recent numbers, oldest first.
    pub history: Vec<u8>,
    pub last: Option<Spin>,
    pub rng: Rng,
}

impl State {
    fn eligible(&self) -> impl Iterator<Item = &String> {
        self.order.iter().filter(|p| !self.seats[*p].broke())
    }

    pub fn waiting(&self) -> Vec<String> {
        if self.eligible().next().is_none() {
            // Everyone is broke: the table waits for rebuys.
            return self.order.clone();
        }
        self.eligible().filter(|p| self.seats[*p].status == Status::Betting).cloned().collect()
    }

    fn try_spin(&mut self) {
        if self.eligible().next().is_none() || self.eligible().any(|p| self.seats[p].status == Status::Betting) {
            return;
        }
        let number = self.rng.below(37) as u8;
        self.resolve(number);
    }

    /// Pays every bet on the felt for `number` and opens the next round.
    pub fn resolve(&mut self, number: u8) {
        let spots = all_spots();
        let mut paid = Vec::new();
        let mut results = BTreeMap::new();
        for pid in &self.order {
            let seat = self.seats.get_mut(pid).unwrap();
            let bets = stacked(&seat.bets);
            if !bets.is_empty() {
                let (mut staked, mut returned, mut won, mut best) = (0u32, 0u32, false, None::<Bet>);
                for b in &bets {
                    let sp = spots.iter().find(|s| s.key == b.spot).expect("bets are validated");
                    let r = sp.returns(number, b.amount);
                    staked += b.amount;
                    returned += r;
                    if sp.covers(number) {
                        won = true;
                        if best.as_ref().map_or(true, |x| r > x.amount) {
                            best = Some(Bet { spot: b.spot.clone(), amount: r });
                        }
                    }
                    paid.push(PaidBet { pid: pid.clone(), spot: b.spot.clone(), amount: b.amount, returned: r });
                }
                let net = returned as i64 - staked as i64;
                seat.chips += returned;
                seat.net += net;
                seat.best = seat.best.max(seat.chips);
                if won {
                    seat.buzz += 1;
                }
                let r = SeatResult { staked, returned, net, won, best };
                results.insert(pid.clone(), r.clone());
                seat.result = Some(r);
                seat.prev = bets;
            } else {
                seat.result = None;
            }
            seat.bets.clear();
            seat.status = Status::Betting;
        }
        self.history.push(number);
        if self.history.len() > HISTORY {
            self.history.remove(0);
        }
        self.last = Some(Spin { seq: self.round, number, bets: paid, results });
        self.round += 1;
    }
}

#[derive(Clone, Debug, Deserialize)]
#[serde(tag = "type", rename_all = "lowercase")]
pub enum Action {
    /// Put `amount` chips on a spot.
    Bet { spot: String, amount: u32 },
    /// Take back the last placement.
    Undo,
    /// Take every chip back off the felt.
    Clear,
    /// Place the last round's bets again.
    Repeat,
    /// Done betting for this spin.
    Ready,
    /// Sit this spin out (any chips on the felt come back).
    Pass,
    /// Change your mind before the wheel spins.
    Unready,
    /// Broke: take another 1000 chips.
    Rebuy,
}

pub struct Roulette;

impl Game for Roulette {
    type State = State;
    type Action = Action;
    type Public = Public;
    type Private = Private;

    fn setup(players: &[Player], seed: u64) -> State {
        let order: Vec<String> = players.iter().map(|p| p.pid.clone()).collect();
        let seats = order.iter().map(|p| (p.clone(), Seat::fresh())).collect();
        State { order, seats, round: 1, history: vec![], last: None, rng: Rng::new(seed) }
    }

    fn action(state: &mut State, pid: &str, a: Action) {
        let Some(seat) = state.seats.get_mut(pid) else { return };
        let betting = seat.status == Status::Betting;
        match a {
            Action::Bet { spot: key, amount } => {
                if betting && amount > 0 && amount <= seat.chips && seat.bets.len() < MAX_PLACEMENTS && spot(&key).is_some() {
                    seat.chips -= amount;
                    seat.bets.push(Bet { spot: key, amount });
                }
            }
            Action::Undo => {
                if betting {
                    if let Some(b) = seat.bets.pop() {
                        seat.chips += b.amount;
                    }
                }
            }
            Action::Clear => {
                if betting {
                    seat.refund();
                }
            }
            Action::Repeat => {
                let total: u32 = seat.prev.iter().map(|b| b.amount).sum();
                if betting && total > 0 && total <= seat.chips && seat.bets.len() + seat.prev.len() <= MAX_PLACEMENTS {
                    seat.chips -= total;
                    let prev = seat.prev.clone();
                    seat.bets.extend(prev);
                }
            }
            Action::Ready => {
                if betting && !seat.bets.is_empty() {
                    seat.status = Status::Ready;
                    state.try_spin();
                }
            }
            Action::Pass => {
                if betting && !seat.broke() {
                    seat.refund();
                    seat.status = Status::Passed;
                    state.try_spin();
                }
            }
            Action::Unready => {
                if !betting {
                    seat.status = Status::Betting;
                }
            }
            Action::Rebuy => {
                if seat.broke() {
                    seat.chips = START_CHIPS;
                    seat.rebuys += 1;
                    seat.status = Status::Betting;
                }
            }
        }
    }

    const BOTS: bool = true;

    /// Rebuys when broke. Otherwise it stakes about a tenth of its chips a
    /// round over one to four bets (mostly colours, odd/even, halves, dozens
    /// and columns, now and then a straight up, split or corner), then taps
    /// Ready. Once in a while it sits a spin out.
    fn bot(state: &mut State, pid: &str) -> Option<Action> {
        let seat = state.seats.get(pid)?;
        if seat.broke() {
            return Some(Action::Rebuy);
        }
        if seat.status != Status::Betting {
            return None;
        }
        let placed = seat.bets.len();
        let on_table = seat.on_table();
        let chips = seat.chips;
        let budget = (((chips + on_table) / 10) / 5 * 5).max(5);
        let room = budget.saturating_sub(on_table).min(chips);
        let rng = &mut state.rng;
        if placed == 0 && rng.chance(0.06) {
            return Some(Action::Pass);
        }
        if placed > 0 && (placed >= 4 || room < 5 || rng.chance(0.3 * placed as f64)) {
            return Some(Action::Ready);
        }
        if room < 5 {
            // Down to its last few chips: all of them on a colour.
            let key = if rng.chance(0.5) { "red" } else { "black" };
            return Some(Action::Bet { spot: key.into(), amount: chips });
        }
        let r = rng.f64();
        let (kinds, inside): (&[Kind], bool) = if r < 0.32 {
            (&[Kind::Red, Kind::Black], false)
        } else if r < 0.44 {
            (&[Kind::Odd, Kind::Even], false)
        } else if r < 0.54 {
            (&[Kind::Low, Kind::High], false)
        } else if r < 0.72 {
            (&[Kind::Dozen, Kind::Column], false)
        } else if r < 0.86 {
            (&[Kind::Straight], true)
        } else if r < 0.93 {
            (&[Kind::Split], true)
        } else if r < 0.97 {
            (&[Kind::Corner], true)
        } else {
            (&[Kind::Street, Kind::Line], true)
        };
        let kind = kinds[rng.below(kinds.len())];
        let keys: Vec<&String> = all_spots().iter().filter(|s| s.kind == kind).map(|s| &s.key).collect();
        let key = keys[rng.below(keys.len())].clone();
        // Outside: one of the two biggest chips that fit; inside: the smallest.
        let fits: Vec<u32> = CHIPS.iter().copied().filter(|&c| c <= room).collect();
        let amount = if inside { fits[0] } else { fits[fits.len() - 1 - rng.below(2.min(fits.len()))] };
        Some(Action::Bet { spot: key, amount })
    }

    fn public_view(state: &State) -> Public {
        let seats = state
            .order
            .iter()
            .map(|p| {
                let s = &state.seats[p];
                (
                    p.clone(),
                    PubSeat {
                        chips: s.chips,
                        on_table: s.on_table(),
                        bets: stacked(&s.bets),
                        status: s.status,
                        broke: s.broke(),
                        rebuys: s.rebuys,
                        net: s.net,
                        result: s.result.clone(),
                    },
                )
            })
            .collect();
        Public {
            order: state.order.clone(),
            round: state.round,
            seats,
            waiting: state.waiting(),
            history: state.history.clone(),
            last: state.last.as_ref().map(|l| SpinView {
                seq: l.seq,
                number: l.number,
                color: color_of(l.number),
                bets: l.bets.clone(),
                results: l.results.clone(),
            }),
            start_chips: START_CHIPS,
            la_partage: true,
        }
    }

    fn private_view(state: &State, pid: &str) -> Private {
        let public = Self::public_view(state);
        let Some(s) = state.seats.get(pid) else {
            return Private { public, spectator: true, mine: None };
        };
        let betting = s.status == Status::Betting;
        let prev_total: u32 = s.prev.iter().map(|b| b.amount).sum();
        Private {
            public,
            spectator: false,
            mine: Some(Mine {
                me: pid.into(),
                chips: s.chips,
                on_table: s.on_table(),
                bets: stacked(&s.bets),
                status: s.status,
                prev_total,
                result: s.result.clone(),
                buzz: s.buzz,
                rebuys: s.rebuys,
                net: s.net,
                best: s.best,
                can_bet: betting && s.chips > 0 && s.bets.len() < MAX_PLACEMENTS,
                can_undo: betting && !s.bets.is_empty(),
                can_repeat: betting && prev_total > 0 && prev_total <= s.chips,
                can_ready: betting && !s.bets.is_empty(),
                can_pass: betting && !s.broke(),
                can_unready: !betting,
                can_rebuy: s.broke(),
            }),
        }
    }
}

// ------------------------------------------------------------------ views

#[derive(Clone, Debug, Serialize)]
pub struct PubSeat {
    pub chips: u32,
    pub on_table: u32,
    /// Chips on the felt, one entry per spot. Bets are public, as at a real table.
    pub bets: Vec<Bet>,
    pub status: Status,
    pub broke: bool,
    pub rebuys: u32,
    pub net: i64,
    /// Their last spin, if they had chips on it.
    pub result: Option<SeatResult>,
}

#[derive(Clone, Debug, Serialize)]
pub struct SpinView {
    pub seq: u32,
    pub number: u8,
    pub color: &'static str,
    pub bets: Vec<PaidBet>,
    pub results: BTreeMap<String, SeatResult>,
}

#[derive(Clone, Debug, Serialize)]
pub struct Public {
    pub order: Vec<String>,
    pub round: u32,
    pub seats: BTreeMap<String, PubSeat>,
    /// Who the wheel waits for (or, if everyone is broke, everyone).
    pub waiting: Vec<String>,
    pub history: Vec<u8>,
    pub last: Option<SpinView>,
    pub start_chips: u32,
    pub la_partage: bool,
}

#[derive(Clone, Debug, Serialize)]
pub struct Mine {
    pub me: String,
    pub chips: u32,
    pub on_table: u32,
    pub bets: Vec<Bet>,
    pub status: Status,
    pub prev_total: u32,
    pub result: Option<SeatResult>,
    pub buzz: u32,
    pub rebuys: u32,
    pub net: i64,
    pub best: u32,
    pub can_bet: bool,
    pub can_undo: bool,
    pub can_repeat: bool,
    pub can_ready: bool,
    pub can_pass: bool,
    pub can_unready: bool,
    pub can_rebuy: bool,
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

export_game!(Roulette);

#[cfg(test)]
mod tests;
