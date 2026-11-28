use super::*;
use couchlink_core::{bot_playout, json_action, json_bot_step, json_private_view, json_public_view, json_setup, players};
use serde_json::{json, Value};

fn act(s: &mut State, pid: &str, a: Value) {
    Blackjack::action(s, pid, serde_json::from_value(a).unwrap());
}

fn pv(s: &State) -> Value {
    serde_json::to_value(Blackjack::public_view(s)).unwrap()
}

fn me(s: &State, pid: &str) -> Value {
    serde_json::to_value(Blackjack::private_view(s, pid)).unwrap()
}

fn dump(s: &State) -> String {
    serde_json::to_string(s).unwrap()
}

/// A card by blackjack value: 1 = ace, 2..=9, 10 = ten, 11 = jack, 12 = queen, 13 = king.
/// `suit` 0..4 just varies the card.
fn c(v: u8, suit: u8) -> u8 {
    suit * 13 + (v - 1)
}
fn k(v: u8) -> u8 {
    c(v, 0)
}

/// Puts `cards` on top of the shoe so they come out in this order.
fn stack(s: &mut State, cards: &[u8]) {
    for &x in cards.iter().rev() {
        s.shoe.push(x);
    }
}

/// n players, each betting `bet`, with the deal stacked: `hands[i]` are
/// player i's two cards, then the dealer's up and hole card, then `rest`.
fn deal(hands: &[[u8; 2]], up: u8, hole: u8, rest: &[u8], bet: u32) -> State {
    let mut s = Blackjack::setup(&players(hands.len()), 1);
    let mut cards = vec![];
    for h in hands {
        cards.push(h[0]);
    }
    cards.push(up);
    for h in hands {
        cards.push(h[1]);
    }
    cards.push(hole);
    cards.extend(rest);
    stack(&mut s, &cards);
    for p in s.order.clone() {
        act(&mut s, &p, json!({"type": "bet", "amount": bet}));
        act(&mut s, &p, json!({"type": "deal"}));
    }
    s
}

fn chips(s: &State, pid: &str) -> u32 {
    s.seats[pid].chips
}

fn outcome(s: &State, pid: &str, h: usize) -> Option<Outcome> {
    s.seats[pid].hands[h].outcome
}

/// Everything at the table plus what the house holds never changes.
fn conserved(s: &State) -> i64 {
    let mut sum = s.house;
    for x in s.seats.values() {
        sum += x.chips as i64;
        if x.in_round {
            sum += x.hands.iter().filter(|h| h.outcome.is_none()).map(|h| h.bet as i64).sum::<i64>();
            if s.phase == Phase::Insurance {
                sum += x.insurance as i64;
            }
        }
    }
    sum
}

// ---- cards and totals

#[test]
fn totals_soft_and_hard() {
    assert_eq!(total(&[k(1), k(6)]), (17, true));
    assert_eq!(total(&[k(1), k(6), k(10)]), (17, false));
    assert_eq!(total(&[k(1), k(1)]), (12, true));
    assert_eq!(total(&[k(1), k(1), k(9)]), (21, true));
    assert_eq!(total(&[k(1), k(1), k(1), k(1), k(7)]), (21, true));
    assert_eq!(total(&[k(10), k(6), k(8)]), (24, false));
    assert_eq!(total(&[k(13), k(12)]), (20, false));
    assert_eq!(total(&[]), (0, false));
    assert!(is_blackjack(&[k(1), k(13)]));
    assert!(!is_blackjack(&[k(1), k(5), k(5)]));
    assert_eq!(value(k(11)), 10);
    assert_eq!(value(c(1, 3)), 1);
}

#[test]
fn basic_strategy_samples() {
    use Move::*;
    let bs = |a: u8, b: u8, up: u8| basic_strategy(&[k(a), k(b)], up, true, true, true);
    assert_eq!(bs(1, 1, 10), Split);
    assert_eq!(bs(8, 8, 1), Split);
    assert_eq!(bs(10, 10, 6), Stand);
    assert_eq!(bs(5, 5, 6), Double);
    assert_eq!(bs(5, 6, 10), Double);
    assert_eq!(bs(5, 6, 1), Hit, "11 vs ace hits when the dealer stands on soft 17");
    assert_eq!(bs(10, 6, 10), Surrender);
    assert_eq!(bs(10, 6, 6), Stand);
    assert_eq!(bs(10, 2, 3), Hit);
    assert_eq!(bs(1, 7, 4), Double);
    assert_eq!(bs(1, 7, 9), Hit);
    assert_eq!(bs(1, 7, 8), Stand);
    assert_eq!(basic_strategy(&[k(1), k(7)], 4, false, false, false), Stand, "soft 18 stands when it can't double");
    assert_eq!(basic_strategy(&[k(5), k(6)], 4, false, false, false), Hit);
    assert_eq!(basic_strategy(&[k(10), k(6)], 10, true, false, false), Hit, "no surrender: hit 16");
    assert_eq!(basic_strategy(&[k(10), k(7)], 1, true, true, true), Stand);
}

