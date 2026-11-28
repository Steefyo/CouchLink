use super::*;
use couchlink_core::{bot_playout, json_action, json_bot_step, json_private_view, json_public_view, json_setup, players};
use serde_json::{json, Value};

fn c(s: &str) -> u8 {
    parse_card(s)
}

fn cs(s: &str) -> Vec<u8> {
    s.split_whitespace().map(c).collect()
}

fn ev(s: &str) -> u32 {
    eval(&cs(s))
}

fn act(s: &mut State, pid: &str, a: Value) {
    TexasHoldem::action(s, pid, serde_json::from_value(a).unwrap());
}

fn turn(s: &State) -> String {
    s.order[s.to_act.expect("someone to act")].clone()
}

/// The seat to act does `a`; asserts it was their move and it was legal.
fn go(s: &mut State, a: Value) {
    let who = turn(s);
    let before = serde_json::to_string(s).unwrap();
    act(s, &who, a.clone());
    assert_ne!(serde_json::to_string(s).unwrap(), before, "{who} {a} should be legal");
}

fn snapshot(s: &State) -> String {
    serde_json::to_string(s).unwrap()
}

/// A game whose button sits at `button` before the first hand.
fn game_at(n: usize, button: usize) -> State {
    let mut s = TexasHoldem::setup(&players(n), 1);
    s.button = button;
    s.hand_no = 0;
    for x in &mut s.seats {
        *x = Seat::fresh();
    }
    s.seq = 0;
    s.last = None;
    s.start_hand();
    s
}

/// Rigs the current hand: hole cards per seat and the board to come.
fn rig(s: &mut State, holes: &[&str], board: &str) {
    let mut used = vec![];
    for (i, h) in holes.iter().enumerate() {
        if s.seats[i].in_hand {
            s.seats[i].hole = cs(h);
            used.extend(cs(h));
        }
    }
    let b = cs(board);
    used.extend(&b);
    let spare: Vec<u8> = (0..52).filter(|x| !used.contains(x)).collect();
    // Popped from the end: burn, flop×3, burn, turn, burn, river.
    let order = [spare[0], b[0], b[1], b[2], spare[1], b[3], spare[2], b[4]];
    let mut deck: Vec<u8> = spare[3..].to_vec();
    deck.extend(order.iter().rev());
    s.deck = deck;
}

fn stacks(s: &State) -> Vec<u64> {
    s.seats.iter().map(|x| x.stack).collect()
}

fn total(s: &State) -> u64 {
    s.seats.iter().map(|x| x.stack + x.committed * (s.phase == Phase::Betting) as u64).sum()
}

fn pv(s: &State) -> Value {
    serde_json::to_value(TexasHoldem::public_view(s)).unwrap()
}

fn me(s: &State, pid: &str) -> Value {
    serde_json::to_value(TexasHoldem::private_view(s, pid)).unwrap()
}

// ------------------------------------------------------------ evaluator

#[test]
fn ranks_every_category() {
    let hands = [
        ("As Kd 9c 7h 3s 2d 4c", 0, "Ace high"),
        ("As Ad 9c 7h 3s 2d Jc", 1, "Pair of Aces"),
        ("As Ad 9c 9h 3s 2d Jc", 2, "Two pair, Aces and Nines"),
        ("7s 7d 7c Kh 3s 2d Jc", 3, "Three Sevens"),
        ("5s 6d 7c 8h 9s 2d Jc", 4, "Straight, Nine high"),
        ("As 2s 9s 7s 3s Kd Jc", 5, "Flush, Ace high"),
        ("Ks Kd Kc 4h 4s 2d Jc", 6, "Full house, Kings over Fours"),
        ("Qs Qd Qc Qh 3s 2d Jc", 7, "Four Queens"),
        ("5h 6h 7h 8h 9h 2d Jc", 8, "Straight flush, Nine high"),
        ("Th Jh Qh Kh Ah 2d Jc", 8, "Royal flush"),
    ];
    let mut prev = 0;
    for (h, cat, name) in hands {
        let s = ev(h);
        assert_eq!(category(s), cat, "{h}");
        assert_eq!(describe(s), name, "{h}");
        assert!(s > prev, "{h} beats the hand before");
        prev = s;
    }
}

#[test]
fn wheel_is_the_lowest_straight() {
    let wheel = ev("As 2d 3c 4h 5s Kd Kc");
    assert_eq!(category(wheel), 4);
    assert_eq!(describe(wheel), "Straight, Five high");
    assert!(ev("2d 3c 4h 5s 6d Kc Kh") > wheel);
    assert!(wheel > ev("As Ad Ac Kh Qs 9d 2c"), "a wheel beats trips");
    let sf = ev("Ah 2h 3h 4h 5h Kd Kc");
    assert_eq!(describe(sf), "Straight flush, Five high");
    assert!(ev("2h 3h 4h 5h 6h") > sf);
    assert_eq!(category(ev("Qs Ks As 2d 3c 9h 8h")), 0, "no wrap-around straight");
}

