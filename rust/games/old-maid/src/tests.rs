use super::*;
use couchlink_core::{bot_playout, json_action, json_bot_step, json_private_view, json_public_view, json_setup, players};
use serde_json::{json, Value};

fn act(s: &mut State, pid: &str, a: Value) {
    OldMaid::action(s, pid, serde_json::from_value(a).unwrap());
}

fn started(n: usize, seed: u64, rounds: u8) -> State {
    let mut s = OldMaid::setup(&players(n), seed);
    act(&mut s, "a", json!({"type": "rounds", "n": rounds}));
    s
}

fn total(s: &State) -> usize {
    s.pile.len() * 2 + s.seats.values().map(|x| x.hand.len()).sum::<usize>()
}

fn c(r: u8, suit: u8) -> Card {
    Card { id: suit * 13 + r - 1, r, s: suit }
}

/// A round in progress with chosen hands; `turn` draws first.
fn rigged(hands: &[&[(u8, u8)]], turn: usize) -> State {
    let mut s = started(hands.len(), 1, 3);
    for (i, h) in hands.iter().enumerate() {
        let p = s.order[i].clone();
        s.seats.get_mut(&p).unwrap().hand = h.iter().map(|&(r, su)| c(r, su)).collect();
    }
    s.pile.clear();
    s.log.clear();
    s.turn = turn;
    s.eye = None;
    s
}

fn unchanged(s: &mut State, pid: &str, a: Value) {
    let before = serde_json::to_string(s).unwrap();
    act(s, pid, a);
    assert_eq!(serde_json::to_string(s).unwrap(), before, "{pid} changed the state");
}

// ------------------------------------------------------------------ setup

#[test]
fn the_deck_has_51_cards_and_three_queens() {
    let d = deck();
    assert_eq!(d.len(), DECK_SIZE);
    assert_eq!(d.iter().filter(|c| c.r == QUEEN).count(), 3);
    for r in 1..=13 {
        if r != QUEEN {
            assert_eq!(d.iter().filter(|c| c.r == r).count(), 4);
        }
    }
    let mut ids: Vec<u8> = d.iter().map(|c| c.id).collect();
    ids.dedup();
    assert_eq!(ids.len(), DECK_SIZE);
}

#[test]
fn take_pairs_keeps_the_odd_one_of_three() {
    let mut h = vec![c(5, 0), c(7, 1), c(5, 1), c(5, 2), c(9, 0)];
    let p = take_pairs(&mut h);
    assert_eq!(p.len(), 1);
    assert_eq!(p[0][0].r, 5);
    assert_eq!(h.iter().map(|x| x.r).collect::<Vec<_>>(), vec![7, 5, 9]);
}

#[test]
fn the_chooser_picks_the_rounds_then_cards_are_dealt_and_paired() {
    let mut s = OldMaid::setup(&players(4), 3);
    assert_eq!(s.phase, Phase::Setup);
    unchanged(&mut s, "b", json!({"type": "rounds", "n": 3}));
    unchanged(&mut s, "a", json!({"type": "rounds", "n": 4}));
    act(&mut s, "a", json!({"type": "rounds", "n": 5}));
    assert_eq!(s.phase, Phase::Play);
    assert_eq!(s.rounds, 5);
    assert_eq!(s.round, 1);
    assert_eq!(total(&s), DECK_SIZE);
    for p in &s.order {
        let h = s.hand(p);
        for (i, x) in h.iter().enumerate() {
            assert!(h[i + 1..].iter().all(|y| y.r != x.r), "{p} still holds a pair");
        }
    }
    assert!(s.log.iter().any(|m| m.kind == Kind::Deal));
    assert_eq!(s.log.iter().filter(|m| m.kind == Kind::Pairs).count(), 4);
    assert_eq!(s.turn, 0);
}

