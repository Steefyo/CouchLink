use super::*;
use couchlink_core::{json_action, json_private_view, json_public_view, json_setup, players};
use serde_json::{json, Value};

fn game(n: usize) -> State {
    Monopoly::setup(&players(n), 42)
}

fn act(s: &mut State, pid: &str, a: Value) {
    Monopoly::action(s, pid, serde_json::from_value(a).unwrap());
}

/// Makes the next roll come up (a, b).
fn force_dice(s: &mut State, a: u8, b: u8) {
    for k in 0.. {
        let mut r = Rng::new(k);
        if r.d6() == a && r.d6() == b {
            s.rng = Rng::new(k);
            return;
        }
    }
}

fn roll(s: &mut State, pid: &str, a: u8, b: u8) {
    force_dice(s, a, b);
    act(s, pid, json!({"type": "roll"}));
}

fn own(s: &mut State, p: usize, sqs: &[usize]) {
    for &i in sqs {
        s.owner[i] = Some(p);
    }
}

fn pv(s: &State, pid: &str) -> Value {
    serde_json::to_value(Monopoly::private_view(s, pid)).unwrap()
}

fn public(s: &State) -> Value {
    serde_json::to_value(Monopoly::public_view(s)).unwrap()
}

// ---------------------------------------------------------------- setup

#[test]
fn board_is_the_classic_one() {
    assert_eq!(BOARD.iter().filter(|q| q.kind == Kind::Prop).count(), 22);
    assert_eq!(BOARD.iter().filter(|q| q.kind == Kind::Rail).count(), 4);
    assert_eq!(BOARD.iter().filter(|q| q.kind == Kind::Util).count(), 2);
    assert_eq!(BOARD[39].name, "Boardwalk");
    assert_eq!(BOARD[39].rent[5], 2000);
    assert_eq!(BOARD[1].price, 60);
    let sizes: Vec<usize> = (0..8).map(|g| members(g).count()).collect();
    assert_eq!(sizes, vec![2, 3, 3, 3, 3, 3, 3, 2]);
    assert_eq!(unmortgage_cost(1), 33);
    assert_eq!(unmortgage_cost(39), 220);
}

#[test]
fn setup_for_two_to_six() {
    for n in 2..=6 {
        let s = game(n);
        assert_eq!(s.order.len(), n);
        assert_eq!(s.phase, Phase::Roll);
        assert!(s.players.iter().all(|p| p.cash == 1500 && p.pos == 0 && !p.jail));
        let mut c = s.chance.clone();
        c.sort();
        assert_eq!(c, (0..16).collect::<Vec<u8>>());
        assert_eq!(s.chest.len(), 16);
        assert_eq!((s.house_supply, s.hotel_supply), (32, 12));
    }
    assert_ne!(game(2).chance, Monopoly::setup(&players(2), 43).chance, "decks are shuffled");
}

// ---------------------------------------------------------------- turns

#[test]
fn only_the_current_player_rolls() {
    let mut s = game(3);
    let before = serde_json::to_string(&s).unwrap();
    act(&mut s, "b", json!({"type": "roll"}));
    act(&mut s, "zz", json!({"type": "roll"}));
    act(&mut s, "a", json!({"type": "end"}));
    act(&mut s, "a", json!({"type": "buy"}));
    assert_eq!(serde_json::to_string(&s).unwrap(), before);
}

#[test]
fn roll_moves_and_turns_pass_in_order() {
    let mut s = game(3);
    roll(&mut s, "a", 1, 3); // Income Tax
    assert_eq!(s.players[0].pos, 4);
    assert_eq!(s.players[0].cash, 1300);
    assert_eq!(s.phase, Phase::After);
    act(&mut s, "a", json!({"type": "roll"}));
    assert_eq!(s.players[0].pos, 4, "one roll per turn");
    act(&mut s, "a", json!({"type": "end"}));
    assert_eq!(s.cur, 1);
    roll(&mut s, "b", 6, 4); // Jail, just visiting
    act(&mut s, "b", json!({"type": "end"}));
    roll(&mut s, "c", 6, 4);
    act(&mut s, "c", json!({"type": "end"}));
    assert_eq!(s.cur, 0);
    assert_eq!(s.turn, 2);
}

#[test]
fn doubles_roll_again_and_three_go_to_jail() {
    let mut s = game(2);
    roll(&mut s, "a", 5, 5); // Free Parking
    assert_eq!(s.phase, Phase::Roll, "doubles roll again");
    assert_eq!(s.cur, 0);
    roll(&mut s, "a", 1, 1); // 22 Chance
    if s.phase == Phase::Roll {
        s.players[0].pos = 20;
        roll(&mut s, "a", 2, 2);
        assert!(s.players[0].jail, "third double goes to jail");
        assert_eq!(s.players[0].pos, JAIL);
        assert_eq!(s.phase, Phase::After);
    }
}

#[test]
fn passing_go_pays_200() {
    let mut s = game(2);
    s.players[0].pos = 36; // Chance
    roll(&mut s, "a", 3, 5); // 44 -> 4 Income Tax
    assert_eq!(s.players[0].pos, 4);
    assert_eq!(s.players[0].cash, 1500 + 200 - 200);
}

