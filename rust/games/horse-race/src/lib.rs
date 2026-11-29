//! Horse Race, the public-domain dice betting game (the "Pay Me" family).
//!
//! Rules played here:
//! - Eleven horses, numbered 2 to 12, race on lanes whose lengths follow the
//!   odds of two dice: 2 and 12 need 3 steps, 3 and 11 need 6, 4 and 10 need
//!   8, 5 and 9 need 11, 6 and 8 need 14, and 7 needs 17.
//! - Each race the 44 cards 2 to Queen of a standard deck are shuffled and
//!   dealt out as tickets, starting with the race's first roller (some
//!   players may get one more). Rank is the horse: 2 to 10, Jack = 11,
//!   Queen = 12. Tickets stay secret on their owner's phone.
//! - Scratching: players take turns rolling two dice. The first four
//!   different sums rolled scratch those horses, with penalties 1, 2, 3 and
//!   4 chips in the order they were scratched. Rolling an already scratched
//!   horse costs the roller that horse's penalty, paid into the pot.
//! - When the fourth horse is scratched, the tickets of scratched horses are
//!   worthless and go back to the deck.
//! - Racing: turns continue in order. Each roll moves that horse one step,
//!   or, for a scratched horse, the roller pays its penalty into the pot.
//! - The first horse to reach the end of its lane wins. The pot is split into
//!   four equal shares, one per ticket of the winning horse (all four are
//!   always dealt); whatever does not divide by four carries over to the
//!   next race.
//! - Everyone starts with 20 chips. You never pay more than you have: a
//!   broke player pays what they can and keeps playing their tickets.
//! - A game is 3, 5 or 10 races (the first player picks); the next race
//!   starts with the next player. Most chips after the last race wins (ties
//!   share the win).

use std::collections::BTreeMap;

use couchlink_core::{export_game, Game, Player, Rng};
use serde::{Deserialize, Serialize};

/// Steps to the finish for horses 2..=12.
pub const LANES: [u8; 11] = [3, 6, 8, 11, 14, 17, 14, 11, 8, 6, 3];
pub const RACES: [u8; 3] = [3, 5, 10];
pub const START_CHIPS: u32 = 20;
pub const SCRATCHES: usize = 4;
pub const DECK: u8 = 44;
const LOG_LEN: usize = 12;

pub fn lane(horse: u8) -> u8 {
    LANES[(horse - 2) as usize]
}

