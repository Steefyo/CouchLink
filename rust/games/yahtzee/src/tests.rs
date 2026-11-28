use super::*;
use couchlink_core::{bot_playout, json_action, json_bot_step, json_private_view, json_public_view, json_setup, players};
use serde_json::{json, Value};

fn act(s: &mut State, pid: &str, a: Value) {
    Yahtzee::action(s, pid, serde_json::from_value(a).unwrap());
}

fn fresh(n: usize) -> State {
    Yahtzee::setup(&players(n), 42)
}

/// Puts these dice on the table for the current player, as if rolled once.
fn rigged(s: &mut State, dice: [u8; 5]) {
    s.dice = dice;
    s.rolls = 1;
    s.held = [false; 5];
}

fn sheet_with(filled: &[(Cat, u16)]) -> Sheet {
    let mut s = Sheet::default();
    for &(c, p) in filled {
        s.boxes[c.idx()] = Some(p);
    }
    s
}

fn opt(sheet: &Sheet, dice: [u8; 5], cat: Cat) -> Option<u16> {
    sheet.options(&dice)[cat.idx()]
}

// ---------------------------------------------------------------- scoring

#[test]
fn upper_section_counts_one_face() {
    let d = [1, 1, 3, 6, 6];
    assert_eq!(score(Cat::Ones, &d), 2);
    assert_eq!(score(Cat::Twos, &d), 0);
    assert_eq!(score(Cat::Threes, &d), 3);
    assert_eq!(score(Cat::Fours, &d), 0);
    assert_eq!(score(Cat::Fives, &d), 0);
    assert_eq!(score(Cat::Sixes, &d), 12);
}

#[test]
fn kinds_score_the_total() {
    assert_eq!(score(Cat::ThreeKind, &[4, 4, 4, 2, 1]), 15);
    assert_eq!(score(Cat::ThreeKind, &[4, 4, 3, 2, 1]), 0);
    assert_eq!(score(Cat::FourKind, &[5, 5, 5, 5, 2]), 22);
    assert_eq!(score(Cat::FourKind, &[5, 5, 5, 2, 2]), 0);
    assert_eq!(score(Cat::ThreeKind, &[6, 6, 6, 6, 6]), 30, "five of a kind is also three of a kind");
    assert_eq!(score(Cat::FourKind, &[6, 6, 6, 6, 6]), 30);
}

#[test]
fn full_house_needs_three_and_two() {
    assert_eq!(score(Cat::FullHouse, &[2, 2, 3, 3, 3]), 25);
    assert_eq!(score(Cat::FullHouse, &[2, 2, 3, 3, 4]), 0);
    assert_eq!(score(Cat::FullHouse, &[3, 3, 3, 3, 2]), 0);
    assert_eq!(score(Cat::FullHouse, &[3, 3, 3, 3, 3]), 0, "only as a joker");
}

#[test]
fn straights() {
    for d in [[1, 2, 3, 4, 6], [2, 3, 4, 5, 5], [6, 5, 3, 4, 1], [3, 4, 5, 6, 6]] {
        assert_eq!(score(Cat::SmallStraight, &d), 30, "{d:?}");
        assert_eq!(score(Cat::LargeStraight, &d), 0, "{d:?}");
    }
    for d in [[1, 2, 3, 4, 5], [6, 2, 3, 4, 5]] {
        assert_eq!(score(Cat::SmallStraight, &d), 30);
        assert_eq!(score(Cat::LargeStraight, &d), 40);
        assert!(is_large_straight(&d));
    }
    assert_eq!(score(Cat::SmallStraight, &[1, 2, 3, 5, 6]), 0);
    assert_eq!(score(Cat::LargeStraight, &[1, 2, 3, 4, 6]), 0);
}

#[test]
fn yahtzee_and_chance() {
    assert_eq!(score(Cat::Yahtzee, &[4, 4, 4, 4, 4]), 50);
    assert_eq!(score(Cat::Yahtzee, &[4, 4, 4, 4, 3]), 0);
    assert_eq!(score(Cat::Chance, &[1, 2, 3, 4, 6]), 16);
}

