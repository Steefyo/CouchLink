use super::*;
use couchlink_core::{json_action, json_private_view, json_public_view, json_setup, players};
use serde_json::{json, Value};

fn act(s: &mut State, pid: &str, a: Value) {
    Risk::action(s, pid, serde_json::from_value(a).unwrap());
}

fn fresh(n: usize) -> State {
    Risk::setup(&players(n), 42)
}

fn pid(s: &State, i: usize) -> String {
    s.order[i].clone()
}

/// Everyone auto-deploys: the game is at the first player's reinforcements.
fn started(n: usize) -> State {
    let mut s = fresh(n);
    for p in s.order.clone() {
        act(&mut s, &p, json!({"type": "autoplace"}));
    }
    assert_eq!(s.phase, Phase::Reinforce);
    s
}

fn priv_json(s: &State, p: &str) -> Value {
    serde_json::to_value(Risk::private_view(s, p)).unwrap()
}

fn pub_json(s: &State) -> Value {
    serde_json::to_value(Risk::public_view(s)).unwrap()
}

/// Gives territory `t` to player `p` with `armies`.
fn set(s: &mut State, t: usize, p: usize, armies: u32) {
    s.owner[t] = p;
    s.armies[t] = armies;
}

// ------------------------------------------------------------------- map

#[test]
fn map_is_consistent() {
    assert_eq!(NAMES.len(), 42);
    for &[a, b] in &EDGES {
        assert!(a < N && b < N && a != b);
    }
    // No duplicate edges.
    for (i, e) in EDGES.iter().enumerate() {
        for f in &EDGES[i + 1..] {
            assert!(!(e == f || (e[0] == f[1] && e[1] == f[0])), "duplicate edge {e:?}");
        }
    }
    // Connected world.
    let mut seen = [false; N];
    let mut st = vec![0];
    seen[0] = true;
    while let Some(x) = st.pop() {
        for n in neighbours(x) {
            if !seen[n] {
                seen[n] = true;
                st.push(n);
            }
        }
    }
    assert!(seen.iter().all(|&x| x));
    assert!(adjacent(0, 29), "Alaska touches Kamchatka");
    assert!(adjacent(11, 20), "Brazil touches North Africa");
    assert!(!adjacent(0, 2));
    let sizes: Vec<usize> = (0..6).map(|c| CONT.iter().filter(|&&x| x == c).count()).collect();
    assert_eq!(sizes, vec![9, 4, 7, 6, 12, 4]);
}

#[test]
fn trade_values_follow_the_classic_ladder() {
    let v: Vec<u32> = (0..9).map(trade_value).collect();
    assert_eq!(v, vec![4, 6, 8, 10, 12, 15, 20, 25, 30]);
}

#[test]
fn sets() {
    let c = |kind| Card { id: 0, terr: Some(0), kind };
    assert!(is_set(&[c(0), c(0), c(0)]));
    assert!(is_set(&[c(0), c(1), c(2)]));
    assert!(is_set(&[c(0), c(0), c(3)]));
    assert!(is_set(&[c(1), c(3), c(3)]));
    assert!(!is_set(&[c(0), c(0), c(1)]));
    assert!(!is_set(&[c(0), c(1)]));
    let deck = full_deck();
    assert_eq!(deck.len(), 44);
    for k in 0..3 {
        assert_eq!(deck.iter().filter(|c| c.kind == k).count(), 14);
    }
}

// ----------------------------------------------------------------- setup

#[test]
fn setup_deals_every_territory_and_armies() {
    for n in 2..=6 {
        let s = fresh(n);
        assert_eq!(s.phase, Phase::Setup);
        assert_eq!(s.order.len(), n);
        let counts: Vec<usize> = (0..n).map(|p| s.owned(p)).collect();
        assert_eq!(counts.iter().sum::<usize>(), N);
        assert!(counts.iter().max().unwrap() - counts.iter().min().unwrap() <= 1);
        for p in 0..n {
            assert_eq!(s.setup_left[p] + s.owned(p) as u32, start_armies(n));
        }
        assert!(s.armies.iter().all(|&a| a == 1));
    }
    assert_eq!(start_armies(3), 35);
    assert_eq!(start_armies(6), 20);
}

