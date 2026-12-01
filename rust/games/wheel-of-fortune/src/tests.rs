use super::*;
use couchlink_core::{bot_playout, json_action, json_bot_step, json_private_view, json_public_view, json_setup, players};
use serde_json::{json, Value};
use std::collections::BTreeSet;

type G = WheelOfFortune;

fn act(s: &mut State, pid: &str, a: Value) {
    G::action(s, pid, serde_json::from_value(a).unwrap());
}

fn dump(s: &State) -> String {
    serde_json::to_string(s).unwrap()
}

fn fresh(n: usize) -> State {
    G::setup(&players(n), 42)
}

fn id_of(text: &str) -> usize {
    (0..total()).find(|i| entry(*i).1 == text).unwrap_or_else(|| panic!("no puzzle {text}"))
}

/// Started, with `text` as the first puzzle; `a` is on turn.
fn with_puzzle(n: usize, text: &str) -> State {
    let mut s = fresh(n);
    act(&mut s, "a", json!({"type": "start"}));
    assert_eq!(s.phase, Phase::Turn);
    s.puzzle = Some(id_of(text));
    s
}

/// Spins until the wheel lands on a wedge matching `want` (re-rolling the rng
/// between tries), like a spin that happened to land there.
fn spin_to(s: &mut State, pid: &str, want: impl Fn(Wedge) -> bool) {
    for _ in 0..500 {
        let mut t = s.clone();
        act(&mut t, pid, json!({"type": "spin"}));
        if t.spin.as_ref().is_some_and(|sp| want(WHEEL[sp.wedge])) && t.seq != s.seq {
            *s = t;
            return;
        }
        s.rng.next_u64();
    }
    panic!("never landed");
}

fn is_cash(w: Wedge) -> bool {
    matches!(w, Wedge::Cash { .. })
}

fn bots(n: usize) -> Vec<Player> {
    let mut ps = players(n);
    for p in &mut ps {
        p.bot = true;
    }
    ps
}

// ---------------------------------------------------------------- list

#[test]
fn puzzle_list_is_sane() {
    assert!(total() >= 300, "only {} puzzles", total());
    let mut seen = BTreeSet::new();
    for c in categories() {
        assert!(c.puzzles.len() >= 10, "{} has only {}", c.name, c.puzzles.len());
        for p in &c.puzzles {
            assert!(p.chars().all(|ch| ch.is_ascii_uppercase() || " '-&".contains(ch)), "{p:?} has odd characters");
            assert_eq!(p.split_whitespace().collect::<Vec<_>>().join(" "), *p, "{p:?} spacing");
            assert!(letters(p).len() >= 5, "{p:?} is too short");
            let lines = layout(p).unwrap_or_else(|| panic!("{p:?} doesn't fit the board"));
            assert!(lines.len() <= ROWS && lines.iter().all(|l| l.len() <= COLS));
            assert_eq!(lines.join(" "), *p);
            assert!(seen.insert(letters(p)), "duplicate {p:?}");
        }
    }
    let bonus_ok = (0..total())
        .filter(|i| {
            let t = entry(*i).1;
            letters(t).len() <= 16 && t.split(' ').count() <= 3 && letters(t).chars().filter(|c| !GIVEN.contains(*c)).count() >= 3
        })
        .count();
    assert!(bonus_ok >= 100, "only {bonus_ok} bonus puzzles");
}

#[test]
fn layout_balances_lines() {
    assert_eq!(layout("EASY AS PIE").unwrap(), vec!["EASY", "AS PIE"]);
    assert_eq!(layout("TOASTER").unwrap(), vec!["TOASTER"]);
    assert_eq!(layout("ICE RINK").unwrap(), vec!["ICE RINK"]);
    let l = layout("CROSS THAT BRIDGE WHEN WE COME TO IT").unwrap();
    assert_eq!(l.len(), 3);
    assert!(layout("AAAAAAAAAAAAAAA").is_none());
    assert!(layout("ONE TWO THREE FOUR FIVE SIX SEVEN EIGHT NINE TEN ELEVEN TWELVE").is_none());
}

#[test]
fn the_wheel() {
    assert_eq!(WHEEL.len(), 24);
    assert_eq!(WHEEL.iter().filter(|w| **w == Wedge::Bankrupt).count(), 2);
    assert_eq!(WHEEL.iter().filter(|w| **w == Wedge::Lose).count(), 1);
    assert_eq!(WHEEL.iter().filter(|w| **w == Wedge::Free).count(), 1);
    assert_eq!(WHEEL[0], Wedge::Top);
    let mut s = with_puzzle(2, "EASY AS PIE");
    assert_eq!(s.wedge_value(Wedge::Top), Some(2500));
    s.round = 4;
    assert_eq!(s.wedge_value(Wedge::Top), Some(5000));
}

// --------------------------------------------------------------- setup

#[test]
fn setup_config_and_start() {
    let mut s = fresh(3);
    assert_eq!(s.phase, Phase::Setup);
    assert_eq!((s.rounds, s.bonus_on), (3, true));
    act(&mut s, "b", json!({"type": "config", "rounds": 5}));
    assert_eq!(s.rounds, 3, "only the host sets up");
    act(&mut s, "a", json!({"type": "config", "rounds": 7}));
    assert_eq!(s.rounds, 3, "not an option");
    act(&mut s, "a", json!({"type": "config", "rounds": 5}));
    act(&mut s, "a", json!({"type": "config", "bonus": false}));
    assert_eq!((s.rounds, s.bonus_on), (5, false));
    act(&mut s, "b", json!({"type": "start"}));
    assert_eq!(s.phase, Phase::Setup);
    act(&mut s, "a", json!({"type": "start"}));
    assert_eq!(s.phase, Phase::Turn);
    assert!(s.puzzle.is_some());
    assert_eq!(s.actor(), Some("a"));
    let before = dump(&s);
    act(&mut s, "a", json!({"type": "config", "rounds": 3}));
    act(&mut s, "a", json!({"type": "start"}));
    assert_eq!(dump(&s), before, "out of phase");
}

