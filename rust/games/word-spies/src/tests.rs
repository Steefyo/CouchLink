use super::*;
use couchlink_core::{bot_playout, json_action, json_bot_step, json_private_view, json_public_view, json_setup, players};
use serde_json::{json, Value};

fn act_on(s: &mut State, pid: &str, a: Value) {
    WordSpies::action(s, pid, serde_json::from_value(a).unwrap());
}

/// `act!(&mut s, pid, json)`, where pid may borrow `s`.
macro_rules! act {
    ($s:expr, $p:expr, $a:expr) => {{
        let p: String = ToString::to_string($p);
        act_on($s, &p, $a)
    }};
}

fn bots(n: usize) -> Vec<Player> {
    players(n).into_iter().map(|mut p| { p.bot = true; p }).collect()
}

/// 4 players: blue = a, c (spy a); orange = b, d (spy b). Dealt.
fn dealt(seed: u64) -> State {
    let mut s = WordSpies::setup(&players(4), seed);
    act!(&mut s, "a", json!({"type": "start"}));
    assert_eq!(s.phase, Phase::Clue);
    s
}

fn spy(s: &State, t: u8) -> String {
    s.teams[t as usize].spy.clone().unwrap()
}
fn guesser(s: &State, t: u8) -> String {
    s.teams[t as usize].guessers()[0].clone()
}
fn cards_of(s: &State, k: Kind) -> Vec<usize> {
    (0..CARDS).filter(|&i| s.key[i] == k && !s.revealed[i]).collect()
}
/// A clue that is legal on this board.
fn safe_clue(s: &State) -> String {
    ["zzyzx", "qwop", "blorft", "xyzzy"].iter().find(|w| clue_problem(w, &s.unrevealed()).is_none()).unwrap().to_string()
}
fn give_clue(s: &mut State, n: u32) {
    let t = s.turn;
    let w = safe_clue(s);
    act!(s, &spy(s, t), json!({"type": "clue", "word": w, "number": n}));
    assert_eq!(s.phase, Phase::Guess);
}
fn vote(s: &mut State, card: usize) {
    let t = s.turn;
    let g = guesser(s, t);
    act!(s, &g, json!({"type": "vote", "card": card}));
}

#[test]
fn word_list_is_big_clean_and_tagged() {
    let list = words();
    assert!(list.len() >= 400, "{} words", list.len());
    let mut seen = std::collections::BTreeSet::new();
    for e in list {
        assert!(seen.insert(e.word), "duplicate {}", e.word);
        assert!(e.word.chars().all(|c| c.is_ascii_lowercase()), "{}", e.word);
        assert!((2..=4).contains(&e.tags.len()), "{} has {} tags", e.word, e.tags.len());
        assert!(!e.tags.contains(&e.word), "{} tags itself", e.word);
    }
}

#[test]
fn key_has_the_right_counts() {
    for seed in 0..50 {
        let s = dealt(seed);
        assert_eq!(s.words.len(), 25);
        let mut uniq = s.words.clone();
        uniq.sort();
        uniq.dedup();
        assert_eq!(uniq.len(), 25);
        let n = |k| s.key.iter().filter(|&&x| x == k).count();
        let st = Kind::team(s.starter);
        let other = Kind::team(1 - s.starter);
        assert_eq!(n(st), 9);
        assert_eq!(n(other), 8);
        assert_eq!(n(Kind::Bystander), 7);
        assert_eq!(n(Kind::Assassin), 1);
        assert_eq!(s.turn, s.starter);
    }
}

#[test]
fn teams_are_balanced_with_spymasters() {
    for n in 4..=8 {
        let s = WordSpies::setup(&players(n), 1);
        let (a, b) = (s.teams[0].members.len(), s.teams[1].members.len());
        assert!(a.abs_diff(b) <= 1 && a + b == n);
        assert!(s.teams.iter().all(|t| t.spy.as_ref().is_some_and(|x| t.members.contains(x))));
        assert_eq!(s.phase, Phase::Teams);
        assert!(s.can_start());
    }
}

