use super::*;
use couchlink_core::{bot_playout, json_action, json_private_view, json_public_view, json_setup, players};
use serde_json::{json, Value};

fn act(s: &mut State, pid: &str, a: Value) {
    Baccarat::action(s, pid, serde_json::from_value(a).unwrap());
}

fn game(n: usize) -> State {
    Baccarat::setup(&players(n), 42)
}

/// A card worth `v` (0 gives a ten), in suit `suit`.
fn v(n: u8) -> Card {
    if n == 0 { 9 } else { n - 1 }
}

/// Stacks the shoe so the next cards come out in `cards` order, with plenty
/// of padding behind them and the cut card well away.
fn rig(s: &mut State, cards: &[Card]) {
    let mut shoe: Vec<Card> = vec![12; 100];
    shoe.extend(cards.iter().rev());
    s.shoe = shoe;
    s.cut = 20;
}

fn bet(s: &mut State, pid: &str, spot: &str, amount: u32) {
    act(s, pid, json!({"type": "bet", "spot": spot, "amount": amount}));
}

fn pv(s: &State) -> Value {
    serde_json::to_value(Baccarat::public_view(s)).unwrap()
}

fn me(s: &State, pid: &str) -> Value {
    serde_json::to_value(Baccarat::private_view(s, pid)).unwrap()
}

/// Deals a coup from the given cards, by script.
fn coup(cards: &[Card]) -> (Vec<Card>, Vec<Card>) {
    let mut it = cards.iter().copied();
    play_coup(|| it.next().expect("the script ran out of cards"))
}

// ---- hand values

#[test]
fn card_values_and_totals() {
    assert_eq!(value(0), 1, "ace");
    for r in 1..9 {
        assert_eq!(value(r), r + 1);
    }
    for r in 9..13 {
        assert_eq!(value(r), 0, "tens and faces");
    }
    assert_eq!(value(13 + 4), 5, "suit does not matter");
    assert_eq!(total(&[v(7), v(8)]), 5, "15 counts 5");
    assert_eq!(total(&[9, 12]), 0, "ten and king is baccarat");
    assert_eq!(total(&[v(9), v(9), v(9)]), 7);
    assert_eq!(total(&[0, 12]), 1);
}

#[test]
fn pairs_go_by_rank_not_value() {
    assert!(is_pair(&[12, 12 + 13]), "two kings");
    assert!(!is_pair(&[11, 12]), "queen and king are both 0 but no pair");
    assert!(is_pair(&[3, 3 + 26, 5]), "only the first two cards count");
    assert!(!is_pair(&[3, 5, 3]));
}

// ---- naturals and the tableau

#[test]
fn naturals_stand_on_both_sides() {
    // Player 8 vs Banker 2: nobody draws.
    let (p, b) = coup(&[v(4), v(1), v(4), v(1)]);
    assert_eq!((p.len(), b.len()), (2, 2));
    assert_eq!(winner(&p, &b), Winner::Player);
    // Player 0 vs Banker 9: nobody draws either.
    let (p, b) = coup(&[v(0), v(4), v(0), v(5)]);
    assert_eq!((p.len(), b.len(), total(&b)), (2, 2, 9));
    assert_eq!(winner(&p, &b), Winner::Banker);
    // 9 against 8 and 8 against 8.
    let (p, b) = coup(&[v(9), v(8), v(0), v(0)]);
    assert_eq!((p.len(), b.len(), winner(&p, &b)), (2, 2, Winner::Player));
    let (p, b) = coup(&[v(8), v(4), v(0), v(4)]);
    assert_eq!((p.len(), b.len(), winner(&p, &b)), (2, 2, Winner::Tie));
}

#[test]
fn player_draws_on_zero_to_five_and_stands_on_six_or_seven() {
    for pt in 0..=7u8 {
        // Banker holds a 7 so it never draws when the Player stands.
        let (p, b) = coup(&[v(pt), v(3), v(0), v(4), v(1), v(1)]);
        let drew = p.len() == 3;
        assert_eq!(drew, pt <= 5, "player on {pt}");
        if !drew {
            assert_eq!(b.len(), 2, "banker stands on 7");
        }
    }
}