#[test]
fn any_open_box_can_be_scratched() {
    let sheet = Sheet::default();
    let o = sheet.options(&[1, 2, 2, 4, 6]);
    assert!(o.iter().all(|x| x.is_some()));
    assert_eq!(o[Cat::Yahtzee.idx()], Some(0));
    assert_eq!(o[Cat::FullHouse.idx()], Some(0));
    let filled = sheet_with(&[(Cat::Chance, 20)]);
    assert_eq!(opt(&filled, [1, 2, 2, 4, 6], Cat::Chance), None, "filled boxes are closed");
}

#[test]
fn upper_bonus_at_63() {
    let mut s = sheet_with(&[(Cat::Ones, 3), (Cat::Twos, 6), (Cat::Threes, 9), (Cat::Fours, 12), (Cat::Fives, 15)]);
    assert_eq!(s.upper(), 45);
    assert_eq!(s.bonus(), 0);
    s.boxes[Cat::Sixes.idx()] = Some(18);
    assert_eq!(s.upper(), 63);
    assert_eq!(s.bonus(), 35);
    assert_eq!(s.total(), 98);
    s.boxes[Cat::Sixes.idx()] = Some(12);
    assert_eq!(s.bonus(), 0, "62 is not enough");
}

#[test]
fn joker_forces_the_matching_upper_box() {
    let sheet = sheet_with(&[(Cat::Yahtzee, 50)]);
    let o = sheet.options(&[3, 3, 3, 3, 3]);
    let allowed: Vec<Cat> = CATS.iter().copied().filter(|c| o[c.idx()].is_some()).collect();
    assert_eq!(allowed, vec![Cat::Threes]);
    assert_eq!(o[Cat::Threes.idx()], Some(15));
    assert!(sheet.earns_bonus(&[3, 3, 3, 3, 3]));
}

#[test]
fn joker_lower_boxes_at_full_value() {
    let sheet = sheet_with(&[(Cat::Yahtzee, 50), (Cat::Fours, 12)]);
    let d = [4, 4, 4, 4, 4];
    assert_eq!(opt(&sheet, d, Cat::FullHouse), Some(25));
    assert_eq!(opt(&sheet, d, Cat::SmallStraight), Some(30));
    assert_eq!(opt(&sheet, d, Cat::LargeStraight), Some(40));
    assert_eq!(opt(&sheet, d, Cat::ThreeKind), Some(20));
    assert_eq!(opt(&sheet, d, Cat::FourKind), Some(20));
    assert_eq!(opt(&sheet, d, Cat::Chance), Some(20));
    assert_eq!(opt(&sheet, d, Cat::Ones), None, "upper boxes wait while a lower one is open");
    assert_eq!(opt(&sheet, d, Cat::Sixes), None);
}

#[test]
fn joker_zero_in_upper_when_lower_full() {
    let sheet = sheet_with(&[
        (Cat::Fives, 15), (Cat::ThreeKind, 20), (Cat::FourKind, 0), (Cat::FullHouse, 25),
        (Cat::SmallStraight, 30), (Cat::LargeStraight, 40), (Cat::Yahtzee, 0), (Cat::Chance, 22),
    ]);
    let o = sheet.options(&[5, 5, 5, 5, 5]);
    for c in [Cat::Ones, Cat::Twos, Cat::Threes, Cat::Fours, Cat::Sixes] {
        assert_eq!(o[c.idx()], Some(0), "{c:?}");
    }
    assert_eq!(o[Cat::Fives.idx()], None);
    assert!(!sheet.earns_bonus(&[5, 5, 5, 5, 5]), "no bonus after a scratched Yahtzee");
}

#[test]
fn joker_applies_after_a_scratched_yahtzee_too() {
    let sheet = sheet_with(&[(Cat::Yahtzee, 0), (Cat::Twos, 4)]);
    assert_eq!(opt(&sheet, [2, 2, 2, 2, 2], Cat::LargeStraight), Some(40));
    assert!(!sheet.earns_bonus(&[2, 2, 2, 2, 2]));
}

