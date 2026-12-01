use super::*;
use couchlink_core::{bot_playout, json_action, json_bot_step, json_private_view, json_public_view, json_setup, players};
use serde_json::{json, Value};
use std::collections::BTreeSet;

fn act(s: &mut State, pid: &str, a: Value) {
    Hitster::action(s, pid, serde_json::from_value(a).unwrap());
}

fn fresh(n: usize) -> State {
    Hitster::setup(&players(n), 42)
}

fn started(n: usize) -> State {
    let mut s = fresh(n);
    act(&mut s, "a", json!({"type": "start"}));
    assert_eq!(s.phase, Phase::Place);
    s
}

fn bots(n: usize) -> Vec<Player> {
    let mut ps = players(n);
    for p in &mut ps {
        p.bot = true;
    }
    ps
}

/// A built-in card of this year that nobody holds.
fn song_of(s: &State, year: u16) -> Card {
    let used: Vec<Card> = s.lines.values().flatten().copied().chain(s.cur).collect();
    (0..songs().len() as u16)
        .map(|id| Card { own: false, id })
        .find(|c| songs()[c.id as usize].year == year && !used.contains(c))
        .expect("a song of that year")
}

/// Sets every timeline to cards of these years, and the card to place.
fn rig(s: &mut State, lines: &[(&str, &[u16])], cur: u16) {
    for (p, years) in lines {
        s.lines.insert(p.to_string(), vec![]);
        for &y in *years {
            let c = song_of(s, y);
            s.lines.get_mut(*p).unwrap().push(c);
        }
    }
    s.cur = None;
    s.cur = Some(song_of(s, cur));
}

fn years(s: &State, p: &str) -> Vec<u16> {
    s.lines[p].iter().map(|&c| s.year(c)).collect()
}

// ------------------------------------------------------------------ cards

#[test]
fn songs_are_sane() {
    assert!(songs().len() >= 400, "only {} songs", songs().len());
    let mut seen = BTreeSet::new();
    let mut decades = BTreeMap::new();
    for (i, Song { title: t, artist: a, year: y }) in songs().iter().enumerate() {
        assert!(!t.trim().is_empty() && !a.trim().is_empty(), "#{i} empty");
        assert_eq!(t.trim(), t);
        assert!(t.chars().count() <= custom::MAX_TITLE && a.chars().count() <= custom::MAX_ARTIST, "#{i} {t} too long");
        assert!((1950..=2024).contains(y), "#{i} {t} {y}");
        assert!(seen.insert(format!("{}|{}", t.to_lowercase(), a.to_lowercase())), "duplicate {t} by {a}");
        *decades.entry(y / 10 * 10).or_insert(0) += 1;
    }
    assert_eq!(decades.len(), 8, "the 1950s to the 2020s: {decades:?}");
    for (d, n) in decades {
        assert!(n >= 40, "the {d}s have only {n} songs");
    }
}

#[test]
fn slots_and_fits() {
    let ys = [1970, 1985, 1985, 2001];
    assert_eq!(slot_range(&ys, 0), (YEAR_MIN, 1970));
    assert_eq!(slot_range(&ys, 2), (1985, 1985));
    assert_eq!(slot_range(&ys, 4), (2001, YEAR_MAX));
    assert!(fits(&ys, 0, 1960) && fits(&ys, 0, 1970) && !fits(&ys, 0, 1971));
    assert!(fits(&ys, 1, 1985) && fits(&ys, 2, 1985) && fits(&ys, 3, 1985) && !fits(&ys, 2, 1986));
    assert!(fits(&ys, 4, 2001) && fits(&ys, 4, 2024) && !fits(&ys, 4, 2000));
    assert!(!fits(&ys, 5, 2024));
    assert!(fits(&[], 0, 1999));
}

// ------------------------------------------------------------------ setup

#[test]
fn setup_config_and_start() {
    let mut s = fresh(3);
    assert_eq!(s.phase, Phase::Setup);
    assert_eq!((s.target, s.clue), (DEFAULT_TARGET, Clue::Both));
    act(&mut s, "b", json!({"type": "config", "target": 5}));
    assert_eq!(s.target, DEFAULT_TARGET, "only the host sets up");
    act(&mut s, "a", json!({"type": "config", "target": 7}));
    assert_eq!(s.target, DEFAULT_TARGET, "not one of the choices");
    act(&mut s, "a", json!({"type": "config", "target": 5, "clue": "artist"}));
    assert_eq!((s.target, s.clue), (5, Clue::Artist));
    act(&mut s, "b", json!({"type": "start"}));
    assert_eq!(s.phase, Phase::Setup, "only the host starts");
    act(&mut s, "zz", json!({"type": "start"}));
    assert_eq!(s.phase, Phase::Setup);
    act(&mut s, "a", json!({"type": "start"}));
    assert_eq!(s.phase, Phase::Place);
    assert_eq!(s.active_pid(), "a");
    for p in &s.order {
        assert_eq!(s.lines[p].len(), 1, "a starting card each");
        assert_eq!(s.tokens[p], START_TOKENS);
    }
    assert!(s.cur.is_some());
    assert_eq!(s.deck.len(), songs().len() - 4);
    // Setup actions are over.
    act(&mut s, "a", json!({"type": "config", "target": 8}));
    assert_eq!(s.target, 5);
}

