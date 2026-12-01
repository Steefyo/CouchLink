use super::content::{parse_pack, PACKS_JSON, PACK_FILES};
use super::*;
use couchlink_core::{bot_playout, json_action, json_bot_step, json_private_view, json_public_view, json_setup, players};

fn pids(n: usize) -> Vec<String> {
    (0..n).map(|i| ((b'a' + i as u8) as char).to_string()).collect()
}

fn bots(n: usize) -> Vec<Player> {
    players(n)
        .into_iter()
        .map(|mut p| {
            p.bot = true;
            p
        })
        .collect()
}

fn act(s: &mut State, pid: &str, a: Action) {
    ThirtySeconds::action(s, pid, a);
}

fn json<T: serde::Serialize>(v: &T) -> String {
    serde_json::to_string(v).unwrap()
}

fn started(n: usize, seed: u64) -> State {
    let mut s = ThirtySeconds::setup(&players(n), seed);
    act(&mut s, "a", Action::Start);
    assert_eq!(s.phase, Phase::Roll);
    s
}

/// Rolls, sets the die to `die`, and starts the clock.
fn ready(s: &mut State, die: u8) {
    let e = s.explainer.clone();
    act(s, &e, Action::Roll);
    assert_eq!(s.phase, Phase::Ready);
    s.die = Some(die);
    act(s, &e, Action::Go);
    assert_eq!(s.phase, Phase::Explain);
}

/// A whole turn: `n` words guessed against a die of `die`, then the move.
fn play_turn(s: &mut State, n: usize, die: u8) {
    ready(s, die);
    let e = s.explainer.clone();
    for i in 0..n {
        act(s, &e, Action::Got { i });
    }
    if s.phase == Phase::Explain {
        let t = s.turn;
        act(s, &e, Action::Timeup { turn: t });
    }
    assert_eq!(s.phase, Phase::Review);
    act(s, &e, Action::Done);
}

/// Someone on another team than the one playing.
fn opponent(s: &State) -> String {
    s.teams.iter().enumerate().find(|(i, _)| *i != s.turn_team).unwrap().1.members[0].clone()
}

fn mates(s: &State) -> Vec<String> {
    s.teams[s.turn_team].members.iter().filter(|m| **m != s.explainer).cloned().collect()
}

fn own_list(n: usize) -> String {
    let mut t = String::from("# my words\n\n");
    for i in 0..n {
        if i % 3 == 0 {
            t += &format!("Mine | ownword{i}\n");
        } else {
            t += &format!("ownword{i}\n");
        }
    }
    t
}

// ------------------------------------------------------------------ packs

#[test]
fn every_pack_parses_and_is_consistent() {
    let list: serde_json::Value = serde_json::from_str(PACKS_JSON).unwrap();
    let files: Vec<&str> = list["packs"].as_array().unwrap().iter().map(|f| f.as_str().unwrap()).collect();
    assert_eq!(files, PACK_FILES.iter().map(|f| f.0).collect::<Vec<_>>());
    let mut ids = HashSet::new();
    for (file, text) in PACK_FILES {
        let p = parse_pack(text).unwrap_or_else(|e| panic!("{file}: {e}"));
        assert!(ids.insert(p.id.clone()), "{file}: duplicate id");
        assert!(p.id.chars().all(|c| c.is_ascii_lowercase() || c == '-'), "{file}: id {}", p.id);
        assert!(!p.name.is_empty() && !p.description.is_empty() && !p.lang.is_empty());
        let mut seen = HashSet::new();
        for c in &p.categories {
            assert!(!c.name.is_empty() && !c.words.is_empty(), "{file}: category {}", c.name);
            for w in &c.words {
                assert!(!w.is_empty() && w.trim() == w && !w.contains("  "), "{file}: word {w:?}");
                assert!(w.chars().count() <= 40, "{file}: long word {w:?}");
                assert!(seen.insert(w.to_lowercase()), "{file}: duplicate word {w:?}");
            }
        }
    }
    assert_eq!(packs().len(), PACK_FILES.len(), "every pack loads");
    assert_eq!(couchlink_content::pack_list(PACKS_JSON).unwrap(), files);
    let all: Vec<content::Pack> = couchlink_content::parse_all(PACK_FILES).unwrap();
    assert_eq!(all.len(), PACK_FILES.len());
}