#[test]
fn yahtzee_box_open_means_no_joker() {
    let sheet = Sheet::default();
    let d = [6, 6, 6, 6, 6];
    assert_eq!(opt(&sheet, d, Cat::Yahtzee), Some(50));
    assert_eq!(opt(&sheet, d, Cat::FullHouse), Some(0));
    assert_eq!(opt(&sheet, d, Cat::LargeStraight), Some(0));
    assert_eq!(opt(&sheet, d, Cat::Ones), Some(0));
    assert!(!sheet.earns_bonus(&d));
}

#[test]
fn bonus_yahtzee_scores_100_through_play() {
    let mut s = fresh(1);
    rigged(&mut s, [2, 2, 2, 2, 2]);
    act(&mut s, "a", json!({"type": "score", "cat": "yahtzee"}));
    assert_eq!(s.sheets["a"].get(Cat::Yahtzee), Some(50));
    rigged(&mut s, [2, 2, 2, 2, 2]);
    // Joker: the twos box is open, so the large straight is refused.
    act(&mut s, "a", json!({"type": "score", "cat": "large_straight"}));
    assert_eq!(s.sheets["a"].filled(), 1);
    act(&mut s, "a", json!({"type": "score", "cat": "twos"}));
    let sh = &s.sheets["a"];
    assert_eq!(sh.get(Cat::Twos), Some(10));
    assert_eq!(sh.yahtzee_bonus, 1);
    assert_eq!(sh.total(), 50 + 10 + 100);
    let ev = s.last_score.clone().unwrap();
    assert!(ev.yahtzee_bonus);
    rigged(&mut s, [2, 2, 2, 2, 2]);
    act(&mut s, "a", json!({"type": "score", "cat": "large_straight"}));
    assert_eq!(s.sheets["a"].get(Cat::LargeStraight), Some(40));
    assert_eq!(s.sheets["a"].yahtzee_bonus, 2);
}

#[test]
fn upper_bonus_event_fires_once() {
    let mut s = fresh(1);
    for (cat, dice) in [("ones", [1, 1, 1, 2, 3]), ("twos", [2, 2, 2, 1, 3]), ("threes", [3, 3, 3, 1, 2]),
        ("fours", [4, 4, 4, 1, 2]), ("fives", [5, 5, 5, 1, 2])] {
        rigged(&mut s, dice);
        act(&mut s, "a", json!({"type": "score", "cat": cat}));
        assert!(!s.last_score.as_ref().unwrap().upper_bonus);
    }
    rigged(&mut s, [6, 6, 6, 1, 2]);
    act(&mut s, "a", json!({"type": "score", "cat": "sixes"}));
    assert!(s.last_score.as_ref().unwrap().upper_bonus);
    assert_eq!(s.sheets["a"].bonus(), 35);
    rigged(&mut s, [6, 6, 6, 1, 2]);
    act(&mut s, "a", json!({"type": "score", "cat": "chance"}));
    assert!(!s.last_score.as_ref().unwrap().upper_bonus);
}

// ------------------------------------------------------------ turn flow

#[test]
fn three_rolls_at_most() {
    let mut s = fresh(2);
    for n in 1..=3 {
        act(&mut s, "a", json!({"type": "roll"}));
        assert_eq!(s.rolls, n);
        assert_eq!(s.last_roll.as_ref().unwrap().n, n);
    }
    let dice = s.dice;
    let seq = s.seq;
    act(&mut s, "a", json!({"type": "roll"}));
    assert_eq!((s.rolls, s.dice, s.seq), (3, dice, seq), "a fourth roll changes nothing");
}

#[test]
fn held_dice_stay_put() {
    let mut s = fresh(1);
    act(&mut s, "a", json!({"type": "roll"}));
    act(&mut s, "a", json!({"type": "hold", "i": 0}));
    act(&mut s, "a", json!({"type": "hold", "i": 3}));
    assert_eq!(s.held, [true, false, false, true, false]);
    for _ in 0..1 {
        let before = s.dice;
        act(&mut s, "a", json!({"type": "roll"}));
        assert_eq!(s.dice[0], before[0]);
        assert_eq!(s.dice[3], before[3]);
        assert_eq!(s.last_roll.as_ref().unwrap().rolled, [false, true, true, false, true]);
    }
    act(&mut s, "a", json!({"type": "hold", "i": 0}));
    assert!(!s.held[0], "hold toggles");
    act(&mut s, "a", json!({"type": "keep", "held": [true, true, true, true, false]}));
    assert_eq!(s.held, [true, true, true, true, false]);
}