#[test]
fn kickers_decide_and_ties_split() {
    assert!(ev("As Ad Kc 9h 7s") > ev("Ah Ac Qc Jh 9s"), "pair: first kicker");
    assert!(ev("As Ad Kc 9h 7s") > ev("Ah Ac Kd 9c 6s"), "pair: third kicker");
    assert!(ev("Ks Kd 4c 4h As") > ev("Kh Kc 4s 4d Qs"), "two pair kicker");
    assert!(ev("Ks Kd 5c 5h 2s") > ev("Kh Kc 4s 4d As"), "second pair beats kicker");
    assert!(ev("9s 9d 9c Ah 2s") > ev("9h 9c 9d Kh Qs"));
    assert!(ev("Qs Qd Qc Qh 3s") > ev("Qs Qd Qc Qh 2s"), "quads kicker");
    assert!(ev("As Js 9s 7s 4s") > ev("Ah Jh 9h 7h 3h"), "flush down to the last card");
    assert!(ev("Ks Kd Kc 2h 2s") > ev("Qs Qd Qc Ah As"), "full house by the trips");
    assert!(ev("8s 8d 8c Ah As 2c 2d") == ev("8h 8d 8c Ah Ac 3c 3d"), "best five only");
    // Two pair on board with three pairs: the best two plus the best kicker.
    assert_eq!(ev("As Ad Ks Kd Qs Qd 2c"), ev("Ah Ac Kh Kc Qh 3d 4c"));
    assert_eq!(ev("Th 9c 8d 7s 6h"), ev("Td 9s 8c 7h 6s"), "same straight ties");
    assert_eq!(ev("As Kd 9c 7h 3s 2d 4c"), ev("Ah Kc 9d 7s 3c 2h 4d"));
    assert!(ev("Kh Kc Kd Ks 2s 2d 2c") > ev("Ah Ac Ad 2h 2s 2d 2c"), "quads over full house");
}

#[test]
fn best_five_picks_the_cards() {
    let (s, five) = best_five(&cs("2h 3h 9h Jh Kh As Ad"));
    assert_eq!(category(s), 5);
    assert_eq!(five, cs("2h 3h 9h Jh Kh"));
    let (s, five) = best_five(&cs("As Ad Ac Kh Qs 9d 2c"));
    assert_eq!(describe(s), "Three Aces");
    assert_eq!(five, cs("As Ad Ac Kh Qs"));
    assert_eq!(best_five(&cs("As Kd 9c 7h 3s 2d")).1.len(), 5);
}

#[test]
fn blind_levels_climb() {
    assert_eq!(blinds(0), (10, 20));
    assert_eq!(blinds(1), (15, 30));
    assert_eq!(blinds(11), (1000, 2000));
    assert_eq!(blinds(12), (2000, 4000));
    assert_eq!(card_name(c("Td")), "Td");
}

// ------------------------------------------------------- blinds and button

#[test]
fn setup_posts_blinds_and_deals_two_each() {
    let s = game_at(4, 0);
    assert_eq!(s.phase, Phase::Betting);
    assert_eq!(s.hand_no, 1);
    assert_eq!((s.sb_seat, s.bb_seat), (Some(1), Some(2)));
    assert_eq!(stacks(&s), vec![1000, 990, 980, 1000]);
    assert_eq!(s.to_act, Some(3), "under the gun acts first");
    assert!(s.seats.iter().all(|x| x.hole.len() == 2));
    assert_eq!(s.deck.len(), 52 - 8);
    assert_eq!(s.current_bet, 20);
    let v = pv(&s);
    assert_eq!(v["button"], "a");
    assert_eq!(v["sb_pid"], "b");
    assert_eq!(v["bb_pid"], "c");
    assert_eq!(v["pot_total"], 30);
    assert_eq!(v["to_act"], "d");
}

#[test]
fn three_handed_the_button_opens() {
    let s = game_at(3, 1);
    assert_eq!((s.sb_seat, s.bb_seat, s.to_act), (Some(2), Some(0), Some(1)));
}

