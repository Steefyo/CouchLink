//! The bots' bidding system: modest Standard American.
//!
//! - Points: high-card points (A 4, K 3, Q 2, J 1) plus a point for every
//!   card over four in a suit; with a fit, shortness (void 3, singleton 2,
//!   doubleton 1) instead.
//! - Openings: 1NT 15–17 and 2NT 20–21 balanced; otherwise 13+ points opens
//!   one of a suit with five-card majors (the longer major, spades with
//!   5–5), else the longer minor (1♦ with 4–4, 1♣ with 3–3). Weak twos in
//!   ♦ ♥ ♠ with a decent six-card suit and 5–10 HCP, three-level preempts
//!   with seven cards. No strong 2♣: big hands open at the one level.
//! - Responses to one of a suit: raises 6–9 / 10–12 (limit) / 13+ (game in
//!   a major) with three-card major or five-card minor support; a new suit
//!   at the one level with four cards (6+), at the two level with 10+;
//!   1NT 6–10, 2NT 11–12, 3NT 13–15. Opener rebids naturally by strength.
//! - Over 1NT: Stayman (2♣) with a four-card major and 8+, weak takeouts
//!   at the two level, 2NT/3NT by points, 3♥/3♠ five-card major game force,
//!   4♥/4♠ with six, quantitative 4NT, 6NT, 7NT.
//! - Competition: simple overcalls (5+ cards, 8–16), 1NT overcall 15–18
//!   with a stopper, takeout doubles of a low suit bid, and penalty doubles
//!   when the defence looks strong or the opponents outbid a side with the
//!   balance of strength. Bots never redouble.
//! - After that, every call comes from one rule: estimate the side's points
//!   and best fit from what partner has shown, and bid the right level
//!   (part score, game, small or grand slam) or pass.
//!
//! The bot only looks at its own hand and the auction.

use crate::{bid_rank, caller, last_bid, legal_call, rank, suit, Call, Card, Strain};

const C: usize = 0;
const D: usize = 1;
const H: usize = 2;
const S: usize = 3;

fn st(s: usize) -> Strain {
    Strain::from_idx(s)
}
fn bid(level: u8, s: Strain) -> Call {
    Call::Bid { level, strain: s }
}
fn major(s: usize) -> bool {
    s == H || s == S
}

/// What a bot knows about its own cards.
#[derive(Clone, Debug)]
pub struct Hand {
    pub cards: Vec<Card>,
    pub hcp: u8,
    pub len: [u8; 4],
    pub balanced: bool,
}

impl Hand {
    pub fn new(cards: &[Card]) -> Hand {
        let mut len = [0u8; 4];
        for c in cards {
            len[suit(*c)] += 1;
        }
        let doubletons = len.iter().filter(|l| **l == 2).count();
        Hand {
            cards: cards.to_vec(),
            hcp: crate::hcp(cards),
            len,
            balanced: len.iter().all(|l| *l >= 2) && doubletons <= 1,
        }
    }
    pub fn length_pts(&self) -> u8 {
        self.len.iter().map(|l| l.saturating_sub(4)).sum()
    }
    /// Shortness points for a hand that supports `trump`.
    pub fn short_pts(&self, trump: usize) -> u8 {
        (0..4).filter(|s| *s != trump).map(|s| [3, 2, 1][..].get(self.len[s] as usize).copied().unwrap_or(0)).sum()
    }
    pub fn pts(&self) -> u8 {
        self.hcp + self.length_pts()
    }
    fn has(&self, s: usize, r: u8) -> bool {
        self.cards.iter().any(|c| suit(*c) == s && rank(*c) == r)
    }
    /// Honours (A K Q J 10) in a suit.
    pub fn quality(&self, s: usize) -> usize {
        self.cards.iter().filter(|c| suit(**c) == s && rank(**c) >= 10).count()
    }
    pub fn stopper(&self, s: usize) -> bool {
        let l = self.len[s];
        self.has(s, 14) || (self.has(s, 13) && l >= 2) || (self.has(s, 12) && l >= 3) || (self.has(s, 11) && l >= 4)
    }
    /// The longest suit, preferring the higher-ranking one on a tie.
    fn longest(&self, among: &[usize]) -> Option<usize> {
        among.iter().copied().max_by_key(|s| (self.len[*s], *s))
    }
    /// Rough defensive tricks against a contract with this trump suit.
    pub fn defence(&self, trump: Option<usize>) -> f32 {
        let mut t = 0.0;
        for s in 0..4 {
            let l = self.len[s];
            let (a, k, q) = (self.has(s, 14), self.has(s, 13), self.has(s, 12));
            if Some(s) == trump {
                t += [a, k && l >= 2, q && l >= 3].iter().filter(|x| **x).count() as f32;
                if l >= 4 {
                    t += 0.5 * (l - 3) as f32;
                }
            } else {
                if a {
                    t += 1.0;
                }
                if k && a {
                    t += 1.0;
                } else if k && l >= 2 {
                    t += 0.5;
                }
                if q && a && k && l >= 3 {
                    t += 0.5;
                }
            }
        }
        t
    }
}