#[test]
fn the_three_packs_are_big_enough_and_only_english_is_on() {
    let en = pack("english").unwrap();
    let nl = pack("nederlands").unwrap();
    let kids = pack("kids").unwrap();
    assert!(en.size() >= 600, "english has {}", en.size());
    assert!(nl.size() >= 500, "nederlands has {}", nl.size());
    assert!(kids.size() >= 200, "kids has {}", kids.size());
    assert!(en.default && !nl.default && !kids.default);
    assert_eq!(content::default_packs(), vec!["english".to_string()]);
    assert_eq!(nl.lang, "nl");
}

// ------------------------------------------------------------------ setup

#[test]
fn setup_deals_everyone_into_even_teams() {
    for n in 4..=10 {
        let s = ThirtySeconds::setup(&players(n), n as u64);
        assert_eq!(s.phase, Phase::Setup);
        assert_eq!(s.order, pids(n));
        assert!(s.teams.len() >= MIN_TEAMS && s.teams.len() <= max_teams(n));
        let sizes: Vec<usize> = s.teams.iter().map(|t| t.members.len()).collect();
        assert!(sizes.iter().max().unwrap() - sizes.iter().min().unwrap() <= 1, "{sizes:?}");
        assert!(s.order.iter().all(|p| s.team_of(p).is_some()));
        assert!(s.can_start(), "{n} players can start right away");
        assert_eq!(s.chooser, "a");
    }
    assert_eq!(max_teams(4), 2);
    assert_eq!(max_teams(10), 5);
    assert_eq!(max_teams(7), 3);
}

#[test]
fn host_sets_team_count_and_shuffles_and_players_pick_teams() {
    let mut s = ThirtySeconds::setup(&players(8), 3);
    act(&mut s, "b", Action::Teams { n: 4 });
    assert_eq!(s.teams.len(), default_teams(8), "only the host");
    act(&mut s, "a", Action::Teams { n: 4 });
    assert_eq!(s.teams.len(), 4);
    assert!(s.teams.iter().all(|t| t.members.len() == 2), "{:?}", s.teams);
    act(&mut s, "a", Action::Teams { n: 5 });
    assert_eq!(s.teams.len(), 4, "8 players make at most 4 teams");
    act(&mut s, "a", Action::Teams { n: 2 });
    assert_eq!(s.teams.len(), 2);
    assert_eq!(s.teams.iter().map(|t| t.members.len()).sum::<usize>(), 8);

    // Picking: move to the other team; a team of one blocks the start.
    act(&mut s, "a", Action::Teams { n: 4 });
    let t = s.team_of("c").unwrap();
    let other = (t + 1) % 4;
    act(&mut s, "c", Action::Join { team: other });
    assert_eq!(s.team_of("c"), Some(other));
    assert!(!s.can_start(), "the team c left has one player");
    act(&mut s, "a", Action::Start);
    assert_eq!(s.phase, Phase::Setup);
    act(&mut s, "c", Action::Join { team: 9 });
    assert_eq!(s.team_of("c"), Some(other));

    // Random teams fix it.
    act(&mut s, "a", Action::Shuffle);
    assert!(s.can_start());
    let before = json(&s.teams);
    act(&mut s, "b", Action::Shuffle);
    assert_eq!(json(&s.teams), before, "only the host shuffles");
}

#[test]
fn host_options() {
    let mut s = ThirtySeconds::setup(&players(4), 1);
    assert_eq!((s.track, s.timer), (30, 30));
    act(&mut s, "a", Action::Track { n: 40 });
    act(&mut s, "a", Action::Timer { secs: 60 });
    assert_eq!((s.track, s.timer), (40, 60));
    act(&mut s, "a", Action::Track { n: 33 });
    act(&mut s, "a", Action::Timer { secs: 10 });
    act(&mut s, "b", Action::Timer { secs: 45 });
    assert_eq!((s.track, s.timer), (40, 60));
    act(&mut s, "a", Action::Packs { ids: vec!["kids".into(), "nonsense".into()] });
    assert_eq!(s.packs, vec!["kids".to_string()]);
    act(&mut s, "a", Action::Packs { ids: vec![] });
    assert_eq!(s.packs, vec!["kids".to_string()], "one pack stays on");
    assert_eq!(s.pool().len(), pack("kids").unwrap().size());
}

// -------------------------------------------------------------- a turn

