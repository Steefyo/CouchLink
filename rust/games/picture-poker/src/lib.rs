//! Picture Poker. Everyone plays their own five-card hand against the dealer
//! on the main screen. Hands live only on their owner's phone until the showdown, when
//! the dealer's hand and every player's hand flip with rank and payout.
//!
//! Rules (from the original single-player game):
//! - A deck holds 30 cards: five each of six pictures, ranked
//!   Star > Crown > Clover > Flower > Mushroom > Cloud.
//! - Dealing costs 1 coin (the bet). Before drawing you may raise the bet to 5.
//! - Pick any cards to swap, then draw. The dealer swaps afterwards: it keeps
//!   any pair or better and swaps the rest; with nothing it keeps only a Star
//!   or a Crown (its highest card) and swaps everything else.
//! - Only matching pictures count: Five of a Kind > Four of a Kind > Full
//!   House > Three of a Kind > Two Pair > One Pair > Junk. Same hand: the
//!   higher picture of the main group wins, then of the second group.
//! - Beat the dealer and win bet × multiplier on top of your bet back
//!   (One Pair ×2, Two Pair ×3, Three ×4, Full House ×6, Four ×8, Five ×16).
//!   A tie returns the bet; a loss keeps it. Coins start at 10, cap at 99.
//! - Out of coins: New Game restarts you at 10 coins.
//!
//! Multiplayer: every seated player with coins taps Deal; when all have, one
//! shoe is shuffled (one 30-card deck per three hands at the table, so a
//! single player plays exactly the original deck) and everyone draws at once.
//! The dealer draws once every player has drawn, then the showdown resolves
//! each player against the dealer.
//!
//! Nobody can hold the table up for good: the main screen hands the seat of a player
//! who leaves, or whose phone is gone for a while, to a bot, and a bot acts in
//! every phase (deals in, starts over when broke, and swaps, raises and draws
//! in a single step), so the next deal and the showdown always come.

use std::collections::BTreeMap;

use couchlink_core::{export_game, Game, Player, Rng};
use serde::{Deserialize, Serialize};

pub const PICS: [&str; 6] = ["Cloud", "Mushroom", "Flower", "Clover", "Crown", "Star"];
pub const HANDS: [&str; 7] =
    ["Junk", "One Pair", "Two Pair", "Three of a Kind", "Full House", "Four of a Kind", "Five of a Kind"];
pub const MULT: [u32; 7] = [0, 2, 3, 4, 6, 8, 16];
pub const START_COINS: u32 = 10;
pub const MAX_COINS: u32 = 99;
pub const MAX_BET: u32 = 5;
const DECK_SIZE: usize = 30;
/// A loss at this bet or more (or one that empties your purse) buzzes the phone.
pub const BIG_LOSS_BET: u32 = 3;

// ------------------------------------------------------------- hand ranks

/// A hand's strength: (rank, main picture, second picture), -1 for none.
/// Tuples compare in that order, which is exactly the original tiebreak.
pub type Score = (u8, i8, i8);

fn counts(hand: &[u8]) -> [u8; 6] {
    let mut c = [0u8; 6];
    for &p in hand {
        c[p as usize] += 1;
    }
    c
}

pub fn score(hand: &[u8]) -> Score {
    let c = counts(hand);
    // Groups of two or more, highest picture first; the bigger group leads.
    let mut groups: Vec<(u8, i8)> = (0..6).rev().filter(|&p| c[p] >= 2).map(|p| (c[p], p as i8)).collect();
    if groups.len() == 2 && groups[1].0 > groups[0].0 {
        groups.swap(0, 1);
    }
    let Some(&(n, hi)) = groups.first() else { return (0, -1, -1) };
    let second = groups.get(1).copied();
    let lo = second.map_or(-1, |g| g.1);
    let rank = match (n, second.map(|g| g.0)) {
        (2, Some(2)) => 2,
        (2, _) => 1,
        (3, Some(2)) => 4,
        (3, _) => 3,
        (4, _) => 5,
        _ => 6,
    };
    (rank, hi, lo)
}

/// Which cards are part of a matching group.
pub fn combo(hand: &[u8]) -> Vec<bool> {
    let c = counts(hand);
    hand.iter().map(|&p| c[p as usize] >= 2).collect()
}

/// The dealer's swaps: keep any matching group; with nothing, keep only its
/// highest card if that is a Crown or a Star.
pub fn dealer_swaps(hand: &[u8]) -> [bool; 5] {
    let c = counts(hand);
    let mut out = [true; 5];
    if c.iter().any(|&n| n >= 2) {
        for i in 0..5 {
            out[i] = c[hand[i] as usize] < 2;
        }
    } else {
        let mut best = 0;
        for i in 1..5 {
            if hand[i] > hand[best] {
                best = i;
            }
        }
        out[best] = hand[best] < 4;
    }
    out
}

/// The bet a bot wants on the hand it was dealt: the most on Full House or
/// better, more on Three of a Kind and Two Pair, a little on a high pair.
pub fn bot_bet(hand: &[u8]) -> u32 {
    match score(hand) {
        (r, _, _) if r >= 4 => MAX_BET,
        (3, _, _) => 4,
        (2, _, _) => 3,
        (1, hi, _) if hi >= 4 => 2,
        _ => 1,
    }
}