/// What a player has shown by their calls.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Shown {
    pub min: u8,
    pub max: u8,
    pub len: [u8; 4],
    pub nt: bool,
    pub bid: bool,
}

impl Default for Shown {
    fn default() -> Self {
        Shown { min: 0, max: 37, len: [0; 4], nt: false, bid: false }
    }
}

impl Shown {
    fn range(&mut self, lo: u8, hi: u8) {
        self.min = self.min.max(lo);
        self.max = self.max.min(hi).max(self.min);
    }
    fn at_least(&mut self, s: usize, n: u8) {
        self.len[s] = self.len[s].max(n);
    }
    /// A cautious guess at their points: a third of the way into the range.
    pub fn est(&self) -> u8 {
        self.min + (self.max - self.min).min(6) / 3
    }
}

fn bids_in(calls: &[Call], dealer: usize, seat: usize) -> Vec<(usize, u8, Strain)> {
    calls
        .iter()
        .enumerate()
        .filter(|(i, _)| caller(dealer, *i) == seat)
        .filter_map(|(i, c)| match *c {
            Call::Bid { level, strain } => Some((i, level, strain)),
            _ => None,
        })
        .collect()
}

fn first_bid(calls: &[Call]) -> Option<(usize, u8, Strain)> {
    calls.iter().enumerate().find_map(|(i, c)| match *c {
        Call::Bid { level, strain } => Some((i, level, strain)),
        _ => None,
    })
}

/// The lowest level at which `s` may be bid now (8 when it cannot).
pub fn cheapest(calls: &[Call], s: Strain) -> u8 {
    let min = last_bid(calls).map_or(0, |(_, l, x)| bid_rank(l, x) + 1);
    (1..=7).find(|l| bid_rank(*l, s) >= min).unwrap_or(8)
}

