//! The Spell Duel bot. It only looks at what its seat may know: its own
//! hand and the public battlefield.
//!
//! - Decks: a random one. Mulligan: a hand with fewer than two cheap cards
//!   (cost 3 or less), or with nothing else, goes back once.
//! - Its turn: burn for lethal if it can; otherwise every playable card
//!   gets a score and a target (removal aims at the biggest threat it can
//!   deal with), and it spends its energy on the set of cards that uses the
//!   most energy (curve-aware), best card first. Then it attacks with every
//!   creature that no blocker can punish, or with everything when that is
//!   lethal through any blocks; it holds back when the other side threatens
//!   lethal next turn.
//! - Blocking: kill-and-survive blocks first, then free blocks, then even
//!   trades, and chump blocks only to stay alive.

use super::*;

/// Rough worth of a creature on the battlefield.
fn value(side: &Side, u: &Unit) -> i32 {
    let mut v = side.atk(u) * 10 + side.hp(u) * 7;
    if u.kw & FLYING != 0 {
        v += 12;
    }
    if u.kw & LIFELINK != 0 {
        v += 8;
    }
    if u.kw & TRAMPLE != 0 {
        v += 5;
    }
    if u.kw & GUARD != 0 {
        v += 5;
    }
    v
}

pub fn bot(s: &mut State, pid: &str) -> Option<Action> {
    let side = s.sides.get(pid)?;
    match s.phase {
        Phase::Pick => {
            if side.pick.is_some() {
                return None;
            }
            Some(Action::Pick { deck: s.rng.below(DECKS.len()) })
        }
        Phase::Mulligan => {
            if side.kept {
                return None;
            }
            let cheap = side.hand.iter().filter(|c| def(c.c).cost <= 3).count();
            Some(if !side.mulled && !(2..=6).contains(&cheap) { Action::Mulligan } else { Action::Keep })
        }
        Phase::Main if s.active() == pid => Some(main(s, pid)),
        Phase::Block if s.active() != pid => Some(Action::Block { pairs: blocks(s, pid) }),
        _ => None,
    }
}

fn main(s: &State, pid: &str) -> Action {
    let me = s.side(pid);
    let opp = s.other(pid);
    let foe_life = s.side(&opp).life;
    let face = Target::Player(opp.clone()).key();

    // Burn for the win.
    for c in &me.hand {
        if unplayable(s, pid, c.c).is_some() {
            continue;
        }
        let d = def(c.c);
        let dmg: i32 = d.fx.iter().map(|e| match e {
            Eff::Damage(n) if d.tgt == Tgt::Any => *n,
            Eff::Face(n) => *n,
            _ => 0,
        }).sum();
        if dmg >= foe_life && (d.tgt == Tgt::None || legal_targets(s, pid, c.c).iter().any(|t| t.key() == face)) {
            let target = (d.tgt == Tgt::Any).then(|| face.clone());
            return Action::Play { uid: c.uid, target };
        }
    }

    // The best set of cards to spend this turn's energy on.
    let plans: Vec<(u32, i32, i32, Option<String>)> = me
        .hand
        .iter()
        .filter(|c| unplayable(s, pid, c.c).is_none())
        .filter_map(|c| plan(s, pid, c.c).map(|(score, t)| (c.uid, def(c.c).cost, score, t)))
        .filter(|p| p.2 > 0)
        .collect();
    let n = plans.len().min(12);
    let mut best: (i32, i32, u32) = (-1, -1, 0);
    for mask in 1u32..(1 << n) {
        let (mut cost, mut score) = (0, 0);
        for (i, p) in plans.iter().take(n).enumerate() {
            if mask & (1 << i) != 0 {
                cost += p.1;
                score += p.2;
            }
        }
        if cost <= me.energy && (cost, score) > (best.0, best.1) {
            best = (cost, score, mask);
        }
    }
    if best.2 != 0 {
        let pick = plans.iter().take(n).enumerate().filter(|(i, _)| best.2 & (1 << i) != 0).max_by_key(|(_, p)| p.2).map(|(_, p)| p);
        if let Some(p) = pick {
            return Action::Play { uid: p.0, target: p.3.clone() };
        }
    }

    if !s.attacked {
        let uids = attackers(s, pid);
        if !uids.is_empty() {
            return Action::Attack { uids };
        }
    }
    Action::End
}

/// The best enemy creature that `n` damage kills: (its value, target key).
fn best_kill(s: &State, pid: &str, c: u16, n: i32) -> Option<(i32, String)> {
    let foe = s.side(&s.other(pid));
    legal_targets(s, pid, c)
        .into_iter()
        .filter_map(|t| match t {
            Target::Unit(u) => foe.unit(u).filter(|u| foe.left(u) <= n).map(|u| (value(foe, u), t.key())),
            _ => None,
        })
        .max_by_key(|x| x.0)
}

