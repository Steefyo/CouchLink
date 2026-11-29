//! Rummikub. 106 tiles: the numbers 1 to 13 in four colours, twice, plus two
//! jokers. Each player holds a rack of tiles on their phone; the main screen
//! shows the public table of sets and runs, how many tiles each player holds
//! and the pool.
//!
//! - 14 tiles each. On your turn you either lay tiles from your rack on the
//!   table or draw one tile from the pool.
//! - Every group on the table is a **set** (3 or 4 tiles of one number, all
//!   different colours) or a **run** (3 or more consecutive numbers of one
//!   colour, no wrapping past 13). A joker stands in for any tile.
//! - Your first meld comes from your own rack alone, as new groups worth at
//!   least 30 points together (a tile is worth its number, a joker what it
//!   stands for). The table stays as it was on that turn.
//! - After that you may rearrange the whole table freely: split, join and
//!   move tiles between groups, take a joker by putting what it stands for in
//!   its place, as long as every group is valid when you finish, every tile
//!   that was on the table is still on it, and at least one tile came from
//!   your rack.
//! - The first player to empty their rack wins the round: everyone else
//!   scores minus the tiles left in their rack (a joker counts 30) and the
//!   winner collects the total. If the pool runs out and every player passes
//!   in turn, the lowest rack wins and the others lose the difference.
//!
//! The phone builds a private draft of the table and sends the finished
//! arrangement in one `play` action, which [`check_play`] validates.

use std::collections::BTreeMap;

use couchlink_core::{export_game, Game, Player, Rng};
use serde::{Deserialize, Serialize};

pub mod bot;

/// A tile id: 0..104 are numbered tiles, 104 and 105 the jokers.
pub type Tile = u8;

pub const TILES: usize = 106;
pub const RACK: usize = 14;
pub const FIRST_MELD: i32 = 30;
pub const JOKER_PENALTY: i32 = 30;

pub fn is_joker(t: Tile) -> bool {
    t >= 104
}

/// 0 red, 1 blue, 2 orange, 3 black (meaningless for a joker).
pub fn colour(t: Tile) -> u8 {
    (t % 52) / 13
}

/// 1..=13 (meaningless for a joker).
pub fn number(t: Tile) -> u8 {
    t % 13 + 1
}

/// What a tile left in a rack costs at the end.
pub fn penalty(t: Tile) -> i32 {
    if is_joker(t) { JOKER_PENALTY } else { number(t) as i32 }
}

// ----------------------------------------------------------------- groups

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum Kind {
    Set,
    Run,
}

/// A valid group read for display: its tiles in order and what each one
/// stands for (a joker's number; for a run every tile shares `colour`).
#[derive(Clone, Debug, Serialize, PartialEq, Eq)]
pub struct Meld {
    pub kind: Kind,
    pub tiles: Vec<Tile>,
    /// The number each position stands for.
    pub shown: Vec<u8>,
    /// The run's colour; None for a set.
    pub colour: Option<u8>,
    /// The sum of the numbers it stands for.
    pub value: i32,
}

fn as_set(tiles: &[Tile]) -> Option<Meld> {
    if tiles.len() < 3 || tiles.len() > 4 {
        return None;
    }
    let mut reals: Vec<Tile> = tiles.iter().copied().filter(|&t| !is_joker(t)).collect();
    let n = number(*reals.first()?);
    if reals.iter().any(|&t| number(t) != n) {
        return None;
    }
    reals.sort_by_key(|&t| colour(t));
    if reals.windows(2).any(|w| colour(w[0]) == colour(w[1])) {
        return None;
    }
    let mut order = reals;
    order.extend(tiles.iter().copied().filter(|&t| is_joker(t)));
    Some(Meld {
        kind: Kind::Set,
        shown: vec![n; order.len()],
        value: n as i32 * order.len() as i32,
        tiles: order,
        colour: None,
    })
}

