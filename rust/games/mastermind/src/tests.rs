use super::*;
use couchlink_core::{bot_playout, json_action, json_bot_step, json_private_view, json_public_view, json_setup, players};
use serde_json::{json, Value};

fn act(s: &mut State, pid: &str, a: Value) {
    Mastermind::action(s, pid, serde_json::from_value(a).unwrap());
}

fn fresh(n: usize) -> State {
    Mastermind::setup(&players(n), 42)
}

fn bots(n: usize) -> Vec<Player> {
    players(n).into_iter().map(|mut p| { p.bot = true; p }).collect()
}

/// A race with a known code.
fn race(n: usize, secret: &[u8]) -> State {
    let mut s = fresh(n);
    act(&mut s, "a", json!({"type": "config", "mode": "race"}));
    act(&mut s, "a", json!({"type": "start"}));
    s.secret = secret.to_vec();
    s
}

/// A duel where a set `code_a` (for b to crack) and b set `code_b`.
fn duel(code_a: &[u8], code_b: &[u8]) -> State {
    let mut s = fresh(2);
    assert_eq!(s.mode, Mode::Duel);
    act(&mut s, "a", json!({"type": "start"}));
    assert_eq!(s.phase, Phase::Set);
    act(&mut s, "a", json!({"type": "set_code", "code": code_a}));
    assert_eq!(s.phase, Phase::Set);
    act(&mut s, "b", json!({"type": "set_code", "code": code_b}));
    assert_eq!(s.phase, Phase::Play);
    s
}

fn guess(s: &mut State, pid: &str, code: &[u8]) {
    act(s, pid, json!({"type": "guess", "code": code}));
}

fn pids(n: usize) -> Vec<String> {
    players(n).into_iter().map(|p| p.pid).collect()
}

// --------------------------------------------------------------- feedback

#[test]
fn feedback_basics() {
    assert_eq!(feedback(&[0, 1, 2, 3], &[0, 1, 2, 3]), (4, 0));
    assert_eq!(feedback(&[0, 1, 2, 3], &[3, 2, 1, 0]), (0, 4));
    assert_eq!(feedback(&[0, 1, 2, 3], &[4, 5, 4, 5]), (0, 0));
    assert_eq!(feedback(&[0, 1, 2, 3], &[0, 2, 4, 5]), (1, 1));
}

#[test]
fn feedback_counts_duplicates_once() {
    // Secret has one red (0); guessing four reds gives one black only.
    assert_eq!(feedback(&[0, 1, 2, 3], &[0, 0, 0, 0]), (1, 0));
    // Two reds in the guess, one in the secret, wrong places: one white.
    assert_eq!(feedback(&[1, 0, 2, 3], &[0, 4, 0, 5]), (0, 1));
    // Secret with two reds, guess with one red in the wrong place: one white.
    assert_eq!(feedback(&[0, 0, 1, 1], &[2, 0, 3, 3]), (1, 0));
    assert_eq!(feedback(&[0, 0, 1, 1], &[1, 1, 0, 0]), (0, 4));
    assert_eq!(feedback(&[0, 0, 1, 1], &[0, 1, 1, 1]), (3, 0));
    assert_eq!(feedback(&[0, 1, 1, 2], &[1, 2, 2, 2]), (1, 1));
    assert_eq!(feedback(&[5, 5, 5, 5, 4], &[4, 5, 3, 3, 5]), (1, 2));
}

#[test]
fn feedback_is_symmetric() {
    let o = Opts { pegs: 4, colours: 6, dupes: true, rounds: 1 };
    let all = o.all_codes();
    for a in all.iter().step_by(37) {
        for b in all.iter().step_by(41) {
            assert_eq!(feedback(a, b), feedback(b, a));
        }
    }
}

