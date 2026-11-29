//! Baccarat (Punto Banco). Everyone bets against the bank: phones are chip
//! racks and betting mats, the main screen is the table with the shoe, the Player and
//! Banker hands, the third-card draws, everyone's bets and a bead road.
//!
//! Rules:
//! - An 8-deck shoe (416 cards). A fresh shoe is shuffled, its first card is
//!   turned and that many cards are burned (a ten or face card burns 10), and
//!   a cut card goes in 14–22 cards from the end. Once the shoe is down to
//!   the cut card it is reshuffled before the next coup, and the bead road
//!   starts over.
//! - Card values: Ace 1, 2–9 face value, tens and faces 0. A hand counts the
//!   last digit of its sum.
//! - Two cards each, Player first. An 8 or 9 on either side is a natural and
//!   both stand. Otherwise the Player draws on 0–5 and stands on 6–7. If the
//!   Player stood, the Banker draws on 0–5; if the Player drew, the Banker
//!   follows the fixed tableau (see [`banker_draws`]).
//! - Bets: Player pays 1:1, Banker 1:1 minus 5% commission (rounded down),
//!   Tie 8:1 and Player/Banker bets push on a tie. Player Pair and Banker
//!   Pair pay 11:1 when that hand's first two cards share a rank.
//! - Chips start at 1000. A player with no chips left can rebuy 1000.
//!
//! A coup is dealt when every seated player who still has chips has
//! confirmed their bets or passed, and at least one bet is in. Time-based
//! steps are not possible inside the rules, so the "no more bets" countdown
//! runs on the phones: when it runs out, a phone with chips down confirms,
//! one without passes, and a confirmed phone may send `deal`, which plays
//! every chip on the table right away.

use std::collections::BTreeMap;

use couchlink_core::{export_game, Game, Player, Rng};
use serde::{Deserialize, Serialize};

pub const DECKS: usize = 8;
pub const SHOE_SIZE: usize = DECKS * 52;
pub const START_CHIPS: u32 = 1000;
/// Chip denominations the phone offers.
pub const CHIPS: [u32; 5] = [5, 25, 100, 500, 1000];
/// The cut card sits this many cards from the end of the shoe (inclusive).
pub const CUT_MIN: usize = 14;
pub const CUT_MAX: usize = 22;

// ------------------------------------------------------------------ cards

/// A card is 0..52: rank `c % 13` (0 = Ace … 12 = King), suit `c / 13`.
pub type Card = u8;

pub fn rank(c: Card) -> u8 {
    c % 13
}

/// Baccarat value: Ace 1, 2–9 face value, 10/J/Q/K 0.
pub fn value(c: Card) -> u8 {
    let r = rank(c);
    if r >= 9 { 0 } else { r + 1 }
}

pub fn total(cards: &[Card]) -> u8 {
    cards.iter().map(|&c| value(c)).sum::<u8>() % 10
}

/// Whether the Banker draws a third card on `banker` (its two-card total),
/// given the value of the Player's third card, or `None` if the Player stood.
pub fn banker_draws(banker: u8, player_third: Option<u8>) -> bool {
    match player_third {
        None => banker <= 5,
        Some(p) => match banker {
            0..=2 => true,
            3 => p != 8,
            4 => (2..=7).contains(&p),
            5 => (4..=7).contains(&p),
            6 => (6..=7).contains(&p),
            _ => false,
        },
    }
}

