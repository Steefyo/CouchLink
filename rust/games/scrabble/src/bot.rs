//! The bot: a move generator over the embedded word list (a trie, anchor
//! squares and cross-checks, after Appel & Jacobson), then a choice that is
//! greedy for strong seats and looser for weaker ones.

use std::sync::OnceLock;

use super::*;

struct Node {
    kids: Vec<(u8, u32)>,
    term: bool,
}

struct Trie {
    nodes: Vec<Node>,
}

impl Trie {
    fn build() -> Trie {
        let mut t = Trie { nodes: vec![Node { kids: vec![], term: false }] };
        for w in words() {
            if w.len() > N { continue; }
            let mut n = 0usize;
            for b in w.bytes() {
                let l = b.to_ascii_uppercase();
                n = match t.nodes[n].kids.iter().find(|(c, _)| *c == l) {
                    Some(&(_, k)) => k as usize,
                    None => {
                        t.nodes.push(Node { kids: vec![], term: false });
                        let k = t.nodes.len() - 1;
                        t.nodes[n].kids.push((l, k as u32));
                        k
                    }
                };
            }
            t.nodes[n].term = true;
        }
        t
    }
    fn child(&self, n: usize, l: u8) -> Option<usize> {
        self.nodes[n].kids.iter().find(|(c, _)| *c == l).map(|&(_, k)| k as usize)
    }
}

fn trie() -> &'static Trie {
    static T: OnceLock<Trie> = OnceLock::new();
    T.get_or_init(Trie::build)
}

/// A legal play the generator found, with its score.
#[derive(Clone, Debug)]
pub struct Move {
    pub tiles: Vec<Place>,
    pub score: i32,
    pub word: String,
}

const ALL: u32 = (1 << 26) - 1;

struct Gen<'a> {
    g: &'a [u8; CELLS],
    horiz: bool,
    line: usize,
    cross: [u32; N],
    /// Rack counts: A–Z, then blanks.
    rack: [u8; 27],
    left: Vec<u8>,
    placed: Vec<(usize, u8)>,
    out: Vec<Vec<(usize, u8)>>,
}

impl Gen<'_> {
    fn at(&self, pos: usize) -> usize {
        if self.horiz { self.line * N + pos } else { pos * N + self.line }
    }
    fn cell(&self, pos: usize) -> u8 {
        self.g[self.at(pos)]
    }

    fn left_part(&mut self, node: usize, limit: usize, anchor: usize) {
        self.extend_right(node, anchor, anchor);
        if limit == 0 { return; }
        let t = trie();
        for &(l, k) in &t.nodes[node].kids {
            let i = (l - b'A') as usize;
            let tile = if self.rack[i] > 0 { i } else if self.rack[26] > 0 { 26 } else { continue };
            self.rack[tile] -= 1;
            self.left.push(if tile == 26 { l.to_ascii_lowercase() } else { l });
            self.left_part(k as usize, limit - 1, anchor);
            self.left.pop();
            self.rack[tile] += 1;
        }
    }

    fn extend_right(&mut self, node: usize, pos: usize, anchor: usize) {
        let t = trie();
        if pos >= N || self.cell(pos) == b'.' {
            if t.nodes[node].term && pos > anchor {
                self.record(anchor);
            }
            if pos >= N { return; }
            for &(l, k) in &t.nodes[node].kids {
                let i = (l - b'A') as usize;
                if self.cross[pos] & (1 << i) == 0 { continue; }
                let tile = if self.rack[i] > 0 { i } else if self.rack[26] > 0 { 26 } else { continue };
                self.rack[tile] -= 1;
                self.placed.push((self.at(pos), if tile == 26 { l.to_ascii_lowercase() } else { l }));
                self.extend_right(k as usize, pos + 1, anchor);
                self.placed.pop();
                self.rack[tile] += 1;
            }
        } else {
            let l = self.cell(pos).to_ascii_uppercase();
            if let Some(k) = t.child(node, l) {
                self.extend_right(k, pos + 1, anchor);
            }
        }
    }

    fn record(&mut self, anchor: usize) {
        let start = anchor - self.left.len();
        let mut m: Vec<(usize, u8)> = self.left.iter().enumerate().map(|(j, &l)| (self.at(start + j), l)).collect();
        m.extend(self.placed.iter().copied());
        if !m.is_empty() {
            self.out.push(m);
        }
    }
}