/// Reads one player's calls with this system.
pub fn infer(calls: &[Call], dealer: usize, seat: usize) -> Shown {
    let mut sh = Shown::default();
    let partner = (seat + 2) % 4;
    for (i, c) in calls.iter().enumerate() {
        if caller(dealer, i) != seat {
            continue;
        }
        let prior = &calls[..i];
        let opening = first_bid(prior);
        let mine = bids_in(prior, dealer, seat);
        let pa_first = bids_in(prior, dealer, partner).first().copied();
        let opened_by_partner = matches!((opening, pa_first), (Some((oi, ..)), Some((pi, ..))) if oi == pi);
        match *c {
            Call::Pass => {
                if opening.is_none() {
                    sh.range(0, 12);
                } else if mine.is_empty() && opened_by_partner && prior.len() >= 1 && prior[prior.len() - 1] == Call::Pass {
                    if let Some((_, 1, s)) = pa_first {
                        if s != Strain::N {
                            sh.range(0, 5);
                        }
                    }
                }
            }
            Call::Double => {
                let opp_open = opening.map_or(false, |(oi, ..)| caller(dealer, oi) % 2 != seat % 2);
                if mine.is_empty() && pa_first.is_none() && opp_open {
                    sh.range(12, 37);
                    let opp: Vec<Strain> = calls[..i]
                        .iter()
                        .enumerate()
                        .filter(|(j, _)| caller(dealer, *j) % 2 != seat % 2)
                        .filter_map(|(_, c)| match c { Call::Bid { strain, .. } => Some(*strain), _ => None })
                        .collect();
                    for s in 0..4 {
                        if !opp.contains(&st(s)) {
                            sh.at_least(s, 3);
                        }
                    }
                }
            }
            Call::Redouble => {}
            Call::Bid { level, strain } => {
                sh.bid = true;
                let s = strain.trump();
                let natural_nt = strain == Strain::N;
                let jump = level > cheapest(prior, strain);
                match opening {
                    None => match (level, s) {
                        (1, None) => { sh.range(15, 17); sh.nt = true; }
                        (2, None) => { sh.range(20, 21); sh.nt = true; }
                        (1, Some(x)) => { sh.range(12, 21); sh.at_least(x, if major(x) { 5 } else { 3 }); }
                        (2, Some(x)) => { sh.range(5, 10); sh.at_least(x, 6); }
                        (_, Some(x)) => { sh.range(5, 10); sh.at_least(x, 7); }
                        _ => { sh.range(20, 37); }
                    },
                    Some(_) if mine.is_empty() => {
                        if opened_by_partner {
                            let (_, pl, ps) = pa_first.unwrap();
                            match (pl, ps) {
                                (1, Strain::N) => match (level, strain) {
                                    (2, Strain::C) => sh.range(8, 37),
                                    (2, x) if x != Strain::N => { sh.range(0, 7); sh.at_least(x.idx(), 5); }
                                    (2, Strain::N) => { sh.range(8, 9); sh.nt = true; }
                                    (3, Strain::H) | (3, Strain::S) => { sh.range(10, 15); sh.at_least(strain.idx(), 5); }
                                    (3, Strain::N) => { sh.range(10, 15); sh.nt = true; }
                                    (4, Strain::H) | (4, Strain::S) => { sh.range(10, 15); sh.at_least(strain.idx(), 6); }
                                    (4, Strain::N) => { sh.range(16, 17); sh.nt = true; }
                                    (6, Strain::N) => { sh.range(18, 20); sh.nt = true; }
                                    (7, Strain::N) => { sh.range(21, 37); sh.nt = true; }
                                    _ => sh.range(8, 37),
                                },
                                (2, Strain::N) => match (level, strain) {
                                    (3, Strain::N) => { sh.range(4, 10); sh.nt = true; }
                                    (4, Strain::N) => { sh.range(11, 12); sh.nt = true; }
                                    (_, Strain::N) => { sh.range(13, 37); sh.nt = true; }
                                    (_, x) => { sh.range(4, 37); sh.at_least(x.idx(), 6); }
                                },
                                (pl, _) if pl >= 2 => sh.range(15, 37),
                                (_, o) => {
                                    if strain == o {
                                        match level {
                                            2 => sh.range(6, 9),
                                            3 => sh.range(10, 12),
                                            _ => sh.range(13, 37),
                                        }
                                        sh.at_least(o.idx(), if o.major() { 3 } else { 5 });
                                    } else if natural_nt {
                                        sh.nt = true;
                                        match level {
                                            1 => sh.range(6, 10),
                                            2 => sh.range(11, 12),
                                            _ => sh.range(13, 15),
                                        }
                                    } else if level == 1 {
                                        sh.range(6, 37);
                                        sh.at_least(strain.idx(), 4);
                                    } else {
                                        sh.range(10, 37);
                                        sh.at_least(strain.idx(), if strain.major() { 5 } else { 4 });
                                    }
                                }
                            }
                        } else if let Some((_, _, ps)) = pa_first {
                            // Advancing partner's overcall.
                            if strain == ps {
                                sh.range(8, 37);
                                if let Some(x) = s { sh.at_least(x, 3); }
                            } else if let Some(x) = s {
                                sh.range(8, 37);
                                sh.at_least(x, 5);
                            } else {
                                sh.range(9, 37);
                                sh.nt = true;
                            }
                        } else if partner_doubled(prior, dealer, seat) {
                            sh.range(0, if jump { 37 } else { 11 });
                            if jump { sh.range(9, 37); }
                            if let Some(x) = s { sh.at_least(x, 4); }
                        } else {
                            // An overcall.
                            match (level, s) {
                                (1, None) => { sh.range(15, 18); sh.nt = true; }
                                (_, None) => sh.range(15, 37),
                                (1, Some(x)) => { sh.range(8, 16); sh.at_least(x, 5); }
                                (2, Some(x)) if !jump => { sh.range(11, 16); sh.at_least(x, 5); }
                                (_, Some(x)) => { sh.range(5, 12); sh.at_least(x, 6); }
                            }
                        }
                    }
                    Some(_) => {
                        // A later bid.
                        let opened_myself = matches!((opening, mine.first()), (Some((oi, ..)), Some((mi, ..))) if oi == *mi);
                        if let Some(x) = s {
                            let before = mine.iter().any(|(_, _, y)| *y == strain);
                            let partners = bids_in(prior, dealer, partner).iter().any(|(_, _, y)| *y == strain);
                            if before {
                                let had = sh.len[x];
                                sh.at_least(x, (had + 1).min(7));
                            } else if partners {
                                sh.at_least(x, if major(x) { 3 } else { 4 });
                            } else {
                                sh.at_least(x, 4);
                            }
                        } else {
                            sh.nt = true;
                        }
                        let partner_bids = bids_in(prior, dealer, partner);
                        let raised_partner = s.is_some() && partner_bids.iter().any(|(_, _, y)| *y == strain);
                        if jump {
                            sh.range(if opened_myself { 16 } else { 11 }, 37);
                        } else if opened_myself && natural_nt && level == 1 {
                            sh.range(12, 14);
                        } else if opened_myself && level == 2 && mine.len() == 1 && (raised_partner || mine[0].2 == strain) {
                            // A minimum rebid: own suit again, or a simple raise.
                            sh.range(12, 15);
                        }
                    }
                }
            }
        }
    }
    sh
}

/// Whether the partner of `seat` has made a takeout double (their only
/// action so far, before our side bid).
fn partner_doubled(prior: &[Call], dealer: usize, seat: usize) -> bool {
    let partner = (seat + 2) % 4;
    let mut doubled = false;
    for (i, c) in prior.iter().enumerate() {
        let who = caller(dealer, i);
        if who % 2 == seat % 2 && matches!(c, Call::Bid { .. }) {
            return false;
        }
        if who == partner && *c == Call::Double {
            doubled = true;
        }
    }
    doubled
}