fn as_run(tiles: &[Tile]) -> Option<Meld> {
    let len = tiles.len();
    if !(3..=13).contains(&len) {
        return None;
    }
    let mut reals: Vec<Tile> = tiles.iter().copied().filter(|&t| !is_joker(t)).collect();
    let jokers: Vec<Tile> = tiles.iter().copied().filter(|&t| is_joker(t)).collect();
    let c = colour(*reals.first()?);
    if reals.iter().any(|&t| colour(t) != c) {
        return None;
    }
    reals.sort_by_key(|&t| number(t));
    if reals.windows(2).any(|w| number(w[0]) == number(w[1])) {
        return None;
    }
    let lo = number(reals[0]) as i32;
    let hi = number(*reals.last().unwrap()) as i32;
    let gaps = (hi - lo + 1) as usize - reals.len();
    if gaps > jokers.len() {
        return None;
    }
    // Spare jokers go on the high end first (worth the most), then low.
    let extra = (jokers.len() - gaps) as i32;
    let top = (hi + extra).min(13);
    let bottom = lo - (extra - (top - hi));
    if bottom < 1 {
        return None;
    }
    let mut order = Vec::with_capacity(len);
    let mut shown = Vec::with_capacity(len);
    let (mut ri, mut ji) = (0, 0);
    for k in bottom..=top {
        if ri < reals.len() && number(reals[ri]) as i32 == k {
            order.push(reals[ri]);
            ri += 1;
        } else {
            order.push(jokers[ji]);
            ji += 1;
        }
        shown.push(k as u8);
    }
    Some(Meld { kind: Kind::Run, value: shown.iter().map(|&k| k as i32).sum(), tiles: order, shown, colour: Some(c) })
}

/// Reads a group of tiles as a set or a run, or None when it is neither. A
/// group that could be both (one tile and two jokers) counts as the one
/// worth more.
pub fn read_group(tiles: &[Tile]) -> Option<Meld> {
    match (as_set(tiles), as_run(tiles)) {
        (Some(s), Some(r)) => Some(if r.value >= s.value { r } else { s }),
        (s, r) => s.or(r),
    }
}

pub fn valid(tiles: &[Tile]) -> bool {
    read_group(tiles).is_some()
}

/// The full set, unshuffled.
pub fn full_set() -> Vec<Tile> {
    (0..TILES as u8).collect()
}

// ------------------------------------------------------------------ state

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum Phase {
    Play,
    Over,
}

/// One public happening, for the main screen's log and big moments.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct Event {
    pub seq: u32,
    pub by: String,
    /// "meld" (a first meld), "play", "draw", "pass", "out" or "stuck".
    pub kind: String,
    /// Tiles laid from the rack.
    #[serde(default)]
    pub added: usize,
    /// A first meld's value.
    #[serde(default)]
    pub value: i32,
    /// A joker was taken from the table and used elsewhere.
    #[serde(default)]
    pub joker: bool,
}

/// The tiles the last play laid from a rack (public now: they are on the table).
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct LastPlay {
    pub seq: u32,
    pub by: String,
    pub added: Vec<Tile>,
}

/// How a round ended. The racks left over are public from then on.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct RoundEnd {
    /// "out" or "stuck".
    pub kind: String,
    pub winners: Vec<String>,
    pub racks: BTreeMap<String, Vec<Tile>>,
    /// Penalty points left in each rack.
    pub left: BTreeMap<String, i32>,
    pub gained: BTreeMap<String, i32>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct State {
    pub phase: Phase,
    pub order: Vec<String>,
    pub turn: usize,
    pub racks: BTreeMap<String, Vec<Tile>>,
    pub pool: Vec<Tile>,
    /// The table: valid groups, each in display order.
    pub table: Vec<Vec<Tile>>,
    /// Players who have made their first meld.
    pub opened: BTreeMap<String, bool>,
    /// Passes in a row with an empty pool.
    pub passes: usize,
    /// The tile each player drew last (shown as new on their phone only).
    #[serde(default)]
    pub drawn: BTreeMap<String, Tile>,
    pub totals: BTreeMap<String, i32>,
    pub round: u32,
    pub seq: u32,
    pub log: Vec<Event>,
    pub last: Option<LastPlay>,
    pub result: Option<RoundEnd>,
    pub rng: Rng,
    /// Seats the main screen plays (from setup). Bots deal the next round
    /// themselves only when nobody at the table is a person.
    #[serde(default)]
    pub bots: Vec<String>,
}

