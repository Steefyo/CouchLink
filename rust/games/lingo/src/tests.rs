use super::*;
use couchlink_core::{bot_playout, json_action, json_bot_step, json_private_view, json_public_view, json_setup, players};
use serde_json::{json, Value};
use std::collections::BTreeSet;

fn act(s: &mut State, pid: &str, a: Value) {
    Lingo::action(s, pid, serde_json::from_value(a).unwrap());
}

fn dump(s: &State) -> String {
    serde_json::to_string(s).unwrap()
}

fn fresh(n: usize) -> State {
    Lingo::setup(&players(n), 42)
}

fn started(n: usize, cfg: Value) -> State {
    let mut s = fresh(n);
    let mut c = cfg;
    c["type"] = json!("config");
    act(&mut s, "a", c);
    act(&mut s, "a", json!({"type": "start"}));
    assert_eq!(s.phase, Phase::Guess);
    s
}

/// Forces the secret, for tests.
fn set_word(s: &mut State, w: &str) {
    s.word = Some(w.into());
    s.shown = (0..w.len()).map(|i| i == 0).collect();
}

fn guess(s: &mut State, w: &str) {
    let g = s.guesser.clone().unwrap();
    act(s, &g, json!({"type": "guess", "word": w}));
}

/// A list word with the same first letter that is not `w`.
fn other_word(s: &State, w: &str) -> String {
    list(s.lang, s.len).words.iter().find(|x| x.starts_with(&w[..1]) && *x != w).unwrap().clone()
}

fn bots(n: usize) -> Vec<Player> {
    let mut ps = players(n);
    for p in &mut ps {
        p.bot = true;
    }
    ps
}

// ------------------------------------------------------------------ lists

#[test]
fn word_lists_are_sane() {
    for (lang, len, min) in [(Lang::En, 5, 1200), (Lang::Nl, 5, 900), (Lang::En, 6, 500), (Lang::Nl, 6, 500)] {
        let l = list(lang, len);
        assert!(l.words.len() >= min, "{lang:?}{len}: {}", l.words.len());
        let set: BTreeSet<&String> = l.words.iter().collect();
        assert_eq!(set.len(), l.words.len());
        for w in &l.accepted {
            assert_eq!(w.len(), len, "{w}");
            assert!(w.bytes().all(|b| b.is_ascii_uppercase()), "{w}");
        }
        for w in &l.words {
            assert!(accepts(lang, len, w));
        }
        // Every first letter used by a secret has a few words.
        assert!(l.words.iter().filter(|w| w.starts_with('S')).count() > 20);
    }
    assert!(accepts(Lang::En, 5, "BOATS"), "extra forms are accepted");
    assert!(!list(Lang::En, 5).words.contains(&"BOATS".to_string()), "but never secret");
    assert!(accepts(Lang::Nl, 5, "IJZER"));
    assert!(!accepts(Lang::En, 5, "QZXVW"));
}

#[test]
fn scoring_handles_repeated_letters() {
    use Mark::*;
    assert_eq!(score("APPLE", "APPLE"), vec![Correct; 5]);
    assert_eq!(score("PAPER", "APPLE"), vec![Present, Present, Correct, Present, Absent]);
    // Only one L in the secret: the right-place one counts, the other is absent.
    assert_eq!(score("LLAMA", "LEMON"), vec![Correct, Absent, Absent, Present, Absent]);
    assert_eq!(score("EERIE", "THERE"), vec![Present, Absent, Present, Absent, Correct]);
}

// ------------------------------------------------------------------ setup