#[test]
fn swapping_teams_and_spymasters() {
    let mut s = WordSpies::setup(&players(4), 1);
    // a (blue spy) moves to orange: c becomes blue's spy.
    act!(&mut s, "a", json!({"type": "team", "team": 1}));
    assert_eq!(s.teams[0].members, vec!["c"]);
    assert_eq!(s.teams[0].spy.as_deref(), Some("c"));
    assert_eq!(s.teams[1].members, vec!["b", "d", "a"]);
    assert!(!s.can_start(), "a team of one cannot start");
    act!(&mut s, "a", json!({"type": "start"}));
    assert_eq!(s.phase, Phase::Teams);
    act!(&mut s, "d", json!({"type": "team", "team": 0}));
    act!(&mut s, "d", json!({"type": "spymaster"}));
    assert_eq!(s.teams[0].spy.as_deref(), Some("d"));
    act!(&mut s, "zz", json!({"type": "team", "team": 0}));
    assert_eq!(s.teams[0].members.len(), 2, "unseated pids do nothing");
    act!(&mut s, "c", json!({"type": "team", "team": 7}));
    assert_eq!(s.teams[0].members.len(), 2);
    act!(&mut s, "b", json!({"type": "start"}));
    assert_eq!(s.phase, Phase::Clue);
    // No more swaps once dealt.
    act!(&mut s, "b", json!({"type": "team", "team": 0}));
    assert_eq!(s.teams[1].members.len(), 2);
}

#[test]
fn clue_validation() {
    let board: Vec<String> = ["apple", "bridge", "moon", "berry", "box"].iter().map(|s| s.to_string()).collect();
    assert_eq!(clue_problem("fruit", &board), None);
    assert_eq!(clue_problem("  Fruit ", &board), None);
    assert!(clue_problem("apple", &board).is_some(), "on the board");
    assert!(clue_problem("APPLE", &board).is_some(), "any case");
    assert!(clue_problem("apples", &board).is_some(), "plural");
    assert!(clue_problem("berries", &board).is_some(), "y plural");
    assert!(clue_problem("boxes", &board).is_some(), "es plural");
    assert!(clue_problem("moonlight", &board).is_some(), "contains a word");
    assert!(clue_problem("ridge", &board).is_some(), "inside a word");
    assert!(clue_problem("two words", &board).is_some());
    assert!(clue_problem("sea-side", &board).is_some());
    assert!(clue_problem("r2d2", &board).is_some());
    assert!(clue_problem("", &board).is_some());
    assert!(clue_problem("a", &board).is_some());
}

#[test]
fn illegal_clues_change_nothing() {
    let mut s = dealt(3);
    let t = s.turn;
    let before = serde_json::to_string(&s).unwrap();
    let w = s.words[0].clone();
    act!(&mut s, &spy(&s, t), json!({"type": "clue", "word": w, "number": 2}));
    act!(&mut s, &spy(&s, t), json!({"type": "clue", "word": "two words", "number": 2}));
    act!(&mut s, &spy(&s, t), json!({"type": "clue", "word": "zzyzx", "number": 0}));
    act!(&mut s, &spy(&s, t), json!({"type": "clue", "word": "zzyzx", "number": 10}));
    act!(&mut s, &guesser(&s, t), json!({"type": "clue", "word": "zzyzx", "number": 1}));
    act!(&mut s, &spy(&s, 1 - t), json!({"type": "clue", "word": "zzyzx", "number": 1}));
    act!(&mut s, &guesser(&s, t), json!({"type": "vote", "card": 0}));
    assert_eq!(serde_json::to_string(&s).unwrap(), before);
}

#[test]
fn guesses_are_limited_to_number_plus_one() {
    let mut s = dealt(5);
    let t = s.turn;
    give_clue(&mut s, 1);
    let own = cards_of(&s, Kind::team(t));
    vote(&mut s, own[0]);
    assert_eq!(s.phase, Phase::Guess);
    assert_eq!(s.turn, t);
    assert_eq!(s.clue.as_ref().unwrap().found, 1);
    vote(&mut s, own[1]);
    // Two guesses for a 1 clue: the turn passes.
    assert_eq!(s.phase, Phase::Clue);
    assert_eq!(s.turn, 1 - t);
    assert_eq!(s.left(t), 7, "the starting team had 9");
}

