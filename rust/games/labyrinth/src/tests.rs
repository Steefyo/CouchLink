use super::*;
use couchlink_core::{bot_playout, json_action, json_bot_step, json_private_view, json_public_view, json_setup, players};
use serde_json::{json, Value};

fn act(s: &mut State, pid: &str, a: Value) {
    Labyrinth::action(s, pid, serde_json::from_value(a).unwrap());
}

fn fresh(n: usize) -> State {
    Labyrinth::setup(&players(n), 42)
}

fn snap(s: &State) -> String {
    serde_json::to_string(s).unwrap()
}

/// A board of nothing but crossroads-like corridors: every tile open all round.
fn open_board(s: &mut State) {
    for t in s.board.iter_mut() {
        t.open = 15;
    }
    s.spare.open = 15;
}

#[test]
fn rotation_turns_clockwise() {
    assert_eq!(rotate(NB, 1), EB);
    assert_eq!(rotate(WB, 1), NB);
    assert_eq!(rotate(NB | EB, 2), SB | WB);
    assert_eq!(rotate(NB | SB, 4), NB | SB);
    for o in 0..16 {
        assert_eq!(rotate(rotate(o, 1), 3), o);
    }
}

#[test]
fn board_has_the_right_tiles() {
    for seed in 0..30 {
        let mut rng = Rng::new(seed);
        let (board, spare) = new_board(&mut rng);
        assert_eq!(board.len(), CELLS);
        let all: Vec<Tile> = board.iter().copied().chain([spare]).collect();
        let kind = |t: &Tile| match t.open.count_ones() {
            2 if t.open == (NB | SB) || t.open == (EB | WB) => "straight",
            2 => "corner",
            3 => "tee",
            _ => "bad",
        };
        let count = |k: &str| all.iter().filter(|t| kind(t) == k).count();
        assert_eq!(count("bad"), 0);
        assert_eq!(count("straight"), 12);
        assert_eq!(count("corner"), 20);
        assert_eq!(count("tee"), 18);
        // Every treasure exactly once, none on the start corners.
        let mut ts: Vec<u8> = all.iter().filter_map(|t| t.t).collect();
        ts.sort();
        assert_eq!(ts, (0..TREASURES).collect::<Vec<_>>());
        for c in CORNERS {
            assert!(board[c].t.is_none() && board[c].fixed);
        }
        for (i, t) in board.iter().enumerate() {
            assert_eq!(t.fixed, (i / N) % 2 == 0 && (i % N) % 2 == 0, "cell {i}");
        }
        assert!(!spare.fixed);
    }
}

#[test]
fn setup_deals_secret_stacks() {
    for (n, each) in [(2, 12), (3, 8), (4, 6)] {
        let s = fresh(n);
        assert_eq!(s.order.len(), n);
        let mut all: Vec<u8> = s.seats.values().flat_map(|x| x.stack.clone()).collect();
        assert_eq!(all.len(), each * n);
        all.sort();
        all.dedup();
        assert_eq!(all.len(), each * n, "no treasure twice");
        for seat in s.seats.values() {
            assert_eq!(seat.stack.len(), each);
            assert_eq!(seat.pos, seat.home);
            assert_eq!(seat.home as usize, CORNERS[seat.slot as usize]);
        }
        assert_eq!(s.phase, Phase::Push);
    }
    // Two players start in opposite corners.
    let s = fresh(2);
    assert_eq!(s.seats["a"].home as usize, CORNERS[0]);
    assert_eq!(s.seats["b"].home as usize, CORNERS[2]);
}

#[test]
fn push_shifts_the_line_and_the_spare() {
    let mut s = fresh(2);
    let col = 1u8;
    let before: Vec<Tile> = (0..N).map(|r| s.board[r * N + col as usize]).collect();
    let spare = s.spare;
    act(&mut s, "a", json!({"type": "push", "side": "n", "line": col, "rot": 1}));
    assert_eq!(s.phase, Phase::Move);
    assert_eq!(s.board[col as usize], spare.rotated(1));
    for r in 1..N {
        assert_eq!(s.board[r * N + col as usize], before[r - 1]);
    }
    assert_eq!(s.spare, before[N - 1]);
    assert_eq!(s.last_push, Some(Entry { side: Side::N, line: 1 }));
    assert!(matches!(s.log.last(), Some(Event::Push { side: Side::N, line: 1, .. })));
}

