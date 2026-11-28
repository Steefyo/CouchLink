use super::*;
use couchlink_core::{bot_playout, json_action, json_bot_step, json_private_view, json_public_view, json_setup, players};
use serde_json::{json, Value};
use std::collections::BTreeSet;

fn act(s: &mut State, pid: &str, a: Value) {
    Trivia::action(s, pid, serde_json::from_value(a).unwrap());
}

fn fresh(n: usize) -> State {
    Trivia::setup(&players(n), 42)
}

/// A game past setup, on its first question.
fn asking(n: usize) -> State {
    let mut s = fresh(n);
    act(&mut s, "a", json!({"type": "start"}));
    assert_eq!(s.phase, Phase::Question);
    s
}

fn correct(s: &State) -> u8 {
    s.cur.as_ref().unwrap().correct
}

fn wrong(s: &State) -> u8 {
    (correct(s) + 1) % 4
}

fn bots(n: usize) -> Vec<Player> {
    let mut ps = players(n);
    for p in &mut ps {
        p.bot = true;
    }
    ps
}

// ------------------------------------------------------------------ bank

#[test]
fn bank_is_sane() {
    assert!(BANK.len() >= 250, "only {} questions", BANK.len());
    let mut texts = BTreeSet::new();
    for (i, q) in BANK.iter().enumerate() {
        assert!(!q.q.trim().is_empty(), "#{i} empty question");
        assert!(q.q.ends_with('?'), "#{i} {:?} is not a question", q.q);
        assert!(texts.insert(q.q.to_lowercase()), "duplicate question {:?}", q.q);
        let answers: BTreeSet<String> = q.a.iter().map(|a| a.trim().to_lowercase()).collect();
        assert_eq!(answers.len(), 4, "#{i} {:?} needs 4 distinct answers", q.q);
        assert!(q.a.iter().all(|a| !a.trim().is_empty() && a.len() <= 40), "#{i} {:?} answer too long or empty", q.q);
    }
    for cat in CATS {
        let n = BANK.iter().filter(|q| q.cat == cat).count();
        assert!(n >= 25, "{cat:?} has only {n} questions");
    }
}

#[test]
fn answers_are_shuffled_and_correct_index_is_right() {
    let mut seen = [false; 4];
    for seed in 0..60 {
        let mut s = Trivia::setup(&players(2), seed);
        act(&mut s, "a", json!({"type": "start"}));
        let cur = s.cur.clone().unwrap();
        assert!(cur.correct < 4);
        assert_eq!(cur.answers[cur.correct as usize], BANK[cur.id].a[0], "correct index points at the right answer");
        let mut a: Vec<&str> = cur.answers.iter().map(String::as_str).collect();
        let mut b: Vec<&str> = BANK[cur.id].a.to_vec();
        a.sort();
        b.sort();
        assert_eq!(a, b, "same four answers");
        seen[cur.correct as usize] = true;
    }
    assert!(seen.iter().all(|&x| x), "the right answer lands in every slot");
}

// ----------------------------------------------------------------- setup

#[test]
fn setup_defaults_and_host_config() {
    let mut s = fresh(3);
    assert_eq!(s.phase, Phase::Setup);
    assert_eq!(s.count, DEFAULT_COUNT);
    assert!(!s.pick_mode);
    act(&mut s, "b", json!({"type": "config", "count": 5}));
    assert_eq!(s.count, 10, "only the host configures");
    act(&mut s, "a", json!({"type": "config", "count": 7}));
    assert_eq!(s.count, 10, "only offered lengths");
    act(&mut s, "a", json!({"type": "config", "count": 5, "pick": true}));
    assert_eq!((s.count, s.pick_mode), (5, true));
    act(&mut s, "b", json!({"type": "start"}));
    assert_eq!(s.phase, Phase::Setup, "only the host starts");
    act(&mut s, "a", json!({"type": "start"}));
    assert_eq!(s.phase, Phase::Pick);
    act(&mut s, "a", json!({"type": "config", "count": 20}));
    assert_eq!(s.count, 5, "no config after the start");
}

