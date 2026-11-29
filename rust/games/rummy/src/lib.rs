//! Rummy and Gin Rummy. The main screen shows the melds on the table, the top of the
//! discard pile, the stock and how many cards everyone holds. Each phone
//! holds its own hand, with its best melds picked out.
//!
//! The first seat picks the variant and the length of the game.
//!
//! **Rummy** (2–6 players):
//! - One 52-card deck, two shuffled together for 5–6 players. Deal 10 cards
//!   each to 2 players, 7 to 3–4 and 6 to 5–6. The next card starts the
//!   discard pile, the rest is the stock.
//! - On your turn draw the top card of the stock or of the discard pile.
//!   Then you may meld: a set (3 or 4 cards of one rank, all in different
//!   suits) or a run (3 or more cards in sequence in one suit). The ace is low
//!   (A-2-3) or high (Q-K-A), never both (no K-A-2). You may also lay off
//!   single cards on any meld on the table. End the turn with a discard; a
//!   card taken from the discard pile can't go straight back.
//! - The first player with no cards left (by melding, laying off or the last
//!   discard) wins the hand and scores the cards left in the other hands:
//!   aces 1, number cards their value, J Q K 10.
//! - An empty stock: the discard pile (all but its top card) is turned over,
//!   unshuffled, as the new stock. After the third turn-over, or when there
//!   is nothing to turn over, the hand ends with no score.
//!
//! **Gin Rummy** (2 players):
//! - 10 cards each, one upcard, the rest the stock. Draw from the stock or
//!   take the discard, then discard (not the card just taken).
//! - Instead of a plain discard you may knock when the 10 cards you keep
//!   leave 10 points of deadwood or less (cards in no meld; the cards are
//!   arranged for you into the melds that leave the least). With no
//!   deadwood that is gin.
//! - The knocker's melds go on the table. Unless it is gin, the defender may
//!   lay off cards on them, then the defender's own cards are arranged.
//!   Knocker lower: they score the difference. Defender equal or lower: an
//!   undercut, the defender scores the difference plus 25. Gin scores 25
//!   plus the defender's deadwood.
//! - When only two cards are left in the stock after a discard without a
//!   knock, the hand is void.
//!
//! Games run to a target score (Rummy 100 or 250, Gin 100) or a single hand.
//!
//! Simplifications: no "rummy" double bonus for going out in one turn; in
//! Gin no upcard ritual on the first turn (the first player simply draws or
//! takes it), no big gin, and no game, box or shutout bonuses at the end.

use std::collections::{BTreeMap, HashMap};

use couchlink_core::{export_game, Game, Player, Rng};
use serde::{Deserialize, Serialize};

pub const GIN_BONUS: u32 = 25;
pub const UNDERCUT_BONUS: u32 = 25;
pub const KNOCK_MAX: u32 = 10;
pub const MAX_FLIPS: u32 = 3;
const LOG: usize = 14;

pub const RUMMY_TARGETS: [u32; 3] = [100, 250, 0];
pub const GIN_TARGETS: [u32; 2] = [100, 0];

// ------------------------------------------------------------------ cards

/// One card: rank 1 (ace) to 13 (king), suit 0 ♠, 1 ♥, 2 ♣, 3 ♦.
#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq, Hash)]
pub struct Card {
    pub id: u8,
    pub r: u8,
    pub s: u8,
}

impl Card {
    pub fn value(&self) -> u32 {
        self.r.min(10) as u32
    }
}

pub fn deck(decks: usize) -> Vec<Card> {
    let mut d = Vec::with_capacity(52 * decks);
    for k in 0..decks {
        for s in 0..4u8 {
            for r in 1..=13u8 {
                d.push(Card { id: (k * 52) as u8 + s * 13 + (r - 1), r, s });
            }
        }
    }
    d
}

pub fn points(h: &[Card]) -> u32 {
    h.iter().map(Card::value).sum()
}

