//! The draughts bot: iterative-deepening alpha-beta search up to six plies,
//! extended through capture sequences (captures are compulsory, so a
//! position is only judged once nobody has to take). The evaluation counts
//! material (kings worth several men), advancement of men, the centre and a
//! guarded back row. A node budget keeps every call fast; small random
//! bonuses at the root make games vary. It only ever plays moves from
//! [`Pos::legal`], so mandatory and majority captures are always respected.

use crate::engine::{is_black, is_king, Mv, Pos, Variant, EMPTY};
use couchlink_core::Rng;

const WIN: i32 = 100_000;
const INF: i32 = 1_000_000;
/// Roughly how many positions one call may look at.
const BUDGET: u32 = if cfg!(debug_assertions) { 4_000 } else { 15_000 };
pub const MAX_DEPTH: i32 = 6;
/// How far a capture sequence may extend the search.
const MAX_PLY: i32 = 24;
/// Random bonus at the root.
const NOISE: i32 = 6;

fn king_value(v: Variant) -> i32 {
    match v {
        Variant::International => 300,
        Variant::English => 160,
    }
}

/// Static evaluation from the side to move's point of view.
pub fn eval(p: &Pos) -> i32 {
    let n = p.n() as i32;
    let kv = king_value(p.variant);
    let mut score = 0;
    let (mut mat_w, mut mat_b, mut pieces) = (0, 0, 0);
    for (s, &x) in p.cells().iter().enumerate() {
        if x == EMPTY {
            continue;
        }
        pieces += 1;
        let black = is_black(x);
        let (r, c) = (s as i32 / n, s as i32 % n);
        // Rows advanced from this piece's own back row.
        let adv = if black { r } else { n - 1 - r };
        let centre = (n - 1) - (2 * c - (n - 1)).abs(); // 0 at the edge, n-1-ish in the middle
        let v = if is_king(x) {
            kv + centre * 2
        } else {
            let mut v = 100 + adv * 4 + centre;
            if adv == 0 {
                v += 6; // guards the back row
            }
            if adv >= n - 3 {
                v += 10 * (adv - (n - 4)); // close to crowning
            }
            v
        };
        if black {
            mat_b += if is_king(x) { kv } else { 100 };
            score -= v;
        } else {
            mat_w += if is_king(x) { kv } else { 100 };
            score += v;
        }
    }
    // When ahead, trading down makes the extra piece count for more.
    let diff = mat_w - mat_b;
    if diff != 0 {
        score += diff.signum() * (2 * n * 2 - pieces).max(0) * 3;
    }
    if p.black { -score } else { score }
}

fn order_key(m: &Mv) -> i32 {
    m.caps().len() as i32 * 100 + if m.promote { 50 } else { 0 }
}

struct Search {
    nodes: u32,
    stop: bool,
}

impl Search {
    fn negamax(&mut self, p: &Pos, depth: i32, mut alpha: i32, beta: i32, ply: i32) -> i32 {
        self.nodes += 1;
        if self.nodes > BUDGET {
            self.stop = true;
        }
        if self.stop {
            return eval(p);
        }
        // A quiet position at the horizon: judge it. Capture sequences carry
        // on, so the score never stops in the middle of an exchange.
        if depth <= 0 && (ply >= MAX_PLY || !p.any_capture()) {
            return eval(p);
        }
        let mut moves = p.legal();
        if moves.is_empty() {
            return -WIN + ply; // no move left: lost
        }
        if moves.len() > 1 {
            moves.sort_by_key(|m| -order_key(m));
        }
        let next = if depth > 0 { depth - 1 } else { 0 };
        let mut best = -INF;
        for m in &moves {
            let score = -self.negamax(&p.make(m), next, -beta, -alpha, ply + 1);
            best = best.max(score);
            alpha = alpha.max(score);
            if alpha >= beta || self.stop {
                break;
            }
        }
        best
    }
}

/// The bot's move in `pos`. `keys` are the repetition keys since the last
/// capture or man move, so the bot can steer away from repeating when ahead.
pub fn choose(pos: &Pos, keys: &[String], rng: &mut Rng) -> Option<Mv> {
    let mut moves = pos.legal();
    if moves.len() <= 1 {
        return moves.pop();
    }
    rng.shuffle(&mut moves);
    moves.sort_by_key(|m| -order_key(m));
    // (move, random bonus, how often the position after it occurred before)
    let mut root: Vec<(Mv, i32, usize)> = moves
        .into_iter()
        .map(|m| {
            let k = pos.make(&m).key();
            let seen = keys.iter().filter(|x| **x == k).count();
            (m, rng.below(NOISE as usize + 1) as i32, seen)
        })
        .collect();
    let mut search = Search { nodes: 0, stop: false };
    let mut best_move = root[0].0;
    for depth in 1..=MAX_DEPTH {
        let mut best = -INF;
        let mut pick: Option<Mv> = None;
        for (m, noise, repeats) in &root {
            let score = if *repeats >= 2 {
                0 // the third time is a draw
            } else {
                let a = (best - noise).max(-INF + 1);
                let s = -search.negamax(&pos.make(m), depth - 1, -INF, -a, 1);
                // Repeating a position when ahead wastes the advantage.
                if *repeats == 1 && s > 0 { s - 30 } else { s }
            };
            if search.stop && depth > 1 {
                break;
            }
            if pick.is_none() || score + noise > best {
                best = score + noise;
                pick = Some(*m);
            }
        }
        if search.stop && depth > 1 {
            break; // keep the last fully searched depth
        }
        if let Some(m) = pick {
            best_move = m;
        }
        if let Some(i) = root.iter().position(|x| x.0 == best_move) {
            let x = root.remove(i);
            root.insert(0, x);
        }
        if best.abs() > WIN - 100 {
            break;
        }
    }
    Some(best_move)
}