/// The most valuable legal enemy creature target.
fn best_enemy(s: &State, pid: &str, c: u16, by: impl Fn(&Side, &Unit) -> i32) -> Option<(i32, String)> {
    let foe = s.side(&s.other(pid));
    legal_targets(s, pid, c)
        .into_iter()
        .filter_map(|t| match t {
            Target::Unit(u) => foe.unit(u).map(|u| (by(foe, u), t.key())),
            _ => None,
        })
        .max_by_key(|x| x.0)
}

/// How much the bot wants to play card `c` now, and at what.
fn plan(s: &State, pid: &str, c: u16) -> Option<(i32, Option<String>)> {
    let d = def(c);
    let me = s.side(pid);
    let opp = s.other(pid);
    let foe = s.side(&opp);
    let face = Target::Player(opp.clone()).key();
    let face_ok = || legal_targets(s, pid, c).iter().any(|t| t.key() == face);
    let draws: i32 = d.fx.iter().map(|e| if let Eff::Draw(n) = e { *n } else { 0 }).sum();
    let draw_ok = me.deck.len() as i32 > draws + 3 && me.hand.len() < 8;
    let draw_bonus = if draw_ok { draws * 15 } else { 0 };
    match d.kind {
        Kind::Charm => {
            if d.upkeep.iter().any(|e| matches!(e, Eff::Draw(_))) && me.deck.len() < 10 {
                return None;
            }
            Some((d.cost * 10 + 10, None))
        }
        Kind::Creature => {
            let mut score = d.atk * 10 + d.hp * 7 + d.cost * 4 + draw_bonus;
            if d.kw & FLYING != 0 {
                score += 12;
            }
            let mut target = None;
            match d.fx.first() {
                Some(Eff::Damage(n)) => {
                    if let Some((v, t)) = best_kill(s, pid, c, *n) {
                        score += v / 2;
                        target = Some(t);
                    } else if face_ok() {
                        target = Some(face.clone());
                    }
                }
                Some(Eff::Bounce) => {
                    if let Some((v, t)) = best_enemy(s, pid, c, |_, u| def(u.c).cost * 10) {
                        if v >= 30 {
                            score += v / 2;
                            target = Some(t);
                        }
                    }
                }
                Some(Eff::Summon(_, n)) => score += n * 10,
                Some(Eff::Ramp(_)) => score += if me.crystals < 8 { 20 } else { 0 },
                _ => {}
            }
            Some((score, target))
        }
        Kind::Spell => match d.fx.first()? {
            Eff::Damage(n) => {
                if let Some((v, t)) = best_kill(s, pid, c, *n) {
                    return Some((v + 10 + draw_bonus, Some(t)));
                }
                if d.tgt == Tgt::Any && face_ok() && (foe.life <= 10 || draws > 0 || foe.field.is_empty()) {
                    return Some((n * 4 + draw_bonus, Some(face)));
                }
                None
            }
            Eff::Destroy => {
                let (v, t) = best_enemy(s, pid, c, value)?;
                (v >= 45 || (d.cost <= 3 && v >= 40)).then_some((v + 20, Some(t)))
            }
            Eff::Bounce => {
                let (v, t) = best_enemy(s, pid, c, |side, u| def(u.c).cost * 10 + (side.atk(u) - def(u.c).atk).max(0) * 10)?;
                (v >= 40).then_some((v, Some(t)))
            }
            Eff::BounceAll => {
                let total: i32 = foe.field.iter().filter(|u| !is_token(u.c)).map(|u| def(u.c).cost).sum::<i32>() + foe.field.iter().filter(|u| is_token(u.c)).count() as i32 * 3;
                (total >= 9).then_some((total * 8, None))
            }
            Eff::Sweep(n) => {
                let killed: Vec<i32> = foe.field.iter().filter(|u| foe.left(u) <= *n).map(|u| value(foe, u)).collect();
                let v: i32 = killed.iter().sum();
                (killed.len() >= 2 || v >= 60).then_some((v, None))
            }
            Eff::Heal(n) => match me.life {
                l if l <= 10 => Some((50 + n, None)),
                l if l <= 15 => Some((12, None)),
                _ => None,
            },
            Eff::Draw(_) => draw_ok.then_some((draw_bonus + 5, None)),
            Eff::Ramp(_) => (me.crystals < 9).then_some((25 + draw_bonus, None)),
            Eff::Buff(..) | Eff::Grant(_) => {
                // The creature that will put the boost to use soonest.
                let best = me
                    .field
                    .iter()
                    .filter(|u| legal_targets(s, pid, c).contains(&Target::Unit(u.uid)))
                    .max_by_key(|u| value(me, u) + if can_attack(u) || d.fx.contains(&Eff::Grant(SWIFT)) { 30 } else { 0 })?;
                if d.fx.contains(&Eff::Grant(SWIFT)) && (s.attacked || best.spent) {
                    return None;
                }
                Some((30 + d.cost * 5, Some(Target::Unit(best.uid).key())))
            }
            Eff::BuffAll(..) | Eff::GrantAll(_) => (me.field.len() >= 2).then_some((me.field.len() as i32 * 18, None)),
            Eff::Summon(_, n) => (me.field.len() + 2 <= FIELD_MAX).then_some((n * 12, None)),
            Eff::Face(n) => Some((n * 5, None)),
        },
    }
}

