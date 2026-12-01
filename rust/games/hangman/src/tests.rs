use super::*;
use couchlink_core::{bot_playout, json_action, json_bot_step, json_private_view, json_public_view, json_setup, players};
use serde_json::{json, Value};
use std::collections::BTreeSet;

fn act(s: &mut State, pid: &str, a: Value) {
    Hangman::action(s, pid, serde_json::from_value(a).unwrap());
}

fn dump(s: &State) -> String {
    serde_json::to_string(s).unwrap()
}

fn fresh(n: usize) -> State {
    Hangman::setup(&players(n), 42)
}

/// Started, with the setter `a` having set `word`; `b` guesses first.
fn with_word(n: usize, word: &str) -> State {
    let mut s = fresh(n);
    act(&mut s, "a", json!({"type": "start"}));
    assert_eq!(s.phase, Phase::Set);
    assert_eq!(s.setter.as_deref(), Some("a"));
    act(&mut s, "a", json!({"type": "set", "text": word}));
    assert_eq!(s.phase, Phase::Guess);
    s
}

fn letter(s: &mut State, pid: &str, l: &str) {
    act(s, pid, json!({"type": "letter", "letter": l}));
}

fn bots(n: usize) -> Vec<Player> {
    let mut ps = players(n);
    for p in &mut ps {
        p.bot = true;
    }
    ps
}

// ------------------------------------------------------------------ list

#[test]
fn word_list_is_sane() {
    assert!(total() >= 600, "only {} words", total());
    let mut seen = BTreeSet::new();
    for c in categories() {
        assert!(c.words.len() >= 45, "{} has only {} words", c.name, c.words.len());
        for w in &c.words {
            let n = normalize(w).unwrap_or_else(|e| panic!("{w:?}: {e}"));
            assert_eq!(n, w.to_uppercase(), "{w:?} is not clean (lower case, single spaces)");
            assert!(seen.insert(n.clone()), "duplicate {w:?}");
        }
    }
    let (c, w) = entry(total() - 1);
    assert_eq!((c, w), (categories().len() - 1, categories().last().unwrap().words.last().unwrap().as_str()));
}

#[test]
fn normalize_checks_typed_words() {
    assert_eq!(normalize("  hot   air balloon "), Ok("HOT AIR BALLOON".into()));
    assert_eq!(normalize("Cat"), Ok("CAT".into()));
    assert!(normalize("ab").is_err());
    assert!(normalize("a b").is_err(), "three letters, not three characters");
    assert!(normalize("rock'n'roll").is_err());
    assert!(normalize("café").is_err());
    assert!(normalize("abc1").is_err());
    assert!(normalize(&"a".repeat(31)).is_err());
    assert!(normalize(&"a".repeat(30)).is_ok());
}

// ----------------------------------------------------------------- setup

#[test]
fn setup_config_and_start() {
    let mut s = fresh(3);
    assert_eq!(s.phase, Phase::Setup);
    act(&mut s, "b", json!({"type": "config", "laps": 2}));
    assert_eq!(s.laps, 1, "only the host configures");
    act(&mut s, "a", json!({"type": "config", "laps": 7}));
    assert_eq!(s.laps, 1, "only offered lap counts");
    act(&mut s, "a", json!({"type": "config", "laps": 2}));
    assert_eq!((s.laps, s.rounds()), (2, 6));
    act(&mut s, "b", json!({"type": "start"}));
    assert_eq!(s.phase, Phase::Setup, "only the host starts");
    act(&mut s, "a", json!({"type": "start"}));
    assert_eq!(s.phase, Phase::Set);
    assert_eq!(s.setter.as_deref(), Some("a"));
    assert_eq!(s.order[s.turn], "b", "the player after the setter guesses first");
    act(&mut s, "a", json!({"type": "config", "laps": 3}));
    assert_eq!(s.laps, 2, "no config after the start");
}

#[test]
fn only_the_setter_sets_and_bad_words_are_refused() {
    let mut s = fresh(3);
    act(&mut s, "a", json!({"type": "start"}));
    let before = dump(&s);
    act(&mut s, "b", json!({"type": "set", "text": "castle"}));
    act(&mut s, "b", json!({"type": "random"}));
    act(&mut s, "a", json!({"type": "set", "text": "no"}));
    act(&mut s, "a", json!({"type": "set", "text": "hello world!"}));
    act(&mut s, "a", json!({"type": "letter", "letter": "e"}));
    assert_eq!(dump(&s), before, "illegal actions change nothing");
    act(&mut s, "a", json!({"type": "set", "text": " sand  castle "}));
    assert_eq!(s.secret, Some(Secret { text: "SAND CASTLE".into(), cat: None, own: false, label: None }));
    assert_eq!(s.phase, Phase::Guess);
}