#[test]
fn setup_placement_is_simultaneous_and_own_territory_only() {
    let mut s = fresh(3);
    let a_terr = (0..N).find(|&t| s.owner[t] == 0).unwrap();
    let b_terr = (0..N).find(|&t| s.owner[t] == 1).unwrap();
    let left = s.setup_left[0];
    act(&mut s, "a", json!({"type": "place", "t": b_terr, "n": 1}));
    assert_eq!(s.armies[b_terr], 1, "not your territory");
    act(&mut s, "a", json!({"type": "place", "t": a_terr, "n": 0}));
    assert_eq!(s.setup_left[0], left);
    act(&mut s, "b", json!({"type": "place", "t": b_terr, "n": 2}));
    act(&mut s, "a", json!({"type": "place", "t": a_terr, "n": 3}));
    assert_eq!(s.armies[a_terr], 4);
    assert_eq!(s.armies[b_terr], 3);
    assert_eq!(s.setup_left[0], left - 3);
    act(&mut s, "a", json!({"type": "place", "t": a_terr, "n": 999}));
    assert_eq!(s.setup_left[0], 0, "clamped to what is left");
    act(&mut s, "a", json!({"type": "place", "t": a_terr, "n": 1}));
    assert_eq!(s.armies[a_terr], 4 + left - 3);
    assert_eq!(s.phase, Phase::Setup);
    act(&mut s, "zz", json!({"type": "autoplace"}));
    assert_eq!(s.phase, Phase::Setup, "unseated pid does nothing");
    act(&mut s, "b", json!({"type": "autoplace"}));
    act(&mut s, "c", json!({"type": "autoplace"}));
    assert_eq!(s.phase, Phase::Reinforce);
    assert_eq!(s.turn, 0);
    for p in 0..3 {
        assert_eq!(s.total(p), 35);
    }
}

// ------------------------------------------------------------- reinforce

#[test]
fn reinforcements_include_continent_bonuses() {
    let mut s = started(3);
    for t in 0..N {
        s.owner[t] = 1;
    }
    assert_eq!(s.income(0), 3, "minimum of 3");
    for t in 38..42 {
        s.owner[t] = 0;
    }
    assert_eq!(s.income(0), 3 + 2, "Australia");
    for t in 0..9 {
        s.owner[t] = 0;
    }
    // 13 territories -> 4, plus North America 5, Australia 2.
    assert_eq!(s.income(0), 4 + 5 + 2);
    assert_eq!(s.income(1), 29 / 3 + 7 + 3 + 5 + 2, "Asia, Africa, Europe, South America");
}

#[test]
fn reinforce_place_then_attack() {
    let mut s = started(3);
    let a = pid(&s, 0);
    let b = pid(&s, 1);
    let tp = s.to_place;
    assert_eq!(tp, s.income(0));
    let mine = (0..N).find(|&t| s.owner[t] == 0).unwrap();
    let theirs = (0..N).find(|&t| s.owner[t] == 1).unwrap();
    act(&mut s, &b, json!({"type": "place", "t": theirs, "n": 1}));
    assert_eq!(s.to_place, tp, "out of turn");
    act(&mut s, &a, json!({"type": "next"}));
    assert_eq!(s.phase, Phase::Reinforce, "must place everything first");
    act(&mut s, &a, json!({"type": "place", "t": theirs, "n": 1}));
    assert_eq!(s.to_place, tp);
    let before = s.armies[mine];
    act(&mut s, &a, json!({"type": "place", "t": mine, "n": 1}));
    assert_eq!(s.armies[mine], before + 1);
    act(&mut s, &a, json!({"type": "place", "t": mine, "n": 100}));
    assert_eq!(s.to_place, 0);
    assert_eq!(s.armies[mine], before + tp);
    act(&mut s, &a, json!({"type": "next"}));
    assert_eq!(s.phase, Phase::Attack);
}

#[test]
fn trading_cards() {
    let mut s = started(3);
    let a = pid(&s, 0);
    let own = (0..N).find(|&t| s.owner[t] == 0).unwrap() as u8;
    let other = (0..N).find(|&t| s.owner[t] == 1).unwrap() as u8;
    s.hands[0] = vec![
        Card { id: own, terr: Some(own), kind: 0 },
        Card { id: other, terr: Some(other), kind: 0 },
        Card { id: 42, terr: None, kind: 3 },
        Card { id: 40, terr: Some(40), kind: 1 },
    ];
    let tp = s.to_place;
    let before = s.armies[own as usize];
    // Not a set.
    act(&mut s, &a, json!({"type": "trade", "cards": [own, other, 40]}));
    assert_eq!(s.hands[0].len(), 4);
    // Card not in hand / duplicates.
    act(&mut s, &a, json!({"type": "trade", "cards": [own, own, 42]}));
    act(&mut s, &a, json!({"type": "trade", "cards": [own, other, 43]}));
    assert_eq!(s.hands[0].len(), 4);
    // Out of turn.
    let b = pid(&s, 1);
    act(&mut s, &b, json!({"type": "trade", "cards": [own, other, 42]}));
    assert_eq!(s.hands[0].len(), 4);
    let pv = priv_json(&s, &a);
    assert_eq!(pv["best_set"].as_array().unwrap().len(), 3);
    act(&mut s, &a, json!({"type": "trade", "cards": [own, other, 42]}));
    assert_eq!(s.hands[0].len(), 1);
    assert_eq!(s.to_place, tp + 4);
    assert_eq!(s.armies[own as usize], before + 2, "+2 on an owned card territory");
    assert_eq!(s.trades, 1);
    assert_eq!(s.discard.len(), 3);
    let t = s.traded.clone().unwrap();
    assert_eq!(t.armies, 4);
    assert_eq!(t.bonus_on, Some(own as usize));
    assert_eq!(pub_json(&s)["next_trade"], 6);
}

