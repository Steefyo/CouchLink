use super::*;
use couchlink_core::{json_action, json_private_view, json_public_view, json_setup, players};
use serde_json::{json, Value};

fn act(s: &mut State, pid: &str, a: Value) {
    Triominos::action(s, pid, serde_json::from_value(a).unwrap());
}

fn fresh(n: usize) -> State {
    Triominos::setup(&players(n), 42)
}

/// A table where `a` is to move, holding the given racks, with a few tiles
/// left in the pool.
fn table(hands: &[(&str, Vec<Tile>)]) -> State {
    let mut s = fresh(hands.len());
    s.hands = hands.iter().map(|(p, h)| (p.to_string(), h.clone())).collect();
    s.pool.truncate(5);
    s.turn = 0;
    s
}

/// Puts a tile on cell (x, y) whose corners read g(corner), with no checks.
fn put(s: &mut State, x: i32, y: i32) {
    let cs = corners(x, y);
    s.board.push(Placed { x, y, v: [g(cs[0]), g(cs[1]), g(cs[2])], by: "a".into() });
}

/// A consistent number for every corner of the grid.
fn g(c: [i32; 2]) -> u8 {
    (c[0] * 7 + c[1] * 3).rem_euclid(6) as u8
}

fn g_tile(x: i32, y: i32) -> Tile {
    let cs = corners(x, y);
    [g(cs[0]), g(cs[1]), g(cs[2])]
}

fn tiles_in_play(s: &State) -> usize {
    s.board.len() + s.pool.len() + s.hands.values().map(|h| h.len()).sum::<usize>()
}

// --------------------------------------------------------------- the set

#[test]
fn set_has_56_distinct_tiles() {
    let set = full_set();
    assert_eq!(set.len(), 56);
    let uniq: BTreeSet<Tile> = set.iter().copied().collect();
    assert_eq!(uniq.len(), 56);
    assert!(set.iter().all(|t| t.iter().all(|&n| n <= 5)));
    assert_eq!(set.iter().filter(|t| is_triple(t)).count(), 6);
}

#[test]
fn geometry_is_consistent() {
    for x in -4..4 {
        for y in -4..4 {
            for n in neighbours(x, y) {
                assert_ne!(up(x, y), up(n[0], n[1]), "neighbours point the other way");
                let shared = corners(x, y).iter().filter(|c| corners(n[0], n[1]).contains(c)).count();
                assert_eq!(shared, 2, "neighbours share a side");
            }
            for c in corners(x, y) {
                assert!(around(c).contains(&[x, y]));
                for cell in around(c) {
                    assert!(corners(cell[0], cell[1]).contains(&c));
                }
            }
        }
    }
}

// ----------------------------------------------------------------- setup

#[test]
fn deals_by_player_count() {
    for (n, each) in [(2, 9), (3, 7), (4, 7)] {
        let s = fresh(n);
        assert_eq!(s.order.len(), n);
        assert!(s.hands.values().all(|h| h.len() == each));
        assert_eq!(s.pool.len(), 56 - n * each);
        assert_eq!(tiles_in_play(&s), 56);
        assert!(s.board.is_empty());
        assert_eq!(s.phase, Phase::Play);
        assert!(s.scores.values().all(|&v| v == 0));
    }
}

#[test]
fn highest_triple_opens_else_highest_tile() {
    let mut hands = BTreeMap::new();
    let order: Vec<String> = vec!["a".into(), "b".into(), "c".into()];
    hands.insert("a".to_string(), vec![[4, 5, 5], [1, 1, 1]]);
    hands.insert("b".to_string(), vec![[3, 3, 3], [0, 1, 2]]);
    hands.insert("c".to_string(), vec![[5, 5, 5]]);
    assert_eq!(opener(&order, &hands), 2);
    hands.insert("c".to_string(), vec![[0, 0, 1]]);
    assert_eq!(opener(&order, &hands), 1);
    // No triples: the highest tile.
    hands.insert("a".to_string(), vec![[4, 5, 5]]);
    hands.insert("b".to_string(), vec![[3, 4, 5]]);
    assert_eq!(opener(&order, &hands), 0);
}