#[test]
fn random_words_come_from_the_list_with_their_category() {
    let mut s = fresh(2);
    act(&mut s, "a", json!({"type": "start"}));
    act(&mut s, "a", json!({"type": "random"}));
    let sec = s.secret.clone().unwrap();
    let cat = sec.cat.unwrap();
    assert!(categories()[cat].words.iter().any(|w| w.to_uppercase() == sec.text));
    let v = Hangman::public_view(&s);
    assert_eq!(v.hint.as_deref(), Some(categories()[cat].name.as_str()));
    assert!(!v.custom);
}

#[test]
fn solo_has_no_setter_and_the_tv_picks() {
    let mut s = fresh(1);
    act(&mut s, "a", json!({"type": "config", "laps": 2}));
    assert_eq!(s.rounds(), 10);
    act(&mut s, "a", json!({"type": "start"}));
    assert_eq!(s.phase, Phase::Guess);
    assert_eq!(s.setter, None);
    assert!(s.secret.as_ref().unwrap().cat.is_some());
    assert_eq!(s.guesser(), Some("a"));
    let p = Hangman::private_view(&s, "a");
    assert!(p.mine.as_ref().unwrap().secret.is_none(), "the solo player doesn't see the word");
}

// -------------------------------------------------------------- guessing

#[test]
fn letters_score_per_place_and_turns_rotate_past_the_setter() {
    let mut s = with_word(3, "banana");
    assert_eq!(s.guesser(), Some("b"));
    letter(&mut s, "c", "a");
    assert!(s.guessed.is_empty(), "out of turn");
    letter(&mut s, "a", "a");
    assert!(s.guessed.is_empty(), "the setter doesn't guess");
    letter(&mut s, "b", "a");
    assert_eq!(s.scores["b"].points, 3 * LETTER_POINTS);
    assert_eq!(s.last.as_ref().unwrap().count, 3);
    assert_eq!(s.guesser(), Some("c"));
    letter(&mut s, "c", "z");
    assert_eq!(s.wrong, 1);
    assert_eq!(s.last.as_ref().unwrap().kind, Kind::Miss);
    assert_eq!(s.guesser(), Some("b"), "skips the setter");
    let before = dump(&s);
    letter(&mut s, "b", "A");
    letter(&mut s, "b", "1");
    assert_eq!(dump(&s), before, "used letters and non-letters change nothing");
    let v = Hangman::public_view(&s);
    assert_eq!(v.slots, vec![None, Some('A'), None, Some('A'), None, Some('A')]);
    assert_eq!((v.hits.clone(), v.misses.clone()), (vec!['A'], vec!['Z']));
}

#[test]
fn the_last_letter_finishes_the_word() {
    let mut s = with_word(2, "abba");
    letter(&mut s, "b", "a");
    letter(&mut s, "b", "b");
    assert_eq!(s.phase, Phase::Reveal);
    assert_eq!(s.outcome, Some(Outcome::Solved { pid: "b".into() }));
    assert_eq!(s.scores["b"].points, 4 * LETTER_POINTS);
    assert_eq!(s.scores["b"].solved, 1);
    assert!(s.last.as_ref().unwrap().last);
}

#[test]
fn solving_scores_a_bonus_for_hidden_letters() {
    let mut s = with_word(3, "hot air balloon");
    letter(&mut s, "b", "o");
    act(&mut s, "c", json!({"type": "solve", "text": "hot air  BALLOON"}));
    assert_eq!(s.phase, Phase::Reveal);
    // 13 letters, 3 of them O.
    assert_eq!(s.scores["c"].points, SOLVE_BONUS + 10 * LETTER_POINTS);
    assert_eq!(s.outcome, Some(Outcome::Solved { pid: "c".into() }));
    assert_eq!(Hangman::public_view(&s).word.as_deref(), Some("HOT AIR BALLOON"));
}

