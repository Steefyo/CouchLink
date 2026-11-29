use super::*;
use couchlink_core::{bot_playout, json_action, json_private_view, json_public_view, json_setup, players};
use engine::Outcome;
use serde_json::{json, Value};

fn act(s: &mut State, pid: &str, a: Value) {
    ConnectFour::action(s, pid, serde_json::from_value(a).unwrap());
}

fn drop(s: &mut State, pid: &str, col: i64) {
    act(s, pid, json!({"type": "drop", "col": col}));
}

/// Drops for whoever is to move.
fn drops(s: &mut State, cols: &[i64]) {
    for &c in cols {
        let pid = s.order[s.turn].clone();
        drop(s, &pid, c);
    }
}

/// A game in play with "a" (seat 0) to move first.
fn fresh(pop_out: bool) -> State {
    let mut s = ConnectFour::setup(&players(2), 1);
    act(&mut s, "a", json!({"type": "config", "starter": "a", "pop_out": pop_out}));
    act(&mut s, "a", json!({"type": "start"}));
    assert_eq!(s.phase, Phase::Play);
    assert_eq!(s.turn, 0);
    s
}

/// A board from rows top to bottom: 'x' seat 0, 'o' seat 1, '.' empty.
fn board(rows: [&str; ROWS]) -> Vec<i8> {
    rows.iter()
        .flat_map(|r| r.chars().map(|ch| match ch {
            'x' => 0,
            'o' => 1,
            _ => EMPTY,
        }))
        .collect()
}

fn at(s: &State, r: usize, c: usize) -> i8 {
    s.board[idx(r, c)]
}

fn json_of<T: Serialize>(v: &T) -> Value {
    serde_json::to_value(v).unwrap()
}

// ------------------------------------------------------------------ setup

#[test]
fn setup_waits_for_the_host_with_default_options() {
    let s = ConnectFour::setup(&players(2), 3);
    assert_eq!(s.phase, Phase::Setup);
    assert_eq!(s.order, vec!["a", "b"]);
    assert_eq!(s.board, vec![EMPTY; CELLS]);
    assert_eq!(s.settings, Settings { starter: "random".into(), pop_out: false });
    assert_eq!(s.wins.len(), 2);
    let pv = json_of(&ConnectFour::public_view(&s));
    assert_eq!(pv["phase"], "setup");
    assert_eq!(pv["host"], "a");
    assert!(pv["turn"].is_null());
}

#[test]
fn only_the_host_sets_options_and_bad_values_change_nothing() {
    let mut s = ConnectFour::setup(&players(2), 3);
    act(&mut s, "b", json!({"type": "config", "pop_out": true}));
    assert!(!s.settings.pop_out);
    act(&mut s, "b", json!({"type": "start"}));
    assert_eq!(s.phase, Phase::Setup);
    act(&mut s, "a", json!({"type": "config", "starter": "zed"}));
    assert_eq!(s.settings.starter, "random");
    act(&mut s, "a", json!({"type": "config", "starter": "b", "pop_out": true}));
    assert_eq!(s.settings, Settings { starter: "b".into(), pop_out: true });
    // No moves before the start.
    drop(&mut s, "b", 3);
    assert_eq!(s.board, vec![EMPTY; CELLS]);
    act(&mut s, "a", json!({"type": "start"}));
    assert_eq!(s.phase, Phase::Play);
    assert_eq!(s.order[s.turn], "b", "the chosen starter moves first");
    // Options are fixed once the game runs.
    act(&mut s, "a", json!({"type": "config", "pop_out": false}));
    assert!(s.settings.pop_out);
}

#[test]
fn a_random_starter_comes_from_the_rng() {
    let firsts: std::collections::BTreeSet<usize> = (0..30)
        .map(|seed| {
            let mut s = ConnectFour::setup(&players(2), seed);
            act(&mut s, "a", json!({"type": "start"}));
            s.turn
        })
        .collect();
    assert_eq!(firsts.len(), 2);
}

#[test]
fn spectators_and_short_tables_cannot_act() {
    let mut s = fresh(false);
    drop(&mut s, "zed", 3);
    assert_eq!(s.moves, 0);
    let v = json_of(&ConnectFour::private_view(&s, "zed"));
    assert_eq!(v["spectator"], true);
    assert!(v.get("drops").is_none());
    let mut lone = ConnectFour::setup(&players(1), 1);
    act(&mut lone, "a", json!({"type": "start"}));
    assert_eq!(lone.phase, Phase::Setup);
    assert!(ConnectFour::bot(&mut lone, "a").is_none());
}

