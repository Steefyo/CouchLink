use super::*;
use couchlink_core::{bot_playout, json_action, json_bot_step, json_private_view, json_public_view, json_setup, players};
use serde_json::{json, Value};

use Suit::{Clubs as C, Diamonds as D, Hearts as H, Joker as J, Spades as S};

fn act(s: &mut State, pid: &str, a: Value) {
    CrazyEights::action(s, pid, serde_json::from_value(a).unwrap());
}

fn started(n: usize, seed: u64, rules: &str, single: bool) -> State {
    let mut s = CrazyEights::setup(&players(n), seed);
    act(&mut s, "a", json!({"type": "start", "rules": rules, "single": single}));
    s
}

fn total(s: &State) -> usize {
    s.deck.len() + s.discard.len() + s.seats.values().map(|x| x.hand.len()).sum::<usize>()
}

fn size(rules: Rules, n: usize) -> usize {
    full_deck(rules, deck_count(n)).len()
}

/// A started game with chosen hands, top card and turn. Cards are taken out
/// of a real deck so every card stays accounted for.
fn rigged(rules: Rules, n: usize, hands: &[&[(Suit, u8)]], top: (Suit, u8), turn: usize) -> State {
    let mut s = started(n, 1, if rules == Rules::Pesten { "pesten" } else { "eights" }, false);
    let mut pool = full_deck(rules, deck_count(n));
    let mut take = |su: Suit, r: u8| {
        let i = pool.iter().position(|x| x.s == su && x.r == r).expect("card left in deck");
        pool.remove(i)
    };
    let t = take(top.0, top.1);
    for (i, h) in hands.iter().enumerate() {
        let pid = s.order[i].clone();
        s.seats.get_mut(&pid).unwrap().hand = h.iter().map(|&(su, r)| take(su, r)).collect();
    }
    for i in hands.len()..n {
        let pid = s.order[i].clone();
        s.seats.get_mut(&pid).unwrap().hand = (0..5).map(|_| pool.remove(0)).collect();
    }
    s.discard = vec![t];
    s.suit = if t.is_joker() { None } else { Some(t.s) };
    s.deck = pool;
    s.turn = turn;
    s.dir = 1;
    s.stack = 0;
    s.drawn = None;
    s.again = false;
    s.exposed = None;
    assert_eq!(total(&s), size(rules, n));
    s
}

fn id_of(s: &State, pid: &str, su: Suit, r: u8) -> u8 {
    s.hand(pid).iter().find(|x| x.s == su && x.r == r).unwrap().id
}

fn play(s: &mut State, pid: &str, su: Suit, r: u8) {
    let id = id_of(s, pid, su, r);
    act(s, pid, json!({"type": "play", "card": id}));
}

fn play_named(s: &mut State, pid: &str, su: Suit, r: u8, named: &str) {
    let id = id_of(s, pid, su, r);
    act(s, pid, json!({"type": "play", "card": id, "suit": named}));
}

/// Puts a card on top of the draw pile.
fn stack_deck(s: &mut State, su: Suit, r: u8) {
    let i = s.deck.iter().position(|x| x.s == su && x.r == r).expect("in deck");
    let c = s.deck.remove(i);
    s.deck.push(c);
}

// ------------------------------------------------------------------ setup

#[test]
fn decks_hold_the_right_cards() {
    let d = full_deck(Rules::Eights, 1);
    assert_eq!(d.len(), 52);
    for su in SUITS {
        assert_eq!(d.iter().filter(|c| c.s == su).count(), 13);
    }
    let p = full_deck(Rules::Pesten, 1);
    assert_eq!(p.len(), 54);
    assert_eq!(p.iter().filter(|c| c.is_joker()).count(), 2);
    assert_eq!(full_deck(Rules::Pesten, 2).len(), 108);
    assert_eq!(full_deck(Rules::Eights, 2).len(), 104);
    let ids: std::collections::BTreeSet<u8> = full_deck(Rules::Pesten, 2).iter().map(|c| c.id).collect();
    assert_eq!(ids.len(), 108, "ids are unique");
    assert_eq!(deck_count(5), 1);
    assert_eq!(deck_count(6), 2);
}