// ------------------------------------------------------------- answering

#[test]
fn one_answer_per_question_and_illegal_answers_change_nothing() {
    let mut s = asking(3);
    let before = serde_json::to_string(&s).unwrap();
    act(&mut s, "a", json!({"type": "answer", "choice": 4}));
    act(&mut s, "zz", json!({"type": "answer", "choice": 0}));
    act(&mut s, "a", json!({"type": "answer", "choice": 0, "q": 3}));
    act(&mut s, "a", json!({"type": "next"}));
    act(&mut s, "a", json!({"type": "rematch"}));
    act(&mut s, "b", json!({"type": "reveal"}));
    assert_eq!(serde_json::to_string(&s).unwrap(), before, "illegal actions change nothing");

    act(&mut s, "a", json!({"type": "answer", "choice": 1, "q": 0}));
    act(&mut s, "a", json!({"type": "answer", "choice": 2}));
    assert_eq!(s.answers, vec![Answer { pid: "a".into(), choice: 1 }], "first answer counts");
    assert_eq!(s.phase, Phase::Question);
}

#[test]
fn reveal_when_everyone_has_answered() {
    let mut s = asking(3);
    act(&mut s, "a", json!({"type": "answer", "choice": 0}));
    act(&mut s, "b", json!({"type": "answer", "choice": 1}));
    assert_eq!(s.phase, Phase::Question);
    act(&mut s, "c", json!({"type": "answer", "choice": 2}));
    assert_eq!(s.phase, Phase::Reveal);
    assert!(s.revealed);
    let before = s.answers.clone();
    act(&mut s, "c", json!({"type": "answer", "choice": 3}));
    assert_eq!(s.answers, before, "no answering after the reveal");
}

#[test]
fn host_can_reveal_now() {
    let mut s = asking(3);
    let c = correct(&s);
    act(&mut s, "b", json!({"type": "answer", "choice": c}));
    act(&mut s, "b", json!({"type": "reveal"}));
    assert_eq!(s.phase, Phase::Question, "only the host reveals early");
    act(&mut s, "a", json!({"type": "reveal", "q": 5}));
    assert_eq!(s.phase, Phase::Question, "a stale reveal is ignored");
    act(&mut s, "a", json!({"type": "reveal", "q": 0}));
    assert_eq!(s.phase, Phase::Reveal);
    assert_eq!(s.scores["b"].points, BASE + BONUS[0]);
    assert_eq!(s.scores["a"].points, 0, "no answer, no points");
    assert_eq!(s.scores["c"].points, 0);
    act(&mut s, "c", json!({"type": "answer", "choice": c}));
    assert_eq!(s.scores["c"].points, 0, "too late");
}

#[test]
fn scoring_rewards_answer_order() {
    let mut s = asking(5);
    let (c, w) = (correct(&s), wrong(&s));
    act(&mut s, "e", json!({"type": "answer", "choice": w}));
    act(&mut s, "d", json!({"type": "answer", "choice": c}));
    act(&mut s, "b", json!({"type": "answer", "choice": c}));
    act(&mut s, "a", json!({"type": "answer", "choice": c}));
    act(&mut s, "c", json!({"type": "answer", "choice": c}));
    assert_eq!(s.phase, Phase::Reveal);
    let pts = |p: &str| s.scores[p].points;
    assert_eq!(pts("e"), 0, "wrong answers score nothing, even first");
    assert_eq!(pts("d"), 150);
    assert_eq!(pts("b"), 130);
    assert_eq!(pts("a"), 115);
    assert_eq!(pts("c"), 100);
    assert_eq!(s.scores["d"].right, 1);
    assert_eq!(s.scores["e"].right, 0);
    assert_eq!(s.scores["d"].gain, 150);
    assert_eq!(s.rank("d"), 1);
    assert_eq!(s.rank("e"), 5);
    let v = serde_json::to_value(Trivia::public_view(&s)).unwrap();
    assert_eq!(v["reveal"]["correct"], c);
    assert_eq!(v["reveal"]["gains"]["b"], 130);
    assert_eq!(v["reveal"]["picks"]["e"], w);
    assert_eq!(v["reveal"]["counts"][c as usize], 4);
    assert_eq!(v["reveal"]["counts"][w as usize], 1);
}