#[test]
fn a_turn_runs_roll_go_tick_timeup_review_done() {
    let mut s = started(4, 7);
    let e = s.explainer.clone();
    assert_eq!(s.team_of(&e), Some(s.turn_team));
    assert_eq!(s.card.len(), CARD);
    let other = opponent(&s);
    let mate = mates(&s)[0].clone();
    // Only the explainer rolls, and only once.
    act(&mut s, &other, Action::Roll);
    act(&mut s, &mate, Action::Roll);
    assert_eq!(s.phase, Phase::Roll);
    act(&mut s, &e, Action::Go);
    assert_eq!(s.phase, Phase::Roll, "roll first");
    act(&mut s, &e, Action::Roll);
    assert_eq!(s.phase, Phase::Ready);
    assert!(DIE.contains(&s.die.unwrap()));
    act(&mut s, &e, Action::Roll);
    assert_eq!(s.rolls, 1);
    act(&mut s, &mate, Action::Go);
    assert_eq!(s.phase, Phase::Ready);
    act(&mut s, &e, Action::Go);
    assert_eq!(s.phase, Phase::Explain);

    // Ticking: explainer only; a second tap takes it back.
    act(&mut s, &mate, Action::Got { i: 0 });
    assert_eq!(s.guessed(), 0);
    act(&mut s, &e, Action::Got { i: 0 });
    act(&mut s, &e, Action::Got { i: 3 });
    act(&mut s, &e, Action::Got { i: 3 });
    act(&mut s, &e, Action::Got { i: 4 });
    act(&mut s, &e, Action::Got { i: 5 });
    assert_eq!(s.guessed(), 2);
    assert_eq!(s.got, vec![true, false, false, false, true]);

    // The clock: a stale turn number or another phase changes nothing.
    let t = s.turn;
    act(&mut s, &other, Action::Timeup { turn: t - 1 });
    assert_eq!(s.phase, Phase::Explain);
    act(&mut s, "zz", Action::Timeup { turn: t });
    assert_eq!(s.phase, Phase::Explain, "only seated phones");
    act(&mut s, &other, Action::Timeup { turn: t });
    assert_eq!(s.phase, Phase::Review);
    assert!(s.revealed);
    act(&mut s, &e, Action::Got { i: 1 });
    assert_eq!(s.guessed(), 2, "no ticking after time-up");
    act(&mut s, &other, Action::Timeup { turn: t });
    assert_eq!(s.phase, Phase::Review);

    // Moving on: the explainer only.
    let team = s.turn_team;
    act(&mut s, &mate, Action::Done);
    assert_eq!(s.phase, Phase::Review);
    let die = s.die.unwrap() as u32;
    act(&mut s, &e, Action::Done);
    assert_eq!(s.teams[team].pos, 2u32.saturating_sub(die));
    assert_eq!(s.phase, Phase::Roll);
    assert_ne!(s.turn_team, team);
    assert_eq!(s.turn, t + 1);
    let m = s.last.clone().unwrap();
    assert_eq!((m.team, m.from, m.guessed, m.die as u32), (team, 0, 2, die));
}

#[test]
fn score_is_guessed_minus_the_die_and_never_negative() {
    for (got, die, want) in [(5, 0, 5), (5, 2, 3), (3, 1, 2), (1, 2, 0), (0, 0, 0), (2, 2, 0), (4, 1, 3)] {
        let mut s = started(4, 11);
        let team = s.turn_team;
        play_turn(&mut s, got, die);
        assert_eq!(s.teams[team].pos, want, "{got} guessed, die {die}");
        assert_eq!(s.last.as_ref().unwrap().score, want);
    }
}

#[test]
fn five_guessed_ends_the_clock_early() {
    let mut s = started(4, 2);
    ready(&mut s, 0);
    let e = s.explainer.clone();
    for i in 0..4 {
        act(&mut s, &e, Action::Got { i });
    }
    assert_eq!(s.phase, Phase::Explain);
    act(&mut s, &e, Action::Got { i: 4 });
    assert_eq!(s.phase, Phase::Review);
    assert_eq!(s.score(), 5);
}

#[test]
fn the_die_shows_zero_one_or_two() {
    let mut seen = [0u32; 3];
    for seed in 0..300 {
        let mut s = started(4, seed);
        let e = s.explainer.clone();
        act(&mut s, &e, Action::Roll);
        seen[s.die.unwrap() as usize] += 1;
    }
    assert!(seen.iter().all(|&n| n > 70), "{seen:?}");
}

