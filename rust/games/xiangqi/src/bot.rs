//! The xiangqi bot: a small iterative-deepening alpha-beta search (up to
//! three plies plus a capture-only quiescence search) on material and a few
//! positional terms. A node budget keeps every call fast; small random
//! bonuses at the root make games vary, and it steers away from positions
//! it has already played so games make progress.

use super::{is_black, kind, Pos, ADVISOR, CANNON, CHARIOT, ELEPHANT, GENERAL, HORSE, SOLDIER};
use couchlink_core::Rng;

const MATE: i32 = 100_000;
const INF: i32 = 1_000_000;
/// Roughly how many positions one call may look at.
const BUDGET: u32 = if cfg!(debug_assertions) { 6_000 } else { 30_000 };
const MAX_DEPTH: u32 = 3;
/// Random bonus at the root, in centipawns.
const NOISE: i32 = 12;
/// Penalty per earlier visit of the position a move leads to.
const REPEAT: i32 = 40;

pub fn value(k: u8) -> i32 {
    match k {
        CHARIOT => 900,
        CANNON => 450,
        HORSE => 400,
        ADVISOR | ELEPHANT => 200,
        SOLDIER => 100,
        _ => 0,
    }
}

/// Static evaluation from the side to move's point of view.
fn eval(p: &Pos) -> i32 {
    let mut score = 0;
    for (s, &x) in p.b.iter().enumerate() {
        if x == 0 {
            continue;
        }
        let black = is_black(x);
        let (r, f) = ((s / 9) as i32, (s % 9) as i32);
        // Ranks counted from this piece's own side, 0..9.
        let rel = if black { 9 - r } else { r };
        let central = 4 - (f - 4).abs(); // 0 on the edge files, 4 in the middle
        let v = match kind(x) {
            SOLDIER => {
                if rel >= 5 {
                    // Across the river: worth double, more so near the palace.
                    let near = if (7..=8).contains(&rel) && (3..=5).contains(&f) { 40 } else { 0 };
                    200 + central * 8 + near - if rel == 9 { 60 } else { 0 }
                } else {
                    100 + if rel == 4 { 10 } else { 0 }
                }
            }
            HORSE => 400 + central * 6 + rel.min(6) * 6 - if rel == 0 { 15 } else { 0 },
            CANNON => 450 + if f == 4 { 20 } else { 0 } + central * 2,
            CHARIOT => 900 + rel.min(6) * 4 + central * 2,
            ADVISOR | ELEPHANT => 200,
            GENERAL => -rel * 10,
            _ => 0,
        };
        score += if black { -v } else { v };
    }
    if p.black { -score } else { score }
}

fn order_key(p: &Pos, (from, to): (u8, u8)) -> i32 {
    let victim = p.b[to as usize];
    if victim == 0 {
        0
    } else {
        10_000 + 10 * value(kind(victim)) - value(kind(p.b[from as usize])) / 10
    }
}

struct Search {
    nodes: u32,
    stop: bool,
}

impl Search {
    fn quiesce(&mut self, p: &mut Pos, mut alpha: i32, beta: i32, depth: u32) -> i32 {
        self.nodes += 1;
        let stand = eval(p);
        if self.nodes > BUDGET {
            self.stop = true;
            return stand;
        }
        if stand >= beta || depth == 0 {
            return stand;
        }
        alpha = alpha.max(stand);
        let me = p.black;
        let mut caps = Vec::with_capacity(16);
        p.pseudo(me, &mut caps);
        caps.retain(|&(_, to)| p.b[to as usize] != 0);
        caps.sort_by_key(|&m| -order_key(p, m));
        for m in caps {
            if kind(p.b[m.1 as usize]) == GENERAL {
                return MATE; // the last move was illegal; never reached from legal play
            }
            let cap = p.make(m);
            let legal = p.general_sq(me).is_some_and(|g| !p.attacked(g, !me));
            let score = if legal { Some(-self.quiesce(p, -beta, -alpha, depth - 1)) } else { None };
            p.unmake(m, cap);
            let Some(score) = score else { continue };
            if score >= beta {
                return score;
            }
            alpha = alpha.max(score);
        }
        alpha
    }

    fn negamax(&mut self, p: &mut Pos, depth: u32, mut alpha: i32, beta: i32, ply: i32) -> i32 {
        if depth == 0 {
            // Spot mates at the horizon: only positions in check are tested.
            if p.in_check() {
                self.nodes += 8; // generating every move costs about this much
                if p.legal().is_empty() {
                    return -MATE + ply;
                }
            }
            return self.quiesce(p, alpha, beta, 4);
        }
        self.nodes += 1;
        if self.nodes > BUDGET {
            self.stop = true;
        }
        let mut moves = p.legal();
        if moves.is_empty() {
            return -MATE + ply; // no legal move loses, in check or not
        }
        moves.sort_by_key(|&m| -order_key(p, m));
        let mut best = -INF;
        for m in moves {
            let cap = p.make(m);
            let score = -self.negamax(p, depth - 1, -beta, -alpha, ply + 1);
            p.unmake(m, cap);
            if self.stop {
                return best.max(score);
            }
            best = best.max(score);
            alpha = alpha.max(score);
            if alpha >= beta {
                break;
            }
        }
        best
    }
}

/// The bot's move in `pos`. `history` holds the boards played so far.
pub fn choose(pos: &Pos, history: &[[u8; 90]], rng: &mut Rng) -> Option<(u8, u8)> {
    let mut moves = pos.legal();
    if moves.is_empty() {
        return None;
    }
    rng.shuffle(&mut moves);
    moves.sort_by_key(|&m| -order_key(pos, m));
    let mut p = pos.clone();
    // (move, random bonus, how often the board after it was seen before)
    let mut root: Vec<((u8, u8), i32, i32)> = moves
        .into_iter()
        .map(|m| {
            let cap = p.make(m);
            let seen = history.iter().filter(|b| **b == p.b).count() as i32;
            p.unmake(m, cap);
            (m, rng.below(NOISE as usize + 1) as i32, seen)
        })
        .collect();
    let mut search = Search { nodes: 0, stop: false };
    let mut best_move = root[0].0;
    for depth in 1..=MAX_DEPTH {
        let mut best = -INF;
        let mut pick = None;
        for &(m, noise, seen) in &root {
            let bonus = noise - REPEAT * seen;
            let a = (best - bonus).max(-INF + 1);
            let cap = p.make(m);
            let score = -search.negamax(&mut p, depth - 1, -INF, -a, 1);
            p.unmake(m, cap);
            if search.stop && depth > 1 {
                break;
            }
            if pick.is_none() || score + bonus > best {
                best = score + bonus;
                pick = Some(m);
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
        if best.abs() > MATE - 1000 {
            break;
        }
    }
    Some(best_move)
}