// ---- betting and dealing

#[test]
fn setup_and_betting() {
    let mut s = Blackjack::setup(&players(2), 3);
    stack(&mut s, &[k(10), k(9), k(8), k(7), k(6), k(5)]);
    assert_eq!(s.order, vec!["a", "b"]);
    assert_eq!(s.phase, Phase::Bet);
    assert_eq!(s.shoe.len(), 318);
    assert!((60..=90).contains(&s.cut));
    assert!(s.seats.values().all(|x| x.chips == 1000));
    assert_eq!(me(&s, "a")["can_deal"], false, "no bet yet");
    act(&mut s, "a", json!({"type": "chip", "v": 50}));
    act(&mut s, "a", json!({"type": "chip", "v": 10}));
    act(&mut s, "a", json!({"type": "chip", "v": 7}));
    assert_eq!(s.seats["a"].bet, 60);
    for _ in 0..5 {
        act(&mut s, "a", json!({"type": "chip", "v": 250}));
    }
    assert_eq!(s.seats["a"].bet, 310, "max bet is 500");
    assert_eq!(me(&s, "a")["can_chip"], json!([10, 50, 100]));
    act(&mut s, "a", json!({"type": "clear"}));
    assert_eq!(s.seats["a"].bet, 0);
    act(&mut s, "a", json!({"type": "bet", "amount": 15}));
    act(&mut s, "a", json!({"type": "bet", "amount": 600}));
    assert_eq!(s.seats["a"].bet, 0);
    act(&mut s, "a", json!({"type": "bet", "amount": 100}));
    act(&mut s, "a", json!({"type": "deal"}));
    assert!(s.seats["a"].ready);
    assert_eq!(s.phase, Phase::Bet, "waits for b");
    assert_eq!(pv(&s)["waiting"], json!(["b"]));
    act(&mut s, "a", json!({"type": "chip", "v": 10}));
    assert_eq!(s.seats["a"].bet, 100, "locked in");
    act(&mut s, "b", json!({"type": "bet", "amount": 20}));
    act(&mut s, "b", json!({"type": "deal"}));
    assert_ne!(s.phase, Phase::Bet);
    assert_eq!(s.hand_no, 1);
    assert_eq!(s.dealer.len(), 2);
    assert_eq!(chips(&s, "a") + s.seats["a"].hands[0].bet, 1000);
    assert_eq!(s.seats["a"].hands[0].cards.len(), 2);
    assert_eq!(s.shoe.len(), 312);
}

#[test]
fn deal_goes_round_the_table() {
    let s = deal(&[[k(2), k(3)], [k(4), k(5)]], k(6), k(7), &[], 10);
    assert_eq!(s.seats["a"].hands[0].cards, vec![k(2), k(3)]);
    assert_eq!(s.seats["b"].hands[0].cards, vec![k(4), k(5)]);
    assert_eq!(s.dealer, vec![k(6), k(7)]);
    assert_eq!(s.phase, Phase::Play);
    assert_eq!(pv(&s)["turn"], json!({"pid": "a", "hand": 0}));
}

// ---- dealer play

#[test]
fn dealer_stands_on_soft_17() {
    let mut s = deal(&[[k(10), k(8)]], k(6), k(1), &[k(10)], 100);
    act(&mut s, "a", json!({"type": "stand"}));
    assert_eq!(s.dealer.len(), 2, "soft 17 stands");
    assert_eq!(s.phase, Phase::Bet);
    assert_eq!(outcome(&s, "a", 0), Some(Outcome::Win));
    assert_eq!(chips(&s, "a"), 1100);
    assert_eq!(s.seats["a"].round_net, Some(100));
}

#[test]
fn dealer_hits_16_and_busts() {
    let mut s = deal(&[[k(10), k(7)]], k(10), k(6), &[k(12)], 50);
    assert_eq!(s.phase, Phase::Play, "ten up, no blackjack: play on");
    act(&mut s, "a", json!({"type": "stand"}));
    assert_eq!(s.dealer, vec![k(10), k(6), k(12)]);
    let v = pv(&s);
    assert_eq!(v["dealer"]["bust"], true);
    assert_eq!(v["dealer"]["drew"], 1);
    assert_eq!(chips(&s, "a"), 1050);
}

