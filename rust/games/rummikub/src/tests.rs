use super::*;
use couchlink_core::{json_action, json_private_view, json_public_view, json_setup, players};
use serde_json::{json, Value};

const R: u8 = 0;
const B: u8 = 1;
const O: u8 = 2;
const K: u8 = 3;
const J1: Tile = 104;
const J2: Tile = 105;

/// A tile: colour, number, copy (0 or 1).
fn t(c: u8, n: u8) -> Tile {
    c * 13 + n - 1
}
fn t2(c: u8, n: u8) -> Tile {
    52 + t(c, n)
}

fn fresh(n: usize) -> State {
    Rummikub::setup(&players(n), 42)
}

fn act(s: &mut State, pid: &str, a: Value) {
    Rummikub::action(s, pid, serde_json::from_value(a).unwrap());
}

/// A table where `a` is to move with the given racks and table. Every other
/// tile goes to the pool.
fn table(racks: &[(&str, Vec<Tile>)], groups: Vec<Vec<Tile>>, opened: bool) -> State {
    let mut s = fresh(racks.len());
    s.racks = racks.iter().map(|(p, r)| (p.to_string(), r.clone())).collect();
    s.table = groups.iter().map(|g| read_group(g).expect("test group is valid").tiles).collect();
    let used: Vec<Tile> = s.racks.values().flatten().chain(s.table.iter().flatten()).copied().collect();
    s.pool = full_set().into_iter().filter(|x| !used.contains(x)).collect();
    for v in s.opened.values_mut() {
        *v = opened;
    }
    s.turn = 0;
    s
}

fn count_tiles(s: &State) -> usize {
    s.pool.len() + s.table.iter().map(|g| g.len()).sum::<usize>() + s.racks.values().map(|r| r.len()).sum::<usize>()
}

fn play(groups: Vec<Vec<Tile>>) -> Value {
    json!({ "type": "play", "groups": groups })
}

// ----------------------------------------------------------------- tiles

#[test]
fn the_set_has_106_tiles() {
    let set = full_set();
    assert_eq!(set.len(), 106);
    assert_eq!(set.iter().filter(|&&x| is_joker(x)).count(), 2);
    for c in 0..4 {
        for n in 1..=13 {
            assert_eq!(set.iter().filter(|&&x| !is_joker(x) && colour(x) == c && number(x) == n).count(), 2);
        }
    }
    assert_eq!(penalty(J1), 30);
    assert_eq!(penalty(t(K, 12)), 12);
}

#[test]
fn sets_need_one_number_in_different_colours() {
    assert_eq!(read_group(&[t(R, 7), t(B, 7), t(K, 7)]).unwrap().kind, Kind::Set);
    assert_eq!(read_group(&[t(R, 7), t(B, 7), t(K, 7), t(O, 7)]).unwrap().value, 28);
    assert!(read_group(&[t(R, 7), t2(R, 7), t(K, 7)]).is_none(), "two reds");
    assert!(read_group(&[t(R, 7), t(B, 7)]).is_none(), "too short");
    assert!(read_group(&[t(R, 7), t(B, 7), t(K, 8)]).is_none());
    assert!(read_group(&[t(R, 7), t(B, 7), t(K, 7), t(O, 7), J1]).is_none(), "five in a set");
    let m = read_group(&[J1, t(B, 9), t(R, 9)]).unwrap();
    assert_eq!(m.kind, Kind::Set);
    assert_eq!(m.value, 27);
    assert_eq!(m.tiles, vec![t(R, 9), t(B, 9), J1]);
}

#[test]
fn runs_need_one_colour_in_a_row() {
    let m = read_group(&[t(O, 5), t(O, 3), t(O, 4)]).unwrap();
    assert_eq!(m.kind, Kind::Run);
    assert_eq!(m.tiles, vec![t(O, 3), t(O, 4), t(O, 5)]);
    assert_eq!(m.value, 12);
    assert!(read_group(&[t(O, 3), t(O, 4), t(B, 5)]).is_none(), "mixed colours");
    assert!(read_group(&[t(O, 3), t(O, 4), t(O, 6)]).is_none(), "a gap");
    assert!(read_group(&[t(O, 12), t(O, 13), t(O, 1)]).is_none(), "no wrapping");
    assert!(read_group(&[t(O, 3), t2(O, 3), t(O, 4)]).is_none());
    let all: Vec<Tile> = (1..=13).map(|n| t(K, n)).collect();
    assert_eq!(read_group(&all).unwrap().value, 91);
}

