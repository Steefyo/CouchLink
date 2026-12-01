use super::*;
use couchlink_core::{bot_playout, json_action, json_bot_step, json_private_view, json_public_view, json_setup, players};
use serde_json::{json, Value};
use std::collections::BTreeSet;

fn act(s: &mut State, pid: &str, a: Value) {
    Millionaire::action(s, pid, serde_json::from_value(a).unwrap());
}

fn fresh(n: usize) -> State {
    Millionaire::setup(&players(n), 42)
}

/// A game on the first question of the first climb (seat "a").
fn climbing(n: usize) -> State {
    let mut s = fresh(n);
    act(&mut s, "a", json!({"type": "start"}));
    assert_eq!(s.phase, Phase::Seat);
    act(&mut s, "a", json!({"type": "begin"}));
    assert_eq!(s.phase, Phase::Question);
    s
}

fn correct(s: &State) -> u8 {
    s.cur.as_ref().unwrap().correct
}

fn wrong(s: &State) -> u8 {
    (0..4).find(|&i| i != correct(s) && !s.removed.contains(&i)).unwrap()
}

fn climber(s: &State) -> String {
    s.climber().unwrap().to_string()
}

/// The climber locks in `choice` and it is revealed.
fn answer(s: &mut State, choice: u8) {
    let c = climber(s);
    act(s, &c, json!({"type": "final", "choice": choice}));
    assert_eq!(s.phase, Phase::Locked);
    act(s, &c, json!({"type": "reveal"}));
    assert_eq!(s.phase, Phase::Reveal);
}

fn answer_right_and_next(s: &mut State) {
    let c = correct(s);
    answer(s, c);
    let p = climber(s);
    act(s, &p, json!({"type": "next"}));
}

fn bots(n: usize) -> Vec<Player> {
    let mut ps = players(n);
    for p in &mut ps {
        p.bot = true;
    }
    ps
}

fn changed(before: &State, after: &State) -> bool {
    serde_json::to_string(before).unwrap() != serde_json::to_string(after).unwrap()
}

// ------------------------------------------------------------------ bank

#[test]
fn bank_is_big_and_sane() {
    assert!(bank().len() >= 300, "only {} questions", bank().len());
    let mut texts = BTreeSet::new();
    for (i, q) in bank().iter().enumerate() {
        assert!((1..=15).contains(&q.lv), "#{i} bad level");
        assert!(q.q.ends_with('?'), "#{i} {:?} is not a question", q.q);
        assert!(texts.insert(q.q.to_lowercase()), "duplicate question {:?}", q.q);
        let answers: BTreeSet<String> = q.a.iter().map(|a| a.trim().to_lowercase()).collect();
        assert_eq!(answers.len(), 4, "#{i} {:?} needs 4 distinct answers", q.q);
        assert!(q.a.iter().all(|a| !a.trim().is_empty() && a.chars().count() <= 32), "#{i} {:?} answer too long or empty", q.q);
        assert!(q.q.chars().count() <= 110, "#{i} {:?} is too long for the main screen", q.q);
    }
    for lv in 1..=15 {
        let n = bank().iter().filter(|q| q.lv as usize == lv).count();
        assert!(n >= 20, "level {lv} has only {n} questions");
    }
}

#[test]
fn ladder_and_havens() {
    assert_eq!(money(0), 0);
    assert_eq!(money(5), 1_000);
    assert_eq!(money(10), 32_000);
    assert_eq!(money(15), 1_000_000);
    assert_eq!(safe_level(4), 0);
    assert_eq!(safe_level(5), 5);
    assert_eq!(safe_level(9), 5);
    assert_eq!(safe_level(14), 10);
    assert!(LADDER.windows(2).all(|w| w[0] < w[1]));
}

#[test]
fn questions_climb_in_difficulty_and_answers_are_shuffled() {
    let mut seen = [false; 4];
    for seed in 0..40 {
        let mut s = Millionaire::setup(&players(2), seed);
        act(&mut s, "a", json!({"type": "start"}));
        act(&mut s, "a", json!({"type": "begin"}));
        for lv in 1..=3 {
            let cur = s.cur.clone().unwrap();
            assert_eq!(bank()[cur.id].lv as usize, lv);
            assert_eq!(cur.answers[cur.correct as usize], bank()[cur.id].a[0]);
            seen[cur.correct as usize] = true;
            answer_right_and_next(&mut s);
        }
    }
    assert!(seen.iter().all(|&x| x));
}

// ----------------------------------------------------------------- setup

#[test]
fn setup_and_host_config() {
    let mut s = fresh(3);
    assert_eq!(s.phase, Phase::Setup);
    assert_eq!(s.order, vec!["a", "b", "c"]);
    assert_eq!(s.rounds, 1);
    act(&mut s, "b", json!({"type": "config", "rounds": 2}));
    assert_eq!(s.rounds, 1, "only the host configures");
    act(&mut s, "a", json!({"type": "config", "rounds": 7}));
    assert_eq!(s.rounds, 1, "bad value ignored");
    act(&mut s, "a", json!({"type": "config", "rounds": 2}));
    assert_eq!(s.rounds, 2);
    act(&mut s, "b", json!({"type": "start"}));
    assert_eq!(s.phase, Phase::Setup);
    act(&mut s, "zz", json!({"type": "start"}));
    assert_eq!(s.phase, Phase::Setup, "strangers can't start");
    act(&mut s, "a", json!({"type": "start"}));
    assert_eq!(s.phase, Phase::Seat);
    assert_eq!(s.climber(), Some("a"));
}

