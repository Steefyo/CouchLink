//! The shogi bot: an iterative-deepening alpha-beta search (up to three
//! plies plus a capture-only quiescence search) on material, with pieces in
//! hand worth a little more than on the board, promoted pieces valued as
//! what they move like, and a few king-safety terms. A node budget keeps
//! every call fast; small random bonuses at the root make games vary, and it
//! steers away from positions it has already played (so repetition draws,
//! and losing by perpetual check, are rare).

use super::engine::*;
use couchlink_core::Rng;

const MATE: i32 = 100_000;
const INF: i32 = 1_000_000;
/// Roughly how many positions one call may look at.
const BUDGET: u32 = if cfg!(debug_assertions) { 2_500 } else { 10_000 };
const MAX_DEPTH: u32 = 3;
/// Random bonus at the root.
const NOISE: i32 = 14;
/// Penalty per earlier visit of the position a move leads to.
const REPEAT: i32 = 60;

/// Value of a piece on the board (by letter code: base kind plus PROMO).
pub fn board_value(p: u8) -> i32 {
    if promoted(p) {
        return match base(p) {
            ROOK => 1250,
            BISHOP => 1050,
            SILVER => 560,
            _ => 540, // tokin, promoted knight and lance move as gold
        };
    }
    match base(p) {
        PAWN => 90,
        LANCE => 300,
        KNIGHT => 350,
        SILVER => 500,
        GOLD => 560,
        BISHOP => 830,
        ROOK => 1000,
        _ => 0,
    }
}

/// Value of a piece in hand: a little more, since it can be dropped anywhere.
pub fn hand_value(k: u8) -> i32 {
    match k {
        PAWN => 105,
        LANCE => 340,
        KNIGHT => 390,
        SILVER => 580,
        GOLD => 640,
        BISHOP => 960,
        ROOK => 1150,
        _ => 0,
    }
}

fn dist(a: u8, b: u8) -> i32 {
    let (ar, ac, br, bc) = ((a / 9) as i32, (a % 9) as i32, (b / 9) as i32, (b % 9) as i32);
    (ar - br).abs().max((ac - bc).abs())
}

/// Static evaluation from the side to move's point of view.
pub fn eval(p: &Pos) -> i32 {
    let mut score = [0i32; 2];
    for side in 0..2 {
        for (i, &n) in p.hands[side].iter().enumerate() {
            // The first piece of a kind in hand is worth the most.
            let v = hand_value(i as u8 + 1);
            if n > 0 {
                score[side] += v + (n as i32 - 1) * v * 9 / 10;
            }
        }
    }
    let kings = p.kings;
    for (s, &x) in p.b.iter().enumerate() {
        if x == 0 {
            continue;
        }
        let side = owner(x);
        let s8 = s as u8;
        let k = base(x);
        let mut v = board_value(x);
        let adv = 8 - depth(s8, side) as i32; // 0 on its own back rank
        if k == KING {
            // Keep the king home in the middle game.
            v -= adv.min(4) * 18;
        } else {
            // Defenders near the own king, attackers near the enemy king.
            if kings[side] < 81 {
                let d = dist(s8, kings[side]);
                if d <= 2 && matches!(k, GOLD | SILVER) || (d <= 1 && promoted(x)) {
                    v += 28;
                }
            }
            if kings[1 - side] < 81 {
                let d = dist(s8, kings[1 - side]);
                if d <= 2 {
                    v += if matches!(k, ROOK | BISHOP) { 45 } else { 22 };
                } else if d == 3 {
                    v += 8;
                }
            }
            if !promoted(x) && matches!(k, PAWN | SILVER) {
                v += adv.min(5) * 4;
            }
            if !promoted(x) && k == KNIGHT && adv >= 5 {
                v -= 30; // a knight far up the board is often stranded
            }
        }
        score[side] += v;
    }
    let s = score[0] - score[1];
    if p.side == 0 { s } else { -s }
}

fn order_key(p: &Pos, m: Move) -> i32 {
    if m.is_drop() {
        // Drops near the enemy king first, then cheap pieces.
        let k = p.kings[1 - p.side];
        let near = if k < 81 && dist(m.to, k) <= 2 { 300 } else { 0 };
        return near - hand_value(m.drop) / 20;
    }
    let victim = p.b[m.to as usize];
    let mut key = if m.promo { 800 } else { 0 };
    if victim != 0 {
        key += 10_000 + 10 * board_value(victim) - board_value(p.b[m.from as usize]) / 10;
    }
    key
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
        let mut caps = Vec::with_capacity(16);
        p.board_moves(&mut caps, true);
        // Where promotion is optional both versions are listed, promoting
        // first: keep only that one.
        caps.dedup_by(|b, a| a.from == b.from && a.to == b.to);
        caps.sort_by_key(|&m| -order_key(p, m));
        for m in caps {
            if base(p.b[m.to as usize]) == KING {
                return MATE; // the last move left a king hanging
            }
            let cap = p.make(m);
            let me = 1 - p.side;
            let legal = !p.attacked(p.kings[me], p.side);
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
            if p.checked() {
                self.nodes += 6;
                if !p.any_legal() {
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
            return -MATE + ply;
        }
        self.nodes += moves.len() as u32 / 16;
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

/// The bot's move in `pos`. `seen` holds the keys of positions played so far.
pub fn choose(pos: &Pos, seen: &[u64], rng: &mut Rng) -> Option<Move> {
    let mut moves = pos.legal();
    if moves.is_empty() {
        return None;
    }
    rng.shuffle(&mut moves);
    moves.sort_by_key(|&m| -order_key(pos, m));
    let mut p = pos.clone();
    // (move, random bonus, how often the position after it was seen before)
    let mut root: Vec<(Move, i32, i32)> = moves
        .into_iter()
        .map(|m| {
            let cap = p.make(m);
            let n = p.key();
            let times = seen.iter().filter(|&&k| k == n).count() as i32;
            p.unmake(m, cap);
            (m, rng.below(NOISE as usize + 1) as i32, times)
        })
        .collect();
    let mut search = Search { nodes: 0, stop: false };
    let mut best_move = root[0].0;
    for depth in 1..=MAX_DEPTH {
        let mut best = -INF;
        let mut pick = None;
        for &(m, noise, times) in &root {
            let bonus = noise - REPEAT * times;
            let a = (best - bonus).max(-INF + 1);
            let cap = p.make(m);
            let score = -search.negamax(&mut p, depth - 1, -INF, -a, 1);
            p.unmake(m, cap);
            if search.stop && depth > 1 {
                break; // this move's score is incomplete
            }
            if pick.is_none() || score + bonus > best {
                best = score + bonus;
                pick = Some(m);
            }
        }
        // A partly searched depth still counts when its best move beat the
        // previous best, which is always searched first.
        if let Some(m) = pick {
            best_move = m;
        }
        if search.stop {
            break;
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