// ---------------------------------------------------------------- buying

#[test]
fn buy_an_unowned_deed() {
    let mut s = game(2);
    roll(&mut s, "a", 1, 2); // Baltic
    assert_eq!(s.phase, Phase::Buy { sq: 3 });
    let v = pv(&s, "a");
    assert_eq!(v["opts"]["buy"]["price"], 60);
    assert_eq!(pv(&s, "b")["opts"]["buy"], Value::Null);
    act(&mut s, "b", json!({"type": "buy"}));
    assert_eq!(s.owner[3], None);
    act(&mut s, "a", json!({"type": "buy"}));
    assert_eq!(s.owner[3], Some(0));
    assert_eq!(s.players[0].cash, 1440);
    assert_eq!(s.phase, Phase::After);
}

#[test]
fn cannot_buy_without_the_cash() {
    let mut s = game(2);
    s.players[0].cash = 50;
    roll(&mut s, "a", 1, 2);
    act(&mut s, "a", json!({"type": "buy"}));
    assert_eq!(s.owner[3], None);
    assert_eq!(s.phase, Phase::Buy { sq: 3 });
    assert_eq!(pv(&s, "a")["opts"]["buy"]["afford"], false);
}

#[test]
fn sealed_auction_goes_to_the_highest_bid() {
    let mut s = game(3);
    roll(&mut s, "a", 1, 2);
    act(&mut s, "a", json!({"type": "decline"}));
    assert!(matches!(s.phase, Phase::Auction { sq: 3, .. }));
    act(&mut s, "b", json!({"type": "bid", "amount": 5000})); // more than cash: ignored
    act(&mut s, "b", json!({"type": "bid", "amount": 70}));
    act(&mut s, "b", json!({"type": "bid", "amount": 90})); // one bid each
    act(&mut s, "a", json!({"type": "bid", "amount": 40}));
    assert_eq!(s.owner[3], None, "waits for every bid");
    assert_eq!(pv(&s, "b")["opts"]["my_bid"], 70);
    act(&mut s, "c", json!({"type": "bid", "amount": 65}));
    assert_eq!(s.owner[3], Some(1));
    assert_eq!(s.players[1].cash, 1430);
    assert_eq!(s.players[0].cash, 1500);
    assert_eq!(s.phase, Phase::After);
    let last = s.events.last().unwrap();
    assert!(matches!(&last.ev, Ev::Auction { price: 70, .. }));
}

#[test]
fn auction_ties_and_no_bids() {
    let mut s = game(3);
    s.cur = 1;
    s.players[1].pos = 0;
    roll(&mut s, "b", 1, 2);
    act(&mut s, "b", json!({"type": "decline"}));
    act(&mut s, "a", json!({"type": "bid", "amount": 50}));
    act(&mut s, "c", json!({"type": "bid", "amount": 50}));
    act(&mut s, "b", json!({"type": "bid", "amount": 0}));
    assert_eq!(s.owner[3], Some(2), "tie goes to the first bidder after the current player");

    let mut s = game(2);
    roll(&mut s, "a", 1, 2);
    act(&mut s, "a", json!({"type": "decline"}));
    act(&mut s, "a", json!({"type": "bid", "amount": 0}));
    act(&mut s, "b", json!({"type": "bid", "amount": 0}));
    assert_eq!(s.owner[3], None, "no bids: stays with the bank");
    assert_eq!(s.phase, Phase::After);
}

// ---------------------------------------------------------------- rent

#[test]
fn rent_rules() {
    let mut s = game(2);
    own(&mut s, 1, &[1]);
    assert_eq!(s.rent(1, 7), 2);
    own(&mut s, 1, &[3]);
    assert_eq!(s.rent(1, 7), 4, "full set doubles unimproved rent");
    s.houses[1] = 3;
    assert_eq!(s.rent(1, 7), 90);
    s.houses[1] = 5;
    assert_eq!(s.rent(1, 7), 250);
    own(&mut s, 1, &[5]);
    assert_eq!(s.rent(5, 7), 25);
    own(&mut s, 1, &[15, 25]);
    assert_eq!(s.rent(5, 7), 100);
    own(&mut s, 1, &[35]);
    assert_eq!(s.rent(5, 7), 200);
    own(&mut s, 1, &[12]);
    assert_eq!(s.rent(12, 7), 28);
    own(&mut s, 1, &[28]);
    assert_eq!(s.rent(12, 7), 70);
    s.mortgaged[12] = true;
    assert_eq!(s.rent(12, 7), 0, "mortgaged: no rent");
}

#[test]
fn landing_pays_rent_and_big_rent_buzzes() {
    let mut s = game(2);
    own(&mut s, 1, &[37, 39]);
    s.houses[39] = 5;
    s.players[0].pos = 30; // will move from Go To Jail square (never stays there, but fine)
    let buzz = s.players[0].buzz;
    s.players[0].cash = 5000;
    roll(&mut s, "a", 4, 5); // 39 Boardwalk
    assert_eq!(s.players[0].pos, 39);
    assert_eq!(s.players[0].cash, 3000);
    assert_eq!(s.players[1].cash, 3500);
    assert!(s.players[0].buzz > buzz);
}