/// Deals one coup from `next` (which yields the next card off the shoe):
/// Player, Banker, Player, Banker, then the third-card rules.
pub fn play_coup(mut next: impl FnMut() -> Card) -> (Vec<Card>, Vec<Card>) {
    let mut p = vec![];
    let mut b = vec![];
    p.push(next());
    b.push(next());
    p.push(next());
    b.push(next());
    let (pt, bt) = (total(&p), total(&b));
    if pt >= 8 || bt >= 8 {
        return (p, b);
    }
    let mut third = None;
    if pt <= 5 {
        let c = next();
        third = Some(value(c));
        p.push(c);
    }
    if banker_draws(bt, third) {
        b.push(next());
    }
    (p, b)
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum Winner {
    Player,
    Banker,
    Tie,
}

pub fn winner(player: &[Card], banker: &[Card]) -> Winner {
    let (p, b) = (total(player), total(banker));
    if p > b {
        Winner::Player
    } else if b > p {
        Winner::Banker
    } else {
        Winner::Tie
    }
}

pub fn is_pair(cards: &[Card]) -> bool {
    cards.len() >= 2 && rank(cards[0]) == rank(cards[1])
}

// ------------------------------------------------------------------- bets

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum Spot {
    Player,
    Banker,
    Tie,
    Ppair,
    Bpair,
}

/// Chips on each betting spot.
#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize, PartialEq, Eq)]
pub struct Bets {
    pub player: u32,
    pub banker: u32,
    pub tie: u32,
    pub ppair: u32,
    pub bpair: u32,
}

impl Bets {
    pub fn total(&self) -> u32 {
        self.player + self.banker + self.tie + self.ppair + self.bpair
    }

    pub fn get_mut(&mut self, s: Spot) -> &mut u32 {
        match s {
            Spot::Player => &mut self.player,
            Spot::Banker => &mut self.banker,
            Spot::Tie => &mut self.tie,
            Spot::Ppair => &mut self.ppair,
            Spot::Bpair => &mut self.bpair,
        }
    }
}

/// What each spot returns (stake included) for a coup's outcome.
pub fn payout(b: &Bets, w: Winner, player_pair: bool, banker_pair: bool) -> Bets {
    Bets {
        player: match w {
            Winner::Player => b.player * 2,
            Winner::Tie => b.player,
            Winner::Banker => 0,
        },
        banker: match w {
            // 1:1 minus 5% commission, rounded down.
            Winner::Banker => b.banker + b.banker * 19 / 20,
            Winner::Tie => b.banker,
            Winner::Player => 0,
        },
        tie: if w == Winner::Tie { b.tie * 9 } else { 0 },
        ppair: if player_pair { b.ppair * 12 } else { 0 },
        bpair: if banker_pair { b.bpair * 12 } else { 0 },
    }
}

// ------------------------------------------------------------------ state

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct SeatResult {
    pub bets: Bets,
    /// What each spot paid back, stake included.
    pub paid: Bets,
    pub staked: u32,
    pub returned: u32,
    pub net: i64,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct Coup {
    pub no: u32,
    pub player: Vec<Card>,
    pub banker: Vec<Card>,
    pub player_total: u8,
    pub banker_total: u8,
    /// Totals of the first two cards.
    pub player_two: u8,
    pub banker_two: u8,
    pub natural: bool,
    pub winner: Winner,
    pub player_pair: bool,
    pub banker_pair: bool,
    /// This coup opened a freshly shuffled shoe.
    pub new_shoe: bool,
    /// The burn card turned for a new shoe, and how many cards it burned.
    pub burn_card: Option<Card>,
    pub burned: u8,
    /// Every seat that had chips on the table.
    pub seats: BTreeMap<String, SeatResult>,
}

/// One bead on the road: a past coup of this shoe.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct Bead {
    pub w: Winner,
    pub pp: bool,
    pub bp: bool,
    pub natural: bool,
    pub p: u8,
    pub b: u8,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Seat {
    pub chips: u32,
    pub bets: Bets,
    pub confirmed: bool,
    pub passed: bool,
    pub rebuys: u32,
    pub best: u32,
    /// Bumped on every winning coup so the phone knows to vibrate.
    pub buzz: u32,
    pub streak: u32,
}

impl Seat {
    fn fresh() -> Self {
        Seat { chips: START_CHIPS, bets: Bets::default(), confirmed: false, passed: false, rebuys: 0, best: START_CHIPS, buzz: 0, streak: 0 }
    }

    /// Out of chips with nothing on the table: this seat does not hold up the deal.
    pub fn broke(&self) -> bool {
        self.chips == 0 && self.bets.total() == 0
    }

    fn done(&self) -> bool {
        self.confirmed || self.passed || self.broke()
    }

    fn take_back(&mut self) {
        self.chips += self.bets.total();
        self.bets = Bets::default();
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct State {
    pub order: Vec<String>,
    pub seats: BTreeMap<String, Seat>,
    /// Cards still in the shoe; the next card is the last one.
    pub shoe: Vec<Card>,
    /// The shoe is reshuffled once it holds this many cards or fewer.
    pub cut: usize,
    /// Coups dealt so far.
    pub coups: u32,
    pub shoes: u32,
    pub last: Option<Coup>,
    pub road: Vec<Bead>,
    pub rng: Rng,
}

impl State {
    fn next_card(&mut self) -> Card {
        self.shoe.pop().expect("the cut card keeps enough cards for a coup")
    }

    /// Shuffles a fresh shoe, burns, and places the cut card.
    fn new_shoe(&mut self) -> (Card, u8) {
        let mut shoe: Vec<Card> = (0..SHOE_SIZE).map(|i| (i % 52) as Card).collect();
        self.rng.shuffle(&mut shoe);
        self.shoe = shoe;
        self.cut = self.rng.range(CUT_MIN as i64, CUT_MAX as i64) as usize;
        self.shoes += 1;
        self.road.clear();
        let burn = self.next_card();
        let n = if value(burn) == 0 { 10 } else { value(burn) };
        for _ in 0..n {
            self.next_card();
        }
        (burn, n)
    }

    fn try_deal(&mut self) {
        let seats = || self.seats.values();
        if seats().all(|s| s.done()) && seats().any(|s| s.confirmed && s.bets.total() > 0) {
            self.deal();
        }
    }

    /// Plays one coup with every chip on the table and settles all bets.
    fn deal(&mut self) {
        let fresh = self.shoe.len() <= self.cut;
        let (burn_card, burned) = if fresh { let (c, n) = self.new_shoe(); (Some(c), n) } else { (None, 0) };
        let (player, banker) = play_coup(|| self.next_card());
        let w = winner(&player, &banker);
        let (pp, bp) = (is_pair(&player), is_pair(&banker));
        let (pt, bt) = (total(&player), total(&banker));
        let mut results = BTreeMap::new();
        for (pid, s) in self.seats.iter_mut() {
            let bets = s.bets;
            if bets.total() > 0 {
                let paid = payout(&bets, w, pp, bp);
                let (staked, returned) = (bets.total(), paid.total());
                let net = returned as i64 - staked as i64;
                s.chips += returned;
                s.best = s.best.max(s.chips);
                if net > 0 {
                    s.buzz += 1;
                    s.streak += 1;
                } else if net < 0 {
                    s.streak = 0;
                }
                results.insert(pid.clone(), SeatResult { bets, paid, staked, returned, net });
            }
            s.bets = Bets::default();
            s.confirmed = false;
            s.passed = false;
        }
        self.coups += 1;
        let natural = total(&player[..2]) >= 8 || total(&banker[..2]) >= 8;
        self.road.push(Bead { w, pp, bp, natural, p: pt, b: bt });
        self.last = Some(Coup {
            no: self.coups,
            player_two: total(&player[..2]),
            banker_two: total(&banker[..2]),
            player_total: pt,
            banker_total: bt,
            player,
            banker,
            natural,
            winner: w,
            player_pair: pp,
            banker_pair: bp,
            new_shoe: fresh,
            burn_card,
            burned,
            seats: results,
        });
    }
}

#[derive(Clone, Debug, Deserialize)]
#[serde(tag = "type", rename_all = "lowercase")]
pub enum Action {
    /// Put chips on a spot (at most what you have). Bots set `confirm` to
    /// bet and confirm in one step; phones confirm separately.
    Bet {
        spot: Spot,
        amount: u32,
        #[serde(default)]
        confirm: bool,
    },
    /// Take chips back: one spot, or all of them.
    Clear {
        #[serde(default)]
        spot: Option<Spot>,
    },
    /// Lock in your bets.
    Confirm,
    /// Sit this coup out.
    Pass,
    /// "No more bets": a confirmed player whose countdown ran out deals now,
    /// with every chip on the table.
    Deal,
    /// Out of chips: buy back in for 1000.
    Rebuy,
}

pub struct Baccarat;

impl Game for Baccarat {
    type State = State;
    type Action = Action;
    type Public = Public;
    type Private = Private;

    fn setup(players: &[Player], seed: u64) -> State {
        let order: Vec<String> = players.iter().map(|p| p.pid.clone()).collect();
        let seats = order.iter().map(|p| (p.clone(), Seat::fresh())).collect();
        // The shoe is shuffled when the first coup is dealt.
        State { order, seats, shoe: vec![], cut: 0, coups: 0, shoes: 0, last: None, road: vec![], rng: Rng::new(seed) }
    }

    fn action(state: &mut State, pid: &str, a: Action) {
        let Some(seat) = state.seats.get_mut(pid) else { return };
        match a {
            Action::Bet { spot, amount, confirm } => {
                if seat.confirmed || amount == 0 || seat.chips == 0 {
                    return;
                }
                let n = amount.min(seat.chips);
                seat.chips -= n;
                *seat.bets.get_mut(spot) += n;
                seat.passed = false;
                if confirm {
                    seat.confirmed = true;
                    state.try_deal();
                }
            }
            Action::Clear { spot } => {
                if seat.confirmed {
                    return;
                }
                match spot {
                    Some(sp) => {
                        let b = seat.bets.get_mut(sp);
                        let n = *b;
                        *b = 0;
                        seat.chips += n;
                    }
                    None => seat.take_back(),
                }
            }
            Action::Confirm => {
                if !seat.confirmed && seat.bets.total() > 0 {
                    seat.confirmed = true;
                    seat.passed = false;
                    state.try_deal();
                }
            }
            Action::Pass => {
                if !seat.confirmed && !seat.passed {
                    seat.take_back();
                    seat.passed = true;
                    state.try_deal();
                }
            }
            Action::Deal => {
                if seat.confirmed && seat.bets.total() > 0 {
                    state.deal();
                }
            }
            Action::Rebuy => {
                if seat.broke() && !seat.confirmed {
                    seat.chips = START_CHIPS;
                    seat.rebuys += 1;
                    seat.passed = false;
                    // A rebuy is not a bet: it never completes the table.
                }
            }
        }
    }

    const BOTS: bool = true;

    /// Rebuys when broke; otherwise bets about 3–8% of its chips (in fives)
    /// on the Banker or the Player, now and then a small Tie, and confirms
    /// in the same step. Idle once its bet is in.
    fn bot(state: &mut State, pid: &str) -> Option<Action> {
        let s = state.seats.get(pid)?;
        if s.broke() {
            return Some(Action::Rebuy);
        }
        if s.confirmed || s.passed {
            return None;
        }
        if s.bets.total() > 0 {
            return Some(Action::Confirm);
        }
        let chips = s.chips;
        let rng = &mut state.rng;
        let roll = rng.below(100);
        let (spot, pct) = if roll < 8 {
            (Spot::Tie, 1 + rng.below(2) as u32)
        } else if roll < 55 {
            (Spot::Banker, 3 + rng.below(6) as u32)
        } else {
            (Spot::Player, 3 + rng.below(6) as u32)
        };
        let amount = (chips * pct / 100 / 5 * 5).max(5).min(chips);
        Some(Action::Bet { spot, amount, confirm: true })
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
                        bets: s.bets,
                        on_table: s.bets.total(),
                        confirmed: s.confirmed,
                        passed: s.passed,
                        broke: s.broke(),
                        rebuys: s.rebuys,
                        best: s.best,
                        streak: s.streak,
                    },
                )
            })
            .collect();
        let waiting = state.order.iter().filter(|p| !state.seats[*p].done()).cloned().collect();
        let counts = |w: Winner| state.road.iter().filter(|b| b.w == w).count() as u32;
        Public {
            order: state.order.clone(),
            seats,
            waiting,
            any_confirmed: state.seats.values().any(|s| s.confirmed),
            round: state.coups + 1,
            coups: state.coups,
            shoes: state.shoes,
            shoe_left: state.shoe.len() as u32,
            shoe_size: SHOE_SIZE as u32,
            cut: state.cut as u32,
            // The next coup comes from a fresh shoe (also before the first).
            reshuffle_next: state.shoe.len() <= state.cut,
            last: state.last.clone(),
            road: state.road.clone(),
            tally: Tally { player: counts(Winner::Player), banker: counts(Winner::Banker), tie: counts(Winner::Tie) },
            chips: CHIPS.to_vec(),
            start_chips: START_CHIPS,
        }
    }

    fn private_view(state: &State, pid: &str) -> Private {
        let public = Self::public_view(state);
        let Some(s) = state.seats.get(pid) else {
            return Private { public, spectator: true, mine: None };
        };
        let open = !s.confirmed;
        Private {
            public,
            spectator: false,
            mine: Some(Mine {
                me: pid.into(),
                my_chips: s.chips,
                my_bets: s.bets,
                my_on_table: s.bets.total(),
                confirmed: s.confirmed,
                passed: s.passed,
                broke: s.broke(),
                my_buzz: s.buzz,
                my_best: s.best,
                my_rebuys: s.rebuys,
                my_last: state.last.as_ref().and_then(|c| c.seats.get(pid).cloned()),
                can_bet: open && s.chips > 0,
                can_clear: open && s.bets.total() > 0,
                can_confirm: open && s.bets.total() > 0,
                can_pass: open && !s.passed && !s.broke(),
                can_deal: s.confirmed && s.bets.total() > 0,
                can_rebuy: open && s.broke(),
            }),
        }
    }
}

