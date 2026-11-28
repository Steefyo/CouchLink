use super::*;
use couchlink_core::{bot_playout, json_action, json_bot_step, json_private_view, json_public_view, json_setup, players};
use serde_json::{json, Value};

fn act(s: &mut State, pid: &str, a: Value) {
    Ludo::action(s, pid, serde_json::from_value(a).unwrap());
}

fn fresh(n: usize) -> State {
    Ludo::setup(&players(n), 42)
}

/// Makes the next die roll come up `roll`.
fn rig(s: &mut State, roll: u8) {
    for k in 0.. {
        let r = Rng::new(k);
        if r.clone().d6() == roll {
            s.rng = r;
            return;
        }
    }
}

fn roll(s: &mut State, pid: &str, n: u8) {
    rig(s, n);
    act(s, pid, json!({"type": "roll"}));
    assert!(matches!(s.log.last(), Some(Event::Roll { roll, .. }) if *roll == n));
}

fn mv(s: &mut State, pid: &str, pawn: u8) {
    act(s, pid, json!({"type": "move", "pawn": pawn}));
}

fn snapshot(s: &State) -> String {
    serde_json::to_string(s).unwrap()
}

fn last_move(s: &State) -> Event {
    s.log.iter().rev().find(|e| matches!(e, Event::Move { .. })).cloned().expect("a move")
}

#[test]
fn setup_seats_players_in_quarters() {
    assert_eq!(fresh(2).seats.values().map(|x| x.slot).collect::<Vec<_>>(), vec![0, 2]);
    assert_eq!(fresh(3).seats.values().map(|x| x.slot).collect::<Vec<_>>(), vec![0, 1, 2]);
    let s = fresh(4);
    assert_eq!(s.seats.values().map(|x| x.slot).collect::<Vec<_>>(), vec![0, 1, 2, 3]);
    assert_eq!(s.order, vec!["a", "b", "c", "d"]);
    assert!(s.seats.values().all(|x| x.pawns == [YARD; 4]));
    assert_eq!(s.phase, Phase::Play);
    assert_eq!(s.current(), "a");
    // Start squares are ten apart on the shared track.
    assert_eq!(abs_square(1, 0), Some(10));
    assert_eq!(abs_square(3, 15), Some(5));
    assert_eq!(abs_square(0, 40), None);
    assert_eq!(abs_square(0, YARD), None);
}

#[test]
fn out_of_turn_and_illegal_actions_change_nothing() {
    let mut s = fresh(3);
    let before = snapshot(&s);
    act(&mut s, "b", json!({"type": "roll"}));
    act(&mut s, "zz", json!({"type": "roll"}));
    mv(&mut s, "a", 0); // no roll yet
    act(&mut s, "a", json!({"type": "rematch"})); // not over
    assert_eq!(snapshot(&s), before);
    roll(&mut s, "a", 6);
    let before = snapshot(&s);
    act(&mut s, "a", json!({"type": "roll"})); // must move first
    mv(&mut s, "a", 1); // only the first yard pawn is offered
    mv(&mut s, "a", 9);
    mv(&mut s, "b", 0);
    assert_eq!(snapshot(&s), before);
}

#[test]
fn a_six_brings_a_pawn_out_and_rolls_again() {
    let mut s = fresh(2);
    roll(&mut s, "a", 6);
    assert_eq!(s.rolled, Some(6));
    let moves = s.pending_moves();
    assert_eq!(moves.len(), 1);
    assert_eq!(moves[0].kind, "out");
    mv(&mut s, "a", 0);
    assert_eq!(s.seats["a"].pawns[0], 0);
    assert!(matches!(last_move(&s), Event::Move { extra: true, .. }));
    assert_eq!(s.current(), "a");
    assert_eq!(s.rolled, None);
    // Now on the track: a 3 moves it and the turn passes.
    roll(&mut s, "a", 3);
    mv(&mut s, "a", 0);
    assert_eq!(s.seats["a"].pawns[0], 3);
    assert_eq!(s.current(), "b");
}

#[test]
fn three_tries_for_a_six_when_everyone_is_home() {
    let mut s = fresh(2);
    assert!(s.seats["a"].three_tries());
    roll(&mut s, "a", 2);
    assert!(matches!(s.log.last(), Some(Event::Roll { try_no: 1, again: true, pass: false, .. })));
    assert_eq!(s.current(), "a");
    roll(&mut s, "a", 4);
    assert!(matches!(s.log.last(), Some(Event::Roll { try_no: 2, again: true, .. })));
    roll(&mut s, "a", 1);
    assert!(matches!(s.log.last(), Some(Event::Roll { try_no: 3, pass: true, .. })));
    assert_eq!(s.current(), "b");
    assert_eq!(s.tries, 0);
    // A 6 on the second try gets out.
    roll(&mut s, "b", 5);
    roll(&mut s, "b", 6);
    mv(&mut s, "b", 0);
    assert_eq!(s.seats["b"].pawns[0], 0);
    assert_eq!(s.current(), "b");
}