#[test]
fn heads_up_button_is_small_blind_and_acts_first_preflop_only() {
    let mut s = game_at(2, 0);
    assert_eq!((s.sb_seat, s.bb_seat), (Some(0), Some(1)));
    assert_eq!(stacks(&s), vec![990, 980]);
    assert_eq!(turn(&s), "a", "button acts first preflop");
    go(&mut s, json!({"type": "call"}));
    assert_eq!(turn(&s), "b", "big blind has the option");
    go(&mut s, json!({"type": "check"}));
    assert_eq!(s.street, 1);
    assert_eq!(s.board.len(), 3);
    assert_eq!(turn(&s), "b", "big blind acts first after the flop");
    go(&mut s, json!({"type": "check"}));
    go(&mut s, json!({"type": "check"}));
    assert_eq!(s.street, 2);
    assert_eq!(turn(&s), "b");
}

#[test]
fn button_moves_and_skips_busted_seats() {
    let mut s = game_at(4, 0);
    // Everyone folds to the big blind.
    for _ in 0..3 {
        if s.phase == Phase::Betting && turn(&s) != "c" {
            go(&mut s, json!({"type": "fold"}));
        }
    }
    assert_eq!(s.phase, Phase::Done);
    assert_eq!(stacks(&s), vec![1000, 990, 1010, 1000]);
    assert_eq!(s.result.as_ref().unwrap().showdown, false);
    // b busts somehow; the button passes over them.
    s.seats[1].stack = 0;
    s.seats[2].stack += 990;
    for p in ["a", "c", "d"] {
        act(&mut s, p, json!({"type": "ready"}));
    }
    assert_eq!(s.hand_no, 2);
    assert_eq!(s.button, 2, "button skips the empty seat b");
    assert!(!s.seats[1].in_hand && s.seats[1].hole.is_empty());
    assert_eq!((s.sb_seat, s.bb_seat), (Some(3), Some(0)));
}

#[test]
fn next_hand_waits_for_everyone_with_chips() {
    let mut s = game_at(3, 0);
    go(&mut s, json!({"type": "fold"}));
    go(&mut s, json!({"type": "fold"}));
    assert_eq!(s.phase, Phase::Done);
    assert_eq!(pv(&s)["waiting"], json!(["a", "b", "c"]));
    act(&mut s, "a", json!({"type": "ready"}));
    act(&mut s, "a", json!({"type": "ready"}));
    assert_eq!(pv(&s)["waiting"], json!(["b", "c"]));
    assert_eq!(me(&s, "a")["can_ready"], false);
    assert_eq!(me(&s, "b")["can_ready"], true);
    act(&mut s, "b", json!({"type": "ready"}));
    assert_eq!(s.phase, Phase::Done);
    act(&mut s, "c", json!({"type": "ready"}));
    assert_eq!(s.phase, Phase::Betting);
    assert_eq!(s.hand_no, 2);
    assert_eq!(s.button, 1);
}

#[test]
fn blinds_go_up_every_ten_hands() {
    let mut s = game_at(2, 0);
    for _ in 0..HANDS_PER_LEVEL {
        assert_eq!(s.bb, 20);
        go(&mut s, json!({"type": "fold"}));
        act(&mut s, "a", json!({"type": "ready"}));
        act(&mut s, "b", json!({"type": "ready"}));
    }
    assert_eq!(s.hand_no, HANDS_PER_LEVEL + 1);
    assert_eq!((s.sb, s.bb), (15, 30));
    assert_eq!(pv(&s)["level"], 2);
    assert_eq!(pv(&s)["next_level_in"], HANDS_PER_LEVEL);
}

// --------------------------------------------------------------- betting

#[test]
fn out_of_turn_and_illegal_actions_change_nothing() {
    let mut s = game_at(4, 0);
    let before = snapshot(&s);
    act(&mut s, "a", json!({"type": "call"})); // not a's turn
    act(&mut s, "zz", json!({"type": "fold"}));
    act(&mut s, "d", json!({"type": "check"})); // facing the big blind
    act(&mut s, "d", json!({"type": "raise", "to": 30})); // below the minimum raise
    act(&mut s, "d", json!({"type": "raise", "to": 20})); // not a raise
    act(&mut s, "d", json!({"type": "raise", "to": 5000})); // more than the stack
    act(&mut s, "d", json!({"type": "ready"}));
    act(&mut s, "d", json!({"type": "rematch"}));
    assert_eq!(snapshot(&s), before);
    act(&mut s, "d", json!({"type": "raise", "to": 40}));
    assert_eq!(s.current_bet, 40);
    assert_eq!(turn(&s), "a");
}

