use super::*;
use couchlink_core::{json_action, json_private_view, json_public_view, json_setup, players};
use serde_json::{json, Value};

fn act(s: &mut State, pid: &str, a: Value) {
    Catan::action(s, pid, serde_json::from_value(a).unwrap());
}

fn fresh(n: usize) -> State {
    Catan::setup(&players(n), 42)
}

fn pid(s: &State, p: usize) -> String {
    s.order[p].clone()
}

fn total_cards(s: &State) -> u32 {
    s.bank.iter().map(|&x| x as u32).sum::<u32>() + s.seats.iter().map(|x| x.cards()).sum::<u32>()
}

/// Plays the opening: each player takes the first legal spot.
fn finish_setup(s: &mut State) {
    while matches!(s.phase, Phase::SetupSettlement | Phase::SetupRoad) {
        let p = s.turn;
        let who = pid(s, p);
        if s.phase == Phase::SetupSettlement {
            let v = s.legal_settlements(p)[0];
            act(s, &who, json!({"type": "settlement", "vertex": v}));
        } else {
            let e = s.legal_roads(p)[0];
            act(s, &who, json!({"type": "road", "edge": e}));
        }
    }
}

/// Puts a game straight into the main phase for player 0 with a hand.
fn main_phase(n: usize, res: [u8; 5]) -> State {
    let mut s = fresh(n);
    finish_setup(&mut s);
    s.phase = Phase::Main;
    give(&mut s, 0, res);
    s
}

fn give(s: &mut State, p: usize, res: [u8; 5]) {
    // move cards from the bank so totals stay consistent
    for i in 0..5 {
        let back = s.seats[p].res[i];
        s.bank[i] += back;
        s.seats[p].res[i] = 0;
        assert!(s.bank[i] >= res[i]);
        s.bank[i] -= res[i];
        s.seats[p].res[i] = res[i];
    }
}

// ------------------------------------------------------------- geometry

#[test]
fn geometry_has_the_classic_counts() {
    let g = geo();
    assert_eq!(g.hex_xy.len(), 19);
    assert_eq!(g.vert_xy.len(), 54);
    assert_eq!(g.edges.len(), 72);
    assert_eq!(g.coast.len(), 30);
    for v in 0..54 {
        assert!((2..=3).contains(&g.vert_adj[v].len()));
        assert!((1..=3).contains(&g.vert_hexes[v].len()));
    }
    // coast is a closed walk of distinct edges
    let mut c = g.coast.clone();
    c.sort();
    c.dedup();
    assert_eq!(c.len(), 30);
    for w in g.coast.windows(2) {
        let [a, b] = g.edges[w[0]];
        let [x, y] = g.edges[w[1]];
        assert!(a == x || a == y || b == x || b == y, "coast edges must be consecutive");
    }
}

#[test]
fn boards_are_legal() {
    let mut rng = Rng::new(5);
    let g = geo();
    for _ in 0..300 {
        let (hexes, ports, robber) = random_board(&mut rng);
        assert_eq!(hexes.iter().filter(|h| h.terrain == DESERT).count(), 1);
        assert_eq!(hexes[robber].terrain, DESERT);
        assert_eq!(hexes[robber].num, 0);
        let mut nums: Vec<u8> = hexes.iter().filter(|h| h.num > 0).map(|h| h.num).collect();
        nums.sort();
        assert_eq!(nums, NUMBER_BAG.to_vec());
        assert!(red_numbers_apart(&hexes));
        assert_eq!(ports.len(), 9);
        assert_eq!(ports.iter().filter(|p| p.kind == GENERIC).count(), 4);
        // no two harbours share a corner
        let mut vs: Vec<usize> = ports.iter().flat_map(|p| g.edges[p.edge]).collect();
        vs.sort();
        vs.dedup();
        assert_eq!(vs.len(), 18);
    }
}

// ---------------------------------------------------------------- setup

#[test]
fn setup_snakes_and_pays_the_second_settlement() {
    let mut s = fresh(3);
    let mut turns = vec![];
    let mut second = None;
    while matches!(s.phase, Phase::SetupSettlement | Phase::SetupRoad) {
        if s.phase == Phase::SetupSettlement {
            turns.push(s.turn);
            if s.setup_step == 3 {
                second = Some(s.turn);
            }
        }
        let p = s.turn;
        let who = pid(&s, p);
        if s.phase == Phase::SetupSettlement {
            let v = s.legal_settlements(p)[0];
            act(&mut s, &who, json!({"type": "settlement", "vertex": v}));
        } else {
            let e = s.legal_roads(p)[0];
            act(&mut s, &who, json!({"type": "road", "edge": e}));
        }
    }
    assert_eq!(turns, vec![0, 1, 2, 2, 1, 0]);
    assert_eq!(second, Some(2));
    assert_eq!(s.phase, Phase::Roll);
    assert_eq!(s.turn, 0);
    for p in 0..3 {
        assert_eq!(s.public_vp(p), 2);
        assert_eq!(s.roads_left(p), ROADS - 2);
        assert!(s.seats[p].cards() <= 3);
    }
    assert_eq!(total_cards(&s), 95);
}