#[test]
fn first_seat_picks_the_rules_then_cards_are_dealt() {
    let mut s = CrazyEights::setup(&players(3), 4);
    assert_eq!(s.phase, Phase::Setup);
    act(&mut s, "b", json!({"type": "start", "rules": "pesten", "single": false}));
    assert_eq!(s.phase, Phase::Setup, "only the first seat chooses");
    act(&mut s, "a", json!({"type": "draw"}));
    assert_eq!(s.phase, Phase::Setup);
    act(&mut s, "a", json!({"type": "start", "rules": "pesten", "single": true}));
    assert_eq!(s.phase, Phase::Play);
    assert_eq!(s.rules, Rules::Pesten);
    assert_eq!(s.single, Some(true));
    for p in &s.order {
        assert_eq!(s.hand(p).len(), 7);
    }
    assert_eq!(s.current(), "a", "left of the dealer starts");
    assert_eq!(total(&s), 54);
}

#[test]
fn hand_sizes_and_decks_per_player_count() {
    for n in 2..=8 {
        for rules in ["eights", "pesten"] {
            let s = started(n, n as u64, rules, false);
            let k = hand_size(s.rules, n);
            for p in &s.order {
                assert_eq!(s.hand(p).len(), k);
            }
            assert_eq!(total(&s), size(s.rules, n));
            assert!(!s.top().special(s.rules), "no special card starts the pile");
        }
    }
    assert_eq!(hand_size(Rules::Eights, 2), 7);
    assert_eq!(hand_size(Rules::Eights, 3), 5);
    assert_eq!(hand_size(Rules::Pesten, 4), 7);
    assert_eq!(hand_size(Rules::Pesten, 5), 5);
}

#[test]
fn draw_until_only_counts_for_crazy_eights() {
    let mut s = CrazyEights::setup(&players(2), 1);
    act(&mut s, "a", json!({"type": "start", "rules": "pesten", "single": false, "until": true}));
    assert!(!s.until);
    let mut s = CrazyEights::setup(&players(2), 1);
    act(&mut s, "a", json!({"type": "start", "rules": "eights", "single": false, "until": true}));
    assert!(s.until);
}

#[test]
fn a_single_player_cannot_start() {
    let mut s = CrazyEights::setup(&players(1), 1);
    act(&mut s, "a", json!({"type": "start", "rules": "eights", "single": true}));
    assert_eq!(s.phase, Phase::Setup);
    assert!(CrazyEights::bot(&mut s, "a").is_none());
}

// ----------------------------------------------------------- crazy eights

#[test]
fn match_suit_or_rank_and_eights_fit_anything() {
    let s = rigged(Rules::Eights, 2, &[&[(H, 4), (S, 9), (C, 8), (D, 13)], &[(S, 2)]], (S, 4), 0);
    let lit = s.playable("a");
    assert!(lit.contains(&id_of(&s, "a", H, 4)), "same rank");
    assert!(lit.contains(&id_of(&s, "a", S, 9)), "same suit");
    assert!(lit.contains(&id_of(&s, "a", C, 8)), "an eight");
    assert!(!lit.contains(&id_of(&s, "a", D, 13)));
    assert!(s.playable("b").is_empty(), "not b's turn");
}

#[test]
fn an_eight_names_the_suit() {
    let mut s = rigged(Rules::Eights, 2, &[&[(C, 8), (D, 5)], &[(H, 2), (S, 3)]], (S, 4), 0);
    play(&mut s, "a", C, 8);
    assert_eq!(s.current(), "a", "an eight needs a suit");
    assert_eq!(s.hand("a").len(), 2);
    play_named(&mut s, "a", C, 8, "hearts");
    assert_eq!(s.suit, Some(H));
    assert_eq!(s.current(), "b");
    assert_eq!(s.log.last().unwrap().suit, Some(H));
    assert!(s.playable("b").contains(&id_of(&s, "b", H, 2)));
    assert!(!s.playable("b").contains(&id_of(&s, "b", S, 3)));
}

#[test]
fn turns_pass_round_the_table_and_wrong_moves_change_nothing() {
    let mut s = rigged(Rules::Eights, 3, &[&[(S, 5), (D, 9)], &[(S, 6), (D, 2)], &[(S, 7), (C, 2)]], (S, 4), 0);
    let before = serde_json::to_string(&s).unwrap();
    play(&mut s, "b", S, 6);
    let d9 = id_of(&s, "a", D, 9);
    act(&mut s, "a", json!({"type": "play", "card": d9}));
    act(&mut s, "a", json!({"type": "take"}));
    act(&mut s, "a", json!({"type": "keep"}));
    act(&mut s, "a", json!({"type": "last"}));
    act(&mut s, "z", json!({"type": "draw"}));
    assert_eq!(serde_json::to_string(&s).unwrap(), before);
    play(&mut s, "a", S, 5);
    assert_eq!(s.current(), "b");
    play(&mut s, "b", S, 6);
    assert_eq!(s.current(), "c");
}

