use super::content::{parse_pack, PACKS_JSON, PACK_FILES};
use super::*;
use couchlink_core::{bot_playout, json_action, json_private_view, json_public_view, json_setup, players};

fn pids(n: usize) -> Vec<String> {
    (0..n).map(|i| ((b'a' + i as u8) as char).to_string()).collect()
}

fn bots(n: usize) -> Vec<Player> {
    players(n).into_iter().map(|mut p| {
        p.bot = true;
        p
    }).collect()
}

fn act(s: &mut State, pid: &str, a: Action) {
    Punchline::action(s, pid, a);
}

fn started(n: usize, seed: u64) -> State {
    let mut s = Punchline::setup(&players(n), seed);
    act(&mut s, "a", Action::Start);
    assert_eq!(s.phase, Phase::Submit);
    s
}

fn json<T: serde::Serialize>(v: &T) -> String {
    serde_json::to_string(v).unwrap()
}

/// Everyone but the judge hands in their first cards.
fn submit_all(s: &mut State) {
    let judge = s.judge_pid().to_string();
    let pick = s.prompt.as_ref().unwrap().pick as usize;
    for p in s.order.clone() {
        if p != judge {
            act(s, &p, Action::Submit { cards: (0..pick).collect() });
        }
    }
}

/// A list of own cards: `p` prompts and `a` answers.
fn own_list(p: usize, a: usize) -> String {
    let mut t = String::from("# my cards\n");
    for i in 0..p {
        t += &format!("? Own prompt number {i} is ___\n");
    }
    for i in 0..a {
        t += &format!("own answer {i}\n");
    }
    t
}

// ------------------------------------------------------------------ packs