/// A card id 0..44: horse `id / 4 + 2`, suit `id % 4`.
pub fn horse_of(card: u8) -> u8 {
    card / 4 + 2
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum Phase {
    Setup,
    Scratch,
    Race,
    Result,
    Over,
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum Effect {
    /// A fresh sum during scratching: that horse is scratched.
    Scratch,
    /// A scratched horse: the roller pays its penalty.
    Pay,
    /// The horse moves one step.
    Step,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq, Default)]
pub struct Seat {
    pub chips: u32,
    /// Card ids, secret.
    pub tickets: Vec<u8>,
    /// Scratched tickets returned this race (secret, phone only).
    pub returned: Vec<u8>,
    pub won: u32,
    pub paid: u32,
}

/// Chips one player paid (or won), with the tickets involved.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct Payment {
    pub pid: String,
    pub tickets: u8,
    pub amount: u32,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct Win {
    pub horse: u8,
    /// The pot that was split.
    pub pot: u32,
    /// Chips per winning ticket.
    pub share: u32,
    /// Left in the pot for the next race.
    pub carry: u32,
    pub payouts: Vec<Payment>,
    /// The last race of the game.
    pub last: bool,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(tag = "type", rename_all = "lowercase")]
pub enum Event {
    /// A race begins: tickets are dealt.
    Deal { seq: u32, race: u32, first: String },
    Roll {
        seq: u32,
        by: String,
        dice: [u8; 2],
        horse: u8,
        effect: Effect,
        /// Scratch rank of the horse (1..=4) for Scratch and Pay.
        rank: u8,
        /// The horse's new position (Step).
        pos: u8,
        /// What the roller owed and actually paid (Pay).
        owed: u32,
        paid: u32,
        /// The pot after this roll, before any payout.
        pot: u32,
        win: Option<Win>,
    },
}

impl Event {
    pub fn seq(&self) -> u32 {
        match self {
            Event::Deal { seq, .. } | Event::Roll { seq, .. } => *seq,
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct RaceResult {
    pub race: u32,
    pub horse: u8,
    pub pot: u32,
    pub payouts: Vec<Payment>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct State {
    pub phase: Phase,
    pub order: Vec<String>,
    pub host: String,
    /// Races in this game: 3, 5 or 10.
    pub races: u8,
    /// Current race, 1-based (0 before the first).
    pub race: u32,
    pub turn: usize,
    /// Steps taken by horses 2..=12.
    pub pos: [u8; 11],
    /// Scratched horses in scratch order (penalty = index + 1).
    pub scratched: Vec<u8>,
    pub pot: u32,
    pub seats: BTreeMap<String, Seat>,
    pub history: Vec<RaceResult>,
    pub log: Vec<Event>,
    pub seq: u32,
    pub game: u32,
    pub rng: Rng,
}

impl State {
    fn current(&self) -> &str {
        &self.order[self.turn]
    }

    fn next_seq(&mut self) -> u32 {
        self.seq += 1;
        self.seq
    }

    fn push(&mut self, e: Event) {
        self.log.push(e);
        if self.log.len() > LOG_LEN {
            self.log.remove(0);
        }
    }

    pub fn rank_of(&self, horse: u8) -> u8 {
        self.scratched.iter().position(|&h| h == horse).map_or(0, |i| i as u8 + 1)
    }

    /// Takes up to `owed` chips from pid into the pot; returns what was paid.
    fn pay(&mut self, pid: &str, owed: u32) -> u32 {
        let seat = self.seats.get_mut(pid).unwrap();
        let paid = owed.min(seat.chips);
        seat.chips -= paid;
        seat.paid += paid;
        self.pot += paid;
        paid
    }

    fn new_game(&mut self) {
        for seat in self.seats.values_mut() {
            *seat = Seat { chips: START_CHIPS, ..Seat::default() };
        }
        self.race = 0;
        self.pot = 0;
        self.history.clear();
        self.log.clear();
        self.pos = [0; 11];
        self.scratched.clear();
    }

    fn begin_race(&mut self) {
        self.race += 1;
        let n = self.order.len();
        let first = (self.race as usize - 1) % n;
        self.pos = [0; 11];
        self.scratched.clear();
        let mut deck: Vec<u8> = (0..DECK).collect();
        self.rng.shuffle(&mut deck);
        for seat in self.seats.values_mut() {
            seat.tickets.clear();
            seat.returned.clear();
        }
        for (i, card) in deck.into_iter().enumerate() {
            let pid = self.order[(first + i) % n].clone();
            self.seats.get_mut(&pid).unwrap().tickets.push(card);
        }
        for seat in self.seats.values_mut() {
            seat.tickets.sort_unstable();
        }
        self.turn = first;
        self.phase = Phase::Scratch;
        let seq = self.next_seq();
        let first = self.order[first].clone();
        let race = self.race;
        self.push(Event::Deal { seq, race, first });
    }

    fn roll(&mut self, pid: &str) {
        let dice = [self.rng.d6(), self.rng.d6()];
        let horse = dice[0] + dice[1];
        let (mut effect, mut rank, mut pos, mut owed, mut paid) = (Effect::Step, 0, 0, 0, 0);
        let mut win = None;
        let r = self.rank_of(horse);
        if r > 0 {
            effect = Effect::Pay;
            rank = r;
            owed = r as u32;
            paid = self.pay(pid, owed);
        } else if self.phase == Phase::Scratch {
            effect = Effect::Scratch;
            self.scratched.push(horse);
            rank = self.scratched.len() as u8;
            if self.scratched.len() == SCRATCHES {
                self.return_scratched();
                self.phase = Phase::Race;
            }
        } else {
            let i = (horse - 2) as usize;
            self.pos[i] += 1;
            pos = self.pos[i];
            if pos == lane(horse) {
                win = Some(self.settle(horse));
            }
        }
        let pot = win.as_ref().map_or(self.pot, |w| w.pot);
        let seq = self.next_seq();
        self.push(Event::Roll { seq, by: pid.into(), dice, horse, effect, rank, pos, owed, paid, pot, win });
        if matches!(self.phase, Phase::Scratch | Phase::Race) {
            self.turn = (self.turn + 1) % self.order.len();
        }
    }

    /// Tickets of scratched horses are worthless: they go back to the deck.
    fn return_scratched(&mut self) {
        let scratched = self.scratched.clone();
        for seat in self.seats.values_mut() {
            let (dead, keep): (Vec<u8>, Vec<u8>) = seat.tickets.iter().partition(|&&c| scratched.contains(&horse_of(c)));
            seat.tickets = keep;
            seat.returned = dead;
        }
    }

    fn settle(&mut self, horse: u8) -> Win {
        let pot = self.pot;
        let share = pot / 4;
        let mut payouts = vec![];
        for pid in self.order.clone() {
            let seat = self.seats.get_mut(&pid).unwrap();
            let n = seat.tickets.iter().filter(|&&c| horse_of(c) == horse).count() as u32;
            if n > 0 {
                seat.chips += share * n;
                seat.won += share * n;
                payouts.push(Payment { pid, tickets: n as u8, amount: share * n });
            }
        }
        let paid: u32 = payouts.iter().map(|p| p.amount).sum();
        self.pot = pot - paid;
        let last = self.race >= self.races as u32;
        self.history.push(RaceResult { race: self.race, horse, pot, payouts: payouts.clone() });
        self.phase = if last { Phase::Over } else { Phase::Result };
        Win { horse, pot, share, carry: self.pot, payouts, last }
    }

    /// The players with the most chips (several on a tie).
    pub fn leaders(&self) -> Vec<String> {
        let best = self.seats.values().map(|s| s.chips).max().unwrap_or(0);
        self.order.iter().filter(|p| self.seats[*p].chips == best).cloned().collect()
    }
}

// ---------------------------------------------------------------- actions

#[derive(Clone, Debug, Deserialize)]
#[serde(tag = "type", rename_all = "lowercase")]
pub enum Action {
    /// Host, before the game: how many races.
    Config { races: u8 },
    /// Host: start the first race.
    Start,
    /// Current player: roll the dice.
    Roll,
    /// Anyone, between races: start the next race.
    Next,
    /// Anyone, after the game: same number of races, fresh chips.
    Rematch,
    /// Host, after the game: back to the options.
    Settings,
}

pub struct HorseRace;

impl Game for HorseRace {
    type State = State;
    type Action = Action;
    type Public = Public;
    type Private = Private;

    fn setup(players: &[Player], seed: u64) -> State {
        let order: Vec<String> = players.iter().map(|p| p.pid.clone()).collect();
        let mut s = State {
            phase: Phase::Setup,
            host: order.first().cloned().unwrap_or_default(),
            seats: order.iter().map(|p| (p.clone(), Seat::default())).collect(),
            order,
            races: 5,
            race: 0,
            turn: 0,
            pos: [0; 11],
            scratched: vec![],
            pot: 0,
            history: vec![],
            log: vec![],
            seq: 0,
            game: 1,
            rng: Rng::new(seed),
        };
        s.new_game();
        s
    }

    fn action(s: &mut State, pid: &str, a: Action) {
        if !s.seats.contains_key(pid) || s.order.is_empty() {
            return;
        }
        let host = s.host == pid;
        match (s.phase, a) {
            (Phase::Setup, Action::Config { races }) if host && RACES.contains(&races) => s.races = races,
            (Phase::Setup, Action::Start) if host => {
                s.new_game();
                s.begin_race();
            }
            (Phase::Scratch | Phase::Race, Action::Roll) if s.current() == pid => s.roll(pid),
            (Phase::Result, Action::Next) => s.begin_race(),
            (Phase::Over, Action::Rematch) => {
                s.game += 1;
                s.new_game();
                s.begin_race();
            }
            (Phase::Over, Action::Settings) if host => {
                s.game += 1;
                s.new_game();
                s.phase = Phase::Setup;
            }
            _ => {}
        }
    }

    const BOTS: bool = true;

    /// Bots only roll (and pay). A bot in the host seat starts the game and
    /// the next race; after the last race the people choose what comes next.
    fn bot(s: &mut State, pid: &str) -> Option<Action> {
        if !s.seats.contains_key(pid) {
            return None;
        }
        match s.phase {
            Phase::Setup if s.host == pid => Some(Action::Start),
            Phase::Scratch | Phase::Race if s.current() == pid => Some(Action::Roll),
            Phase::Result if s.host == pid => Some(Action::Next),
            _ => None,
        }
    }

    fn public_view(s: &State) -> Public {
        Public {
            phase: s.phase,
            order: s.order.clone(),
            host: s.host.clone(),
            turn: if matches!(s.phase, Phase::Scratch | Phase::Race) { s.order.get(s.turn).cloned().unwrap_or_default() } else { String::new() },
            races: s.races,
            race: s.race,
            horses: (2..=12u8)
                .map(|h| HorseView { n: h, len: lane(h), pos: s.pos[(h - 2) as usize], scratch: s.rank_of(h) })
                .collect(),
            scratched: s.scratched.clone(),
            pot: s.pot,
            seats: s
                .seats
                .iter()
                .map(|(p, x)| (p.clone(), PublicSeat { chips: x.chips, tickets: x.tickets.len() as u8, won: x.won, paid: x.paid }))
                .collect(),
            history: s.history.clone(),
            leaders: if s.phase == Phase::Over { s.leaders() } else { vec![] },
            log: s.log.clone(),
            seq: s.seq,
            game: s.game,
        }
    }

    fn private_view(s: &State, pid: &str) -> Private {
        let public = Self::public_view(s);
        let Some(seat) = s.seats.get(pid) else {
            return Private { public, spectator: true, mine: None };
        };
        let my_turn = matches!(s.phase, Phase::Scratch | Phase::Race) && s.current() == pid;
        Private {
            public,
            spectator: false,
            mine: Some(Mine {
                me: pid.into(),
                is_host: s.host == pid,
                my_turn,
                can_roll: my_turn,
                can_next: s.phase == Phase::Result,
                chips: seat.chips,
                tickets: seat.tickets.clone(),
                returned: seat.returned.clone(),
            }),
        }
    }
}

// ------------------------------------------------------------------ views

#[derive(Clone, Debug, Serialize)]
pub struct HorseView {
    pub n: u8,
    pub len: u8,
    pub pos: u8,
    /// Scratch rank (penalty) 1..=4, or 0 when running.
    pub scratch: u8,
}

#[derive(Clone, Debug, Serialize)]
pub struct PublicSeat {
    pub chips: u32,
    /// How many tickets (the cards themselves stay on the phone).
    pub tickets: u8,
    pub won: u32,
    pub paid: u32,
}

#[derive(Clone, Debug, Serialize)]
pub struct Public {
    pub phase: Phase,
    pub order: Vec<String>,
    pub host: String,
    pub turn: String,
    pub races: u8,
    pub race: u32,
    pub horses: Vec<HorseView>,
    pub scratched: Vec<u8>,
    pub pot: u32,
    pub seats: BTreeMap<String, PublicSeat>,
    pub history: Vec<RaceResult>,
    pub leaders: Vec<String>,
    pub log: Vec<Event>,
    pub seq: u32,
    pub game: u32,
}

#[derive(Clone, Debug, Serialize)]
pub struct Mine {
    pub me: String,
    pub is_host: bool,
    pub my_turn: bool,
    pub can_roll: bool,
    pub can_next: bool,
    pub chips: u32,
    /// My cards (ids 0..44: horse id/4+2, suit id%4).
    pub tickets: Vec<u8>,
    pub returned: Vec<u8>,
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

export_game!(HorseRace);

#[cfg(test)]
mod tests {
    use super::*;
    use couchlink_core::{bot_playout, json_action, json_bot_step, json_private_view, json_public_view, json_setup, players};
    use serde_json::{json, Value};

    fn act(s: &mut State, pid: &str, a: Value) {
        HorseRace::action(s, pid, serde_json::from_value(a).unwrap());
    }

    fn started(n: usize, seed: u64) -> State {
        let mut s = HorseRace::setup(&players(n), seed);
        act(&mut s, "a", json!({"type": "start"}));
        s
    }

    fn roll_cur(s: &mut State) {
        let cur = s.order[s.turn].clone();
        act(s, &cur, json!({"type": "roll"}));
    }

    fn last_roll(s: &State) -> Event {
        s.log.iter().rev().find(|e| matches!(e, Event::Roll { .. })).cloned().unwrap()
    }

    /// Chips in hands plus the pot never change.
    fn total(s: &State) -> u32 {
        s.seats.values().map(|x| x.chips).sum::<u32>() + s.pot
    }

    /// Rigs the next roll's dice sum by trying seeds for the rng.
    fn rig_next(s: &mut State, sum: u8) {
        for k in 0.. {
            let mut r = Rng::new(k);
            if r.d6() + r.d6() == sum {
                s.rng = Rng::new(k);
                return;
            }
        }
    }

    #[test]
    fn lanes_follow_the_odds() {
        assert_eq!(lane(7), 17);
        assert_eq!(lane(2), lane(12));
        for h in 2..=6u8 {
            assert!(lane(h) < lane(h + 1));
            assert_eq!(lane(h), lane(14 - h));
        }
        assert_eq!(horse_of(0), 2);
        assert_eq!(horse_of(43), 12);
    }

    #[test]
    fn setup_and_start_deal_every_ticket() {
        let s = HorseRace::setup(&players(3), 1);
        assert_eq!(s.phase, Phase::Setup);
        assert_eq!(s.races, 5);
        assert!(s.seats.values().all(|x| x.chips == START_CHIPS && x.tickets.is_empty()));
        for n in 2..=8 {
            let s = started(n, 7);
            assert_eq!(s.phase, Phase::Scratch);
            assert_eq!(s.race, 1);
            let mut all: Vec<u8> = s.seats.values().flat_map(|x| x.tickets.clone()).collect();
            all.sort();
            assert_eq!(all, (0..DECK).collect::<Vec<_>>());
            let counts: Vec<usize> = s.order.iter().map(|p| s.seats[p].tickets.len()).collect();
            let (mx, mn) = (*counts.iter().max().unwrap(), *counts.iter().min().unwrap());
            assert!(mx - mn <= 1, "{counts:?}");
            assert_eq!(counts[0], mx, "dealing starts with the first roller");
            assert!(matches!(&s.log[0], Event::Deal { race: 1, first, .. } if first == "a"));
        }
    }

    #[test]
    fn only_the_host_configures_and_starts() {
        let mut s = HorseRace::setup(&players(3), 1);
        act(&mut s, "b", json!({"type": "config", "races": 3}));
        act(&mut s, "a", json!({"type": "config", "races": 4}));
        assert_eq!(s.races, 5);
        act(&mut s, "a", json!({"type": "config", "races": 10}));
        assert_eq!(s.races, 10);
        act(&mut s, "b", json!({"type": "start"}));
        assert_eq!(s.phase, Phase::Setup);
        act(&mut s, "a", json!({"type": "roll"}));
        assert!(s.log.is_empty());
        act(&mut s, "a", json!({"type": "start"}));
        assert_eq!(s.phase, Phase::Scratch);
        act(&mut s, "a", json!({"type": "config", "races": 3}));
        assert_eq!(s.races, 10);
    }

    #[test]
    fn out_of_turn_and_out_of_phase_change_nothing() {
        let mut s = started(3, 2);
        let seq = s.seq;
        act(&mut s, "b", json!({"type": "roll"}));
        act(&mut s, "zz", json!({"type": "roll"}));
        act(&mut s, "a", json!({"type": "next"}));
        act(&mut s, "a", json!({"type": "rematch"}));
        assert_eq!(s.seq, seq);
        assert_eq!(s.turn, 0);
    }

    #[test]
    fn scratching_ranks_penalties_and_returns_tickets() {
        let mut s = started(3, 3);
        let before = total(&s);
        rig_next(&mut s, 7);
        roll_cur(&mut s);
        assert_eq!(s.scratched, vec![7]);
        assert_eq!(s.turn, 1);
        // Rolling 7 again during scratching: the roller pays 1.
        rig_next(&mut s, 7);
        roll_cur(&mut s);
        assert_eq!(s.seats["b"].chips, START_CHIPS - 1);
        assert_eq!(s.pot, 1);
        assert!(matches!(last_roll(&s), Event::Roll { effect: Effect::Pay, rank: 1, paid: 1, .. }));
        for (i, h) in [2u8, 12, 6].into_iter().enumerate() {
            rig_next(&mut s, h);
            roll_cur(&mut s);
            assert_eq!(s.rank_of(h), i as u8 + 2);
        }
        assert_eq!(s.phase, Phase::Race);
        assert_eq!(s.pot, 1, "returning scratched tickets costs nothing");
        assert_eq!(s.seats.values().map(|x| x.returned.len()).sum::<usize>(), 16);
        assert!(s.seats.values().all(|x| x.tickets.iter().all(|&c| s.rank_of(horse_of(c)) == 0)));
        assert_eq!(s.seats.values().map(|x| x.tickets.len()).sum::<usize>(), 28);
        assert_eq!(total(&s), before);
    }

    #[test]
    fn racing_moves_horses_and_scratched_rolls_pay() {
        let mut s = started(2, 4);
        for h in [2u8, 3, 4, 5] {
            rig_next(&mut s, h);
            roll_cur(&mut s);
        }
        assert_eq!(s.phase, Phase::Race);
        let pot = s.pot;
        rig_next(&mut s, 8);
        roll_cur(&mut s);
        assert_eq!(s.pos[6], 1);
        assert!(matches!(last_roll(&s), Event::Roll { effect: Effect::Step, pos: 1, horse: 8, .. }));
        let cur = s.order[s.turn].clone();
        let chips = s.seats[&cur].chips;
        rig_next(&mut s, 5);
        roll_cur(&mut s);
        assert_eq!(s.seats[&cur].chips, chips.saturating_sub(4));
        assert_eq!(s.pot, pot + chips.min(4));
    }

    #[test]
    fn broke_players_pay_what_they_can() {
        let mut s = started(2, 5);
        rig_next(&mut s, 9);
        roll_cur(&mut s);
        s.seats.get_mut("b").unwrap().chips = 0;
        rig_next(&mut s, 9);
        roll_cur(&mut s);
        assert!(matches!(last_roll(&s), Event::Roll { effect: Effect::Pay, owed: 1, paid: 0, .. }));
        assert_eq!(s.seats["b"].chips, 0);
    }

    #[test]
    fn winning_horse_splits_the_pot_per_ticket() {
        let mut s = started(3, 6);
        for h in [6u8, 7, 8, 9] {
            rig_next(&mut s, h);
            roll_cur(&mut s);
        }
        s.pot = 23;
        s.pos[0] = 2; // horse 2 is one step from home
        let holders: BTreeMap<String, u32> = s
            .order
            .iter()
            .map(|p| (p.clone(), s.seats[p].tickets.iter().filter(|&&c| horse_of(c) == 2).count() as u32))
            .collect();
        let chips: BTreeMap<String, u32> = s.seats.iter().map(|(p, x)| (p.clone(), x.chips)).collect();
        rig_next(&mut s, 2);
        roll_cur(&mut s);
        assert_eq!(s.phase, Phase::Result);
        let Event::Roll { win: Some(w), .. } = last_roll(&s) else { panic!() };
        assert_eq!((w.horse, w.pot, w.share, w.carry), (2, 23, 5, 3));
        assert_eq!(s.pot, 3);
        for (p, n) in holders {
            assert_eq!(s.seats[&p].chips, chips[&p] + 5 * n);
        }
        assert_eq!(s.history.len(), 1);
        // Rolling is over; anyone starts the next race, the next player first.
        roll_cur(&mut s);
        assert_eq!(s.phase, Phase::Result);
        act(&mut s, "c", json!({"type": "next"}));
        assert_eq!(s.phase, Phase::Scratch);
        assert_eq!(s.race, 2);
        assert_eq!(s.order[s.turn], "b");
        assert_eq!(s.pot, 3, "the remainder carries over");
        assert!(s.pos.iter().all(|&p| p == 0) && s.scratched.is_empty());
    }

    #[test]
    fn whole_games_end_with_the_richest_and_rematch() {
        for &races in &RACES {
            let mut s = HorseRace::setup(&players(4), races as u64);
            act(&mut s, "a", json!({"type": "config", "races": races}));
            act(&mut s, "a", json!({"type": "start"}));
            let t0 = total(&s);
            let mut steps = 0;
            while s.phase != Phase::Over {
                if s.phase == Phase::Result {
                    act(&mut s, "b", json!({"type": "next"}));
                } else {
                    roll_cur(&mut s);
                }
                assert_eq!(total(&s), t0, "chips are conserved");
                steps += 1;
                assert!(steps < 20_000);
            }
            assert_eq!(s.history.len(), races as usize);
            let best = s.seats.values().map(|x| x.chips).max().unwrap();
            let v = serde_json::to_value(HorseRace::public_view(&s)).unwrap();
            let leaders: Vec<String> = serde_json::from_value(v["leaders"].clone()).unwrap();
            assert!(!leaders.is_empty() && leaders.iter().all(|p| s.seats[p].chips == best));
            let seq = s.seq;
            act(&mut s, "c", json!({"type": "rematch"}));
            assert_eq!(s.phase, Phase::Scratch);
            assert_eq!((s.race, s.pot, s.game), (1, 0, 2));
            assert!(s.seats.values().all(|x| x.chips == START_CHIPS));
            assert!(s.seq > seq);
            while s.phase != Phase::Over {
                if s.phase == Phase::Result { act(&mut s, "a", json!({"type": "next"})) } else { roll_cur(&mut s) }
            }
            act(&mut s, "b", json!({"type": "settings"}));
            assert_eq!(s.phase, Phase::Over);
            act(&mut s, "a", json!({"type": "settings"}));
            assert_eq!(s.phase, Phase::Setup);
            assert_eq!(s.races, races);
        }
    }

    #[test]
    fn public_view_holds_no_hidden_information() {
        let mut s = started(3, 8);
        for _ in 0..12 {
            roll_cur(&mut s);
        }
        let v = serde_json::to_value(HorseRace::public_view(&s)).unwrap();
        let text = v.to_string();
        assert!(v.get("rng").is_none());
        assert!(!text.contains("returned") && !text.contains("can_roll"));
        for seat in v["seats"].as_object().unwrap().values() {
            assert!(seat["tickets"].is_u64(), "only a count of tickets");
        }
        let n: u64 = v["seats"].as_object().unwrap().values().map(|x| x["tickets"].as_u64().unwrap()).sum();
        assert_eq!(n as usize, s.seats.values().map(|x| x.tickets.len()).sum::<usize>());
        let rng = serde_json::to_value(&s.rng).unwrap()["s"].to_string();
        assert!(!text.contains(&rng));
    }

    #[test]
    fn private_view_shows_only_my_tickets() {
        let s = started(3, 9);
        let a = serde_json::to_value(HorseRace::private_view(&s, "a")).unwrap();
        assert_eq!(a["me"], "a");
        assert_eq!(a["can_roll"], true);
        assert_eq!(a["is_host"], true);
        let mine: Vec<u8> = serde_json::from_value(a["tickets"].clone()).unwrap();
        assert_eq!(mine, s.seats["a"].tickets);
        assert!(a["seats"]["b"]["tickets"].is_u64());
        let b = serde_json::to_value(HorseRace::private_view(&s, "b")).unwrap();
        assert_eq!(b["can_roll"], false);
        let z = serde_json::to_value(HorseRace::private_view(&s, "zz")).unwrap();
        assert_eq!(z["spectator"], true);
        assert!(z.get("me").is_none() && z.get("tickets").is_none());
    }

    #[test]
    fn json_bridge_round_trip() {
        let st = json_setup::<HorseRace>(r#"[{"pid":"a","name":"A"},{"pid":"b"}]"#, 3).unwrap();
        let st = json_action::<HorseRace>(&st, "a", r#"{"type":"config","races":3}"#).unwrap();
        let st = json_action::<HorseRace>(&st, "a", r#"{"type":"start"}"#).unwrap();
        let st = json_action::<HorseRace>(&st, "a", r#"{"type":"roll"}"#).unwrap();
        assert!(json_action::<HorseRace>(&st, "a", r#"{"type":"bogus"}"#).is_err());
        let state: State = serde_json::from_str(&st).unwrap();
        assert_eq!(serde_json::to_string(&state).unwrap(), st);
        let pv: Value = serde_json::from_str(&json_public_view::<HorseRace>(&st).unwrap()).unwrap();
        assert_eq!(pv["phase"], "scratch");
        assert_eq!(pv["races"], 3);
        assert_eq!(pv["log"][1]["type"], "roll");
        assert_eq!(pv["horses"].as_array().unwrap().len(), 11);
        let me: Value = serde_json::from_str(&json_private_view::<HorseRace>(&st, "b").unwrap()).unwrap();
        assert_eq!(me["me"], "b");
    }

    // ---- bots

    #[test]
    fn bots_play_whole_games_at_every_table_size() {
        for n in 2..=8 {
            for seed in 0..6 {
                let mut s = HorseRace::setup(&players(n), seed);
                let pids = s.order.clone();
                let t0 = START_CHIPS * n as u32;
                let steps = bot_playout::<HorseRace>(&mut s, &pids, 50_000);
                assert_eq!(s.phase, Phase::Over, "n {n} seed {seed}: stalled after {steps}");
                assert_eq!(s.history.len(), 5);
                assert_eq!(total(&s), t0);
                for p in &pids {
                    assert!(HorseRace::bot(&mut s, p).is_none(), "people pick the rematch");
                }
            }
        }
    }

    #[test]
    fn bot_never_returns_a_no_op() {
        let mut s = HorseRace::setup(&players(4), 11);
        let pids = s.order.clone();
        for _ in 0..3000 {
            let mut acted = false;
            for p in &pids {
                let before = serde_json::to_string(&s).unwrap();
                if HorseRace::bot(&mut s.clone(), p).is_some() {
                    let next = json_bot_step::<HorseRace>(&before, p).unwrap();
                    assert!(next.is_some(), "bot {p} returned a no-op in {:?}", s.phase);
                    s = serde_json::from_str(&next.unwrap()).unwrap();
                    acted = true;
                }
            }
            if !acted {
                break;
            }
        }
        assert_eq!(s.phase, Phase::Over);
    }

    #[test]
    fn only_host_bot_starts_and_advances() {
        let mut s = HorseRace::setup(&players(3), 1);
        assert!(HorseRace::bot(&mut s, "b").is_none());
        assert!(HorseRace::bot(&mut s, "zz").is_none());
        assert!(matches!(HorseRace::bot(&mut s, "a"), Some(Action::Start)));
        act(&mut s, "a", json!({"type": "start"}));
        assert!(HorseRace::bot(&mut s, "b").is_none());
        assert!(matches!(HorseRace::bot(&mut s, "a"), Some(Action::Roll)));
        s.phase = Phase::Result;
        assert!(HorseRace::bot(&mut s, "b").is_none());
        assert!(matches!(HorseRace::bot(&mut s, "a"), Some(Action::Next)));
    }
}