#[test]
fn five_cards_force_a_trade() {
    let mut s = started(3);
    let a = pid(&s, 0);
    s.hands[0] = (0..5).map(|i| Card { id: i, terr: Some(i), kind: i % 3 }).collect();
    let t = (0..N).find(|&t| s.owner[t] == 0).unwrap();
    act(&mut s, &a, json!({"type": "place", "t": t, "n": 99}));
    act(&mut s, &a, json!({"type": "next"}));
    assert_eq!(s.phase, Phase::Reinforce);
    assert_eq!(priv_json(&s, &a)["must_trade"], true);
    let set = best_set(&s.hands[0], |x| s.owner[x] == 0).unwrap();
    act(&mut s, &a, json!({"type": "trade", "cards": set}));
    assert_eq!(s.hands[0].len(), 2);
    act(&mut s, &a, json!({"type": "next"}));
    assert_eq!(s.phase, Phase::Reinforce, "the traded armies need placing");
    act(&mut s, &a, json!({"type": "place", "t": t, "n": 99}));
    act(&mut s, &a, json!({"type": "next"}));
    assert_eq!(s.phase, Phase::Attack);
}

// ---------------------------------------------------------------- attack

/// Player 0 (a) to attack from Alaska (0) into Kamchatka (29), owned by b.
fn attack_ready() -> State {
    let mut s = started(3);
    s.to_place = 0;
    s.phase = Phase::Attack;
    set(&mut s, 0, 0, 10);
    set(&mut s, 29, 1, 3);
    s
}

#[test]
fn attack_legality() {
    let mut s = attack_ready();
    set(&mut s, 2, 1, 3);
    act(&mut s, "a", json!({"type": "attack", "from": 0, "to": 2, "dice": 3}));
    assert!(s.pending.is_none(), "not adjacent");
    act(&mut s, "a", json!({"type": "attack", "from": 0, "to": 29, "dice": 4}));
    assert!(s.pending.is_none(), "too many dice");
    act(&mut s, "a", json!({"type": "attack", "from": 0, "to": 29, "dice": 0}));
    assert!(s.pending.is_none());
    act(&mut s, "b", json!({"type": "attack", "from": 29, "to": 0, "dice": 1}));
    assert!(s.pending.is_none(), "out of turn");
    set(&mut s, 1, 0, 1);
    act(&mut s, "a", json!({"type": "attack", "from": 1, "to": 0, "dice": 1}));
    assert!(s.pending.is_none(), "own territory");
    set(&mut s, 3, 0, 2);
    set(&mut s, 0, 1, 2);
    act(&mut s, "a", json!({"type": "attack", "from": 3, "to": 0, "dice": 2}));
    assert!(s.pending.is_none(), "2 armies attack with at most 1 die");
    act(&mut s, "a", json!({"type": "attack", "from": 3, "to": 0, "dice": 1}));
    assert!(s.pending.is_some());
}

#[test]
fn defender_rolls_the_defence() {
    let mut s = attack_ready();
    act(&mut s, "a", json!({"type": "attack", "from": 0, "to": 29, "dice": 3}));
    let p = s.pending.clone().unwrap();
    assert_eq!(p.defender, "b");
    assert_eq!(p.max_def, 2);
    let pv = priv_json(&s, "b");
    assert_eq!(pv["defend"], 2);
    assert!(priv_json(&s, "c")["defend"].is_null());
    // Nothing else may happen while the defender rolls.
    act(&mut s, "a", json!({"type": "next"}));
    assert_eq!(s.phase, Phase::Attack);
    act(&mut s, "a", json!({"type": "attack", "from": 0, "to": 29, "dice": 1}));
    assert_eq!(s.pending.as_ref().unwrap().dice, 3);
    act(&mut s, "c", json!({"type": "defend", "dice": 2}));
    act(&mut s, "a", json!({"type": "defend", "dice": 2}));
    act(&mut s, "b", json!({"type": "defend", "dice": 3}));
    assert!(s.pending.is_some(), "only the defender, 1 or 2 dice");
    let (ba, bb) = (s.buzz[0], s.buzz[1]);
    act(&mut s, "b", json!({"type": "defend", "dice": 2}));
    assert!(s.pending.is_none());
    let l = s.last.clone().unwrap();
    assert_eq!(l.att.len(), 3);
    assert_eq!(l.def.len(), 2);
    assert_eq!(l.a_loss + l.d_loss, 2);
    assert!(l.att.windows(2).all(|w| w[0] >= w[1]));
    assert_eq!(s.armies[0], 10 - l.a_loss);
    assert_eq!(s.armies[29], 3 - l.d_loss);
    assert_eq!(s.buzz[0] - ba, (l.a_loss > 0) as u32);
    assert_eq!(s.buzz[1] - bb, (l.d_loss > 0) as u32);
}