#[test]
fn dealer_draws_to_hard_17() {
    let mut s = deal(&[[k(10), k(10)]], k(5), k(1), &[k(1), k(10), k(2)], 10);
    // A5 = soft 16 → A → soft 17? no: 5+A+A = soft 17 stands
    act(&mut s, "a", json!({"type": "stand"}));
    assert_eq!(total(&s.dealer), (17, true));
    assert_eq!(s.dealer.len(), 3);
    assert_eq!(chips(&s, "a"), 1010);
}

#[test]
fn dealer_skips_drawing_when_everyone_busted() {
    let mut s = deal(&[[k(10), k(6)]], k(5), k(6), &[k(10), k(10)], 10);
    act(&mut s, "a", json!({"type": "hit"}));
    assert_eq!(outcome(&s, "a", 0), Some(Outcome::Bust));
    assert_eq!(s.phase, Phase::Bet);
    assert_eq!(s.dealer.len(), 2, "nothing to play for");
    assert!(s.revealed);
    assert_eq!(chips(&s, "a"), 990);
    assert_eq!(s.seats["a"].buzz_kind, Some(Outcome::Bust));
}

// ---- payouts

#[test]
fn blackjack_pays_3_to_2() {
    let s = deal(&[[k(1), k(13)], [k(10), k(9)]], k(9), k(7), &[], 100);
    assert_eq!(outcome(&s, "a", 0), Some(Outcome::Blackjack));
    assert_eq!(chips(&s, "a"), 1150);
    assert_eq!(s.seats["a"].buzz, 1);
    assert_eq!(s.seats["a"].buzz_kind, Some(Outcome::Blackjack));
    assert_eq!(s.phase, Phase::Play, "b still plays");
    assert_eq!(pv(&s)["turn"]["pid"], "b");
}

#[test]
fn lone_blackjack_ends_the_round() {
    let s = deal(&[[k(1), k(13)]], k(9), k(7), &[], 100);
    assert_eq!(s.phase, Phase::Bet);
    assert_eq!(s.dealer.len(), 2);
    assert_eq!(chips(&s, "a"), 1150);
    assert_eq!(s.seats["a"].bet, 100, "the bet stays up for the next round");
}

#[test]
fn push_returns_the_bet() {
    let mut s = deal(&[[k(10), k(8)]], k(9), k(9), &[], 100);
    act(&mut s, "a", json!({"type": "stand"}));
    assert_eq!(outcome(&s, "a", 0), Some(Outcome::Push));
    assert_eq!(chips(&s, "a"), 1000);
    assert_eq!(s.seats["a"].round_net, Some(0));
}

#[test]
fn loss_takes_the_bet() {
    let mut s = deal(&[[k(10), k(7)]], k(9), k(10), &[], 100);
    act(&mut s, "a", json!({"type": "stand"}));
    assert_eq!(outcome(&s, "a", 0), Some(Outcome::Lose));
    assert_eq!(chips(&s, "a"), 900);
    assert_eq!(s.house, 100);
}

#[test]
fn double_takes_one_card_for_twice_the_bet() {
    let mut s = deal(&[[k(5), k(6)]], k(6), k(10), &[k(10), k(9)], 100);
    assert_eq!(me(&s, "a")["hint"], "double");
    act(&mut s, "a", json!({"type": "double"}));
    let h = &s.seats["a"].hands[0];
    assert_eq!((h.bet, h.doubled, h.cards.len()), (200, true, 3));
    assert_eq!(s.dealer.len(), 3, "dealer 16 drew a 9 and busted");
    assert_eq!(chips(&s, "a"), 1200);
}

#[test]
fn double_needs_the_chips_and_two_cards() {
    let mut s = deal(&[[k(2), k(3)]], k(6), k(10), &[k(2), k(10)], 100);
    s.seats.get_mut("a").unwrap().chips = 50;
    let before = dump(&s);
    act(&mut s, "a", json!({"type": "double"}));
    act(&mut s, "a", json!({"type": "split"}));
    assert_eq!(dump(&s), before);
    s.seats.get_mut("a").unwrap().chips = 900;
    act(&mut s, "a", json!({"type": "hit"}));
    let before = dump(&s);
    act(&mut s, "a", json!({"type": "double"}));
    act(&mut s, "a", json!({"type": "surrender"}));
    assert_eq!(dump(&s), before, "only on the first two cards");
}