#[test]
fn draw_one_ends_the_turn_unless_it_fits() {
    let mut s = rigged(Rules::Eights, 2, &[&[(D, 9), (D, 10)], &[(S, 2)]], (S, 4), 0);
    stack_deck(&mut s, C, 13);
    act(&mut s, "a", json!({"type": "draw"}));
    assert_eq!(s.hand("a").len(), 3);
    assert_eq!(s.current(), "b", "a king of clubs doesn't fit");

    let mut s = rigged(Rules::Eights, 2, &[&[(D, 9)], &[(S, 2)]], (S, 4), 0);
    stack_deck(&mut s, S, 12);
    act(&mut s, "a", json!({"type": "draw"}));
    assert_eq!(s.current(), "a");
    assert_eq!(s.drawn, Some(id_of(&s, "a", S, 12)));
    assert_eq!(s.playable("a"), vec![id_of(&s, "a", S, 12)]);
    act(&mut s, "a", json!({"type": "draw"}));
    assert_eq!(s.hand("a").len(), 2, "only one draw");
    act(&mut s, "a", json!({"type": "keep"}));
    assert_eq!(s.current(), "b");
}

#[test]
fn draw_until_keeps_drawing_until_a_card_fits() {
    let mut s = rigged(Rules::Eights, 2, &[&[(D, 9)], &[(S, 2)]], (S, 4), 0);
    s.until = true;
    stack_deck(&mut s, S, 12);
    stack_deck(&mut s, C, 13);
    stack_deck(&mut s, D, 3);
    act(&mut s, "a", json!({"type": "draw"}));
    assert_eq!(s.current(), "a");
    act(&mut s, "a", json!({"type": "draw"}));
    assert_eq!(s.current(), "a");
    assert!(s.drawn.is_none());
    act(&mut s, "a", json!({"type": "draw"}));
    assert_eq!(s.drawn, Some(id_of(&s, "a", S, 12)));
    assert_eq!(s.hand("a").len(), 4);
    let m = s.log.last().unwrap();
    assert_eq!((m.kind.as_str(), m.n), ("draw", 3), "one growing log entry");
    play(&mut s, "a", S, 12);
    assert_eq!(s.current(), "b");
}

#[test]
fn the_discard_pile_is_reshuffled_when_the_deck_runs_out() {
    let mut s = rigged(Rules::Eights, 2, &[&[(D, 9)], &[(S, 2)]], (S, 4), 0);
    let mut rest = std::mem::take(&mut s.deck);
    let top = s.discard.pop().unwrap();
    s.discard = rest.drain(..5).collect();
    s.discard.push(top);
    // The rest leaves the game for this test: give it to b.
    s.seats.get_mut("b").unwrap().hand.extend(rest);
    act(&mut s, "a", json!({"type": "draw"}));
    assert_eq!(s.discard.len(), 1);
    assert_eq!(s.deck.len(), 4);
    assert!(s.log.iter().any(|m| m.kind == "reshuffle"));
}

#[test]
fn nobody_able_to_draw_or_play_blocks_the_round() {
    let mut s = rigged(Rules::Eights, 2, &[&[(D, 9), (D, 13)], &[(D, 2)]], (S, 4), 0);
    s.deck.clear();
    act(&mut s, "a", json!({"type": "draw"}));
    assert_eq!(s.current(), "b");
    assert_eq!(s.log.last().unwrap().kind, "pass");
    act(&mut s, "b", json!({"type": "draw"}));
    assert_eq!(s.phase, Phase::Round);
    let r = s.result.as_ref().unwrap();
    assert!(r.blocked);
    assert_eq!(r.winner, "b", "fewest points");
    assert_eq!(r.points, 19);
}