#[test]
fn pushes_from_every_side_are_inverse_pairs() {
    for side in Side::ALL {
        for line in LINES {
            let mut s = fresh(2);
            let board = s.board.clone();
            let spare = s.spare;
            let out = shift(&mut s.board, spare, side, line);
            let back = shift(&mut s.board, out, side.opposite(), line);
            assert_eq!(back, spare);
            assert_eq!(s.board, board);
        }
    }
}

#[test]
fn cannot_push_straight_back() {
    let mut s = fresh(2);
    act(&mut s, "a", json!({"type": "push", "side": "w", "line": 3}));
    let pos = s.seats["a"].pos;
    act(&mut s, "a", json!({"type": "move", "cell": pos}));
    assert_eq!(s.order[s.turn], "b");
    let before = snap(&s);
    act(&mut s, "b", json!({"type": "push", "side": "e", "line": 3}));
    assert_eq!(snap(&s), before, "undoing the last push is refused");
    assert!(!s.legal_entries().contains(&Entry { side: Side::E, line: 3 }));
    assert_eq!(s.legal_entries().len(), 11);
    act(&mut s, "b", json!({"type": "push", "side": "w", "line": 3}));
    assert_eq!(s.phase, Phase::Move, "pushing the same way again is fine");
}

#[test]
fn fixed_lines_and_bad_actions_are_refused() {
    let mut s = fresh(3);
    let before = snap(&s);
    for a in [
        json!({"type": "push", "side": "n", "line": 0}),
        json!({"type": "push", "side": "n", "line": 2}),
        json!({"type": "push", "side": "n", "line": 7}),
        json!({"type": "move", "cell": 0}),
        json!({"type": "rematch"}),
    ] {
        act(&mut s, "a", a);
        assert_eq!(snap(&s), before);
    }
    // Out of turn.
    act(&mut s, "b", json!({"type": "push", "side": "n", "line": 1}));
    assert_eq!(snap(&s), before);
    // Strangers.
    act(&mut s, "zz", json!({"type": "push", "side": "n", "line": 1}));
    assert_eq!(snap(&s), before);
    // Push twice.
    act(&mut s, "a", json!({"type": "push", "side": "n", "line": 1}));
    let pushed = snap(&s);
    act(&mut s, "a", json!({"type": "push", "side": "s", "line": 3}));
    assert_eq!(snap(&s), pushed);
    act(&mut s, "a", json!({"type": "move", "cell": 99}));
    assert_eq!(snap(&s), pushed);
}

#[test]
fn token_on_the_pushed_out_tile_wraps_round() {
    let mut s = fresh(2);
    // Put b on the bottom of column 3, then push column 3 down from the top.
    s.seats.get_mut("b").unwrap().pos = (6 * N + 3) as u8;
    s.seats.get_mut("a").unwrap().pos = (2 * N + 3) as u8;
    act(&mut s, "a", json!({"type": "push", "side": "n", "line": 3}));
    assert_eq!(s.seats["b"].pos, 3, "wrapped to the top");
    assert_eq!(s.seats["a"].pos as usize, 3 * N + 3, "rode the line down one");
    match s.log.last() {
        Some(Event::Push { wrapped, .. }) => assert_eq!(wrapped, &vec!["b".to_string()]),
        e => panic!("{e:?}"),
    }
}

#[test]
fn walks_follow_connected_corridors() {
    let mut s = fresh(2);
    // A closed-off cell: nobody can walk in or out of it.
    for t in s.board.iter_mut() {
        t.open = 0;
    }
    s.board[0].open = EB;
    s.board[1].open = WB | SB;
    s.board[N + 1].open = NB;
    assert_eq!(reachable(&s.board, 0), vec![0, 1, (N + 1) as u8]);
    assert_eq!(path(&s.board, 0, N + 1), Some(vec![0, 1, (N + 1) as u8]));
    // One-sided openings do not connect.
    s.board[2].open = WB;
    assert_eq!(reachable(&s.board, 2), vec![2]);
    assert!(path(&s.board, 0, 2).is_none());
}