#[test]
fn split_plays_two_hands() {
    // 8,8 vs 6: split → 8+3 and 8+10. Double the 11 (draw a 10), stand on 18.
    // Dealer 6+10 draws a 7: bust.
    let mut s = deal(&[[k(8), c(8, 1)]], k(6), k(10), &[k(3), k(10), k(10), k(7)], 100);
    assert_eq!(me(&s, "a")["hint"], "split");
    act(&mut s, "a", json!({"type": "split"}));
    let x = &s.seats["a"];
    assert_eq!(x.hands.len(), 2);
    assert_eq!(x.hands[0].cards, vec![k(8), k(3)]);
    assert_eq!(x.hands[1].cards, vec![c(8, 1), k(10)]);
    assert_eq!(x.chips, 800);
    assert_eq!(pv(&s)["turn"], json!({"pid": "a", "hand": 0}));
    act(&mut s, "a", json!({"type": "double"}));
    assert_eq!(pv(&s)["turn"], json!({"pid": "a", "hand": 1}));
    act(&mut s, "a", json!({"type": "surrender"}));
    assert_eq!(s.seats["a"].hands[1].outcome, None, "no surrender after a split");
    act(&mut s, "a", json!({"type": "stand"}));
    assert_eq!(s.phase, Phase::Bet);
    let x = &s.seats["a"];
    assert_eq!((x.hands[0].net, x.hands[1].net), (200, 100));
    assert_eq!(x.chips, 1300);
    assert_eq!(x.round_net, Some(300));
}

#[test]
fn resplit_up_to_four_hands() {
    let mut s = deal(&[[k(8), k(8)]], k(6), k(10), &[k(8), k(8), k(8), k(2), k(8), k(3)], 10);
    act(&mut s, "a", json!({"type": "split"})); // [8,8] [8,8]
    act(&mut s, "a", json!({"type": "split"})); // [8,8] [8,2] [8,8]
    assert_eq!(s.seats["a"].hands.len(), 3);
    act(&mut s, "a", json!({"type": "split"})); // [8,8] [8,3] [8,2] [8,8]
    assert_eq!(s.seats["a"].hands.len(), 4);
    assert_eq!(me(&s, "a")["can_split"], false);
    let before = dump(&s);
    act(&mut s, "a", json!({"type": "split"}));
    assert_eq!(dump(&s), before, "no fifth hand");
    assert_eq!(s.seats["a"].chips, 960);
}

#[test]
fn split_aces_get_one_card_and_21_is_not_blackjack() {
    let mut s = deal(&[[k(1), c(1, 2)], [k(10), k(8)]], k(9), k(7), &[k(13), k(5), k(2)], 100);
    act(&mut s, "a", json!({"type": "split"}));
    let x = &s.seats["a"];
    assert!(x.hands.iter().all(|h| h.done && h.aces && h.cards.len() == 2));
    assert_eq!(pv(&s)["turn"]["pid"], "b", "split aces are done at once");
    assert_eq!(pv(&s)["seats"]["a"]["hands"][0]["blackjack"], false);
    act(&mut s, "b", json!({"type": "stand"}));
    // Dealer 9+7 draws a 2: 18. a: A+K = 21 wins even money.
    let a0 = &s.seats["a"].hands[0];
    assert_eq!(a0.outcome, Some(Outcome::Win));
    assert_eq!(a0.net, 100, "21 after a split pays even money");
}

#[test]
fn split_aces_cannot_be_resplit() {
    let mut s = deal(&[[k(1), k(1)]], k(9), k(7), &[k(1), k(5), k(10)], 10);
    act(&mut s, "a", json!({"type": "split"}));
    assert_eq!(s.seats["a"].hands.len(), 2);
    assert_eq!(s.phase, Phase::Bet, "both aces done, dealer played");
}

#[test]
fn ten_values_split() {
    let mut s = deal(&[[k(10), k(13)]], k(6), k(10), &[k(10), k(10), k(10)], 10);
    assert_eq!(me(&s, "a")["can_split"], true);
    assert_eq!(me(&s, "a")["hint"], "stand");
    act(&mut s, "a", json!({"type": "split"}));
    assert_eq!(s.seats["a"].hands.len(), 2);
}

#[test]
fn surrender_returns_half() {
    let mut s = deal(&[[k(10), k(6)]], k(10), k(7), &[], 100);
    assert_eq!(me(&s, "a")["hint"], "surrender");
    act(&mut s, "a", json!({"type": "surrender"}));
    assert_eq!(outcome(&s, "a", 0), Some(Outcome::Surrender));
    assert_eq!(chips(&s, "a"), 950);
    assert_eq!(s.dealer.len(), 2);
    assert_eq!(s.house, 50);
}