#[test]
fn banker_after_player_stands_draws_on_zero_to_five() {
    for bt in 0..=7u8 {
        let (p, b) = coup(&[v(6), v(bt), v(0), v(0), v(1)]);
        assert_eq!(p.len(), 2);
        assert_eq!(b.len() == 3, bt <= 5, "banker on {bt} against a standing player");
    }
}

/// The fixed third-card chart: rows are the Banker's two-card total,
/// columns the value of the Player's third card (0–9). D draws, S stands.
const TABLEAU: [&str; 8] = [
    "DDDDDDDDDD", // 0
    "DDDDDDDDDD", // 1
    "DDDDDDDDDD", // 2
    "DDDDDDDDSD", // 3
    "SSDDDDDDSS", // 4
    "SSSSDDDDSS", // 5
    "SSSSSSDDSS", // 6
    "SSSSSSSSSS", // 7
];

#[test]
fn banker_tableau_matches_the_chart() {
    for (bt, row) in TABLEAU.iter().enumerate() {
        for (p3, ch) in row.chars().enumerate() {
            assert_eq!(banker_draws(bt as u8, Some(p3 as u8)), ch == 'D', "banker {bt}, player third {p3}");
        }
    }
}

#[test]
fn every_tableau_cell_plays_out_in_a_real_coup() {
    for (bt, row) in TABLEAU.iter().enumerate() {
        for (p3, ch) in row.chars().enumerate() {
            for pt in 0..=5u8 {
                // Player pt (draws), Banker bt, third card p3, then one more.
                let (p, b) = coup(&[v(pt), v(bt as u8), v(0), v(0), v(p3 as u8), v(2)]);
                assert_eq!(p.len(), 3, "player on {pt} draws");
                assert_eq!(value(p[2]), p3 as u8);
                assert_eq!(b.len() == 3, ch == 'D', "player {pt}, banker {bt}, third {p3}");
            }
        }
    }
}

#[test]
fn banker_on_three_draws_against_a_drawn_nine_but_not_an_eight() {
    let (_, b) = coup(&[v(1), v(3), v(0), v(0), v(9), v(5)]);
    assert_eq!(b.len(), 3);
    let (_, b) = coup(&[v(1), v(3), v(0), v(0), v(8), v(5)]);
    assert_eq!(b.len(), 2);
}

// ---- payouts

#[test]
fn payouts_and_commission() {
    let b = Bets { player: 100, banker: 100, tie: 10, ppair: 5, bpair: 5 };
    let p = payout(&b, Winner::Player, false, false);
    assert_eq!(p, Bets { player: 200, ..Bets::default() });
    let p = payout(&b, Winner::Banker, false, false);
    assert_eq!(p, Bets { banker: 195, ..Bets::default() }, "5% commission");
    let p = payout(&Bets { banker: 25, ..Bets::default() }, Winner::Banker, false, false);
    assert_eq!(p.banker, 48, "23.75 rounds down to 23");
    let p = payout(&Bets { banker: 5, ..Bets::default() }, Winner::Banker, false, false);
    assert_eq!(p.banker, 9);
}

#[test]
fn a_tie_pushes_player_and_banker_and_pays_eight_to_one() {
    let b = Bets { player: 100, banker: 50, tie: 10, ppair: 0, bpair: 0 };
    let p = payout(&b, Winner::Tie, false, false);
    assert_eq!(p, Bets { player: 100, banker: 50, tie: 90, ppair: 0, bpair: 0 });
}

#[test]
fn pairs_pay_eleven_to_one_whoever_wins() {
    let b = Bets { ppair: 10, bpair: 20, ..Bets::default() };
    assert_eq!(payout(&b, Winner::Banker, true, false), Bets { ppair: 120, ..Bets::default() });
    assert_eq!(payout(&b, Winner::Player, false, true), Bets { bpair: 240, ..Bets::default() });
    assert_eq!(payout(&b, Winner::Tie, true, true).total(), 360);
    assert_eq!(payout(&b, Winner::Tie, false, false).total(), 0);
}