/// Letters that fit an empty square given the tiles above and below it
/// (or left and right, for a column).
fn cross_mask(g: &[u8; CELLS], k: usize, horiz_line: bool) -> u32 {
    let (r, c) = (k / N, k % N);
    // The perpendicular direction to the line.
    let (dr, dc): (i32, i32) = if horiz_line { (1, 0) } else { (0, 1) };
    let get = |rr: i32, cc: i32| -> Option<u8> {
        if (0..N as i32).contains(&rr) && (0..N as i32).contains(&cc) {
            let b = g[rr as usize * N + cc as usize];
            (b != b'.').then_some(b.to_ascii_uppercase())
        } else {
            None
        }
    };
    let mut before = Vec::new();
    let (mut rr, mut cc) = (r as i32 - dr, c as i32 - dc);
    while let Some(b) = get(rr, cc) { before.push(b); rr -= dr; cc -= dc; }
    before.reverse();
    let mut after = Vec::new();
    let (mut rr, mut cc) = (r as i32 + dr, c as i32 + dc);
    while let Some(b) = get(rr, cc) { after.push(b); rr += dr; cc += dc; }
    if before.is_empty() && after.is_empty() { return ALL; }
    let mut mask = 0;
    let mut w = before.clone();
    w.push(b'A');
    w.extend_from_slice(&after);
    let at = before.len();
    for i in 0..26u8 {
        w[at] = b'A' + i;
        if is_word(std::str::from_utf8(&w).unwrap()) { mask |= 1 << i; }
    }
    mask
}

/// Every legal play of known words for this rack, scored.
pub fn all_moves(g: &[u8; CELLS], rack: &[u8]) -> Vec<Move> {
    let mut counts = [0u8; 27];
    for &t in rack {
        if t == BLANK { counts[26] += 1 } else if t.is_ascii_uppercase() { counts[(t - b'A') as usize] += 1 }
    }
    let empty = g.iter().all(|&b| b == b'.');
    let occupied = |k: usize| g[k] != b'.';
    let mut raw: Vec<Vec<(usize, u8)>> = Vec::new();
    for horiz in [true, false] {
        if empty && !horiz { continue; } // the first move is symmetric
        for line in 0..N {
            let mut gen = Gen { g, horiz, line, cross: [ALL; N], rack: counts, left: vec![], placed: vec![], out: vec![] };
            let mut anchors = [false; N];
            for pos in 0..N {
                let k = gen.at(pos);
                if occupied(k) { continue; }
                gen.cross[pos] = cross_mask(g, k, horiz);
                let (r, c) = (k / N, k % N);
                anchors[pos] = if empty {
                    k == CENTRE
                } else {
                    (r > 0 && occupied(k - N)) || (r + 1 < N && occupied(k + N)) || (c > 0 && occupied(k - 1)) || (c + 1 < N && occupied(k + 1))
                };
            }
            for a in 0..N {
                if !anchors[a] || gen.cross[a] == 0 { continue; }
                if a > 0 && gen.cell(a - 1) != b'.' {
                    // The tiles to the left are a fixed prefix.
                    let mut s = a;
                    while s > 0 && gen.cell(s - 1) != b'.' { s -= 1; }
                    let mut node = Some(0usize);
                    for p in s..a {
                        node = node.and_then(|n| trie().child(n, gen.cell(p).to_ascii_uppercase()));
                    }
                    if let Some(n) = node { gen.extend_right(n, a, a); }
                } else {
                    let mut limit = 0;
                    while limit < a && limit < RACK - 1 && gen.cell(a - limit - 1) == b'.' && !anchors[a - limit - 1] {
                        limit += 1;
                    }
                    gen.left_part(0, limit, a);
                }
            }
            raw.append(&mut gen.out);
        }
    }
    let mut moves = Vec::with_capacity(raw.len());
    for m in raw {
        let tiles = to_places(rack, &m);
        if let Ok(e) = evaluate(g, rack, &tiles) {
            if e.all_known() {
                moves.push(Move { tiles, score: e.score, word: e.words[0].word.clone() });
            }
        }
    }
    moves
}