#[test]
fn only_the_active_player_places_and_only_in_a_real_gap() {
    let mut s = started(3);
    rig(&mut s, &[("a", &[1970, 1990])], 1980);
    let before = serde_json::to_string(&s).unwrap();
    act(&mut s, "b", json!({"type": "place", "slot": 1}));
    act(&mut s, "a", json!({"type": "place", "slot": 3}));
    act(&mut s, "a", json!({"type": "challenge", "slot": 0}));
    act(&mut s, "a", json!({"type": "next"}));
    act(&mut s, "a", json!({"type": "place", "slot": 1, "year": 1995}));
    act(&mut s, "a", json!({"type": "place", "slot": 1, "turn": 99}));
    assert_eq!(serde_json::to_string(&s).unwrap(), before, "illegal moves change nothing");
    act(&mut s, "a", json!({"type": "place", "slot": 1, "year": 1975}));
    assert_eq!(s.phase, Phase::Challenge);
    assert_eq!(s.waiting(), vec!["b", "c"]);
}

// ------------------------------------------------------------ placements

#[test]
fn a_right_placement_keeps_the_card() {
    let mut s = started(2);
    s.tokens.insert("b".into(), 0);
    rig(&mut s, &[("a", &[1970, 1990])], 1980);
    act(&mut s, "a", json!({"type": "place", "slot": 1}));
    assert_eq!(s.phase, Phase::Reveal, "nobody can challenge: straight to the reveal");
    assert_eq!(years(&s, "a"), vec![1970, 1980, 1990]);
    let o = s.outcome.clone().unwrap();
    assert!(o.right && !o.exact);
    assert_eq!((o.taker.as_deref(), o.at), (Some("a"), 1));
    assert_eq!(s.tokens["a"], START_TOKENS);
}

#[test]
fn a_wrong_placement_loses_the_card() {
    let mut s = started(2);
    s.tokens.insert("b".into(), 0);
    rig(&mut s, &[("a", &[1970, 1990])], 1980);
    let card = s.cur.unwrap();
    act(&mut s, "a", json!({"type": "place", "slot": 2}));
    assert_eq!(s.phase, Phase::Reveal);
    assert_eq!(years(&s, "a"), vec![1970, 1990]);
    let o = s.outcome.clone().unwrap();
    assert!(!o.right && o.taker.is_none());
    assert!(s.discard.contains(&card));
}

#[test]
fn equal_years_fit_on_either_side() {
    let mut s = started(2);
    s.tokens.insert("b".into(), 0);
    rig(&mut s, &[("a", &[1980])], 1980);
    act(&mut s, "a", json!({"type": "place", "slot": 0}));
    assert!(s.outcome.as_ref().unwrap().right);
}

#[test]
fn the_exact_year_earns_a_token_up_to_the_cap() {
    let mut s = started(2);
    s.tokens.insert("b".into(), 0);
    rig(&mut s, &[("a", &[1970, 1990])], 1980);
    act(&mut s, "a", json!({"type": "place", "slot": 1, "year": 1980}));
    let o = s.outcome.clone().unwrap();
    assert!(o.right && o.exact && o.guess == Some(1980));
    assert_eq!(s.tokens["a"], START_TOKENS + 1);

    let mut s = started(2);
    s.tokens.insert("a".into(), MAX_TOKENS);
    s.tokens.insert("b".into(), 0);
    rig(&mut s, &[("a", &[1970])], 1980);
    act(&mut s, "a", json!({"type": "place", "slot": 1, "year": 1980}));
    assert_eq!(s.tokens["a"], MAX_TOKENS);

    // A near miss earns nothing but keeps the card.
    let mut s = started(2);
    s.tokens.insert("b".into(), 0);
    rig(&mut s, &[("a", &[1970])], 1980);
    act(&mut s, "a", json!({"type": "place", "slot": 1, "year": 1981}));
    assert!(s.outcome.as_ref().unwrap().right && !s.outcome.as_ref().unwrap().exact);
    assert_eq!(s.tokens["a"], START_TOKENS);
}

