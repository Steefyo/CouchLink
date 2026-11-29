//! Bitboards and the bot's search.
//!
//! The board is two 64-bit masks in the classic layout: column `c` uses
//! bits `c*7 .. c*7+5` from the bottom up, and bit `c*7+6` is an always
//! empty sentinel so shifts never wrap into the next column. `cur` holds
//! the discs of the side to move, `mask` every disc.
//!
//! The bot is an iterative-deepening negamax with alpha-beta pruning,
//! centre-first move ordering (winning moves and moves that make threats
//! first, moves that hand the opponent a win last) and an evaluation built
//! on open threats, their row parity and central discs. A node budget keeps
//! each call fast.

use couchlink_core::Rng;

pub const W: usize = 7;
pub const H: usize = 6;

const BOTTOM: u64 = {
    let mut b = 0;
    let mut c = 0;
    while c < W {
        b |= 1 << (c * 7);
        c += 1;
    }
    b
};
/// Every playable cell (no sentinels).
pub const FULL: u64 = BOTTOM * ((1 << H) - 1);
/// Rows 1, 3 and 5 counted from the bottom.
const ODD_ROWS: u64 = BOTTOM * 0b010101;

const fn col_mask(c: usize) -> u64 {
    ((1 << H) - 1) << (c * 7)
}
const fn bottom_bit(c: usize) -> u64 {
    1 << (c * 7)
}
const fn top_bit(c: usize) -> u64 {
    1 << (H - 1 + c * 7)
}
/// The bit of column `c`, `h` rows up from the bottom.
pub const fn bit(c: usize, h: usize) -> u64 {
    1 << (c * 7 + h)
}

/// Columns from the centre out: the order moves are tried in.
pub const CENTRE_FIRST: [usize; W] = [3, 2, 4, 1, 5, 0, 6];

/// A move: drop a disc into a column, or pop your own disc out of the
/// bottom of one (Pop Out only).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mv {
    Drop(usize),
    Pop(usize),
}

/// What a move does for the player who makes it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Outcome {
    /// The mover has four in a row (also when a pop gives both players one).
    Win,
    /// Only the opponent has four in a row (a pop can do that).
    Loss,
    None,
}

pub fn popcount(x: u64) -> i32 {
    x.count_ones() as i32
}

/// Whether `p` holds four in a row anywhere.
pub fn has_four(p: u64) -> bool {
    for s in [1, 7, 6, 8] {
        let m = p & (p >> s);
        if m & (m >> (2 * s)) != 0 {
            return true;
        }
    }
    false
}

/// Empty cells that would complete four in a row for the discs `p`.
pub fn threats(p: u64, mask: u64) -> u64 {
    let mut r = (p << 1) & (p << 2) & (p << 3);
    for s in [7, 6, 8] {
        let q = (p << s) & (p << (2 * s));
        r |= q & (p << (3 * s));
        r |= q & (p >> s);
        let q = (p >> s) & (p >> (2 * s));
        r |= q & (p << s);
        r |= q & (p >> (3 * s));
    }
    r & (FULL ^ mask)
}

/// Shifts column `c` of `x` down by one, dropping its bottom cell.
fn sink(x: u64, c: usize) -> u64 {
    let cm = col_mask(c);
    (x & !cm) | (((x & cm) >> 1) & cm)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Pos {
    pub cur: u64,
    pub mask: u64,
    /// Pop Out: popping your own bottom disc is a move too.
    pub pop: bool,
}

impl Pos {
    /// The opponent's discs.
    pub fn other(&self) -> u64 {
        self.cur ^ self.mask
    }

    /// Cells a dropped disc would land on.
    pub fn playable(&self) -> u64 {
        (self.mask + BOTTOM) & FULL
    }

    pub fn can_drop(&self, c: usize) -> bool {
        self.mask & top_bit(c) == 0
    }

    pub fn can_pop(&self, c: usize) -> bool {
        self.pop && self.cur & bottom_bit(c) != 0
    }

    pub fn legal(&self) -> Vec<Mv> {
        let mut out = Vec::with_capacity(14);
        for &c in &CENTRE_FIRST {
            if self.can_drop(c) {
                out.push(Mv::Drop(c));
            }
        }
        if self.pop {
            for &c in &CENTRE_FIRST {
                if self.can_pop(c) {
                    out.push(Mv::Pop(c));
                }
            }
        }
        out
    }

    /// The position after `m`, seen from the next player.
    pub fn play(&self, m: Mv) -> Pos {
        match m {
            Mv::Drop(c) => {
                let mask = self.mask | (self.mask + bottom_bit(c));
                Pos { cur: self.cur ^ self.mask, mask, pop: self.pop }
            }
            Mv::Pop(c) => {
                let me = sink(self.cur, c);
                let them = sink(self.other(), c);
                Pos { cur: them, mask: me | them, pop: self.pop }
            }
        }
    }

    /// The position after `m` and what it means for the mover.
    pub fn outcome(&self, m: Mv) -> (Pos, Outcome) {
        let next = self.play(m);
        let o = if has_four(next.other()) {
            Outcome::Win
        } else if has_four(next.cur) {
            Outcome::Loss
        } else {
            Outcome::None
        };
        (next, o)
    }

    /// Whether the side to move can win right now.
    pub fn can_win_now(&self) -> bool {
        if threats(self.cur, self.mask) & self.playable() != 0 {
            return true;
        }
        self.pop && (0..W).any(|c| self.can_pop(c) && self.outcome(Mv::Pop(c)).1 == Outcome::Win)
    }

    /// A drop-only board with no room left is a draw.
    pub fn is_dead_full(&self) -> bool {
        !self.pop && self.mask == FULL
    }
}

// ------------------------------------------------------------------ search

pub const WIN: i32 = 10_000;
const INF: i32 = 1_000_000;

/// How strong a bot plays.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Level {
    Easy,
    Normal,
}