// ------------------------------------------------------------------ moves

#[test]
fn discs_fall_to_the_bottom_and_stack() {
    let mut s = fresh(false);
    drop(&mut s, "a", 3);
    assert_eq!(at(&s, 5, 3), 0);
    drop(&mut s, "b", 3);
    assert_eq!(at(&s, 4, 3), 1);
    let l = s.last.clone().unwrap();
    assert_eq!((l.by.as_str(), l.kind, l.col, l.row), ("b", Kind::Drop, 3, 4));
    assert_eq!(s.moves, 2);
    assert_eq!(s.turn, 0);
}

#[test]
fn out_of_turn_out_of_range_and_full_column_change_nothing() {
    let mut s = fresh(false);
    drop(&mut s, "b", 3);
    assert_eq!(s.moves, 0, "not b's turn");
    for bad in [-1, 7, 99] {
        drop(&mut s, "a", bad);
    }
    act(&mut s, "a", json!({"type": "pop", "col": 3}));
    assert_eq!(s.moves, 0);
    drops(&mut s, &[0, 0, 0, 0, 0, 0]);
    assert_eq!(s.moves, 6);
    let before = s.board.clone();
    drop(&mut s, "a", 0);
    assert_eq!(s.board, before, "column 0 is full");
    assert_eq!(s.turn, 0);
    // Pops are off in a plain game.
    act(&mut s, "a", json!({"type": "pop", "col": 0}));
    assert_eq!(s.board, before);
    act(&mut s, "a", json!({"type": "rematch"}));
    assert_eq!(s.phase, Phase::Play, "no rematch mid-game");
}

#[test]
fn private_view_lists_landing_rows_on_your_turn_only() {
    let mut s = fresh(false);
    drops(&mut s, &[2, 2]);
    let a = json_of(&ConnectFour::private_view(&s, "a"));
    let b = json_of(&ConnectFour::private_view(&s, "b"));
    assert_eq!(a["my_turn"], true);
    assert_eq!(b["my_turn"], false);
    assert_eq!(a["drops"].as_array().unwrap().len(), 7);
    assert_eq!(a["drops"][2], json!({"col": 2, "row": 3}));
    assert_eq!(a["drops"][0], json!({"col": 0, "row": 5}));
    assert!(b["drops"].as_array().unwrap().is_empty());
    assert!(a["pops"].as_array().unwrap().is_empty());
    assert_eq!(a["is_host"], true);
    assert_eq!(b["is_host"], false);
}

// ------------------------------------------------------------------- wins

#[test]
fn horizontal_four_wins() {
    let mut s = fresh(false);
    drops(&mut s, &[0, 0, 1, 1, 2, 2, 3]);
    assert_eq!(s.phase, Phase::Over);
    assert_eq!(s.winner.as_deref(), Some("a"));
    assert_eq!(s.end, Some(End::Four));
    assert_eq!(s.line, vec![idx(5, 0) as u8, idx(5, 1) as u8, idx(5, 2) as u8, idx(5, 3) as u8]);
    assert_eq!(s.wins["a"], 1);
    let before = s.board.clone();
    drop(&mut s, "b", 4);
    assert_eq!(s.board, before, "no moves after the game");
}

#[test]
fn vertical_four_wins() {
    let mut s = fresh(false);
    drops(&mut s, &[6, 5, 6, 5, 6, 5, 0, 5]);
    assert_eq!(s.winner.as_deref(), Some("b"));
    assert_eq!(s.line, (2..6).map(|r| idx(r, 5) as u8).collect::<Vec<_>>());
}

#[test]
fn diagonal_four_wins() {
    let mut s = fresh(false);
    drops(&mut s, &[0, 1, 1, 2, 3, 2, 2, 3, 6, 3]);
    assert_eq!(s.phase, Phase::Play);
    drops(&mut s, &[3]);
    assert_eq!(s.winner.as_deref(), Some("a"));
    assert_eq!(s.line, vec![idx(2, 3) as u8, idx(3, 2) as u8, idx(4, 1) as u8, idx(5, 0) as u8]);
    // The other diagonal direction, mirrored.
    let mut m = fresh(false);
    drops(&mut m, &[6, 5, 5, 4, 3, 4, 4, 3, 0, 3, 3]);
    assert_eq!(m.winner.as_deref(), Some("a"));
}

