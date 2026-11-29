use super::*;
use crate::bid::{infer, Hand};
use crate::scoring::{contract_points, score, undertricks};
use couchlink_core::{bot_playout, json_action, json_bot_step, json_private_view, json_public_view, json_setup, players};
use serde_json::{json, Value};
use Strain::{C, D, H, N, S};

fn act(s: &mut State, pid: &str, a: Value) {
    Bridge::action(s, pid, serde_json::from_value(a).unwrap());
}

fn fresh(seed: u64) -> State {
    Bridge::setup(&players(4), seed)
}

/// "AKQ32.K4.Q93.72": spades, hearts, diamonds, clubs ("-" for a void).
fn hand(txt: &str) -> Vec<Card> {
    let suits = [3usize, 2, 1, 0];
    let mut v = vec![];
    for (i, part) in txt.split('.').enumerate() {
        for ch in part.chars() {
            if ch == '-' {
                continue;
            }
            let r = match ch {
                'A' => 14, 'K' => 13, 'Q' => 12, 'J' => 11, 'T' => 10,
                d => d.to_digit(10).expect("rank") as u8,
            };
            v.push(card(suits[i], r));
        }
    }
    sort_hand(&mut v);
    v
}

fn c(txt: &str) -> Card {
    // "SA", "H10" / "HT", "D2"…
    let s = match &txt[..1] { "C" => 0, "D" => 1, "H" => 2, _ => 3 };
    let r = match &txt[1..] { "A" => 14, "K" => 13, "Q" => 12, "J" => 11, "T" | "10" => 10, d => d.parse().unwrap() };
    card(s, r)
}

/// A state in the auction with these hands (N, E, S, W).
fn rig(hands: [&str; 4], dealer: usize) -> State {
    let mut s = fresh(1);
    for i in 0..4 {
        s.hands[i] = hand(hands[i]);
        s.dealt[i] = s.hands[i].clone();
    }
    s.dealer = dealer;
    s.turn = dealer;
    s
}

const DEAL: [&str; 4] = [
    "AKQ32.K4.Q93.732", // N 14 HCP
    "J54.AQ93.K82.QJ5", // E 13
    "T98.J72.AJ5.AK84", // S 13
    "76.T865.T764.T96", // W 0
];

fn pid(s: &State, seat: usize) -> String {
    s.order[seat].clone()
}

fn calls(s: &mut State, list: &[Value]) {
    for a in list {
        let p = pid(s, s.turn);
        let before = s.auction.len();
        act(s, &p, a.clone());
        assert_eq!(s.auction.len(), before + 1, "call {a} was refused");
    }
}

fn b(level: u8, strain: &str) -> Value {
    json!({"type": "bid", "level": level, "strain": strain})
}
fn pass() -> Value {
    json!({"type": "pass"})
}
fn dbl() -> Value {
    json!({"type": "double"})
}
fn rdbl() -> Value {
    json!({"type": "redouble"})
}

// --------------------------------------------------------------- setup

#[test]
fn deals_thirteen_each_from_one_deck() {
    let s = fresh(7);
    assert_eq!(s.order.len(), 4);
    let mut all: Vec<Card> = s.hands.iter().flatten().copied().collect();
    assert!(s.hands.iter().all(|h| h.len() == 13));
    all.sort();
    assert_eq!(all, (0..52).collect::<Vec<_>>());
    assert_eq!(s.phase, Phase::Auction);
    assert_eq!(s.dealer, 0);
    assert_eq!(s.turn, 0, "dealer calls first");
    assert_eq!(s.deal, 1);
}

#[test]
fn card_encoding_and_sorting() {
    assert_eq!(suit(c("SA")), 3);
    assert_eq!(rank(c("SA")), 14);
    assert_eq!(rank(c("C2")), 2);
    let h = hand("A2.K.Q.J");
    // spades, hearts, clubs, diamonds; high first
    assert_eq!(h, vec![c("SA"), c("S2"), c("HK"), c("CJ"), c("DQ")]);
    assert_eq!(hcp(&hand(DEAL[0])), 14);
    assert_eq!(hcp(&hand(DEAL[3])), 0);
}

// -------------------------------------------------------------- auction

#[test]
fn bids_must_go_up() {
    let mut s = rig(DEAL, 0);
    calls(&mut s, &[b(1, "H")]);
    let before = s.auction.len();
    act(&mut s, "b", b(1, "D"));
    act(&mut s, "b", b(1, "H"));
    act(&mut s, "b", b(8, "C"));
    act(&mut s, "b", b(0, "N"));
    assert_eq!(s.auction.len(), before, "lower, equal and impossible bids are refused");
    act(&mut s, "b", b(1, "S"));
    assert_eq!(s.auction.len(), before + 1);
    act(&mut s, "c", b(1, "N"));
    act(&mut s, "d", b(2, "C"));
    act(&mut s, "a", b(7, "N"));
    assert_eq!(s.auction.len(), before + 4);
    // Nothing is higher than 7NT.
    for st in ["C", "D", "H", "S", "N"] {
        assert!(!legal_call(&s.auction, 0, serde_json::from_value(b(7, st)).unwrap()));
    }
}

#[test]
fn out_of_turn_calls_are_ignored() {
    let mut s = rig(DEAL, 0);
    act(&mut s, "b", pass());
    act(&mut s, "c", b(1, "C"));
    assert!(s.auction.is_empty());
    act(&mut s, "zz", pass());
    assert!(s.auction.is_empty());
    act(&mut s, "a", json!({"type": "play", "card": c("SA")}));
    assert!(s.auction.is_empty() && s.hands[0].len() == 13, "no cards during the auction");
}

#[test]
fn double_only_an_opponents_bid() {
    let d = 0;
    let call = |v: Value| -> Call { serde_json::from_value(v).unwrap() };
    let a = vec![];
    assert!(!legal_call(&a, d, Call::Double), "nothing to double");
    let a = vec![call(b(1, "H"))];
    assert!(legal_call(&a, d, Call::Double), "East doubles North");
    let a = vec![call(b(1, "H")), Call::Pass];
    assert!(!legal_call(&a, d, Call::Double), "South may not double partner");
    let a = vec![call(b(1, "H")), Call::Pass, Call::Pass];
    assert!(legal_call(&a, d, Call::Double), "West may double in the pass-out seat");
    let a = vec![call(b(1, "H")), Call::Double];
    assert!(!legal_call(&a, d, Call::Double), "no double of a double");
    assert!(legal_call(&a, d, Call::Redouble), "South may redouble");
    let a = vec![call(b(1, "H")), Call::Double, Call::Pass];
    assert!(!legal_call(&a, d, Call::Redouble), "West is on the doubling side");
    let a = vec![call(b(1, "H")), Call::Double, Call::Pass, Call::Pass];
    assert!(legal_call(&a, d, Call::Redouble), "North may redouble");
    let a = vec![call(b(1, "H")), Call::Double, Call::Redouble];
    assert!(!legal_call(&a, d, Call::Redouble) && !legal_call(&a, d, Call::Double));
    assert!(legal_call(&a, d, call(b(1, "S"))));
    let a = vec![call(b(1, "H")), Call::Double, Call::Redouble, Call::Pass, Call::Pass];
    assert!(!legal_call(&a, d, Call::Double), "a redoubled contract can't be doubled again");
}