#[test]
fn setup_lets_the_opener_start() {
    for seed in 0..30 {
        let s = Triominos::setup(&players(3), seed);
        assert_eq!(s.turn, opener(&s.order, &s.hands));
    }
}

// --------------------------------------------------------------- opening

#[test]
fn opening_takes_any_tile_on_the_centre_only() {
    let mut s = table(&[("a", vec![[1, 2, 4], [2, 2, 3]]), ("b", vec![[0, 1, 1]])]);
    act(&mut s, "a", json!({"type": "place", "tile": 0, "x": 1, "y": 0, "rot": 0}));
    assert!(s.board.is_empty(), "the first tile goes on the centre spot");
    act(&mut s, "a", json!({"type": "place", "tile": 1, "x": 0, "y": 0, "rot": 0}));
    assert_eq!(s.board.len(), 1);
    assert_eq!(s.scores["a"], 7);
    assert_eq!(s.order[s.turn], "b");
}

#[test]
fn opening_with_a_triple_scores_a_bonus() {
    for (t, want) in [([3, 3, 3], 19), ([5, 5, 5], 25), ([0, 0, 0], 40), ([1, 2, 3], 6)] {
        let mut s = table(&[("a", vec![t, [0, 1, 2]]), ("b", vec![[0, 1, 1]])]);
        act(&mut s, "a", json!({"type": "place", "tile": 0, "x": 0, "y": 0, "rot": 0}));
        assert_eq!(s.scores["a"], want, "opening with {t:?}");
        let e = s.log.last().unwrap();
        assert_eq!(e.opening, want - sum(&t));
    }
}

// -------------------------------------------------------------- matching

#[test]
fn corners_must_match_and_a_side_must_touch() {
    let mut s = table(&[("a", vec![[0, 1, 2], [0, 0, 0]]), ("b", vec![[3, 4, 5]])]);
    s.board.push(Placed { x: 0, y: 0, v: [1, 2, 3], by: "b".into() }); // up: top 1, bottom right 2, bottom left 3
    // (1, 0) points down with corners (1,0)=1, (3,0)=?, (2,1)=2: needs 1 at top left, 2 at bottom.
    // [0,1,2] rotated by 1 is [1,2,0]: top left 1, top right 2, bottom 0. Bottom must be 2: no.
    assert!(fit(&s, &[0, 1, 2], 1, 0, 1).is_none());
    // Rotated by 2 is [2,0,1]: wrong top left.
    assert!(fit(&s, &[0, 1, 2], 1, 0, 2).is_none());
    // 1-2-2 as it is reads top left 1, top right 2, bottom 2.
    let f = fit(&s, &[1, 2, 2], 1, 0, 0).expect("1-2-2 fits to the right");
    assert_eq!(f.points, 5);
    assert!(!f.bridge && f.hexagons == 0);
    // No side touching the board.
    assert!(fit(&s, &[1, 2, 2], 4, 0, 0).is_none());
    // Occupied.
    assert!(fit(&s, &[1, 2, 3], 0, 0, 0).is_none());
    // Bad rotation.
    assert!(fit(&s, &[1, 2, 2], 1, 0, 3).is_none());
}

#[test]
fn illegal_and_out_of_turn_moves_change_nothing() {
    let mut s = fresh(2);
    let cur = s.order[s.turn].clone();
    let other = s.order[1 - s.turn].clone();
    let before = serde_json::to_string(&s).unwrap();
    act(&mut s, &other, json!({"type": "place", "tile": 0, "x": 0, "y": 0, "rot": 0}));
    act(&mut s, &other, json!({"type": "draw"}));
    act(&mut s, &cur, json!({"type": "place", "tile": 99, "x": 0, "y": 0, "rot": 0}));
    act(&mut s, &cur, json!({"type": "place", "tile": 0, "x": 5, "y": 5, "rot": 0}));
    act(&mut s, &cur, json!({"type": "pass"}));
    act(&mut s, &cur, json!({"type": "next"}));
    act(&mut s, &cur, json!({"type": "rematch"}));
    act(&mut s, "zz", json!({"type": "draw"}));
    assert_eq!(serde_json::to_string(&s).unwrap(), before);
}

