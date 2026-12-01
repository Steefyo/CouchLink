use super::*;
use couchlink_core::{bot_playout, json_action, json_bot_step, json_private_view, json_public_view, json_setup, players};
use serde_json::{json, Value};

fn act_on(s: &mut State, pid: &str, a: Value) {
    Codenames::action(s, pid, serde_json::from_value(a).unwrap());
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
    let mut s = Codenames::setup(&players(4), seed);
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
        let s = Codenames::setup(&players(n), 1);
        let (a, b) = (s.teams[0].members.len(), s.teams[1].members.len());
        assert!(a.abs_diff(b) <= 1 && a + b == n);
        assert!(s.teams.iter().all(|t| t.spy.as_ref().is_some_and(|x| t.members.contains(x))));
        assert_eq!(s.phase, Phase::Teams);
        assert!(s.can_start());
    }
}

#[test]
fn swapping_teams_and_spymasters() {
    let mut s = Codenames::setup(&players(4), 1);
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
    let mut s = Codenames::setup(&players(6), 8); // blue a c e, orange b d f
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
    let pv = serde_json::to_value(Codenames::public_view(&s)).unwrap();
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
        let v = serde_json::to_value(Codenames::public_view(&s)).unwrap();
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
            let p = serde_json::to_value(Codenames::private_view(&s, &pid)).unwrap();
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
        let p = serde_json::to_value(Codenames::private_view(&s, &spy(&s, t))).unwrap();
        assert_eq!(p["role"], "spymaster");
        assert_eq!(p["key"].as_array().unwrap().len(), 25);
        assert_eq!(p["team"], t);
    }
    let g = serde_json::to_value(Codenames::private_view(&s, &guesser(&s, 0))).unwrap();
    assert_eq!(g["role"], "guesser");
    let spect = serde_json::to_value(Codenames::private_view(&s, "zz")).unwrap();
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
    let a = Codenames::bot(&mut s, &sp).unwrap();
    Codenames::action(&mut s, &sp, a);
    let clue = s.clue.clone().unwrap().word;
    let g = guesser(&s, t);
    let Some(Action::Vote { card }) = Codenames::bot(&mut s, &g) else { panic!("bot should vote") };
    assert!(tags_of(&s.words[card as usize]).contains(&clue.as_str()));
    // The other team's bots and the spymaster wait.
    let other = guesser(&s, 1 - t);
    assert!(Codenames::bot(&mut s, &other).is_none());
    assert!(Codenames::bot(&mut s, &sp).is_none());
}

#[test]
fn bot_guessers_go_along_with_teammates() {
    let mut s = Codenames::setup(&players(6), 15);
    act!(&mut s, "a", json!({"type": "start"}));
    let t = s.turn;
    give_clue(&mut s, 2);
    let g = s.teams[t as usize].guessers();
    act!(&mut s, &g[0], json!({"type": "vote", "card": 3}));
    let a = Codenames::bot(&mut s, &g[1]);
    assert!(matches!(a, Some(Action::Vote { card: 3 })), "{a:?}");
}

