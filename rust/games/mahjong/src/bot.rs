//! The bot: shanten-based play with an eye on the faan minimum.
//!
//! A hand's value is the lowest "shanten + faan shortfall" over a few plans:
//! a free hand (short by however many faan it can't yet show: dragon and
//! wind pungs, flowers, concealed and self-draw), one suit (mixed: 3 faan),
//! all pungs (3), seven pairs (4) and thirteen orphans. The bot discards the
//! tile that keeps that value lowest, then the one that leaves most unseen
//! tiles to improve it, then the safest one when an opponent shows two or
//! more exposed sets (tiles they discarded, honours already seen). It claims
//! a set only when that lowers the value (an honour pung that scores also
//! when it keeps it level), always declares a win it may make, and adds or
//! declares kongs that cost nothing. It only looks at its own hand and what
//! is on the table.

use crate::tiles::*;
use crate::*;

#[derive(Clone)]
struct Ctx {
    melds: Vec<(MeldKind, Tile)>,
    flowers_faan: i32,
    seat_wind: u8,
    prevailing: u8,
    min: i32,
}

impl Ctx {
    fn of(s: &State, seat: usize) -> Ctx {
        let x = &s.seats[seat];
        let wind = s.wind_of(seat);
        let own = x.flowers.iter().filter(|&&f| bonus_num(f) == wind + 1).count() as i32;
        Ctx {
            melds: x.melds.iter().map(|m| (m.kind, m.tile)).collect(),
            flowers_faan: own + i32::from(x.flowers.is_empty()),
            seat_wind: wind,
            prevailing: s.prevailing,
            min: s.opts.min_faan as i32,
        }
    }

    fn with(&self, kind: MeldKind, tile: Tile) -> Ctx {
        let mut c = self.clone();
        c.melds.push((kind, tile));
        c
    }

    fn k(&self) -> usize {
        4 - self.melds.len()
    }

    fn concealed(&self) -> bool {
        self.melds.iter().all(|m| m.0 == MeldKind::ConcealedKong)
    }

    /// Faan a pung of this tile scores for this seat.
    fn honour_value(&self, t: Tile) -> i32 {
        if is_dragon(t) {
            1
        } else if is_wind(t) {
            i32::from(t == EAST + self.seat_wind) + i32::from(t == EAST + self.prevailing)
        } else {
            0
        }
    }

    /// How far a free hand is from the minimum faan.
    fn shortfall(&self, c: &Counts) -> i32 {
        if self.min == 0 {
            return 0;
        }
        let mut sure = self.flowers_faan;
        let mut maybe = 0;
        for &(kind, t) in &self.melds {
            if kind != MeldKind::Chow {
                sure += self.honour_value(t);
            }
        }
        if self.concealed() {
            sure += 1;
            maybe += 1; // self-drawn
        }
        for t in 27..34u8 {
            let v = self.honour_value(t);
            match c[t as usize] {
                3 | 4 => sure += v,
                2 => maybe += v,
                _ => {}
            }
        }
        let missing = self.min - sure;
        if missing <= 0 {
            0
        } else if missing <= maybe {
            missing
        } else {
            missing + 2
        }
    }

    fn value(&self, c: &Counts) -> i32 {
        let k = self.k();
        let mut best = shanten_regular(c, k) + self.shortfall(c);
        let fixed = |faan: i32| (self.min - faan).max(0);
        for s in 0..3u8 {
            if self.melds.iter().all(|&(_, t)| !is_suit(t) || suit(t) == s) {
                best = best.min(shanten_one_suit(c, k, s as usize) + fixed(3));
            }
        }
        if self.melds.iter().all(|m| m.0 != MeldKind::Chow) {
            best = best.min(shanten_pungs(c, k) + fixed(3));
        }
        if k == 4 && self.melds.is_empty() {
            best = best.min(shanten_seven_pairs(c) + fixed(4));
            best = best.min(shanten_orphans(c));
        }
        best
    }
}

pub fn act(s: &mut State, seat: usize) -> Option<Action> {
    match s.phase {
        Phase::Setup => (seat == 0).then_some(Action::Start),
        Phase::Roll => (seat == s.dealer).then_some(Action::Roll),
        Phase::Done => (!s.ready[seat]).then_some(Action::Next),
        Phase::Over => None,
        Phase::Play => match s.step {
            Step::Discard if s.turn == seat => Some(own_turn(s, seat)),
            Step::Claim | Step::Rob => answer(s, seat),
            _ => None,
        },
    }
}

fn own_turn(s: &State, seat: usize) -> Action {
    if s.can_self_draw(seat).is_some() {
        return Action::Mahjong;
    }
    let ctx = Ctx::of(s, seat);
    let c = counts(&s.seats[seat].hand);
    let (tile, v) = choose_discard(s, seat, &c, &ctx);
    for t in s.kong_options(seat) {
        let after = if c[t as usize] == 4 {
            let mut c2 = c;
            c2[t as usize] = 0;
            ctx.with(MeldKind::ConcealedKong, t).value(&c2)
        } else {
            let mut c2 = c;
            c2[t as usize] -= 1;
            ctx.value(&c2)
        };
        if after <= v {
            return Action::Kong { tile: t };
        }
    }
    Action::Discard { tile }
}