#[test]
fn jokers_fill_gaps_then_the_high_end() {
    let m = read_group(&[t(R, 3), J1, t(R, 5)]).unwrap();
    assert_eq!(m.tiles, vec![t(R, 3), J1, t(R, 5)]);
    assert_eq!(m.shown, vec![3, 4, 5]);
    let m = read_group(&[t(R, 3), t(R, 4), J1]).unwrap();
    assert_eq!(m.shown, vec![3, 4, 5]);
    let m = read_group(&[t(R, 12), t(R, 13), J1]).unwrap();
    assert_eq!(m.shown, vec![11, 12, 13], "no room at the top: the joker goes low");
    assert_eq!(m.tiles[0], J1);
    // One tile and two jokers: a run is worth more than a set.
    let m = read_group(&[t(B, 7), J1, J2]).unwrap();
    assert_eq!(m.kind, Kind::Run);
    assert_eq!(m.value, 24);
    assert!(read_group(&[t(B, 3), J1, t(B, 7)]).is_none(), "one joker cannot fill two gaps");
}

// ----------------------------------------------------------------- setup

#[test]
fn setup_deals_fourteen_each() {
    for n in 2..=4 {
        let s = Rummikub::setup(&players(n), 7);
        assert_eq!(s.order.len(), n);
        assert!(s.racks.values().all(|r| r.len() == RACK));
        assert_eq!(s.pool.len(), 106 - 14 * n);
        let mut all: Vec<Tile> = s.pool.iter().chain(s.racks.values().flatten()).copied().collect();
        all.sort();
        assert_eq!(all, full_set());
        assert!(s.table.is_empty());
        assert!(s.opened.values().all(|o| !o));
        assert_eq!(s.current(), "a");
    }
}

// --------------------------------------------------------------- first meld

#[test]
fn a_first_meld_needs_thirty_from_your_own_tiles() {
    let rack = vec![t(R, 10), t(R, 11), t(R, 12), t(B, 2), t(O, 2), t(K, 2), t(B, 9)];
    let mut s = table(&[("a", rack.clone()), ("b", vec![t(K, 13)])], vec![], false);
    // 6 points: too little.
    act(&mut s, "a", play(vec![vec![t(B, 2), t(O, 2), t(K, 2)]]));
    assert_eq!(s.current(), "a");
    assert!(s.table.is_empty());
    // 33 points.
    act(&mut s, "a", play(vec![vec![t(R, 12), t(R, 10), t(R, 11)]]));
    assert_eq!(s.table, vec![vec![t(R, 10), t(R, 11), t(R, 12)]]);
    assert!(s.opened["a"]);
    assert_eq!(s.racks["a"].len(), 4);
    assert_eq!(s.current(), "b");
    let e = s.log.last().unwrap();
    assert_eq!((e.kind.as_str(), e.added, e.value), ("meld", 3, 33));
}

#[test]
fn several_groups_add_up_for_a_first_meld() {
    let rack = vec![t(R, 5), t(B, 5), t(K, 5), t(O, 4), t(O, 5), t(O, 6), t(K, 1)];
    let mut s = table(&[("a", rack), ("b", vec![t(K, 13)])], vec![], false);
    act(&mut s, "a", play(vec![vec![t(R, 5), t(B, 5), t(K, 5)], vec![t(O, 4), t(O, 5), t(O, 6)]]));
    assert!(s.opened["a"]);
    assert_eq!(s.log.last().unwrap().value, 30);
}

#[test]
fn a_first_meld_leaves_the_table_alone() {
    let on_table = vec![t(B, 1), t(B, 2), t(B, 3)];
    let rack = vec![t(R, 10), t(R, 11), t(R, 12), t(B, 4)];
    let mut s = table(&[("a", rack), ("b", vec![t(K, 13)])], vec![on_table.clone()], false);
    // Adding the blue 4 to someone's run is not allowed yet.
    act(&mut s, "a", play(vec![vec![t(B, 1), t(B, 2), t(B, 3), t(B, 4)], vec![t(R, 10), t(R, 11), t(R, 12)]]));
    assert!(!s.opened["a"]);
    // The table group untouched (in any order) and a new run is fine.
    act(&mut s, "a", play(vec![vec![t(B, 3), t(B, 1), t(B, 2)], vec![t(R, 10), t(R, 11), t(R, 12)]]));
    assert!(s.opened["a"]);
    assert_eq!(s.table.len(), 2);
    assert_eq!(s.table[0], on_table);
}