#[test]
fn setup_rejects_bad_spots_and_out_of_turn() {
    let mut s = fresh(3);
    act(&mut s, "b", json!({"type": "settlement", "vertex": 10}));
    assert!(s.buildings.iter().all(|b| b.is_none()), "not b's turn");
    act(&mut s, "a", json!({"type": "settlement", "vertex": 999}));
    assert!(s.buildings.iter().all(|b| b.is_none()));
    act(&mut s, "a", json!({"type": "road", "edge": 0}));
    assert!(s.roads.iter().all(|r| r.is_none()), "settlement first");
    act(&mut s, "a", json!({"type": "settlement", "vertex": 10}));
    assert_eq!(s.phase, Phase::SetupRoad);
    // a road away from the new settlement
    let far = (0..72).find(|&e| !geo().edges[e].contains(&10)).unwrap();
    act(&mut s, "a", json!({"type": "road", "edge": far}));
    assert!(s.roads.iter().all(|r| r.is_none()));
    let e = geo().vert_edges[10][0];
    act(&mut s, "a", json!({"type": "road", "edge": e}));
    assert_eq!(s.turn, 1);
    // distance rule: b may not settle next to a
    let near = geo().vert_adj[10][0];
    act(&mut s, "b", json!({"type": "settlement", "vertex": near}));
    assert!(s.buildings[near].is_none());
    act(&mut s, "b", json!({"type": "settlement", "vertex": 10}));
    assert_eq!(s.buildings[10].unwrap().owner, 0);
}

// ---------------------------------------------------------- rolling

#[test]
fn rolling_produces_for_adjacent_buildings() {
    let mut s = fresh(3);
    finish_setup(&mut s);
    let before: Vec<[u8; 5]> = s.seats.iter().map(|x| x.res).collect();
    // keep rolling until a non-7
    loop {
        act(&mut s, "a", json!({"type": "roll"}));
        let r = s.roll.clone().unwrap();
        if r.sum != 7 {
            assert_eq!(s.phase, Phase::Main);
            // expected gains
            let g = geo();
            let mut want = vec![[0u8; 5]; 3];
            for h in 0..19 {
                if s.hexes[h].num == r.sum && h != s.robber {
                    for &v in &g.hex_verts[h] {
                        if let Some(b) = s.buildings[v] {
                            want[b.owner][s.hexes[h].terrain as usize] += if b.city { 2 } else { 1 };
                        }
                    }
                }
            }
            for p in 0..3 {
                for i in 0..5 {
                    assert_eq!(s.seats[p].res[i], before[p][i] + want[p][i]);
                }
                assert_eq!(r.gains[p], want[p].iter().map(|&x| x as u32).sum::<u32>());
            }
            break;
        }
        // a 7 with tiny hands goes straight to the robber; reset and retry
        assert_eq!(s.phase, Phase::Robber);
        s.phase = Phase::Roll;
    }
    assert_eq!(total_cards(&s), 95);
}

#[test]
fn bank_shortage_gives_nothing_to_several_players() {
    let mut s = main_phase(3, [0; 5]);
    // find a producing hex with buildings of two different players, or make one
    let g = geo();
    let h = (0..19).find(|&h| s.hexes[h].terrain != DESERT).unwrap();
    let vs = g.hex_verts[h];
    for v in 0..54 {
        s.buildings[v] = None;
    }
    s.buildings[vs[0]] = Some(Building { owner: 0, city: true });
    s.buildings[vs[3]] = Some(Building { owner: 1, city: false });
    let r = s.hexes[h].terrain as usize;
    s.robber = (0..19).find(|&x| x != h).unwrap();
    // only 2 left in the bank: 3 owed between two players -> nobody gets it
    let keep = s.bank[r];
    s.bank[r] = 2;
    s.seats[2].res[r] += keep - 2;
    let (_, want) = s.produce(s.hexes[h].num);
    assert_eq!(want[0][r], 0);
    assert_eq!(want[1][r], 0);
    // a single player owed takes what is left
    s.buildings[vs[3]] = None;
    s.bank[r] = 1;
    s.seats[2].res[r] += 1;
    let (_, want) = s.produce(s.hexes[h].num);
    assert_eq!(want[0][r], 1);
    assert_eq!(s.bank[r], 0);
}