#[test]
fn a_wrong_solve_costs_a_life_and_cannot_be_repeated() {
    let mut s = with_word(3, "castle");
    act(&mut s, "b", json!({"type": "solve", "text": "cattle"}));
    assert_eq!(s.wrong, 1);
    assert_eq!(s.attempts, vec![Attempt { pid: "b".into(), text: "CATTLE".into() }]);
    assert_eq!(s.last.as_ref().unwrap().kind, Kind::Wrong);
    assert_eq!(s.guesser(), Some("c"));
    let before = dump(&s);
    act(&mut s, "c", json!({"type": "solve", "text": "Cattle"}));
    act(&mut s, "c", json!({"type": "solve", "text": "x"}));
    assert_eq!(dump(&s), before);
}

#[test]
fn seven_wrong_guesses_and_the_setter_scores() {
    let mut s = with_word(2, "jump");
    for l in ["a", "b", "c", "d", "e", "f"] {
        letter(&mut s, "b", l);
    }
    assert_eq!((s.phase, s.wrong), (Phase::Guess, 6));
    act(&mut s, "b", json!({"type": "solve", "text": "bump"}));
    assert_eq!(s.phase, Phase::Reveal);
    assert_eq!(s.outcome, Some(Outcome::Away));
    assert_eq!(s.scores["a"].points, SETTER_POINTS);
    assert_eq!(s.scores["a"].gain, SETTER_POINTS);
    letter(&mut s, "b", "j");
    assert_eq!(s.guessed.len(), 6, "no guessing after the round");
}

#[test]
fn rounds_rotate_the_setter_then_the_game_ends_and_rematches() {
    let mut s = fresh(3);
    act(&mut s, "a", json!({"type": "start"}));
    let mut setters = vec![];
    for r in 0..3 {
        let setter = s.setter.clone().unwrap();
        setters.push(setter.clone());
        act(&mut s, &setter, json!({"type": "set", "text": "zz top"}));
        // Wrong letters until the balloon floats away.
        for l in "ABCDEFG".chars() {
            let g = s.guesser().unwrap().to_string();
            assert_ne!(g, setter);
            act(&mut s, &g, json!({"type": "letter", "letter": l}));
        }
        assert_eq!(s.phase, Phase::Reveal);
        act(&mut s, "b", json!({"type": "next", "round": r + 5}));
        assert_eq!(s.phase, Phase::Reveal, "a stale next changes nothing");
        act(&mut s, "b", json!({"type": "next", "round": r}));
    }
    assert_eq!(setters, ["a", "b", "c"]);
    assert_eq!(s.phase, Phase::Over);
    assert_eq!(s.winners().len(), 3, "everyone scored 100 once");
    act(&mut s, "c", json!({"type": "rematch"}));
    assert_eq!(s.phase, Phase::Setup);
    act(&mut s, "a", json!({"type": "start"}));
    assert_eq!(s.game, 2);
    assert!(s.scores.values().all(|x| x.points == 0));
}

#[test]
fn random_words_do_not_repeat() {
    let mut s = fresh(1);
    act(&mut s, "a", json!({"type": "start"}));
    let mut seen = BTreeSet::new();
    for _ in 0..200 {
        assert!(seen.insert(s.secret.clone().unwrap().text));
        random_secret(&mut s);
    }
}

// ------------------------------------------------------------- hidden info

#[test]
fn only_the_setter_sees_the_secret() {
    let mut s = with_word(3, "quokka jump");
    letter(&mut s, "b", "k");
    let tv = serde_json::to_string(&Hangman::public_view(&s)).unwrap();
    assert!(!tv.contains("QUOKKA") && !tv.contains("JUMP"), "TV leaks the word: {tv}");
    for l in ["Q", "U", "O", "A", "J", "M", "P"] {
        assert!(!tv.contains(&format!("\"{l}\"")), "TV leaks the letter {l}");
    }
    for pid in ["b", "c", "zz"] {
        let p = serde_json::to_string(&Hangman::private_view(&s, pid)).unwrap();
        assert!(!p.contains("QUOKKA"), "{pid} sees the word");
    }
    let a = Hangman::private_view(&s, "a");
    assert_eq!(a.mine.unwrap().secret.as_deref(), Some("QUOKKA JUMP"));
    // A random word's views say nothing about its place in the list either.
    let mut r = fresh(2);
    act(&mut r, "a", json!({"type": "start"}));
    act(&mut r, "a", json!({"type": "random"}));
    let word = r.secret.clone().unwrap().text;
    let tv = serde_json::to_string(&Hangman::public_view(&r)).unwrap();
    assert!(!tv.contains(&word), "TV leaks the random word");
    assert!(!tv.contains("used") && !tv.contains("rng"));
    let pb = serde_json::to_string(&Hangman::private_view(&r, "b")).unwrap();
    assert!(!pb.contains(&word));
}