// ------------------------------------------------------------------ flow

fn everyone_answers(s: &mut State, right: &[&str]) {
    let (c, w) = (correct(s), wrong(s));
    for p in s.order.clone() {
        let choice = if right.contains(&p.as_str()) { c } else { w };
        act(s, &p, json!({"type": "answer", "choice": choice}));
    }
}

#[test]
fn round_flow_to_the_end_and_rematch() {
    let mut s = fresh(2);
    act(&mut s, "a", json!({"type": "config", "count": 5}));
    act(&mut s, "a", json!({"type": "start"}));
    assert_eq!(s.game, 1);
    let mut asked = vec![];
    for i in 0..5 {
        assert_eq!(s.phase, Phase::Question);
        assert_eq!(s.qi, i);
        asked.push(s.cur.as_ref().unwrap().id);
        everyone_answers(&mut s, if i == 2 { &["a", "b"] } else { &["b"] });
        assert_eq!(s.phase, Phase::Reveal);
        act(&mut s, "b", json!({"type": "next"}));
        assert_eq!(s.phase, Phase::Reveal, "only the host moves on");
        act(&mut s, "a", json!({"type": "next", "q": i}));
        if i < 4 {
            assert_eq!(s.phase, Phase::Board, "scoreboard between questions");
            act(&mut s, "a", json!({"type": "next", "q": i + 7}));
            assert_eq!(s.phase, Phase::Board, "a stale next is ignored");
            act(&mut s, "a", json!({"type": "next", "q": i}));
        }
    }
    assert_eq!(s.phase, Phase::Over);
    assert_eq!(s.winners(), vec!["b".to_string()]);
    assert_eq!(s.scores["b"].right, 5);
    assert_eq!(s.scores["a"].points, 150, "a answered first, once right");
    let mut uniq = asked.clone();
    uniq.sort();
    uniq.dedup();
    assert_eq!(uniq.len(), 5, "no repeats within a quiz");
    // Mixed categories change every question.
    let cats: Vec<Cat> = asked.iter().map(|&i| BANK[i].cat).collect();
    assert!(cats.windows(2).all(|w| w[0] != w[1]), "{cats:?}");

    act(&mut s, "b", json!({"type": "rematch"}));
    assert_eq!(s.phase, Phase::Setup);
    act(&mut s, "a", json!({"type": "start"}));
    assert_eq!(s.game, 2);
    assert_eq!(s.scores["b"].points, 0, "scores reset");
    assert!(!asked.contains(&s.cur.as_ref().unwrap().id), "fresh questions in the rematch");
}

#[test]
fn speed_decides_between_equal_knowledge() {
    let mut s = fresh(3);
    act(&mut s, "a", json!({"type": "config", "count": 5}));
    act(&mut s, "a", json!({"type": "start"}));
    for i in 0..5 {
        // a and c take turns being first.
        let (c, w) = (correct(&s), wrong(&s));
        let first = if i % 2 == 0 { "a" } else { "c" };
        let second = if first == "a" { "c" } else { "a" };
        act(&mut s, first, json!({"type": "answer", "choice": c}));
        act(&mut s, second, json!({"type": "answer", "choice": c}));
        act(&mut s, "b", json!({"type": "answer", "choice": w}));
        act(&mut s, "a", json!({"type": "next"}));
        if s.phase == Phase::Board {
            act(&mut s, "a", json!({"type": "next"}));
        }
    }
    assert_eq!(s.phase, Phase::Over);
    // a was first three times, c twice: a leads by one speed bonus gap.
    assert_eq!(s.winners(), vec!["a".to_string()]);
    assert_eq!(s.scores["a"].points - s.scores["c"].points, BONUS[0] - BONUS[1]);
}