#[test]
fn seven_makes_big_hands_discard_then_robber_and_steal() {
    let mut s = fresh(3);
    finish_setup(&mut s);
    give(&mut s, 0, [2, 2, 2, 2, 1]); // 9 -> discard 4
    give(&mut s, 1, [1, 1, 1, 1, 1]); // 5 -> keeps
    give(&mut s, 2, [8, 0, 0, 0, 0]); // 8 -> discard 4
    // force a 7 by trying seeds
    let base = s.clone();
    let mut found = None;
    for k in 0..200u64 {
        let mut t = base.clone();
        t.rng = Rng::new(k);
        act(&mut t, "a", json!({"type": "roll"}));
        if t.roll.as_ref().unwrap().sum == 7 {
            found = Some(t);
            break;
        }
    }
    let mut s = found.expect("some seed rolls 7");
    assert_eq!(s.phase, Phase::Discard);
    assert_eq!(s.seats[0].owe, 4);
    assert_eq!(s.seats[1].owe, 0);
    assert_eq!(s.seats[2].owe, 4);
    assert!(s.seats[2].buzz > 0);
    // robber can't move yet
    let h = (s.robber + 1) % 19;
    act(&mut s, "a", json!({"type": "robber", "hex": h}));
    assert_eq!(s.phase, Phase::Discard);
    // wrong amount, cards not held
    act(&mut s, "c", json!({"type": "discard", "res": [3, 0, 0, 0, 0]}));
    assert_eq!(s.seats[2].owe, 4);
    act(&mut s, "c", json!({"type": "discard", "res": [0, 4, 0, 0, 0]}));
    assert_eq!(s.seats[2].owe, 4);
    act(&mut s, "b", json!({"type": "discard", "res": [1, 0, 0, 0, 0]}));
    assert_eq!(s.seats[1].cards(), 5);
    act(&mut s, "c", json!({"type": "discard", "res": [4, 0, 0, 0, 0]}));
    assert_eq!(s.seats[2].cards(), 4);
    assert_eq!(s.phase, Phase::Discard);
    act(&mut s, "a", json!({"type": "discard", "res": [1, 1, 1, 1, 0]}));
    assert_eq!(s.phase, Phase::Robber);
    // can't leave the robber where it is
    let at = s.robber;
    act(&mut s, "a", json!({"type": "robber", "hex": at}));
    assert_eq!(s.phase, Phase::Robber);
    // move it onto a hex where b has a building
    let bv = s.buildings.iter().position(|b| matches!(b, Some(x) if x.owner == 1)).unwrap();
    let hex = *geo().vert_hexes[bv].iter().find(|&&h| h != at).unwrap();
    let victims = s.victims(0, hex);
    assert!(victims.contains(&1));
    let buzz = s.seats[1].buzz;
    act(&mut s, "a", json!({"type": "robber", "hex": hex}));
    assert_eq!(s.robber, hex);
    if victims.len() > 1 {
        assert_eq!(s.phase, Phase::Steal);
        act(&mut s, "a", json!({"type": "steal", "victim": "b"}));
    }
    assert_eq!(s.phase, Phase::Main);
    assert_eq!(s.seats[1].buzz, buzz + 1);
    assert_eq!(s.seats[1].cards(), 4);
    assert_eq!(s.seats[0].cards(), 6);
    assert!(s.seats[1].note.as_ref().unwrap().text.contains("stole"));
    assert_eq!(total_cards(&s), 95);
}

// ---------------------------------------------------------- building

#[test]
fn building_costs_and_legality() {
    let mut s = main_phase(3, [0; 5]);
    let road = s.legal_roads(0)[0];
    act(&mut s, "a", json!({"type": "road", "edge": road}));
    assert!(s.roads[road].is_none(), "can't afford");
    give(&mut s, 0, [1, 1, 0, 0, 0]);
    act(&mut s, "b", json!({"type": "road", "edge": road}));
    assert!(s.roads[road].is_none(), "not b's turn");
    let illegal = (0..72).find(|&e| !s.road_ok(0, e) && s.roads[e].is_none()).unwrap();
    act(&mut s, "a", json!({"type": "road", "edge": illegal}));
    assert!(s.roads[illegal].is_none());
    act(&mut s, "a", json!({"type": "road", "edge": road}));
    assert_eq!(s.roads[road], Some(0));
    assert_eq!(s.seats[0].cards(), 0);

    // city on own settlement
    give(&mut s, 0, [0, 0, 0, 2, 3]);
    let mine = s.legal_cities(0)[0];
    let theirs = s.buildings.iter().position(|b| matches!(b, Some(x) if x.owner == 1)).unwrap();
    act(&mut s, "a", json!({"type": "city", "vertex": theirs}));
    assert!(!s.buildings[theirs].unwrap().city);
    act(&mut s, "a", json!({"type": "city", "vertex": mine}));
    assert!(s.buildings[mine].unwrap().city);
    assert_eq!(s.public_vp(0), 3);
    assert_eq!(s.settlements_left(0), SETTLEMENTS - 1);
    assert_eq!(s.cities_left(0), CITIES - 1);

    // settlements need a road and the distance rule
    give(&mut s, 0, [1, 1, 1, 1, 0]);
    let spots = s.legal_settlements(0);
    for v in &spots {
        assert!(s.spacing_ok(*v));
        assert!(geo().vert_edges[*v].iter().any(|&e| s.roads[e] == Some(0)));
    }
    let bad = (0..54).find(|v| !spots.contains(v) && s.buildings[*v].is_none()).unwrap();
    act(&mut s, "a", json!({"type": "settlement", "vertex": bad}));
    assert!(s.buildings[bad].is_none());
    assert_eq!(total_cards(&s), 95);
}

#[test]
fn bank_trade_uses_harbours() {
    let mut s = main_phase(3, [4, 0, 0, 0, 0]);
    act(&mut s, "a", json!({"type": "bank", "give": 0, "get": 0}));
    assert_eq!(s.seats[0].res[0], 4);
    act(&mut s, "a", json!({"type": "bank", "give": 0, "get": 4}));
    let rate = 4 - s.seats[0].res[0];
    assert_eq!(rate, s.rates(0)[0]);
    assert_eq!(s.seats[0].res[4], 1);

    // give player 0 a 2:1 wheat harbour
    let mut s = main_phase(3, [0, 0, 0, 2, 0]);
    s.buildings = vec![None; 54];
    let port = s.ports.iter().find(|p| p.kind == 3).copied().unwrap();
    let v = geo().edges[port.edge][0];
    s.buildings[v] = Some(Building { owner: 0, city: false });
    assert_eq!(s.rates(0)[3], 2);
    act(&mut s, "a", json!({"type": "bank", "give": 3, "get": 1}));
    assert_eq!(s.seats[0].res, [0, 1, 0, 0, 0]);
    let generic = s.ports.iter().find(|p| p.kind == GENERIC).copied().unwrap();
    s.buildings[geo().edges[generic.edge][1]] = Some(Building { owner: 0, city: false });
    assert_eq!(s.rates(0), [3, 3, 3, 2, 3]);
}

