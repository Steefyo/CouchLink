//! The Skip-Bo bot. It sees only what its seat may know: its own hand, every
//! stockpile top, every discard pile and the building piles.
//!
//! One action per call, re-planned every time:
//! 1. Play a stockpile card (its own, or its partner's) straight onto a
//!    building pile when it fits. A wild stockpile card goes where it helps
//!    most and hands no opponent their stockpile card.
//! 2. Otherwise look for a chain that unlocks a stockpile card: the cards
//!    from the pile's next value up to just below the stockpile top, taken
//!    from discard tops first, then the hand, using wilds only to fill gaps
//!    (at most two, three when the stockpile is nearly empty). Play its
//!    first card.
//! 3. Otherwise play "free" cards, discard tops before hand cards, unless
//!    the pile would then sit one below an opponent's stockpile top. Wilds
//!    are never spent this way.
//! 4. End the turn by discarding: onto a pile whose top is one higher (a
//!    descending run) or the same value, high cards onto empty piles, never
//!    burying a lower card when it can help it, and a wild only when nothing
//!    else is left.

use super::*;

/// A card source as the bot sees it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum S {
    Hand(u8),
    Disc(usize),
    MateDisc(usize),
}

impl S {
    fn action(self, pile: usize) -> Action {
        match self {
            S::Hand(c) => Action::Play { from: Src::Hand, card: c, i: 0, pile },
            S::Disc(i) => Action::Play { from: Src::Discard, card: 0, i, pile },
            S::MateDisc(i) => Action::Play { from: Src::MateDiscard, card: 0, i, pile },
        }
    }
}

/// What the bot can play from, apart from the stockpiles.
#[derive(Clone)]
struct Res {
    hand: [u8; 13],
    disc: Vec<Vec<u8>>,
    mate: Vec<Vec<u8>>,
}

impl Res {
    fn new(s: &State, pid: &str) -> Res {
        let mut hand = [0u8; 13];
        for &c in &s.seats[pid].hand {
            hand[c as usize] += 1;
        }
        let mate = s.mate(pid).map(|m| s.seats[&m].discards.clone()).unwrap_or_default();
        Res { hand, disc: s.seats[pid].discards.clone(), mate }
    }

    /// Takes a card worth `v` (never a wild); discard tops first.
    fn take(&mut self, v: u8) -> Option<S> {
        for (i, d) in self.disc.iter_mut().enumerate() {
            if d.last() == Some(&v) {
                d.pop();
                return Some(S::Disc(i));
            }
        }
        for (i, d) in self.mate.iter_mut().enumerate() {
            if d.last() == Some(&v) {
                d.pop();
                return Some(S::MateDisc(i));
            }
        }
        if self.hand[v as usize] > 0 {
            self.hand[v as usize] -= 1;
            return Some(S::Hand(v));
        }
        None
    }

    fn take_wild(&mut self) -> Option<S> {
        self.take(WILD)
    }

    fn holds(&self, v: u8) -> bool {
        self.hand[v as usize] > 0 || self.disc.iter().chain(&self.mate).any(|d| d.last() == Some(&v))
    }
}

/// Stockpile tops of the seats on the other side.
fn threats(s: &State, pid: &str) -> Vec<u8> {
    let mate = s.mate(pid);
    s.order
        .iter()
        .filter(|p| p.as_str() != pid && Some(*p) != mate.as_ref())
        .filter_map(|p| s.seats[p].stock.last().copied())
        .filter(|&t| t != WILD)
        .collect()
}

/// Whether leaving a pile at `len` cards lets an opponent play their
/// stockpile card straight on.
fn hands_over(len: usize, threats: &[u8]) -> bool {
    let next = if len >= TOP as usize { 1 } else { len as u8 + 1 };
    threats.contains(&next)
}