#[test]
fn skipping_costs_a_token_and_draws_a_new_card() {
    let mut s = started(2);
    let first = s.cur.unwrap();
    let turn = s.draws;
    act(&mut s, "b", json!({"type": "skip"}));
    assert_eq!(s.cur, Some(first), "not your turn");
    act(&mut s, "a", json!({"type": "skip"}));
    assert_ne!(s.cur, Some(first));
    assert!(s.discard.contains(&first));
    assert_eq!(s.tokens["a"], START_TOKENS - 1);
    assert_eq!(s.draws, turn + 1);
    assert_eq!(s.phase, Phase::Place);
    act(&mut s, "a", json!({"type": "skip", "turn": turn}));
    assert_eq!(s.tokens["a"], START_TOKENS - 1, "a late tap for the old card");
    act(&mut s, "a", json!({"type": "skip"}));
    assert_eq!(s.tokens["a"], 0);
    let c = s.cur;
    act(&mut s, "a", json!({"type": "skip"}));
    assert_eq!(s.cur, c, "no tokens left");
}

// ------------------------------------------------------------ challenges

#[test]
fn a_right_challenger_takes_the_card() {
    let mut s = started(3);
    rig(&mut s, &[("a", &[1970, 1990]), ("b", &[1960, 2000]), ("c", &[1975])], 1980);
    act(&mut s, "a", json!({"type": "place", "slot": 2}));
    assert_eq!(s.phase, Phase::Challenge);
    act(&mut s, "b", json!({"type": "challenge", "slot": 2}));
    assert!(s.challenges.is_empty(), "the active player's gap is taken");
    act(&mut s, "b", json!({"type": "challenge", "slot": 9}));
    assert!(s.challenges.is_empty());
    act(&mut s, "b", json!({"type": "challenge", "slot": 1}));
    assert_eq!(s.tokens["b"], START_TOKENS - 1);
    act(&mut s, "b", json!({"type": "challenge", "slot": 0}));
    assert_eq!(s.challenges.len(), 1, "one challenge each");
    act(&mut s, "c", json!({"type": "challenge", "slot": 1}));
    assert_eq!(s.challenges.len(), 1, "that gap is taken too");
    assert_eq!(s.phase, Phase::Challenge);
    act(&mut s, "c", json!({"type": "pass"}));
    assert_eq!(s.phase, Phase::Reveal);
    let o = s.outcome.clone().unwrap();
    assert!(!o.right);
    assert_eq!(o.taker.as_deref(), Some("b"));
    assert_eq!(years(&s, "b"), vec![1960, 1980, 2000], "into the challenger's own timeline, in order");
    assert_eq!(o.at, 1);
    assert_eq!(years(&s, "a"), vec![1970, 1990]);
    assert_eq!(s.tokens["c"], START_TOKENS, "passing is free");
}

#[test]
fn a_wrong_challenge_costs_the_token_and_the_placement_stands() {
    let mut s = started(2);
    rig(&mut s, &[("a", &[1970, 1990])], 1980);
    act(&mut s, "a", json!({"type": "place", "slot": 1}));
    act(&mut s, "b", json!({"type": "challenge", "slot": 0}));
    assert_eq!(s.phase, Phase::Reveal);
    assert_eq!(s.tokens["b"], START_TOKENS - 1);
    assert_eq!(s.outcome.as_ref().unwrap().taker.as_deref(), Some("a"));
}

#[test]
fn when_both_are_wrong_the_card_burns() {
    let mut s = started(2);
    rig(&mut s, &[("a", &[1970, 1990])], 1980);
    act(&mut s, "a", json!({"type": "place", "slot": 0}));
    act(&mut s, "b", json!({"type": "challenge", "slot": 2}));
    let o = s.outcome.clone().unwrap();
    assert!(!o.right && o.taker.is_none());
}

#[test]
fn players_without_tokens_are_not_waited_for_and_reveal_now_works() {
    let mut s = started(4);
    s.tokens.insert("d".into(), 0);
    rig(&mut s, &[("a", &[1970])], 1980);
    act(&mut s, "a", json!({"type": "place", "slot": 1}));
    assert_eq!(s.waiting(), vec!["b", "c"]);
    act(&mut s, "d", json!({"type": "pass"}));
    assert_eq!(s.passed.len(), 0);
    act(&mut s, "b", json!({"type": "pass"}));
    act(&mut s, "c", json!({"type": "reveal"}));
    assert_eq!(s.phase, Phase::Challenge, "only the active player or the host reveals");
    act(&mut s, "a", json!({"type": "reveal"}));
    assert_eq!(s.phase, Phase::Reveal);

    // On b's turn the host (a) may reveal too.
    let mut s = started(3);
    for p in ["b", "c"] {
        s.tokens.insert(p.into(), 0);
    }
    act(&mut s, "a", json!({"type": "place", "slot": 0}));
    act(&mut s, "a", json!({"type": "next"}));
    assert_eq!(s.active_pid(), "b");
    s.tokens.insert("c".into(), 1);
    act(&mut s, "b", json!({"type": "place", "slot": 0}));
    assert_eq!(s.phase, Phase::Challenge);
    assert_eq!(s.waiting(), vec!["a", "c"]);
    act(&mut s, "a", json!({"type": "reveal"}));
    assert_eq!(s.phase, Phase::Reveal);
}

