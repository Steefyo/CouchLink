use super::*;
use couchlink_core::{bot_playout, json_bot_step, players, Game};
use serde_json::Value;
use std::collections::HashSet;

type G = FamilyFeud;

fn new(n: usize, seed: u64) -> State {
    G::setup(&players(n), seed)
}

fn act(s: &mut State, pid: &str, a: Action) {
    G::action(s, pid, a);
}

fn json(s: &State) -> String {
    serde_json::to_string(s).unwrap()
}

fn illegal(s: &mut State, pid: &str, a: Action) {
    let before = json(s);
    act(s, pid, a.clone());
    assert_eq!(before, json(s), "{a:?} by {pid} should change nothing");
}

fn ans(t: &str) -> Action {
    Action::Answer { text: t.to_string() }
}

/// The shown text of answer `i` on the board's question.
fn text(s: &State, i: usize) -> String {
    s.question().answers[i].text.clone()
}

const NONSENSE: &str = "zzqx wobble";

/// A started game with 4 players: a, c in family 0; b, d in family 1.
fn started(seed: u64) -> State {
    let mut s = new(4, seed);
    act(&mut s, "a", Action::Start);
    assert_eq!(s.phase, Phase::Buzz);
    s
}

/// Runs a face-off that family `t` wins with the top answer, then plays.
fn into_play(s: &mut State, t: u8) {
    let p = s.face[t as usize].clone();
    act(s, &p, Action::Buzz);
    let top = text(s, 0);
    act(s, &p, ans(&top));
    assert_eq!(s.phase, Phase::Choose);
    act(s, &p, Action::Play);
    assert_eq!(s.phase, Phase::Answer);
    assert_eq!(s.stage, Stage::Play);
    assert_eq!(s.control, t);
}

/// A wrong answer from whoever answers now: a person's miss is conceded.
fn miss(s: &mut State) {
    let p = s.answerer.clone();
    act(s, &p, ans(NONSENSE));
    assert_eq!(s.phase, Phase::Judge);
    act(s, &p, Action::Concede);
}

// ------------------------------------------------------------ the bank