#[test]
fn auction_ends_after_three_passes_or_four() {
    let call = |v: Value| -> Call { serde_json::from_value(v).unwrap() };
    assert!(!auction_over(&[Call::Pass, Call::Pass, Call::Pass]));
    assert!(auction_over(&[Call::Pass; 4]));
    let one = call(b(1, "C"));
    assert!(!auction_over(&[one, Call::Pass, Call::Pass]));
    assert!(auction_over(&[one, Call::Pass, Call::Pass, Call::Pass]));
    assert!(auction_over(&[Call::Pass, Call::Pass, Call::Pass, one, Call::Pass, Call::Pass, Call::Pass]));
    assert!(!auction_over(&[one, Call::Double, Call::Pass, Call::Pass]));
    assert!(auction_over(&[one, Call::Double, Call::Pass, Call::Pass, Call::Pass]));
}

#[test]
fn declarer_is_first_of_the_side_to_name_the_strain() {
    let call = |v: Value| -> Call { serde_json::from_value(v).unwrap() };
    // N 1♥, S 4♥: North declares.
    let a = [call(b(1, "H")), Call::Pass, call(b(4, "H")), Call::Pass, Call::Pass, Call::Pass];
    assert_eq!(final_contract(&a, 0), Some(Contract { level: 4, strain: H, dbl: 0, declarer: 0 }));
    // N 1♣, S 1♥, N 2♥, S 4♥: South named hearts first.
    let a = [call(b(1, "C")), Call::Pass, call(b(1, "H")), Call::Pass, call(b(2, "H")), Call::Pass, call(b(4, "H")), Call::Pass, Call::Pass, Call::Pass];
    assert_eq!(final_contract(&a, 0).unwrap().declarer, 2);
    // Opponents' hearts don't count: E 1♥, S 2♥ (cue)… N later 4♥.
    let a = [call(b(1, "H")), call(b(2, "H")), Call::Pass, call(b(4, "H")), Call::Pass, Call::Pass, Call::Pass];
    // dealer East (1): E 1♥, S 2♥, W pass, N 4♥ → South declares (first NS heart bid)
    assert_eq!(final_contract(&a, 1).unwrap().declarer, 2);
    // Doubled, redoubled, and a new bid wipes the double.
    let a = [call(b(1, "S")), Call::Double, Call::Pass, Call::Pass, Call::Pass];
    assert_eq!(final_contract(&a, 0).unwrap().dbl, 1);
    let a = [call(b(1, "S")), Call::Double, Call::Redouble, Call::Pass, Call::Pass, Call::Pass];
    assert_eq!(final_contract(&a, 0).unwrap().dbl, 2);
    let a = [call(b(1, "S")), Call::Double, call(b(2, "S")), Call::Pass, Call::Pass, Call::Pass];
    assert_eq!(final_contract(&a, 0), Some(Contract { level: 2, strain: S, dbl: 0, declarer: 0 }));
    assert_eq!(final_contract(&[Call::Pass; 4], 0), None);
}

#[test]
fn contract_starts_play_with_the_opening_lead_left_of_declarer() {
    let mut s = rig(DEAL, 0);
    calls(&mut s, &[b(1, "S"), pass(), b(2, "S"), pass(), b(4, "S"), pass(), pass(), pass()]);
    assert_eq!(s.phase, Phase::Play);
    let k = s.contract.unwrap();
    assert_eq!((k.level, k.strain, k.declarer, k.dummy()), (4, S, 0, 2));
    assert_eq!(s.turn, 1, "East leads");
    assert_eq!(s.moment.as_ref().unwrap().kind, "contract");
    assert!(!s.dummy_visible());
}

#[test]
fn passed_out_deal_is_redealt_by_the_same_dealer() {
    let mut s = fresh(3);
    let old = s.hands.clone();
    calls(&mut s, &[pass(), pass(), pass(), pass()]);
    assert_eq!(s.phase, Phase::Done);
    assert_eq!(s.moment.as_ref().unwrap().kind, "passout");
    for p in ["a", "b", "c", "d"] {
        act(&mut s, p, json!({"type": "next"}));
    }
    assert_eq!(s.phase, Phase::Auction);
    assert_eq!((s.deal, s.dealer, s.turn), (1, 0, 0));
    assert_ne!(s.hands, old, "fresh cards");
    assert!(s.history.is_empty());
}

#[test]
fn bid_box_reflects_legal_calls() {
    let mut s = rig(DEAL, 0);
    let bx = bid_box(&s.auction, 0);
    assert_eq!(bx, BidBox { min: 0, double: false, redouble: false });
    calls(&mut s, &[b(2, "H")]);
    let bx = bid_box(&s.auction, 0);
    assert_eq!(bx.min, bid_rank(2, S));
    assert!(bx.double && !bx.redouble);
    let v = serde_json::to_value(Bridge::private_view(&s, "b")).unwrap();
    assert_eq!(v["bidbox"]["min"], bid_rank(2, S));
    let v = serde_json::to_value(Bridge::private_view(&s, "a")).unwrap();
    assert!(v["bidbox"].is_null(), "not North's turn");
}

// ----------------------------------------------------------------- play

fn in_play() -> State {
    let mut s = rig(DEAL, 0);
    calls(&mut s, &[b(1, "S"), pass(), b(2, "S"), pass(), b(4, "S"), pass(), pass(), pass()]);
    s
}

#[test]
fn must_follow_suit() {
    let mut s = in_play();
    // East leads the ♣Q.
    act(&mut s, "b", json!({"type": "play", "card": c("CQ")}));
    assert_eq!(s.trick.len(), 1);
    // South is dummy: declarer North plays from it. South has clubs: a heart is refused.
    act(&mut s, "a", json!({"type": "play", "card": c("HJ")}));
    assert_eq!(s.trick.len(), 1, "must follow suit");
    act(&mut s, "c", json!({"type": "play", "card": c("CA")}));
    assert_eq!(s.trick.len(), 1, "dummy's own phone can't play");
    act(&mut s, "a", json!({"type": "play", "card": c("CA")}));
    assert_eq!(s.trick.len(), 2, "declarer plays dummy's card");
    act(&mut s, "d", json!({"type": "play", "card": c("C6")}));
    act(&mut s, "a", json!({"type": "play", "card": c("C2")}));
    assert_eq!(s.tricks.len(), 1);
    assert_eq!(s.tricks[0].winner, 2, "dummy's ace wins");
    assert_eq!(s.won, [1, 0]);
    assert_eq!(s.turn, 2, "dummy leads next, from declarer's phone");
    assert_eq!(s.controller(2), 0);
    assert_eq!(s.trick.len(), 4, "the trick stays on the table until the next lead");
}