#[test]
fn player_trade_offer_accept_decline() {
    let mut s = main_phase(3, [2, 0, 0, 0, 0]);
    give(&mut s, 1, [0, 0, 0, 0, 1]);
    give(&mut s, 2, [0, 0, 0, 0, 0]);
    // invalid: gift, overlap, not held, not my turn
    act(&mut s, "a", json!({"type": "offer", "give": [1,0,0,0,0], "get": [0,0,0,0,0]}));
    assert!(s.offer.is_none());
    act(&mut s, "a", json!({"type": "offer", "give": [1,0,0,0,0], "get": [1,0,0,0,0]}));
    assert!(s.offer.is_none());
    act(&mut s, "a", json!({"type": "offer", "give": [3,0,0,0,0], "get": [0,0,0,0,1]}));
    assert!(s.offer.is_none());
    act(&mut s, "b", json!({"type": "offer", "give": [0,0,0,0,1], "get": [1,0,0,0,0]}));
    assert!(s.offer.is_none());
    act(&mut s, "a", json!({"type": "offer", "give": [2,0,0,0,0], "get": [0,0,0,0,1], "to": "b"}));
    assert!(s.offer.is_some());
    // c is not the target
    act(&mut s, "c", json!({"type": "accept"}));
    assert_eq!(s.seats[0].res[0], 2);
    // the phones: b sees it, c does not; the main screen only sees that a trade is open
    let pb = serde_json::to_value(Catan::private_view(&s, "b")).unwrap();
    assert_eq!(pb["offer"]["can_accept"], true);
    let pc = serde_json::to_value(Catan::private_view(&s, "c")).unwrap();
    assert!(pc["offer"].is_null());
    let tv = serde_json::to_value(Catan::public_view(&s)).unwrap();
    assert_eq!(tv["trading"], true);
    assert!(tv.get("offer").is_none());
    act(&mut s, "b", json!({"type": "accept"}));
    assert!(s.offer.is_none());
    assert_eq!(s.seats[0].res, [0, 0, 0, 0, 1]);
    assert_eq!(s.seats[1].res, [2, 0, 0, 0, 0]);

    // open offer, declined by everyone, then cancelled
    act(&mut s, "a", json!({"type": "offer", "give": [0,0,0,0,1], "get": [0,1,0,0,0]}));
    act(&mut s, "b", json!({"type": "decline"}));
    act(&mut s, "b", json!({"type": "accept"}));
    assert_eq!(s.seats[0].res[4], 1, "declined players can't accept");
    act(&mut s, "c", json!({"type": "accept"}));
    assert_eq!(s.seats[0].res[4], 1, "c has no brick");
    act(&mut s, "a", json!({"type": "cancel_offer"}));
    assert!(s.offer.is_none());
    // ending the turn closes offers
    act(&mut s, "a", json!({"type": "offer", "give": [0,0,0,0,1], "get": [0,1,0,0,0]}));
    act(&mut s, "a", json!({"type": "end_turn"}));
    assert!(s.offer.is_none());
    assert_eq!(s.turn, 1);
    assert_eq!(s.phase, Phase::Roll);
}

// ------------------------------------------------- development cards

#[test]
fn dev_cards_wait_a_turn_and_one_per_turn() {
    let mut s = main_phase(3, [0, 0, 3, 3, 3]);
    s.deck = vec![Dev::Knight, Dev::Monopoly, Dev::Knight];
    act(&mut s, "a", json!({"type": "buy_dev"}));
    act(&mut s, "a", json!({"type": "buy_dev"}));
    assert_eq!(s.seats[0].fresh, vec![Dev::Knight, Dev::Monopoly]);
    act(&mut s, "a", json!({"type": "knight"}));
    assert_eq!(s.phase, Phase::Main, "bought this turn");
    // next own turn
    for p in ["a", "b", "c"] {
        if s.phase == Phase::Roll {
            s.phase = Phase::Main;
        }
        act(&mut s, p, json!({"type": "end_turn"}));
    }
    assert_eq!(s.turn, 0);
    assert_eq!(s.seats[0].devs, vec![Dev::Knight, Dev::Monopoly]);
    // knight before rolling, then back to the roll
    act(&mut s, "a", json!({"type": "knight"}));
    assert_eq!(s.phase, Phase::Robber);
    assert_eq!(s.seats[0].knights, 1);
    let to = (s.robber + 1) % 19;
    act(&mut s, "a", json!({"type": "robber", "hex": to}));
    if s.phase == Phase::Steal {
        let v = s.steal_from[0];
        let who = pid(&s, v);
        act(&mut s, "a", json!({"type": "steal", "victim": who}));
    }
    assert_eq!(s.phase, Phase::Roll);
    s.phase = Phase::Main;
    // only one card per turn
    give(&mut s, 1, [0, 0, 0, 2, 0]);
    act(&mut s, "a", json!({"type": "monopoly", "res": 3}));
    assert_eq!(s.seats[0].devs, vec![Dev::Monopoly]);
}