#[test]
fn five_in_a_row_lights_all_five() {
    let mut s = fresh(false);
    s.board = board([".......", ".......", ".......", ".......", "...oo..", "xx.xx.o"]);
    drop(&mut s, "a", 2);
    assert_eq!(s.line.len(), 5);
}

#[test]
fn a_full_board_without_four_is_a_draw() {
    let mut s = fresh(false);
    s.board = board(["xoxoxox", "ooxxoox", "oxoxoxo", "xoxoxox", "xoxoxox", "oxoxoxo"]);
    s.board[idx(0, 0)] = EMPTY;
    s.moves = 41;
    drop(&mut s, "a", 0);
    assert_eq!(s.phase, Phase::Over);
    assert_eq!(s.end, Some(End::Full));
    assert_eq!(s.winner, None);
    assert!(s.line.is_empty());
    assert_eq!(s.draws, 1);
}

#[test]
fn rematch_alternates_the_starter_and_keeps_the_tally() {
    let mut s = fresh(false);
    drops(&mut s, &[0, 1, 0, 1, 0, 1, 0]);
    assert_eq!(s.winner.as_deref(), Some("a"));
    act(&mut s, "b", json!({"type": "rematch"}));
    assert_eq!(s.phase, Phase::Play);
    assert_eq!(s.order[s.turn], "b");
    assert_eq!(s.board, vec![EMPTY; CELLS]);
    assert_eq!(s.round, 2);
    assert_eq!(s.wins["a"], 1);
    drops(&mut s, &[0, 1, 0, 1, 0, 1, 0]);
    assert_eq!(s.winner.as_deref(), Some("b"));
    assert_eq!(s.wins["b"], 1);
    // Only the host goes back to the options.
    act(&mut s, "b", json!({"type": "settings"}));
    assert_eq!(s.phase, Phase::Over);
    act(&mut s, "a", json!({"type": "settings"}));
    assert_eq!(s.phase, Phase::Setup);
    assert_eq!(s.board, vec![EMPTY; CELLS]);
    assert!(s.winner.is_none());
    assert_eq!(s.wins["a"] + s.wins["b"], 2);
}

// ---------------------------------------------------------------- Pop Out

#[test]
fn pop_out_pulls_your_own_bottom_disc_and_the_column_drops() {
    let mut s = fresh(true);
    drops(&mut s, &[3, 3, 3]);
    // b may not pop a's disc.
    act(&mut s, "b", json!({"type": "pop", "col": 3}));
    assert_eq!(s.moves, 3);
    let b = json_of(&ConnectFour::private_view(&s, "b"));
    assert!(b["pops"].as_array().unwrap().is_empty());
    drops(&mut s, &[0]);
    let a = json_of(&ConnectFour::private_view(&s, "a"));
    assert_eq!(a["pops"], json!([3]));
    act(&mut s, "a", json!({"type": "pop", "col": 3}));
    assert_eq!(s.moves, 5);
    assert_eq!((at(&s, 5, 3), at(&s, 4, 3), at(&s, 3, 3)), (1, 0, EMPTY));
    let l = s.last.clone().unwrap();
    assert_eq!((l.kind, l.col, l.row), (Kind::Pop, 3, 5));
    assert_eq!(s.turn, 1);
}

#[test]
fn a_pop_that_makes_four_for_both_wins_for_the_popper() {
    let mut s = fresh(true);
    s.board = board([".......", ".......", ".......", "x......", "oxxx...", "xooo..."]);
    act(&mut s, "a", json!({"type": "pop", "col": 0}));
    assert_eq!(s.phase, Phase::Over);
    assert_eq!(s.winner.as_deref(), Some("a"));
    // Only the popper's line lights up.
    assert_eq!(s.line, (0..4).map(|c| idx(4, c) as u8).collect::<Vec<_>>());
}

#[test]
fn a_pop_that_makes_four_only_for_the_opponent_loses() {
    let mut s = fresh(true);
    s.board = board([".......", ".......", ".......", ".......", "o......", "xooo..."]);
    act(&mut s, "a", json!({"type": "pop", "col": 0}));
    assert_eq!(s.winner.as_deref(), Some("b"));
    // The bot never makes that pop.
    let mut t = fresh(true);
    t.board = board([".......", ".......", ".......", ".......", "o......", "xooo..."]);
    let pos = t.pos();
    assert_eq!(pos.outcome(Mv::Pop(0)).1, Outcome::Loss);
    for seed in 0..5 {
        t.rng = Rng::new(seed);
        let a = ConnectFour::bot(&mut t, "a").unwrap();
        assert!(matches!(a, Action::Drop { col: 4 }), "blocks b's row: {a:?}");
    }
}