#[test]
fn crazy_eights_scoring() {
    let c = |s, r| Card { id: 0, s, r };
    assert_eq!(c(H, 8).points(Rules::Eights), 50);
    assert_eq!(c(H, 13).points(Rules::Eights), 10);
    assert_eq!(c(H, 11).points(Rules::Eights), 10);
    assert_eq!(c(H, 1).points(Rules::Eights), 1);
    assert_eq!(c(H, 7).points(Rules::Eights), 7);
    assert_eq!(c(H, 11).points(Rules::Pesten), 20);
    assert_eq!(c(H, 8).points(Rules::Pesten), 8);
    assert_eq!(c(J, 0).points(Rules::Pesten), 50);
}

#[test]
fn the_winner_scores_the_other_hands() {
    let mut s = rigged(Rules::Eights, 3, &[&[(S, 9)], &[(C, 8), (H, 13), (D, 3)], &[(H, 1), (D, 10)]], (S, 4), 0);
    play(&mut s, "a", S, 9);
    assert_eq!(s.phase, Phase::Round);
    let r = s.result.clone().unwrap();
    assert_eq!(r.winner, "a");
    assert_eq!(r.points, 50 + 10 + 3 + 1 + 10);
    assert_eq!(s.seats["a"].score, 74);
    assert_eq!(r.hands["b"].len(), 3);
    // Everyone taps Next; the deal passes on.
    let dealer = s.dealer;
    for p in ["a", "b"] {
        act(&mut s, p, json!({"type": "next"}));
    }
    assert_eq!(s.phase, Phase::Round);
    act(&mut s, "c", json!({"type": "next"}));
    assert_eq!(s.phase, Phase::Play);
    assert_eq!(s.dealer, (dealer + 1) % 3);
    assert_eq!(s.round, 2);
    assert_eq!(s.seats["a"].score, 74);
}

#[test]
fn reaching_100_ends_the_game() {
    let mut s = rigged(Rules::Eights, 2, &[&[(S, 9)], &[(C, 8), (H, 8)]], (S, 4), 0);
    play(&mut s, "a", S, 9);
    assert_eq!(s.phase, Phase::Over);
    assert_eq!(s.winner.as_deref(), Some("a"));
    act(&mut s, "b", json!({"type": "rematch"}));
    assert_eq!(s.phase, Phase::Play);
    assert_eq!(s.seats["a"].score, 0);
    assert_eq!(s.rules, Rules::Eights);
}

#[test]
fn single_round_ends_the_game_and_the_first_seat_can_change_rules() {
    let mut s = rigged(Rules::Eights, 2, &[&[(S, 9)], &[(D, 3)]], (S, 4), 0);
    s.single = Some(true);
    play(&mut s, "a", S, 9);
    assert_eq!(s.phase, Phase::Over);
    act(&mut s, "b", json!({"type": "rules"}));
    assert_eq!(s.phase, Phase::Over, "only the first seat");
    act(&mut s, "a", json!({"type": "rules"}));
    assert_eq!(s.phase, Phase::Setup);
    act(&mut s, "a", json!({"type": "start", "rules": "pesten", "single": false}));
    assert_eq!(s.rules, Rules::Pesten);
    assert_eq!(total(&s), 54);
}

// ----------------------------------------------------------------- pesten

#[test]
fn pesten_jacks_and_jokers_are_wild() {
    let s = rigged(Rules::Pesten, 2, &[&[(C, 11), (J, 0), (D, 8), (S, 9)], &[(S, 2)]], (H, 4), 0);
    let lit = s.playable("a");
    assert!(lit.contains(&id_of(&s, "a", C, 11)));
    assert!(lit.contains(&id_of(&s, "a", J, 0)));
    assert!(!lit.contains(&id_of(&s, "a", D, 8)), "an eight is not wild in Pesten");
    assert!(!lit.contains(&id_of(&s, "a", S, 9)));
}

