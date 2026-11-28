use super::*;
use couchlink_core::{bot_playout, json_action, json_bot_step, json_private_view, json_public_view, json_setup, players};
use serde_json::{json, Value};

fn act(s: &mut State, pid: &str, a: Value) {
    LiarsDice::action(s, pid, serde_json::from_value(a).unwrap());
}

fn bid(s: &mut State, pid: &str, q: u32, face: u8) {
    act(s, pid, json!({"type": "bid", "q": q, "face": face}));
}

fn b(q: u32, face: u8) -> Bid {
    Bid { q, face }
}

fn snapshot(s: &State) -> String {
    serde_json::to_string(s).unwrap()
}

/// A game where everyone has rolled; then the dice are replaced by `hands`
/// and `a` (seat 0) is to bid.
fn rigged(hands: &[&[u8]]) -> State {
    let mut s = LiarsDice::setup(&players(hands.len()), 7);
    for p in s.order.clone() {
        act(&mut s, &p, json!({"type": "roll"}));
    }
    assert_eq!(s.phase, Phase::Bid);
    for (p, h) in s.order.clone().iter().zip(hands) {
        s.seats.get_mut(p).unwrap().dice = h.to_vec();
    }
    s.turn = 0;
    s
}

// ------------------------------------------------------------ bid rules

#[test]
fn opening_bids() {
    assert!(is_raise(None, b(1, 2), 10));
    assert!(is_raise(None, b(10, 6), 10));
    assert!(!is_raise(None, b(11, 6), 10), "no more than the dice in play");
    assert!(!is_raise(None, b(3, 1), 10), "no opening on ones");
    assert!(!is_raise(None, b(0, 4), 10));
    assert!(!is_raise(None, b(2, 7), 10));
    assert!(!is_raise(None, b(2, 0), 10));
}

#[test]
fn face_to_face_raises() {
    let p = Some(b(4, 3));
    assert!(is_raise(p, b(4, 4), 20), "same quantity, higher face");
    assert!(is_raise(p, b(4, 6), 20));
    assert!(!is_raise(p, b(4, 3), 20), "the same bid is no raise");
    assert!(!is_raise(p, b(4, 2), 20), "same quantity, lower face");
    assert!(is_raise(p, b(5, 2), 20), "higher quantity, any face");
    assert!(!is_raise(p, b(3, 6), 20), "lower quantity");
}

#[test]
fn bids_on_ones_halve_and_double() {
    // face → ones: at least half, rounded up
    assert!(is_raise(Some(b(5, 4)), b(3, 1), 20));
    assert!(!is_raise(Some(b(5, 4)), b(2, 1), 20));
    assert!(is_raise(Some(b(6, 4)), b(3, 1), 20));
    assert!(!is_raise(Some(b(6, 4)), b(2, 1), 20));
    assert!(is_raise(Some(b(1, 5)), b(1, 1), 20));
    // ones → ones: higher quantity
    assert!(is_raise(Some(b(3, 1)), b(4, 1), 20));
    assert!(!is_raise(Some(b(3, 1)), b(3, 1), 20));
    // ones → face: more than double
    assert!(is_raise(Some(b(3, 1)), b(7, 2), 20));
    assert!(!is_raise(Some(b(3, 1)), b(6, 6), 20));
    assert!(!is_raise(Some(b(3, 1)), b(7, 2), 6), "still capped by the dice in play");
    assert_eq!(min_raise(Some(b(5, 4)), 1, 20), Some(3));
    assert_eq!(min_raise(Some(b(2, 1)), 6, 20), Some(5));
    assert_eq!(min_raise(Some(b(4, 3)), 3, 20), Some(5));
    assert_eq!(min_raise(Some(b(4, 3)), 5, 20), Some(4));
    assert_eq!(min_raise(Some(b(10, 6)), 2, 10), None);
    assert_eq!(min_raise(Some(b(10, 6)), 1, 10), Some(5));
    assert_eq!(min_raise(None, 1, 10), None);
}

#[test]
fn ones_are_wild_except_on_ones() {
    assert_eq!(matches(&[1, 1, 4, 4, 2], 4), 4);
    assert_eq!(matches(&[1, 1, 4, 4, 2], 1), 2);
    assert_eq!(matches(&[3, 5, 6], 2), 0);
}

