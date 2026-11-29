//! Texas Hold'em, no limit, as a sit-and-go. The main screen is the table: community
//! cards, pots, every stack and bet, the button and whose turn it is. Each
//! phone holds its two hole cards and the betting controls.
//!
//! Rules:
//! - 2–8 players start with 1000 chips each. The button moves one live seat
//!   per hand; the next two live seats post the small and big blind. Heads-up
//!   the button posts the small blind and acts first before the flop, last
//!   after it. Blinds start at 10/20 and rise every 10 hands.
//! - Betting rounds preflop, flop, turn and river: fold, check, call, bet or
//!   raise. A bet or raise is at least the big blind or the last full raise;
//!   going all-in for less is allowed but does not reopen the betting to
//!   players who already acted. An uncalled bet goes back to its owner.
//! - All-ins build side pots; once nobody (or only one player) can still bet,
//!   the rest of the board is dealt at once. At the showdown every live hand is
//!   shown and the best five of seven cards wins each pot it is eligible for.
//!   Ties split the pot; odd chips go to the first winner left of the button.
//! - Players at 0 chips are out. The last player with chips wins the game.
//! - Between hands every player with chips taps Next hand; bots do it at once.

use std::collections::BTreeMap;

use couchlink_core::{export_game, Game, Player, Rng};
use serde::{Deserialize, Serialize};

pub mod eval;
pub use eval::{best_five, describe, eval, category};

pub const START_STACK: u64 = 1000;
pub const HANDS_PER_LEVEL: u32 = 10;
pub const LEVELS: [(u64, u64); 12] = [
    (10, 20), (15, 30), (25, 50), (50, 100), (75, 150), (100, 200),
    (150, 300), (200, 400), (300, 600), (500, 1000), (750, 1500), (1000, 2000),
];
pub const STREETS: [&str; 4] = ["Preflop", "Flop", "Turn", "River"];

/// Blinds at a level (0-based); past the table they keep doubling.
pub fn blinds(level: usize) -> (u64, u64) {
    if level < LEVELS.len() {
        return LEVELS[level];
    }
    let (s, b) = LEVELS[LEVELS.len() - 1];
    let k = ((level - LEVELS.len() + 1) as u32).min(30);
    (s << k, b << k)
}

/// "As", "Td", "2c": rank then suit (s h d c).
pub fn card_name(c: u8) -> String {
    let r = b"23456789TJQKA"[(c >> 2) as usize] as char;
    let s = b"shdc"[(c & 3) as usize] as char;
    format!("{r}{s}")
}

pub fn parse_card(s: &str) -> u8 {
    let b = s.as_bytes();
    let r = b"23456789TJQKA".iter().position(|&x| x == b[0]).expect("rank") as u8;
    let su = b"shdc".iter().position(|&x| x == b[1]).expect("suit") as u8;
    r * 4 + su
}

fn names(cards: &[u8]) -> Vec<String> {
    cards.iter().map(|&c| card_name(c)).collect()
}