#[test]
fn pop_out_full_board_goes_on_while_a_pop_is_possible() {
    let mut s = fresh(true);
    s.board = board(["xoxoxox", "ooxxoox", "oxoxoxo", "xoxoxox", "xoxoxox", "oxoxoxo"]);
    s.board[idx(0, 0)] = EMPTY;
    drop(&mut s, "a", 0);
    assert_eq!(s.phase, Phase::Play, "b can pop");
    assert_eq!(s.turn, 1);
    let b = json_of(&ConnectFour::private_view(&s, "b"));
    assert!(b["drops"].as_array().unwrap().is_empty());
    assert_eq!(b["pops"], json!([0, 2, 4, 6]));
}

#[test]
fn pop_out_draws_by_repetition() {
    let mut s = fresh(true);
    for _ in 0..2 {
        drops(&mut s, &[0, 6]);
        act(&mut s, "a", json!({"type": "pop", "col": 0}));
        act(&mut s, "b", json!({"type": "pop", "col": 6}));
    }
    assert_eq!(s.phase, Phase::Over);
    assert_eq!(s.end, Some(End::Repeat));
    assert_eq!(s.winner, None);
}

// ---------------------------------------------------------------- engine

#[test]
fn bitboards_match_the_grid_rules() {
    let mut rng = Rng::new(9);
    for game in 0..40 {
        let mut s = fresh(game % 2 == 1);
        while s.phase == Phase::Play {
            let pos = s.pos();
            let moves = pos.legal();
            let m = moves[rng.below(moves.len())];
            let (next, o) = pos.outcome(m);
            let pid = s.order[s.turn].clone();
            let mover = s.turn;
            match m {
                Mv::Drop(c) => drop(&mut s, &pid, c as i64),
                Mv::Pop(c) => act(&mut s, &pid, json!({"type": "pop", "col": c})),
            }
            match o {
                Outcome::Win => assert_eq!(s.winner.as_ref(), Some(&s.order[mover])),
                Outcome::Loss => assert_eq!(s.winner.as_ref(), Some(&s.order[1 - mover])),
                Outcome::None => {
                    assert!(s.winner.is_none());
                    assert_eq!(s.pos(), next, "same board after {m:?}");
                }
            }
        }
    }
}

#[test]
fn threats_find_the_cells_that_complete_four() {
    let s = {
        let mut s = fresh(false);
        drops(&mut s, &[1, 1, 2, 2, 3, 3]);
        s
    };
    let pos = s.pos();
    let t = engine::threats(pos.cur, pos.mask);
    assert_eq!(t, engine::bit(0, 0) | engine::bit(4, 0));
    assert!(pos.can_win_now());
}

// -------------------------------------------------------------------- bot

fn bot_col(s: &mut State) -> i64 {
    let pid = s.order[s.turn].clone();
    match ConnectFour::bot(s, &pid).expect("bot moves") {
        Action::Drop { col } => col,
        a => panic!("expected a drop, got {a:?}"),
    }
}

/// Pids that land on each level.
fn pid_at(level_wanted: Level) -> String {
    (0..100).map(|i| format!("p{i}")).find(|p| level(p) == level_wanted).unwrap()
}

fn table(a: &str, b: &str) -> Vec<Player> {
    vec![Player::new(a), Player::new(b)]
}

#[test]
fn both_levels_exist_and_follow_the_pid() {
    let e = pid_at(Level::Easy);
    let n = pid_at(Level::Normal);
    assert_ne!(e, n);
    assert_eq!(level(&e), level(&e.clone()));
    let s = ConnectFour::setup(&table(&e, &n), 1);
    let pv = json_of(&ConnectFour::public_view(&s));
    assert_eq!(pv["levels"][&e], "easy");
    assert_eq!(pv["levels"][&n], "normal");
}