struct Cx<'a> {
    calls: &'a [Call],
    dealer: usize,
    seat: usize,
    h: Hand,
    pa: Shown,
    opp: [Shown; 2],
}

impl Cx<'_> {
    fn partner(&self) -> usize {
        (self.seat + 2) % 4
    }
    fn legal(&self, c: Call) -> bool {
        legal_call(self.calls, self.dealer, c)
    }
    fn cheapest(&self, s: Strain) -> u8 {
        cheapest(self.calls, s)
    }
    /// Suits the opponents have bid.
    fn opp_suits(&self) -> Vec<usize> {
        self.calls
            .iter()
            .enumerate()
            .filter(|(i, _)| caller(self.dealer, *i) % 2 != self.seat % 2)
            .filter_map(|(_, c)| match c { Call::Bid { strain, .. } => strain.trump(), _ => None })
            .collect()
    }
    /// The cheapest bid in `s`, if it is no higher than `max_level`.
    fn cheap(&self, s: Strain, max_level: u8) -> Option<Call> {
        let l = self.cheapest(s);
        (l <= max_level).then(|| bid(l, s))
    }
}

/// The bot's call for `seat`. Always legal.
pub fn choose(state: &crate::State, seat: usize) -> Call {
    let calls = &state.auction;
    let dealer = state.dealer;
    let cx = Cx {
        calls,
        dealer,
        seat,
        h: Hand::new(&state.hands[seat]),
        pa: infer(calls, dealer, (seat + 2) % 4),
        opp: [infer(calls, dealer, (seat + 1) % 4), infer(calls, dealer, (seat + 3) % 4)],
    };
    let call = decide(&cx);
    if cx.legal(call) {
        return call;
    }
    // A bid the opponents have crowded out: one level higher with extra
    // values, else the general rule.
    if let Call::Bid { level, strain } = call {
        let l = cx.cheapest(strain);
        if l == level + 1 && cx.h.pts() >= 12 && l <= 4 && cx.legal(bid(l, strain)) {
            return bid(l, strain);
        }
    }
    let c = place(&cx);
    if cx.legal(c) { c } else { Call::Pass }
}

fn decide(cx: &Cx) -> Call {
    let Some((oi, ol, os)) = first_bid(cx.calls) else { return open(cx) };
    let opener = caller(cx.dealer, oi);
    let mine = bids_in(cx.calls, cx.dealer, cx.seat);
    let theirs = bids_in(cx.calls, cx.dealer, cx.partner());
    let i_doubled = cx.calls.iter().enumerate().any(|(i, c)| caller(cx.dealer, i) == cx.seat && *c == Call::Double);
    let no_interference = |from: usize| {
        cx.calls[from..].iter().enumerate().all(|(j, c)| caller(cx.dealer, from + j) % 2 == cx.seat % 2 || *c == Call::Pass)
    };

    if opener == cx.seat {
        if mine.len() == 1 && theirs.len() == 1 && no_interference(oi) {
            let resp = theirs[0];
            return match (ol, os) {
                (1, Strain::N) => nt_opener_rebid(cx, resp.1, resp.2, 15),
                (2, Strain::N) => nt_opener_rebid(cx, resp.1, resp.2, 20),
                (1, o) => opener_rebid(cx, o.idx(), resp.1, resp.2),
                _ => place(cx),
            };
        }
        if (ol, os) == (1, Strain::N) && mine.len() == 2 && theirs.len() == 2 && no_interference(oi)
            && (theirs[0].1, theirs[0].2) == (2, Strain::C)
        {
            return stayman_finish(cx, mine[1].2, theirs[1].1, theirs[1].2);
        }
        return place(cx);
    }

    if opener == cx.partner() {
        if mine.is_empty() && !i_doubled {
            return match (ol, os) {
                (1, Strain::N) if no_interference(oi) => nt_respond(cx),
                (2, Strain::N) if no_interference(oi) => nt2_respond(cx),
                (1, Strain::N) | (2, Strain::N) => place(cx),
                (l, o) if l >= 2 => preempt_respond(cx, l, o.idx()),
                (_, o) => respond(cx, o.idx()),
            };
        }
        if (ol, os) == (1, Strain::N) && mine.len() == 1 && theirs.len() == 2 && no_interference(oi)
            && (mine[0].1, mine[0].2) == (2, Strain::C)
        {
            return stayman_continue(cx, theirs[1].2);
        }
        return place(cx);
    }

    // The opponents opened.
    if mine.is_empty() && !i_doubled {
        if theirs.is_empty() && partner_doubled(cx.calls, cx.dealer, cx.seat) {
            // Advance the takeout double, unless the next opponent bid.
            if cx.calls.last() == Some(&Call::Pass) {
                return advance_double(cx);
            }
            return place(cx);
        }
        if let Some(&(_, pl, ps)) = theirs.first() {
            if ps == Strain::N && pl == 1 {
                return nt_respond(cx);
            }
            return advance_overcall(cx, ps);
        }
        return compete(cx);
    }
    place(cx)
}