// ---------------------------------------------------------------- building

fn with_light_blues() -> State {
    let mut s = game(2);
    own(&mut s, 0, &[6, 8, 9]);
    s
}

#[test]
fn building_needs_a_full_unmortgaged_set_and_goes_evenly() {
    let mut s = game(2);
    own(&mut s, 0, &[6, 8]);
    act(&mut s, "a", json!({"type": "build", "sq": 6}));
    assert_eq!(s.houses[6], 0, "needs the whole set");

    let mut s = with_light_blues();
    s.mortgaged[9] = true;
    act(&mut s, "a", json!({"type": "build", "sq": 6}));
    assert_eq!(s.houses[6], 0, "no building with a mortgage in the set");
    s.mortgaged[9] = false;

    act(&mut s, "b", json!({"type": "build", "sq": 6}));
    assert_eq!(s.houses[6], 0, "only the owner on their turn");
    act(&mut s, "a", json!({"type": "build", "sq": 6}));
    assert_eq!(s.houses[6], 1);
    assert_eq!(s.players[0].cash, 1450);
    assert_eq!(s.house_supply, 31);
    act(&mut s, "a", json!({"type": "build", "sq": 6}));
    assert_eq!(s.houses[6], 1, "build evenly");
    for _ in 0..5 {
        for i in [6, 8, 9] {
            act(&mut s, "a", json!({"type": "build", "sq": i}));
        }
    }
    assert_eq!(s.houses[6], 5);
    assert_eq!(s.houses[8], 5);
    assert_eq!(s.houses[9], 5);
    assert_eq!(s.hotel_supply, 9);
    assert_eq!(s.house_supply, 32);
    act(&mut s, "a", json!({"type": "build", "sq": 6}));
    assert_eq!(s.houses[6], 5);
}

#[test]
fn house_shortage_blocks_building() {
    let mut s = with_light_blues();
    s.house_supply = 0;
    act(&mut s, "a", json!({"type": "build", "sq": 6}));
    assert_eq!(s.houses[6], 0);
}

#[test]
fn selling_is_even_and_pays_half() {
    let mut s = with_light_blues();
    s.houses[6] = 2;
    s.houses[8] = 1;
    s.houses[9] = 1;
    act(&mut s, "a", json!({"type": "sell", "sq": 8}));
    assert_eq!(s.houses[8], 1, "sell evenly");
    act(&mut s, "a", json!({"type": "sell", "sq": 6}));
    assert_eq!(s.houses[6], 1);
    assert_eq!(s.players[0].cash, 1525);
}

#[test]
fn mortgages() {
    let mut s = with_light_blues();
    s.houses[6] = 1;
    act(&mut s, "a", json!({"type": "mortgage", "sq": 9}));
    assert!(!s.mortgaged[9], "not while the set has buildings");
    s.houses[6] = 0;
    act(&mut s, "a", json!({"type": "mortgage", "sq": 9}));
    assert!(s.mortgaged[9]);
    assert_eq!(s.players[0].cash, 1560);
    act(&mut s, "a", json!({"type": "unmortgage", "sq": 9}));
    assert!(!s.mortgaged[9]);
    assert_eq!(s.players[0].cash, 1560 - 66);
    act(&mut s, "b", json!({"type": "mortgage", "sq": 9}));
    assert!(!s.mortgaged[9], "not someone else's deed");
}

// ---------------------------------------------------------------- jail

#[test]
fn go_to_jail_square() {
    let mut s = game(2);
    s.players[0].pos = 25;
    roll(&mut s, "a", 2, 3);
    assert!(s.players[0].jail);
    assert_eq!(s.players[0].pos, 10);
    assert_eq!(s.players[0].cash, 1500, "no GO salary");
    assert_eq!(s.phase, Phase::After);
}

#[test]
fn jail_rolls_bail_and_cards() {
    let mut s = game(2);
    s.send_to_jail(0);
    roll(&mut s, "a", 1, 2);
    assert!(s.players[0].jail);
    assert_eq!(s.players[0].jail_turns, 1);
    act(&mut s, "a", json!({"type": "end"}));
    act(&mut s, "b", json!({"type": "roll"}));
    s.phase = Phase::After;
    act(&mut s, "b", json!({"type": "end"}));
    // doubles get you out and move you, but no second roll
    roll(&mut s, "a", 3, 3);
    assert!(!s.players[0].jail);
    assert_eq!(s.players[0].pos, 16);
    assert_ne!(s.phase, Phase::Roll);

    let mut s = game(2);
    s.send_to_jail(0);
    act(&mut s, "a", json!({"type": "bail"}));
    assert!(!s.players[0].jail);
    assert_eq!(s.players[0].cash, 1450);
    assert_eq!(s.phase, Phase::Roll, "then roll normally");

    let mut s = game(2);
    s.send_to_jail(0);
    act(&mut s, "a", json!({"type": "card"}));
    assert!(s.players[0].jail, "no card to use");
    s.players[0].cards.push(Deck::Chest);
    s.chest.retain(|&c| c != GOOJF_CHEST);
    act(&mut s, "a", json!({"type": "card"}));
    assert!(!s.players[0].jail);
    assert_eq!(s.chest.len(), 16, "the card goes back to its deck");
}