#[test]
fn code_counts_and_validity() {
    let mut o = Opts::default();
    assert_eq!(o.all_codes().len(), 1296);
    o.dupes = false;
    assert_eq!(o.all_codes().len(), 360);
    o = Opts { pegs: 5, colours: 8, dupes: true, rounds: 1 };
    assert_eq!(o.all_codes().len(), 32768);
    o.dupes = false;
    assert_eq!(o.all_codes().len(), 6720);
    assert!(o.valid_code(&[0, 1, 2, 3, 7]));
    assert!(!o.valid_code(&[0, 1, 2, 3, 3]), "no repeats");
    assert!(o.valid_guess(&[0, 1, 2, 3, 3]), "guesses may repeat");
    assert!(!o.valid_guess(&[0, 1, 2, 3]), "too short");
    assert!(!o.valid_guess(&[0, 1, 2, 3, 8]), "no such colour");
    let mut rng = Rng::new(1);
    for _ in 0..200 {
        assert!(o.valid_code(&o.random_code(&mut rng)));
    }
}

// ------------------------------------------------------------------ setup

#[test]
fn setup_defaults_and_config() {
    let s = fresh(3);
    assert_eq!(s.phase, Phase::Setup);
    assert_eq!(s.mode, Mode::Race);
    assert_eq!(s.opts, Opts::default());
    assert_eq!(fresh(2).mode, Mode::Duel, "two players default to a duel");

    let mut s = fresh(3);
    act(&mut s, "a", json!({"type": "config", "mode": "duel"}));
    assert_eq!(s.mode, Mode::Race, "a duel needs exactly two players");
    act(&mut s, "b", json!({"type": "config", "pegs": 5}));
    assert_eq!(s.opts.pegs, 4, "only the host configures");
    act(&mut s, "a", json!({"type": "config", "pegs": 5, "colours": 8, "dupes": false, "rounds": 5}));
    assert_eq!(s.opts, Opts { pegs: 5, colours: 8, dupes: false, rounds: 5 });
    act(&mut s, "a", json!({"type": "config", "pegs": 7, "colours": 3, "rounds": 2}));
    assert_eq!(s.opts, Opts { pegs: 5, colours: 8, dupes: false, rounds: 5 }, "bad values ignored");
    assert_eq!(s.opts.max_guesses(), 12);
    act(&mut s, "b", json!({"type": "start"}));
    assert_eq!(s.phase, Phase::Setup, "only the host starts");
    act(&mut s, "a", json!({"type": "start"}));
    assert_eq!(s.phase, Phase::Play);
    assert_eq!(s.round, 1);
    assert!(s.opts.valid_code(&s.secret));
    let seq = s.seq;
    act(&mut s, "a", json!({"type": "config", "pegs": 4}));
    assert_eq!(s.opts.pegs, 5, "no config once started");
    assert_eq!(s.seq, seq);
}

// ------------------------------------------------------------------- race

#[test]
fn race_everyone_guesses_at_once() {
    let mut s = race(3, &[0, 1, 2, 3]);
    guess(&mut s, "b", &[0, 0, 1, 1]);
    guess(&mut s, "c", &[3, 2, 1, 0]);
    guess(&mut s, "a", &[5, 5, 5, 5]);
    assert_eq!(s.boards["b"].rows[0], Row { code: vec![0, 0, 1, 1], black: 1, white: 1 });
    assert_eq!(s.boards["c"].rows[0].white, 4);
    assert_eq!(s.boards["a"].rows[0].black + s.boards["a"].rows[0].white, 0);
    // Invalid guesses change nothing.
    let seq = s.seq;
    guess(&mut s, "a", &[0, 1, 2]);
    guess(&mut s, "a", &[0, 1, 2, 6]);
    guess(&mut s, "z", &[0, 1, 2, 3]);
    act(&mut s, "a", json!({"type": "set_code", "code": [0, 1, 2, 3]}));
    assert_eq!(s.seq, seq);
    assert_eq!(s.boards["a"].rows.len(), 1);
}