// ---------------------------------------------------------------- legality

#[test]
fn illegal_plays_change_nothing() {
    let groups = vec![vec![t(B, 1), t(B, 2), t(B, 3)], vec![t(K, 7), t(R, 7), t(O, 7)]];
    let rack = vec![t(B, 4), t(R, 9), J1];
    let s0 = table(&[("a", rack), ("b", vec![t(B, 9), t(K, 2)])], groups, true);
    let before = serde_json::to_string(&s0).unwrap();
    let tries = vec![
        // Nothing from the rack.
        play(vec![vec![t(B, 1), t(B, 2), t(B, 3)], vec![t(K, 7), t(R, 7), t(O, 7)]]),
        // A table tile left out.
        play(vec![vec![t(B, 1), t(B, 2), t(B, 3), t(B, 4)], vec![t(K, 7), t(R, 7)]]),
        // Someone else's tile.
        play(vec![vec![t(B, 1), t(B, 2), t(B, 3), t(B, 4)], vec![t(K, 7), t(R, 7), t(O, 7), t(B, 9)]]),
        // A tile from the pool.
        play(vec![vec![t(B, 1), t(B, 2), t(B, 3), t(B, 4)], vec![t(K, 7), t(R, 7), t(O, 7), t(K, 13)]]),
        // A tile twice.
        play(vec![vec![t(B, 1), t(B, 2), t(B, 3), t(B, 4)], vec![t(K, 7), t(R, 7), t(O, 7)], vec![t(B, 4), J1, t(B, 3)]]),
        // An invalid group.
        play(vec![vec![t(B, 1), t(B, 2), t(B, 3)], vec![t(K, 7), t(R, 7), t(O, 7), t(R, 9)]]),
        // Out of range.
        play(vec![vec![t(B, 1), t(B, 2), t(B, 3), 200], vec![t(K, 7), t(R, 7), t(O, 7)]]),
    ];
    for a in tries {
        let mut s = s0.clone();
        act(&mut s, "a", a.clone());
        assert_eq!(serde_json::to_string(&s).unwrap(), before, "{a}");
    }
    // Out of turn: nothing happens either.
    let mut s = s0.clone();
    act(&mut s, "b", json!({ "type": "draw" }));
    act(&mut s, "b", play(vec![vec![t(B, 1), t(B, 2), t(B, 3)], vec![t(K, 7), t(R, 7), t(O, 7)], vec![]]));
    act(&mut s, "zz", json!({ "type": "draw" }));
    act(&mut s, "a", json!({ "type": "rematch" }));
    assert_eq!(serde_json::to_string(&s).unwrap(), before);
    // A malformed action is an error for the main screen, not a change.
    assert!(json_action::<Rummikub>(&before, "a", r#"{"type":"fly"}"#).is_err());
}

#[test]
fn after_opening_the_whole_table_can_be_rearranged() {
    // Table: blue 3-4-5-6 and the black/red/orange 7s. Rack: blue 7, blue 6.
    let groups = vec![vec![t(B, 3), t(B, 4), t(B, 5), t(B, 6)], vec![t(K, 7), t(R, 7), t(O, 7)]];
    let mut s = table(&[("a", vec![t(B, 7), t2(B, 6), t(K, 1)]), ("b", vec![t(K, 2)])], groups, true);
    // The blue 7 goes on the end of the run.
    act(&mut s, "a", play(vec![vec![t(B, 3), t(B, 4), t(B, 5), t(B, 6), t(B, 7)], vec![t(K, 7), t(R, 7), t(O, 7)]]));
    assert_eq!(s.racks["a"], vec![t2(B, 6), t(K, 1)]);
    assert_eq!(s.table[0].len(), 5);
    assert_eq!(s.log.last().unwrap().kind, "play");
    assert_eq!(s.last.as_ref().unwrap().added, vec![t(B, 7)]);
    // Next: b draws, then a tries moves that leave a broken group.
    act(&mut s, "b", json!({ "type": "draw" }));
    act(&mut s, "a", play(vec![
        vec![t(B, 3), t(B, 4), t(B, 5), t2(B, 6)],
        vec![t(B, 6), t(B, 7), t(K, 7)],
        vec![t(R, 7), t(O, 7)],
    ]));
    assert_eq!(s.racks["a"].len(), 2, "a broken group is refused");
    act(&mut s, "a", play(vec![
        vec![t(B, 3), t(B, 4), t(B, 5)],
        vec![t2(B, 6), t(B, 6)],
        vec![t(B, 7), t(K, 7), t(R, 7), t(O, 7)],
    ]));
    assert_eq!(s.racks["a"].len(), 2, "two sixes are no group");
    act(&mut s, "a", play(vec![
        vec![t(B, 3), t(B, 4), t(B, 5), t2(B, 6)],
        vec![t(B, 6), t(B, 7), t(K, 7)],
    ]));
    assert_eq!(s.racks["a"].len(), 2, "every table tile must stay");
}

#[test]
fn a_joker_can_be_taken_by_replacing_it() {
    // Red 4-J-6 on the table; a has the red 5 and blue 9-10.
    let groups = vec![vec![t(R, 4), J1, t(R, 6)]];
    let mut s = table(&[("a", vec![t(R, 5), t(B, 9), t(B, 10), t(K, 1)]), ("b", vec![t(K, 2)])], groups, true);
    act(&mut s, "a", play(vec![vec![t(R, 4), t(R, 5), t(R, 6)], vec![t(B, 9), t(B, 10), J1]]));
    assert_eq!(s.racks["a"], vec![t(K, 1)]);
    let e = s.log.last().unwrap();
    assert!(e.joker, "joker retrieval is a big moment");
    assert_eq!(e.added, 3);
    // The joker cannot go back to the rack.
    let mut s = table(&[("a", vec![t(R, 5), t(K, 1)]), ("b", vec![t(K, 2)])], vec![vec![t(R, 4), J1, t(R, 6)]], true);
    act(&mut s, "a", play(vec![vec![t(R, 4), t(R, 5), t(R, 6)]]));
    assert_eq!(s.racks["a"].len(), 2);
}

#[test]
fn extending_a_run_with_a_joker_is_not_a_retrieval() {
    let before = vec![read_group(&[t(R, 5), t(R, 6), J1]).unwrap().tiles];
    let after = vec![read_group(&[t(R, 5), t(R, 6), J1, t(R, 7)]).unwrap().tiles];
    assert!(!joker_freed(&before, &after));
}

// ---------------------------------------------------------- draw and end

#[test]
fn drawing_takes_one_tile_and_ends_the_turn() {
    let mut s = fresh(3);
    let pool = s.pool.len();
    let top = *s.pool.last().unwrap();
    act(&mut s, "a", json!({ "type": "draw" }));
    assert_eq!(s.racks["a"].len(), 15);
    assert!(s.racks["a"].contains(&top));
    assert_eq!(s.pool.len(), pool - 1);
    assert_eq!(s.current(), "b");
    assert_eq!(s.drawn["a"], top);
    let v: Value = serde_json::from_str(&json_private_view::<Rummikub>(&serde_json::to_string(&s).unwrap(), "a").unwrap()).unwrap();
    assert_eq!(v["drawn"], json!(top));
    assert_eq!(count_tiles(&s), 106);
}

#[test]
fn going_out_wins_the_round() {
    let mut s = table(
        &[("a", vec![t(R, 10), t(R, 11), t(R, 12)]), ("b", vec![t(K, 2), J1]), ("c", vec![t(B, 13)])],
        vec![],
        false,
    );
    act(&mut s, "a", play(vec![vec![t(R, 10), t(R, 11), t(R, 12)]]));
    assert_eq!(s.phase, Phase::Over);
    let r = s.result.as_ref().unwrap();
    assert_eq!(r.kind, "out");
    assert_eq!(r.winners, vec!["a".to_string()]);
    assert_eq!(r.gained["b"], -32);
    assert_eq!(r.gained["c"], -13);
    assert_eq!(r.gained["a"], 45);
    assert_eq!(s.totals["a"], 45);
    assert_eq!(r.racks["b"], vec![t(K, 2), J1], "racks are shown once the round is over");
    // Nothing else happens until the rematch.
    act(&mut s, "b", json!({ "type": "draw" }));
    assert_eq!(s.phase, Phase::Over);
    act(&mut s, "c", json!({ "type": "rematch" }));
    assert_eq!(s.phase, Phase::Play);
    assert_eq!(s.round, 2);
    assert_eq!(s.order, vec!["b", "c", "a"], "the next player starts");
    assert_eq!(s.totals["a"], 45, "totals carry on");
    assert!(s.racks.values().all(|r| r.len() == RACK));
    assert!(s.table.is_empty());
}

#[test]
fn an_empty_pool_ends_when_everyone_passes() {
    let mut s = table(&[("a", vec![t(R, 1), t(B, 13)]), ("b", vec![t(K, 2)]), ("c", vec![t(O, 9), t(O, 1)])], vec![], true);
    s.pool.clear();
    act(&mut s, "a", json!({ "type": "draw" }));
    assert_eq!(s.log.last().unwrap().kind, "pass");
    assert_eq!(s.racks["a"].len(), 2);
    act(&mut s, "b", json!({ "type": "draw" }));
    assert_eq!(s.phase, Phase::Play);
    act(&mut s, "c", json!({ "type": "draw" }));
    assert_eq!(s.phase, Phase::Over);
    let r = s.result.as_ref().unwrap();
    assert_eq!(r.kind, "stuck");
    assert_eq!(r.winners, vec!["b".to_string()]);
    assert_eq!(r.gained["a"], -12);
    assert_eq!(r.gained["c"], -8);
    assert_eq!(r.gained["b"], 20);
}

// ------------------------------------------------------------------- bots

#[test]
fn bot_finds_a_first_meld() {
    let rack = vec![t(R, 10), t(R, 11), t(R, 12), t(B, 2), t(O, 2), t(K, 2), t(B, 9), t(O, 13)];
    let mut s = table(&[("a", rack), ("b", vec![t(K, 13)])], vec![], false);
    let a = Rummikub::bot(&mut s, "a").unwrap();
    Rummikub::action(&mut s, "a", a);
    assert!(s.opened["a"]);
    // It lays both groups: the 2s count once the 30 is reached.
    let mut left = s.racks["a"].clone();
    left.sort();
    assert_eq!(left, vec![t(B, 9), t(O, 13)]);
}

#[test]
fn bot_draws_without_a_first_meld() {
    let rack = vec![t(B, 2), t(O, 2), t(K, 2), t(R, 4), t(R, 5), t(R, 6)];
    let mut s = table(&[("a", rack), ("b", vec![t(K, 13)])], vec![], false);
    assert!(matches!(Rummikub::bot(&mut s, "a"), Some(Action::Draw)));
}

#[test]
fn bot_extends_splits_borrows_and_swaps_jokers() {
    // Extend: a blue 7 onto blue 4-5-6.
    let mut s = table(&[("a", vec![t(B, 7), t(K, 1)]), ("b", vec![t(K, 2)])], vec![vec![t(B, 4), t(B, 5), t(B, 6)]], true);
    let a = Rummikub::bot(&mut s, "a").unwrap();
    Rummikub::action(&mut s, "a", a);
    assert_eq!(s.racks["a"], vec![t(K, 1)]);

    // Split: red 3-4-5-6-7 with a second red 5.
    let run: Vec<Tile> = (3..=7).map(|n| t(R, n)).collect();
    let mut s = table(&[("a", vec![t2(R, 5), t(K, 1)]), ("b", vec![t(K, 2)])], vec![run], true);
    let a = Rummikub::bot(&mut s, "a").unwrap();
    Rummikub::action(&mut s, "a", a);
    assert_eq!(s.racks["a"], vec![t(K, 1)]);
    assert_eq!(s.table.len(), 2);

    // Borrow: black 9-10-11-12 gives its 9 to the red and blue 9 from the rack.
    let mut s = table(
        &[("a", vec![t(R, 9), t(B, 9), t(K, 1)]), ("b", vec![t(K, 2)])],
        vec![vec![t(K, 9), t(K, 10), t(K, 11), t(K, 12)]],
        true,
    );
    let a = Rummikub::bot(&mut s, "a").unwrap();
    Rummikub::action(&mut s, "a", a);
    assert_eq!(s.racks["a"], vec![t(K, 1)]);
    assert!(s.table.iter().all(|g| valid(g)));

    // Joker: red 4-J-6 on the table, a red 5 and orange 8-9 in the rack.
    let mut s = table(
        &[("a", vec![t(R, 5), t(O, 8), t(O, 9), t(K, 1)]), ("b", vec![t(K, 2)])],
        vec![vec![t(R, 4), J1, t(R, 6)]],
        true,
    );
    let a = Rummikub::bot(&mut s, "a").unwrap();
    Rummikub::action(&mut s, "a", a);
    assert_eq!(s.racks["a"], vec![t(K, 1)]);
    assert!(s.log.last().unwrap().joker);
}

#[test]
fn bot_waits_for_its_turn_and_acts_at_the_end() {
    let mut s = fresh(3);
    assert!(Rummikub::bot(&mut s, "b").is_none());
    assert!(Rummikub::bot(&mut s, "zz").is_none());
    assert!(Rummikub::bot(&mut s, "a").is_some());
    // Game over at a table with people: the bots wait for the rematch.
    s.phase = Phase::Over;
    s.bots = vec!["b".into(), "c".into()];
    for p in ["a", "b", "c"] {
        assert!(Rummikub::bot(&mut s, p).is_none());
    }
    s.bots = vec!["a".into(), "b".into(), "c".into()];
    assert!(matches!(Rummikub::bot(&mut s, "a"), Some(Action::Rematch)));
    assert!(Rummikub::bot(&mut s, "b").is_none());
}

#[test]
fn bots_play_whole_games() {
    let mut outs = 0;
    for n in 2..=4 {
        for seed in 0..6u64 {
            let ps = players(n);
            let mut s = Rummikub::setup(&ps, seed);
            let pids: Vec<String> = ps.iter().map(|p| p.pid.clone()).collect();
            let steps = couchlink_core::bot_playout::<Rummikub>(&mut s, &pids, 5_000);
            assert_eq!(s.phase, Phase::Over, "{n} players, seed {seed}: {steps} steps");
            assert_eq!(count_tiles(&s), 106);
            assert!(s.table.iter().all(|g| valid(g)));
            let r = s.result.as_ref().unwrap();
            assert_eq!(r.gained.len(), n);
            assert!(r.winners.iter().all(|w| r.gained[w] >= 0));
            if r.kind == "out" {
                outs += 1;
            }
        }
    }
    assert!(outs > 10, "bots usually go out: {outs} of 18");
}

#[test]
fn an_all_bot_table_deals_again() {
    let mut ps = players(3);
    for p in &mut ps {
        p.bot = true;
    }
    let mut s = Rummikub::setup(&ps, 9);
    let pids: Vec<String> = ps.iter().map(|p| p.pid.clone()).collect();
    for _ in 0..3000 {
        couchlink_core::bot_playout::<Rummikub>(&mut s, &pids, 1);
        if s.round == 2 {
            break;
        }
    }
    assert_eq!(s.round, 2, "the bots dealt a second round");
}

#[test]
fn bot_never_returns_a_no_op() {
    for seed in 0..4u64 {
        let mut s = Rummikub::setup(&players(3), seed);
        for _ in 0..400 {
            if s.phase == Phase::Over {
                break;
            }
            let pid = s.current().to_string();
            let before = serde_json::to_string(&s).unwrap();
            let a = Rummikub::bot(&mut s, &pid).expect("the player to move acts");
            Rummikub::action(&mut s, &pid, a);
            assert_ne!(serde_json::to_string(&s).unwrap(), before, "seed {seed}");
        }
    }
}

#[test]
fn bot_is_fast() {
    // A big rack and a crowded table.
    let mut s = Rummikub::setup(&players(2), 3);
    let pids: Vec<String> = vec!["a".into(), "b".into()];
    couchlink_core::bot_playout::<Rummikub>(&mut s, &pids, 30);
    let mut worst = std::time::Duration::ZERO;
    for _ in 0..200 {
        if s.phase == Phase::Over {
            break;
        }
        let pid = s.current().to_string();
        let t0 = std::time::Instant::now();
        let a = Rummikub::bot(&mut s, &pid).unwrap();
        worst = worst.max(t0.elapsed());
        Rummikub::action(&mut s, &pid, a);
    }
    assert!(worst.as_millis() < 150, "slowest bot call {worst:?}");
}

#[test]
fn bot_only_uses_what_its_seat_knows() {
    for seed in 0..8u64 {
        let mut s = Rummikub::setup(&players(3), seed);
        couchlink_core::bot_playout::<Rummikub>(&mut s, &["a".into(), "b".into(), "c".into()], 10 + seed as usize);
        if s.phase == Phase::Over {
            continue;
        }
        let me = s.current().to_string();
        // Shuffle what it cannot see: the pool and the other racks.
        let mut t = s.clone();
        let mut hidden: Vec<Tile> = t.pool.clone();
        for p in &t.order {
            if *p != me {
                hidden.extend(t.racks[p].iter().copied());
            }
        }
        hidden.reverse();
        for p in t.order.clone() {
            if p != me {
                let n = t.racks[&p].len();
                t.racks.insert(p.clone(), hidden.drain(..n).collect());
            }
        }
        t.pool = hidden;
        let x = format!("{:?}", Rummikub::bot(&mut s.clone(), &me));
        let y = format!("{:?}", Rummikub::bot(&mut t, &me));
        assert_eq!(x, y, "seed {seed}");
    }
}

// -------------------------------------------------------------- the bridge

#[test]
fn json_round_trip() {
    let ps = serde_json::to_string(&players(3)).unwrap();
    let s = json_setup::<Rummikub>(&ps, 5).unwrap();
    let s = json_action::<Rummikub>(&s, "a", r#"{"type":"draw"}"#).unwrap();
    let st: State = serde_json::from_str(&s).unwrap();
    assert_eq!(st.current(), "b");
    assert_eq!(st.racks["a"].len(), 15);
    let p: Value = serde_json::from_str(&json_private_view::<Rummikub>(&s, "b").unwrap()).unwrap();
    assert_eq!(p["my_turn"], json!(true));
    assert_eq!(p["rack"].as_array().unwrap().len(), 14);
    assert_eq!(p["can_draw"], json!(true));
    let spec: Value = serde_json::from_str(&json_private_view::<Rummikub>(&s, "nobody").unwrap()).unwrap();
    assert_eq!(spec["spectator"], json!(true));
    assert!(spec.get("rack").is_none());
}

/// Every tile id in a view, from any "tiles" or "added" list.
fn ids_in(v: &Value, out: &mut Vec<u64>, key: Option<&str>) {
    match v {
        Value::Array(a) => {
            for x in a {
                if let (Some("tiles" | "added"), Some(n)) = (key, x.as_u64()) {
                    out.push(n);
                }
                ids_in(x, out, key);
            }
        }
        Value::Object(m) => {
            for (k, x) in m {
                ids_in(x, out, Some(k));
            }
        }
        _ => {}
    }
}

#[test]
fn the_main_screen_never_sees_a_rack() {
    let ps = players(4);
    let mut s = Rummikub::setup(&ps, 11);
    let pids: Vec<String> = ps.iter().map(|p| p.pid.clone()).collect();
    for step in 0..60 {
        if s.phase == Phase::Over {
            break;
        }
        let json = json_public_view::<Rummikub>(&serde_json::to_string(&s).unwrap()).unwrap();
        let v: Value = serde_json::from_str(&json).unwrap();
        assert!(v.get("rack").is_none() && v.get("racks").is_none() && v.get("drawn").is_none());
        assert!(v["pool"].is_u64(), "the pool is a count");
        let mut ids = vec![];
        ids_in(&v, &mut ids, None);
        let hidden: Vec<u64> = s.racks.values().flatten().chain(s.pool.iter()).map(|&t| t as u64).collect();
        assert!(ids.iter().all(|i| !hidden.contains(i)), "step {step}: a hidden tile in {json}");
        assert_eq!(ids.len(), s.table.iter().map(|g| g.len()).sum::<usize>() + s.last.as_ref().map_or(0, |l| l.added.len()));
        couchlink_core::bot_playout::<Rummikub>(&mut s, &pids, 1);
    }
}