#[test]
fn twos_stack_and_the_taker_draws_the_lot() {
    let mut s = rigged(Rules::Pesten, 3, &[&[(H, 2), (D, 9)], &[(C, 2), (S, 9)], &[(D, 5), (C, 6)]], (H, 4), 0);
    play(&mut s, "a", H, 2);
    assert_eq!(s.stack, 2);
    assert_eq!(s.current(), "b");
    assert_eq!(s.playable("b"), vec![id_of(&s, "b", C, 2)], "only a draw card stacks");
    act(&mut s, "b", json!({"type": "draw"}));
    assert_eq!(s.hand("b").len(), 2, "no plain draw under a stack");
    let buzz = s.seats["c"].buzz;
    play(&mut s, "b", C, 2);
    assert_eq!(s.stack, 4);
    assert_eq!(s.current(), "c");
    assert!(s.seats["c"].buzz > buzz, "the target's phone buzzes");
    assert!(s.playable("c").is_empty());
    act(&mut s, "c", json!({"type": "take"}));
    assert_eq!(s.hand("c").len(), 6);
    assert_eq!(s.stack, 0);
    assert_eq!(s.current(), "a", "taking ends the turn");
    assert_eq!(s.log.last().unwrap().kind, "take");
}

#[test]
fn a_joker_adds_five_and_then_anything_goes() {
    let mut s = rigged(Rules::Pesten, 2, &[&[(H, 2), (D, 9)], &[(J, 0), (S, 9)]], (H, 4), 0);
    play(&mut s, "a", H, 2);
    play(&mut s, "b", J, 0);
    assert_eq!(s.stack, 7);
    assert_eq!(s.current(), "a");
    act(&mut s, "a", json!({"type": "take"}));
    assert_eq!(s.hand("a").len(), 8);
    assert_eq!(s.suit, None);
    assert_eq!(s.playable("b"), vec![id_of(&s, "b", S, 9)], "anything goes after a joker");
}

#[test]
fn a_jack_cannot_dodge_a_stack() {
    let mut s = rigged(Rules::Pesten, 2, &[&[(H, 2), (D, 9)], &[(C, 11), (S, 9)]], (H, 4), 0);
    play(&mut s, "a", H, 2);
    assert!(s.playable("b").is_empty());
    let id = id_of(&s, "b", C, 11);
    act(&mut s, "b", json!({"type": "play", "card": id, "suit": "clubs"}));
    assert_eq!(s.hand("b").len(), 2);
}

#[test]
fn a_jack_names_the_suit() {
    let mut s = rigged(Rules::Pesten, 2, &[&[(C, 11), (D, 9)], &[(S, 9)]], (H, 4), 0);
    play_named(&mut s, "a", C, 11, "diamonds");
    assert_eq!(s.suit, Some(D));
    assert_eq!(s.current(), "b");
}

#[test]
fn a_seven_plays_again() {
    let mut s = rigged(Rules::Pesten, 3, &[&[(H, 7), (H, 9), (C, 3)], &[(S, 9)], &[(S, 10)]], (H, 4), 0);
    play(&mut s, "a", H, 7);
    assert_eq!(s.current(), "a");
    assert!(s.again);
    assert_eq!(s.log.last().unwrap().kind, "again");
    play(&mut s, "a", H, 9);
    assert_eq!(s.current(), "b");
    assert!(!s.again);
    // Playing again with nothing that fits: draw one.
    let mut s = rigged(Rules::Pesten, 2, &[&[(H, 7), (C, 3)], &[(S, 9)]], (H, 4), 0);
    play(&mut s, "a", H, 7);
    stack_deck(&mut s, D, 13);
    act(&mut s, "a", json!({"type": "draw"}));
    assert_eq!(s.current(), "b");
}

#[test]
fn an_eight_skips_and_an_ace_reverses() {
    let mut s = rigged(Rules::Pesten, 3, &[&[(H, 8), (C, 3)], &[(S, 9)], &[(S, 10)]], (H, 4), 0);
    play(&mut s, "a", H, 8);
    assert_eq!(s.current(), "c");
    assert_eq!(s.log.last().unwrap().target.as_deref(), Some("b"));

    let mut s = rigged(Rules::Pesten, 3, &[&[(H, 1), (C, 3)], &[(S, 9)], &[(S, 10)]], (H, 4), 0);
    play(&mut s, "a", H, 1);
    assert_eq!(s.dir, -1);
    assert_eq!(s.current(), "c");
}