#[test]
fn illegal_and_out_of_turn_bids_change_nothing() {
    let mut s = rigged(&[&[2, 2, 3, 4, 5], &[6, 6, 6, 1, 2]]);
    let before = snapshot(&s);
    bid(&mut s, "b", 2, 3); // not b's turn
    bid(&mut s, "a", 1, 1); // opening on ones
    bid(&mut s, "a", 11, 3); // more than the 10 dice
    act(&mut s, "a", json!({"type": "liar"})); // nothing to challenge
    act(&mut s, "a", json!({"type": "spot"}));
    act(&mut s, "a", json!({"type": "roll"})); // already rolled
    act(&mut s, "zz", json!({"type": "bid", "q": 1, "face": 2})); // not seated
    act(&mut s, "a", json!({"type": "rematch"})); // not over
    assert_eq!(snapshot(&s), before);

    bid(&mut s, "a", 2, 3);
    assert_eq!(s.order[s.turn], "b");
    let before = snapshot(&s);
    bid(&mut s, "b", 2, 2); // lower face
    bid(&mut s, "b", 1, 6); // lower quantity
    bid(&mut s, "a", 3, 3); // a again
    assert_eq!(snapshot(&s), before);
    bid(&mut s, "b", 2, 5);
    assert_eq!(s.bids.len(), 2);
    assert_eq!(s.order[s.turn], "a");
}

#[test]
fn bidding_waits_for_every_roll() {
    let mut s = LiarsDice::setup(&players(3), 1);
    assert_eq!(s.phase, Phase::Roll);
    let opener = s.order[s.turn].clone();
    bid(&mut s, &opener, 1, 2);
    assert!(s.bids.is_empty(), "no bids before the cups are rolled");
    act(&mut s, "a", json!({"type": "roll"}));
    act(&mut s, "b", json!({"type": "roll"}));
    assert_eq!(s.phase, Phase::Roll);
    let v = serde_json::to_value(LiarsDice::public_view(&s)).unwrap();
    assert_eq!(v["waiting"], json!(["c"]));
    act(&mut s, "c", json!({"type": "roll"}));
    assert_eq!(s.phase, Phase::Bid);
    for seat in s.seats.values() {
        assert_eq!(seat.dice.len(), 5);
        assert!(seat.dice.iter().all(|d| (1..=6).contains(d)));
    }
}

// ----------------------------------------------------------- challenges

#[test]
fn liar_against_a_true_bid_costs_the_caller() {
    // fours (ones wild): a has 3, b has 2 → 5
    let mut s = rigged(&[&[4, 4, 1, 2, 3], &[4, 1, 6, 6, 6]]);
    bid(&mut s, "a", 5, 4);
    act(&mut s, "b", json!({"type": "liar"}));
    let r = s.reveal.clone().unwrap();
    assert_eq!(r.count, 5);
    assert!(r.holds);
    assert_eq!(r.loser.as_deref(), Some("b"));
    assert_eq!(r.bidder, "a");
    assert_eq!(r.caller, "b");
    assert_eq!(s.seats["b"].dice.len(), 4);
    assert_eq!(s.seats["a"].dice.len(), 5);
    assert_eq!(s.seats["b"].buzz, 1);
    assert_eq!(s.phase, Phase::Roll);
    assert_eq!(s.round, 2);
    assert_eq!(s.order[s.turn], "b", "the loser opens the next round");
    assert!(s.bids.is_empty());
    assert!(s.seats.values().all(|x| !x.rolled));
}

#[test]
fn liar_against_a_bluff_costs_the_bidder() {
    let mut s = rigged(&[&[4, 4, 1, 2, 3], &[4, 1, 6, 6, 6], &[2, 2, 2, 3, 3]]);
    bid(&mut s, "a", 3, 4);
    bid(&mut s, "b", 6, 4);
    act(&mut s, "c", json!({"type": "liar"}));
    let r = s.reveal.clone().unwrap();
    assert_eq!(r.count, 5);
    assert!(!r.holds);
    assert_eq!(r.loser.as_deref(), Some("b"));
    assert_eq!(r.bid, b(6, 4));
    assert_eq!(r.hands.len(), 3);
    assert_eq!(r.hands[0].faces, vec![4, 4, 1, 2, 3]);
    assert_eq!(s.seats["b"].dice.len(), 4);
    assert_eq!(s.order[s.turn], "b");
}