// ---------------------------------------------------------------- bonuses

#[test]
fn bridge_scores_forty() {
    let mut s = table(&[("a", vec![g_tile(1, 0), [0, 0, 0]]), ("b", vec![[5, 5, 5]])]);
    put(&mut s, 0, 0); // side neighbour of (1, 0)
    put(&mut s, 3, 0); // touches (1, 0)'s opposite corner only
    let f = fit(&s, &g_tile(1, 0), 1, 0, 0).unwrap();
    assert!(f.bridge);
    assert_eq!(f.points, sum(&g_tile(1, 0)) + BRIDGE);
    // Without the far tile it is a plain placement.
    let mut plain = s.clone();
    plain.board.pop();
    assert!(!fit(&plain, &g_tile(1, 0), 1, 0, 0).unwrap().bridge);

    act(&mut s, "a", json!({"type": "place", "tile": 0, "x": 1, "y": 0, "rot": 0}));
    assert_eq!(s.scores["a"], sum(&g_tile(1, 0)) + BRIDGE);
    assert!(s.log.last().unwrap().bridge);
}

#[test]
fn hexagons_score_fifty_sixty_seventy() {
    // (2, 1) points down; its corners are (2,1), (4,1) and (3,2).
    let target = [2, 1];
    let cs = corners(2, 1);
    for k in 1..=3usize {
        let mut s = table(&[("a", vec![g_tile(2, 1), [0, 0, 0]]), ("b", vec![[5, 5, 5]])]);
        let mut cells = BTreeSet::new();
        for c in &cs[..k] {
            for cell in around(*c) {
                if cell != target {
                    cells.insert(cell);
                }
            }
        }
        for [x, y] in cells {
            put(&mut s, x, y);
        }
        let f = fit(&s, &g_tile(2, 1), 2, 1, 0).unwrap();
        assert_eq!(f.hexagons as usize, k);
        assert!(!f.bridge);
        assert_eq!(f.points, sum(&g_tile(2, 1)) + hexagon_bonus(k as u8));
        act(&mut s, "a", json!({"type": "place", "tile": 0, "x": 2, "y": 1, "rot": 0}));
        assert_eq!(s.log.last().unwrap().hexagons as usize, k);
    }
    assert_eq!((hexagon_bonus(1), hexagon_bonus(2), hexagon_bonus(3)), (50, 60, 70));
}

// ------------------------------------------------------- drawing, passing

#[test]
fn draw_three_then_pass_costs_twenty_five() {
    let mut s = fresh(2);
    let cur = s.order[s.turn].clone();
    act(&mut s, &cur, json!({"type": "pass"}));
    assert_eq!(s.log.len(), 0, "no passing before three draws");
    for i in 1..=3 {
        act(&mut s, &cur, json!({"type": "draw"}));
        assert_eq!(s.scores[&cur], -5 * i);
        assert_eq!(s.hands[&cur].len(), 9 + i as usize);
    }
    act(&mut s, &cur, json!({"type": "draw"}));
    assert_eq!(s.hands[&cur].len(), 12, "three draws at most");
    let v = serde_json::to_value(Triominos::private_view(&s, &cur)).unwrap();
    assert_eq!(v["can_draw"], false);
    assert_eq!(v["can_pass"], true);
    assert_eq!(v["pass_cost"], 10);
    act(&mut s, &cur, json!({"type": "pass"}));
    assert_eq!(s.scores[&cur], -25);
    assert_ne!(s.order[s.turn], cur);
    assert_eq!(s.draws, 0);
    assert_eq!(tiles_in_play(&s), 56);
}