#[test]
fn bots_guess_human_clues_cautiously() {
    let mut s = dealt(16);
    let t = s.turn;
    give_clue(&mut s, 3); // a nonsense word the bots cannot place
    let g = guesser(&s, t);
    let a = Codenames::bot(&mut s, &g).unwrap();
    Codenames::action(&mut s, &g, a);
    if s.phase == Phase::Guess && s.turn == t {
        // After its one careful guess it ends the turn.
        assert!(matches!(Codenames::bot(&mut s, &g), Some(Action::Vote { card: PASS })));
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
            let mut s = Codenames::setup(&bots(n), seed);
            let pids = s.order.clone();
            let steps = bot_playout::<Codenames>(&mut s, &pids, 2000);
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
    let mut s = Codenames::setup(&ps, 1);
    let json = serde_json::to_string(&s).unwrap();
    for p in ["b", "c", "d"] {
        assert!(json_bot_step::<Codenames>(&json, p).unwrap().is_none());
    }
    act!(&mut s, "a", json!({"type": "start"}));
    let pids = s.order.clone();
    // One human (a, blue spymaster) plus bots: the bots play when it is their turn.
    let t = s.turn;
    if t == 0 {
        give_clue(&mut s, 2);
    }
    bot_playout::<Codenames>(&mut s, &pids[1..], 50);
    assert!(s.phase == Phase::Over || (s.turn == 0 && s.phase == Phase::Clue), "waits for the human spymaster");
}

#[test]
fn json_bridge_round_trip() {
    let st = json_setup::<Codenames>(r#"[{"pid":"a","name":"A"},{"pid":"b"},{"pid":"c"},{"pid":"d","bot":true}]"#, 9).unwrap();
    let st = json_action::<Codenames>(&st, "a", r#"{"type":"start"}"#).unwrap();
    assert!(json_action::<Codenames>(&st, "a", r#"{"type":"nonsense"}"#).is_err());
    let s: State = serde_json::from_str(&st).unwrap();
    assert_eq!(serde_json::to_string(&s).unwrap(), st);
    let pv: Value = serde_json::from_str(&json_public_view::<Codenames>(&st).unwrap()).unwrap();
    assert_eq!(pv["phase"], "clue");
    assert_eq!(pv["cards"].as_array().unwrap().len(), 25);
    let me: Value = serde_json::from_str(&json_private_view::<Codenames>(&st, "a").unwrap()).unwrap();
    assert_eq!(me["role"], "spymaster");
    assert_eq!(me["key"].as_array().unwrap().len(), 25);
}

// ------------------------------------------------------------- word lists

/// 30 words the built-in list does not know, so they have no tags.
const THIRTY: &str = "pikachu, gandalf, zeppelin, origami, kimono, tsunami, yeti, sudoku, karaoke, bonsai,
haiku, wasabi, tofu, emoji, avocado, burrito, nacho, pretzel, dumpling, croissant,
macaron, espresso, lasagna, falafel, quinoa, kombucha, tiramisu, meringue, nougat, ninja";

fn thirty() -> Vec<String> {
    parse_word_list(THIRTY).0
}

fn set_list(s: &mut State, pid: &str, mode: &str, text: &str) {
    act!(s, pid, json!({"type": "words", "mode": mode, "text": text}));
}

#[test]
fn the_test_list_is_unknown_to_the_bots() {
    let w = thirty();
    assert_eq!(w.len(), 30);
    assert!(w.iter().all(|x| entry(x).is_none() && tags_of(x).is_empty()), "pick words without tags");
}

#[test]
fn parsing_word_lists() {
    let (ok, bad) = parse_word_list("  Apple, banana ,CHERRY\napple\n\nBanana; date ");
    assert_eq!(ok, ["apple", "banana", "cherry", "date"], "trimmed, lower case, duplicates gone");
    assert!(bad.is_empty());
    // Without commas or new lines, spaces separate.
    assert_eq!(parse_word_list("ice cream  hot\tdog").0, ["ice", "cream", "hot", "dog"]);
    // With them, short phrases and hyphens are fine; inner spaces collapse.
    assert_eq!(parse_word_list("ice   cream, hot dog, t-rex, Crème Brûlée").0, ["ice cream", "hot dog", "t-rex", "crème brûlée"]);
    let (ok, bad) = parse_word_list("ok, a, r2d2, rock'n'roll, -dash, dash-, two  -  hyphen, double--dash, abcdefghijklmnopqrstu, abcdefghijklmnopqrst, x y");
    assert_eq!(ok, ["ok", "abcdefghijklmnopqrst", "x y"]);
    assert_eq!(bad.len(), 8, "{bad:?}");
    assert!(parse_word_list("").0.is_empty());
    assert!(parse_word_list(" , ,\n ").1.is_empty(), "empty entries are not errors");
    // Long pastes are capped.
    let letter = |n: usize| (b'a' + (n % 26) as u8) as char;
    let many: Vec<String> = (0..1000).map(|i| [letter(i / 676), letter(i / 26), letter(i)].iter().collect()).collect();
    assert_eq!(parse_word_list(&many.join(",")).0.len(), MAX_CUSTOM);
    for w in ["ab", "ice cream", "t-rex", "über"] {
        assert!(word_ok(w), "{w}");
    }
    for w in ["a", "", "ice  cream", " ice", "t-", "a1", "o'clock"] {
        assert!(!word_ok(w), "{w}");
    }
}

#[test]
fn list_modes_and_the_minimum() {
    let mut s = Codenames::setup(&players(4), 21);
    assert_eq!(s.mode, ListMode::Builtin);
    let w = thirty();
    // Mine needs 25 good words: 24 is not enough, and bad entries do not count.
    let short = w[..24].join(", ") + ", r2d2, x";
    set_list(&mut s, "c", "mine", &short);
    assert_eq!(s.mode, ListMode::Builtin);
    assert!(s.custom.is_empty());
    set_list(&mut s, "c", "mine", &(w[..25].join(", ") + ", r2d2"));
    assert_eq!(s.mode, ListMode::Mine);
    assert_eq!(s.custom.len(), 25);
    assert_eq!(s.skipped, 1);
    assert_eq!(s.list_by.as_deref(), Some("c"));
    // Mix needs one word.
    set_list(&mut s, "d", "mix", " ,, ");
    assert_eq!(s.mode, ListMode::Mine, "unchanged");
    set_list(&mut s, "d", "mix", "pikachu");
    assert_eq!(s.mode, ListMode::Mix);
    assert_eq!(s.custom, ["pikachu"]);
    assert_eq!(s.list_size(), words().len() + 1);
    // Built-in forgets the pasted words.
    set_list(&mut s, "a", "builtin", THIRTY);
    assert_eq!(s.mode, ListMode::Builtin);
    assert!(s.custom.is_empty() && s.list_by.is_none());
    // Unseated pids, unknown modes and later phases do nothing.
    set_list(&mut s, "zz", "mine", THIRTY);
    assert_eq!(s.mode, ListMode::Builtin);
    assert!(serde_json::from_value::<Action>(json!({"type": "words", "mode": "theirs", "text": THIRTY})).is_err());
    act!(&mut s, "a", json!({"type": "start"}));
    set_list(&mut s, "a", "mine", THIRTY);
    assert_eq!(s.mode, ListMode::Builtin);
}


#[test]
fn mine_deals_only_my_words_and_rematch_keeps_the_list() {
    let w = thirty();
    for seed in 0..30 {
        let mut s = Codenames::setup(&players(4), seed);
        set_list(&mut s, "b", "mine", THIRTY);
        act!(&mut s, "a", json!({"type": "start"}));
        assert_eq!(s.words.len(), CARDS);
        assert!(s.words.iter().all(|x| w.contains(x)), "seed {seed}: {:?}", s.words);
        let mut u = s.words.clone();
        u.sort();
        u.dedup();
        assert_eq!(u.len(), CARDS);
        // End the round and rematch: same list, the 5 unused words come in.
        let a = cards_of(&s, Kind::Assassin)[0];
        give_clue(&mut s, 1);
        vote(&mut s, a);
        let old = s.words.clone();
        act!(&mut s, "a", json!({"type": "rematch"}));
        assert_eq!(s.mode, ListMode::Mine);
        assert!(s.words.iter().all(|x| w.contains(x)));
        let fresh: Vec<&String> = w.iter().filter(|x| !old.contains(x)).collect();
        assert!(fresh.iter().all(|x| s.words.contains(x)), "seed {seed}: unused words come first");
        // Regroup keeps it too.
        give_clue(&mut s, 1);
        let a = cards_of(&s, Kind::Assassin)[0];
        vote(&mut s, a);
        act!(&mut s, "a", json!({"type": "regroup"}));
        assert_eq!(s.mode, ListMode::Mine);
        assert_eq!(s.custom.len(), 30);
    }
}

#[test]
fn exactly_25_words_deal_again_after_a_rematch() {
    let w = thirty();
    let mut s = Codenames::setup(&players(4), 3);
    set_list(&mut s, "a", "mine", &w[..25].join(" "));
    act!(&mut s, "a", json!({"type": "start"}));
    let a = cards_of(&s, Kind::Assassin)[0];
    give_clue(&mut s, 1);
    vote(&mut s, a);
    act!(&mut s, "a", json!({"type": "rematch"}));
    let mut got = s.words.clone();
    got.sort();
    let mut want = w[..25].to_vec();
    want.sort();
    assert_eq!(got, want);
}

#[test]
fn mix_deals_from_both() {
    let w = thirty();
    for seed in 0..30 {
        let mut s = Codenames::setup(&players(4), seed);
        set_list(&mut s, "a", "mix", THIRTY);
        act!(&mut s, "a", json!({"type": "start"}));
        let mine = s.words.iter().filter(|x| w.contains(x)).count();
        assert_eq!(mine, MIX_CUSTOM, "seed {seed}");
        assert!(s.words.iter().filter(|x| !w.contains(x)).all(|x| entry(x).is_some()), "the rest is built-in");
        let mut u = s.words.clone();
        u.sort();
        u.dedup();
        assert_eq!(u.len(), CARDS);
    }
    // A few words: all of them, plus built-in ones; a custom word that is
    // also built-in is not dealt twice.
    let mut s = Codenames::setup(&players(4), 4);
    set_list(&mut s, "a", "mix", "pikachu, Apple, gandalf");
    act!(&mut s, "a", json!({"type": "start"}));
    for x in ["pikachu", "apple", "gandalf"] {
        assert_eq!(s.words.iter().filter(|y| *y == x).count(), 1, "{x}");
    }
    // Built-in never deals custom words.
    let mut s = Codenames::setup(&players(4), 5);
    set_list(&mut s, "a", "builtin", THIRTY);
    act!(&mut s, "a", json!({"type": "start"}));
    assert!(s.words.iter().all(|x| entry(x).is_some()));
}

#[test]
fn nobody_sees_the_list_before_the_deal() {
    let mut s = Codenames::setup(&players(4), 6);
    set_list(&mut s, "b", "mine", THIRTY);
    let pv = serde_json::to_value(Codenames::public_view(&s)).unwrap();
    assert_eq!(pv["list"]["mode"], "mine");
    assert_eq!(pv["list"]["size"], 30);
    assert_eq!(pv["list"]["custom"], 30);
    assert_eq!(pv["list"]["by"], "b");
    let mut texts = vec![pv.to_string()];
    for p in ["a", "b", "c", "d", "zz"] {
        texts.push(serde_json::to_value(Codenames::private_view(&s, p)).unwrap().to_string());
    }
    for t in &texts {
        for x in thirty() {
            assert!(!t.contains(&x), "{x} leaked: {t}");
        }
    }
    // Once dealt, the main screen shows the 25 on the board and still not the other 5.
    act!(&mut s, "a", json!({"type": "start"}));
    let t = serde_json::to_value(Codenames::public_view(&s)).unwrap().to_string();
    let shown = thirty().into_iter().filter(|x| t.contains(&format!("\"{x}\""))).count();
    assert_eq!(shown, CARDS);
}

#[test]
fn clues_against_custom_words() {
    let board: Vec<String> = ["ice cream", "t-rex", "pikachu", "crème brûlée", "ox"].iter().map(|s| s.to_string()).collect();
    for bad in ["cream", "creams", "Ice", "icecream", "rex", "trex", "pikachus", "pika", "crème", "box", "ox"] {
        assert!(clue_problem(bad, &board).is_some(), "{bad}");
    }
    for ok in ["dessert", "dinosaur", "pokemon", "custard", "brulee"] {
        assert_eq!(clue_problem(ok, &board), None, "{ok}");
    }
    // In a game: a dealt custom phrase blocks its parts.
    let mut s = Codenames::setup(&players(4), 7);
    let list: Vec<String> = thirty()[..24].iter().cloned().chain(["ice cream".to_string()]).collect();
    set_list(&mut s, "a", "mine", &list.join(", "));
    act!(&mut s, "a", json!({"type": "start"}));
    let t = s.turn;
    act!(&mut s, &spy(&s, t), json!({"type": "clue", "word": "cream", "number": 1}));
    assert_eq!(s.phase, Phase::Clue);
    act!(&mut s, &spy(&s, t), json!({"type": "clue", "word": "dessert", "number": 1}));
    assert_eq!(s.phase, Phase::Guess);
}

#[test]
fn bot_clues_on_a_custom_board_are_legal_and_avoid_the_assassin() {
    let mut stems = 0;
    for seed in 0..100 {
        let mut s = Codenames::setup(&players(4), seed);
        set_list(&mut s, "a", "mine", THIRTY);
        act!(&mut s, "a", json!({"type": "start"}));
        let t = s.turn;
        let (word, n) = bot_clue(&mut s, t);
        let board = s.unrevealed();
        assert!(clue_problem(&word, &board).is_none(), "seed {seed}: {word}");
        assert!((1..=MAX_NUMBER).contains(&n));
        let open: Vec<usize> = (0..CARDS).collect();
        let fs: Vec<(u32, usize)> = open.iter().map(|&i| (fit(&s.words[i], &word), i)).collect();
        let top = fs.iter().map(|x| x.0).max().unwrap();
        if top > 0 {
            stems += 1;
            // The best fit is the team's own word, and never the assassin.
            assert!(fs.iter().filter(|x| x.0 == top).all(|x| s.key[x.1] == Kind::team(t)), "seed {seed}: {word}");
        }
        let a = cards_of(&s, Kind::Assassin)[0];
        assert_eq!(fit(&s.words[a], &word), 0, "seed {seed}: {word} points at the assassin");
    }
    assert!(stems > 80, "the bot usually finds a clue that points somewhere ({stems}/100)");
}

#[test]
fn bot_guessers_follow_a_stem_clue() {
    let mut s = Codenames::setup(&players(4), 8);
    set_list(&mut s, "a", "mine", THIRTY);
    act!(&mut s, "a", json!({"type": "start"}));
    let t = s.turn;
    let sp = spy(&s, t);
    let a = Codenames::bot(&mut s, &sp).unwrap();
    Codenames::action(&mut s, &sp, a);
    let clue = s.clue.clone().unwrap();
    let g = guesser(&s, t);
    let Some(Action::Vote { card }) = Codenames::bot(&mut s, &g) else { panic!("bot should vote") };
    assert!(fit(&s.words[card as usize], &clue.word) > 0, "{} for {}", s.words[card as usize], clue.word);
    assert_eq!(s.key[card as usize], Kind::team(t));
}

#[test]
fn bots_finish_games_with_custom_lists() {
    let mut assassins = 0;
    let mut games = 0;
    for seed in 0..20 {
        for (n, mode) in [(4, "mine"), (5, "mix"), (8, "mine")] {
            let mut s = Codenames::setup(&bots(n), seed);
            set_list(&mut s, "a", mode, THIRTY);
            assert_eq!(s.mode, if mode == "mine" { ListMode::Mine } else { ListMode::Mix });
            let pids = s.order.clone();
            let steps = bot_playout::<Codenames>(&mut s, &pids, 3000);
            assert_eq!(s.phase, Phase::Over, "seed {seed} n {n} {mode} after {steps} steps");
            if mode == "mine" {
                assert!(s.words.iter().all(|w| thirty().contains(w)));
            }
            games += 1;
            if s.end == Some(End::Assassin) { assassins += 1; }
        }
    }
    assert!(assassins * 3 < games, "bots mostly avoid the assassin even with custom words ({assassins}/{games})");
}


// ------------------------------------------------------------------ packs

#[test]
fn every_pack_parses_with_no_duplicates() {
    let files = couchlink_content::pack_list(PACKS_JSON).unwrap();
    assert_eq!(files, PACK_FILES.iter().map(|f| f.0).collect::<Vec<_>>());
    let all: Vec<Pack> = couchlink_content::parse_all(PACK_FILES).unwrap();
    assert_eq!(all.len(), packs().len(), "every pack loads");
    for p in &all {
        assert!(p.words.len() >= CARDS, "{} deals a board on its own", p.id);
        let dup = couchlink_content::duplicates(p.words.iter().map(|w| w.word.as_str()));
        assert!(dup.is_empty(), "{}: duplicates {dup:?}", p.id);
        for w in &p.words {
            assert!(!w.word.is_empty() && w.word.chars().all(|c| c.is_ascii_lowercase()), "{}: {:?}", p.id, w.word);
            assert!((2..=4).contains(&w.tags.len()), "{}: {} has {} tags", p.id, w.word, w.tags.len());
        }
    }
}

/// The word list as it was before it moved to content/codenames: the
/// default packs deal from exactly the same words in the same order.
#[test]
fn default_packs_are_the_old_list() {
    let counts: Vec<(&str, usize)> = packs().iter().map(|p| (p.id.as_str(), p.words.len())).collect();
    assert_eq!(counts, vec![("base", 553)]);
    assert_eq!(default_packs(), vec!["base".to_string()]);
    let all: Vec<&str> = words().iter().map(|e| e.word).collect();
    assert_eq!(pool(&default_packs()), all);
    assert_eq!((words()[0].word, words()[0].tags.clone()), ("dog", vec!["pet", "animal", "bone"]));
    let s = Codenames::setup(&players(4), 1);
    assert_eq!(s.packs, default_packs());
    assert_eq!(s.list_size(), 553);
}

#[test]
fn pack_toggles() {
    let mut s = Codenames::setup(&players(4), 3);
    let base = default_packs();
    act!(&mut s, "b", json!({"type": "packs", "ids": []}));
    assert_eq!(s.packs, base, "at least one pack stays on");
    act!(&mut s, "b", json!({"type": "packs", "ids": ["nope"]}));
    assert_eq!(s.packs, base, "unknown packs change nothing");
    act!(&mut s, "zz", json!({"type": "packs", "ids": ["base"]}));
    act!(&mut s, "c", json!({"type": "packs", "ids": ["nope", "base", "base"]}));
    assert_eq!(s.packs, base, "known packs once, in display order");
    let v = Codenames::public_view(&s);
    assert_eq!(v.packs.len(), packs().len());
    assert!(v.packs.iter().all(|p| p.on == base.contains(&p.id) && p.count > 0));
    // Mix: the packs on plus the room's words; Mine ignores the packs.
    act!(&mut s, "a", json!({"type": "words", "mode": "mix", "text": "pikachu"}));
    assert_eq!(s.list_size(), pool(&s.packs).len() + 1);
    let thirty: Vec<String> = (0..30).map(|i| format!("word{}", "abcdefghijklmnopqrstuvwxyz".chars().nth(i % 26).unwrap()).repeat(1 + i / 26)).collect();
    act!(&mut s, "a", json!({"type": "words", "mode": "mine", "text": thirty.join(", ")}));
    assert_eq!(s.mode, ListMode::Mine);
    assert_eq!(s.list_size(), s.custom.len());
    // Only before the round.
    act!(&mut s, "a", json!({"type": "start"}));
    assert_eq!(s.phase, Phase::Clue);
    let seq = s.packs.clone();
    act!(&mut s, "a", json!({"type": "packs", "ids": []}));
    assert_eq!(s.packs, seq);
    assert!(serde_json::to_string(&Codenames::public_view(&s)).unwrap().contains("\"packs\""));
}