#[test]
fn a_coup_settles_every_seat() {
    let mut s = game(3);
    // Player K K (0, a pair) draws a 5; Banker 3 4 = 7 stands. Banker wins 7–5.
    rig(&mut s, &[12, v(3), 12 + 13, v(4), v(5)]);
    bet(&mut s, "a", "player", 100);
    bet(&mut s, "a", "ppair", 10);
    bet(&mut s, "b", "banker", 200);
    act(&mut s, "c", json!({"type": "pass"}));
    act(&mut s, "a", json!({"type": "confirm"}));
    assert_eq!(s.coups, 0, "waiting for b");
    act(&mut s, "b", json!({"type": "confirm"}));
    assert_eq!(s.coups, 1);
    let c = s.last.as_ref().unwrap();
    assert_eq!((c.player_total, c.banker_total, c.winner), (5, 7, Winner::Banker));
    assert_eq!((c.player_two, c.banker_two, c.natural), (0, 7, false));
    assert!(c.player_pair && !c.banker_pair);
    assert_eq!(c.player.len(), 3);
    assert_eq!(c.banker.len(), 2);
    // a: loses 100 on the Player, wins 110 on the pair.
    let a = &c.seats["a"];
    assert_eq!((a.staked, a.returned, a.net), (110, 120, 10));
    assert_eq!(s.seats["a"].chips, 1010);
    // b: banker 200 pays 190.
    assert_eq!(c.seats["b"].net, 190);
    assert_eq!(s.seats["b"].chips, 1190);
    assert!(!c.seats.contains_key("c"), "c sat out");
    assert_eq!(s.seats["c"].chips, 1000);
    assert_eq!((s.seats["a"].buzz, s.seats["b"].buzz, s.seats["c"].buzz), (1, 1, 0));
    for x in s.seats.values() {
        assert!(!x.confirmed && !x.passed && x.bets.total() == 0, "the next round starts clean");
    }
    assert_eq!(s.road.len(), 1);
    assert_eq!(s.road[0].w, Winner::Banker);
    assert!(s.road[0].pp);
}

#[test]
fn player_and_banker_bets_push_on_a_tie() {
    let mut s = game(1);
    rig(&mut s, &[v(4), v(4), v(4), v(4)]);
    bet(&mut s, "a", "player", 100);
    bet(&mut s, "a", "banker", 100);
    bet(&mut s, "a", "tie", 10);
    act(&mut s, "a", json!({"type": "confirm"}));
    let c = s.last.as_ref().unwrap();
    assert_eq!(c.winner, Winner::Tie);
    assert!(c.natural);
    assert_eq!(c.seats["a"].net, 80);
    assert_eq!(s.seats["a"].chips, 1080);
}

// ---- the shoe

#[test]
fn the_first_coup_shuffles_an_eight_deck_shoe_and_burns() {
    let mut s = game(1);
    assert!(s.shoe.is_empty());
    assert!(pv(&s)["reshuffle_next"].as_bool().unwrap());
    bet(&mut s, "a", "banker", 10);
    act(&mut s, "a", json!({"type": "confirm"}));
    let c = s.last.clone().unwrap();
    assert!(c.new_shoe);
    let burn = c.burn_card.unwrap();
    let n = if value(burn) == 0 { 10 } else { value(burn) };
    assert_eq!(c.burned, n);
    let used = 1 + n as usize + c.player.len() + c.banker.len();
    assert_eq!(s.shoe.len(), SHOE_SIZE - used);
    assert!((CUT_MIN..=CUT_MAX).contains(&s.cut));
    assert_eq!(s.shoes, 1);
}

#[test]
fn a_fresh_shoe_holds_eight_of_every_card() {
    let mut s = game(1);
    let (burn, n) = s.new_shoe();
    assert_eq!(n, if value(burn) == 0 { 10 } else { value(burn) });
    assert_eq!(s.shoe.len(), SHOE_SIZE - 1 - n as usize);
    let mut counts = [0usize; 52];
    for &c in &s.shoe {
        counts[c as usize] += 1;
    }
    assert!(counts.iter().all(|&k| k <= DECKS));
    assert!(counts.iter().filter(|&&k| k == DECKS).count() >= 52 - 11, "only burned cards are missing");
}