/// Turns (square, letter) pairs into rack placements (lowercase = blank).
fn to_places(rack: &[u8], m: &[(usize, u8)]) -> Vec<Place> {
    let mut used = vec![false; rack.len()];
    let mut out = Vec::with_capacity(m.len());
    for &(k, l) in m {
        let want = if l.is_ascii_lowercase() { BLANK } else { l };
        let Some(i) = (0..rack.len()).find(|&i| !used[i] && rack[i] == want) else { continue };
        used[i] = true;
        out.push(Place { i, r: k / N, c: k % N, l: (want == BLANK).then(|| (l.to_ascii_uppercase() as char).to_string()) });
    }
    out
}

/// 0 strong, 1 steady, 2 casual: fixed per seat so a table gets variety.
fn skill(pid: &str, seat: usize) -> u8 {
    let h = pid.bytes().fold(seat as u32, |a, b| a.wrapping_mul(31).wrapping_add(b as u32));
    (h % 3) as u8
}

pub(crate) fn choose(moves: &mut [Move], level: u8, rng: &mut Rng) -> Option<usize> {
    if moves.is_empty() { return None; }
    moves.sort_by(|a, b| b.score.cmp(&a.score));
    let best = moves[0].score;
    let pool = match level {
        0 => moves.len().min(if rng.chance(0.8) { 1 } else { 3 }),
        1 => moves.iter().take_while(|m| m.score * 10 >= best * 7).count().max(1),
        _ => moves.iter().take_while(|m| m.score * 2 >= best).count().max(1),
    };
    Some(rng.below(pool))
}

pub(crate) fn bot(state: &mut State, pid: &str) -> Option<Action> {
    let s = state.seat(pid)?;
    match state.phase {
        Phase::Over => None,
        Phase::Vote => {
            let p = state.pending.as_ref()?;
            if !p.voters.iter().any(|v| v == pid) || p.votes.contains_key(pid) { return None; }
            let human = |v: &String| state.seats.iter().any(|x| &x.pid == v && !x.bot);
            // A lobby bot waits for the people at the table, then follows them.
            if state.seats[s].bot && p.voters.iter().any(|v| v != pid && human(v) && !p.votes.contains_key(v)) {
                return None;
            }
            let (yes, no) = p.votes.iter().filter(|(v, _)| human(v)).fold((0, 0), |(y, n), (_, &a)| if a { (y + 1, n) } else { (y, n + 1) });
            let accept = if yes != no { yes > no } else { state.rng.chance(0.5) };
            Some(Action::Vote { accept })
        }
        Phase::Play => {
            if state.turn != s { return None; }
            let g = state.grid();
            let rack = state.seats[s].rack.clone();
            let mut moves = all_moves(&g, &rack);
            let level = skill(pid, s);
            if let Some(i) = choose(&mut moves, level, &mut state.rng) {
                return Some(Action::Play { tiles: moves[i].tiles.clone() });
            }
            if state.bag.len() >= RACK {
                // Keep blanks and one S, swap the rest.
                let mut kept_s = false;
                let idx: Vec<usize> = (0..rack.len())
                    .filter(|&i| {
                        if rack[i] == BLANK { return false; }
                        if rack[i] == b'S' && !kept_s { kept_s = true; return false; }
                        true
                    })
                    .collect();
                let idx = if idx.is_empty() { (0..rack.len()).collect() } else { idx };
                return Some(Action::Exchange { idx });
            }
            Some(Action::Pass)
        }
    }
}