#[test]
fn unreachable_square_is_refused_and_staying_is_fine() {
    let mut s = fresh(2);
    act(&mut s, "a", json!({"type": "push", "side": "s", "line": 5}));
    let from = s.seats["a"].pos as usize;
    let reach = reachable(&s.board, from);
    let far = (0..CELLS as u8).find(|c| !reach.contains(c)).expect("some square is out of reach");
    let before = snap(&s);
    act(&mut s, "a", json!({"type": "move", "cell": far}));
    assert_eq!(snap(&s), before);
    act(&mut s, "a", json!({"type": "move", "cell": from}));
    assert_eq!(s.phase, Phase::Push);
    assert_eq!(s.order[s.turn], "b");
    assert_eq!(s.turns, 1);
}

#[test]
fn finding_treasures_then_going_home_wins() {
    let mut s = fresh(2);
    open_board(&mut s);
    let home = s.seats["a"].home;
    let stack = s.seats["a"].stack.clone();
    for (k, &t) in stack.iter().enumerate() {
        // a pushes somewhere harmless, then walks onto the treasure.
        act(&mut s, "a", json!({"type": "push", "side": if k % 2 == 0 { "n" } else { "s" }, "line": 1}));
        assert_eq!(s.phase, Phase::Move);
        match s.board.iter().position(|x| x.t == Some(t)) {
            Some(cell) => act(&mut s, "a", json!({"type": "move", "cell": cell})),
            None => {
                // The treasure is on the spare: stay and let b push it back in.
                let p = s.seats["a"].pos;
                act(&mut s, "a", json!({"type": "move", "cell": p}));
                act(&mut s, "b", json!({"type": "push", "side": "w", "line": 5}));
                let p = s.seats["b"].pos;
                act(&mut s, "b", json!({"type": "move", "cell": p}));
                act(&mut s, "a", json!({"type": "push", "side": "e", "line": 3}));
                let cell = s.board.iter().position(|x| x.t == Some(t)).expect("back on the board");
                act(&mut s, "a", json!({"type": "move", "cell": cell}));
            }
        }
        assert_eq!(s.seats["a"].found, k + 1, "treasure {k}");
        match s.log.last() {
            Some(Event::Move { found, count, last, .. }) => {
                assert_eq!(*found, Some(t));
                assert_eq!(*count, k + 1);
                assert_eq!(*last, k + 1 == stack.len());
            }
            e => panic!("{e:?}"),
        }
        assert_eq!(s.phase, Phase::Push);
        // b just stays put.
        act(&mut s, "b", json!({"type": "push", "side": "e", "line": 5}));
        let p = s.seats["b"].pos;
        act(&mut s, "b", json!({"type": "move", "cell": p}));
    }
    assert!(s.seats["a"].going_home());
    let v = serde_json::to_value(Labyrinth::private_view(&s, "a")).unwrap();
    assert!(v["target"].is_null());
    assert_eq!(v["left"], 0);
    // Not home yet: no win for standing somewhere else.
    act(&mut s, "a", json!({"type": "push", "side": "n", "line": 5}));
    let away = s.seats["a"].pos;
    assert_ne!(away, home);
    act(&mut s, "a", json!({"type": "move", "cell": home}));
    assert_eq!(s.phase, Phase::Over);
    assert_eq!(s.winner.as_deref(), Some("a"));
    assert!(matches!(s.log.last(), Some(Event::Move { won: true, .. })));
    // Nothing moves once it is over, until a rematch.
    let over = snap(&s);
    act(&mut s, "b", json!({"type": "push", "side": "n", "line": 1}));
    assert_eq!(snap(&s), over);
    act(&mut s, "b", json!({"type": "rematch"}));
    assert_eq!(s.phase, Phase::Push);
    assert_eq!(s.order, vec!["b".to_string(), "a".to_string()]);
    assert_eq!(s.game, 2);
    assert!(s.seats.values().all(|x| x.found == 0 && x.pos == x.home));
    assert!(s.winner.is_none() && s.log.is_empty() && s.last_push.is_none());
}