#[test]
fn setup_defaults_config_and_teams() {
    let mut s = fresh(4);
    assert_eq!(s.phase, Phase::Setup);
    assert!(s.teams, "four players default to teams");
    assert!(!fresh(3).teams);
    act(&mut s, "b", json!({"type": "config", "lang": "nl"}));
    assert_eq!(s.lang, Lang::En, "only the host configures");
    act(&mut s, "a", json!({"type": "config", "lang": "nl", "len": 6, "laps": 2}));
    assert_eq!((s.lang, s.len, s.laps), (Lang::Nl, 6, 2));
    let before = dump(&s);
    act(&mut s, "a", json!({"type": "config", "len": 7, "laps": 9}));
    assert_eq!(dump(&s), before, "bad options change nothing");
    act(&mut s, "c", json!({"type": "team", "team": 1}));
    assert_eq!(s.team_of["c"], 1);
    act(&mut s, "a", json!({"type": "start"}));
    assert_eq!(s.sides.len(), 2);
    assert_eq!(s.sides[0].members, vec!["a".to_string()]);
    assert_eq!(s.sides[1].members, vec!["b", "c", "d"]);
    assert_eq!(s.rounds(), 8);
    assert_eq!(s.word.as_ref().unwrap().len(), 6);
    // Team cards: odd numbers for the first team, even for the second.
    assert!(s.sides[0].card.nums.iter().all(|n| n % 2 == 1));
    assert!(s.sides[1].card.nums.iter().all(|n| n % 2 == 0));
    for side in &s.sides {
        assert_eq!(side.card.marked.iter().filter(|m| **m).count(), PREMARKED);
        assert!(side.card.full_line().is_none());
    }
}

#[test]
fn an_empty_team_is_filled_at_the_start() {
    let mut s = fresh(3);
    act(&mut s, "a", json!({"type": "config", "teams": true}));
    act(&mut s, "b", json!({"type": "team", "team": 0}));
    act(&mut s, "a", json!({"type": "start"}));
    assert!(s.sides.iter().all(|x| !x.members.is_empty()));
}

#[test]
fn one_player_plays_alone() {
    let mut s = fresh(1);
    act(&mut s, "a", json!({"type": "config", "teams": true}));
    assert!(!s.teams);
    act(&mut s, "a", json!({"type": "start"}));
    assert_eq!(s.sides.len(), 1);
    assert_eq!(s.rounds(), 5);
    set_word(&mut s, "APPLE");
    for _ in 0..5 {
        guess(&mut s, "ADOPT");
    }
    assert!(s.steal, "after five rows a bonus guess, for yourself");
    assert_eq!(s.guesser.as_deref(), Some("a"));
    guess(&mut s, "APPLE");
    assert_eq!(s.sides[0].points, STEAL_POINTS);
}

// ------------------------------------------------------------------ rounds

#[test]
fn first_letter_is_known_and_word_is_hidden() {
    let s = started(2, json!({}));
    let v = Lingo::public_view(&s);
    assert_eq!(v.known[0], s.first());
    assert!(v.known[1..].iter().all(|k| k.is_none()));
    assert!(v.word.is_none());
}

#[test]
fn solving_scores_by_row_and_rotates_team_members() {
    let mut s = started(4, json!({"teams": true}));
    set_word(&mut s, "APPLE");
    assert_eq!(s.active, 0);
    assert_eq!(s.guesser.as_deref(), Some("a"));
    guess(&mut s, "ADOPT");
    assert_eq!(s.guesser.as_deref(), Some("c"), "team mates take rows in turn");
    assert_eq!(s.rows[0].marks, score("ADOPT", "APPLE"));
    act(&mut s, "b", json!({"type": "guess", "word": "APPLE"}));
    assert_eq!(s.phase, Phase::Guess, "out of turn");
    guess(&mut s, "AMPLE");
    let v = Lingo::public_view(&s);
    assert_eq!(v.known, vec![Some('A'), None, Some('P'), Some('L'), Some('E')], "found letters carry down");
    guess(&mut s, "APPLE");
    assert_eq!(s.phase, Phase::Draw);
    assert_eq!(s.sides[0].points, ROW_POINTS[2]);
    assert_eq!(s.draw.as_ref().unwrap().pid, "a", "the solver draws");
    assert_eq!(Lingo::public_view(&s).word.as_deref(), Some("APPLE"));
}

#[test]
fn a_bad_word_passes_the_turn_with_a_bonus_letter() {
    let mut s = started(4, json!({"teams": true}));
    set_word(&mut s, "APPLE");
    guess(&mut s, "AQQQQ");
    assert_eq!(s.rows[0].fail, Some(Fail::Unknown));
    assert!(s.steal);
    assert_eq!(s.active, 1);
    assert_eq!(s.guesser.as_deref(), Some("b"));
    let b = s.bonus.unwrap();
    assert!(b > 0);
    assert_eq!(Lingo::public_view(&s).known[b], Some("APPLE".as_bytes()[b] as char));
    guess(&mut s, "APPLE");
    assert_eq!(s.sides[1].points, STEAL_POINTS);
    assert!(matches!(s.outcome, Some(Outcome::Solved { side: 1, steal: true, .. })));
}