#[test]
fn only_the_climber_or_host_begins() {
    let mut s = fresh(3);
    act(&mut s, "a", json!({"type": "start"}));
    act(&mut s, "b", json!({"type": "begin"}));
    assert_eq!(s.phase, Phase::Seat);
    act(&mut s, "a", json!({"type": "begin"}));
    assert_eq!(s.phase, Phase::Question);
}

// --------------------------------------------------------------- climbing

#[test]
fn right_answers_climb_the_ladder() {
    let mut s = climbing(2);
    for i in 1..=4 {
        answer_right_and_next(&mut s);
        assert_eq!(s.level, i);
        assert_eq!(s.phase, Phase::Question);
    }
    assert_eq!(money(s.level), 500);
}

#[test]
fn wrong_before_the_first_haven_pays_nothing() {
    let mut s = climbing(2);
    answer_right_and_next(&mut s);
    answer_right_and_next(&mut s);
    let w = wrong(&s);
    answer(&mut s, w);
    assert_eq!(s.outcome, Some(Outcome::Wrong));
    assert_eq!(s.banked["a"], 0);
    assert_eq!(s.climbs.last().unwrap().won, 0);
    act(&mut s, "a", json!({"type": "next"}));
    assert_eq!(s.phase, Phase::Seat);
    assert_eq!(s.climber(), Some("b"), "next seat climbs");
}

#[test]
fn wrong_falls_back_to_the_safe_haven() {
    let mut s = climbing(2);
    for _ in 0..7 {
        answer_right_and_next(&mut s);
    }
    let w = wrong(&s);
    answer(&mut s, w);
    assert_eq!(s.banked["a"], 1_000);

    let mut s = climbing(2);
    for _ in 0..12 {
        answer_right_and_next(&mut s);
    }
    let w = wrong(&s);
    answer(&mut s, w);
    assert_eq!(s.banked["a"], 32_000);
}

#[test]
fn walking_away_keeps_the_winnings() {
    let mut s = climbing(2);
    for _ in 0..8 {
        answer_right_and_next(&mut s);
    }
    act(&mut s, "b", json!({"type": "walk"}));
    assert_eq!(s.phase, Phase::Question, "only the climber walks");
    act(&mut s, "a", json!({"type": "walk"}));
    assert_eq!(s.phase, Phase::Reveal);
    assert_eq!(s.outcome, Some(Outcome::Walked));
    assert_eq!(s.banked["a"], 8_000);
}

#[test]
fn fifteen_right_answers_win_the_million() {
    let mut s = climbing(1);
    for _ in 0..14 {
        answer_right_and_next(&mut s);
    }
    let c = correct(&s);
    answer(&mut s, c);
    assert_eq!(s.outcome, Some(Outcome::Million));
    assert_eq!(s.banked["a"], 1_000_000);
    act(&mut s, "a", json!({"type": "next"}));
    assert_eq!(s.phase, Phase::Over, "one player, one round");
    assert_eq!(s.winners(), vec!["a"]);
}

#[test]
fn out_of_turn_and_stale_actions_change_nothing() {
    let mut s = climbing(3);
    let before = s.clone();
    act(&mut s, "b", json!({"type": "final", "choice": 0}));
    act(&mut s, "a", json!({"type": "final", "choice": 9}));
    act(&mut s, "a", json!({"type": "final", "choice": 0, "q": 99}));
    act(&mut s, "a", json!({"type": "reveal"}));
    act(&mut s, "a", json!({"type": "next"}));
    act(&mut s, "a", json!({"type": "play", "choice": 1}));
    act(&mut s, "b", json!({"type": "ponder"}));
    act(&mut s, "a", json!({"type": "close"}));
    act(&mut s, "a", json!({"type": "hangup"}));
    act(&mut s, "a", json!({"type": "rematch"}));
    assert!(!changed(&before, &s));
    // Locked: no more lifelines, plays or a second lock-in.
    act(&mut s, "a", json!({"type": "final", "choice": 1}));
    let before = s.clone();
    act(&mut s, "a", json!({"type": "final", "choice": 2}));
    act(&mut s, "a", json!({"type": "fifty"}));
    act(&mut s, "a", json!({"type": "walk"}));
    act(&mut s, "b", json!({"type": "play", "choice": 1}));
    act(&mut s, "b", json!({"type": "reveal"}));
    assert!(!changed(&before, &s));
    act(&mut s, "c", json!({"type": "reveal"}));
    assert!(!changed(&before, &s), "only the climber or host reveals");
}

#[test]
fn the_host_can_push_a_stalled_climber() {
    let mut s = fresh(3);
    act(&mut s, "a", json!({"type": "start"}));
    act(&mut s, "a", json!({"type": "begin"}));
    let w = wrong(&s);
    answer(&mut s, w);
    act(&mut s, "a", json!({"type": "next"}));
    assert_eq!(s.climber(), Some("b"));
    act(&mut s, "a", json!({"type": "begin"}));
    assert_eq!(s.phase, Phase::Question);
    act(&mut s, "b", json!({"type": "final", "choice": 0}));
    act(&mut s, "a", json!({"type": "reveal"}));
    assert_eq!(s.phase, Phase::Reveal);
    act(&mut s, "a", json!({"type": "next"}));
    assert_ne!(s.phase, Phase::Reveal);
}

// -------------------------------------------------------------- lifelines