// ---------------------------------------------------------------- opening

fn open(cx: &Cx) -> Call {
    let h = &cx.h;
    if h.balanced && (15..=17).contains(&h.hcp) {
        return bid(1, Strain::N);
    }
    if h.balanced && (20..=21).contains(&h.hcp) {
        return bid(2, Strain::N);
    }
    if h.pts() >= 13 && h.hcp >= 11 {
        return bid(1, st(opening_suit(h)));
    }
    // Weak twos and preempts, not in fourth seat.
    let fourth = cx.calls.len() == 3;
    if !fourth && (5..=10).contains(&h.hcp) {
        for s in [S, H, D] {
            if h.len[s] == 6 && h.quality(s) >= 2 {
                return bid(2, st(s));
            }
        }
        for s in [S, H, D, C] {
            if h.len[s] >= 7 && h.quality(s) >= 2 {
                return bid(3, st(s));
            }
        }
    }
    Call::Pass
}

fn opening_suit(h: &Hand) -> usize {
    if h.len[S] >= 5 && h.len[S] >= h.len[H] {
        S
    } else if h.len[H] >= 5 {
        H
    } else if h.len[D] > h.len[C] {
        D
    } else if h.len[C] > h.len[D] {
        C
    } else if h.len[D] >= 4 {
        D
    } else {
        C
    }
}

// --------------------------------------------------------------- response

fn respond(cx: &Cx, o: usize) -> Call {
    let h = &cx.h;
    let fit = if major(o) { h.len[o] >= 3 } else { h.len[o] >= 5 };
    if fit {
        let p = h.hcp + h.short_pts(o);
        if major(o) || p < 13 {
            return match p {
                0..=5 => Call::Pass,
                6..=9 => bid(2, st(o)),
                10..=12 => bid(3, st(o)),
                _ => bid(4, st(o)),
            };
        }
    }
    let p = h.hcp;
    if p < 6 {
        return Call::Pass;
    }
    // A new suit at the one level: four cards, up the line, longest first.
    let ones: Vec<usize> = (o + 1..4).filter(|s| h.len[*s] >= 4).collect();
    if !ones.is_empty() {
        let best = ones.iter().copied().max_by_key(|s| (h.len[*s], if h.len[*s] >= 5 { *s } else { 4 - *s })).unwrap();
        // With 6+ diamonds over 1♣ and a weak four-card major, still show the major.
        return bid(1, st(best));
    }
    if p >= 10 {
        let twos: Vec<usize> = (0..o).filter(|s| h.len[*s] >= if major(*s) { 5 } else { 4 }).collect();
        if let Some(s) = h.longest(&twos) {
            return bid(2, st(s));
        }
    }
    match p {
        6..=10 => bid(1, Strain::N),
        11..=12 => bid(2, Strain::N),
        _ => bid(3, Strain::N),
    }
}

