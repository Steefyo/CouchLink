//! Klondike mechanics on a small copyable position, the solver that
//! proves a deal winnable, the "is there anything left to do" search and
//! the bot's move choice.
//!
//! Cards are numbers 0..52: suit = c / 13 (clubs, diamonds, hearts,
//! spades), rank = c % 13 + 1 (ace = 1, king = 13). Places: tableau
//! columns 0..7, the waste 7, foundations 8..12 (one per suit, in suit
//! order) and the stock 12.

use std::collections::HashSet;

use couchlink_core::Rng;
use serde::{Deserialize, Serialize};

pub const COLS: usize = 7;
pub const WASTE: u8 = 7;
pub const FOUND: u8 = 8;
pub const STOCK: u8 = 12;
/// Longest possible column: six face-down cards under a king-to-ace run.
const COL_MAX: usize = 19;
const STOCK_MAX: usize = 24;

pub fn suit(c: u8) -> u8 {
    c / 13
}
pub fn rank(c: u8) -> u8 {
    c % 13 + 1
}
pub fn red(c: u8) -> bool {
    matches!(suit(c), 1 | 2)
}
pub fn card(s: u8, r: u8) -> u8 {
    s * 13 + r - 1
}
/// "AS", "TD", "QH": rank then suit letter.
pub fn code(c: u8) -> String {
    let r = b"A23456789TJQK"[(rank(c) - 1) as usize] as char;
    let s = b"CDHS"[suit(c) as usize] as char;
    format!("{r}{s}")
}
pub fn parse_code(s: &str) -> Option<u8> {
    let b = s.as_bytes();
    if b.len() != 2 {
        return None;
    }
    let r = b"A23456789TJQK".iter().position(|&x| x == b[0])? as u8 + 1;
    let su = b"CDHS".iter().position(|&x| x == b[1])? as u8;
    Some(card(su, r))
}

/// Draw count and how often the waste may be turned over (< 0: always).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Rules {
    pub draw: u8,
    pub redeals: i8,
}

impl Rules {
    pub fn may_recycle(&self, passes: u8) -> bool {
        self.redeals < 0 || (passes as i8) < self.redeals
    }
}

/// One player move. A draw (or turning the waste over) is STOCK → WASTE.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Mv {
    pub from: u8,
    pub n: u8,
    pub to: u8,
}

pub const DRAW: Mv = Mv { from: STOCK, n: 0, to: WASTE };

impl Mv {
    pub fn new(from: u8, n: u8, to: u8) -> Self {
        Mv { from, n, to }
    }
}

/// An applied move, for undo: from, n, to, flags (bit 0: it turned a
/// face-down card up; bit 1: made automatically; bits 2..: cards drawn,
/// 0 meaning the waste was turned over).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Rec(pub u8, pub u8, pub u8, pub u8);