#[test]
fn monopoly_plenty_and_road_building() {
    let mut s = main_phase(3, [0; 5]);
    s.seats[0].devs = vec![Dev::Monopoly];
    give(&mut s, 1, [0, 0, 0, 3, 0]);
    give(&mut s, 2, [0, 0, 0, 1, 2]);
    let buzz = s.seats[1].buzz;
    act(&mut s, "a", json!({"type": "monopoly", "res": 3}));
    assert_eq!(s.seats[0].res[3], 4);
    assert_eq!(s.seats[1].res[3], 0);
    assert_eq!(s.seats[2].res, [0, 0, 0, 0, 2]);
    assert_eq!(s.seats[1].buzz, buzz + 1);

    s.dev_played = false;
    s.seats[0].devs = vec![Dev::Plenty];
    act(&mut s, "a", json!({"type": "plenty", "a": 4, "b": 4}));
    assert_eq!(s.seats[0].res[4], 2);

    s.dev_played = false;
    s.seats[0].devs = vec![Dev::RoadBuilding];
    let roads = s.roads_left(0);
    act(&mut s, "a", json!({"type": "road_building"}));
    assert_eq!(s.phase, Phase::RoadBuilding);
    let e = s.legal_roads(0)[0];
    act(&mut s, "a", json!({"type": "road", "edge": e}));
    let e = s.legal_roads(0)[0];
    act(&mut s, "a", json!({"type": "road", "edge": e}));
    assert_eq!(s.phase, Phase::Main);
    assert_eq!(s.roads_left(0), roads - 2);
    assert_eq!(total_cards(&s), 95);
}

#[test]
fn largest_army_needs_three_and_more_than_holder() {
    let mut s = main_phase(3, [0; 5]);
    s.seats[1].knights = 3;
    s.army = Some(1);
    s.seats[0].knights = 2;
    s.seats[0].devs = vec![Dev::Knight];
    act(&mut s, "a", json!({"type": "knight"}));
    assert_eq!(s.seats[0].knights, 3);
    assert_eq!(s.army, Some(1), "a tie keeps the holder");
    s.seats[0].knights = 3;
    s.update_army(0);
    s.seats[0].knights = 4;
    s.update_army(0);
    assert_eq!(s.army, Some(0));
    assert_eq!(s.public_vp(0), 2 + 2);
}

#[test]
fn longest_road_is_awarded_and_broken() {
    let mut s = fresh(3);
    // a straight trail along the top coast for player 0
    let g = geo();
    let trail: Vec<usize> = g.coast[0..7].to_vec();
    for &e in &trail[0..4] {
        s.roads[e] = Some(0);
    }
    s.phase = Phase::Main;
    assert_eq!(s.road_length(0), 4);
    s.update_longest();
    assert_eq!(s.longest, None);
    s.roads[trail[4]] = Some(0);
    s.update_longest();
    assert_eq!(s.longest, Some(0));
    assert_eq!(s.road_length(0), 5);
    // player 1 settles in the middle of it: 5 -> 2 + 3
    let shared = g.edges[trail[2]].iter().copied().find(|v| g.edges[trail[3]].contains(v)).unwrap();
    s.buildings[shared] = Some(Building { owner: 1, city: false });
    assert_eq!(s.road_length(0), 3);
    s.update_longest();
    assert_eq!(s.longest, None);
    // own buildings don't break a road
    s.buildings[shared] = Some(Building { owner: 0, city: false });
    assert_eq!(s.road_length(0), 5);
}

#[test]
fn road_length_handles_branches_and_loops() {
    let mut s = fresh(3);
    let g = geo();
    // ring around hex 9 (the centre): 6 roads
    let hv = g.hex_verts[9];
    for i in 0..6 {
        let (a, b) = (hv[i].min(hv[(i + 1) % 6]), hv[i].max(hv[(i + 1) % 6]));
        let e = g.edges.iter().position(|&x| x == [a, b]).unwrap();
        s.roads[e] = Some(0);
    }
    assert_eq!(s.road_length(0), 6);
    // plus a spur
    let spur = g.vert_edges[hv[0]].iter().copied().find(|&e| s.roads[e].is_none()).unwrap();
    s.roads[spur] = Some(0);
    assert_eq!(s.road_length(0), 7);
}

#[test]
fn reaching_ten_points_wins_and_rematch_resets() {
    let mut s = main_phase(3, [0, 0, 0, 2, 3]);
    s.seats[0].devs = vec![Dev::Victory; 5];
    s.longest = Some(0);
    // 2 settlements + 2 longest + 5 VP cards = 9; a city makes 10
    assert_eq!(s.total_vp(0), 9);
    assert_eq!(s.public_vp(0), 4, "VP cards stay hidden");
    let v = s.legal_cities(0)[0];
    act(&mut s, "a", json!({"type": "city", "vertex": v}));
    assert_eq!(s.phase, Phase::Over);
    assert_eq!(s.winner, Some(0));
    let tv = serde_json::to_value(Catan::public_view(&s)).unwrap();
    assert_eq!(tv["players"][0]["vp"], 10);
    assert_eq!(tv["players"][0]["vp_cards"], 5);
    act(&mut s, "b", json!({"type": "end_turn"}));
    assert_eq!(s.phase, Phase::Over);
    act(&mut s, "c", json!({"type": "rematch"}));
    assert_eq!(s.phase, Phase::SetupSettlement);
    assert_eq!(s.round, 2);
    assert_eq!(s.order, vec!["b", "c", "a"]);
    assert!(s.buildings.iter().all(|b| b.is_none()));
    assert_eq!(s.bank, [19; 5]);
    assert_eq!(s.deck.len(), 25);
}