#[test]
fn the_first_human_seat_chooses() {
    let mut ps = players(3);
    ps[0].bot = true;
    let s = OldMaid::setup(&ps, 1);
    assert_eq!(s.chooser, "b");
    let mut all = players(2);
    all[0].bot = true;
    all[1].bot = true;
    assert_eq!(OldMaid::setup(&all, 1).chooser, "a");
}

#[test]
fn deals_spread_all_cards_evenly() {
    for n in 2..=8 {
        let s = started(n, 7 + n as u64, 1);
        assert_eq!(total(&s), DECK_SIZE, "{n} players");
        let dealt: Vec<usize> = s
            .order
            .iter()
            .map(|p| {
                let pairs = s.log.iter().find(|m| m.kind == Kind::Pairs && &m.by == p).unwrap().pairs.len();
                s.hand(p).len() + 2 * pairs
            })
            .collect();
        assert_eq!(dealt.iter().sum::<usize>(), DECK_SIZE);
        assert!(dealt.iter().max().unwrap() - dealt.iter().min().unwrap() <= 1, "{dealt:?}");
        assert_eq!(dealt[0], *dealt.iter().max().unwrap(), "the first drawer is dealt first");
    }
}

// ------------------------------------------------------------------ turns

#[test]
fn draw_from_the_next_player_and_pass_the_turn_on() {
    let mut s = rigged(&[&[(2, 0), (3, 0)], &[(4, 0), (5, 0), (12, 0)], &[(2, 1), (4, 1), (5, 1), (3, 1), (12, 1)]], 0);
    assert_eq!(s.target(), Some("b"));
    unchanged(&mut s, "b", json!({"type": "draw", "pos": 0}));
    unchanged(&mut s, "a", json!({"type": "draw", "pos": 3}));
    act(&mut s, "a", json!({"type": "draw", "pos": 2}));
    assert_eq!(s.hand("a").len(), 3, "the queen joins a's hand");
    assert_eq!(s.hand("a")[2], c(12, 0), "a drawn card goes to the end");
    assert_eq!(s.hand("b").len(), 2);
    assert_eq!(s.turn, 1);
    assert_eq!(s.target(), Some("c"));
    let m = s.log.last().unwrap();
    assert_eq!((m.kind, m.by.as_str(), m.from.as_str(), m.pos), (Kind::Draw, "a", "b", Some(2)));
}

#[test]
fn a_drawn_card_that_pairs_goes_on_the_pile() {
    let mut s = rigged(&[&[(2, 0), (3, 0)], &[(3, 1), (5, 0)], &[(2, 1), (5, 1), (12, 1)]], 0);
    act(&mut s, "a", json!({"type": "draw", "pos": 0}));
    assert_eq!(s.hand("a"), &[c(2, 0)]);
    assert_eq!(s.pile.len(), 1);
    assert_eq!(s.pile[0][0].r, 3);
    assert_eq!(s.log.last().unwrap().pairs.len(), 1);
}

#[test]
fn empty_hands_are_safe_and_skipped() {
    // b gives away their last card; a pairs their last card: both safe.
    let mut s = rigged(&[&[(2, 0)], &[(2, 1)], &[(4, 0), (12, 0)], &[(4, 1)]], 0);
    act(&mut s, "a", json!({"type": "draw", "pos": 0}));
    assert_eq!(s.seats["a"].safe, Some(1));
    assert_eq!(s.seats["b"].safe, Some(2));
    assert_eq!(s.drawer(), Some("c"));
    assert_eq!(s.target(), Some("d"));
    act(&mut s, "c", json!({"type": "draw", "pos": 0}));
    // c pairs the 4s and holds only the queen; d is out: c loses.
    assert_eq!(s.phase, Phase::Round);
    assert_eq!(s.seats["c"].lost, 1);
    assert_eq!(s.results.last().unwrap().loser, "c");
    assert_eq!(s.results.last().unwrap().card.r, QUEEN);
    assert_eq!(s.log.last().unwrap().kind, Kind::Lose);
}