fn sort_hand(h: &mut [Card]) {
    h.sort_by_key(|c| (c.s, c.r, c.id));
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum Kind {
    Set,
    Run,
}

/// Whether `cards` form a meld; if so its kind and the cards in table
/// order (a run by rank with the ace where it belongs, a set by suit).
pub fn meld_of(cards: &[Card]) -> Option<(Kind, Vec<Card>)> {
    if cards.len() < 3 {
        return None;
    }
    let r0 = cards[0].r;
    if cards.iter().all(|c| c.r == r0) {
        let mut suits: Vec<u8> = cards.iter().map(|c| c.s).collect();
        suits.sort();
        suits.dedup();
        if suits.len() == cards.len() && cards.len() <= 4 {
            let mut v = cards.to_vec();
            v.sort_by_key(|c| c.s);
            return Some((Kind::Set, v));
        }
        return None;
    }
    let s0 = cards[0].s;
    if !cards.iter().all(|c| c.s == s0) {
        return None;
    }
    for high in [false, true] {
        let rank = |c: &Card| if high && c.r == 1 { 14 } else { c.r };
        let mut v = cards.to_vec();
        v.sort_by_key(rank);
        if v.windows(2).all(|w| rank(&w[1]) == rank(&w[0]) + 1) {
            return Some((Kind::Run, v));
        }
    }
    None
}

/// Every meld that can be made from cards of `hand`, as index sets.
pub fn candidates(hand: &[Card]) -> Vec<Vec<usize>> {
    let mut out = vec![];
    // Sets: per rank, every 3- or 4-card choice with distinct suits.
    for r in 1..=13u8 {
        let idx: Vec<usize> = (0..hand.len()).filter(|&i| hand[i].r == r).collect();
        if idx.len() < 3 {
            continue;
        }
        let n = idx.len();
        for m in 0u32..(1 << n) {
            let k = m.count_ones() as usize;
            if !(3..=4).contains(&k) {
                continue;
            }
            let pick: Vec<usize> = (0..n).filter(|b| m >> b & 1 == 1).map(|b| idx[b]).collect();
            let mut suits: Vec<u8> = pick.iter().map(|&i| hand[i].s).collect();
            suits.sort();
            suits.dedup();
            if suits.len() == k {
                out.push(pick);
            }
        }
    }
    // Runs: per suit, every stretch of 3+ ranks (14 is the high ace), with
    // every choice among duplicate cards (two decks).
    for s in 0..4u8 {
        let at = |r: u8| -> Vec<usize> {
            let rr = if r == 14 { 1 } else { r };
            (0..hand.len()).filter(|&i| hand[i].s == s && hand[i].r == rr).collect()
        };
        for start in 1..=12u8 {
            let mut choices: Vec<Vec<usize>> = vec![vec![]];
            let mut r = start;
            while r <= 14 {
                let here = at(r);
                if here.is_empty() {
                    break;
                }
                let mut next = vec![];
                for c in &choices {
                    for &i in &here {
                        let mut v = c.clone();
                        v.push(i);
                        next.push(v);
                    }
                }
                choices = next;
                if r - start + 1 >= 3 {
                    out.extend(choices.iter().cloned());
                }
                r += 1;
            }
        }
    }
    out
}

/// The melds that leave the least deadwood: (deadwood points, melds as
/// index sets). Ties keep fewer, larger melds out of the search order.
pub fn best(hand: &[Card]) -> (u32, Vec<Vec<usize>>) {
    let n = hand.len();
    assert!(n <= 63);
    let cands = candidates(hand);
    let masks: Vec<u64> = cands.iter().map(|c| c.iter().fold(0u64, |m, &i| m | 1 << i)).collect();
    // Candidates by their lowest card.
    let mut by_low: Vec<Vec<usize>> = vec![vec![]; n];
    for (k, &m) in masks.iter().enumerate() {
        by_low[m.trailing_zeros() as usize].push(k);
    }
    let mut memo: HashMap<u64, u32> = HashMap::new();
    fn go(used: u64, n: usize, hand: &[Card], masks: &[u64], by_low: &[Vec<usize>], memo: &mut HashMap<u64, u32>) -> u32 {
        let Some(i) = (0..n).find(|&i| used >> i & 1 == 0) else { return 0 };
        if let Some(&v) = memo.get(&used) {
            return v;
        }
        let mut b = hand[i].value() + go(used | 1 << i, n, hand, masks, by_low, memo);
        for &k in &by_low[i] {
            if masks[k] & used == 0 {
                b = b.min(go(used | masks[k], n, hand, masks, by_low, memo));
            }
        }
        memo.insert(used, b);
        b
    }
    let total = go(0, n, hand, &masks, &by_low, &mut memo);
    // Walk the memo back to the melds.
    let mut melds = vec![];
    let mut used = 0u64;
    while let Some(i) = (0..n).find(|&i| used >> i & 1 == 0) {
        let here = go(used, n, hand, &masks, &by_low, &mut memo);
        let mut took = None;
        for &k in &by_low[i] {
            if masks[k] & used == 0 && go(used | masks[k], n, hand, &masks, &by_low, &mut memo) == here {
                took = Some(k);
                break;
            }
        }
        match took {
            Some(k) => {
                used |= masks[k];
                melds.push(cands[k].clone());
            }
            None => used |= 1 << i,
        }
    }
    (total, melds)
}

pub fn deadwood(hand: &[Card]) -> u32 {
    best(hand).0
}

// ------------------------------------------------------------------ state

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum Variant {
    Rummy,
    Gin,
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum Phase {
    /// The first seat picks the variant and the target.
    Setup,
    Play,
    /// Gin: the defender lays off on the knocker's melds.
    Layoff,
    /// A hand is over; everyone taps Next hand.
    Hand,
    Over,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct Meld {
    pub id: u32,
    pub kind: Kind,
    pub cards: Vec<Card>,
    pub by: String,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Seat {
    pub hand: Vec<Card>,
    pub score: u32,
    pub ready: bool,
    pub won: u32,
    /// Bumped when something lands on this player (a knock, a loss), so
    /// the phone vibrates.
    pub buzz: u32,
}

/// Gin: a knock waiting for the defender's layoffs. Public.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Knock {
    pub by: String,
    pub defender: String,
    pub gin: bool,
    /// The knocker's deadwood cards and their points.
    pub dead: Vec<Card>,
    pub points: u32,
    /// Cards the defender has laid off so far.
    pub laid: Vec<Card>,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct Moment {
    pub seq: u32,
    /// deal, draw, take, meld, layoff, discard, flip, out, knock, gin,
    /// undercut, void
    pub kind: String,
    pub by: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub target: Option<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub cards: Vec<Card>,
    /// Points, or a count.
    #[serde(default)]
    pub n: u32,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct HandResult {
    /// out, gin, knock, undercut, void
    pub kind: String,
    pub winner: Option<String>,
    pub points: u32,
    /// Gin: who knocked.
    #[serde(default)]
    pub knocker: Option<String>,
    /// The cards left in each hand that count (Rummy: every hand; Gin:
    /// each player's deadwood), revealed for the scoring.
    pub left: BTreeMap<String, Vec<Card>>,
    /// Gin: each player's own melds.
    #[serde(default)]
    pub melds: BTreeMap<String, Vec<Vec<Card>>>,
    /// Deadwood points per player.
    pub dead: BTreeMap<String, u32>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct State {
    pub phase: Phase,
    pub order: Vec<String>,
    pub seats: BTreeMap<String, Seat>,
    pub variant: Variant,
    /// Target score; 0 is a single hand.
    pub target: u32,
    pub stock: Vec<Card>,
    pub discard: Vec<Card>,
    pub melds: Vec<Meld>,
    pub next_meld: u32,
    pub turn: usize,
    pub dealer: usize,
    /// The current player has drawn this turn.
    pub drawn: bool,
    /// The card the current player took from the discard pile this turn.
    pub took: Option<u8>,
    pub flips: u32,
    pub knock: Option<Knock>,
    pub log: Vec<Moment>,
    pub seq: u32,
    pub round: u32,
    pub result: Option<HandResult>,
    pub winner: Option<String>,
    pub rng: Rng,
}

impl State {
    fn n(&self) -> usize {
        self.order.len()
    }
    pub fn current(&self) -> &str {
        &self.order[self.turn]
    }
    pub fn hand(&self, pid: &str) -> &[Card] {
        &self.seats[pid].hand
    }
    fn hand_mut(&mut self, pid: &str) -> &mut Vec<Card> {
        &mut self.seats.get_mut(pid).unwrap().hand
    }
    fn moment(&mut self, kind: &str, by: &str) -> &mut Moment {
        self.seq += 1;
        self.log.push(Moment { seq: self.seq, kind: kind.into(), by: by.into(), target: None, cards: vec![], n: 0 });
        if self.log.len() > LOG {
            self.log.remove(0);
        }
        self.log.last_mut().unwrap()
    }
    fn my_move(&self, pid: &str) -> bool {
        self.phase == Phase::Play && self.current() == pid
    }

    fn deal_size(&self) -> usize {
        match (self.variant, self.n()) {
            (Variant::Gin, _) | (_, 2) => 10,
            (_, 3 | 4) => 7,
            _ => 6,
        }
    }

    fn start_hand(&mut self) {
        let decks = if self.n() >= 5 { 2 } else { 1 };
        let mut d = deck(decks);
        self.rng.shuffle(&mut d);
        let k = self.deal_size();
        let n = self.n();
        for i in 0..n {
            let p = self.order[(self.dealer + 1 + i) % n].clone();
            let seat = self.seats.get_mut(&p).unwrap();
            seat.hand = d.split_off(d.len() - k);
            seat.ready = false;
        }
        self.discard = vec![d.pop().unwrap()];
        self.stock = d;
        self.melds.clear();
        self.knock = None;
        self.result = None;
        self.flips = 0;
        self.drawn = false;
        self.took = None;
        self.turn = (self.dealer + 1) % n;
        self.round += 1;
        self.phase = Phase::Play;
        let dealer = self.order[self.dealer].clone();
        let up = self.discard[0];
        self.moment("deal", &dealer).cards = vec![up];
    }

    fn end_turn(&mut self) {
        self.turn = (self.turn + 1) % self.n();
        self.drawn = false;
        self.took = None;
    }

    /// Cards `pid` may discard now.
    pub fn discards(&self, pid: &str) -> Vec<u8> {
        if !self.my_move(pid) || !self.drawn {
            return vec![];
        }
        let h = self.hand(pid);
        if h.len() == 1 {
            return vec![h[0].id];
        }
        h.iter().filter(|c| Some(c.id) != self.took).map(|c| c.id).collect()
    }

    /// Gin: the discards that allow a knock, with the deadwood left.
    pub fn knocks(&self, pid: &str) -> Vec<(u8, u32)> {
        if self.variant != Variant::Gin {
            return vec![];
        }
        self.discards(pid)
            .into_iter()
            .filter_map(|id| {
                let rest: Vec<Card> = self.hand(pid).iter().filter(|c| c.id != id).copied().collect();
                let d = deadwood(&rest);
                (d <= KNOCK_MAX).then_some((id, d))
            })
            .collect()
    }

    /// Cards of `pid`'s hand that fit a meld on the table: (card, meld).
    pub fn layoffs(&self, pid: &str) -> Vec<(u8, u32)> {
        let ok = match self.phase {
            Phase::Play => self.variant == Variant::Rummy && self.my_move(pid) && self.drawn,
            Phase::Layoff => self.knock.as_ref().is_some_and(|k| k.defender == pid),
            _ => false,
        };
        if !ok {
            return vec![];
        }
        let mut out = vec![];
        for c in self.hand(pid) {
            for m in &self.melds {
                let mut v = m.cards.clone();
                v.push(*c);
                if meld_of(&v).is_some() {
                    out.push((c.id, m.id));
                }
            }
        }
        out
    }

    /// Melds `pid` could put down now (Rummy, after drawing), as card ids.
    pub fn meldable(&self, pid: &str) -> Vec<Vec<u8>> {
        if self.variant != Variant::Rummy || !self.my_move(pid) || !self.drawn {
            return vec![];
        }
        let h = self.hand(pid);
        candidates(h).into_iter().map(|c| c.into_iter().map(|i| h[i].id).collect()).collect()
    }

    fn take_cards(&mut self, pid: &str, ids: &[u8]) -> Option<Vec<Card>> {
        let h = self.hand(pid);
        let mut out = vec![];
        for id in ids {
            let c = h.iter().find(|c| c.id == *id)?;
            if out.iter().any(|x: &Card| x.id == *id) {
                return None;
            }
            out.push(*c);
        }
        self.hand_mut(pid).retain(|c| !ids.contains(&c.id));
        Some(out)
    }

    fn void(&mut self) {
        let left = self.order.iter().map(|p| (p.clone(), self.seats[p].hand.clone())).collect();
        let dead = self.order.iter().map(|p| (p.clone(), points(&self.seats[p].hand))).collect();
        self.result = Some(HandResult {
            kind: "void".into(), winner: None, points: 0, knocker: None, left, melds: BTreeMap::new(), dead,
        });
        self.moment("void", "");
        self.finish_hand();
    }

    /// Rummy: `pid` has no cards left and wins the hand.
    fn out(&mut self, pid: &str) {
        let others: Vec<String> = self.order.iter().filter(|p| *p != pid).cloned().collect();
        let left: BTreeMap<String, Vec<Card>> = self.order.iter().map(|p| (p.clone(), self.seats[p].hand.clone())).collect();
        let dead: BTreeMap<String, u32> = left.iter().map(|(p, h)| (p.clone(), points(h))).collect();
        let pts: u32 = others.iter().map(|p| dead[p]).sum();
        for p in &others {
            self.seats.get_mut(p).unwrap().buzz += 1;
        }
        let s = self.seats.get_mut(pid).unwrap();
        s.score += pts;
        s.won += 1;
        self.moment("out", pid).n = pts;
        self.result = Some(HandResult {
            kind: "out".into(), winner: Some(pid.into()), points: pts, knocker: None, left, melds: BTreeMap::new(), dead,
        });
        self.finish_hand();
    }

    fn finish_hand(&mut self) {
        self.drawn = false;
        self.took = None;
        let top = self.order.iter().max_by_key(|p| self.seats[*p].score).cloned();
        let reached = self.target > 0 && self.order.iter().any(|p| self.seats[p].score >= self.target);
        if self.target == 0 || reached {
            self.phase = Phase::Over;
            self.winner = if self.target == 0 {
                self.result.as_ref().and_then(|r| r.winner.clone()).or(top)
            } else {
                top
            };
        } else {
            self.phase = Phase::Hand;
        }
        for s in self.seats.values_mut() {
            s.ready = false;
        }
    }

    /// Gin: `pid` discards `id` and knocks.
    fn gin_knock(&mut self, pid: &str, id: u8) {
        let c = self.take_cards(pid, &[id]).unwrap()[0];
        self.discard.push(c);
        let hand = self.hand(pid).to_vec();
        let (pts, melds) = best(&hand);
        let mut used = vec![false; hand.len()];
        for m in &melds {
            let cards: Vec<Card> = m.iter().map(|&i| hand[i]).collect();
            for &i in m {
                used[i] = true;
            }
            let (kind, cards) = meld_of(&cards).unwrap();
            self.melds.push(Meld { id: self.next_meld, kind, cards, by: pid.into() });
            self.next_meld += 1;
        }
        let dead: Vec<Card> = (0..hand.len()).filter(|&i| !used[i]).map(|i| hand[i]).collect();
        // The knocker's cards are all face up now: melds on the table, the
        // deadwood beside them.
        self.hand_mut(pid).clear();
        let defender = self.order.iter().find(|p| *p != pid).unwrap().clone();
        let gin = pts == 0;
        self.seats.get_mut(&defender).unwrap().buzz += 1;
        let m = self.moment(if gin { "gin" } else { "knock" }, pid);
        m.n = pts;
        m.target = Some(defender.clone());
        m.cards = vec![c];
        self.knock = Some(Knock { by: pid.into(), defender, gin, dead, points: pts, laid: vec![] });
        self.phase = Phase::Layoff;
        if gin {
            // No layoffs against gin.
            self.gin_settle();
        }
    }

    fn gin_settle(&mut self) {
        let k = self.knock.clone().unwrap();
        let dhand = self.hand(&k.defender).to_vec();
        let (dpts, dmelds) = best(&dhand);
        let mut used = vec![false; dhand.len()];
        for m in &dmelds {
            for &i in m {
                used[i] = true;
            }
        }
        let ddead: Vec<Card> = (0..dhand.len()).filter(|&i| !used[i]).map(|i| dhand[i]).collect();
        let (kind, winner, pts) = if k.gin {
            ("gin", k.by.clone(), GIN_BONUS + dpts)
        } else if dpts <= k.points {
            ("undercut", k.defender.clone(), UNDERCUT_BONUS + (k.points - dpts))
        } else {
            ("knock", k.by.clone(), dpts - k.points)
        };
        let loser = self.order.iter().find(|p| **p != winner).unwrap().clone();
        self.seats.get_mut(&loser).unwrap().buzz += 1;
        let s = self.seats.get_mut(&winner).unwrap();
        s.score += pts;
        s.won += 1;
        if kind == "undercut" {
            let m = self.moment("undercut", &winner);
            m.target = Some(k.by.clone());
            m.n = pts;
        } else {
            let m = self.moment("out", &winner);
            m.n = pts;
        }
        let kmelds: Vec<Vec<Card>> = self.melds.iter().filter(|m| m.by == k.by).map(|m| m.cards.clone()).collect();
        let mut melds = BTreeMap::new();
        melds.insert(k.by.clone(), kmelds);
        melds.insert(k.defender.clone(), dmelds.iter().map(|m| meld_of(&m.iter().map(|&i| dhand[i]).collect::<Vec<_>>()).unwrap().1).collect());
        let mut left = BTreeMap::new();
        left.insert(k.by.clone(), k.dead.clone());
        left.insert(k.defender.clone(), ddead);
        let mut dead = BTreeMap::new();
        dead.insert(k.by.clone(), k.points);
        dead.insert(k.defender.clone(), dpts);
        self.result = Some(HandResult { kind: kind.into(), winner: Some(winner), points: pts, knocker: Some(k.by.clone()), left, melds, dead });
        self.finish_hand();
    }
}

// ---------------------------------------------------------------- actions

#[derive(Clone, Debug, Deserialize)]
#[serde(tag = "type", rename_all = "lowercase")]
pub enum Action {
    /// Setup, first seat: the variant and the target (0: one hand).
    Start { variant: Variant, target: u32 },
    /// Draw the top card of the stock.
    Draw,
    /// Take the top card of the discard pile.
    Take,
    /// Rummy: put a meld on the table.
    Meld { cards: Vec<u8> },
    /// Add one card to a meld on the table.
    Layoff { card: u8, meld: u32 },
    Discard { card: u8 },
    /// Gin: discard this card and knock.
    Knock { card: u8 },
    /// Gin: the defender is done laying off.
    Done,
    /// Ready for the next hand.
    Next,
    /// After the game: back to the choice of variant, scores reset.
    Rematch,
}

pub struct Rummy;

fn new_state(players: &[Player], seed: u64) -> State {
    let order: Vec<String> = players.iter().map(|p| p.pid.clone()).collect();
    let seats = order
        .iter()
        .map(|p| (p.clone(), Seat { hand: vec![], score: 0, ready: false, won: 0, buzz: 0 }))
        .collect();
    let n = order.len();
    State {
        phase: Phase::Setup,
        order,
        seats,
        variant: Variant::Rummy,
        target: 100,
        stock: vec![],
        discard: vec![],
        melds: vec![],
        next_meld: 1,
        turn: 0,
        // The last seat deals first, so the first seat plays first.
        dealer: n.saturating_sub(1),
        drawn: false,
        took: None,
        flips: 0,
        knock: None,
        log: vec![],
        seq: 0,
        round: 0,
        result: None,
        winner: None,
        rng: Rng::new(seed),
    }
}

pub fn targets(v: Variant) -> &'static [u32] {
    match v {
        Variant::Rummy => &RUMMY_TARGETS,
        Variant::Gin => &GIN_TARGETS,
    }
}

impl Game for Rummy {
    type State = State;
    type Action = Action;
    type Public = Public;
    type Private = Private;

    fn setup(players: &[Player], seed: u64) -> State {
        new_state(players, seed)
    }

    fn action(s: &mut State, pid: &str, a: Action) {
        if !s.seats.contains_key(pid) || !(2..=6).contains(&s.n()) {
            return;
        }
        match (s.phase, a) {
            (Phase::Setup, Action::Start { variant, target }) => {
                if s.order[0] != pid || (variant == Variant::Gin && s.n() != 2) || !targets(variant).contains(&target) {
                    return;
                }
                s.variant = variant;
                s.target = target;
                s.start_hand();
            }
            (Phase::Play, Action::Draw) => {
                if !s.my_move(pid) || s.drawn {
                    return;
                }
                if s.stock.is_empty() {
                    // Only in Rummy: Gin voids the hand before this.
                    if s.discard.len() <= 1 || s.flips >= MAX_FLIPS {
                        s.void();
                        return;
                    }
                    let top = s.discard.pop().unwrap();
                    let mut rest = std::mem::replace(&mut s.discard, vec![top]);
                    rest.reverse();
                    s.stock = rest;
                    s.flips += 1;
                    s.moment("flip", "").n = s.stock.len() as u32;
                }
                let c = s.stock.pop().unwrap();
                s.hand_mut(pid).push(c);
                s.drawn = true;
                s.moment("draw", pid);
            }
            (Phase::Play, Action::Take) => {
                if !s.my_move(pid) || s.drawn || s.discard.is_empty() {
                    return;
                }
                let c = s.discard.pop().unwrap();
                s.hand_mut(pid).push(c);
                s.drawn = true;
                s.took = Some(c.id);
                s.moment("take", pid).cards = vec![c];
            }
            (Phase::Play, Action::Meld { cards }) => {
                if s.variant != Variant::Rummy || !s.my_move(pid) || !s.drawn {
                    return;
                }
                let picked: Vec<Card> = s.hand(pid).iter().filter(|c| cards.contains(&c.id)).copied().collect();
                if picked.len() != cards.len() {
                    return;
                }
                let Some((kind, ordered)) = meld_of(&picked) else { return };
                if s.take_cards(pid, &cards).is_none() {
                    return;
                }
                if s.took.is_some_and(|t| cards.contains(&t)) {
                    s.took = None;
                }
                s.melds.push(Meld { id: s.next_meld, kind, cards: ordered.clone(), by: pid.into() });
                s.next_meld += 1;
                let m = s.moment("meld", pid);
                m.cards = ordered;
                m.n = cards.len() as u32;
                if s.hand(pid).is_empty() {
                    s.out(pid);
                }
            }
            (Phase::Play | Phase::Layoff, Action::Layoff { card, meld }) => {
                if !s.layoffs(pid).contains(&(card, meld)) {
                    return;
                }
                let c = s.take_cards(pid, &[card]).unwrap()[0];
                if s.took == Some(card) {
                    s.took = None;
                }
                let m = s.melds.iter_mut().find(|m| m.id == meld).unwrap();
                let mut v = m.cards.clone();
                v.push(c);
                m.cards = meld_of(&v).unwrap().1;
                let owner = m.by.clone();
                if let Some(k) = s.knock.as_mut() {
                    k.laid.push(c);
                }
                let mo = s.moment("layoff", pid);
                mo.cards = vec![c];
                mo.target = Some(owner);
                if s.phase == Phase::Play && s.hand(pid).is_empty() {
                    s.out(pid);
                } else if s.phase == Phase::Layoff && s.hand(pid).is_empty() {
                    s.gin_settle();
                }
            }
            (Phase::Play, Action::Discard { card }) => {
                if !s.discards(pid).contains(&card) {
                    return;
                }
                let c = s.take_cards(pid, &[card]).unwrap()[0];
                s.discard.push(c);
                s.moment("discard", pid).cards = vec![c];
                if s.hand(pid).is_empty() {
                    s.out(pid);
                } else if s.variant == Variant::Gin && s.stock.len() <= 2 {
                    s.void();
                } else {
                    s.end_turn();
                }
            }
            (Phase::Play, Action::Knock { card }) => {
                if s.knocks(pid).iter().any(|k| k.0 == card) {
                    s.gin_knock(pid, card);
                }
            }
            (Phase::Layoff, Action::Done) => {
                if s.knock.as_ref().is_some_and(|k| k.defender == pid) {
                    s.gin_settle();
                }
            }
            (Phase::Hand, Action::Next) => {
                s.seats.get_mut(pid).unwrap().ready = true;
                if s.seats.values().all(|x| x.ready) {
                    s.dealer = (s.dealer + 1) % s.n();
                    s.start_hand();
                }
            }
            (Phase::Over, Action::Rematch) => {
                for x in s.seats.values_mut() {
                    x.score = 0;
                    x.won = 0;
                    x.hand.clear();
                    x.ready = false;
                }
                s.winner = None;
                s.result = None;
                s.round = 0;
                s.melds.clear();
                s.stock.clear();
                s.discard.clear();
                s.knock = None;
                s.dealer = (s.dealer + 1) % s.n();
                s.phase = Phase::Setup;
            }
            _ => {}
        }
    }

    const BOTS: bool = true;

    fn bot(s: &mut State, pid: &str) -> Option<Action> {
        if !s.seats.contains_key(pid) || !(2..=6).contains(&s.n()) {
            return None;
        }
        match s.phase {
            Phase::Setup => (s.order[0] == pid).then(|| {
                // An all-bot table plays Gin now and then.
                if s.n() == 2 && s.rng.chance(0.5) {
                    Action::Start { variant: Variant::Gin, target: 100 }
                } else {
                    Action::Start { variant: Variant::Rummy, target: 100 }
                }
            }),
            Phase::Hand => (!s.seats[pid].ready).then_some(Action::Next),
            Phase::Over => None,
            Phase::Layoff => bot_layoff(s, pid),
            Phase::Play => {
                if s.current() != pid {
                    None
                } else if !s.drawn {
                    Some(bot_draw(s, pid))
                } else if s.variant == Variant::Rummy {
                    Some(bot_rummy(s, pid))
                } else {
                    Some(bot_gin(s, pid))
                }
            }
        }
    }

    fn public_view(s: &State) -> Public {
        let players = s
            .order
            .iter()
            .map(|p| {
                let x = &s.seats[p];
                (p.clone(), PubSeat { cards: x.hand.len(), score: x.score, ready: x.ready, won: x.won })
            })
            .collect();
        Public {
            phase: s.phase,
            variant: s.variant,
            target: s.target,
            order: s.order.clone(),
            turn: s.order.get(s.turn).cloned().unwrap_or_default(),
            dealer: s.order.get(s.dealer).cloned().unwrap_or_default(),
            drawn: s.drawn,
            stock: s.stock.len(),
            top: s.discard.last().copied(),
            discard: s.discard.len(),
            took: s.took.and_then(|id| s.hand(s.current()).iter().find(|c| c.id == id).copied()),
            melds: s.melds.clone(),
            players,
            knock: s.knock.clone(),
            log: s.log.clone(),
            round: s.round,
            result: s.result.clone(),
            winner: s.winner.clone(),
            chooser: s.order.first().cloned().unwrap_or_default(),
            gin_ok: s.n() == 2,
            flips: s.flips,
        }
    }

    fn private_view(s: &State, pid: &str) -> Private {
        let public = Self::public_view(s);
        let Some(seat) = s.seats.get(pid) else {
            return Private { public, spectator: true, mine: None };
        };
        let mut hand = seat.hand.clone();
        sort_hand(&mut hand);
        let (dead, groups) = if hand.is_empty() { (0, vec![]) } else { best(&hand) };
        let groups = groups.into_iter().map(|g| g.into_iter().map(|i| hand[i].id).collect()).collect();
        let my_turn = s.my_move(pid);
        let mine = Mine {
            me: pid.into(),
            hand,
            groups,
            deadwood: dead,
            my_turn,
            can_draw: my_turn && !s.drawn,
            can_take: my_turn && !s.drawn && !s.discard.is_empty(),
            took: if my_turn { s.took } else { None },
            meldable: s.meldable(pid),
            layoffs: s.layoffs(pid).into_iter().map(|(card, meld)| LayoffOpt { card, meld }).collect(),
            discards: s.discards(pid),
            knocks: s.knocks(pid).into_iter().map(|(card, deadwood)| KnockOpt { card, deadwood }).collect(),
            defending: s.phase == Phase::Layoff && s.knock.as_ref().is_some_and(|k| k.defender == pid),
            choose: s.phase == Phase::Setup && s.order[0] == pid,
            can_next: s.phase == Phase::Hand && !seat.ready,
            can_rematch: s.phase == Phase::Over,
            buzz: seat.buzz,
        };
        Private { public, spectator: false, mine: Some(mine) }
    }
}

// -------------------------------------------------------------------- bot

/// How much a loose card helps toward a future meld in `hand`.
fn potential(c: &Card, hand: &[Card]) -> u32 {
    let mut p = 0;
    for x in hand {
        if x.id == c.id {
            continue;
        }
        if x.r == c.r && x.s != c.s {
            p += 5;
        } else if x.s == c.s {
            let hi = |r: u8| if r == 1 { 14 } else { r as i32 };
            let d = (x.r as i32 - c.r as i32).abs().min((hi(x.r) - hi(c.r)).abs());
            if d == 1 {
                p += 4;
            } else if d == 2 {
                p += 2;
            }
        }
    }
    p
}

/// The best discard among `ids` from `hand`: least deadwood left, then the
/// highest card with the least promise. Returns (card, deadwood left).
fn pick_discard(hand: &[Card], ids: &[u8]) -> (u8, u32) {
    let mut best_pick = (ids[0], u32::MAX, i64::MIN);
    for &id in ids {
        let rest: Vec<Card> = hand.iter().filter(|c| c.id != id).copied().collect();
        let (d, groups) = best(&rest);
        let c = hand.iter().find(|c| c.id == id).unwrap();
        let in_meld: Vec<usize> = groups.concat();
        let loose: Vec<Card> = (0..rest.len()).filter(|i| !in_meld.contains(i)).map(|i| rest[i]).collect();
        let key = c.value() as i64 * 2 - potential(c, &loose) as i64 * 2;
        if d < best_pick.1 || (d == best_pick.1 && key > best_pick.2) {
            best_pick = (id, d, key);
        }
    }
    (best_pick.0, best_pick.1)
}

fn fits_table(s: &State, c: &Card) -> bool {
    s.melds.iter().any(|m| {
        let mut v = m.cards.clone();
        v.push(*c);
        meld_of(&v).is_some()
    })
}

fn bot_draw(s: &State, pid: &str) -> Action {
    let Some(top) = s.discard.last().copied() else { return Action::Draw };
    let hand = s.hand(pid).to_vec();
    if s.variant == Variant::Rummy && fits_table(s, &top) {
        return Action::Take;
    }
    let now = deadwood(&hand);
    let mut with = hand.clone();
    with.push(top);
    let (_, groups) = best(&with);
    let used = groups.iter().any(|g| g.contains(&(with.len() - 1)));
    if !used {
        return Action::Draw;
    }
    let ids: Vec<u8> = hand.iter().map(|c| c.id).collect();
    let (_, after) = pick_discard(&with, &ids);
    if after < now {
        Action::Take
    } else {
        Action::Draw
    }
}

fn bot_rummy(s: &State, pid: &str) -> Action {
    let hand = s.hand(pid).to_vec();
    // Meld what the best arrangement melds.
    let (_, groups) = best(&hand);
    if let Some(g) = groups.first() {
        return Action::Meld { cards: g.iter().map(|&i| hand[i].id).collect() };
    }
    // Lay off what fits, the highest first.
    let mut lay = s.layoffs(pid);
    lay.sort_by_key(|(id, _)| std::cmp::Reverse(hand.iter().find(|c| c.id == *id).map_or(0, |c| c.value())));
    if let Some(&(card, meld)) = lay.first() {
        return Action::Layoff { card, meld };
    }
    let ids = s.discards(pid);
    Action::Discard { card: pick_discard(&hand, &ids).0 }
}

fn bot_gin(s: &State, pid: &str) -> Action {
    let hand = s.hand(pid).to_vec();
    let ids = s.discards(pid);
    let (card, dead) = pick_discard(&hand, &ids);
    if dead == 0 || (dead <= KNOCK_MAX && (dead <= 6 || s.stock.len() < 20)) {
        return Action::Knock { card };
    }
    Action::Discard { card }
}

/// The defender lays off a card when that lowers their deadwood.
fn bot_layoff(s: &State, pid: &str) -> Option<Action> {
    if !s.knock.as_ref().is_some_and(|k| k.defender == pid) {
        return None;
    }
    let hand = s.hand(pid).to_vec();
    let now = deadwood(&hand);
    for (card, meld) in s.layoffs(pid) {
        let rest: Vec<Card> = hand.iter().filter(|c| c.id != card).copied().collect();
        if deadwood(&rest) < now {
            return Some(Action::Layoff { card, meld });
        }
    }
    Some(Action::Done)
}

// ------------------------------------------------------------------ views

#[derive(Clone, Debug, Serialize)]
pub struct PubSeat {
    pub cards: usize,
    pub score: u32,
    pub ready: bool,
    pub won: u32,
}

#[derive(Clone, Debug, Serialize)]
pub struct Public {
    pub phase: Phase,
    pub variant: Variant,
    pub target: u32,
    pub order: Vec<String>,
    pub turn: String,
    pub dealer: String,
    /// The current player has drawn and is melding or discarding.
    pub drawn: bool,
    pub stock: usize,
    pub top: Option<Card>,
    pub discard: usize,
    /// The card the current player took from the discard pile (everyone saw it).
    pub took: Option<Card>,
    pub melds: Vec<Meld>,
    pub players: BTreeMap<String, PubSeat>,
    pub knock: Option<Knock>,
    pub log: Vec<Moment>,
    pub round: u32,
    pub result: Option<HandResult>,
    pub winner: Option<String>,
    pub chooser: String,
    pub gin_ok: bool,
    pub flips: u32,
}

#[derive(Clone, Debug, Serialize)]
pub struct LayoffOpt {
    pub card: u8,
    pub meld: u32,
}

#[derive(Clone, Debug, Serialize)]
pub struct KnockOpt {
    pub card: u8,
    pub deadwood: u32,
}

#[derive(Clone, Debug, Serialize)]
pub struct Mine {
    pub me: String,
    pub hand: Vec<Card>,
    /// The best melds in the hand, as card ids.
    pub groups: Vec<Vec<u8>>,
    pub deadwood: u32,
    pub my_turn: bool,
    pub can_draw: bool,
    pub can_take: bool,
    pub took: Option<u8>,
    /// Every meld this phone may put down now.
    pub meldable: Vec<Vec<u8>>,
    pub layoffs: Vec<LayoffOpt>,
    pub discards: Vec<u8>,
    pub knocks: Vec<KnockOpt>,
    pub defending: bool,
    pub choose: bool,
    pub can_next: bool,
    pub can_rematch: bool,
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

export_game!(Rummy);

#[cfg(test)]
mod tests;