// ---- peeking and insurance

#[test]
fn dealer_peeks_with_a_ten_up() {
    let s = deal(&[[k(10), k(9)], [k(1), k(12)]], k(10), k(1), &[], 100);
    assert_eq!(s.phase, Phase::Bet, "dealer blackjack ends the round at once");
    assert!(s.dealer_bj && s.revealed);
    assert_eq!(outcome(&s, "a", 0), Some(Outcome::Lose));
    assert_eq!(outcome(&s, "b", 0), Some(Outcome::Push), "blackjack against blackjack pushes");
    assert_eq!((chips(&s, "a"), chips(&s, "b")), (900, 1000));
    assert_eq!(pv(&s)["dealer"]["blackjack"], true);
}

#[test]
fn insurance_pays_2_to_1_on_dealer_blackjack() {
    let mut s = deal(&[[k(10), k(9)], [k(10), k(8)], [k(1), k(12)]], k(1), k(13), &[], 100);
    assert_eq!(s.phase, Phase::Insurance);
    assert!(!s.revealed);
    assert_eq!(me(&s, "a")["can_insure"], true);
    assert_eq!(me(&s, "a")["insure_cost"], 50);
    act(&mut s, "a", json!({"type": "insure", "yes": true}));
    assert_eq!(chips(&s, "a"), 850);
    act(&mut s, "a", json!({"type": "insure", "yes": false}));
    assert_eq!(s.seats["a"].insured, Some(true), "decided once");
    act(&mut s, "b", json!({"type": "insure", "yes": false}));
    assert_eq!(s.phase, Phase::Insurance);
    assert_eq!(pv(&s)["waiting"], json!(["c"]));
    act(&mut s, "c", json!({"type": "insure", "yes": false}));
    assert_eq!(s.phase, Phase::Bet);
    assert_eq!(chips(&s, "a"), 1000, "lost 100, insurance won 100");
    assert_eq!(s.seats["a"].ins_net, Some(100));
    assert_eq!(s.seats["a"].round_net, Some(0));
    assert_eq!(chips(&s, "b"), 900);
    assert_eq!(chips(&s, "c"), 1000);
    assert_eq!(conserved(&s), 3000);
}

#[test]
fn insurance_lost_when_the_dealer_has_no_blackjack() {
    let mut s = deal(&[[k(10), k(9)], [k(10), k(8)]], k(1), k(7), &[], 100);
    act(&mut s, "a", json!({"type": "insure", "yes": true}));
    act(&mut s, "b", json!({"type": "hit"}));
    assert_eq!(s.seats["b"].hands[0].cards.len(), 2, "no play during insurance");
    act(&mut s, "b", json!({"type": "insure", "yes": false}));
    assert_eq!(s.phase, Phase::Play);
    assert!(!s.revealed);
    assert_eq!(chips(&s, "a"), 850);
    assert_eq!(s.seats["a"].ins_net, Some(-50));
    assert_eq!(s.house, 50);
    act(&mut s, "a", json!({"type": "stand"}));
    act(&mut s, "b", json!({"type": "stand"}));
    // dealer soft 18 stands: a 19 wins, b 18 pushes
    assert_eq!(chips(&s, "a"), 1050);
    assert_eq!(s.seats["a"].round_net, Some(50));
    assert_eq!(chips(&s, "b"), 1000);
}

#[test]
fn players_who_cant_afford_insurance_skip_it() {
    let mut s = Blackjack::setup(&players(1), 2);
    stack(&mut s, &[k(10), k(1), k(9), k(7)]);
    s.seats.get_mut("a").unwrap().chips = 100;
    act(&mut s, "a", json!({"type": "bet", "amount": 100}));
    act(&mut s, "a", json!({"type": "deal"}));
    assert_eq!(s.phase, Phase::Play, "nothing left for insurance");
    assert_eq!(s.seats["a"].insured, Some(false));
}

// ---- turns and illegal actions

