use super::*;
use couchlink_core::{bot_playout, json_action, json_bot_step, json_private_view, json_public_view, json_setup, players};
use serde_json::{json, Value};

fn act(s: &mut State, pid: &str, a: Value) {
    GuessWho::action(s, pid, serde_json::from_value(a).unwrap());
}

/// Two players, "a" to move.
fn fresh() -> State {
    let mut s = GuessWho::setup(&players(2), 7);
    s.turn = 0;
    s.starter = 0;
    s
}

fn snap(s: &State) -> String {
    serde_json::to_string(s).unwrap()
}

#[test]
fn every_person_is_unique_and_every_question_splits() {
    let sigs: Vec<Vec<bool>> = CAST.iter().map(|c| (0..QUESTIONS.len()).map(|q| has(c, q)).collect()).collect();
    for i in 0..FACES {
        for j in i + 1..FACES {
            assert_ne!(sigs[i], sigs[j], "{} and {} look the same", CAST[i].name, CAST[j].name);
        }
    }
    for q in 0..QUESTIONS.len() {
        let n = mask(q).count_ones();
        assert!((2..=12).contains(&n), "{} fits {n} people", QUESTIONS[q].0);
    }
    let names: std::collections::BTreeSet<_> = CAST.iter().map(|c| c.name).collect();
    assert_eq!(names.len(), FACES);
}

#[test]
fn answers_follow_the_art() {
    let by = |n: &str| CAST.iter().find(|c| c.name == n).unwrap();
    let q = |id: &str| question_index(id).unwrap();
    assert!(has(by("Malik"), q("glasses")) && has(by("Malik"), q("beard")) && has(by("Malik"), q("bald")));
    assert!(!has(by("Malik"), q("black")), "bald people have no hair colour");
    assert!(has(by("Esme"), q("red")) && has(by("Esme"), q("bun")) && has(by("Esme"), q("top-purple")));
    assert!(has(by("Chen"), q("hat")) && !has(by("Chen"), q("long")));
}

#[test]
fn setup_deals_a_secret_each_and_full_boards() {
    for n in 2..=8 {
        let s = GuessWho::setup(&players(n), 3);
        assert_eq!(s.order.len(), n);
        assert_eq!(s.phase, Phase::Ask);
        for (pid, seat) in &s.seats {
            assert!(seat.secret < FACES && seat.alive);
            assert_eq!(seat.boards.len(), n - 1);
            assert!(!seat.boards.contains_key(pid));
            assert!(seat.boards.values().all(|b| b.len() == FACES && b.iter().all(|d| !d)));
        }
    }
}

#[test]
fn asking_answers_truthfully_and_waits_for_done() {
    let mut s = fresh();
    let secret = &CAST[s.seats["b"].secret];
    act(&mut s, "a", json!({"type": "ask", "q": "glasses"}));
    assert_eq!(s.phase, Phase::Answered);
    assert_eq!(s.log.len(), 1);
    assert_eq!(s.log[0].yes, !secret.glasses.is_empty());
    assert_eq!(s.log[0].target, "b");
    // No second question this turn.
    act(&mut s, "a", json!({"type": "ask", "q": "hat"}));
    assert_eq!(s.log.len(), 1);
    act(&mut s, "a", json!({"type": "done"}));
    assert_eq!(s.phase, Phase::Ask);
    assert_eq!(s.current(), "b");
}

#[test]
fn out_of_turn_and_bad_actions_change_nothing() {
    let mut s = fresh();
    let before = snap(&s);
    act(&mut s, "b", json!({"type": "ask", "q": "glasses"}));
    act(&mut s, "a", json!({"type": "ask", "q": "nonsense"}));
    act(&mut s, "a", json!({"type": "ask", "target": "a", "q": "hat"}));
    act(&mut s, "a", json!({"type": "ask", "target": "zz", "q": "hat"}));
    act(&mut s, "a", json!({"type": "done"}));
    act(&mut s, "b", json!({"type": "guess", "who": 0}));
    act(&mut s, "a", json!({"type": "guess", "who": 99}));
    act(&mut s, "a", json!({"type": "flip", "i": 24}));
    act(&mut s, "a", json!({"type": "rematch"}));
    act(&mut s, "zz", json!({"type": "flip", "i": 1}));
    assert_eq!(snap(&s), before);
}