#[test]
fn trumps_win_and_void_hands_may_discard() {
    let led = suit(c("H2"));
    assert!(beats(c("S2"), c("HA"), led, Some(3)), "a trump beats the ace");
    assert!(!beats(c("D2"), c("H3"), led, Some(3)), "a discard never wins");
    assert!(!beats(c("S2"), c("HA"), led, None), "no trumps in notrump");
    assert!(beats(c("SK"), c("S2"), led, Some(3)));
    let t = [
        Played { seat: 1, card: c("HK") },
        Played { seat: 2, card: c("HA") },
        Played { seat: 3, card: c("S2") },
        Played { seat: 0, card: c("S3") },
    ];
    assert_eq!(trick_winner(&t, Some(3)).unwrap().seat, 0, "overruff");
    assert_eq!(trick_winner(&t, None).unwrap().seat, 2);
    let hand = vec![c("S2"), c("D5")];
    let cur = [Played { seat: 1, card: c("HK") }];
    assert_eq!(legal_cards(&hand, &cur), hand, "void: anything goes");
    let hand = vec![c("S2"), c("H5")];
    assert_eq!(legal_cards(&hand, &cur), vec![c("H5")]);
}

#[test]
fn dummy_goes_face_up_after_the_opening_lead() {
    let mut s = in_play();
    let v = serde_json::to_value(Bridge::public_view(&s)).unwrap();
    assert!(v["dummy"].is_null());
    assert_eq!(v["dummy_hand"].as_array().unwrap().len(), 0);
    act(&mut s, "b", json!({"type": "play", "card": c("CQ")}));
    let v = serde_json::to_value(Bridge::public_view(&s)).unwrap();
    assert_eq!(v["dummy"], 2);
    let dummy: Vec<Card> = serde_json::from_value(v["dummy_hand"].clone()).unwrap();
    assert_eq!(dummy, s.hands[2]);
    assert_eq!(s.moment.as_ref().unwrap().kind, "lead");
}

#[test]
fn private_views_show_only_your_hand() {
    let mut s = in_play();
    act(&mut s, "b", json!({"type": "play", "card": c("CQ")}));
    let v = serde_json::to_value(Bridge::private_view(&s, "a")).unwrap();
    let mine: Vec<Card> = serde_json::from_value(v["hand"].clone()).unwrap();
    assert_eq!(mine, s.hands[0]);
    assert_eq!(v["my_turn"], true, "declarer plays from dummy");
    assert_eq!(v["from_dummy"], true);
    let legal: Vec<Card> = serde_json::from_value(v["legal"].clone()).unwrap();
    assert!(legal.iter().all(|c| suit(*c) == 0 && s.hands[2].contains(c)), "dummy's clubs");
    assert_eq!(v["role"], "declarer");
    let d = serde_json::to_value(Bridge::private_view(&s, "c")).unwrap();
    assert_eq!(d["role"], "dummy");
    assert_eq!(d["my_turn"], false);
    let e = serde_json::to_value(Bridge::private_view(&s, "d")).unwrap();
    assert_eq!(e["role"], "defender");
    let text = e.to_string();
    for card in &s.hands[0] {
        // North's cards appear nowhere in West's view except as played cards.
        let in_west = serde_json::from_value::<Vec<Card>>(e["hand"].clone()).unwrap().contains(card)
            || serde_json::from_value::<Vec<Card>>(e["dummy_hand"].clone()).unwrap().contains(card);
        assert!(!in_west);
    }
    assert!(!text.contains("\"hands\"") && !text.contains("\"dealt\":["));
    let spect = serde_json::to_value(Bridge::private_view(&s, "zz")).unwrap();
    assert_eq!(spect["spectator"], true);
    assert!(spect.get("hand").is_none());
}

#[test]
fn public_view_leaks_no_hands() {
    let mut s = fresh(11);
    let check = |s: &State| {
        let v = serde_json::to_value(Bridge::public_view(s)).unwrap();
        let text = v.to_string();
        assert!(!text.contains("\"hands\""), "no hands key");
        assert!(!text.contains("\"rng\""), "no deck state");
        if s.phase != Phase::Done {
            assert!(v["dealt"].is_null(), "hands only revealed after the deal");
        }
        // Every card id visible must be a played card or dummy's.
        let mut visible: Vec<Card> = serde_json::from_value(v["dummy_hand"].clone()).unwrap();
        visible.extend(s.tricks.iter().flat_map(|t| t.cards.iter().map(|p| p.card)));
        visible.extend(s.trick.iter().map(|p| p.card));
        let shown: Vec<Card> = serde_json::from_value(v["dummy_hand"].clone()).unwrap();
        for c in shown {
            assert!(s.contract.map_or(false, |k| s.hands[k.dummy()].contains(&c)));
        }
        if let Some(k) = s.contract {
            if s.phase == Phase::Play {
                for seat in (0..4).filter(|x| *x != k.dummy() || !s.dummy_visible()) {
                    for c in &s.hands[seat] {
                        assert!(!visible.contains(c));
                    }
                }
            }
        }
        assert!(v.get("hand").is_none() && v.get("legal").is_none());
    };
    let pids = s.order.clone();
    for _ in 0..400 {
        check(&s);
        if s.phase == Phase::Over {
            break;
        }
        let mut moved = false;
        for p in &pids {
            let json = serde_json::to_string(&s).unwrap();
            if let Some(next) = json_bot_step::<Bridge>(&json, p).unwrap() {
                s = serde_json::from_str(&next).unwrap();
                moved = true;
                break;
            }
        }
        assert!(moved);
    }
}

#[test]
fn hands_are_revealed_when_the_deal_is_over() {
    let mut s = fresh(5);
    let pids = s.order.clone();
    while s.phase != Phase::Done {
        let p = pids[s.controller(s.turn)].clone();
        let a = Bridge::bot(&mut s, &p).unwrap();
        Bridge::action(&mut s, &p, a);
    }
    let v = serde_json::to_value(Bridge::public_view(&s)).unwrap();
    if s.contract.is_some() {
        let dealt: [Vec<Card>; 4] = serde_json::from_value(v["dealt"].clone()).unwrap();
        assert_eq!(dealt, s.dealt);
    }
}