#[test]
fn race_fewest_guesses_wins_then_finishing_order() {
    let mut s = race(3, &[0, 1, 2, 3]);
    // c solves in 2, b in 2 but first, a in 1 guess but last of all.
    guess(&mut s, "b", &[5, 5, 5, 5]);
    guess(&mut s, "c", &[5, 5, 5, 4]);
    guess(&mut s, "b", &[0, 1, 2, 3]);
    assert!(s.boards["b"].solved && s.boards["b"].done);
    guess(&mut s, "b", &[0, 1, 2, 3]);
    assert_eq!(s.boards["b"].rows.len(), 2, "no more guesses once solved");
    guess(&mut s, "c", &[0, 1, 2, 3]);
    assert_eq!(s.place("b"), Some(1));
    assert_eq!(s.place("c"), Some(2));
    assert_eq!(s.phase, Phase::Play, "a is still cracking");
    guess(&mut s, "a", &[0, 1, 2, 3]);
    assert_eq!(s.place("a"), Some(1), "one guess beats two");
    assert_eq!(s.phase, Phase::Reveal);
    let r = s.results.last().unwrap();
    assert_eq!(r.winner.as_deref(), Some("a"));
    assert_eq!(s.wins["a"], 1);
    assert_eq!(s.used["a"], 1);
    assert_eq!(s.used["b"], 2);
}

#[test]
fn race_running_out_of_guesses() {
    let mut s = race(2, &[0, 1, 2, 3]);
    for _ in 0..10 {
        guess(&mut s, "a", &[5, 5, 5, 5]);
    }
    assert!(s.boards["a"].done && !s.boards["a"].solved);
    guess(&mut s, "a", &[0, 1, 2, 3]);
    assert_eq!(s.boards["a"].rows.len(), 10, "ten guesses at most");
    for _ in 0..10 {
        guess(&mut s, "b", &[4, 4, 4, 4]);
    }
    assert_eq!(s.phase, Phase::Reveal);
    assert_eq!(s.results[0].winner, None, "nobody cracked it");
    assert_eq!(s.used["a"], 11);
}

#[test]
fn host_can_end_a_race_once_someone_solved() {
    let mut s = race(3, &[0, 1, 2, 3]);
    act(&mut s, "a", json!({"type": "end_round"}));
    assert_eq!(s.phase, Phase::Play, "nobody has solved yet");
    guess(&mut s, "c", &[0, 1, 2, 3]);
    act(&mut s, "b", json!({"type": "end_round"}));
    assert_eq!(s.phase, Phase::Play, "only the host");
    act(&mut s, "a", json!({"type": "end_round"}));
    assert_eq!(s.phase, Phase::Reveal);
    assert_eq!(s.results[0].winner.as_deref(), Some("c"));
    assert_eq!(s.used["a"], 11);
}

#[test]
fn rounds_then_match_winner_then_rematch() {
    let mut s = fresh(2);
    act(&mut s, "a", json!({"type": "config", "mode": "race", "rounds": 3}));
    act(&mut s, "a", json!({"type": "start"}));
    // Round 1 and 2: a wins in 1. Round 3: b wins.
    for round in 1..=3 {
        assert_eq!(s.round, round);
        let code = s.secret.clone();
        let (w, l) = if round < 3 { ("a", "b") } else { ("b", "a") };
        guess(&mut s, l, &[9 % 6, 9 % 6, 9 % 6, 9 % 6]);
        guess(&mut s, w, &code);
        guess(&mut s, l, &code);
        assert_eq!(s.phase, Phase::Reveal);
        act(&mut s, "b", json!({"type": "next"}));
        assert_eq!(s.phase, Phase::Reveal, "only the host moves on");
        act(&mut s, "a", json!({"type": "next"}));
    }
    assert_eq!(s.phase, Phase::Over);
    assert_eq!(s.winners, vec!["a".to_string()]);
    act(&mut s, "b", json!({"type": "rematch"}));
    assert_eq!(s.phase, Phase::Setup);
    assert_eq!(s.game, 2);
    assert_eq!(s.round, 0);
    assert_eq!(s.wins["a"], 0);
    assert_eq!(s.mode, Mode::Race, "options kept");
}

