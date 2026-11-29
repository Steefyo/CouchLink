//! The bot. It only looks at its own rack and the public table.
//!
//! - Before its first meld: the combination of sets and runs from its rack
//!   worth at least 30 that lays the most tiles (a bounded depth-first
//!   search over every set and run the rack can make).
//! - After that, greedily, until nothing more fits: new groups from the
//!   rack, then extending groups on the table, splitting a run to fit a tile
//!   in the middle, borrowing spare tiles (the end of a long run, one of a
//!   set of four) to make a new group with rack tiles, and swapping a rack
//!   tile in for a joker and laying the joker elsewhere.
//! - When nothing works it draws.

use super::*;

/// counts[colour][number]
type Counts = [[u8; 14]; 4];

#[derive(Clone, Debug)]
struct Cand {
    needs: Vec<(u8, u8)>,
    jokers: u8,
    value: i32,
}

fn counts_of(rack: &[Tile]) -> (Counts, u8) {
    let mut c = [[0u8; 14]; 4];
    let mut j = 0;
    for &t in rack {
        if is_joker(t) {
            j += 1;
        } else {
            c[colour(t) as usize][number(t) as usize] += 1;
        }
    }
    (c, j)
}

/// Every set and run the rack could make on its own.
fn candidates(c: &Counts, jokers: u8) -> Vec<Cand> {
    let mut out = Vec::new();
    for col in 0..4u8 {
        for lo in 1..=11u8 {
            let mut needs = Vec::new();
            let mut missing = 0u8;
            let mut value = 0;
            for k in lo..=13u8 {
                if c[col as usize][k as usize] > 0 {
                    needs.push((col, k));
                } else {
                    missing += 1;
                }
                if missing > jokers {
                    break;
                }
                value += k as i32;
                if k - lo >= 2 && !needs.is_empty() {
                    out.push(Cand { needs: needs.clone(), jokers: missing, value });
                }
            }
        }
    }
    for n in 1..=13u8 {
        let avail: Vec<u8> = (0..4u8).filter(|&col| c[col as usize][n as usize] > 0).collect();
        for mask in 1u8..16 {
            let cols: Vec<u8> = (0..4u8).filter(|b| mask & (1 << b) != 0).collect();
            if !cols.iter().all(|x| avail.contains(x)) {
                continue;
            }
            let k = cols.len() as u8;
            for size in 3..=4u8 {
                if size < k || size - k > jokers {
                    continue;
                }
                out.push(Cand { needs: cols.iter().map(|&col| (col, n)).collect(), jokers: size - k, value: n as i32 * size as i32 });
            }
        }
    }
    // Longer groups first, so good answers turn up early.
    out.sort_by_key(|x| std::cmp::Reverse((x.needs.len() + x.jokers as usize, x.value)));
    out
}

struct Search<'a> {
    cands: &'a [Cand],
    counts: Counts,
    jokers: u8,
    need: i32,
    pick: Vec<usize>,
    best: Option<((usize, i32, i32), Vec<usize>)>,
    nodes: usize,
    cap: usize,
}

impl Search<'_> {
    fn fits(&self, i: usize) -> bool {
        let c = &self.cands[i];
        c.jokers <= self.jokers && c.needs.iter().all(|&(col, n)| self.counts[col as usize][n as usize] > 0)
    }

    fn take(&mut self, i: usize, back: bool) {
        let c = &self.cands[i];
        for &(col, n) in &c.needs {
            let x = &mut self.counts[col as usize][n as usize];
            if back { *x += 1 } else { *x -= 1 }
        }
        if back { self.jokers += c.jokers } else { self.jokers -= c.jokers }
    }

    fn dfs(&mut self, start: usize, tiles: usize, jok: i32, value: i32) {
        self.nodes += 1;
        if tiles > 0 && value >= self.need {
            let score = (tiles, -jok, value);
            if self.best.as_ref().is_none_or(|(b, _)| score > *b) {
                self.best = Some((score, self.pick.clone()));
            }
        }
        for i in start..self.cands.len() {
            if self.nodes >= self.cap {
                return;
            }
            if !self.fits(i) {
                continue;
            }
            let c = &self.cands[i];
            let (len, j, v) = (c.needs.len() + c.jokers as usize, c.jokers as i32, c.value);
            self.take(i, false);
            self.pick.push(i);
            self.dfs(i, tiles + len, jok + j, value + v);
            self.pick.pop();
            self.take(i, true);
        }
    }
}