impl Rec {
    pub fn mv(&self) -> Mv {
        Mv { from: self.0, n: self.1, to: self.2 }
    }
    pub fn flipped(&self) -> bool {
        self.3 & 1 != 0
    }
    pub fn auto(&self) -> bool {
        self.3 & 2 != 0
    }
    pub fn drew(&self) -> u8 {
        self.3 >> 2
    }
    pub fn with_auto(mut self) -> Self {
        self.3 |= 2;
        self
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Pos {
    pub col: [[u8; COL_MAX]; COLS],
    pub len: [u8; COLS],
    /// Face-down cards at the bottom of each column.
    pub down: [u8; COLS],
    /// Top of the stock is stock[slen - 1].
    pub stock: [u8; STOCK_MAX],
    pub slen: u8,
    /// Top of the waste is waste[wlen - 1].
    pub waste: [u8; STOCK_MAX],
    pub wlen: u8,
    /// Cards on each suit's foundation (its top card is rank found[s]).
    pub found: [u8; 4],
    /// Times the waste was turned over.
    pub passes: u8,
}

/// Positions compare by their cards in play (not leftovers past the ends).
impl PartialEq for Pos {
    fn eq(&self, o: &Self) -> bool {
        (0..COLS).all(|c| self.column(c) == o.column(c))
            && self.down == o.down
            && self.stock_cards() == o.stock_cards()
            && self.waste_cards() == o.waste_cards()
            && self.found == o.found
            && self.passes == o.passes
    }
}
impl Eq for Pos {}

impl Pos {
    pub fn empty() -> Self {
        Pos {
            col: [[0; COL_MAX]; COLS],
            len: [0; COLS],
            down: [0; COLS],
            stock: [0; STOCK_MAX],
            slen: 0,
            waste: [0; STOCK_MAX],
            wlen: 0,
            found: [0; 4],
            passes: 0,
        }
    }

    /// The standard deal from a shuffled deck: column i gets i + 1 cards,
    /// the top one face up; the other 24 form the stock.
    pub fn deal(seed: u64) -> Self {
        let mut deck: Vec<u8> = (0..52).collect();
        Rng::new(seed).shuffle(&mut deck);
        let mut p = Pos::empty();
        let mut k = 0;
        for row in 0..COLS {
            for c in row..COLS {
                p.col[c][row] = deck[k];
                k += 1;
            }
        }
        for c in 0..COLS {
            p.len[c] = c as u8 + 1;
            p.down[c] = c as u8;
        }
        for (i, &x) in deck[k..].iter().enumerate() {
            p.stock[i] = x;
        }
        p.slen = (52 - k) as u8;
        p
    }

    pub fn column(&self, c: usize) -> &[u8] {
        &self.col[c][..self.len[c] as usize]
    }
    pub fn face_up(&self, c: usize) -> &[u8] {
        &self.col[c][self.down[c] as usize..self.len[c] as usize]
    }
    pub fn stock_cards(&self) -> &[u8] {
        &self.stock[..self.slen as usize]
    }
    pub fn waste_cards(&self) -> &[u8] {
        &self.waste[..self.wlen as usize]
    }
    pub fn top(&self, c: usize) -> Option<u8> {
        self.column(c).last().copied()
    }
    pub fn waste_top(&self) -> Option<u8> {
        self.waste_cards().last().copied()
    }
    pub fn up(&self, c: usize) -> u8 {
        self.len[c] - self.down[c]
    }
    pub fn found_total(&self) -> u8 {
        self.found.iter().sum()
    }
    pub fn down_total(&self) -> u8 {
        self.down.iter().sum()
    }
    pub fn won(&self) -> bool {
        self.found_total() == 52
    }
    /// Everything is face up and the stock and waste are empty: the rest
    /// can go home by itself.
    pub fn finishable(&self) -> bool {
        self.slen == 0 && self.wlen == 0 && self.down_total() == 0 && !self.won()
    }

    pub fn can_draw(&self, r: Rules) -> bool {
        self.slen > 0 || (self.wlen > 0 && r.may_recycle(self.passes))
    }

    /// The first (lowest) card a move picks up.
    pub fn moving_card(&self, m: Mv) -> Option<u8> {
        match m.from {
            0..=6 => {
                let c = m.from as usize;
                if m.n == 0 || m.n > self.up(c) {
                    return None;
                }
                Some(self.col[c][(self.len[c] - m.n) as usize])
            }
            WASTE if m.n == 1 => self.waste_top(),
            8..=11 if m.n == 1 => {
                let s = m.from - FOUND;
                let r = self.found[s as usize];
                (r > 0).then(|| card(s, r))
            }
            _ => None,
        }
    }

    /// Whether `c` may be placed on `to` (a column or a foundation).
    pub fn fits(&self, c: u8, to: u8) -> bool {
        match to {
            0..=6 => match self.top(to as usize) {
                None => rank(c) == 13,
                Some(t) => rank(t) == rank(c) + 1 && red(t) != red(c),
            },
            8..=11 => suit(c) == to - FOUND && rank(c) == self.found[suit(c) as usize] + 1,
            _ => false,
        }
    }

    pub fn legal(&self, r: Rules, m: Mv) -> bool {
        if m.from == STOCK {
            return m.to == WASTE && m.n == 0 && self.can_draw(r);
        }
        if m.from == m.to {
            return false;
        }
        let Some(c) = self.moving_card(m) else { return false };
        match m.to {
            0..=6 => {
                // Off a foundation only back onto the tableau.
                self.fits(c, m.to)
            }
            8..=11 => m.n == 1 && m.from < FOUND && self.fits(c, m.to),
            _ => false,
        }
    }

    /// Applies a legal move; None (and no change) when it is not legal.
    pub fn apply(&mut self, r: Rules, m: Mv) -> Option<Rec> {
        if !self.legal(r, m) {
            return None;
        }
        if m.from == STOCK {
            if self.slen > 0 {
                let k = r.draw.min(self.slen);
                for _ in 0..k {
                    self.slen -= 1;
                    self.waste[self.wlen as usize] = self.stock[self.slen as usize];
                    self.wlen += 1;
                }
                return Some(Rec(STOCK, 0, WASTE, k << 2));
            }
            while self.wlen > 0 {
                self.wlen -= 1;
                self.stock[self.slen as usize] = self.waste[self.wlen as usize];
                self.slen += 1;
            }
            self.passes += 1;
            return Some(Rec(STOCK, 0, WASTE, 0));
        }
        let n = m.n as usize;
        let mut buf = [0u8; 13];
        let mut flip = false;
        match m.from {
            0..=6 => {
                let c = m.from as usize;
                let l = self.len[c] as usize;
                buf[..n].copy_from_slice(&self.col[c][l - n..l]);
                self.len[c] -= m.n;
                if self.len[c] > 0 && self.down[c] == self.len[c] {
                    self.down[c] -= 1;
                    flip = true;
                }
            }
            WASTE => {
                self.wlen -= 1;
                buf[0] = self.waste[self.wlen as usize];
            }
            _ => {
                let s = (m.from - FOUND) as usize;
                buf[0] = card(s as u8, self.found[s]);
                self.found[s] -= 1;
            }
        }
        self.put(m.to, &buf[..n]);
        Some(Rec(m.from, m.n, m.to, flip as u8))
    }

    fn put(&mut self, to: u8, cards: &[u8]) {
        match to {
            0..=6 => {
                let c = to as usize;
                for &x in cards {
                    self.col[c][self.len[c] as usize] = x;
                    self.len[c] += 1;
                }
            }
            WASTE => {
                for &x in cards {
                    self.waste[self.wlen as usize] = x;
                    self.wlen += 1;
                }
            }
            _ => self.found[(to - FOUND) as usize] += cards.len() as u8,
        }
    }

    /// Takes back an applied move.
    pub fn undo(&mut self, rec: Rec) {
        let m = rec.mv();
        if m.from == STOCK {
            if rec.drew() > 0 {
                for _ in 0..rec.drew() {
                    self.wlen -= 1;
                    self.stock[self.slen as usize] = self.waste[self.wlen as usize];
                    self.slen += 1;
                }
            } else {
                while self.slen > 0 {
                    self.slen -= 1;
                    self.waste[self.wlen as usize] = self.stock[self.slen as usize];
                    self.wlen += 1;
                }
                self.passes -= 1;
            }
            return;
        }
        let n = m.n as usize;
        let mut buf = [0u8; 13];
        match m.to {
            0..=6 => {
                let c = m.to as usize;
                let l = self.len[c] as usize;
                buf[..n].copy_from_slice(&self.col[c][l - n..l]);
                self.len[c] -= m.n;
            }
            _ => {
                let s = (m.to - FOUND) as usize;
                buf[0] = card(s as u8, self.found[s]);
                self.found[s] -= 1;
            }
        }
        if rec.flipped() {
            self.down[m.from as usize] += 1;
        }
        self.put(m.from, &buf[..n]);
    }

    /// A card that can go home and is never needed on the tableau again
    /// (aces, twos, and cards whose lower opposite-colour cards are home).
    pub fn safe_auto(&self) -> Option<Mv> {
        let safe = |c: u8| {
            let r = rank(c);
            if r != self.found[suit(c) as usize] + 1 {
                return false;
            }
            let (a, b) = if red(c) { (0, 3) } else { (1, 2) };
            r <= 2 || (self.found[a] + 1 >= r && self.found[b] + 1 >= r)
        };
        for c in 0..COLS {
            if let Some(t) = self.top(c) {
                if safe(t) {
                    return Some(Mv::new(c as u8, 1, FOUND + suit(t)));
                }
            }
        }
        if let Some(t) = self.waste_top() {
            if safe(t) {
                return Some(Mv::new(WASTE, 1, FOUND + suit(t)));
            }
        }
        None
    }

    /// Any tableau top that can go home (used to finish a game off).
    pub fn any_home(&self) -> Option<Mv> {
        (0..COLS).find_map(|c| {
            let t = self.top(c)?;
            self.fits(t, FOUND + suit(t)).then(|| Mv::new(c as u8, 1, FOUND + suit(t)))
        })
    }

    /// Every legal move, the draw first.
    pub fn moves(&self, r: Rules) -> Vec<Mv> {
        let mut out = Vec::new();
        if self.can_draw(r) {
            out.push(DRAW);
        }
        if let Some(w) = self.waste_top() {
            if self.fits(w, FOUND + suit(w)) {
                out.push(Mv::new(WASTE, 1, FOUND + suit(w)));
            }
            for d in 0..COLS as u8 {
                if self.fits(w, d) {
                    out.push(Mv::new(WASTE, 1, d));
                }
            }
        }
        for c in 0..COLS {
            let up = self.up(c);
            for n in 1..=up {
                let x = self.col[c][(self.len[c] - n) as usize];
                if n == 1 && self.fits(x, FOUND + suit(x)) {
                    out.push(Mv::new(c as u8, 1, FOUND + suit(x)));
                }
                for d in 0..COLS as u8 {
                    if d as usize != c && self.fits(x, d) {
                        out.push(Mv::new(c as u8, n, d));
                    }
                }
            }
        }
        for s in 0..4u8 {
            if self.found[s as usize] > 0 {
                let x = card(s, self.found[s as usize]);
                for d in 0..COLS as u8 {
                    if self.fits(x, d) {
                        out.push(Mv::new(FOUND + s, 1, d));
                    }
                }
            }
        }
        out
    }

    /// A hash of the position with columns in sorted order (so swapping
    /// two columns is the same position).
    fn key(&self, r: Rules) -> u64 {
        fn mix(h: u64, x: u64) -> u64 {
            (h ^ x).wrapping_mul(0x0100_0000_01b3).rotate_left(5)
        }
        let mut cols = [0u64; COLS];
        for (c, h) in cols.iter_mut().enumerate() {
            let mut x = 0xcbf2_9ce4_8422_2325u64 ^ self.down[c] as u64;
            for &k in self.column(c) {
                x = mix(x, k as u64 + 1);
            }
            *h = x;
        }
        cols.sort_unstable();
        let mut h = 0x9E37_79B9_7F4A_7C15u64;
        for x in cols {
            h = mix(h, x);
        }
        for &k in self.stock_cards() {
            h = mix(h, k as u64 + 7);
        }
        h = mix(h, 0xfeed);
        for &k in self.waste_cards() {
            h = mix(h, k as u64 + 11);
        }
        for f in self.found {
            h = mix(h, f as u64);
        }
        if r.redeals >= 0 {
            h = mix(h, self.passes as u64 + 99);
        }
        h
    }

    /// Plays safe cards home: what the game does after each move when
    /// automatic moves are on, and what the solver always does.
    pub fn run_autos(&mut self, r: Rules, mut on: impl FnMut(Rec)) {
        while let Some(m) = self.safe_auto() {
            match self.apply(r, m) {
                Some(rec) => on(rec.with_auto()),
                None => break,
            }
        }
    }
}

// ----------------------------------------------------------------- solver

/// One step of a solution: the move and whether the game makes it by itself
/// (a safe card going home).
pub type Step = (Mv, bool);

/// Searches for a win, playing safe cards home automatically. Returns the
/// winning line (up to the point where everything is face up and the rest
/// goes home by itself) and the number of positions visited. It only tries
/// moves that help (so it can miss rare wins), within `budget` positions.
pub fn solve(start: &Pos, r: Rules, budget: usize) -> (Option<Vec<Step>>, usize) {
    struct Frame {
        pos: Pos,
        moves: Vec<Mv>,
        i: usize,
        mark: usize,
    }
    let mut seen: HashSet<u64> = HashSet::new();
    let mut path: Vec<Step> = Vec::new();
    let mut nodes = 0usize;

    // Enters a position: plays its autos and either finds it solved,
    // already seen (None), or opens a frame.
    enum Enter {
        Solved,
        Seen,
        Open(Frame),
    }
    let mut enter = |mut p: Pos, mark: usize, path: &mut Vec<Step>, nodes: &mut usize| -> Enter {
        p.run_autos(r, |rec| path.push((rec.mv(), true)));
        if p.won() || p.finishable() {
            return Enter::Solved;
        }
        if !seen.insert(p.key(r)) {
            path.truncate(mark);
            return Enter::Seen;
        }
        *nodes += 1;
        Enter::Open(Frame { moves: candidates(&p, r), pos: p, i: 0, mark })
    };

    let mut stack = match enter(*start, 0, &mut path, &mut nodes) {
        Enter::Solved => return (Some(path), nodes),
        Enter::Seen => return (None, nodes),
        Enter::Open(f) => vec![f],
    };
    while let Some(top) = stack.last_mut() {
        if nodes > budget {
            return (None, nodes);
        }
        if top.i >= top.moves.len() {
            path.truncate(top.mark);
            stack.pop();
            continue;
        }
        let m = top.moves[top.i];
        top.i += 1;
        let mut q = top.pos;
        if q.apply(r, m).is_none() {
            continue;
        }
        let mark = path.len();
        path.push((m, false));
        match enter(q, mark, &mut path, &mut nodes) {
            Enter::Solved => return (Some(path), nodes),
            Enter::Seen => path.truncate(mark),
            Enter::Open(f) => stack.push(f),
        }
    }
    (None, nodes)
}

/// The moves worth trying from a position, most promising first.
fn candidates(p: &Pos, r: Rules) -> Vec<Mv> {
    let mut out = Vec::with_capacity(24);
    // Anything home.
    for c in 0..COLS {
        if let Some(t) = p.top(c) {
            if p.fits(t, FOUND + suit(t)) {
                out.push(Mv::new(c as u8, 1, FOUND + suit(t)));
            }
        }
    }
    if let Some(w) = p.waste_top() {
        if p.fits(w, FOUND + suit(w)) {
            out.push(Mv::new(WASTE, 1, FOUND + suit(w)));
        }
    }
    let first_empty = (0..COLS).find(|&c| p.len[c] == 0).map(|c| c as u8);
    let targets = |x: u8, skip: usize| -> Vec<u8> {
        let mut t: Vec<u8> = (0..COLS as u8).filter(|&d| d as usize != skip && p.len[d as usize] > 0 && p.fits(x, d)).collect();
        if rank(x) == 13 {
            if let Some(e) = first_empty {
                if e as usize != skip {
                    t.push(e);
                }
            }
        }
        t
    };
    // Whole runs that turn a face-down card up, deepest columns first.
    let mut flips: Vec<usize> = (0..COLS).filter(|&c| p.down[c] > 0).collect();
    flips.sort_by_key(|&c| std::cmp::Reverse(p.down[c]));
    for c in flips {
        let n = p.up(c);
        let x = p.col[c][(p.len[c] - n) as usize];
        for d in targets(x, c) {
            out.push(Mv::new(c as u8, n, d));
        }
    }
    // The waste card onto the tableau.
    if let Some(w) = p.waste_top() {
        for d in targets(w, usize::MAX) {
            out.push(Mv::new(WASTE, 1, d));
        }
    }
    // Part of a run, to free the card under it for its foundation.
    for c in 0..COLS {
        let up = p.up(c);
        for n in 1..up {
            let under = p.col[c][(p.len[c] - n - 1) as usize];
            if !p.fits(under, FOUND + suit(under)) {
                continue;
            }
            let x = p.col[c][(p.len[c] - n) as usize];
            for d in targets(x, c) {
                out.push(Mv::new(c as u8, n, d));
            }
        }
    }
    // Clear a column for a king that is waiting somewhere.
    let king_waiting = p.stock_cards().iter().chain(p.waste_cards()).any(|&k| rank(k) == 13)
        || (0..COLS).any(|c| p.column(c).iter().skip(1).any(|&k| rank(k) == 13));
    if king_waiting {
        for c in 0..COLS {
            if p.down[c] == 0 && p.len[c] > 0 {
                let x = p.col[c][0];
                if rank(x) != 13 {
                    for d in targets(x, c) {
                        if p.len[d as usize] > 0 {
                            out.push(Mv::new(c as u8, p.len[c], d));
                        }
                    }
                }
            }
        }
    }
    if p.can_draw(r) {
        out.push(DRAW);
    }
    out
}

/// Whether anything can still be gained: a card home or a face-down card
/// turned up, by any sequence of moves. Some(false) means the game is
/// stuck; None means the search ran out of budget (so: not proven stuck).
pub fn can_progress(start: &Pos, r: Rules, budget: usize) -> Option<bool> {
    let base_f = start.found_total();
    let base_d = start.down_total();
    let gain = |p: &Pos| p.found_total() > base_f || p.down_total() < base_d || p.finishable();
    let mut seen: HashSet<u64> = HashSet::new();
    seen.insert(start.key(r));
    let mut todo = vec![*start];
    while let Some(p) = todo.pop() {
        for m in p.moves(r) {
            let mut q = p;
            if q.apply(r, m).is_none() {
                continue;
            }
            if gain(&q) {
                return Some(true);
            }
            if seen.insert(q.key(r)) {
                if seen.len() > budget {
                    return None;
                }
                todo.push(q);
            }
        }
    }
    Some(false)
}

// -------------------------------------------------------------------- bot

/// The bot's move, using only what a player sees: face-up cards, the
/// waste's top card and the counts. None: nothing sensible left to do.
pub fn bot_move(p: &Pos, r: Rules) -> Option<Mv> {
    let home = |x: u8| FOUND + suit(x);
    // 1. A card home that turns a face-down card up, or a safe one.
    for c in 0..COLS {
        if let Some(t) = p.top(c) {
            if p.fits(t, home(t)) && p.up(c) == 1 && p.down[c] > 0 {
                return Some(Mv::new(c as u8, 1, home(t)));
            }
        }
    }
    if let Some(m) = p.safe_auto() {
        return Some(m);
    }
    // 2. Move a whole run to turn a face-down card up (deepest first). A
    //    king run goes to an empty column; otherwise onto a matching card.
    let mut flips: Vec<usize> = (0..COLS).filter(|&c| p.down[c] > 0).collect();
    flips.sort_by_key(|&c| std::cmp::Reverse(p.down[c]));
    for &c in &flips {
        let n = p.up(c);
        let x = p.col[c][(p.len[c] - n) as usize];
        if let Some(d) = best_target(p, x, c) {
            return Some(Mv::new(c as u8, n, d));
        }
    }
    // 3. Other cards home from the tableau.
    for c in 0..COLS {
        if let Some(t) = p.top(c) {
            if p.fits(t, home(t)) {
                return Some(Mv::new(c as u8, 1, home(t)));
            }
        }
    }
    // 4. Split a run so the card under it can go home.
    for c in 0..COLS {
        for n in 1..p.up(c) {
            let under = p.col[c][(p.len[c] - n - 1) as usize];
            if p.fits(under, home(under)) {
                let x = p.col[c][(p.len[c] - n) as usize];
                if let Some(d) = best_target(p, x, c) {
                    return Some(Mv::new(c as u8, n, d));
                }
            }
        }
    }
    // 5. Split a run so the card under it takes the waste card or a run
    //    that sits on face-down cards.
    for c in 0..COLS {
        for n in 1..p.up(c) {
            let under = p.col[c][(p.len[c] - n - 1) as usize];
            let x = p.col[c][(p.len[c] - n) as usize];
            let takes = |y: u8| rank(under) == rank(y) + 1 && red(under) != red(y);
            // Only for a card that has nowhere to go yet.
            let useful = p.waste_top().is_some_and(|w| takes(w) && best_target(p, w, usize::MAX).is_none())
                || flips.iter().any(|&f| {
                    let h = p.col[f][p.down[f] as usize];
                    f != c && takes(h) && best_target(p, h, f).is_none()
                });
            if !useful {
                continue;
            }
            if let Some(d) = best_target(p, x, c) {
                if p.len[d as usize] > 0 {
                    return Some(Mv::new(c as u8, n, d));
                }
            }
        }
    }
    // 6. The waste card: home, or onto the tableau.
    if let Some(w) = p.waste_top() {
        if p.fits(w, home(w)) {
            return Some(Mv::new(WASTE, 1, home(w)));
        }
        if let Some(d) = best_target(p, w, usize::MAX) {
            // Keep an empty column for a king that is stuck on face-down cards.
            let empty = p.len[d as usize] == 0;
            let king_waits = flips.iter().any(|&c| rank(p.col[c][p.down[c] as usize]) == 13);
            if !(empty && king_waits) {
                return Some(Mv::new(WASTE, 1, d));
            }
        }
    }
    // 7. Draw (or turn the waste over).
    if p.can_draw(r) {
        return Some(DRAW);
    }
    None
}

/// Where a card (with whatever lies on it) should go: onto a matching
/// card, or a king into an empty column.
fn best_target(p: &Pos, x: u8, skip: usize) -> Option<u8> {
    let mut empty = None;
    for d in 0..COLS {
        if d == skip || !p.fits(x, d as u8) {
            continue;
        }
        if p.len[d] > 0 {
            return Some(d as u8);
        }
        empty.get_or_insert(d as u8);
    }
    empty
}