#[test]
fn ties_go_to_the_defender() {
    // Brute-force over seeds: every recorded battle obeys the comparison rule.
    for seed in 0..200 {
        let mut s = attack_ready();
        s.rng = Rng::new(seed);
        act(&mut s, "a", json!({"type": "attack", "from": 0, "to": 29, "dice": 3}));
        act(&mut s, "a", json!({"type": "autodefend"}));
        let l = s.last.unwrap();
        let mut dl = 0;
        for (x, y) in l.att.iter().zip(l.def.iter()) {
            if x > y { dl += 1 }
        }
        assert_eq!(l.d_loss, dl);
        assert_eq!(l.a_loss, 2 - dl);
    }
}

#[test]
fn attacker_can_retreat_or_hurry_the_defence() {
    let mut s = attack_ready();
    act(&mut s, "a", json!({"type": "attack", "from": 0, "to": 29, "dice": 2}));
    act(&mut s, "c", json!({"type": "autodefend"}));
    assert!(s.pending.is_some(), "bystanders can't roll");
    act(&mut s, "a", json!({"type": "retreat"}));
    assert!(s.pending.is_none());
    assert!(s.last.is_none());
    act(&mut s, "a", json!({"type": "attack", "from": 0, "to": 29, "dice": 2}));
    let q = s.pending.as_ref().unwrap().seq;
    act(&mut s, "a", json!({"type": "autodefend", "seq": q - 1}));
    assert!(s.pending.is_some(), "a stale timeout doesn't roll a newer attack");
    act(&mut s, "a", json!({"type": "autodefend", "seq": q}));
    assert!(s.pending.is_none());
    assert_eq!(s.last.unwrap().def.len(), 2);
}

#[test]
fn conquering_then_occupy() {
    // Find a seed whose first 3v1 roll wins.
    for seed in 0..100 {
        let mut s = attack_ready();
        s.armies[29] = 1;
        set(&mut s, 30, 1, 1);
        s.rng = Rng::new(seed);
        act(&mut s, "a", json!({"type": "attack", "from": 0, "to": 29, "dice": 3}));
        act(&mut s, "b", json!({"type": "defend", "dice": 1}));
        let l = s.last.clone().unwrap();
        if !l.conquered {
            continue;
        }
        assert_eq!(s.owner[29], 0);
        assert_eq!(s.phase, Phase::Occupy);
        let o = s.occupy.clone().unwrap();
        assert_eq!((o.min, o.max), (3, 9));
        assert_eq!(s.ouch[1], 1);
        act(&mut s, "a", json!({"type": "occupy", "n": 2}));
        assert_eq!(s.phase, Phase::Occupy, "at least as many as dice rolled");
        act(&mut s, "a", json!({"type": "occupy", "n": 10}));
        assert_eq!(s.phase, Phase::Occupy);
        act(&mut s, "a", json!({"type": "occupy", "n": 5}));
        assert_eq!(s.phase, Phase::Attack);
        assert_eq!(s.armies[0], 5);
        assert_eq!(s.armies[29], 5);
        // A card is earned at the end of the attack phase.
        let cards = s.hands[0].len();
        act(&mut s, "a", json!({"type": "next"}));
        assert_eq!(s.phase, Phase::Fortify);
        assert_eq!(s.hands[0].len(), cards + 1);
        return;
    }
    panic!("no seed conquered");
}

#[test]
fn no_card_without_a_conquest() {
    let mut s = attack_ready();
    act(&mut s, "a", json!({"type": "next"}));
    assert_eq!(s.phase, Phase::Fortify);
    assert!(s.hands[0].is_empty());
}

#[test]
fn occupy_is_automatic_when_there_is_no_choice() {
    for seed in 0..100 {
        let mut s = attack_ready();
        s.armies[0] = 2;
        s.armies[29] = 1;
        set(&mut s, 30, 1, 1);
        s.rng = Rng::new(seed);
        act(&mut s, "a", json!({"type": "attack", "from": 0, "to": 29, "dice": 1}));
        act(&mut s, "b", json!({"type": "defend", "dice": 1}));
        if s.last.as_ref().unwrap().conquered {
            assert_eq!(s.phase, Phase::Attack);
            assert_eq!((s.armies[0], s.armies[29]), (1, 1));
            return;
        }
    }
    panic!("no seed conquered");
}

