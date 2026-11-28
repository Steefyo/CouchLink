//! The chess bot: a small iterative-deepening alpha-beta search (up to three
//! plies plus a capture-only quiescence search) on material and a few
//! positional terms. A node budget keeps every call fast; small random
//! bonuses at the root make games vary.

use crate::engine::{is_black, kind, Mv, Pos, BISHOP, KING, KNIGHT, PAWN, QUEEN, ROOK};
use couchlink_core::Rng;

const MATE: i32 = 100_000;
const INF: i32 = 1_000_000;
/// Roughly how many positions one call may look at.
const BUDGET: u32 = if cfg!(debug_assertions) { 6_000 } else { 20_000 };
const MAX_DEPTH: u32 = 3;
/// Random bonus at the root, in centipawns.
const NOISE: i32 = 12;

pub fn value(k: u8) -> i32 {
    match k {
        PAWN => 100,
        KNIGHT => 320,
        BISHOP => 330,
        ROOK => 500,
        QUEEN => 900,
        _ => 0,
    }
}

/// Static evaluation from the side to move's point of view.
fn eval(p: &Pos) -> i32 {
    let mut score = 0;
    let mut heavy = 0;
    for &x in &p.b {
        if x != 0 && kind(x) != PAWN && kind(x) != KING {
            heavy += value(kind(x));
        }
    }
    let endgame = heavy <= 2 * 1300;
    for (s, &x) in p.b.iter().enumerate() {
        if x == 0 {
            continue;
        }
        let black = is_black(x);
        let (r, f) = ((s >> 3) as i32, (s & 7) as i32);
        // Ranks counted from this piece's own side.
        let rel = if black { 7 - r } else { r };
        let centre = 6 - ((2 * f - 7).abs() + (2 * r - 7).abs()) / 2; // 0 at corners, 6 in the middle
        let v = match kind(x) {
            PAWN => {
                let central = if (2..=5).contains(&f) { 4 } else { 0 };
                100 + rel * if endgame { 12 } else { 5 } + if rel >= 3 { central * 3 } else { 0 }
            }
            KNIGHT => 320 + centre * 6 - if rel == 0 { 10 } else { 0 },
            BISHOP => 330 + centre * 3 - if rel == 0 { 10 } else { 0 },
            ROOK => 500 + if rel == 6 { 15 } else { 0 },
            QUEEN => 900 + centre * 2,
            KING => {
                if endgame {
                    centre * 6
                } else {
                    // Stay home, preferably castled on a wing.
                    (if rel == 0 { 20 } else { -15 * rel }) + if f <= 2 || f >= 6 { 15 } else { 0 }
                }
            }
            _ => 0,
        };
        score += if black { -v } else { v };
    }
    if p.black { -score } else { score }
}

/// Move ordering: captures first, most valuable victim by least valuable
/// attacker, then promotions.
fn order_key(p: &Pos, m: Mv) -> i32 {
    let victim = kind(p.captured(m));
    let mut k = 0;
    if victim != 0 {
        k += 10 * value(victim) - value(kind(p.b[m.from as usize])) / 10 + 10_000;
    }
    if m.promo != 0 {
        k += value(m.promo) + 5_000;
    }
    k
}

struct Search {
    nodes: u32,
    stop: bool,
}

impl Search {
    fn quiesce(&mut self, p: &Pos, mut alpha: i32, beta: i32, depth: u32) -> i32 {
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
        let mut caps: Vec<Mv> = p.pseudo_moves().into_iter().filter(|&m| p.captured(m) != 0 || m.promo == QUEEN).collect();
        caps.sort_by_key(|&m| -order_key(p, m));
        let me = p.black;
        for m in caps {
            if kind(p.captured(m)) == KING {
                return MATE; // the last move was illegal; never reached from legal play
            }
            let n = p.make(m);
            if n.king_square(me).is_some_and(|k| n.attacked(k, !me)) {
                continue;
            }
            let score = -self.quiesce(&n, -beta, -alpha, depth - 1);
            if score >= beta {
                return score;
            }
            alpha = alpha.max(score);
        }
        alpha
    }

    fn negamax(&mut self, p: &Pos, depth: u32, mut alpha: i32, beta: i32, ply: i32) -> i32 {
        if depth == 0 {
            // Spot mates at the horizon: only positions in check can be mate.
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
            return if p.in_check() { -MATE + ply } else { 0 };
        }
        if p.halfmove >= 100 {
            return 0;
        }
        moves.sort_by_key(|&m| -order_key(p, m));
        let mut best = -INF;
        for m in moves {
            let score = -self.negamax(&p.make(m), depth - 1, -beta, -alpha, ply + 1);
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

/// The bot's move in `pos`. `keys` are the repetition keys of the game so
/// far, so the bot can steer away from repeating itself when it is ahead.
pub fn choose(pos: &Pos, keys: &[String], rng: &mut Rng) -> Option<Mv> {
    let mut moves = pos.legal();
    if moves.is_empty() {
        return None;
    }
    rng.shuffle(&mut moves);
    moves.sort_by_key(|&m| -order_key(pos, m));
    // (move, random bonus, how often the position after it occurred before)
    let mut root: Vec<(Mv, i32, usize)> = moves
        .into_iter()
        .map(|m| {
            let k = pos.make(m).key();
            (m, rng.below(NOISE as usize + 1) as i32, keys.iter().filter(|x| **x == k).count())
        })
        .collect();
    let mut search = Search { nodes: 0, stop: false };
    let mut best_move = root[0].0;
    for depth in 1..=MAX_DEPTH {
        let mut best = -INF;
        let mut pick = None;
        for &(m, noise, repeats) in &root {
            let score = if repeats >= 2 {
                0 // the third time is a draw
            } else {
                // We want score + noise > best, so search with alpha = best - noise.
                let a = (best - noise).max(-INF + 1);
                let s = -search.negamax(&pos.make(m), depth - 1, -INF, -a, 1);
                // Repeating a position when ahead wastes the advantage.
                if repeats == 1 && s > 0 { s - 30 } else { s }
            };
            if search.stop && depth > 1 {
                break;
            }
            if pick.is_none() || score + noise > best {
                best = score + noise;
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
        if best.abs() > MATE - 100 {
            break;
        }
    }
    Some(best_move)
}
