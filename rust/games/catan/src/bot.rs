//! The Catan bot. It looks only at the board, the public counts and its own
//! hand and development cards.

use super::*;

fn pips(num: u8) -> i32 {
    if num == 0 { 0 } else { 6 - (7 - num as i32).abs() }
}

/// Pips per resource that `p` already collects.
fn production(s: &State, p: usize) -> [i32; 5] {
    let g = geo();
    let mut prod = [0; 5];
    for (v, b) in s.buildings.iter().enumerate() {
        let Some(b) = b else { continue };
        if b.owner != p {
            continue;
        }
        for &h in &g.vert_hexes[v] {
            let t = s.hexes[h].terrain;
            if t != DESERT {
                prod[t as usize] += pips(s.hexes[h].num) * if b.city { 2 } else { 1 };
            }
        }
    }
    prod
}

/// How good a corner is for `p`: pips, weighted towards resources it lacks,
/// plus variety and harbours.
fn corner_score(s: &State, p: usize, v: usize) -> i32 {
    let g = geo();
    let prod = production(s, p);
    let mut score = 0;
    let mut kinds = [false; 5];
    for &h in &g.vert_hexes[v] {
        let t = s.hexes[h].terrain;
        if t == DESERT {
            continue;
        }
        let mut w = pips(s.hexes[h].num) * 10;
        if prod[t as usize] == 0 {
            w += w / 2;
        }
        if h == s.robber {
            w /= 2;
        }
        score += w;
        kinds[t as usize] = true;
    }
    score += 8 * kinds.iter().filter(|&&k| k).count() as i32;
    for port in &s.ports {
        if g.edges[port.edge].contains(&v) {
            score += if port.kind == GENERIC { 10 } else if prod[port.kind as usize] >= 5 { 15 } else { 5 };
        }
    }
    score
}