#[test]
fn treasure_only_counts_when_it_is_your_current_card() {
    let mut s = fresh(2);
    open_board(&mut s);
    let other = s.seats["a"].stack[1];
    act(&mut s, "a", json!({"type": "push", "side": "n", "line": 1}));
    if let Some(cell) = s.board.iter().position(|x| x.t == Some(other)) {
        act(&mut s, "a", json!({"type": "move", "cell": cell}));
        assert_eq!(s.seats["a"].found, 0);
        assert!(matches!(s.log.last(), Some(Event::Move { found: None, .. })));
    }
}

#[test]
fn turn_order_cycles_through_everyone() {
    let mut s = fresh(4);
    let mut seen = vec![];
    for _ in 0..8 {
        let p = s.order[s.turn].clone();
        seen.push(p.clone());
        let a = Labyrinth::bot(&mut s, &p).unwrap();
        Labyrinth::action(&mut s, &p, a);
        let a = Labyrinth::bot(&mut s, &p).unwrap();
        Labyrinth::action(&mut s, &p, a);
    }
    assert_eq!(seen, ["a", "b", "c", "d", "a", "b", "c", "d"]);
    assert_eq!(s.round, 3);
}

#[test]
fn public_view_hides_stacks_and_targets() {
    let mut s = fresh(3);
    open_board(&mut s);
    let v = serde_json::to_value(Labyrinth::public_view(&s)).unwrap();
    let text = v.to_string();
    for k in ["stack", "target", "previews", "reach", "left", "rng"] {
        assert!(!text.contains(&format!("\"{k}\"")), "public view leaks {k}");
    }
    for p in &s.order {
        assert_eq!(v["seats"][p]["found"], json!([]));
        assert_eq!(v["seats"][p]["total"], 8);
    }
    // After a treasure is found, only that one is revealed.
    let t = s.seats["a"].stack[0];
    act(&mut s, "a", json!({"type": "push", "side": "n", "line": 1}));
    if let Some(cell) = s.board.iter().position(|x| x.t == Some(t)) {
        act(&mut s, "a", json!({"type": "move", "cell": cell}));
        let v = serde_json::to_value(Labyrinth::public_view(&s)).unwrap();
        assert_eq!(v["seats"]["a"]["found"], json!([t]));
        assert!(!v.to_string().contains("\"stack\""));
    }
    // The next card in a's stack appears nowhere in the public view as a
    // target: only the phone gets it.
    let me = serde_json::to_value(Labyrinth::private_view(&s, "a")).unwrap();
    assert_eq!(me["target"], json!(s.seats["a"].target()));
    assert_eq!(me["me"], "a");
}

#[test]
fn private_view_has_previews_and_reach() {
    let mut s = fresh(2);
    let me = serde_json::to_value(Labyrinth::private_view(&s, "a")).unwrap();
    assert_eq!(me["previews"].as_array().unwrap().len(), 12 * 4);
    assert_eq!(me["reach"].as_array().unwrap().len(), 0);
    let other = serde_json::to_value(Labyrinth::private_view(&s, "b")).unwrap();
    assert_eq!(other["previews"].as_array().unwrap().len(), 0);
    assert_eq!(other["target"], json!(s.seats["b"].target()));
    // A preview matches what the push really does.
    let p = me["previews"].as_array().unwrap().iter().find(|p| p["side"] == "w" && p["line"] == 1 && p["rot"] == 2).unwrap().clone();
    act(&mut s, "a", json!({"type": "push", "side": "w", "line": 1, "rot": 2}));
    let me = serde_json::to_value(Labyrinth::private_view(&s, "a")).unwrap();
    assert_eq!(p["at"], json!(s.seats["a"].pos));
    assert_eq!(p["reach"], me["reach"]);
    assert!(me["reach"].as_array().unwrap().contains(&json!(s.seats["a"].pos)));
    let spect = serde_json::to_value(Labyrinth::private_view(&s, "zz")).unwrap();
    assert_eq!(spect["spectator"], true);
    assert!(spect.get("target").is_none());
}

