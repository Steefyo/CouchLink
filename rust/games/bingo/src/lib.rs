//! Bingo, 75-ball (US): 5x5 cards with a free centre, columns B 1-15,
//! I 16-30, N 31-45, G 46-60, O 61-75.
//!
//! A round has two prizes: first a line (any row, column or diagonal), then
//! a full house (the whole card). The caller (the first seat) draws each
//! ball. Players daub their own cards and claim; a valid claim freezes the
//! game while the main screen checks the card, then the caller continues. A false
//! claim benches the claimer for the next three balls.
//!
//! The main screen sees the called balls only: the ball order stays hidden, and a
//! card becomes public only when it is claimed.

use std::collections::BTreeMap;

use couchlink_core::{export_game, Game, Player, Rng};
use serde::{Deserialize, Serialize};

pub const BALLS: usize = 75;
pub const FREE: usize = 12;
/// Balls a false claimer has to wait before claiming again.
pub const BENCH: usize = 3;
/// Bot caller: ticks it waits after a ball, and while the main screen checks a card.
const WAIT_CALL: u32 = 2;
const WAIT_CHECK: u32 = 3;

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum Phase {
    /// Balls are being called.
    Play,
    /// A valid claim froze the game; the caller continues.
    Check,
    Over,
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum Prize {
    Line,
    House,
}

impl Prize {
    fn points(self) -> u32 {
        match self {
            Prize::Line => 1,
            Prize::House => 2,
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct Card {
    /// 25 numbers, row by row; the free centre is 0.
    pub cells: Vec<u8>,
    /// Marked by the player (the centre is always marked).
    pub daubed: Vec<bool>,
}

impl Card {
    fn new(cells: Vec<u8>) -> Self {
        let mut daubed = vec![false; 25];
        daubed[FREE] = true;
        Card { cells, daubed }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Seat {
    pub cards: Vec<Card>,
    /// Daub called numbers automatically.
    pub auto: bool,
    /// Run by the main screen (set by the bot's first action, or a lobby bot).
    pub robot: bool,
    /// May claim again once this many balls are drawn.
    pub bench: usize,
    /// Bumped on a winning claim (phone vibrates).
    pub buzz: u32,
    /// Bumped on a false claim (phone buzzes).
    pub oops: u32,
    /// Points over all rounds: a line is 1, a full house 2.
    pub score: u32,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct Win {
    pub pid: String,
    pub prize: Prize,
    pub card: usize,
    pub cells: Vec<u8>,
    /// Marked cells (daubed and called) at the moment of the claim.
    pub marked: Vec<bool>,
    /// The winning cells.
    pub line: Vec<usize>,
    /// How many balls had been drawn.
    pub ball: usize,
}

/// The latest claim, true or false. The claimed card is public from then on.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct Claim {
    pub seq: u32,
    pub pid: String,
    pub ok: bool,
    pub prize: Prize,
    pub card: usize,
    pub cells: Vec<u8>,
    pub marked: Vec<bool>,
    /// The winning cells, or for a false claim the closest pattern.
    pub line: Vec<usize>,
    pub ball: usize,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct State {
    pub order: Vec<String>,
    /// Who draws the balls: the first seat.
    pub caller: String,
    pub phase: Phase,
    pub prize: Prize,
    /// The whole ball order (secret); `deck[..drawn]` are the called balls.
    pub deck: Vec<u8>,
    pub drawn: usize,
    /// Bot caller pacing.
    pub wait: u32,
    pub seats: BTreeMap<String, Seat>,
    pub winners: Vec<Win>,
    pub claim: Option<Claim>,
    pub seq: u32,
    pub round: u32,
    pub rng: Rng,
}

impl State {
    pub fn called(&self) -> &[u8] {
        &self.deck[..self.drawn]
    }
    fn is_called(&self, n: u8) -> bool {
        self.called().contains(&n)
    }
    fn won_prize(&self, pid: &str) -> bool {
        self.winners.iter().any(|w| w.pid == pid && w.prize == self.prize)
    }
    fn can_claim(&self, pid: &str) -> bool {
        let Some(seat) = self.seats.get(pid) else { return false };
        matches!(self.phase, Phase::Play | Phase::Check) && self.drawn >= seat.bench && self.drawn > 0 && !self.won_prize(pid)
    }
    fn marked(&self, card: &Card) -> Vec<bool> {
        marked(card, self.called())
    }
    /// The first card of `pid` that wins the current prize: (card, cells).
    fn winning(&self, pid: &str) -> Option<(usize, Vec<usize>)> {
        let seat = self.seats.get(pid)?;
        seat.cards.iter().enumerate().find_map(|(i, c)| find_win(self.prize, &self.marked(c)).map(|l| (i, l)))
    }
}

// ------------------------------------------------------------------ rules

/// Column letter for a ball.
pub fn letter(n: u8) -> char {
    ['B', 'I', 'N', 'G', 'O'][((n.max(1) - 1) / 15).min(4) as usize]
}

/// The 12 lines: 5 rows, 5 columns, 2 diagonals.
pub fn lines() -> Vec<[usize; 5]> {
    let mut v = Vec::new();
    for r in 0..5 {
        v.push([r * 5, r * 5 + 1, r * 5 + 2, r * 5 + 3, r * 5 + 4]);
    }
    for c in 0..5 {
        v.push([c, c + 5, c + 10, c + 15, c + 20]);
    }
    v.push([0, 6, 12, 18, 24]);
    v.push([4, 8, 12, 16, 20]);
    v
}

/// A random card: each column holds 5 different numbers from its range.
pub fn random_card(rng: &mut Rng) -> Vec<u8> {
    let mut cells = vec![0u8; 25];
    for c in 0..5 {
        let mut pool: Vec<u8> = (1..=15).map(|k| (c * 15 + k) as u8).collect();
        rng.shuffle(&mut pool);
        for r in 0..5 {
            cells[r * 5 + c] = pool[r];
        }
    }
    cells[FREE] = 0;
    cells
}

/// A card no other card on the table already has.
fn fresh_card(rng: &mut Rng, taken: &[Vec<u8>]) -> Vec<u8> {
    loop {
        let c = random_card(rng);
        if !taken.contains(&c) {
            return c;
        }
    }
}

fn all_cells(seats: &BTreeMap<String, Seat>) -> Vec<Vec<u8>> {
    seats.values().flat_map(|s| s.cards.iter().map(|c| c.cells.clone())).collect()
}

/// Cells that count: daubed and actually called (the centre always).
pub fn marked(card: &Card, called: &[u8]) -> Vec<bool> {
    (0..25).map(|i| i == FREE || (card.daubed[i] && called.contains(&card.cells[i]))).collect()
}

/// The cells that win `prize` on a card with these marks.
pub fn find_win(prize: Prize, marked: &[bool]) -> Option<Vec<usize>> {
    match prize {
        Prize::Line => lines().into_iter().find(|l| l.iter().all(|&i| marked[i])).map(|l| l.to_vec()),
        Prize::House => marked.iter().all(|&m| m).then(|| (0..25).collect()),
    }
}

/// The pattern closest to `prize` and how many cells it still needs.
pub fn nearest(prize: Prize, marked: &[bool]) -> (Vec<usize>, usize) {
    let need = |l: &[usize]| l.iter().filter(|&&i| !marked[i]).count();
    match prize {
        Prize::Line => {
            let l = lines().into_iter().min_by_key(|l| need(l)).unwrap();
            (l.to_vec(), need(&l))
        }
        Prize::House => {
            let l: Vec<usize> = (0..25).collect();
            let n = need(&l);
            (l, n)
        }
    }
}

/// Numbers still to be called before this card wins `prize`.
pub fn to_go(prize: Prize, cells: &[u8], called: &[u8]) -> usize {
    let m: Vec<bool> = (0..25).map(|i| i == FREE || called.contains(&cells[i])).collect();
    nearest(prize, &m).1
}

fn shuffled_deck(rng: &mut Rng) -> Vec<u8> {
    let mut d: Vec<u8> = (1..=BALLS as u8).collect();
    rng.shuffle(&mut d);
    d
}

fn auto_daub(state: &mut State, pid: &str) {
    let called: Vec<u8> = state.called().to_vec();
    if let Some(seat) = state.seats.get_mut(pid) {
        for card in &mut seat.cards {
            for i in 0..25 {
                if i != FREE && called.contains(&card.cells[i]) {
                    card.daubed[i] = true;
                }
            }
        }
    }
}

#[derive(Clone, Debug, Deserialize)]
#[serde(tag = "type", rename_all = "lowercase")]
pub enum Action {
    /// The caller draws the next ball.
    Call,
    /// Mark or unmark a called number on one of your cards.
    Daub { card: usize, i: usize },
    /// Daub called numbers for you.
    Auto { on: bool },
    /// BINGO!
    Claim,
    /// Play with one or two cards (before the first ball).
    Cards { n: usize },
    /// The caller resumes after a winning claim was checked.
    Continue,
    /// Bot caller pacing; changes nothing visible.
    Wait,
    /// A bot announces it runs this seat.
    Robot,
    /// A new round with new cards (any player, once the round is over).
    Rematch,
}

pub struct Bingo;

impl Game for Bingo {
    type State = State;
    type Action = Action;
    type Public = Public;
    type Private = Private;

    fn setup(players: &[Player], seed: u64) -> State {
        let mut rng = Rng::new(seed);
        let order: Vec<String> = players.iter().map(|p| p.pid.clone()).collect();
        let mut seats = BTreeMap::new();
        for p in players {
            let card = fresh_card(&mut rng, &all_cells(&seats));
            seats.insert(
                p.pid.clone(),
                Seat { cards: vec![Card::new(card)], auto: false, robot: p.bot, bench: 0, buzz: 0, oops: 0, score: 0 },
            );
        }
        let deck = shuffled_deck(&mut rng);
        State {
            caller: order.first().cloned().unwrap_or_default(),
            order,
            phase: Phase::Play,
            prize: Prize::Line,
            deck,
            drawn: 0,
            wait: 0,
            seats,
            winners: vec![],
            claim: None,
            seq: 0,
            round: 1,
            rng,
        }
    }

    fn action(state: &mut State, pid: &str, a: Action) {
        if !state.seats.contains_key(pid) {
            return;
        }
        let caller = state.caller == pid;
        match a {
            Action::Call => {
                if !caller || state.phase != Phase::Play || state.drawn >= BALLS {
                    return;
                }
                state.drawn += 1;
                state.wait = 0;
                let autos: Vec<String> = state.seats.iter().filter(|(_, s)| s.auto).map(|(p, _)| p.clone()).collect();
                for p in autos {
                    auto_daub(state, &p);
                }
            }
            Action::Daub { card, i } => {
                if state.phase == Phase::Over || i >= 25 || i == FREE {
                    return;
                }
                let Some(n) = state.seats[pid].cards.get(card).map(|c| c.cells[i]) else { return };
                let called = state.is_called(n);
                let c = &mut state.seats.get_mut(pid).unwrap().cards[card];
                if c.daubed[i] {
                    c.daubed[i] = false;
                } else if called {
                    c.daubed[i] = true;
                }
            }
            Action::Auto { on } => {
                state.seats.get_mut(pid).unwrap().auto = on;
                if on {
                    auto_daub(state, pid);
                }
            }
            Action::Claim => {
                if !state.can_claim(pid) {
                    return;
                }
                state.seq += 1;
                let prize = state.prize;
                let ball = state.drawn;
                if let Some((card, line)) = state.winning(pid) {
                    let c = state.seats[pid].cards[card].clone();
                    let marked = state.marked(&c);
                    state.winners.push(Win { pid: pid.into(), prize, card, cells: c.cells.clone(), marked: marked.clone(), line: line.clone(), ball });
                    let seat = state.seats.get_mut(pid).unwrap();
                    seat.buzz += 1;
                    seat.score += prize.points();
                    state.claim = Some(Claim { seq: state.seq, pid: pid.into(), ok: true, prize, card, cells: c.cells, marked, line, ball });
                    state.phase = Phase::Check;
                    state.wait = 0;
                } else {
                    // Show the card that came closest.
                    let seat = &state.seats[pid];
                    let (card, line, marked) = seat
                        .cards
                        .iter()
                        .enumerate()
                        .map(|(i, c)| {
                            let m = state.marked(c);
                            let (l, need) = nearest(prize, &m);
                            (need, i, l, m)
                        })
                        .min_by_key(|x| (x.0, x.1))
                        .map(|(_, i, l, m)| (i, l, m))
                        .unwrap();
                    let cells = seat.cards[card].cells.clone();
                    let seat = state.seats.get_mut(pid).unwrap();
                    seat.bench = ball + BENCH;
                    seat.oops += 1;
                    state.claim = Some(Claim { seq: state.seq, pid: pid.into(), ok: false, prize, card, cells, marked, line, ball });
                }
            }
            Action::Cards { n } => {
                if !(1..=2).contains(&n) || state.phase != Phase::Play || state.drawn > 0 {
                    return;
                }
                let have = state.seats[pid].cards.len();
                if n < have {
                    state.seats.get_mut(pid).unwrap().cards.truncate(n);
                } else if n > have {
                    let card = fresh_card(&mut state.rng, &all_cells(&state.seats));
                    state.seats.get_mut(pid).unwrap().cards.push(Card::new(card));
                }
            }
            Action::Continue => {
                if !caller || state.phase != Phase::Check {
                    return;
                }
                state.wait = 0;
                match state.prize {
                    Prize::Line => {
                        state.prize = Prize::House;
                        state.phase = Phase::Play;
                    }
                    Prize::House => state.phase = Phase::Over,
                }
            }
            Action::Wait => {
                if caller && matches!(state.phase, Phase::Play | Phase::Check) && state.wait < 99 {
                    state.wait += 1;
                }
            }
            Action::Robot => state.seats.get_mut(pid).unwrap().robot = true,
            Action::Rematch => {
                if state.phase != Phase::Over {
                    return;
                }
                let pids = state.order.clone();
                let counts: Vec<usize> = pids.iter().map(|p| state.seats[p].cards.len()).collect();
                for s in state.seats.values_mut() {
                    s.cards.clear();
                    s.bench = 0;
                }
                for (p, n) in pids.iter().zip(counts) {
                    for _ in 0..n {
                        let card = fresh_card(&mut state.rng, &all_cells(&state.seats));
                        state.seats.get_mut(p).unwrap().cards.push(Card::new(card));
                    }
                }
                state.deck = shuffled_deck(&mut state.rng);
                state.drawn = 0;
                state.wait = 0;
                state.phase = Phase::Play;
                state.prize = Prize::Line;
                state.winners.clear();
                state.claim = None;
                state.round += 1;
            }
        }
    }

    const BOTS: bool = true;

    /// Claims as soon as a card really wins, daubs one called number per
    /// turn, and as the caller lets the other bots finish, waits a moment
    /// for the humans, then draws the next ball.
    fn bot(state: &mut State, pid: &str) -> Option<Action> {
        let seat = state.seats.get(pid)?;
        if !seat.robot {
            return Some(Action::Robot);
        }
        if let Some(a) = own_move(state, pid) {
            return Some(a);
        }
        if state.caller != pid {
            return None;
        }
        // Let the other bots daub and claim first.
        if state.order.iter().any(|p| p != pid && state.seats[p].robot && own_move(state, p).is_some()) {
            return None;
        }
        match state.phase {
            Phase::Play if state.drawn < BALLS => Some(if state.wait < WAIT_CALL { Action::Wait } else { Action::Call }),
            Phase::Check => Some(if state.wait < WAIT_CHECK { Action::Wait } else { Action::Continue }),
            _ => None,
        }
    }

    fn public_view(state: &State) -> Public {
        let called = state.called();
        let prize = if state.phase == Phase::Over { Prize::House } else { state.prize };
        let seats = state
            .order
            .iter()
            .map(|p| {
                let s = &state.seats[p];
                let togo = s.cards.iter().map(|c| to_go(prize, &c.cells, called)).min().unwrap_or(25);
                (
                    p.clone(),
                    PubSeat { cards: s.cards.len(), togo, bench: s.bench.saturating_sub(state.drawn), auto: s.auto, score: s.score },
                )
            })
            .collect();
        Public {
            phase: state.phase,
            prize: state.prize,
            order: state.order.clone(),
            caller: state.caller.clone(),
            round: state.round,
            called: called.to_vec(),
            total: BALLS,
            seats,
            winners: state.winners.clone(),
            claim: state.claim.clone(),
        }
    }

    fn private_view(state: &State, pid: &str) -> Private {
        let public = Self::public_view(state);
        let Some(seat) = state.seats.get(pid) else {
            return Private { public, spectator: true, mine: None };
        };
        Private {
            public,
            spectator: false,
            mine: Some(Mine {
                me: pid.into(),
                cards: seat.cards.clone(),
                auto: seat.auto,
                bench_left: seat.bench.saturating_sub(state.drawn),
                can_claim: state.can_claim(pid),
                won: state.won_prize(pid),
                is_caller: state.caller == pid,
                can_call: state.caller == pid && state.phase == Phase::Play && state.drawn < BALLS,
                can_cards: state.phase == Phase::Play && state.drawn == 0,
                buzz: seat.buzz,
                oops: seat.oops,
            }),
        }
    }
}

/// What a bot does for its own cards: claim a real win, or daub one number.
fn own_move(state: &State, pid: &str) -> Option<Action> {
    let seat = state.seats.get(pid)?;
    if state.phase == Phase::Over {
        return None;
    }
    if state.can_claim(pid) && state.winning(pid).is_some() {
        return Some(Action::Claim);
    }
    for (k, c) in seat.cards.iter().enumerate() {
        if let Some(i) = (0..25).find(|&i| i != FREE && !c.daubed[i] && state.is_called(c.cells[i])) {
            return Some(Action::Daub { card: k, i });
        }
    }
    None
}

// ------------------------------------------------------------------ views

#[derive(Clone, Debug, Serialize)]
pub struct PubSeat {
    pub cards: usize,
    /// Fewest numbers still to be called for the current prize, over this
    /// seat's cards (the cards themselves stay secret).
    pub togo: usize,
    /// Balls left on the bench after a false claim.
    pub bench: usize,
    pub auto: bool,
    pub score: u32,
}

#[derive(Clone, Debug, Serialize)]
pub struct Public {
    pub phase: Phase,
    pub prize: Prize,
    pub order: Vec<String>,
    pub caller: String,
    pub round: u32,
    /// Called balls in order; the last one is the current ball.
    pub called: Vec<u8>,
    pub total: usize,
    pub seats: BTreeMap<String, PubSeat>,
    pub winners: Vec<Win>,
    pub claim: Option<Claim>,
}

#[derive(Clone, Debug, Serialize)]
pub struct Mine {
    pub me: String,
    pub cards: Vec<Card>,
    pub auto: bool,
    pub bench_left: usize,
    pub can_claim: bool,
    /// Already won the current prize.
    pub won: bool,
    pub is_caller: bool,
    pub can_call: bool,
    pub can_cards: bool,
    pub buzz: u32,
    pub oops: u32,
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

export_game!(Bingo);

#[cfg(test)]
mod tests {
    use super::*;
    use couchlink_core::{bot_playout, json_action, json_bot_step, json_private_view, json_public_view, json_setup, players};
    use serde_json::{json, Value};

    fn act(s: &mut State, pid: &str, a: Value) {
        Bingo::action(s, pid, serde_json::from_value(a).unwrap());
    }

    fn fresh(n: usize) -> State {
        Bingo::setup(&players(n), 42)
    }

    /// Moves the uncalled ones of `nums` to the front of the undrawn deck,
    /// in order, and returns how many that is.
    fn rig(s: &mut State, nums: &[u8]) -> usize {
        let todo: Vec<u8> = nums.iter().copied().filter(|n| !s.called().contains(n)).collect();
        for (k, &n) in todo.iter().enumerate() {
            let at = s.deck.iter().position(|&x| x == n).unwrap();
            s.deck.swap(s.drawn + k, at);
        }
        todo.len()
    }

    fn call(s: &mut State, times: usize) {
        for _ in 0..times {
            let caller = s.caller.clone();
            act(s, &caller, json!({"type": "call"}));
        }
    }

    /// Calls and daubs these cells of `pid`'s card 0.
    fn call_and_daub(s: &mut State, pid: &str, cells: &[usize]) {
        let nums: Vec<u8> = cells.iter().filter(|&&i| i != FREE).map(|&i| s.seats[pid].cards[0].cells[i]).collect();
        let k = rig(s, &nums);
        call(s, k);
        for &i in cells {
            if i != FREE {
                act(s, pid, json!({"type": "daub", "card": 0, "i": i}));
            }
        }
    }

    #[test]
    fn cards_have_column_ranges_unique_numbers_and_a_free_centre() {
        let mut rng = Rng::new(5);
        for _ in 0..500 {
            let c = random_card(&mut rng);
            assert_eq!(c.len(), 25);
            assert_eq!(c[FREE], 0);
            let mut seen = std::collections::HashSet::new();
            for i in 0..25 {
                if i == FREE {
                    continue;
                }
                let col = i % 5;
                let n = c[i] as usize;
                assert!((col * 15 + 1..=col * 15 + 15).contains(&n), "cell {i} = {n}");
                assert!(seen.insert(n), "duplicate {n}");
            }
            assert_eq!(letter(c[0]), 'B');
            assert_eq!(letter(c[4]), 'O');
        }
    }

    #[test]
    fn every_card_on_the_table_is_different() {
        let mut s = fresh(8);
        for p in s.order.clone() {
            act(&mut s, &p, json!({"type": "cards", "n": 2}));
        }
        let all = all_cells(&s.seats);
        assert_eq!(all.len(), 16);
        for i in 0..all.len() {
            for j in i + 1..all.len() {
                assert_ne!(all[i], all[j]);
            }
        }
        for c in s.seats.values().flat_map(|x| &x.cards) {
            assert!(c.daubed[FREE]);
            assert_eq!(c.daubed.iter().filter(|&&d| d).count(), 1);
        }
    }

    #[test]
    fn deck_holds_every_ball_once() {
        let s = fresh(2);
        let mut d = s.deck.clone();
        d.sort();
        assert_eq!(d, (1..=75).collect::<Vec<u8>>());
        assert_eq!(s.drawn, 0);
        assert_eq!(s.caller, "a");
    }

    #[test]
    fn only_the_caller_calls_and_the_deck_runs_out() {
        let mut s = fresh(2);
        act(&mut s, "b", json!({"type": "call"}));
        act(&mut s, "zz", json!({"type": "call"}));
        assert_eq!(s.drawn, 0);
        act(&mut s, "a", json!({"type": "call"}));
        assert_eq!(s.drawn, 1);
        call(&mut s, 100);
        assert_eq!(s.drawn, 75);
        assert_eq!(Bingo::public_view(&s).called.len(), 75);
    }

    #[test]
    fn daubing_needs_a_called_number_and_toggles() {
        let mut s = fresh(2);
        let n = s.seats["b"].cards[0].cells[0];
        act(&mut s, "b", json!({"type": "daub", "card": 0, "i": 0}));
        assert!(!s.seats["b"].cards[0].daubed[0], "not called yet");
        rig(&mut s, &[n]);
        call(&mut s, 1);
        act(&mut s, "b", json!({"type": "daub", "card": 0, "i": 0}));
        assert!(s.seats["b"].cards[0].daubed[0]);
        act(&mut s, "b", json!({"type": "daub", "card": 0, "i": 0}));
        assert!(!s.seats["b"].cards[0].daubed[0], "tap again to unmark");
        // The centre, other cards and bad cells change nothing.
        let before = s.seats["b"].cards.clone();
        act(&mut s, "b", json!({"type": "daub", "card": 0, "i": FREE}));
        act(&mut s, "b", json!({"type": "daub", "card": 1, "i": 0}));
        act(&mut s, "b", json!({"type": "daub", "card": 0, "i": 25}));
        act(&mut s, "zz", json!({"type": "daub", "card": 0, "i": 0}));
        assert_eq!(s.seats["b"].cards, before);
    }

    #[test]
    fn auto_daub_marks_called_numbers() {
        let mut s = fresh(2);
        let cells = s.seats["b"].cards[0].cells.clone();
        rig(&mut s, &[cells[0], cells[1]]);
        call(&mut s, 1);
        act(&mut s, "b", json!({"type": "auto", "on": true}));
        assert!(s.seats["b"].cards[0].daubed[0], "turning it on catches up");
        call(&mut s, 1);
        assert!(s.seats["b"].cards[0].daubed[1], "new balls are daubed");
        assert!(!s.seats["a"].cards[0].daubed.iter().enumerate().any(|(i, &d)| d && i != FREE && !s.called().contains(&s.seats["a"].cards[0].cells[i])));
    }

    #[test]
    fn every_line_pattern_wins() {
        for (k, line) in lines().into_iter().enumerate() {
            let mut s = fresh(2);
            call_and_daub(&mut s, "b", &line);
            act(&mut s, "b", json!({"type": "claim"}));
            assert_eq!(s.phase, Phase::Check, "line {k}");
            let w = &s.winners[0];
            assert_eq!(w.pid, "b");
            assert_eq!(w.prize, Prize::Line);
            assert_eq!(w.line, line.to_vec(), "line {k}");
            assert_eq!(s.seats["b"].score, 1);
            assert_eq!(s.seats["b"].buzz, 1);
            assert!(s.claim.as_ref().unwrap().ok);
        }
        // Diagonals through the free centre need only four numbers.
        let mut s = fresh(1);
        call_and_daub(&mut s, "a", &[0, 6, 18, 24]);
        assert_eq!(s.drawn, 4);
        act(&mut s, "a", json!({"type": "claim"}));
        assert_eq!(s.phase, Phase::Check);
    }

    #[test]
    fn called_but_not_daubed_does_not_count() {
        let mut s = fresh(2);
        let row: Vec<u8> = (0..5).map(|i| s.seats["b"].cards[0].cells[i]).collect();
        rig(&mut s, &row);
        call(&mut s, 5);
        for i in 0..4 {
            act(&mut s, "b", json!({"type": "daub", "card": 0, "i": i}));
        }
        assert!(Bingo::bot(&mut s.clone(), "b").is_some());
        act(&mut s, "b", json!({"type": "claim"}));
        assert_eq!(s.phase, Phase::Play);
        let c = s.claim.clone().unwrap();
        assert!(!c.ok);
        assert_eq!(c.line, vec![0, 1, 2, 3, 4], "the closest line is shown");
        assert!(!c.marked[4]);
    }

    #[test]
    fn false_claim_benches_for_three_balls() {
        let mut s = fresh(2);
        act(&mut s, "b", json!({"type": "claim"}));
        assert!(s.claim.is_none(), "no claims before the first ball");
        call(&mut s, 1);
        act(&mut s, "b", json!({"type": "claim"}));
        let c = s.claim.clone().unwrap();
        assert!(!c.ok);
        assert_eq!(c.pid, "b");
        assert_eq!(s.seats["b"].oops, 1);
        assert_eq!(s.seats["b"].bench, 4);
        assert_eq!(s.phase, Phase::Play);
        let pv = Bingo::public_view(&s);
        assert_eq!(pv.seats["b"].bench, 3);
        // Benched: even a true bingo is refused until three more balls.
        let line: Vec<usize> = vec![2, 7, 12, 17, 22];
        let nums: Vec<u8> = line.iter().filter(|&&i| i != FREE).map(|&i| s.seats["b"].cards[0].cells[i]).collect();
        assert_eq!(rig(&mut s, &nums), 4);
        call(&mut s, 2);
        for &i in &line {
            if i != FREE {
                act(&mut s, "b", json!({"type": "daub", "card": 0, "i": i}));
            }
        }
        let seq = s.seq;
        act(&mut s, "b", json!({"type": "claim"}));
        assert_eq!(s.seq, seq, "benched claim ignored");
        call(&mut s, 2);
        act(&mut s, "b", json!({"type": "daub", "card": 0, "i": 17}));
        act(&mut s, "b", json!({"type": "daub", "card": 0, "i": 22}));
        act(&mut s, "b", json!({"type": "claim"}));
        assert_eq!(s.phase, Phase::Check);
        assert!(Bingo::private_view(&s, "b").mine.unwrap().won);
    }

    #[test]
    fn line_then_full_house_then_rematch() {
        let mut s = fresh(2);
        call_and_daub(&mut s, "a", &[0, 1, 2, 3, 4]);
        act(&mut s, "a", json!({"type": "claim"}));
        assert_eq!(s.phase, Phase::Check);
        call(&mut s, 1);
        assert_eq!(s.drawn, 5, "frozen while the main screen checks");
        act(&mut s, "b", json!({"type": "continue"}));
        assert_eq!(s.phase, Phase::Check, "only the caller continues");
        act(&mut s, "a", json!({"type": "continue"}));
        assert_eq!((s.phase, s.prize), (Phase::Play, Prize::House));
        // A line no longer wins.
        act(&mut s, "a", json!({"type": "claim"}));
        assert!(!s.claim.as_ref().unwrap().ok);
        assert_eq!(s.seats["a"].score, 1);
        // b daubs the whole card.
        let all: Vec<usize> = (0..25).collect();
        call_and_daub(&mut s, "b", &all);
        act(&mut s, "b", json!({"type": "claim"}));
        assert_eq!(s.phase, Phase::Check);
        assert_eq!(s.winners.len(), 2);
        assert_eq!(s.winners[1].prize, Prize::House);
        assert_eq!(s.winners[1].line.len(), 25);
        assert_eq!(s.seats["b"].score, 2);
        act(&mut s, "a", json!({"type": "continue"}));
        assert_eq!(s.phase, Phase::Over);
        let drawn = s.drawn;
        act(&mut s, "a", json!({"type": "call"}));
        assert_eq!(s.drawn, drawn, "no balls once it is over");
        let old = s.seats["a"].cards[0].cells.clone();
        act(&mut s, "b", json!({"type": "rematch"}));
        assert_eq!((s.phase, s.prize, s.drawn, s.round), (Phase::Play, Prize::Line, 0, 2));
        assert!(s.winners.is_empty() && s.claim.is_none());
        assert_ne!(s.seats["a"].cards[0].cells, old, "new cards");
        assert_eq!(s.seats["b"].score, 2, "scores carry over");
    }

    #[test]
    fn two_winners_on_the_same_ball_share() {
        let mut s = fresh(3);
        // Columns B of a and b: call both, daub both.
        let col_a: Vec<u8> = [0, 5, 10, 15, 20].iter().map(|&i| s.seats["a"].cards[0].cells[i]).collect();
        let col_b: Vec<u8> = [0, 5, 10, 15, 20].iter().map(|&i| s.seats["b"].cards[0].cells[i]).collect();
        let mut nums = col_a.clone();
        for n in col_b {
            if !nums.contains(&n) {
                nums.push(n);
            }
        }
        let k = rig(&mut s, &nums);
        call(&mut s, k);
        for p in ["a", "b"] {
            act(&mut s, p, json!({"type": "auto", "on": true}));
        }
        act(&mut s, "b", json!({"type": "claim"}));
        act(&mut s, "a", json!({"type": "claim"}));
        act(&mut s, "a", json!({"type": "claim"}));
        assert_eq!(s.winners.len(), 2, "both win, once each");
        act(&mut s, "c", json!({"type": "claim"}));
        assert!(!s.claim.as_ref().unwrap().ok, "c has no line");
        assert_eq!(s.phase, Phase::Check);
    }

    #[test]
    fn two_cards_only_before_the_first_ball() {
        let mut s = fresh(2);
        act(&mut s, "b", json!({"type": "cards", "n": 2}));
        assert_eq!(s.seats["b"].cards.len(), 2);
        act(&mut s, "b", json!({"type": "cards", "n": 3}));
        act(&mut s, "b", json!({"type": "cards", "n": 0}));
        assert_eq!(s.seats["b"].cards.len(), 2);
        act(&mut s, "b", json!({"type": "cards", "n": 1}));
        act(&mut s, "b", json!({"type": "cards", "n": 2}));
        call(&mut s, 1);
        act(&mut s, "b", json!({"type": "cards", "n": 1}));
        assert_eq!(s.seats["b"].cards.len(), 2);
        // A win on the second card counts.
        let col: Vec<usize> = vec![4, 9, 14, 19, 24];
        let nums: Vec<u8> = col.iter().map(|&i| s.seats["b"].cards[1].cells[i]).collect();
        let k = rig(&mut s, &nums);
        call(&mut s, k);
        for &i in &col {
            act(&mut s, "b", json!({"type": "daub", "card": 1, "i": i}));
        }
        act(&mut s, "b", json!({"type": "claim"}));
        assert_eq!(s.winners[0].card, 1);
    }

    #[test]
    fn tv_never_sees_the_ball_order_or_unclaimed_cards() {
        let mut s = fresh(3);
        call(&mut s, 10);
        let v = serde_json::to_value(Bingo::public_view(&s)).unwrap();
        assert_eq!(v["called"].as_array().unwrap().len(), 10);
        let text = v.to_string();
        assert!(!text.contains("deck"));
        assert!(!text.contains("\"cells\""), "no cards before a claim");
        assert!(!text.contains("daubed"));
        assert!(v.get("rng").is_none());
        // A claimed card becomes public.
        act(&mut s, "b", json!({"type": "claim"}));
        let v = serde_json::to_value(Bingo::public_view(&s)).unwrap();
        assert_eq!(v["claim"]["cells"], json!(s.seats["b"].cards[0].cells));
        assert!(!v.to_string().contains("deck"));
    }

    #[test]
    fn phone_sees_only_its_own_cards() {
        let s = fresh(2);
        let v = serde_json::to_value(Bingo::private_view(&s, "b")).unwrap();
        assert_eq!(v["me"], "b");
        assert_eq!(v["cards"][0]["cells"], json!(s.seats["b"].cards[0].cells));
        assert!(!v.to_string().contains(&serde_json::to_string(&s.seats["a"].cards[0].cells).unwrap()));
        assert_eq!(v["is_caller"], false);
        assert_eq!(v["can_cards"], true);
        let a = serde_json::to_value(Bingo::private_view(&s, "a")).unwrap();
        assert_eq!(a["can_call"], true);
        let spect = serde_json::to_value(Bingo::private_view(&s, "zz")).unwrap();
        assert_eq!(spect["spectator"], true);
        assert!(spect.get("cards").is_none());
    }

    #[test]
    fn bots_play_whole_rounds_for_one_to_eight_seats() {
        for n in 1..=8 {
            for seed in 0..4 {
                let mut s = Bingo::setup(&players(n), seed * 31 + n as u64);
                let pids = s.order.clone();
                bot_playout::<Bingo>(&mut s, &pids, 20_000);
                assert_eq!(s.phase, Phase::Over, "{n} seats, seed {seed}");
                assert!(s.winners.iter().any(|w| w.prize == Prize::Line));
                assert!(s.winners.iter().any(|w| w.prize == Prize::House));
                assert!(s.seats.values().all(|x| x.oops == 0), "bots never claim falsely");
                for w in &s.winners {
                    // Every win is a real pattern of called numbers.
                    let called = &s.deck[..w.ball];
                    assert!(w.line.iter().all(|&i| i == FREE || called.contains(&w.cells[i])));
                    assert!(w.line.iter().all(|&i| w.marked[i]));
                }
                // The line winners claimed on the very ball it came up.
                let lw = s.winners.iter().find(|w| w.prize == Prize::Line).unwrap();
                let c = &s.seats[&lw.pid].cards[lw.card];
                assert_eq!(to_go(Prize::Line, &c.cells, &s.deck[..lw.ball - 1]), 1);
            }
        }
    }

    #[test]
    fn bot_caller_yields_and_paces() {
        let mut s = fresh(2);
        for p in ["a", "b"] {
            act(&mut s, p, json!({"type": "robot"}));
        }
        assert!(matches!(Bingo::bot(&mut s, "a"), Some(Action::Wait)));
        act(&mut s, "a", json!({"type": "wait"}));
        act(&mut s, "a", json!({"type": "wait"}));
        assert!(matches!(Bingo::bot(&mut s, "a"), Some(Action::Call)));
        assert!(Bingo::bot(&mut s, "b").is_none(), "nothing to do yet");
        // b has a number to daub: the caller lets b go first.
        let n = s.seats["b"].cards[0].cells[0];
        rig(&mut s, &[n]);
        act(&mut s, "a", json!({"type": "call"}));
        assert!(matches!(Bingo::bot(&mut s, "b"), Some(Action::Daub { card: 0, i: 0 })));
        let a_has = s.seats["a"].cards[0].cells.contains(&n);
        if !a_has {
            assert!(Bingo::bot(&mut s, "a").is_none());
        }
        // A non-robot seat asks to become one first.
        let mut s = fresh(2);
        assert!(matches!(Bingo::bot(&mut s, "b"), Some(Action::Robot)));
        let json = serde_json::to_string(&s).unwrap();
        assert!(json_bot_step::<Bingo>(&json, "zz").unwrap().is_none());
    }

    #[test]
    fn lobby_bots_start_as_robots() {
        let mut ps = players(2);
        ps[1].bot = true;
        let s = Bingo::setup(&ps, 1);
        assert!(!s.seats["a"].robot && s.seats["b"].robot);
    }

    #[test]
    fn json_bridge_round_trip() {
        let st = json_setup::<Bingo>(r#"[{"pid":"a","name":"A","color":"blue"},{"pid":"b"}]"#, 9).unwrap();
        let st = json_action::<Bingo>(&st, "a", r#"{"type":"call"}"#).unwrap();
        let st = json_action::<Bingo>(&st, "b", r#"{"type":"auto","on":true}"#).unwrap();
        assert!(json_action::<Bingo>(&st, "a", r#"{"type":"nonsense"}"#).is_err());
        let pv: Value = serde_json::from_str(&json_public_view::<Bingo>(&st).unwrap()).unwrap();
        assert_eq!(pv["called"].as_array().unwrap().len(), 1);
        assert_eq!(pv["seats"]["b"]["auto"], true);
        let me: Value = serde_json::from_str(&json_private_view::<Bingo>(&st, "b").unwrap()).unwrap();
        assert_eq!(me["auto"], true);
        let s: State = serde_json::from_str(&st).unwrap();
        let again: State = serde_json::from_str(&serde_json::to_string(&s).unwrap()).unwrap();
        assert_eq!(serde_json::to_string(&again).unwrap(), serde_json::to_string(&s).unwrap());
    }
}