#[test]
fn a_miss_ends_the_turn_and_buzzes() {
    let mut s = dealt(6);
    let t = s.turn;
    give_clue(&mut s, 3);
    let by = cards_of(&s, Kind::Bystander)[0];
    vote(&mut s, by);
    assert_eq!(s.turn, 1 - t);
    assert_eq!(s.phase, Phase::Clue);
    assert_eq!(s.buzz[t as usize], 1);
    // Hitting the other team's word also ends the turn and scores for them.
    let t2 = s.turn;
    give_clue(&mut s, 2);
    let before = s.left(t);
    let theirs = cards_of(&s, Kind::team(t))[0];
    vote(&mut s, theirs);
    assert_eq!(s.left(t), before - 1);
    assert_eq!(s.turn, t);
    assert_eq!(s.buzz[t2 as usize], 1);
}

#[test]
fn ending_the_turn_needs_one_guess_first() {
    let mut s = dealt(7);
    let t = s.turn;
    give_clue(&mut s, 2);
    vote(&mut s, PASS as usize);
    assert_eq!(s.phase, Phase::Guess, "must guess once first");
    let own = cards_of(&s, Kind::team(t))[0];
    vote(&mut s, own);
    vote(&mut s, PASS as usize);
    assert_eq!(s.turn, 1 - t);
    assert_eq!(s.phase, Phase::Clue);
}

#[test]
fn the_whole_team_must_agree() {
    let mut s = WordSpies::setup(&players(6), 8); // blue a c e, orange b d f
    act!(&mut s, "a", json!({"type": "start"}));
    let t = s.turn;
    give_clue(&mut s, 2);
    let g = s.teams[t as usize].guessers();
    assert_eq!(g.len(), 2);
    let own = cards_of(&s, Kind::team(t));
    act!(&mut s, &g[0], json!({"type": "vote", "card": own[0]}));
    act!(&mut s, &g[1], json!({"type": "vote", "card": own[1]}));
    assert!(!s.revealed[own[0]] && !s.revealed[own[1]]);
    assert_eq!(s.votes.len(), 2);
    // The other team and the spymaster cannot vote.
    act!(&mut s, &spy(&s, t), json!({"type": "vote", "card": own[0]}));
    act!(&mut s, &guesser(&s, 1 - t), json!({"type": "vote", "card": own[0]}));
    assert_eq!(s.votes.len(), 2);
    act!(&mut s, &g[1], json!({"type": "unvote"}));
    assert_eq!(s.votes.len(), 1);
    act!(&mut s, &g[1], json!({"type": "vote", "card": own[0]}));
    assert!(s.revealed[own[0]]);
    assert!(s.votes.is_empty());
    assert_eq!(s.last.as_ref().unwrap().card, own[0]);
}

#[test]
fn the_assassin_loses() {
    let mut s = dealt(9);
    let t = s.turn;
    give_clue(&mut s, 1);
    let a = cards_of(&s, Kind::Assassin)[0];
    vote(&mut s, a);
    assert_eq!(s.phase, Phase::Over);
    assert_eq!(s.winner, Some(1 - t));
    assert_eq!(s.end, Some(End::Assassin));
    // Nothing more happens until a rematch.
    act!(&mut s, &spy(&s, 1 - t), json!({"type": "clue", "word": "zzyzx", "number": 1}));
    assert_eq!(s.phase, Phase::Over);
}

#[test]
fn finding_every_word_wins_then_rematch() {
    let mut s = dealt(10);
    let t = s.turn;
    let spies = [spy(&s, 0), spy(&s, 1)];
    let old_words = s.words.clone();
    while s.phase != Phase::Over {
        give_clue(&mut s, MAX_NUMBER);
        let cur = s.turn;
        if cur == t {
            let own = cards_of(&s, Kind::team(t))[0];
            vote(&mut s, own);
            if s.phase == Phase::Guess {
                vote(&mut s, PASS as usize);
            }
        } else {
            let by = cards_of(&s, Kind::Bystander);
            if let Some(&b) = by.first() { vote(&mut s, b) } else {
                let own = cards_of(&s, Kind::team(cur))[0];
                vote(&mut s, own);
                vote(&mut s, PASS as usize);
            }
        }
    }
    assert_eq!(s.winner, Some(t));
    assert_eq!(s.end, Some(End::Words));
    let pv = serde_json::to_value(WordSpies::public_view(&s)).unwrap();
    assert!(pv["cards"].as_array().unwrap().iter().all(|c| !c["kind"].is_null()), "the key shows once it is over");

    let starter = s.starter;
    act!(&mut s, "c", json!({"type": "rematch"}));
    assert_eq!(s.phase, Phase::Clue);
    assert_eq!(s.round, 2);
    assert_eq!(s.starter, 1 - starter, "the other team starts");
    assert_ne!(spy(&s, 0), spies[0], "spymasters rotate");
    assert_ne!(spy(&s, 1), spies[1]);
    assert!(s.words.iter().all(|w| !old_words.contains(w)), "new words");
    assert!(s.revealed.iter().all(|r| !r));
}