/// The best discard from `c` (3k+2 tiles) and the value it leaves.
fn choose_discard(s: &State, seat: usize, c: &Counts, ctx: &Ctx) -> (Tile, i32) {
    let unseen = unseen(s, seat);
    let mut vals = vec![];
    for t in 0..KINDS {
        if c[t] > 0 {
            let mut c2 = *c;
            c2[t] -= 1;
            vals.push((t as Tile, ctx.value(&c2)));
        }
    }
    let best_v = vals.iter().map(|x| x.1).min().unwrap_or(0);
    let threats: Vec<(usize, i32)> = (0..SEATS)
        .filter(|&o| o != seat)
        .map(|o| (o, match s.seats[o].melds.len() { 0 | 1 => 0, 2 => 1, _ => 2 }))
        .filter(|x| x.1 > 0)
        .collect();
    let heavy = threats.iter().any(|x| x.1 >= 2);
    let slack = i32::from(heavy && best_v >= 2);
    let weight = if best_v >= 1 { 25 } else { 6 };
    let mut best: Option<(i32, Tile, i32)> = None;
    for &(t, v) in &vals {
        if v > best_v + slack {
            continue;
        }
        let mut c2 = *c;
        c2[t as usize] -= 1;
        let mut uke = 0;
        for x in 0..KINDS {
            if unseen[x] == 0 || c2[x] >= 4 {
                continue;
            }
            c2[x] += 1;
            if ctx.value(&c2) < v {
                uke += unseen[x] as i32;
            }
            c2[x] -= 1;
        }
        let mut danger = 0;
        for &(o, level) in &threats {
            let theirs = s.seats[o].discards.iter().any(|d| d.tile == t);
            let seen = 4 - unseen[t as usize] as i32 - c[t as usize] as i32;
            let d = if theirs {
                0
            } else if is_honour(t) {
                if seen >= 2 { 1 } else { 2 }
            } else if is_terminal(t) {
                3
            } else {
                4
            };
            danger += level * d;
        }
        let keep = if is_honour(t) {
            if ctx.honour_value(t) > 0 { 3 } else { -2 }
        } else if is_terminal(t) {
            -1
        } else {
            0
        };
        let score = v * 1000 - uke * 4 + danger * weight + keep;
        if best.map_or(true, |b| score < b.0) {
            best = Some((score, t, v));
        }
    }
    let (_, t, v) = best.expect("a tile to discard");
    (t, v)
}

/// The value after claiming into `ctx2` and discarding the best tile.
fn after_claim(s: &State, seat: usize, c2: &Counts, ctx2: &Ctx) -> i32 {
    let mut best = i32::MAX;
    for t in 0..KINDS {
        if c2[t] > 0 {
            let mut c3 = *c2;
            c3[t] -= 1;
            best = best.min(ctx2.value(&c3));
        }
    }
    let _ = (s, seat);
    best
}

fn answer(s: &State, seat: usize) -> Option<Action> {
    let w = s.window.as_ref()?;
    if w.resp[seat].is_some() {
        return None;
    }
    let o = w.opts[seat].as_ref()?;
    let id = Some(w.id);
    if o.win.is_some() {
        return Some(Action::Claim { call: Call::Win, low: None, id });
    }
    let pass = Some(Action::Pass { id });
    if w.rob {
        return pass;
    }
    let t = w.tile;
    let ctx = Ctx::of(s, seat);
    let c = counts(&s.seats[seat].hand);
    let v0 = ctx.value(&c);
    let scores = ctx.honour_value(t) > 0;
    let mut best: Option<(i32, Call, Tile)> = None;
    let mut offer = |v: i32, call: Call, low: Tile| {
        if best.map_or(true, |b| v < b.0) {
            best = Some((v, call, low));
        }
    };
    if o.pung {
        let mut c2 = c;
        c2[t as usize] -= 2;
        offer(after_claim(s, seat, &c2, &ctx.with(MeldKind::Pung, t)), Call::Pung, 0);
    }
    if o.kong {
        let mut c2 = c;
        c2[t as usize] -= 3;
        offer(ctx.with(MeldKind::Kong, t).value(&c2), Call::Kong, 0);
    }
    for &low in &o.chows {
        let mut c2 = c;
        for d in 0..3 {
            if low + d != t {
                c2[(low + d) as usize] -= 1;
            }
        }
        offer(after_claim(s, seat, &c2, &ctx.with(MeldKind::Chow, low)), Call::Chow, low);
    }
    match best {
        Some((v, call, low)) if v < v0 || (v == v0 && scores && call != Call::Chow) => {
            Some(Action::Claim { call, low: (call == Call::Chow).then_some(low), id })
        }
        _ => pass,
    }
}
