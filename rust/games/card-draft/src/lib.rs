//! Card Draft: a picnic-themed pick-and-pass drafting game for 2–8 players.
//!
//! Three rounds. Each round everyone is dealt a hand. Everyone secretly picks
//! one card on their phone; when all have picked, every pick is revealed at
//! once on the main screen and the hands pass on (to the left in rounds 1
//! and 3, to the right in round 2). When the hands run out the round is
//! scored. Cake is kept until the end of the game.
//!
//! The cards (108):
//! - Strawberries ×16: 5 points for each pair.
//! - Sandwich ×16: 10 points for each set of three.
//! - Olives ×14: 1, 3, 5, 8, 12, 16 points for 1–6 or more.
//! - Lemonade ×14: most at the end of the round 6, second most 3 (split on ties).
//! - Bread: Bun ×6 (2), Baguette ×10 (3), Loaf ×4 (4).
//! - Jam ×6: your next Bread goes on it and scores double.
//! - Basket ×4: later this round, take two cards from a hand at once; the
//!   Basket then goes back into that hand.
//! - Cake ×10: kept to the end. Most cake +8, least cake −4 (split on ties;
//!   no penalty with two players, nothing when everyone ties).
//! - Watermelon ×8: 1 point for each different kind of card on your blanket
//!   this round (Bread is one kind).
//!
//! Each round is dealt from a fresh shuffle of every card except the Cakes
//! already kept, so eight players never run out.

use couchlink_core::{export_game, Game, Player, Rng};
use serde::{Deserialize, Serialize};

#[cfg(test)]
mod tests;

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[serde(rename_all = "lowercase")]
pub enum Card {
    Berry,
    Sandwich,
    Olive,
    Lemonade,
    Bun,
    Baguette,
    Loaf,
    Jam,
    Basket,
    Cake,
    Melon,
}

use Card::*;

/// How many of each card the deck holds.
pub const DECK: [(Card, usize); 11] = [
    (Berry, 16),
    (Sandwich, 16),
    (Olive, 14),
    (Lemonade, 14),
    (Bun, 6),
    (Baguette, 10),
    (Loaf, 4),
    (Jam, 6),
    (Basket, 4),
    (Cake, 10),
    (Melon, 8),
];
pub const DECK_SIZE: usize = 108;
pub const ROUNDS: usize = 3;
/// Olives by count (6 or more score the last value).
pub const OLIVES: [i32; 7] = [0, 1, 3, 5, 8, 12, 16];
pub const BERRY_PAIR: i32 = 5;
pub const SANDWICH_SET: i32 = 10;
pub const LEMON_MOST: i32 = 6;
pub const LEMON_SECOND: i32 = 3;
pub const CAKE_MOST: i32 = 8;
pub const CAKE_LEAST: i32 = -4;

/// Kinds of card: Bread is one kind, the rest are one card each.
pub const KINDS: usize = 9;
const K_BREAD: usize = 4;
/// Round score categories, in this order.
pub const CATS: [&str; 6] = ["berry", "sandwich", "olive", "lemonade", "bread", "melon"];

impl Card {
    pub fn kind(self) -> usize {
        match self {
            Berry => 0,
            Sandwich => 1,
            Olive => 2,
            Lemonade => 3,
            Bun | Baguette | Loaf => K_BREAD,
            Jam => 5,
            Basket => 6,
            Cake => 7,
            Melon => 8,
        }
    }
    /// A Bread's face value, 0 for anything else.
    pub fn bread(self) -> i32 {
        match self {
            Bun => 2,
            Baguette => 3,
            Loaf => 4,
            _ => 0,
        }
    }
}

pub fn full_deck() -> Vec<Card> {
    DECK.iter().flat_map(|&(c, k)| std::iter::repeat(c).take(k)).collect()
}

/// Cards in each hand at the start of a round.
pub fn hand_size(players: usize) -> usize {
    match players {
        0..=2 => 10,
        3 => 9,
        4 => 8,
        5 | 6 => 7,
        _ => 6,
    }
}