#[test]
fn one_try_only_with_a_pawn_on_the_track() {
    let mut s = fresh(2);
    s.seats.get_mut("a").unwrap().pawns = [39, YARD, YARD, YARD];
    assert!(!s.seats["a"].three_tries());
    // 39 + 5 = 44 overshoots the home column: no move, turn passes at once.
    roll(&mut s, "a", 5);
    assert!(matches!(s.log.last(), Some(Event::Roll { try_no: 0, pass: true, moves: 0, .. })));
    assert_eq!(s.current(), "b");
}

#[test]
fn packed_home_column_still_gets_three_tries() {
    let mut s = fresh(2);
    let a = s.seats.get_mut("a").unwrap();
    a.pawns = [43, 42, YARD, YARD];
    assert!(a.three_tries());
    a.pawns = [43, 41, YARD, YARD]; // the 41 can still move
    assert!(!a.three_tries());
    a.pawns = [42, YARD, YARD, YARD];
    assert!(!a.three_tries());
}

#[test]
fn landing_on_an_opponent_knocks_it_home() {
    let mut s = fresh(2);
    // a (slot 0) at progress 5 = square 5; b (slot 2) at progress 27 = square 7.
    s.seats.get_mut("a").unwrap().pawns = [5, YARD, YARD, YARD];
    s.seats.get_mut("b").unwrap().pawns = [27, YARD, YARD, YARD];
    roll(&mut s, "a", 2);
    let m = &s.pending_moves()[0];
    assert_eq!(m.capture.as_deref(), Some("b"));
    mv(&mut s, "a", 0);
    assert_eq!(s.seats["a"].pawns[0], 7);
    assert_eq!(s.seats["b"].pawns[0], YARD);
    assert_eq!(s.seats["b"].knocked, 1);
    assert_eq!(s.seats["a"].captures, 1);
    match last_move(&s) {
        Event::Move { capture: Some(k), .. } => assert_eq!(k, Knock { pid: "b".into(), pawn: 0, from: 27 }),
        e => panic!("{e:?}"),
    }
}

#[test]
fn coming_out_onto_an_occupied_start_square_captures() {
    let mut s = fresh(4);
    // b's start square is track square 10; a's pawn stands there (progress 10).
    s.seats.get_mut("a").unwrap().pawns = [10, YARD, YARD, YARD];
    s.turn = 1;
    roll(&mut s, "b", 6);
    let out = s.pending_moves().into_iter().find(|m| m.kind == "out").unwrap();
    assert_eq!(out.capture.as_deref(), Some("a"));
    mv(&mut s, "b", out.pawn);
    assert_eq!(s.seats["a"].pawns[0], YARD);
    assert_eq!(s.seats["b"].pawns[0], 0);
}

#[test]
fn you_cannot_land_on_your_own_pawn() {
    let mut s = fresh(2);
    s.seats.get_mut("a").unwrap().pawns = [0, 4, YARD, YARD];
    roll(&mut s, "a", 4);
    let moves = s.pending_moves();
    // Pawn 0 would land on pawn 1; only pawn 1 may move.
    assert_eq!(moves.iter().map(|m| m.pawn).collect::<Vec<_>>(), vec![1]);
    // With a 6, the start square is taken by pawn 0, so nobody comes out.
    let mut s = fresh(2);
    s.seats.get_mut("a").unwrap().pawns = [0, YARD, YARD, YARD];
    roll(&mut s, "a", 6);
    let moves = s.pending_moves();
    assert_eq!(moves.iter().map(|m| (m.pawn, m.to)).collect::<Vec<_>>(), vec![(0, 6)]);
    // A 6 with no move at all still rolls again.
    let mut s = fresh(2);
    s.seats.get_mut("a").unwrap().pawns = [34, 40, 43, 42];
    roll(&mut s, "a", 6);
    assert!(s.pending_moves().is_empty());
    assert!(matches!(s.log.last(), Some(Event::Roll { again: true, moves: 0, .. })));
    assert_eq!(s.current(), "a");
}