#[test]
fn last_card_can_be_called_or_caught() {
    // Called in time: safe.
    let mut s = rigged(Rules::Pesten, 3, &[&[(H, 5), (C, 3)], &[(S, 9)], &[(S, 10)]], (H, 4), 0);
    assert!(s.can_last("a"));
    act(&mut s, "a", json!({"type": "last"}));
    assert!(s.seats["a"].called);
    play(&mut s, "a", H, 5);
    assert!(s.catchable("b").is_none());
    assert!(CrazyEights::public_view(&s).players["a"].last);

    // Forgotten: anyone else can catch until the next player acts.
    let mut s = rigged(Rules::Pesten, 3, &[&[(H, 5), (C, 3)], &[(S, 9)], &[(S, 10)]], (H, 4), 0);
    play(&mut s, "a", H, 5);
    assert_eq!(s.catchable("c").as_deref(), Some("a"));
    assert!(s.catchable("a").is_none());
    act(&mut s, "c", json!({"type": "catch"}));
    assert_eq!(s.hand("a").len(), 3);
    assert_eq!(s.log.last().unwrap().kind, "catch");

    // A late call still counts.
    let mut s = rigged(Rules::Pesten, 3, &[&[(H, 5), (C, 3)], &[(S, 9)], &[(S, 10)]], (H, 4), 0);
    play(&mut s, "a", H, 5);
    act(&mut s, "a", json!({"type": "last"}));
    assert!(s.catchable("b").is_none());

    // The window closes when the next player acts.
    let mut s = rigged(Rules::Pesten, 3, &[&[(H, 5), (C, 3)], &[(H, 9), (D, 1), (D, 4)], &[(S, 10)]], (H, 4), 0);
    play(&mut s, "a", H, 5);
    play(&mut s, "b", H, 9);
    assert!(s.catchable("c").is_none());

    // No last card in Crazy Eights.
    let s = rigged(Rules::Eights, 2, &[&[(H, 5), (C, 3)], &[(S, 9)]], (H, 4), 0);
    assert!(!s.can_last("a"));
}

#[test]
fn a_final_draw_card_still_lands() {
    let mut s = rigged(Rules::Pesten, 2, &[&[(H, 2)], &[(S, 9)]], (H, 4), 0);
    s.seats.get_mut("a").unwrap().called = true;
    play(&mut s, "a", H, 2);
    assert_ne!(s.phase, Phase::Play);
    assert_eq!(s.result.as_ref().unwrap().hands["b"].len(), 3);
    let r = s.result.as_ref().unwrap();
    assert_eq!(r.points, hand_points(&r.hands["b"], Rules::Pesten));
}

// ------------------------------------------------------------------- bots

fn bot_game(n: usize, seed: u64, rules: &str, single: bool) -> State {
    let mut s = started(n, seed, rules, single);
    let pids = s.order.clone();
    // Several rounds; the game ends with someone over 100 or after one round.
    for _ in 0..20 {
        bot_playout::<CrazyEights>(&mut s, &pids, 20_000);
        if s.phase == Phase::Over {
            break;
        }
    }
    s
}

#[test]
fn bots_play_whole_games() {
    for rules in ["eights", "pesten"] {
        for n in 2..=8 {
            for seed in 0..4 {
                let s = bot_game(n, seed * 31 + n as u64, rules, false);
                assert_eq!(s.phase, Phase::Over, "{rules} {n} players seed {seed}");
                let w = s.winner.clone().unwrap();
                assert!(s.seats[&w].score >= GOAL);
                assert_eq!(total(&s), size(s.rules, n));
            }
        }
    }
}

#[test]
fn bots_finish_single_rounds_with_draw_until() {
    for seed in 0..10 {
        let mut s = CrazyEights::setup(&players(4), seed);
        act(&mut s, "a", json!({"type": "start", "rules": "eights", "single": true, "until": true}));
        let pids = s.order.clone();
        bot_playout::<CrazyEights>(&mut s, &pids, 20_000);
        assert_eq!(s.phase, Phase::Over);
    }
}

#[test]
fn an_all_bot_table_starts_by_itself() {
    let mut s = CrazyEights::setup(&players(3), 9);
    assert!(CrazyEights::bot(&mut s, "b").is_none());
    let pids = s.order.clone();
    bot_playout::<CrazyEights>(&mut s, &pids, 50_000);
    assert_ne!(s.phase, Phase::Setup);
    assert!(s.round >= 1);
}