impl Level {
    pub fn name(self) -> &'static str {
        match self {
            Level::Easy => "easy",
            Level::Normal => "normal",
        }
    }
    fn depth(self, pop: bool) -> u32 {
        match (self, pop) {
            (Level::Easy, _) => 2,
            (Level::Normal, false) => 8,
            (Level::Normal, true) => 6,
        }
    }
    /// Random bonus at the root, in evaluation points.
    fn noise(self) -> i32 {
        match self {
            Level::Easy => 60,
            Level::Normal => 3,
        }
    }
}

/// Roughly how many positions one call may look at.
const BUDGET: u32 = if cfg!(debug_assertions) { 60_000 } else { 300_000 };

const COL_WEIGHT: [i32; W] = [0, 1, 2, 4, 2, 1, 0];

/// Static evaluation from the side to move's point of view.
pub fn eval(p: &Pos) -> i32 {
    let me = p.cur;
    let them = p.other();
    let mut s = 0;
    for (c, w) in COL_WEIGHT.iter().enumerate() {
        let cm = col_mask(c);
        s += w * (popcount(me & cm) - popcount(them & cm));
    }
    let tm = threats(me, p.mask);
    let tt = threats(them, p.mask);
    s += 12 * (popcount(tm) - popcount(tt));
    // Zugzwang parity: the player who moved first wants threats on odd rows,
    // the second player on even rows. With an even disc count the side to
    // move is the first player (exact in plain games, a guess in Pop Out).
    let first_to_move = popcount(p.mask) % 2 == 0;
    let (mine_good, theirs_good) = if first_to_move { (ODD_ROWS, FULL ^ ODD_ROWS) } else { (FULL ^ ODD_ROWS, ODD_ROWS) };
    s += 6 * (popcount(tm & mine_good) - popcount(tt & theirs_good));
    // Two threats stacked on top of each other cannot both be stopped.
    s += 20 * (popcount(tm & (tm >> 1)) - popcount(tt & (tt >> 1)));
    s
}

/// Higher is tried first.
fn order_key(p: &Pos, m: Mv) -> i32 {
    let (next, o) = p.outcome(m);
    match o {
        Outcome::Win => return INF,
        Outcome::Loss => return -INF,
        Outcome::None => {}
    }
    let (Mv::Drop(c) | Mv::Pop(c)) = m;
    let mover = next.other();
    let mut k = 4 * COL_WEIGHT[c] + 10 * popcount(threats(mover, next.mask));
    // Handing the opponent a winning drop is almost always bad.
    if threats(next.cur, next.mask) & next.playable() != 0 {
        k -= 1000;
    }
    if matches!(m, Mv::Pop(_)) {
        k -= 3;
    }
    k
}

fn ordered(p: &Pos) -> Vec<Mv> {
    let mut keyed: Vec<(i32, Mv)> = p.legal().into_iter().map(|m| (order_key(p, m), m)).collect();
    // A stable sort keeps the centre-first order between equal keys.
    keyed.sort_by_key(|&(k, _)| -k);
    keyed.into_iter().map(|(_, m)| m).collect()
}