fn opener_rebid(cx: &Cx, o: usize, rl: u8, rs: Strain) -> Call {
    let h = &cx.h;
    let pts = h.pts();
    if rs.idx() == o {
        // Partner raised.
        let p = h.hcp + h.short_pts(o).max(h.length_pts());
        let game = if major(o) { bid(4, st(o)) } else { bid(3, Strain::N) };
        return match rl {
            2 => match p {
                0..=15 => Call::Pass,
                16..=18 => bid(3, st(o)),
                _ => game,
            },
            3 => if p >= 14 { game } else { Call::Pass },
            _ => Call::Pass,
        };
    }
    if rs == Strain::N {
        return match rl {
            1 => {
                if h.balanced {
                    match h.hcp {
                        0..=15 => Call::Pass,
                        16..=17 => bid(2, Strain::N),
                        _ => bid(3, Strain::N),
                    }
                } else if h.len[o] >= 6 {
                    if pts >= 17 { bid(3, st(o)) } else { bid(2, st(o)) }
                } else if let Some(s) = h.longest(&(0..o).filter(|s| h.len[*s] >= 4).collect::<Vec<_>>()) {
                    bid(2, st(s))
                } else if pts >= 18 {
                    bid(3, Strain::N)
                } else {
                    Call::Pass
                }
            }
            2 => {
                if major(o) && h.len[o] >= 6 && pts >= 14 {
                    bid(4, st(o))
                } else if pts >= 14 {
                    bid(3, Strain::N)
                } else if h.len[o] >= 6 {
                    bid(3, st(o))
                } else {
                    Call::Pass
                }
            }
            _ => {
                if major(o) && h.len[o] >= 6 { bid(4, st(o)) } else { Call::Pass }
            }
        };
    }
    let r = rs.idx();
    if rl == 1 {
        // Support for partner's new suit.
        if h.len[r] >= 4 {
            let p = h.hcp + h.short_pts(r);
            return match p {
                0..=15 => bid(2, rs),
                16..=18 => bid(3, rs),
                _ => if major(r) { bid(4, rs) } else { bid(3, Strain::N) },
            };
        }
        // Another four-card suit at the one level.
        if let Some(s) = (r + 1..4).find(|s| *s != o && h.len[*s] >= 4) {
            return bid(1, st(s));
        }
        if h.balanced {
            return match h.hcp {
                18..=19 => bid(2, Strain::N),
                20.. => bid(3, Strain::N),
                _ => bid(1, Strain::N),
            };
        }
        if h.len[o] >= 6 {
            return if pts >= 17 { bid(3, st(o)) } else { bid(2, st(o)) };
        }
        let lower: Vec<usize> = (0..o).filter(|s| *s != r && h.len[*s] >= 4).collect();
        if let Some(s) = h.longest(&lower) {
            return bid(2, st(s));
        }
        let reverse: Vec<usize> = (o + 1..4).filter(|s| *s != r && h.len[*s] >= 4).collect();
        if let (Some(s), true) = (h.longest(&reverse), pts >= 17) {
            return bid(2, st(s));
        }
        return if h.len[o] >= 5 { bid(2, st(o)) } else { bid(1, Strain::N) };
    }
    // Partner's new suit at the two level (10+).
    let support = if major(r) { 3 } else { 4 };
    if h.len[r] >= support {
        return if major(r) && pts >= 15 { bid(4, rs) } else { bid(3, rs) };
    }
    if h.len[o] >= 6 {
        return if cx.cheapest(st(o)) == 2 { bid(2, st(o)) } else { bid(3, st(o)) };
    }
    if h.balanced {
        return if h.hcp >= 15 { bid(3, Strain::N) } else { bid(2, Strain::N) };
    }
    let others: Vec<usize> = (0..4).filter(|s| *s != o && *s != r && h.len[*s] >= 4).collect();
    if let Some(s) = h.longest(&others) {
        let l = cx.cheapest(st(s));
        if l <= 3 {
            return bid(l, st(s));
        }
    }
    bid(cx.cheapest(st(o)), st(o))
}

// -------------------------------------------------------------- notrump

fn nt_respond(cx: &Cx) -> Call {
    let h = &cx.h;
    let p = h.hcp;
    let long_major = [S, H].into_iter().find(|s| h.len[*s] >= 6);
    let five_major = [S, H].into_iter().find(|s| h.len[*s] == 5);
    if let (Some(m), true) = (long_major, (10..=15).contains(&p)) {
        return bid(4, st(m));
    }
    if let (Some(m), true) = (five_major, (10..=15).contains(&p)) {
        return bid(3, st(m));
    }
    if (h.len[H] == 4 || h.len[S] == 4) && (8..=15).contains(&p) {
        return bid(2, Strain::C);
    }
    if p <= 7 {
        if let Some(s) = [S, H, D].into_iter().filter(|s| h.len[*s] >= 5).max_by_key(|s| h.len[*s]) {
            return bid(2, st(s));
        }
        return Call::Pass;
    }
    match p {
        8..=9 => bid(2, Strain::N),
        10..=15 => bid(3, Strain::N),
        16..=17 => bid(4, Strain::N),
        18..=20 => bid(6, Strain::N),
        _ => bid(7, Strain::N),
    }
}

fn nt2_respond(cx: &Cx) -> Call {
    let h = &cx.h;
    let p = h.hcp;
    if p < 4 {
        return Call::Pass;
    }
    if let Some(m) = [S, H].into_iter().find(|s| h.len[*s] >= 6) {
        if p <= 10 {
            return bid(4, st(m));
        }
    }
    match p {
        4..=10 => bid(3, Strain::N),
        11..=12 => bid(4, Strain::N),
        _ => bid(6, Strain::N),
    }
}

/// Opener of 1NT (base 15) or 2NT (base 20) after partner's first response.
fn nt_opener_rebid(cx: &Cx, rl: u8, rs: Strain, base: u8) -> Call {
    let h = &cx.h;
    let top = h.hcp > base;
    match (rl, rs) {
        (2, Strain::C) if base == 15 => {
            if h.len[H] >= 4 { bid(2, Strain::H) } else if h.len[S] >= 4 { bid(2, Strain::S) } else { bid(2, Strain::D) }
        }
        (2, Strain::N) => if top { bid(3, Strain::N) } else { Call::Pass },
        (3, Strain::H) | (3, Strain::S) => {
            if h.len[rs.idx()] >= 3 { bid(4, rs) } else { bid(3, Strain::N) }
        }
        (4, Strain::N) => if h.hcp >= base + 2 || (base == 20 && h.hcp >= 21) { bid(6, Strain::N) } else { Call::Pass },
        _ => Call::Pass,
    }
}