// -------------------------------------------------------------- scoring

#[test]
fn trick_points() {
    assert_eq!(contract_points(1, C, 0), 20);
    assert_eq!(contract_points(3, D, 0), 60);
    assert_eq!(contract_points(2, H, 0), 60);
    assert_eq!(contract_points(4, S, 0), 120);
    assert_eq!(contract_points(1, N, 0), 40);
    assert_eq!(contract_points(3, N, 0), 100);
    assert_eq!(contract_points(7, N, 0), 220);
    assert_eq!(contract_points(2, H, 1), 120);
    assert_eq!(contract_points(1, N, 2), 160);
    assert_eq!(contract_points(5, C, 0), 100);
    assert_eq!(contract_points(4, C, 0), 80);
}

#[test]
fn undertrick_table() {
    // Not vulnerable: undoubled, doubled, redoubled.
    let nv: Vec<(u32, u32, u32)> = (1..=7).map(|d| (undertricks(d, false, 0), undertricks(d, false, 1), undertricks(d, false, 2))).collect();
    assert_eq!(nv, vec![(50, 100, 200), (100, 300, 600), (150, 500, 1000), (200, 800, 1600), (250, 1100, 2200), (300, 1400, 2800), (350, 1700, 3400)]);
    let v: Vec<(u32, u32, u32)> = (1..=7).map(|d| (undertricks(d, true, 0), undertricks(d, true, 1), undertricks(d, true, 2))).collect();
    assert_eq!(v, vec![(100, 200, 400), (200, 500, 1000), (300, 800, 1600), (400, 1100, 2200), (500, 1400, 2800), (600, 1700, 3400), (700, 2000, 4000)]);
    assert_eq!(undertricks(13, true, 1), 3800);
}

/// The whole score of a deal with no part score carried, not deal 4.
fn total(level: u8, s: Strain, dbl: u8, vul: bool, tricks: u8) -> (bool, u32) {
    let (sc, _) = score(level, s, dbl, vul, tricks, 0, false);
    (sc.made, if sc.made { sc.declarer_total() } else { sc.penalty })
}

#[test]
fn deal_scores_match_the_tables() {
    // Games.
    assert_eq!(total(4, S, 0, false, 10), (true, 420));
    assert_eq!(total(4, S, 0, true, 10), (true, 620));
    assert_eq!(total(3, N, 0, false, 9), (true, 400));
    assert_eq!(total(3, N, 0, true, 10), (true, 630));
    assert_eq!(total(5, D, 0, false, 11), (true, 400));
    assert_eq!(total(5, C, 0, true, 12), (true, 620));
    // Part scores (no Chicago bonus off deal 4).
    assert_eq!(total(2, H, 0, false, 8), (true, 60));
    assert_eq!(total(1, N, 0, false, 8), (true, 70));
    assert_eq!(total(3, C, 0, true, 9), (true, 60));
    // Doubled into game, with the insult.
    assert_eq!(total(2, H, 1, false, 8), (true, 470));
    assert_eq!(total(2, H, 1, true, 8), (true, 670));
    assert_eq!(total(1, C, 1, false, 7), (true, 90), "1♣X: 40, insult 50, no game");
    assert_eq!(total(1, C, 1, true, 10), (true, 40 + 600 + 50));
    assert_eq!(total(1, N, 2, false, 7), (true, 160 + 100 + 300), "1NTXX is a game");
    assert_eq!(total(4, S, 1, false, 11), (true, 240 + 100 + 50 + 300));
    assert_eq!(total(4, S, 2, true, 11), (true, 480 + 400 + 100 + 500));
    // Slams.
    assert_eq!(total(6, D, 0, false, 12), (true, 120 + 500 + 300));
    assert_eq!(total(6, S, 0, true, 13), (true, 180 + 30 + 750 + 500));
    assert_eq!(total(7, N, 0, false, 13), (true, 220 + 1000 + 300));
    assert_eq!(total(7, N, 2, true, 13), (true, 880 + 100 + 1500 + 500));
    // Going down.
    assert_eq!(total(4, S, 0, false, 9), (false, 50));
    assert_eq!(total(4, S, 0, true, 7), (false, 300));
    assert_eq!(total(3, N, 1, false, 6), (false, 500));
    assert_eq!(total(3, N, 1, true, 6), (false, 800));
    assert_eq!(total(7, N, 2, true, 0), (false, 7600));
}

#[test]
fn score_breakdown_lines() {
    let (sc, part) = score(4, H, 1, true, 11, 0, false);
    let labels: Vec<&str> = sc.lines.iter().map(|l| l.label.as_str()).collect();
    assert_eq!(labels, ["Contract", "1 overtrick", "Doubled, made", "Game, vulnerable"]);
    assert_eq!(sc.lines.iter().map(|l| l.pts).sum::<u32>(), sc.declarer_total());
    assert!(sc.game);
    assert_eq!(part, 0);
    let (sc, _) = score(3, N, 1, false, 6, 0, false);
    assert_eq!(sc.lines[0].label, "3 down doubled");
    assert_eq!(sc.diff, -3);
}

#[test]
fn chicago_part_scores_carry_and_make_game() {
    // 60 carried + 2♠ (60) = game.
    let (sc, part) = score(2, S, 0, false, 8, 60, false);
    assert!(sc.game);
    assert_eq!(sc.declarer_total(), 60 + 300);
    assert_eq!(part, 0);
    // 40 carried + 1♦ (20): still a part score of 60.
    let (sc, part) = score(1, D, 0, false, 8, 40, false);
    assert!(!sc.game);
    assert_eq!(part, 60);
    assert_eq!(sc.declarer_total(), 40, "1♦+1");
    // On deal 4 a part score that doesn't make game earns 100.
    let (sc, _) = score(2, C, 0, true, 8, 0, true);
    assert_eq!(sc.declarer_total(), 40 + 100);
    let (sc, _) = score(3, N, 0, true, 9, 0, true);
    assert_eq!(sc.declarer_total(), 100 + 500, "a game on deal 4 gets no part-score bonus");
}

#[test]
fn chicago_vulnerability() {
    assert_eq!(vulnerability(1, 0), [false, false]);
    assert_eq!(vulnerability(2, 1), [false, true], "East deals, EW vulnerable");
    assert_eq!(vulnerability(3, 2), [true, false], "South deals, NS vulnerable");
    assert_eq!(vulnerability(4, 3), [true, true]);
}

/// Plays out the current deal with bots.
fn finish_deal(s: &mut State) {
    let pids = s.order.clone();
    while matches!(s.phase, Phase::Auction | Phase::Play) {
        let p = pids[s.controller(s.turn)].clone();
        let a = Bridge::bot(s, &p).unwrap();
        let before = serde_json::to_string(&*s).unwrap();
        Bridge::action(s, &p, a);
        assert_ne!(before, serde_json::to_string(&*s).unwrap(), "bot made a no-op");
    }
}