/// The best new groups from `rack` alone worth at least `need` together:
/// the most tiles, then the fewest jokers, then the highest value.
pub fn best_groups(rack: &[Tile], need: i32, cap: usize) -> Option<Vec<Vec<Tile>>> {
    let (counts, jokers) = counts_of(rack);
    let cands = candidates(&counts, jokers);
    let mut s = Search { cands: &cands, counts, jokers, need, pick: vec![], best: None, nodes: 0, cap };
    s.dfs(0, 0, 0, 0);
    let (_, pick) = s.best?;
    let mut left: Vec<Tile> = rack.to_vec();
    let mut groups = Vec::new();
    for i in pick {
        let c = &cands[i];
        let mut g = Vec::new();
        for &(col, n) in &c.needs {
            let k = left.iter().position(|&t| !is_joker(t) && colour(t) == col && number(t) == n)?;
            g.push(left.swap_remove(k));
        }
        for _ in 0..c.jokers {
            let k = left.iter().position(|&t| is_joker(t))?;
            g.push(left.swap_remove(k));
        }
        groups.push(read_group(&g)?.tiles);
    }
    Some(groups)
}

fn take_out(rack: &mut Vec<Tile>, t: Tile) {
    if let Some(k) = rack.iter().position(|&x| x == t) {
        rack.remove(k);
    }
}

/// Lays a rack tile at the end of (or into a gap of) a table group.
fn extend(table: &mut [Vec<Tile>], rack: &mut Vec<Tile>) -> bool {
    let use_jokers = rack.len() <= 3 || rack.iter().all(|&t| is_joker(t));
    for t in rack.clone().into_iter().filter(|&t| use_jokers || !is_joker(t)) {
        for g in table.iter_mut() {
            let mut h = g.clone();
            h.push(t);
            if let Some(m) = read_group(&h) {
                *g = m.tiles;
                take_out(rack, t);
                return true;
            }
        }
    }
    false
}