/// Responder after 1NT – 2♣ – (2♦/2♥/2♠).
fn stayman_continue(cx: &Cx, answer: Strain) -> Call {
    let h = &cx.h;
    let p = h.hcp;
    if answer.major() && h.len[answer.idx()] >= 4 {
        return if p <= 9 { bid(3, answer) } else { bid(4, answer) };
    }
    if let Some(m) = [S, H].into_iter().find(|s| h.len[*s] >= 5) {
        if p >= 10 {
            return bid(3, st(m));
        }
    }
    if p <= 9 { bid(2, Strain::N) } else { bid(3, Strain::N) }
}

/// Opener after 1NT – 2♣ – 2x – (responder's second bid).
fn stayman_finish(cx: &Cx, my_answer: Strain, rl: u8, rs: Strain) -> Call {
    let h = &cx.h;
    let top = h.hcp >= 16;
    // Responder has the other major when they did not raise ours.
    let other = if my_answer == Strain::H && h.len[S] >= 4 { Some(Strain::S) } else { None };
    match (rl, rs) {
        (3, x) if x == my_answer => if top { bid(4, x) } else { Call::Pass },
        (3, x) if x.major() => if h.len[x.idx()] >= 3 { bid(4, x) } else { bid(3, Strain::N) },
        (2, Strain::N) => match (other, top) {
            (Some(s), true) => bid(4, s),
            (Some(s), false) => bid(3, s),
            (None, true) => bid(3, Strain::N),
            _ => Call::Pass,
        },
        (3, Strain::N) => match other {
            Some(s) => bid(4, s),
            None => Call::Pass,
        },
        _ => Call::Pass,
    }
}

fn preempt_respond(cx: &Cx, l: u8, o: usize) -> Call {
    let h = &cx.h;
    if major(o) && h.len[o] >= 2 && h.hcp + h.short_pts(o) >= 16 && l < 4 {
        return bid(4, st(o));
    }
    if h.balanced && h.hcp >= 17 && l <= 2 && (0..4).filter(|s| *s != o).all(|s| h.stopper(s)) {
        return bid(3, Strain::N);
    }
    Call::Pass
}

// ------------------------------------------------------------ competition

fn compete(cx: &Cx) -> Call {
    let h = &cx.h;
    let (_, l, t) = last_bid(cx.calls).unwrap();
    let opp = cx.opp_suits();
    if l == 1 && t != Strain::N && h.balanced && (15..=18).contains(&h.hcp) && opp.iter().all(|s| h.stopper(*s)) {
        return bid(1, Strain::N);
    }
    let mine: Vec<usize> = (0..4).filter(|s| !opp.contains(s) && h.len[*s] >= 5 && h.quality(*s) >= 2).collect();
    if let Some(s) = h.longest(&mine) {
        let lv = cx.cheapest(st(s));
        if (lv == 1 && (8..=16).contains(&h.hcp)) || (lv == 2 && (11..=16).contains(&h.hcp)) {
            return bid(lv, st(s));
        }
    }
    if l <= 2 && t != Strain::N && h.hcp >= 12 {
        let shape = opp.iter().all(|s| h.len[*s] <= 2) && (0..4).filter(|s| !opp.contains(s)).all(|s| h.len[s] >= 3);
        if shape || h.hcp >= 17 {
            return Call::Double;
        }
    }
    penalty(cx).unwrap_or(Call::Pass)
}

fn advance_double(cx: &Cx) -> Call {
    let h = &cx.h;
    let opp = cx.opp_suits();
    let free: Vec<usize> = (0..4).filter(|s| !opp.contains(s)).collect();
    let best = free.iter().copied().max_by_key(|s| (h.len[*s], major(*s) as u8, *s)).unwrap_or(C);
    let lv = cx.cheapest(st(best));
    if major(best) && h.len[best] >= 4 && h.pts() >= 12 && lv <= 4 {
        return bid(4, st(best));
    }
    if (6..=10).contains(&h.hcp) && h.len[best] <= 4 && lv >= 2 && opp.iter().all(|s| h.stopper(*s)) && cx.cheapest(Strain::N) == 1 {
        return bid(1, Strain::N);
    }
    if h.pts() >= 9 && lv + 1 <= 3 {
        return bid(lv + 1, st(best));
    }
    bid(lv, st(best))
}

fn advance_overcall(cx: &Cx, ps: Strain) -> Call {
    let h = &cx.h;
    if let Some(p) = ps.trump() {
        if h.len[p] >= 3 {
            let pts = h.hcp + h.short_pts(p);
            let lv = cx.cheapest(ps);
            return match pts {
                0..=7 => Call::Pass,
                8..=10 => cx.cheap(ps, 3).unwrap_or(Call::Pass),
                11..=12 => cx.cheap(ps, 2).map(|_| bid(lv + 1, ps)).or_else(|| cx.cheap(ps, 3)).unwrap_or(Call::Pass),
                _ => if major(p) { bid(4, ps) } else { cx.cheap(Strain::N, 3).unwrap_or(Call::Pass) },
            };
        }
    }
    let opp = cx.opp_suits();
    if h.hcp >= 10 {
        let mine: Vec<usize> = (0..4).filter(|s| !opp.contains(s) && Some(*s) != ps.trump() && h.len[*s] >= 5).collect();
        if let Some(s) = h.longest(&mine) {
            if let Some(c) = cx.cheap(st(s), 2) {
                return c;
            }
        }
        if opp.iter().all(|s| h.stopper(*s)) {
            if h.hcp >= 13 && cx.legal(bid(3, Strain::N)) {
                return bid(3, Strain::N);
            }
            if let Some(c) = cx.cheap(Strain::N, 2) {
                return c;
            }
        }
    }
    penalty(cx).unwrap_or(Call::Pass)
}