#[test]
fn fifty_fifty_removes_two_wrong_answers_once() {
    for seed in 0..20 {
        let mut s = Millionaire::setup(&players(3), seed);
        act(&mut s, "a", json!({"type": "start"}));
        act(&mut s, "a", json!({"type": "begin"}));
        let c = correct(&s);
        let w = wrong(&s);
        act(&mut s, "b", json!({"type": "play", "choice": w}));
        act(&mut s, "c", json!({"type": "fifty"}));
        assert!(s.removed.is_empty(), "only the climber");
        act(&mut s, "a", json!({"type": "fifty"}));
        assert_eq!(s.removed.len(), 2);
        assert!(!s.removed.contains(&c));
        assert!(s.used_fifty);
        if s.removed.contains(&w) {
            assert!(!s.plays.contains_key("b"), "a play on a removed answer is cleared");
        }
        let r = s.removed[0];
        let before = s.clone();
        act(&mut s, "a", json!({"type": "fifty"}));
        act(&mut s, "a", json!({"type": "final", "choice": r}));
        act(&mut s, "c", json!({"type": "play", "choice": r}));
        assert!(!changed(&before, &s), "once per climb; removed answers can't be picked");
    }
}

#[test]
fn lifelines_come_back_for_the_next_climb() {
    let mut s = climbing(2);
    act(&mut s, "a", json!({"type": "fifty"}));
    let w = wrong(&s);
    answer(&mut s, w);
    act(&mut s, "a", json!({"type": "next"}));
    act(&mut s, "b", json!({"type": "begin"}));
    assert!(!s.used_fifty && !s.used_audience && !s.used_phone);
    assert!(s.removed.is_empty());
}

#[test]
fn ask_the_audience_charts_the_room() {
    let mut s = climbing(4);
    act(&mut s, "b", json!({"type": "play", "choice": 1}));
    act(&mut s, "a", json!({"type": "audience"}));
    assert_eq!(s.phase, Phase::Audience);
    assert!(s.votes.is_none());
    act(&mut s, "c", json!({"type": "play", "choice": 1}));
    assert_eq!(s.phase, Phase::Audience);
    act(&mut s, "d", json!({"type": "play", "choice": 3}));
    assert_eq!(s.phase, Phase::Question, "closes when everyone voted");
    assert_eq!(s.votes, Some([0, 2, 0, 1]));
    assert!(!s.studio);
    let before = s.clone();
    act(&mut s, "a", json!({"type": "audience"}));
    assert!(!changed(&before, &s), "once per climb");
}

#[test]
fn the_climber_can_close_the_vote_early() {
    let mut s = climbing(3);
    act(&mut s, "a", json!({"type": "audience"}));
    act(&mut s, "b", json!({"type": "play", "choice": 2}));
    act(&mut s, "c", json!({"type": "close"}));
    assert_eq!(s.phase, Phase::Audience);
    act(&mut s, "a", json!({"type": "close"}));
    assert_eq!(s.phase, Phase::Question);
    assert_eq!(s.votes, Some([0, 0, 1, 0]));
    // Late plays still count for points but not in the chart.
    act(&mut s, "c", json!({"type": "play", "choice": 0}));
    assert_eq!(s.votes, Some([0, 0, 1, 0]));
    assert!(s.plays.contains_key("c"));
}

#[test]
fn alone_the_studio_audience_votes() {
    for seed in 0..20 {
        let mut s = Millionaire::setup(&players(1), seed);
        act(&mut s, "a", json!({"type": "start"}));
        act(&mut s, "a", json!({"type": "begin"}));
        if seed % 2 == 0 {
            act(&mut s, "a", json!({"type": "fifty"}));
        }
        act(&mut s, "a", json!({"type": "audience"}));
        assert_eq!(s.phase, Phase::Question);
        let v = s.votes.unwrap();
        assert!(s.studio);
        assert_eq!(v.iter().sum::<u32>(), STUDIO);
        for r in &s.removed {
            assert_eq!(v[*r as usize], 0);
        }
        assert!(v[correct(&s) as usize] >= 30, "easy questions: the crowd knows");
        // Nobody to phone.
        let before = s.clone();
        act(&mut s, "a", json!({"type": "phone", "friend": "a"}));
        assert!(!changed(&before, &s));
    }
}

#[test]
fn phone_a_friend() {
    let mut s = climbing(3);
    let before = s.clone();
    act(&mut s, "a", json!({"type": "phone", "friend": "a"}));
    act(&mut s, "a", json!({"type": "phone", "friend": "zz"}));
    act(&mut s, "b", json!({"type": "phone", "friend": "c"}));
    assert!(!changed(&before, &s));
    act(&mut s, "a", json!({"type": "phone", "friend": "c"}));
    assert_eq!(s.phase, Phase::Phone);
    act(&mut s, "b", json!({"type": "advise", "choice": 1}));
    assert_eq!(s.phase, Phase::Phone, "only the friend answers");
    act(&mut s, "c", json!({"type": "advise", "choice": 2}));
    assert_eq!(s.phase, Phase::Question);
    let call = s.call.clone().unwrap();
    assert_eq!((call.friend.as_str(), call.said, call.done), ("c", Some(2), true));
    let before = s.clone();
    act(&mut s, "a", json!({"type": "phone", "friend": "b"}));
    assert!(!changed(&before, &s), "once per climb");
}

#[test]
fn hanging_up_and_no_idea() {
    let mut s = climbing(3);
    act(&mut s, "a", json!({"type": "phone", "friend": "b"}));
    act(&mut s, "a", json!({"type": "hangup"}));
    assert_eq!(s.phase, Phase::Question);
    assert_eq!(s.call.as_ref().unwrap().said, None);
    let mut s = climbing(3);
    act(&mut s, "a", json!({"type": "phone", "friend": "b"}));
    act(&mut s, "b", json!({"type": "advise"}));
    assert_eq!(s.phase, Phase::Question);
    assert!(s.call.as_ref().unwrap().done);
}

// ------------------------------------------------------------- play along