#[test]
fn every_level_takes_a_win_and_blocks_a_loss() {
    for lv in [Level::Easy, Level::Normal] {
        let me = pid_at(lv);
        for seed in 0..6 {
            let mut s = ConnectFour::setup(&table(&me, "zz"), seed);
            act(&mut s, &me, json!({"type": "config", "starter": me}));
            act(&mut s, &me, json!({"type": "start"}));
            // Win: three in the bottom row, open on the right.
            s.board = board([".......", ".......", ".......", ".......", "oo.o...", "xxx.o.."]);
            assert_eq!(bot_col(&mut s), 3, "{lv:?} takes the win");
            // Block: the opponent has three in a column.
            s.board = board([".......", ".......", ".......", "....o..", "x...o..", "x.x.o.."]);
            assert_eq!(bot_col(&mut s), 4, "{lv:?} blocks");
            // Both: winning beats blocking.
            s.board = board([".......", ".......", ".......", "x...o..", "x...o..", "x...o.x"]);
            assert_eq!(bot_col(&mut s), 0, "{lv:?} wins rather than blocks");
        }
    }
}

#[test]
fn bot_avoids_giving_away_the_cell_above() {
    // o threatens to win at column 5, row 4 (just above the empty cell in
    // column 5): dropping into column 5 hands it over.
    let me = pid_at(Level::Easy);
    for seed in 0..12 {
        let mut s = ConnectFour::setup(&table(&me, "zz"), seed);
        act(&mut s, &me, json!({"type": "config", "starter": me}));
        act(&mut s, &me, json!({"type": "start"}));
        s.board = board([".......", ".......", ".......", ".......", "..ooo..", "..xxo.."]);
        // o wins at (4,1) or (4,5) once those are reachable: both are
        // one disc up, so neither column 1 nor 5 may be played.
        let c = bot_col(&mut s);
        assert!(c != 1 && c != 5, "seed {seed}: played {c}");
    }
}

#[test]
fn bot_hosts_start_and_bots_wait_after_the_game() {
    let mut s = ConnectFour::setup(&players(2), 4);
    assert!(ConnectFour::bot(&mut s, "b").is_none(), "only the host starts");
    assert!(matches!(ConnectFour::bot(&mut s, "a"), Some(Action::Start)));
    let mut s = fresh(false);
    assert!(ConnectFour::bot(&mut s, "b").is_none(), "not b's turn");
    drops(&mut s, &[0, 1, 0, 1, 0, 1, 0]);
    assert!(ConnectFour::bot(&mut s, "a").is_none());
    assert!(ConnectFour::bot(&mut s, "b").is_none());
}

#[test]
fn bot_actions_always_change_the_state() {
    for seed in 0..6 {
        for pop in [false, true] {
            let mut s = ConnectFour::setup(&players(2), seed);
            act(&mut s, "a", json!({"type": "config", "pop_out": pop}));
            let mut guard = 0;
            while s.phase != Phase::Over && guard < 400 {
                guard += 1;
                let mut acted = false;
                for pid in s.order.clone() {
                    let before = serde_json::to_string(&s).unwrap();
                    if let Some(a) = ConnectFour::bot(&mut s, &pid) {
                        let mid = serde_json::to_string(&s).unwrap();
                        ConnectFour::action(&mut s, &pid, a);
                        assert_ne!(serde_json::to_string(&s).unwrap(), mid, "no-op bot action (seed {seed})");
                        acted = true;
                    } else {
                        assert_eq!(serde_json::to_string(&s).unwrap(), before);
                    }
                }
                assert!(acted, "someone acts until the game is over");
            }
            assert_eq!(s.phase, Phase::Over);
        }
    }
}

#[test]
fn bots_play_whole_games_for_many_seeds() {
    let mut ends = std::collections::BTreeMap::new();
    for seed in 0..8 {
        for pop in [false, true] {
            let mut s = ConnectFour::setup(&players(2), seed);
            s.settings.pop_out = pop;
            let pids = s.order.clone();
            let steps = bot_playout::<ConnectFour>(&mut s, &pids, 500);
            assert_eq!(s.phase, Phase::Over, "seed {seed} pop {pop}: stalled after {steps}");
            assert!(steps >= 8, "a real game");
            *ends.entry(format!("{:?}", s.end.unwrap())).or_insert(0) += 1;
            if pop {
                assert!(s.moves <= POP_MOVE_LIMIT);
            } else {
                assert!(s.moves <= CELLS as u32);
            }
        }
    }
    assert!(ends.contains_key("Four"), "{ends:?}");
}