#[test]
fn the_last_player_with_a_card_holds_the_queen() {
    for seed in 0..30 {
        let mut s = started(3 + seed as usize % 5, seed, 1);
        let pids = s.order.clone();
        bot_playout::<OldMaid>(&mut s, &pids, 10_000);
        assert_eq!(s.phase, Phase::Over);
        let r = s.results.last().unwrap();
        assert_eq!(r.card.r, QUEEN);
        assert_eq!(s.hand(&r.loser), &[r.card]);
        assert_eq!(s.seats.values().filter(|x| !x.hand.is_empty()).count(), 1);
    }
}

#[test]
fn eyeing_lifts_a_card_and_only_the_drawer_may() {
    let mut s = rigged(&[&[(2, 0), (3, 0)], &[(4, 0), (5, 0), (12, 0)], &[(2, 1)]], 0);
    unchanged(&mut s, "b", json!({"type": "eye", "pos": 1}));
    unchanged(&mut s, "a", json!({"type": "eye", "pos": 3}));
    act(&mut s, "a", json!({"type": "eye", "pos": 1}));
    assert_eq!(s.eye, Some(1));
    unchanged(&mut s, "a", json!({"type": "eye", "pos": 1}));
    act(&mut s, "a", json!({"type": "draw", "pos": 2}));
    assert_eq!(s.eye, None, "the eye is gone after a draw");
}

#[test]
fn rearranging_your_hand_but_not_while_drawn_from() {
    let mut s = rigged(&[&[(2, 0), (3, 0), (9, 2)], &[(4, 0), (5, 0), (12, 0)], &[(2, 1), (6, 1), (8, 0)]], 0);
    // b is being drawn from: locked.
    unchanged(&mut s, "b", json!({"type": "shuffle"}));
    unchanged(&mut s, "b", json!({"type": "move", "from": 0, "to": 2}));
    unchanged(&mut s, "b", json!({"type": "sort"}));
    act(&mut s, "c", json!({"type": "move", "from": 0, "to": 2}));
    assert_eq!(s.hand("c"), &[c(6, 1), c(8, 0), c(2, 1)]);
    act(&mut s, "c", json!({"type": "sort"}));
    assert_eq!(s.hand("c"), &[c(2, 1), c(6, 1), c(8, 0)]);
    let before = s.hand("a").to_vec();
    act(&mut s, "a", json!({"type": "shuffle"}));
    assert_ne!(s.hand("a"), before.as_slice());
    assert_eq!(s.log.last().unwrap().kind, Kind::Shuffle);
    unchanged(&mut s, "c", json!({"type": "move", "from": 1, "to": 1}));
    unchanged(&mut s, "c", json!({"type": "move", "from": 0, "to": 9}));
}

#[test]
fn out_of_phase_actions_change_nothing() {
    let mut s = OldMaid::setup(&players(3), 1);
    unchanged(&mut s, "a", json!({"type": "draw", "pos": 0}));
    unchanged(&mut s, "a", json!({"type": "next"}));
    unchanged(&mut s, "a", json!({"type": "rematch"}));
    unchanged(&mut s, "zz", json!({"type": "rounds", "n": 1}));
    let mut s = started(3, 1, 3);
    unchanged(&mut s, "a", json!({"type": "rounds", "n": 1}));
    unchanged(&mut s, "a", json!({"type": "next"}));
    unchanged(&mut s, "a", json!({"type": "rematch"}));
}

// ----------------------------------------------------------------- rounds