#[test]
fn bot_never_returns_a_no_op() {
    for rules in ["eights", "pesten"] {
        for seed in 0..12 {
            let mut s = started(2 + seed as usize % 7, seed, rules, false);
            for _ in 0..3000 {
                if s.phase == Phase::Over {
                    break;
                }
                let mut acted = false;
                for p in s.order.clone() {
                    let before = serde_json::to_string(&s).unwrap();
                    let Some(a) = CrazyEights::bot(&mut s, &p) else { continue };
                    let mid = serde_json::to_string(&s).unwrap();
                    CrazyEights::action(&mut s, &p, a.clone());
                    let after = serde_json::to_string(&s).unwrap();
                    assert_ne!(mid, after, "{rules} seed {seed}: {p} returned a no-op {a:?}");
                    let _ = before;
                    acted = true;
                }
                assert!(acted, "someone always acts");
            }
        }
    }
}

#[test]
fn bot_stacks_a_draw_card_rather_than_take() {
    let mut s = rigged(Rules::Pesten, 2, &[&[(H, 2), (D, 9), (D, 10)], &[(J, 0), (C, 2), (S, 9)]], (H, 4), 0);
    play(&mut s, "a", H, 2);
    match CrazyEights::bot(&mut s, "b") {
        Some(Action::Play { card, .. }) => assert_eq!(card, id_of(&s, "b", C, 2), "the cheaper 2 before the joker"),
        a => panic!("expected a play, got {a:?}"),
    }
    let mut s = rigged(Rules::Pesten, 2, &[&[(H, 2), (D, 9), (D, 10)], &[(S, 9)]], (H, 4), 0);
    play(&mut s, "a", H, 2);
    assert!(matches!(CrazyEights::bot(&mut s, "b"), Some(Action::Take)));
}

#[test]
fn bot_keeps_its_wild_and_names_its_best_suit() {
    for seed in 0..10 {
        let mut s = rigged(Rules::Eights, 2, &[&[(C, 8), (S, 9), (D, 2), (D, 3), (D, 5)], &[(S, 2), (S, 3), (S, 5)]], (S, 4), 0);
        s.rng = Rng::new(seed);
        match CrazyEights::bot(&mut s, "a") {
            Some(Action::Play { card, .. }) => assert_eq!(card, id_of(&s, "a", S, 9), "keeps the eight"),
            a => panic!("{a:?}"),
        }
        let mut s = rigged(Rules::Eights, 2, &[&[(C, 8), (D, 2), (D, 3), (D, 5)], &[(S, 2), (S, 3), (S, 5)]], (S, 4), 0);
        s.rng = Rng::new(seed);
        match CrazyEights::bot(&mut s, "a") {
            Some(Action::Play { card, suit }) => {
                assert_eq!(card, id_of(&s, "a", C, 8));
                assert_eq!(suit, Some(D));
            }
            a => panic!("{a:?}"),
        }
    }
}

#[test]
fn bot_draws_when_nothing_fits_and_waits_its_turn() {
    let mut s = rigged(Rules::Eights, 2, &[&[(D, 9)], &[(D, 3)]], (S, 4), 0);
    assert!(matches!(CrazyEights::bot(&mut s, "a"), Some(Action::Draw)));
    assert!(CrazyEights::bot(&mut s, "b").is_none());
}

#[test]
fn bots_call_and_catch_last_card() {
    let mut called = 0;
    let mut caught = 0;
    for seed in 0..40 {
        let mut s = rigged(Rules::Pesten, 3, &[&[(H, 5), (C, 3)], &[(S, 9)], &[(S, 10)]], (H, 4), 0);
        s.rng = Rng::new(seed);
        let a = CrazyEights::bot(&mut s, "a").unwrap();
        CrazyEights::action(&mut s, "a", a.clone());
        if matches!(a, Action::Last) {
            called += 1;
            continue;
        }
        if s.catchable("b").is_some() {
            for _ in 0..10 {
                if let Some(Action::Catch) = CrazyEights::bot(&mut s, "b") {
                    caught += 1;
                    break;
                }
            }
        }
    }
    assert!(called > 20, "usually in time ({called})");
    assert!(caught > 0, "and others catch a forgotten call");
}

#[test]
fn first_bot_picks_the_rules() {
    let mut s = CrazyEights::setup(&players(2), 3);
    let a = CrazyEights::bot(&mut s, "a").unwrap();
    CrazyEights::action(&mut s, "a", a);
    assert_eq!(s.phase, Phase::Play);
    assert_eq!(s.single, Some(false));
}

// ------------------------------------------------------------- json/views