// ------------------------------------------------------------------ views

#[derive(Clone, Debug, Serialize)]
pub struct PubSeat {
    pub chips: u32,
    pub bets: Bets,
    pub on_table: u32,
    pub confirmed: bool,
    pub passed: bool,
    pub broke: bool,
    pub rebuys: u32,
    pub best: u32,
    pub streak: u32,
}

#[derive(Clone, Debug, Serialize)]
pub struct Tally {
    pub player: u32,
    pub banker: u32,
    pub tie: u32,
}

#[derive(Clone, Debug, Serialize)]
pub struct Public {
    pub order: Vec<String>,
    pub seats: BTreeMap<String, PubSeat>,
    /// Seats the table waits for (not confirmed, not passed, not broke).
    pub waiting: Vec<String>,
    /// Someone has confirmed a bet: the phones' countdown runs.
    pub any_confirmed: bool,
    /// The coup being bet on now.
    pub round: u32,
    pub coups: u32,
    pub shoes: u32,
    pub shoe_left: u32,
    pub shoe_size: u32,
    pub cut: u32,
    pub reshuffle_next: bool,
    /// The coup just dealt, with every card, total and payout.
    pub last: Option<Coup>,
    /// Bead road of this shoe, oldest first.
    pub road: Vec<Bead>,
    pub tally: Tally,
    pub chips: Vec<u32>,
    pub start_chips: u32,
}

#[derive(Clone, Debug, Serialize)]
pub struct Mine {
    pub me: String,
    pub my_chips: u32,
    pub my_bets: Bets,
    pub my_on_table: u32,
    pub confirmed: bool,
    pub passed: bool,
    pub broke: bool,
    pub my_buzz: u32,
    pub my_best: u32,
    pub my_rebuys: u32,
    /// Your bets and payout in the last coup, if you played it.
    pub my_last: Option<SeatResult>,
    pub can_bet: bool,
    pub can_clear: bool,
    pub can_confirm: bool,
    pub can_pass: bool,
    pub can_deal: bool,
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

export_game!(Baccarat);

#[cfg(test)]
mod tests;