#[test]
fn challenges_take_a_word_back_or_keep_it() {
    let mut s = started(6, 5);
    act(&mut s, "a", Action::Rematch); // no-op outside Over
    ready(&mut s, 0);
    let e = s.explainer.clone();
    for i in [0, 1, 2] {
        act(&mut s, &e, Action::Got { i });
    }
    let t = s.turn;
    act(&mut s, &e, Action::Timeup { turn: t });
    let opp = opponent(&s);
    let mate = mates(&s)[0].clone();

    // Teammates can't challenge; nor can anyone a word that wasn't guessed.
    act(&mut s, &mate, Action::Flag { i: 0 });
    act(&mut s, &opp, Action::Flag { i: 4 });
    assert!(s.flags.is_empty());
    let p = ThirtySeconds::private_view(&s, &opp);
    assert_eq!(p.me.as_ref().unwrap().can_flag, vec![0, 1, 2]);
    assert!(ThirtySeconds::private_view(&s, &mate).me.unwrap().can_flag.is_empty());

    act(&mut s, &opp, Action::Flag { i: 0 });
    act(&mut s, &opp, Action::Flag { i: 0 });
    act(&mut s, &opp, Action::Flag { i: 1 });
    assert_eq!(s.flags.len(), 2);
    assert_eq!(ThirtySeconds::public_view(&s).card.unwrap()[0].flag.as_deref(), Some(opp.as_str()));

    // Only the explainer settles them.
    act(&mut s, &opp, Action::Accept { i: 0 });
    assert_eq!(s.guessed(), 3);
    act(&mut s, &e, Action::Accept { i: 0 });
    assert_eq!(s.guessed(), 2);
    act(&mut s, &e, Action::Dismiss { i: 1 });
    assert!(s.flags.is_empty());
    assert_eq!(s.guessed(), 2);
    act(&mut s, &opp, Action::Flag { i: 1 });
    act(&mut s, &opp, Action::Flag { i: 0 });
    assert!(s.flags.is_empty(), "a settled word can't be challenged again");
    let card = ThirtySeconds::public_view(&s).card.unwrap();
    assert!(card[0].struck && !card[0].kept && card[1].kept && !card[1].struck);

    let team = s.turn_team;
    act(&mut s, &e, Action::Done);
    assert_eq!(s.teams[team].pos, 2);
}

#[test]
fn teams_take_turns_and_explainers_rotate_within_each_team() {
    let mut s = ThirtySeconds::setup(&players(7), 9);
    act(&mut s, "a", Action::Teams { n: 3 });
    act(&mut s, "a", Action::Start);
    let first = s.turn_team;
    let mut seen: Vec<(usize, String)> = vec![];
    for _ in 0..9 {
        seen.push((s.turn_team, s.explainer.clone()));
        play_turn(&mut s, 0, 0);
    }
    for (k, (team, _)) in seen.iter().enumerate() {
        assert_eq!(*team, (first + k) % 3, "teams go round in order");
    }
    for t in 0..3 {
        let order: Vec<&String> = seen.iter().filter(|x| x.0 == t).map(|x| &x.1).collect();
        let members = &s.teams[t].members;
        for (k, e) in order.iter().enumerate() {
            assert_eq!(**e, members[k % members.len()], "team {t} rotates its explainer");
        }
    }
}

#[test]
fn the_first_team_to_reach_the_finish_wins_and_a_rematch_resets() {
    let mut s = started(4, 21);
    let lead = s.turn_team;
    while s.phase != Phase::Over {
        let mine = s.turn_team == lead;
        play_turn(&mut s, if mine { 5 } else { 1 }, 0);
    }
    assert_eq!(s.winner, Some(lead));
    assert_eq!(s.teams[lead].pos, s.track, "the pawn stops on the finish");
    assert!(s.teams.iter().enumerate().all(|(i, t)| i == lead || t.pos < s.track));
    assert_eq!(s.turn_team, lead);
    // Nothing happens at the end but a rematch or regroup.
    let e = s.explainer.clone();
    act(&mut s, &e, Action::Roll);
    assert_eq!(s.phase, Phase::Over);
    let pv = ThirtySeconds::public_view(&s);
    assert!(pv.card.is_some(), "the winning card stays on the main screen");
    act(&mut s, "b", Action::Rematch);
    assert_eq!(s.phase, Phase::Roll);
    assert_eq!(s.game, 2);
    assert!(s.teams.iter().all(|t| t.pos == 0));
    assert_eq!(s.winner, None);
    while s.phase != Phase::Over {
        play_turn(&mut s, 5, 0);
    }
    act(&mut s, "c", Action::Regroup);
    assert_eq!(s.phase, Phase::Setup);
    act(&mut s, "a", Action::Start);
    assert_eq!(s.phase, Phase::Roll);
}

