//! Battleship. The main screen shows both oceans with shots only; ships appear once
//! sunk. Each phone shows its own fleet and a targeting grid.

use std::collections::BTreeMap;

use couchlink_core::{export_game, Game, Player, Rng};
use serde::{Deserialize, Serialize};

pub const SIZE: i32 = 10;
const FLEET: [(&str, &str, i32); 5] = [
    ("carrier", "Carrier", 5),
    ("battleship", "Battleship", 4),
    ("cruiser", "Cruiser", 3),
    ("submarine", "Submarine", 3),
    ("destroyer", "Destroyer", 2),
];

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub enum Dir {
    #[serde(rename = "h")]
    H,
    #[serde(rename = "v")]
    V,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct Ship {
    pub id: String,
    pub name: String,
    pub len: i32,
    pub r: i32,
    pub c: i32,
    pub dir: Dir,
}

impl Ship {
    pub fn cells(&self) -> Vec<[i32; 2]> {
        (0..self.len)
            .map(|i| match self.dir {
                Dir::H => [self.r, self.c + i],
                Dir::V => [self.r + i, self.c],
            })
            .collect()
    }
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct Shot {
    pub r: i32,
    pub c: i32,
    pub hit: bool,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Side {
    pub ships: Vec<Ship>,
    /// Shots fired at this side.
    pub shots: Vec<Shot>,
    pub ready: bool,
    /// Bumped whenever this side is hit, so the phone knows to vibrate.
    pub buzz: u32,
}

impl Side {
    fn fresh(rng: &mut Rng) -> Self {
        Side { ships: random_fleet(rng), shots: vec![], ready: false, buzz: 0 }
    }
    fn is_hit(&self, r: i32, c: i32) -> bool {
        self.shots.iter().any(|s| s.r == r && s.c == c)
    }
    fn sunk(&self, ship: &Ship) -> bool {
        ship.cells().iter().all(|&[r, c]| self.is_hit(r, c))
    }
    fn afloat(&self) -> usize {
        self.ships.iter().filter(|s| !self.sunk(s)).count()
    }
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum Phase {
    Place,
    Fire,
    Over,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Last {
    pub seq: u32,
    pub by: String,
    pub target: String,
    pub r: i32,
    pub c: i32,
    pub hit: bool,
    pub sunk: Option<String>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct State {
    pub phase: Phase,
    pub order: Vec<String>,
    pub turn: usize,
    pub sides: BTreeMap<String, Side>,
    pub last: Option<Last>,
    pub seq: u32,
    pub winner: Option<String>,
    pub round: u32,
    pub rng: Rng,
}

impl State {
    fn other(&self, pid: &str) -> String {
        self.order.iter().find(|p| *p != pid).cloned().unwrap_or_default()
    }
}

// ------------------------------------------------------------------ rules

pub fn fleet_valid(ships: &[Ship]) -> bool {
    let mut seen = [false; (SIZE * SIZE) as usize];
    for s in ships {
        for [r, c] in s.cells() {
            if r < 0 || c < 0 || r >= SIZE || c >= SIZE {
                return false;
            }
            let k = (r * SIZE + c) as usize;
            if seen[k] {
                return false;
            }
            seen[k] = true;
        }
    }
    true
}

pub fn random_fleet(rng: &mut Rng) -> Vec<Ship> {
    loop {
        let mut ships: Vec<Ship> = Vec::new();
        for (id, name, len) in FLEET {
            for _ in 0..200 {
                let dir = if rng.chance(0.5) { Dir::H } else { Dir::V };
                let r = rng.below((if dir == Dir::V { SIZE - len + 1 } else { SIZE }) as usize) as i32;
                let c = rng.below((if dir == Dir::H { SIZE - len + 1 } else { SIZE }) as usize) as i32;
                ships.push(Ship { id: id.into(), name: name.into(), len, r, c, dir });
                if fleet_valid(&ships) {
                    break;
                }
                ships.pop();
            }
        }
        if ships.len() == FLEET.len() {
            return ships;
        }
    }
}

/// Where a bot fires next at `target` (it only uses what the shots show).
fn bot_target(target: &Side, rng: &mut Rng) -> Option<[i32; 2]> {
    let shot = |r: i32, c: i32| target.is_hit(r, c);
    let on = |r: i32, c: i32| (0..SIZE).contains(&r) && (0..SIZE).contains(&c);
    // Hits on ships that are still afloat (sunk ships are public).
    let sunk: Vec<[i32; 2]> = target.ships.iter().filter(|s| target.sunk(s)).flat_map(|s| s.cells()).collect();
    let open_hits: Vec<[i32; 2]> = target.shots.iter().filter(|s| s.hit && !sunk.contains(&[s.r, s.c])).map(|s| [s.r, s.c]).collect();
    let mut tries: Vec<[i32; 2]> = Vec::new();
    for &[r, c] in &open_hits {
        // Prefer extending a line of two hits.
        for (dr, dc) in [(0, 1), (1, 0)] {
            if open_hits.contains(&[r + dr, c + dc]) {
                let mut a = [r - dr, c - dc];
                while on(a[0], a[1]) && open_hits.contains(&a) { a = [a[0] - dr, a[1] - dc]; }
                let mut b = [r + dr, c + dc];
                while on(b[0], b[1]) && open_hits.contains(&b) { b = [b[0] + dr, b[1] + dc]; }
                for p in [a, b] {
                    if on(p[0], p[1]) && !shot(p[0], p[1]) { tries.push(p); }
                }
            }
        }
    }
    if tries.is_empty() {
        for &[r, c] in &open_hits {
            for (dr, dc) in [(0, 1), (1, 0), (0, -1), (-1, 0)] {
                let p = [r + dr, c + dc];
                if on(p[0], p[1]) && !shot(p[0], p[1]) { tries.push(p); }
            }
        }
    }
    if tries.is_empty() {
        let all: Vec<[i32; 2]> = (0..SIZE).flat_map(|r| (0..SIZE).map(move |c| [r, c])).filter(|&[r, c]| !shot(r, c)).collect();
        let checker: Vec<[i32; 2]> = all.iter().copied().filter(|[r, c]| (r + c) % 2 == 0).collect();
        tries = if checker.is_empty() { all } else { checker };
    }
    rng.pick(&tries).copied()
}

fn fresh_sides(order: &[String], rng: &mut Rng) -> BTreeMap<String, Side> {
    order.iter().map(|p| (p.clone(), Side::fresh(rng))).collect()
}

#[derive(Clone, Debug, Deserialize)]
#[serde(tag = "type", rename_all = "lowercase")]
pub enum Action {
    Shuffle,
    Move { ship: String, r: i32, c: i32, dir: Dir },
    Ready,
    Fire { r: i32, c: i32 },
    Rematch,
}

pub struct Battleship;

impl Game for Battleship {
    type State = State;
    type Action = Action;
    type Public = Public;
    type Private = Private;

    fn setup(players: &[Player], seed: u64) -> State {
        let mut rng = Rng::new(seed);
        let order: Vec<String> = players.iter().map(|p| p.pid.clone()).collect();
        let sides = fresh_sides(&order, &mut rng);
        State { phase: Phase::Place, order, turn: 0, sides, last: None, seq: 0, winner: None, round: 1, rng }
    }

    fn action(state: &mut State, pid: &str, a: Action) {
        if !state.sides.contains_key(pid) {
            return;
        }
        match (state.phase, a) {
            (Phase::Place, Action::Shuffle) => {
                let me = state.sides.get_mut(pid).unwrap();
                if !me.ready {
                    me.ships = random_fleet(&mut state.rng);
                }
            }
            (Phase::Place, Action::Move { ship, r, c, dir }) => {
                let me = state.sides.get_mut(pid).unwrap();
                if me.ready {
                    return;
                }
                let Some(idx) = me.ships.iter().position(|s| s.id == ship) else { return };
                let mut next = me.ships.clone();
                next[idx] = Ship { r, c, dir, ..next[idx].clone() };
                if fleet_valid(&next) {
                    me.ships = next;
                }
            }
            (Phase::Place, Action::Ready) => {
                let me = state.sides.get_mut(pid).unwrap();
                me.ready = !me.ready;
                if state.order.iter().all(|p| state.sides[p].ready) {
                    state.phase = Phase::Fire;
                }
            }
            (Phase::Fire, Action::Fire { r, c }) => {
                if state.order[state.turn] != pid || r < 0 || c < 0 || r >= SIZE || c >= SIZE {
                    return;
                }
                let target_pid = state.other(pid);
                let target = state.sides.get_mut(&target_pid).unwrap();
                if target.is_hit(r, c) {
                    return;
                }
                let ship = target.ships.iter().find(|s| s.cells().contains(&[r, c])).cloned();
                target.shots.push(Shot { r, c, hit: ship.is_some() });
                let sunk = ship.as_ref().filter(|s| target.sunk(s)).map(|s| s.name.clone());
                if ship.is_some() {
                    target.buzz += 1;
                }
                let done = target.afloat() == 0;
                state.seq += 1;
                state.last = Some(Last {
                    seq: state.seq, by: pid.into(), target: target_pid, r, c, hit: ship.is_some(), sunk,
                });
                if done {
                    state.phase = Phase::Over;
                    state.winner = Some(pid.into());
                } else {
                    state.turn = 1 - state.turn;
                }
            }
            (Phase::Over, Action::Rematch) => {
                state.order.reverse(); // the other captain fires first next round
                state.sides = fresh_sides(&state.order, &mut state.rng);
                state.phase = Phase::Place;
                state.turn = 0;
                state.last = None;
                state.winner = None;
                state.round += 1;
            }
            _ => {}
        }
    }

    const BOTS: bool = true;

    /// Readies its random fleet, then hunts: random shots on a checkerboard
    /// until a hit, then finishes off the damaged ship.
    fn bot(state: &mut State, pid: &str) -> Option<Action> {
        let me = state.sides.get(pid)?;
        match state.phase {
            Phase::Place => (!me.ready).then_some(Action::Ready),
            Phase::Fire if state.order[state.turn] == pid => {
                let target = &state.sides[&state.other(pid)];
                let [r, c] = bot_target(target, &mut state.rng)?;
                Some(Action::Fire { r, c })
            }
            _ => None,
        }
    }

    fn public_view(state: &State) -> Public {
        let boards = state.order.iter().map(|p| (p.clone(), public_board(state, p))).collect();
        Public {
            phase: state.phase,
            order: state.order.clone(),
            turn: state.order[state.turn].clone(),
            boards,
            last: state.last.clone(),
            winner: state.winner.clone(),
            round: state.round,
        }
    }

    fn private_view(state: &State, pid: &str) -> Private {
        let public = Self::public_view(state);
        let Some(side) = state.sides.get(pid) else {
            return Private { public, spectator: true, mine: None };
        };
        let fleet = side
            .ships
            .iter()
            .map(|s| FleetShip { ship: s.clone(), cells: s.cells(), sunk: side.sunk(s) })
            .collect();
        Private {
            public,
            spectator: false,
            mine: Some(Mine {
                me: pid.into(),
                opp: state.other(pid),
                fleet,
                incoming: side.shots.clone(),
                ready: side.ready,
                buzz: side.buzz,
            }),
        }
    }
}

// ------------------------------------------------------------------ views

#[derive(Clone, Debug, Serialize)]
pub struct SunkShip {
    pub name: String,
    pub cells: Vec<[i32; 2]>,
    pub sunk: bool,
}

#[derive(Clone, Debug, Serialize)]
pub struct Board {
    pub shots: Vec<Shot>,
    /// Sunk ships only (every ship once the game is over).
    pub sunk: Vec<SunkShip>,
    pub afloat: usize,
    pub ready: bool,
}

fn public_board(state: &State, pid: &str) -> Board {
    let side = &state.sides[pid];
    let reveal = state.phase == Phase::Over;
    Board {
        shots: side.shots.clone(),
        sunk: side
            .ships
            .iter()
            .filter(|s| reveal || side.sunk(s))
            .map(|s| SunkShip { name: s.name.clone(), cells: s.cells(), sunk: side.sunk(s) })
            .collect(),
        afloat: side.afloat(),
        ready: side.ready,
    }
}

#[derive(Clone, Debug, Serialize)]
pub struct Public {
    pub phase: Phase,
    pub order: Vec<String>,
    pub turn: String,
    pub boards: BTreeMap<String, Board>,
    pub last: Option<Last>,
    pub winner: Option<String>,
    pub round: u32,
}

#[derive(Clone, Debug, Serialize)]
pub struct FleetShip {
    #[serde(flatten)]
    pub ship: Ship,
    pub cells: Vec<[i32; 2]>,
    pub sunk: bool,
}

#[derive(Clone, Debug, Serialize)]
pub struct Mine {
    pub me: String,
    pub opp: String,
    pub fleet: Vec<FleetShip>,
    pub incoming: Vec<Shot>,
    pub ready: bool,
    pub buzz: u32,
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

export_game!(Battleship);

#[cfg(test)]
mod tests {
    use super::*;
    use couchlink_core::{json_action, json_private_view, json_public_view, json_setup, players};
    use serde_json::{json, Value};

    fn act(s: &mut State, pid: &str, a: Value) {
        Battleship::action(s, pid, serde_json::from_value(a).unwrap());
    }

    fn fresh() -> State {
        Battleship::setup(&players(2), 42)
    }

    #[test]
    fn random_fleets_are_legal() {
        let mut rng = Rng::new(1);
        for _ in 0..500 {
            let f = random_fleet(&mut rng);
            assert_eq!(f.len(), 5);
            assert!(fleet_valid(&f));
        }
    }

    #[test]
    fn starts_in_placement() {
        assert_eq!(fresh().phase, Phase::Place);
    }

    #[test]
    fn off_board_move_is_ignored() {
        let mut s = fresh();
        let before = s.sides["a"].ships.clone();
        act(&mut s, "a", json!({"type": "move", "ship": "carrier", "r": 0, "c": 8, "dir": "h"}));
        assert_eq!(s.sides["a"].ships, before);
    }

    #[test]
    fn both_ready_starts_firing() {
        let mut s = fresh();
        act(&mut s, "a", json!({"type": "ready"}));
        assert_eq!(s.phase, Phase::Place);
        act(&mut s, "b", json!({"type": "ready"}));
        assert_eq!(s.phase, Phase::Fire);
    }

    fn firing() -> State {
        let mut s = fresh();
        act(&mut s, "a", json!({"type": "ready"}));
        act(&mut s, "b", json!({"type": "ready"}));
        s
    }

    #[test]
    fn tv_never_sees_unsunk_ships() {
        let s = firing();
        let v = serde_json::to_value(Battleship::public_view(&s)).unwrap();
        assert_eq!(v["boards"]["b"]["sunk"].as_array().unwrap().len(), 0);
        assert!(v.get("fleet").is_none());
        let text = v.to_string();
        assert!(!text.contains("\"ships\""));
    }

    #[test]
    fn phone_sees_only_its_own_fleet() {
        let s = firing();
        let v = serde_json::to_value(Battleship::private_view(&s, "a")).unwrap();
        assert_eq!(v["fleet"].as_array().unwrap().len(), 5);
        assert_eq!(v["me"], "a");
        assert_eq!(v["opp"], "b");
        let a_ship = &s.sides["a"].ships[0];
        assert_eq!(v["fleet"][0]["r"], a_ship.r);
        assert!(v.get("spectator").is_none());
        let spect = serde_json::to_value(Battleship::private_view(&s, "zz")).unwrap();
        assert_eq!(spect["spectator"], true);
        assert!(spect.get("fleet").is_none());
    }

    #[test]
    fn out_of_turn_shot_is_ignored() {
        let mut s = firing();
        act(&mut s, "b", json!({"type": "fire", "r": 0, "c": 0}));
        assert!(s.sides["a"].shots.is_empty());
    }

    #[test]
    fn full_game_then_rematch() {
        let mut s = firing();
        let targets: Vec<[i32; 2]> = s.sides["b"].ships.iter().flat_map(|x| x.cells()).collect();
        let a_cells: Vec<[i32; 2]> = s.sides["a"].ships.iter().flat_map(|x| x.cells()).collect();
        let mut misses = (0..100).map(|k| [k / 10, k % 10]).filter(|x| !a_cells.contains(x));
        for [r, c] in targets {
            if s.phase != Phase::Fire {
                break;
            }
            act(&mut s, "a", json!({"type": "fire", "r": r, "c": c}));
            if s.phase == Phase::Fire {
                let [mr, mc] = misses.next().unwrap();
                act(&mut s, "b", json!({"type": "fire", "r": mr, "c": mc}));
            }
        }
        assert_eq!(s.phase, Phase::Over);
        assert_eq!(s.winner.as_deref(), Some("a"));
        assert!(s.sides["b"].buzz > 0);
        let v = serde_json::to_value(Battleship::public_view(&s)).unwrap();
        assert_eq!(v["boards"]["b"]["sunk"].as_array().unwrap().len(), 5, "fleets revealed at the end");

        act(&mut s, "b", json!({"type": "rematch"}));
        assert_eq!(s.phase, Phase::Place);
        assert_eq!(s.order[0], "b", "other player starts the rematch");
        assert_eq!(s.round, 2);
    }

    #[test]
    fn repeat_shot_is_ignored() {
        let mut s = firing();
        act(&mut s, "a", json!({"type": "fire", "r": 0, "c": 0}));
        act(&mut s, "b", json!({"type": "fire", "r": 0, "c": 0}));
        let n = s.sides["b"].shots.len();
        act(&mut s, "a", json!({"type": "fire", "r": 0, "c": 0}));
        assert_eq!(s.sides["b"].shots.len(), n);
        assert_eq!(s.order[s.turn], "a");
    }

    #[test]
    fn bots_play_a_whole_game() {
        for seed in 0..20 {
            let mut s = Battleship::setup(&players(2), seed);
            let pids = s.order.clone();
            let steps = couchlink_core::bot_playout::<Battleship>(&mut s, &pids, 1000);
            assert_eq!(s.phase, Phase::Over, "seed {seed}");
            assert!(steps <= 2 + 200);
            // A hunting bot needs far fewer than 100 shots per side on average.
            assert!(s.sides.values().map(|x| x.shots.len()).max().unwrap() < 100);
        }
    }

    #[test]
    fn bot_waits_for_its_turn() {
        let mut s = firing();
        let json = serde_json::to_string(&s).unwrap();
        assert!(couchlink_core::json_bot_step::<Battleship>(&json, "b").unwrap().is_none());
        assert!(Battleship::bot(&mut s, "a").is_some());
    }

    #[test]
    fn json_bridge_round_trip() {
        let st = json_setup::<Battleship>(r#"[{"pid":"a","name":"A","color":"blue"},{"pid":"b"}]"#, 9).unwrap();
        let st = json_action::<Battleship>(&st, "a", r#"{"type":"ready"}"#).unwrap();
        assert!(json_action::<Battleship>(&st, "a", r#"{"type":"nonsense"}"#).is_err());
        let pv: Value = serde_json::from_str(&json_public_view::<Battleship>(&st).unwrap()).unwrap();
        assert_eq!(pv["boards"]["a"]["ready"], true);
        let me: Value = serde_json::from_str(&json_private_view::<Battleship>(&st, "b").unwrap()).unwrap();
        assert_eq!(me["ready"], false);
    }
}