#[test]
fn passing_with_an_empty_pool_is_free() {
    let mut s = table(&[("a", vec![[1, 1, 1]]), ("b", vec![[0, 0, 1], [5, 5, 5]])]);
    s.board.push(Placed { x: 0, y: 0, v: [0, 1, 2], by: "b".into() });
    s.pool.clear();
    act(&mut s, "a", json!({"type": "draw"}));
    assert_eq!(s.scores["a"], 0, "nothing to draw");
    act(&mut s, "a", json!({"type": "pass"}));
    assert_eq!(s.scores["a"], 0);
    assert_eq!(s.order[s.turn], "b");
    assert_eq!(s.phase, Phase::Play, "b can still move");
}

// ------------------------------------------------------------ round ends

#[test]
fn going_out_scores_25_plus_the_other_racks() {
    let mut s = table(&[("a", vec![[1, 2, 3]]), ("b", vec![[0, 0, 1], [2, 2, 2]]), ("c", vec![[0, 4, 5]])]);
    act(&mut s, "a", json!({"type": "place", "tile": 0, "x": 0, "y": 0, "rot": 0}));
    assert_eq!(s.phase, Phase::Round);
    let end = s.round_end.clone().unwrap();
    assert_eq!(end.kind, "out");
    assert_eq!(end.by, vec!["a".to_string()]);
    assert_eq!(end.points, 25 + 1 + 6 + 9);
    assert_eq!(s.scores["a"], 6 + 25 + 16);
    assert_eq!(end.gained["a"], 6 + 25 + 16);
    assert_eq!(end.left["b"], 7);
    // The round is over: no more moves until the next deal.
    act(&mut s, "b", json!({"type": "draw"}));
    assert_eq!(s.hands["b"].len(), 2);
    act(&mut s, "b", json!({"type": "next"}));
    assert_eq!(s.phase, Phase::Play);
    assert_eq!(s.round, 2);
    assert!(s.board.is_empty());
    assert!(s.hands.values().all(|h| h.len() == 7));
    assert_eq!(tiles_in_play(&s), 56);
    assert_eq!(s.scores["a"], 47, "scores carry over");
}

#[test]
fn blocked_round_pays_the_lowest_rack_the_difference() {
    let mut s = table(&[("a", vec![[5, 5, 5]]), ("b", vec![[4, 4, 4], [3, 3, 3]]), ("c", vec![[1, 1, 1], [4, 4, 5]])]);
    s.board.push(Placed { x: 0, y: 0, v: [0, 0, 0], by: "b".into() });
    s.pool.clear();
    assert!(!can_move(&s, "a") && !can_move(&s, "b") && !can_move(&s, "c"));
    act(&mut s, "a", json!({"type": "pass"}));
    assert_eq!(s.phase, Phase::Round);
    let end = s.round_end.clone().unwrap();
    assert_eq!(end.kind, "blocked");
    assert_eq!(end.by, vec!["a".to_string()]);
    // a holds 15, b 21, c 16: a collects 6 + 1.
    assert_eq!(end.points, 7);
    assert_eq!(s.scores["a"], 7);
}

#[test]
fn reaching_400_ends_the_game_and_rematch_resets() {
    let mut s = table(&[("a", vec![[1, 2, 3]]), ("b", vec![[0, 0, 1]])]);
    s.scores.insert("a".into(), 380);
    s.round_start = s.scores.clone();
    act(&mut s, "a", json!({"type": "place", "tile": 0, "x": 0, "y": 0, "rot": 0}));
    assert_eq!(s.phase, Phase::Over);
    assert_eq!(s.winners, vec!["a".to_string()]);
    assert_eq!(s.scores["a"], 380 + 6 + 25 + 1);
    act(&mut s, "a", json!({"type": "next"}));
    assert_eq!(s.phase, Phase::Over, "no next round after the game");
    act(&mut s, "b", json!({"type": "rematch"}));
    assert_eq!(s.phase, Phase::Play);
    assert_eq!(s.order, vec!["b".to_string(), "a".to_string()]);
    assert!(s.scores.values().all(|&v| v == 0));
    assert_eq!(s.round, 1);
    assert!(s.winners.is_empty());
    assert_eq!(tiles_in_play(&s), 56);
}