/// A penalty double of the opponents' contract, when it looks right.
fn penalty(cx: &Cx) -> Option<Call> {
    let (bi, l, t) = last_bid(cx.calls)?;
    if caller(cx.dealer, bi) % 2 == cx.seat % 2 || !cx.legal(Call::Double) || l < 3 {
        return None;
    }
    let opp_min = cx.opp[0].min + cx.opp[1].min;
    let partner_hcp = if cx.pa.bid { cx.pa.est() as f32 } else { (40u8.saturating_sub(cx.h.hcp + opp_min)) as f32 * 0.5 };
    let tricks = cx.h.defence(t.trump()) + partner_hcp / 5.0;
    let need = (8 - l as i32) as f32 + 1.5;
    (tricks >= need).then_some(Call::Double)
}

// --------------------------------------------------------- the general rule

/// Our side's best strain, given partner's shown lengths.
fn best_strain(cx: &Cx) -> (Strain, bool) {
    let h = &cx.h;
    let pa = &cx.pa;
    let total = |s: usize| h.len[s] + pa.len[s];
    let fit_major = [S, H].into_iter().filter(|s| total(*s) >= 8).max_by_key(|s| total(*s));
    if let Some(m) = fit_major {
        return (st(m), true);
    }
    if pa.nt || (h.balanced && pa.bid) {
        return (Strain::N, false);
    }
    let fit_minor = [D, C].into_iter().filter(|s| total(*s) >= 8).max_by_key(|s| total(*s));
    if let Some(m) = fit_minor {
        return (st(m), true);
    }
    if let Some(s) = (0..4).filter(|s| h.len[*s] >= 6).max_by_key(|s| h.len[*s]) {
        return (st(s), false);
    }
    (Strain::N, false)
}

fn place(cx: &Cx) -> Call {
    let Some((bi, lvl, cur)) = last_bid(cx.calls) else { return Call::Pass };
    let h = &cx.h;
    let ours = caller(cx.dealer, bi) % 2 == cx.seat % 2;
    let (mut strain, fit) = best_strain(cx);
    let mine = if fit {
        h.hcp + h.short_pts(strain.idx()).max(h.length_pts())
    } else {
        h.hcp + h.length_pts()
    };
    let known = cx.pa.bid || cx.pa.min > 0;
    let total = mine + if known { cx.pa.est() } else { 0 };
    // Slams only on points partner has promised.
    let sure = mine + if known { cx.pa.min } else { 0 };
    // A minor fit without the values for five: try 3NT.
    if strain.trump().map_or(false, |s| !major(s)) && (25..29).contains(&total) {
        strain = Strain::N;
    }
    let game = match strain {
        Strain::N => 3,
        Strain::H | Strain::S => 4,
        _ => 5,
    };
    let need = if game == 5 { 29 } else { 25 };
    let target = if sure >= 37 {
        7
    } else if sure >= 33 {
        6
    } else if total >= need {
        game
    } else {
        0
    };
    let above = |l: u8, s: Strain| bid_rank(l, s) > bid_rank(lvl, cur);
    if ours {
        if target > 0 {
            // Bid the target unless we are already at that level or higher.
            if lvl < target && above(target, strain) {
                return bid(target, strain);
            }
            return Call::Pass;
        }
        // Part score: stay unless our suit is a misfit and ours is better.
        let fine = match cur.trump() {
            Some(s) => h.len[s] + cx.pa.len[s] >= 7 || h.len[s] >= 3,
            None => h.balanced || h.len.iter().all(|l| *l < 6),
        };
        if !fine && strain != cur {
            if let Some(c) = cx.cheap(strain, 2) {
                return c;
            }
        }
        return Call::Pass;
    }
    // The opponents hold the contract.
    if target > 0 && above(target, strain) && (cx.pa.bid || target == game) && total >= need {
        return bid(target, strain);
    }
    if total >= 23 && lvl >= 3 && cx.pa.bid {
        if cx.legal(Call::Double) {
            return Call::Double;
        }
    }
    if let Some(s) = strain.trump() {
        let tl = h.len[s] + cx.pa.len[s];
        if fit && total >= 18 {
            let l = cx.cheapest(strain);
            if l as i32 <= tl as i32 - 6 && l <= 3 {
                return bid(l, strain);
            }
        }
    }
    penalty(cx).unwrap_or(Call::Pass)
}