#[test]
fn spectators_and_flags() {
    let s = with_word(3, "kite");
    let spec = Hangman::private_view(&s, "zz");
    assert!(spec.spectator && spec.mine.is_none());
    let b = Hangman::private_view(&s, "b").mine.unwrap();
    assert!(b.can_guess && !b.is_setter && !b.can_set);
    let c = Hangman::private_view(&s, "c").mine.unwrap();
    assert!(!c.can_guess);
    let a = Hangman::private_view(&s, "a").mine.unwrap();
    assert!(a.is_setter && a.is_host && !a.can_guess);
    let mut s = s;
    act(&mut s, "zz", json!({"type": "letter", "letter": "k"}));
    assert!(s.guessed.is_empty(), "spectators can't play");
}

// ------------------------------------------------------------------- bots

#[test]
fn bots_play_whole_games_for_every_table_size() {
    for n in 1..=8 {
        for seed in 0..4 {
            let mut s = Hangman::setup(&bots(n), seed);
            if seed % 2 == 1 {
                act(&mut s, "a", json!({"type": "config", "laps": 2}));
            }
            let pids = s.order.clone();
            let steps = bot_playout::<Hangman>(&mut s, &pids, 20_000);
            assert_eq!(s.phase, Phase::Over, "{n} bots, seed {seed}: stuck after {steps} steps in {:?}", s.phase);
            assert_eq!(s.round + 1, s.rounds());
            assert!(!s.winners().is_empty());
        }
    }
}

#[test]
fn bots_guess_well_on_list_words() {
    // Solo bot: it should save most balloons on list words.
    let mut solved = 0;
    let mut rounds = 0;
    for seed in 0..10 {
        let mut s = Hangman::setup(&bots(1), seed);
        act(&mut s, "a", json!({"type": "config", "laps": 3}));
        loop {
            let json = serde_json::to_string(&s).unwrap();
            match json_bot_step::<Hangman>(&json, "a").unwrap() {
                Some(next) => s = serde_json::from_str(&next).unwrap(),
                None => break,
            }
            if s.phase == Phase::Reveal {
                rounds += 1;
                if matches!(s.outcome, Some(Outcome::Solved { .. })) {
                    solved += 1;
                }
            }
        }
    }
    assert!(rounds >= 100, "{rounds} rounds");
    eprintln!("solo bot solved {solved} of {rounds}");
    assert!(solved * 10 >= rounds * 6, "bots solved only {solved} of {rounds}");
    assert!(solved < rounds, "bots should lose a balloon now and then");
}

#[test]
fn bot_solves_when_one_candidate_is_left_and_handles_typed_words() {
    let mut s = with_word(2, "xylophone");
    // Reveal every letter but one; only XYLOPHONE fits.
    for l in ["x", "y", "l", "o", "p", "h", "n"] {
        letter(&mut s, "b", l);
    }
    let v = Hangman::public_view(&s);
    assert_eq!(candidates(&v, false, None), vec!["XYLOPHONE".to_string()]);
    match Hangman::bot(&mut s, "b") {
        Some(Action::Solve { text }) => assert_eq!(text, "XYLOPHONE"),
        other => panic!("expected a solve, got {other:?}"),
    }
    // A word that's not on the list: falls back to letter frequency.
    let mut s = with_word(2, "qwrtz");
    for _ in 0..30 {
        let json = dump(&s);
        if s.phase != Phase::Guess {
            break;
        }
        let next = json_bot_step::<Hangman>(&json, "b").unwrap().expect("the bot acts");
        assert_ne!(next, json);
        s = serde_json::from_str(&next).unwrap();
    }
    assert_eq!(s.phase, Phase::Reveal);
}

#[test]
fn bots_do_not_solve_from_the_hint_and_length_alone() {
    // A random word with nothing shown yet: the first move is a letter.
    for seed in 0..40 {
        let mut s = Hangman::setup(&players(2), seed);
        act(&mut s, "a", json!({"type": "start"}));
        act(&mut s, "a", json!({"type": "random"}));
        assert!(matches!(Hangman::bot(&mut s, "b"), Some(Action::Letter { .. })), "seed {seed}");
    }
}