#[test]
fn scoreboard_remembers_previous_places() {
    let mut s = asking(2);
    everyone_answers(&mut s, &["b"]);
    act(&mut s, "a", json!({"type": "next"}));
    act(&mut s, "a", json!({"type": "next"}));
    everyone_answers(&mut s, &["a"]);
    assert_eq!(s.scores["b"].prev_rank, 1);
    assert_eq!(s.scores["a"].prev_rank, 2);
    let v = serde_json::to_value(Trivia::public_view(&s)).unwrap();
    assert_eq!(v["scores"]["a"]["rank"], 1, "a caught up: 150 each");
    assert_eq!(v["scores"]["b"]["rank"], 1);
    assert_eq!(v["scores"]["a"]["prev_rank"], 2);
}

#[test]
fn pick_mode_rotates_the_picker() {
    let mut s = fresh(3);
    act(&mut s, "a", json!({"type": "config", "pick": true, "count": 5}));
    act(&mut s, "a", json!({"type": "start"}));
    let mut pickers = vec![];
    for i in 0..4 {
        assert_eq!(s.phase, Phase::Pick);
        assert_eq!(s.choices.len(), CHOICES);
        let set: BTreeSet<Cat> = s.choices.iter().copied().collect();
        assert_eq!(set.len(), CHOICES, "distinct choices");
        let picker = s.picker.clone().unwrap();
        pickers.push(picker.clone());
        let not_offered = CATS.iter().copied().find(|c| !s.choices.contains(c)).unwrap();
        act(&mut s, &picker, json!({"type": "pick", "cat": not_offered}));
        assert_eq!(s.phase, Phase::Pick, "only offered categories");
        let cat = s.choices[1];
        let outsider = s.order.iter().find(|p| **p != picker && p.as_str() != "a").unwrap().clone();
        act(&mut s, &outsider, json!({"type": "pick", "cat": cat}));
        assert_eq!(s.phase, Phase::Pick, "only the picker or the host picks");
        act(&mut s, &picker, json!({"type": "pick", "cat": cat}));
        assert_eq!(s.phase, Phase::Question);
        assert_eq!(s.cur.as_ref().unwrap().cat, cat);
        assert_eq!(BANK[s.cur.as_ref().unwrap().id].cat, cat);
        act(&mut s, "a", json!({"type": "reveal"}));
        act(&mut s, "a", json!({"type": "next", "q": i}));
        act(&mut s, "a", json!({"type": "next", "q": i}));
    }
    assert_eq!(pickers, vec!["a", "b", "c", "a"]);
}

#[test]
fn a_category_can_be_asked_more_often_than_it_has_questions() {
    let mut s = fresh(1);
    act(&mut s, "a", json!({"type": "config", "pick": true, "count": 20}));
    for _game in 0..3 {
        act(&mut s, "a", json!({"type": "start"}));
        for _ in 0..20 {
            let cat = s.choices[0];
            // Always the same category when offered.
            let cat = if s.choices.contains(&Cat::Music) { Cat::Music } else { cat };
            act(&mut s, "a", json!({"type": "pick", "cat": cat}));
            assert_eq!(s.phase, Phase::Question);
            act(&mut s, "a", json!({"type": "answer", "choice": 0}));
            act(&mut s, "a", json!({"type": "next"}));
            act(&mut s, "a", json!({"type": "next"}));
        }
        assert_eq!(s.phase, Phase::Over);
        act(&mut s, "a", json!({"type": "rematch"}));
    }
}

// ----------------------------------------------------------------- views