#[test]
fn every_pack_parses_and_is_consistent() {
    let list: serde_json::Value = serde_json::from_str(PACKS_JSON).unwrap();
    let files: Vec<&str> = list["packs"].as_array().unwrap().iter().map(|f| f.as_str().unwrap()).collect();
    assert_eq!(files, PACK_FILES.iter().map(|f| f.0).collect::<Vec<_>>());
    assert!(PACK_FILES.len() >= 4, "at least four packs");
    let mut ids = HashSet::new();
    for (file, text) in PACK_FILES {
        let p = parse_pack(text).unwrap_or_else(|e| panic!("{file}: {e}"));
        assert!(ids.insert(p.id.clone()), "{file}: duplicate pack id {}", p.id);
        assert!(!p.id.is_empty() && p.id.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-'), "{file}: id {}", p.id);
        assert!(!p.name.is_empty());
        let mut seen = HashSet::new();
        for q in &p.prompts {
            assert!(q.pick == 1 || q.pick == 2, "{file}: pick {} in {:?}", q.pick, q.text);
            assert_eq!(blanks(&q.text), q.pick as usize, "{file}: blanks in {:?}", q.text);
            assert!(!q.text.contains("____"), "{file}: blanks are three underscores: {:?}", q.text);
            assert!(seen.insert(q.text.to_lowercase()), "{file}: duplicate prompt {:?}", q.text);
        }
        let mut seen = HashSet::new();
        for a in &p.answers {
            assert!(!a.trim().is_empty() && a.trim() == a, "{file}: answer {a:?}");
            assert!(!a.contains('_'), "{file}: answer with a blank {a:?}");
            assert!(seen.insert(a.to_lowercase()), "{file}: duplicate answer {a:?}");
        }
    }
    assert_eq!(packs().len(), PACK_FILES.len());
}

#[test]
fn pack_sizes() {
    let base = pack("base").unwrap();
    assert!(base.default);
    assert!(base.prompts.len() >= 90 && base.answers.len() >= 300);
    for p in packs().iter().filter(|p| p.id != "base") {
        assert!(!p.default, "{} is off by default", p.id);
        assert!(p.prompts.len() >= 40 && p.answers.len() >= 120, "{}", p.id);
        // Any one pack on its own deals a full table.
        assert!(p.answers.len() >= need_answers(10), "{}", p.id);
    }
    assert!(pack("family").is_some());
    assert_eq!(content::default_packs(), vec!["base".to_string()]);
}

// ------------------------------------------------------------------ setup

#[test]
fn setup_defaults() {
    let mut ps = players(4);
    ps[0].bot = true;
    let s = Punchline::setup(&ps, 1);
    assert_eq!(s.phase, Phase::Setup);
    assert_eq!(s.order, pids(4));
    assert_eq!(s.chooser, "b", "the first person picks");
    assert_eq!(s.packs, vec!["base"]);
    assert_eq!(s.target, DEFAULT_TARGET);
    assert!(!s.swap);
    assert!(s.can_start());
    assert_eq!(Punchline::setup(&bots(3), 1).chooser, "a");
}

#[test]
fn only_the_host_sets_options_and_one_pack_stays_on() {
    let mut s = Punchline::setup(&players(3), 1);
    act(&mut s, "b", Action::Packs { ids: vec!["family".into()] });
    act(&mut s, "b", Action::Target { n: 10 });
    act(&mut s, "b", Action::Rules { swap: true });
    act(&mut s, "b", Action::Start);
    assert_eq!((s.packs.clone(), s.target, s.swap, s.phase), (vec!["base".to_string()], DEFAULT_TARGET, false, Phase::Setup));
    act(&mut s, "a", Action::Packs { ids: vec![] });
    assert_eq!(s.packs, vec!["base"], "the last pack stays on");
    act(&mut s, "a", Action::Packs { ids: vec!["nope".into()] });
    assert_eq!(s.packs, vec!["base"]);
    act(&mut s, "a", Action::Packs { ids: vec!["family".into(), "base".into(), "nope".into()] });
    assert_eq!(s.packs, vec!["base", "family"], "display order, known packs only");
    act(&mut s, "a", Action::Target { n: 6 });
    assert_eq!(s.target, DEFAULT_TARGET);
    act(&mut s, "a", Action::Target { n: 10 });
    act(&mut s, "a", Action::Rules { swap: true });
    assert_eq!((s.target, s.swap), (10, true));
    let (p, a) = s.pool();
    assert_eq!(p.len(), pack("base").unwrap().prompts.len() + pack("family").unwrap().prompts.len());
    assert_eq!(a.len(), pack("base").unwrap().answers.len() + pack("family").unwrap().answers.len());
    act(&mut s, "z", Action::Start);
    assert_eq!(s.phase, Phase::Setup, "not seated");
    act(&mut s, "a", Action::Start);
    assert_eq!(s.phase, Phase::Submit);
}

#[test]
fn start_deals_hands_and_a_prompt() {
    let s = started(5, 3);
    for p in &s.order {
        assert_eq!(s.hands[p].len(), HAND);
    }
    let all: HashSet<&String> = s.hands.values().flatten().collect();
    assert_eq!(all.len(), 5 * HAND, "no card twice");
    assert!(s.prompt.is_some());
    assert_eq!(s.round, 1);
    assert_eq!(s.prompt_deck.len(), pack("base").unwrap().prompts.len() - 1);
    assert!(s.judge < 5);
}

// ------------------------------------------------------------------ rounds

#[test]
fn submitting_is_checked() {
    let mut s = started(4, 7);
    s.prompt = Some(Prompt { text: "___ and ___".into(), pick: 2 });
    let judge = s.judge_pid().to_string();
    let other: Vec<String> = s.order.iter().filter(|p| **p != judge).cloned().collect();
    let before = json(&s);
    act(&mut s, &judge, Action::Submit { cards: vec![0, 1] });
    act(&mut s, &other[0], Action::Submit { cards: vec![0] });
    act(&mut s, &other[0], Action::Submit { cards: vec![1, 1] });
    act(&mut s, &other[0], Action::Submit { cards: vec![0, 10] });
    act(&mut s, &other[0], Action::Choose { entry: 0 });
    act(&mut s, &other[0], Action::Next);
    act(&mut s, &other[0], Action::Start);
    assert_eq!(json(&s), before, "illegal actions change nothing");

    let hand = s.hands[&other[0]].clone();
    act(&mut s, &other[0], Action::Submit { cards: vec![3, 1] });
    assert_eq!(s.subs[&other[0]], vec![hand[3].clone(), hand[1].clone()], "in blank order");
    assert_eq!(s.hands[&other[0]].len(), HAND - 2);
    let after = json(&s);
    act(&mut s, &other[0], Action::Submit { cards: vec![0, 2] });
    assert_eq!(json(&s), after, "one answer a round");
    assert_eq!(s.phase, Phase::Submit);
    let v = Punchline::public_view(&s);
    assert_eq!(v.submitted, vec![other[0].clone()]);
    assert_eq!(v.waiting.len(), 2);
    assert!(v.answers.is_empty());
}

#[test]
fn reveal_pick_score_and_rotate() {
    let mut s = started(4, 11);
    let judge = s.judge_pid().to_string();
    let seq = s.seq;
    submit_all(&mut s);
    assert_eq!(s.phase, Phase::Judge);
    assert_eq!(s.seq, seq + 1);
    assert_eq!(s.shown.len(), 3);
    let v = Punchline::public_view(&s);
    assert_eq!(v.answers.len(), 3);
    assert_eq!(v.winner, None);
    assert!(v.submitted.is_empty());

    // Only the judge picks.
    let not_judge = s.order.iter().find(|p| **p != judge).unwrap().clone();
    act(&mut s, &not_judge, Action::Choose { entry: 0 });
    act(&mut s, &judge, Action::Choose { entry: 3 });
    assert_eq!(s.phase, Phase::Judge);
    act(&mut s, &judge, Action::Choose { entry: 1 });
    assert_eq!(s.phase, Phase::Result);
    let winner = s.shown[1].pid.clone();
    assert_eq!(s.score(&winner), 1);
    assert_eq!(s.won[&winner].len(), 1);
    for p in &s.order {
        assert_eq!(s.hands[p].len(), HAND, "hands refilled");
    }
    let v = Punchline::public_view(&s);
    assert_eq!(v.winner.as_deref(), Some(winner.as_str()));
    assert_eq!(v.pick, Some(1));

    // Next round: the next seat judges.
    let i = s.judge;
    act(&mut s, &not_judge, Action::Next);
    assert_eq!(s.phase, Phase::Submit);
    assert_eq!(s.judge, (i + 1) % 4);
    assert_eq!(s.round, 2);
    assert!(s.subs.is_empty() && s.shown.is_empty() && s.pick.is_none());
}

#[test]
fn reaching_the_target_ends_the_game() {
    let mut s = Punchline::setup(&players(3), 5);
    act(&mut s, "a", Action::Target { n: 5 });
    act(&mut s, "a", Action::Start);
    let mut rounds = 0;
    while s.phase != Phase::Over {
        submit_all(&mut s);
        let judge = s.judge_pid().to_string();
        // The judge always picks seat "c" when it can, else the first answer.
        let i = s.shown.iter().position(|e| e.pid == "c").unwrap_or(0);
        act(&mut s, &judge, Action::Choose { entry: i });
        if s.phase == Phase::Result {
            act(&mut s, "a", Action::Next);
        }
        rounds += 1;
        assert!(rounds < 50);
    }
    assert_eq!(s.end, Some(End::Score));
    assert_eq!(s.score("c"), 5);
    assert_eq!(s.leaders(), vec!["c"]);
    let v = Punchline::public_view(&s);
    assert_eq!(v.winner.as_deref(), Some("c"), "the winning card stays on show");
    // Rematch keeps the settings and starts afresh.
    act(&mut s, "b", Action::Rematch);
    assert_eq!(s.phase, Phase::Submit);
    assert_eq!(s.game, 2);
    assert_eq!(s.target, 5);
    assert!(s.scores.values().all(|&x| x == 0));
}

#[test]
fn running_out_of_prompts_ends_the_game() {
    let mut s = Punchline::setup(&players(3), 9);
    act(&mut s, "b", Action::Custom { mode: Mode::Mine, text: own_list(5, 36) });
    assert_eq!(s.mode, Mode::Mine);
    act(&mut s, "a", Action::Start);
    let mut rounds = 0;
    while s.phase != Phase::Over {
        submit_all(&mut s);
        let judge = s.judge_pid().to_string();
        let i = s.rounds_pick();
        act(&mut s, &judge, Action::Choose { entry: i });
        if s.phase == Phase::Result {
            act(&mut s, "c", Action::Next);
        }
        rounds += 1;
    }
    assert_eq!(rounds, 5);
    assert_eq!(s.end, Some(End::Cards));
    assert_eq!(s.prompt_deck.len(), 0);
    let v = Punchline::public_view(&s);
    assert!(v.answers.is_empty() && v.winner.is_none());
    assert!(!v.leaders.is_empty());
    // Back to the setup keeps the own cards.
    act(&mut s, "a", Action::Regroup);
    assert_eq!(s.phase, Phase::Setup);
    assert_eq!(s.custom_answers.len(), 36);
}

impl State {
    /// Spreads the wins: the entry of the seat after the judge.
    fn rounds_pick(&self) -> usize {
        let next = self.next_judge();
        self.shown.iter().position(|e| e.pid == next).unwrap_or(0)
    }
}

#[test]
fn hands_never_run_dry() {
    // Exactly the minimum deck, many rounds: the discard is reshuffled.
    let mut s = Punchline::setup(&players(3), 4);
    act(&mut s, "a", Action::Custom { mode: Mode::Mine, text: own_list(40, 36) });
    act(&mut s, "a", Action::Target { n: 10 });
    act(&mut s, "a", Action::Start);
    for _ in 0..25 {
        if s.phase == Phase::Over {
            break;
        }
        submit_all(&mut s);
        let judge = s.judge_pid().to_string();
        let i = s.rounds_pick();
        act(&mut s, &judge, Action::Choose { entry: i });
        for p in &s.order {
            assert_eq!(s.hands[p].len(), HAND);
        }
        if s.phase == Phase::Result {
            act(&mut s, "a", Action::Next);
        }
    }
}

#[test]
fn swap_hand_costs_a_point() {
    let mut s = started(3, 21);
    let p = s.order.iter().find(|p| **p != s.judge_pid()).unwrap().clone();
    let before = json(&s);
    act(&mut s, &p, Action::Redraw);
    assert_eq!(json(&s), before, "house rule off");
    s.swap = true;
    let before = json(&s);
    act(&mut s, &p, Action::Redraw);
    assert_eq!(json(&s), before, "no points to spend");
    s.scores.insert(p.clone(), 2);
    assert!(Punchline::private_view(&s, &p).me.unwrap().can_redraw);
    let old = s.hands[&p].clone();
    act(&mut s, &p, Action::Redraw);
    assert_eq!(s.score(&p), 1);
    assert_eq!(s.hands[&p].len(), HAND);
    assert!(s.hands[&p].iter().all(|c| !old.contains(c)), "a whole new hand");
    assert_eq!(s.redraw.as_ref().map(|r| (r.pid.clone(), r.n)), Some((p.clone(), 1)));
    let after = json(&s);
    act(&mut s, &p, Action::Redraw);
    assert_eq!(json(&s), after, "once a round");
    assert!(!Punchline::private_view(&s, &p).me.unwrap().can_redraw);
}

#[test]
fn bot_waits_count_only_for_the_right_seat() {
    let mut s = started(3, 2);
    let before = json(&s);
    act(&mut s, "a", Action::Wait);
    assert_eq!(json(&s), before, "no waiting while answering");
    submit_all(&mut s);
    let judge = s.judge_pid().to_string();
    let other = s.order.iter().find(|p| **p != judge).unwrap().clone();
    act(&mut s, &other, Action::Wait);
    assert_eq!(s.beat, 0);
    act(&mut s, &judge, Action::Wait);
    assert_eq!(s.beat, 1);
}

// --------------------------------------------------------------- own cards

#[test]
fn parsing_own_cards() {
    let p = parse_custom(
        "# a comment\n\n?   Why is the   cat ______ on the roof?\n? Why not?\n?\n? ___ and ___ and ___\n  a damp  sock  \nA DAMP SOCK\nhas a ___ blank\n? Why not?\n? ___ meets __\n",
    );
    assert_eq!(
        p.prompts,
        vec![
            Prompt { text: "Why is the cat ___ on the roof?".into(), pick: 1 },
            Prompt { text: "Why not? ___".into(), pick: 1 },
            Prompt { text: "___ meets __".into(), pick: 1 },
        ]
    );
    assert_eq!(p.answers, vec!["a damp sock"]);
    let reasons: Vec<&str> = p.skipped.iter().map(|x| x.1).collect();
    assert_eq!(reasons, vec!["empty prompt", "more than two blanks", "duplicate", "blank in an answer (start prompts with ?)", "duplicate"]);
    assert_eq!(p.skipped[0].0, 5, "line numbers");
    let two = parse_custom("? I swapped ___ for ___.");
    assert_eq!(two.prompts[0].pick, 2);
    let long = parse_custom(&"x".repeat(content::MAX_ANSWER_LEN + 1));
    assert_eq!(long.skipped[0].1, "too long");
    let many = parse_custom(&own_list(0, content::MAX_CUSTOM + 10));
    assert_eq!(many.answers.len(), content::MAX_CUSTOM);
    assert_eq!(many.skipped.len(), 10);
}

#[test]
fn own_card_modes() {
    let mut s = Punchline::setup(&players(4), 3);
    // Mine only needs a full deck for this table.
    act(&mut s, "c", Action::Custom { mode: Mode::Mine, text: own_list(5, 47) });
    assert_eq!(s.mode, Mode::Builtin);
    act(&mut s, "c", Action::Custom { mode: Mode::Mine, text: own_list(4, 48) });
    assert_eq!(s.mode, Mode::Builtin);
    act(&mut s, "c", Action::Custom { mode: Mode::Mix, text: "# nothing\n".into() });
    assert_eq!(s.mode, Mode::Builtin);
    act(&mut s, "c", Action::Custom { mode: Mode::Mix, text: own_list(2, 3) });
    assert_eq!((s.mode, s.custom_by.as_deref()), (Mode::Mix, Some("c")));
    let (p, a) = s.pool();
    assert_eq!((p.len(), a.len()), (pack("base").unwrap().prompts.len() + 2, pack("base").unwrap().answers.len() + 3));
    act(&mut s, "d", Action::Custom { mode: Mode::Mine, text: own_list(5, 48) });
    assert_eq!(s.mode, Mode::Mine);
    assert_eq!(s.pool().1.len(), 48);
    let v = Punchline::public_view(&s);
    assert_eq!((v.custom.prompts, v.custom.answers, v.custom.by.as_deref()), (5, 48, Some("d")));
    assert!(!json(&v).contains("own answer"), "the main screen never shows own cards before play");
    assert!(!json(&Punchline::private_view(&s, "a")).contains("own answer"));
    act(&mut s, "a", Action::Start);
    assert!(s.hands.values().flatten().all(|c| c.starts_with("own answer")));
    assert!(s.prompt.as_ref().unwrap().text.starts_with("Own prompt"));
    act(&mut s, "a", Action::Regroup);
    // Built-in forgets the list.
    let mut s = Punchline::setup(&players(4), 3);
    act(&mut s, "d", Action::Custom { mode: Mode::Mine, text: own_list(5, 48) });
    act(&mut s, "d", Action::Custom { mode: Mode::Builtin, text: own_list(5, 48) });
    assert_eq!((s.mode, s.custom_answers.len(), s.custom_by.clone()), (Mode::Builtin, 0, None));
}

// ------------------------------------------------------------------ views

#[test]
fn public_view_hides_hands_and_answers() {
    let mut s = started(5, 8);
    let v = json(&Punchline::public_view(&s));
    for c in s.hands.values().flatten() {
        assert!(!v.contains(&json(c)), "hand card {c:?} on the main screen");
    }
    for p in &s.prompt_deck {
        assert!(!v.contains(&json(&p.text)), "undealt prompt on the main screen");
    }
    // Half the answers are in: still hidden.
    let judge = s.judge_pid().to_string();
    let pick = s.prompt.as_ref().unwrap().pick as usize;
    let first = s.order.iter().find(|p| **p != judge).unwrap().clone();
    act(&mut s, &first, Action::Submit { cards: (0..pick).collect() });
    let v = json(&Punchline::public_view(&s));
    for c in &s.subs[&first] {
        assert!(!v.contains(&json(c)), "an answer before all are in");
    }
    // Other phones see their own hand only.
    let other = s.order.iter().find(|p| **p != judge && **p != first).unwrap().clone();
    let pv = json(&Punchline::private_view(&s, &other));
    for c in s.subs[&first].iter().chain(s.hands[&first].iter()) {
        assert!(!pv.contains(&json(c)), "another player's card on a phone");
    }
    // Revealed: the answers, but not who wrote them.
    submit_all(&mut s);
    let pv = Punchline::public_view(&s);
    assert_eq!(pv.answers.len(), 4);
    assert!(pv.winner.is_none());
    for c in s.hands.values().flatten() {
        assert!(!json(&pv).contains(&json(c)));
    }
}

#[test]
fn private_and_spectator_views() {
    let mut s = started(3, 13);
    let judge = s.judge_pid().to_string();
    let v = Punchline::private_view(&s, &judge);
    let me = v.me.unwrap();
    assert!(me.is_judge);
    assert_eq!(me.hand.len(), HAND);
    let spec = Punchline::private_view(&s, "zz");
    assert!(spec.spectator && spec.me.is_none());
    let j = json(&spec);
    assert!(j.contains("\"spectator\":true"));
    for c in s.hands.values().flatten() {
        assert!(!j.contains(&json(c)));
    }
    submit_all(&mut s);
    let p = s.order.iter().find(|p| **p != judge).unwrap().clone();
    let me = Punchline::private_view(&s, &p).me.unwrap();
    assert_eq!(me.my_entry.map(|i| s.shown[i].pid.clone()), Some(p.clone()));
    let host = Punchline::private_view(&Punchline::setup(&players(3), 1), "a").me.unwrap();
    assert!(host.host && host.hand.is_empty());
}

#[test]
fn json_round_trip() {
    let players_json = json(&players(3));
    let state = json_setup::<Punchline>(&players_json, 42).unwrap();
    let state = json_action::<Punchline>(&state, "a", r#"{"type":"packs","ids":["base","second"]}"#).unwrap();
    let state = json_action::<Punchline>(&state, "a", r#"{"type":"custom","mode":"mix","text":"? My ___ is on fire\nmy cardigan"}"#).unwrap();
    let state = json_action::<Punchline>(&state, "a", r#"{"type":"start"}"#).unwrap();
    let s: State = serde_json::from_str(&state).unwrap();
    assert_eq!(s.phase, Phase::Submit);
    assert_eq!(s.mode, Mode::Mix);
    let pv = json_public_view::<Punchline>(&state).unwrap();
    assert!(pv.contains("\"phase\":\"submit\""));
    let me = json_private_view::<Punchline>(&state, "b").unwrap();
    assert!(me.contains("\"hand\":["));
    assert!(json_action::<Punchline>(&state, "a", r#"{"type":"bogus"}"#).is_err());
    let again: State = serde_json::from_str(&json(&s)).unwrap();
    assert_eq!(json(&again), state);
}

// ------------------------------------------------------------------- bots

fn playout(mut s: State, max: usize) -> State {
    let ps = s.order.clone();
    bot_playout::<Punchline>(&mut s, &ps, max);
    s
}

#[test]
fn bots_finish_games_at_every_table_size() {
    for n in 3..=10 {
        for seed in 1..=3u64 {
            let s = playout(Punchline::setup(&bots(n), seed * 31 + n as u64), 50_000);
            assert_eq!(s.phase, Phase::Over, "{n} players, seed {seed}");
            assert_eq!(s.target, 5, "an all-bot table plays a short game");
            assert!(s.round >= 5);
            if s.end == Some(End::Score) {
                assert_eq!(s.score(&s.leaders()[0]), 5);
            }
        }
    }
}

#[test]
fn bots_take_over_a_seat_started_by_a_person() {
    // Seat "a" is a person who left: its bot starts and the game finishes.
    let mut s = Punchline::setup(&players(4), 77);
    act(&mut s, "a", Action::Rules { swap: true });
    act(&mut s, "a", Action::Packs { ids: vec!["first".into(), "second".into(), "family".into()] });
    let s = playout(s, 50_000);
    assert_eq!(s.phase, Phase::Over);
    assert_eq!(s.target, DEFAULT_TARGET);
}

#[test]
fn bots_play_with_own_cards() {
    let mut s = Punchline::setup(&bots(4), 5);
    act(&mut s, "a", Action::Custom { mode: Mode::Mine, text: own_list(8, 50) });
    let s = playout(s, 50_000);
    assert_eq!(s.phase, Phase::Over);
    assert!(s.won.values().flatten().all(|p| p.starts_with("Own prompt")));

    let mut s = Punchline::setup(&bots(5), 6);
    act(&mut s, "a", Action::Custom { mode: Mode::Mix, text: own_list(3, 10) });
    let s = playout(s, 50_000);
    assert_eq!(s.phase, Phase::Over);
}

#[test]
fn bots_never_return_a_no_op() {
    for (n, seed) in [(3, 1u64), (6, 2), (10, 3)] {
        let mut s = Punchline::setup(&bots(n), seed);
        s.swap = true;
        let ps = s.order.clone();
        let mut steps = 0;
        'game: loop {
            let mut acted = false;
            for p in &ps {
                let mut probe = s.clone();
                if let Some(a) = Punchline::bot(&mut probe, p) {
                    let before = json(&probe);
                    Punchline::action(&mut probe, p, a.clone());
                    assert_ne!(json(&probe), before, "bot {p} returned a no-op: {a:?}");
                    s = probe;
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
fn bot_answers_are_legal_and_judges_have_taste() {
    let mut s = started(5, 99);
    s.prompt = Some(Prompt { text: "First ___, then ___.".into(), pick: 2 });
    let judge = s.judge_pid().to_string();
    for p in s.order.clone() {
        if p == judge {
            assert!(Punchline::bot(&mut s.clone(), &p).is_none(), "the judge does not answer");
            continue;
        }
        let cards = bot_answer(&mut s, &p).unwrap();
        assert_eq!(cards.len(), 2);
        assert_ne!(cards[0], cards[1]);
        assert!(cards.iter().all(|&i| i < HAND));
    }
    submit_all(&mut s);
    // The same judge and answers give the same pick, whatever the order.
    let pick = bot_judge(&s, &judge);
    let fav = s.shown[pick].clone();
    s.shown.reverse();
    assert_eq!(s.shown[bot_judge(&s, &judge)], fav);
}