#[test]
fn bids_on_ones_count_only_ones() {
    let mut s = rigged(&[&[1, 1, 4, 4, 4], &[1, 6, 6, 6, 6]]);
    bid(&mut s, "a", 3, 6);
    bid(&mut s, "b", 2, 1); // half of 3, rounded up
    act(&mut s, "a", json!({"type": "liar"}));
    let r = s.reveal.clone().unwrap();
    assert_eq!(r.count, 3);
    assert_eq!(r.loser.as_deref(), Some("a"));
}

#[test]
fn spot_on_exact_wins_a_die_back() {
    let mut s = rigged(&[&[5, 5, 1, 2, 3], &[5, 2, 6, 6], &[2, 2, 2]]);
    bid(&mut s, "a", 4, 5);
    act(&mut s, "b", json!({"type": "spot"}));
    let r = s.reveal.clone().unwrap();
    assert!(r.holds);
    assert_eq!(r.call, Call::Spot);
    assert_eq!(r.loser, None);
    assert_eq!(r.gainer.as_deref(), Some("b"));
    assert_eq!(s.seats["b"].dice.len(), 5);
    assert_eq!(s.seats["a"].dice.len(), 5);
    assert_eq!(s.order[s.turn], "b", "the caller opens");
}

#[test]
fn spot_on_never_goes_above_five() {
    let mut s = rigged(&[&[5, 5, 1, 2, 3], &[5, 2, 6, 6, 6]]);
    bid(&mut s, "a", 4, 5);
    act(&mut s, "b", json!({"type": "spot"}));
    let r = s.reveal.clone().unwrap();
    assert!(r.holds);
    assert_eq!(r.gainer, None);
    assert_eq!(s.seats["b"].dice.len(), 5);
}

#[test]
fn spot_on_wrong_costs_the_caller() {
    let mut s = rigged(&[&[5, 5, 1, 2, 3], &[5, 2, 6, 6, 6]]);
    bid(&mut s, "a", 3, 5);
    act(&mut s, "b", json!({"type": "spot"}));
    let r = s.reveal.clone().unwrap();
    assert!(!r.holds);
    assert_eq!(r.count, 4);
    assert_eq!(r.loser.as_deref(), Some("b"));
    assert_eq!(s.seats["b"].dice.len(), 4);
}

#[test]
fn spot_on_house_rule_can_be_switched_off_before_the_first_round() {
    let mut s = LiarsDice::setup(&players(2), 3);
    act(&mut s, "a", json!({"type": "rule", "spot_on": false}));
    assert!(!s.spot_on);
    act(&mut s, "a", json!({"type": "roll"}));
    act(&mut s, "b", json!({"type": "roll"}));
    let opener = s.order[s.turn].clone();
    let other = s.order[1 - s.turn].clone();
    bid(&mut s, &opener, 1, 2);
    let before = snapshot(&s);
    act(&mut s, &other, json!({"type": "spot"}));
    assert_eq!(snapshot(&s), before, "spot on is off");
    let v = serde_json::to_value(LiarsDice::private_view(&s, &other)).unwrap();
    assert_eq!(v["can_spot"], false);
    assert_eq!(v["can_liar"], true);
    act(&mut s, &other, json!({"type": "liar"}));
    // After the first challenge the rule is fixed.
    act(&mut s, "a", json!({"type": "rule", "spot_on": true}));
    assert!(!s.spot_on);
}