#[test]
fn the_shoe_is_reshuffled_at_the_cut_card_and_the_road_restarts() {
    let mut s = game(1);
    let mut shuffles = 0;
    let mut max_road = 0;
    for _ in 0..400 {
        bet(&mut s, "a", "player", 5);
        act(&mut s, "a", json!({"type": "confirm"}));
        if s.seats["a"].broke() {
            act(&mut s, "a", json!({"type": "rebuy"}));
        }
        let c = s.last.as_ref().unwrap();
        if c.new_shoe {
            shuffles += 1;
            assert_eq!(s.road.len(), 1, "a new shoe starts a new road");
        }
        max_road = max_road.max(s.road.len());
        assert!(s.shoe.len() >= 6 || s.shoe.len() <= s.cut, "never runs dry");
    }
    assert!(shuffles >= 4, "400 coups use several shoes, got {shuffles}");
    assert_eq!(s.shoes, shuffles);
    // About 416 / 4.9 cards per coup, minus burn and cut.
    assert!((60..=90).contains(&max_road), "coups per shoe: {max_road}");
}

#[test]
fn deal_reshuffles_when_the_shoe_reaches_the_cut() {
    let mut s = game(1);
    rig(&mut s, &[v(1), v(1), v(1), v(1)]);
    s.cut = s.shoe.len(); // down to the cut card
    bet(&mut s, "a", "player", 5);
    act(&mut s, "a", json!({"type": "confirm"}));
    assert!(s.last.as_ref().unwrap().new_shoe);
    assert!(s.shoe.len() > 350);
}

// ---- betting

#[test]
fn bets_take_chips_and_clear_gives_them_back() {
    let mut s = game(2);
    bet(&mut s, "a", "player", 100);
    bet(&mut s, "a", "player", 25);
    bet(&mut s, "a", "tie", 5);
    assert_eq!(s.seats["a"].chips, 870);
    assert_eq!(s.seats["a"].bets.player, 125);
    act(&mut s, "a", json!({"type": "clear", "spot": "tie"}));
    assert_eq!((s.seats["a"].chips, s.seats["a"].bets.tie), (875, 0));
    act(&mut s, "a", json!({"type": "clear"}));
    assert_eq!((s.seats["a"].chips, s.seats["a"].bets.total()), (1000, 0));
}

#[test]
fn bets_are_capped_by_your_chips() {
    let mut s = game(2);
    bet(&mut s, "a", "banker", 5000);
    assert_eq!((s.seats["a"].chips, s.seats["a"].bets.banker), (0, 1000));
    bet(&mut s, "a", "player", 5);
    assert_eq!(s.seats["a"].bets.player, 0, "no chips left");
    assert!(!s.seats["a"].broke(), "chips on the table");
    bet(&mut s, "a", "player", 0);
    assert_eq!(s.seats["a"].bets.total(), 1000);
}

#[test]
fn illegal_actions_change_nothing() {
    let mut s = game(2);
    let before = serde_json::to_string(&s).unwrap();
    act(&mut s, "a", json!({"type": "confirm"}));
    act(&mut s, "a", json!({"type": "deal"}));
    act(&mut s, "a", json!({"type": "rebuy"}));
    act(&mut s, "zz", json!({"type": "bet", "spot": "player", "amount": 10}));
    act(&mut s, "a", json!({"type": "clear"}));
    assert_eq!(serde_json::to_string(&s).unwrap(), before);
    // Once confirmed, bets are locked.
    bet(&mut s, "a", "player", 50);
    act(&mut s, "a", json!({"type": "confirm"}));
    let locked = serde_json::to_string(&s).unwrap();
    bet(&mut s, "a", "player", 50);
    act(&mut s, "a", json!({"type": "clear"}));
    act(&mut s, "a", json!({"type": "pass"}));
    act(&mut s, "a", json!({"type": "confirm"}));
    assert_eq!(serde_json::to_string(&s).unwrap(), locked);
}

#[test]
fn the_deal_waits_for_everyone_with_chips() {
    let mut s = game(3);
    bet(&mut s, "a", "player", 10);
    act(&mut s, "a", json!({"type": "confirm"}));
    assert_eq!(pv(&s)["waiting"], json!(["b", "c"]));
    assert_eq!(pv(&s)["any_confirmed"], json!(true));
    act(&mut s, "b", json!({"type": "pass"}));
    assert_eq!(s.coups, 0);
    // c is broke: nothing to wait for.
    s.seats.get_mut("c").unwrap().chips = 0;
    act(&mut s, "b", json!({"type": "pass"})); // already passed: nothing
    assert_eq!(s.coups, 0, "a broke seat alone does not trigger the deal");
    act(&mut s, "c", json!({"type": "rebuy"}));
    assert_eq!(s.seats["c"].chips, 1000);
    assert_eq!(s.seats["c"].rebuys, 1);
    act(&mut s, "c", json!({"type": "pass"}));
    assert_eq!(s.coups, 1, "everyone done");
}