#[test]
fn holds_need_a_roll_and_are_frozen_after_the_third() {
    let mut s = fresh(1);
    act(&mut s, "a", json!({"type": "hold", "i": 1}));
    assert_eq!(s.held, [false; 5], "no holding before the first roll");
    act(&mut s, "a", json!({"type": "hold", "i": 9}));
    assert_eq!(s.held, [false; 5]);
    for _ in 0..3 {
        act(&mut s, "a", json!({"type": "roll"}));
    }
    act(&mut s, "a", json!({"type": "hold", "i": 1}));
    act(&mut s, "a", json!({"type": "keep", "held": [true, true, true, true, true]}));
    assert_eq!(s.held, [false; 5]);
}

#[test]
fn holding_everything_means_no_throw() {
    let mut s = fresh(1);
    act(&mut s, "a", json!({"type": "roll"}));
    act(&mut s, "a", json!({"type": "keep", "held": [true, true, true, true, true]}));
    act(&mut s, "a", json!({"type": "roll"}));
    assert_eq!(s.rolls, 1);
}

#[test]
fn must_roll_before_scoring_and_not_twice_in_a_box() {
    let mut s = fresh(1);
    act(&mut s, "a", json!({"type": "score", "cat": "chance"}));
    assert_eq!(s.sheets["a"].filled(), 0);
    rigged(&mut s, [1, 2, 3, 4, 5]);
    act(&mut s, "a", json!({"type": "score", "cat": "chance"}));
    assert_eq!(s.sheets["a"].get(Cat::Chance), Some(15));
    assert_eq!(s.rolls, 0);
    rigged(&mut s, [6, 6, 6, 6, 5]);
    act(&mut s, "a", json!({"type": "score", "cat": "chance"}));
    assert_eq!(s.sheets["a"].get(Cat::Chance), Some(15));
    assert_eq!(s.sheets["a"].filled(), 1);
}

#[test]
fn turns_go_round_and_out_of_turn_is_ignored() {
    let mut s = fresh(3);
    act(&mut s, "b", json!({"type": "roll"}));
    assert_eq!(s.rolls, 0);
    act(&mut s, "zz", json!({"type": "roll"}));
    assert_eq!(s.rolls, 0);
    for want in ["a", "b", "c"] {
        assert_eq!(s.current(), want);
        assert_eq!(s.round(), 1);
        act(&mut s, want, json!({"type": "roll"}));
        act(&mut s, want, json!({"type": "hold", "i": 0}));
        act(&mut s, want, json!({"type": "score", "cat": "chance"}));
    }
    assert_eq!(s.current(), "a");
    assert_eq!(s.round(), 2);
    act(&mut s, "a", json!({"type": "roll"}));
    act(&mut s, "b", json!({"type": "score", "cat": "ones"}));
    assert_eq!(s.sheets["b"].filled(), 1, "b cannot score on a's turn");
    act(&mut s, "a", json!({"type": "score", "cat": "ones"}));
    assert_eq!(s.current(), "b");
    // Holds reset for the next player.
    assert_eq!(s.held, [false; 5]);
}