#[test]
fn play_along_scores_by_question_number() {
    let mut s = climbing(3);
    answer_right_and_next(&mut s); // to question 2
    let c = correct(&s);
    let w = wrong(&s);
    act(&mut s, "a", json!({"type": "play", "choice": c}));
    assert!(!s.plays.contains_key("a"), "the climber doesn't play along");
    act(&mut s, "b", json!({"type": "play", "choice": c}));
    act(&mut s, "b", json!({"type": "play", "choice": w}));
    assert_eq!(s.plays["b"], c, "first answer counts");
    act(&mut s, "c", json!({"type": "play", "choice": w}));
    answer(&mut s, c);
    assert_eq!(s.points["b"], 2 * PLAY_POINTS);
    assert_eq!(s.points["c"], 0);
    assert_eq!(s.gains.get("b"), Some(&(2 * PLAY_POINTS)));
}

#[test]
fn walking_away_still_scores_the_play_along() {
    let mut s = climbing(2);
    let c = correct(&s);
    act(&mut s, "b", json!({"type": "play", "choice": c}));
    act(&mut s, "a", json!({"type": "walk"}));
    assert_eq!(s.points["b"], PLAY_POINTS);
}

// ----------------------------------------------------------- rounds, end

#[test]
fn every_player_climbs_each_round_then_the_end_and_rematch() {
    let mut s = fresh(3);
    act(&mut s, "a", json!({"type": "config", "rounds": 2}));
    act(&mut s, "a", json!({"type": "start"}));
    let mut seen = vec![];
    while s.phase != Phase::Over {
        assert_eq!(s.phase, Phase::Seat);
        let c = climber(&s);
        seen.push((s.round, c.clone()));
        act(&mut s, &c, json!({"type": "begin"}));
        if c == "b" {
            answer_right_and_next(&mut s);
            act(&mut s, "b", json!({"type": "walk"}));
        } else {
            let w = wrong(&s);
            answer(&mut s, w);
        }
        act(&mut s, &c, json!({"type": "next"}));
    }
    let want: Vec<(u32, String)> = [0, 1].iter().flat_map(|&r| ["a", "b", "c"].map(|p| (r, p.to_string()))).collect();
    assert_eq!(seen, want);
    assert_eq!(s.climbs.len(), 6);
    assert_eq!(s.banked["b"], 200);
    assert_eq!(s.winners(), vec!["b"]);
    assert_eq!(s.rank("b"), 1);
    act(&mut s, "c", json!({"type": "rematch"}));
    assert_eq!(s.phase, Phase::Setup);
    act(&mut s, "a", json!({"type": "start"}));
    assert_eq!(s.banked["b"], 0, "a new game starts from zero");
    assert!(s.climbs.is_empty());
}

#[test]
fn ties_on_money_are_broken_by_play_along_points() {
    let mut s = fresh(2);
    act(&mut s, "a", json!({"type": "start"}));
    act(&mut s, "a", json!({"type": "begin"}));
    let c = correct(&s);
    act(&mut s, "b", json!({"type": "play", "choice": c}));
    let w = wrong(&s);
    answer(&mut s, w);
    act(&mut s, "a", json!({"type": "next"}));
    act(&mut s, "b", json!({"type": "begin"}));
    let w = wrong(&s);
    answer(&mut s, w);
    act(&mut s, "b", json!({"type": "next"}));
    assert_eq!(s.phase, Phase::Over);
    assert_eq!(s.winners(), vec!["b"]);
}

#[test]
fn questions_are_not_repeated_within_a_room() {
    let mut s = fresh(8);
    act(&mut s, "a", json!({"type": "config", "rounds": 2}));
    act(&mut s, "a", json!({"type": "start"}));
    let mut asked = BTreeSet::new();
    while s.phase != Phase::Over {
        let c = climber(&s);
        act(&mut s, &c, json!({"type": "begin"}));
        for _ in 0..2 {
            assert!(asked.insert(s.cur.as_ref().unwrap().id), "repeat");
            answer_right_and_next(&mut s);
        }
        act(&mut s, &c, json!({"type": "walk"}));
        act(&mut s, &c, json!({"type": "next"}));
    }
}

// ----------------------------------------------------------- hidden info

fn assert_no_answer(json: &str, what: &str) {
    let v: Value = serde_json::from_str(json).unwrap();
    assert!(v.get("reveal").map_or(true, Value::is_null), "{what}: reveal before the reveal");
    assert!(!json.contains("\"correct\""), "{what} holds the right answer: {json}");
    assert!(!json.contains("\"picks\""), "{what} holds the play-along picks");
}

#[test]
fn views_never_hold_the_answer_before_the_reveal() {
    let mut s = climbing(4);
    let check = |s: &State, at: &str| {
        let js = serde_json::to_string(s).unwrap();
        assert_no_answer(&json_public_view::<Millionaire>(&js).unwrap(), &format!("public view ({at})"));
        for p in ["a", "b", "c", "d", "zz"] {
            let pv = json_private_view::<Millionaire>(&js, p).unwrap();
            assert_no_answer(&pv, &format!("{p}'s view ({at})"));
            let v: Value = serde_json::from_str(&pv).unwrap();
            // A phone only ever sees its own play-along answer.
            assert_eq!(v.get("my_play").cloned().unwrap_or(Value::Null), s.plays.get(p).map_or(Value::Null, |c| json!(c)));
        }
    };
    act(&mut s, "b", json!({"type": "play", "choice": 2}));
    check(&s, "question");
    act(&mut s, "a", json!({"type": "fifty"}));
    check(&s, "after 50:50");
    act(&mut s, "a", json!({"type": "audience"}));
    check(&s, "audience");
    act(&mut s, "a", json!({"type": "close"}));
    act(&mut s, "a", json!({"type": "phone", "friend": "c"}));
    check(&s, "phone");
    act(&mut s, "a", json!({"type": "hangup"}));
    let open = (0..4u8).find(|i| !s.removed.contains(i)).unwrap();
    act(&mut s, "a", json!({"type": "final", "choice": open}));
    check(&s, "locked");
    act(&mut s, "a", json!({"type": "reveal"}));
    let js = serde_json::to_string(&s).unwrap();
    let pubv: Value = serde_json::from_str(&json_public_view::<Millionaire>(&js).unwrap()).unwrap();
    assert_eq!(pubv["reveal"]["correct"], json!(correct(&s)));
    assert_eq!(pubv["answered"].as_array().unwrap().len(), s.plays.len());
}