impl State {
    pub fn current(&self) -> &str {
        &self.order[self.turn]
    }

    fn push(&mut self, by: &str, kind: &str, added: usize, value: i32, joker: bool) {
        self.seq += 1;
        self.log.push(Event { seq: self.seq, by: by.into(), kind: kind.into(), added, value, joker });
        if self.log.len() > 12 {
            self.log.remove(0);
        }
    }

    pub fn rack_points(&self, pid: &str) -> i32 {
        self.racks[pid].iter().map(|&t| penalty(t)).sum()
    }
}

fn deal(state: &mut State) {
    let mut pool = full_set();
    state.rng.shuffle(&mut pool);
    state.racks = state.order.iter().map(|p| (p.clone(), pool.drain(..RACK).collect())).collect();
    state.pool = pool;
    state.table.clear();
    state.opened = state.order.iter().map(|p| (p.clone(), false)).collect();
    state.passes = 0;
    state.drawn.clear();
    state.last = None;
    state.result = None;
    state.log.clear();
    state.turn = 0;
    state.phase = Phase::Play;
}

/// What a valid play does.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PlayInfo {
    /// The new table, each group in display order.
    pub table: Vec<Vec<Tile>>,
    /// Tiles that came from the rack.
    pub used: Vec<Tile>,
    /// The value of the new groups (what counts for a first meld).
    pub value: i32,
    /// A joker that was on the table now stands for something else.
    pub joker: bool,
}

/// Checks that `groups` is a legal new table for `pid` this turn.
pub fn check_play(state: &State, pid: &str, groups: &[Vec<Tile>]) -> Result<PlayInfo, &'static str> {
    let rack = state.racks.get(pid).ok_or("not seated")?;
    let opened = state.opened.get(pid).copied().unwrap_or(false);
    // Where each tile is now: 1 = table, 2 = this rack.
    let mut home = [0u8; TILES];
    for g in &state.table {
        for &t in g {
            home[t as usize] = 1;
        }
    }
    for &t in rack {
        home[t as usize] = 2;
    }
    let mut seen = [false; TILES];
    let mut used = Vec::new();
    for g in groups {
        for &t in g {
            let i = t as usize;
            if i >= TILES || home[i] == 0 {
                return Err("a tile that is not yours or on the table");
            }
            if seen[i] {
                return Err("a tile used twice");
            }
            seen[i] = true;
            if home[i] == 2 {
                used.push(t);
            }
        }
    }
    if state.table.iter().flatten().any(|&t| !seen[t as usize]) {
        return Err("every tile on the table must stay on it");
    }
    if used.is_empty() {
        return Err("lay at least one tile from your rack");
    }
    let mut melds = Vec::with_capacity(groups.len());
    for g in groups {
        melds.push(read_group(g).ok_or("every group must be a set or a run")?);
    }
    let mut value = 0;
    if opened {
        value = melds.iter().zip(groups).filter(|(_, g)| g.iter().all(|&t| home[t as usize] == 2)).map(|(m, _)| m.value).sum();
    } else {
        let mut old: Vec<Vec<Tile>> = state.table.iter().map(|g| sorted(g)).collect();
        for (m, g) in melds.iter().zip(groups) {
            if g.iter().all(|&t| home[t as usize] == 2) {
                value += m.value;
                continue;
            }
            let s = sorted(g);
            match old.iter().position(|o| *o == s) {
                Some(k) => {
                    old.swap_remove(k);
                }
                None => return Err("your first meld uses only your own tiles: leave the table as it is"),
            }
        }
        if value < FIRST_MELD {
            return Err("a first meld must be worth at least 30");
        }
    }
    let table: Vec<Vec<Tile>> = melds.iter().map(|m| m.tiles.clone()).collect();
    let joker = joker_freed(&state.table, &table);
    Ok(PlayInfo { table, used, value, joker })
}

fn sorted(g: &[Tile]) -> Vec<Tile> {
    let mut s = g.to_vec();
    s.sort_unstable();
    s
}