#[test]
fn regroup_goes_back_to_teams() {
    let mut s = dealt(11);
    give_clue(&mut s, 1);
    let a = cards_of(&s, Kind::Assassin)[0];
    vote(&mut s, a);
    act!(&mut s, "b", json!({"type": "regroup"}));
    assert_eq!(s.phase, Phase::Teams);
    act!(&mut s, "b", json!({"type": "team", "team": 0}));
    act!(&mut s, "a", json!({"type": "team", "team": 1}));
    act!(&mut s, "a", json!({"type": "start"}));
    assert_eq!(s.phase, Phase::Clue);
}

#[test]
fn tv_never_sees_the_key() {
    let mut s = dealt(12);
    for step in 0..4 {
        let v = serde_json::to_value(WordSpies::public_view(&s)).unwrap();
        let text = v.to_string();
        assert!(!text.contains("\"key\""));
        for (i, c) in v["cards"].as_array().unwrap().iter().enumerate() {
            assert_eq!(c["kind"].is_null(), !s.revealed[i], "card {i} at step {step}");
        }
        let hidden_assassin = !s.revealed[cards_of(&s, Kind::Assassin).first().copied().unwrap_or(0)];
        if hidden_assassin {
            assert!(!text.contains("assassin"));
        }
        // Guessers and spectators get no key either.
        for pid in [guesser(&s, 0), guesser(&s, 1), "zz".to_string()] {
            let p = serde_json::to_value(WordSpies::private_view(&s, &pid)).unwrap();
            assert!(p.get("key").is_none(), "{pid}");
        }
        // Each step: a clue and one own word.
        give_clue(&mut s, 2);
        let own = cards_of(&s, Kind::team(s.turn))[0];
        vote(&mut s, own);
        if s.phase == Phase::Guess { vote(&mut s, PASS as usize); }
    }
}

#[test]
fn spymasters_see_the_key() {
    let s = dealt(13);
    for t in 0..2 {
        let p = serde_json::to_value(WordSpies::private_view(&s, &spy(&s, t))).unwrap();
        assert_eq!(p["role"], "spymaster");
        assert_eq!(p["key"].as_array().unwrap().len(), 25);
        assert_eq!(p["team"], t);
    }
    let g = serde_json::to_value(WordSpies::private_view(&s, &guesser(&s, 0))).unwrap();
    assert_eq!(g["role"], "guesser");
    let spect = serde_json::to_value(WordSpies::private_view(&s, "zz")).unwrap();
    assert_eq!(spect["spectator"], true);
}

#[test]
fn bot_clues_cover_own_words_and_never_the_assassin() {
    let mut multi = 0;
    for seed in 0..300 {
        let mut s = dealt(seed);
        let t = s.turn;
        let (word, n) = bot_clue(&mut s, t);
        assert!(clue_problem(&word, &s.unrevealed()).is_none(), "seed {seed}: {word}");
        let tagged: Vec<usize> = (0..CARDS).filter(|&i| tags_of(&s.words[i]).contains(&word.as_str())).collect();
        let own = tagged.iter().filter(|&&i| s.key[i] == Kind::team(t)).count();
        assert!(own >= 1, "seed {seed}: {word} covers none of its words");
        assert_eq!(own as u32, n, "seed {seed}");
        assert!(tagged.iter().all(|&i| s.key[i] != Kind::Assassin), "seed {seed}: {word} points at the assassin");
        if n >= 2 { multi += 1; }
    }
    assert!(multi > 150, "bots usually link two or more words ({multi}/300)");
}

#[test]
fn bot_guessers_follow_the_clue() {
    let mut s = dealt(14);
    let t = s.turn;
    let sp = spy(&s, t);
    let a = WordSpies::bot(&mut s, &sp).unwrap();
    WordSpies::action(&mut s, &sp, a);
    let clue = s.clue.clone().unwrap().word;
    let g = guesser(&s, t);
    let Some(Action::Vote { card }) = WordSpies::bot(&mut s, &g) else { panic!("bot should vote") };
    assert!(tags_of(&s.words[card as usize]).contains(&clue.as_str()));
    // The other team's bots and the spymaster wait.
    let other = guesser(&s, 1 - t);
    assert!(WordSpies::bot(&mut s, &other).is_none());
    assert!(WordSpies::bot(&mut s, &sp).is_none());
}