#[test]
fn blocked_everywhere_passes_the_turn() {
    let mut s = fresh(2);
    s.seats.get_mut("a").unwrap().pawns = [38, 41, 43, YARD];
    // 38+3 = 41 (own pawn), 41+3 = 44 (too far), 43 can't move.
    roll(&mut s, "a", 3);
    assert!(matches!(s.log.last(), Some(Event::Roll { pass: true, .. })));
    assert_eq!(s.current(), "b");
}

#[test]
fn home_column_needs_the_exact_count_and_no_jumping() {
    let mut s = fresh(2);
    s.seats.get_mut("a").unwrap().pawns = [37, 42, YARD, YARD];
    roll(&mut s, "a", 4);
    // 37+4 = 41 is fine; 42+4 overshoots.
    let moves = s.pending_moves();
    assert_eq!(moves.len(), 1);
    assert_eq!((moves[0].pawn, moves[0].to, moves[0].kind.as_str()), (0, 41, "home"));
    mv(&mut s, "a", 0);
    assert!(matches!(last_move(&s), Event::Move { kind, to: 41, .. } if kind == "home"));

    // Jumping over your own pawn inside the home column is not allowed.
    let mut s = fresh(2);
    s.seats.get_mut("a").unwrap().pawns = [38, 41, YARD, YARD];
    roll(&mut s, "a", 5); // 38+5 = 43 would jump over 41
    let moves = s.pending_moves();
    assert!(moves.iter().all(|m| m.pawn != 0), "{moves:?}");
    // 41+2 = 43 moves further up the column.
    let mut s = fresh(2);
    s.seats.get_mut("a").unwrap().pawns = [20, 41, YARD, YARD];
    roll(&mut s, "a", 2);
    let up = s.pending_moves().into_iter().find(|m| m.pawn == 1).unwrap();
    assert_eq!((up.to, up.kind.as_str()), (43, "up"));
}

#[test]
fn home_column_is_safe_from_captures() {
    let mut s = fresh(2);
    // b's pawn on track square 2 (progress 22); a's pawn at 40 is in a's
    // home column, which is not on the track at all.
    s.seats.get_mut("a").unwrap().pawns = [40, YARD, YARD, YARD];
    s.seats.get_mut("b").unwrap().pawns = [16, YARD, YARD, YARD];
    s.turn = 1;
    roll(&mut s, "b", 4);
    assert!(s.pending_moves().iter().all(|m| m.capture.is_none()));
}

#[test]
fn win_and_places_then_play_on() {
    let mut s = fresh(3);
    s.seats.get_mut("a").unwrap().pawns = [43, 42, 41, 38];
    roll(&mut s, "a", 2);
    let m = s.pending_moves().into_iter().find(|m| m.pawn == 3).unwrap();
    assert!(m.finish);
    mv(&mut s, "a", 3);
    assert_eq!(s.seats["a"].place, Some(1));
    assert_eq!(s.finished, vec!["a"]);
    assert_eq!(s.phase, Phase::Play, "the others play on");
    assert!(matches!(last_move(&s), Event::Move { place: Some(1), over: false, finish: true, .. }));
    assert_eq!(s.current(), "b");
    // b finishes second; c is last and the game ends.
    s.seats.get_mut("b").unwrap().pawns = [43, 42, 41, 39];
    roll(&mut s, "b", 1);
    mv(&mut s, "b", 3);
    assert_eq!(s.phase, Phase::Over);
    assert_eq!(s.finished, vec!["a", "b", "c"]);
    assert_eq!(s.seats["c"].place, Some(3));
    assert!(matches!(last_move(&s), Event::Move { over: true, extra: false, .. }));
    // Nothing moves after the end except a rematch.
    let before = snapshot(&s);
    act(&mut s, "c", json!({"type": "roll"}));
    assert_eq!(snapshot(&s), before);
    act(&mut s, "zz", json!({"type": "rematch"}));
    assert_eq!(snapshot(&s), before);
    act(&mut s, "c", json!({"type": "rematch"}));
    assert_eq!(s.phase, Phase::Play);
    assert_eq!(s.game, 2);
    assert_eq!(s.current(), "b", "the next player starts the rematch");
    assert!(s.seats.values().all(|x| x.pawns == [YARD; 4] && x.place.is_none()));
    assert!(s.finished.is_empty() && s.log.is_empty());
}