#[test]
fn third_failed_jail_roll_pays_and_moves() {
    let mut s = game(2);
    s.send_to_jail(0);
    s.players[0].jail_turns = 2;
    roll(&mut s, "a", 1, 2);
    assert!(!s.players[0].jail);
    assert_eq!(s.players[0].cash, 1450);
    assert_eq!(s.players[0].pos, 13);
    assert_eq!(s.phase, Phase::Buy { sq: 13 });
}

#[test]
fn third_failed_jail_roll_when_broke_becomes_a_debt_then_moves() {
    let mut s = game(2);
    s.send_to_jail(0);
    s.players[0].jail_turns = 2;
    s.players[0].cash = 20;
    own(&mut s, 0, &[39]);
    roll(&mut s, "a", 1, 2);
    assert_eq!(s.phase, Phase::Debt);
    assert_eq!(pv(&s, "a")["opts"]["pay"]["amount"], 50);
    act(&mut s, "a", json!({"type": "raise"}));
    assert!(s.mortgaged[39]);
    assert_eq!(s.players[0].cash, 20 + 200 - 50);
    assert_eq!(s.players[0].pos, 13, "moves once the bail is paid");
}

// ---------------------------------------------------------------- cards

fn draw_from(deck: Deck, card: u8, at: u8) -> State {
    let mut s = game(3);
    let pile = if deck == Deck::Chance { &mut s.chance } else { &mut s.chest };
    pile.retain(|&c| c != card);
    pile.insert(0, card);
    s.players[0].pos = (at + 37) % 40;
    roll(&mut s, "a", 1, 2);
    assert!(s.events.iter().any(|e| matches!(&e.ev, Ev::Card { .. })));
    s
}

#[test]
fn chance_cards() {
    let s = draw_from(Deck::Chance, 0, 7);
    assert_eq!(s.players[0].pos, 39);
    assert_eq!(s.phase, Phase::Buy { sq: 39 });
    assert_eq!(s.chance.last(), Some(&0), "card goes to the bottom");

    let s = draw_from(Deck::Chance, 1, 22);
    assert_eq!(s.players[0].pos, 0);
    assert_eq!(s.players[0].cash, 1700);

    let s = draw_from(Deck::Chance, 3, 22); // St. Charles from 22: passes GO
    assert_eq!(s.players[0].pos, 11);
    assert_eq!(s.players[0].cash, 1700);

    let mut s = game(2);
    own(&mut s, 1, &[25]);
    s.chance.retain(|&c| c != 4);
    s.chance.insert(0, 4);
    s.players[0].pos = 19;
    roll(&mut s, "a", 1, 2); // Chance at 22, nearest railroad 25
    assert_eq!(s.players[0].pos, 25);
    assert_eq!(s.players[0].cash, 1450, "twice the rent");

    let mut s = game(2);
    own(&mut s, 1, &[28]);
    s.chance.retain(|&c| c != 6);
    s.chance.insert(0, 6);
    s.players[0].pos = 19;
    roll(&mut s, "a", 1, 2);
    assert_eq!(s.players[0].pos, 28);
    let paid = 1500 - s.players[0].cash;
    assert!(paid >= 20 && paid <= 120 && paid % 10 == 0, "10x a fresh roll, paid {paid}");

    let s = draw_from(Deck::Chance, 9, 7); // back 3 to Income Tax
    assert_eq!(s.players[0].pos, 4);
    assert_eq!(s.players[0].cash, 1300);

    let s = draw_from(Deck::Chance, 10, 7);
    assert!(s.players[0].jail);

    let s = draw_from(Deck::Chance, 8, 7);
    assert_eq!(s.players[0].cards, vec![Deck::Chance]);
    assert_eq!(s.chance.len(), 15, "kept until used");

    let s = draw_from(Deck::Chance, 14, 7);
    assert_eq!(s.players[0].cash, 1400);
    assert_eq!(s.players[1].cash, 1550);
    assert_eq!(s.players[2].cash, 1550);
}

#[test]
fn community_chest_cards() {
    let s = draw_from(Deck::Chest, 8, 2);
    assert_eq!(s.players[0].cash, 1720, "birthday, after passing GO");
    assert_eq!(s.players[1].cash, 1490);

    let s = draw_from(Deck::Chest, 1, 2);
    assert_eq!(s.players[0].cash, 1900);

    let mut s = game(2);
    own(&mut s, 0, &[1, 3]);
    s.houses[1] = 5;
    s.houses[3] = 2;
    s.chest.retain(|&c| c != 13);
    s.chest.insert(0, 13);
    s.players[0].pos = 39;
    roll(&mut s, "a", 1, 2); // 2 Community Chest, passes GO
    assert_eq!(s.players[0].cash, 1500 + 200 - 115 - 80);
}