#[test]
fn bots_use_only_public_information() {
    // Two games that differ only in the hidden word give the same bot move
    // when the public views match.
    let mut a = with_word(2, "pear");
    let mut b = with_word(2, "bear");
    letter(&mut a, "b", "e");
    letter(&mut b, "b", "e");
    letter(&mut a, "b", "a");
    letter(&mut b, "b", "a");
    letter(&mut a, "b", "r");
    letter(&mut b, "b", "r");
    assert_eq!(serde_json::to_string(&Hangman::public_view(&a)).unwrap(), serde_json::to_string(&Hangman::public_view(&b)).unwrap());
    let ma = format!("{:?}", Hangman::bot(&mut a, "b"));
    let mb = format!("{:?}", Hangman::bot(&mut b, "b"));
    assert_eq!(ma, mb);
}

#[test]
fn bots_are_idle_when_nothing_is_theirs_and_never_no_op() {
    let mut s = Hangman::setup(&bots(3), 9);
    assert!(Hangman::bot(&mut s, "b").is_none(), "only the host starts");
    assert!(Hangman::bot(&mut s, "zz").is_none());
    act(&mut s, "a", json!({"type": "start"}));
    assert!(Hangman::bot(&mut s, "b").is_none(), "only the setter sets");
    assert!(matches!(Hangman::bot(&mut s, "a"), Some(Action::Random)));
    act(&mut s, "a", json!({"type": "random"}));
    assert!(Hangman::bot(&mut s, "a").is_none(), "the setter doesn't guess");
    assert!(Hangman::bot(&mut s, "c").is_none(), "not c's turn");
    // Every bot step changes the state, all game long.
    let pids = s.order.clone();
    for _ in 0..3000 {
        let mut acted = false;
        for p in &pids {
            let json = dump(&s);
            if let Some(next) = json_bot_step::<Hangman>(&json, p).unwrap() {
                assert_ne!(next, json);
                s = serde_json::from_str(&next).unwrap();
                acted = true;
            } else {
                let mut probe = s.clone();
                if let Some(a) = Hangman::bot(&mut probe, p) {
                    let before = dump(&probe);
                    Hangman::action(&mut probe, p, a);
                    assert_ne!(dump(&probe), before, "{p} returned a no-op");
                }
            }
        }
        if !acted {
            break;
        }
    }
    assert_eq!(s.phase, Phase::Over);
    assert!(Hangman::bot(&mut s, "a").is_none(), "idle at game over");
}

#[test]
fn a_human_setter_who_leaves_is_replaced_by_a_bot() {
    // Same pid turns into a bot mid-round: it can pick a random word.
    let mut s = fresh(2);
    act(&mut s, "a", json!({"type": "start"}));
    let a = Hangman::bot(&mut s, "a").unwrap();
    Hangman::action(&mut s, "a", a);
    assert_eq!(s.phase, Phase::Guess);
    assert!(matches!(Hangman::bot(&mut s, "b"), Some(Action::Letter { .. } | Action::Solve { .. })));
}

// ------------------------------------------------------------------- json