// ------------------------------------------------------------ simulation

/// Plays whole games with a greedy bot through the action API.
fn simulate(n: usize, seed: u64) -> State {
    let mut s = Triominos::setup(&players(n), seed);
    let mut rounds = 0;
    for _ in 0..20_000 {
        assert_eq!(tiles_in_play(&s), 56);
        match s.phase {
            Phase::Over => return s,
            Phase::Round => {
                rounds += 1;
                assert!(rounds < 60, "game never ends");
                let p = s.order[0].clone();
                act(&mut s, &p, json!({"type": "next"}));
            }
            Phase::Play => {
                let pid = s.order[s.turn].clone();
                let v = serde_json::to_value(Triominos::private_view(&s, &pid)).unwrap();
                assert_eq!(v["my_turn"], true);
                let mut best: Option<(i64, Value)> = None;
                for t in v["rack"].as_array().unwrap() {
                    for m in t["fits"].as_array().unwrap() {
                        let pts = m["points"].as_i64().unwrap();
                        if best.as_ref().map_or(true, |b| pts > b.0) {
                            best = Some((pts, json!({"type": "place", "tile": t["i"], "x": m["x"], "y": m["y"], "rot": m["rot"]})));
                        }
                    }
                }
                let seq = s.seq;
                if let Some((pts, a)) = best {
                    let before = s.scores[&pid];
                    act(&mut s, &pid, a);
                    let e = s.log.iter().find(|e| e.seq == seq + 1).unwrap();
                    assert_eq!(e.kind, "place");
                    assert_eq!(e.points as i64, pts, "the phone's preview is what it scores");
                    assert!(s.scores[&pid] >= before + pts as i32);
                } else if v["can_draw"] == true {
                    act(&mut s, &pid, json!({"type": "draw"}));
                } else {
                    assert_eq!(v["can_pass"], true);
                    act(&mut s, &pid, json!({"type": "pass"}));
                }
                assert!(s.seq > seq, "every bot move does something");
                // Every corner on the board agrees with its neighbours.
                let mut seen: BTreeMap<[i32; 2], u8> = BTreeMap::new();
                for p in &s.board {
                    for (i, c) in corners(p.x, p.y).iter().enumerate() {
                        assert_eq!(*seen.entry(*c).or_insert(p.v[i]), p.v[i]);
                    }
                }
            }
        }
    }
    panic!("simulation did not finish");
}

#[test]
fn full_games_finish_for_2_3_and_4_players() {
    for n in 2..=4 {
        for seed in 0..4 {
            let s = simulate(n, seed);
            assert_eq!(s.phase, Phase::Over);
            let top = *s.scores.values().max().unwrap();
            assert!(top >= TARGET);
            assert!(!s.winners.is_empty());
            assert!(s.winners.iter().all(|w| s.scores[w] == top));
        }
    }
}

// ------------------------------------------------------------------ views

#[test]
fn public_view_hides_racks_and_pool() {
    let mut s = fresh(3);
    let cur = s.order[s.turn].clone();
    act(&mut s, &cur, json!({"type": "draw"}));
    let v = serde_json::to_value(Triominos::public_view(&s)).unwrap();
    let text = v.to_string();
    assert!(!text.contains("\"hands\""));
    assert!(!text.contains("\"rack\""));
    assert!(!text.contains("\"fits\""));
    assert!(!text.contains("\"rng\""));
    assert!(v["pool"].is_number());
    assert_eq!(v["pool"], 56 - 21 - 1);
    for p in v["players"].as_array().unwrap() {
        assert!(p["tiles"].is_number());
        assert_eq!(p.as_object().unwrap().len(), 3, "pid, score and tile count only");
    }
    // The draw is public, the tile drawn is not.
    let e = v["log"].as_array().unwrap().last().unwrap();
    assert_eq!(e["kind"], "draw");
    assert!(e.get("tile").is_none());
    assert_eq!(v["spots"].as_array().unwrap().len(), 1);
}