#[test]
fn min_raise_tracks_the_last_full_raise() {
    let mut s = game_at(4, 0);
    go(&mut s, json!({"type": "raise", "to": 60})); // d raises by 40
    assert_eq!(s.min_raise, 40);
    let v = me(&s, "a");
    assert_eq!(v["min_to"], 100);
    assert_eq!(v["max_to"], 1000);
    assert_eq!(v["to_call"], 60);
    let before = snapshot(&s);
    act(&mut s, "a", json!({"type": "raise", "to": 99}));
    assert_eq!(snapshot(&s), before);
    go(&mut s, json!({"type": "raise", "to": 200})); // a raises by 140
    assert_eq!(s.min_raise, 140);
    assert_eq!(me(&s, "b")["min_to"], 340);
    go(&mut s, json!({"type": "fold"}));
    go(&mut s, json!({"type": "fold"}));
    assert_eq!(turn(&s), "d", "the raise reopens d");
    assert_eq!(me(&s, "d")["can_raise"], true);
    go(&mut s, json!({"type": "call"}));
    assert_eq!(s.street, 1);
    assert_eq!(s.min_raise, 20, "each street starts at the big blind");
    // Flop: b and c folded, so d (left of the button after them) opens.
    assert_eq!(turn(&s), "d");
    act(&mut s, "d", json!({"type": "bet", "to": 10}));
    assert_eq!(s.current_bet, 0, "a bet is at least the big blind");
    go(&mut s, json!({"type": "bet", "to": 20}));
    assert_eq!(s.seats[3].last.as_deref(), Some("Bet 20"));
}

#[test]
fn big_blind_gets_the_option() {
    let mut s = game_at(3, 0);
    go(&mut s, json!({"type": "call"})); // a (button) calls
    go(&mut s, json!({"type": "call"})); // b completes the small blind
    assert_eq!(turn(&s), "c");
    let v = me(&s, "c");
    assert_eq!(v["can_check"], true);
    assert_eq!(v["can_call"], false);
    assert_eq!(v["can_raise"], true);
    go(&mut s, json!({"type": "raise", "to": 60}));
    assert_eq!(s.street, 0);
    assert_eq!(turn(&s), "a");
}

#[test]
fn short_all_in_does_not_reopen_the_betting() {
    let mut s = game_at(3, 0);
    s.seats[2].stack = 50; // c: big blind 20 posted, 50 behind → 70 total
    // a raises to 60, b folds, c moves all-in for 70 (only 10 more).
    go(&mut s, json!({"type": "raise", "to": 60}));
    go(&mut s, json!({"type": "fold"}));
    assert_eq!(me(&s, "c")["can_raise"], true, "c may shove for less than a full raise");
    go(&mut s, json!({"type": "allin"}));
    assert_eq!(s.current_bet, 70);
    assert_eq!(turn(&s), "a");
    let v = me(&s, "a");
    assert_eq!(v["can_raise"], false, "a short all-in does not reopen the raise");
    assert_eq!(v["to_call"], 10);
    let before = snapshot(&s);
    act(&mut s, "a", json!({"type": "raise", "to": 200}));
    assert_eq!(snapshot(&s), before);
    go(&mut s, json!({"type": "call"}));
    assert_eq!(s.phase, Phase::Done, "nobody left to bet: the board runs out");
    assert_eq!(s.board.len(), 5);
    assert_eq!(s.runout_from, Some(0));
}

#[test]
fn full_all_in_raise_reopens() {
    let mut s = game_at(3, 0);
    s.seats[1].stack = 190; // b: 200 total
    go(&mut s, json!({"type": "call"})); // a calls 20
    go(&mut s, json!({"type": "allin"})); // b all-in for 200: a full raise
    assert_eq!(s.min_raise, 180);
    assert_eq!(turn(&s), "c");
    assert_eq!(me(&s, "c")["can_raise"], true);
    assert_eq!(me(&s, "c")["min_to"], 380);
    go(&mut s, json!({"type": "fold"}));
    assert_eq!(turn(&s), "a");
    assert_eq!(me(&s, "a")["can_raise"], false, "only b and a left, b is all-in: just call or fold");
}

#[test]
fn uncalled_bet_goes_back() {
    let mut s = game_at(2, 0);
    go(&mut s, json!({"type": "raise", "to": 300}));
    go(&mut s, json!({"type": "fold"}));
    assert_eq!(s.phase, Phase::Done);
    assert_eq!(stacks(&s), vec![1020, 980]);
    assert_eq!(s.result.as_ref().unwrap().won["a"], 40);
    // Bigger stack all-in against a smaller one: the excess comes back.
    let mut s = game_at(2, 0);
    s.seats[1].stack = 280; // b has 300
    rig(&mut s, &["As Ad", "7c 2d"], "Kh 9s 4c 3d Jh");
    go(&mut s, json!({"type": "allin"})); // a: 1000
    go(&mut s, json!({"type": "call"})); // b: 300 all-in
    assert_eq!(s.phase, Phase::Over);
    assert_eq!(stacks(&s), vec![1300, 0]);
    assert_eq!(s.winner.as_deref(), Some("a"));
    let r = s.result.as_ref().unwrap();
    assert_eq!(r.pots.len(), 1);
    assert_eq!(r.pots[0].amount, 600);
}