/// What a joker stands for in its group: (colour or 4 for a set, number).
fn joker_role(table: &[Vec<Tile>], j: Tile) -> Option<(usize, (u8, u8))> {
    for (gi, g) in table.iter().enumerate() {
        if let Some(pos) = g.iter().position(|&t| t == j) {
            let m = read_group(g)?;
            return Some((gi, (m.colour.unwrap_or(4), m.shown[pos])));
        }
    }
    None
}

/// Whether a joker on the old table was taken: it stands for something else
/// now and no longer sits with all the tiles it sat with.
pub fn joker_freed(before: &[Vec<Tile>], after: &[Vec<Tile>]) -> bool {
    [104u8, 105].iter().any(|&j| {
        let (Some((og, orole)), Some((ng, nrole))) = (joker_role(before, j), joker_role(after, j)) else { return false };
        if orole == nrole {
            return false;
        }
        let mates = &after[ng];
        !before[og].iter().all(|t| mates.contains(t))
    })
}

fn next_turn(state: &mut State) {
    state.turn = (state.turn + 1) % state.order.len();
}

fn finish(state: &mut State, kind: &str, winners: Vec<String>) {
    let left: BTreeMap<String, i32> = state.order.iter().map(|p| (p.clone(), state.rack_points(p))).collect();
    let low = winners.iter().map(|w| left[w]).min().unwrap_or(0);
    let mut gained: BTreeMap<String, i32> = BTreeMap::new();
    let mut pot = 0;
    for p in &state.order {
        if !winners.contains(p) {
            let loss = left[p] - low;
            gained.insert(p.clone(), -loss);
            pot += loss;
        }
    }
    let share = pot / winners.len().max(1) as i32;
    for w in &winners {
        gained.insert(w.clone(), share);
    }
    for (p, g) in &gained {
        *state.totals.get_mut(p).unwrap() += g;
    }
    for w in winners.clone() {
        state.push(&w, kind, 0, share, false);
    }
    state.result = Some(RoundEnd { kind: kind.into(), winners, racks: state.racks.clone(), left, gained });
    state.phase = Phase::Over;
}

#[derive(Clone, Debug, Deserialize)]
#[serde(tag = "type", rename_all = "lowercase")]
pub enum Action {
    /// Lay tiles: the whole new table as groups of tile ids.
    Play { groups: Vec<Vec<Tile>> },
    /// Draw a tile (or pass when the pool is empty).
    Draw,
    /// Deal a new round once one is over (totals carry on).
    Rematch,
}

pub struct Rummikub;

impl Game for Rummikub {
    type State = State;
    type Action = Action;
    type Public = Public;
    type Private = Private;

    fn setup(players: &[Player], seed: u64) -> State {
        let order: Vec<String> = players.iter().map(|p| p.pid.clone()).collect();
        let mut s = State {
            phase: Phase::Play,
            turn: 0,
            racks: BTreeMap::new(),
            pool: vec![],
            table: vec![],
            opened: BTreeMap::new(),
            passes: 0,
            drawn: BTreeMap::new(),
            totals: order.iter().map(|p| (p.clone(), 0)).collect(),
            round: 1,
            seq: 0,
            log: vec![],
            last: None,
            result: None,
            rng: Rng::new(seed),
            bots: players.iter().filter(|p| p.bot).map(|p| p.pid.clone()).collect(),
            order,
        };
        deal(&mut s);
        s
    }