#[test]
fn phone_sees_only_its_own_rack() {
    let s = fresh(2);
    let cur = s.order[s.turn].clone();
    let v = serde_json::to_value(Triominos::private_view(&s, &cur)).unwrap();
    assert_eq!(v["me"], cur.as_str());
    let rack = v["rack"].as_array().unwrap();
    assert_eq!(rack.len(), 9);
    for (i, t) in rack.iter().enumerate() {
        assert_eq!(serde_json::to_value(s.hands[&cur][i]).unwrap(), t["v"]);
        assert_eq!(t["fits"].as_array().unwrap().len(), 1, "every tile can open on the centre");
        assert_eq!(t["fits"][0]["spot"], 1);
    }
    assert_eq!(v["my_turn"], true);
    assert_eq!(v["can_draw"], true);
    assert_eq!(v["can_pass"], false);
    assert!(v.get("spectator").is_none());
    let other = s.order[1 - s.turn].clone();
    let o = serde_json::to_value(Triominos::private_view(&s, &other)).unwrap();
    assert_eq!(o["my_turn"], false);
    assert_eq!(o["can_draw"], false);
    assert_eq!(o["rack"].as_array().unwrap().len(), 9, "plan ahead while waiting");
    let spect = serde_json::to_value(Triominos::private_view(&s, "zz")).unwrap();
    assert_eq!(spect["spectator"], true);
    assert!(spect.get("rack").is_none());
}

#[test]
fn spots_are_numbered_in_reading_order_and_moves_name_them() {
    let mut s = table(&[("a", vec![[1, 2, 2], [0, 1, 2]]), ("b", vec![[3, 4, 5]])]);
    s.board.push(Placed { x: 0, y: 0, v: [1, 2, 3], by: "b".into() });
    let spots = open_spots(&s);
    assert_eq!(spots, vec![[-1, 0], [1, 0], [0, 1]]);
    let v = serde_json::to_value(Triominos::private_view(&s, "a")).unwrap();
    let fits = v["rack"][0]["fits"].as_array().unwrap();
    assert!(fits.iter().any(|m| m["spot"] == 2 && m["x"] == 1 && m["y"] == 0 && m["v"] == json!([1, 2, 2])));
    let pv = serde_json::to_value(Triominos::public_view(&s)).unwrap();
    assert_eq!(pv["spots"][1], json!({"n": 2, "x": 1, "y": 0, "up": false}));
}

#[test]
fn triples_list_each_spot_once() {
    let mut s = table(&[("a", vec![[2, 2, 2]]), ("b", vec![[3, 4, 5]])]);
    s.board.push(Placed { x: 0, y: 0, v: [2, 2, 2], by: "b".into() });
    let moves = moves_for(&s, &[2, 2, 2], &open_spots(&s));
    assert_eq!(moves.len(), 3, "one per spot, not three rotations each");
}