#[test]
fn rounds_need_everyone_ready_and_the_drawer_moves_on() {
    let mut s = rigged(&[&[(12, 0)], &[(4, 0)], &[(4, 1)]], 0);
    act(&mut s, "a", json!({"type": "draw", "pos": 0})); // a takes the 4, b is safe
    act(&mut s, "c", json!({"type": "draw", "pos": 1})); // c pairs the 4: a loses
    assert_eq!(s.phase, Phase::Round);
    assert_eq!(s.seats["a"].lost, 1);
    act(&mut s, "a", json!({"type": "next"}));
    act(&mut s, "b", json!({"type": "next"}));
    assert_eq!(s.phase, Phase::Round);
    act(&mut s, "c", json!({"type": "next"}));
    assert_eq!(s.phase, Phase::Play);
    assert_eq!(s.round, 2);
    assert_eq!(total(&s), DECK_SIZE);
    assert!(s.seats.values().all(|x| x.safe.is_none() || x.hand.is_empty()));
    let start = s.log.iter().find(|m| m.kind == Kind::Deal && m.round == 2).unwrap();
    assert_eq!(start.by, "b", "round two starts one seat on");
    assert_eq!(s.seats["a"].lost, 1, "the tally runs on");
}

#[test]
fn the_last_round_ends_the_game_and_rematch_resets() {
    let mut s = started(4, 5, 3);
    let pids = s.order.clone();
    bot_playout::<OldMaid>(&mut s, &pids, 20_000);
    assert_eq!(s.phase, Phase::Over);
    assert_eq!(s.results.len(), 3);
    assert_eq!(s.seats.values().map(|x| x.lost).sum::<u32>(), 3);
    act(&mut s, "c", json!({"type": "rematch"}));
    assert_eq!(s.phase, Phase::Play);
    assert_eq!(s.round, 1);
    assert!(s.results.is_empty());
    assert!(s.seats.values().all(|x| x.lost == 0));
}

#[test]
fn one_round_game() {
    let mut s = started(2, 9, 1);
    let pids = s.order.clone();
    bot_playout::<OldMaid>(&mut s, &pids, 10_000);
    assert_eq!(s.phase, Phase::Over);
    assert_eq!(s.results.len(), 1);
}

// ------------------------------------------------------------------- bots

#[test]
fn bots_play_whole_games_at_every_table_size() {
    for n in 2..=8 {
        for seed in 0..3 {
            let mut ps = players(n);
            for p in &mut ps {
                p.bot = true;
            }
            let mut s = OldMaid::setup(&ps, seed * 31 + n as u64);
            let pids = s.order.clone();
            let steps = bot_playout::<OldMaid>(&mut s, &pids, 40_000);
            assert_eq!(s.phase, Phase::Over, "n={n} seed={seed} after {steps} steps");
            assert_eq!(s.rounds, 3);
            assert_eq!(s.results.len(), 3);
            assert!(steps < 40_000);
        }
    }
}

#[test]
fn bots_never_return_a_no_op() {
    for seed in 0..10 {
        let mut s = started(4, seed, 3);
        for _ in 0..3000 {
            if s.phase == Phase::Over {
                break;
            }
            let mut acted = false;
            for p in s.order.clone() {
                let before = serde_json::to_string(&s).unwrap();
                let mut probe = s.clone();
                if let Some(a) = OldMaid::bot(&mut probe, &p) {
                    OldMaid::action(&mut probe, &p, a);
                    assert_ne!(serde_json::to_string(&probe).unwrap(), before, "seed {seed}: bot {p} did nothing");
                    s = probe;
                    acted = true;
                }
            }
            assert!(acted, "someone always acts");
        }
        assert_eq!(s.phase, Phase::Over);
    }
}

#[test]
fn bots_wait_for_their_turn_and_eye_before_they_draw() {
    let mut s = rigged(&[&[(2, 0), (3, 0)], &[(4, 0), (5, 0), (12, 0)], &[(2, 1), (6, 1)]], 0);
    assert!(OldMaid::bot(&mut s.clone(), "b").is_none());
    assert!(OldMaid::bot(&mut s.clone(), "c").is_none());
    let mut kinds = vec![];
    for _ in 0..6 {
        let a = OldMaid::bot(&mut s, "a").unwrap();
        kinds.push(format!("{a:?}"));
        let draw = matches!(a, Action::Draw { .. });
        OldMaid::action(&mut s, "a", a);
        if draw {
            break;
        }
    }
    assert!(kinds[0].starts_with("Eye"), "{kinds:?}");
    assert!(kinds.last().unwrap().starts_with("Draw"), "{kinds:?}");
    assert!(kinds.len() <= 3, "changes its mind at most once: {kinds:?}");
    assert_eq!(s.turn, 1);
}