/// Damage that gets through if the defender blocks as well as it can:
/// each blocker stops the biggest attacker it may block.
fn guaranteed(me: &Side, att: &[&Unit], foe: &Side, blockers: &[&Unit]) -> i32 {
    let mut atts: Vec<&Unit> = att.to_vec();
    atts.sort_by_key(|u| -me.atk(u));
    let mut blocked = vec![false; atts.len()];
    let mut blockers: Vec<&Unit> = blockers.to_vec();
    blockers.sort_by_key(|u| -foe.hp(u));
    for b in blockers {
        if let Some(i) = (0..atts.len()).find(|&i| !blocked[i] && can_block(b, atts[i])) {
            blocked[i] = true;
        }
    }
    atts.iter().zip(&blocked).filter(|(_, b)| !**b).map(|(u, _)| me.atk(u)).sum()
}

fn attackers(s: &State, pid: &str) -> Vec<u32> {
    let me = s.side(pid);
    let foe = s.side(&s.other(pid));
    let cands: Vec<&Unit> = me.field.iter().filter(|u| can_attack(u) && me.atk(u) > 0).collect();
    if cands.is_empty() {
        return vec![];
    }
    let blockers: Vec<&Unit> = foe.field.iter().filter(|u| !u.spent).collect();
    if guaranteed(me, &cands, foe, &blockers) >= foe.life {
        return cands.iter().map(|u| u.uid).collect();
    }
    let mut go: Vec<&Unit> = cands
        .iter()
        .filter(|a| {
            blockers.iter().filter(|b| can_block(b, a)).all(|b| {
                let b_kills = foe.atk(b) >= me.left(a);
                let a_kills = me.atk(a) >= foe.left(b);
                !b_kills || (a_kills && value(foe, b) >= value(me, a) * 9 / 10)
            })
        })
        .copied()
        .collect();
    // Keep enough creatures home that their whole board can't swing for
    // lethal next turn.
    let foe_all: Vec<&Unit> = foe.field.iter().collect();
    loop {
        // Attackers will be spent and can't block; what stays home can.
        let home: Vec<&Unit> = me.field.iter().filter(|u| !go.iter().any(|g| g.uid == u.uid)).collect();
        if go.is_empty() || guaranteed(foe, &foe_all, me, &home) < me.life {
            break;
        }
        // Hold back the sturdiest attacker.
        let i = (0..go.len()).max_by_key(|&i| me.hp(go[i])).unwrap();
        go.remove(i);
    }
    go.iter().map(|u| u.uid).collect()
}

fn blocks(s: &State, pid: &str) -> Vec<[u32; 2]> {
    let me = s.side(pid);
    let a_side = s.side(s.active());
    let mut atts: Vec<&Unit> = s.attackers.iter().filter_map(|a| a_side.unit(*a)).collect();
    atts.sort_by_key(|u| -a_side.atk(u));
    let mut pairs: Vec<[u32; 2]> = vec![];
    let free = |pairs: &Vec<[u32; 2]>, b: &Unit| !pairs.iter().any(|p| p[0] == b.uid);
    for a in &atts {
        let opts: Vec<&Unit> = me.field.iter().filter(|b| free(&pairs, b) && can_block(b, a)).collect();
        let kills = |b: &Unit| me.atk(b) >= a_side.left(a);
        let lives = |b: &Unit| me.left(b) > a_side.atk(a);
        let cheapest = |f: &dyn Fn(&Unit) -> bool| opts.iter().filter(|b| f(b)).min_by_key(|b| value(me, b)).copied();
        let pick = cheapest(&|b| kills(b) && lives(b))
            .or_else(|| cheapest(&|b| lives(b)))
            .or_else(|| cheapest(&|b| kills(b) && value(me, b) <= value(a_side, a)));
        if let Some(b) = pick {
            pairs.push([b.uid, a.uid]);
        }
    }
    // Chump block only to stay alive (or out of reach of a finishing burn).
    let incoming = |pairs: &Vec<[u32; 2]>| combat_hits(s, pairs).iter().map(|h| h.face).sum::<i32>();
    while me.life - incoming(&pairs) <= 2 {
        let unblocked = atts.iter().find(|a| !pairs.iter().any(|p| p[1] == a.uid));
        let Some(a) = unblocked else { break };
        let chump = me.field.iter().filter(|b| free(&pairs, b) && can_block(b, a)).min_by_key(|b| value(me, b));
        match chump {
            Some(b) => pairs.push([b.uid, a.uid]),
            None => {
                // This attacker can't be stopped; try the next one.
                let rest: Vec<&Unit> = atts.iter().filter(|x| x.uid != a.uid && !pairs.iter().any(|p| p[1] == x.uid)).copied().collect();
                let mut done = true;
                for x in rest {
                    if let Some(b) = me.field.iter().filter(|b| free(&pairs, b) && can_block(b, x)).min_by_key(|b| value(me, b)) {
                        pairs.push([b.uid, x.uid]);
                        done = false;
                        break;
                    }
                }
                if done {
                    break;
                }
            }
        }
    }
    pairs
}