#[test]
fn match_ties_break_on_guesses_then_share() {
    let mut s = race(2, &[0, 1, 2, 3]);
    s.wins.insert("a".into(), 1);
    s.wins.insert("b".into(), 1);
    s.used.insert("a".into(), 9);
    s.used.insert("b".into(), 7);
    assert_eq!(s.match_winners(), vec!["b".to_string()]);
    s.used.insert("a".into(), 7);
    assert_eq!(s.match_winners().len(), 2);
}

// ------------------------------------------------------------------- duel

#[test]
fn duel_codes_turns_and_targets() {
    let mut s = fresh(2);
    act(&mut s, "a", json!({"type": "config", "dupes": false}));
    act(&mut s, "a", json!({"type": "start"}));
    act(&mut s, "a", json!({"type": "set_code", "code": [0, 0, 1, 2]}));
    assert!(!s.codes.contains_key("a"), "no repeats when duplicates are off");
    act(&mut s, "a", json!({"type": "set_code", "code": [0, 1, 2, 3]}));
    act(&mut s, "a", json!({"type": "set_code", "code": [3, 2, 1, 0]}));
    assert_eq!(s.codes["a"], vec![3, 2, 1, 0], "may change it while waiting");
    guess(&mut s, "a", &[0, 1, 2, 3]);
    assert!(s.boards["a"].rows.is_empty(), "no guessing before both codes are set");
    act(&mut s, "b", json!({"type": "set_code", "code": [4, 5, 0, 1]}));
    assert_eq!(s.phase, Phase::Play);
    act(&mut s, "a", json!({"type": "set_code", "code": [0, 1, 2, 3]}));
    assert_eq!(s.codes["a"], vec![3, 2, 1, 0], "locked once play starts");
    // a guesses first in round 1, at b's code.
    assert_eq!(s.current(), Some("a"));
    guess(&mut s, "b", &[3, 2, 1, 0]);
    assert!(s.boards["b"].rows.is_empty(), "out of turn");
    guess(&mut s, "a", &[4, 5, 1, 0]);
    assert_eq!((s.boards["a"].rows[0].black, s.boards["a"].rows[0].white), (2, 2));
    assert_eq!(s.current(), Some("b"));
    guess(&mut s, "b", &[3, 2, 1, 5]);
    assert_eq!(s.boards["b"].rows[0].black, 3);
}

#[test]
fn duel_second_player_gets_the_same_number_of_guesses() {
    let mut s = duel(&[0, 1, 2, 3], &[5, 4, 3, 2]);
    guess(&mut s, "a", &[5, 4, 3, 2]);
    assert!(s.boards["a"].solved);
    assert_eq!(s.phase, Phase::Play, "b still gets a guess");
    assert_eq!(s.current(), Some("b"));
    guess(&mut s, "b", &[0, 1, 2, 3]);
    assert_eq!(s.phase, Phase::Reveal);
    assert_eq!(s.results[0].winner, None, "equal guesses: a draw");

    let mut s = duel(&[0, 1, 2, 3], &[5, 4, 3, 2]);
    guess(&mut s, "a", &[0, 0, 0, 0]);
    guess(&mut s, "b", &[1, 1, 1, 1]);
    guess(&mut s, "a", &[5, 4, 3, 2]);
    guess(&mut s, "b", &[1, 1, 1, 1]);
    assert_eq!(s.phase, Phase::Reveal);
    assert_eq!(s.results[0].winner.as_deref(), Some("a"));
    assert_eq!(s.wins["a"], 1);
}

#[test]
fn duel_second_player_solving_first_wins_at_once() {
    let mut s = duel(&[0, 1, 2, 3], &[5, 4, 3, 2]);
    guess(&mut s, "a", &[0, 0, 0, 0]);
    guess(&mut s, "b", &[0, 1, 2, 3]);
    assert_eq!(s.phase, Phase::Reveal);
    assert_eq!(s.results[0].winner.as_deref(), Some("b"));
}