// ------------------------------------------------------------------ state

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum Phase {
    /// Before the first hand: players tap Deal.
    Ready,
    /// Cards are out: everyone picks swaps, raises and draws.
    Choose,
    /// Hands are revealed; players tap Deal for the next one.
    Showdown,
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum Outcome {
    Win,
    Push,
    Lose,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct HandResult {
    pub outcome: Outcome,
    /// Coins won (bet × multiplier) or lost (−bet). 0 on a push.
    pub net: i32,
    pub bet: u32,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Seat {
    pub coins: u32,
    pub bet: u32,
    pub hand: Vec<u8>,
    pub marked: [bool; 5],
    pub swapped: [bool; 5],
    /// Dealt into the current hand.
    pub in_hand: bool,
    pub drawn: bool,
    /// Tapped Deal for the next hand.
    pub ready: bool,
    pub streak: u32,
    pub best: u32,
    pub result: Option<HandResult>,
    /// Bumped on a win or a big loss so the phone knows to vibrate.
    pub buzz: u32,
}

impl Seat {
    fn fresh() -> Self {
        Seat {
            coins: START_COINS,
            bet: 0,
            hand: vec![],
            marked: [false; 5],
            swapped: [false; 5],
            in_hand: false,
            drawn: false,
            ready: false,
            streak: 0,
            best: START_COINS,
            result: None,
            buzz: 0,
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct State {
    pub phase: Phase,
    pub order: Vec<String>,
    pub seats: BTreeMap<String, Seat>,
    pub dealer: Vec<u8>,
    pub dealer_swapped: [bool; 5],
    pub deck: Vec<u8>,
    pub hand_no: u32,
    pub rng: Rng,
}

impl State {
    fn deal_card(&mut self) -> u8 {
        self.deck.pop().expect("the shoe always holds enough cards")
    }

    fn try_start(&mut self) {
        let eligible: Vec<&Seat> = self.seats.values().filter(|s| s.coins >= 1).collect();
        if eligible.is_empty() || !eligible.iter().all(|s| s.ready) {
            return;
        }
        let dealt: Vec<String> = self.order.iter().filter(|p| self.seats[*p].ready).cloned().collect();
        // One 30-card deck covers three full hands (10 cards each with swaps).
        let decks = ((dealt.len() + 1) * 10).div_ceil(DECK_SIZE);
        let mut shoe: Vec<u8> = (0..decks * DECK_SIZE).map(|i| ((i % DECK_SIZE) / 5) as u8).collect();
        self.rng.shuffle(&mut shoe);
        self.deck = shoe;
        for s in self.seats.values_mut() {
            s.in_hand = false;
            s.ready = false;
            s.drawn = false;
            s.hand.clear();
            s.marked = [false; 5];
            s.swapped = [false; 5];
            s.result = None;
        }
        self.dealer.clear();
        self.dealer_swapped = [false; 5];
        for p in &dealt {
            let s = self.seats.get_mut(p).unwrap();
            s.coins -= 1;
            s.bet = 1;
            s.in_hand = true;
        }
        // Round-robin, players in seat order then the dealer, like a real deal.
        for _ in 0..5 {
            for p in &dealt {
                let c = self.deal_card();
                self.seats.get_mut(p).unwrap().hand.push(c);
            }
            let c = self.deal_card();
            self.dealer.push(c);
        }
        self.hand_no += 1;
        self.phase = Phase::Choose;
    }

    fn try_showdown(&mut self) {
        if !self.seats.values().filter(|s| s.in_hand).all(|s| s.drawn) {
            return;
        }
        let swaps = dealer_swaps(&self.dealer);
        for i in 0..5 {
            if swaps[i] {
                self.dealer[i] = self.deal_card();
            }
        }
        self.dealer_swapped = swaps;
        let house = score(&self.dealer);
        for s in self.seats.values_mut().filter(|s| s.in_hand) {
            let mine = score(&s.hand);
            let bet = s.bet;
            let (outcome, net) = if mine > house {
                let win = bet * MULT[mine.0 as usize];
                s.coins = (s.coins + bet + win).min(MAX_COINS);
                s.streak += 1;
                (Outcome::Win, win as i32)
            } else if mine < house {
                s.streak = 0;
                (Outcome::Lose, -(bet as i32))
            } else {
                s.coins = (s.coins + bet).min(MAX_COINS);
                (Outcome::Push, 0)
            };
            if outcome == Outcome::Win || (outcome == Outcome::Lose && (bet >= BIG_LOSS_BET || s.coins == 0)) {
                s.buzz += 1;
            }
            s.best = s.best.max(s.coins);
            s.bet = 0;
            s.result = Some(HandResult { outcome, net, bet });
        }
        self.phase = Phase::Showdown;
    }
}

#[derive(Clone, Debug, Deserialize)]
#[serde(tag = "type", rename_all = "lowercase")]
pub enum Action {
    /// Ante 1 coin and ask for the next hand.
    Deal,
    /// Mark or unmark card `i` for swapping.
    Toggle { i: usize },
    /// Add 1 coin to the bet (up to 5).
    Raise,
    /// Swap the marked cards and lock in. Bots send their whole turn at
    /// once: `marks` replaces the marked cards and `raise` adds that many
    /// coins to the bet first (as far as the limits allow). Phones send
    /// neither.
    Draw {
        #[serde(default)]
        marks: Option<[bool; 5]>,
        #[serde(default)]
        raise: u32,
    },
    /// Out of coins: start again with 10 and deal in.
    Newgame,
}

pub struct PicturePoker;

impl Game for PicturePoker {
    type State = State;
    type Action = Action;
    type Public = Public;
    type Private = Private;

    fn setup(players: &[Player], seed: u64) -> State {
        let order: Vec<String> = players.iter().map(|p| p.pid.clone()).collect();
        let seats = order.iter().map(|p| (p.clone(), Seat::fresh())).collect();
        State {
            phase: Phase::Ready,
            order,
            seats,
            dealer: vec![],
            dealer_swapped: [false; 5],
            deck: vec![],
            hand_no: 0,
            rng: Rng::new(seed),
        }
    }

    fn action(state: &mut State, pid: &str, a: Action) {
        let Some(seat) = state.seats.get_mut(pid) else { return };
        let choosing = state.phase == Phase::Choose && seat.in_hand && !seat.drawn;
        let between = state.phase != Phase::Choose;
        match a {
            Action::Deal => {
                if between && seat.coins >= 1 && !seat.ready {
                    seat.ready = true;
                    state.try_start();
                }
            }
            Action::Newgame => {
                if between && seat.coins == 0 {
                    let buzz = seat.buzz;
                    let best = seat.best;
                    *seat = Seat { ready: true, best, buzz, ..Seat::fresh() };
                    state.try_start();
                }
            }
            Action::Toggle { i } => {
                if choosing && i < 5 {
                    seat.marked[i] = !seat.marked[i];
                }
            }
            Action::Raise => {
                if choosing && seat.bet < MAX_BET && seat.coins >= 1 {
                    seat.bet += 1;
                    seat.coins -= 1;
                }
            }
            Action::Draw { marks, raise } => {
                if choosing {
                    for _ in 0..raise {
                        if seat.bet < MAX_BET && seat.coins >= 1 {
                            seat.bet += 1;
                            seat.coins -= 1;
                        }
                    }
                    let marked = marks.unwrap_or(seat.marked);
                    for i in 0..5 {
                        if marked[i] {
                            let c = state.deck.pop().expect("the shoe always holds enough cards");
                            let seat = state.seats.get_mut(pid).unwrap();
                            seat.hand[i] = c;
                        }
                    }
                    let seat = state.seats.get_mut(pid).unwrap();
                    seat.swapped = marked;
                    seat.marked = [false; 5];
                    seat.drawn = true;
                    state.try_showdown();
                }
            }
        }
    }

    const BOTS: bool = true;

    /// Deals in (or starts over when broke) between hands; in a hand it keeps
    /// pairs and better, or a lone Star or Crown like the dealer, swaps the
    /// rest, raises with strong made hands and draws, all in one action.
    fn bot(state: &mut State, pid: &str) -> Option<Action> {
        let seat = state.seats.get(pid)?;
        match state.phase {
            Phase::Choose => (seat.in_hand && !seat.drawn).then(|| Action::Draw {
                marks: Some(dealer_swaps(&seat.hand)),
                raise: bot_bet(&seat.hand).saturating_sub(seat.bet).min(seat.coins),
            }),
            _ if seat.coins == 0 => Some(Action::Newgame),
            _ => (!seat.ready).then_some(Action::Deal),
        }
    }

    fn public_view(state: &State) -> Public {
        let reveal = state.phase == Phase::Showdown;
        let seats = state
            .order
            .iter()
            .map(|p| {
                let s = &state.seats[p];
                let shown = reveal && s.in_hand;
                (
                    p.clone(),
                    PubSeat {
                        coins: s.coins,
                        bet: s.bet,
                        in_hand: s.in_hand,
                        drawn: s.drawn,
                        ready: s.ready,
                        streak: s.streak,
                        best: s.best,
                        drew: (s.in_hand && s.drawn).then(|| s.swapped.iter().filter(|&&x| x).count() as u8),
                        hand: shown.then(|| shown_hand(&s.hand, s.swapped)),
                        result: if shown { s.result.clone() } else { None },
                    },
                )
            })
            .collect();
        let dealer = reveal.then(|| shown_hand(&state.dealer, state.dealer_swapped));
        let waiting = match state.phase {
            Phase::Choose => state.order.iter().filter(|p| state.seats[*p].in_hand && !state.seats[*p].drawn).cloned().collect(),
            _ => state.order.iter().filter(|p| state.seats[*p].coins >= 1 && !state.seats[*p].ready).cloned().collect(),
        };
        Public {
            phase: state.phase,
            order: state.order.clone(),
            hand_no: state.hand_no,
            seats,
            dealer,
            waiting,
            pics: PICS.to_vec(),
            hands: HANDS.to_vec(),
            mult: MULT.to_vec(),
            max_bet: MAX_BET,
        }
    }

    fn private_view(state: &State, pid: &str) -> Private {
        let public = Self::public_view(state);
        let Some(s) = state.seats.get(pid) else {
            return Private { public, spectator: true, mine: None };
        };
        let choosing = state.phase == Phase::Choose && s.in_hand && !s.drawn;
        let between = state.phase != Phase::Choose;
        let hand = s.in_hand.then(|| shown_hand(&s.hand, s.swapped));
        Private {
            public,
            spectator: false,
            mine: Some(Mine {
                me: pid.into(),
                coins: s.coins,
                bet: s.bet,
                in_hand: s.in_hand,
                drawn: s.drawn,
                ready: s.ready,
                streak: s.streak,
                best: s.best,
                hand,
                marked: s.marked,
                result: s.result.clone(),
                buzz: s.buzz,
                can_toggle: choosing,
                can_raise: choosing && s.bet < MAX_BET && s.coins >= 1,
                can_draw: choosing,
                can_deal: between && s.coins >= 1 && !s.ready,
                can_newgame: between && s.coins == 0,
            }),
        }
    }
}

// ------------------------------------------------------------------ views

#[derive(Clone, Debug, Serialize)]
pub struct ShownHand {
    pub cards: Vec<u8>,
    pub rank: u8,
    pub rank_name: String,
    pub mult: u32,
    pub combo: Vec<bool>,
    pub swapped: [bool; 5],
}

fn shown_hand(cards: &[u8], swapped: [bool; 5]) -> ShownHand {
    let (rank, _, _) = score(cards);
    ShownHand {
        cards: cards.to_vec(),
        rank,
        rank_name: HANDS[rank as usize].into(),
        mult: MULT[rank as usize],
        combo: combo(cards),
        swapped,
    }
}

#[derive(Clone, Debug, Serialize)]
pub struct PubSeat {
    pub coins: u32,
    pub bet: u32,
    pub in_hand: bool,
    pub drawn: bool,
    pub ready: bool,
    pub streak: u32,
    pub best: u32,
    /// How many cards this player swapped, once they have drawn.
    pub drew: Option<u8>,
    /// Only at the showdown.
    pub hand: Option<ShownHand>,
    pub result: Option<HandResult>,
}

#[derive(Clone, Debug, Serialize)]
pub struct Public {
    pub phase: Phase,
    pub order: Vec<String>,
    pub hand_no: u32,
    pub seats: BTreeMap<String, PubSeat>,
    /// Only at the showdown.
    pub dealer: Option<ShownHand>,
    /// Players the table is waiting for (to draw, or to deal in).
    pub waiting: Vec<String>,
    pub pics: Vec<&'static str>,
    pub hands: Vec<&'static str>,
    pub mult: Vec<u32>,
    pub max_bet: u32,
}

#[derive(Clone, Debug, Serialize)]
pub struct Mine {
    pub me: String,
    pub coins: u32,
    pub bet: u32,
    pub in_hand: bool,
    pub drawn: bool,
    pub ready: bool,
    pub streak: u32,
    pub best: u32,
    /// Your five cards with their rank, while you are in a hand.
    pub hand: Option<ShownHand>,
    pub marked: [bool; 5],
    pub result: Option<HandResult>,
    pub buzz: u32,
    pub can_toggle: bool,
    pub can_raise: bool,
    pub can_draw: bool,
    pub can_deal: bool,
    pub can_newgame: bool,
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

export_game!(PicturePoker);

#[cfg(test)]
mod tests {
    use super::*;
    use couchlink_core::{json_action, json_private_view, json_public_view, json_setup, players};
    use serde_json::{json, Value};

    fn act(s: &mut State, pid: &str, a: Value) {
        PicturePoker::action(s, pid, serde_json::from_value(a).unwrap());
    }

    fn game(n: usize) -> State {
        PicturePoker::setup(&players(n), 42)
    }

    fn dealt(n: usize) -> State {
        let mut s = game(n);
        for p in s.order.clone() {
            act(&mut s, &p, json!({"type": "deal"}));
        }
        assert_eq!(s.phase, Phase::Choose);
        s
    }

    fn pv(s: &State) -> Value {
        serde_json::to_value(PicturePoker::public_view(s)).unwrap()
    }

    fn me(s: &State, pid: &str) -> Value {
        serde_json::to_value(PicturePoker::private_view(s, pid)).unwrap()
    }

    // ---- hand ranks

    #[test]
    fn ranks_every_hand_type() {
        assert_eq!(score(&[0, 1, 2, 3, 4]), (0, -1, -1));
        assert_eq!(score(&[3, 3, 0, 1, 5]), (1, 3, -1));
        assert_eq!(score(&[3, 3, 0, 0, 5]), (2, 3, 0));
        assert_eq!(score(&[2, 2, 2, 0, 5]), (3, 2, -1));
        assert_eq!(score(&[1, 1, 5, 5, 5]), (4, 5, 1), "full house leads with the triple");
        assert_eq!(score(&[1, 1, 1, 5, 5]), (4, 1, 5), "a low triple still leads");
        assert_eq!(score(&[4, 4, 4, 4, 0]), (5, 4, -1));
        assert_eq!(score(&[0, 0, 0, 0, 0]), (6, 0, -1));
    }

    #[test]
    fn ties_break_on_the_higher_picture() {
        assert!(score(&[5, 5, 0, 1, 2]) > score(&[4, 4, 0, 1, 2]), "star pair beats crown pair");
        assert!(score(&[3, 3, 1, 1, 0]) > score(&[3, 3, 0, 0, 1]), "second pair breaks the tie");
        assert_eq!(score(&[3, 3, 1, 0, 2]), score(&[3, 3, 0, 2, 5]), "kickers do not count");
        assert!(score(&[0, 0, 0, 1, 1]) > score(&[5, 5, 4, 4, 3]), "full house beats two pair");
        assert_eq!(score(&[0, 1, 2, 3, 5]), score(&[0, 1, 2, 3, 4]), "junk always ties junk");
    }

    #[test]
    fn combo_marks_matching_cards() {
        assert_eq!(combo(&[3, 3, 0, 1, 3]), vec![true, true, false, false, true]);
        assert_eq!(combo(&[0, 1, 2, 3, 4]), vec![false; 5]);
    }

    #[test]
    fn dealer_keeps_groups_and_high_cards() {
        assert_eq!(dealer_swaps(&[2, 2, 0, 1, 5]), [false, false, true, true, true]);
        assert_eq!(dealer_swaps(&[1, 1, 0, 0, 5]), [false, false, false, false, true]);
        assert_eq!(dealer_swaps(&[0, 1, 2, 5, 3]), [true, true, true, false, true], "keeps a lone star");
        assert_eq!(dealer_swaps(&[0, 1, 4, 2, 3]), [true, true, false, true, true], "keeps a lone crown");
        assert_eq!(dealer_swaps(&[0, 1, 2, 3, 3]), [true, true, true, false, false]);
        assert_eq!(dealer_swaps(&[3, 2, 1, 0, 0]), [true, true, true, false, false], "keeps a low pair");
        assert_eq!(dealer_swaps(&[4, 4, 4, 4, 4]), [false; 5]);
    }

    // ---- setup and dealing

    #[test]
    fn setup_seats_everyone_with_ten_coins() {
        let s = game(3);
        assert_eq!(s.phase, Phase::Ready);
        assert_eq!(s.order, vec!["a", "b", "c"]);
        assert!(s.seats.values().all(|x| x.coins == 10 && !x.in_hand && x.hand.is_empty()));
    }

    #[test]
    fn deal_waits_for_everyone_then_antes_one() {
        let mut s = game(2);
        act(&mut s, "a", json!({"type": "deal"}));
        assert_eq!(s.phase, Phase::Ready);
        assert_eq!(pv(&s)["waiting"], json!(["b"]));
        act(&mut s, "a", json!({"type": "deal"}));
        assert!(s.seats["a"].ready);
        act(&mut s, "b", json!({"type": "deal"}));
        assert_eq!(s.phase, Phase::Choose);
        assert_eq!(s.hand_no, 1);
        for p in ["a", "b"] {
            let x = &s.seats[p];
            assert_eq!((x.coins, x.bet, x.hand.len()), (9, 1, 5));
            assert!(x.in_hand && !x.ready);
        }
        assert_eq!(s.dealer.len(), 5);
    }

    #[test]
    fn shoe_has_five_of_each_picture_per_deck() {
        for n in 1..=6 {
            let s = dealt(n);
            let total = s.deck.len() + 5 * (n + 1);
            let decks = ((n + 1) * 10).div_ceil(30);
            assert_eq!(total, decks * 30, "{n} players");
            assert!(s.deck.len() >= 5 * (n + 1), "enough cards for every swap");
            let mut all: Vec<u8> = s.deck.clone();
            all.extend(&s.dealer);
            for x in s.seats.values() {
                all.extend(&x.hand);
            }
            let c = all.iter().fold([0usize; 6], |mut c, &p| { c[p as usize] += 1; c });
            assert!(c.iter().all(|&k| k == 5 * decks));
        }
    }

    #[test]
    fn one_player_uses_a_single_deck() {
        let s = dealt(1);
        assert_eq!(s.deck.len(), 20);
    }

    // ---- choosing

    #[test]
    fn toggle_raise_and_limits() {
        let mut s = dealt(2);
        act(&mut s, "a", json!({"type": "toggle", "i": 2}));
        assert_eq!(s.seats["a"].marked, [false, false, true, false, false]);
        act(&mut s, "a", json!({"type": "toggle", "i": 2}));
        assert_eq!(s.seats["a"].marked, [false; 5]);
        act(&mut s, "a", json!({"type": "toggle", "i": 7}));
        assert_eq!(s.seats["a"].marked, [false; 5]);
        for _ in 0..10 {
            act(&mut s, "a", json!({"type": "raise"}));
        }
        assert_eq!((s.seats["a"].bet, s.seats["a"].coins), (5, 5), "bet caps at 5");
        assert_eq!(me(&s, "a")["can_raise"], false);
        assert_eq!(s.seats["b"].bet, 1);
    }

    #[test]
    fn raise_needs_coins() {
        let mut s = dealt(1);
        s.seats.get_mut("a").unwrap().coins = 1;
        act(&mut s, "a", json!({"type": "raise"}));
        act(&mut s, "a", json!({"type": "raise"}));
        assert_eq!((s.seats["a"].bet, s.seats["a"].coins), (2, 0));
    }

    #[test]
    fn illegal_actions_change_nothing() {
        let mut s = game(2);
        let before = serde_json::to_string(&s).unwrap();
        for a in [json!({"type": "toggle", "i": 0}), json!({"type": "raise"}), json!({"type": "draw"}), json!({"type": "newgame"})] {
            act(&mut s, "a", a);
        }
        act(&mut s, "zz", json!({"type": "deal"}));
        assert_eq!(serde_json::to_string(&s).unwrap(), before);

        let mut s = dealt(2);
        act(&mut s, "a", json!({"type": "draw"}));
        let before = serde_json::to_string(&s).unwrap();
        for a in [json!({"type": "toggle", "i": 0}), json!({"type": "raise"}), json!({"type": "draw"}), json!({"type": "deal"})] {
            act(&mut s, "a", a);
        }
        assert_eq!(serde_json::to_string(&s).unwrap(), before, "a drawn player is locked in");
    }

    #[test]
    fn draw_swaps_only_marked_cards() {
        let mut s = dealt(2);
        let hand = s.seats["a"].hand.clone();
        let top: Vec<u8> = s.deck.iter().rev().take(2).copied().collect();
        act(&mut s, "a", json!({"type": "toggle", "i": 1}));
        act(&mut s, "a", json!({"type": "toggle", "i": 3}));
        act(&mut s, "a", json!({"type": "draw"}));
        let x = &s.seats["a"];
        assert_eq!(x.swapped, [false, true, false, true, false]);
        assert_eq!(x.marked, [false; 5]);
        assert_eq!((x.hand[0], x.hand[2], x.hand[4]), (hand[0], hand[2], hand[4]));
        assert_eq!((x.hand[1], x.hand[3]), (top[0], top[1]));
        assert_eq!(s.phase, Phase::Choose, "waits for b");
        assert_eq!(pv(&s)["seats"]["a"]["drew"], 2);
        assert_eq!(pv(&s)["seats"]["b"]["drew"], Value::Null);
        assert_eq!(pv(&s)["waiting"], json!(["b"]));
    }

    // ---- showdown

    fn rig(s: &mut State, pid: &str, hand: [u8; 5]) {
        s.seats.get_mut(pid).unwrap().hand = hand.to_vec();
    }

    #[test]
    fn showdown_pays_bet_times_multiplier() {
        let mut s = dealt(3);
        s.dealer = vec![0, 0, 1, 2, 3]; // dealer keeps its pair of clouds
        let len = s.deck.len();
        s.deck[len - 3..].copy_from_slice(&[2, 1, 4]); // dealer draws 4, 1, 2 -> pair of clouds
        rig(&mut s, "a", [5, 5, 5, 1, 1]); // full house beats it
        rig(&mut s, "b", [0, 0, 1, 2, 3]); // pair of clouds: same as dealer
        rig(&mut s, "c", [0, 1, 2, 3, 4]); // junk loses
        act(&mut s, "a", json!({"type": "raise"})); // bet 2
        act(&mut s, "c", json!({"type": "raise"}));
        act(&mut s, "c", json!({"type": "raise"})); // bet 3
        for p in ["a", "b", "c"] {
            act(&mut s, p, json!({"type": "draw"}));
        }
        assert_eq!(s.phase, Phase::Showdown);
        assert_eq!(s.dealer_swapped, [false, false, true, true, true]);
        assert_eq!(score(&s.dealer), (1, 0, -1));

        let a = &s.seats["a"];
        assert_eq!(a.result.as_ref().unwrap().outcome, Outcome::Win);
        assert_eq!(a.result.as_ref().unwrap().net, 12, "2 × 6");
        assert_eq!(a.coins, 10 - 2 + 2 + 12);
        assert_eq!((a.streak, a.best, a.buzz), (1, 22, 1));

        let b = &s.seats["b"];
        assert_eq!(b.result.as_ref().unwrap().outcome, Outcome::Push);
        assert_eq!((b.coins, b.buzz), (10, 0), "a push returns the bet");

        let c = &s.seats["c"];
        assert_eq!(c.result.as_ref().unwrap().outcome, Outcome::Lose);
        assert_eq!(c.result.as_ref().unwrap().net, -3);
        assert_eq!((c.coins, c.streak, c.buzz), (7, 0, 1), "losing a bet of 3 is a big loss");
        assert!(s.seats.values().all(|x| x.bet == 0));
    }

    #[test]
    fn small_loss_does_not_buzz_and_coins_cap_at_99() {
        let mut s = dealt(2);
        s.seats.get_mut("a").unwrap().coins = 95;
        s.dealer = vec![4, 4, 4, 4, 4];
        rig(&mut s, "a", [5, 5, 5, 5, 5]);
        rig(&mut s, "b", [0, 1, 2, 3, 4]);
        act(&mut s, "a", json!({"type": "draw"}));
        act(&mut s, "b", json!({"type": "draw"}));
        assert_eq!(s.seats["a"].coins, 99);
        assert_eq!(s.seats["a"].best, 99);
        assert_eq!(s.seats["b"].result.as_ref().unwrap().outcome, Outcome::Lose);
        assert_eq!(s.seats["b"].buzz, 0);
    }

    #[test]
    fn going_broke_buzzes_then_new_game_restarts_at_ten() {
        let mut s = dealt(2);
        s.seats.get_mut("b").unwrap().coins = 0; // bet 1, nothing behind it
        s.dealer = vec![5, 5, 5, 5, 5];
        rig(&mut s, "b", [0, 1, 2, 3, 4]);
        act(&mut s, "a", json!({"type": "draw"}));
        act(&mut s, "b", json!({"type": "draw"}));
        assert_eq!(s.seats["b"].coins, 0);
        assert_eq!(s.seats["b"].buzz, 1);
        assert_eq!(me(&s, "b")["can_deal"], false);
        assert_eq!(me(&s, "b")["can_newgame"], true);
        assert_eq!(pv(&s)["waiting"], json!(["a"]), "a broke player does not hold up the table");

        act(&mut s, "b", json!({"type": "deal"}));
        assert!(!s.seats["b"].ready);
        act(&mut s, "a", json!({"type": "newgame"}));
        assert_eq!(s.seats["a"].coins, 9, "new game is only for broke players");

        act(&mut s, "b", json!({"type": "newgame"}));
        assert_eq!(s.seats["b"].coins, 10);
        assert!(s.seats["b"].ready);
        act(&mut s, "a", json!({"type": "deal"}));
        assert_eq!(s.phase, Phase::Choose);
        assert_eq!(s.seats["b"].coins, 9);
        assert_eq!(s.hand_no, 2);
    }

    #[test]
    fn broke_player_sits_out_if_others_deal() {
        let mut s = dealt(2);
        s.seats.get_mut("b").unwrap().coins = 0;
        s.dealer = vec![5, 5, 5, 5, 5];
        rig(&mut s, "b", [0, 1, 2, 3, 4]);
        act(&mut s, "a", json!({"type": "draw"}));
        act(&mut s, "b", json!({"type": "draw"}));
        act(&mut s, "a", json!({"type": "deal"}));
        assert_eq!(s.phase, Phase::Choose);
        assert!(!s.seats["b"].in_hand);
        assert!(s.seats["b"].hand.is_empty());
        assert_eq!(me(&s, "b")["hand"], Value::Null);
        // b can't do anything until the showdown
        act(&mut s, "b", json!({"type": "newgame"}));
        assert_eq!(s.seats["b"].coins, 0);
        act(&mut s, "a", json!({"type": "draw"}));
        assert_eq!(s.phase, Phase::Showdown, "only a was in the hand");
        assert!(pv(&s)["seats"]["b"]["hand"].is_null());
    }

    // ---- views

    #[test]
    fn public_view_hides_every_hand_until_the_showdown() {
        let mut s = dealt(3);
        act(&mut s, "a", json!({"type": "toggle", "i": 0}));
        act(&mut s, "a", json!({"type": "draw"}));
        let v = pv(&s);
        let text = v.to_string();
        for key in ["\"cards\"", "\"deck\"", "\"marked\"", "\"rng\"", "\"dealer_swapped\""] {
            assert!(!text.contains(key), "public view leaks {key}");
        }
        assert!(v["dealer"].is_null());
        for p in ["a", "b", "c"] {
            assert!(v["seats"][p]["hand"].is_null());
        }
        assert_eq!(v["seats"]["a"]["drew"], 1);
    }

    #[test]
    fn showdown_reveals_hands_and_results() {
        let mut s = dealt(2);
        for p in ["a", "b"] {
            act(&mut s, p, json!({"type": "draw"}));
        }
        let v = pv(&s);
        assert_eq!(v["phase"], "showdown");
        assert_eq!(v["dealer"]["cards"].as_array().unwrap().len(), 5);
        for p in ["a", "b"] {
            assert_eq!(v["seats"][p]["hand"]["cards"], json!(s.seats[p].hand));
            assert!(v["seats"][p]["result"]["outcome"].is_string());
        }
        assert!(!v.to_string().contains("\"deck\""));
    }

    #[test]
    fn phone_sees_only_its_own_hand() {
        let mut s = dealt(2);
        act(&mut s, "a", json!({"type": "toggle", "i": 4}));
        let v = me(&s, "a");
        assert_eq!(v["me"], "a");
        assert_eq!(v["hand"]["cards"], json!(s.seats["a"].hand));
        assert_eq!(v["marked"], json!([false, false, false, false, true]));
        assert_eq!(v["can_draw"], true);
        assert!(v["hand"]["rank_name"].is_string());
        assert!(v.get("spectator").is_none());
        assert!(v["seats"]["b"]["hand"].is_null());
        assert!(!v.to_string().contains("\"deck\""));

        let spect = me(&s, "zz");
        assert_eq!(spect["spectator"], true);
        assert!(spect.get("hand").is_none());
    }

    #[test]
    fn full_session_of_hands() {
        let mut s = PicturePoker::setup(&players(4), 7);
        let mut total_buzz = 0;
        for hand in 1..=40 {
            for p in s.order.clone() {
                if s.seats[&p].coins == 0 && s.phase != Phase::Choose {
                    act(&mut s, &p, json!({"type": "newgame"}));
                } else {
                    act(&mut s, &p, json!({"type": "deal"}));
                }
            }
            assert_eq!(s.phase, Phase::Choose, "hand {hand}");
            assert_eq!(s.hand_no, hand);
            for p in s.order.clone() {
                // Simple strategy: swap every unmatched card, raise on a pair.
                let h = s.seats[&p].hand.clone();
                for (i, keep) in combo(&h).into_iter().enumerate() {
                    if !keep {
                        act(&mut s, &p, json!({"type": "toggle", "i": i}));
                    }
                }
                if score(&h).0 >= 1 {
                    act(&mut s, &p, json!({"type": "raise"}));
                }
                act(&mut s, &p, json!({"type": "draw"}));
            }
            assert_eq!(s.phase, Phase::Showdown);
            let v = pv(&s);
            for p in &s.order {
                let x = &s.seats[p];
                assert!(x.coins <= MAX_COINS);
                assert!(x.best >= x.coins);
                assert_eq!(v["seats"][p]["hand"]["cards"].as_array().unwrap().len(), 5);
            }
            total_buzz = s.seats.values().map(|x| x.buzz).sum();
        }
        assert!(total_buzz > 0);
        // round trip the whole state
        let back: State = serde_json::from_str(&serde_json::to_string(&s).unwrap()).unwrap();
        assert_eq!(serde_json::to_string(&back).unwrap(), serde_json::to_string(&s).unwrap());
    }

    #[test]
    fn json_bridge_round_trip() {
        let st = json_setup::<PicturePoker>(r#"[{"pid":"a","name":"A","color":"blue"},{"pid":"b"}]"#, 9).unwrap();
        let st = json_action::<PicturePoker>(&st, "a", r#"{"type":"deal"}"#).unwrap();
        assert!(json_action::<PicturePoker>(&st, "a", r#"{"type":"nonsense"}"#).is_err());
        let st = json_action::<PicturePoker>(&st, "b", r#"{"type":"deal"}"#).unwrap();
        let st = json_action::<PicturePoker>(&st, "a", r#"{"type":"toggle","i":0}"#).unwrap();
        let pv: Value = serde_json::from_str(&json_public_view::<PicturePoker>(&st).unwrap()).unwrap();
        assert_eq!(pv["phase"], "choose");
        assert_eq!(pv["seats"]["a"]["bet"], 1);
        let me: Value = serde_json::from_str(&json_private_view::<PicturePoker>(&st, "a").unwrap()).unwrap();
        assert_eq!(me["marked"][0], true);
        assert_eq!(me["hand"]["cards"].as_array().unwrap().len(), 5);
    }

    // ---- bots

    fn bot_step(s: &mut State, pid: &str) -> bool {
        let json = serde_json::to_string(&*s).unwrap();
        match couchlink_core::json_bot_step::<PicturePoker>(&json, pid).unwrap() {
            Some(next) => {
                *s = serde_json::from_str(&next).unwrap();
                true
            }
            None => false,
        }
    }

    #[test]
    fn bots_play_thirty_hands_at_every_table_size() {
        for n in 1..=6 {
            for seed in 0..5 {
                let mut s = PicturePoker::setup(&players(n), seed);
                let pids = s.order.clone();
                // A hand is one Deal and one Draw per seat (New Games aside).
                let max = 2 * n * 30;
                let steps = couchlink_core::bot_playout::<PicturePoker>(&mut s, &pids, max);
                assert!(steps >= max, "n {n} seed {seed}: the bots stalled after {steps} steps");
                assert!(s.hand_no >= 25, "n {n} seed {seed}: only {} hands", s.hand_no);
                for x in s.seats.values() {
                    assert!(x.coins <= MAX_COINS && x.bet <= MAX_BET);
                }
            }
        }
    }

    #[test]
    fn bots_raise_and_beat_the_dealer_over_time() {
        let mut raised = false;
        for seed in 0..10 {
            let mut s = PicturePoker::setup(&players(3), seed);
            let pids = s.order.clone();
            for _ in 0..120 {
                couchlink_core::bot_playout::<PicturePoker>(&mut s, &pids, 1);
                raised |= s.seats.values().any(|x| x.bet > 1 || x.result.as_ref().is_some_and(|r| r.bet > 1));
            }
            // About 20 hands in, the bots are up on the 10 coins they started with.
            let total: u32 = s.seats.values().map(|x| x.coins).sum();
            assert!(total > 3 * START_COINS, "seed {seed}: {total} coins");
        }
        assert!(raised, "the bots never raised");
    }

    #[test]
    fn bot_keeps_a_pair_and_swaps_the_rest() {
        let mut s = dealt(1);
        rig(&mut s, "a", [3, 0, 3, 1, 5]);
        let Some(Action::Draw { marks, raise }) = PicturePoker::bot(&mut s, "a") else { panic!("bot should draw") };
        assert_eq!(marks, Some([false, true, false, true, true]));
        assert_eq!(raise, 0, "a low pair stays at the ante");
        assert!(bot_step(&mut s, "a"));
        let x = &s.seats["a"];
        assert_eq!((x.hand[0], x.hand[2]), (3, 3));
        assert_eq!(x.swapped, [false, true, false, true, true]);
        assert_eq!(s.phase, Phase::Showdown);

        // Junk: keep only a Star, like the dealer.
        let mut s = dealt(1);
        rig(&mut s, "a", [0, 5, 1, 2, 3]);
        let Some(Action::Draw { marks, .. }) = PicturePoker::bot(&mut s, "a") else { panic!("bot should draw") };
        assert_eq!(marks, Some([true, false, true, true, true]));
    }

    #[test]
    fn bot_raises_with_strong_hands_within_its_coins() {
        let mut s = dealt(1);
        rig(&mut s, "a", [2, 2, 2, 0, 0]);
        assert!(bot_step(&mut s, "a"));
        assert_eq!(s.seats["a"].result.as_ref().unwrap().bet, MAX_BET);
        let mut s = dealt(1);
        rig(&mut s, "a", [4, 4, 4, 1, 0]);
        s.seats.get_mut("a").unwrap().coins = 1;
        assert!(bot_step(&mut s, "a"));
        assert_eq!(s.seats["a"].result.as_ref().unwrap().bet, 2, "only one coin to raise with");
    }

    #[test]
    fn bot_waits_when_it_has_nothing_to_do() {
        let mut s = game(2);
        assert!(PicturePoker::bot(&mut s, "zz").is_none());
        assert!(bot_step(&mut s, "a"));
        assert!(s.seats["a"].ready);
        assert!(!bot_step(&mut s, "a"), "already dealt in, waiting for b");
        assert!(bot_step(&mut s, "b"));
        assert_eq!(s.phase, Phase::Choose);
        assert!(bot_step(&mut s, "a"));
        assert!(!bot_step(&mut s, "a"), "already drawn, waiting for b");
        // A broke seat sitting out a hand has nothing to do either.
        let mut s = game(2);
        s.seats.get_mut("b").unwrap().coins = 0;
        act(&mut s, "a", json!({"type": "deal"}));
        assert_eq!(s.phase, Phase::Choose);
        assert!(!bot_step(&mut s, "b"));
    }

    #[test]
    fn a_bot_taking_over_any_seat_unblocks_the_table() {
        // Mid-hand: b marked a card, raised and walked off; a already drew.
        let mut s = dealt(2);
        act(&mut s, "b", json!({"type": "toggle", "i": 0}));
        act(&mut s, "b", json!({"type": "raise"}));
        act(&mut s, "a", json!({"type": "draw"}));
        assert_eq!(s.phase, Phase::Choose);
        let want = bot_bet(&s.seats["b"].hand).max(2);
        assert!(bot_step(&mut s, "b"));
        assert_eq!(s.phase, Phase::Showdown, "the showdown comes");
        assert_eq!(s.seats["b"].result.as_ref().unwrap().bet, want, "the raise stands");
        // Between hands: a dealt in, b is gone.
        act(&mut s, "a", json!({"type": "deal"}));
        assert_eq!(s.phase, Phase::Showdown);
        assert!(bot_step(&mut s, "b"));
        assert_eq!(s.phase, Phase::Choose, "the next deal comes");
        // Broke and gone: the bot starts over and the deal still comes.
        let mut s = dealt(2);
        act(&mut s, "a", json!({"type": "draw"}));
        act(&mut s, "b", json!({"type": "draw"}));
        s.seats.get_mut("b").unwrap().coins = 0;
        assert!(bot_step(&mut s, "b"), "starts over");
        assert!(s.seats["b"].ready && s.seats["b"].coins == START_COINS);
        act(&mut s, "a", json!({"type": "deal"}));
        assert_eq!(s.phase, Phase::Choose);
        assert_eq!(s.seats["b"].coins, START_COINS - 1);
    }

    #[test]
    fn phones_still_draw_without_the_bot_fields() {
        let mut s = dealt(1);
        act(&mut s, "a", json!({"type": "toggle", "i": 4}));
        act(&mut s, "a", json!({"type": "draw"}));
        assert_eq!(s.seats["a"].swapped, [false, false, false, false, true]);
        assert_eq!(s.seats["a"].result.as_ref().unwrap().bet, 1);
    }
}