/// A card on a blanket. `boost`: a Bread on Jam (it scores double), or a Jam
/// that already has its Bread.
#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct Played {
    pub card: Card,
    #[serde(default)]
    pub boost: bool,
}

pub fn kind_counts(t: &[Played]) -> [usize; KINDS] {
    let mut k = [0; KINDS];
    for p in t {
        k[p.card.kind()] += 1;
    }
    k
}

pub fn distinct(t: &[Played]) -> usize {
    kind_counts(t).iter().filter(|&&c| c > 0).count()
}

/// The points a blanket scores on its own (every category but Lemonade).
pub fn own_score(t: &[Played]) -> [i32; 6] {
    let k = kind_counts(t);
    let bread: i32 = t.iter().map(|p| p.card.bread() * if p.boost { 2 } else { 1 }).sum();
    [
        (k[0] / 2) as i32 * BERRY_PAIR,
        (k[1] / 3) as i32 * SANDWICH_SET,
        OLIVES[k[2].min(6)],
        0,
        bread,
        (k[8] * distinct(t)) as i32,
    ]
}

/// Lemonade points for everyone from their counts.
pub fn lemonade(counts: &[usize]) -> Vec<i32> {
    let mut out = vec![0; counts.len()];
    let max = counts.iter().copied().max().unwrap_or(0);
    if max == 0 {
        return out;
    }
    let most: Vec<usize> = (0..counts.len()).filter(|&i| counts[i] == max).collect();
    for &i in &most {
        out[i] = LEMON_MOST / most.len() as i32;
    }
    if most.len() == 1 {
        let second = counts.iter().copied().filter(|&c| c < max).max().unwrap_or(0);
        if second > 0 {
            let seconds: Vec<usize> = (0..counts.len()).filter(|&i| counts[i] == second).collect();
            for &i in &seconds {
                out[i] = LEMON_SECOND / seconds.len() as i32;
            }
        }
    }
    out
}

/// End-of-game Cake bonus for everyone from their counts.
pub fn cake_bonus(counts: &[u32]) -> Vec<i32> {
    let n = counts.len();
    let mut out = vec![0; n];
    let (Some(&max), Some(&min)) = (counts.iter().max(), counts.iter().min()) else { return out };
    if max == min {
        return out;
    }
    let most: Vec<usize> = (0..n).filter(|&i| counts[i] == max).collect();
    for &i in &most {
        out[i] += CAKE_MOST / most.len() as i32;
    }
    if n >= 3 {
        let least: Vec<usize> = (0..n).filter(|&i| counts[i] == min).collect();
        for &i in &least {
            out[i] += CAKE_LEAST / least.len() as i32;
        }
    }
    out
}

/// Every blanket's round score by category.
pub fn round_scores(tabs: &[Vec<Played>]) -> Vec<[i32; 6]> {
    let lem: Vec<usize> = tabs.iter().map(|t| kind_counts(t)[3]).collect();
    let lem = lemonade(&lem);
    tabs.iter()
        .zip(lem)
        .map(|(t, l)| {
            let mut s = own_score(t);
            s[3] = l;
            s
        })
        .collect()
}

/// Puts a card on a blanket: a Bread lands on a free Jam if there is one.
fn place(t: &mut Vec<Played>, c: Card) {
    if c.bread() > 0 {
        if let Some(j) = t.iter().position(|p| p.card == Jam && !p.boost) {
            t[j].boost = true;
            t.push(Played { card: c, boost: true });
            return;
        }
    }
    t.push(Played { card: c, boost: false });
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum Phase {
    Pick,
    /// A round is scored; everyone taps to go on.
    Scored,
    Over,
}

/// A locked-in pick: indices into the hand, and a second card with a Basket.
#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct Choice {
    pub first: usize,
    pub second: Option<usize>,
}