// ---------------------------------------------------------------- debts

#[test]
fn bankrupt_to_a_player_hands_everything_over() {
    let mut s = game(3);
    own(&mut s, 1, &[37, 39]);
    s.houses[39] = 5;
    own(&mut s, 0, &[1, 3, 5]);
    s.houses[1] = 1;
    s.houses[3] = 1;
    s.mortgaged[5] = true;
    s.players[0].cash = 100;
    s.players[0].cards.push(Deck::Chance);
    s.players[0].pos = 30;
    roll(&mut s, "a", 4, 5);
    assert_eq!(s.phase, Phase::Debt);
    act(&mut s, "a", json!({"type": "pay"}));
    assert_eq!(s.phase, Phase::Debt, "can't pay what you don't have");
    act(&mut s, "b", json!({"type": "bankrupt"}));
    assert!(!s.players[1].bankrupt, "only the debtor");
    act(&mut s, "a", json!({"type": "bankrupt"}));
    assert!(s.players[0].bankrupt);
    assert_eq!(s.owner[1], Some(1));
    assert_eq!(s.owner[5], Some(1));
    assert!(s.mortgaged[5], "mortgages stay");
    assert_eq!(s.houses[1], 0);
    assert_eq!(s.players[1].cash, 1500 + 100 + 50);
    assert_eq!(s.players[1].cards, vec![Deck::Chance]);
    assert_eq!(s.cur, 1, "play moves on");
    assert_eq!(s.phase, Phase::Roll);
    act(&mut s, "a", json!({"type": "roll"}));
    assert_eq!(s.cur, 1);
}

#[test]
fn bankrupt_to_the_bank_frees_the_deeds_and_last_one_wins() {
    let mut s = game(2);
    own(&mut s, 0, &[6]);
    s.mortgaged[6] = true;
    s.players[0].cash = 10;
    s.players[0].pos = 1;
    roll(&mut s, "a", 1, 2); // Income Tax $200
    assert_eq!(s.phase, Phase::Debt);
    assert_eq!(pv(&s, "a")["opts"]["pay"]["can_raise"], false);
    act(&mut s, "a", json!({"type": "bankrupt"}));
    assert_eq!(s.owner[6], None);
    assert!(!s.mortgaged[6]);
    assert_eq!(s.phase, Phase::Over { winner: 1 });
    assert_eq!(public(&s)["phase"]["winner"], "b");

    act(&mut s, "a", json!({"type": "rematch"}));
    assert_eq!(s.phase, Phase::Roll);
    assert_eq!(s.round, 2);
    assert_eq!(s.order, vec!["b", "a"], "next seat starts");
    assert!(s.players.iter().all(|p| p.cash == 1500 && !p.bankrupt));
    assert!(s.owner.iter().all(|o| o.is_none()));
}

#[test]
fn others_short_of_a_birthday_present_owe_in_turn() {
    let mut s = draw_from_with_cash(Deck::Chest, 8, 2, &[1500, 5, 5]);
    assert_eq!(s.phase, Phase::Debt);
    assert_eq!(s.debts.len(), 2);
    assert_eq!(public(&s)["waiting"], json!(["b"]));
    act(&mut s, "c", json!({"type": "bankrupt"}));
    assert!(!s.players[2].bankrupt, "not c's turn to settle");
    act(&mut s, "b", json!({"type": "bankrupt"}));
    assert_eq!(public(&s)["waiting"], json!(["c"]));
    act(&mut s, "c", json!({"type": "bankrupt"}));
    assert_eq!(s.phase, Phase::Over { winner: 0 });
}

fn draw_from_with_cash(deck: Deck, card: u8, at: u8, cash: &[i64]) -> State {
    let mut s = game(cash.len());
    for (p, &c) in cash.iter().enumerate() {
        s.players[p].cash = c;
    }
    let pile = if deck == Deck::Chance { &mut s.chance } else { &mut s.chest };
    pile.retain(|&c| c != card);
    pile.insert(0, card);
    s.players[0].pos = (at + 37) % 40;
    roll(&mut s, "a", 1, 2);
    s
}

#[test]
fn raise_sells_buildings_then_mortgages() {
    let mut s = with_light_blues();
    s.houses[6] = 1;
    s.houses[8] = 1;
    s.houses[9] = 1;
    own(&mut s, 0, &[39]);
    s.players[0].cash = 0;
    s.debts.push(Debt { from: 0, to: None, amount: 100, why: "test".into() });
    s.phase = Phase::Debt;
    act(&mut s, "a", json!({"type": "raise"}));
    // 3 houses back = $75, then the loose Boardwalk is mortgaged before the set
    assert!(s.houses.iter().all(|&h| h == 0));
    assert!(s.mortgaged[39]);
    assert!(!s.mortgaged[6]);
    assert_eq!(s.players[0].cash, 75 + 200 - 100);
    assert!(s.debts.is_empty());
    assert_eq!(s.phase, Phase::After);
}

// ---------------------------------------------------------------- trades