#[test]
fn wrong_first_letter_and_time_outs_pass_too() {
    let mut s = started(2, json!({}));
    set_word(&mut s, "APPLE");
    guess(&mut s, "BREAD");
    assert_eq!(s.rows[0].fail, Some(Fail::Letter));
    assert_eq!(s.guesser.as_deref(), Some("b"));
    // A stale time-out is ignored, the right one ends the steal.
    act(&mut s, "b", json!({"type": "timeout", "row": 0}));
    assert_eq!(s.phase, Phase::Guess);
    act(&mut s, "a", json!({"type": "timeout", "row": 1}));
    assert_eq!(s.phase, Phase::Guess, "only the guesser's phone times out");
    act(&mut s, "b", json!({"type": "timeout", "row": 1}));
    assert_eq!(s.phase, Phase::Result);
    assert_eq!(s.outcome, Some(Outcome::Missed));
    assert_eq!(s.rows[1].fail, Some(Fail::Time));
    assert_eq!(Lingo::public_view(&s).word.as_deref(), Some("APPLE"), "shown once it's over");
}

#[test]
fn five_wrong_rows_then_a_wrong_steal_misses() {
    let mut s = started(3, json!({}));
    set_word(&mut s, "APPLE");
    let w = other_word(&s, "APPLE");
    for i in 0..5 {
        assert_eq!(s.guesser.as_deref(), Some("a"), "row {i}");
        guess(&mut s, &w);
    }
    assert!(s.steal);
    assert_eq!(s.guesser.as_deref(), Some("b"), "the next player steals");
    assert_eq!(s.last.as_ref().unwrap().kind, Kind::Pass);
    guess(&mut s, &w);
    assert_eq!(s.phase, Phase::Result);
    assert_eq!(s.outcome, Some(Outcome::Missed));
    assert!(s.sides.iter().all(|x| x.points == 0));
}

#[test]
fn balls_mark_the_card_red_ends_gold_is_free_and_lingo_pays() {
    let mut s = started(2, json!({}));
    set_word(&mut s, "APPLE");
    guess(&mut s, "APPLE");
    assert_eq!(s.sides[0].points, ROW_POINTS[0]);
    act(&mut s, "b", json!({"type": "ball"}));
    assert!(s.draw.as_ref().unwrap().balls.is_empty(), "only the solver draws");
    let mut kinds = BTreeSet::new();
    let seed_state = s.clone();
    // Over many seeds, every ball kind shows up and the rules hold.
    for seed in 0..300u64 {
        let mut t = seed_state.clone();
        t.rng = Rng::new(seed);
        // Nearly full card: a Lingo is likely.
        if seed % 2 == 0 {
            for c in 0..4 {
                t.sides[0].card.marked[c] = true;
            }
            t.sides[0].card.marked[4] = false;
        }
        let before = t.sides[0].points;
        let marked_before = t.sides[0].card.marked.iter().filter(|m| **m).count();
        while t.phase == Phase::Draw {
            act(&mut t, "a", json!({"type": "ball"}));
        }
        let d = t.draw.clone().unwrap();
        let golds = d.balls.iter().filter(|b| **b == Ball::Gold).count();
        let reds = d.balls.iter().filter(|b| **b == Ball::Red).count();
        let nums = d.balls.len() - golds - reds;
        assert!(golds <= 1 && reds <= 1 && nums <= DRAWS as usize);
        if reds == 1 {
            assert_eq!(*d.balls.last().unwrap(), Ball::Red);
        }
        assert_eq!(t.sides[0].card.marked.iter().filter(|m| **m).count(), marked_before + nums);
        let lingo = d.lingo.is_some();
        assert_eq!(t.sides[0].points - before, golds as u32 * GOLD_POINTS + if lingo { LINGO_POINTS } else { 0 });
        for b in &d.balls {
            kinds.insert(format!("{b:?}").chars().take(3).collect::<String>());
        }
        if lingo {
            kinds.insert("lingo".into());
            assert!(t.sides[0].renew);
            act(&mut t, "a", json!({"type": "next"}));
            assert_eq!(t.sides[0].card.marked.iter().filter(|m| **m).count(), PREMARKED, "fresh card");
        }
    }
    assert_eq!(kinds.len(), 4, "{kinds:?}");
}