#[test]
fn the_public_view_shows_who_played_along_but_not_what() {
    let mut s = climbing(3);
    act(&mut s, "b", json!({"type": "play", "choice": 1}));
    let v = serde_json::to_value(Millionaire::public_view(&s)).unwrap();
    assert_eq!(v["answered"], json!(["b"]));
    let b = serde_json::to_value(Millionaire::private_view(&s, "b")).unwrap();
    assert_eq!(b["my_play"], json!(1));
    let c = serde_json::to_value(Millionaire::private_view(&s, "c")).unwrap();
    assert_eq!(c["my_play"], Value::Null);
    let z = serde_json::to_value(Millionaire::private_view(&s, "zz")).unwrap();
    assert_eq!(z["spectator"], json!(true));
}

#[test]
fn private_flags() {
    let mut s = climbing(3);
    let a = Millionaire::private_view(&s, "a").mine.unwrap();
    assert!(a.is_climber && a.can_final && a.can_walk && a.can_fifty && a.can_audience && a.can_phone && !a.can_play);
    assert_eq!(a.friends, vec!["b", "c"]);
    let b = Millionaire::private_view(&s, "b").mine.unwrap();
    assert!(!b.is_climber && b.can_play && !b.can_final && b.friends.is_empty());
    act(&mut s, "a", json!({"type": "phone", "friend": "b"}));
    assert!(Millionaire::private_view(&s, "b").mine.unwrap().is_friend);
    assert!(!Millionaire::private_view(&s, "c").mine.unwrap().is_friend);
    assert!(Millionaire::private_view(&s, "a").mine.unwrap().can_hangup);
}

// ------------------------------------------------------------------- bots

#[test]
fn bots_play_whole_games_for_every_table_size() {
    for n in 1..=8 {
        for seed in 0..4u64 {
            for rounds in [1u32, 2] {
                let mut s = Millionaire::setup(&bots(n), seed * 31 + n as u64);
                s.rounds = rounds;
                let pids = s.order.clone();
                let steps = bot_playout::<Millionaire>(&mut s, &pids, 50_000);
                assert_eq!(s.phase, Phase::Over, "{n} bots, seed {seed}, {rounds} rounds stuck in {:?} after {steps}", s.phase);
                assert_eq!(s.climbs.len(), n * rounds as usize);
                assert!(!s.winners().is_empty());
            }
        }
    }
}

#[test]
fn bots_never_send_a_no_op() {
    for n in [1usize, 2, 5, 8] {
        let mut s = Millionaire::setup(&bots(n), 7 + n as u64);
        let pids = s.order.clone();
        let mut steps = 0;
        'game: loop {
            let mut acted = false;
            for p in &pids {
                let mut probe = s.clone();
                if let Some(a) = Millionaire::bot(&mut probe, p) {
                    let before = s.clone();
                    Millionaire::action(&mut s, p, a.clone());
                    assert!(changed(&before, &s), "{p} sent a no-op {a:?} in {:?}", before.phase);
                    acted = true;
                    steps += 1;
                    if steps > 50_000 {
                        break 'game;
                    }
                }
            }
            if !acted {
                break;
            }
        }
        assert_eq!(s.phase, Phase::Over);
    }
}

#[test]
fn bot_knowledge_falls_with_difficulty() {
    assert!(knows_chance("x", 1) > 0.88);
    assert!(knows_chance("x", 15) < 0.42);
    for lv in 1..15 {
        assert!(knows_chance("x", lv) > knows_chance("x", lv + 1));
    }
}

#[test]
fn bot_climbs_look_sensible() {
    let mut hist = [0u32; 16];
    let (mut climbs, mut walked, mut wrong, mut lifelines, mut reached_haven) = (0, 0, 0, 0, 0);
    for seed in 0..60u64 {
        let mut s = Millionaire::setup(&bots(3), seed);
        let pids = s.order.clone();
        let mut used = 0;
        let mut steps = 0;
        while s.phase != Phase::Over && steps < 20_000 {
            for p in &pids {
                if let Ok(Some(next)) = json_bot_step::<Millionaire>(&serde_json::to_string(&s).unwrap(), p) {
                    let n: State = serde_json::from_str(&next).unwrap();
                    if (n.used_fifty && !s.used_fifty) || (n.used_audience && !s.used_audience) || (n.used_phone && !s.used_phone) {
                        used += 1;
                    }
                    s = n;
                    steps += 1;
                }
            }
        }
        lifelines += used;
        for c in &s.climbs {
            climbs += 1;
            walked += (c.outcome == Outcome::Walked) as u32;
            wrong += (c.outcome == Outcome::Wrong) as u32;
            reached_haven += (c.level >= 5) as u32;
            hist[c.level] += 1;
        }
    }
    eprintln!("{climbs} climbs: {walked} walked, {wrong} wrong, {reached_haven} past 1,000, {lifelines} lifelines");
    eprintln!("levels reached: {hist:?}");
    assert!(climbs == 180);
    assert!(reached_haven > climbs * 2 / 3, "bots get past the easy questions ({reached_haven}/{climbs})");
    assert!(walked > 0, "bots sometimes walk away");
    assert!(wrong > 0, "bots sometimes get it wrong");
    assert!(lifelines > climbs, "bots use their lifelines ({lifelines} over {climbs} climbs)");
}