#[test]
fn duel_keeps_going_for_the_other_when_one_runs_out() {
    let mut s = duel(&[0, 1, 2, 3], &[5, 4, 3, 2]);
    for _ in 0..10 {
        guess(&mut s, "a", &[0, 0, 0, 0]);
        if s.current() == Some("b") {
            guess(&mut s, "b", &[1, 1, 1, 1]);
        }
    }
    assert_eq!(s.phase, Phase::Reveal, "both out of guesses");
    assert_eq!(s.results[0].winner, None);
    act(&mut s, "a", json!({"type": "next"}));
    assert_eq!(s.round, 2);
    assert_eq!(s.phase, Phase::Set);
    assert!(s.codes.is_empty());
    act(&mut s, "a", json!({"type": "set_code", "code": [1, 1, 1, 1]}));
    act(&mut s, "b", json!({"type": "set_code", "code": [2, 2, 2, 2]}));
    assert_eq!(s.current(), Some("b"), "the other player starts round 2");
}

// ------------------------------------------------------------------- bots

#[test]
fn bots_solve_codes_with_every_level() {
    for (pegs, colours, dupes) in [(4, 6, true), (4, 6, false), (5, 8, true), (5, 8, false)] {
        let opts = Opts { pegs, colours, dupes, rounds: 1 };
        for level in [Level::Loose, Level::Good, Level::Sharp] {
            let mut rng = Rng::new(7);
            let mut total = 0;
            let games = if pegs == 5 { 6 } else { 30 };
            for _ in 0..games {
                let secret = opts.random_code(&mut rng);
                let mut rows: Vec<Row> = vec![];
                loop {
                    let g = bot_guess(&opts, &rows, level, &mut rng);
                    assert!(opts.valid_guess(&g));
                    assert!(!rows.iter().any(|r| r.code == g), "no repeated guess");
                    let (black, white) = feedback(&secret, &g);
                    rows.push(Row { code: g, black, white });
                    if black == pegs {
                        break;
                    }
                    assert!(rows.len() < 20, "{level:?} never solved");
                }
                total += rows.len();
            }
            let avg = total as f64 / games as f64;
            let limit = max_guesses(pegs) as f64;
            assert!(avg <= limit - 2.0, "{level:?} {pegs}/{colours}/{dupes}: {avg}");
        }
    }
}

#[test]
fn sharp_bot_beats_loose_bot_on_average() {
    let opts = Opts::default();
    let avg = |level| {
        let mut rng = Rng::new(3);
        let mut total = 0;
        for _ in 0..60 {
            let secret = opts.random_code(&mut rng);
            let mut rows: Vec<Row> = vec![];
            while rows.last().map_or(true, |r| r.black < 4) {
                let g = bot_guess(&opts, &rows, level, &mut rng);
                let (black, white) = feedback(&secret, &g);
                rows.push(Row { code: g, black, white });
            }
            total += rows.len();
        }
        total as f64 / 60.0
    };
    let (sharp, loose) = (avg(Level::Sharp), avg(Level::Loose));
    assert!(sharp < loose, "sharp {sharp} vs loose {loose}");
    assert!(sharp < 5.0, "sharp {sharp}");
}

#[test]
fn bots_play_whole_matches_at_every_size() {
    for n in 1..=8 {
        for seed in [1u64, 2, 3] {
            let mut s = Mastermind::setup(&bots(n), seed);
            if seed == 3 {
                s.opts = Opts { pegs: 5, colours: 8, dupes: seed % 2 == 0, rounds: 1 };
            }
            let p = pids(n);
            let steps = bot_playout::<Mastermind>(&mut s, &p, 5000);
            assert_eq!(s.phase, Phase::Over, "n={n} seed={seed} steps={steps}");
            assert!(!s.winners.is_empty());
            assert_eq!(s.results.len(), s.opts.rounds as usize);
        }
    }
}

