use super::*;
use couchlink_core::{bot_playout, json_action, json_bot_step, json_private_view, json_public_view, json_setup, players};
use serde_json::{json, Value};
use std::collections::BTreeSet;

fn act(s: &mut State, pid: &str, a: Value) {
    Wordle::action(s, pid, serde_json::from_value(a).unwrap());
}

fn w(s: &str) -> Word {
    words::to_word(s).unwrap()
}

fn fresh(n: usize) -> State {
    Wordle::setup(&players(n), 7)
}

/// A started game with a known word.
fn playing(n: usize, word: &str) -> State {
    let mut s = fresh(n);
    act(&mut s, "a", json!({"type": "start"}));
    assert_eq!(s.phase, Phase::Play);
    s.word = word.into();
    s
}

fn guess(s: &mut State, pid: &str, word: &str) {
    let round = s.round;
    act(s, pid, json!({"type": "guess", "word": word, "round": round}));
}

fn bots(n: usize) -> Vec<Player> {
    let mut ps = players(n);
    for p in &mut ps {
        p.bot = true;
    }
    ps
}

fn snapshot(s: &State) -> String {
    serde_json::to_string(s).unwrap()
}

// ----------------------------------------------------------------- lists

#[test]
fn word_lists_are_sane() {
    let a = words::answers();
    let all = words::words();
    assert!(a.len() >= 1500, "only {} answers", a.len());
    assert!(all.len() >= 5700, "only {} valid words", all.len());
    for x in a {
        assert!(words::is_valid(x), "answer {} is not a valid guess", words::text(x));
    }
    for x in all {
        assert!(x.iter().all(|b| b.is_ascii_lowercase()));
    }
    let set: BTreeSet<_> = a.iter().collect();
    assert_eq!(set.len(), a.len(), "no duplicate answers");
    for word in ["crane", "about", "zebra", "pizza", "slate"] {
        assert!(words::is_valid(&w(word)), "{word}");
    }
    for word in ["xqzvt", "aaaaa", "zzzzz"] {
        assert!(!words::is_valid(&w(word)), "{word}");
    }
    assert_eq!(words::to_word("CrAnE"), Some(w("crane")));
    assert_eq!(words::to_word("cran"), None);
    assert_eq!(words::to_word("cran3"), None);
    assert_eq!(words::to_word("crème"), None);
}

#[test]
fn feedback_handles_repeated_letters() {
    let f = |g: &str, a: &str| words::marks_text(&words::feedback(&w(g), &w(a)));
    assert_eq!(f("crane", "crane"), "22222");
    assert_eq!(f("ghost", "crane"), "00000");
    assert_eq!(f("react", "crane"), "11210");
    // Two Es against a word with one E: only one gets a colour.
    assert_eq!(f("speed", "abide"), "00101");
    // The green E uses up the only E, so the other E is grey.
    assert_eq!(f("geese", "those"), "00022");
    // Two Bs in both: one green, one yellow.
    assert_eq!(f("kebab", "abbey"), "01211");
    // Three Ls against two.
    assert_eq!(f("lolly", "llama"), "20100");
    assert_eq!(words::code(&[0; 5]), 0);
    assert_eq!(words::code(&[2; 5]), 242);
}

// ----------------------------------------------------------------- setup

#[test]
fn setup_defaults_and_host_config() {
    let mut s = fresh(3);
    assert_eq!(s.phase, Phase::Setup);
    assert_eq!(s.order, vec!["a", "b", "c"]);
    assert_eq!(s.rounds, DEFAULT_ROUNDS);
    let before = snapshot(&s);
    act(&mut s, "b", json!({"type": "config", "rounds": 3}));
    act(&mut s, "a", json!({"type": "config", "rounds": 4}));
    act(&mut s, "b", json!({"type": "start"}));
    act(&mut s, "zz", json!({"type": "start"}));
    assert_eq!(snapshot(&s), before, "only the host configures and starts");
    act(&mut s, "a", json!({"type": "config", "rounds": 10}));
    assert_eq!(s.rounds, 10);
    act(&mut s, "a", json!({"type": "start"}));
    assert_eq!(s.phase, Phase::Play);
    assert_eq!(s.round, 1);
    assert_eq!(s.game, 1);
    assert!(words::answers().contains(&w(&s.word)));
    assert_eq!(s.boards.len(), 3);
}