#[test]
fn trades() {
    let mut s = game(3);
    own(&mut s, 0, &[1]);
    own(&mut s, 1, &[3, 5]);
    act(&mut s, "b", json!({"type": "propose", "to": "a", "give": [3], "get": [1]}));
    assert_eq!(s.phase, Phase::Roll, "only on your own turn");
    act(&mut s, "a", json!({"type": "propose", "to": "b", "give": [3], "get": [1]}));
    assert_eq!(s.phase, Phase::Roll, "can't give what you don't own");
    act(&mut s, "a", json!({"type": "propose", "to": "b", "give_cash": 10, "get_cash": 20}));
    assert_eq!(s.phase, Phase::Roll, "cash for cash is no deal");
    act(&mut s, "a", json!({"type": "propose", "to": "b", "give": [1], "give_cash": 100, "get": [3]}));
    assert!(matches!(s.phase, Phase::Offer { .. }));
    assert_eq!(pv(&s, "b")["opts"]["accept"], true);
    assert_eq!(pv(&s, "a")["opts"]["accept"], false);
    assert_eq!(pv(&s, "c")["offer"], Value::Null, "outsiders don't see the terms");
    act(&mut s, "a", json!({"type": "roll"}));
    assert!(matches!(s.phase, Phase::Offer { .. }), "the table waits");
    act(&mut s, "c", json!({"type": "accept"}));
    act(&mut s, "a", json!({"type": "accept"}));
    assert!(matches!(s.phase, Phase::Offer { .. }));
    act(&mut s, "b", json!({"type": "accept"}));
    assert_eq!(s.owner[1], Some(1));
    assert_eq!(s.owner[3], Some(0));
    assert_eq!(s.players[0].cash, 1400);
    assert_eq!(s.players[1].cash, 1600);
    assert_eq!(s.phase, Phase::Roll);

    act(&mut s, "a", json!({"type": "propose", "to": "b", "get": [5]}));
    act(&mut s, "b", json!({"type": "reject"}));
    assert_eq!(s.owner[5], Some(1));
    assert_eq!(s.phase, Phase::Roll);
}

#[test]
fn no_trading_in_a_built_set() {
    let mut s = with_light_blues();
    own(&mut s, 1, &[39]);
    s.houses[6] = 1;
    act(&mut s, "a", json!({"type": "propose", "to": "b", "give": [9], "get": [39]}));
    assert_eq!(s.phase, Phase::Roll);
}

// ---------------------------------------------------------------- views

#[test]
fn tv_sees_no_hidden_information() {
    let mut s = game(3);
    roll(&mut s, "a", 1, 2);
    act(&mut s, "a", json!({"type": "decline"}));
    act(&mut s, "b", json!({"type": "bid", "amount": 1234}));
    let v = public(&s);
    let text = v.to_string();
    assert!(!text.contains("1234"), "sealed bids stay secret");
    assert!(!text.contains("\"bids\""));
    assert!(!text.contains("\"chance\":[") && !text.contains("\"chest\":["), "deck order stays secret");
    assert!(!text.contains("\"rng\""));
    assert_eq!(v["phase"]["done"], json!(["b"]));
    assert_eq!(pv(&s, "b")["opts"]["my_bid"], 1234);
    assert_eq!(pv(&s, "c")["opts"]["my_bid"], Value::Null, "nor other phones");

    let mut s = game(3);
    own(&mut s, 1, &[39]);
    act(&mut s, "a", json!({"type": "propose", "to": "b", "give_cash": 777, "get": [39]}));
    let text = public(&s).to_string();
    assert!(!text.contains("777"), "trade terms stay on the two phones");
    assert!(!text.contains("\"give\""));
    assert!(pv(&s, "b").to_string().contains("777"));
}

#[test]
fn spectators_get_the_table_only() {
    let s = game(2);
    let v = pv(&s, "zz");
    assert_eq!(v["spectator"], true);
    assert!(v.get("opts").is_none());
    assert_eq!(v["squares"].as_array().unwrap().len(), 40);
    let me = pv(&s, "a");
    assert!(me.get("spectator").is_none());
    assert_eq!(me["opts"]["roll"], true);
    assert_eq!(pv(&s, "b")["opts"]["roll"], false);
}