// --------------------------------------------------------- turns and end

#[test]
fn turns_rotate_and_reaching_the_target_wins() {
    let mut s = started(3);
    s.target = 5;
    for p in ["b", "c"] {
        s.tokens.insert(p.into(), 0);
    }
    rig(&mut s, &[("a", &[1960, 1970, 1990, 2000])], 1980);
    act(&mut s, "a", json!({"type": "place", "slot": 2}));
    assert_eq!(s.phase, Phase::Reveal);
    assert_eq!(s.winners, vec!["a"]);
    act(&mut s, "b", json!({"type": "next"}));
    assert_eq!(s.phase, Phase::Reveal, "only the active player or the host moves on");
    act(&mut s, "a", json!({"type": "next"}));
    assert_eq!(s.phase, Phase::Over);
    act(&mut s, "c", json!({"type": "rematch"}));
    assert_eq!(s.phase, Phase::Setup);
    assert!(s.lines.values().all(Vec::is_empty));
    act(&mut s, "a", json!({"type": "start"}));
    assert_eq!(s.active_pid(), "b", "the next game starts one seat on");
    assert!(s.winners.is_empty());

    // Without a winner the turn passes on.
    let mut s = started(3);
    for p in ["b", "c"] {
        s.tokens.insert(p.into(), 0);
    }
    act(&mut s, "a", json!({"type": "place", "slot": 0}));
    let turn = s.draws;
    act(&mut s, "a", json!({"type": "next", "turn": turn - 1}));
    assert_eq!(s.phase, Phase::Reveal, "a late tap");
    act(&mut s, "a", json!({"type": "next", "turn": turn}));
    assert_eq!((s.phase, s.active_pid()), (Phase::Place, "b"));
    assert_eq!(s.draws, turn + 1);
}

#[test]
fn running_out_of_cards_ends_the_game_with_the_longest_timeline() {
    let mut s = fresh(2);
    let text: String = (0..20).map(|i| format!("Song {i} | Band {i} | {}\n", 1950 + i * 3)).collect();
    act(&mut s, "b", json!({"type": "custom", "mode": "mine", "text": text}));
    act(&mut s, "a", json!({"type": "config", "target": 12}));
    act(&mut s, "a", json!({"type": "start"}));
    s.deck.clear();
    s.discard.clear();
    let used: Vec<Card> = s.lines.values().flatten().copied().chain(s.cur).collect();
    let spare = (0..20).map(|id| Card { own: true, id }).find(|c| !used.contains(c)).unwrap();
    s.lines.get_mut("b").unwrap().push(spare);
    s.lines.get_mut("b").unwrap().sort_by_key(|&c| s.own[c.id as usize].year);
    for p in ["a", "b"] {
        s.tokens.insert(p.into(), 0);
    }
    act(&mut s, "a", json!({"type": "place", "slot": 0}));
    act(&mut s, "a", json!({"type": "next"}));
    assert_eq!(s.phase, Phase::Over);
    let la = s.lines["a"].len();
    assert_eq!(s.winners, if la == 2 { vec!["a", "b"] } else { vec!["b"] });
}

#[test]
fn lost_cards_never_come_back() {
    let mut s = started(2);
    s.deck.truncate(1);
    s.discard = vec![s.cur.unwrap()];
    assert!(draw(&mut s).is_some());
    assert!(draw(&mut s).is_none(), "the discards stay out");
}

// ------------------------------------------------------------------ views

/// A room whose own cards all have different years and unusual names.
fn own_room(n: usize, mode: &str) -> State {
    let mut s = fresh(n);
    let text: String = (0..30).map(|i| format!("Zork Tune {i} | Qwix Band {i} | {}\n", 1901 + i * 3)).collect();
    act(&mut s, "a", json!({"type": "custom", "mode": mode, "text": text}));
    s
}

#[test]
fn views_never_show_the_year_before_the_reveal() {
    for clue in ["both", "artist", "title"] {
        let mut s = own_room(3, "mine");
        act(&mut s, "a", json!({"type": "config", "clue": clue}));
        act(&mut s, "a", json!({"type": "start"}));
        for step in 0..2 {
            let c = s.cur.unwrap();
            let f = s.facts(c);
            let (year, title, artist) = (f.year.to_string(), f.title.to_string(), f.artist.to_string());
            let mut views = vec![serde_json::to_string(&Hitster::public_view(&s)).unwrap()];
            for p in ["a", "b", "c", "zz"] {
                views.push(serde_json::to_string(&Hitster::private_view(&s, p)).unwrap());
            }
            for v in &views {
                assert!(!v.contains(&year), "the year {year} leaks ({clue}, step {step})");
                assert!(!v.contains("\"deck\":["), "the deck order leaks");
                assert_eq!(v.contains(&format!("\"{title}\"")), clue != "artist", "title shown? ({clue})");
                assert_eq!(v.contains(&format!("\"{artist}\"")), clue != "title", "artist shown? ({clue})");
                // Undrawn cards never show.
                for d in &s.deck {
                    assert!(!v.contains(&format!("\"Zork Tune {}\"", d.id)), "an undrawn card leaks");
                }
            }
            if step == 0 {
                act(&mut s, "a", json!({"type": "place", "slot": 0}));
                assert_eq!(s.phase, Phase::Challenge);
            }
        }
        // The reveal shows it all.
        act(&mut s, "a", json!({"type": "reveal"}));
        let v = serde_json::to_value(Hitster::public_view(&s)).unwrap();
        assert!(v["reveal"]["card"]["year"].as_u64().is_some());
        assert!(v["card"].is_null());
    }
}