#[test]
fn json_bridge_round_trip() {
    let st = json_setup::<CrazyEights>(&serde_json::to_string(&players(3)).unwrap(), 5).unwrap();
    let st = json_action::<CrazyEights>(&st, "a", r#"{"type":"start","rules":"pesten","single":false}"#).unwrap();
    let s: State = serde_json::from_str(&st).unwrap();
    assert_eq!(s.phase, Phase::Play);
    assert!(json_action::<CrazyEights>(&st, "a", r#"{"type":"nonsense"}"#).is_err());
    let again: State = serde_json::from_str(&serde_json::to_string(&s).unwrap()).unwrap();
    assert_eq!(serde_json::to_string(&again).unwrap(), st);
    let next = json_bot_step::<CrazyEights>(&st, s.current()).unwrap();
    assert!(next.is_some(), "the bot moves");
    assert!(json_bot_step::<CrazyEights>(&st, "zz").unwrap().is_none());
    let pv: Value = serde_json::from_str(&json_public_view::<CrazyEights>(&st).unwrap()).unwrap();
    assert_eq!(pv["rules"], "pesten");
    assert_eq!(pv["deck"].as_u64().unwrap() as usize, s.deck.len());
    let me: Value = serde_json::from_str(&json_private_view::<CrazyEights>(&st, "b").unwrap()).unwrap();
    assert_eq!(me["hand"].as_array().unwrap().len(), s.hand("b").len());
    let spec: Value = serde_json::from_str(&json_private_view::<CrazyEights>(&st, "zz").unwrap()).unwrap();
    assert_eq!(spec["spectator"], true);
    assert!(spec.get("hand").is_none());
}

fn collect_ids(v: &Value, out: &mut Vec<u64>) {
    match v {
        Value::Object(m) => {
            if let (Some(id), Some(_), Some(_)) = (m.get("id"), m.get("s"), m.get("r")) {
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
    for rules in ["eights", "pesten"] {
        for seed in 0..20 {
            let mut s = started(4, seed, rules, false);
            for _ in 0..(seed as usize * 7 % 40) {
                if s.phase != Phase::Play {
                    break;
                }
                for p in s.order.clone() {
                    if let Some(a) = CrazyEights::bot(&mut s, &p) {
                        CrazyEights::action(&mut s, &p, a);
                    }
                }
            }
            if s.phase != Phase::Play {
                continue;
            }
            let v = serde_json::to_value(CrazyEights::public_view(&s)).unwrap();
            let text = v.to_string();
            assert!(!text.contains("\"hand\""), "no hands");
            assert!(v["deck"].is_number(), "deck is a count");
            assert!(v["discard"].is_number(), "discard is a count");
            assert!(v.get("drawn").is_none(), "the drawn card stays secret");
            let mut public_ids: Vec<u64> = s.log.iter().filter_map(|m| m.card.map(|c| c.id as u64)).collect();
            public_ids.push(s.top().id as u64);
            let mut ids = vec![];
            collect_ids(&v, &mut ids);
            for id in ids {
                assert!(public_ids.contains(&id), "{rules} seed {seed}: card {id} leaked");
            }
            // A phone sees its own hand only.
            let me = serde_json::to_value(CrazyEights::private_view(&s, "a")).unwrap();
            assert_eq!(me["hand"].as_array().unwrap().len(), s.hand("a").len());
            let mut ids = vec![];
            collect_ids(&me, &mut ids);
            for c in s.hand("b") {
                assert!(!ids.contains(&(c.id as u64)) || public_ids.contains(&(c.id as u64)));
            }
        }
    }
}

#[test]
fn phone_views_carry_what_the_buttons_need() {
    let mut s = rigged(Rules::Pesten, 2, &[&[(H, 2), (D, 9)], &[(C, 2), (S, 9)]], (H, 4), 0);
    let a = CrazyEights::private_view(&s, "a");
    let m = a.mine.unwrap();
    assert!(m.my_turn && m.can_draw && !m.can_take && m.can_last);
    play(&mut s, "a", H, 2);
    let b = CrazyEights::private_view(&s, "b").mine.unwrap();
    assert!(b.can_take && !b.can_draw);
    assert_eq!(b.playable, vec![id_of(&s, "b", C, 2)]);
    let s = CrazyEights::setup(&players(2), 1);
    assert!(CrazyEights::private_view(&s, "a").mine.unwrap().choose);
    assert!(!CrazyEights::private_view(&s, "b").mine.unwrap().choose);
}