#[test]
fn unseated_and_illegal_actions_change_nothing() {
    let mut s = main_phase(3, [1, 1, 1, 1, 1]);
    let before = serde_json::to_string(&s).unwrap();
    act(&mut s, "zz", json!({"type": "end_turn"}));
    act(&mut s, "b", json!({"type": "end_turn"}));
    act(&mut s, "a", json!({"type": "roll"}));
    act(&mut s, "a", json!({"type": "discard", "res": [1, 0, 0, 0, 0]}));
    act(&mut s, "a", json!({"type": "robber", "hex": 3}));
    act(&mut s, "a", json!({"type": "steal", "victim": "b"}));
    act(&mut s, "a", json!({"type": "knight"}));
    act(&mut s, "a", json!({"type": "bank", "give": 0, "get": 1}));
    act(&mut s, "a", json!({"type": "plenty", "a": 9, "b": 0}));
    act(&mut s, "a", json!({"type": "rematch"}));
    act(&mut s, "a", json!({"type": "aim", "what": "castle"}));
    act(&mut s, "b", json!({"type": "aim", "what": "road"}));
    act(&mut s, "a", json!({"type": "road", "edge": 9999}));
    act(&mut s, "a", json!({"type": "city", "vertex": 9999}));
    assert_eq!(serde_json::to_string(&s).unwrap(), before);
}

// --------------------------------------------------------------- views

#[test]
fn tv_view_holds_no_hidden_information() {
    let mut s = main_phase(4, [3, 1, 4, 1, 5]);
    s.seats[1].devs = vec![Dev::Victory, Dev::Monopoly];
    s.seats[2].fresh = vec![Dev::Plenty];
    act(&mut s, "a", json!({"type": "offer", "give": [1,0,0,0,0], "get": [0,0,0,1,0], "to": "c"}));
    s.seats[1].note = Some(Note { seq: 1, text: "SECRET".into() });
    let v = serde_json::to_value(Catan::public_view(&s)).unwrap();
    let text = v.to_string();
    for word in ["\"res\"", "monopoly", "victory", "plenty", "SECRET", "\"give\"", "\"get\"", "\"deck_order\"", "rng", "gain", "note", "wood", "wheat", "\"rates\""] {
        assert!(!text.to_lowercase().contains(&word.to_lowercase()), "public view leaks {word}: {text}");
    }
    assert_eq!(v["players"][0]["cards"], 14);
    assert_eq!(v["players"][1]["devs"], 2);
    assert_eq!(v["players"][1]["vp"], 2, "VP cards not counted publicly");
    assert!(v["players"][1].get("vp_cards").is_none());
    assert_eq!(v["deck"], 25);
}

#[test]
fn phone_sees_only_its_own_hand() {
    let mut s = main_phase(3, [3, 1, 4, 1, 5]);
    s.seats[1].devs = vec![Dev::Victory];
    let a = serde_json::to_value(Catan::private_view(&s, "a")).unwrap();
    assert_eq!(a["me"], "a");
    assert_eq!(a["res"], json!([3, 1, 4, 1, 5]));
    assert!(a.get("spectator").is_none());
    assert_eq!(a["can"]["road"], true);
    assert!(!a["legal"]["roads"].as_array().unwrap().is_empty());
    let b = serde_json::to_value(Catan::private_view(&s, "b")).unwrap();
    assert_eq!(b["devs"][0]["kind"], "victory");
    assert_eq!(b["total_vp"], 3);
    assert_eq!(b["can"]["road"], false, "not b's turn");
    assert!(b["legal"]["roads"].as_array().unwrap().is_empty());
    assert!(!b.to_string().contains("[3,1,4,1,5]"));
    let z = serde_json::to_value(Catan::private_view(&s, "zz")).unwrap();
    assert_eq!(z["spectator"], true);
    assert!(z.get("res").is_none());
}

#[test]
fn aim_lights_up_spots_on_the_tv() {
    let mut s = main_phase(3, [1, 1, 0, 0, 0]);
    act(&mut s, "a", json!({"type": "aim", "what": "road"}));
    let v = serde_json::to_value(Catan::public_view(&s)).unwrap();
    assert_eq!(v["highlight"]["edges"].as_array().unwrap().len(), s.legal_roads(0).len());
    let e = s.legal_roads(0)[0];
    act(&mut s, "a", json!({"type": "aim", "what": "road", "spot": e}));
    assert_eq!(Catan::public_view(&s).highlight.spot, Some(e));
    act(&mut s, "a", json!({"type": "road", "edge": e}));
    assert!(s.aim.is_none());
}