#[test]
fn checked_down_hand_reaches_showdown() {
    let mut s = game_at(3, 0);
    rig(&mut s, &["As Kd", "Qh Qs", "7c 2d"], "Ah 9s 4c 3d Jh");
    go(&mut s, json!({"type": "call"}));
    go(&mut s, json!({"type": "call"}));
    go(&mut s, json!({"type": "check"}));
    for street in 1..=3 {
        assert_eq!(s.street, street);
        for _ in 0..3 {
            go(&mut s, json!({"type": "check"}));
        }
    }
    assert_eq!(s.phase, Phase::Done);
    let r = s.result.as_ref().unwrap();
    assert!(r.showdown);
    assert_eq!(r.won, BTreeMap::from([("a".to_string(), 60)]));
    assert_eq!(r.pots[0].hand.as_deref(), Some("Pair of Aces"));
    assert_eq!(stacks(&s), vec![1040, 980, 980]);
    assert_eq!(s.seats[0].buzz, 1);
    assert_eq!(s.board, cs("Ah 9s 4c 3d Jh"));
    let v = pv(&s);
    assert_eq!(v["result"]["shown"]["b"]["hole"], json!(["Qh", "Qs"]));
    assert_eq!(v["result"]["shown"]["a"]["name"], "Pair of Aces");
    assert_eq!(v["result"]["reveal"], json!(["b", "c", "a"]));
    assert_eq!(v["seats"]["a"]["won"], 60);
}

// ------------------------------------------------------------- side pots

#[test]
fn side_pots_with_several_all_ins() {
    let mut s = game_at(4, 3); // a = SB, b = BB, c = UTG, d = button
    for (i, st) in [100, 300, 600, 1000].into_iter().enumerate() {
        s.seats[i].stack = st - s.seats[i].committed;
    }
    // d has the nuts... no: shortest stack a has the best hand, then b, then c.
    rig(&mut s, &["As Ad", "Ks Kd", "Qs Qd", "7c 2h"], "Ah Kh 9c 4d 3s");
    assert_eq!(turn(&s), "c");
    go(&mut s, json!({"type": "allin"})); // c 600
    go(&mut s, json!({"type": "call"})); // d calls 600
    go(&mut s, json!({"type": "allin"})); // a 100
    go(&mut s, json!({"type": "allin"})); // b 300
    assert_eq!(s.phase, Phase::Done);
    let r = s.result.as_ref().unwrap();
    let pots: Vec<(u64, Vec<String>)> = r.pots.iter().map(|p| (p.amount, p.winners.clone())).collect();
    assert_eq!(
        pots,
        vec![(400, vec!["a".into()]), (600, vec!["b".into()]), (600, vec!["c".into()])],
        "main pot 4×100, side pot 3×200, side pot 2×300"
    );
    assert_eq!(r.pots[2].eligible, vec!["c", "d"]);
    assert_eq!(stacks(&s), vec![400, 600, 600, 400]);
    assert_eq!(s.seats.iter().map(|x| x.stack).sum::<u64>(), 2000);
}

#[test]
fn side_pot_won_by_the_bigger_stack() {
    let mut s = game_at(3, 2); // a SB, b BB, c button
    s.seats[0].stack = 140; // a: 150
    rig(&mut s, &["As Ad", "Ks Kd", "Qs Qd"], "2h 7h 9c 4d 3s");
    go(&mut s, json!({"type": "raise", "to": 400})); // c
    go(&mut s, json!({"type": "allin"})); // a 150
    go(&mut s, json!({"type": "call"})); // b 400
    // a all in, b and c still bet: the flop comes and betting goes on.
    assert_eq!(s.phase, Phase::Betting);
    assert_eq!(s.street, 1);
    let v = pv(&s);
    assert_eq!(v["pots"], json!([
        {"amount": 450, "eligible": ["a", "b", "c"], "winners": [], "hand": null},
        {"amount": 500, "eligible": ["b", "c"], "winners": [], "hand": null},
    ]));
    assert_eq!(turn(&s), "b");
    go(&mut s, json!({"type": "check"}));
    go(&mut s, json!({"type": "bet", "to": 100}));
    go(&mut s, json!({"type": "fold"})); // b folds the kings
    assert_eq!(s.phase, Phase::Done);
    let r = s.result.as_ref().unwrap();
    assert!(r.showdown, "a was all-in, so the main pot is shown down");
    // Main pot to a (aces); the side pot goes to c (only one left in it).
    assert_eq!(r.won["a"], 450);
    assert_eq!(r.won["c"], 500);
    assert_eq!(stacks(&s), vec![450, 600, 1100]);
    assert!(!r.shown.contains_key("b"), "folded hands stay hidden");
}