#[test]
fn a_long_track_takes_longer() {
    let mut s = ThirtySeconds::setup(&players(4), 4);
    act(&mut s, "a", Action::Track { n: 40 });
    act(&mut s, "a", Action::Start);
    let mut turns = 0;
    while s.phase != Phase::Over {
        play_turn(&mut s, 5, 0);
        turns += 1;
    }
    assert_eq!(turns, 8 * 2 - 1, "five a turn: 8 turns for the first team");
}

// --------------------------------------------------------- hidden words

#[test]
fn no_word_leaks_before_the_reveal() {
    let mut s = started(6, 31);
    let words: Vec<String> = s.card.iter().map(|w| w.word.clone()).collect();
    let e = s.explainer.clone();
    let check = |s: &State, explainer_sees: bool| {
        let public = json(&ThirtySeconds::public_view(s));
        for w in &words {
            assert!(!public.contains(&format!("\"{w}\"")), "public view shows {w} in {:?}", s.phase);
        }
        for p in &s.order {
            let private = json(&ThirtySeconds::private_view(s, p));
            let sees = words.iter().any(|w| private.contains(&format!("\"{w}\"")));
            assert_eq!(sees, explainer_sees && *p == e, "{p} in {:?}", s.phase);
        }
        let spectator = json(&ThirtySeconds::private_view(s, "zz"));
        assert!(words.iter().all(|w| !spectator.contains(&format!("\"{w}\""))));
        // Nor the next cards, nor the bots' plan.
        for w in s.deck.iter().rev().take(20) {
            assert!(!public.contains(&format!("\"{}\"", w.word)));
        }
        assert!(!public.contains("bot_goal") && !public.contains("skill") && !public.contains("deck"));
    };
    check(&s, false);
    act(&mut s, &e, Action::Roll);
    check(&s, false);
    act(&mut s, &e, Action::Go);
    check(&s, true);
    act(&mut s, &e, Action::Got { i: 2 });
    check(&s, true);
    let pv = ThirtySeconds::public_view(&s);
    assert_eq!((pv.ticked, pv.guessed), (1, 1), "the count shows, not the word");
    let t = s.turn;
    act(&mut s, &e, Action::Timeup { turn: t });
    // Revealed: everyone sees all five, with the ticks.
    let public = json(&ThirtySeconds::public_view(&s));
    assert!(words.iter().all(|w| public.contains(&format!("\"{w}\""))));
    let card = ThirtySeconds::public_view(&s).card.unwrap();
    assert_eq!(card.iter().map(|w| w.got).collect::<Vec<_>>(), vec![false, false, true, false, false]);
}

// ---------------------------------------------------------------- words

#[test]
fn no_word_twice_until_the_pool_is_dealt() {
    let mut s = ThirtySeconds::setup(&players(4), 8);
    act(&mut s, "b", Action::Custom { mode: Mode::Mine, text: own_list(62) });
    assert_eq!(s.mode, Mode::Mine);
    act(&mut s, "a", Action::Track { n: 40 });
    act(&mut s, "a", Action::Start);
    let mut dealt: Vec<String> = vec![];
    for _ in 0..12 {
        dealt.extend(s.card.iter().map(|w| w.word.clone()));
        play_turn(&mut s, 0, 0);
    }
    let set: HashSet<&String> = dealt.iter().collect();
    assert_eq!(set.len(), 60, "12 cards of 5 different words");
    assert!(dealt.iter().all(|w| w.starts_with("ownword")));
    // The 13th card takes the 2 left, then a fresh round of the others.
    let thirteenth: Vec<String> = s.card.iter().map(|w| w.word.clone()).collect();
    assert_eq!(thirteenth.iter().filter(|w| !set.contains(w)).count(), 2, "{thirteenth:?}");
    assert_eq!(thirteenth.iter().collect::<HashSet<_>>().len(), 5);
}

#[test]
fn a_rematch_keeps_dealing_fresh_words() {
    let mut s = started(4, 13);
    let mut dealt = HashSet::new();
    for _ in 0..2 {
        while s.phase != Phase::Over {
            for w in &s.card {
                assert!(dealt.insert(w.word.to_lowercase()), "{} dealt twice", w.word);
            }
            play_turn(&mut s, 5, 0);
        }
        act(&mut s, "a", Action::Rematch);
    }
}