#[test]
fn normal_beats_easy_more_often_than_not() {
    let e = pid_at(Level::Easy);
    let n = pid_at(Level::Normal);
    let (mut normal, mut easy) = (0, 0);
    for seed in 0..10 {
        let mut s = ConnectFour::setup(&table(&e, &n), seed);
        // Alternate who starts.
        let starter = if seed % 2 == 0 { e.clone() } else { n.clone() };
        act(&mut s, &e, json!({"type": "config", "starter": starter}));
        let pids = s.order.clone();
        bot_playout::<ConnectFour>(&mut s, &pids, 200);
        assert_eq!(s.phase, Phase::Over);
        match s.winner.as_deref() {
            Some(w) if w == n => normal += 1,
            Some(_) => easy += 1,
            None => {}
        }
    }
    assert!(normal > easy, "normal {normal} vs easy {easy}");
    assert!(normal >= 6, "normal {normal} of 10");
}

#[test]
fn search_stays_within_its_budget() {
    let s = fresh(false);
    let n = engine::nodes_for(&s.pos(), Level::Normal);
    assert!(n > 100 && n < 2_000_000, "{n} nodes from the empty board");
}

// ------------------------------------------------------------------- JSON

#[test]
fn json_round_trip_and_views() {
    let ps = serde_json::to_string(&players(2)).unwrap();
    let mut st = json_setup::<ConnectFour>(&ps, 5).unwrap();
    st = json_action::<ConnectFour>(&st, "a", r#"{"type":"config","starter":"a"}"#).unwrap();
    st = json_action::<ConnectFour>(&st, "a", r#"{"type":"start"}"#).unwrap();
    st = json_action::<ConnectFour>(&st, "a", r#"{"type":"drop","col":3}"#).unwrap();
    let s: State = serde_json::from_str(&st).unwrap();
    assert_eq!(at(&s, 5, 3), 0);
    assert_eq!(serde_json::to_string(&s).unwrap(), st, "state survives a round trip");
    assert!(json_action::<ConnectFour>(&st, "a", r#"{"type":"nope"}"#).is_err());
    let pv: Value = serde_json::from_str(&json_public_view::<ConnectFour>(&st).unwrap()).unwrap();
    assert_eq!(pv["board"].as_array().unwrap().len(), CELLS);
    assert_eq!(pv["turn"], "b");
    assert_eq!(pv["last"]["col"], 3);
    let me: Value = serde_json::from_str(&json_private_view::<ConnectFour>(&st, "b").unwrap()).unwrap();
    assert_eq!(me["my_turn"], true);
    assert_eq!(me["board"], pv["board"], "phones see the same board");
}

#[test]
fn public_view_holds_no_hidden_or_private_data() {
    let mut s = fresh(true);
    drops(&mut s, &[3, 3, 2]);
    let pv = serde_json::to_string(&ConnectFour::public_view(&s)).unwrap();
    for key in ["rng", "history", "drops", "pops", "my_turn", "is_host", "\"me\""] {
        assert!(!pv.contains(key), "public view leaks {key}: {pv}");
    }
    // The table part of each phone's view is exactly the public view.
    for pid in ["a", "b"] {
        let mut v = json_of(&ConnectFour::private_view(&s, pid));
        for k in ["me", "seat", "is_host", "my_turn", "drops", "pops"] {
            v.as_object_mut().unwrap().remove(k);
        }
        assert_eq!(v, serde_json::from_str::<Value>(&pv).unwrap());
    }
}

/// `cargo test --release -p couchlink-connect-four -- --ignored --nocapture`
#[test]
#[ignore]
fn timing_of_normal_bots() {
    for pop in [false, true] {
        let n = pid_at(Level::Normal);
        let m = (0..200).map(|i| format!("q{i}")).find(|p| level(p) == Level::Normal).unwrap();
        let mut s = ConnectFour::setup(&table(&n, &m), 3);
        s.settings.pop_out = pop;
        act(&mut s, &n, json!({"type": "start"}));
        let mut worst = 0u128;
        while s.phase == Phase::Play {
            let pid = s.order[s.turn].clone();
            let t = std::time::Instant::now();
            let a = ConnectFour::bot(&mut s, &pid).unwrap();
            worst = worst.max(t.elapsed().as_micros());
            ConnectFour::action(&mut s, &pid, a);
        }
        println!("pop {pop}: {} moves, worst {} ms, end {:?} winner {:?}", s.moves, worst / 1000, s.end, s.winner);
    }
}