#[test]
fn players_act_in_seat_order() {
    let mut s = deal(&[[k(10), k(2)], [k(10), k(3)], [k(10), k(4)]], k(10), k(7), &[k(5), k(5), k(5), k(5)], 10);
    assert_eq!(pv(&s)["turn"]["pid"], "a");
    let before = dump(&s);
    act(&mut s, "b", json!({"type": "hit"}));
    act(&mut s, "c", json!({"type": "stand"}));
    act(&mut s, "zz", json!({"type": "stand"}));
    assert_eq!(dump(&s), before, "out of turn");
    act(&mut s, "a", json!({"type": "hit"}));
    assert_eq!(pv(&s)["turn"]["pid"], "a");
    assert_eq!(pv(&s)["last"]["kind"], "hit");
    act(&mut s, "a", json!({"type": "stand"}));
    assert_eq!(pv(&s)["turn"]["pid"], "b");
    assert_eq!(pv(&s)["waiting"], json!(["b"]));
    act(&mut s, "b", json!({"type": "hit"}));
    act(&mut s, "b", json!({"type": "hit"}));
    assert_eq!(total(&s.seats["b"].hands[0].cards).0, 23);
    assert_eq!(pv(&s)["turn"]["pid"], "c", "b busted");
    act(&mut s, "c", json!({"type": "hit"}));
    assert_eq!(total(&s.seats["c"].hands[0].cards).0, 19);
    act(&mut s, "c", json!({"type": "stand"}));
    assert_eq!(s.phase, Phase::Bet);
}

#[test]
fn twenty_one_stands_by_itself() {
    let mut s = deal(&[[k(10), k(5)], [k(10), k(9)]], k(9), k(8), &[k(6)], 10);
    act(&mut s, "a", json!({"type": "hit"}));
    assert!(s.seats["a"].hands[0].done);
    assert_eq!(pv(&s)["turn"]["pid"], "b");
    assert_eq!(pv(&s)["last"]["kind"], "twentyone");
}

#[test]
fn illegal_actions_change_nothing() {
    let mut s = Blackjack::setup(&players(2), 5);
    let before = dump(&s);
    for a in [json!({"type": "hit"}), json!({"type": "stand"}), json!({"type": "double"}), json!({"type": "split"}),
        json!({"type": "surrender"}), json!({"type": "insure", "yes": true}), json!({"type": "newgame"}),
        json!({"type": "deal"}), json!({"type": "clear"}), json!({"type": "chip", "v": 5}), json!({"type": "bet", "amount": 5000})] {
        act(&mut s, "a", a);
    }
    act(&mut s, "zz", json!({"type": "chip", "v": 10}));
    assert_eq!(dump(&s), before);

    let mut s = deal(&[[k(10), k(2)], [k(10), k(3)]], k(10), k(7), &[], 10);
    let before = dump(&s);
    for a in [json!({"type": "chip", "v": 10}), json!({"type": "deal"}), json!({"type": "insure", "yes": true}),
        json!({"type": "split"}), json!({"type": "newgame"}), json!({"type": "clear"})] {
        act(&mut s, "a", a);
    }
    assert_eq!(dump(&s), before);
}

// ---- the shoe

#[test]
fn shoe_reshuffles_at_the_cut_card() {
    let mut s = Blackjack::setup(&players(2), 11);
    let cut = s.cut;
    s.shoe.truncate(cut + 1);
    for p in ["a", "b"] {
        act(&mut s, p, json!({"type": "bet", "amount": 10}));
        act(&mut s, p, json!({"type": "deal"}));
    }
    assert_eq!(s.shoe.len(), cut + 1 - 6, "still above the cut card: same shoe");
    assert_eq!(pv(&s)["last"]["kind"], "deal");
    // finish the round
    while s.phase != Phase::Bet {
        let p = pv(&s)["waiting"][0].as_str().unwrap().to_string();
        act(&mut s, &p, json!({"type": "insure", "yes": false}));
        act(&mut s, &p, json!({"type": "stand"}));
    }
    let left = s.shoe.len();
    assert!(left <= s.cut);
    for p in ["a", "b"] {
        act(&mut s, p, json!({"type": "deal"}));
    }
    assert!(s.shoe.len() > left, "fresh shoe");
    assert_eq!(s.shoe.len(), 312 - 6);
    assert!((60..=90).contains(&s.cut));
    assert_eq!(pv(&s)["new_shoe"], true);
    assert_eq!(s.shoe_from, 2);
    let mut all = s.shoe.clone();
    all.extend(&s.dealer);
    for x in s.seats.values() {
        for h in &x.hands {
            all.extend(&h.cards);
        }
    }
    let mut count = [0; 52];
    for c in all {
        count[c as usize] += 1;
    }
    assert!(count.iter().all(|&n| n == 6), "six of every card");
}

#[test]
fn an_empty_shoe_mid_round_still_deals() {
    let mut s = deal(&[[k(2), k(2)]], k(6), k(10), &[], 10);
    s.shoe.clear();
    act(&mut s, "a", json!({"type": "hit"}));
    assert_eq!(s.seats["a"].hands[0].cards.len(), 3);
    assert_eq!(s.shoe.len(), 312 - 5);
}

// ---- broke and new game