#[test]
fn game_resets_both_part_scores() {
    let mut s = in_play();
    s.part = [40, 70];
    // Force the result: give declarer every trick.
    s.won = [10, 3];
    s.tricks = (0..13).map(|i| Trick { leader: 1, cards: vec![], winner: if i < 10 { 0 } else { 1 } }).collect();
    s.finish_deal();
    assert_eq!(s.part, [0, 0]);
    let r = &s.history[0];
    assert!(r.made && r.game);
    assert_eq!(r.pts, [420, 0]);
    assert_eq!(s.phase, Phase::Done);
}

#[test]
fn down_scores_for_the_defenders() {
    let mut s = in_play();
    s.won = [8, 5];
    s.finish_deal();
    let r = &s.history[0];
    assert!(!r.made);
    assert_eq!(r.diff, -2);
    assert_eq!(r.pts, [0, 100]);
    assert_eq!(r.to, 1);
    assert_eq!(s.moment.as_ref().unwrap().kind, "result");
}

#[test]
fn four_deals_make_a_chicago_round_then_rematch() {
    let mut s = fresh(21);
    let mut deals = 0;
    for _ in 0..40 {
        finish_deal(&mut s);
        assert_eq!(s.phase, Phase::Done);
        let passed = s.contract.is_none();
        let (deal, dealer) = (s.deal, s.dealer);
        let vul = s.vul();
        assert_eq!(vul, vulnerability(deal, dealer));
        // Next waits for all four.
        for (i, p) in s.order.clone().iter().enumerate() {
            act(&mut s, p, json!({"type": "next"}));
            act(&mut s, p, json!({"type": "next"}));
            if i < 3 {
                assert_eq!(s.phase, Phase::Done);
            }
        }
        if !passed {
            deals += 1;
            if deal == 4 {
                assert_eq!(s.phase, Phase::Over);
                break;
            }
            assert_eq!(s.deal, deal + 1);
            assert_eq!(s.dealer, (dealer + 1) % 4);
        } else {
            assert_eq!((s.deal, s.dealer), (deal, dealer));
        }
    }
    assert_eq!(deals, 4);
    assert_eq!(s.history.len(), 4);
    let t = s.totals();
    assert_eq!(t[0], s.history.iter().map(|r| r.pts[0]).sum::<u32>());
    let ds: Vec<u8> = s.history.iter().map(|r| r.deal).collect();
    assert_eq!(ds, [1, 2, 3, 4]);
    assert_eq!(s.history.iter().map(|r| r.dealer).collect::<Vec<_>>(), [0, 1, 2, 3]);
    act(&mut s, "c", json!({"type": "next"}));
    assert_eq!(s.phase, Phase::Over);
    act(&mut s, "c", json!({"type": "rematch"}));
    assert_eq!(s.phase, Phase::Auction);
    assert_eq!((s.round, s.deal, s.dealer), (2, 1, 0));
    assert_eq!(s.match_total, t);
    assert!(s.history.is_empty());
}

#[test]
fn rematch_only_at_the_end() {
    let mut s = fresh(2);
    act(&mut s, "a", json!({"type": "rematch"}));
    assert_eq!(s.round, 1);
    act(&mut s, "a", json!({"type": "next"}));
    assert!(s.ready.iter().all(|r| !r));
}

// ------------------------------------------------------------- bidding bot

fn bot_call(hands: [&str; 4], dealer: usize, before: &[Value]) -> Call {
    let mut s = rig(hands, dealer);
    calls(&mut s, before);
    bid::choose(&s, s.turn)
}

fn bc(l: u8, s: Strain) -> Call {
    Call::Bid { level: l, strain: s }
}

const X: &str = "AKQ32.K4.Q93.732";

#[test]
fn bot_openings() {
    let o = |h: &str| bot_call([h, X, X, X], 0, &[]);
    assert_eq!(o("AQ3.KJ4.Q932.A72"), bc(1, N), "16 balanced");
    assert_eq!(o("AQ3.KJ4.KQ32.AQ2"), bc(2, N), "21 balanced");
    assert_eq!(o("AK532.K4.Q93.J72"), bc(1, S), "five spades, 13");
    assert_eq!(o("AK53.KQ842.Q9.72"), bc(1, H), "five hearts");
    assert_eq!(o("AK532.KQ842.9.72"), bc(1, S), "5-5 majors: spades");
    assert_eq!(o("AK53.KQ84.92.J72"), bc(1, C), "no five-card major: the longer minor");
}

#[test]
fn bot_openings_more() {
    let o = |h: &str| bot_call([h, X, X, X], 0, &[]);
    assert_eq!(o("AK53.K984.Q92.J7"), bc(1, D), "3♦ 2♣: diamonds");
    assert_eq!(o("AK5.K84.QJ92.J72"), bc(1, D), "4-3 minors, 14 balanced");
    assert_eq!(o("AK5.K84.Q92.J972"), bc(1, C), "4 clubs 3 diamonds: clubs");
    assert_eq!(o("AK.K84.QJ92.J972"), bc(1, D), "4-4 minors: diamonds");
    assert_eq!(o("Q32.K4.J93.Q7632"), Call::Pass, "8 points");
    assert_eq!(o("2.KQJ984.932.732"), bc(2, H), "weak two");
    assert_eq!(o("2.KQJ9842.93.732"), bc(3, H), "preempt");
}

#[test]
fn bot_responses_to_one_of_a_major() {
    let r = |h: &str| bot_call([X, X, h, X], 0, &[b(1, "H"), pass()]);
    assert_eq!(r("432.K32.Q932.J72"), bc(2, H), "simple raise 6–9");
    assert_eq!(r("432.KJ32.A932.Q2"), bc(3, H), "limit raise");
    assert_eq!(r("A32.KJ32.A932.Q2"), bc(4, H), "game raise");
    assert_eq!(r("KJ32.32.Q932.J72"), bc(1, S), "four spades at the one level");
    assert_eq!(r("K32.32.Q932.J972"), bc(1, N), "1NT 6–10");
    assert_eq!(r("K32.32.AQ932.KJ2"), bc(2, D), "two over one with 10+");
    assert_eq!(r("432.32.Q932.J972"), Call::Pass, "too weak");
}