// ------------------------------------------------------------------ state

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum Phase {
    /// A hand is being played.
    Betting,
    /// The hand is over; players tap Next hand.
    Done,
    /// One player has every chip.
    Over,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct Seat {
    pub stack: u64,
    /// Chips in front of the player on this street.
    pub bet: u64,
    /// Chips put in this hand, including `bet`.
    pub committed: u64,
    pub hole: Vec<u8>,
    /// Dealt into this hand.
    pub in_hand: bool,
    pub folded: bool,
    pub all_in: bool,
    /// Acted since the last full raise on this street.
    pub acted: bool,
    /// Tapped Next hand.
    pub ready: bool,
    /// What they did last this street, for the main screen ("Call 40").
    pub last: Option<String>,
    /// Finishing place once out of chips.
    pub place: Option<u32>,
    /// Bumped when this seat wins chips, so the phone knows to vibrate.
    pub buzz: u32,
}

impl Seat {
    fn fresh() -> Self {
        Seat {
            stack: START_STACK,
            bet: 0,
            committed: 0,
            hole: vec![],
            in_hand: false,
            folded: false,
            all_in: false,
            acted: false,
            ready: false,
            last: None,
            place: None,
            buzz: 0,
        }
    }
    fn live(&self) -> bool {
        self.in_hand && !self.folded
    }
    fn can_bet(&self) -> bool {
        self.live() && !self.all_in
    }
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct LastAction {
    pub pid: String,
    pub kind: String,
    pub amount: u64,
    pub seq: u32,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct PotResult {
    pub amount: u64,
    pub eligible: Vec<String>,
    pub winners: Vec<String>,
    /// The winning hand's name, at a showdown.
    pub hand: Option<String>,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct Shown {
    pub hole: Vec<u8>,
    pub best: Vec<u8>,
    pub score: u32,
    pub name: String,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct HandResult {
    /// False when everyone else folded (no cards are shown).
    pub showdown: bool,
    pub pots: Vec<PotResult>,
    /// Chips each winner took from the pots.
    pub won: BTreeMap<String, u64>,
    /// Hands shown at the showdown.
    pub shown: BTreeMap<String, Shown>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct State {
    pub order: Vec<String>,
    pub seats: Vec<Seat>,
    pub phase: Phase,
    /// 0 preflop, 1 flop, 2 turn, 3 river.
    pub street: u8,
    pub hand_no: u32,
    pub game_no: u32,
    pub button: usize,
    pub sb_seat: Option<usize>,
    pub bb_seat: Option<usize>,
    pub level: usize,
    pub sb: u64,
    pub bb: u64,
    pub deck: Vec<u8>,
    pub board: Vec<u8>,
    pub to_act: Option<usize>,
    pub current_bet: u64,
    pub min_raise: u64,
    /// Full raises on this street.
    pub raises: u32,
    /// Board cards that were out when the last bets went in, if the rest was
    /// run out without betting (an all-in showdown).
    pub runout_from: Option<usize>,
    pub result: Option<HandResult>,
    pub last: Option<LastAction>,
    pub seq: u32,
    pub winner: Option<String>,
    pub rng: Rng,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(tag = "type", rename_all = "lowercase")]
pub enum Action {
    Fold,
    Check,
    Call,
    /// Bet or raise to `to` chips in front of you this street.
    #[serde(alias = "bet")]
    Raise { to: u64 },
    Allin,
    /// Deal me in to the next hand.
    Ready,
    /// After the game: everyone back to 1000 chips.
    Rematch,
}

impl State {
    fn n(&self) -> usize {
        self.seats.len()
    }

    fn idx(&self, pid: &str) -> Option<usize> {
        self.order.iter().position(|p| p == pid)
    }

    /// Next seat after `from` (wrapping) that matches.
    fn next_where(&self, from: usize, f: impl Fn(&Seat) -> bool) -> Option<usize> {
        (1..=self.n()).map(|k| (from + k) % self.n()).find(|&i| f(&self.seats[i]))
    }

    fn next_with_chips(&self, from: usize) -> usize {
        self.next_where(from, |s| s.stack > 0).unwrap_or(from)
    }

    fn needs(&self, i: usize) -> bool {
        let s = &self.seats[i];
        s.can_bet() && (!s.acted || s.bet < self.current_bet)
    }

    fn next_needing(&self, from: usize) -> Option<usize> {
        (1..=self.n()).map(|k| (from + k) % self.n()).find(|&i| self.needs(i))
    }

    pub fn pot_total(&self) -> u64 {
        self.seats.iter().map(|s| s.committed).sum()
    }

    fn post(&mut self, i: usize, amount: u64, label: &str) {
        let s = &mut self.seats[i];
        let a = amount.min(s.stack);
        s.stack -= a;
        s.bet += a;
        s.committed += a;
        s.all_in = s.stack == 0;
        s.last = Some(format!("{label} {a}"));
    }

    fn deal(&mut self) -> u8 {
        self.deck.pop().expect("52 cards are always enough")
    }

    fn start_hand(&mut self) {
        let live: Vec<usize> = (0..self.n()).filter(|&i| self.seats[i].stack > 0).collect();
        if live.len() < 2 {
            return;
        }
        self.hand_no += 1;
        self.level = ((self.hand_no - 1) / HANDS_PER_LEVEL) as usize;
        (self.sb, self.bb) = blinds(self.level);
        if self.hand_no > 1 || self.seats[self.button].stack == 0 {
            self.button = self.next_with_chips(self.button);
        }
        for s in &mut self.seats {
            s.bet = 0;
            s.committed = 0;
            s.hole.clear();
            s.in_hand = s.stack > 0;
            s.folded = false;
            s.all_in = false;
            s.acted = false;
            s.ready = false;
            s.last = None;
        }
        let mut deck: Vec<u8> = (0..52).collect();
        self.rng.shuffle(&mut deck);
        self.deck = deck;
        self.board.clear();
        self.result = None;
        self.runout_from = None;
        self.street = 0;
        self.raises = 0;
        let (sb, bb) = if live.len() == 2 {
            let b = self.next_with_chips(self.button);
            (self.button, b)
        } else {
            let s = self.next_with_chips(self.button);
            (s, self.next_with_chips(s))
        };
        self.sb_seat = Some(sb);
        self.bb_seat = Some(bb);
        let (a, b) = (self.sb, self.bb);
        self.post(sb, a, "SB");
        self.post(bb, b, "BB");
        // Two rounds, one card each, starting left of the button.
        for _ in 0..2 {
            for k in 1..=self.n() {
                let i = (self.button + k) % self.n();
                if self.seats[i].in_hand {
                    let c = self.deal();
                    self.seats[i].hole.push(c);
                }
            }
        }
        self.current_bet = self.bb;
        self.min_raise = self.bb;
        self.phase = Phase::Betting;
        self.to_act = self.next_needing(bb);
        if self.to_act.is_none() {
            self.end_street();
        }
    }

    /// Returns the part of the top bet nobody matched.
    fn refund_uncalled(&mut self) {
        let mut bets: Vec<(u64, usize)> = self.seats.iter().enumerate().map(|(i, s)| (s.bet, i)).collect();
        bets.sort_by(|a, b| b.cmp(a));
        let (top, i) = bets[0];
        let second = bets.get(1).map_or(0, |b| b.0);
        if top > second {
            let back = top - second;
            let s = &mut self.seats[i];
            s.bet -= back;
            s.committed -= back;
            s.stack += back;
            s.all_in = s.stack == 0;
        }
    }

    fn end_street(&mut self) {
        self.refund_uncalled();
        for s in &mut self.seats {
            s.bet = 0;
            s.acted = false;
            if s.live() && !s.all_in {
                s.last = None;
            }
        }
        self.current_bet = 0;
        self.min_raise = self.bb;
        self.raises = 0;
        self.to_act = None;
        let bettors = self.seats.iter().filter(|s| s.can_bet()).count();
        if self.street == 3 {
            self.showdown();
            return;
        }
        if bettors < 2 {
            self.runout_from.get_or_insert(self.board.len());
            while self.board.len() < 5 {
                self.burn_and_turn();
            }
            self.street = 3;
            self.showdown();
            return;
        }
        self.burn_and_turn();
        self.street += 1;
        self.to_act = self.next_needing(self.button);
        if self.to_act.is_none() {
            self.end_street();
        }
    }

    fn burn_and_turn(&mut self) {
        self.deal();
        let k = if self.board.is_empty() { 3 } else { 1 };
        for _ in 0..k {
            let c = self.deal();
            self.board.push(c);
        }
    }

    /// Main pot and side pots: (amount, eligible seats), from what each seat
    /// has committed. Folded chips go into the pots they reached.
    pub fn side_pots(&self, committed: &[u64]) -> Vec<(u64, Vec<usize>)> {
        let mut left = committed.to_vec();
        let mut pots: Vec<(u64, Vec<usize>)> = vec![];
        loop {
            let live: Vec<usize> = (0..self.n()).filter(|&i| self.seats[i].live() && left[i] > 0).collect();
            if live.is_empty() {
                // Only folded money left (cannot happen after a refund): last pot takes it.
                let rest: u64 = left.iter().sum();
                if rest > 0 {
                    if let Some(p) = pots.last_mut() {
                        p.0 += rest;
                    }
                }
                break;
            }
            let lvl = live.iter().map(|&i| left[i]).min().unwrap();
            let mut amount = 0;
            for x in left.iter_mut() {
                let take = (*x).min(lvl);
                *x -= take;
                amount += take;
            }
            match pots.last_mut() {
                Some(p) if p.1 == live => p.0 += amount,
                _ => pots.push((amount, live)),
            }
        }
        pots
    }

    /// Seats in order starting left of the button (odd chips, reveals).
    fn from_button(&self) -> Vec<usize> {
        (1..=self.n()).map(|k| (self.button + k) % self.n()).collect()
    }

    fn showdown(&mut self) {
        let committed: Vec<u64> = self.seats.iter().map(|s| s.committed).collect();
        let pots = self.side_pots(&committed);
        let mut shown = BTreeMap::new();
        let mut score = vec![0u32; self.n()];
        for i in 0..self.n() {
            if self.seats[i].live() {
                let mut seven = self.seats[i].hole.clone();
                seven.extend(&self.board);
                let (sc, best) = best_five(&seven);
                score[i] = sc;
                shown.insert(
                    self.order[i].clone(),
                    Shown { hole: self.seats[i].hole.clone(), best, score: sc, name: describe(sc) },
                );
            }
        }
        let seq = self.from_button();
        let mut won: BTreeMap<String, u64> = BTreeMap::new();
        let mut results = vec![];
        for (amount, elig) in pots {
            let top = elig.iter().map(|&i| score[i]).max().unwrap();
            let winners: Vec<usize> = seq.iter().copied().filter(|i| elig.contains(i) && score[*i] == top).collect();
            let share = amount / winners.len() as u64;
            let mut odd = amount % winners.len() as u64;
            for &w in &winners {
                let mut get = share;
                if odd > 0 {
                    get += 1;
                    odd -= 1;
                }
                self.seats[w].stack += get;
                *won.entry(self.order[w].clone()).or_default() += get;
            }
            results.push(PotResult {
                amount,
                eligible: elig.iter().map(|&i| self.order[i].clone()).collect(),
                winners: winners.iter().map(|&i| self.order[i].clone()).collect(),
                hand: (elig.len() > 1).then(|| describe(top)),
            });
        }
        self.result = Some(HandResult { showdown: true, pots: results, won, shown });
        self.finish_hand();
    }

    fn award_uncontested(&mut self) {
        self.refund_uncalled();
        let w = (0..self.n()).find(|&i| self.seats[i].live()).unwrap();
        let amount = self.pot_total();
        self.seats[w].stack += amount;
        let pid = self.order[w].clone();
        self.result = Some(HandResult {
            showdown: false,
            pots: vec![PotResult { amount, eligible: vec![pid.clone()], winners: vec![pid.clone()], hand: None }],
            won: BTreeMap::from([(pid, amount)]),
            shown: BTreeMap::new(),
        });
        self.finish_hand();
    }

    fn finish_hand(&mut self) {
        self.phase = Phase::Done;
        self.to_act = None;
        for s in &mut self.seats {
            s.bet = 0;
        }
        if let Some(r) = &self.result {
            for p in r.won.keys() {
                let i = self.order.iter().position(|x| x == p).unwrap();
                self.seats[i].buzz += 1;
            }
        }
        let left = self.seats.iter().filter(|s| s.stack > 0).count() as u32;
        for s in &mut self.seats {
            if s.stack == 0 && s.place.is_none() {
                s.place = Some(left + 1);
            }
        }
        if left <= 1 {
            self.phase = Phase::Over;
            if let Some(i) = self.seats.iter().position(|s| s.stack > 0) {
                self.seats[i].place = Some(1);
                self.winner = Some(self.order[i].clone());
            }
        }
    }

    fn after_action(&mut self, i: usize) {
        if self.seats.iter().filter(|s| s.live()).count() == 1 {
            self.award_uncontested();
            return;
        }
        match self.next_needing(i) {
            Some(j) => self.to_act = Some(j),
            None => self.end_street(),
        }
    }

    fn note(&mut self, i: usize, kind: &str, amount: u64) {
        self.seq += 1;
        self.last = Some(LastAction { pid: self.order[i].clone(), kind: kind.into(), amount, seq: self.seq });
    }

    // ---- what the seat to act may do

    pub fn to_call(&self, i: usize) -> u64 {
        let s = &self.seats[i];
        self.current_bet.saturating_sub(s.bet).min(s.stack)
    }

    /// Can bet or raise: action is open to them, they have more than a call,
    /// and someone else could still call.
    pub fn can_raise(&self, i: usize) -> bool {
        let s = &self.seats[i];
        !s.acted
            && s.bet + s.stack > self.current_bet
            && (0..self.n()).any(|j| j != i && self.seats[j].can_bet())
    }

    /// Smallest legal raise-to (or the all-in, if that is less).
    pub fn min_to(&self, i: usize) -> u64 {
        let s = &self.seats[i];
        (self.current_bet + self.min_raise).min(s.bet + s.stack)
    }

    pub fn max_to(&self, i: usize) -> u64 {
        let s = &self.seats[i];
        s.bet + s.stack
    }

    fn reset(&mut self) {
        for s in &mut self.seats {
            let buzz = s.buzz;
            *s = Seat { buzz, ..Seat::fresh() };
        }
        self.hand_no = 0;
        self.game_no += 1;
        self.winner = None;
        self.result = None;
        self.board.clear();
        self.last = None;
        self.button = self.rng.below(self.n());
        self.start_hand();
    }
}

pub struct TexasHoldem;

impl Game for TexasHoldem {
    type State = State;
    type Action = Action;
    type Public = Public;
    type Private = Private;

    const BOTS: bool = true;

    fn setup(players: &[Player], seed: u64) -> State {
        let order: Vec<String> = players.iter().map(|p| p.pid.clone()).collect();
        let mut rng = Rng::new(seed);
        let n = order.len().max(1);
        let button = rng.below(n);
        let mut s = State {
            seats: order.iter().map(|_| Seat::fresh()).collect(),
            order,
            phase: Phase::Done,
            street: 0,
            hand_no: 0,
            game_no: 1,
            button,
            sb_seat: None,
            bb_seat: None,
            level: 0,
            sb: LEVELS[0].0,
            bb: LEVELS[0].1,
            deck: vec![],
            board: vec![],
            to_act: None,
            current_bet: 0,
            min_raise: LEVELS[0].1,
            raises: 0,
            runout_from: None,
            result: None,
            last: None,
            seq: 0,
            winner: None,
            rng,
        };
        s.start_hand();
        s
    }

    fn action(state: &mut State, pid: &str, a: Action) {
        let Some(i) = state.idx(pid) else { return };
        match a {
            Action::Ready => {
                if state.phase == Phase::Done && state.seats[i].stack > 0 && !state.seats[i].ready {
                    state.seats[i].ready = true;
                    if state.seats.iter().all(|s| s.stack == 0 || s.ready) {
                        state.start_hand();
                    }
                }
                return;
            }
            Action::Rematch => {
                if state.phase == Phase::Over {
                    state.reset();
                }
                return;
            }
            _ => {}
        }
        if state.phase != Phase::Betting || state.to_act != Some(i) {
            return;
        }
        let to_call = state.to_call(i);
        match a {
            Action::Fold => {
                let s = &mut state.seats[i];
                s.folded = true;
                s.acted = true;
                s.last = Some("Fold".into());
                state.note(i, "fold", 0);
            }
            Action::Check => {
                if state.seats[i].bet != state.current_bet {
                    return;
                }
                let s = &mut state.seats[i];
                s.acted = true;
                s.last = Some("Check".into());
                state.note(i, "check", 0);
            }
            Action::Call => {
                if to_call == 0 {
                    return;
                }
                let s = &mut state.seats[i];
                s.stack -= to_call;
                s.bet += to_call;
                s.committed += to_call;
                s.acted = true;
                s.all_in = s.stack == 0;
                s.last = Some(if s.all_in { format!("All-in {}", s.bet) } else { format!("Call {to_call}") });
                let kind = if s.all_in { "allin" } else { "call" };
                state.note(i, kind, to_call);
            }
            Action::Raise { to } => {
                if !raise(state, i, to) {
                    return;
                }
            }
            Action::Allin => {
                let max = state.max_to(i);
                if state.can_raise(i) {
                    raise(state, i, max);
                } else if to_call > 0 {
                    return Self::action(state, pid, Action::Call);
                } else {
                    return;
                }
            }
            Action::Ready | Action::Rematch => unreachable!(),
        }
        state.after_action(i);
    }

    fn public_view(state: &State) -> Public {
        public(state)
    }

    fn private_view(state: &State, pid: &str) -> Private {
        let public = public(state);
        let Some(i) = state.idx(pid) else {
            return Private { public, spectator: true, mine: None };
        };
        let s = &state.seats[i];
        let my_turn = state.phase == Phase::Betting && state.to_act == Some(i);
        let to_call = if s.can_bet() { state.to_call(i) } else { 0 };
        let can_raise = my_turn && state.can_raise(i);
        let (min_to, max_to) = (state.min_to(i), state.max_to(i));
        let mut presets = vec![];
        if can_raise {
            // Pot-sized raise: call, then raise by the pot after the call.
            let pot_after_call = state.pot_total() + to_call;
            let clamp = |x: u64| x.clamp(min_to, max_to);
            let half = clamp(state.current_bet + pot_after_call / 2);
            let pot = clamp(state.current_bet + pot_after_call);
            if half < max_to {
                presets.push(Preset { label: "½ pot".into(), to: half });
            }
            if pot < max_to && pot != half {
                presets.push(Preset { label: "Pot".into(), to: pot });
            }
            presets.push(Preset { label: "All-in".into(), to: max_to });
        }
        let hand_name = (s.hole.len() == 2).then(|| {
            let mut cards = s.hole.clone();
            cards.extend(&state.board);
            describe(eval(&cards))
        });
        Private {
            public,
            spectator: false,
            mine: Some(Mine {
                me: pid.into(),
                hole: names(&s.hole),
                hand_name,
                stack: s.stack,
                my_bet: s.bet,
                my_turn,
                to_call,
                can_fold: my_turn,
                can_check: my_turn && s.bet == state.current_bet,
                can_call: my_turn && to_call > 0,
                can_raise,
                min_to,
                max_to,
                presets,
                can_ready: state.phase == Phase::Done && s.stack > 0 && !s.ready,
                can_rematch: state.phase == Phase::Over,
                folded: s.in_hand && s.folded,
                out: s.stack == 0 && !(s.in_hand && state.phase == Phase::Betting),
                buzz: s.buzz,
            }),
        }
    }

    fn bot(state: &mut State, pid: &str) -> Option<Action> {
        let i = state.idx(pid)?;
        match state.phase {
            Phase::Over => None,
            Phase::Done => (state.seats[i].stack > 0 && !state.seats[i].ready).then_some(Action::Ready),
            Phase::Betting if state.to_act == Some(i) => Some(bot::decide(state, i)),
            Phase::Betting => None,
        }
    }
}

fn raise(state: &mut State, i: usize, to: u64) -> bool {
    if !state.can_raise(i) {
        return false;
    }
    let max = state.max_to(i);
    let full = state.current_bet + state.min_raise;
    if to <= state.current_bet || to > max || (to < full && to != max) {
        return false;
    }
    let was_bet = state.current_bet == 0;
    let s = &mut state.seats[i];
    let put = to - s.bet;
    s.stack -= put;
    s.committed += put;
    s.bet = to;
    s.acted = true;
    s.all_in = s.stack == 0;
    s.last = Some(if s.all_in { format!("All-in {to}") } else if was_bet { format!("Bet {to}") } else { format!("Raise to {to}") });
    let kind = if s.all_in { "allin" } else if was_bet { "bet" } else { "raise" };
    if to - state.current_bet >= state.min_raise {
        state.min_raise = to - state.current_bet;
        state.raises += 1;
        for (j, o) in state.seats.iter_mut().enumerate() {
            if j != i {
                o.acted = false;
            }
        }
    }
    state.current_bet = to;
    state.note(i, kind, to);
    true
}

// ------------------------------------------------------------------ views

#[derive(Clone, Debug, Serialize)]
pub struct PubSeat {
    pub stack: u64,
    pub bet: u64,
    pub committed: u64,
    pub in_hand: bool,
    pub folded: bool,
    pub all_in: bool,
    /// Out of chips (and not still in the hand).
    pub out: bool,
    pub place: Option<u32>,
    pub last: Option<String>,
    pub ready: bool,
    /// Chips this seat won in the hand just played.
    pub won: u64,
}

#[derive(Clone, Debug, Serialize)]
pub struct PubShown {
    pub hole: Vec<String>,
    pub best: Vec<String>,
    pub name: String,
    pub rank: u32,
}

#[derive(Clone, Debug, Serialize)]
pub struct PubPot {
    pub amount: u64,
    pub eligible: Vec<String>,
    pub winners: Vec<String>,
    pub hand: Option<String>,
}

#[derive(Clone, Debug, Serialize)]
pub struct PubResult {
    pub showdown: bool,
    pub pots: Vec<PubPot>,
    pub won: BTreeMap<String, u64>,
    /// Only the hands that reached a showdown.
    pub shown: BTreeMap<String, PubShown>,
    /// Seats in reveal order (left of the button first).
    pub reveal: Vec<String>,
}

#[derive(Clone, Debug, Serialize)]
pub struct Public {
    pub phase: Phase,
    pub street: u8,
    pub street_name: &'static str,
    pub hand_no: u32,
    pub game_no: u32,
    pub order: Vec<String>,
    pub seats: BTreeMap<String, PubSeat>,
    pub button: String,
    pub sb_pid: Option<String>,
    pub bb_pid: Option<String>,
    pub sb: u64,
    pub bb: u64,
    pub level: usize,
    /// Hands until the blinds go up, and to what.
    pub next_level_in: u32,
    pub next_blinds: (u64, u64),
    pub board: Vec<String>,
    pub runout_from: Option<usize>,
    /// Everything in the middle and in front of players.
    pub pot_total: u64,
    /// Pots from earlier streets (main pot first), during a hand.
    pub pots: Vec<PubPot>,
    pub to_act: Option<String>,
    pub current_bet: u64,
    pub last: Option<LastAction>,
    pub seq: u32,
    pub result: Option<PubResult>,
    /// Players the table waits for to deal the next hand.
    pub waiting: Vec<String>,
    pub winner: Option<String>,
}

#[derive(Clone, Debug, Serialize)]
pub struct Preset {
    pub label: String,
    pub to: u64,
}

#[derive(Clone, Debug, Serialize)]
pub struct Mine {
    pub me: String,
    /// Your two cards (empty when not dealt in).
    pub hole: Vec<String>,
    /// Your best hand so far.
    pub hand_name: Option<String>,
    pub stack: u64,
    pub my_bet: u64,
    pub my_turn: bool,
    pub to_call: u64,
    pub can_fold: bool,
    pub can_check: bool,
    pub can_call: bool,
    pub can_raise: bool,
    /// Raise-to range for the slider.
    pub min_to: u64,
    pub max_to: u64,
    pub presets: Vec<Preset>,
    pub can_ready: bool,
    pub can_rematch: bool,
    pub folded: bool,
    pub out: bool,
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

fn public(state: &State) -> Public {
    let won = state.result.as_ref().map(|r| r.won.clone()).unwrap_or_default();
    let seats = state
        .order
        .iter()
        .zip(&state.seats)
        .map(|(p, s)| {
            (
                p.clone(),
                PubSeat {
                    stack: s.stack,
                    bet: s.bet,
                    committed: s.committed,
                    in_hand: s.in_hand,
                    folded: s.in_hand && s.folded,
                    all_in: s.in_hand && s.all_in && !s.folded,
                    out: s.stack == 0 && !(s.in_hand && state.phase == Phase::Betting && !s.folded),
                    place: s.place,
                    last: s.last.clone(),
                    ready: s.ready,
                    won: won.get(p).copied().unwrap_or(0),
                },
            )
        })
        .collect();
    let pots = if state.phase == Phase::Betting {
        let prior: Vec<u64> = state.seats.iter().map(|s| s.committed - s.bet).collect();
        state
            .side_pots(&prior)
            .into_iter()
            .filter(|p| p.0 > 0)
            .map(|(amount, e)| PubPot {
                amount,
                eligible: e.iter().map(|&i| state.order[i].clone()).collect(),
                winners: vec![],
                hand: None,
            })
            .collect()
    } else {
        vec![]
    };
    let result = state.result.as_ref().map(|r| PubResult {
        showdown: r.showdown,
        pots: r
            .pots
            .iter()
            .map(|p| PubPot { amount: p.amount, eligible: p.eligible.clone(), winners: p.winners.clone(), hand: p.hand.clone() })
            .collect(),
        won: r.won.clone(),
        shown: r
            .shown
            .iter()
            .map(|(p, s)| {
                (p.clone(), PubShown { hole: names(&s.hole), best: names(&s.best), name: s.name.clone(), rank: category(s.score) })
            })
            .collect(),
        reveal: state.from_button().into_iter().map(|i| state.order[i].clone()).filter(|p| r.shown.contains_key(p)).collect(),
    });
    let into = state.hand_no.max(1) - 1;
    let level_hands = HANDS_PER_LEVEL - into % HANDS_PER_LEVEL;
    let waiting = if state.phase == Phase::Done {
        state.order.iter().zip(&state.seats).filter(|(_, s)| s.stack > 0 && !s.ready).map(|(p, _)| p.clone()).collect()
    } else {
        vec![]
    };
    Public {
        phase: state.phase,
        street: state.street,
        street_name: STREETS[state.street as usize],
        hand_no: state.hand_no,
        game_no: state.game_no,
        order: state.order.clone(),
        seats,
        button: state.order.get(state.button).cloned().unwrap_or_default(),
        sb_pid: state.sb_seat.map(|i| state.order[i].clone()),
        bb_pid: state.bb_seat.map(|i| state.order[i].clone()),
        sb: state.sb,
        bb: state.bb,
        level: state.level + 1,
        next_level_in: level_hands,
        next_blinds: blinds(state.level + 1),
        board: names(&state.board),
        runout_from: state.runout_from,
        pot_total: state.pot_total(),
        pots,
        to_act: state.to_act.map(|i| state.order[i].clone()),
        current_bet: state.current_bet,
        last: state.last.clone(),
        seq: state.seq,
        result,
        waiting,
        winner: state.winner.clone(),
    }
}

pub mod bot;

export_game!(TexasHoldem);

#[cfg(test)]
mod tests;