#[test]
fn turn_order_skips_players_who_are_out() {
    let mut s = rigged(&[&[2, 3, 4, 5, 6], &[6], &[2, 2, 2, 3, 3]]);
    // b bluffs on its last die and is called out
    bid(&mut s, "a", 1, 2);
    bid(&mut s, "b", 9, 6);
    act(&mut s, "c", json!({"type": "liar"}));
    let r = s.reveal.clone().unwrap();
    assert_eq!(r.loser.as_deref(), Some("b"));
    assert!(r.out);
    assert_eq!(s.seats["b"].dice.len(), 0);
    assert_eq!(s.phase, Phase::Roll);
    assert_eq!(s.order[s.turn], "c", "b is out, so the next player opens");
    let v = serde_json::to_value(LiarsDice::public_view(&s)).unwrap();
    assert_eq!(v["seats"]["b"]["out"], true);
    assert_eq!(v["waiting"], json!(["a", "c"]));
    // b can't roll or bid any more, and is skipped
    let before = snapshot(&s);
    act(&mut s, "b", json!({"type": "roll"}));
    assert_eq!(snapshot(&s), before);
    act(&mut s, "a", json!({"type": "roll"}));
    act(&mut s, "c", json!({"type": "roll"}));
    assert_eq!(s.phase, Phase::Bid);
    bid(&mut s, "c", 1, 2);
    assert_eq!(s.order[s.turn], "a", "c → a, skipping b");
    let pv = serde_json::to_value(LiarsDice::private_view(&s, "b")).unwrap();
    assert_eq!(pv["alive"], false);
    assert_eq!(pv["dice"], json!([]));
    assert_eq!(s.total(), 10);
}

#[test]
fn last_player_with_dice_wins_and_rematch_resets() {
    let mut s = rigged(&[&[2, 3, 4, 5, 6], &[6]]);
    bid(&mut s, "a", 3, 2);
    act(&mut s, "b", json!({"type": "liar"})); // only one 2 on the table
    let r = s.reveal.clone().unwrap();
    assert_eq!(r.loser.as_deref(), Some("a"));
    assert_eq!(s.phase, Phase::Roll);

    // b's last die
    let mut s = rigged(&[&[2, 3, 4, 5, 6], &[6]]);
    bid(&mut s, "a", 1, 2);
    act(&mut s, "b", json!({"type": "liar"}));
    assert_eq!(s.reveal.as_ref().unwrap().loser.as_deref(), Some("b"));
    assert_eq!(s.phase, Phase::Over);
    assert_eq!(s.winner.as_deref(), Some("a"));
    let v = serde_json::to_value(LiarsDice::public_view(&s)).unwrap();
    assert_eq!(v["winner"], "a");

    act(&mut s, "b", json!({"type": "rematch"}));
    assert_eq!(s.phase, Phase::Roll);
    assert_eq!(s.round, 1);
    assert_eq!(s.game, 2);
    assert!(s.winner.is_none() && s.reveal.is_none() && s.bids.is_empty());
    assert!(s.seats.values().all(|x| x.dice.len() == 5 && !x.rolled));
    assert_eq!(s.order[s.turn], "a", "the winner opens the rematch");
}

// ------------------------------------------------------------- privacy

#[test]
fn public_view_never_holds_faces_before_a_reveal() {
    let mut s = LiarsDice::setup(&players(4), 11);
    for p in s.order.clone() {
        act(&mut s, &p, json!({"type": "roll"}));
    }
    let opener = s.order[s.turn].clone();
    bid(&mut s, &opener, 2, 3);
    let v = serde_json::to_value(LiarsDice::public_view(&s)).unwrap();
    assert!(v["reveal"].is_null());
    let text = v.to_string();
    assert!(!text.contains("faces"));
    // every seat value is a plain count
    for (_, seat) in v["seats"].as_object().unwrap() {
        assert!(seat["dice"].is_u64());
    }
    fn no_arrays_of_dice(v: &Value) -> bool {
        match v {
            Value::Array(a) => a.iter().all(|x| !x.is_u64()) && a.iter().all(no_arrays_of_dice),
            Value::Object(o) => o.values().all(no_arrays_of_dice),
            _ => true,
        }
    }
    assert!(no_arrays_of_dice(&v), "no array of numbers anywhere: {text}");

    // After a challenge only the revealed (old) dice are public; the next
    // round's rolls stay hidden.
    let next = s.order[s.turn].clone();
    act(&mut s, &next, json!({"type": "liar"}));
    for p in s.order.clone() {
        act(&mut s, &p, json!({"type": "roll"}));
    }
    let v = serde_json::to_value(LiarsDice::public_view(&s)).unwrap();
    let mut without = v.clone();
    without.as_object_mut().unwrap().remove("reveal");
    assert!(no_arrays_of_dice(&without));
    assert_eq!(v["reveal"]["round"], 1);
}