#[test]
fn flipping_is_private_bookkeeping_any_time() {
    let mut s = fresh();
    act(&mut s, "b", json!({"type": "flip", "i": 3}));
    assert!(s.seats["b"].boards["a"][3]);
    act(&mut s, "b", json!({"type": "flip", "i": 3}));
    assert!(!s.seats["b"].boards["a"][3]);
    act(&mut s, "a", json!({"type": "ask", "q": "hat"}));
    act(&mut s, "a", json!({"type": "match"}));
    let keep = candidates(&s.log, "b");
    let board = &s.seats["a"].boards["b"];
    for i in 0..FACES {
        assert_eq!(board[i], !keep.contains(&i));
    }
    assert!(keep.contains(&s.seats["b"].secret));
    act(&mut s, "a", json!({"type": "reset"}));
    assert!(s.seats["a"].boards["b"].iter().all(|d| !d));
}

#[test]
fn right_guess_wins_wrong_guess_loses() {
    let mut s = fresh();
    let real = s.seats["b"].secret;
    act(&mut s, "a", json!({"type": "guess", "who": real}));
    assert_eq!(s.phase, Phase::Over);
    assert_eq!(s.winner.as_deref(), Some("a"));
    assert!(!s.seats["b"].alive);

    let mut s = fresh();
    let wrong = (s.seats["b"].secret + 1) % FACES;
    act(&mut s, "a", json!({"type": "ask", "q": "beard"}));
    act(&mut s, "a", json!({"type": "guess", "who": wrong}));
    assert_eq!(s.phase, Phase::Over);
    assert_eq!(s.winner.as_deref(), Some("b"));
    let v = serde_json::to_value(GuessWho::public_view(&s)).unwrap();
    assert_eq!(v["guess"]["correct"], false);
    assert_eq!(v["guess"]["actual"], s.seats["b"].secret, "revealed at the end");
    assert_eq!(v["players"]["a"]["revealed"], s.seats["a"].secret);
}

#[test]
fn rematch_deals_again_and_the_other_player_starts() {
    let mut s = fresh();
    let real = s.seats["b"].secret;
    act(&mut s, "a", json!({"type": "ask", "q": "hat"}));
    act(&mut s, "a", json!({"type": "guess", "who": real}));
    act(&mut s, "b", json!({"type": "rematch"}));
    assert_eq!(s.phase, Phase::Ask);
    assert_eq!(s.round, 2);
    assert_eq!(s.current(), "b");
    assert!(s.log.is_empty() && s.guesses.is_empty() && s.winner.is_none());
    assert!(s.seats.values().all(|x| x.alive));
}

#[test]
fn free_for_all_knocks_players_out_until_one_is_left() {
    let mut s = GuessWho::setup(&players(3), 11);
    s.turn = 0;
    // Asking needs a target with more than one opponent.
    let before = snap(&s);
    act(&mut s, "a", json!({"type": "ask", "q": "hat"}));
    assert_eq!(snap(&s), before);
    act(&mut s, "a", json!({"type": "ask", "target": "c", "q": "hat"}));
    assert_eq!(s.log[0].target, "c");
    act(&mut s, "a", json!({"type": "done"}));
    // b guesses c wrong: b is out, c's person stays secret.
    let wrong = (s.seats["c"].secret + 1) % FACES;
    act(&mut s, "b", json!({"type": "guess", "target": "c", "who": wrong}));
    assert!(!s.seats["b"].alive && s.seats["c"].alive);
    assert_eq!(s.phase, Phase::Ask);
    assert_eq!(s.current(), "c");
    let v = serde_json::to_value(GuessWho::public_view(&s)).unwrap();
    assert!(v["guess"]["actual"].is_null(), "a wrong guess does not reveal a player still in");
    assert!(v["players"]["c"]["revealed"].is_null());
    assert_eq!(v["players"]["b"]["revealed"], s.seats["b"].secret);
    assert!(v["players"]["a"]["left"].get("b").is_none(), "no board for players who are out");
    // b can no longer act; the out player can't be asked.
    let before = snap(&s);
    act(&mut s, "b", json!({"type": "flip", "target": "a", "i": 0}));
    act(&mut s, "c", json!({"type": "ask", "target": "b", "q": "hat"}));
    assert_eq!(snap(&s), before);
    // c finds a: game over.
    let real = s.seats["a"].secret;
    act(&mut s, "c", json!({"type": "guess", "target": "a", "who": real}));
    assert_eq!(s.phase, Phase::Over);
    assert_eq!(s.winner.as_deref(), Some("c"));
}

