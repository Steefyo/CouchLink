//! Catan. The main screen shows the island, the dice, the robber and each player's
//! public points and card counts. Each phone holds that player's resource
//! and development cards and lists every legal build.
//!
//! Board: the classic 19-hex island (radius 2), terrain and number tokens
//! shuffled with no two red numbers (6 / 8) next to each other, and nine
//! harbours (four 3:1, five 2:1) around the coast.

use std::sync::OnceLock;

use couchlink_core::{export_game, Game, Player, Rng};
use serde::{Deserialize, Serialize};

// ------------------------------------------------------------- constants

pub const RES_NAMES: [&str; 5] = ["wood", "brick", "sheep", "wheat", "ore"];
/// Terrain 0..5 produces the resource with the same index; 5 is the desert.
pub const DESERT: u8 = 5;
/// Harbour kind 0..5 is a 2:1 harbour for that resource; 5 is a 3:1 harbour.
pub const GENERIC: u8 = 5;
pub const WIN_VP: u32 = 10;
pub const BANK_EACH: u8 = 19;
pub const ROADS: usize = 15;
pub const SETTLEMENTS: usize = 5;
pub const CITIES: usize = 4;

pub const COST_ROAD: [u8; 5] = [1, 1, 0, 0, 0];
pub const COST_SETTLEMENT: [u8; 5] = [1, 1, 1, 1, 0];
pub const COST_CITY: [u8; 5] = [0, 0, 0, 2, 3];
pub const COST_DEV: [u8; 5] = [0, 0, 1, 1, 1];

const TERRAIN_BAG: [u8; 19] = [0, 0, 0, 0, 1, 1, 1, 2, 2, 2, 2, 3, 3, 3, 3, 4, 4, 4, 5];
const NUMBER_BAG: [u8; 18] = [2, 3, 3, 4, 4, 5, 5, 6, 6, 8, 8, 9, 9, 10, 10, 11, 11, 12];
const PORT_BAG: [u8; 9] = [0, 1, 2, 3, 4, 5, 5, 5, 5];
/// Positions of the nine harbours along the 30 coastal edges.
const PORT_SLOTS: [usize; 9] = [0, 3, 6, 10, 13, 16, 20, 23, 26];

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq, PartialOrd, Ord)]
#[serde(rename_all = "snake_case")]
pub enum Dev {
    Knight,
    RoadBuilding,
    Plenty,
    Monopoly,
    Victory,
}

impl Dev {
    pub const ALL: [Dev; 5] = [Dev::Knight, Dev::RoadBuilding, Dev::Plenty, Dev::Monopoly, Dev::Victory];
    pub fn name(self) -> &'static str {
        match self {
            Dev::Knight => "Knight",
            Dev::RoadBuilding => "Road Building",
            Dev::Plenty => "Year of Plenty",
            Dev::Monopoly => "Monopoly",
            Dev::Victory => "Victory Point",
        }
    }
}

fn dev_deck() -> Vec<Dev> {
    let mut d = vec![Dev::Knight; 14];
    d.extend([Dev::RoadBuilding; 2]);
    d.extend([Dev::Plenty; 2]);
    d.extend([Dev::Monopoly; 2]);
    d.extend([Dev::Victory; 5]);
    d
}

// -------------------------------------------------------------- geometry
//
// Pointy-top hexes on an integer lattice: x is in units of half a hex width
// and y in units of a quarter hex height, so every corner is an integer
// point. A hex centred at (x, y) has corners at CORNERS offsets.

pub const CORNERS: [[i32; 2]; 6] = [[0, -2], [1, -1], [1, 1], [0, 2], [-1, 1], [-1, -1]];

pub struct Geo {
    pub hex_xy: Vec<[i32; 2]>,
    pub hex_verts: Vec<[usize; 6]>,
    pub hex_adj: Vec<Vec<usize>>,
    pub vert_xy: Vec<[i32; 2]>,
    pub vert_hexes: Vec<Vec<usize>>,
    pub vert_edges: Vec<Vec<usize>>,
    pub vert_adj: Vec<Vec<usize>>,
    pub edges: Vec<[usize; 2]>,
    /// Coastal edges in order around the island.
    pub coast: Vec<usize>,
}

impl Geo {
    pub fn other_end(&self, e: usize, v: usize) -> usize {
        let [a, b] = self.edges[e];
        if a == v { b } else { a }
    }
}

pub fn geo() -> &'static Geo {
    static G: OnceLock<Geo> = OnceLock::new();
    G.get_or_init(build_geo)
}

fn build_geo() -> Geo {
    let mut hex_xy = Vec::new();
    for r in -2i32..=2 {
        for q in -2i32..=2 {
            if (q + r).abs() <= 2 {
                hex_xy.push([2 * q + r, 3 * r]);
            }
        }
    }
    let key = |p: &[i32; 2]| (p[1], p[0]);
    let mut vert_xy: Vec<[i32; 2]> = hex_xy
        .iter()
        .flat_map(|c| CORNERS.iter().map(move |d| [c[0] + d[0], c[1] + d[1]]))
        .collect();
    vert_xy.sort_by_key(key);
    vert_xy.dedup();
    let vid = |p: [i32; 2]| vert_xy.binary_search_by_key(&key(&p), key).unwrap();
    let hex_verts: Vec<[usize; 6]> = hex_xy
        .iter()
        .map(|c| {
            let mut a = [0; 6];
            for (i, d) in CORNERS.iter().enumerate() {
                a[i] = vid([c[0] + d[0], c[1] + d[1]]);
            }
            a
        })
        .collect();
    let mut edges: Vec<[usize; 2]> = Vec::new();
    for hv in &hex_verts {
        for i in 0..6 {
            let (a, b) = (hv[i], hv[(i + 1) % 6]);
            edges.push([a.min(b), a.max(b)]);
        }
    }
    edges.sort();
    edges.dedup();
    let nv = vert_xy.len();
    let mut vert_hexes = vec![Vec::new(); nv];
    for (h, hv) in hex_verts.iter().enumerate() {
        for &v in hv {
            vert_hexes[v].push(h);
        }
    }
    let mut vert_edges = vec![Vec::new(); nv];
    let mut vert_adj = vec![Vec::new(); nv];
    for (e, &[a, b]) in edges.iter().enumerate() {
        vert_edges[a].push(e);
        vert_edges[b].push(e);
        vert_adj[a].push(b);
        vert_adj[b].push(a);
    }
    let edge_hex_count = |e: &[usize; 2]| {
        hex_verts.iter().filter(|hv| hv.contains(&e[0]) && hv.contains(&e[1])).count()
    };
    let hex_adj: Vec<Vec<usize>> = (0..hex_xy.len())
        .map(|h| {
            (0..hex_xy.len())
                .filter(|&k| k != h && hex_verts[k].iter().filter(|v| hex_verts[h].contains(v)).count() == 2)
                .collect()
        })
        .collect();
    // Walk the coast, clockwise from the top-left corner.
    let is_coast: Vec<bool> = edges.iter().map(|e| edge_hex_count(e) == 1).collect();
    let start = (0..nv).find(|&v| vert_edges[v].iter().any(|&e| is_coast[e])).unwrap();
    let mut coast = Vec::new();
    let mut v = start;
    let mut prev_e = usize::MAX;
    loop {
        let mut cands: Vec<usize> = vert_edges[v].iter().copied().filter(|&e| is_coast[e] && e != prev_e).collect();
        if prev_e == usize::MAX {
            // first step: go right (towards the larger x)
            cands.sort_by_key(|&e| -vert_xy[if edges[e][0] == v { edges[e][1] } else { edges[e][0] }][0]);
        }
        let e = cands[0];
        if coast.first() == Some(&e) {
            break;
        }
        coast.push(e);
        v = if edges[e][0] == v { edges[e][1] } else { edges[e][0] };
        prev_e = e;
        if v == start {
            break;
        }
    }
    Geo { hex_xy, hex_verts, hex_adj, vert_xy, vert_hexes, vert_edges, vert_adj, edges, coast }
}