pub fn turn(s: &mut State, pid: &str) -> Action {
    let threats = threats(s, pid);
    let lens: Vec<usize> = s.build.iter().map(Vec::len).collect();
    let res = Res::new(s, pid);

    let mut stocks = vec![(Src::Stock, s.seats[pid].stock.last().copied(), s.seats[pid].stock.len())];
    if let Some(m) = s.mate(pid) {
        stocks.push((Src::MateStock, s.seats[&m].stock.last().copied(), s.seats[&m].stock.len()));
    }

    // 1. A stockpile card that fits.
    for &(from, top, _) in &stocks {
        let Some(t) = top else { continue };
        let mut best: Option<(i32, usize)> = None;
        for (p, &len) in lens.iter().enumerate() {
            if !fits(t, len) {
                continue;
            }
            let mut v = 0;
            if hands_over(len + 1, &threats) {
                v -= 10;
            }
            if t == WILD {
                // Wild: carry on from it, or close in on 12.
                if len + 2 <= TOP as usize && res.holds(len as u8 + 2) {
                    v += 5;
                }
                v += len as i32 / 3;
            }
            if best.map_or(true, |(b, _)| v > b) {
                best = Some((v, p));
            }
        }
        if let Some((_, pile)) = best {
            return Action::Play { from, card: 0, i: 0, pile };
        }
    }

    // 2. A chain that unlocks a stockpile card.
    let mut best: Option<(i32, S, usize)> = None;
    for &(_, top, left) in &stocks {
        let Some(t) = top else { continue };
        if t == WILD {
            continue;
        }
        let max_wilds = if left <= 3 { 3 } else { 2 };
        for (p, &len) in lens.iter().enumerate() {
            if t as usize <= len + 1 {
                continue;
            }
            let mut r = res.clone();
            let (mut cost, mut wilds, mut first) = (0, 0, None);
            let mut ok = true;
            for v in (len as u8 + 1)..t {
                let got = match r.take(v) {
                    Some(src) => {
                        if matches!(src, S::Hand(_)) {
                            cost += 1;
                        }
                        Some(src)
                    }
                    None => {
                        wilds += 1;
                        cost += 4;
                        r.take_wild()
                    }
                };
                match got {
                    Some(src) if wilds <= max_wilds => {
                        first.get_or_insert(src);
                    }
                    _ => {
                        ok = false;
                        break;
                    }
                }
            }
            if !ok {
                continue;
            }
            if let Some(src) = first {
                if best.map_or(true, |(b, _, _)| cost < b) {
                    best = Some((cost, src, p));
                }
            }
        }
    }
    if let Some((_, src, pile)) = best {
        return src.action(pile);
    }

    // 3. Free plays. Completing a pile is always welcome: its cards go back
    //    into the draw pile. Otherwise only plays that hand nobody their
    //    stockpile card, unless the draw pile is running dry and the table
    //    would stall.
    let dry = s.deck.len() <= 2 * HAND || s.idle > 0;
    for (p, &len) in lens.iter().enumerate() {
        if len + 1 == TOP as usize {
            let mut r = res.clone();
            if let Some(src) = r.take(TOP).or_else(|| if dry { r.take_wild() } else { None }) {
                return src.action(p);
            }
        }
    }
    for careful in [true, false] {
        if !careful && !dry {
            break;
        }
        for want_disc in [true, false] {
            for (p, &len) in lens.iter().enumerate() {
                if len >= TOP as usize || (careful && hands_over(len + 1, &threats)) {
                    continue;
                }
                let v = len as u8 + 1;
                let mut r = res.clone();
                let Some(src) = r.take(v) else { continue };
                if want_disc == matches!(src, S::Hand(_)) {
                    continue;
                }
                return src.action(p);
            }
        }
    }
    // With nothing left to draw, wilds in hand only push the piles on:
    // spend them on the pile closest to 12.
    if s.deck.is_empty() && res.hand[WILD as usize] > 0 {
        if let Some((p, _)) = lens.iter().enumerate().filter(|(_, &l)| l < TOP as usize).max_by_key(|(_, &l)| l) {
            return S::Hand(WILD).action(p);
        }
    }

    // 4. Discard to end the turn.
    let hand = &s.seats[pid].hand;
    if hand.is_empty() {
        return Action::Pass;
    }
    let only_wilds = hand.iter().all(|&c| c == WILD);
    let mut best: Option<(i32, u8, usize)> = None;
    for &c in hand {
        if c == WILD && !only_wilds {
            continue;
        }
        for (i, d) in s.seats[pid].discards.iter().enumerate() {
            let v: i32 = match d.last().copied() {
                _ if c == WILD => 0,
                None => {
                    // High cards start new piles; keep one pile free when we can.
                    let empty = s.seats[pid].discards.iter().filter(|d| d.is_empty()).count() as i32;
                    c as i32 / 2 + if empty > 1 { 3 } else { -1 }
                }
                Some(t) if t == c + 1 => 14,
                Some(t) if t == c => 10,
                Some(WILD) => -8,
                Some(t) if t > c => 6 - (t - c) as i32,
                Some(t) => -2 * (c - t) as i32 - 2,
            };
            let v = v + c as i32 / 4;
            if best.map_or(true, |(b, _, _)| v > b) {
                best = Some((v, c, i));
            }
        }
    }
    let (_, card, pile) = best.expect("a card to discard");
    Action::Discard { card, pile }
}