#[test]
fn spectators_and_flags() {
    let mut s = started(3);
    let v = serde_json::to_value(Hitster::private_view(&s, "zz")).unwrap();
    assert_eq!(v["spectator"], true);
    assert!(v.get("can_place").is_none());
    let a = serde_json::to_value(Hitster::private_view(&s, "a")).unwrap();
    assert_eq!((a["can_place"].clone(), a["can_skip"].clone(), a["my_turn"].clone()), (json!(true), json!(true), json!(true)));
    let b = serde_json::to_value(Hitster::private_view(&s, "b")).unwrap();
    assert_eq!((b["can_place"].clone(), b["can_challenge"].clone()), (json!(false), json!(false)));
    act(&mut s, "a", json!({"type": "place", "slot": 0}));
    let b = serde_json::to_value(Hitster::private_view(&s, "b")).unwrap();
    assert_eq!(b["can_challenge"], true);
    assert_eq!(b["slot"], 0);
    let a = serde_json::to_value(Hitster::private_view(&s, "a")).unwrap();
    assert_eq!(a["can_reveal"], true);
    assert_eq!(a["waiting"], json!(["b", "c"]));
}

// ------------------------------------------------------------------- bots

#[test]
fn bots_play_whole_games_for_every_table_size() {
    for n in 2..=8 {
        for seed in [1u64, 7, 99] {
            let mut s = Hitster::setup(&bots(n), seed);
            let pids = s.order.clone();
            let steps = bot_playout::<Hitster>(&mut s, &pids, 20_000);
            assert_eq!(s.phase, Phase::Over, "{n} bots, seed {seed}: stuck after {steps} steps in {:?}", s.phase);
            assert!(!s.winners.is_empty());
            let w = &s.winners[0];
            assert!(s.lines[w].len() >= s.target, "{n} bots: the winner has {} cards", s.lines[w].len());
            for p in &pids {
                let ys = years(&s, p);
                assert!(ys.windows(2).all(|w| w[0] <= w[1]), "timelines stay sorted: {ys:?}");
            }
        }
    }
}

#[test]
fn the_bot_never_returns_a_no_op() {
    for seed in [3u64, 11] {
        let mut s = Hitster::setup(&bots(4), seed);
        for _ in 0..3000 {
            if s.phase == Phase::Over {
                break;
            }
            let mut acted = false;
            for p in s.order.clone() {
                let mut probe = s.clone();
                if let Some(a) = Hitster::bot(&mut probe, &p) {
                    let before = serde_json::to_string(&probe).unwrap();
                    Hitster::action(&mut probe, &p, a);
                    assert_ne!(serde_json::to_string(&probe).unwrap(), before, "{p} returned a no-op in {:?}", s.phase);
                    s = probe;
                    acted = true;
                    break;
                }
            }
            assert!(acted, "nobody acts in {:?}", s.phase);
        }
        assert_eq!(s.phase, Phase::Over);
    }
}

#[test]
fn bots_know_their_songs_and_challenge_sometimes() {
    let (mut placed, mut right, mut challenges, mut won) = (0, 0, 0, 0);
    for seed in 0..12u64 {
        let mut s = Hitster::setup(&bots(4), seed);
        let pids = s.order.clone();
        let mut last = 0;
        for _ in 0..20_000 {
            let json = serde_json::to_string(&s).unwrap();
            let mut moved = false;
            for p in &pids {
                if let Ok(Some(next)) = json_bot_step::<Hitster>(&json, p) {
                    s = serde_json::from_str(&next).unwrap();
                    moved = true;
                    break;
                }
            }
            if let (Phase::Reveal, Some(o)) = (s.phase, &s.outcome) {
                if s.draws != last {
                    last = s.draws;
                    placed += 1;
                    right += o.right as u32;
                    challenges += s.challenges.len() as u32;
                    won += (!o.right && o.taker.is_some()) as u32;
                }
            }
            if !moved {
                break;
            }
        }
        assert_eq!(s.phase, Phase::Over);
    }
    let rate = right as f64 / placed as f64;
    assert!(rate > 0.6, "bots place right only {rate:.2} of the time");
    assert!(rate < 0.99, "bots are perfect ({rate:.2})");
    assert!(challenges > 0 && won > 0, "bots challenge ({challenges}) and win some ({won})");
}