#[test]
fn parse_own_words() {
    let p = parse_custom("# comment\n  ice   cream \n\nAnimals | Giraffe\nICE CREAM\na | b | c\n  | \n!!!\n");
    assert_eq!(p.words, vec![Word { word: "ice cream".into(), cat: "".into() }, Word { word: "Giraffe".into(), cat: "Animals".into() }]);
    assert_eq!(p.skipped, vec![(5, "duplicate"), (6, "more than one |"), (7, "no word"), (8, "no letters")]);
    let long = "x".repeat(41);
    assert_eq!(parse_custom(&long).skipped, vec![(1, "too long")]);
    let many: String = (0..600).map(|i| format!("w{i}\n")).collect();
    let p = parse_custom(&many);
    assert_eq!(p.words.len(), content::MAX_CUSTOM);
    assert_eq!(p.skipped.len(), 100);
}

#[test]
fn own_words_modes_and_minimums() {
    let mut s = ThirtySeconds::setup(&players(4), 3);
    act(&mut s, "c", Action::Custom { mode: Mode::Mine, text: own_list(59) });
    assert_eq!(s.mode, Mode::Builtin, "Mine only needs 60 words");
    act(&mut s, "c", Action::Custom { mode: Mode::Mix, text: "# nothing\n".into() });
    assert_eq!(s.mode, Mode::Builtin, "Mix needs one word");
    act(&mut s, "c", Action::Custom { mode: Mode::Mix, text: "zebra crossing\nownword".into() });
    assert_eq!(s.mode, Mode::Mix);
    assert_eq!(s.custom_by.as_deref(), Some("c"));
    assert_eq!(s.pool().len(), pack("english").unwrap().size() + 1, "a word already in a pack counts once");
    act(&mut s, "d", Action::Custom { mode: Mode::Mine, text: own_list(60) + "dup\nDup\n" });
    assert_eq!((s.mode, s.custom.len(), s.skipped), (Mode::Mine, 61, 1));
    assert_eq!(s.pool().len(), 61);
    let pv = ThirtySeconds::public_view(&s);
    assert_eq!((pv.custom.words, pv.custom.by.as_deref(), pv.pool), (61, Some("d"), 61));
    assert!(!json(&pv).contains("ownword"), "the main screen shows only a count");
    act(&mut s, "a", Action::Start);
    assert!(s.card.iter().all(|w| w.word.starts_with("ownword") || w.word == "dup"));
    // Built-in forgets the list (but only in setup).
    act(&mut s, "a", Action::Custom { mode: Mode::Builtin, text: String::new() });
    assert_eq!(s.mode, Mode::Mine);
}

#[test]
fn own_words_carry_their_category() {
    let mut s = ThirtySeconds::setup(&players(4), 3);
    let text: String = (0..60).map(|i| format!("Fruit | fruit{i}\n")).collect();
    act(&mut s, "a", Action::Custom { mode: Mode::Mine, text });
    act(&mut s, "a", Action::Start);
    assert!(s.card.iter().all(|w| w.cat == "Fruit"));
}

// ----------------------------------------------------------------- bots

fn all_bot_game(n: usize, teams: usize, seed: u64, custom: Option<String>) -> State {
    let mut s = ThirtySeconds::setup(&bots(n), seed);
    if let Some(text) = custom {
        act(&mut s, "a", Action::Custom { mode: Mode::Mix, text });
    }
    act(&mut s, "a", Action::Teams { n: teams });
    assert_eq!(s.teams.len(), teams);
    let steps = bot_playout::<ThirtySeconds>(&mut s, &pids(n), 20_000);
    assert_eq!(s.phase, Phase::Over, "{n} bots in {teams} teams, seed {seed}: stuck in {:?} after {steps}", s.phase);
    assert!(s.winner.is_some());
    s
}

#[test]
fn bots_play_whole_games_for_every_team_count() {
    for n in 4..=10 {
        for teams in MIN_TEAMS..=max_teams(n) {
            let seeds = if n == 4 { 3 } else { 1 };
            for seed in 0..seeds {
                let s = all_bot_game(n, teams, seed * 31 + n as u64 + teams as u64, None);
                let w = s.winner.unwrap();
                assert_eq!(s.teams[w].pos, TRACKS[0], "a table of bots plays the short track");
            }
        }
    }
}