#[test]
fn split_pot_and_odd_chip() {
    let mut s = game_at(3, 0);
    rig(&mut s, &["As 2d", "Ah 3c", "7c 8d"], "Kh Ks Qd Qc Jh");
    go(&mut s, json!({"type": "call"})); // a 20
    go(&mut s, json!({"type": "raise", "to": 45})); // b raises by 25
    go(&mut s, json!({"type": "fold"})); // c folds 20
    go(&mut s, json!({"type": "call"})); // a 45
    for _ in 0..3 {
        go(&mut s, json!({"type": "check"}));
        go(&mut s, json!({"type": "check"}));
    }
    let r = s.result.as_ref().unwrap();
    assert_eq!(r.pots[0].amount, 110);
    assert_eq!(r.pots[0].winners, vec!["b", "a"], "left of the button first");
    assert_eq!(r.won["a"], 55);
    assert_eq!(r.won["b"], 55);
    // Odd chip: a and b chop 61 (c folded a dead chip in).
    let mut s = game_at(3, 0);
    s.seats[2].stack -= 1;
    s.seats[2].committed += 1;
    rig(&mut s, &["As 2d", "Ah 3c", "7c 8d"], "Kh Ks Qd Qc Jh");
    go(&mut s, json!({"type": "call"}));
    go(&mut s, json!({"type": "call"}));
    go(&mut s, json!({"type": "fold"}));
    for _ in 0..3 {
        go(&mut s, json!({"type": "check"}));
        go(&mut s, json!({"type": "check"}));
    }
    let r = s.result.as_ref().unwrap();
    assert_eq!(r.pots.iter().map(|p| p.amount).sum::<u64>(), 61);
    assert_eq!(r.won["b"], 31, "odd chip to the first winner left of the button");
    assert_eq!(r.won["a"], 30);
}

// ----------------------------------------------------------- busting

#[test]
fn busted_players_sit_out_and_the_last_one_wins() {
    let mut s = game_at(3, 0);
    s.seats[2].stack = 80; // c: 100
    rig(&mut s, &["As Ad", "7c 2d", "Ks Kd"], "Ah 9s 4c 3d Jh");
    go(&mut s, json!({"type": "raise", "to": 100})); // a
    go(&mut s, json!({"type": "fold"})); // b
    go(&mut s, json!({"type": "allin"})); // c calls all-in
    assert_eq!(s.phase, Phase::Done);
    assert_eq!(s.seats[2].stack, 0);
    assert_eq!(s.seats[2].place, Some(3));
    assert!(pv(&s)["seats"]["c"]["out"].as_bool().unwrap());
    assert_eq!(me(&s, "c")["out"], true);
    assert_eq!(me(&s, "c")["can_ready"], false);
    act(&mut s, "a", json!({"type": "ready"}));
    act(&mut s, "b", json!({"type": "ready"}));
    assert_eq!(s.phase, Phase::Betting, "c does not hold up the table");
    assert!(!s.seats[2].in_hand);
    // Heads-up now; b goes all-in and loses.
    let b = 1;
    rig(&mut s, &["As Ad", "7c 2d", ""], "Ah 9s 4c 3d Jh");
    while s.phase == Phase::Betting {
        let who = turn(&s);
        if who == "b" || s.seats[s.to_act.unwrap()].bet < s.current_bet {
            go(&mut s, json!({"type": "allin"}));
        } else {
            go(&mut s, json!({"type": "check"}));
        }
    }
    assert_eq!(s.seats[b].stack, 0);
    assert_eq!(s.phase, Phase::Over);
    assert_eq!(s.winner.as_deref(), Some("a"));
    assert_eq!(s.seats[0].stack, 2100, "c started that hand with only 100");
    assert_eq!(s.seats[1].place, Some(2));
    assert_eq!(s.seats[0].place, Some(1));
    assert_eq!(pv(&s)["winner"], "a");
    assert_eq!(me(&s, "b")["can_rematch"], true);
    let before = snapshot(&s);
    act(&mut s, "a", json!({"type": "ready"}));
    assert_eq!(snapshot(&s), before);
    act(&mut s, "c", json!({"type": "rematch"}));
    assert_eq!(s.phase, Phase::Betting);
    assert_eq!(s.game_no, 2);
    assert_eq!(s.hand_no, 1);
    assert_eq!(s.seats.iter().map(|x| x.stack + x.committed).sum::<u64>(), 3000);
    assert!(s.seats.iter().all(|x| x.in_hand && x.place.is_none()));
    assert!(s.winner.is_none());
}