#[test]
fn broke_players_do_not_hold_up_the_table() {
    let mut s = game(2);
    s.seats.get_mut("b").unwrap().chips = 0;
    bet(&mut s, "a", "player", 10);
    act(&mut s, "a", json!({"type": "confirm"}));
    assert_eq!(s.coups, 1);
    assert!(me(&s, "b")["can_rebuy"].as_bool().unwrap());
    act(&mut s, "a", json!({"type": "rebuy"}));
    assert_eq!(s.seats["a"].rebuys, 0, "only when broke");
}

#[test]
fn nobody_betting_deals_nothing() {
    let mut s = game(2);
    act(&mut s, "a", json!({"type": "pass"}));
    act(&mut s, "b", json!({"type": "pass"}));
    assert_eq!(s.coups, 0);
    // Betting after a pass rejoins the coup.
    bet(&mut s, "a", "banker", 10);
    assert!(!s.seats["a"].passed);
    act(&mut s, "a", json!({"type": "confirm"}));
    assert_eq!(s.coups, 1);
}

#[test]
fn passing_returns_unconfirmed_chips() {
    let mut s = game(2);
    bet(&mut s, "a", "tie", 50);
    act(&mut s, "a", json!({"type": "pass"}));
    assert_eq!((s.seats["a"].chips, s.seats["a"].passed), (1000, true));
}

#[test]
fn a_confirmed_player_can_call_no_more_bets() {
    let mut s = game(3);
    bet(&mut s, "a", "player", 10);
    act(&mut s, "b", json!({"type": "deal"}));
    assert_eq!(s.coups, 0, "only a confirmed player can deal");
    act(&mut s, "a", json!({"type": "confirm"}));
    // b has chips down but has not confirmed; c has done nothing.
    bet(&mut s, "b", "banker", 20);
    act(&mut s, "a", json!({"type": "deal"}));
    assert_eq!(s.coups, 1);
    let c = s.last.as_ref().unwrap();
    assert!(c.seats.contains_key("a") && c.seats.contains_key("b"), "chips on the table play");
    assert!(!c.seats.contains_key("c"));
    assert_eq!(s.seats["c"].chips, 1000);
}

// ---- bots

#[test]
fn bot_bets_modestly_and_confirms_in_one_step() {
    for seed in 0..40 {
        let mut s = Baccarat::setup(&players(2), seed);
        match Baccarat::bot(&mut s, "a") {
            Some(Action::Bet { spot, amount, confirm }) => {
                assert!(confirm);
                assert!(matches!(spot, Spot::Player | Spot::Banker | Spot::Tie));
                assert!((5..=80).contains(&amount), "{amount}");
                assert_eq!(amount % 5, 0);
            }
            other => panic!("expected a bet, got {other:?}"),
        }
    }
    let mut s = game(2);
    bet(&mut s, "a", "player", 10);
    act(&mut s, "a", json!({"type": "confirm"}));
    assert!(Baccarat::bot(&mut s, "a").is_none(), "idle once confirmed");
    assert!(matches!(Baccarat::bot(&mut s, "b"), Some(Action::Bet { .. })));
}

#[test]
fn bot_confirms_chips_a_player_left_on_the_table() {
    let mut s = game(2);
    bet(&mut s, "a", "player", 30);
    assert!(matches!(Baccarat::bot(&mut s, "a"), Some(Action::Confirm)));
}

#[test]
fn bot_rebuys_when_broke() {
    let mut s = game(2);
    s.seats.get_mut("a").unwrap().chips = 0;
    assert!(matches!(Baccarat::bot(&mut s, "a"), Some(Action::Rebuy)));
}

#[test]
fn bots_play_whole_sessions_for_one_to_eight_seats() {
    for n in 1..=8 {
        for seed in 0..2 {
            let mut s = Baccarat::setup(&players(n), seed);
            let pids = s.order.clone();
            let max = n * 150;
            let steps = bot_playout::<Baccarat>(&mut s, &pids, max);
            assert!(steps >= max, "n {n} seed {seed}: the bots stalled after {steps} steps");
            assert!(s.coups >= 120, "n {n} seed {seed}: only {} coups", s.coups);
            assert!(s.shoes >= 2, "n {n} seed {seed}: {} shoes", s.shoes);
            for x in s.seats.values() {
                assert!(x.chips + x.bets.total() > 0 || x.broke());
            }
            let c = s.last.as_ref().unwrap();
            assert!(!c.seats.is_empty());
        }
    }
}