#[test]
fn bots_play_with_own_words_in_the_mix() {
    let s = all_bot_game(5, 2, 77, Some(own_list(10)));
    assert_eq!(s.mode, Mode::Mix);
}

#[test]
fn a_demo_turn_takes_few_bot_steps() {
    let mut s = ThirtySeconds::setup(&bots(4), 5);
    let steps = bot_playout::<ThirtySeconds>(&mut s, &pids(4), 20_000);
    let turns = s.turn as usize;
    assert!(steps <= turns * 11 + 5, "{steps} steps for {turns} turns");
    assert!(turns <= 50, "{turns} turns");
}

#[test]
fn bot_explainers_get_about_three_words_across() {
    let mut total = 0;
    let games = 400;
    for seed in 0..games {
        let mut s = ThirtySeconds::setup(&bots(4), seed);
        act(&mut s, "a", Action::Start);
        let e = s.explainer.clone();
        while s.phase != Phase::Review {
            let a = ThirtySeconds::bot(&mut s, &e).expect("the explainer always acts");
            act(&mut s, &e, a);
        }
        total += s.got.iter().filter(|&&g| g).count();
    }
    let avg = total as f64 / games as f64;
    assert!((2.6..=3.4).contains(&avg), "average {avg}");
}

#[test]
fn bots_never_return_a_no_op_and_rest_when_idle() {
    for seed in 0..4 {
        let n = 4 + seed as usize * 2;
        let mut s = ThirtySeconds::setup(&bots(n), seed);
        let mut steps = 0;
        while s.phase != Phase::Over && steps < 5000 {
            let mut acted = false;
            for p in pids(n) {
                let before = json(&s);
                let mut probe = s.clone();
                if let Some(a) = ThirtySeconds::bot(&mut probe, &p) {
                    let mut after = probe.clone();
                    ThirtySeconds::action(&mut after, &p, a);
                    assert_ne!(json(&after), json(&probe), "bot {p} returned a no-op in {:?}", s.phase);
                    s = after;
                    acted = true;
                    steps += 1;
                } else {
                    assert_eq!(json(&probe), before, "an idle bot leaves the state alone");
                }
            }
            assert!(acted, "someone acts in {:?}", s.phase);
        }
        assert_eq!(s.phase, Phase::Over);
        for p in pids(n) {
            assert!(ThirtySeconds::bot(&mut s, &p).is_none(), "bots rest at game over");
        }
    }
}

#[test]
fn a_human_explainer_with_bot_teammates_does_the_ticking() {
    // a is a person; b, c, d are bots. Put a with one bot.
    let mut ps = bots(4);
    ps[0].bot = false;
    let mut s = ThirtySeconds::setup(&ps, 12);
    while s.team_of("a") != s.team_of("b") {
        act(&mut s, "a", Action::Shuffle);
    }
    assert!(ThirtySeconds::bot(&mut s.clone(), "b").is_none(), "bots wait for the host");
    act(&mut s, "a", Action::Start);
    // Bots play until it's a's turn to explain.
    for _ in 0..500 {
        if s.explainer == "a" {
            break;
        }
        bot_playout::<ThirtySeconds>(&mut s, &pids(4)[1..], 1);
    }
    assert_eq!(s.explainer, "a");
    assert_eq!(s.phase, Phase::Roll);
    for p in ["b", "c", "d"] {
        assert!(ThirtySeconds::bot(&mut s.clone(), p).is_none(), "{p} waits for the roll");
    }
    act(&mut s, "a", Action::Roll);
    act(&mut s, "a", Action::Go);
    for p in ["b", "c", "d"] {
        assert!(ThirtySeconds::bot(&mut s.clone(), p).is_none(), "{p} leaves the explaining to a");
    }
    act(&mut s, "a", Action::Got { i: 1 });
    let t = s.turn;
    act(&mut s, "a", Action::Timeup { turn: t });
    // The bots on the other team don't challenge.
    for p in ["b", "c", "d"] {
        assert!(ThirtySeconds::bot(&mut s.clone(), p).is_none());
    }
    act(&mut s, "a", Action::Done);
    assert_ne!(s.explainer, "a");
}