#[test]
fn survey_bank_is_sane() {
    let b = bank();
    assert!(b.len() >= 120, "{} questions", b.len());
    let mut seen = HashSet::new();
    let mut bad = vec![];
    for q in b {
        assert!(seen.insert(q.text.clone()), "duplicate question {}", q.text);
        let n = q.answers.len();
        assert!((4..=8).contains(&n), "{}: {n} answers", q.text);
        let sum: u32 = q.answers.iter().map(|a| a.points).sum();
        assert!((80..=100).contains(&sum), "{}: points sum to {sum}", q.text);
        for w in q.answers.windows(2) {
            assert!(w[0].points >= w[1].points, "{}: {} before {}", q.text, w[0].text, w[1].text);
        }
        assert!(q.answers.iter().all(|a| a.points > 0));
        let none = vec![false; n];
        for (i, a) in q.answers.iter().enumerate() {
            for alt in &a.alts {
                if q.best(alt, &none) != Some(i) {
                    bad.push(format!("{}: '{alt}' should count as {}", q.text, a.text));
                }
            }
        }
    }
    assert!(bad.is_empty(), "{}", bad.join("
"));
}

#[test]
fn matching_prefers_hidden_answers_and_takes_typos() {
    let q = bank().iter().find(|q| q.text.contains("take to the beach")).unwrap();
    let none = vec![false; q.answers.len()];
    assert_eq!(q.best("TOWELS", &none), Some(0));
    assert_eq!(q.best("  sun-screen ", &none), Some(1));
    assert_eq!(q.best("sunscren", &none), Some(1));
    assert_eq!(q.best("a big umbrela", &none), Some(2));
    assert_eq!(q.best("homework", &none), None);
    assert_eq!(q.closest("sun lotion stuff", &none), Some(1));
}

// ----------------------------------------------------------- families

#[test]
fn setup_deals_two_families() {
    let s = new(5, 1);
    assert_eq!(s.phase, Phase::Teams);
    assert_eq!(s.teams[0].members, vec!["a", "c", "e"]);
    assert_eq!(s.teams[1].members, vec!["b", "d"]);
    assert_ne!(s.teams[0].name, s.teams[1].name);
    assert_eq!(s.host, "a");
    assert_eq!(s.order.len(), 5);
}

#[test]
fn host_is_the_first_human() {
    let mut ps = players(3);
    ps[0].bot = true;
    let s = G::setup(&ps, 2);
    assert_eq!(s.host, "b");
    assert_eq!(s.humans, vec!["b", "c"]);
}

#[test]
fn switching_families_and_moving_players() {
    let mut s = new(4, 3);
    act(&mut s, "b", Action::Team { team: 0 });
    assert_eq!(s.teams[0].members, vec!["a", "c", "b"]);
    illegal(&mut s, "b", Action::Team { team: 0 });
    illegal(&mut s, "b", Action::Team { team: 7 });
    // Only the host moves others.
    illegal(&mut s, "c", Action::Move { pid: "d".into(), team: 0 });
    act(&mut s, "a", Action::Move { pid: "d".into(), team: 0 });
    assert!(s.teams[1].members.is_empty());
    assert!(!s.can_start());
    illegal(&mut s, "a", Action::Start);
    act(&mut s, "a", Action::Move { pid: "c".into(), team: 1 });
    // House rule, host only.
    illegal(&mut s, "b", Action::Rule { fast: false });
    act(&mut s, "a", Action::Rule { fast: false });
    assert!(!s.fast_rule);
    act(&mut s, "c", Action::Start);
    assert_eq!(s.phase, Phase::Buzz);
    illegal(&mut s, "a", Action::Team { team: 1 });
    illegal(&mut s, "a", Action::Rule { fast: true });
}

// ------------------------------------------------------------ face-off

#[test]
fn faceoff_players_rotate_each_round() {
    let mut s = started(4);
    assert_eq!(s.face, vec!["c", "d"], "game 1, round 1: the second members");
    s.round = 1;
    s.start_round();
    assert_eq!(s.face, vec!["a", "b"]);
}

#[test]
fn only_faceoff_players_buzz_and_first_buzz_answers() {
    let mut s = started(5);
    let others: Vec<String> = s.order.iter().filter(|p| !s.face.contains(p)).cloned().collect();
    for p in &others {
        illegal(&mut s, p, Action::Buzz);
    }
    let f1 = s.face[1].clone();
    let f0 = s.face[0].clone();
    act(&mut s, &f1, Action::Buzz);
    assert_eq!(s.phase, Phase::Answer);
    assert_eq!(s.answerer, f1);
    assert_eq!(s.buzzer.as_deref(), Some(f1.as_str()));
    assert_eq!(s.seats[&f1].buzzed, 1);
    illegal(&mut s, &f0, Action::Buzz);
    illegal(&mut s, &f0, ans("towel"));
}

#[test]
fn the_top_answer_wins_the_faceoff_at_once() {
    let mut s = started(6);
    let f0 = s.face[0].clone();
    act(&mut s, &f0, Action::Buzz);
    let top = text(&s, 0);
    act(&mut s, &f0, ans(&top.to_uppercase()));
    assert_eq!(s.phase, Phase::Choose);
    assert_eq!(s.control, 0);
    assert_eq!(s.answerer, f0);
    assert_eq!(s.bank, s.question().answers[0].points);
    assert!(s.slots[0].is_some());
    assert_eq!(s.last.as_ref().unwrap().outcome, Outcome::Hit);
}

#[test]
fn the_higher_answer_wins_the_faceoff() {
    let mut s = started(7);
    let (f0, f1) = (s.face[0].clone(), s.face[1].clone());
    act(&mut s, &f0, Action::Buzz);
    let third = text(&s, 2);
    act(&mut s, &f0, ans(&third));
    assert_eq!(s.stage, Stage::FaceSecond);
    assert_eq!(s.answerer, f1);
    let second = text(&s, 1);
    act(&mut s, &f1, ans(&second));
    assert_eq!(s.phase, Phase::Choose);
    assert_eq!(s.control, 1);
    assert_eq!(s.answerer, f1);
    let pts = s.question().answers[1].points + s.question().answers[2].points;
    assert_eq!(s.bank, pts, "face-off answers go into the bank");
}

#[test]
fn a_lower_second_answer_loses_and_a_miss_too() {
    let mut s = started(8);
    let (f0, f1) = (s.face[0].clone(), s.face[1].clone());
    act(&mut s, &f0, Action::Buzz);
    let second = text(&s, 1);
    act(&mut s, &f0, ans(&second));
    let fourth = text(&s, 3);
    act(&mut s, &f1, ans(&fourth));
    assert_eq!(s.control, 0);

    let mut s = started(9);
    let (f0, f1) = (s.face[0].clone(), s.face[1].clone());
    act(&mut s, &f1, Action::Buzz);
    act(&mut s, &f1, ans(NONSENSE));
    act(&mut s, &f1, Action::Concede);
    assert_eq!(s.answerer, f0);
    assert_eq!(s.strike_x, 1);
    assert_eq!(s.strikes, 0, "face-off misses are not strikes");
    let fourth = text(&s, 3);
    act(&mut s, &f0, ans(&fourth));
    assert_eq!(s.phase, Phase::Choose);
    assert_eq!(s.control, 0);
}

#[test]
fn both_missing_opens_the_buzzers_again() {
    let mut s = started(10);
    let (f0, f1) = (s.face[0].clone(), s.face[1].clone());
    act(&mut s, &f0, Action::Buzz);
    miss(&mut s);
    assert_eq!(s.answerer, f1);
    miss(&mut s);
    assert_eq!(s.phase, Phase::Buzz);
    assert!(s.buzzer.is_none());
    assert_eq!(s.bank, 0);
    act(&mut s, &f1, Action::Buzz);
    assert_eq!(s.answerer, f1);
}

#[test]
fn repeating_the_first_faceoff_answer_is_a_miss() {
    let mut s = started(11);
    let (f0, f1) = (s.face[0].clone(), s.face[1].clone());
    act(&mut s, &f0, Action::Buzz);
    let second = text(&s, 1);
    act(&mut s, &f0, ans(&second));
    act(&mut s, &f1, ans(&second));
    assert_eq!(s.last.as_ref().unwrap().outcome, Outcome::Repeat);
    assert_eq!(s.control, 0);
}

#[test]
fn play_or_pass() {
    let mut s = started(12);
    let f1 = s.face[1].clone();
    act(&mut s, &f1, Action::Buzz);
    let top = text(&s, 0);
    act(&mut s, &f1, ans(&top));
    let f0 = s.face[0].clone();
    illegal(&mut s, &f0, Action::Pass);
    act(&mut s, &f1, Action::Pass);
    assert_eq!(s.control, 0);
    assert_eq!(s.phase, Phase::Answer);
    assert_eq!(s.stage, Stage::Play);
    assert!(s.teams[0].members.contains(&s.answerer));
}

// --------------------------------------------------------------- play

#[test]
fn the_family_answers_in_turn() {
    let mut s = started(13);
    into_play(&mut s, 0);
    // Family 0 is a, c; c was at the buzzer, so a answers first.
    assert_eq!(s.answerer, "a");
    let t = text(&s, 1);
    act(&mut s, "a", ans(&t));
    assert!(s.slots[1].is_some());
    assert_eq!(s.answerer, "c");
    illegal(&mut s, "a", ans("anything"));
    illegal(&mut s, "b", ans("anything"));
    miss(&mut s);
    assert_eq!(s.strikes, 1);
    assert_eq!(s.answerer, "a");
}

#[test]
fn an_answer_already_showing_is_a_strike() {
    let mut s = started(14);
    into_play(&mut s, 0);
    let top = text(&s, 0);
    let p = s.answerer.clone();
    let before = s.bank;
    act(&mut s, &p, ans(&top));
    assert_eq!(s.strikes, 1);
    assert_eq!(s.bank, before);
    assert_eq!(s.last.as_ref().unwrap().outcome, Outcome::Repeat);
    for m in &s.teams[0].members {
        assert_eq!(s.seats[m].struck, 1, "{m}'s phone buzzes");
    }
}

#[test]
fn clearing_the_board_wins_the_bank_with_the_multiplier() {
    let mut s = started(15);
    s.round = 2; // a double round
    s.start_round();
    into_play(&mut s, 1);
    let n = s.slots.len();
    for i in 1..n {
        let t = text(&s, i);
        let p = s.answerer.clone();
        act(&mut s, &p, ans(&t));
    }
    assert_eq!(s.phase, Phase::RoundEnd);
    let total: u32 = s.question().answers.iter().map(|a| a.points).sum();
    let r = s.result.clone().unwrap();
    assert_eq!((r.team, r.how, r.bank, r.mult), (1, How::Cleared, total, 2));
    assert_eq!(s.teams[1].score, total * 2);
    assert_eq!(s.teams[0].score, 0);
    assert!(s.seats["b"].wins == 1 && s.seats["a"].wins == 0);
}

#[test]
fn three_strikes_and_the_other_family_steals() {
    let mut s = started(16);
    into_play(&mut s, 0);
    let bank_before = s.bank;
    for _ in 0..3 {
        miss(&mut s);
    }
    assert_eq!(s.stage, Stage::Steal);
    assert!(s.teams[1].members.contains(&s.answerer));
    let thief = s.answerer.clone();
    let t = text(&s, 1);
    act(&mut s, &thief, ans(&t));
    let r = s.result.clone().unwrap();
    assert_eq!(r.how, How::Stole);
    assert_eq!(r.team, 1);
    assert_eq!(s.teams[1].score, bank_before + s.question().answers[1].points);
    // Every answer is shown now.
    assert!(s.slots.iter().all(|x| x.is_some()));
}

#[test]
fn a_missed_steal_leaves_the_bank_with_control() {
    let mut s = started(17);
    into_play(&mut s, 1);
    let bank = s.bank;
    for _ in 0..3 {
        miss(&mut s);
    }
    miss(&mut s);
    let r = s.result.clone().unwrap();
    assert_eq!((r.team, r.how), (1, How::Held));
    assert_eq!(s.teams[1].score, bank);
    assert!(s.slots.iter().filter(|c| c.as_ref().unwrap().by.is_none()).count() >= 1);
}

// -------------------------------------------------------------- judging

#[test]
fn the_host_can_accept_a_missed_answer() {
    let mut s = started(18);
    into_play(&mut s, 1);
    // Family 1 is b, d: d was at the buzzer, so b answers.
    assert_eq!(s.answerer, "b");
    act(&mut s, "b", ans(NONSENSE));
    assert_eq!(s.phase, Phase::Judge);
    // The other family can't appeal; the host can't wait for an appeal… but may rule.
    illegal(&mut s, "a", Action::Appeal);
    illegal(&mut s, "c", Action::Concede);
    illegal(&mut s, "d", Action::Accept);
    act(&mut s, "d", Action::Appeal);
    assert!(s.pending.as_ref().unwrap().asked);
    illegal(&mut s, "b", Action::Appeal);
    let hidden = s.slots.iter().filter(|x| x.is_none()).count();
    act(&mut s, "a", Action::Accept);
    assert_eq!(s.slots.iter().filter(|x| x.is_none()).count(), hidden - 1);
    assert_eq!(s.last.as_ref().unwrap().outcome, Outcome::Accepted);
    assert_eq!(s.strikes, 0);
    assert_eq!(s.phase, Phase::Answer);
}

#[test]
fn the_host_can_reject_and_bots_never_appeal() {
    let mut s = started(19);
    into_play(&mut s, 0);
    let p = s.answerer.clone();
    act(&mut s, &p, ans(NONSENSE));
    act(&mut s, "a", Action::Reject);
    assert_eq!(s.strikes, 1);
    assert_eq!(s.last.as_ref().unwrap().outcome, Outcome::Rejected);
    let p = s.answerer.clone();
    act(&mut s, &p, Action::BotAnswer { text: NONSENSE.into() });
    assert_eq!(s.strikes, 2);
    assert_eq!(s.phase, Phase::Answer);
    assert_eq!(s.last.as_ref().unwrap().outcome, Outcome::Miss);
}

#[test]
fn a_bot_host_rejects() {
    let mut ps = players(2);
    ps[0].bot = true;
    ps[1].bot = true;
    let mut s = G::setup(&ps, 20);
    act(&mut s, "a", Action::Start);
    into_play(&mut s, 0);
    let p = s.answerer.clone();
    act(&mut s, &p, ans(NONSENSE));
    act(&mut s, &p, Action::Appeal);
    assert!(matches!(G::bot(&mut s, "a"), Some(Action::Reject)));
}

#[test]
fn empty_and_long_answers() {
    let mut s = started(21);
    into_play(&mut s, 0);
    let p = s.answerer.clone();
    illegal(&mut s, &p, ans("   "));
    let long = "x".repeat(200);
    act(&mut s, &p, ans(&long));
    assert_eq!(s.pending.as_ref().unwrap().text.len(), MAX_LEN);
}

// ------------------------------------------------------- rounds and end

fn finish_round(s: &mut State, winner: u8) {
    into_play(s, winner);
    while s.phase == Phase::Answer {
        let i = s.slots.iter().position(|x| x.is_none()).unwrap();
        let t = text(s, i);
        let p = s.answerer.clone();
        act(s, &p, ans(&t));
    }
    assert_eq!(s.phase, Phase::RoundEnd);
    act(s, "b", Action::Next);
}

#[test]
fn four_rounds_then_fast_money() {
    let mut s = started(22);
    for r in 0..ROUNDS {
        assert_eq!(s.round, r);
        assert_eq!(s.mult(), MULTS[r]);
        finish_round(&mut s, 0);
    }
    assert_eq!(s.winner, Some(0));
    assert_eq!(s.phase, Phase::Answer);
    assert_eq!(s.stage, Stage::Fast);
    // a, c take turns on five new questions.
    let mut who = vec![];
    for k in 0..FAST_QS {
        let p = s.answerer.clone();
        who.push(p.clone());
        let top = s.question().answers[0].text.clone();
        if k == 4 {
            act(&mut s, &p, ans(NONSENSE));
            assert_eq!(s.phase, Phase::Judge);
            act(&mut s, "a", Action::Reject);
        } else {
            act(&mut s, &p, ans(&top));
        }
    }
    assert_eq!(who, vec!["a", "c", "a", "c", "a"]);
    assert_eq!(s.phase, Phase::Over);
    let f = s.fast.as_ref().unwrap();
    assert_eq!(f.answers.len(), 5);
    assert_eq!(f.answers[4].points, 0);
    let pv = G::public_view(&s);
    assert_eq!(pv.fast.as_ref().unwrap().won, f.total() >= FAST_TARGET);
    // Rematch: back to the families.
    illegal(&mut s, "a", Action::Next);
    act(&mut s, "d", Action::Rematch);
    assert_eq!(s.phase, Phase::Teams);
    assert_eq!(s.game, 2);
    act(&mut s, "a", Action::Start);
    assert_eq!(s.teams[0].score, 0);
    assert_eq!(s.round, 0);
    assert_eq!(s.face, vec!["a", "b"], "the next members face off");
}

#[test]
fn no_fast_money_without_the_rule_or_after_a_tie() {
    let mut s = new(2, 23);
    act(&mut s, "a", Action::Rule { fast: false });
    act(&mut s, "a", Action::Start);
    for _ in 0..ROUNDS {
        finish_round(&mut s, 1);
    }
    assert_eq!(s.phase, Phase::Over);
    assert_eq!(s.winner, Some(1));
    assert!(s.fast.is_none());

    let mut s = started(24);
    s.round = ROUNDS - 1;
    s.start_round();
    s.teams[0].score = 50;
    s.teams[1].score = 50;
    into_play(&mut s, 0);
    for _ in 0..3 {
        miss(&mut s);
    }
    s.bank = 0;
    miss(&mut s);
    act(&mut s, "a", Action::Next);
    assert_eq!(s.phase, Phase::Over);
    assert_eq!(s.winner, None);
    assert!(s.fast.is_none());
}

#[test]
fn questions_do_not_repeat_within_a_game() {
    let mut s = started(25);
    let mut qs = vec![s.q];
    for _ in 0..ROUNDS - 1 {
        finish_round(&mut s, 1);
        qs.push(s.q);
    }
    finish_round(&mut s, 1);
    qs.extend(s.fast.as_ref().unwrap().qs.iter().copied());
    let set: HashSet<_> = qs.iter().collect();
    assert_eq!(set.len(), qs.len());
}

#[test]
fn illegal_actions_change_nothing() {
    let mut s = new(3, 26);
    illegal(&mut s, "zz", Action::Start);
    illegal(&mut s, "a", Action::Buzz);
    illegal(&mut s, "a", Action::Wait);
    illegal(&mut s, "a", Action::Next);
    illegal(&mut s, "a", Action::Rematch);
    act(&mut s, "a", Action::Start);
    illegal(&mut s, "a", Action::Start);
    illegal(&mut s, "a", Action::Play);
    illegal(&mut s, "a", Action::Accept);
    illegal(&mut s, "a", Action::Next);
    illegal(&mut s, "a", Action::Appeal);
    illegal(&mut s, "zz", Action::Buzz);
}

// ---------------------------------------------------------------- bots

#[test]
fn bots_finish_games_for_every_table_size() {
    for n in 2..=8 {
        for seed in 0..4 {
            let mut ps = players(n);
            ps.iter_mut().for_each(|p| p.bot = true);
            let mut s = G::setup(&ps, 100 + seed);
            if seed % 2 == 1 {
                s.fast_rule = false;
            }
            let pids = s.order.clone();
            bot_playout::<G>(&mut s, &pids, 20000);
            assert_eq!(s.phase, Phase::Over, "{n} bots, seed {seed}: stuck in {:?}", s.phase);
            assert_eq!(s.round, ROUNDS);
            let hits: u32 = s.seats.values().map(|x| x.hits).sum();
            assert!(hits > 8, "bots find answers");
            let struck: u32 = s.seats.values().map(|x| x.struck).sum();
            assert!(struck > 0, "bots miss sometimes");
            if s.fast_rule && s.winner.is_some() {
                assert_eq!(s.fast.as_ref().unwrap().answers.len(), FAST_QS);
            }
            assert!(s.teams[0].score + s.teams[1].score > 0);
        }
    }
}

#[test]
fn bots_never_send_a_no_op() {
    for seed in 0..6 {
        let mut ps = players(3 + seed as usize % 4);
        ps.iter_mut().for_each(|p| p.bot = true);
        let mut s = G::setup(&ps, 700 + seed);
        let pids = s.order.clone();
        let mut steps = 0;
        while s.phase != Phase::Over && steps < 5000 {
            let mut acted = false;
            for p in &pids {
                let mut t = s.clone();
                if let Some(a) = G::bot(&mut t, p) {
                    let before = json(&t);
                    G::action(&mut t, p, a.clone());
                    assert_ne!(before, json(&t), "{p}: {a:?} in {:?} changes nothing", s.phase);
                    s = t;
                    acted = true;
                    steps += 1;
                }
            }
            assert!(acted, "someone acts in {:?}", s.phase);
        }
        assert_eq!(s.phase, Phase::Over);
        for p in &pids {
            assert!(G::bot(&mut s.clone(), p).is_none(), "idle at game over");
        }
    }
}

#[test]
fn bots_never_buzz_the_moment_a_faceoff_opens() {
    for seed in 0..30 {
        let mut s = started(200 + seed);
        let j = json(&s);
        for p in s.face.clone() {
            let mut t: State = serde_json::from_str(&j).unwrap();
            assert!(matches!(G::bot(&mut t, &p), Some(Action::Wait)));
        }
        for p in s.order.iter().filter(|p| !s.face.contains(p)).cloned().collect::<Vec<_>>() {
            assert!(G::bot(&mut s, &p).is_none());
        }
    }
}

#[test]
fn bots_wait_for_people() {
    // a and b are people; c and d bots.
    let mut ps = players(4);
    ps[2].bot = true;
    ps[3].bot = true;
    let mut s = G::setup(&ps, 300);
    let bots = vec!["c".to_string(), "d".to_string()];
    let before = json(&s);
    bot_playout::<G>(&mut s, &bots, 50);
    assert_eq!(before, json(&s), "bots don't start a game with people in it");
    act(&mut s, "a", Action::Start);
    // c and d are at the buzzers in round 1: they buzz and play on until a
    // person has to answer.
    bot_playout::<G>(&mut s, &bots, 500);
    assert!(s.phase != Phase::RoundEnd || s.clock >= 3);
    if s.phase == Phase::Answer {
        assert!(s.answerer == "a" || s.answerer == "b", "stopped for a person");
    }
}

#[test]
fn bot_answers_vary_with_knowledge() {
    let mut s = started(400);
    into_play(&mut s, 0);
    s.seats.get_mut("a").unwrap().acc = 0.9;
    let revealed = s.revealed();
    let (mut hits, mut tries) = (0, 0);
    let mut texts = HashSet::new();
    for k in 0..200 {
        let mut t = s.clone();
        t.rng = Rng::new(k);
        let g = bot_guess(&mut t, "a");
        texts.insert(g.clone());
        tries += 1;
        if let Some(i) = t.question().best(&g, &revealed) {
            if !revealed[i] {
                hits += 1;
            }
        }
    }
    assert!(hits > 100 && hits < 195, "{hits}/{tries}");
    assert!(texts.len() > 5);
}

// ----------------------------------------------------------------- views

#[test]
fn json_round_trip() {
    let mut s = started(500);
    let f = s.face[0].clone();
    act(&mut s, &f, Action::Buzz);
    let j = json(&s);
    let back: State = serde_json::from_str(&j).unwrap();
    assert_eq!(j, json(&back));
    let next = couchlink_core::json_action::<G>(&j, &f, r#"{"type":"answer","text":"zzqx"}"#).unwrap();
    assert_ne!(next, j);
    assert!(couchlink_core::json_action::<G>(&j, &f, r#"{"type":"nope"}"#).is_err());
    couchlink_core::json_public_view::<G>(&j).unwrap();
    couchlink_core::json_private_view::<G>(&j, "zz").unwrap();
}

#[test]
fn spectators_get_a_view() {
    let s = started(501);
    let v = serde_json::to_value(G::private_view(&s, "zz")).unwrap();
    assert_eq!(v["spectator"], true);
    assert!(v.get("me").is_none());
    assert!(v["slots"].is_array());
}

fn keys(v: &Value, path: &str, out: &mut Vec<String>) {
    match v {
        Value::Object(m) => {
            for (k, x) in m {
                let p = format!("{path}.{k}");
                out.push(p.clone());
                keys(x, &p, out);
            }
        }
        Value::Array(a) => a.iter().for_each(|x| keys(x, &format!("{path}[]"), out)),
        _ => {}
    }
}

fn check_views(s: &State, pids: &[String]) {
    let mut views = vec![serde_json::to_value(G::public_view(s)).unwrap()];
    for p in pids.iter().map(|p| p.as_str()).chain(["zz"]) {
        views.push(serde_json::to_value(G::private_view(s, p)).unwrap());
    }
    // The hidden answers of the question in play.
    let mut hidden: Vec<String> = vec![];
    if s.stage == Stage::Fast {
        if s.phase != Phase::Over {
            hidden.extend(s.question().answers.iter().flat_map(|a| a.alts.iter().cloned()));
        }
        if let Some(f) = &s.fast {
            for &q in &f.qs[f.answers.len().min(f.qs.len())..] {
                hidden.extend(s.q_of(q).answers.iter().map(|a| a.text.clone()));
            }
        }
    } else if !s.slots.is_empty() {
        let q = s.question();
        for (i, c) in s.slots.iter().enumerate() {
            if c.is_none() {
                hidden.push(q.answers[i].text.clone());
            }
        }
    }
    for v in &views {
        let mut ks = vec![];
        keys(v, "", &mut ks);
        for k in &ks {
            assert!(!k.contains("acc") && !k.contains("react") && !k.contains("deck") && !k.contains("rng") && !k.contains("alts") && !k.contains("qs") && !k.ends_with(".custom"), "leaks {k}");
        }
        let text = v.to_string();
        for h in &hidden {
            let h = serde_json::to_string(h).unwrap();
            // A said answer is public by definition; anything else would leak.
            let said = v["last"]["text"].as_str().map(|t| serde_json::to_string(t).unwrap());
            let fast_said = v["fast"]["answers"].as_array().is_some_and(|a| a.iter().any(|x| x["text"].to_string() == h));
            if said.as_deref() == Some(h.as_str()) || fast_said {
                continue;
            }
            assert!(!text.contains(&h), "a hidden answer {h} is in a view in {:?}", s.phase);
        }
        for sl in v["slots"].as_array().unwrap() {
            assert_eq!(sl["text"].is_null(), sl["points"].is_null());
        }
    }
}

#[test]
fn views_never_leak_hidden_answers() {
    for n in [2, 4, 7] {
        let mut ps = players(n);
        ps.iter_mut().for_each(|p| p.bot = true);
        let mut s = G::setup(&ps, 600 + n as u64);
        let pids = s.order.clone();
        let mut steps = 0;
        while s.phase != Phase::Over && steps < 20000 {
            let mut acted = false;
            for p in &pids {
                let j = json(&s);
                if let Ok(Some(next)) = json_bot_step::<G>(&j, p) {
                    s = serde_json::from_str(&next).unwrap();
                    acted = true;
                    steps += 1;
                    check_views(&s, &pids);
                }
            }
            assert!(acted);
        }
        assert_eq!(s.phase, Phase::Over);
    }
}

// ---------------------------------------------------------- your own survey

/// Six pasted questions whose answers appear nowhere in the built-in bank.
fn my_survey() -> String {
    let mut t = String::from("# our party\n");
    for i in 0..6 {
        t += &format!("Name a thing in house number {i} | Zorbleflax{i} = 40 | Quintaroo{i} / blue gadget{i} = 30 | Vexelplum{i} = 20 | Mirtlewog{i}\n");
    }
    t += "Broken line | only one\n";
    t
}

fn custom(mode: ListMode, text: &str) -> Action {
    Action::Custom { mode, text: text.to_string() }
}

#[test]
fn anyone_can_paste_a_survey_before_the_start() {
    let mut s = new(3, 800);
    act(&mut s, "c", custom(ListMode::Mine, &my_survey()));
    assert_eq!(s.mode, ListMode::Mine);
    assert_eq!(s.custom.len(), 6);
    assert_eq!(s.skipped, 1);
    assert_eq!(s.list_by.as_deref(), Some("c"));
    let v = G::public_view(&s);
    assert_eq!((v.list.count, v.list.size, v.list.skipped), (6, 6, 1));
    // The same list again changes nothing; too few for "Mine only" neither.
    illegal(&mut s, "a", custom(ListMode::Mine, &my_survey()));
    let three: String = my_survey().lines().take(4).map(|l| format!("{l}\n")).collect();
    illegal(&mut s, "a", custom(ListMode::Mine, &three));
    illegal(&mut s, "a", custom(ListMode::Mix, "nothing | valid"));
    act(&mut s, "a", custom(ListMode::Mix, &three));
    assert_eq!((s.mode, s.custom.len()), (ListMode::Mix, 3));
    act(&mut s, "b", custom(ListMode::Builtin, ""));
    assert_eq!((s.mode, s.custom.len(), s.list_by.clone()), (ListMode::Builtin, 0, None));
    illegal(&mut s, "zz", custom(ListMode::Mine, &my_survey()));
    act(&mut s, "a", Action::Start);
    illegal(&mut s, "a", custom(ListMode::Mine, &my_survey()));
}

#[test]
fn mine_only_plays_only_your_questions_and_a_shorter_fast_money() {
    let mut s = new(2, 801);
    act(&mut s, "a", custom(ListMode::Mine, &my_survey()));
    act(&mut s, "a", Action::Start);
    let n = bank().len();
    let mut seen = vec![];
    for _ in 0..ROUNDS {
        assert!(s.q >= n, "a pasted question");
        seen.push(s.q);
        assert!(s.question().text.starts_with("Name a thing in house"));
        // The rules match your own wordings too.
        let p = s.face[0].clone();
        act(&mut s, &p, Action::Buzz);
        let alt = s.question().answers[1].alts[1].clone();
        act(&mut s, &p, ans(&alt.to_uppercase()));
        assert_eq!(s.last.as_ref().unwrap().outcome, Outcome::Hit);
        assert_eq!(s.last.as_ref().unwrap().slot, Some(1));
        let o = s.answerer.clone();
        let top = text(&s, 0);
        act(&mut s, &o, ans(&top));
        act(&mut s, &o, Action::Play);
        while s.phase == Phase::Answer {
            let i = s.slots.iter().position(|x| x.is_none()).unwrap();
            let t = text(&s, i);
            let p = s.answerer.clone();
            act(&mut s, &p, ans(&t));
        }
        act(&mut s, "a", Action::Next);
    }
    // Six questions: two are left for Fast Money, worth reaching 40.
    let f = s.fast.as_ref().expect("fast money");
    assert_eq!(f.qs.len(), 2);
    assert_eq!(f.target, 40);
    seen.extend(f.qs.iter().copied());
    let set: HashSet<_> = seen.iter().collect();
    assert_eq!(set.len(), 6, "no repeats");
    // Rematch keeps the room's list.
    while s.phase != Phase::Over {
        let p = s.answerer.clone();
        let top = s.question().answers[0].text.clone();
        act(&mut s, &p, ans(&top));
    }
    assert!(s.fast.as_ref().unwrap().total() >= 40);
    act(&mut s, "b", Action::Rematch);
    assert_eq!(s.mode, ListMode::Mine);
    act(&mut s, "a", Action::Start);
    assert!(s.q >= n);
}

#[test]
fn mix_alternates_yours_and_built_in() {
    let mut s = new(2, 802);
    act(&mut s, "a", custom(ListMode::Mix, &my_survey()));
    act(&mut s, "a", Action::Start);
    let n = bank().len();
    let mut ids = vec![s.q];
    for _ in 1..ROUNDS {
        finish_round(&mut s, 0);
        ids.push(s.q);
    }
    let mine: Vec<bool> = ids.iter().map(|&q| q >= n).collect();
    assert_eq!(mine, vec![true, false, true, false]);
}

#[test]
fn bots_finish_games_with_your_own_survey_and_never_leak_it() {
    for (k, mode) in [ListMode::Mine, ListMode::Mix].into_iter().enumerate() {
        for n in [2, 5] {
            let mut ps = players(n);
            ps.iter_mut().for_each(|p| p.bot = true);
            let mut s = G::setup(&ps, 900 + k as u64 * 10 + n as u64);
            act(&mut s, "a", custom(mode, &my_survey()));
            let pids = s.order.clone();
            // Before the start nothing pasted shows anywhere.
            for v in std::iter::once(serde_json::to_value(G::public_view(&s)).unwrap())
                .chain(pids.iter().map(|p| serde_json::to_value(G::private_view(&s, p)).unwrap()))
            {
                let t = v.to_string();
                assert!(!t.contains("Zorbleflax") && !t.contains("house number"), "pasted content in a view");
            }
            let mut steps = 0;
            while s.phase != Phase::Over && steps < 20000 {
                let mut acted = false;
                for p in &pids {
                    let j = json(&s);
                    if let Ok(Some(next)) = json_bot_step::<G>(&j, p) {
                        s = serde_json::from_str(&next).unwrap();
                        acted = true;
                        steps += 1;
                        check_views(&s, &pids);
                    }
                }
                assert!(acted, "stuck in {:?}", s.phase);
            }
            assert_eq!(s.phase, Phase::Over, "{mode:?}, {n} bots");
        }
    }
}

#[test]
fn bots_know_your_survey_less_well() {
    let mut s = new(2, 803);
    act(&mut s, "a", custom(ListMode::Mine, &my_survey()));
    act(&mut s, "a", Action::Start);
    into_play(&mut s, 0);
    s.seats.get_mut("a").unwrap().acc = 0.9;
    let revealed = s.revealed();
    let mut hits = 0;
    for k in 0..300 {
        let mut t = s.clone();
        t.rng = Rng::new(k);
        let g = bot_guess(&mut t, "a");
        if t.question().best(&g, &revealed).is_some_and(|i| !revealed[i]) {
            hits += 1;
        }
    }
    assert!((60..180).contains(&hits), "{hits}/300");
}

// ------------------------------------------------------------------ packs

fn ids(v: &[&str]) -> Vec<String> {
    v.iter().map(|s| s.to_string()).collect()
}

#[test]
fn every_pack_parses_with_no_duplicates() {
    let files = couchlink_content::pack_list(survey::PACKS_JSON).unwrap();
    assert_eq!(files, survey::PACK_FILES.iter().map(|f| f.0).collect::<Vec<_>>());
    let all: Vec<survey::Pack> = couchlink_content::parse_all(survey::PACK_FILES).unwrap();
    assert_eq!(all.len(), survey::packs().len(), "every pack loads");
    for p in &all {
        assert!(p.surveys.len() >= MIN_PACKS, "{}: enough for a game on its own", p.id);
        let dup = couchlink_content::duplicates(p.surveys.iter().map(|q| &q.question));
        assert!(dup.is_empty(), "{}: duplicate questions {dup:?}", p.id);
        for q in &p.surveys {
            // No wording belongs to two answers (one answer may list a
            // wording twice, e.g. "Lights" and "lights").
            let per: Vec<String> = q
                .answers
                .iter()
                .flat_map(|a| {
                    let set: HashSet<String> = std::iter::once(&a.text).chain(&a.also).map(|w| couchlink_content::norm(w)).collect();
                    set.into_iter()
                })
                .collect();
            let dup = couchlink_content::duplicates(&per);
            assert!(dup.is_empty(), "{}: {} has {dup:?} in two answers", p.id, q.question);
        }
    }
    assert!(all.iter().any(|p| p.default));
}

/// The surveys as they were before they moved to content/family-feud: the
/// default packs deal exactly the same questions.
#[test]
fn default_packs_are_the_old_bank() {
    assert_eq!(survey::packs().iter().map(|p| p.id.as_str()).collect::<Vec<_>>(), vec!["base"]);
    assert_eq!(bank().len(), 144);
    assert_eq!(bank().iter().map(|q| q.answers.len()).sum::<usize>(), 866);
    assert_eq!(bank().iter().flat_map(|q| &q.answers).map(|a| a.alts.len()).sum::<usize>(), 2493);
    let beach = &bank()[0];
    assert_eq!(beach.text, "Name something people take to the beach.");
    assert_eq!((beach.answers[0].text.as_str(), beach.answers[0].points), ("Towel", 32));
    assert_eq!(beach.answers[0].alts, vec!["Towel", "beach towel", "towels"]);
    assert_eq!(survey::pool(&survey::default_packs()), (0..144).collect::<Vec<_>>());
    let s = new(2, 3);
    assert_eq!(s.packs, survey::default_packs());
    let v = FamilyFeud::public_view(&s);
    assert_eq!((v.list.size, v.packs.len(), v.packs[0].count, v.packs[0].on), (144, 1, 144, true));
}

#[test]
fn only_the_host_sets_packs_during_setup() {
    let mut s = new(3, 21);
    assert_eq!(s.host, "a");
    illegal(&mut s, "b", Action::Packs { ids: ids(&["base"]) });
    illegal(&mut s, "a", Action::Packs { ids: vec![] });
    illegal(&mut s, "a", Action::Packs { ids: ids(&["nope"]) });
    illegal(&mut s, "a", Action::Packs { ids: ids(&["base", "nope"]) });
    assert_eq!(s.packs, ids(&["base"]), "the last pack stays on");
    act(&mut s, "a", Action::Start);
    assert_ne!(s.phase, Phase::Teams);
    illegal(&mut s, "a", Action::Packs { ids: ids(&["base"]) });
}

#[test]
fn packs_combine_with_your_survey() {
    let mut s = new(2, 22);
    act(&mut s, "a", custom(ListMode::Mix, &my_survey()));
    let mine = s.custom.len();
    assert_eq!(FamilyFeud::public_view(&s).list.size, 144 + mine);
    act(&mut s, "a", custom(ListMode::Mine, &my_survey()));
    assert_eq!(FamilyFeud::public_view(&s).list.size, mine, "Mine only ignores the packs");
    assert_eq!(s.packs, ids(&["base"]));
}