    fn action(state: &mut State, pid: &str, a: Action) {
        if !state.racks.contains_key(pid) {
            return;
        }
        match (state.phase, a) {
            (Phase::Play, Action::Play { groups }) if state.current() == pid => {
                let Ok(info) = check_play(state, pid, &groups) else { return };
                let first = !state.opened[pid];
                state.racks.get_mut(pid).unwrap().retain(|t| !info.used.contains(t));
                state.table = info.table;
                state.opened.insert(pid.into(), true);
                state.passes = 0;
                state.drawn.remove(pid);
                state.push(pid, if first { "meld" } else { "play" }, info.used.len(), info.value, info.joker);
                state.last = Some(LastPlay { seq: state.seq, by: pid.into(), added: info.used });
                if state.racks[pid].is_empty() {
                    finish(state, "out", vec![pid.into()]);
                } else {
                    next_turn(state);
                }
            }
            (Phase::Play, Action::Draw) if state.current() == pid => {
                if let Some(t) = state.pool.pop() {
                    state.racks.get_mut(pid).unwrap().push(t);
                    state.drawn.insert(pid.into(), t);
                    state.passes = 0;
                    state.push(pid, "draw", 0, 0, false);
                    next_turn(state);
                } else {
                    state.passes += 1;
                    state.push(pid, "pass", 0, 0, false);
                    if state.passes >= state.order.len() {
                        let low = state.order.iter().map(|p| state.rack_points(p)).min().unwrap_or(0);
                        let winners = state.order.iter().filter(|p| state.rack_points(p) == low).cloned().collect();
                        finish(state, "stuck", winners);
                    } else {
                        next_turn(state);
                    }
                }
            }
            (Phase::Over, Action::Rematch) => {
                state.round += 1;
                state.order.rotate_left(1);
                state.seq += 1;
                deal(state);
            }
            _ => {}
        }
    }

    const BOTS: bool = true;

    /// On its turn: the play [`bot::plan`] finds, else draw. After a round
    /// it deals the next one only at a table of bots.
    fn bot(state: &mut State, pid: &str) -> Option<Action> {
        if !state.racks.contains_key(pid) {
            return None;
        }
        match state.phase {
            Phase::Play if state.current() == pid => Some(match bot::plan(state, pid) {
                Some(groups) => Action::Play { groups },
                None => Action::Draw,
            }),
            Phase::Over => {
                let all_bots = state.order.iter().all(|p| state.bots.contains(p));
                (all_bots && state.order[0] == pid).then_some(Action::Rematch)
            }
            _ => None,
        }
    }

    fn public_view(state: &State) -> Public {
        Public {
            phase: state.phase,
            order: state.order.clone(),
            turn: state.current().to_string(),
            players: state
                .order
                .iter()
                .map(|p| Seat { pid: p.clone(), tiles: state.racks[p].len(), opened: state.opened[p], total: state.totals[p] })
                .collect(),
            table: state.table.iter().filter_map(|g| read_group(g)).collect(),
            pool: state.pool.len(),
            passes: state.passes,
            round: state.round,
            seq: state.seq,
            log: state.log.clone(),
            last: state.last.clone(),
            result: state.result.clone(),
            first_meld: FIRST_MELD,
        }
    }

    fn private_view(state: &State, pid: &str) -> Private {
        let public = Self::public_view(state);
        let Some(rack) = state.racks.get(pid) else {
            return Private { public, spectator: true, mine: None };
        };
        let my_turn = state.phase == Phase::Play && state.current() == pid;
        Private {
            public,
            spectator: false,
            mine: Some(Mine {
                me: pid.into(),
                rack: rack.clone(),
                drawn: state.drawn.get(pid).copied(),
                opened: state.opened[pid],
                my_turn,
                can_draw: my_turn && !state.pool.is_empty(),
            }),
        }
    }
}

// ------------------------------------------------------------------ views

#[derive(Clone, Debug, Serialize)]
pub struct Seat {
    pub pid: String,
    /// How many tiles this player holds (never which).
    pub tiles: usize,
    pub opened: bool,
    pub total: i32,
}

#[derive(Clone, Debug, Serialize)]
pub struct Public {
    pub phase: Phase,
    pub order: Vec<String>,
    pub turn: String,
    pub players: Vec<Seat>,
    pub table: Vec<Meld>,
    /// Tiles left in the pool (a count only).
    pub pool: usize,
    pub passes: usize,
    pub round: u32,
    pub seq: u32,
    pub log: Vec<Event>,
    pub last: Option<LastPlay>,
    pub result: Option<RoundEnd>,
    pub first_meld: i32,
}

#[derive(Clone, Debug, Serialize)]
pub struct Mine {
    pub me: String,
    pub rack: Vec<Tile>,
    pub drawn: Option<Tile>,
    pub opened: bool,
    pub my_turn: bool,
    pub can_draw: bool,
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

export_game!(Rummikub);

#[cfg(test)]
mod tests;