#[test]
fn a_bot_explainer_accepts_challenges_and_waits_for_them() {
    let mut ps = bots(4);
    ps[0].bot = false;
    let mut s = ThirtySeconds::setup(&ps, 40);
    act(&mut s, "a", Action::Start);
    for _ in 0..500 {
        if s.explainer != "a" && s.phase == Phase::Review && s.guessed() > 0 && s.team_of("a") != Some(s.turn_team) {
            break;
        }
        if s.explainer == "a" {
            play_turn(&mut s, 1, 0);
        } else {
            bot_playout::<ThirtySeconds>(&mut s, &pids(4)[1..], 1);
        }
    }
    assert_eq!(s.phase, Phase::Review);
    assert_eq!(s.beat, 0, "the bot leaves the words up first");
    let i = s.got.iter().position(|&g| g).unwrap();
    act(&mut s, "a", Action::Flag { i });
    let e = s.explainer.clone();
    let before = s.guessed();
    let a = ThirtySeconds::bot(&mut s, &e).unwrap();
    assert!(matches!(a, Action::Accept { i: j } if j == i));
    act(&mut s, &e, a);
    assert_eq!(s.guessed(), before - 1);
}

#[test]
fn a_seat_that_turns_bot_mid_turn_finishes_it() {
    let mut s = started(4, 17);
    let e = s.explainer.clone();
    act(&mut s, &e, Action::Roll);
    act(&mut s, &e, Action::Go);
    act(&mut s, &e, Action::Got { i: 0 });
    // The person leaves; the bot takes the same pid and plays on.
    let mut steps = 0;
    while s.phase != Phase::Roll && steps < 50 {
        let a = ThirtySeconds::bot(&mut s, &e).expect("acts");
        act(&mut s, &e, a);
        steps += 1;
    }
    assert_eq!(s.phase, Phase::Roll);
    assert!(s.last.as_ref().unwrap().guessed >= 1);
}

// ------------------------------------------------------------ plumbing

#[test]
fn json_round_trip() {
    let st = json_setup::<ThirtySeconds>(&json(&players(5)), 3).unwrap();
    let st = json_action::<ThirtySeconds>(&st, "a", r#"{"type":"teams","n":2}"#).unwrap();
    let st = json_action::<ThirtySeconds>(&st, "b", r#"{"type":"custom","mode":"mix","text":"Fruit | kumquat"}"#).unwrap();
    let st = json_action::<ThirtySeconds>(&st, "a", r#"{"type":"timer","secs":45}"#).unwrap();
    let st = json_action::<ThirtySeconds>(&st, "a", r#"{"type":"start"}"#).unwrap();
    let s: State = serde_json::from_str(&st).unwrap();
    assert_eq!((s.phase, s.timer, s.mode), (Phase::Roll, 45, Mode::Mix));
    let e = s.explainer.clone();
    let st = json_action::<ThirtySeconds>(&st, &e, r#"{"type":"roll"}"#).unwrap();
    let st = json_action::<ThirtySeconds>(&st, &e, r#"{"type":"go"}"#).unwrap();
    let st = json_action::<ThirtySeconds>(&st, &e, r#"{"type":"got","i":1}"#).unwrap();
    let st = json_action::<ThirtySeconds>(&st, "c", &format!(r#"{{"type":"timeup","turn":{}}}"#, s.turn)).unwrap();
    let pv: serde_json::Value = serde_json::from_str(&json_public_view::<ThirtySeconds>(&st).unwrap()).unwrap();
    assert_eq!(pv["phase"], "review");
    assert_eq!(pv["card"].as_array().unwrap().len(), 5);
    assert_eq!(pv["teams"][0]["name"], "Red");
    let me: serde_json::Value = serde_json::from_str(&json_private_view::<ThirtySeconds>(&st, &e).unwrap()).unwrap();
    assert_eq!(me["explaining"], true);
    assert_eq!(me["explainer"], e.as_str());
    let spec: serde_json::Value = serde_json::from_str(&json_private_view::<ThirtySeconds>(&st, "zz").unwrap()).unwrap();
    assert_eq!(spec["spectator"], true);
    assert!(json_action::<ThirtySeconds>(&st, "a", r#"{"type":"bogus"}"#).is_err());
    // A bot step for the explainer's seat: it leaves the reveal up a beat.
    let next = json_bot_step::<ThirtySeconds>(&st, &e).unwrap().expect("the explainer's seat acts");
    let s: State = serde_json::from_str(&next).unwrap();
    assert_eq!((s.phase, s.beat), (Phase::Review, 1));
    assert!(json_bot_step::<ThirtySeconds>(&st, "zz").unwrap().is_none());
}