// ----------------------------------------------------------------- guesses

#[test]
fn guesses_are_checked_and_coloured() {
    let mut s = playing(2, "crane");
    guess(&mut s, "a", "react");
    let b = &s.boards["a"];
    assert_eq!(b.guesses, vec!["react"]);
    assert_eq!(b.marks, vec!["11210"]);
    // Upper case is fine.
    guess(&mut s, "a", "SLATE");
    assert_eq!(s.boards["a"].guesses[1], "slate");

    // Not a word: no guess used, but the phone hears about it.
    let seq = s.seq;
    guess(&mut s, "a", "xqzvt");
    assert_eq!(s.boards["a"].guesses.len(), 2);
    assert_eq!(s.boards["a"].rejects, 1);
    assert_eq!(s.boards["a"].last_reject, "xqzvt");
    assert!(s.seq > seq);

    // Malformed, wrong round or unseated: nothing at all.
    let before = snapshot(&s);
    guess(&mut s, "a", "abc");
    guess(&mut s, "a", "toolong");
    guess(&mut s, "a", "ab1de");
    guess(&mut s, "zz", "crane");
    act(&mut s, "a", json!({"type": "guess", "word": "crane", "round": 9}));
    act(&mut s, "a", json!({"type": "next"}));
    act(&mut s, "a", json!({"type": "rematch"}));
    act(&mut s, "a", json!({"type": "config", "rounds": 3}));
    assert_eq!(snapshot(&s), before);
}

#[test]
fn six_misses_and_you_are_out() {
    let mut s = playing(2, "crane");
    for g in ["ghost", "pupil", "dumpy", "fifty", "jumbo", "ghost"] {
        guess(&mut s, "a", g);
    }
    let b = &s.boards["a"];
    assert!(b.done && b.solved.is_none());
    assert_eq!(b.guesses.len(), MAX_GUESSES);
    let before = snapshot(&s);
    guess(&mut s, "a", "crane");
    assert_eq!(snapshot(&s), before, "no seventh guess");
    assert_eq!(s.phase, Phase::Play, "b is still guessing");
}

#[test]
fn scoring_by_guesses_and_finishing_order() {
    assert_eq!(points_for(1, 1), 650);
    assert_eq!(points_for(3, 2), 430);
    assert_eq!(points_for(6, 3), 115);
    assert_eq!(points_for(4, 4), 300);

    let mut s = playing(3, "crane");
    // b solves first, with three guesses; a second, with two; c fails.
    guess(&mut s, "b", "ghost");
    guess(&mut s, "b", "slate");
    guess(&mut s, "b", "crane");
    assert_eq!(s.boards["b"].solved, Some(1));
    guess(&mut s, "a", "react");
    guess(&mut s, "a", "crane");
    assert_eq!(s.boards["a"].solved, Some(2));
    assert_eq!(s.phase, Phase::Play);
    for g in ["ghost", "pupil", "dumpy", "fifty", "jumbo", "ghost"] {
        guess(&mut s, "c", g);
    }
    assert_eq!(s.phase, Phase::Reveal, "everyone done: the reveal");
    assert_eq!(s.scores["b"].points, 400 + 50);
    assert_eq!(s.scores["a"].points, 500 + 30);
    assert_eq!(s.scores["c"].points, 0);
    assert_eq!(s.boards["a"].gain, 530);
    assert_eq!(s.history.len(), 1);
    assert_eq!(s.history[0].word, "crane");
    assert_eq!(s.history[0].tries["b"], 3);
    assert_eq!(s.rank("a"), 1);
    assert_eq!(s.rank("c"), 3);
}