#[test]
fn bots_are_idle_when_nothing_is_theirs_to_do() {
    let mut s = fresh(3);
    assert!(Hitster::bot(&mut s, "b").is_none(), "only the host starts");
    assert!(matches!(Hitster::bot(&mut s, "a"), Some(Action::Start)));
    let mut s = started(3);
    assert!(Hitster::bot(&mut s, "b").is_none());
    assert!(Hitster::bot(&mut s, "zz").is_none());
    act(&mut s, "a", json!({"type": "place", "slot": 0}));
    assert!(Hitster::bot(&mut s, "a").is_none(), "the active bot waits for challenges");
    assert!(Hitster::bot(&mut s, "b").is_some());
    act(&mut s, "b", json!({"type": "pass"}));
    assert!(Hitster::bot(&mut s, "b").is_none());
    act(&mut s, "c", json!({"type": "pass"}));
    assert_eq!(s.phase, Phase::Reveal);
    assert!(Hitster::bot(&mut s, "b").is_none());
    assert!(matches!(Hitster::bot(&mut s, "a"), Some(Action::Next { .. })));
    s.phase = Phase::Over;
    assert!(Hitster::bot(&mut s, "a").is_none());
}

#[test]
fn a_seat_can_turn_into_a_bot_mid_game() {
    let mut s = started(3);
    act(&mut s, "a", json!({"type": "place", "slot": 0}));
    act(&mut s, "b", json!({"type": "pass"}));
    // c leaves; its seat is played by a bot from here on.
    let pids = s.order.clone();
    bot_playout::<Hitster>(&mut s, &pids, 20_000);
    assert_eq!(s.phase, Phase::Over);
}

// ------------------------------------------------------------------- JSON