#[test]
fn phone_sees_only_its_own_dice() {
    let mut s = LiarsDice::setup(&players(3), 5);
    let v = serde_json::to_value(LiarsDice::private_view(&s, "a")).unwrap();
    assert_eq!(v["dice"], json!([]), "nothing to see before rolling");
    assert_eq!(v["can_roll"], true);
    act(&mut s, "a", json!({"type": "roll"}));
    let v = serde_json::to_value(LiarsDice::private_view(&s, "a")).unwrap();
    assert_eq!(v["dice"], json!(s.seats["a"].dice));
    assert_eq!(v["can_roll"], false);
    let text = v.to_string();
    assert!(!text.contains("faces"));
    let spect = serde_json::to_value(LiarsDice::private_view(&s, "zz")).unwrap();
    assert_eq!(spect["spectator"], true);
    assert!(spect.get("dice").is_none());
    assert!(spect.get("legal").is_none());
}

#[test]
fn private_view_lists_legal_bids() {
    let mut s = rigged(&[&[2, 2, 3, 4, 5], &[6, 6, 6, 1, 2]]);
    let v = serde_json::to_value(LiarsDice::private_view(&s, "a")).unwrap();
    assert_eq!(v["my_turn"], true);
    assert_eq!(v["legal"], json!([null, 1, 1, 1, 1, 1]));
    assert_eq!(v["max_q"], 10);
    assert_eq!(v["can_liar"], false);
    bid(&mut s, "a", 4, 4);
    let v = serde_json::to_value(LiarsDice::private_view(&s, "b")).unwrap();
    assert_eq!(v["legal"], json!([2, 5, 5, 5, 4, 4]));
    assert_eq!(v["can_liar"], true);
    assert_eq!(v["can_spot"], true);
    let a = serde_json::to_value(LiarsDice::private_view(&s, "a")).unwrap();
    assert_eq!(a["my_turn"], false);
    assert_eq!(a["legal"], json!([null, null, null, null, null, null]));
}

// ----------------------------------------------------------------- bots

#[test]
fn binomial_tail() {
    assert!((at_least(3, 0.5, 2) - 0.5).abs() < 1e-9);
    assert_eq!(at_least(5, 0.3, 0), 1.0);
    assert_eq!(at_least(5, 0.3, 6), 0.0);
    assert!((at_least(10, 1.0 / 3.0, 1) - (1.0 - (2.0f64 / 3.0).powi(10))).abs() < 1e-9);
}

#[test]
fn bots_play_whole_games_for_every_table_size() {
    for n in 2..=8 {
        for seed in 0..12 {
            let mut s = LiarsDice::setup(&players(n), seed * 31 + n as u64);
            let pids = s.order.clone();
            let steps = bot_playout::<LiarsDice>(&mut s, &pids, 50_000);
            assert_eq!(s.phase, Phase::Over, "{n} players, seed {seed}");
            let w = s.winner.clone().unwrap();
            assert!(s.seats[&w].alive());
            assert_eq!(s.seats.values().filter(|x| x.alive()).count(), 1);
            assert!(steps < 50_000);
        }
    }
}

#[test]
fn bots_call_impossible_bids() {
    let mut s = rigged(&[&[2, 2, 3, 4, 5], &[6, 6, 6, 3, 2]]);
    bid(&mut s, "a", 9, 5);
    for _ in 0..20 {
        let mut t = s.clone();
        let a = LiarsDice::bot(&mut t, "b").unwrap();
        assert!(matches!(a, Action::Liar | Action::Spot), "{a:?}");
    }
}

#[test]
fn bots_raise_safe_bids() {
    // b holds four sixes: a bid of 2 sixes is certainly true.
    let mut s = rigged(&[&[2, 2, 3, 4, 5], &[6, 6, 6, 6, 2]]);
    bid(&mut s, "a", 2, 6);
    s.spot_on = false;
    let mut raises = 0;
    for seed in 0..40 {
        let mut t = s.clone();
        t.rng = Rng::new(seed);
        if let Some(Action::Bid { q, face }) = LiarsDice::bot(&mut t, "b") {
            assert!(is_raise(Some(b(2, 6)), b(q, face), 10));
            raises += 1;
        }
    }
    assert_eq!(raises, 40, "never calls a bid it can see is true");
}