// --------------------------------------------------------------- turns

#[test]
fn a_cash_spin_then_a_consonant_pays_per_place() {
    let mut s = with_puzzle(3, "EASY AS PIE");
    spin_to(&mut s, "a", is_cash);
    assert_eq!(s.phase, Phase::Call);
    let v = s.wedge_value;
    assert!(v >= 300);
    // Vowels, used letters and other players are refused.
    let before = dump(&s);
    act(&mut s, "a", json!({"type": "call", "letter": "A"}));
    act(&mut s, "b", json!({"type": "call", "letter": "S"}));
    act(&mut s, "a", json!({"type": "spin"}));
    assert_eq!(dump(&s), before);
    act(&mut s, "a", json!({"type": "call", "letter": "s"}));
    assert_eq!(s.scores["a"].cash, 2 * v);
    assert_eq!(s.phase, Phase::Turn);
    assert_eq!(s.actor(), Some("a"), "a hit keeps the turn");
    let e = s.last.clone().unwrap();
    assert_eq!((e.kind, e.letter, e.count, e.amount), (Kind::Hit, Some('S'), 2, 2 * v));
    // A miss passes the turn.
    spin_to(&mut s, "a", is_cash);
    act(&mut s, "a", json!({"type": "call", "letter": "Z"}));
    assert_eq!(s.last.as_ref().unwrap().kind, Kind::Miss);
    assert_eq!(s.actor(), Some("b"));
    assert_eq!(s.scores["a"].cash, 2 * v, "round money stays");
}

#[test]
fn bankrupt_lose_a_turn_and_free_spin() {
    let mut s = with_puzzle(2, "EASY AS PIE");
    s.scores.get_mut("a").unwrap().cash = 1200;
    s.scores.get_mut("a").unwrap().bank = 3000;
    spin_to(&mut s, "a", |w| w == Wedge::Bankrupt);
    assert_eq!(s.scores["a"].cash, 0);
    assert_eq!(s.scores["a"].bank, 3000, "the bank is safe");
    assert_eq!(s.last.as_ref().unwrap().amount, 1200);
    assert_eq!((s.phase, s.actor()), (Phase::Turn, Some("b")));

    spin_to(&mut s, "b", |w| w == Wedge::Free);
    assert_eq!(s.scores["b"].tokens, 1);
    assert_eq!(s.actor(), Some("b"), "a free spin goes again");
    // The token saves the turn on Lose a Turn…
    spin_to(&mut s, "b", |w| w == Wedge::Lose);
    assert!(s.last.as_ref().unwrap().token);
    assert_eq!((s.actor(), s.scores["b"].tokens), (Some("b"), 0));
    // …but not twice.
    spin_to(&mut s, "b", |w| w == Wedge::Lose);
    assert!(!s.last.as_ref().unwrap().token);
    assert_eq!(s.actor(), Some("a"));
    // And never on Bankrupt.
    s.scores.get_mut("a").unwrap().tokens = 2;
    spin_to(&mut s, "a", |w| w == Wedge::Bankrupt);
    assert_eq!((s.actor(), s.scores["a"].tokens), (Some("b"), 2));
    // A token also saves a missed letter.
    act(&mut s, "b", json!({"type": "solve", "text": "nope"}));
    assert_eq!(s.actor(), Some("a"));
    spin_to(&mut s, "a", is_cash);
    act(&mut s, "a", json!({"type": "call", "letter": "Q"}));
    assert!(s.last.as_ref().unwrap().token);
    assert_eq!((s.actor(), s.scores["a"].tokens), (Some("a"), 1));
}

#[test]
fn buying_vowels() {
    let mut s = with_puzzle(2, "EASY AS PIE");
    let before = dump(&s);
    act(&mut s, "a", json!({"type": "buy", "letter": "A"}));
    assert_eq!(dump(&s), before, "can't afford it");
    s.scores.get_mut("a").unwrap().cash = 600;
    act(&mut s, "a", json!({"type": "buy", "letter": "S"}));
    assert_eq!(s.seq, before_seq(&before), "consonants aren't for sale");
    act(&mut s, "a", json!({"type": "buy", "letter": "a"}));
    assert_eq!(s.scores["a"].cash, 350);
    assert_eq!(s.last.as_ref().unwrap().count, 2);
    assert_eq!(s.actor(), Some("a"));
    act(&mut s, "a", json!({"type": "buy", "letter": "O"}));
    assert_eq!(s.scores["a"].cash, 100);
    assert_eq!(s.last.as_ref().unwrap().kind, Kind::NoVowel);
    assert_eq!(s.actor(), Some("b"));
}

fn before_seq(json: &str) -> u32 {
    serde_json::from_str::<Value>(json).unwrap()["seq"].as_u64().unwrap() as u32
}