/// How much a road on `e` opens up: a free corner at its end, or one beyond.
fn road_score(s: &State, p: usize, e: usize) -> i32 {
    let g = geo();
    let mut best = 0;
    for &v in &g.edges[e] {
        if s.buildings[v].is_some() {
            continue;
        }
        if s.spacing_ok(v) && !g.vert_edges[v].iter().any(|&o| s.roads[o] == Some(p)) {
            best = best.max(corner_score(s, p, v));
        }
        for &x in &g.vert_adj[v] {
            if s.spacing_ok(x) && !g.vert_edges[x].iter().any(|&o| s.roads[o] == Some(p)) {
                best = best.max(corner_score(s, p, x) * 6 / 10);
            }
        }
    }
    best
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Goal {
    City,
    Settlement,
    Road,
    Dev,
}

fn cost(goal: Goal) -> [u8; 5] {
    match goal {
        Goal::City => COST_CITY,
        Goal::Settlement => COST_SETTLEMENT,
        Goal::Road => COST_ROAD,
        Goal::Dev => COST_DEV,
    }
}

fn missing(res: &[u8; 5], c: &[u8; 5]) -> u32 {
    (0..5).map(|i| c[i].saturating_sub(res[i]) as u32).sum()
}

fn best_road(s: &State, p: usize) -> Option<usize> {
    s.legal_roads(p).into_iter().max_by_key(|&e| (road_score(s, p, e), std::cmp::Reverse(e)))
}

/// Builds that make sense now, in order of preference.
fn goals(s: &State, p: usize) -> Vec<Goal> {
    let mut v = vec![];
    if !s.legal_cities(p).is_empty() {
        v.push(Goal::City);
    }
    let spots = !s.legal_settlements(p).is_empty();
    if spots {
        v.push(Goal::Settlement);
    }
    if !spots && s.settlements_left(p) > 0 && best_road(s, p).is_some_and(|e| road_score(s, p, e) > 0) {
        v.push(Goal::Road);
    }
    if !s.deck.is_empty() {
        v.push(Goal::Dev);
    }
    v
}

/// The build to save and trade for: the one closest to done, by preference.
fn target(s: &State, p: usize) -> Option<Goal> {
    let res = s.seats[p].res;
    goals(s, p).into_iter().enumerate().min_by_key(|&(k, g)| (missing(&res, &cost(g)), k)).map(|(_, g)| g)
}

fn build(s: &State, p: usize, goal: Goal) -> Option<Action> {
    if !s.seats[p].has(&cost(goal)) {
        return None;
    }
    match goal {
        Goal::City => {
            let v = s.legal_cities(p).into_iter().max_by_key(|&v| corner_score(s, p, v))?;
            Some(Action::City { vertex: v })
        }
        Goal::Settlement => {
            let v = s.legal_settlements(p).into_iter().max_by_key(|&v| corner_score(s, p, v))?;
            Some(Action::Settlement { vertex: v })
        }
        Goal::Road => best_road(s, p).map(|edge| Action::Road { edge }),
        Goal::Dev => (!s.deck.is_empty()).then_some(Action::BuyDev),
    }
}

/// Is the robber sitting on one of `p`'s producing hexes?
fn robbed(s: &State, p: usize) -> bool {
    s.hexes[s.robber].terrain != DESERT
        && geo().hex_verts[s.robber].iter().any(|&v| matches!(s.buildings[v], Some(b) if b.owner == p))
}

fn wants_knight(s: &State, p: usize) -> bool {
    if !s.can_play(p, Dev::Knight) {
        return false;
    }
    let k = s.seats[p].knights + 1;
    let holder = s.army.map(|h| s.seats[h].knights).unwrap_or(2);
    robbed(s, p) || (s.army != Some(p) && k >= 3 && k > holder)
}

/// The leader among the others, by public points.
fn leader(s: &State, p: usize) -> Option<usize> {
    (0..s.n()).filter(|&o| o != p).max_by_key(|&o| (s.public_vp(o), s.seats[o].cards()))
}

fn robber_hex(s: &State, p: usize) -> usize {
    let g = geo();
    let lead = leader(s, p);
    let score = |h: usize| -> i32 {
        let mut sc = 0;
        for &v in &g.hex_verts[h] {
            if let Some(b) = s.buildings[v] {
                if b.owner == p {
                    return -1000;
                }
                let w = (1 + b.city as i32) * (2 + s.public_vp(b.owner) as i32);
                sc += if Some(b.owner) == lead { 2 * w } else { w };
            }
        }
        sc * pips(s.hexes[h].num).max(1) + if s.victims(p, h).is_empty() { 0 } else { 5 }
    };
    s.robber_hexes().into_iter().max_by_key(|&h| (score(h), std::cmp::Reverse(h))).unwrap()
}

/// Cards to throw away after a 7: whatever the target needs least.
fn discard(s: &State, p: usize, owe: u8) -> [u8; 5] {
    let need = target(s, p).map(cost).unwrap_or([0; 5]);
    let mut left = s.seats[p].res;
    let mut out = [0u8; 5];
    for _ in 0..owe {
        let i = (0..5)
            .filter(|&i| left[i] > 0)
            .max_by_key(|&i| (left[i] as i32 - need[i] as i32, left[i]))
            .unwrap();
        left[i] -= 1;
        out[i] += 1;
    }
    out
}

/// A bank or harbour trade towards `goal`, if spare cards can cover all of
/// what it misses.
fn bank_trade(s: &State, p: usize, goal: Goal) -> Option<Action> {
    let res = s.seats[p].res;
    let c = cost(goal);
    let rates = s.rates(p);
    let short: Vec<usize> = (0..5).filter(|&i| res[i] < c[i] && s.bank[i] > 0).collect();
    if short.is_empty() || short.len() as u32 != (0..5).filter(|&i| res[i] < c[i]).count() as u32 {
        return None;
    }
    let spare = |i: usize| res[i].saturating_sub(c[i]);
    let can: u32 = (0..5).map(|i| (spare(i) / rates[i]) as u32).sum();
    if can < missing(&res, &c) {
        return None;
    }
    let give = (0..5).filter(|&i| spare(i) >= rates[i]).max_by_key(|&i| spare(i) - rates[i])?;
    let get = *short.iter().max_by_key(|&&i| c[i] - res[i])?;
    Some(Action::Bank { give, get })
}

fn play_dev(s: &State, p: usize, goal: Option<Goal>) -> Option<Action> {
    if wants_knight(s, p) {
        return Some(Action::Knight);
    }
    let res = s.seats[p].res;
    let need = goal.map(cost).unwrap_or(COST_CITY);
    if s.can_play(p, Dev::RoadBuilding) && s.roads_left(p) >= 2 && best_road(s, p).is_some_and(|e| road_score(s, p, e) > 0) {
        return Some(Action::RoadBuilding);
    }
    if s.can_play(p, Dev::Plenty) {
        let mut pick = vec![];
        let mut have = res;
        let mut bank = s.bank;
        for _ in 0..2 {
            let r = (0..5)
                .filter(|&i| bank[i] > 0)
                .max_by_key(|&i| (need[i] as i32 - have[i] as i32, (i == 3 || i == 4) as i32))?;
            have[r] += 1;
            bank[r] -= 1;
            pick.push(r);
        }
        return Some(Action::Plenty { a: pick[0], b: pick[1] });
    }
    if s.can_play(p, Dev::Monopoly) {
        let r = (0..5).max_by_key(|&i| (need[i] as i32 - res[i] as i32, i)).unwrap();
        return Some(Action::Monopoly { res: r });
    }
    None
}

fn reply_to_offer(s: &State, p: usize) -> Option<Action> {
    let o = s.offer.as_ref()?;
    if s.phase != Phase::Main || o.from == p || o.to.is_some_and(|t| t != p) || o.declined.contains(&p) {
        return None;
    }
    let res = s.seats[p].res;
    let good = s.seats[p].has(&o.get) && s.public_vp(o.from) < 8 && {
        let gets: u32 = o.give.iter().map(|&x| x as u32).sum();
        let gives: u32 = o.get.iter().map(|&x| x as u32).sum();
        let mut after = res;
        for i in 0..5 {
            after[i] = after[i] - o.get[i] + o.give[i];
        }
        let need = target(s, p).map(cost).unwrap_or(COST_CITY);
        gets > gives && missing(&after, &need) <= missing(&res, &need)
    };
    Some(if good { Action::Accept } else { Action::Decline })
}

pub fn step(s: &mut State, pid: &str) -> Option<Action> {
    let p = s.order.iter().position(|x| x == pid)?;
    if s.phase == Phase::Over {
        return None;
    }
    if s.phase == Phase::Discard {
        let owe = s.seats[p].owe;
        return (owe > 0).then(|| Action::Discard { res: discard(s, p, owe) });
    }
    if s.turn != p {
        return reply_to_offer(s, p);
    }
    let g = geo();
    match s.phase {
        Phase::SetupSettlement => {
            let scored: Vec<(i32, usize)> =
                s.legal_settlements(p).into_iter().map(|v| (corner_score(s, p, v) * 4, v)).collect();
            let mut best = None;
            for (sc, v) in scored {
                let sc = sc + s.rng.below(4) as i32;
                if best.map_or(true, |(b, _)| sc > b) {
                    best = Some((sc, v));
                }
            }
            best.map(|(_, vertex)| Action::Settlement { vertex })
        }
        Phase::SetupRoad => {
            let from = s.last_settlement?;
            s.legal_roads(p)
                .into_iter()
                .max_by_key(|&e| {
                    let w = g.other_end(e, from);
                    g.vert_adj[w].iter().filter(|&&x| x != from && s.spacing_ok(x)).map(|&x| corner_score(s, p, x)).max().unwrap_or(0)
                })
                .map(|edge| Action::Road { edge })
        }
        Phase::Roll => Some(if wants_knight(s, p) && robbed(s, p) { Action::Knight } else { Action::Roll }),
        Phase::Robber => Some(Action::Robber { hex: robber_hex(s, p) }),
        Phase::Steal => {
            let v = s.steal_from.iter().copied().max_by_key(|&o| (s.public_vp(o), s.seats[o].cards()))?;
            Some(Action::Steal { victim: s.order[v].clone() })
        }
        Phase::RoadBuilding => {
            let e = best_road(s, p)?;
            Some(Action::Road { edge: e })
        }
        Phase::Main => {
            let goal = target(s, p);
            if let Some(a) = play_dev(s, p, goal) {
                return Some(a);
            }
            for want in [Goal::City, Goal::Settlement] {
                if goals(s, p).contains(&want) {
                    if let Some(a) = build(s, p, want) {
                        return Some(a);
                    }
                }
            }
            if let Some(goal) = goal {
                if let Some(a) = build(s, p, goal) {
                    return Some(a);
                }
                if let Some(a) = bank_trade(s, p, goal) {
                    return Some(a);
                }
            }
            // Too many cards for a 7: spend some.
            if s.seats[p].cards() > 7 {
                for want in [Goal::Road, Goal::Dev] {
                    if goals(s, p).contains(&want) {
                        if let Some(a) = build(s, p, want) {
                            return Some(a);
                        }
                    }
                }
            }
            Some(Action::EndTurn)
        }
        Phase::Discard | Phase::Over => None,
    }
}