// ----------------------------------------------------------- views

fn hole_names(s: &State) -> Vec<String> {
    s.seats.iter().flat_map(|x| x.hole.iter().map(|&c| card_name(c))).collect()
}

/// Does the JSON mention one of these cards as a string value?
fn mentions(v: &Value, cards: &[String]) -> bool {
    match v {
        Value::String(x) => cards.contains(x),
        Value::Array(a) => a.iter().any(|x| mentions(x, cards)),
        Value::Object(o) => o.values().any(|x| mentions(x, cards)),
        _ => false,
    }
}

#[test]
fn public_view_hides_hole_cards_until_showdown_and_folded_hands_always() {
    let mut s = game_at(4, 0);
    rig(&mut s, &["As Ad", "Ks Kd", "Qs Qd", "7c 2h"], "Ah Kh 9c 4d 3s");
    let holes = hole_names(&s);
    let mut steps = 0;
    while s.phase == Phase::Betting {
        let v = pv(&s);
        assert!(!mentions(&v, &holes), "public view leaks a hole card: {v}");
        let text = v.to_string();
        for key in ["\"deck\"", "\"hole\"", "\"rng\""] {
            assert!(!text.contains(key), "public view has {key}");
        }
        // d folds preflop, the rest check/call it down.
        let who = turn(&s);
        if who == "d" {
            go(&mut s, json!({"type": "fold"}));
        } else if s.seats[s.to_act.unwrap()].bet < s.current_bet {
            go(&mut s, json!({"type": "call"}));
        } else {
            go(&mut s, json!({"type": "check"}));
        }
        steps += 1;
        assert!(steps < 50);
    }
    let v = pv(&s);
    let folded: Vec<String> = s.seats[3].hole.iter().map(|&c| card_name(c)).collect();
    assert!(!mentions(&v, &folded), "a folded hand is never shown");
    assert_eq!(v["result"]["shown"].as_object().unwrap().len(), 3);
    assert!(!v.to_string().contains("\"deck\""));
    // Everyone folds: the winner's cards stay hidden.
    let mut s = game_at(3, 0);
    let holes = hole_names(&s);
    go(&mut s, json!({"type": "fold"}));
    go(&mut s, json!({"type": "fold"}));
    let v = pv(&s);
    assert!(!mentions(&v, &holes));
    assert_eq!(v["result"]["showdown"], false);
}

#[test]
fn phone_sees_only_its_own_cards_and_its_options() {
    let s = game_at(3, 0);
    let a = me(&s, "a");
    assert_eq!(a["me"], "a");
    assert_eq!(a["hole"], json!(names(&s.seats[0].hole)));
    let others: Vec<String> = s.seats[1..].iter().flat_map(|x| names(&x.hole)).collect();
    assert!(!mentions(&a, &others), "a sees nobody else's cards");
    assert_eq!(a["my_turn"], true);
    assert_eq!(a["to_call"], 20);
    assert_eq!(a["can_call"], true);
    assert_eq!(a["can_check"], false);
    assert_eq!(a["min_to"], 40);
    assert_eq!(a["max_to"], 1000);
    let presets: Vec<String> = a["presets"].as_array().unwrap().iter().map(|p| p["label"].as_str().unwrap().to_string()).collect();
    assert_eq!(presets, vec!["½ pot", "Pot", "All-in"]);
    // Pot-sized raise: 30 in the pot + 20 to call = 50, so raise to 20 + 50.
    assert_eq!(a["presets"][1]["to"], 70);
    assert_eq!(a["presets"][0]["to"], 45);
    assert!(a["hand_name"].is_string());
    let b = me(&s, "b");
    assert_eq!(b["my_turn"], false);
    assert_eq!(b["can_fold"], false);
    let spect = me(&s, "zz");
    assert_eq!(spect["spectator"], true);
    assert!(spect.get("hole").is_none());
    assert!(!mentions(&spect, &hole_names(&s)));
}

// ----------------------------------------------------------- bots

#[test]
fn bots_only_play_legal_moves_on_their_turn() {
    let s = game_at(4, 0);
    for p in ["a", "b", "c"] {
        assert!(TexasHoldem::bot(&mut s.clone(), p).is_none(), "not {p}'s turn");
    }
    let mut t = s.clone();
    assert!(TexasHoldem::bot(&mut t, "d").is_some());
    let json = serde_json::to_string(&s).unwrap();
    assert!(json_bot_step::<TexasHoldem>(&json, "a").unwrap().is_none());
    assert!(json_bot_step::<TexasHoldem>(&json, "d").unwrap().is_some());
}