#[test]
fn only_vowels_left_closes_the_wheel_and_vowels_are_free_when_broke() {
    let mut s = with_puzzle(2, "EASY AS PIE");
    s.called = vec!['S', 'Y', 'P'];
    assert!(!s.consonants_left());
    let before = dump(&s);
    act(&mut s, "a", json!({"type": "spin"}));
    assert_eq!(dump(&s), before, "nothing to spin for");
    let p = G::private_view(&s, "a");
    let m = p.mine.unwrap();
    assert!(!m.can_spin && m.can_buy && m.vowel_free);
    act(&mut s, "a", json!({"type": "buy", "letter": "E"}));
    assert_eq!(s.scores["a"].cash, 0);
    assert_eq!(s.last.as_ref().unwrap().amount, 0);
    act(&mut s, "a", json!({"type": "buy", "letter": "A"}));
    assert_eq!(s.phase, Phase::Turn);
    // The last letter found solves it.
    act(&mut s, "a", json!({"type": "buy", "letter": "I"}));
    assert_eq!(s.phase, Phase::Solved);
    assert_eq!(s.solver.as_deref(), Some("a"));
    assert_eq!(s.scores["a"].bank, ROUND_MIN);
    assert!(s.last.as_ref().unwrap().done);
}

#[test]
fn solving_banks_round_money_and_the_others_lose_theirs() {
    let mut s = with_puzzle(3, "PIECE OF CAKE");
    s.scores.get_mut("a").unwrap().cash = 700;
    s.scores.get_mut("b").unwrap().cash = 2400;
    act(&mut s, "a", json!({"type": "solve", "text": "piece of cape"}));
    assert_eq!(s.last.as_ref().unwrap().kind, Kind::Wrong);
    assert_eq!(s.actor(), Some("b"));
    assert_eq!(s.attempts.len(), 1);
    act(&mut s, "b", json!({"type": "solve", "text": "Piece of  cake!"}));
    assert_eq!(s.phase, Phase::Solved);
    assert_eq!(s.scores["b"].bank, 2400);
    assert_eq!(s.scores["b"].solved, 1);
    assert_eq!(s.last.as_ref().unwrap().amount, 2400);
    assert_eq!(s.results.len(), 1);
    assert_eq!(s.results[0].text, "PIECE OF CAKE");
    let v = G::public_view(&s);
    assert_eq!(v.solution.as_deref(), Some("PIECE OF CAKE"));
    assert!(v.board.iter().flatten().all(|c| c.is_some()));
    // The next round: round money is gone, the next seat starts.
    act(&mut s, "c", json!({"type": "next", "round": 0}));
    act(&mut s, "c", json!({"type": "next", "round": 0}));
    assert_eq!(s.round, 1, "a stale Next is ignored");
    assert_eq!(s.phase, Phase::Turn);
    assert_eq!(s.actor(), Some("b"));
    assert!(s.scores.values().all(|x| x.cash == 0));
    assert_eq!(s.scores["a"].bank, 0);
}

#[test]
fn a_solve_banks_at_least_the_minimum() {
    let mut s = with_puzzle(2, "PIECE OF CAKE");
    act(&mut s, "a", json!({"type": "solve", "text": "PIECE OF CAKE"}));
    assert_eq!(s.scores["a"].bank, ROUND_MIN);
}

#[test]
fn out_of_turn_and_unseated_do_nothing() {
    let mut s = with_puzzle(3, "PIECE OF CAKE");
    let before = dump(&s);
    act(&mut s, "b", json!({"type": "spin"}));
    act(&mut s, "b", json!({"type": "solve", "text": "PIECE OF CAKE"}));
    act(&mut s, "zz", json!({"type": "spin"}));
    act(&mut s, "a", json!({"type": "call", "letter": "C"}));
    act(&mut s, "a", json!({"type": "next"}));
    act(&mut s, "a", json!({"type": "pick", "letters": "CDMA"}));
    act(&mut s, "a", json!({"type": "solve", "text": "!!"}));
    assert_eq!(dump(&s), before);
}

#[test]
fn rounds_bonus_and_the_end() {
    let mut s = fresh(2);
    act(&mut s, "a", json!({"type": "start"}));
    for r in 0..3 {
        assert_eq!(s.round, r);
        let who = s.actor().unwrap().to_string();
        let text = s.text().unwrap().to_string();
        if r < 2 {
            s.scores.get_mut(&who).unwrap().cash = 1500;
        }
        act(&mut s, &who, json!({"type": "solve", "text": text}));
        assert_eq!(s.phase, Phase::Solved);
        act(&mut s, "b", json!({"type": "next"}));
    }
    // a solved rounds 1 and 3 (1500 + 1000), b round 2 (1500).
    assert_eq!(s.scores["a"].bank, 2500);
    assert_eq!(s.phase, Phase::BonusPick);
    let bonus = s.bonus.clone().unwrap();
    assert_eq!(bonus.pid, "a");
    assert_eq!(s.called, GIVEN.chars().collect::<Vec<_>>());
    // The envelope stays sealed.
    let pv = serde_json::to_value(G::public_view(&s)).unwrap();
    assert!(pv["bonus"]["prize"].is_null());
    // Bad picks are refused: a given letter, two vowels, four consonants.
    let before = dump(&s);
    for bad in ["RCDA", "CDAO", "CDMG", "CDA", "CCDA"] {
        act(&mut s, "a", json!({"type": "pick", "letters": bad}));
    }
    act(&mut s, "b", json!({"type": "pick", "letters": "CDMA"}));
    assert_eq!(dump(&s), before);
    act(&mut s, "a", json!({"type": "pick", "letters": "cdma"}));
    assert_eq!(s.phase, Phase::BonusSolve);
    assert_eq!(s.called.len(), 10);
    let text = s.text().unwrap().to_string();
    act(&mut s, "a", json!({"type": "solve", "text": text}));
    assert_eq!(s.phase, Phase::Over);
    assert_eq!(s.scores["a"].bank, 2500 + bonus.prize);
    assert_eq!(s.winners(), vec!["a".to_string()]);
    let v = G::public_view(&s);
    assert_eq!(v.bonus.as_ref().unwrap().prize, Some(bonus.prize));
    assert_eq!(v.solution.as_deref(), Some(text.as_str()));
    act(&mut s, "b", json!({"type": "rematch"}));
    assert_eq!(s.phase, Phase::Setup);
    assert!(s.scores.values().all(|x| x.bank == 0));
}