#[test]
fn finished_players_are_skipped_and_a_six_on_the_last_pawn_ends_the_turn() {
    let mut s = fresh(3);
    s.seats.get_mut("a").unwrap().pawns = [43, 42, 41, 34];
    roll(&mut s, "a", 6);
    mv(&mut s, "a", 3);
    assert_eq!(s.seats["a"].place, Some(1));
    assert_eq!(s.current(), "b", "no extra roll once you are home");
    roll(&mut s, "b", 1); // three tries...
    roll(&mut s, "b", 1);
    roll(&mut s, "b", 1);
    assert_eq!(s.current(), "c");
    roll(&mut s, "c", 1);
    roll(&mut s, "c", 1);
    roll(&mut s, "c", 1);
    assert_eq!(s.current(), "b", "a is done and skipped");
}

#[test]
fn two_player_game_ends_with_the_first_finisher() {
    let mut s = fresh(2);
    s.seats.get_mut("a").unwrap().pawns = [43, 42, 41, 35];
    roll(&mut s, "a", 5);
    mv(&mut s, "a", 3);
    assert_eq!(s.phase, Phase::Over);
    assert_eq!(s.finished, vec!["a", "b"]);
    let v = serde_json::to_value(Ludo::public_view(&s)).unwrap();
    assert_eq!(v["winner"], "a");
}

#[test]
fn bot_rolls_then_prefers_a_capture() {
    let mut s = fresh(2);
    s.seats.get_mut("a").unwrap().pawns = [5, 20, YARD, YARD];
    s.seats.get_mut("b").unwrap().pawns = [27, YARD, YARD, YARD]; // square 7
    assert!(matches!(Ludo::bot(&mut s, "a"), Some(Action::Roll)));
    assert!(Ludo::bot(&mut s, "b").is_none(), "not b's turn");
    roll(&mut s, "a", 2);
    assert!(matches!(Ludo::bot(&mut s, "a"), Some(Action::Move { pawn: 0 })));
}

#[test]
fn bot_brings_pawns_out_and_runs_from_danger() {
    let mut s = fresh(2);
    s.seats.get_mut("a").unwrap().pawns = [12, YARD, YARD, YARD];
    roll(&mut s, "a", 6);
    let pawn = match Ludo::bot(&mut s, "a") { Some(Action::Move { pawn }) => pawn, a => panic!("{a:?}") };
    assert_eq!(pawn, 1, "gets a pawn out on a 6");

    // b's pawn sits 2 behind a's pawn 0 (square 10); a's pawn 1 is safe far ahead.
    let mut s = fresh(2);
    s.seats.get_mut("a").unwrap().pawns = [10, 30, YARD, YARD];
    s.seats.get_mut("b").unwrap().pawns = [28, YARD, YARD, YARD]; // square 8
    roll(&mut s, "a", 5);
    // Pawn 0 to square 15 escapes b (7 ahead); pawn 1 to 35 adds nothing.
    assert!(matches!(Ludo::bot(&mut s, "a"), Some(Action::Move { pawn: 0 })));
}

#[test]
fn bot_enters_the_home_column() {
    let mut s = fresh(2);
    s.seats.get_mut("a").unwrap().pawns = [37, 12, YARD, YARD];
    roll(&mut s, "a", 4);
    assert!(matches!(Ludo::bot(&mut s, "a"), Some(Action::Move { pawn: 0 })));
}

#[test]
fn bots_play_whole_games_for_two_to_four_seats() {
    for n in 2..=4 {
        for seed in 0..12 {
            let mut s = Ludo::setup(&players(n), seed);
            let pids = s.order.clone();
            let steps = bot_playout::<Ludo>(&mut s, &pids, 20000);
            assert_eq!(s.phase, Phase::Over, "{n} seats, seed {seed}, {steps} steps");
            assert_eq!(s.finished.len(), n);
            let mut places: Vec<u8> = s.seats.values().map(|x| x.place.unwrap()).collect();
            places.sort();
            assert_eq!(places, (1..=n as u8).collect::<Vec<_>>());
            let w = &s.seats[&s.finished[0]];
            assert!(w.pawns.iter().all(|&p| p >= TRACK));
            // No two pawns ever share a track square.
            let mut seen = std::collections::HashSet::new();
            for x in s.seats.values() {
                for &p in &x.pawns {
                    if let Some(sq) = abs_square(x.slot, p) {
                        assert!(seen.insert(sq));
                    }
                }
            }
            // Idle once the game is over.
            let json = serde_json::to_string(&s).unwrap();
            for p in &pids {
                assert!(json_bot_step::<Ludo>(&json, p).unwrap().is_none());
            }
        }
    }
}