#[test]
fn turn_skips_players_who_are_out() {
    let mut s = GuessWho::setup(&players(4), 5);
    s.turn = 0;
    let real = s.seats["b"].secret;
    act(&mut s, "a", json!({"type": "guess", "target": "b", "who": real}));
    assert_eq!(s.current(), "c");
    act(&mut s, "c", json!({"type": "ask", "target": "d", "q": "hat"}));
    act(&mut s, "c", json!({"type": "done"}));
    assert_eq!(s.current(), "d");
    act(&mut s, "d", json!({"type": "ask", "target": "a", "q": "hat"}));
    act(&mut s, "d", json!({"type": "done"}));
    assert_eq!(s.current(), "a");
}

#[test]
fn tv_view_holds_no_secrets() {
    let mut s = fresh();
    act(&mut s, "a", json!({"type": "ask", "q": "glasses"}));
    act(&mut s, "a", json!({"type": "match"}));
    act(&mut s, "b", json!({"type": "flip", "i": 5}));
    let v = serde_json::to_value(GuessWho::public_view(&s)).unwrap();
    let text = v.to_string();
    for key in ["\"secret\"", "\"boards\"", "\"rng\"", "\"me\""] {
        assert!(!text.contains(key), "TV view leaks {key}");
    }
    for p in ["a", "b"] {
        assert!(v["players"][p]["revealed"].is_null());
    }
    // Only counts of faces left.
    let up = s.seats["a"].up("b");
    assert_eq!(v["players"]["a"]["left"]["b"], up);
    assert_eq!(v["players"]["b"]["left"]["a"], 23);
    let json = json_public_view::<GuessWho>(&snap(&s)).unwrap();
    assert!(!json.contains("secret"));
}

#[test]
fn phone_sees_its_own_secret_and_board_only() {
    let mut s = fresh();
    act(&mut s, "b", json!({"type": "flip", "i": 2}));
    let v = serde_json::to_value(GuessWho::private_view(&s, "a")).unwrap();
    assert_eq!(v["secret"], s.seats["a"].secret);
    assert_eq!(v["me"], "a");
    assert!(v["boards"].get("b").is_some());
    assert_eq!(v["boards"]["b"][2], false, "b's flips stay on b's phone");
    let spect = serde_json::to_value(GuessWho::private_view(&s, "zz")).unwrap();
    assert_eq!(spect["spectator"], true);
    assert!(spect.get("secret").is_none() && spect.get("boards").is_none());
}

#[test]
fn best_question_halves_the_board() {
    let all: Vec<usize> = (0..FACES).collect();
    let best = best_questions(&all);
    assert!(!best.is_empty());
    let yes = mask(best[0]).count_ones() as usize;
    assert!((8..=16).contains(&yes), "{} splits 24 into {yes}", QUESTIONS[best[0]].0);
    // Any two people can be told apart.
    for i in 0..FACES {
        for j in i + 1..FACES {
            assert!(!best_questions(&[i, j]).is_empty());
        }
    }
}

#[test]
fn bot_never_returns_a_no_op() {
    for n in 2..=5 {
        for seed in 0..6 {
            let mut s = GuessWho::setup(&players(n), seed);
            for _ in 0..400 {
                if s.phase == Phase::Over {
                    break;
                }
                let mut acted = false;
                for pid in s.order.clone() {
                    if let Some(a) = GuessWho::bot(&mut s, &pid) {
                        let mut t = s.clone();
                        GuessWho::action(&mut t, &pid, a.clone());
                        assert_ne!(snap(&t), snap(&s), "no-op bot action {a:?} (seed {seed}, n {n})");
                        s = t;
                        acted = true;
                    }
                }
                assert!(acted, "nobody acts (seed {seed}, n {n})");
            }
            assert_eq!(s.phase, Phase::Over, "seed {seed}, n {n}");
            let p0 = s.order[0].clone();
            assert!(GuessWho::bot(&mut s, &p0).is_none(), "idle at game over");
        }
    }
}

