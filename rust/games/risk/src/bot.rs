//! The Risk bot. It looks only at the public map and its own cards.

use super::*;

fn enemy_neighbours(s: &State, t: usize) -> Vec<usize> {
    let p = s.owner[t];
    neighbours(t).into_iter().filter(|&n| s.owner[n] != p).collect()
}

/// Share of continent `c` that `p` holds, in percent.
fn cont_share(s: &State, p: usize, c: usize) -> i32 {
    let all = (0..N).filter(|&t| CONT[t] == c).count() as i32;
    let mine = (0..N).filter(|&t| CONT[t] == c && s.owner[t] == p).count() as i32;
    mine * 100 / all
}

/// Where new armies help most: borders of the continent closest to done,
/// next to weak enemies, where the bot is outnumbered.
fn deploy_target(s: &State, p: usize) -> Option<usize> {
    (0..N)
        .filter(|&t| s.owner[t] == p)
        .filter(|&t| !enemy_neighbours(s, t).is_empty())
        .max_by_key(|&t| {
            let foes = enemy_neighbours(s, t);
            let threat: i32 = foes.iter().map(|&n| s.armies[n] as i32).max().unwrap_or(0);
            let weakest: i32 = foes.iter().map(|&n| s.armies[n] as i32).min().unwrap_or(0);
            let cont = cont_share(s, p, CONT[t]);
            let target_cont = foes.iter().map(|&n| cont_share(s, p, CONT[n])).max().unwrap_or(0);
            cont / 2 + target_cont / 2 + 8 * (threat - s.armies[t] as i32).clamp(-5, 10) - 3 * weakest + t as i32 % 3
        })
}

/// The best attack with good odds: clearly more armies than the defender.
fn attack_choice(s: &State, p: usize) -> Option<(usize, usize)> {
    let mut best: Option<(i32, usize, usize)> = None;
    for from in (0..N).filter(|&t| s.owner[t] == p && s.armies[t] >= 2) {
        for to in enemy_neighbours(s, from) {
            let a = s.armies[from] as i32 - 1;
            let d = s.armies[to] as i32;
            // A first conquest earns a card, so take an easy one more readily.
            let margin = if !s.conquered && d == 1 { 1 } else { 2 };
            if a < d + margin || a < 2 && d > 1 {
                continue;
            }
            let o = s.owner[to];
            let cont = cont_share(s, p, CONT[to]);
            let finish = (0..N).filter(|&t| CONT[t] == CONT[to] && s.owner[t] != p).count() == 1;
            let kill = (0..N).filter(|&t| s.owner[t] == o).count() <= 2;
            let score = 10 * (a - d) + cont / 3 + if finish { 60 } else { 0 } + if kill { 40 } else { 0 };
            if best.map_or(true, |(b, _, _)| score > b) {
                best = Some((score, from, to));
            }
        }
    }
    best.map(|(_, f, t)| (f, t))
}

/// Interior armies move to the most threatened border they can reach.
fn fortify_choice(s: &State, p: usize) -> Option<(usize, usize, u32)> {
    let threat = |t: usize| -> i32 {
        enemy_neighbours(s, t).iter().map(|&n| s.armies[n] as i32).sum::<i32>() - s.armies[t] as i32
    };
    let mut best: Option<(i32, usize, usize, u32)> = None;
    for from in (0..N).filter(|&t| s.owner[t] == p && s.armies[t] >= 2 && enemy_neighbours(s, t).is_empty()) {
        for to in s.reachable(from) {
            if enemy_neighbours(s, to).is_empty() {
                continue;
            }
            let score = threat(to) + s.armies[from] as i32;
            if best.map_or(true, |(b, ..)| score > b) {
                best = Some((score, from, to, s.armies[from] - 1));
            }
        }
    }
    best.map(|(_, f, t, n)| (f, t, n))
}

pub fn step(s: &mut State, pid: &str) -> Option<Action> {
    let p = s.idx(pid)?;
    if s.phase == Phase::Over || !s.alive[p] {
        return None;
    }
    // Defend at once with every die allowed.
    if let Some(pend) = &s.pending {
        if pend.defender == pid {
            return Some(Action::Defend { dice: pend.max_def });
        }
    }
    match s.phase {
        Phase::Setup => {
            let left = s.setup_left[p];
            if left == 0 {
                return None;
            }
            let t = deploy_target(s, p).or_else(|| (0..N).find(|&t| s.owner[t] == p))?;
            Some(Action::Place { t, n: left.min(3) })
        }
        _ if s.turn != p => None,
        Phase::Reinforce => {
            let hand = &s.hands[p];
            if hand.len() >= 3 {
                if let Some(cards) = best_set(hand, |t| s.owner[t] == p) {
                    return Some(Action::Trade { cards });
                }
            }
            if s.to_place > 0 {
                let t = deploy_target(s, p).or_else(|| (0..N).find(|&t| s.owner[t] == p))?;
                // In two lumps, so a second front gets some too.
                let n = if s.to_place >= 6 { (s.to_place + 1) / 2 } else { s.to_place };
                return Some(Action::Place { t, n });
            }
            Some(Action::Next)
        }
        Phase::Attack => {
            if s.pending.is_some() {
                return None; // waiting for the defender
            }
            match attack_choice(s, p) {
                Some((from, to)) => Some(Action::Attack { from, to, dice: (s.armies[from] - 1).min(3) }),
                None => Some(Action::Next),
            }
        }
        Phase::Occupy => {
            let o = s.occupy.clone()?;
            // Leave enough behind where enemies still border the old territory.
            let foes: u32 = enemy_neighbours(s, o.from).iter().map(|&n| s.armies[n]).max().unwrap_or(0);
            let n = if foes == 0 { o.max } else { o.max.saturating_sub(foes.min(o.max / 2)) };
            Some(Action::Occupy { n: n.clamp(o.min, o.max) })
        }
        Phase::Fortify => Some(match fortify_choice(s, p) {
            Some((from, to, n)) => Action::Fortify { from, to, n },
            None => Action::Next,
        }),
        Phase::Over => None,
    }
}