#[test]
fn broke_players_buy_back_in_and_dont_hold_up_the_table() {
    let mut s = deal(&[[k(10), k(9)], [k(10), k(7)]], k(10), k(10), &[], 10);
    s.seats.get_mut("b").unwrap().chips = 0;
    act(&mut s, "a", json!({"type": "stand"}));
    act(&mut s, "b", json!({"type": "stand"}));
    assert_eq!(chips(&s, "b"), 0);
    assert_eq!(me(&s, "b")["can_newgame"], true);
    assert_eq!(me(&s, "b")["can_chip"], json!([]));
    assert_eq!(pv(&s)["waiting"], json!(["a"]), "b is broke and not waited for");
    assert_eq!(s.seats["a"].bet, 10);
    act(&mut s, "a", json!({"type": "newgame"}));
    assert_eq!(chips(&s, "a"), 990, "only when broke");
    act(&mut s, "a", json!({"type": "deal"}));
    assert_ne!(s.phase, Phase::Bet, "dealt without b");
    assert!(!s.seats["b"].in_round);
    assert!(me(&s, "b")["seats"]["b"]["hands"].as_array().unwrap().is_empty());

    let mut s = Blackjack::setup(&players(1), 4);
    s.seats.get_mut("a").unwrap().chips = 5;
    s.house = 995;
    act(&mut s, "a", json!({"type": "newgame"}));
    assert_eq!((chips(&s, "a"), s.seats["a"].buyins), (1000, 1));
    assert_eq!(conserved(&s), 1000);
}

#[test]
fn rebet_is_capped_by_chips() {
    let mut s = deal(&[[k(10), k(7)]], k(10), k(9), &[], 500);
    s.seats.get_mut("a").unwrap().chips = 230;
    act(&mut s, "a", json!({"type": "stand"}));
    assert_eq!(chips(&s, "a"), 230);
    assert_eq!(s.seats["a"].bet, 230);
    assert_eq!(me(&s, "a")["can_deal"], true);
}

// ---- views

#[test]
fn public_view_never_shows_the_hole_card_or_the_shoe() {
    let mut s = deal(&[[k(10), k(2)], [k(10), k(3)]], k(1), c(7, 2), &[k(5)], 10);
    let check = |s: &State| {
        for v in [pv(s), me(s, "a"), me(s, "b"), me(s, "zz")] {
            let text = v.to_string();
            for key in ["\"shoe\"", "\"rng\"", "\"dealer_bj\"", "\"revealed\""] {
                assert!(!text.contains(key), "view leaks {key}");
            }
            assert_eq!(v["dealer"]["cards"], json!([k(1)]));
            assert_eq!(v["dealer"]["hole"], true);
            assert_eq!(v["dealer"]["total"], 11);
        }
    };
    assert_eq!(s.phase, Phase::Insurance);
    check(&s);
    act(&mut s, "a", json!({"type": "insure", "yes": false}));
    act(&mut s, "b", json!({"type": "insure", "yes": false}));
    assert_eq!(s.phase, Phase::Play);
    check(&s);
    act(&mut s, "a", json!({"type": "hit"}));
    act(&mut s, "a", json!({"type": "stand"}));
    check(&s);
    act(&mut s, "b", json!({"type": "stand"}));
    let v = pv(&s);
    assert_eq!(v["dealer"]["hole"], false);
    assert_eq!(v["dealer"]["cards"][1], c(7, 2));
    assert!(!v.to_string().contains("\"shoe\""));
}

#[test]
fn phone_view_has_its_buttons() {
    let s = deal(&[[k(9), k(9)], [k(10), k(3)]], k(6), k(10), &[], 100);
    let a = me(&s, "a");
    assert_eq!(a["me"], "a");
    assert_eq!(a["my_turn"], 0);
    assert_eq!(a["my_chips"], 900);
    for b in ["can_hit", "can_stand", "can_double", "can_split", "can_surrender"] {
        assert_eq!(a[b], true, "{b}");
    }
    assert_eq!(a["hint"], "split");
    assert!(a.get("spectator").is_none());
    let b = me(&s, "b");
    assert_eq!(b["my_turn"], Value::Null);
    assert_eq!(b["can_hit"], false);
    assert_eq!(b["hint"], Value::Null);
    let z = me(&s, "zz");
    assert_eq!(z["spectator"], true);
    assert!(z.get("my_chips").is_none());
    assert_eq!(z["seats"]["a"]["hands"][0]["total"], 18);
}

// ---- bots