#[test]
fn host_ends_a_round_and_moves_on_to_the_end() {
    let mut s = playing(2, "crane");
    act(&mut s, "a", json!({"type": "config", "rounds": 3}));
    assert_eq!(s.rounds, DEFAULT_ROUNDS, "no config mid-game");
    guess(&mut s, "b", "crane");
    act(&mut s, "b", json!({"type": "end"}));
    assert_eq!(s.phase, Phase::Play, "only the host ends a round");
    act(&mut s, "a", json!({"type": "end", "round": 1}));
    assert_eq!(s.phase, Phase::Reveal);
    assert!(s.boards.values().all(|b| b.done));
    assert_eq!(s.scores["b"].points, 650);
    assert_eq!(s.scores["a"].points, 0);

    let first = s.word.clone();
    act(&mut s, "b", json!({"type": "next"}));
    assert_eq!(s.phase, Phase::Reveal, "only the host moves on");
    act(&mut s, "a", json!({"type": "next", "round": 1}));
    assert_eq!(s.phase, Phase::Play);
    assert_eq!(s.round, 2);
    assert_ne!(s.word, first, "a fresh word");
    assert!(s.boards.values().all(|b| b.guesses.is_empty() && !b.done));
    // Stale "next" for round 1 does nothing in round 2.
    act(&mut s, "a", json!({"type": "end", "round": 1}));
    assert_eq!(s.phase, Phase::Play);

    for r in 2..=DEFAULT_ROUNDS {
        act(&mut s, "a", json!({"type": "end", "round": r}));
        act(&mut s, "a", json!({"type": "next", "round": r}));
    }
    assert_eq!(s.phase, Phase::Over);
    assert_eq!(s.winners(), vec!["b"]);
    assert_eq!(s.history.len(), DEFAULT_ROUNDS as usize);
    let used = s.used.len();
    act(&mut s, "b", json!({"type": "rematch"}));
    assert_eq!(s.phase, Phase::Setup);
    act(&mut s, "a", json!({"type": "start"}));
    assert_eq!(s.round, 1);
    assert_eq!(s.scores["b"].points, 0, "a new game starts from zero");
    assert_eq!(s.used.len(), used + 1, "words are not repeated across games");
    assert_eq!(s.game, 2);
}

#[test]
fn words_do_not_repeat_until_the_list_runs_out() {
    let mut s = fresh(1);
    act(&mut s, "a", json!({"type": "config", "rounds": 10}));
    let mut seen = BTreeSet::new();
    for _ in 0..30 {
        act(&mut s, "a", json!({"type": "start"}));
        for r in 1..=10 {
            assert!(seen.insert(s.word.clone()), "{} came up twice", s.word);
            act(&mut s, "a", json!({"type": "end", "round": r}));
            act(&mut s, "a", json!({"type": "next", "round": r}));
        }
        act(&mut s, "a", json!({"type": "rematch"}));
    }
}

// ----------------------------------------------------------------- views

#[test]
fn the_tv_never_sees_letters_during_a_round() {
    let mut s = playing(3, "crane");
    guess(&mut s, "a", "react");
    guess(&mut s, "a", "trace");
    guess(&mut s, "b", "plumb");
    guess(&mut s, "c", "crane");
    let tv = serde_json::to_string(&Wordle::public_view(&s)).unwrap();
    for secret in ["crane", "react", "trace", "plumb"] {
        assert!(!tv.contains(secret), "the main screen shows {secret}: {tv}");
    }
    let v: Value = serde_json::from_str(&tv).unwrap();
    assert_eq!(v["boards"]["a"]["marks"], json!(["11210", "02212"]));
    assert_eq!(v["boards"]["a"]["used"], 2);
    assert_eq!(v["boards"]["c"]["solved"], 1);
    assert!(v["boards"]["a"]["letters"].is_null());
    assert!(v["word"].is_null());

    // A phone sees its own letters, not anyone else's.
    let pa = serde_json::to_string(&Wordle::private_view(&s, "a")).unwrap();
    assert!(pa.contains("react") && pa.contains("trace"));
    assert!(!pa.contains("plumb") && !pa.contains("crane"));
    let pv: Value = serde_json::from_str(&pa).unwrap();
    assert_eq!(pv["can_guess"], true);
    // keys: r,e,a,c,t are yellow or green.
    let keys = pv["keys"].as_str().unwrap().as_bytes().to_vec();
    assert_eq!(keys.len(), 26);
    assert_eq!(keys[(b'e' - b'a') as usize], b'2', "E is placed (trace)");
    assert_eq!(keys[(b't' - b'a') as usize], b'0');
    assert_eq!(keys[(b'c' - b'a') as usize], b'1');
    assert_eq!(keys[(b'z' - b'a') as usize], b'-');
    // A spectator gets the table only.
    let spec: Value = serde_json::to_value(Wordle::private_view(&s, "zz")).unwrap();
    assert_eq!(spec["spectator"], true);
    assert!(spec.get("rows").is_none());

    // The reveal shows the word and every guess.
    act(&mut s, "a", json!({"type": "end"}));
    let v: Value = serde_json::to_value(Wordle::public_view(&s)).unwrap();
    assert_eq!(v["word"], "crane");
    assert_eq!(v["boards"]["b"]["letters"], json!(["plumb"]));
    assert_eq!(v["boards"]["c"]["gain"], points_for(1, 1));
}