#[test]
fn bot_guessers_go_along_with_teammates() {
    let mut s = WordSpies::setup(&players(6), 15);
    act!(&mut s, "a", json!({"type": "start"}));
    let t = s.turn;
    give_clue(&mut s, 2);
    let g = s.teams[t as usize].guessers();
    act!(&mut s, &g[0], json!({"type": "vote", "card": 3}));
    let a = WordSpies::bot(&mut s, &g[1]);
    assert!(matches!(a, Some(Action::Vote { card: 3 })), "{a:?}");
}

#[test]
fn bots_guess_human_clues_cautiously() {
    let mut s = dealt(16);
    let t = s.turn;
    give_clue(&mut s, 3); // a nonsense word the bots cannot place
    let g = guesser(&s, t);
    let a = WordSpies::bot(&mut s, &g).unwrap();
    WordSpies::action(&mut s, &g, a);
    if s.phase == Phase::Guess && s.turn == t {
        // After its one careful guess it ends the turn.
        assert!(matches!(WordSpies::bot(&mut s, &g), Some(Action::Vote { card: PASS })));
    }
    // A known word links by its associations: "ocean" fits sea words.
    assert!(fit("shark", "ocean") > 0);
    assert!(fit("whale", "sea") >= 10);
    assert_eq!(fit("piano", "zzyzx"), 0);
}

#[test]
fn bots_play_whole_games() {
    let mut wins = [0; 2];
    let mut assassins = 0;
    for seed in 0..60 {
        for n in [4, 5, 8] {
            let mut s = WordSpies::setup(&bots(n), seed);
            let pids = s.order.clone();
            let steps = bot_playout::<WordSpies>(&mut s, &pids, 2000);
            assert_eq!(s.phase, Phase::Over, "seed {seed} n {n} after {steps} steps");
            wins[s.winner.unwrap() as usize] += 1;
            if s.end == Some(End::Assassin) { assassins += 1; }
        }
    }
    assert!(wins[0] > 0 && wins[1] > 0);
    assert!(assassins < 180 / 4, "bots rarely hit the assassin ({assassins}/180)");
}

#[test]
fn bots_wait_for_humans_to_start() {
    let mut ps = bots(4);
    ps[0].bot = false;
    let mut s = WordSpies::setup(&ps, 1);
    let json = serde_json::to_string(&s).unwrap();
    for p in ["b", "c", "d"] {
        assert!(json_bot_step::<WordSpies>(&json, p).unwrap().is_none());
    }
    act!(&mut s, "a", json!({"type": "start"}));
    let pids = s.order.clone();
    // One human (a, blue spymaster) plus bots: the bots play when it is their turn.
    let t = s.turn;
    if t == 0 {
        give_clue(&mut s, 2);
    }
    bot_playout::<WordSpies>(&mut s, &pids[1..], 50);
    assert!(s.phase == Phase::Over || (s.turn == 0 && s.phase == Phase::Clue), "waits for the human spymaster");
}

#[test]
fn json_bridge_round_trip() {
    let st = json_setup::<WordSpies>(r#"[{"pid":"a","name":"A"},{"pid":"b"},{"pid":"c"},{"pid":"d","bot":true}]"#, 9).unwrap();
    let st = json_action::<WordSpies>(&st, "a", r#"{"type":"start"}"#).unwrap();
    assert!(json_action::<WordSpies>(&st, "a", r#"{"type":"nonsense"}"#).is_err());
    let s: State = serde_json::from_str(&st).unwrap();
    assert_eq!(serde_json::to_string(&s).unwrap(), st);
    let pv: Value = serde_json::from_str(&json_public_view::<WordSpies>(&st).unwrap()).unwrap();
    assert_eq!(pv["phase"], "clue");
    assert_eq!(pv["cards"].as_array().unwrap().len(), 25);
    let me: Value = serde_json::from_str(&json_private_view::<WordSpies>(&st, "a").unwrap()).unwrap();
    assert_eq!(me["role"], "spymaster");
    assert_eq!(me["key"].as_array().unwrap().len(), 25);
}