#[test]
fn bots_play_duels_and_never_no_op() {
    for seed in 0..6u64 {
        let mut s = Mastermind::setup(&bots(2), seed);
        assert_eq!(s.mode, Mode::Duel);
        let p = pids(2);
        let mut steps = 0;
        while s.phase != Phase::Over && steps < 2000 {
            let mut acted = false;
            for pid in &p {
                let json = serde_json::to_string(&s).unwrap();
                let mut probe: State = serde_json::from_str(&json).unwrap();
                if let Some(a) = Mastermind::bot(&mut probe, pid) {
                    let before = serde_json::to_string(&probe).unwrap();
                    Mastermind::action(&mut probe, pid, a);
                    assert_ne!(before, serde_json::to_string(&probe).unwrap(), "bot no-op in {:?}", s.phase);
                    s = probe;
                    acted = true;
                    steps += 1;
                }
            }
            assert!(acted, "stuck in {:?}", s.phase);
        }
        assert_eq!(s.phase, Phase::Over);
        assert_eq!(s.results.len(), 3);
        assert_eq!(s.wins.values().sum::<u32>() as usize, s.results.iter().filter(|r| r.winner.is_some()).count());
    }
}

#[test]
fn bots_keep_pace_with_people_in_a_race() {
    let mut ps = players(3);
    ps[1].bot = true;
    ps[2].bot = true;
    let mut s = Mastermind::setup(&ps, 5);
    act(&mut s, "a", json!({"type": "start"}));
    for _ in 0..5 {
        for pid in ["b", "c"] {
            if let Ok(Some(next)) = json_bot_step::<Mastermind>(&serde_json::to_string(&s).unwrap(), pid) {
                s = serde_json::from_str(&next).unwrap();
            }
        }
    }
    assert!(s.boards["b"].rows.len() <= 1 && s.boards["c"].rows.len() <= 1, "one guess ahead at most");
    assert!(Mastermind::bot(&mut s.clone(), "a").is_none() || !s.bots.contains(&"a".to_string()));
    // A seat that turned into a bot mid-game (not in `bots`) plays freely.
    let mut s2 = s.clone();
    let mut n = 0;
    while s2.boards["a"].done == false && n < 12 {
        let a = Mastermind::bot(&mut s2, "a").unwrap();
        Mastermind::action(&mut s2, "a", a);
        n += 1;
    }
    assert!(s2.boards["a"].done);
}

#[test]
fn all_bot_table_starts_by_itself_and_lingers_on_reveals() {
    let mut s = Mastermind::setup(&bots(3), 9);
    assert!(matches!(Mastermind::bot(&mut s, "a"), Some(Action::Start)));
    assert!(Mastermind::bot(&mut s, "b").is_none(), "only the host starts");
    let mut s = race(1, &[0, 1, 2, 3]);
    guess(&mut s, "a", &[0, 1, 2, 3]);
    assert_eq!(s.phase, Phase::Reveal);
    for _ in 0..LINGER {
        assert!(matches!(Mastermind::bot(&mut s, "a"), Some(Action::Linger)));
        act(&mut s, "a", json!({"type": "linger"}));
    }
    assert!(matches!(Mastermind::bot(&mut s, "a"), Some(Action::Next)));
}

#[test]
fn bot_guess_is_fast_on_the_biggest_board() {
    let opts = Opts { pegs: 5, colours: 8, dupes: true, rounds: 1 };
    let mut rng = Rng::new(11);
    let secret = opts.random_code(&mut rng);
    let mut rows = vec![];
    let t = std::time::Instant::now();
    for _ in 0..6 {
        let g = bot_guess(&opts, &rows, Level::Sharp, &mut rng);
        let (black, white) = feedback(&secret, &g);
        rows.push(Row { code: g, black, white });
        if black == 5 {
            break;
        }
    }
    assert!(t.elapsed().as_millis() < 3000, "{:?}", t.elapsed());
}

// ------------------------------------------------------------------ views

fn keys(v: &Value, out: &mut Vec<String>) {
    match v {
        Value::Object(m) => {
            for (k, x) in m {
                out.push(k.clone());
                keys(x, out);
            }
        }
        Value::Array(a) => a.iter().for_each(|x| keys(x, out)),
        _ => {}
    }
}