#[test]
fn bot_rolls_then_waits_for_its_turn() {
    let mut s = LiarsDice::setup(&players(3), 2);
    assert!(matches!(LiarsDice::bot(&mut s.clone(), "a"), Some(Action::Roll)));
    for p in s.order.clone() {
        act(&mut s, &p, json!({"type": "roll"}));
    }
    let turn = s.order[s.turn].clone();
    for p in s.order.clone() {
        let json = serde_json::to_string(&s).unwrap();
        let step = json_bot_step::<LiarsDice>(&json, &p).unwrap();
        assert_eq!(step.is_some(), p == turn, "{p}");
    }
    // An eliminated seat never acts.
    s.seats.get_mut("b").unwrap().dice.clear();
    assert!(LiarsDice::bot(&mut s, "b").is_none());
    assert!(LiarsDice::bot(&mut s, "zz").is_none());
}

#[test]
fn bot_opening_bid_is_legal() {
    for seed in 0..50 {
        let mut s = LiarsDice::setup(&players(4), seed);
        for p in s.order.clone() {
            act(&mut s, &p, json!({"type": "roll"}));
        }
        let turn = s.order[s.turn].clone();
        let Some(Action::Bid { q, face }) = LiarsDice::bot(&mut s, &turn) else { panic!("opens with a bid") };
        assert!(is_raise(None, b(q, face), 20));
    }
}

// ------------------------------------------------------------ JSON bridge

#[test]
fn json_bridge_round_trip() {
    let st = json_setup::<LiarsDice>(r#"[{"pid":"a","name":"A","color":"blue"},{"pid":"b","bot":true}]"#, 9).unwrap();
    let st = json_action::<LiarsDice>(&st, "a", r#"{"type":"roll"}"#).unwrap();
    assert!(json_action::<LiarsDice>(&st, "a", r#"{"type":"nonsense"}"#).is_err());
    let st = json_action::<LiarsDice>(&st, "b", r#"{"type":"roll"}"#).unwrap();
    let pv: Value = serde_json::from_str(&json_public_view::<LiarsDice>(&st).unwrap()).unwrap();
    assert_eq!(pv["phase"], "bid");
    assert_eq!(pv["total"], 10);
    assert_eq!(pv["seats"]["a"]["dice"], 5);
    let me: Value = serde_json::from_str(&json_private_view::<LiarsDice>(&st, "b").unwrap()).unwrap();
    assert_eq!(me["dice"].as_array().unwrap().len(), 5);
    // The state survives a round trip unchanged.
    let s: State = serde_json::from_str(&st).unwrap();
    assert_eq!(serde_json::to_string(&s).unwrap(), st);
}

#[test]
fn bots_bid_for_a_while_and_win_more_challenges_than_they_lose() {
    // Stepping by hand: count bids per round and how challenges go.
    let (mut bids, mut rounds, mut liar_right, mut liar_wrong, mut spots) = (0u32, 0u32, 0u32, 0u32, 0u32);
    for seed in 0..30 {
        let mut s = LiarsDice::setup(&players(4), seed);
        let mut seen = 0;
        for _ in 0..20_000 {
            if s.phase == Phase::Over {
                break;
            }
            let pid = match s.phase {
                Phase::Roll => s.order.iter().find(|p| s.seats[*p].alive() && !s.seats[*p].rolled).unwrap().clone(),
                _ => s.order[s.turn].clone(),
            };
            let a = LiarsDice::bot(&mut s, &pid).unwrap();
            if matches!(a, Action::Bid { .. }) {
                bids += 1;
            }
            LiarsDice::action(&mut s, &pid, a);
            if let Some(r) = s.reveal.as_ref().filter(|r| r.seq != seen) {
                seen = r.seq;
                rounds += 1;
                match (r.call, r.holds) {
                    (Call::Spot, _) => spots += 1,
                    (Call::Liar, false) => liar_right += 1,
                    (Call::Liar, true) => liar_wrong += 1,
                }
            }
        }
        assert_eq!(s.phase, Phase::Over);
    }
    let per_round = bids as f64 / rounds as f64;
    println!("bids/round {per_round:.2}, liar right {liar_right}, wrong {liar_wrong}, spot {spots}");
    assert!(per_round > 2.0, "bots bid before calling: {per_round}");
    assert!(liar_right > liar_wrong, "calls are usually right");
}