#[test]
fn rounds_alternate_and_the_game_ends_and_rematches() {
    let mut s = started(4, json!({"teams": true}));
    let n = s.rounds();
    for r in 0..n {
        assert_eq!(s.active, r as usize % 2);
        let w = s.word.clone().unwrap();
        guess(&mut s, &w);
        while s.phase == Phase::Draw {
            let p = s.draw.as_ref().unwrap().pid.clone();
            act(&mut s, &p, json!({"type": "ball"}));
        }
        act(&mut s, "c", json!({"type": "next", "round": r}));
        act(&mut s, "c", json!({"type": "next", "round": r}));
    }
    assert_eq!(s.phase, Phase::Over);
    assert!(!s.winners().is_empty());
    act(&mut s, "b", json!({"type": "rematch"}));
    assert_eq!(s.phase, Phase::Setup);
    act(&mut s, "a", json!({"type": "start"}));
    assert_eq!(s.sides[0].points, 0);
}

#[test]
fn words_do_not_repeat_within_a_game() {
    let mut s = started(1, json!({"laps": 3}));
    let mut seen = BTreeSet::new();
    for r in 0..s.rounds() {
        assert!(seen.insert(s.word.clone().unwrap()));
        act(&mut s, "a", json!({"type": "timeout", "row": 0}));
        act(&mut s, "a", json!({"type": "timeout", "row": 1}));
        act(&mut s, "a", json!({"type": "next", "round": r}));
    }
}

#[test]
fn the_word_never_reaches_a_view_early() {
    let mut s = started(3, json!({}));
    set_word(&mut s, "ZEBRA");
    act(&mut s, "a", json!({"type": "guess", "word": "ZESTY"}));
    let tv = serde_json::to_string(&Lingo::public_view(&s)).unwrap();
    assert!(!tv.contains("ZEBRA"));
    for p in ["a", "b", "c", "zz"] {
        let ph = serde_json::to_string(&Lingo::private_view(&s, p)).unwrap();
        assert!(!ph.contains("ZEBRA"), "{p}");
    }
    assert!(!tv.contains("\"rng\""));
    assert!(!tv.contains("\"used\""));
}

#[test]
fn spectators_and_flags() {
    let s = started(2, json!({}));
    let v = serde_json::to_value(Lingo::private_view(&s, "zz")).unwrap();
    assert_eq!(v["spectator"], true);
    let a = serde_json::to_value(Lingo::private_view(&s, "a")).unwrap();
    assert_eq!(a["can_guess"], true);
    assert_eq!(a["row"], 0);
    let b = serde_json::to_value(Lingo::private_view(&s, "b")).unwrap();
    assert_eq!(b["can_guess"], false);
}

// -------------------------------------------------------------------- bots

#[test]
fn bots_play_whole_games_for_every_table_size() {
    for n in 1..=8 {
        for seed in [1u64, 7, 99] {
            for (lang, len) in [("en", 5), ("nl", 5), ("en", 6), ("nl", 6)] {
                if (seed + n as u64) % 4 != 0 && len == 6 {
                    continue;
                }
                let mut s = Lingo::setup(&bots(n), seed);
                act(&mut s, "a", json!({"type": "config", "lang": lang, "len": len}));
                let pids: Vec<String> = s.order.clone();
                let steps = bot_playout::<Lingo>(&mut s, &pids, 50_000);
                assert_eq!(s.phase, Phase::Over, "n={n} seed={seed} {lang}{len} after {steps}");
                let solved: u32 = s.sides.iter().map(|x| x.solved).sum();
                assert!(solved * 2 >= s.rounds(), "bots solve most words: {solved}/{}", s.rounds());
            }
        }
    }
}