#[test]
fn bot_stayman_and_nt_responses() {
    let r = |h: &str| bot_call([X, X, h, X], 0, &[b(1, "N"), pass()]);
    assert_eq!(r("KJ32.32.Q932.K72"), bc(2, C), "Stayman with a four-card major and 9");
    assert_eq!(r("K32.Q2.Q932.Q972"), bc(2, N), "invite with 9 balanced");
    assert_eq!(r("K32.Q2.Q932.KJ72"), bc(3, N), "game");
    assert_eq!(r("32.QJ8642.932.72"), bc(2, H), "weak takeout");
    assert_eq!(r("32.QJ8642.A32.K2"), bc(4, H), "six hearts and game values");
    assert_eq!(r("432.32.Q932.J972"), Call::Pass);
    // Opener answers Stayman.
    let a = |h: &str| bot_call([h, X, X, X], 0, &[b(1, "N"), pass(), b(2, "C"), pass()]);
    assert_eq!(a("AQ3.KJ4.Q932.A72"), bc(2, D), "no major");
    assert_eq!(a("AQ3.KJ42.Q93.A72"), bc(2, H));
    assert_eq!(a("AQ32.KJ4.Q93.A72"), bc(2, S));
    // Responder raises the major found.
    let f = |h: &str| bot_call([X, X, h, X], 0, &[b(1, "N"), pass(), b(2, "C"), pass(), b(2, "H"), pass()]);
    assert_eq!(f("K2.KJ32.Q932.K72"), bc(4, H));
    assert_eq!(f("KJ32.32.Q932.K72"), bc(2, N), "spades, not hearts, invite");
}

#[test]
fn bot_opener_rebids() {
    let r = |h: &str, resp: Value| bot_call([h, X, X, X], 0, &[b(1, "S"), pass(), resp, pass()]);
    assert_eq!(r("AK532.K4.Q93.J72", b(2, "S")), Call::Pass, "minimum after a raise");
    assert_eq!(r("AK532.AK4.Q93.72", b(2, "S")), bc(3, S), "invite with 17+");
    assert_eq!(r("AKJ32.AK4.KQ32.2", b(2, "S")), bc(4, S), "game with 19+");
    assert_eq!(r("AK532.Q4.Q93.J72", b(3, "S")), Call::Pass, "decline the limit raise with a minimum");
    assert_eq!(r("AK532.K4.KQ3.J72", b(3, "S")), bc(4, S), "accept with extras");
    assert_eq!(r("AK532.K4.Q93.J72", b(1, "N")), Call::Pass, "balanced minimum over 1NT");
}

#[test]
fn bot_competes() {
    // East overcalls North's 1♣ with a good five-card spade suit.
    let r = bot_call([X, "AKJ32.K4.932.732", X, X], 0, &[b(1, "C")]);
    assert_eq!(r, bc(1, S));
    // Takeout double: short in clubs, three in the others, 13.
    let r = bot_call([X, "AQ32.K432.K932.2", X, X], 0, &[b(1, "C")]);
    assert_eq!(r, Call::Double);
    // 1NT overcall: 16 balanced with a club stopper.
    let r = bot_call([X, "AQ3.KJ4.Q932.K72", X, X], 0, &[b(1, "C")]);
    assert_eq!(r, bc(1, N));
    // Advancing the double: South (partner of North? no) — West advances East's double.
    let r = bot_call([X, X, X, "Q8432.32.932.762"], 0, &[b(1, "C"), dbl(), pass()]);
    assert_eq!(r, bc(1, S), "forced to bid: longest unbid suit");
}

#[test]
fn bot_inference_reads_the_system() {
    let call = |v: Value| -> Call { serde_json::from_value(v).unwrap() };
    let a = [call(b(1, "N"))];
    let sh = infer(&a, 0, 0);
    assert_eq!((sh.min, sh.max, sh.nt), (15, 17, true));
    let a = [call(b(1, "S")), Call::Pass, call(b(2, "S"))];
    let sh = infer(&a, 0, 2);
    assert_eq!((sh.min, sh.max, sh.len[3]), (6, 9, 3));
    let sh = infer(&a, 0, 0);
    assert_eq!(sh.len[3], 5);
}

#[test]
fn bots_reach_sensible_contracts() {
    // N: 14 with five spades; S: 13 with three spades → game in spades.
    let mut s = rig(["AKQ32.K4.Q93.732", "J54.AQ93.K82.QJ5", "T98.J72.AJ5.AK84", "76.T865.T764.T96"], 0);
    let pids = s.order.clone();
    while s.phase == Phase::Auction {
        let p = pids[s.turn].clone();
        let a = Bridge::bot(&mut s, &p).unwrap();
        Bridge::action(&mut s, &p, a);
    }
    let k = s.contract.unwrap();
    assert_eq!(k.strain, S);
    assert!(k.level >= 2 && k.level <= 4, "{k:?}");
    // Two balanced hands with 33+: a slam.
    let mut s = rig(["AQ3.KJ4.AQ32.A72", "J54.Q93.T84.QJ53", "K72.AT2.KJ5.KT84", "T986.8765.976.96"], 0);
    while s.phase == Phase::Auction {
        let p = pids[s.turn].clone();
        let a = Bridge::bot(&mut s, &p).unwrap();
        Bridge::action(&mut s, &p, a);
    }
    let k = s.contract.unwrap();
    assert!(k.level >= 6, "{:?} after {:?}", k, s.auction);
}

#[test]
fn bot_calls_ignore_hidden_cards() {
    // Swapping the cards of the other three hands around never changes a
    // bot's call: it only uses its own hand and the auction.
    for seed in 0..30 {
        let mut s = fresh(seed);
        let pids = s.order.clone();
        for _ in 0..6 {
            if s.phase != Phase::Auction {
                break;
            }
            let seat = s.turn;
            let mine = bid::choose(&s, seat);
            let mut t = s.clone();
            let others: Vec<usize> = (0..4).filter(|x| *x != seat).collect();
            let mut pool: Vec<Card> = others.iter().flat_map(|o| t.hands[*o].clone()).collect();
            t.rng.shuffle(&mut pool);
            for (i, o) in others.iter().enumerate() {
                t.hands[*o] = pool[i * 13..i * 13 + 13].to_vec();
            }
            assert_eq!(bid::choose(&t, seat), mine, "seed {seed}");
            let p = pids[seat].clone();
            let a = Bridge::bot(&mut s, &p).unwrap();
            Bridge::action(&mut s, &p, a);
        }
    }
}

#[test]
fn hand_evaluation() {
    let h = Hand::new(&hand("AKQ32.K4.Q93.732"));
    assert_eq!(h.hcp, 14);
    assert_eq!(h.len, [3, 3, 2, 5]);
    assert!(h.balanced);
    assert_eq!(h.length_pts(), 1);
    let h = Hand::new(&hand("AKQ32.-.Q9832.73"));
    assert!(!h.balanced);
    assert_eq!(h.short_pts(3), 3 + 1);
}

// ---------------------------------------------------------------- play bot