#[test]
fn blitz_runs_until_done() {
    for seed in 0..20 {
        let mut s = attack_ready();
        s.rng = Rng::new(seed);
        set(&mut s, 30, 1, 1);
        act(&mut s, "a", json!({"type": "blitz", "from": 0, "to": 29}));
        let l = s.last.clone().unwrap();
        assert!(l.blitz);
        assert!(s.armies[0] == 1 || l.conquered);
        if l.conquered {
            assert_eq!(l.d_loss, 3);
            assert_eq!(s.owner[29], 0);
            // Either a choice of how many to move in, or all but one moved.
            assert!(s.phase == Phase::Occupy && s.armies[0] == 10 - l.a_loss || s.armies[0] == 1);
        } else {
            assert_eq!(s.armies[0], 1);
            assert_eq!(s.armies[0], 10 - l.a_loss);
            assert_eq!(s.armies[29], 3 - l.d_loss);
        }
    }
}

#[test]
fn elimination_takes_cards_and_can_force_a_trade() {
    for seed in 0..200 {
        let mut s = attack_ready();
        // b owns only Kamchatka, with 1 army and 4 cards; a holds 2 cards.
        for t in 0..N {
            if s.owner[t] == 1 {
                s.owner[t] = 2;
            }
        }
        set(&mut s, 29, 1, 1);
        s.hands[1] = (0..4).map(|i| Card { id: i, terr: Some(i), kind: 0 }).collect();
        s.hands[0] = (10..12).map(|i| Card { id: i, terr: Some(i), kind: 1 }).collect();
        s.rng = Rng::new(seed);
        act(&mut s, "a", json!({"type": "attack", "from": 0, "to": 29, "dice": 3}));
        act(&mut s, "b", json!({"type": "defend", "dice": 1}));
        if !s.last.as_ref().unwrap().conquered {
            continue;
        }
        assert_eq!(s.last.as_ref().unwrap().eliminated.as_deref(), Some("b"));
        assert!(!s.alive[1]);
        assert!(s.hands[1].is_empty());
        assert_eq!(s.hands[0].len(), 6);
        act(&mut s, "a", json!({"type": "occupy", "n": 3}));
        assert_eq!(s.phase, Phase::Reinforce, "6 cards: trade now");
        assert!(s.resume_attack);
        act(&mut s, "a", json!({"type": "next"}));
        assert_eq!(s.phase, Phase::Reinforce);
        let set_ids = best_set(&s.hands[0], |_| false).unwrap();
        act(&mut s, "a", json!({"type": "trade", "cards": set_ids}));
        assert_eq!(s.hands[0].len(), 3);
        let t = s.to_place;
        assert!(t >= 4);
        act(&mut s, "a", json!({"type": "place", "t": 29, "n": t}));
        act(&mut s, "a", json!({"type": "next"}));
        assert_eq!(s.phase, Phase::Attack, "back to attacking");
        // Turn order skips the eliminated player.
        act(&mut s, "a", json!({"type": "next"}));
        act(&mut s, "a", json!({"type": "next"}));
        assert_eq!(s.order[s.turn], "c");
        act(&mut s, "b", json!({"type": "next"}));
        assert_eq!(s.order[s.turn], "c");
        return;
    }
    panic!("no seed conquered");
}

// --------------------------------------------------------------- fortify

#[test]
fn fortify_moves_along_own_chain_and_ends_the_turn() {
    let mut s = started(3);
    s.to_place = 0;
    s.phase = Phase::Fortify;
    // a holds Alaska–NW Territory–Greenland chain; Iceland is b's.
    set(&mut s, 0, 0, 6);
    set(&mut s, 1, 0, 1);
    set(&mut s, 2, 0, 1);
    set(&mut s, 13, 1, 1);
    set(&mut s, 3, 1, 1);
    set(&mut s, 4, 1, 1);
    set(&mut s, 5, 1, 1);
    set(&mut s, 29, 1, 1);
    act(&mut s, "a", json!({"type": "fortify", "from": 0, "to": 13, "n": 1}));
    assert_eq!(s.phase, Phase::Fortify, "enemy territory");
    act(&mut s, "a", json!({"type": "fortify", "from": 0, "to": 2, "n": 6}));
    assert_eq!(s.phase, Phase::Fortify, "must leave one behind");
    act(&mut s, "b", json!({"type": "fortify", "from": 0, "to": 2, "n": 1}));
    assert_eq!(s.phase, Phase::Fortify);
    let pv = priv_json(&s, "a");
    let src = pv["fortify"].as_array().unwrap().iter().find(|x| x["t"] == 0).unwrap().clone();
    assert_eq!(src["max"], 5);
    assert!(src["targets"].as_array().unwrap().contains(&json!(2)));
    act(&mut s, "a", json!({"type": "fortify", "from": 0, "to": 2, "n": 5}));
    assert_eq!((s.armies[0], s.armies[2]), (1, 6));
    assert_eq!(s.phase, Phase::Reinforce);
    assert_eq!(s.order[s.turn], "b");
}