#[test]
fn json_bridge_round_trip() {
    let st = json_setup::<Hitster>(&serde_json::to_string(&players(3)).unwrap(), 5).unwrap();
    let st = json_action::<Hitster>(&st, "a", r#"{"type":"start"}"#).unwrap();
    let st = json_action::<Hitster>(&st, "a", r#"{"type":"place","slot":0,"year":1950}"#).unwrap();
    let back: State = serde_json::from_str(&st).unwrap();
    assert_eq!(back.phase, Phase::Challenge);
    assert_eq!(serde_json::to_string(&back).unwrap(), st);
    let pv: Value = serde_json::from_str(&json_public_view::<Hitster>(&st).unwrap()).unwrap();
    assert_eq!(pv["phase"], "challenge");
    assert_eq!(pv["slot"], 0);
    assert!(pv["card"]["title"].is_string());
    assert!(pv["card"].get("year").is_none());
    let me: Value = serde_json::from_str(&json_private_view::<Hitster>(&st, "b").unwrap()).unwrap();
    assert_eq!(me["can_challenge"], true);
    assert!(json_action::<Hitster>(&st, "a", r#"{"type":"nope"}"#).is_err());
}

// --------------------------------------------------------------- own cards

#[test]
fn own_cards_parse_with_reasons() {
    let text = "# family hits\n\
        Grandad's Waltz | The Uncles | 1962\n\
        \n\
        Only a title\n\
        Title | Artist\n\
        A | B | C | 1990\n\
        Summer Song |   Our   Band  | 85\n\
        Old Tune | Somebody | 1850\n\
        Future | Robots | 2031\n\
        grandad's waltz | the uncles | 1963\n\
        Our Song |  | 2001\n\
        Last One | Band | 2001";
    let (ok, bad) = parse_cards(text);
    assert_eq!(ok.len(), 2);
    assert_eq!(ok[0], OwnCard { title: "Grandad's Waltz".into(), artist: "The Uncles".into(), year: 1962 });
    assert_eq!(ok[1].year, 2001);
    let lines: Vec<usize> = bad.iter().map(|b| b.line).collect();
    assert_eq!(lines, vec![4, 5, 6, 7, 8, 9, 10, 11]);
    assert_eq!(bad[0].why, "Needs Title | Artist | Year");
    assert_eq!(bad[2].why, "Too many | (Title | Artist | Year)");
    assert_eq!(bad[3].why, "The year must be four digits, like 1985");
    assert_eq!(bad[4].why, "Year outside 1900–2030");
    assert_eq!(bad[6].why, "Already in the list");
    assert_eq!(bad[7].why, "The artist is empty");
    // Spaces are squeezed.
    let (ok, _) = parse_cards("  Summer   Song |  Our   Band | 1985  ");
    assert_eq!((ok[0].title.as_str(), ok[0].artist.as_str()), ("Summer Song", "Our Band"));
}

#[test]
fn own_cards_are_capped() {
    let text: String = (0..600).map(|i| format!("T{i} | A | {}\n", 1900 + i % 100)).collect();
    let (ok, bad) = parse_cards(&text);
    assert_eq!(ok.len(), MAX_ENTRIES);
    assert!(bad.iter().all(|b| b.why == "Over 500 cards"));
    let long = format!("{} | A | 1990", "x".repeat(81));
    assert_eq!(parse_cards(&long).1[0].why, "Title over 80 characters");
    let huge = "T | A | 1990\n".repeat(10_000);
    assert!(parse_cards(&huge).0.len() == 1, "repeats are skipped and the text is cut at {MAX_TEXT}");
}

#[test]
fn own_list_modes_and_minimums() {
    let few: String = (0..5).map(|i| format!("T{i} | A | 19{}0\n", 5 + i)).collect();
    let mut s = fresh(2);
    act(&mut s, "b", json!({"type": "custom", "mode": "mine", "text": few}));
    assert_eq!(s.mode, ListMode::Builtin, "Mine needs {MIN_MINE}");
    act(&mut s, "b", json!({"type": "custom", "mode": "mix", "text": few}));
    assert_eq!((s.mode, s.own.len(), s.list_by.as_deref()), (ListMode::Mix, 5, Some("b")));
    act(&mut s, "b", json!({"type": "custom", "mode": "mix", "text": "nothing good"}));
    assert_eq!(s.own.len(), 5, "an empty list changes nothing");
    act(&mut s, "a", json!({"type": "custom", "mode": "builtin"}));
    assert_eq!((s.mode, s.own.len(), s.list_by.clone()), (ListMode::Builtin, 0, None));
    let s2 = started(2);
    let mut s3 = s2.clone();
    act(&mut s3, "a", json!({"type": "custom", "mode": "mix", "text": few}));
    assert_eq!(s3.own.len(), 0, "only before the game");
}

#[test]
fn mix_deals_every_other_card_from_the_list() {
    let mut s = own_room(2, "mix");
    act(&mut s, "a", json!({"type": "start"}));
    // Starting cards and the first draw alternate built-in and own.
    let drawn: Vec<bool> = [s.lines["a"][0], s.lines["b"][0], s.cur.unwrap()].iter().map(|c| c.own).collect();
    assert_eq!(drawn, vec![false, true, false]);
    let own_left = s.deck.iter().filter(|c| c.own).count();
    assert_eq!(own_left, 29);
    let pv = serde_json::to_value(Hitster::public_view(&s)).unwrap();
    assert_eq!(pv["list"]["mode"], "mix");
    assert_eq!(pv["list"]["custom"], 30);
}

#[test]
fn mine_only_deals_only_own_cards_and_keeps_them_for_a_rematch() {
    let mut s = own_room(3, "mine");
    act(&mut s, "a", json!({"type": "start"}));
    assert!(s.lines.values().flatten().chain(s.cur.iter()).chain(s.deck.iter()).all(|c| c.own));
    assert_eq!(s.deck.len(), 30 - 4);
    s.phase = Phase::Over;
    act(&mut s, "b", json!({"type": "rematch"}));
    assert_eq!((s.mode, s.own.len()), (ListMode::Mine, 30));
}

#[test]
fn bots_play_whole_games_on_own_cards() {
    for n in [2, 4, 8] {
        for mode in ["mine", "mix"] {
            let mut s = own_room(n, mode);
            let pids = s.order.clone();
            let steps = bot_playout::<Hitster>(&mut s, &pids, 20_000);
            assert_eq!(s.phase, Phase::Over, "{n} bots on {mode}: stuck after {steps}");
            assert!(!s.winners.is_empty());
        }
    }
}

#[test]
fn bots_guess_own_cards_from_the_years_they_have_seen() {
    let mut s = own_room(2, "mine");
    act(&mut s, "a", json!({"type": "start"}));
    let c = s.cur.unwrap();
    let (m, sd) = belief(&s, "a", c);
    let mean = s.year(s.lines["a"][0]) as f64;
    assert!((m - mean).abs() <= 12.5 + 1e-9, "{m} vs {mean}");
    assert_eq!(sd, 10.0);
    // Built-in songs: the true year, give or take.
    let mut t = started(2);
    let c = t.cur.unwrap();
    let (m, sd) = belief(&t, "a", c);
    assert!((m - t.year(c) as f64).abs() <= 2.5 * sd + 1e-9);
    assert_eq!(belief(&t, "a", c), belief(&t, "a", c), "a steady memory");
    let _ = &mut t;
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
        assert!(p.songs.len() >= MIN_MINE, "{} is big enough to play on its own", p.id);
        assert!(p.default, "{}: every decade is on by default", p.id);
        let dup = couchlink_content::duplicates(p.songs.iter().map(|s| format!("{}|{}", s.title, s.artist)));
        assert!(dup.is_empty(), "{}: duplicates {dup:?}", p.id);
        let decade: u16 = p.id[..4].parse().unwrap();
        assert!(p.songs.iter().all(|s| s.year / 10 * 10 == decade), "{}: a song from another decade", p.id);
    }
    let dup = couchlink_content::duplicates(songs().iter().map(|s| format!("{}|{}", s.title, s.artist)));
    assert!(dup.is_empty(), "across packs: {dup:?}");
}

/// The songs as they were before they moved to content/hitster: the
/// default packs deal exactly the same cards in the same order.
#[test]
fn default_packs_are_the_old_list() {
    let counts: Vec<(String, usize)> = packs().iter().map(|p| (p.id.clone(), p.songs.len())).collect();
    let want = [("1950s", 67), ("1960s", 81), ("1970s", 81), ("1980s", 84), ("1990s", 74), ("2000s", 79), ("2010s", 72), ("2020s", 56)];
    assert_eq!(counts, want.iter().map(|(i, n)| (i.to_string(), *n)).collect::<Vec<_>>());
    assert_eq!(songs().len(), 594);
    assert_eq!(packs::pool(&packs::default_packs()), (0..594).collect::<Vec<u16>>());
    assert_eq!(songs()[0], Song { title: "Mona Lisa".into(), artist: "Nat King Cole".into(), year: 1950 });
    assert_eq!(fresh(3).packs, packs::default_packs());
}

#[test]
fn host_toggles_packs() {
    let mut s = fresh(3);
    let all = packs::default_packs();
    act(&mut s, "b", json!({"type": "packs", "ids": ["1980s"]}));
    assert_eq!(s.packs, all, "only the host picks packs");
    act(&mut s, "a", json!({"type": "packs", "ids": []}));
    assert_eq!(s.packs, all, "at least one pack stays on");
    act(&mut s, "a", json!({"type": "packs", "ids": ["nope"]}));
    assert_eq!(s.packs, all, "unknown packs change nothing");
    act(&mut s, "a", json!({"type": "packs", "ids": ["1990s", "1980s", "nope", "1980s"]}));
    assert_eq!(s.packs, ids(&["1980s", "1990s"]), "display order, known packs once");
    let v = Hitster::public_view(&s);
    assert_eq!(v.list.size, 84 + 74);
    assert_eq!(v.packs.iter().filter(|p| p.on).map(|p| p.id.as_str()).collect::<Vec<_>>(), vec!["1980s", "1990s"]);
    act(&mut s, "a", json!({"type": "start"}));
    assert_eq!(s.deck.len(), 84 + 74 - 4);
    let dealt: Vec<Card> = s.deck.iter().copied().chain(s.cur).chain(s.lines.values().flatten().copied()).collect();
    assert!(dealt.iter().all(|&c| (1980..2000).contains(&s.year(c))), "only songs from the packs on");
    act(&mut s, "a", json!({"type": "packs", "ids": ["1950s"]}));
    assert_eq!(s.packs, ids(&["1980s", "1990s"]), "only during setup");
}

#[test]
fn packs_combine_with_own_cards() {
    let mut s = fresh(2);
    act(&mut s, "a", json!({"type": "packs", "ids": ["2020s"]}));
    act(&mut s, "b", json!({"type": "custom", "mode": "mix", "text": "Song A | Band | 1975
Song B | Band | 1976"}));
    assert_eq!(Hitster::public_view(&s).list.size, 56 + 2);
    act(&mut s, "a", json!({"type": "start"}));
    let dealt: Vec<Card> = s.deck.iter().copied().chain(s.cur).chain(s.lines.values().flatten().copied()).collect();
    assert_eq!(dealt.len(), 58);
    assert!(dealt.iter().all(|&c| c.own || s.year(c) >= 2020));
    // Mine only ignores the packs.
    let mut s = fresh(2);
    act(&mut s, "a", json!({"type": "packs", "ids": ["2020s"]}));
    let text: String = (0..MIN_MINE).map(|i| format!("Song {i} | Band | {}
", 1960 + i)).collect();
    act(&mut s, "a", json!({"type": "custom", "mode": "mine", "text": text}));
    assert_eq!(Hitster::public_view(&s).list.size, MIN_MINE);
}

#[test]
fn bots_play_with_one_pack() {
    let ps = bots(3);
    let pids: Vec<String> = ps.iter().map(|p| p.pid.clone()).collect();
    let mut s = Hitster::setup(&ps, 9);
    act(&mut s, "a", json!({"type": "packs", "ids": ["1960s"]}));
    bot_playout::<Hitster>(&mut s, &pids, 20_000);
    assert_eq!(s.phase, Phase::Over);
    assert_eq!(s.packs, ids(&["1960s"]));
}