struct Search {
    nodes: u32,
    stop: bool,
}

impl Search {
    fn negamax(&mut self, p: &Pos, depth: u32, mut alpha: i32, beta: i32, ply: i32) -> i32 {
        self.nodes += 1;
        if self.nodes > BUDGET {
            self.stop = true;
            return 0;
        }
        if p.can_win_now() {
            return WIN - ply - 1;
        }
        if depth == 0 {
            return eval(p);
        }
        let moves = ordered(p);
        if moves.is_empty() {
            return 0;
        }
        let mut best = -INF;
        for m in moves {
            let (next, o) = p.outcome(m);
            let score = match o {
                Outcome::Win => WIN - ply - 1,
                Outcome::Loss => -(WIN - ply - 1),
                Outcome::None if next.is_dead_full() => 0,
                Outcome::None => -self.negamax(&next, depth - 1, -beta, -alpha, ply + 1),
            };
            if self.stop {
                return 0;
            }
            best = best.max(score);
            alpha = alpha.max(best);
            if alpha >= beta {
                break;
            }
        }
        best
    }
}

/// Moves the bot considers: after them the opponent cannot win at once (so
/// a threat is always blocked when it can be). When every move loses, at
/// least the ones that do not lose on the spot.
pub fn candidates(p: &Pos) -> Vec<Mv> {
    let moves = p.legal();
    let safe: Vec<Mv> = moves
        .iter()
        .copied()
        .filter(|&m| {
            let (next, o) = p.outcome(m);
            o == Outcome::None && !next.can_win_now()
        })
        .collect();
    if !safe.is_empty() {
        return safe;
    }
    let ok: Vec<Mv> = moves.iter().copied().filter(|&m| p.outcome(m).1 != Outcome::Loss).collect();
    if ok.is_empty() { moves } else { ok }
}

/// The bot's move: an immediate win if there is one, otherwise the best of
/// the [`candidates`] by a search to the level's depth, with a little random
/// bonus per move (a lot for Easy) so games vary.
pub fn choose(p: &Pos, level: Level, rng: &mut Rng) -> Option<Mv> {
    let moves = p.legal();
    if let Some(&m) = moves.iter().find(|&&m| p.outcome(m).1 == Outcome::Win) {
        return Some(m);
    }
    let mut cands: Vec<Mv> = candidates(p);
    if cands.len() <= 1 {
        return cands.first().copied();
    }
    cands.sort_by_key(|&m| -order_key(p, m));
    // (move, random bonus)
    let mut root: Vec<(Mv, i32)> = cands.into_iter().map(|m| (m, rng.below(level.noise() as usize + 1) as i32)).collect();
    let mut search = Search { nodes: 0, stop: false };
    let mut best_move = root[0].0;
    for depth in 1..=level.depth(p.pop) {
        let mut best = -INF;
        let mut pick = None;
        for &(m, noise) in &root {
            let (next, o) = p.outcome(m);
            let raw = match o {
                Outcome::Win => WIN,
                Outcome::Loss => -WIN,
                Outcome::None if next.is_dead_full() => 0,
                Outcome::None => {
                    // We want raw + noise > best, so search with alpha = best - noise.
                    let a = (best - noise).max(-INF + 1);
                    -search.negamax(&next, depth - 1, -INF, -a, 1)
                }
            };
            if search.stop {
                break;
            }
            // Noise only breaks ties between moves that neither win nor lose.
            let score = if raw.abs() >= WIN - 100 { raw } else { raw + noise };
            if pick.is_none() || score > best {
                best = score;
                pick = Some(m);
            }
        }
        if search.stop && depth > 1 {
            break; // keep the last fully searched depth
        }
        if let Some(m) = pick {
            best_move = m;
        }
        // Search the best move first next time, for better cut-offs.
        if let Some(i) = root.iter().position(|x| x.0 == best_move) {
            let x = root.remove(i);
            root.insert(0, x);
        }
        if best.abs() >= WIN - 100 {
            break;
        }
    }
    Some(best_move)
}

/// How many positions a search from `p` looks at (for tests).
#[cfg(test)]
pub fn nodes_for(p: &Pos, level: Level) -> u32 {
    let mut rng = Rng::new(1);
    let _ = choose(p, level, &mut rng);
    let mut search = Search { nodes: 0, stop: false };
    for &m in &candidates(p) {
        let (next, _) = p.outcome(m);
        search.negamax(&next, level.depth(p.pop) - 1, -INF, INF, 1);
    }
    search.nodes
}