#[test]
fn turn_order_cycles() {
    let mut s = started(3);
    for expect in ["a", "b", "c", "a"] {
        let p = s.order[s.turn].clone();
        assert_eq!(p, expect);
        let t = (0..N).find(|&t| s.owner[t] == s.turn).unwrap();
        act(&mut s, &p, json!({"type": "place", "t": t, "n": 99}));
        act(&mut s, &p, json!({"type": "next"}));
        act(&mut s, &p, json!({"type": "next"}));
        act(&mut s, &p, json!({"type": "next"}));
    }
}

// ----------------------------------------------------------- whole game

/// Plays greedy blitz games through the public API until someone wins.
fn play_out(n: usize, seed: u64) -> State {
    let mut s = Risk::setup(&players(n), seed);
    for p in s.order.clone() {
        act(&mut s, &p, json!({"type": "autoplace"}));
    }
    for _ in 0..20000 {
        if s.phase == Phase::Over {
            break;
        }
        let p = s.order[s.turn].clone();
        let v = priv_json(&s, &p);
        match s.phase {
            Phase::Reinforce => {
                if let Some(set) = v["best_set"].as_array().filter(|_| v["hand"].as_array().unwrap().len() >= 3) {
                    let before = s.hands[s.turn].len();
                    act(&mut s, &p, json!({"type": "trade", "cards": set}));
                    assert_eq!(s.hands[s.turn].len(), before - 3);
                    continue;
                }
                if s.to_place > 0 {
                    // Stack on the territory with the most enemy neighbours.
                    let t = v["place"].as_array().unwrap().iter().map(|x| x.as_u64().unwrap() as usize)
                        .max_by_key(|&t| neighbours(t).iter().filter(|&&n| s.owner[n] != s.turn).count()).unwrap();
                    let n = s.to_place;
                    act(&mut s, &p, json!({"type": "place", "t": t, "n": n}));
                }
                act(&mut s, &p, json!({"type": "next"}));
            }
            Phase::Attack => {
                let best = v["attack"].as_array().unwrap().iter()
                    .flat_map(|src| {
                        let f = src["t"].as_u64().unwrap() as usize;
                        src["targets"].as_array().unwrap().iter().map(move |t| (f, t.as_u64().unwrap() as usize)).collect::<Vec<_>>()
                    })
                    .filter(|&(f, t)| s.armies[f] > s.armies[t] + 1)
                    .max_by_key(|&(f, t)| s.armies[f] as i64 - s.armies[t] as i64);
                match best {
                    Some((f, t)) => {
                        if s.armies[f] > 6 {
                            act(&mut s, &p, json!({"type": "blitz", "from": f, "to": t}));
                        } else {
                            let d = (s.armies[f] - 1).min(3);
                            act(&mut s, &p, json!({"type": "attack", "from": f, "to": t, "dice": d}));
                            let def = s.pending.as_ref().unwrap().defender.clone();
                            act(&mut s, &def, json!({"type": "autodefend"}));
                        }
                    }
                    None => act(&mut s, &p, json!({"type": "next"})),
                }
            }
            Phase::Occupy => {
                let max = s.occupy.as_ref().unwrap().max;
                act(&mut s, &p, json!({"type": "occupy", "n": max}));
            }
            Phase::Fortify => act(&mut s, &p, json!({"type": "next"})),
            _ => unreachable!(),
        }
        // Invariants after every step.
        assert!(s.armies.iter().all(|&a| a >= 1) || s.phase == Phase::Occupy || s.phase == Phase::Over);
        let cards: usize = s.hands.iter().map(|h| h.len()).sum::<usize>() + s.deck.len() + s.discard.len();
        assert_eq!(cards, 44, "no card lost or duplicated");
        for (i, alive) in s.alive.iter().enumerate() {
            assert_eq!(*alive, s.owned(i) > 0);
        }
    }
    s
}

#[test]
fn full_games_end_in_world_domination() {
    for (n, seed) in [(2, 1), (3, 2), (4, 3), (5, 4), (6, 5), (3, 77)] {
        let s = play_out(n, seed);
        assert_eq!(s.phase, Phase::Over, "{n} players, seed {seed}");
        let w = s.winner.clone().unwrap();
        let wi = s.idx(&w).unwrap();
        assert_eq!(s.owned(wi), N);
        assert_eq!(s.alive.iter().filter(|&&a| a).count(), 1);
        assert!(s.trades > 0, "cards were traded");
    }
}