#[test]
fn a_missed_or_passed_bonus_pays_nothing_and_no_bonus_ends_at_once() {
    let mut s = fresh(2);
    act(&mut s, "a", json!({"type": "start"}));
    s.rounds = 3;
    s.round = 2;
    let text = s.text().unwrap().to_string();
    act(&mut s, "a", json!({"type": "solve", "text": text}));
    act(&mut s, "a", json!({"type": "next"}));
    assert_eq!(s.phase, Phase::BonusPick);
    act(&mut s, "a", json!({"type": "pick", "letters": "CDMA"}));
    act(&mut s, "a", json!({"type": "solve", "text": "SURELY NOT THIS"}));
    assert_eq!(s.phase, Phase::Over);
    assert_eq!(s.scores["a"].bank, ROUND_MIN);
    assert_eq!(s.last.as_ref().unwrap().kind, Kind::BonusMiss);

    let mut s = fresh(2);
    act(&mut s, "a", json!({"type": "config", "bonus": false}));
    act(&mut s, "a", json!({"type": "start"}));
    s.round = 2;
    let text = s.text().unwrap().to_string();
    act(&mut s, "a", json!({"type": "solve", "text": text}));
    act(&mut s, "b", json!({"type": "next"}));
    assert_eq!(s.phase, Phase::Over);
    assert!(s.bonus.is_none());
}

#[test]
fn bonus_pass() {
    let mut s = fresh(1);
    act(&mut s, "a", json!({"type": "start"}));
    s.round = 2;
    let text = s.text().unwrap().to_string();
    act(&mut s, "a", json!({"type": "solve", "text": text}));
    act(&mut s, "a", json!({"type": "next"}));
    act(&mut s, "a", json!({"type": "pick", "letters": "CDMA"}));
    act(&mut s, "a", json!({"type": "pass"}));
    assert_eq!(s.phase, Phase::Over);
    assert_eq!(s.bonus.as_ref().unwrap().won, Some(false));
}

#[test]
fn puzzles_do_not_repeat() {
    let mut s = fresh(2);
    act(&mut s, "a", json!({"type": "config", "rounds": 5}));
    act(&mut s, "a", json!({"type": "start"}));
    let mut seen = BTreeSet::new();
    for _ in 0..5 {
        assert!(seen.insert(s.puzzle.unwrap()));
        let who = s.actor().unwrap().to_string();
        let text = s.text().unwrap().to_string();
        act(&mut s, &who, json!({"type": "solve", "text": text}));
        act(&mut s, "a", json!({"type": "next"}));
    }
    assert!(!seen.contains(&s.puzzle.unwrap()), "the bonus puzzle is new too");
}

// --------------------------------------------------------- hidden info

#[test]
fn the_solution_never_reaches_a_view_before_it_is_solved() {
    for seed in 0..40 {
        let mut s = G::setup(&players(3), seed);
        act(&mut s, "a", json!({"type": "start"}));
        let text = s.text().unwrap().to_string();
        let word = text.split(' ').max_by_key(|w| w.len()).unwrap();
        for pid in ["a", "b", "c", "zz"] {
            let j = serde_json::to_string(&G::private_view(&s, pid)).unwrap();
            if word.len() >= 4 {
                assert!(!j.contains(word), "{pid} sees {word}");
            }
            assert!(!j.contains(&format!("\"puzzle\"")), "no puzzle id");
        }
        let v = G::public_view(&s);
        assert!(v.solution.is_none());
        assert!(v.board.iter().flatten().all(|c| c.map_or(true, |c| !c.is_ascii_alphabetic())));
        // Called letters show, nothing else.
        spin_to(&mut s, "a", is_cash);
        act(&mut s, "a", json!({"type": "call", "letter": "T"}));
        let v = G::public_view(&s);
        assert!(v.board.iter().flatten().flatten().all(|c| !c.is_ascii_alphabetic() || *c == 'T'));
    }
}

#[test]
fn the_bonus_puzzle_and_prize_stay_hidden() {
    let mut s = fresh(2);
    act(&mut s, "a", json!({"type": "start"}));
    s.round = 2;
    let text = s.text().unwrap().to_string();
    act(&mut s, "a", json!({"type": "solve", "text": text}));
    act(&mut s, "a", json!({"type": "next"}));
    let text = s.text().unwrap().to_string();
    let prize = s.bonus.as_ref().unwrap().prize;
    for phase in 0..2 {
        for pid in ["a", "b"] {
            let j = serde_json::to_string(&G::private_view(&s, pid)).unwrap();
            assert!(!j.contains(&format!("{prize}")), "the prize shows");
            for w in text.split(' ').filter(|w| w.len() >= 4) {
                let hidden = w.chars().any(|c| !s.called.contains(&c));
                assert!(!hidden || !j.contains(w), "{w} shows");
            }
        }
        if phase == 0 {
            act(&mut s, "a", json!({"type": "pick", "letters": "CDMA"}));
        }
    }
}