#[test]
fn bots_play_alongside_a_human_who_has_to_act() {
    let mut s = game(3);
    let bots = vec!["b".to_string(), "c".to_string()];
    bot_playout::<Baccarat>(&mut s, &bots, 50);
    assert_eq!(s.coups, 0, "the table waits for a");
    assert!(s.seats["b"].confirmed && s.seats["c"].confirmed);
    bet(&mut s, "a", "banker", 25);
    act(&mut s, "a", json!({"type": "confirm"}));
    assert_eq!(s.coups, 1);
}

// ---- views and JSON

#[test]
fn json_round_trip() {
    let players = json!([{"pid": "p1", "name": "Ann", "color": "blue"}, {"pid": "b2", "name": "Robo", "bot": true}]);
    let st = json_setup::<Baccarat>(&players.to_string(), 7).unwrap();
    let st = json_action::<Baccarat>(&st, "p1", r#"{"type":"bet","spot":"bpair","amount":25}"#).unwrap();
    let st = json_action::<Baccarat>(&st, "p1", r#"{"type":"confirm"}"#).unwrap();
    let st = json_action::<Baccarat>(&st, "b2", r#"{"type":"bet","spot":"banker","amount":50,"confirm":true}"#).unwrap();
    let parsed: State = serde_json::from_str(&st).unwrap();
    assert_eq!(parsed.coups, 1);
    assert_eq!(serde_json::to_string(&parsed).unwrap(), st);
    assert!(json_action::<Baccarat>(&st, "p1", r#"{"type":"bet","spot":"nowhere","amount":5}"#).is_err());
    let v: Value = serde_json::from_str(&json_public_view::<Baccarat>(&st).unwrap()).unwrap();
    assert_eq!(v["coups"], 1);
    let m: Value = serde_json::from_str(&json_private_view::<Baccarat>(&st, "p1").unwrap()).unwrap();
    assert_eq!(m["me"], "p1");
    assert!(m["my_last"]["staked"].as_u64() == Some(25));
}

#[test]
fn public_view_never_shows_the_shoe() {
    let mut s = game(2);
    bet(&mut s, "a", "player", 10);
    bet(&mut s, "b", "player", 10);
    act(&mut s, "a", json!({"type": "confirm"}));
    act(&mut s, "b", json!({"type": "confirm"}));
    let v = pv(&s);
    assert!(v.get("shoe").is_none() && v.get("rng").is_none());
    let txt = v.to_string();
    assert!(!txt.contains("\"shoe\""));
    assert!(!txt.contains("\"rng\""));
    assert_eq!(v["shoe_left"].as_u64().unwrap() as usize, s.shoe.len());
    let m = me(&s, "a");
    assert!(m.get("shoe").is_none() && m.get("rng").is_none());
    // Each phone only gets its own numbers in the "mine" fields.
    assert_eq!(m["me"], "a");
}

#[test]
fn spectators_get_the_table_only() {
    let s = game(2);
    let m = me(&s, "zz");
    assert_eq!(m["spectator"], true);
    assert!(m.get("my_chips").is_none());
    assert_eq!(m["seats"]["a"]["chips"], 1000);
    let a = me(&s, "a");
    assert!(a.get("spectator").is_none());
    assert_eq!(a["my_chips"], 1000);
    assert_eq!(a["can_bet"], true);
    assert_eq!(a["can_confirm"], false);
}

#[test]
fn private_view_buttons_follow_the_state() {
    let mut s = game(2);
    bet(&mut s, "a", "player", 10);
    let a = me(&s, "a");
    assert_eq!((a["can_confirm"].as_bool(), a["can_clear"].as_bool(), a["can_deal"].as_bool()), (Some(true), Some(true), Some(false)));
    act(&mut s, "a", json!({"type": "confirm"}));
    let a = me(&s, "a");
    assert_eq!((a["can_bet"].as_bool(), a["can_pass"].as_bool(), a["can_deal"].as_bool()), (Some(false), Some(false), Some(true)));
}