#[test]
fn game_ends_after_thirteen_rounds_with_a_winner_then_rematch() {
    let mut s = fresh(2);
    for r in 0..13 {
        for p in ["a", "b"] {
            assert_eq!(s.phase, Phase::Play);
            rigged(&mut s, if p == "a" { [6, 6, 6, 5, 5] } else { [1, 1, 2, 2, 3] });
            act(&mut s, p, json!({"type": "score", "cat": CATS[r]}));
        }
    }
    assert_eq!(s.phase, Phase::Over);
    assert_eq!(s.winners, vec!["a".to_string()]);
    act(&mut s, "a", json!({"type": "roll"}));
    assert_eq!(s.rolls, 0, "no rolling after the game");
    act(&mut s, "zz", json!({"type": "rematch"}));
    assert_eq!(s.phase, Phase::Over, "spectators cannot restart");
    act(&mut s, "b", json!({"type": "rematch"}));
    assert_eq!(s.phase, Phase::Play);
    assert_eq!(s.order, vec!["b".to_string(), "a".to_string()]);
    assert_eq!(s.current(), "b");
    assert_eq!(s.game, 2);
    assert!(s.sheets.values().all(|x| x.filled() == 0));
    act(&mut s, "b", json!({"type": "rematch"}));
    assert_eq!(s.game, 2, "rematch only at the end");
}

#[test]
fn tie_has_several_winners() {
    let mut s = fresh(2);
    for r in 0..13 {
        for p in ["a", "b"] {
            rigged(&mut s, [2, 3, 3, 4, 6]);
            act(&mut s, p, json!({"type": "score", "cat": CATS[r]}));
        }
    }
    assert_eq!(s.winners.len(), 2);
}

#[test]
fn roll_moments() {
    assert_eq!(roll_moment(&[5, 5, 5, 5, 5]).as_deref(), Some("yahtzee"));
    assert_eq!(roll_moment(&[2, 3, 4, 5, 6]).as_deref(), Some("large"));
    assert_eq!(roll_moment(&[2, 3, 4, 5, 5]), None);
}

// ---------------------------------------------------------------- views

#[test]
fn public_view_has_potentials_and_no_rng() {
    let mut s = fresh(2);
    let v = serde_json::to_value(Yahtzee::public_view(&s)).unwrap();
    assert!(v["potential"].as_array().unwrap().iter().all(|x| x.is_null()), "nothing before the first roll");
    rigged(&mut s, [3, 3, 3, 2, 2]);
    let v = serde_json::to_value(Yahtzee::public_view(&s)).unwrap();
    assert_eq!(v["potential"][Cat::FullHouse.idx()], 25);
    assert_eq!(v["potential"][Cat::Threes.idx()], 9);
    assert_eq!(v["turn"], "a");
    assert_eq!(v["sheets"]["b"]["total"], 0);
    assert!(v.get("rng").is_none());
    assert!(!v.to_string().contains("\"rng\""));
    assert!(v.get("me").is_none());
}

#[test]
fn private_view_has_buttons_and_spectators_get_the_table() {
    let mut s = fresh(2);
    let a = serde_json::to_value(Yahtzee::private_view(&s, "a")).unwrap();
    assert_eq!(a["me"], "a");
    assert_eq!(a["can_roll"], true);
    assert_eq!(a["can_hold"], false);
    assert_eq!(a["can_score"], false);
    let b = serde_json::to_value(Yahtzee::private_view(&s, "b")).unwrap();
    assert_eq!(b["can_roll"], false);
    rigged(&mut s, [1, 2, 3, 4, 5]);
    let a = serde_json::to_value(Yahtzee::private_view(&s, "a")).unwrap();
    assert_eq!(a["can_hold"], true);
    assert_eq!(a["can_score"], true);
    assert_eq!(a["potential"][Cat::LargeStraight.idx()], 40);
    assert_eq!(a["best"], "large_straight");
    let z = serde_json::to_value(Yahtzee::private_view(&s, "zz")).unwrap();
    assert_eq!(z["spectator"], true);
    assert!(z.get("me").is_none());
    assert!(z["sheets"]["a"].is_object());
}