#[test]
fn bot_folds_trash_to_a_big_bet_and_raises_aces() {
    let mut folds = 0;
    let mut raises = 0;
    for seed in 0..20 {
        let mut s = game_at(2, 0);
        s.rng = Rng::new(seed);
        rig(&mut s, &["As Ad", "7c 2d"], "Kh 9s 4c 3d Jh");
        let mut t = s.clone();
        if matches!(TexasHoldem::bot(&mut t, "a"), Some(Action::Raise { .. })) {
            raises += 1;
        }
        act(&mut s, "a", json!({"type": "raise", "to": 600}));
        if matches!(TexasHoldem::bot(&mut s, "b"), Some(Action::Fold)) {
            folds += 1;
        }
    }
    assert!(raises >= 15, "aces raise: {raises}/20");
    assert!(folds >= 18, "7-2 folds to a big raise: {folds}/20");
    let mut s = game_at(2, 0);
    let e = bot::equity(&cs("As Ad"), &[], 1, &mut s.rng);
    assert!(e > 0.75 && e < 0.92, "aces heads-up: {e}");
    let e = bot::equity(&cs("7c 2d"), &cs("Ah Ad Ac"), 3, &mut s.rng);
    assert!(e < 0.15, "trash on a scary board: {e}");
}

#[test]
fn bots_play_whole_games() {
    for (n, seed) in [(2, 1), (2, 7), (3, 2), (4, 3), (5, 11), (6, 4), (8, 5), (8, 9)] {
        let mut s = TexasHoldem::setup(&players(n), seed);
        let pids = s.order.clone();
        let chips = n as u64 * START_STACK;
        let steps = bot_playout::<TexasHoldem>(&mut s, &pids, 200_000);
        assert_eq!(s.phase, Phase::Over, "{n} players, seed {seed}: game finished after {steps} steps, hand {}", s.hand_no);
        assert_eq!(s.seats.iter().map(|x| x.stack).sum::<u64>(), chips, "chips are conserved");
        let w = s.winner.clone().unwrap();
        assert_eq!(s.seats[s.idx(&w).unwrap()].stack, chips);
        let mut places: Vec<u32> = s.seats.iter().map(|x| x.place.unwrap()).collect();
        places.sort();
        assert_eq!(places[0], 1);
        assert!(places.iter().all(|&p| p >= 1 && p <= n as u32));
        // Bots do nothing once the game is over.
        for p in &pids {
            assert!(TexasHoldem::bot(&mut s, p).is_none());
        }
        println!("{n} players seed {seed}: {} hands, {steps} steps", s.hand_no);
    }
}

#[test]
fn chips_are_conserved_hand_by_hand() {
    let mut s = TexasHoldem::setup(&players(6), 21);
    let pids = s.order.clone();
    for _ in 0..3000 {
        if s.phase == Phase::Over {
            break;
        }
        assert_eq!(total(&s), 6000);
        let mut acted = false;
        for p in &pids {
            let json = serde_json::to_string(&s).unwrap();
            if let Some(next) = json_bot_step::<TexasHoldem>(&json, p).unwrap() {
                s = serde_json::from_str(&next).unwrap();
                acted = true;
                break;
            }
        }
        assert!(acted, "some seat can always act");
        if s.phase == Phase::Betting {
            let i = s.to_act.expect("a hand in play always has a seat to act");
            assert!(s.seats[i].can_bet());
        }
    }
}

// ----------------------------------------------------------- JSON

#[test]
fn json_round_trip_and_bridge() {
    let st = json_setup::<TexasHoldem>(r#"[{"pid":"a","name":"A","color":"blue"},{"pid":"b"},{"pid":"c","bot":true}]"#, 9).unwrap();
    let s: State = serde_json::from_str(&st).unwrap();
    assert_eq!(serde_json::to_string(&s).unwrap(), st);
    let who = turn(&s);
    assert!(json_action::<TexasHoldem>(&st, &who, r#"{"type":"nonsense"}"#).is_err());
    let st2 = json_action::<TexasHoldem>(&st, &who, r#"{"type":"raise","to":60}"#).unwrap();
    let pv: Value = serde_json::from_str(&json_public_view::<TexasHoldem>(&st2).unwrap()).unwrap();
    assert_eq!(pv["current_bet"], 60);
    assert_eq!(pv["last"]["kind"], "raise");
    assert_eq!(pv["seats"][&who]["last"], "Raise to 60");
    let mine: Value = serde_json::from_str(&json_private_view::<TexasHoldem>(&st2, &who).unwrap()).unwrap();
    assert_eq!(mine["hole"].as_array().unwrap().len(), 2);
    assert_eq!(mine["my_bet"], 60);
}