// ----------------------------------------------------------------- state

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Phase {
    /// Opening placement: a settlement…
    SetupSettlement,
    /// …and a road next to it.
    SetupRoad,
    /// Current player rolls (or plays a Knight first).
    Roll,
    /// A 7 was rolled: players with more than 7 cards discard half.
    Discard,
    /// Current player moves the robber.
    Robber,
    /// Current player picks whom to rob.
    Steal,
    /// Build, trade and play development cards.
    Main,
    /// Placing the free roads of a Road Building card.
    RoadBuilding,
    Over,
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct Hex {
    pub terrain: u8,
    /// Number token, 0 on the desert.
    pub num: u8,
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct Port {
    pub edge: usize,
    pub kind: u8,
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct Building {
    pub owner: usize,
    pub city: bool,
}

/// A private message for one phone, e.g. what was stolen from you.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct Note {
    pub seq: u32,
    pub text: String,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Seat {
    pub pid: String,
    pub res: [u8; 5],
    /// Development cards that can be played (bought before this turn).
    pub devs: Vec<Dev>,
    /// Bought this turn: not playable until the next one.
    pub fresh: Vec<Dev>,
    pub knights: u32,
    /// Cards still to discard after a 7.
    pub owe: u8,
    /// Bumped when something bad happens to this player (robbed, discard).
    pub buzz: u32,
    /// What the last roll gave this player, and the roll's seq.
    pub gain: [u8; 5],
    pub gain_seq: u32,
    pub note: Option<Note>,
}

impl Seat {
    fn new(pid: &str) -> Self {
        Seat {
            pid: pid.into(), res: [0; 5], devs: vec![], fresh: vec![], knights: 0, owe: 0, buzz: 0,
            gain: [0; 5], gain_seq: 0, note: None,
        }
    }
    pub fn cards(&self) -> u32 {
        self.res.iter().map(|&x| x as u32).sum()
    }
    fn has(&self, cost: &[u8; 5]) -> bool {
        (0..5).all(|i| self.res[i] >= cost[i])
    }
    pub fn vp_cards(&self) -> u32 {
        self.devs.iter().chain(&self.fresh).filter(|d| **d == Dev::Victory).count() as u32
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Roll {
    pub seq: u32,
    pub by: String,
    pub dice: [u8; 2],
    pub sum: u8,
    /// Hexes that produced (not the robber's).
    pub hexes: Vec<usize>,
    /// Cards each player (in order) received.
    pub gains: Vec<u32>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Robbery {
    pub seq: u32,
    pub by: String,
    pub hex: usize,
    pub victim: Option<String>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Offer {
    pub seq: u32,
    pub from: usize,
    /// None = open to everyone.
    pub to: Option<usize>,
    pub give: [u8; 5],
    pub get: [u8; 5],
    pub declined: Vec<usize>,
}

/// What the current player is picking a spot for on their phone, so the main screen
/// can light up the legal spots.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct Aim {
    pub what: String,
    pub spot: Option<usize>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct State {
    pub order: Vec<String>,
    pub seats: Vec<Seat>,
    pub phase: Phase,
    pub turn: usize,
    pub hexes: Vec<Hex>,
    pub ports: Vec<Port>,
    pub robber: usize,
    pub buildings: Vec<Option<Building>>,
    pub roads: Vec<Option<usize>>,
    pub bank: [u8; 5],
    pub deck: Vec<Dev>,
    pub setup_step: usize,
    pub last_settlement: Option<usize>,
    pub dev_played: bool,
    pub free_roads: u8,
    /// The phase the robber or Road Building returns to.
    pub back: Phase,
    pub steal_from: Vec<usize>,
    pub longest: Option<usize>,
    pub army: Option<usize>,
    pub offer: Option<Offer>,
    pub roll: Option<Roll>,
    pub robbery: Option<Robbery>,
    pub aim: Option<Aim>,
    pub winner: Option<usize>,
    pub log: Vec<String>,
    pub seq: u32,
    pub round: u32,
    pub turns: u32,
    pub rng: Rng,
}

// ------------------------------------------------------------ generation

pub fn random_board(rng: &mut Rng) -> (Vec<Hex>, Vec<Port>, usize) {
    let g = geo();
    let mut terrain = TERRAIN_BAG.to_vec();
    rng.shuffle(&mut terrain);
    let mut hexes;
    loop {
        let mut nums = NUMBER_BAG.to_vec();
        rng.shuffle(&mut nums);
        let mut it = nums.into_iter();
        hexes = terrain
            .iter()
            .map(|&t| Hex { terrain: t, num: if t == DESERT { 0 } else { it.next().unwrap() } })
            .collect::<Vec<_>>();
        if red_numbers_apart(&hexes) {
            break;
        }
    }
    let mut kinds = PORT_BAG.to_vec();
    rng.shuffle(&mut kinds);
    let ports = PORT_SLOTS.iter().zip(kinds).map(|(&i, kind)| Port { edge: g.coast[i], kind }).collect();
    let robber = hexes.iter().position(|h| h.terrain == DESERT).unwrap();
    (hexes, ports, robber)
}

pub fn red_numbers_apart(hexes: &[Hex]) -> bool {
    let g = geo();
    let red = |h: usize| hexes[h].num == 6 || hexes[h].num == 8;
    (0..hexes.len()).all(|h| !red(h) || g.hex_adj[h].iter().all(|&k| !red(k)))
}

fn new_round(order: Vec<String>, mut rng: Rng, round: u32) -> State {
    let g = geo();
    let (hexes, ports, robber) = random_board(&mut rng);
    let mut deck = dev_deck();
    rng.shuffle(&mut deck);
    let seats = order.iter().map(|p| Seat::new(p)).collect();
    let mut s = State {
        order,
        seats,
        phase: Phase::SetupSettlement,
        turn: 0,
        hexes,
        ports,
        robber,
        buildings: vec![None; g.vert_xy.len()],
        roads: vec![None; g.edges.len()],
        bank: [BANK_EACH; 5],
        deck,
        setup_step: 0,
        last_settlement: None,
        dev_played: false,
        free_roads: 0,
        back: Phase::Main,
        steal_from: vec![],
        longest: None,
        army: None,
        offer: None,
        roll: None,
        robbery: None,
        aim: None,
        winner: None,
        log: vec![],
        seq: 0,
        round,
        turns: 0,
        rng,
    };
    s.say("Opening placement: two settlements and two roads each".into());
    s
}

// ----------------------------------------------------------------- rules

/// `@p1@` in a log line is replaced with that player's name by the renderer.
fn tag(pid: &str) -> String {
    format!("@{pid}@")
}

fn res_list(r: &[u8; 5]) -> String {
    let parts: Vec<String> = (0..5).filter(|&i| r[i] > 0).map(|i| format!("{} {}", r[i], RES_NAMES[i])).collect();
    if parts.is_empty() { "nothing".into() } else { parts.join(", ") }
}

impl State {
    fn n(&self) -> usize {
        self.order.len()
    }

    fn say(&mut self, line: String) {
        self.log.push(line);
        if self.log.len() > 8 {
            self.log.remove(0);
        }
    }

    fn bump(&mut self) -> u32 {
        self.seq += 1;
        self.seq
    }

    fn note(&mut self, p: usize, text: String) {
        let seq = self.bump();
        self.seats[p].note = Some(Note { seq, text });
    }

    pub fn setup_player(&self, step: usize) -> usize {
        let n = self.n();
        if step < n { step } else { 2 * n - 1 - step }
    }

    fn count(&self, p: usize, city: bool) -> usize {
        self.buildings.iter().filter(|b| matches!(b, Some(x) if x.owner == p && x.city == city)).count()
    }

    pub fn roads_left(&self, p: usize) -> usize {
        ROADS - self.roads.iter().filter(|r| **r == Some(p)).count()
    }
    pub fn settlements_left(&self, p: usize) -> usize {
        SETTLEMENTS - self.count(p, false)
    }
    pub fn cities_left(&self, p: usize) -> usize {
        CITIES - self.count(p, true)
    }

    pub fn public_vp(&self, p: usize) -> u32 {
        (self.count(p, false) + 2 * self.count(p, true)) as u32
            + if self.longest == Some(p) { 2 } else { 0 }
            + if self.army == Some(p) { 2 } else { 0 }
    }

    pub fn total_vp(&self, p: usize) -> u32 {
        self.public_vp(p) + self.seats[p].vp_cards()
    }

    /// Exchange rate per resource for trading with the bank.
    pub fn rates(&self, p: usize) -> [u8; 5] {
        let g = geo();
        let mut r = [4u8; 5];
        for port in &self.ports {
            let [a, b] = g.edges[port.edge];
            let mine = [a, b].iter().any(|&v| matches!(self.buildings[v], Some(x) if x.owner == p));
            if !mine {
                continue;
            }
            if port.kind == GENERIC {
                for x in r.iter_mut() {
                    *x = (*x).min(3);
                }
            } else {
                r[port.kind as usize] = 2;
            }
        }
        r
    }

    fn blocked_for(&self, v: usize, p: usize) -> bool {
        matches!(self.buildings[v], Some(b) if b.owner != p)
    }

    pub fn road_ok(&self, p: usize, e: usize) -> bool {
        let g = geo();
        if e >= self.roads.len() || self.roads[e].is_some() {
            return false;
        }
        g.edges[e].iter().any(|&v| {
            matches!(self.buildings[v], Some(b) if b.owner == p)
                || (!self.blocked_for(v, p) && g.vert_edges[v].iter().any(|&o| o != e && self.roads[o] == Some(p)))
        })
    }

    pub fn legal_roads(&self, p: usize) -> Vec<usize> {
        let g = geo();
        if self.phase == Phase::SetupRoad {
            let Some(v) = self.last_settlement else { return vec![] };
            return g.vert_edges[v].iter().copied().filter(|&e| self.roads[e].is_none()).collect();
        }
        if self.roads_left(p) == 0 {
            return vec![];
        }
        (0..self.roads.len()).filter(|&e| self.road_ok(p, e)).collect()
    }

    fn spacing_ok(&self, v: usize) -> bool {
        self.buildings[v].is_none() && geo().vert_adj[v].iter().all(|&w| self.buildings[w].is_none())
    }

    pub fn legal_settlements(&self, p: usize) -> Vec<usize> {
        let g = geo();
        let nv = self.buildings.len();
        if self.phase == Phase::SetupSettlement {
            return (0..nv).filter(|&v| self.spacing_ok(v)).collect();
        }
        if self.settlements_left(p) == 0 {
            return vec![];
        }
        (0..nv)
            .filter(|&v| self.spacing_ok(v) && g.vert_edges[v].iter().any(|&e| self.roads[e] == Some(p)))
            .collect()
    }

    pub fn legal_cities(&self, p: usize) -> Vec<usize> {
        if self.cities_left(p) == 0 {
            return vec![];
        }
        (0..self.buildings.len())
            .filter(|&v| matches!(self.buildings[v], Some(b) if b.owner == p && !b.city))
            .collect()
    }

    pub fn robber_hexes(&self) -> Vec<usize> {
        (0..self.hexes.len()).filter(|&h| h != self.robber).collect()
    }

    /// Opponents with a building on `hex` and at least one card.
    pub fn victims(&self, p: usize, hex: usize) -> Vec<usize> {
        let mut v: Vec<usize> = geo().hex_verts[hex]
            .iter()
            .filter_map(|&x| self.buildings[x].map(|b| b.owner))
            .filter(|&o| o != p && self.seats[o].cards() > 0)
            .collect();
        v.sort();
        v.dedup();
        v
    }

    /// Longest continuous trail of `p`'s roads; opponents' buildings break it.
    pub fn road_length(&self, p: usize) -> usize {
        let g = geo();
        let mut used = vec![false; self.roads.len()];
        let mut best = 0;
        for v in 0..self.buildings.len() {
            if g.vert_edges[v].iter().any(|&e| self.roads[e] == Some(p)) {
                best = best.max(self.trail(p, v, &mut used));
            }
        }
        best
    }

    fn trail(&self, p: usize, v: usize, used: &mut Vec<bool>) -> usize {
        let g = geo();
        let mut best = 0;
        for &e in &g.vert_edges[v] {
            if used[e] || self.roads[e] != Some(p) {
                continue;
            }
            used[e] = true;
            let w = g.other_end(e, v);
            let more = if self.blocked_for(w, p) { 0 } else { self.trail(p, w, used) };
            used[e] = false;
            best = best.max(1 + more);
        }
        best
    }

    fn update_longest(&mut self) {
        let lens: Vec<usize> = (0..self.n()).map(|p| self.road_length(p)).collect();
        let max = lens.iter().copied().max().unwrap_or(0);
        let before = self.longest;
        self.longest = if max < 5 {
            None
        } else if let Some(h) = self.longest.filter(|&h| lens[h] == max) {
            Some(h)
        } else {
            let top: Vec<usize> = (0..self.n()).filter(|&p| lens[p] == max).collect();
            if top.len() == 1 { Some(top[0]) } else { None }
        };
        if self.longest != before {
            match self.longest {
                Some(p) => self.say(format!("{} takes the Longest Road ({})", tag(&self.order[p]), lens[p])),
                None => self.say("Nobody holds the Longest Road now".into()),
            }
        }
    }

    fn update_army(&mut self, p: usize) {
        let k = self.seats[p].knights;
        let holder = self.army.map(|h| self.seats[h].knights).unwrap_or(2);
        if self.army != Some(p) && k >= 3 && k > holder {
            self.army = Some(p);
            self.say(format!("{} takes the Largest Army ({k} knights)", tag(&self.order[p])));
        }
    }

    fn pay(&mut self, p: usize, cost: &[u8; 5]) {
        for i in 0..5 {
            self.seats[p].res[i] -= cost[i];
            self.bank[i] += cost[i];
        }
    }

    fn produce(&mut self, sum: u8) -> (Vec<usize>, Vec<[u8; 5]>) {
        let g = geo();
        let n = self.n();
        let hexes: Vec<usize> =
            (0..self.hexes.len()).filter(|&h| self.hexes[h].num == sum && h != self.robber).collect();
        let mut want = vec![[0u8; 5]; n];
        for &h in &hexes {
            let r = self.hexes[h].terrain as usize;
            for &v in &g.hex_verts[h] {
                if let Some(b) = self.buildings[v] {
                    want[b.owner][r] += if b.city { 2 } else { 1 };
                }
            }
        }
        // Bank shortage: nobody gets that resource, unless only one player
        // is owed it, who then takes what is left.
        for r in 0..5 {
            let total: u32 = want.iter().map(|w| w[r] as u32).sum();
            if total > self.bank[r] as u32 {
                let owed: Vec<usize> = (0..n).filter(|&p| want[p][r] > 0).collect();
                if owed.len() == 1 {
                    want[owed[0]][r] = self.bank[r];
                } else {
                    for w in want.iter_mut() {
                        w[r] = 0;
                    }
                }
            }
        }
        for p in 0..n {
            for r in 0..5 {
                self.seats[p].res[r] += want[p][r];
                self.bank[r] -= want[p][r];
            }
        }
        (hexes, want)
    }

    fn steal(&mut self, p: usize, victim: usize) {
        let total = self.seats[victim].cards();
        let mut k = self.rng.below(total as usize) as u32;
        let mut r = 0;
        for i in 0..5 {
            if k < self.seats[victim].res[i] as u32 {
                r = i;
                break;
            }
            k -= self.seats[victim].res[i] as u32;
        }
        self.seats[victim].res[r] -= 1;
        self.seats[p].res[r] += 1;
        self.seats[victim].buzz += 1;
        let (tp, tv) = (tag(&self.order[p]), tag(&self.order[victim]));
        self.note(victim, format!("{tp} stole 1 {} from you", RES_NAMES[r]));
        self.note(p, format!("You stole 1 {} from {tv}", RES_NAMES[r]));
        self.say(format!("{tp} robs {tv}"));
        if let Some(rb) = self.robbery.as_mut() {
            rb.victim = Some(self.order[victim].clone());
        }
        self.steal_from.clear();
        self.phase = self.back;
    }

    fn place_road(&mut self, p: usize, e: usize) {
        self.roads[e] = Some(p);
        self.bump();
        self.update_longest();
    }

    fn end_turn(&mut self) {
        let p = self.turn;
        let fresh = std::mem::take(&mut self.seats[p].fresh);
        self.seats[p].devs.extend(fresh);
        self.seats[p].devs.sort();
        self.dev_played = false;
        self.offer = None;
        self.aim = None;
        self.turn = (self.turn + 1) % self.n();
        self.phase = Phase::Roll;
        self.turns += 1;
        self.bump();
    }

    fn take_dev(&mut self, p: usize, d: Dev) -> bool {
        match self.seats[p].devs.iter().position(|x| *x == d) {
            Some(i) => {
                self.seats[p].devs.remove(i);
                self.dev_played = true;
                true
            }
            None => false,
        }
    }

    /// Can `p` play development card `d` right now?
    pub fn can_play(&self, p: usize, d: Dev) -> bool {
        if p != self.turn || self.dev_played || d == Dev::Victory || !self.seats[p].devs.contains(&d) {
            return false;
        }
        match d {
            Dev::Knight => matches!(self.phase, Phase::Roll | Phase::Main),
            Dev::RoadBuilding => self.phase == Phase::Main && !self.legal_roads(p).is_empty(),
            Dev::Plenty => self.phase == Phase::Main && self.bank.iter().any(|&b| b > 0),
            _ => self.phase == Phase::Main,
        }
    }

    fn check_win(&mut self) {
        if self.phase == Phase::Over || matches!(self.phase, Phase::SetupSettlement | Phase::SetupRoad) {
            return;
        }
        let p = self.turn;
        if self.total_vp(p) >= WIN_VP {
            self.phase = Phase::Over;
            self.winner = Some(p);
            self.offer = None;
            self.aim = None;
            self.bump();
            self.say(format!("{} wins with {} points!", tag(&self.order[p]), self.total_vp(p)));
        }
    }
}

// --------------------------------------------------------------- actions

fn valid_hand(x: &[u8; 5]) -> bool {
    x.iter().all(|&v| v <= 19)
}

#[derive(Clone, Debug, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum Action {
    Roll,
    Discard { res: [u8; 5] },
    Robber { hex: usize },
    Steal { victim: String },
    Road { edge: usize },
    Settlement { vertex: usize },
    City { vertex: usize },
    BuyDev,
    Knight,
    RoadBuilding,
    Plenty { a: usize, b: usize },
    Monopoly { res: usize },
    Bank { give: usize, get: usize },
    Offer { give: [u8; 5], get: [u8; 5], #[serde(default)] to: Option<String> },
    CancelOffer,
    Accept,
    Decline,
    /// Tell the main screen what the phone is picking a spot for (or `what: null`).
    Aim { #[serde(default)] what: Option<String>, #[serde(default)] spot: Option<usize> },
    EndTurn,
    Rematch,
}

pub struct Catan;

impl Game for Catan {
    type State = State;
    type Action = Action;
    type Public = Public;
    type Private = Private;

    const BOTS: bool = true;

    fn bot(state: &mut State, pid: &str) -> Option<Action> {
        bot::step(state, pid)
    }

    fn setup(players: &[Player], seed: u64) -> State {
        let order = players.iter().map(|p| p.pid.clone()).collect();
        new_round(order, Rng::new(seed), 1)
    }

    fn action(s: &mut State, pid: &str, a: Action) {
        let Some(me) = s.order.iter().position(|p| p == pid) else { return };
        act(s, me, a);
        s.check_win();
    }

    fn public_view(s: &State) -> Public {
        public_view(s)
    }

    fn private_view(s: &State, pid: &str) -> Private {
        private_view(s, pid)
    }
}

fn act(s: &mut State, me: usize, a: Action) {
    let g = geo();
    let cur = me == s.turn;
    let my = tag(&s.order[me]);
    match (s.phase, a) {
        // ---------------------------------------------------- opening
        (Phase::SetupSettlement, Action::Settlement { vertex: v }) if cur => {
            if v >= s.buildings.len() || !s.spacing_ok(v) {
                return;
            }
            s.buildings[v] = Some(Building { owner: me, city: false });
            s.last_settlement = Some(v);
            s.aim = None;
            if s.setup_step >= s.n() {
                // Second settlement: one card from every touching hex.
                let mut got = [0u8; 5];
                for &h in &g.vert_hexes[v] {
                    let t = s.hexes[h].terrain;
                    if t != DESERT && s.bank[t as usize] > 0 {
                        got[t as usize] += 1;
                        s.bank[t as usize] -= 1;
                    }
                }
                for i in 0..5 {
                    s.seats[me].res[i] += got[i];
                }
                let seq = s.bump();
                s.seats[me].gain = got;
                s.seats[me].gain_seq = seq;
            }
            s.phase = Phase::SetupRoad;
            s.bump();
            s.say(format!("{my} places a settlement"));
        }
        (Phase::SetupRoad, Action::Road { edge: e }) if cur => {
            if !s.legal_roads(me).contains(&e) {
                return;
            }
            s.place_road(me, e);
            s.aim = None;
            s.setup_step += 1;
            if s.setup_step == 2 * s.n() {
                s.phase = Phase::Roll;
                s.turn = 0;
                s.last_settlement = None;
                s.say(format!("Setup done. {} rolls first", tag(&s.order[0])));
            } else {
                s.turn = s.setup_player(s.setup_step);
                s.phase = Phase::SetupSettlement;
            }
        }

        // ------------------------------------------------------ dice
        (Phase::Roll, Action::Roll) if cur => {
            let dice = [s.rng.d6(), s.rng.d6()];
            let sum = dice[0] + dice[1];
            let seq = s.bump();
            s.offer = None;
            if sum == 7 {
                let mut any = false;
                for p in 0..s.n() {
                    let c = s.seats[p].cards();
                    if c > 7 {
                        s.seats[p].owe = (c / 2) as u8;
                        s.seats[p].buzz += 1;
                        any = true;
                    }
                }
                s.roll = Some(Roll { seq, by: s.order[me].clone(), dice, sum, hexes: vec![], gains: vec![0; s.n()] });
                s.back = Phase::Main;
                s.phase = if any { Phase::Discard } else { Phase::Robber };
                s.say(format!("{my} rolls 7: the robber!"));
            } else {
                let (hexes, want) = s.produce(sum);
                for p in 0..s.n() {
                    if want[p].iter().any(|&x| x > 0) {
                        s.seats[p].gain = want[p];
                        s.seats[p].gain_seq = seq;
                    }
                }
                let gains = want.iter().map(|w| w.iter().map(|&x| x as u32).sum()).collect();
                s.roll = Some(Roll { seq, by: s.order[me].clone(), dice, sum, hexes, gains });
                s.phase = Phase::Main;
                s.say(format!("{my} rolls {sum}"));
            }
        }
        (Phase::Discard, Action::Discard { res }) => {
            let owe = s.seats[me].owe;
            if owe == 0 || !valid_hand(&res) || res.iter().map(|&x| x as u32).sum::<u32>() != owe as u32 || !s.seats[me].has(&res) {
                return;
            }
            s.pay(me, &res);
            s.seats[me].owe = 0;
            s.bump();
            s.say(format!("{my} discards {owe} cards"));
            if s.seats.iter().all(|x| x.owe == 0) {
                s.phase = Phase::Robber;
            }
        }
        (Phase::Robber, Action::Robber { hex }) if cur => {
            if hex >= s.hexes.len() || hex == s.robber {
                return;
            }
            s.robber = hex;
            s.aim = None;
            let seq = s.bump();
            s.robbery = Some(Robbery { seq, by: s.order[me].clone(), hex, victim: None });
            s.say(format!("{my} moves the robber"));
            let v = s.victims(me, hex);
            match v.len() {
                0 => s.phase = s.back,
                1 => s.steal(me, v[0]),
                _ => {
                    s.steal_from = v;
                    s.phase = Phase::Steal;
                }
            }
        }
        (Phase::Steal, Action::Steal { victim }) if cur => {
            let Some(v) = s.order.iter().position(|p| *p == victim) else { return };
            if !s.steal_from.contains(&v) {
                return;
            }
            s.steal(me, v);
        }

        // ---------------------------------------------------- building
        (Phase::Main, Action::Road { edge: e }) if cur => {
            if !s.seats[me].has(&COST_ROAD) || !s.legal_roads(me).contains(&e) {
                return;
            }
            s.pay(me, &COST_ROAD);
            s.aim = None;
            s.say(format!("{my} builds a road"));
            s.place_road(me, e);
        }
        (Phase::RoadBuilding, Action::Road { edge: e }) if cur => {
            if !s.legal_roads(me).contains(&e) {
                return;
            }
            s.say(format!("{my} builds a free road"));
            s.place_road(me, e);
            s.free_roads = s.free_roads.saturating_sub(1);
            if s.free_roads == 0 || s.legal_roads(me).is_empty() {
                s.free_roads = 0;
                s.aim = None;
                s.phase = s.back;
            }
        }
        (Phase::Main, Action::Settlement { vertex: v }) if cur => {
            if !s.seats[me].has(&COST_SETTLEMENT) || !s.legal_settlements(me).contains(&v) {
                return;
            }
            s.pay(me, &COST_SETTLEMENT);
            s.buildings[v] = Some(Building { owner: me, city: false });
            s.aim = None;
            s.bump();
            s.say(format!("{my} builds a settlement"));
            s.update_longest();
        }
        (Phase::Main, Action::City { vertex: v }) if cur => {
            if !s.seats[me].has(&COST_CITY) || !s.legal_cities(me).contains(&v) {
                return;
            }
            s.pay(me, &COST_CITY);
            s.buildings[v] = Some(Building { owner: me, city: true });
            s.aim = None;
            s.bump();
            s.say(format!("{my} builds a city"));
        }
        (Phase::Main, Action::BuyDev) if cur => {
            if !s.seats[me].has(&COST_DEV) || s.deck.is_empty() {
                return;
            }
            s.pay(me, &COST_DEV);
            let d = s.deck.pop().unwrap();
            s.seats[me].fresh.push(d);
            s.bump();
            s.say(format!("{my} buys a development card"));
        }

        // --------------------------------------------- development cards
        (Phase::Roll | Phase::Main, Action::Knight) if cur => {
            if !s.can_play(me, Dev::Knight) || !s.take_dev(me, Dev::Knight) {
                return;
            }
            s.seats[me].knights += 1;
            s.back = s.phase;
            s.phase = Phase::Robber;
            s.offer = None;
            s.aim = None;
            s.bump();
            s.say(format!("{my} plays a Knight"));
            s.update_army(me);
        }
        (Phase::Main, Action::RoadBuilding) if cur => {
            if !s.can_play(me, Dev::RoadBuilding) || !s.take_dev(me, Dev::RoadBuilding) {
                return;
            }
            s.free_roads = s.roads_left(me).min(2) as u8;
            s.back = Phase::Main;
            s.phase = Phase::RoadBuilding;
            s.offer = None;
            s.bump();
            s.say(format!("{my} plays Road Building"));
        }
        (Phase::Main, Action::Plenty { a, b }) if cur => {
            if a > 4 || b > 4 || !s.can_play(me, Dev::Plenty) {
                return;
            }
            let mut need = [0u8; 5];
            need[a] += 1;
            need[b] += 1;
            if (0..5).any(|i| s.bank[i] < need[i]) || !s.take_dev(me, Dev::Plenty) {
                return;
            }
            for i in 0..5 {
                s.bank[i] -= need[i];
                s.seats[me].res[i] += need[i];
            }
            let seq = s.bump();
            s.seats[me].gain = need;
            s.seats[me].gain_seq = seq;
            s.say(format!("{my} plays Year of Plenty and takes 2 cards"));
        }
        (Phase::Main, Action::Monopoly { res: r }) if cur => {
            if r > 4 || !s.can_play(me, Dev::Monopoly) || !s.take_dev(me, Dev::Monopoly) {
                return;
            }
            let mut total = 0u8;
            for p in 0..s.n() {
                if p == me || s.seats[p].res[r] == 0 {
                    continue;
                }
                let k = s.seats[p].res[r];
                total += k;
                s.seats[p].res[r] = 0;
                s.seats[p].buzz += 1;
                s.note(p, format!("{my} took all your {} ({k}) with Monopoly", RES_NAMES[r]));
            }
            s.seats[me].res[r] += total;
            let seq = s.bump();
            let mut got = [0u8; 5];
            got[r] = total;
            s.seats[me].gain = got;
            s.seats[me].gain_seq = seq;
            s.say(format!("{my} plays Monopoly and takes {total} cards"));
        }

        // ----------------------------------------------------- trading
        (Phase::Main, Action::Bank { give, get }) if cur => {
            if give > 4 || get > 4 || give == get || s.bank[get] == 0 {
                return;
            }
            let rate = s.rates(me)[give];
            if s.seats[me].res[give] < rate {
                return;
            }
            s.seats[me].res[give] -= rate;
            s.bank[give] += rate;
            s.seats[me].res[get] += 1;
            s.bank[get] -= 1;
            s.bump();
            s.say(format!("{my} trades {rate}:1 with the bank"));
        }
        (Phase::Main, Action::Offer { give, get, to }) if cur => {
            if !valid_hand(&give) || !valid_hand(&get) || !s.seats[me].has(&give) {
                return;
            }
            if give.iter().all(|&x| x == 0) || get.iter().all(|&x| x == 0) || (0..5).any(|i| give[i] > 0 && get[i] > 0) {
                return;
            }
            let to = match to {
                None => None,
                Some(pid) => match s.order.iter().position(|p| *p == pid) {
                    Some(t) if t != me => Some(t),
                    _ => return,
                },
            };
            let seq = s.bump();
            s.offer = Some(Offer { seq, from: me, to, give, get, declined: vec![] });
        }
        (Phase::Main, Action::CancelOffer) if cur => {
            if s.offer.take().is_some() {
                s.bump();
            }
        }
        (Phase::Main, Action::Accept) => {
            let Some(o) = s.offer.clone() else { return };
            if me == o.from || o.to.is_some_and(|t| t != me) || o.declined.contains(&me) {
                return;
            }
            if !s.seats[me].has(&o.get) || !s.seats[o.from].has(&o.give) {
                return;
            }
            for i in 0..5 {
                s.seats[o.from].res[i] = s.seats[o.from].res[i] - o.give[i] + o.get[i];
                s.seats[me].res[i] = s.seats[me].res[i] - o.get[i] + o.give[i];
            }
            s.offer = None;
            let text = format!("You traded {} for {}", res_list(&o.give), res_list(&o.get));
            s.note(o.from, format!("{text} with {my}"));
            let back = format!("You traded {} for {} with {}", res_list(&o.get), res_list(&o.give), tag(&s.order[o.from]));
            s.note(me, back);
            s.say(format!("{} makes a trade", tag(&s.order[o.from])));
        }
        (Phase::Main, Action::Decline) => {
            let Some(o) = s.offer.as_mut() else { return };
            if me == o.from || o.to.is_some_and(|t| t != me) || o.declined.contains(&me) {
                return;
            }
            o.declined.push(me);
            s.bump();
        }

        // ------------------------------------------------------- misc
        (Phase::Main | Phase::RoadBuilding | Phase::SetupSettlement | Phase::SetupRoad | Phase::Robber, Action::Aim { what, spot }) if cur => {
            let ok = match what.as_deref() {
                None => true,
                Some("road") => s.phase != Phase::Robber,
                Some("robber") => s.phase == Phase::Robber,
                Some("settlement") | Some("city") => matches!(s.phase, Phase::Main | Phase::SetupSettlement),
                _ => false,
            };
            if ok {
                s.aim = what.map(|w| Aim { what: w, spot });
            }
        }
        (Phase::Main, Action::EndTurn) if cur => s.end_turn(),
        (Phase::Over, Action::Rematch) => {
            let mut order = s.order.clone();
            order.rotate_left(1);
            let round = s.round + 1;
            *s = new_round(order, s.rng.clone(), round);
        }
        _ => {}
    }
}

// ----------------------------------------------------------------- views

#[derive(Clone, Debug, Serialize)]
pub struct HexView {
    pub x: i32,
    pub y: i32,
    pub terrain: u8,
    pub num: u8,
}

#[derive(Clone, Debug, Serialize)]
pub struct BoardView {
    pub hexes: Vec<HexView>,
    pub verts: Vec<[i32; 2]>,
    pub edges: Vec<[usize; 2]>,
    pub ports: Vec<Port>,
}

#[derive(Clone, Debug, Serialize)]
pub struct BuildingView {
    pub v: usize,
    pub owner: String,
    pub city: bool,
}

#[derive(Clone, Debug, Serialize)]
pub struct RoadView {
    pub e: usize,
    pub owner: String,
}

#[derive(Clone, Debug, Serialize)]
pub struct PublicSeat {
    pub pid: String,
    pub cards: u32,
    pub devs: u32,
    pub knights: u32,
    pub vp: u32,
    pub road: usize,
    pub longest: bool,
    pub army: bool,
    pub owe: u8,
    pub roads_left: usize,
    pub settlements_left: usize,
    pub cities_left: usize,
    /// Only once the game is over.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub vp_cards: Option<u32>,
}

/// Spots the main screen lights up: the current player's legal choices.
#[derive(Clone, Debug, Default, Serialize)]
pub struct Highlight {
    pub verts: Vec<usize>,
    pub edges: Vec<usize>,
    pub hexes: Vec<usize>,
    pub spot: Option<usize>,
    pub what: Option<String>,
}

#[derive(Clone, Debug, Serialize)]
pub struct Public {
    pub phase: Phase,
    pub order: Vec<String>,
    pub turn: String,
    pub round: u32,
    pub turns: u32,
    pub board: BoardView,
    pub robber: usize,
    pub buildings: Vec<BuildingView>,
    pub roads: Vec<RoadView>,
    pub players: Vec<PublicSeat>,
    pub deck: usize,
    pub roll: Option<Roll>,
    pub robbery: Option<Robbery>,
    pub highlight: Highlight,
    pub steal_from: Vec<String>,
    pub free_roads: u8,
    /// An offer between players is open (who and what stays on the phones).
    pub trading: bool,
    pub winner: Option<String>,
    pub log: Vec<String>,
    pub seq: u32,
}

fn highlight(s: &State) -> Highlight {
    let p = s.turn;
    let mut h = Highlight { spot: s.aim.as_ref().and_then(|a| a.spot), what: s.aim.as_ref().map(|a| a.what.clone()), ..Default::default() };
    match s.phase {
        Phase::SetupSettlement => h.verts = s.legal_settlements(p),
        Phase::SetupRoad | Phase::RoadBuilding => h.edges = s.legal_roads(p),
        Phase::Robber => h.hexes = s.robber_hexes(),
        Phase::Main => match h.what.as_deref() {
            Some("road") => h.edges = s.legal_roads(p),
            Some("settlement") => h.verts = s.legal_settlements(p),
            Some("city") => h.verts = s.legal_cities(p),
            _ => {}
        },
        _ => {}
    }
    h
}

pub fn public_view(s: &State) -> Public {
    let g = geo();
    let over = s.phase == Phase::Over;
    let pid = |p: usize| s.order[p].clone();
    Public {
        phase: s.phase,
        order: s.order.clone(),
        turn: pid(s.turn),
        round: s.round,
        turns: s.turns,
        board: BoardView {
            hexes: s
                .hexes
                .iter()
                .enumerate()
                .map(|(i, h)| HexView { x: g.hex_xy[i][0], y: g.hex_xy[i][1], terrain: h.terrain, num: h.num })
                .collect(),
            verts: g.vert_xy.clone(),
            edges: g.edges.clone(),
            ports: s.ports.clone(),
        },
        robber: s.robber,
        buildings: s
            .buildings
            .iter()
            .enumerate()
            .filter_map(|(v, b)| b.map(|b| BuildingView { v, owner: pid(b.owner), city: b.city }))
            .collect(),
        roads: s.roads.iter().enumerate().filter_map(|(e, r)| r.map(|o| RoadView { e, owner: pid(o) })).collect(),
        players: (0..s.n())
            .map(|p| {
                let x = &s.seats[p];
                PublicSeat {
                    pid: pid(p),
                    cards: x.cards(),
                    devs: (x.devs.len() + x.fresh.len()) as u32,
                    knights: x.knights,
                    vp: if over { s.total_vp(p) } else { s.public_vp(p) },
                    road: s.road_length(p),
                    longest: s.longest == Some(p),
                    army: s.army == Some(p),
                    owe: x.owe,
                    roads_left: s.roads_left(p),
                    settlements_left: s.settlements_left(p),
                    cities_left: s.cities_left(p),
                    vp_cards: if over { Some(x.vp_cards()) } else { None },
                }
            })
            .collect(),
        deck: s.deck.len(),
        roll: s.roll.clone(),
        robbery: s.robbery.clone(),
        highlight: highlight(s),
        steal_from: s.steal_from.iter().map(|&p| pid(p)).collect(),
        free_roads: s.free_roads,
        trading: s.offer.is_some(),
        winner: s.winner.map(pid),
        log: s.log.clone(),
        seq: s.seq,
    }
}

#[derive(Clone, Debug, Serialize)]
pub struct DevView {
    pub kind: Dev,
    pub name: &'static str,
    pub count: u32,
    /// Bought this turn.
    pub fresh: u32,
    pub playable: bool,
}

#[derive(Clone, Debug, Serialize)]
pub struct Can {
    pub road: bool,
    pub settlement: bool,
    pub city: bool,
    pub dev: bool,
}

#[derive(Clone, Debug, Serialize)]
pub struct Legal {
    pub roads: Vec<usize>,
    pub settlements: Vec<usize>,
    pub cities: Vec<usize>,
    pub robber: Vec<usize>,
    /// For each robber hex, the players you could rob there.
    pub robber_victims: Vec<Vec<String>>,
    pub steal: Vec<String>,
}

#[derive(Clone, Debug, Serialize)]
pub struct OfferView {
    pub seq: u32,
    pub from: String,
    pub to: Option<String>,
    pub give: [u8; 5],
    pub get: [u8; 5],
    pub declined: Vec<String>,
    pub mine: bool,
    /// For the receiving side: you hold what is asked and have not declined.
    pub can_accept: bool,
}

#[derive(Clone, Debug, Serialize)]
pub struct Mine {
    pub me: String,
    pub res: [u8; 5],
    pub devs: Vec<DevView>,
    pub vp_cards: u32,
    pub total_vp: u32,
    pub rates: [u8; 5],
    pub bank: [u8; 5],
    pub can: Can,
    pub legal: Legal,
    pub owe: u8,
    pub offer: Option<OfferView>,
    pub gain: [u8; 5],
    pub gain_seq: u32,
    pub note: Option<Note>,
    pub buzz: u32,
    pub dev_played: bool,
}

#[derive(Clone, Debug, Serialize)]
pub struct Private {
    #[serde(flatten)]
    pub public: Public,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub spectator: bool,
    #[serde(flatten)]
    pub mine: Option<Mine>,
}

pub fn private_view(s: &State, pid: &str) -> Private {
    let public = public_view(s);
    let Some(me) = s.order.iter().position(|p| p == pid) else {
        return Private { public, spectator: true, mine: None };
    };
    let x = &s.seats[me];
    let cur = me == s.turn;
    let main = cur && s.phase == Phase::Main;
    let devs = Dev::ALL
        .iter()
        .map(|&d| DevView {
            kind: d,
            name: d.name(),
            count: x.devs.iter().filter(|&&y| y == d).count() as u32,
            fresh: x.fresh.iter().filter(|&&y| y == d).count() as u32,
            playable: s.can_play(me, d),
        })
        .filter(|d| d.count + d.fresh > 0)
        .collect();
    let roads = if cur && matches!(s.phase, Phase::Main | Phase::RoadBuilding | Phase::SetupRoad) { s.legal_roads(me) } else { vec![] };
    let settlements = if cur && matches!(s.phase, Phase::Main | Phase::SetupSettlement) { s.legal_settlements(me) } else { vec![] };
    let cities = if main { s.legal_cities(me) } else { vec![] };
    let robber = if cur && s.phase == Phase::Robber { s.robber_hexes() } else { vec![] };
    let robber_victims = robber
        .iter()
        .map(|&h| s.victims(me, h).into_iter().map(|p| s.order[p].clone()).collect())
        .collect();
    let steal = if cur && s.phase == Phase::Steal { s.steal_from.iter().map(|&p| s.order[p].clone()).collect() } else { vec![] };
    let can = Can {
        road: main && x.has(&COST_ROAD) && !roads.is_empty(),
        settlement: main && x.has(&COST_SETTLEMENT) && !settlements.is_empty(),
        city: main && x.has(&COST_CITY) && !cities.is_empty(),
        dev: main && x.has(&COST_DEV) && !s.deck.is_empty(),
    };
    let offer = s.offer.as_ref().filter(|o| o.from == me || o.to.map_or(true, |t| t == me)).map(|o| OfferView {
        seq: o.seq,
        from: s.order[o.from].clone(),
        to: o.to.map(|t| s.order[t].clone()),
        give: o.give,
        get: o.get,
        declined: o.declined.iter().map(|&p| s.order[p].clone()).collect(),
        mine: o.from == me,
        can_accept: o.from != me && !o.declined.contains(&me) && x.has(&o.get),
    });
    Private {
        public,
        spectator: false,
        mine: Some(Mine {
            me: pid.into(),
            res: x.res,
            devs,
            vp_cards: x.vp_cards(),
            total_vp: s.total_vp(me),
            rates: s.rates(me),
            bank: s.bank,
            can,
            legal: Legal { roads, settlements, cities, robber, robber_victims, steal },
            owe: x.owe,
            offer,
            gain: x.gain,
            gain_seq: x.gain_seq,
            note: x.note.clone(),
            buzz: x.buzz,
            dev_played: s.dev_played,
        }),
    }
}

export_game!(Catan);

mod bot;

#[cfg(test)]
mod tests;