/// A state in play with a 4♠ contract by North and these remaining hands.
/// `tricks_done` fake tricks are recorded so it isn't the opening lead.
fn play_state(hands: [&str; 4], strain: Strain, trick: &[(usize, &str)], turn: usize) -> State {
    let mut s = fresh(1);
    for i in 0..4 {
        s.hands[i] = hand(hands[i]);
    }
    s.phase = Phase::Play;
    s.contract = Some(Contract { level: 4, strain, dbl: 0, declarer: 0 });
    s.trick = trick.iter().map(|(seat, cd)| Played { seat: *seat, card: c(cd) }).collect();
    // Every other card was played earlier, so dummy is visible and the
    // bots know where the rest is.
    let gone: Vec<Played> = (0..52)
        .filter(|x| s.hands.iter().all(|h| !h.contains(x)) && s.trick.iter().all(|p| p.card != *x))
        .map(|x| Played { seat: 1, card: x })
        .collect();
    s.tricks = vec![Trick { leader: 1, cards: gone, winner: 0 }];
    s.turn = turn;
    s
}

#[test]
fn second_hand_low_and_cover_an_honour() {
    // East leads ♥4; South (dummy, played by North) is second… use West → North order:
    // West leads ♦4, North (declarer) second: plays low with K-x-x.
    let s = play_state(["2.-.K83.-", "-.-.QJ2.-", "3.-.A76.-", "4.-.T94.-"], S, &[(3, "D4")], 0);
    assert_eq!(play::choose(&s, 0), c("D3"), "second hand low");
    // West leads the ♦Q: North covers with the king.
    let s = play_state(["2.-.K83.-", "-.-.742.-", "3.-.A76.-", "4.-.QJ9.-"], S, &[(3, "DQ")], 0);
    assert_eq!(play::choose(&s, 0), c("DK"), "cover an honour with an honour");
}

#[test]
fn third_hand_high_and_fourth_hand_cheap() {
    // Defenders: East leads ♣5 … use North leads ♣2 (declarer), East second plays low,
    // South (dummy) third… make it a defence: South leads, West second, North third.
    // West leads ♥3, North (declarer) second, East third with K-Q-4: plays the queen.
    let s = play_state(["2.J65.-.-", "3.KQ4.-.-", "4.A72.-.-", "5.983.-.-"], N, &[(3, "H3"), (0, "H5")], 1);
    assert_eq!(play::choose(&s, 1), c("HQ"), "third hand high, cheaper of touching honours");
    // Fourth hand wins as cheaply as possible.
    let s = play_state(["2.AK2.-.-", "3.J54.-.-", "4.Q76.-.-", "5.983.-.-"], N, &[(1, "HJ"), (2, "HQ"), (3, "H3")], 0);
    assert_eq!(play::choose(&s, 0), c("H2"), "partner (dummy) is winning: play low");
    let s = play_state(["2.AK2.-.-", "3.J54.-.-", "4.976.-.-", "5.Q83.-.-"], N, &[(1, "HJ"), (2, "H6"), (3, "HQ")], 0);
    assert_eq!(play::choose(&s, 0), c("HK"), "win cheaply");
}

#[test]
fn ruff_when_void_and_discard_from_weakness() {
    // Spades trump. North void in hearts, opponent winning: ruff low.
    let s = play_state(["Q2.-.AK.32", "K.J54.-.-", "4.976.-.-", "5.Q83.-.QJ"], S, &[(1, "HJ"), (2, "H6"), (3, "HQ")], 0);
    assert_eq!(play::choose(&s, 0), c("S2"));
    // Notrump: no ruffing; discard the low club, keep the ♦AK.
    let s = play_state(["Q2.-.AK.32", "K.J54.-.-", "4.976.-.-", "5.Q83.-.QJ"], N, &[(1, "HJ"), (2, "H6"), (3, "HQ")], 0);
    assert_eq!(play::choose(&s, 0), c("C2"));
}

#[test]
fn declarer_draws_trumps() {
    // North declares in spades with AKQ; the opponents still hold trumps.
    let s = play_state(["AKQ.32.A.-", "J4.QJ.2.-", "32.54.K.-", "65.K6.3.-"], S, &[], 0);
    let card = play::choose(&s, 0);
    assert_eq!(suit(card), 3, "leads a trump");
    assert!(rank(card) >= 12);
}

#[test]
fn defender_opening_leads() {
    // West leads against 4♠ by North… East is LHO of North (declarer 0).
    let mut s = rig(DEAL, 0);
    calls(&mut s, &[b(1, "S"), pass(), b(2, "S"), pass(), b(4, "S"), pass(), pass(), pass()]);
    s.hands[1] = hand("54.KQJ3.K82.QJ53");
    let card = play::choose(&s, 1);
    assert_eq!(card, c("HK"), "top of a sequence");
    s.hands[1] = hand("J54.AQ93.K82.QJ5");
    let card = play::choose(&s, 1);
    assert_eq!(card, c("CQ"), "top of the QJ");
    // Partner's suit.
    let mut s = rig(DEAL, 0);
    calls(&mut s, &[b(1, "S"), pass(), b(2, "S"), b(3, "H"), b(4, "S"), pass(), pass(), pass()]);
    s.hands[1] = hand("J54.Q93.K82.QJ53");
    // West bid hearts: East leads one.
    assert_eq!(suit(play::choose(&s, 1)), 2);
}

#[test]
fn play_bot_ignores_hidden_cards() {
    for seed in 0..15 {
        let mut s = fresh(seed);
        finish_auction(&mut s);
        if s.phase != Phase::Play {
            continue;
        }
        let pids = s.order.clone();
        for _ in 0..20 {
            if s.phase != Phase::Play {
                break;
            }
            let seat = s.turn;
            let ctl = s.controller(seat);
            let k = s.contract.unwrap();
            let mut visible = vec![ctl];
            if ctl == k.declarer || s.dummy_visible() {
                visible.push(k.dummy());
            }
            if seat == k.dummy() {
                visible.push(k.declarer);
            }
            let mine = play::choose(&s, seat);
            let mut t = s.clone();
            let hidden: Vec<usize> = (0..4).filter(|x| !visible.contains(x)).collect();
            let mut pool: Vec<Card> = hidden.iter().flat_map(|o| t.hands[*o].clone()).collect();
            let sizes: Vec<usize> = hidden.iter().map(|o| t.hands[*o].len()).collect();
            if sizes.windows(2).all(|w| w[0] == w[1]) {
                t.rng.shuffle(&mut pool);
                let n = sizes.first().copied().unwrap_or(0);
                for (i, o) in hidden.iter().enumerate() {
                    t.hands[*o] = pool[i * n..i * n + n].to_vec();
                }
                // Only compare when the shuffle keeps the same legal cards for this seat.
                assert_eq!(play::choose(&t, seat), mine, "seed {seed}");
            }
            let a = Bridge::bot(&mut s, &pids[ctl].clone()).unwrap();
            Bridge::action(&mut s, &pids[ctl].clone(), a);
        }
    }
}