#[test]
fn json_bridge_round_trip() {
    let st = json_setup::<Monopoly>(r#"[{"pid":"a","name":"Ann","color":"blue"},{"pid":"b","name":"Ben"}]"#, 9).unwrap();
    let st = json_action::<Monopoly>(&st, "a", r#"{"type":"roll"}"#).unwrap();
    assert!(json_action::<Monopoly>(&st, "a", r#"{"type":"nonsense"}"#).is_err());
    let s: State = serde_json::from_str(&st).unwrap();
    assert_eq!(serde_json::to_string(&s).unwrap(), st, "state survives a round trip");
    let pv: Value = serde_json::from_str(&json_public_view::<Monopoly>(&st).unwrap()).unwrap();
    assert_eq!(pv["players"][0]["name"], "Ann");
    assert!(pv["events"].as_array().unwrap().iter().any(|e| e["t"] == "roll"));
    let me: Value = serde_json::from_str(&json_private_view::<Monopoly>(&st, "b").unwrap()).unwrap();
    assert_eq!(me["me"], "b");
}

// ---------------------------------------------------------------- simulation

/// A greedy bot that only uses what its phone is told.
fn bot_step(s: &mut State, rng: &mut Rng) -> bool {
    let Some(pid) = Monopoly::public_view(s).waiting.first().cloned() else {
        return false;
    };
    let v = pv(s, &pid);
    let o = &v["opts"];
    let a = if o["pay"].is_object() {
        if o["pay"]["can_pay"] == true {
            json!({"type": "pay"})
        } else if o["pay"]["can_raise"] == true {
            json!({"type": "raise"})
        } else {
            json!({"type": "bankrupt"})
        }
    } else if o["accept"] == true {
        if rng.chance(0.5) { json!({"type": "accept"}) } else { json!({"type": "reject"}) }
    } else if let Some(max) = o["bid"].as_i64() {
        json!({"type": "bid", "amount": (rng.below(200) as i64).min(max)})
    } else if o["buy"].is_object() {
        if o["buy"]["afford"] == true && rng.chance(0.85) { json!({"type": "buy"}) } else { json!({"type": "decline"}) }
    } else if o["roll"] == true {
        if o["bail"] == true && rng.chance(0.3) {
            json!({"type": "bail"})
        } else if o["card"] == true {
            json!({"type": "card"})
        } else {
            json!({"type": "roll"})
        }
    } else if o["end"] == true {
        let build = v["deeds"].as_array().unwrap().iter().find(|d| d["build"].is_i64()).cloned();
        let unm = v["deeds"].as_array().unwrap().iter().find(|d| d["unmortgage"].is_i64()).cloned();
        if let Some(d) = build.filter(|_| v["cash"].as_i64().unwrap() > 300) {
            json!({"type": "build", "sq": d["sq"]})
        } else if let Some(d) = unm.filter(|_| v["cash"].as_i64().unwrap() > 600) {
            json!({"type": "unmortgage", "sq": d["sq"]})
        } else if rng.chance(0.05) {
            // offer a random swap
            let others: Vec<String> = s.order.iter().filter(|p| **p != pid).cloned().collect();
            let to = others[rng.below(others.len())].clone();
            let theirs: Vec<u64> = v["squares"].as_array().unwrap().iter()
                .filter(|q| q["owner"] == json!(to) && q["tradeable"] == true)
                .map(|q| q["i"].as_u64().unwrap()).take(1).collect();
            json!({"type": "propose", "to": to, "get": theirs, "give_cash": 50})
        } else {
            json!({"type": "end"})
        }
    } else if o["reject"] == true {
        json!({"type": "reject"})
    } else {
        return false;
    };
    act(s, &pid, a);
    true
}

fn invariants(s: &State) {
    let built: u32 = s.houses.iter().map(|&h| if h == 5 { 0 } else { h as u32 }).sum();
    let hotels = s.houses.iter().filter(|&&h| h == 5).count() as u32;
    assert_eq!(built + s.house_supply as u32, 32, "houses are conserved");
    assert_eq!(hotels + s.hotel_supply as u32, 12, "hotels are conserved");
    let held: usize = s.players.iter().map(|p| p.cards.len()).sum();
    assert_eq!(s.chance.len() + s.chest.len() + held, 32, "cards are conserved");
    for p in &s.players {
        assert!(p.cash >= 0, "{} has negative cash", p.name);
        if p.bankrupt {
            assert!(!s.owner.iter().any(|o| o.map(|i| s.players[i].pid == p.pid).unwrap_or(false)));
        }
    }
    for i in 0..40 {
        if s.mortgaged[i] {
            assert_eq!(s.houses[i], 0);
            assert!(s.owner[i].is_some());
        }
    }
}

#[test]
fn simulated_games_play_to_the_end() {
    let mut finished = 0;
    let mut steps_total = 0;
    for seed in 0..12u64 {
        let n = 2 + (seed as usize % 5);
        let mut s = Monopoly::setup(&players(n), seed);
        let mut rng = Rng::new(seed + 1000);
        for step in 0..20000 {
            if s.over() {
                break;
            }
            assert!(bot_step(&mut s, &mut rng), "stuck in {:?}", s.phase);
            steps_total += 1;
            invariants(&s);
            // keep the JSON bridge honest
            if step % 500 == 0 {
                let _: State = serde_json::from_str(&serde_json::to_string(&s).unwrap()).unwrap();
            }
        }
        if let Phase::Over { winner } = s.phase {
            finished += 1;
            assert_eq!(s.alive(), vec![winner]);
            act(&mut s, "a", json!({"type": "rematch"}));
            assert_eq!(s.phase, Phase::Roll);
        }
    }
    eprintln!("{finished} of 12 simulated games finished in {steps_total} actions");
    assert!(finished >= 10, "only {finished} of 12 games finished");
}

// ---------------------------------------------------------------- bots

fn pids(s: &State) -> Vec<String> {
    s.order.clone()
}

/// Bots-only games for 2 to 6 players. Bots buy, auction, trade for sets
/// and build, so games end in bankruptcies (typically within 300 to 900 steps).
#[test]
fn bots_play_whole_games() {
    for seed in 0..12u64 {
        let n = 2 + (seed as usize % 5);
        let mut s = Monopoly::setup(&players(n), 500 + seed);
        let ps = pids(&s);
        let steps = couchlink_core::bot_playout::<Monopoly>(&mut s, &ps, 30000);
        invariants(&s);
        assert!(s.over(), "seed {seed}: no winner after {steps} steps, stuck in {:?}", s.phase);
        let Phase::Over { winner } = s.phase else { unreachable!() };
        assert_eq!(s.alive(), vec![winner]);
        // At game over a bot has nothing to do.
        assert!(Monopoly::bot(&mut s, &ps[0]).is_none());
    }
}

#[test]
fn bot_waits_when_it_has_nothing_to_do() {
    let mut s = game(3);
    // Not b's turn.
    assert!(Monopoly::bot(&mut s, "b").is_none());
    assert!(matches!(Monopoly::bot(&mut s, "a"), Some(Action::Roll)));
    // Unseated.
    assert!(Monopoly::bot(&mut s, "zz").is_none());
    // Game over.
    s.phase = Phase::Over { winner: 0 };
    assert!(Monopoly::bot(&mut s, "a").is_none());
}

#[test]
fn bot_steps_always_change_the_state() {
    for seed in 0..6u64 {
        let mut s = Monopoly::setup(&players(2 + seed as usize % 4), 900 + seed);
        let ps = pids(&s);
        for _ in 0..3000 {
            if s.over() {
                break;
            }
            let mut acted = false;
            for pid in &ps {
                let mut t = s.clone();
                if let Some(a) = Monopoly::bot(&mut t, pid) {
                    let before = serde_json::to_string(&t).unwrap();
                    Monopoly::action(&mut t, pid, a.clone());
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
fn bot_buys_a_deed_that_completes_a_set() {
    let mut s = game(2);
    own(&mut s, 0, &[1]);
    s.players[0].cash = 200; // tight, but the set is worth it
    s.players[0].pos = 3;
    s.phase = Phase::Buy { sq: 3 };
    assert!(matches!(Monopoly::bot(&mut s, "a"), Some(Action::Buy)));
    // A loose deed it can't keep a reserve for goes to auction.
    let mut s = game(2);
    for i in 0..40 {
        if ownable(i) {
            s.owner[i] = Some(1);
        }
    }
    s.owner[21] = None;
    s.owner[23] = Some(0);
    s.players[0].cash = 260;
    s.phase = Phase::Buy { sq: 21 };
    assert!(matches!(Monopoly::bot(&mut s, "a"), Some(Action::Decline)));
}

#[test]
fn bot_bids_in_auctions_and_builds_on_sets() {
    let mut s = game(3);
    s.phase = Phase::Auction { sq: 39, bids: vec![None, None, None] };
    let Some(Action::Bid { amount }) = Monopoly::bot(&mut s, "b") else { panic!("no bid") };
    assert!(amount > 0 && amount <= s.players[1].cash);
    // Owner of the light blues with cash builds.
    let mut s = with_light_blues();
    s.phase = Phase::After;
    s.players[0].cash = 1500;
    assert!(matches!(Monopoly::bot(&mut s, "a"), Some(Action::Build { .. })));
}

#[test]
fn bot_pays_debts_by_mortgaging_and_only_then_goes_bankrupt() {
    let mut s = game(2);
    own(&mut s, 0, &[1, 5]);
    s.players[0].cash = 10;
    s.debts.push(Debt { from: 0, to: Some(1), amount: 100, why: "rent".into() });
    s.phase = Phase::Debt;
    assert!(matches!(Monopoly::bot(&mut s, "a"), Some(Action::Mortgage { sq: 1 })));
    s.debts[0].amount = 10_000;
    assert!(matches!(Monopoly::bot(&mut s, "a"), Some(Action::Bankrupt)));
    // b has nothing to do meanwhile.
    assert!(Monopoly::bot(&mut s, "b").is_none());
}

#[test]
fn bot_rejects_bad_offers_and_takes_good_ones() {
    let mut s = game(2);
    own(&mut s, 1, &[39]);
    own(&mut s, 0, &[1]);
    // b is offered Mediterranean for Boardwalk: no.
    s.phase = Phase::Offer { trade: Trade { from: 0, to: 1, give: vec![1], get: vec![39], give_cash: 0, get_cash: 0 }, after: false };
    assert!(matches!(Monopoly::bot(&mut s, "b"), Some(Action::Reject)));
    assert!(Monopoly::bot(&mut s, "a").is_none());
    s.phase = Phase::Offer { trade: Trade { from: 0, to: 1, give: vec![1], get: vec![], give_cash: 300, get_cash: 0 }, after: false };
    assert!(matches!(Monopoly::bot(&mut s, "b"), Some(Action::Accept)));
}