#[test]
fn bot_levels_differ_and_sharp_bots_solve_fast() {
    let levels: BTreeSet<u8> = ["a", "b", "c", "d", "e", "f", "g", "h"].iter().map(|p| bot_level(p)).collect();
    assert_eq!(levels.len(), 3);
    let sharp = ["a", "b", "c", "d", "e", "f", "g", "h"].into_iter().find(|p| bot_level(p) == 2).unwrap();
    let mut rows = 0;
    let mut solved = 0;
    for seed in 0..40u64 {
        let mut s = Lingo::setup(&[Player::new(sharp)], seed);
        act(&mut s, sharp, json!({"type": "start"}));
        while s.phase == Phase::Guess && !s.steal {
            let a = Lingo::bot(&mut s, sharp).unwrap();
            Lingo::action(&mut s, sharp, a);
        }
        if matches!(s.outcome, Some(Outcome::Solved { steal: false, .. })) {
            solved += 1;
            rows += s.rows.len();
        }
    }
    assert!(solved >= 34, "sharp bot solved {solved}/40");
    assert!((rows as f64 / solved as f64) < 4.2, "avg rows {}", rows as f64 / solved as f64);
}

#[test]
fn bot_guesses_are_legal_and_fit_the_feedback() {
    let mut s = started(2, json!({}));
    set_word(&mut s, "CRANE");
    for _ in 0..4 {
        if s.phase != Phase::Guess {
            break;
        }
        let g = s.guesser.clone().unwrap();
        let Some(Action::Guess { word }) = Lingo::bot(&mut s, &g) else { panic!() };
        assert!(word.starts_with('C'));
        assert!(check(s.lang, s.len, 'C', &word).is_none(), "{word}");
        let v = Lingo::public_view(&s);
        assert!(candidates(&v, s.lang, s.len).contains(&word.as_str()), "{word} fits");
        Lingo::action(&mut s, &g, Action::Guess { word });
    }
}

#[test]
fn bots_use_only_public_information() {
    let s0 = started(2, json!({}));
    let mut a = s0.clone();
    let mut b = s0.clone();
    set_word(&mut a, "APPLE");
    set_word(&mut b, "ANGEL");
    // Same view (first letter only), same rng: same guess.
    let ga = Lingo::bot(&mut a, "a");
    let gb = Lingo::bot(&mut b, "a");
    assert_eq!(format!("{ga:?}"), format!("{gb:?}"));
}

#[test]
fn bots_are_idle_when_nothing_is_theirs_and_never_no_op() {
    for seed in 0..15u64 {
        let mut s = Lingo::setup(&bots(4), seed);
        let pids = s.order.clone();
        for _ in 0..400 {
            if s.phase == Phase::Over {
                break;
            }
            let mut acted = false;
            for p in &pids {
                let json = dump(&s);
                let mut t = s.clone();
                if let Some(a) = Lingo::bot(&mut t, p) {
                    let before = dump(&t);
                    Lingo::action(&mut t, p, a);
                    assert_ne!(before, dump(&t), "bot {p} returned a no-op in {:?}", s.phase);
                    s = t;
                    acted = true;
                } else {
                    assert_eq!(json, dump(&s));
                }
            }
            assert!(acted, "someone acts in {:?}", s.phase);
        }
        assert_eq!(s.phase, Phase::Over);
        assert!(Lingo::bot(&mut s, "a").is_none(), "idle at game over");
    }
}

#[test]
fn a_human_who_leaves_is_replaced_by_a_bot() {
    let mut s = started(3, json!({}));
    let pids = s.order.clone();
    // Seat "a" (the host) turns into a bot mid-game: the playout finishes.
    let w = other_word(&s, s.word.clone().unwrap().as_str());
    guess(&mut s, &w);
    bot_playout::<Lingo>(&mut s, &pids, 20_000);
    assert_eq!(s.phase, Phase::Over);
}

#[test]
fn json_bridge_round_trip() {
    let st = json_setup::<Lingo>(&serde_json::to_string(&bots(3)).unwrap(), 5).unwrap();
    let st = json_action::<Lingo>(&st, "a", r#"{"type":"start"}"#).unwrap();
    let pv: Value = serde_json::from_str(&json_public_view::<Lingo>(&st).unwrap()).unwrap();
    assert_eq!(pv["phase"], "guess");
    assert!(pv["word"].is_null());
    let me: Value = serde_json::from_str(&json_private_view::<Lingo>(&st, "a").unwrap()).unwrap();
    assert_eq!(me["can_guess"], true);
    let next = json_bot_step::<Lingo>(&st, "a").unwrap().unwrap();
    let s: State = serde_json::from_str(&next).unwrap();
    assert_eq!(s.rows.len(), 1);
    assert!(json_action::<Lingo>(&st, "a", r#"{"type":"nope"}"#).is_err());
}