#[test]
fn json_bridge_round_trip() {
    let st = json_setup::<Yahtzee>(r#"[{"pid":"a","name":"A","color":"blue"},{"pid":"b"}]"#, 9).unwrap();
    let st = json_action::<Yahtzee>(&st, "a", r#"{"type":"roll"}"#).unwrap();
    let st = json_action::<Yahtzee>(&st, "a", r#"{"type":"hold","i":2}"#).unwrap();
    assert!(json_action::<Yahtzee>(&st, "a", r#"{"type":"nonsense"}"#).is_err());
    assert!(json_action::<Yahtzee>(&st, "a", r#"{"type":"score","cat":"sevens"}"#).is_err());
    let pv: Value = serde_json::from_str(&json_public_view::<Yahtzee>(&st).unwrap()).unwrap();
    assert_eq!(pv["rolls"], 1);
    assert_eq!(pv["held"][2], true);
    let st = json_action::<Yahtzee>(&st, "a", r#"{"type":"score","cat":"three_kind"}"#).unwrap();
    let me: Value = serde_json::from_str(&json_private_view::<Yahtzee>(&st, "b").unwrap()).unwrap();
    assert_eq!(me["my_turn"], true);
    assert_eq!(me["last_score"]["cat"], "three_kind");
    let back: State = serde_json::from_str(&st).unwrap();
    assert_eq!(serde_json::to_string(&back).unwrap(), st);
}

// ----------------------------------------------------------------- bots

#[test]
fn bot_waits_for_its_turn_and_rolls_first() {
    let mut s = fresh(2);
    let json = serde_json::to_string(&s).unwrap();
    assert!(json_bot_step::<Yahtzee>(&json, "b").unwrap().is_none());
    assert!(matches!(Yahtzee::bot(&mut s, "a"), Some(Action::Roll)));
}

#[test]
fn bot_holds_toward_good_dice() {
    let mut s = fresh(1);
    rigged(&mut s, [6, 6, 6, 6, 2]);
    match Yahtzee::bot(&mut s, "a") {
        Some(Action::Keep { held }) => assert_eq!(held, [true, true, true, true, false]),
        other => panic!("expected keep, got {other:?}"),
    }
    rigged(&mut s, [2, 3, 4, 5, 5]);
    match Yahtzee::bot(&mut s, "a") {
        Some(Action::Keep { held }) => assert_eq!(held.iter().filter(|&&h| h).count(), 4),
        other => panic!("expected keep, got {other:?}"),
    }
    // A Yahtzee is scored at once.
    rigged(&mut s, [4, 4, 4, 4, 4]);
    assert!(matches!(Yahtzee::bot(&mut s, "a"), Some(Action::Score { cat: Cat::Yahtzee })));
}

#[test]
fn bot_scratches_cheaply() {
    // Late game: only ones, yahtzee and large straight open, junk dice.
    let mut sheet = Sheet::default();
    for c in CATS {
        if ![Cat::Ones, Cat::Yahtzee, Cat::LargeStraight].contains(&c) {
            sheet.boxes[c.idx()] = Some(10);
        }
    }
    assert_eq!(best_box(&sheet, &[2, 3, 3, 6, 6]), Some(Cat::Ones));
}

#[test]
fn bots_only_games_for_every_table_size() {
    for n in 1..=8 {
        let mut s = Yahtzee::setup(&players(n), 100 + n as u64);
        let pids = s.order.clone();
        let steps = bot_playout::<Yahtzee>(&mut s, &pids, 13 * 8 * n);
        assert_eq!(s.phase, Phase::Over, "{n} seats");
        assert!(s.sheets.values().all(|x| x.full()));
        assert!(steps >= 13 * 2 * n, "at least a roll and a score per turn");
        assert!(!s.winners.is_empty());
    }
}

#[test]
fn bots_score_well_on_average() {
    let games = 60;
    let mut total = 0u32;
    let mut yahtzees = 0;
    for seed in 0..games {
        let mut s = Yahtzee::setup(&players(1), seed);
        let mut guard = 0;
        while s.phase == Phase::Play {
            let a = Yahtzee::bot(&mut s, "a").expect("bot acts on its turn");
            Yahtzee::action(&mut s, "a", a);
            guard += 1;
            assert!(guard < 13 * 8);
        }
        total += s.sheets["a"].total() as u32;
        if s.sheets["a"].get(Cat::Yahtzee) == Some(50) {
            yahtzees += 1;
        }
    }
    let avg = total as f64 / games as f64;
    println!("bot average over {games} games: {avg:.1}, Yahtzee box filled {yahtzees} times");
    assert!(avg > 190.0, "bot average {avg}");
}