/// The picks that were just turned over, for the main screen's flip.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct Reveal {
    pub seq: u32,
    pub round: usize,
    /// Which pick of the round this was, from 1.
    pub pick: usize,
    /// Per seat: the card(s) taken, in the order picked.
    pub cards: Vec<Vec<Card>>,
    /// Per seat: whether a Basket was used (it went back into the hand).
    pub basket: Vec<bool>,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct RoundResult {
    pub round: usize,
    /// Per seat, per category in `CATS`.
    pub cats: Vec<[i32; 6]>,
    pub total: Vec<i32>,
    /// Cakes each seat put away this round.
    pub cakes: Vec<u32>,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct Final {
    /// Cake bonus per seat.
    pub cake: Vec<i32>,
    /// Seats with the best total (most Cake breaks a tie).
    pub winners: Vec<usize>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct State {
    pub phase: Phase,
    pub order: Vec<String>,
    /// 1..=3.
    pub round: usize,
    /// Picks done this round.
    pub pick: usize,
    /// Hand size at the start of each round.
    pub size: usize,
    /// Secret: every seat's hand.
    pub hands: Vec<Vec<Card>>,
    /// Secret: locked-in picks for the current pick.
    pub chosen: Vec<Option<Choice>>,
    /// This round's blankets.
    pub tableau: Vec<Vec<Played>>,
    /// Cakes kept from earlier rounds.
    pub cakes: Vec<u32>,
    pub totals: Vec<i32>,
    pub results: Vec<RoundResult>,
    pub fin: Option<Final>,
    pub last: Option<Reveal>,
    pub seq: u32,
    pub ready: Vec<bool>,
    pub game: u32,
    pub rng: Rng,
}

impl State {
    pub fn n(&self) -> usize {
        self.order.len()
    }

    pub fn seat(&self, pid: &str) -> Option<usize> {
        self.order.iter().position(|p| p == pid)
    }

    /// +1: hands pass to the next seat ("left"); -1 in round 2.
    pub fn dir(&self) -> isize {
        if self.round == 2 { -1 } else { 1 }
    }

    /// The seat `k` places along the passing direction from `s`.
    fn along(&self, s: usize, k: isize) -> usize {
        let n = self.n() as isize;
        (((s as isize + k * self.dir()) % n + n) % n) as usize
    }

    pub fn has_basket(&self, s: usize) -> bool {
        self.tableau[s].iter().any(|p| p.card == Basket)
    }

    pub fn has_jam(&self, s: usize) -> bool {
        self.tableau[s].iter().any(|p| p.card == Jam && !p.boost)
    }

    pub fn can_basket(&self, s: usize) -> bool {
        self.phase == Phase::Pick && self.has_basket(s) && self.hands[s].len() >= 2
    }

    /// Round points so far, Lemonade included.
    pub fn live(&self) -> Vec<i32> {
        round_scores(&self.tableau).iter().map(|c| c.iter().sum()).collect()
    }

    fn cakes_now(&self) -> Vec<u32> {
        (0..self.n()).map(|s| self.cakes[s] + kind_counts(&self.tableau[s])[7] as u32).collect()
    }

    fn deal(&mut self) {
        let kept: u32 = self.cakes.iter().sum();
        let mut deck = full_deck();
        for _ in 0..kept {
            if let Some(i) = deck.iter().position(|&c| c == Cake) {
                deck.remove(i);
            }
        }
        self.rng.shuffle(&mut deck);
        let n = self.n();
        self.size = hand_size(n);
        self.hands = (0..n).map(|s| deck[s * self.size..(s + 1) * self.size].to_vec()).collect();
        self.chosen = vec![None; n];
        self.tableau = vec![vec![]; n];
        self.pick = 0;
        self.phase = Phase::Pick;
    }

    fn new_game(&mut self) {
        let n = self.n();
        self.round = 1;
        self.cakes = vec![0; n];
        self.totals = vec![0; n];
        self.results.clear();
        self.fin = None;
        self.last = None;
        self.ready = vec![false; n];
        self.game += 1;
        self.deal();
    }

    /// Turns every pick over at once, then passes the hands.
    fn reveal(&mut self) {
        let n = self.n();
        let mut cards = Vec::with_capacity(n);
        let mut basket = Vec::with_capacity(n);
        for s in 0..n {
            let Some(ch) = self.chosen[s].take() else { return };
            let mut idx = vec![ch.first];
            idx.extend(ch.second);
            let taken: Vec<Card> = idx.iter().map(|&i| self.hands[s][i]).collect();
            idx.sort_unstable_by(|a, b| b.cmp(a));
            for i in idx {
                self.hands[s].remove(i);
            }
            // Jam goes down first, so a Jam and a Bread taken together pair up.
            let mut order = taken.clone();
            order.sort_by_key(|&c| c != Jam);
            for c in order {
                place(&mut self.tableau[s], c);
            }
            let used = ch.second.is_some();
            if used {
                if let Some(j) = self.tableau[s].iter().position(|p| p.card == Basket) {
                    self.tableau[s].remove(j);
                    self.hands[s].push(Basket);
                }
            }
            cards.push(taken);
            basket.push(used);
        }
        let old = std::mem::take(&mut self.hands);
        let mut hands = vec![vec![]; n];
        for (s, h) in old.into_iter().enumerate() {
            hands[self.along(s, 1)] = h;
        }
        self.hands = hands;
        self.pick += 1;
        self.seq += 1;
        self.last = Some(Reveal { seq: self.seq, round: self.round, pick: self.pick, cards, basket });
        if self.hands.iter().all(|h| h.is_empty()) {
            self.end_round();
        }
    }

    fn end_round(&mut self) {
        let n = self.n();
        let cats = round_scores(&self.tableau);
        let total: Vec<i32> = cats.iter().map(|c| c.iter().sum()).collect();
        let cakes: Vec<u32> = self.tableau.iter().map(|t| kind_counts(t)[7] as u32).collect();
        for s in 0..n {
            self.totals[s] += total[s];
            self.cakes[s] += cakes[s];
        }
        self.results.push(RoundResult { round: self.round, cats, total, cakes });
        self.ready = vec![false; n];
        if self.round >= ROUNDS {
            let cake = cake_bonus(&self.cakes);
            for s in 0..n {
                self.totals[s] += cake[s];
            }
            let best = (0..n).map(|s| (self.totals[s], self.cakes[s])).max().unwrap_or((0, 0));
            let winners = (0..n).filter(|&s| (self.totals[s], self.cakes[s]) == best).collect();
            self.fin = Some(Final { cake, winners });
            self.phase = Phase::Over;
        } else {
            self.phase = Phase::Scored;
        }
    }
}

#[derive(Clone, Debug, Deserialize, PartialEq, Eq)]
#[serde(tag = "type", rename_all = "lowercase")]
pub enum Action {
    /// Lock in a card (index into your hand), and a second one with a Basket.
    Pick {
        card: usize,
        #[serde(default)]
        second: Option<usize>,
    },
    /// After a round's scores: ready for the next round.
    Ready,
    /// After the game: deal a new one.
    Again,
}

pub struct CardDraft;

impl Game for CardDraft {
    type State = State;
    type Action = Action;
    type Public = Public;
    type Private = Private;

    fn setup(players: &[Player], seed: u64) -> State {
        let order: Vec<String> = players.iter().take(8).map(|p| p.pid.clone()).collect();
        let mut s = State {
            phase: Phase::Pick,
            order,
            round: 1,
            pick: 0,
            size: 0,
            hands: vec![],
            chosen: vec![],
            tableau: vec![],
            cakes: vec![],
            totals: vec![],
            results: vec![],
            fin: None,
            last: None,
            seq: 0,
            ready: vec![],
            game: 0,
            rng: Rng::new(seed),
        };
        s.new_game();
        s
    }

    fn action(s: &mut State, pid: &str, a: Action) {
        let Some(me) = s.seat(pid) else { return };
        if s.n() < 2 {
            return;
        }
        match (s.phase, a) {
            (Phase::Pick, Action::Pick { card, second }) => {
                let len = s.hands[me].len();
                if s.chosen[me].is_some() || card >= len {
                    return;
                }
                if let Some(j) = second {
                    if j >= len || j == card || !s.can_basket(me) {
                        return;
                    }
                }
                s.chosen[me] = Some(Choice { first: card, second });
                if s.chosen.iter().all(|c| c.is_some()) {
                    s.reveal();
                }
            }
            (Phase::Scored, Action::Ready) => {
                s.ready[me] = true;
                if s.ready.iter().all(|&r| r) {
                    s.round += 1;
                    s.deal();
                }
            }
            (Phase::Over, Action::Again) => s.new_game(),
            _ => {}
        }
    }

    const BOTS: bool = true;

    fn bot(s: &mut State, pid: &str) -> Option<Action> {
        let me = s.seat(pid)?;
        if s.n() < 2 {
            return None;
        }
        match s.phase {
            Phase::Pick => {
                if s.chosen[me].is_some() || s.hands[me].is_empty() {
                    return None;
                }
                let (card, second) = bot_pick(s, me, skill(pid));
                Some(Action::Pick { card, second })
            }
            Phase::Scored => (!s.ready[me]).then_some(Action::Ready),
            Phase::Over => None,
        }
    }

    fn public_view(s: &State) -> Public {
        let live = s.live();
        let seats = (0..s.n())
            .map(|i| SeatView {
                pid: s.order[i].clone(),
                tableau: s.tableau[i].clone(),
                cakes: s.cakes[i],
                total: s.totals[i],
                live: live[i],
                locked: s.chosen[i].is_some(),
                ready: s.ready[i],
                basket: s.has_basket(i),
                jam: s.has_jam(i),
            })
            .collect();
        Public {
            phase: s.phase,
            order: s.order.clone(),
            round: s.round,
            rounds: ROUNDS,
            pick: (s.pick + 1).min(s.size),
            picks: s.size,
            dir: if s.dir() > 0 { "left" } else { "right" },
            hand_size: s.hands.first().map_or(0, |h| h.len()),
            locked: s.chosen.iter().filter(|c| c.is_some()).count(),
            seats,
            last: s.last.clone(),
            results: s.results.clone(),
            fin: s.fin.clone(),
            seq: s.seq,
            game: s.game,
        }
    }

    fn private_view(s: &State, pid: &str) -> Private {
        let public = Self::public_view(s);
        let Some(me) = s.seat(pid) else {
            return Private { public, spectator: true, mine: None };
        };
        let n = s.n();
        let chosen = s.chosen.get(me).copied().flatten();
        Private {
            public,
            spectator: false,
            mine: Some(Mine {
                me: pid.to_string(),
                seat: me,
                hand: s.hands[me].clone(),
                chosen: chosen.map(|c| {
                    let mut v = vec![c.first];
                    v.extend(c.second);
                    v
                }),
                can_basket: s.can_basket(me) && chosen.is_none(),
                pass_to: if n > 1 { s.order[s.along(me, 1)].clone() } else { String::new() },
                pass_from: if n > 1 { s.order[s.along(me, -1)].clone() } else { String::new() },
                breakdown: round_scores(&s.tableau).get(me).copied().unwrap_or_default(),
            }),
        }
    }
}

// -------------------------------------------------------------------- bot

/// 0 = casual, 1 = steady, 2 = sharp. Fixed per seat, so a table of bots
/// plays at mixed strengths.
pub fn skill(pid: &str) -> u8 {
    (pid.bytes().map(u32::from).sum::<u32>() % 3) as u8
}

/// What a seat can expect to be offered later this round: for each kind,
/// the expected number of those cards in the hands it will still hold.
/// A seat remembers every hand it has held this round: the hand that comes
/// to it in `j` passes is one it held `n - j` picks ago (if the round is that
/// old), and what was taken from it since was revealed on the table. A
/// casual bot remembers nothing and only uses what is still in circulation.
pub fn expected_offers(s: &State, me: usize, memory: bool) -> [f64; KINDS] {
    let n = s.n();
    let size = s.hands[me].len();
    let r = size.saturating_sub(1);
    let known = |j: usize| {
        let jm = j % n;
        memory && (jm == 0 || s.pick >= n - jm)
    };
    // Unknown cards: the deck this round minus everything this seat can see.
    let mut pool = [0f64; KINDS];
    for (c, k) in DECK {
        pool[c.kind()] += k as f64;
    }
    pool[7] -= s.cakes.iter().sum::<u32>() as f64;
    for t in &s.tableau {
        for p in t {
            pool[p.card.kind()] -= 1.0;
        }
    }
    let mut seen = vec![false; n];
    seen[me] = true;
    for j in 1..=r {
        let seat = s.along(me, -(j as isize));
        if known(j) {
            seen[seat] = true;
        }
    }
    for (seat, h) in s.hands.iter().enumerate() {
        if seen[seat] {
            for c in h {
                pool[c.kind()] -= 1.0;
            }
        }
    }
    let total: f64 = pool.iter().map(|x| x.max(0.0)).sum::<f64>().max(1.0);
    let mut exp = [0f64; KINDS];
    for j in 1..=r {
        let left = (size - j) as f64;
        if known(j) {
            let h = &s.hands[s.along(me, -(j as isize))];
            for c in h {
                exp[c.kind()] += left / size as f64;
            }
        } else {
            for k in 0..KINDS {
                exp[k] += pool[k].max(0.0) / total * left;
            }
        }
    }
    exp
}

/// Chance to land at least one / two more of a kind, from its expected offers.
fn get1(e: f64) -> f64 {
    1.0 - (-0.55 * e).exp()
}
fn get2(e: f64) -> f64 {
    let l = 0.55 * e;
    1.0 - (-l).exp() * (1.0 + l)
}

/// What taking `card` is worth to seat `seat` with blanket `t`.
fn value(s: &State, seat: usize, t: &[Played], card: Card, exp: &[f64; KINDS], r: usize) -> f64 {
    let k = kind_counts(t);
    let mut v = match card {
        Berry => {
            if k[0] % 2 == 1 { BERRY_PAIR as f64 } else { BERRY_PAIR as f64 * get1(exp[0]) * 0.8 }
        }
        Sandwich => match k[1] % 3 {
            2 => SANDWICH_SET as f64,
            1 => SANDWICH_SET as f64 * get1(exp[1]) * 0.75,
            _ => SANDWICH_SET as f64 * get2(exp[1]) * 0.6,
        },
        Olive => {
            let c = k[2].min(6);
            let inc = OLIVES[(c + 1).min(6)] - OLIVES[c];
            let next = OLIVES[(c + 2).min(6)] - OLIVES[(c + 1).min(6)];
            inc as f64 + next as f64 * get1(exp[2]) * 0.5
        }
        Lemonade => {
            let mut counts: Vec<usize> = s.tableau.iter().map(|x| kind_counts(x)[3]).collect();
            counts[seat] = k[3];
            let now = lemonade(&counts)[seat];
            counts[seat] += 1;
            let then = lemonade(&counts)[seat];
            (then - now) as f64 + if r > 0 { 0.8 } else { 0.0 }
        }
        Bun | Baguette | Loaf => {
            let jam = t.iter().any(|p| p.card == Jam && !p.boost);
            card.bread() as f64 * if jam { 2.0 } else { 1.0 }
        }
        Jam => {
            if t.iter().any(|p| p.card == Jam && !p.boost) { 0.3 * get1(exp[K_BREAD]) } else { 3.0 * get1(exp[K_BREAD]) }
        }
        Basket => {
            if k[6] > 0 {
                0.3
            } else {
                match r {
                    0 | 1 => 0.0,
                    2 => 0.8,
                    3 => 1.8,
                    _ => 2.5,
                }
            }
        }
        Cake => {
            let mut counts = s.cakes_now();
            counts[seat] = s.cakes[seat] + k[7] as u32;
            let now = cake_bonus(&counts)[seat];
            counts[seat] += 1;
            let then = cake_bonus(&counts)[seat];
            let weight = if s.round >= ROUNDS { 0.9 } else { 0.5 };
            1.2 + (then - now) as f64 * weight
        }
        Melon => {
            let kinds = distinct(t) + usize::from(k[8] == 0);
            kinds as f64 + 0.3 * r.min(KINDS - kinds) as f64
        }
    };
    // A new kind also lifts every Watermelon already down.
    if k[card.kind()] == 0 {
        v += k[8] as f64;
    }
    v
}

/// The bot's pick: the best card by value, sometimes two with a Basket.
pub fn bot_pick(s: &mut State, me: usize, skill: u8) -> (usize, Option<usize>) {
    let hand = s.hands[me].clone();
    let r = hand.len().saturating_sub(1);
    let exp = expected_offers(s, me, skill > 0);
    let noise = [2.0, 0.8, 0.25][skill.min(2) as usize];
    let next = s.along(me, 1);
    let score = |s: &mut State, t: &[Played], c: Card| {
        let mut v = value(s, me, t, c, &exp, r);
        // A sharp bot also keeps a big card away from the next player.
        if skill >= 2 && next != me {
            v += 0.25 * value(s, next, &s.tableau[next].clone(), c, &exp, r);
        }
        v + (s.rng.f64() * 2.0 - 1.0) * noise
    };
    let mine = s.tableau[me].clone();
    let vals: Vec<f64> = hand.iter().map(|&c| score(s, &mine, c)).collect();
    let best = (0..hand.len()).max_by(|&a, &b| vals[a].total_cmp(&vals[b])).unwrap_or(0);
    if !s.can_basket(me) {
        return (best, None);
    }
    let mut t = mine.clone();
    place(&mut t, hand[best]);
    let second = (0..hand.len())
        .filter(|&i| i != best)
        .map(|i| (i, score(s, &t, hand[i])))
        .max_by(|a, b| a.1.total_cmp(&b.1));
    match second {
        Some((j, v2)) if v2 >= 2.5 || (r <= 2 && v2 >= 1.0) => (best, Some(j)),
        _ => (best, None),
    }
}

// ------------------------------------------------------------------ views

#[derive(Clone, Debug, Serialize)]
pub struct SeatView {
    pub pid: String,
    pub tableau: Vec<Played>,
    /// Cakes kept from earlier rounds.
    pub cakes: u32,
    pub total: i32,
    /// This round's points so far.
    pub live: i32,
    /// Has locked in a pick (never which).
    pub locked: bool,
    pub ready: bool,
    /// An unused Basket / Jam on the blanket.
    pub basket: bool,
    pub jam: bool,
}

#[derive(Clone, Debug, Serialize)]
pub struct Public {
    pub phase: Phase,
    pub order: Vec<String>,
    pub round: usize,
    pub rounds: usize,
    /// The pick being made now, from 1.
    pub pick: usize,
    pub picks: usize,
    pub dir: &'static str,
    /// Cards in every hand now (all hands are the same size).
    pub hand_size: usize,
    pub locked: usize,
    pub seats: Vec<SeatView>,
    pub last: Option<Reveal>,
    pub results: Vec<RoundResult>,
    pub fin: Option<Final>,
    pub seq: u32,
    pub game: u32,
}

#[derive(Clone, Debug, Serialize)]
pub struct Mine {
    pub me: String,
    pub seat: usize,
    pub hand: Vec<Card>,
    /// Your locked-in pick: indices into `hand`.
    pub chosen: Option<Vec<usize>>,
    pub can_basket: bool,
    pub pass_to: String,
    pub pass_from: String,
    /// Your round points so far by category.
    pub breakdown: [i32; 6],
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

export_game!(CardDraft);