#[test]
fn json_bridge_round_trip() {
    let st = json_setup::<Catan>(r#"[{"pid":"a","name":"A","color":"blue"},{"pid":"b"},{"pid":"c"}]"#, 9).unwrap();
    let s: State = serde_json::from_str(&st).unwrap();
    let v = s.legal_settlements(0)[0];
    let st = json_action::<Catan>(&st, "a", &format!(r#"{{"type":"settlement","vertex":{v}}}"#)).unwrap();
    assert!(json_action::<Catan>(&st, "a", r#"{"type":"nonsense"}"#).is_err());
    let pv: Value = serde_json::from_str(&json_public_view::<Catan>(&st).unwrap()).unwrap();
    assert_eq!(pv["phase"], "setup_road");
    assert_eq!(pv["buildings"][0]["v"], v);
    let me: Value = serde_json::from_str(&json_private_view::<Catan>(&st, "a").unwrap()).unwrap();
    assert_eq!(me["legal"]["roads"].as_array().unwrap().len(), geo().vert_edges[v].len());
    let back: State = serde_json::from_str(&st).unwrap();
    assert_eq!(serde_json::to_string(&back).unwrap(), st);
}

// ---------------------------------------------------- full simulation

/// A simple bot that only uses what its phone sees, through the JSON bridge
/// when `json` is set. Returns the action it would take, if any.
fn bot(view: &Value, phase: &str, me: &str) -> Option<Value> {
    let my_turn = view["turn"] == me;
    let res: Vec<u64> = view["res"].as_array().unwrap().iter().map(|x| x.as_u64().unwrap()).collect();
    let first = |k: &str| view["legal"][k].as_array().and_then(|a| a.first().cloned());
    if phase == "discard" {
        let owe = view["owe"].as_u64().unwrap();
        if owe == 0 {
            return None;
        }
        let mut d = [0u64; 5];
        let mut left = res.clone();
        for _ in 0..owe {
            let i = (0..5).max_by_key(|&i| left[i]).unwrap();
            left[i] -= 1;
            d[i] += 1;
        }
        return Some(json!({"type": "discard", "res": d}));
    }
    if let Some(o) = view["offer"].as_object() {
        if !my_turn && o["can_accept"] == true {
            return Some(json!({"type": if o["seq"].as_u64().unwrap() % 2 == 0 { "accept" } else { "decline" }}));
        }
    }
    if !my_turn {
        return None;
    }
    let can = |k: &str| view["can"][k] == true;
    match phase {
        "setup_settlement" => {
            let spots = view["legal"]["settlements"].as_array().unwrap();
            Some(json!({"type": "settlement", "vertex": spots[spots.len() / 2]}))
        }
        "setup_road" | "road_building" => Some(json!({"type": "road", "edge": first("roads")?})),
        "roll" => {
            let knight = view["devs"].as_array().unwrap().iter().any(|d| d["kind"] == "knight" && d["playable"] == true);
            Some(if knight { json!({"type": "knight"}) } else { json!({"type": "roll"}) })
        }
        "robber" => {
            let hexes = view["legal"]["robber"].as_array().unwrap();
            let victims = view["legal"]["robber_victims"].as_array().unwrap();
            let i = victims.iter().position(|v| !v.as_array().unwrap().is_empty()).unwrap_or(0);
            Some(json!({"type": "robber", "hex": hexes[i]}))
        }
        "steal" => Some(json!({"type": "steal", "victim": first("steal")?})),
        "main" => {
            if can("city") {
                return Some(json!({"type": "city", "vertex": first("cities")?}));
            }
            if can("settlement") {
                return Some(json!({"type": "settlement", "vertex": first("settlements")?}));
            }
            for d in view["devs"].as_array().unwrap() {
                if d["playable"] == true {
                    return Some(match d["kind"].as_str().unwrap() {
                        "knight" => json!({"type": "knight"}),
                        "road_building" => json!({"type": "road_building"}),
                        "plenty" => json!({"type": "plenty", "a": 3, "b": 4}),
                        _ => json!({"type": "monopoly", "res": 4}),
                    });
                }
            }
            if can("dev") && res[3] > 2 {
                return Some(json!({"type": "buy_dev"}));
            }
            let settle_spots = !view["legal"]["settlements"].as_array().unwrap().is_empty();
            if can("road") && (!settle_spots || res[0] > 1) {
                return Some(json!({"type": "road", "edge": first("roads")?}));
            }
            if can("dev") {
                return Some(json!({"type": "buy_dev"}));
            }
            // trade surplus with the bank for what is missing
            let rates: Vec<u64> = view["rates"].as_array().unwrap().iter().map(|x| x.as_u64().unwrap()).collect();
            let bank: Vec<u64> = view["bank"].as_array().unwrap().iter().map(|x| x.as_u64().unwrap()).collect();
            if let Some(give) = (0..5).find(|&i| res[i] >= rates[i] + 1) {
                if let Some(get) = (0..5).filter(|&i| i != give && bank[i] > 0).min_by_key(|&i| res[i]) {
                    if res[get] == 0 {
                        return Some(json!({"type": "bank", "give": give, "get": get}));
                    }
                }
            }
            // now and then ask the table for a trade
            if view["offer"].is_null() && view["turns"].as_u64().unwrap() % 3 == 0 {
                if let (Some(g), Some(w)) = ((0..5).find(|&i| res[i] >= 2), (0..5).find(|&i| res[i] == 0)) {
                    let mut give = [0; 5];
                    let mut get = [0; 5];
                    give[g] = 1;
                    get[w] = 1;
                    return Some(json!({"type": "offer", "give": give, "get": get}));
                }
            }
            Some(json!({"type": "end_turn"}))
        }
        _ => None,
    }
}

fn play_full_game(n: usize, seed: u64, json_bridge: bool) -> State {
    let ps = players(n);
    let mut st = json_setup::<Catan>(&serde_json::to_string(&ps).unwrap(), seed).unwrap();
    for _ in 0..30000 {
        let s: State = serde_json::from_str(&st).unwrap();
        assert_eq!(total_cards(&s), 95, "cards are conserved");
        if s.phase == Phase::Over {
            return s;
        }
        let phase = serde_json::to_value(s.phase).unwrap().as_str().unwrap().to_string();
        let mut moved = false;
        // the current player first, then anyone with something to do
        let mut who: Vec<String> = vec![s.order[s.turn].clone()];
        who.extend(s.order.iter().filter(|p| **p != s.order[s.turn]).cloned());
        for p in who {
            let view = serde_json::to_value(Catan::private_view(&s, &p)).unwrap();
            if let Some(a) = bot(&view, &phase, &p) {
                let next = if json_bridge {
                    json_action::<Catan>(&st, &p, &a.to_string()).unwrap()
                } else {
                    let mut t = s.clone();
                    act(&mut t, &p, a.clone());
                    serde_json::to_string(&t).unwrap()
                };
                if next != st {
                    st = next;
                    moved = true;
                    break;
                }
                // a refused offer reply is fine; anything else must move the game
                let kind = a["type"].as_str().unwrap();
                assert!(matches!(kind, "accept" | "decline"), "bot action {a} did nothing in {phase}");
            }
        }
        assert!(moved, "game stuck in {phase}");
    }
    panic!("no winner after many moves");
}

#[test]
fn full_games_reach_a_winner() {
    for (n, seed) in [(3, 1), (4, 2), (3, 3), (4, 4), (3, 5), (4, 6)] {
        let s = play_full_game(n, seed, false);
        let w = s.winner.unwrap();
        assert!(s.total_vp(w) >= WIN_VP);
        assert!(s.turns > 5);
        for p in 0..n {
            assert!(s.roads_left(p) <= ROADS);
            if p != w {
                assert!(s.total_vp(p) < WIN_VP + 2);
            }
        }
    }
}

#[test]
fn full_game_through_the_json_bridge() {
    let s = play_full_game(3, 11, true);
    assert!(s.winner.is_some());
}

// ---------------------------------------------------------------- bots

/// Bots-only games for 3 and 4 players reach 10 points.
#[test]
fn bots_play_whole_games() {
    for seed in 0..10u64 {
        let n = 3 + seed as usize % 2;
        let mut s = Catan::setup(&players(n), 700 + seed);
        let ps = s.order.clone();
        let steps = couchlink_core::bot_playout::<Catan>(&mut s, &ps, 20000);
        assert_eq!(total_cards(&s), 95, "cards are conserved");
        assert_eq!(s.phase, Phase::Over, "seed {seed}: no winner after {steps} steps, stuck in {:?}", s.phase);
        let w = s.winner.unwrap();
        assert!(s.total_vp(w) >= WIN_VP);
        eprintln!("seed {seed}: {n} players, {steps} steps, {} turns", s.turns);
        for p in &ps {
            assert!(Catan::bot(&mut s, p).is_none(), "bots rest at game over");
        }
    }
}

#[test]
fn bot_steps_always_change_the_state() {
    for seed in 0..4u64 {
        let mut s = Catan::setup(&players(3 + seed as usize % 2), 40 + seed);
        let ps = s.order.clone();
        for _ in 0..4000 {
            if s.phase == Phase::Over {
                break;
            }
            let mut acted = false;
            for pid in &ps {
                let mut t = s.clone();
                if let Some(a) = Catan::bot(&mut t, pid) {
                    let before = serde_json::to_string(&t).unwrap();
                    Catan::action(&mut t, pid, a.clone());
                    assert_ne!(before, serde_json::to_string(&t).unwrap(), "{pid}: {a:?} did nothing in {:?}", s.phase);
                    s = t;
                    acted = true;
                    break;
                }
            }
            assert!(acted, "nobody acts in {:?}", s.phase);
        }
    }
}

#[test]
fn bot_waits_when_it_has_nothing_to_do() {
    let mut s = fresh(3);
    assert!(Catan::bot(&mut s, "b").is_none());
    assert!(matches!(Catan::bot(&mut s, "a"), Some(Action::Settlement { .. })));
    assert!(Catan::bot(&mut s, "zz").is_none());
    let mut s = main_phase(3, [0; 5]);
    assert!(Catan::bot(&mut s, "b").is_none());
    assert!(matches!(Catan::bot(&mut s, "a"), Some(Action::EndTurn)));
}

#[test]
fn bot_builds_a_city_when_it_can() {
    let mut s = main_phase(3, [1, 1, 1, 2, 3]);
    let Some(Action::City { vertex }) = Catan::bot(&mut s, "a") else { panic!("no city") };
    assert!(s.legal_cities(0).contains(&vertex));
}

#[test]
fn bot_discards_moves_the_robber_off_itself_and_answers_offers() {
    let mut s = main_phase(3, [0; 5]);
    give(&mut s, 1, [4, 4, 0, 1, 1]);
    s.seats[1].owe = 5;
    s.phase = Phase::Discard;
    let Some(Action::Discard { res }) = Catan::bot(&mut s, "b") else { panic!("no discard") };
    assert_eq!(res.iter().map(|&x| x as u32).sum::<u32>(), 5);
    assert!(Catan::bot(&mut s, "c").is_none());

    s.seats[1].owe = 0;
    s.phase = Phase::Robber;
    let Some(Action::Robber { hex }) = Catan::bot(&mut s, "a") else { panic!("no robber") };
    assert_ne!(hex, s.robber);
    assert!(!geo().hex_verts[hex].iter().any(|&v| matches!(s.buildings[v], Some(b) if b.owner == 0)));

    s.phase = Phase::Main;
    // A one-for-one swap is not clearly good: declined.
    give(&mut s, 0, [0, 0, 2, 0, 0]);
    act(&mut s, "a", json!({"type": "offer", "give": [0, 0, 1, 0, 0], "get": [1, 0, 0, 0, 0]}));
    assert!(matches!(Catan::bot(&mut s, "b"), Some(Action::Decline)));
    // Two cards for one it can spare: accepted.
    act(&mut s, "a", json!({"type": "offer", "give": [0, 0, 2, 0, 0], "get": [1, 0, 0, 0, 0]}));
    assert!(matches!(Catan::bot(&mut s, "b"), Some(Action::Accept)));
}