#[test]
fn spectators_and_flags() {
    let s = with_puzzle(2, "EASY AS PIE");
    let v = serde_json::to_value(G::private_view(&s, "zz")).unwrap();
    assert_eq!(v["spectator"], true);
    assert!(v.get("can_spin").is_none());
    let a = G::private_view(&s, "a").mine.unwrap();
    let b = G::private_view(&s, "b").mine.unwrap();
    assert!(a.can_spin && a.can_solve && !a.can_buy && !a.can_call);
    assert!(!b.can_spin && !b.can_solve);
}

// ----------------------------------------------------------------- bots

#[test]
fn bots_play_whole_games_for_every_table_size() {
    for n in 1..=8 {
        for seed in 0..6 {
            let mut s = G::setup(&bots(n), seed * 31 + n as u64);
            if seed % 2 == 1 {
                s.rounds = 5;
            }
            if seed % 3 == 2 {
                s.bonus_on = false;
            }
            let pids = s.order.clone();
            let steps = bot_playout::<G>(&mut s, &pids, 20_000);
            assert_eq!(s.phase, Phase::Over, "{n} bots, seed {seed}: stuck in {:?} after {steps}", s.phase);
            assert_eq!(s.results.len() as u32, s.rounds);
            assert!(!s.winners().is_empty());
            if s.bonus_on {
                assert!(s.bonus.as_ref().unwrap().won.is_some());
            }
        }
    }
}

#[test]
fn bots_are_idle_when_nothing_is_theirs_and_never_no_op() {
    for seed in 0..10 {
        let mut s = G::setup(&bots(3), seed);
        for _ in 0..3000 {
            if s.phase == Phase::Over {
                break;
            }
            let mut acted = false;
            for pid in s.order.clone() {
                let mut t = s.clone();
                let Some(a) = G::bot(&mut t, &pid) else { continue };
                let before = dump(&t);
                G::action(&mut t, &pid, a.clone());
                assert_ne!(dump(&t), before, "bot {pid} no-op {a:?} in {:?}", s.phase);
                if !matches!(s.phase, Phase::Setup | Phase::Solved) {
                    assert_eq!(s.actor(), Some(pid.as_str()), "only the player on turn acts");
                }
                s = t;
                acted = true;
                break;
            }
            assert!(acted, "nobody acts in {:?}", s.phase);
        }
        assert_eq!(s.phase, Phase::Over);
        let mut t = s.clone();
        assert!(s.order.iter().all(|p| G::bot(&mut t, p).is_none()));
    }
}

#[test]
fn bot_solves_a_nearly_finished_puzzle_and_calls_useful_letters() {
    let mut s = with_puzzle(2, "CHOCOLATE CHIP COOKIES");
    s.called = "CHOLATPKS".chars().collect();
    // Only the E and I hidden: any bot knows this one or works it out.
    let mut solved = 0;
    for pid in ["a", "b"] {
        let mut t = s.clone();
        t.turn = t.order.iter().position(|p| p == pid).unwrap();
        let v = G::private_view(&t, pid);
        if knows(pid, "CHOCOLATE CHIP COOKIES") {
            match bot_move(&v, pid, &mut t.rng) {
                Action::Solve { text } => {
                    assert_eq!(text, "CHOCOLATE CHIP COOKIES");
                    solved += 1;
                }
                other => panic!("{other:?}"),
            }
        }
    }
    let _ = solved;
    // In the call phase a bot that recognises the puzzle calls a letter in it.
    let mut s = with_puzzle(2, "PEANUT BUTTER SANDWICH");
    s.called = "PNTBRSDE".chars().collect();
    s.phase = Phase::Call;
    s.wedge_value = 500;
    for seed in 0..20u64 {
        let pid = format!("bot{seed}");
        s.order[0] = pid.clone();
        s.scores.insert(pid.clone(), Score::default());
        let v = G::private_view(&s, &pid);
        if !knows(&pid, "PEANUT BUTTER SANDWICH") {
            continue;
        }
        let Action::Call { letter } = bot_move(&v, &pid, &mut Rng::new(seed)) else { panic!() };
        assert!("WHC".contains(letter), "{pid} called {letter}");
    }
}

#[test]
fn a_seat_turned_bot_mid_turn_carries_on() {
    let mut s = with_puzzle(2, "EASY AS PIE");
    spin_to(&mut s, "a", is_cash);
    let mut t = s.clone();
    let a = G::bot(&mut t, "a").expect("a bot calls the letter");
    assert!(matches!(a, Action::Call { .. }));
    let mut t = s.clone();
    assert!(G::bot(&mut t, "b").is_none());
}