fn finish_auction(s: &mut State) {
    let pids = s.order.clone();
    while s.phase == Phase::Auction {
        let p = pids[s.turn].clone();
        let a = Bridge::bot(s, &p).unwrap();
        Bridge::action(s, &p, a);
    }
}

// ------------------------------------------------------------ whole games

#[test]
fn bots_play_whole_chicago_rounds() {
    let mut contracts = 0;
    let mut made = 0;
    let mut slams = 0;
    let mut doubled = 0;
    for seed in 0..40 {
        let mut s = fresh(seed);
        let pids = s.order.clone();
        let steps = bot_playout::<Bridge>(&mut s, &pids, 5000);
        assert_eq!(s.phase, Phase::Over, "seed {seed} after {steps} steps");
        assert_eq!(s.history.len(), 4);
        for r in &s.history {
            contracts += 1;
            made += r.made as u32;
            let k = r.contract.unwrap();
            slams += (k.level >= 6) as u32;
            doubled += (k.dbl > 0) as u32;
            assert!(r.pts[0] == 0 || r.pts[1] == 0);
        }
        assert!(s.hands.iter().all(|h| h.is_empty()), "no fresh deal at the end");
    }
    // Sound bidding makes most contracts.
    assert!(made * 100 / contracts >= 50, "made {made} of {contracts}");
    assert!(slams < contracts / 4, "slams {slams} of {contracts}");
    assert!(doubled < contracts / 3, "doubled {doubled} of {contracts}");
}

#[test]
fn bots_reach_game_often_enough() {
    // Over many deals, bots bid games and make a good share of them.
    let mut games = 0;
    let mut total = 0;
    for seed in 100..160 {
        let mut s = fresh(seed);
        finish_deal(&mut s);
        if let Some(k) = s.contract {
            total += 1;
            let game = match k.strain { N => k.level >= 3, H | S => k.level >= 4, _ => k.level >= 5 };
            games += game as u32;
        }
    }
    assert!(games >= 8 && games * 100 / total.max(1) < 80, "games {games} of {total}");
}

#[test]
fn bot_never_acts_out_of_turn_and_never_no_ops() {
    for seed in 0..10 {
        let mut s = fresh(seed);
        let pids = s.order.clone();
        for _ in 0..800 {
            if s.phase == Phase::Over {
                break;
            }
            let mut acted = false;
            for (seat, p) in pids.iter().enumerate() {
                let json = serde_json::to_string(&s).unwrap();
                let mut probe = s.clone();
                match Bridge::bot(&mut probe, p) {
                    None => {}
                    Some(_) => {
                        let next = json_bot_step::<Bridge>(&json, p).unwrap();
                        assert!(next.is_some(), "seed {seed}: seat {seat} returned a no-op in {:?}", s.phase);
                        s = serde_json::from_str(&next.unwrap()).unwrap();
                        acted = true;
                        break;
                    }
                }
            }
            assert!(acted, "seed {seed}: nobody acts in {:?}", s.phase);
        }
        assert_eq!(s.phase, Phase::Over);
        // Nobody acts at the end.
        for p in &pids {
            assert!(Bridge::bot(&mut s, p).is_none());
        }
    }
}

#[test]
fn dummy_seat_bot_waits_while_declarer_plays() {
    let mut s = in_play();
    act(&mut s, "b", json!({"type": "play", "card": c("CQ")}));
    assert_eq!(s.turn, 2);
    assert!(Bridge::bot(&mut s, "c").is_none(), "dummy never acts");
    assert!(matches!(Bridge::bot(&mut s, "a"), Some(Action::Play { .. })), "declarer plays dummy's card");
}

#[test]
fn json_bridge_round_trip() {
    let st = json_setup::<Bridge>(r#"[{"pid":"a","name":"A","color":"blue"},{"pid":"b"},{"pid":"c"},{"pid":"d","bot":true}]"#, 9).unwrap();
    let st = json_action::<Bridge>(&st, "a", r#"{"type":"bid","level":1,"strain":"N"}"#).unwrap();
    assert!(json_action::<Bridge>(&st, "b", r#"{"type":"nonsense"}"#).is_err());
    let pv: Value = serde_json::from_str(&json_public_view::<Bridge>(&st).unwrap()).unwrap();
    assert_eq!(pv["auction"][0], json!({"type": "bid", "level": 1, "strain": "N"}));
    assert_eq!(pv["turn"], 1);
    let me: Value = serde_json::from_str(&json_private_view::<Bridge>(&st, "b").unwrap()).unwrap();
    assert_eq!(me["my_turn"], true);
    assert_eq!(me["hand"].as_array().unwrap().len(), 13);
    assert_eq!(me["bidbox"]["min"], 5);
    assert_eq!(me["bidbox"]["double"], true);
    let back: State = serde_json::from_str(&st).unwrap();
    assert_eq!(serde_json::to_string(&back).unwrap(), st);
}

#[test]
fn bots_take_over_a_seat_mid_deal() {
    // A human leaves halfway: the same pid is now a bot and carries on.
    let mut s = fresh(31);
    let pids = s.order.clone();
    for _ in 0..30 {
        let p = pids[s.controller(s.turn)].clone();
        let a = Bridge::bot(&mut s, &p).unwrap();
        Bridge::action(&mut s, &p, a);
    }
    let steps = bot_playout::<Bridge>(&mut s, &pids, 5000);
    assert!(steps > 0);
    assert_eq!(s.phase, Phase::Over);
}

#[test]
fn wrong_player_count_does_nothing() {
    let mut s = Bridge::setup(&players(3), 1);
    let p = s.order[0].clone();
    assert!(Bridge::bot(&mut s, &p).is_none());
    act(&mut s, &p, pass());
    assert!(s.auction.is_empty());
}

#[test]
fn doubled_and_redoubled_through_the_phones() {
    let mut s = rig(DEAL, 0);
    calls(&mut s, &[b(1, "S"), dbl(), rdbl(), pass(), pass(), pass()]);
    assert_eq!(s.contract, Some(Contract { level: 1, strain: S, dbl: 2, declarer: 0 }));
    let mut s = rig(DEAL, 0);
    calls(&mut s, &[b(1, "S"), dbl()]);
    act(&mut s, "c", dbl());
    assert_eq!(s.auction.len(), 2, "no double of a double");
    act(&mut s, "c", rdbl());
    assert_eq!(s.auction.len(), 3);
}