#[test]
fn bot_waits_for_its_turn() {
    let mut s = deal(&[[k(10), k(2)], [k(10), k(3)]], k(10), k(7), &[], 10);
    let json = dump(&s);
    assert!(json_bot_step::<Blackjack>(&json, "b").unwrap().is_none());
    assert!(json_bot_step::<Blackjack>(&json, "zz").unwrap().is_none());
    assert!(matches!(Blackjack::bot(&mut s, "a"), Some(Action::Hit)));
}

#[test]
fn bot_bets_insures_and_rebuys() {
    let mut s = Blackjack::setup(&players(1), 8);
    let a = Blackjack::bot(&mut s, "a").unwrap();
    assert!(matches!(a, Action::Bet { .. }));
    Blackjack::action(&mut s, "a", a);
    assert!(matches!(Blackjack::bot(&mut s, "a"), Some(Action::Deal)));

    let mut s = deal(&[[k(10), k(9)]], k(1), k(7), &[], 10);
    assert!(matches!(Blackjack::bot(&mut s, "a"), Some(Action::Insure { yes: false })));

    let mut s = Blackjack::setup(&players(1), 8);
    s.seats.get_mut("a").unwrap().chips = 0;
    assert!(matches!(Blackjack::bot(&mut s, "a"), Some(Action::Newgame)));
}

#[test]
fn bots_play_whole_sessions_and_chips_are_conserved() {
    for n in 1..=7 {
        for seed in 0..3 {
            let mut s = Blackjack::setup(&players(n), seed * 31 + n as u64);
            let pids = s.order.clone();
            let (mut splits, mut doubles, mut bjs, mut busts, mut shuffles, mut surr) = (0, 0, 0, 0, 0, 0);
            let mut counted = 0;
            let mut steps = 0;
            while s.hand_no < 60 || s.phase != Phase::Bet {
                let k = bot_playout::<Blackjack>(&mut s, &pids, 1);
                assert!(k >= 1, "{n} seats, seed {seed}: the bots never stall");
                steps += 1;
                assert!(steps < 20_000);
                assert_eq!(conserved(&s), 1000 * n as i64, "{n} seats, seed {seed}");
                if s.phase == Phase::Bet && s.hand_no > counted {
                    counted = s.hand_no;
                    // every dealt hand has its result
                    for x in s.seats.values().filter(|x| x.in_round) {
                        assert!(x.hands.iter().all(|h| h.outcome.is_some() && h.done));
                        assert!(x.hands.len() <= MAX_HANDS);
                        splits += (x.hands.len() > 1) as u32;
                        for h in &x.hands {
                            doubles += h.doubled as u32;
                            busts += (h.outcome == Some(Outcome::Bust)) as u32;
                            bjs += (h.outcome == Some(Outcome::Blackjack)) as u32;
                            surr += (h.outcome == Some(Outcome::Surrender)) as u32;
                        }
                    }
                }
            }
            shuffles += (s.shoe_from > 1) as u32;
            assert!(doubles > 0 && busts > 0 && bjs > 0, "{n} seats: {doubles} doubles {busts} busts {bjs} blackjacks");
            if n >= 3 {
                assert!(splits > 0 && surr > 0, "{n} seats: {splits} splits, {surr} surrenders");
                assert!(shuffles > 0, "{n} seats went through a shoe");
            }
            let back: State = serde_json::from_str(&dump(&s)).unwrap();
            assert_eq!(dump(&back), dump(&s));
        }
    }
}

#[test]
fn json_bridge_round_trip() {
    let st = json_setup::<Blackjack>(r#"[{"pid":"a","name":"A","color":"blue"},{"pid":"b"}]"#, 9).unwrap();
    let st = json_action::<Blackjack>(&st, "a", r#"{"type":"chip","v":50}"#).unwrap();
    assert!(json_action::<Blackjack>(&st, "a", r#"{"type":"nonsense"}"#).is_err());
    let st = json_action::<Blackjack>(&st, "a", r#"{"type":"deal"}"#).unwrap();
    let pv: Value = serde_json::from_str(&json_public_view::<Blackjack>(&st).unwrap()).unwrap();
    assert_eq!(pv["seats"]["a"]["bet"], 50);
    assert_eq!(pv["seats"]["a"]["ready"], true);
    assert_eq!(pv["phase"], "bet");
    let me: Value = serde_json::from_str(&json_private_view::<Blackjack>(&st, "b").unwrap()).unwrap();
    assert_eq!(me["my_chips"], 1000);
    assert_eq!(me["can_chip"], json!([10, 50, 100, 250]));
    let s: State = serde_json::from_str(&st).unwrap();
    assert_eq!(serde_json::to_string(&s).unwrap(), st);
}