#[test]
fn bots_shuffle_now_and_then() {
    let mut shuffles = 0;
    for seed in 0..40 {
        let mut s = started(3, seed, 1);
        let p = s.drawer().unwrap().to_string();
        if s.hand(&p).len() < 3 {
            continue;
        }
        if let Some(Action::Shuffle) = OldMaid::bot(&mut s, &p) {
            shuffles += 1;
        }
    }
    assert!(shuffles > 3 && shuffles < 35, "{shuffles}");
}

#[test]
fn a_bot_in_the_chooser_seat_starts_the_game_and_bots_ready_up() {
    let mut s = OldMaid::setup(&players(3), 2);
    assert!(OldMaid::bot(&mut s, "b").is_none());
    let a = OldMaid::bot(&mut s, "a").unwrap();
    OldMaid::action(&mut s, "a", a);
    assert_eq!(s.phase, Phase::Play);
    let mut s = rigged(&[&[(12, 0)], &[(4, 0)], &[(4, 1)]], 0);
    act(&mut s, "a", json!({"type": "draw", "pos": 0}));
    act(&mut s, "c", json!({"type": "draw", "pos": 1}));
    assert_eq!(s.phase, Phase::Round);
    assert!(matches!(OldMaid::bot(&mut s, "b"), Some(Action::Next)));
}

// ------------------------------------------------------------------- json