/// The views of a state before the reveal must not depend on which answer
/// is right.
#[test]
fn views_never_hold_the_answer_before_the_reveal() {
    for seed in 0..30 {
        let mut s = Trivia::setup(&players(4), seed);
        act(&mut s, "a", json!({"type": "start"}));
        let (c, w) = (correct(&s), wrong(&s));
        act(&mut s, "b", json!({"type": "answer", "choice": c}));
        act(&mut s, "c", json!({"type": "answer", "choice": w}));
        let mut other = s.clone();
        other.cur.as_mut().unwrap().correct = wrong(&s);
        for pid in ["a", "b", "c", "d", "zz"] {
            let v1 = serde_json::to_value(Trivia::private_view(&s, pid)).unwrap();
            let v2 = serde_json::to_value(Trivia::private_view(&other, pid)).unwrap();
            assert_eq!(v1, v2, "private view of {pid} leaks the answer");
            assert!(!v1.to_string().contains("\"correct\""));
        }
        let p1 = serde_json::to_value(Trivia::public_view(&s)).unwrap();
        let p2 = serde_json::to_value(Trivia::public_view(&other)).unwrap();
        assert_eq!(p1, p2, "TV leaks the answer");
        assert!(p1["reveal"].is_null());
        // Who has answered shows, but not what they picked.
        assert_eq!(p1["answered"], json!(["b", "c"]));
        assert!(!p1.to_string().contains("\"picks\""));
        assert!(p1.get("cur").is_none() && p1.get("rng").is_none() && p1.get("answers").is_none());
        // The phone knows its own pick only.
        let b = serde_json::to_value(Trivia::private_view(&s, "b")).unwrap();
        assert_eq!(b["my_choice"], correct(&s));
        let d = serde_json::to_value(Trivia::private_view(&s, "d")).unwrap();
        assert!(d["my_choice"].is_null());
        assert_eq!(d["can_answer"], true);
    }
}

#[test]
fn pick_phase_shows_no_question() {
    let mut s = fresh(2);
    act(&mut s, "a", json!({"type": "config", "pick": true}));
    act(&mut s, "a", json!({"type": "start"}));
    let v = serde_json::to_value(Trivia::public_view(&s)).unwrap();
    assert!(v["question"].is_null());
    assert_eq!(v["choices"].as_array().unwrap().len(), 3);
    assert_eq!(v["picker"], "a");
}

#[test]
fn spectators_and_host_flags() {
    let s = asking(3);
    let spect = serde_json::to_value(Trivia::private_view(&s, "zz")).unwrap();
    assert_eq!(spect["spectator"], true);
    assert!(spect.get("me").is_none());
    assert!(spect["question"]["text"].is_string());
    let a = serde_json::to_value(Trivia::private_view(&s, "a")).unwrap();
    assert_eq!(a["is_host"], true);
    assert_eq!(a["can_reveal"], true);
    assert!(a.get("spectator").is_none());
    let b = serde_json::to_value(Trivia::private_view(&s, "b")).unwrap();
    assert_eq!(b["is_host"], false);
    assert_eq!(b["can_reveal"], false);
    assert_eq!(b["host"], "a");
}

// ------------------------------------------------------------------ bots

#[test]
fn bots_play_whole_quizzes_for_every_table_size() {
    for n in 1..=8 {
        for pick in [false, true] {
            let mut s = Trivia::setup(&bots(n), n as u64 * 31 + pick as u64);
            s.pick_mode = pick;
            let pids = s.order.clone();
            let steps = bot_playout::<Trivia>(&mut s, &pids, 5000);
            assert_eq!(s.phase, Phase::Over, "{n} bots, pick {pick}");
            assert_eq!(s.qi + 1, DEFAULT_COUNT);
            // start + per question: n answers, reveal→board, board→next (+ pick)
            let per_q = n + 2 + pick as usize;
            assert_eq!(steps, 1 + DEFAULT_COUNT * per_q - 1, "{n} bots, pick {pick}");
            let total: u32 = s.scores.values().map(|x| x.right).sum();
            assert!(total > 0);
            assert!(!s.winners().is_empty());
        }
    }
}