#[test]
fn nothing_happens_after_the_game_but_a_rematch() {
    let mut s = play_out(3, 9);
    let w = s.winner.clone().unwrap();
    let before = serde_json::to_string(&s).unwrap();
    act(&mut s, &w, json!({"type": "next"}));
    act(&mut s, &w, json!({"type": "place", "t": 0, "n": 1}));
    assert_eq!(serde_json::to_string(&s).unwrap(), before);
    let loser = s.order.iter().find(|p| **p != w).unwrap().clone();
    act(&mut s, &loser, json!({"type": "rematch"}));
    assert_eq!(s.phase, Phase::Setup);
    assert_eq!(s.round, 2);
    assert_eq!(s.order, vec!["b", "c", "a"], "next player starts the rematch");
    assert_eq!(s.names, vec!["b", "c", "a"]);
    assert!(s.winner.is_none());
    assert!(s.alive.iter().all(|&a| a));
    assert!(s.hands.iter().all(|h| h.is_empty()));
    assert_eq!(s.deck.len(), 44);
}

// ----------------------------------------------------------------- views

#[test]
fn tv_never_sees_cards_or_the_deck() {
    let mut s = started(4);
    s.hands[0] = vec![Card { id: 7, terr: Some(7), kind: 1 }, Card { id: 42, terr: None, kind: 3 }];
    let v = pub_json(&s);
    let text = v.to_string();
    for bad in ["\"hand\"", "\"hands\"", "kind_name", "\"best_set\"", "Wild", "Cavalry", "\"rng\"", "\"discard\""] {
        assert!(!text.contains(bad), "public view leaks {bad}");
    }
    assert!(v["deck"].is_number(), "only the deck size");
    assert_eq!(v["players"][0]["cards"], 2);
    assert!(v.get("defend").is_none());
}

#[test]
fn phone_sees_only_its_own_hand() {
    let mut s = started(3);
    s.hands[0] = vec![Card { id: 7, terr: Some(7), kind: 1 }];
    s.hands[1] = vec![Card { id: 9, terr: Some(9), kind: 0 }, Card { id: 42, terr: None, kind: 3 }];
    let a = priv_json(&s, "a");
    assert_eq!(a["hand"].as_array().unwrap().len(), 1);
    assert_eq!(a["hand"][0]["name"], "Eastern US");
    assert_eq!(a["hand"][0]["kind_name"], "Cavalry");
    assert!(!a.to_string().contains("Wild"));
    assert_eq!(a["me"], "a");
    assert_eq!(a["my_turn"], true);
    assert!(a["place"].as_array().unwrap().len() > 0);
    let b = priv_json(&s, "b");
    assert_eq!(b["hand"].as_array().unwrap().len(), 2);
    assert_eq!(b["my_turn"], false);
    assert!(b["place"].as_array().unwrap().is_empty());
    let spect = priv_json(&s, "zz");
    assert_eq!(spect["spectator"], true);
    assert!(spect.get("hand").is_none());
    assert!(spect["terr"].as_array().unwrap().len() == N);
}

#[test]
fn attack_options_are_legal_moves() {
    let s = attack_ready();
    let v = priv_json(&s, "a");
    for src in v["attack"].as_array().unwrap() {
        let f = src["t"].as_u64().unwrap() as usize;
        assert_eq!(s.owner[f], 0);
        assert!(s.armies[f] >= 2);
        assert_eq!(src["max"].as_u64().unwrap() as u32, (s.armies[f] - 1).min(3));
        for t in src["targets"].as_array().unwrap() {
            let t = t.as_u64().unwrap() as usize;
            assert!(adjacent(f, t) && s.owner[t] != 0);
        }
    }
    assert!(v["attack"].as_array().unwrap().iter().any(|x| x["t"] == 0));
    assert!(priv_json(&s, "b")["attack"].as_array().unwrap().is_empty());
}

#[test]
fn focus_is_shown_on_the_tv() {
    let mut s = attack_ready();
    act(&mut s, "a", json!({"type": "focus", "from": 0, "to": 29}));
    assert_eq!(pub_json(&s)["focus"], json!({"from": 0, "to": 29}));
    act(&mut s, "b", json!({"type": "focus", "from": 1, "to": null}));
    assert_eq!(s.focus.from, Some(0), "only the current player");
    act(&mut s, "a", json!({"type": "focus", "from": 99, "to": null}));
    assert_eq!(s.focus.from, Some(0));
}