/// Splits a run in two to fit a rack tile: 3-4-5-6-7 with a 5 becomes
/// 3-4-5 and 5-6-7.
fn split_insert(table: &mut Vec<Vec<Tile>>, rack: &mut Vec<Tile>) -> bool {
    for t in rack.clone().into_iter().filter(|&t| !is_joker(t)) {
        for gi in 0..table.len() {
            let g = table[gi].clone();
            if g.len() < 5 {
                continue;
            }
            for i in 2..=g.len() - 2 {
                let (a, b) = g.split_at(i);
                let tries = [([a, &[t]].concat(), b.to_vec()), (a.to_vec(), [&[t], b].concat())];
                for (l, r) in tries {
                    if let (Some(l), Some(r)) = (read_group(&l), read_group(&r)) {
                        table[gi] = l.tiles;
                        table.push(r.tiles);
                        take_out(rack, t);
                        return true;
                    }
                }
            }
        }
    }
    false
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum From {
    Rack,
    Group(usize),
}

/// Could two tiles sit in one group of three?
fn compatible(a: Tile, b: Tile) -> bool {
    if is_joker(a) || is_joker(b) {
        return true;
    }
    let (na, nb) = (number(a) as i32, number(b) as i32);
    (na == nb && colour(a) != colour(b)) || (colour(a) == colour(b) && (1..=2).contains(&(na - nb).abs()))
}

/// Makes a new group of three from rack tiles and spare table tiles (ones
/// whose group stays valid without them), with as many rack tiles as possible.
fn borrow(table: &mut Vec<Vec<Tile>>, rack: &mut Vec<Tile>) -> bool {
    let mut pool: Vec<(Tile, From)> = rack.iter().filter(|&&t| !is_joker(t)).map(|&t| (t, From::Rack)).collect();
    for (gi, g) in table.iter().enumerate() {
        for &t in g {
            let rest: Vec<Tile> = g.iter().copied().filter(|&x| x != t).collect();
            if valid(&rest) {
                pool.push((t, From::Group(gi)));
            }
        }
    }
    let n = pool.len();
    let mut best: Option<(usize, [usize; 3])> = None;
    for i in 0..n {
        for j in i + 1..n {
            if !compatible(pool[i].0, pool[j].0) {
                continue;
            }
            for k in j + 1..n {
                let ids = [i, j, k];
                let from_rack = ids.iter().filter(|&&x| pool[x].1 == From::Rack).count();
                if from_rack == 0 || from_rack == 3 || best.is_some_and(|(b, _)| b >= from_rack) {
                    continue;
                }
                if !compatible(pool[i].0, pool[k].0) || !compatible(pool[j].0, pool[k].0) {
                    continue;
                }
                if !valid(&[pool[i].0, pool[j].0, pool[k].0]) {
                    continue;
                }
                // The groups that give tiles must stay valid.
                let mut ok = true;
                for &x in &ids {
                    if let From::Group(gi) = pool[x].1 {
                        let rest: Vec<Tile> = table[gi]
                            .iter()
                            .copied()
                            .filter(|t| !ids.iter().any(|&y| pool[y].0 == *t))
                            .collect();
                        ok &= valid(&rest);
                    }
                }
                if ok {
                    best = Some((from_rack, ids));
                }
            }
        }
    }
    let Some((_, ids)) = best else { return false };
    let tiles: Vec<Tile> = ids.iter().map(|&x| pool[x].0).collect();
    for g in table.iter_mut() {
        g.retain(|t| !tiles.contains(t));
        if let Some(m) = read_group(g) {
            *g = m.tiles;
        }
    }
    for &x in &ids {
        if pool[x].1 == From::Rack {
            take_out(rack, pool[x].0);
        }
    }
    table.push(read_group(&tiles).unwrap().tiles);
    true
}

/// Puts a rack tile where a table joker is, then lays the freed joker on
/// another group or into a new group with two rack tiles.
fn joker_swap(table: &mut Vec<Vec<Tile>>, rack: &mut Vec<Tile>) -> bool {
    for gi in 0..table.len() {
        let Some(&j) = table[gi].iter().find(|&&t| is_joker(t)) else { continue };
        for t in rack.clone().into_iter().filter(|&t| !is_joker(t)) {
            let swapped: Vec<Tile> = table[gi].iter().map(|&x| if x == j { t } else { x }).collect();
            let Some(m) = read_group(&swapped) else { continue };
            let mut tb = table.clone();
            tb[gi] = m.tiles;
            let mut rk = rack.clone();
            take_out(&mut rk, t);
            // The joker must land on the table again this turn.
            let mut placed = false;
            for g in tb.iter_mut() {
                let mut h = g.clone();
                h.push(j);
                if let Some(m) = read_group(&h) {
                    *g = m.tiles;
                    placed = true;
                    break;
                }
            }
            if !placed {
                'pairs: for a in 0..rk.len() {
                    for b in a + 1..rk.len() {
                        if let Some(m) = read_group(&[rk[a], rk[b], j]) {
                            let (x, y) = (rk[a], rk[b]);
                            take_out(&mut rk, x);
                            take_out(&mut rk, y);
                            tb.push(m.tiles);
                            placed = true;
                            break 'pairs;
                        }
                    }
                }
            }
            if placed {
                *table = tb;
                *rack = rk;
                return true;
            }
        }
    }
    false
}

/// The new table the bot in seat `pid` lays this turn, or None to draw.
pub fn plan(state: &State, pid: &str) -> Option<Vec<Vec<Tile>>> {
    let start = state.racks.get(pid)?.clone();
    let mut table = state.table.clone();
    if !state.opened.get(pid).copied().unwrap_or(false) {
        table.extend(best_groups(&start, FIRST_MELD, 40_000)?);
        return check_play(state, pid, &table).ok().map(|_| table);
    }
    let mut rack = start.clone();
    if let Some(gs) = best_groups(&rack, 1, 20_000) {
        for g in gs {
            for &t in &g {
                take_out(&mut rack, t);
            }
            table.push(g);
        }
    }
    while !rack.is_empty() {
        if extend(&mut table, &mut rack)
            || split_insert(&mut table, &mut rack)
            || borrow(&mut table, &mut rack)
            || joker_swap(&mut table, &mut rack)
        {
            continue;
        }
        if let Some(gs) = best_groups(&rack, 1, 5_000) {
            for g in gs {
                for &t in &g {
                    take_out(&mut rack, t);
                }
                table.push(g);
            }
            continue;
        }
        break;
    }
    if rack.len() == start.len() {
        return None;
    }
    check_play(state, pid, &table).ok().map(|_| table)
}