#[test]
fn json_bridge_round_trip() {
    let st = json_setup::<OldMaid>(r#"[{"pid":"a","name":"A","color":"blue"},{"pid":"b"},{"pid":"c","bot":true}]"#, 9).unwrap();
    let st = json_action::<OldMaid>(&st, "a", r#"{"type":"rounds","n":3}"#).unwrap();
    assert!(json_action::<OldMaid>(&st, "a", r#"{"type":"nonsense"}"#).is_err());
    let s: State = serde_json::from_str(&st).unwrap();
    assert_eq!(serde_json::to_string(&s).unwrap(), st, "state round-trips exactly");
    let pv: Value = serde_json::from_str(&json_public_view::<OldMaid>(&st).unwrap()).unwrap();
    assert_eq!(pv["phase"], "play");
    assert_eq!(pv["seats"]["b"]["cards"].as_u64().unwrap() as usize, s.hand("b").len());
    let me: Value = serde_json::from_str(&json_private_view::<OldMaid>(&st, "b").unwrap()).unwrap();
    assert_eq!(me["hand"].as_array().unwrap().len(), s.hand("b").len());
    assert_eq!(me["me"], "b");
    let spec: Value = serde_json::from_str(&json_private_view::<OldMaid>(&st, "zz").unwrap()).unwrap();
    assert_eq!(spec["spectator"], true);
    assert!(spec.get("hand").is_none());
    let next = json_bot_step::<OldMaid>(&st, "c").unwrap();
    assert!(next.is_none(), "c is not up");
}

fn collect_ids(v: &Value, out: &mut Vec<u64>) {
    match v {
        Value::Object(m) => {
            if let (Some(id), Some(_), Some(_)) = (m.get("id"), m.get("r"), m.get("s")) {
                out.push(id.as_u64().unwrap());
            }
            m.values().for_each(|x| collect_ids(x, out));
        }
        Value::Array(a) => a.iter().for_each(|x| collect_ids(x, out)),
        _ => {}
    }
}

#[test]
fn public_view_holds_no_hidden_information() {
    for seed in 0..30 {
        let mut s = started(2 + seed as usize % 7, seed, 3);
        // Play a while, stopping mid-round.
        for _ in 0..(seed as usize * 5 % 60) {
            let Some(p) = s.drawer().map(str::to_string) else { break };
            if let Some(a) = OldMaid::bot(&mut s, &p) {
                OldMaid::action(&mut s, &p, a);
            }
        }
        if s.phase != Phase::Play {
            continue;
        }
        let v = serde_json::to_value(OldMaid::public_view(&s)).unwrap();
        assert!(!v.to_string().contains("\"hand\""));
        let mut ids = vec![];
        collect_ids(&v, &mut ids);
        for p in &s.order {
            for c in s.hand(p) {
                assert!(!ids.contains(&(c.id as u64)), "seed {seed}: {p}'s card {} on the main screen", c.id);
            }
        }
        // A phone knows its own hand, the pile and the draws it took part in.
        for p in &s.order {
            let me = serde_json::to_value(OldMaid::private_view(&s, p)).unwrap();
            let mut ids = vec![];
            collect_ids(&me, &mut ids);
            let known = known_ids(&s, p);
            for q in &s.order {
                if q == p {
                    continue;
                }
                for c in s.hand(q) {
                    if ids.contains(&(c.id as u64)) {
                        // Only as the card this seat just gave away or took.
                        let n = me["news"].clone();
                        assert_eq!(n["card"]["id"].as_u64(), Some(c.id as u64), "seed {seed}: {p} sees {q}'s card");
                        assert!(!known.contains(&c.id));
                    }
                }
            }
        }
    }
}

#[test]
fn the_queen_passing_hands_looks_like_any_other_draw_on_the_tv() {
    let mut s = rigged(&[&[(2, 0), (3, 0)], &[(4, 0), (12, 0)], &[(2, 1), (3, 1), (4, 1)]], 0);
    act(&mut s, "a", json!({"type": "draw", "pos": 1}));
    let pv = serde_json::to_value(OldMaid::public_view(&s)).unwrap();
    let m = pv["log"].as_array().unwrap().last().unwrap().clone();
    assert_eq!(m["kind"], "draw");
    assert!(m.get("card").is_none());
    assert!(!pv.to_string().contains("\"r\":12"));
    // Both ends know.
    let a = serde_json::to_value(OldMaid::private_view(&s, "a")).unwrap();
    assert_eq!(a["news"]["card"]["r"], 12);
    assert_eq!(a["news"]["took"], true);
    let b = serde_json::to_value(OldMaid::private_view(&s, "b")).unwrap();
    assert_eq!(b["news"]["card"]["r"], 12);
    assert_eq!(b["news"]["took"], false);
    let c3 = serde_json::to_value(OldMaid::private_view(&s, "c")).unwrap();
    assert!(c3["news"].is_null());
}

#[test]
fn phone_views_carry_what_the_buttons_need() {
    let s = rigged(&[&[(2, 0), (3, 0)], &[(4, 0), (5, 0), (12, 0)], &[(2, 1), (6, 1)]], 0);
    let a = serde_json::to_value(OldMaid::private_view(&s, "a")).unwrap();
    assert_eq!(a["my_turn"], true);
    assert_eq!(a["offer"], 3);
    assert_eq!(a["can_arrange"], true);
    let b = serde_json::to_value(OldMaid::private_view(&s, "b")).unwrap();
    assert_eq!(b["drawn_from"], true);
    assert_eq!(b["can_arrange"], false);
    assert_eq!(b["offer"], 0);
    let s0 = OldMaid::setup(&players(3), 1);
    let a = serde_json::to_value(OldMaid::private_view(&s0, "a")).unwrap();
    assert_eq!(a["choose"], true);
    let b = serde_json::to_value(OldMaid::private_view(&s0, "b")).unwrap();
    assert_eq!(b["choose"], false);
}