#[test]
fn json_bridge_round_trip() {
    let st = json_setup::<Risk>(r#"[{"pid":"a","name":"Ann","color":"blue"},{"pid":"b","name":"Ben"},{"pid":"c"}]"#, 9).unwrap();
    let st = json_action::<Risk>(&st, "a", r#"{"type":"autoplace"}"#).unwrap();
    assert!(json_action::<Risk>(&st, "a", r#"{"type":"nonsense"}"#).is_err());
    let pv: Value = serde_json::from_str(&json_public_view::<Risk>(&st).unwrap()).unwrap();
    assert_eq!(pv["players"][0]["setup_left"], 0);
    assert_eq!(pv["map"]["names"].as_array().unwrap().len(), N);
    let me: Value = serde_json::from_str(&json_private_view::<Risk>(&st, "b").unwrap()).unwrap();
    assert!(me["setup_left"].as_u64().unwrap() > 0);
    let back: State = serde_json::from_str(&st).unwrap();
    assert_eq!(back.names, vec!["Ann", "Ben", "c"]);
    assert_eq!(serde_json::to_string(&back).unwrap(), st);
}

// ------------------------------------------------------------------- bots

/// Bots-only games for 2 to 6 players end in world domination.
#[test]
fn bots_play_whole_games() {
    for seed in 0..10u64 {
        let n = 2 + seed as usize % 5;
        let mut s = Risk::setup(&players(n), 300 + seed);
        let ps = s.order.clone();
        let steps = couchlink_core::bot_playout::<Risk>(&mut s, &ps, 60000);
        let top = (0..n).map(|p| s.owner.iter().filter(|&&o| o == p).count()).max().unwrap();
        eprintln!("seed {seed}: {n} players, {steps} steps, {} turns, top holds {top}", s.turn_no);
        assert_eq!(s.phase, Phase::Over, "seed {seed}: no winner after {steps} steps ({:?})", s.phase);
        assert!(s.owner.iter().all(|&o| o == s.owner[0]));
        for p in &ps {
            assert!(Risk::bot(&mut s, p).is_none(), "bots rest at game over");
        }
    }
}

#[test]
fn bot_steps_always_change_the_state() {
    for seed in 0..4u64 {
        let mut s = Risk::setup(&players(2 + seed as usize), 60 + seed);
        let ps = s.order.clone();
        for _ in 0..3000 {
            if s.phase == Phase::Over {
                break;
            }
            let mut acted = false;
            for pid in &ps {
                let mut t = s.clone();
                if let Some(a) = Risk::bot(&mut t, pid) {
                    let before = serde_json::to_string(&t).unwrap();
                    Risk::action(&mut t, pid, a.clone());
                    assert_ne!(before, serde_json::to_string(&t).unwrap(), "{pid}: {a:?} did nothing in {:?}", s.phase);
                    s = t;
                    acted = true;
                    break;
                }
            }
            assert!(acted, "nobody acts in {:?}", s.phase);
        }
    }
}

#[test]
fn bot_waits_when_it_has_nothing_to_do() {
    let mut s = started(3);
    assert!(Risk::bot(&mut s, "b").is_none());
    assert!(Risk::bot(&mut s, "zz").is_none());
    assert!(Risk::bot(&mut s, "a").is_some());
    // Setup: everyone places at once, until their armies are out.
    let mut s = fresh(3);
    assert!(matches!(Risk::bot(&mut s, "c"), Some(Action::Place { .. })));
    s.setup_left[2] = 0;
    assert!(Risk::bot(&mut s, "c").is_none());
}

#[test]
fn bot_attacks_a_weak_neighbour_and_defends_with_all_dice() {
    let mut s = started(2);
    for t in 0..N {
        set(&mut s, t, 1, 3);
    }
    set(&mut s, 0, 0, 6); // Alaska
    set(&mut s, 1, 1, 1); // Northwest Territory, weak
    set(&mut s, 3, 1, 9); // Alberta, strong
    set(&mut s, 29, 1, 9); // Kamchatka, strong
    s.phase = Phase::Attack;
    s.to_place = 0;
    let Some(Action::Attack { from, to, dice }) = Risk::bot(&mut s, "a") else { panic!("no attack") };
    assert_eq!((from, to, dice), (0, 1, 3));
    Risk::action(&mut s, "a", Action::Attack { from, to, dice });
    // Now b is attacked and defends with the most dice it may (1 here).
    assert!(Risk::bot(&mut s, "a").is_none(), "the attacker waits");
    assert!(matches!(Risk::bot(&mut s, "b"), Some(Action::Defend { dice: 1 })));
}

#[test]
fn bot_trades_a_forced_set_and_holds_back_against_bad_odds() {
    let mut s = started(2);
    s.hands[0] = full_deck()[0..5].to_vec();
    assert!(matches!(Risk::bot(&mut s, "a"), Some(Action::Trade { .. })));
    for t in 0..N {
        set(&mut s, t, 1, 8);
    }
    set(&mut s, 0, 0, 3);
    s.hands[0].clear();
    s.phase = Phase::Attack;
    assert!(matches!(Risk::bot(&mut s, "a"), Some(Action::Next)));
}