#[test]
fn bots_answer_one_at_a_time_and_humans_are_not_waited_for() {
    let mut ps = players(4);
    ps[1].bot = true;
    ps[2].bot = true;
    ps[3].bot = true;
    let mut s = Trivia::setup(&ps, 5);
    act(&mut s, "a", json!({"type": "start"}));
    let ready: Vec<&str> = ["b", "c", "d"]
        .into_iter()
        .filter(|p| json_bot_step::<Trivia>(&serde_json::to_string(&s).unwrap(), p).unwrap().is_some())
        .collect();
    assert_eq!(ready.len(), 1, "exactly one bot answers next");
    assert_eq!(ready[0], s.bot_queue[0]);
    let pids: Vec<String> = s.order.clone();
    bot_playout::<Trivia>(&mut s, &pids, 50);
    assert_eq!(s.phase, Phase::Question, "the human still has to answer");
    assert_eq!(s.answers.len(), 3);
    let order: Vec<&str> = s.answers.iter().map(|a| a.pid.as_str()).collect();
    assert_eq!(order, s.bot_queue.iter().map(String::as_str).collect::<Vec<_>>());
    // A bot that took over a human's seat (not in the queue) answers at once.
    assert!(Trivia::bot(&mut s, "a").is_some());
}

#[test]
fn bot_accuracy_models_knowledge() {
    for pid in ["b1", "b2", "b3", "robo"] {
        for cat in CATS {
            let k = bot_skill(pid, cat);
            assert!((0.35..=0.9).contains(&k));
        }
    }
    let mut right = 0;
    let mut total = 0;
    for seed in 0..40 {
        let mut s = Trivia::setup(&bots(3), seed);
        let pids = s.order.clone();
        bot_playout::<Trivia>(&mut s, &pids, 5000);
        right += s.scores.values().map(|x| x.right).sum::<u32>();
        total += 3 * DEFAULT_COUNT as u32;
    }
    let rate = right as f64 / total as f64;
    assert!((0.5..0.8).contains(&rate), "bots got {rate:.2} right");
}

#[test]
fn bots_are_idle_when_nothing_is_theirs_to_do() {
    let mut s = Trivia::setup(&bots(2), 1);
    assert!(Trivia::bot(&mut s, "b").is_none(), "only the host starts");
    assert!(Trivia::bot(&mut s, "zz").is_none());
    act(&mut s, "a", json!({"type": "start"}));
    act(&mut s, "a", json!({"type": "reveal"}));
    assert!(Trivia::bot(&mut s, "b").is_none(), "only the host moves on");
    assert!(matches!(Trivia::bot(&mut s, "a"), Some(Action::Next { .. })));
    s.phase = Phase::Over;
    assert!(Trivia::bot(&mut s, "a").is_none());
}

// ------------------------------------------------------------------ json

#[test]
fn json_bridge_round_trip() {
    let st = json_setup::<Trivia>(r#"[{"pid":"a","name":"A","color":"blue"},{"pid":"b","bot":true}]"#, 9).unwrap();
    let st = json_action::<Trivia>(&st, "a", r#"{"type":"config","count":5}"#).unwrap();
    let st = json_action::<Trivia>(&st, "a", r#"{"type":"start"}"#).unwrap();
    assert!(json_action::<Trivia>(&st, "a", r#"{"type":"nonsense"}"#).is_err());
    let st = json_action::<Trivia>(&st, "a", r#"{"type":"answer","choice":2,"q":0}"#).unwrap();
    let parsed: State = serde_json::from_str(&st).unwrap();
    assert_eq!(serde_json::to_string(&parsed).unwrap(), st, "state round-trips");
    assert_eq!(parsed.bots, vec!["b".to_string()]);
    let pv: Value = serde_json::from_str(&json_public_view::<Trivia>(&st).unwrap()).unwrap();
    assert_eq!(pv["count"], 5);
    assert_eq!(pv["phase"], "question");
    assert_eq!(pv["answered"], json!(["a"]));
    let me: Value = serde_json::from_str(&json_private_view::<Trivia>(&st, "a").unwrap()).unwrap();
    assert_eq!(me["my_choice"], 2);
    assert_eq!(me["can_answer"], false);
    let next = json_bot_step::<Trivia>(&st, "b").unwrap().expect("bot answers");
    let pv: Value = serde_json::from_str(&json_public_view::<Trivia>(&next).unwrap()).unwrap();
    assert_eq!(pv["phase"], "reveal");
    assert!(pv["reveal"]["correct"].is_u64());
}