#[test]
fn json_round_trip() {
    let ps = serde_json::to_string(&players(3)).unwrap();
    let st = json_setup::<Wordle>(&ps, 5).unwrap();
    let st = json_action::<Wordle>(&st, "a", r#"{"type":"config","rounds":3}"#).unwrap();
    let st = json_action::<Wordle>(&st, "a", r#"{"type":"start"}"#).unwrap();
    let st = json_action::<Wordle>(&st, "b", r#"{"type":"guess","word":"crane","round":1}"#).unwrap();
    assert!(json_action::<Wordle>(&st, "b", r#"{"type":"nope"}"#).is_err());
    let s: State = serde_json::from_str(&st).unwrap();
    assert_eq!(s.rounds, 3);
    assert_eq!(s.boards["b"].guesses.len(), 1);
    let pv: Value = serde_json::from_str(&json_public_view::<Wordle>(&st).unwrap()).unwrap();
    assert_eq!(pv["phase"], "play");
    let me: Value = serde_json::from_str(&json_private_view::<Wordle>(&st, "b").unwrap()).unwrap();
    assert_eq!(me["rows"][0]["word"], "crane");
    let again: State = serde_json::from_str(&serde_json::to_string(&s).unwrap()).unwrap();
    assert_eq!(snapshot(&again), st);
}

// ------------------------------------------------------------------- bots

#[test]
fn solvers_find_words_and_use_only_their_own_clues() {
    for (skill, max_avg, max_fail) in [(Skill::Sharp, 4.3, 3), (Skill::Steady, 4.6, 8), (Skill::Casual, 5.0, 20)] {
        let mut rng = Rng::new(11);
        let (mut total, mut fails) = (0usize, 0usize);
        let n = 120;
        for i in 0..n {
            let answers = words::answers();
            let answer = answers[(i * 37 + 5) % answers.len()];
            let mut rows = vec![];
            let mut got = false;
            for _ in 0..MAX_GUESSES {
                let g = words::bot_guess(&rows, skill, &mut rng);
                assert!(words::is_valid(&g));
                let m = words::feedback(&g, &answer);
                rows.push((g, m));
                if m == [2; LEN] {
                    got = true;
                    break;
                }
            }
            total += rows.len();
            if !got {
                fails += 1;
            }
        }
        let avg = total as f64 / n as f64;
        println!("{skill:?}: {avg:.2} guesses on average, {fails} of {n} missed");
        assert!(avg <= max_avg, "{skill:?} averages {avg:.2}");
        assert!(fails <= max_fail, "{skill:?} missed {fails}");
    }
}

#[test]
fn bot_seats_have_varied_skills() {
    let skills: BTreeSet<String> = ["b1", "b2", "b3", "b4", "b5", "b6", "d1", "d2", "d3", "a", "b", "c"]
        .iter()
        .map(|p| format!("{:?}", bot_skill(p)))
        .collect();
    assert_eq!(skills.len(), 3);
}

#[test]
fn bots_play_whole_games_at_every_table_size() {
    for n in 1..=8 {
        for seed in 0..3u64 {
            let mut s = Wordle::setup(&bots(n), seed * 31 + n as u64);
            s.rounds = 3;
            let pids = s.order.clone();
            let steps = bot_playout::<Wordle>(&mut s, &pids, 50_000);
            assert_eq!(s.phase, Phase::Over, "{n} bots, seed {seed}: stuck after {steps} steps in {:?}", s.phase);
            assert_eq!(s.history.len(), 3);
            assert!(!s.winners().is_empty());
            let solved: u32 = s.scores.values().map(|x| x.solved).sum();
            assert!(solved >= (n as u32 * 3) / 2, "{n} bots solved only {solved} of {} rounds", n * 3);
        }
    }
}

#[test]
fn bots_never_make_a_move_that_changes_nothing() {
    let mut s = Wordle::setup(&bots(4), 3);
    s.rounds = 3;
    let pids = s.order.clone();
    for _ in 0..20_000 {
        let mut acted = false;
        for p in &pids {
            let mut probe = s.clone();
            if let Some(a) = Wordle::bot(&mut probe, p) {
                let before = snapshot(&probe);
                Wordle::action(&mut probe, p, a);
                assert_ne!(snapshot(&probe), before, "bot {p} made a no-op in {:?}", s.phase);
                s = probe;
                acted = true;
            }
        }
        if !acted {
            break;
        }
    }
    assert_eq!(s.phase, Phase::Over);
}

#[test]
fn bots_think_before_they_guess() {
    // One human ("a") hosting, one bot ("b").
    let mut ps = players(2);
    ps[1].bot = true;
    let mut s = Wordle::setup(&ps, 9);
    act(&mut s, "a", json!({"type": "start"}));
    let st = serde_json::to_string(&s).unwrap();
    let st = json_bot_step::<Wordle>(&st, "b").unwrap().expect("the bot thinks");
    s = serde_json::from_str(&st).unwrap();
    assert_eq!(s.boards["b"].think, 1);
    let need = think_steps(&s, "b", 0);
    assert!(need >= 3, "a lone bot takes a few seconds for its first guess ({need})");
    for _ in 1..need {
        assert!(matches!(Wordle::bot(&mut s.clone(), "b"), Some(Action::Think)));
        act(&mut s, "b", json!({"type": "think"}));
    }
    let a = Wordle::bot(&mut s, "b").unwrap();
    assert!(matches!(a, Action::Guess { .. }));
    Wordle::action(&mut s, "b", a);
    assert_eq!(s.boards["b"].guesses.len(), 1);
    assert_eq!(s.boards["b"].think, 0);

    // All bots: half the wait.
    let mut s = Wordle::setup(&bots(1), 9);
    let st = serde_json::to_string(&s).unwrap();
    let st = json_bot_step::<Wordle>(&st, "a").unwrap().expect("the host bot starts");
    s = serde_json::from_str(&st).unwrap();
    assert_eq!(s.phase, Phase::Play);
    let need = think_steps(&s, "a", 0);
    assert!(need >= 1);
    for _ in 0..need {
        assert!(matches!(Wordle::bot(&mut s.clone(), "a"), Some(Action::Think)));
        act(&mut s, "a", json!({"type": "think"}));
    }
    let a = Wordle::bot(&mut s, "a").unwrap();
    assert!(matches!(a, Action::Guess { .. }));
    Wordle::action(&mut s, "a", a);
    assert_eq!(s.boards["a"].guesses.len(), 1);
    assert_eq!(s.boards["a"].think, 0);
    // With more bots guessing, each thinks for fewer of the shared ticks.
    let s8 = {
        let mut x = Wordle::setup(&bots(8), 9);
        act(&mut x, "a", json!({"type": "start"}));
        x
    };
    assert!(think_steps(&s8, "a", 1) <= think_steps(&s, "a", 1));
}

#[test]
fn a_seat_taken_over_by_a_bot_finishes_the_round() {
    // Humans at the table; then "b" leaves and a bot plays for it.
    let mut s = playing(2, "crane");
    guess(&mut s, "a", "crane");
    guess(&mut s, "b", "ghost");
    let pids = vec!["b".to_string()];
    bot_playout::<Wordle>(&mut s, &pids, 1000);
    assert_eq!(s.phase, Phase::Reveal);
    assert!(s.boards["b"].guesses.len() >= 2);
    assert_eq!(s.boards["b"].guesses[0], "ghost", "the bot keeps the player's guesses");
    // The human host moves on; a non-host bot just waits.
    assert!(Wordle::bot(&mut s.clone(), "b").is_none());
    assert!(matches!(Wordle::bot(&mut s.clone(), "a"), Some(Action::Next { .. })));
}

#[test]
fn bots_are_quick() {
    let mut rng = Rng::new(1);
    let t = std::time::Instant::now();
    let g = words::bot_guess(&[], Skill::Sharp, &mut rng);
    let first = t.elapsed();
    println!("sharp opener {} in {first:?}", words::text(&g));
    // Debug builds are far slower than wasm release; this only guards against blow-ups.
    assert!(first.as_millis() < 3000);
}