#[test]
fn public_view_hides_codes_and_guesses_until_the_reveal() {
    let mut s = race(2, &[0, 1, 2, 3]);
    guess(&mut s, "a", &[4, 4, 5, 5]);
    guess(&mut s, "b", &[5, 3, 4, 2]);
    let v: Value = serde_json::from_str(&json_public_view::<Mastermind>(&serde_json::to_string(&s).unwrap()).unwrap()).unwrap();
    assert_eq!(v["reveal"], Value::Null);
    let mut k = vec![];
    keys(&v, &mut k);
    for bad in ["secret", "code", "codes", "rows", "guesses", "rng"] {
        assert!(!k.iter().any(|x| x == bad), "public view has {bad}");
    }
    assert_eq!(v["boards"]["b"]["pins"], json!([[0, 2]]));
    // A phone sees its own guesses only.
    let pa: Value = serde_json::from_str(&json_private_view::<Mastermind>(&serde_json::to_string(&s).unwrap(), "a").unwrap()).unwrap();
    assert_eq!(pa["rows"][0]["code"], json!([4, 4, 5, 5]));
    assert!(!pa.to_string().contains("[5,3,4,2]"));
    assert_eq!(pa["their_rows"], json!([]));

    // Duel: neither code nor guesses on the main screen; your own code on your phone.
    let mut d = duel(&[0, 1, 2, 3], &[5, 4, 3, 2]);
    guess(&mut d, "a", &[1, 1, 1, 1]);
    let js = serde_json::to_string(&d).unwrap();
    let v: Value = serde_json::from_str(&json_public_view::<Mastermind>(&js).unwrap()).unwrap();
    let mut k = vec![];
    keys(&v, &mut k);
    for bad in ["secret", "code", "codes", "rows", "guesses", "my_code"] {
        assert!(!k.iter().any(|x| x == bad), "duel public view has {bad}");
    }
    let pb: Value = serde_json::from_str(&json_private_view::<Mastermind>(&js, "b").unwrap()).unwrap();
    assert_eq!(pb["my_code"], json!([5, 4, 3, 2]));
    assert_eq!(pb["their_rows"][0]["code"], json!([1, 1, 1, 1]), "the code maker sees guesses at their code");
    assert!(!pb.to_string().contains("[0,1,2,3]"), "but not the other code");

    // After the round everything is shown.
    guess(&mut d, "b", &[0, 1, 2, 3]);
    let v: Value = serde_json::from_str(&json_public_view::<Mastermind>(&serde_json::to_string(&d).unwrap()).unwrap()).unwrap();
    assert_eq!(v["phase"], "reveal");
    assert_eq!(v["reveal"]["codes"]["a"], json!([0, 1, 2, 3]));
    assert_eq!(v["reveal"]["guesses"]["a"], json!([[1, 1, 1, 1]]));
    assert_eq!(v["reveal"]["winner"], "b");
}

#[test]
fn spectators_get_the_table_only() {
    let s = race(2, &[0, 1, 2, 3]);
    let v: Value = serde_json::from_str(&json_private_view::<Mastermind>(&serde_json::to_string(&s).unwrap(), "zz").unwrap()).unwrap();
    assert_eq!(v["spectator"], true);
    assert!(v.get("rows").is_none());
}

#[test]
fn json_round_trip() {
    let pl = serde_json::to_string(&players(3)).unwrap();
    let st = json_setup::<Mastermind>(&pl, 4).unwrap();
    let st = json_action::<Mastermind>(&st, "a", r#"{"type":"start"}"#).unwrap();
    let st = json_action::<Mastermind>(&st, "b", r#"{"type":"guess","code":[0,1,2,3]}"#).unwrap();
    let s: State = serde_json::from_str(&st).unwrap();
    assert_eq!(s.boards["b"].rows.len(), 1);
    assert!(json_action::<Mastermind>(&st, "b", r#"{"type":"fly"}"#).is_err());
    json_public_view::<Mastermind>(&st).unwrap();
    json_private_view::<Mastermind>(&st, "c").unwrap();
    let again: State = serde_json::from_str(&serde_json::to_string(&s).unwrap()).unwrap();
    assert_eq!(serde_json::to_string(&again).unwrap(), st);
}