#[test]
fn json_bridge_round_trip() {
    let ps = serde_json::to_string(&players(3)).unwrap();
    let st = json_setup::<G>(&ps, 9).unwrap();
    let st = json_action::<G>(&st, "a", r#"{"type":"config","rounds":4}"#).unwrap();
    let st = json_action::<G>(&st, "a", r#"{"type":"start"}"#).unwrap();
    let st = json_action::<G>(&st, "a", r#"{"type":"spin","power":0.9}"#).unwrap();
    let v: Value = serde_json::from_str(&json_public_view::<G>(&st).unwrap()).unwrap();
    assert_eq!(v["rounds"], 4);
    assert!(v["spin"]["turns"].as_u64().unwrap() >= 4);
    assert_eq!(v["wheel"].as_array().unwrap().len(), 24);
    let p: Value = serde_json::from_str(&json_private_view::<G>(&st, "b").unwrap()).unwrap();
    assert_eq!(p["me"], "b");
    assert!(json_action::<G>(&st, "a", r#"{"type":"bogus"}"#).is_err());
    let s2: State = serde_json::from_str(&st).unwrap();
    assert_eq!(dump(&s2), st);
    // A bot step from JSON.
    let mut st = st;
    for _ in 0..50 {
        for pid in ["a", "b", "c"] {
            if let Some(n) = json_bot_step::<G>(&st, pid).unwrap() {
                st = n;
            }
        }
    }
    let s3: State = serde_json::from_str(&st).unwrap();
    assert!(s3.seq > 3);
}

#[test]
fn bot_calls_are_fast() {
    let mut s = G::setup(&bots(8), 5);
    let start = std::time::Instant::now();
    let pids = s.order.clone();
    let steps = bot_playout::<G>(&mut s, &pids, 20_000);
    let per = start.elapsed().as_secs_f64() * 1000.0 / steps.max(1) as f64;
    assert!(per < 20.0, "{per:.2} ms per bot step");
}

#[test]
fn bots_play_like_contestants() {
    // Over many rounds: most end with a real solve before the board is full,
    // wrong solves are rare, and the wheel gets spun plenty.
    let (mut solves, mut rounds, mut wrong, mut spins, mut bonus_wins, mut bonuses) = (0, 0, 0, 0, 0, 0);
    for seed in 0..40 {
        let mut s = G::setup(&bots(3), seed);
        for _ in 0..5000 {
            if s.phase == Phase::Over {
                break;
            }
            let pid = s.actor().unwrap_or(s.host()).to_string();
            let Some(a) = G::bot(&mut s, &pid) else { break };
            G::action(&mut s, &pid, a);
            if let Some(e) = &s.last {
                if e.done && s.phase == Phase::Solved {
                    rounds += 1;
                    if e.kind == Kind::Solve {
                        solves += 1;
                    }
                }
            }
            if s.last.as_ref().is_some_and(|e| e.kind == Kind::Wrong && e.seq == s.seq) {
                wrong += 1;
            }
            if s.last.as_ref().is_some_and(|e| e.kind == Kind::Cash && e.seq == s.seq) {
                spins += 1;
            }
        }
        if let Some(b) = &s.bonus {
            bonuses += 1;
            bonus_wins += (b.won == Some(true)) as u32;
        }
    }
    println!("rounds {rounds} solves {solves} wrong {wrong} cash spins {spins} bonus {bonus_wins}/{bonuses}");
    assert!(solves * 2 >= rounds, "{solves} of {rounds} solved");
    assert!(wrong * 4 <= rounds, "{wrong} wrong solves in {rounds} rounds");
    assert!(spins >= rounds * 3);
}

// ---------------------------------------------------------- own puzzles

const MINE: &str = "# our family's puzzles\n\
Holiday | Camping in the rain\n\
Food & Drink | grandma's apple pie\n\
the big red barn\n\
Pets | A dog called Biscuit\n\
  Phrase |   see you   later   alligator  \n\
Thing | the blue bicycle\n\
Sport | Sunday football\n";

#[test]
fn parsing_own_puzzles() {
    let (ok, bad) = parse_puzzles(MINE);
    assert_eq!(ok.len(), 7);
    assert!(bad.is_empty(), "{bad:?}");
    assert_eq!(ok[0], CustomPuzzle { category: "Holiday".into(), text: "CAMPING IN THE RAIN".into() });
    assert_eq!(ok[1].text, "GRANDMA'S APPLE PIE");
    assert_eq!(ok[2].category, DEFAULT_CATEGORY);
    assert_eq!(ok[4], CustomPuzzle { category: "Phrase".into(), text: "SEE YOU LATER ALLIGATOR".into() });

    let (ok, bad) = parse_puzzles("Fun | It\u{2019}s a match\nA | B | C\nCaf\u{e9} au lait\nOK\nTHIS PUZZLE IS FAR TOO LONG TO FIT ON THE BOARD OF FOUR ROWS AT ALL\nfun | its a match\n | Nameless\nx|   \n");
    assert_eq!(ok.len(), 2, "{ok:?}");
    assert_eq!(ok[0].text, "IT'S A MATCH");
    assert_eq!(ok[1], CustomPuzzle { category: DEFAULT_CATEGORY.into(), text: "NAMELESS".into() });
    let whys: Vec<&str> = bad.iter().map(|b| b.why).collect();
    assert_eq!(whys, ["more than one |", "letters A to Z only", "at least 3 letters", "too long for the board", "already in the list", "no phrase"]);

    // Caps: entries and category length.
    let many: String = (0..700).map(|i| format!("puzzle {}\n", spelled(i))).collect();
    assert_eq!(parse_puzzles(&many).0.len(), MAX_CUSTOM);
    let long_cat = format!("{} | hello there", "X".repeat(80));
    assert_eq!(parse_puzzles(&long_cat).0[0].category.len(), MAX_CATEGORY);
}

/// A distinct spelled-out number, letters only ("ONE TWO" for 21).
fn spelled(mut i: usize) -> String {
    const D: [&str; 10] = ["ZERO", "ONE", "TWO", "THREE", "FOUR", "FIVE", "SIX", "SEVEN", "EIGHT", "NINE"];
    let mut out = vec![];
    loop {
        out.push(D[i % 10]);
        i /= 10;
        if i == 0 {
            break;
        }
    }
    out.join(" ")
}

#[test]
fn own_puzzle_modes_and_minimums() {
    let mut s = fresh(3);
    // Any seated player, during setup only.
    act(&mut s, "zz", json!({"type": "custom", "mode": "mine", "text": MINE}));
    assert!(s.custom.is_empty());
    let few = "one two three\nfour five six\n";
    act(&mut s, "b", json!({"type": "custom", "mode": "mine", "text": few}));
    assert_eq!(s.mode, ListMode::Builtin, "Mine needs {MIN_MINE}");
    act(&mut s, "b", json!({"type": "custom", "mode": "mix", "text": few}));
    assert_eq!((s.mode, s.custom.len()), (ListMode::Mix, 2));
    act(&mut s, "c", json!({"type": "custom", "mode": "mix", "text": "!!!"}));
    assert_eq!(s.custom.len(), 2, "an empty list changes nothing");
    act(&mut s, "b", json!({"type": "custom", "mode": "mine", "text": format!("{MINE}\nbad|line|here")}));
    assert_eq!((s.mode, s.custom.len(), s.skipped), (ListMode::Mine, 7, 1));
    let v = G::public_view(&s);
    assert_eq!((v.list.size, v.list.custom, v.list.by.as_deref()), (7, 7, Some("b")));
    act(&mut s, "a", json!({"type": "custom", "mode": "builtin"}));
    assert_eq!((s.mode, s.custom.len(), s.list_by.clone()), (ListMode::Builtin, 0, None));
    act(&mut s, "b", json!({"type": "custom", "mode": "mine", "text": MINE}));
    act(&mut s, "a", json!({"type": "start"}));
    let before = dump(&s);
    act(&mut s, "a", json!({"type": "custom", "mode": "builtin"}));
    assert_eq!(dump(&s), before, "not once the game is on");
}

#[test]
fn mine_only_deals_the_rooms_puzzles_and_rematch_keeps_them() {
    let (mine, _) = parse_puzzles(MINE);
    let mut s = fresh(2);
    act(&mut s, "a", json!({"type": "config", "rounds": 5}));
    act(&mut s, "b", json!({"type": "custom", "mode": "mine", "text": MINE}));
    for game in 0..2 {
        act(&mut s, "a", json!({"type": "start"}));
        let mut seen = BTreeSet::new();
        let mut guard = 0;
        while s.phase != Phase::Over {
            guard += 1;
            assert!(guard < 100);
            if matches!(s.phase, Phase::Turn | Phase::BonusSolve) {
                let text = s.text().unwrap().to_string();
                if s.phase == Phase::Turn {
                    let cat = s.category().unwrap().to_string();
                    assert!(mine.iter().any(|p| p.text == text && p.category == cat), "{text} is not ours");
                    assert!(seen.insert(text.clone()), "{text} repeats in one game");
                    assert!(s.is_custom());
                }
                let who = s.actor().unwrap().to_string();
                act(&mut s, &who, json!({"type": "solve", "text": text}));
            } else if s.phase == Phase::BonusPick {
                let who = s.actor().unwrap().to_string();
                let open: String = "BCDFGHJKMPQVWXYZ".chars().filter(|c| !s.called.contains(c)).take(3).chain(['A']).collect();
                act(&mut s, &who, json!({"type": "pick", "letters": open}));
            } else {
                act(&mut s, "a", json!({"type": "next"}));
            }
        }
        assert_eq!(seen.len(), 5, "game {game}");
        act(&mut s, "a", json!({"type": "rematch"}));
        assert_eq!((s.mode, s.custom.len()), (ListMode::Mine, 7), "a rematch keeps the list");
    }
}

#[test]
fn mix_deals_from_both() {
    let (mut ours, mut theirs) = (0, 0);
    for seed in 0..20 {
        let mut s = G::setup(&players(2), seed);
        act(&mut s, "a", json!({"type": "custom", "mode": "mix", "text": MINE}));
        act(&mut s, "a", json!({"type": "start"}));
        if s.is_custom() {
            ours += 1
        } else {
            theirs += 1
        }
    }
    assert!(ours >= 4 && theirs >= 4, "{ours} own, {theirs} built-in");
}

#[test]
fn own_puzzles_never_leak_before_they_are_played() {
    let (mine, _) = parse_puzzles(MINE);
    let mut s = fresh(3);
    act(&mut s, "c", json!({"type": "custom", "mode": "mine", "text": MINE}));
    let check = |s: &State| {
        let current = s.text().map(str::to_string);
        for pid in ["a", "b", "c", "zz"] {
            let j = serde_json::to_string(&G::private_view(s, pid)).unwrap();
            for p in &mine {
                let played = s.results.iter().any(|r| r.text == p.text);
                let solved_now = s.phase == Phase::Solved && current.as_deref() == Some(p.text.as_str());
                if played || solved_now {
                    continue;
                }
                let on_board = current.as_deref() == Some(p.text.as_str());
                for w in p.text.split(' ').filter(|w| w.len() >= 5) {
                    let all_called = w.chars().all(|c| s.called.contains(&c));
                    assert!((on_board && all_called) || !j.contains(w), "{pid} sees {w} in {:?}", s.phase);
                }
                if !on_board {
                    assert!(!j.contains(&format!("\"{}\"", p.category)), "{pid} sees category {}", p.category);
                }
            }
        }
    };
    check(&s);
    act(&mut s, "a", json!({"type": "start"}));
    check(&s);
    spin_to(&mut s, "a", is_cash);
    act(&mut s, "a", json!({"type": "call", "letter": "T"}));
    check(&s);
    let text = s.text().unwrap().to_string();
    let who = s.actor().unwrap().to_string();
    act(&mut s, &who, json!({"type": "solve", "text": text}));
    check(&s);
}

#[test]
fn bots_finish_games_with_the_rooms_own_puzzles() {
    let short = "Fun | hide and seek\nFun | tag you are it\nfrozen peas\nlong walks on the beach\nZoo | a cheeky monkey\nHome | the kitchen sink\nwet socks\nHome | a squeaky door\n";
    for n in [1, 3, 5] {
        for seed in 0..6 {
            for mode in ["mine", "mix"] {
                let mut s = G::setup(&bots(n), seed * 7 + n as u64);
                act(&mut s, "a", json!({"type": "custom", "mode": mode, "text": short}));
                assert_eq!(s.custom.len(), 8);
                s.rounds = 5;
                let pids = s.order.clone();
                let steps = bot_playout::<G>(&mut s, &pids, 20_000);
                assert_eq!(s.phase, Phase::Over, "{n} bots, {mode}, seed {seed}: stuck in {:?} after {steps}", s.phase);
                assert_eq!(s.results.len(), 5);
                if mode == "mine" {
                    assert!(s.results.iter().all(|r| s.custom.iter().any(|p| p.text == r.text)));
                }
            }
        }
    }
}

// ------------------------------------------------------------------ packs

fn ids(v: &[&str]) -> Vec<String> {
    v.iter().map(|s| s.to_string()).collect()
}

#[test]
fn every_pack_parses_with_no_duplicates() {
    let files = couchlink_content::pack_list(packs::PACKS_JSON).unwrap();
    assert_eq!(files, packs::PACK_FILES.iter().map(|f| f.0).collect::<Vec<_>>());
    let all: Vec<packs::Pack> = couchlink_content::parse_all(packs::PACK_FILES).unwrap();
    assert_eq!(all.len(), packs().len(), "every pack loads");
    for p in &all {
        assert!(packs::count(p) >= MIN_MINE, "{} is big enough to play on its own", p.id);
        let dup = couchlink_content::duplicates(p.categories.iter().map(|c| &c.name));
        assert!(dup.is_empty(), "{}: categories twice {dup:?}", p.id);
        let dup = couchlink_content::duplicates(p.categories.iter().flat_map(|c| c.puzzles.iter().map(|t| letters(t))));
        assert!(dup.is_empty(), "{}: duplicates {dup:?}", p.id);
        for c in &p.categories {
            assert!(!c.name.trim().is_empty() && !c.puzzles.is_empty(), "{}: empty category", p.id);
            for t in &c.puzzles {
                assert!(t.chars().all(|ch| ch.is_ascii_uppercase() || " '-&".contains(ch)), "{}: {t:?} has odd characters", p.id);
                assert!(layout(t).is_some(), "{}: {t:?} doesn't fit the board", p.id);
            }
        }
    }
    assert!(packs().iter().any(|p| p.default));
}

/// The puzzles as they were before they moved to content/wheel-of-fortune:
/// the default packs deal from exactly the same list in the same order.
#[test]
fn default_packs_are_the_old_list() {
    let counts: Vec<(String, usize)> = packs().iter().map(|p| (p.id.clone(), packs::count(p))).collect();
    assert_eq!(counts, vec![("base".to_string(), 363)]);
    assert_eq!(categories().len(), 15);
    assert_eq!(total(), 363);
    assert_eq!(packs::pool(&packs::default_packs()), (0..363).collect::<Vec<usize>>());
    assert_eq!(entry(0), (0, "A PENNY FOR YOUR THOUGHTS"));
    assert_eq!(categories()[0].name, "Phrase");
    assert_eq!(fresh(3).packs, packs::default_packs());
}

#[test]
fn host_toggles_packs() {
    let mut s = fresh(3);
    let all = packs::default_packs();
    act(&mut s, "b", json!({"type": "packs", "ids": ["base"]}));
    assert_eq!(s.packs, all, "only the host picks packs");
    act(&mut s, "a", json!({"type": "packs", "ids": []}));
    assert_eq!(s.packs, all, "at least one pack stays on");
    act(&mut s, "a", json!({"type": "packs", "ids": ["nope"]}));
    assert_eq!(s.packs, all, "unknown packs change nothing");
    act(&mut s, "a", json!({"type": "packs", "ids": ["nope", "base", "base"]}));
    assert_eq!(s.packs, ids(&["base"]), "known packs once");
    let v = G::public_view(&s);
    assert_eq!(v.packs.len(), packs().len());
    assert!(v.packs.iter().all(|p| p.on == s.packs.contains(&p.id)));
    assert_eq!(v.packs[0].count, 363);
    assert_eq!(v.list.size, packs::pool(&s.packs).len());
    act(&mut s, "a", json!({"type": "start"}));
    assert!(packs::pool(&s.packs).contains(&s.puzzle.unwrap()), "dealt from the packs on");
    act(&mut s, "a", json!({"type": "packs", "ids": []}));
    assert_eq!(s.packs, ids(&["base"]), "only during setup");
}

#[test]
fn mine_ignores_packs_and_mix_adds_to_them() {
    let mut s = fresh(2);
    act(&mut s, "b", json!({"type": "custom", "mode": "mine", "text": MINE}));
    assert_eq!(G::public_view(&s).list.size, 7, "Mine only: just the room's puzzles");
    act(&mut s, "b", json!({"type": "custom", "mode": "mix", "text": MINE}));
    assert_eq!(G::public_view(&s).list.size, packs::pool(&s.packs).len() + 7);
}