#[test]
fn json_bridge_round_trip() {
    let st = json_setup::<Triominos>(r#"[{"pid":"a","name":"A","color":"blue"},{"pid":"b"},{"pid":"c"}]"#, 9).unwrap();
    let state: State = serde_json::from_str(&st).unwrap();
    let cur = state.order[state.turn].clone();
    let st = json_action::<Triominos>(&st, &cur, r#"{"type":"place","tile":0,"x":0,"y":0,"rot":0}"#).unwrap();
    assert!(json_action::<Triominos>(&st, &cur, r#"{"type":"nonsense"}"#).is_err());
    let back: State = serde_json::from_str(&st).unwrap();
    assert_eq!(serde_json::to_string(&back).unwrap(), st, "state survives a JSON round trip");
    let pv: Value = serde_json::from_str(&json_public_view::<Triominos>(&st).unwrap()).unwrap();
    assert_eq!(pv["board"].as_array().unwrap().len(), 1);
    assert_eq!(pv["spots"].as_array().unwrap().len(), 3);
    let me: Value = serde_json::from_str(&json_private_view::<Triominos>(&st, "b").unwrap()).unwrap();
    assert!(me["rack"].is_array());
}

// ------------------------------------------------------------------ bots

fn bot_table(n: usize) -> Vec<Player> {
    let mut ps = players(n);
    for p in &mut ps {
        p.bot = true;
    }
    ps
}

/// Plays bots until nobody acts, checking every bot action changes
/// something and every placement is the best one the rack offers.
fn checked_playout(s: &mut State, max: usize) -> (usize, [usize; 3]) {
    let pids = s.order.clone();
    let mut steps = 0;
    let mut kinds = [0; 3]; // places, draws, passes
    loop {
        let mut acted = false;
        for pid in &pids {
            let Some(a) = Triominos::bot(s, pid) else { continue };
            if let Action::Place { tile, x, y, rot } = a {
                let t = s.hands[pid][tile];
                let got = fit(s, &t, x, y, rot).expect("the bot places legally").points;
                let spots = open_spots(s);
                let top = s.hands[pid].iter().flat_map(|t| moves_for(s, t, &spots)).map(|m| m.4.points).max();
                assert_eq!(Some(got), top, "the bot plays its best placement");
                kinds[0] += 1;
            }
            if matches!(a, Action::Draw) {
                assert!(!can_move(s, pid), "draws only when nothing fits");
                kinds[1] += 1;
            }
            if matches!(a, Action::Pass) {
                assert!(!can_move(s, pid), "passes only when nothing fits");
                kinds[2] += 1;
            }
            let before = serde_json::to_string(&*s).unwrap();
            Triominos::action(s, pid, a);
            assert_ne!(serde_json::to_string(&*s).unwrap(), before, "bot {pid} stalled");
            assert_eq!(tiles_in_play(s), 56);
            steps += 1;
            acted = true;
        }
        if !acted || steps >= max {
            return (steps, kinds);
        }
    }
}

#[test]
fn bots_play_whole_games() {
    let mut total = [0; 3];
    for n in 2..=4 {
        for seed in 0..4 {
            let mut s = Triominos::setup(&bot_table(n), seed);
            let mut other = s.clone();
            let (steps, kinds) = checked_playout(&mut s, 20_000);
            assert_eq!(s.phase, Phase::Over, "{n} players seed {seed}");
            assert!(steps < 20_000);
            assert!(!s.winners.is_empty());
            assert!(s.scores.values().any(|&v| v >= TARGET));
            for k in 0..3 {
                total[k] += kinds[k];
            }
            let pids = other.order.clone();
            couchlink_core::bot_playout::<Triominos>(&mut other, &pids, 20_000);
            assert_eq!(other.phase, Phase::Over);
        }
    }
    assert!(total.iter().all(|&k| k > 0), "bots placed, drew and passed: {total:?}");
}

#[test]
fn bot_waits_for_its_turn() {
    let mut s = fresh(3);
    let cur = s.order[s.turn].clone();
    for p in s.order.clone() {
        let json = serde_json::to_string(&s).unwrap();
        let step = couchlink_core::json_bot_step::<Triominos>(&json, &p).unwrap();
        assert_eq!(step.is_some(), p == cur, "{p}");
    }
    assert!(Triominos::bot(&mut s, "zz").is_none());
    // Between rounds the people tap Next; at game over they pick the rematch.
    s.phase = Phase::Round;
    assert!(s.order.clone().iter().all(|p| Triominos::bot(&mut s, p).is_none()));
    s.phase = Phase::Over;
    assert!(s.order.clone().iter().all(|p| Triominos::bot(&mut s, p).is_none()));
    // A table of bots deals on by itself, once.
    let mut s = Triominos::setup(&bot_table(2), 1);
    s.phase = Phase::Round;
    let first = s.order[0].clone();
    assert!(matches!(Triominos::bot(&mut s, &first), Some(Action::Next)));
    let second = s.order[1].clone();
    assert!(Triominos::bot(&mut s, &second).is_none());
}

#[test]
fn bot_picks_the_highest_scoring_move() {
    // Opening: 0-0-0 scores 40 with its bonus, more than 5-5-5 (25) or 4-5-5 (14).
    let mut s = table(&[("a", vec![[4, 5, 5], [5, 5, 5], [0, 0, 0]]), ("b", vec![[1, 2, 3]])]);
    s.board.clear();
    for seed in 0..5 {
        s.rng = Rng::new(seed);
        assert!(matches!(Triominos::bot(&mut s, "a"), Some(Action::Place { tile: 2, x: 0, y: 0, .. })));
    }
    // On a board: the tile that completes a hexagon beats a heavier one.
    let mut s = table(&[("a", vec![]), ("b", vec![[1, 2, 3]])]);
    let hex = [[0, 0], [1, 0], [2, 0], [0, 1], [1, 1], [2, 1]];
    for &[x, y] in &hex[..5] {
        put(&mut s, x, y);
    }
    let last = g_tile(2, 1);
    let heavy: Tile = [5, 5, 5];
    s.hands.insert("a".into(), vec![heavy, last]);
    let spots = open_spots(&s);
    let best = s.hands["a"].iter().flat_map(|t| moves_for(&s, t, &spots)).map(|m| m.4.points).max().unwrap();
    assert!(best >= 50, "a hexagon is on offer");
    for seed in 0..5 {
        s.rng = Rng::new(seed);
        let Some(Action::Place { tile, x, y, rot }) = Triominos::bot(&mut s, "a") else { panic!("places") };
        assert_eq!(fit(&s, &s.hands["a"][tile], x, y, rot).unwrap().points, best);
    }
}

#[test]
fn bot_draws_when_nothing_fits_then_passes() {
    let mut s = table(&[("a", vec![[5, 5, 5]]), ("b", vec![[1, 2, 3]])]);
    s.board.push(Placed { x: 0, y: 0, v: [0, 0, 0], by: "b".into() });
    assert!(matches!(Triominos::bot(&mut s, "a"), Some(Action::Draw)));
    s.draws = MAX_DRAWS;
    assert!(matches!(Triominos::bot(&mut s, "a"), Some(Action::Pass)));
    s.draws = 0;
    s.pool.clear();
    assert!(matches!(Triominos::bot(&mut s, "a"), Some(Action::Pass)));
}

#[test]
fn bot_only_looks_at_its_own_rack() {
    for seed in 0..10 {
        let s = Triominos::setup(&players(3), seed);
        let me = s.order[s.turn].clone();
        let mut t = s.clone();
        // Shuffle everything this seat cannot see: the other racks and the pool.
        let mut hidden: Vec<Tile> = t.pool.clone();
        for p in &t.order {
            if *p != me {
                hidden.extend(t.hands[p].iter().copied());
            }
        }
        hidden.reverse();
        for p in t.order.clone() {
            if p != me {
                let n = t.hands[&p].len();
                t.hands.insert(p.clone(), hidden.drain(..n).collect());
            }
        }
        t.pool = hidden;
        let (mut a, mut b) = (s.clone(), t);
        let x = format!("{:?}", Triominos::bot(&mut a, &me));
        let y = format!("{:?}", Triominos::bot(&mut b, &me));
        assert_eq!(x, y, "seed {seed}");
    }
}