#[test]
fn a_bot_climber_waits_for_people_playing_along() {
    let mut ps = players(2);
    ps[0].bot = true;
    let mut s = Millionaire::setup(&ps, 3);
    act(&mut s, "a", json!({"type": "start"}));
    act(&mut s, "a", json!({"type": "begin"}));
    let pids = vec!["a".to_string()];
    bot_playout::<Millionaire>(&mut s, &pids, 5);
    assert_eq!(s.phase, Phase::Question, "still waiting for b");
    assert_eq!(s.ponder, 5);
    act(&mut s, "b", json!({"type": "play", "choice": 0}));
    let a = Millionaire::bot(&mut s.clone(), "a").unwrap();
    assert!(!matches!(a, Action::Ponder));
}

#[test]
fn bots_answer_the_call_and_the_vote() {
    let mut s = Millionaire::setup(&bots(3), 5);
    act(&mut s, "a", json!({"type": "start"}));
    act(&mut s, "a", json!({"type": "begin"}));
    act(&mut s, "a", json!({"type": "phone", "friend": "b"}));
    let a = Millionaire::bot(&mut s.clone(), "b").unwrap();
    assert!(matches!(a, Action::Advise { .. }));
    Millionaire::action(&mut s, "b", a);
    assert_eq!(s.phase, Phase::Question);
    act(&mut s, "a", json!({"type": "audience"}));
    for p in ["b", "c"] {
        if let Some(a) = Millionaire::bot(&mut s.clone(), p) {
            Millionaire::action(&mut s, p, a);
        }
    }
    assert!(s.votes.is_some());
    assert!(Millionaire::bot(&mut s.clone(), "b").is_none(), "b has voted and has nothing to do");
}

#[test]
fn bots_are_idle_at_game_over_and_off_turn() {
    let mut s = Millionaire::setup(&bots(2), 1);
    assert!(Millionaire::bot(&mut s.clone(), "b").is_none(), "only the host starts");
    act(&mut s, "a", json!({"type": "start"}));
    assert!(Millionaire::bot(&mut s.clone(), "b").is_none(), "not b's climb");
    s.phase = Phase::Over;
    assert!(Millionaire::bot(&mut s.clone(), "a").is_none());
    assert!(Millionaire::bot(&mut s.clone(), "zz").is_none());
}

// ------------------------------------------------------------------- json