#[test]
fn bots_play_whole_games_at_every_table_size() {
    let mut first_wins = 0;
    for n in 2..=8 {
        for seed in 0..8 {
            let mut s = GuessWho::setup(&players(n), seed);
            let pids = s.order.clone();
            let steps = bot_playout::<GuessWho>(&mut s, &pids, 5000);
            assert_eq!(s.phase, Phase::Over, "seed {seed}, n {n}");
            assert!(s.winner.is_some());
            assert!(steps < 2000);
            // Halving 24 people takes about five questions each.
            if n == 2 {
                let asked = s.log.iter().filter(|e| e.by == s.order[0]).count();
                assert!(asked <= 8, "seed {seed}: {asked} questions");
                if s.winner.as_deref() == Some(s.order[s.starter].as_str()) {
                    first_wins += 1;
                }
            }
        }
    }
    assert!(first_wins <= 8);
}

#[test]
fn a_bot_waits_its_turn_but_keeps_its_board_tidy() {
    let mut s = fresh();
    act(&mut s, "a", json!({"type": "ask", "q": "glasses"}));
    // b has nothing to do: its board for a has no answers yet.
    assert!(json_bot_step::<GuessWho>(&snap(&s), "b").unwrap().is_none());
    // a flips its board first, then ends the turn.
    assert!(matches!(GuessWho::bot(&mut s, "a"), Some(Action::Match { .. })));
    act(&mut s, "a", json!({"type": "match"}));
    assert!(matches!(GuessWho::bot(&mut s, "a"), Some(Action::Done)));
}

#[test]
fn a_bot_guesses_when_one_person_is_left() {
    let mut s = fresh();
    let real = s.seats["b"].secret;
    // Ask until a single candidate is left, by hand with the best questions.
    while candidates(&s.log, "b").len() > 1 {
        let c = candidates(&s.log, "b");
        let q = best_questions(&c)[0];
        act(&mut s, "a", json!({"type": "ask", "q": QUESTIONS[q].0}));
        act(&mut s, "a", json!({"type": "done"}));
        act(&mut s, "b", json!({"type": "ask", "q": "hat"}));
        act(&mut s, "b", json!({"type": "done"}));
    }
    act(&mut s, "a", json!({"type": "match"}));
    match GuessWho::bot(&mut s, "a") {
        Some(Action::Guess { who, .. }) => assert_eq!(who, real),
        other => panic!("expected a guess, got {other:?}"),
    }
}

#[test]
fn json_bridge_round_trip() {
    let st = json_setup::<GuessWho>(r#"[{"pid":"a","name":"A","color":"blue"},{"pid":"b"}]"#, 9).unwrap();
    let s: State = serde_json::from_str(&st).unwrap();
    let cur = s.order[s.turn].clone();
    let st = json_action::<GuessWho>(&st, &cur, r#"{"type":"ask","q":"hat"}"#).unwrap();
    assert!(json_action::<GuessWho>(&st, "a", r#"{"type":"nonsense"}"#).is_err());
    let pv: Value = serde_json::from_str(&json_public_view::<GuessWho>(&st).unwrap()).unwrap();
    assert_eq!(pv["phase"], "answered");
    assert_eq!(pv["log"].as_array().unwrap().len(), 1);
    assert_eq!(pv["cast"].as_array().unwrap().len(), 24);
    assert_eq!(pv["questions"].as_array().unwrap().len(), QUESTIONS.len());
    let me: Value = serde_json::from_str(&json_private_view::<GuessWho>(&st, "b").unwrap()).unwrap();
    assert_eq!(me["boards"]["a"].as_array().unwrap().len(), 24);
    let back: State = serde_json::from_str(&st).unwrap();
    assert_eq!(snap(&back), st);
}