#[test]
fn bots_beat_random_movers() {
    // A seat that always takes the first legal move loses most games.
    let mut wins = 0;
    for seed in 0..40 {
        let mut s = Ludo::setup(&players(2), seed);
        while s.phase == Phase::Play {
            let pid = s.current().to_string();
            if pid == "a" {
                let a = Ludo::bot(&mut s, "a").unwrap();
                Ludo::action(&mut s, "a", a);
            } else if s.rolled.is_none() {
                act(&mut s, "b", json!({"type": "roll"}));
            } else {
                let m = s.pending_moves()[0].pawn;
                mv(&mut s, "b", m);
            }
        }
        if s.finished[0] == "a" {
            wins += 1;
        }
    }
    assert!(wins >= 24, "bot won {wins} of 40");
}

#[test]
fn log_is_capped_and_ordered() {
    let mut s = fresh(4);
    let pids = s.order.clone();
    bot_playout::<Ludo>(&mut s, &pids, 200);
    assert!(s.log.len() <= LOG_LEN);
    assert_eq!(s.log.last().unwrap().seq(), s.seq);
    assert!(s.log.windows(2).all(|w| w[0].seq() < w[1].seq()));
}

#[test]
fn public_view_holds_no_hidden_information() {
    let mut s = fresh(3);
    roll(&mut s, "a", 6);
    let v = serde_json::to_value(Ludo::public_view(&s)).unwrap();
    let text = v.to_string();
    let rng_state = serde_json::to_value(&s.rng).unwrap()["s"].to_string();
    assert!(v.get("rng").is_none());
    assert!(!text.contains(&rng_state));
    assert!(!text.contains("my_moves") && !text.contains("can_roll"));
    // The table sees the choices so it can shout advice.
    assert_eq!(v["moves"].as_array().unwrap().len(), 1);
    assert_eq!(v["rolled"], 6);
    assert_eq!(v["seats"].as_object().unwrap().len(), 3);
    assert_eq!(v["turn"], "a");
}

#[test]
fn private_view_has_controls_and_spectators_get_none() {
    let mut s = fresh(2);
    let a = serde_json::to_value(Ludo::private_view(&s, "a")).unwrap();
    assert_eq!(a["me"], "a");
    assert_eq!(a["can_roll"], true);
    assert_eq!(a["must_move"], false);
    assert_eq!(a["three_tries"], true);
    let b = serde_json::to_value(Ludo::private_view(&s, "b")).unwrap();
    assert_eq!(b["can_roll"], false);
    roll(&mut s, "a", 6);
    let a = serde_json::to_value(Ludo::private_view(&s, "a")).unwrap();
    assert_eq!(a["must_move"], true);
    assert_eq!(a["my_moves"][0]["kind"], "out");
    let b = serde_json::to_value(Ludo::private_view(&s, "b")).unwrap();
    assert_eq!(b["my_moves"].as_array().unwrap().len(), 0);
    let z = serde_json::to_value(Ludo::private_view(&s, "zz")).unwrap();
    assert_eq!(z["spectator"], true);
    assert!(z.get("me").is_none() && z.get("my_moves").is_none());
}

#[test]
fn json_bridge_round_trip() {
    let st = json_setup::<Ludo>(r#"[{"pid":"a","name":"A","color":"blue"},{"pid":"b"},{"pid":"c","bot":true}]"#, 9).unwrap();
    let st = json_action::<Ludo>(&st, "a", r#"{"type":"roll"}"#).unwrap();
    assert!(json_action::<Ludo>(&st, "a", r#"{"type":"nonsense"}"#).is_err());
    let state: State = serde_json::from_str(&st).unwrap();
    assert_eq!(serde_json::to_string(&state).unwrap(), st, "state survives a round trip");
    let pv: Value = serde_json::from_str(&json_public_view::<Ludo>(&st).unwrap()).unwrap();
    assert_eq!(pv["phase"], "play");
    assert_eq!(pv["log"][0]["type"], "roll");
    assert!(pv["log"][0].get("try").is_some());
    let me: Value = serde_json::from_str(&json_private_view::<Ludo>(&st, "b").unwrap()).unwrap();
    assert_eq!(me["me"], "b");
    // Bot steps go through the bridge too.
    let mut st = st;
    for _ in 0..30 {
        for p in ["a", "b", "c"] {
            if let Some(next) = json_bot_step::<Ludo>(&st, p).unwrap() {
                st = next;
            }
        }
    }
    let state: State = serde_json::from_str(&st).unwrap();
    assert!(state.seq > 3);
}