#[test]
fn json_bridge_round_trip() {
    let ps = serde_json::to_string(&players(3)).unwrap();
    let st = json_setup::<Hangman>(&ps, 5).unwrap();
    let st = json_action::<Hangman>(&st, "a", r#"{"type":"start"}"#).unwrap();
    let st = json_action::<Hangman>(&st, "a", r#"{"type":"set","text":"Paper plane"}"#).unwrap();
    let st = json_action::<Hangman>(&st, "b", r#"{"type":"letter","letter":"p"}"#).unwrap();
    let pv: Value = serde_json::from_str(&json_public_view::<Hangman>(&st).unwrap()).unwrap();
    assert_eq!(pv["phase"], "guess");
    assert_eq!(pv["slots"][0], "P");
    assert_eq!(pv["slots"][1], Value::Null);
    assert_eq!(pv["slots"][5], " ");
    assert_eq!(pv["last"]["kind"], "hit");
    assert_eq!(pv["turn"], "c");
    let mine: Value = serde_json::from_str(&json_private_view::<Hangman>(&st, "a").unwrap()).unwrap();
    assert_eq!(mine["secret"], "PAPER PLANE");
    assert_eq!(mine["is_setter"], true);
    let back: State = serde_json::from_str(&st).unwrap();
    assert_eq!(serde_json::to_string(&back).unwrap(), st);
    assert!(json_action::<Hangman>(&st, "a", r#"{"type":"bogus"}"#).is_err());
}

// ------------------------------------------------------------ own words

const OWN: &str = "# our family words
Pets | Biscuit the dog
Pets | Mister Whiskers
granny smith
Places |  Aunt  Mays   garden

Places | the old pier
pizza friday
r2d2
granny smith
a | b | c
Far too long a category name | kite
";

#[test]
fn own_words_parse_with_categories_and_reasons() {
    let (ok, bad) = parse_words(OWN);
    let texts: Vec<&str> = ok.iter().map(|w| w.text.as_str()).collect();
    assert_eq!(texts, ["BISCUIT THE DOG", "MISTER WHISKERS", "GRANNY SMITH", "AUNT MAYS GARDEN", "THE OLD PIER", "PIZZA FRIDAY"]);
    assert_eq!(ok[0].cat.as_deref(), Some("Pets"));
    assert_eq!(ok[2].cat, None);
    assert_eq!(ok[3].cat.as_deref(), Some("Places"));
    let why: Vec<(usize, &str)> = bad.iter().map(|b| (b.line, b.why)).collect();
    assert_eq!(
        why,
        [(9, "Letters A to Z and spaces only"), (10, "Already in the list"), (11, "Use: word, or Category | word"), (12, "Category over 24 characters")]
    );
    // An empty category is no category; Windows line ends are fine.
    let (ok, bad) = parse_words(" | kite\r\nhot dog\r\n");
    assert_eq!(ok, [OwnWord { cat: None, text: "KITE".into() }, OwnWord { cat: None, text: "HOT DOG".into() }]);
    assert!(bad.is_empty());
}

fn to_letters(mut i: usize) -> String {
    let mut s = String::new();
    loop {
        s.push((b'a' + (i % 26) as u8) as char);
        i /= 26;
        if i == 0 {
            return s;
        }
    }
}

#[test]
fn own_words_are_capped() {
    let many: String = (0..700).map(|i| format!("word {}\n", to_letters(i))).collect();
    let (ok, bad) = parse_words(&many);
    assert_eq!(ok.len(), MAX_ENTRIES);
    assert_eq!(bad.len(), 200);
    assert!(bad.iter().all(|b| b.why == "Over 500 entries"));
    let huge = "kite\n".repeat(MAX_TEXT);
    let (ok, _) = parse_words(&huge);
    assert_eq!(ok.len(), 1);
}

#[test]
fn own_list_modes_and_minimums() {
    let mut s = fresh(3);
    // Too few for Mine only: nothing changes.
    act(&mut s, "b", json!({"type": "custom", "mode": "mine", "text": "kite\nhot dog"}));
    assert_eq!((s.mode, s.own.len()), (ListMode::Builtin, 0));
    // Mix takes any good word; anyone seated may set it.
    act(&mut s, "b", json!({"type": "custom", "mode": "mix", "text": "kite\nhot dog"}));
    assert_eq!((s.mode, s.own.len(), s.list_by.as_deref()), (ListMode::Mix, 2, Some("b")));
    act(&mut s, "zz", json!({"type": "custom", "mode": "builtin"}));
    assert_eq!(s.mode, ListMode::Mix, "spectators can't");
    act(&mut s, "c", json!({"type": "custom", "mode": "mine", "text": OWN}));
    assert_eq!((s.mode, s.own.len(), s.skipped), (ListMode::Mine, 6, 4));
    let v = Hangman::public_view(&s);
    assert_eq!((v.list.size, v.list.custom, v.list.by.as_deref()), (6, 6, Some("c")));
    assert!(Hangman::private_view(&s, "b").mine.unwrap().can_list);
    // Not once the game is on.
    act(&mut s, "a", json!({"type": "start"}));
    act(&mut s, "c", json!({"type": "custom", "mode": "builtin"}));
    assert_eq!(s.mode, ListMode::Mine);
    assert!(!Hangman::private_view(&s, "b").mine.unwrap().can_list);
    // Built-in forgets the list.
    let mut s = fresh(2);
    act(&mut s, "a", json!({"type": "custom", "mode": "mine", "text": OWN}));
    act(&mut s, "a", json!({"type": "custom", "mode": "builtin", "text": OWN}));
    assert_eq!((s.mode, s.own.len(), s.list_by.clone()), (ListMode::Builtin, 0, None));
}

#[test]
fn mine_only_picks_only_own_words_and_keeps_them_for_a_rematch() {
    let (own, _) = parse_words(OWN);
    let mut s = fresh(1);
    act(&mut s, "a", json!({"type": "custom", "mode": "mine", "text": OWN}));
    act(&mut s, "a", json!({"type": "config", "laps": 3}));
    let mut seen = vec![];
    for _ in 0..2 {
        act(&mut s, "a", json!({"type": "start"}));
        while s.phase != Phase::Over {
            let w = s.secret.clone().unwrap();
            let o = own.iter().find(|o| o.text == w.text).unwrap_or_else(|| panic!("{} is not ours", w.text));
            assert!(w.own && w.cat.is_none() && w.label == o.cat);
            let v = Hangman::public_view(&s);
            assert_eq!(v.hint, o.cat, "the own category is the hint");
            assert!(v.own && !v.custom);
            seen.push(w.text.clone());
            act(&mut s, "a", json!({"type": "solve", "text": w.text}));
            act(&mut s, "a", json!({"type": "next"}));
        }
        act(&mut s, "a", json!({"type": "rematch"}));
        assert_eq!((s.mode, s.own.len()), (ListMode::Mine, 6), "the rematch keeps the list");
    }
    // 30 words from 6, across the rematch: each comes up before any repeats.
    assert_eq!(seen.len(), 30);
    for lap in seen.chunks(6) {
        assert_eq!(lap.iter().collect::<BTreeSet<_>>().len(), 6, "{lap:?}");
    }
}

#[test]
fn mix_picks_from_both_lists() {
    let mut s = fresh(1);
    act(&mut s, "a", json!({"type": "custom", "mode": "mix", "text": OWN}));
    act(&mut s, "a", json!({"type": "config", "laps": 3}));
    let (mut own, mut builtin) = (0, 0);
    for _ in 0..4 {
        act(&mut s, "a", json!({"type": "start"}));
        while s.phase != Phase::Over {
            let w = s.secret.clone().unwrap();
            if w.own {
                own += 1;
            } else {
                builtin += 1;
                assert!(w.cat.is_some());
            }
            act(&mut s, "a", json!({"type": "solve", "text": w.text}));
            act(&mut s, "a", json!({"type": "next"}));
        }
        act(&mut s, "a", json!({"type": "rematch"}));
    }
    assert!(own >= 15 && builtin >= 15, "own {own}, built-in {builtin}");
}

#[test]
fn a_setter_taking_a_random_word_gets_an_own_word() {
    let mut s = fresh(3);
    act(&mut s, "b", json!({"type": "custom", "mode": "mine", "text": OWN}));
    act(&mut s, "a", json!({"type": "start"}));
    act(&mut s, "a", json!({"type": "random"}));
    assert!(s.secret.as_ref().unwrap().own);
    // A typed word is still the setter's own and shows no hint.
    let text = s.secret.clone().unwrap().text;
    act(&mut s, "b", json!({"type": "solve", "text": text}));
    act(&mut s, "b", json!({"type": "next"}));
    act(&mut s, "b", json!({"type": "set", "text": "rubber duck"}));
    let v = Hangman::public_view(&s);
    assert!(v.custom && !v.own && v.hint.is_none());
}

#[test]
fn own_words_never_leak_before_they_are_played() {
    let mut s = fresh(3);
    act(&mut s, "b", json!({"type": "custom", "mode": "mine", "text": OWN}));
    let words = ["BISCUIT", "WHISKERS", "GRANNY", "MAYS", "PIER", "FRIDAY", "Biscuit", "granny", "Pets", "Places"];
    let views = |s: &State| -> Vec<String> {
        let mut out = vec![serde_json::to_string(&Hangman::public_view(s)).unwrap()];
        for pid in ["a", "b", "c", "zz"] {
            if s.setter.as_deref() != Some(pid) {
                out.push(serde_json::to_string(&Hangman::private_view(s, pid)).unwrap());
            }
        }
        out
    };
    for v in views(&s) {
        for w in words {
            assert!(!v.contains(w), "{w} shows in setup: {v}");
        }
    }
    act(&mut s, "a", json!({"type": "start"}));
    act(&mut s, "a", json!({"type": "random"}));
    // While one is played only its category (the hint) may show.
    let label = s.secret.as_ref().unwrap().label.clone();
    for v in views(&s) {
        for w in words.iter().filter(|w| Some(w.to_string()) != label) {
            assert!(!v.contains(w), "{w} shows while playing: {v}");
        }
    }
}

#[test]
fn bots_play_whole_games_on_own_words() {
    for (n, mode, want) in [(1, "mine", ListMode::Mine), (2, "mix", ListMode::Mix), (3, "mine", ListMode::Mine), (5, "mix", ListMode::Mix), (8, "mine", ListMode::Mine)] {
        for seed in 0..3 {
            let mut s = Hangman::setup(&bots(n), seed);
            act(&mut s, "a", json!({"type": "custom", "mode": mode, "text": OWN}));
            assert_eq!(s.mode, want);
            let pids = s.order.clone();
            let steps = bot_playout::<Hangman>(&mut s, &pids, 20_000);
            assert_eq!(s.phase, Phase::Over, "{n} bots on {mode}, seed {seed}: stuck after {steps} steps");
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
        let dup = couchlink_content::duplicates(p.categories.iter().flat_map(|c| &c.words));
        assert!(dup.is_empty(), "{}: duplicates {dup:?}", p.id);
        for c in &p.categories {
            assert!(!c.name.trim().is_empty() && !c.words.is_empty(), "{}: empty category", p.id);
            for w in &c.words {
                let n = normalize(w).unwrap_or_else(|e| panic!("{}: {w:?}: {e}", p.id));
                assert_eq!(n, w.to_uppercase(), "{}: {w:?} is not clean (lower case, single spaces)", p.id);
            }
        }
    }
    assert!(packs().iter().any(|p| p.default));
}

/// The words as they were before they moved to content/hangman: the
/// default packs deal from exactly the same list in the same order.
#[test]
fn default_packs_are_the_old_list() {
    let counts: Vec<(String, usize)> = packs().iter().map(|p| (p.id.clone(), packs::count(p))).collect();
    assert_eq!(counts, vec![("base".to_string(), 602)]);
    assert_eq!(categories().len(), 12);
    assert_eq!(total(), 602);
    assert_eq!(packs::pool(&packs::default_packs()), (0..602).collect::<Vec<usize>>());
    assert_eq!(entry(0), (0, "elephant"));
    assert_eq!(categories()[0].name, "Animals");
    assert_eq!(fresh(3).packs, packs::default_packs());
}

#[test]
fn host_toggles_packs() {
    let mut s = fresh(3);
    let all = packs::default_packs();
    let seq = s.seq;
    act(&mut s, "b", json!({"type": "packs", "ids": ["base"]}));
    assert_eq!((s.packs.clone(), s.seq), (all.clone(), seq), "only the host picks packs");
    act(&mut s, "a", json!({"type": "packs", "ids": []}));
    assert_eq!(s.packs, all, "at least one pack stays on");
    act(&mut s, "a", json!({"type": "packs", "ids": ["nope"]}));
    assert_eq!((s.packs.clone(), s.seq), (all.clone(), seq), "unknown packs change nothing");
    act(&mut s, "a", json!({"type": "packs", "ids": ["nope", "base", "base"]}));
    assert_eq!(s.packs, ids(&["base"]), "known packs once");
    let v = Hangman::public_view(&s);
    assert_eq!(v.packs.len(), packs().len());
    assert!(v.packs.iter().all(|p| p.on == s.packs.contains(&p.id)));
    assert_eq!(v.packs[0].count, 602);
    assert_eq!(v.list.size, packs::pool(&s.packs).len());
    act(&mut s, "a", json!({"type": "start"}));
    act(&mut s, "a", json!({"type": "packs", "ids": []}));
    assert_eq!(s.packs, ids(&["base"]), "only during setup");
}

#[test]
fn mine_ignores_packs_and_mix_adds_to_them() {
    let mut s = fresh(2);
    act(&mut s, "b", json!({"type": "custom", "mode": "mine", "text": OWN}));
    let v = Hangman::public_view(&s);
    assert_eq!(v.list.size, 6, "Mine only: just the room's words");
    act(&mut s, "b", json!({"type": "custom", "mode": "mix", "text": OWN}));
    assert_eq!(Hangman::public_view(&s).list.size, packs::pool(&s.packs).len() + 6);
}

#[test]
fn random_words_come_from_the_packs_on() {
    let mut s = Hangman::setup(&players(1), 5);
    act(&mut s, "a", json!({"type": "start"}));
    let pool = packs::pool(&s.packs);
    for _ in 0..30 {
        let id = *s.used.last().unwrap();
        assert!(pool.contains(&id));
        random_secret(&mut s);
    }
}