#[test]
fn json_bridge_round_trip() {
    let ps = serde_json::to_string(&players(3)).unwrap();
    let mut js = json_setup::<Millionaire>(&ps, 9).unwrap();
    js = json_action::<Millionaire>(&js, "a", r#"{"type":"start"}"#).unwrap();
    js = json_action::<Millionaire>(&js, "a", r#"{"type":"begin"}"#).unwrap();
    js = json_action::<Millionaire>(&js, "b", r#"{"type":"play","choice":1}"#).unwrap();
    let s: State = serde_json::from_str(&js).unwrap();
    assert_eq!(s.phase, Phase::Question);
    assert_eq!(serde_json::to_string(&s).unwrap(), js);
    assert!(json_action::<Millionaire>(&js, "a", r#"{"type":"nope"}"#).is_err());
    let pv: Value = serde_json::from_str(&json_public_view::<Millionaire>(&js).unwrap()).unwrap();
    assert_eq!(pv["phase"], "question");
    assert_eq!(pv["ladder"].as_array().unwrap().len(), 15);
    let mv: Value = serde_json::from_str(&json_private_view::<Millionaire>(&js, "a").unwrap()).unwrap();
    assert_eq!(mv["is_climber"], true);
    assert!(json_bot_step::<Millionaire>(&js, "c").unwrap().is_some());
}

// ------------------------------------------------------- own questions

/// `n` own questions without levels; every other one has three answers.
fn own_text(n: usize) -> String {
    (0..n)
        .map(|i| {
            if i % 2 == 0 {
                format!("Own question {i}? | Right {i} | Wrong a{i} | Wrong b{i} | Wrong c{i}")
            } else {
                format!("Own question {i}? | Right {i} | Wrong a{i} | Wrong b{i}")
            }
        })
        .collect::<Vec<_>>()
        .join("\n")
}

#[test]
fn parsing_own_questions() {
    let text = [
        "# my quiz",
        "What is our dog called? | Rex | Max | Bo | Fido",
        "",
        "Family | Where did we go in 2019? | Spain | Italy | France | Wales",
        "12 | Grandma's middle name? | Rose | Ann | May",
        "3 | Pets |  What colour is the cat? |  Grey  | Black | White | Ginger",
        "20 | Too high? | a | b | c",
        "Just a question | one answer",
        "Dupes? | Same | same | other",
        "What is our dog called? | Rex | Max | Bo | Fido",
        &format!("Long answer? | {} | b | c", "x".repeat(41)),
        "Trailing pipes? | yes | no | maybe |  |",
    ]
    .join("\n");
    let (own, skipped) = parse_questions(&text);
    let qs: Vec<&str> = own.iter().map(|o| o.q.as_str()).collect();
    assert_eq!(qs, ["What is our dog called?", "Where did we go in 2019?", "Grandma's middle name?", "What colour is the cat?", "Trailing pipes?"]);
    assert_eq!(own[1].a, ["Spain", "Italy", "France", "Wales"], "the category is dropped");
    assert_eq!(own[2].lv, 12);
    assert_eq!(own[2].a.len(), 3, "two wrong answers are fine");
    assert_eq!(own[3].lv, 3);
    assert_eq!(own[3].a[0], "Grey", "spaces are tidied");
    assert_eq!(own[4].a, ["yes", "no", "maybe"]);
    // Unlevelled ones are spread over the ladder in order.
    assert_eq!((own[0].lv, own[1].lv, own[4].lv), (1, 6, 11));
    let lines: Vec<usize> = skipped.iter().map(|s| s.line).collect();
    assert_eq!(lines, [7, 8, 9, 10, 11]);
    assert!(skipped[0].why.contains("1 to 15"));
    assert!(skipped[3].why.contains("twice"));
    assert!(skipped[4].why.contains("40"));
}

#[test]
fn own_levels_cover_the_ladder_and_sizes_are_capped() {
    let (own, _) = parse_questions(&own_text(15));
    assert_eq!(own.iter().map(|o| o.lv).collect::<Vec<_>>(), (1..=15).collect::<Vec<u8>>());
    let (own, _) = parse_questions(&own_text(600));
    assert!(own.len() <= MAX_CUSTOM);
    assert!(own.len() >= 400);
    assert!(own.iter().all(|o| (1..=15).contains(&o.lv)));
    let huge = "é".repeat(MAX_TEXT);
    let _ = parse_questions(&huge); // cut on a char boundary, no panic
}

#[test]
fn custom_modes_and_minimums() {
    let mut s = fresh(3);
    act(&mut s, "b", json!({"type": "custom", "mode": "mine", "text": own_text(14)}));
    assert_eq!(s.mode, ListMode::Builtin, "Mine only needs 15");
    act(&mut s, "b", json!({"type": "custom", "mode": "mix", "text": own_text(3)}));
    assert_eq!(s.mode, ListMode::Mix, "anyone seated may set the list");
    assert_eq!(s.list_by.as_deref(), Some("b"));
    act(&mut s, "zz", json!({"type": "custom", "mode": "mine", "text": own_text(20)}));
    assert_eq!(s.custom.len(), 3, "not strangers");
    act(&mut s, "c", json!({"type": "custom", "mode": "mine", "text": own_text(20) + "\nbad line"}));
    assert_eq!((s.mode, s.custom.len(), s.skipped), (ListMode::Mine, 20, 1));
    let pv = serde_json::to_value(Millionaire::public_view(&s)).unwrap();
    assert_eq!(pv["list"]["custom"], 20);
    assert_eq!(pv["list"]["by"], "c");
    act(&mut s, "a", json!({"type": "custom", "mode": "builtin"}));
    assert_eq!((s.mode, s.custom.len()), (ListMode::Builtin, 0));
    act(&mut s, "a", json!({"type": "custom", "mode": "mine", "text": own_text(15)}));
    act(&mut s, "a", json!({"type": "start"}));
    let before = s.clone();
    act(&mut s, "a", json!({"type": "custom", "mode": "builtin"}));
    assert!(!changed(&before, &s), "only during setup");
}

#[test]
fn mine_only_asks_only_own_questions_up_the_ladder() {
    let mut s = fresh(1);
    act(&mut s, "a", json!({"type": "custom", "mode": "mine", "text": own_text(15)}));
    act(&mut s, "a", json!({"type": "start"}));
    act(&mut s, "a", json!({"type": "begin"}));
    for lv in 1..=15u8 {
        let cur = s.cur.clone().unwrap();
        assert!(cur.own);
        assert_eq!(s.custom[cur.id].lv, lv, "asked on its own rung");
        assert_eq!(cur.answers[cur.correct as usize], s.custom[cur.id].a[0]);
        assert_eq!(cur.answers.len(), s.custom[cur.id].a.len());
        if cur.answers.len() == 3 {
            let mut t = s.clone();
            act(&mut t, "a", json!({"type": "fifty"}));
            assert_eq!(t.removed.len(), 1, "50:50 on three answers leaves two");
            assert!(!t.removed.contains(&cur.correct));
            let before = t.clone();
            act(&mut t, "a", json!({"type": "final", "choice": 3}));
            assert!(!changed(&before, &t), "no fourth answer");
        }
        answer_right_and_next(&mut s);
    }
    assert_eq!(s.banked["a"], 1_000_000);
}

#[test]
fn mine_fills_gaps_from_the_nearest_level_and_mix_mixes() {
    // Fifteen questions all on level 1: every rung still gets one.
    let text: String = (0..15).map(|i| format!("1 | Easy {i}? | yes | no | maybe\n")).collect();
    let mut s = fresh(1);
    act(&mut s, "a", json!({"type": "custom", "mode": "mine", "text": text}));
    act(&mut s, "a", json!({"type": "start"}));
    act(&mut s, "a", json!({"type": "begin"}));
    for _ in 0..15 {
        assert!(s.cur.as_ref().unwrap().own);
        answer_right_and_next(&mut s);
    }
    // Mix: some own, some built-in, over many climbs.
    let (mut own, mut builtin) = (0, 0);
    for seed in 0..10 {
        let mut s = Millionaire::setup(&players(1), seed);
        act(&mut s, "a", json!({"type": "custom", "mode": "mix", "text": own_text(30)}));
        act(&mut s, "a", json!({"type": "start"}));
        act(&mut s, "a", json!({"type": "begin"}));
        for _ in 0..15 {
            if s.cur.as_ref().unwrap().own {
                own += 1
            } else {
                builtin += 1
            }
            answer_right_and_next(&mut s);
        }
    }
    assert!(own > 30 && builtin > 30, "{own} own, {builtin} built-in");
}

#[test]
fn own_questions_never_leak_and_survive_a_rematch() {
    let mut s = fresh(3);
    act(&mut s, "b", json!({"type": "custom", "mode": "mine", "text": own_text(16)}));
    let check = |s: &State| {
        let asked: Vec<String> = s.cur.iter().map(|c| c.text.clone()).collect();
        let js = serde_json::to_string(s).unwrap();
        let mut views = vec![json_public_view::<Millionaire>(&js).unwrap()];
        for p in ["a", "b", "c", "zz"] {
            views.push(json_private_view::<Millionaire>(&js, p).unwrap());
        }
        for v in &views {
            for o in &s.custom {
                if !asked.contains(&o.q) {
                    assert!(!v.contains(&format!("\"{}\"", o.q)), "unasked own question in a view");
                }
            }
            assert!(!v.contains("\"correct\""));
        }
    };
    check(&s);
    act(&mut s, "a", json!({"type": "start"}));
    check(&s);
    act(&mut s, "a", json!({"type": "begin"}));
    check(&s);
    let w = wrong(&s);
    answer(&mut s, w);
    act(&mut s, "a", json!({"type": "next"}));
    s.phase = Phase::Over;
    act(&mut s, "a", json!({"type": "rematch"}));
    assert_eq!((s.mode, s.custom.len()), (ListMode::Mine, 16), "rematch keeps the room's questions");
}

#[test]
fn bots_finish_games_with_own_questions() {
    for (mode, n) in [("mine", 15usize), ("mix", 4)] {
        for players_n in [1usize, 3, 6] {
            let mut s = Millionaire::setup(&bots(players_n), 11 + players_n as u64);
            act(&mut s, "a", json!({"type": "custom", "mode": mode, "text": own_text(n)}));
            assert_eq!(s.custom.len(), n);
            let pids = s.order.clone();
            bot_playout::<Millionaire>(&mut s, &pids, 50_000);
            assert_eq!(s.phase, Phase::Over, "{mode} with {players_n} bots");
        }
    }
    assert!(own_chance("x", 1) < knows_chance("x", 1), "bots know their own bank better");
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
    assert!(all.iter().any(|p| p.default), "a pack is on by default");
    for p in &all {
        assert!(p.questions.iter().all(|q| (1..=15).contains(&q.level)), "{}: levels are 1 to 15", p.id);
        let dup = couchlink_content::duplicates(p.questions.iter().map(|q| &q.question));
        assert!(dup.is_empty(), "{}: duplicates {dup:?}", p.id);
    }
    let dup = couchlink_content::duplicates(bank().iter().map(|q| &q.q));
    assert!(dup.is_empty(), "across packs: {dup:?}");
    assert!(packs::covers_ladder(&packs::default_packs()), "the default packs fill every rung");
}

/// The questions as they were before they moved to content/millionaire:
/// the default packs ask exactly the same bank.
#[test]
fn default_packs_are_the_old_bank() {
    let counts: Vec<(String, usize)> = packs().iter().map(|p| (p.id.clone(), p.questions.len())).collect();
    assert_eq!(counts, vec![("base".to_string(), 332)]);
    assert_eq!(bank().len(), 332);
    assert_eq!(packs::pool(&packs::default_packs()), (0..332).collect::<Vec<_>>());
    let per_level: Vec<usize> = (1..=15).map(|lv| bank().iter().filter(|q| q.lv == lv).count()).collect();
    assert_eq!(per_level, vec![23, 23, 22, 22, 22, 22, 22, 22, 22, 22, 22, 22, 22, 22, 22]);
    assert_eq!(bank()[0].q, "How many legs does a spider have?");
    assert_eq!(bank()[331].q, "Which scientist first saw the four largest moons of Jupiter, in 1610?");
    assert_eq!(fresh(3).packs, packs::default_packs());
    assert_eq!(packs::default_packs(), ids(&["base"]));
}

#[test]
fn host_toggles_packs() {
    let mut s = fresh(3);
    let all = packs::default_packs();
    let seq = s.seq;
    act(&mut s, "b", json!({"type": "packs", "ids": ["base"]}));
    act(&mut s, "a", json!({"type": "packs", "ids": []}));
    act(&mut s, "a", json!({"type": "packs", "ids": ["nope"]}));
    act(&mut s, "a", json!({"type": "packs", "ids": ["base", "nope", "base"]}));
    assert_eq!((s.packs.clone(), s.seq), (all, seq), "not the host, no pack left, unknown or unchanged: nothing changes");
    assert!(!packs::covers_ladder(&[]), "no packs, no ladder");
    let v = Millionaire::public_view(&s);
    assert_eq!(v.packs.len(), packs().len());
    assert!(v.packs.iter().all(|p| p.on == s.packs.contains(&p.id)));
    assert_eq!((v.packs[0].count, v.list.size), (332, 332));
    act(&mut s, "a", json!({"type": "start"}));
    let before = s.clone();
    act(&mut s, "a", json!({"type": "packs", "ids": ["base"]}));
    assert!(!changed(&before, &s), "only during setup");
}

#[test]
fn packs_combine_with_own_questions() {
    let mut s = fresh(2);
    act(&mut s, "b", json!({"type": "custom", "mode": "mix", "text": own_text(3)}));
    assert_eq!(Millionaire::public_view(&s).list.size, packs::pool(&s.packs).len() + 3);
    act(&mut s, "b", json!({"type": "custom", "mode": "mine", "text": own_text(15)}));
    assert_eq!(Millionaire::public_view(&s).list.size, 15, "Mine only ignores the packs");
}