#[test]
fn bot_takes_a_reachable_treasure() {
    for seed in 0..40 {
        let mut s = Labyrinth::setup(&players(2), seed);
        let a = Labyrinth::bot(&mut s, "a").unwrap();
        Labyrinth::action(&mut s, "a", a);
        let me = s.seats["a"].clone();
        let reach = reachable(&s.board, me.pos as usize);
        let goal = goal_cell(&s.board, &me);
        let a = Labyrinth::bot(&mut s, "a").unwrap();
        if let (Some(g), Action::Move { cell }) = (goal, &a) {
            if reach.contains(&(g as u8)) {
                assert_eq!(*cell as usize, g, "seed {seed}");
            }
        }
        Labyrinth::action(&mut s, "a", a);
        assert_eq!(s.phase, Phase::Push);
    }
}

#[test]
fn bot_waits_its_turn_and_never_no_ops() {
    let mut s = fresh(3);
    for p in ["b", "c", "zz"] {
        assert!(Labyrinth::bot(&mut s, p).is_none());
    }
    for _ in 0..200 {
        if s.phase == Phase::Over {
            break;
        }
        let p = s.order[s.turn].clone();
        let json = snap(&s);
        let next = json_bot_step::<Labyrinth>(&json, &p).unwrap();
        assert!(next.is_some(), "the bot always acts on its turn");
        s = serde_json::from_str(&next.unwrap()).unwrap();
    }
}

#[test]
fn bots_play_whole_games() {
    for n in 2..=4 {
        for seed in 0..6 {
            let mut s = Labyrinth::setup(&players(n), seed * 31 + n as u64);
            let pids = s.order.clone();
            let steps = bot_playout::<Labyrinth>(&mut s, &pids, 20_000);
            assert_eq!(s.phase, Phase::Over, "{n} players, seed {seed}: {steps} steps");
            let w = s.winner.clone().unwrap();
            let ws = &s.seats[&w];
            assert!(ws.going_home() && ws.pos == ws.home);
            eprintln!("{n} players, seed {seed}: {} turns", s.turns);
            // Greedy bots should finish in a reasonable number of turns.
            assert!(s.turns < 400, "{n} players, seed {seed}: {} turns", s.turns);
            // The bot is silent once the game is over.
            for p in &pids {
                assert!(Labyrinth::bot(&mut s, p).is_none());
            }
        }
    }
}

#[test]
fn bot_is_fast() {
    let mut s = fresh(4);
    let t = std::time::Instant::now();
    for _ in 0..50 {
        let mut c = s.clone();
        Labyrinth::bot(&mut c, "a");
    }
    // Native debug build: well under 100 ms per call even unoptimised.
    assert!(t.elapsed().as_millis() < 50 * 100);
    let a = Labyrinth::bot(&mut s, "a").unwrap();
    Labyrinth::action(&mut s, "a", a);
}

#[test]
fn json_bridge_round_trip() {
    let st = json_setup::<Labyrinth>(r#"[{"pid":"a","name":"A","color":"blue"},{"pid":"b"},{"pid":"c"}]"#, 9).unwrap();
    let st = json_action::<Labyrinth>(&st, "a", r#"{"type":"push","side":"e","line":5,"rot":3}"#).unwrap();
    assert!(json_action::<Labyrinth>(&st, "a", r#"{"type":"nonsense"}"#).is_err());
    let pv: Value = serde_json::from_str(&json_public_view::<Labyrinth>(&st).unwrap()).unwrap();
    assert_eq!(pv["phase"], "move");
    assert_eq!(pv["forbidden"], json!({"side": "w", "line": 5}));
    assert_eq!(pv["log"][0]["type"], "push");
    assert_eq!(pv["board"].as_array().unwrap().len(), CELLS);
    let me: Value = serde_json::from_str(&json_private_view::<Labyrinth>(&st, "a").unwrap()).unwrap();
    assert!(!me["reach"].as_array().unwrap().is_empty());
    let back: State = serde_json::from_str(&st).unwrap();
    assert_eq!(serde_json::to_string(&back).unwrap(), st);
}
