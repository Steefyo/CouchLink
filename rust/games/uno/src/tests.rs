use super::*;
use couchlink_core::{bot_playout, json_action, json_bot_step, json_private_view, json_public_view, json_setup, players};
use serde_json::{json, Value};

fn act(s: &mut State, pid: &str, a: Value) {
    Uno::action(s, pid, serde_json::from_value(a).unwrap());
}

fn started(n: usize, seed: u64, single: bool) -> State {
    let mut s = Uno::setup(&players(n), seed);
    act(&mut s, "a", json!({"type": "mode", "single": single}));
    s
}

fn total(s: &State) -> usize {
    s.deck.len() + s.discard.len() + s.seats.values().map(|x| x.hand.len()).sum::<usize>()
}

fn card(c: Col, v: u8) -> Card {
    Card { id: 0, c, v }
}

/// A started game with chosen hands, top card and turn. Cards are taken out
/// of the real deck so the 108 stay accounted for.
fn rigged(n: usize, hands: &[&[(Col, u8)]], top: (Col, u8), turn: usize) -> State {
    let mut s = started(n, 1, false);
    let mut pool = full_deck();
    let mut take = |c: Col, v: u8| {
        let i = pool.iter().position(|x| x.c == c && x.v == v).expect("card left in deck");
        pool.remove(i)
    };
    let t = take(top.0, top.1);
    for (i, h) in hands.iter().enumerate() {
        let pid = s.order[i].clone();
        s.seats.get_mut(&pid).unwrap().hand = h.iter().map(|&(c, v)| take(c, v)).collect();
    }
    s.discard = vec![t];
    s.color = if t.is_wild() { Col::Red } else { t.c };
    s.deck = pool;
    s.turn = turn;
    s.dir = 1;
    s.drawn = None;
    s.challenge = None;
    s.exposed.clear();
    assert_eq!(total(&s), DECK_SIZE);
    s
}

fn id_of(s: &State, pid: &str, c: Col, v: u8) -> u8 {
    s.hand(pid).iter().find(|x| x.c == c && x.v == v).unwrap().id
}

fn play(s: &mut State, pid: &str, c: Col, v: u8) {
    let id = id_of(s, pid, c, v);
    act(s, pid, json!({"type": "play", "card": id}));
}

use Col::{Blue as B, Green as G, Red as R, Wild as W, Yellow as Y};

// ------------------------------------------------------------------ setup

#[test]
fn deck_has_108_standard_cards() {
    let d = full_deck();
    assert_eq!(d.len(), 108);
    for c in COLOURS {
        assert_eq!(d.iter().filter(|x| x.c == c).count(), 25);
        assert_eq!(d.iter().filter(|x| x.c == c && x.v == 0).count(), 1);
        for v in 1..=DRAW2 {
            assert_eq!(d.iter().filter(|x| x.c == c && x.v == v).count(), 2);
        }
    }
    assert_eq!(d.iter().filter(|x| x.v == WILD).count(), 4);
    assert_eq!(d.iter().filter(|x| x.v == WILD4).count(), 4);
    let ids: std::collections::BTreeSet<u8> = d.iter().map(|x| x.id).collect();
    assert_eq!(ids.len(), 108);
    // 4 × (45×2 + 3×2×20) + 8 × 50
    assert_eq!(hand_points(&d), 4 * (90 + 120) + 400);
}

#[test]
fn first_seat_picks_the_mode_then_cards_are_dealt() {
    let mut s = Uno::setup(&players(4), 3);
    assert_eq!(s.phase, Phase::Setup);
    act(&mut s, "b", json!({"type": "mode", "single": true}));
    assert_eq!(s.phase, Phase::Setup, "only the first seat chooses");
    act(&mut s, "a", json!({"type": "mode", "single": true}));
    assert_eq!(s.phase, Phase::Play);
    assert_eq!(s.single, Some(true));
    let counts: Vec<usize> = s.order.iter().map(|p| s.hand(p).len()).collect();
    // Seven each, plus two for whoever a Draw Two start card hit.
    assert!(counts.iter().all(|&k| k == 7 || k == 9), "{counts:?}");
    assert!(!s.top().is_wild());
    assert_eq!(total(&s), DECK_SIZE);
    assert_eq!(s.round, 1);
}

#[test]
fn first_card_acts_as_if_the_dealer_played_it() {
    let mut seen = std::collections::BTreeSet::new();
    for seed in 0..400 {
        let s = started(4, seed, false);
        let dealer = 3; // the last seat deals the first round
        let top = *s.top();
        match top.v {
            SKIP => assert_eq!(s.turn, 1, "first player skipped"),
            REVERSE => {
                assert_eq!(s.dir, -1);
                assert_eq!(s.turn, dealer, "dealer starts the other way");
            }
            DRAW2 => {
                assert_eq!(s.turn, 1);
                assert_eq!(s.hand("a").len(), 9);
            }
            _ => assert_eq!(s.turn, 0),
        }
        assert_eq!(s.color, top.c);
        seen.insert(top.v.min(SKIP + 3));
    }
    assert!(seen.contains(&SKIP) && seen.contains(&REVERSE) && seen.contains(&DRAW2));
}

#[test]
fn reverse_start_with_two_players_skips() {
    for seed in 0..600 {
        let s = started(2, seed, false);
        if s.top().v == REVERSE {
            assert_eq!(s.dir, 1);
            assert_eq!(s.turn, 1, "the dealer (seat b) plays first");
            return;
        }
    }
    panic!("no reverse start found");
}

// --------------------------------------------------------------- legality

#[test]
fn only_fitting_cards_on_your_turn() {
    let mut s = rigged(3, &[&[(R, 3), (B, 2), (G, 5)], &[(R, 4), (Y, 1)], &[(G, 7), (G, 8)]], (R, 5), 0);
    let before = serde_json::to_string(&s).unwrap();
    play(&mut s, "a", B, 2); // blue 2 on red 5: no
    let b4 = id_of(&s, "b", R, 4);
    act(&mut s, "b", json!({"type": "play", "card": b4})); // not b's turn
    act(&mut s, "a", json!({"type": "play", "card": 200})); // not a card
    act(&mut s, "a", json!({"type": "play", "card": b4})); // someone else's card
    act(&mut s, "a", json!({"type": "keep"}));
    act(&mut s, "a", json!({"type": "accept"}));
    act(&mut s, "a", json!({"type": "next"}));
    act(&mut s, "zz", json!({"type": "draw"}));
    assert_eq!(serde_json::to_string(&s).unwrap(), before, "nothing changed");
    let mut lit = s.playable("a");
    lit.sort();
    let mut want = vec![id_of(&s, "a", R, 3), id_of(&s, "a", G, 5)];
    want.sort();
    assert_eq!(lit, want, "red by colour, green 5 by number");
    assert!(s.playable("b").is_empty());
    play(&mut s, "a", G, 5);
    assert_eq!(s.color, G);
    assert_eq!(s.current(), "b");
}

#[test]
fn a_wild_needs_a_colour() {
    let mut s = rigged(2, &[&[(W, WILD), (B, 2)], &[(R, 4), (Y, 1)]], (R, 5), 0);
    let id = id_of(&s, "a", W, WILD);
    act(&mut s, "a", json!({"type": "play", "card": id}));
    act(&mut s, "a", json!({"type": "play", "card": id, "color": "wild"}));
    assert_eq!(s.hand("a").len(), 2);
    act(&mut s, "a", json!({"type": "play", "card": id, "color": "blue"}));
    assert_eq!(s.color, B);
    assert_eq!(s.current(), "b");
    assert!(s.playable("b").is_empty(), "red 4 and yellow 1 don't fit blue");
}

// ------------------------------------------------------------- turn order

#[test]
fn numbers_pass_clockwise() {
    let mut s = rigged(4, &[&[(R, 1), (R, 9)], &[(R, 2), (R, 9)], &[(R, 3), (R, 8)], &[(R, 4), (R, 8)]], (R, 5), 0);
    for (p, v) in [("a", 1), ("b", 2), ("c", 3), ("d", 4)] {
        assert_eq!(s.current(), p);
        play(&mut s, p, R, v);
    }
    assert_eq!(s.current(), "a");
}

#[test]
fn skip_skips_the_next_player() {
    let mut s = rigged(3, &[&[(R, SKIP), (R, 1)], &[(R, 2), (R, 9)], &[(R, 3), (R, 9)]], (R, 5), 0);
    play(&mut s, "a", R, SKIP);
    assert_eq!(s.current(), "c");
    let m = s.log.iter().rev().find(|m| m.kind == "skip").unwrap();
    assert_eq!(m.target.as_deref(), Some("b"));
}

#[test]
fn reverse_turns_play_around() {
    let mut s = rigged(4, &[&[(R, REVERSE), (R, 1)], &[(R, 2), (R, 9)], &[(R, 3), (R, 9)], &[(R, 4), (R, 8)]], (R, 5), 0);
    play(&mut s, "a", R, REVERSE);
    assert_eq!(s.dir, -1);
    assert_eq!(s.current(), "d");
    play(&mut s, "d", R, 4);
    assert_eq!(s.current(), "c");
}

#[test]
fn reverse_with_two_players_is_a_skip() {
    let mut s = rigged(2, &[&[(R, REVERSE), (R, 1)], &[(R, 2), (R, 9)]], (R, 5), 0);
    play(&mut s, "a", R, REVERSE);
    assert_eq!(s.dir, 1);
    assert_eq!(s.current(), "a");
}

#[test]
fn draw_two_hits_and_skips() {
    let mut s = rigged(3, &[&[(R, DRAW2), (R, 1)], &[(R, 2), (R, DRAW2)], &[(R, 3), (R, 9)]], (R, 5), 0);
    play(&mut s, "a", R, DRAW2);
    assert_eq!(s.hand("b").len(), 4);
    assert_eq!(s.seats["b"].buzz, 1, "the drawing phone buzzes");
    assert_eq!(s.current(), "c", "no stacking: b is skipped");
}

// --------------------------------------------------------------- draw four

fn after_four(bluff: bool) -> State {
    // a holds a red card when red is in play only if bluffing.
    let a: &[(Col, u8)] = if bluff { &[(W, WILD4), (R, 1), (B, 3)] } else { &[(W, WILD4), (G, 1), (B, 3)] };
    let mut s = rigged(3, &[a, &[(R, 2), (Y, 9)], &[(R, 3), (Y, 8)]], (R, 5), 0);
    let id = id_of(&s, "a", W, WILD4);
    act(&mut s, "a", json!({"type": "play", "card": id, "color": "blue"}));
    s
}

#[test]
fn draw_four_waits_for_its_target() {
    let mut s = after_four(false);
    assert_eq!(s.current(), "b");
    assert_eq!(s.color, B);
    assert!(s.playable("b").is_empty(), "b must answer first");
    act(&mut s, "c", json!({"type": "accept"}));
    act(&mut s, "b", json!({"type": "draw"}));
    assert!(s.challenge.is_some());
    act(&mut s, "b", json!({"type": "accept"}));
    assert_eq!(s.hand("b").len(), 6);
    assert_eq!(s.current(), "c");
    assert!(s.challenge.is_none());
}

#[test]
fn challenging_an_honest_four_costs_six() {
    let mut s = after_four(false);
    act(&mut s, "b", json!({"type": "challenge"}));
    assert_eq!(s.hand("b").len(), 8);
    assert_eq!(s.hand("a").len(), 2);
    assert_eq!(s.current(), "c");
    let m = s.log.last().unwrap();
    assert_eq!((m.kind.as_str(), m.ok), ("challenge", false));
}

#[test]
fn a_caught_bluff_draws_four_and_the_challenger_plays() {
    let mut s = after_four(true);
    act(&mut s, "b", json!({"type": "challenge"}));
    assert_eq!(s.hand("a").len(), 6);
    assert_eq!(s.hand("b").len(), 2);
    assert_eq!(s.current(), "b");
    assert_eq!(s.color, B, "the colour chosen still stands");
    assert!(s.log.last().unwrap().ok);
}

// -------------------------------------------------------------------- draw

#[test]
fn a_drawn_card_that_fits_may_be_played() {
    let mut s = rigged(2, &[&[(B, 1), (B, 2)], &[(R, 2), (Y, 9)]], (R, 5), 0);
    // Put a red 7 on top of the deck.
    let i = s.deck.iter().position(|c| c.c == R && c.v == 7).unwrap();
    let c = s.deck.remove(i);
    s.deck.push(c);
    act(&mut s, "a", json!({"type": "draw"}));
    assert_eq!(s.drawn, Some(c.id));
    assert_eq!(s.current(), "a");
    assert_eq!(s.playable("a"), vec![c.id], "only the drawn card");
    act(&mut s, "a", json!({"type": "draw"}));
    assert_eq!(s.hand("a").len(), 3, "one draw per turn");
    act(&mut s, "a", json!({"type": "play", "card": c.id}));
    assert_eq!(s.top().id, c.id);
    assert_eq!(s.current(), "b");
}

#[test]
fn keep_the_drawn_card_or_pass_when_it_does_not_fit() {
    let mut s = rigged(2, &[&[(B, 1), (B, 2)], &[(G, 2), (Y, 9)]], (R, 5), 0);
    let i = s.deck.iter().position(|c| c.c == R && c.v == 7).unwrap();
    let c = s.deck.remove(i);
    s.deck.push(c);
    act(&mut s, "a", json!({"type": "draw"}));
    act(&mut s, "a", json!({"type": "keep"}));
    assert_eq!(s.current(), "b");
    assert_eq!(s.hand("a").len(), 3);
    // b draws a blue 9: no fit, the turn passes at once.
    let i = s.deck.iter().position(|c| c.c == B && c.v == 9).unwrap();
    let c = s.deck.remove(i);
    s.deck.push(c);
    act(&mut s, "b", json!({"type": "draw"}));
    assert_eq!(s.current(), "a");
    assert!(s.drawn.is_none());
}

#[test]
fn you_may_draw_even_when_you_could_play() {
    let mut s = rigged(2, &[&[(R, 1), (B, 2)], &[(G, 2), (Y, 9)]], (R, 5), 0);
    act(&mut s, "a", json!({"type": "draw"}));
    assert_eq!(s.hand("a").len(), 3);
}

#[test]
fn the_discard_pile_is_reshuffled_when_the_deck_runs_out() {
    let mut s = rigged(2, &[&[(B, 1), (B, 2)], &[(G, 2), (Y, 9)]], (R, 5), 0);
    // Move all but three deck cards onto the discard pile under the top.
    let top = s.discard.pop().unwrap();
    let keep = s.deck.split_off(s.deck.len() - 3);
    s.discard = std::mem::replace(&mut s.deck, keep);
    s.discard.push(top);
    assert_eq!(total(&s), DECK_SIZE);
    for _ in 0..3 {
        let p = s.current().to_string();
        act(&mut s, &p, json!({"type": "draw"}));
        if s.drawn.is_some() {
            act(&mut s, &p, json!({"type": "keep"}));
        }
    }
    assert!(s.deck.is_empty());
    let p = s.current().to_string();
    act(&mut s, &p, json!({"type": "draw"}));
    assert_eq!(s.discard.len(), 1, "only the top card stays");
    assert_eq!(s.top().id, top.id);
    assert!(!s.deck.is_empty());
    assert!(s.log.iter().any(|m| m.kind == "reshuffle"));
    assert_eq!(total(&s), DECK_SIZE);
}

#[test]
fn nothing_left_to_draw_passes() {
    let mut s = rigged(2, &[&[(B, 1), (B, 2)], &[(G, 2), (Y, 9)]], (R, 5), 0);
    let rest = std::mem::take(&mut s.deck);
    s.seats.get_mut("b").unwrap().hand.extend(rest);
    act(&mut s, "a", json!({"type": "draw"}));
    assert_eq!(s.hand("a").len(), 2);
    assert_eq!(s.current(), "b");
    assert_eq!(s.log.last().unwrap().kind, "pass");
    // A Draw Two with nothing to draw still skips.
    let mut s = rigged(3, &[&[(R, DRAW2), (B, 2)], &[(G, 2)], &[(G, 3)]], (R, 5), 0);
    let rest = std::mem::take(&mut s.deck);
    s.seats.get_mut("c").unwrap().hand.extend(rest);
    play(&mut s, "a", R, DRAW2);
    // Only the old red 5 could be reshuffled from under the Draw Two.
    assert_eq!(s.hand("b").len(), 2);
    assert_eq!(s.discard.len(), 1);
    assert_eq!(s.current(), "c");
    assert_eq!(total(&s), DECK_SIZE);
}

// --------------------------------------------------------------------- UNO

#[test]
fn calling_uno_before_the_last_but_one_card_is_safe() {
    let mut s = rigged(3, &[&[(R, 1), (B, 2)], &[(R, 2), (Y, 9)], &[(R, 3), (Y, 8)]], (R, 5), 0);
    assert!(s.can_uno("a"));
    assert!(!s.can_uno("b"), "two cards but not your turn");
    act(&mut s, "a", json!({"type": "uno"}));
    play(&mut s, "a", R, 1);
    assert!(s.exposed.is_empty());
    assert!(s.catchable("b").is_none());
    let v = serde_json::to_value(Uno::public_view(&s)).unwrap();
    assert_eq!(v["players"]["a"]["uno"], true);
}

#[test]
fn forgetting_uno_can_be_caught_for_two() {
    let mut s = rigged(3, &[&[(R, 1), (B, 2)], &[(R, 2), (Y, 9)], &[(R, 3), (Y, 8)]], (R, 5), 0);
    play(&mut s, "a", R, 1);
    assert_eq!(s.exposed, vec!["a"]);
    assert!(s.catchable("a").is_none(), "no catching yourself");
    assert_eq!(s.catchable("c").as_deref(), Some("a"), "anyone can catch, not only the next player");
    act(&mut s, "c", json!({"type": "catch"}));
    assert_eq!(s.hand("a").len(), 3);
    assert_eq!(s.seats["a"].buzz, 1);
    assert!(s.exposed.is_empty());
    act(&mut s, "b", json!({"type": "catch"}));
    assert_eq!(s.hand("a").len(), 3, "caught once");
    assert_eq!(s.current(), "b", "catching doesn't change the turn");
}

#[test]
fn a_late_call_still_counts_until_someone_catches() {
    let mut s = rigged(3, &[&[(R, 1), (B, 2)], &[(R, 2), (Y, 9)], &[(R, 3), (Y, 8)]], (R, 5), 0);
    play(&mut s, "a", R, 1);
    act(&mut s, "a", json!({"type": "uno"}));
    assert!(s.exposed.is_empty());
    act(&mut s, "b", json!({"type": "catch"}));
    assert_eq!(s.hand("a").len(), 1);
}

#[test]
fn the_window_closes_when_the_next_player_acts() {
    let mut s = rigged(3, &[&[(R, 1), (B, 2)], &[(R, 2), (Y, 9), (Y, 7)], &[(R, 3), (Y, 8)]], (R, 5), 0);
    play(&mut s, "a", R, 1);
    play(&mut s, "b", R, 2);
    assert!(s.exposed.is_empty());
    act(&mut s, "c", json!({"type": "catch"}));
    assert_eq!(s.hand("a").len(), 1, "too late to catch");
    // and the same when the next player draws instead
    let mut s = rigged(3, &[&[(R, 1), (B, 2)], &[(R, 2), (Y, 9)], &[(R, 3), (Y, 8)]], (R, 5), 0);
    play(&mut s, "a", R, 1);
    act(&mut s, "b", json!({"type": "draw"}));
    assert!(s.catchable("c").is_none());
}

#[test]
fn uno_is_only_for_one_or_two_cards() {
    let mut s = rigged(2, &[&[(R, 1), (B, 2), (B, 3)], &[(G, 2), (Y, 9)]], (R, 5), 0);
    act(&mut s, "a", json!({"type": "uno"}));
    assert!(!s.seats["a"].called);
    // two cards but nothing fits: no early call either
    let mut s = rigged(2, &[&[(G, 1), (B, 2)], &[(G, 2), (Y, 9)]], (R, 5), 0);
    act(&mut s, "a", json!({"type": "uno"}));
    assert!(!s.seats["a"].called);
}

#[test]
fn drawing_clears_an_uno_call() {
    let mut s = rigged(2, &[&[(R, 1), (B, 2)], &[(R, 2), (Y, 9)]], (R, 5), 0);
    act(&mut s, "a", json!({"type": "uno"}));
    act(&mut s, "a", json!({"type": "draw"}));
    assert!(!s.seats["a"].called);
}

// ----------------------------------------------------------------- scoring

#[test]
fn the_winner_scores_the_other_hands() {
    let mut s = rigged(3, &[&[(R, 1)], &[(R, 2), (Y, 9), (W, WILD)], &[(B, SKIP), (Y, 8)]], (R, 5), 0);
    s.seats.get_mut("a").unwrap().called = true;
    play(&mut s, "a", R, 1);
    assert_eq!(s.phase, Phase::Round);
    let r = s.result.clone().unwrap();
    assert_eq!(r.winner, "a");
    assert_eq!(r.points, 2 + 9 + 50 + 20 + 8);
    assert_eq!(s.seats["a"].score, 89);
    assert_eq!(r.hands["b"].len(), 3);
    assert!(!r.hands.contains_key("a"));
    assert_eq!(s.log.last().unwrap().kind, "win");
    // Next round once everyone is ready; the deal moves on.
    let dealer = s.dealer;
    act(&mut s, "a", json!({"type": "next"}));
    act(&mut s, "b", json!({"type": "next"}));
    act(&mut s, "b", json!({"type": "next"}));
    assert_eq!(s.phase, Phase::Round);
    act(&mut s, "c", json!({"type": "next"}));
    assert_eq!(s.phase, Phase::Play);
    assert_eq!(s.dealer, (dealer + 1) % 3);
    assert_eq!(s.round, 2);
    assert_eq!(s.seats["a"].score, 89, "scores carry over");
    assert_eq!(total(&s), DECK_SIZE);
}

#[test]
fn a_final_draw_card_still_lands() {
    let mut s = rigged(2, &[&[(R, DRAW2)], &[(R, 2), (Y, 9)]], (R, 5), 0);
    play(&mut s, "a", R, DRAW2);
    let r = s.result.clone().unwrap();
    assert_eq!(r.hands["b"].len(), 4);
    assert!(r.points >= 11);
    assert_eq!(s.seats["b"].buzz, 1);
}

#[test]
fn single_round_ends_the_game() {
    let mut s = started(2, 4, true);
    let p = s.current().to_string();
    let top = *s.top();
    let c = Card { id: 250, ..card(top.c, 3) };
    // Rig a one-card hand that fits.
    let removed = std::mem::replace(&mut s.seats.get_mut(&p).unwrap().hand, vec![c]);
    s.deck.extend(removed);
    act(&mut s, &p, json!({"type": "play", "card": 250}));
    assert_eq!(s.phase, Phase::Over);
    assert_eq!(s.winner.as_deref(), Some(p.as_str()));
    assert!(Uno::bot(&mut s, "a").is_none() && Uno::bot(&mut s, "b").is_none(), "bots idle at game over");
    act(&mut s, "b", json!({"type": "rematch"}));
    assert_eq!(s.phase, Phase::Play);
    assert!(s.seats.values().all(|x| x.score == 0));
    assert_eq!(s.single, Some(true), "the mode is kept");
    assert_eq!(s.round, 1);
}

#[test]
fn reaching_500_ends_the_game() {
    let mut s = rigged(2, &[&[(R, 1)], &[(W, WILD4), (W, WILD4), (W, WILD)]], (R, 5), 0);
    s.seats.get_mut("a").unwrap().score = 360;
    play(&mut s, "a", R, 1);
    assert_eq!(s.seats["a"].score, 510);
    assert_eq!(s.phase, Phase::Over);
    assert_eq!(s.winner.as_deref(), Some("a"));
}

// -------------------------------------------------------------------- bots

#[test]
fn bots_play_whole_games() {
    for n in 2..=8 {
        for seed in 0..4 {
            for single in [true, false] {
                // Whole games to 500 for a few seeds; single rounds for all.
                if !single && seed >= 2 {
                    continue;
                }
                let seed = seed * 31 + n as u64;
                let mut s = if single { started(n, seed, true) } else { Uno::setup(&players(n), seed) };
                let pids = s.order.clone();
                let steps = bot_playout::<Uno>(&mut s, &pids, 60_000);
                assert_eq!(s.phase, Phase::Over, "n={n} seed={seed} single={single} steps={steps}");
                let w = s.winner.clone().unwrap();
                if !single {
                    // bots chose "to 500" (per team, if they picked teams)
                    match s.win_team {
                        Some(t) => assert!(s.team_score[t as usize] >= GOAL),
                        None => assert!(s.seats[&w].score >= GOAL),
                    }
                }
                assert_eq!(total(&s), DECK_SIZE);
                assert!(steps < 60_000);
            }
        }
    }
}

#[test]
fn bots_finish_a_single_round_game() {
    for seed in 0..10 {
        let mut s = started(4, seed, true);
        let pids = s.order.clone();
        bot_playout::<Uno>(&mut s, &pids, 20_000);
        assert_eq!(s.phase, Phase::Over, "seed {seed}");
        assert_eq!(s.round, 1);
    }
}

#[test]
fn bots_call_and_catch_uno() {
    let (mut calls, mut catches, mut challenges) = (0, 0, 0);
    // Step manually to count over whole games.
    for seed in 0..12 {
        let mut s = Uno::setup(&players(4), 100 + seed);
        let pids = s.order.clone();
        let mut last = 0;
        for _ in 0..60_000 {
            let mut acted = false;
            for p in &pids {
                let j = serde_json::to_string(&s).unwrap();
                if let Ok(Some(next)) = json_bot_step::<Uno>(&j, p) {
                    s = serde_json::from_str(&next).unwrap();
                    acted = true;
                }
            }
            for m in s.log.iter().filter(|m| m.seq > last) {
                match m.kind.as_str() {
                    "uno" => calls += 1,
                    "catch" => catches += 1,
                    "challenge" => challenges += 1,
                    _ => {}
                }
            }
            last = s.seq;
            if !acted {
                break;
            }
        }
        assert_eq!(s.phase, Phase::Over);
    }
    assert!(calls > 20, "calls {calls}");
    assert!(catches > 0, "catches {catches}");
    assert!(challenges > 0, "challenges {challenges}");
}

#[test]
fn bot_waits_for_its_turn_and_never_bluffs() {
    let mut s = rigged(3, &[&[(W, WILD4), (R, 1), (B, 3)], &[(R, 2), (Y, 9)], &[(R, 3), (Y, 8)]], (R, 5), 0);
    assert!(Uno::bot(&mut s, "b").is_none());
    assert!(Uno::bot(&mut s, "zz").is_none());
    for _ in 0..50 {
        match Uno::bot(&mut s.clone(), "a") {
            Some(Action::Play { card, .. }) => assert_eq!(card, id_of(&s, "a", R, 1)),
            other => panic!("{other:?}"),
        }
    }
}

#[test]
fn bot_attacks_a_player_close_to_out_and_picks_its_colour() {
    let s = rigged(2, &[&[(R, 1), (R, DRAW2), (G, 4), (G, 6), (G, 8)], &[(R, 2)]], (R, 5), 0);
    for _ in 0..20 {
        match Uno::bot(&mut s.clone(), "a") {
            Some(Action::Play { card, .. }) => assert_eq!(card, id_of(&s, "a", R, DRAW2)),
            other => panic!("{other:?}"),
        }
    }
    let mut s = rigged(2, &[&[(W, WILD), (G, 4), (G, 6), (B, 8)], &[(R, 2), (R, 3), (R, 4)]], (R, 5), 0);
    match Uno::bot(&mut s, "a") {
        Some(Action::Play { color, .. }) => assert_eq!(color, Some(G)),
        other => panic!("{other:?}"),
    }
}

#[test]
fn bot_draws_when_nothing_fits_and_answers_a_four() {
    let mut s = rigged(2, &[&[(G, 1), (B, 2), (B, 3)], &[(R, 2), (Y, 9)]], (R, 5), 0);
    assert!(matches!(Uno::bot(&mut s, "a"), Some(Action::Draw)));
    let mut s = after_four(false);
    assert!(matches!(Uno::bot(&mut s, "b"), Some(Action::Accept | Action::Challenge)));
    assert!(Uno::bot(&mut s, "c").is_none());
}

#[test]
fn first_bot_picks_the_mode() {
    let mut s = Uno::setup(&players(3), 1);
    assert!(Uno::bot(&mut s, "b").is_none());
    assert!(matches!(Uno::bot(&mut s, "a"), Some(Action::Mode { single: false, .. })));
}

// ------------------------------------------------------------------- views

#[test]
fn json_bridge_round_trip() {
    let st = json_setup::<Uno>(r#"[{"pid":"a","name":"A","color":"blue"},{"pid":"b"},{"pid":"c","bot":true}]"#, 9).unwrap();
    let st = json_action::<Uno>(&st, "a", r#"{"type":"mode","single":false}"#).unwrap();
    assert!(json_action::<Uno>(&st, "a", r#"{"type":"nonsense"}"#).is_err());
    let s: State = serde_json::from_str(&st).unwrap();
    assert_eq!(serde_json::to_string(&s).unwrap(), st, "state round-trips exactly");
    let pv: Value = serde_json::from_str(&json_public_view::<Uno>(&st).unwrap()).unwrap();
    assert_eq!(pv["phase"], "play");
    assert_eq!(pv["deck"].as_u64().unwrap() as usize, s.deck.len());
    let me: Value = serde_json::from_str(&json_private_view::<Uno>(&st, "b").unwrap()).unwrap();
    assert_eq!(me["hand"].as_array().unwrap().len(), s.hand("b").len());
    assert_eq!(me["me"], "b");
}

#[test]
fn public_view_holds_no_hidden_information() {
    for seed in 0..20 {
        let mut s = started(4, seed, false);
        // Play a while, stopping mid-round, ideally with a Draw Four pending.
        for _ in 0..(seed as usize * 7 % 40) {
            let p = s.current().to_string();
            if s.phase != Phase::Play {
                break;
            }
            if let Some(a) = Uno::bot(&mut s, &p) {
                Uno::action(&mut s, &p, a);
            }
        }
        if s.phase != Phase::Play {
            continue;
        }
        let v = serde_json::to_value(Uno::public_view(&s)).unwrap();
        let text = v.to_string();
        assert!(!text.contains("\"hand\""), "no hands");
        assert!(!text.contains("bluff"), "no bluff flag");
        assert!(v["deck"].is_number(), "deck is a count");
        assert!(v["discard"].is_number(), "discard is a count");
        assert!(v.get("drawn").is_none());
        // Every card id on the main screen is the top card or one that was played.
        let mut public_ids: Vec<u64> = s.log.iter().filter_map(|m| m.card.map(|c| c.id as u64)).collect();
        public_ids.push(s.top().id as u64);
        let mut ids = vec![];
        collect_ids(&v, &mut ids);
        for id in ids {
            assert!(public_ids.contains(&id), "seed {seed}: card {id} leaked");
        }
        for p in &s.order {
            for c in s.hand(p) {
                let needle = format!("{{\"id\":{},\"c\":", c.id);
                assert!(!text.contains(&needle) || public_ids.contains(&(c.id as u64)), "hand card {} on the main screen", c.id);
            }
        }
        // A phone sees its own hand only.
        let me = serde_json::to_value(Uno::private_view(&s, "a")).unwrap();
        assert_eq!(me["hand"].as_array().unwrap().len(), s.hand("a").len());
        let mt = me.to_string();
        for c in s.hand("b") {
            let needle = format!("{{\"id\":{},\"c\":", c.id);
            assert!(!mt.contains(&needle) || public_ids.contains(&(c.id as u64)));
        }
    }
}

fn collect_ids(v: &Value, out: &mut Vec<u64>) {
    match v {
        Value::Object(m) => {
            if let (Some(id), Some(_)) = (m.get("id"), m.get("c")) {
                out.push(id.as_u64().unwrap());
            }
            m.values().for_each(|x| collect_ids(x, out));
        }
        Value::Array(a) => a.iter().for_each(|x| collect_ids(x, out)),
        _ => {}
    }
}

#[test]
fn a_drawn_card_stays_secret() {
    let mut s = rigged(2, &[&[(B, 1), (B, 2)], &[(R, 2), (Y, 9)]], (R, 5), 0);
    let i = s.deck.iter().position(|c| c.c == R && c.v == 7).unwrap();
    let c = s.deck.remove(i);
    s.deck.push(c);
    act(&mut s, "a", json!({"type": "draw"}));
    let v = serde_json::to_value(Uno::public_view(&s)).unwrap();
    assert_eq!(v["drawing"], true);
    assert!(!v.to_string().contains(&format!("\"id\":{}", c.id)));
    let me = serde_json::to_value(Uno::private_view(&s, "a")).unwrap();
    assert_eq!(me["drawn"], c.id);
    assert_eq!(me["can_keep"], true);
    let other = serde_json::to_value(Uno::private_view(&s, "b")).unwrap();
    assert!(other["drawn"].is_null());
}

#[test]
fn phone_views_carry_what_the_buttons_need() {
    let mut s = rigged(3, &[&[(R, 1), (B, 2)], &[(R, 2), (Y, 9)], &[(R, 3), (Y, 8)]], (R, 5), 0);
    let a = serde_json::to_value(Uno::private_view(&s, "a")).unwrap();
    assert_eq!(a["my_turn"], true);
    assert_eq!(a["can_draw"], true);
    assert_eq!(a["can_uno"], true);
    assert_eq!(a["playable"].as_array().unwrap().len(), 1);
    play(&mut s, "a", R, 1);
    let c = serde_json::to_value(Uno::private_view(&s, "c")).unwrap();
    assert_eq!(c["catch"], "a");
    let pv = serde_json::to_value(Uno::public_view(&s)).unwrap();
    assert_eq!(pv["exposed"], json!(["a"]));
    let spect = serde_json::to_value(Uno::private_view(&s, "zz")).unwrap();
    assert_eq!(spect["spectator"], true);
    assert!(spect.get("hand").is_none());
    let mut s = after_four(true);
    let b = serde_json::to_value(Uno::private_view(&s, "b")).unwrap();
    assert_eq!(b["respond"], "a");
    assert_eq!(b["can_draw"], false);
    act(&mut s, "b", json!({"type": "accept"}));
    assert_eq!(s.seats["b"].buzz, 1);
}

#[test]
fn setup_view_names_the_chooser() {
    let s = Uno::setup(&players(3), 2);
    let a = serde_json::to_value(Uno::private_view(&s, "a")).unwrap();
    let b = serde_json::to_value(Uno::private_view(&s, "b")).unwrap();
    assert_eq!(a["choose"], true);
    assert_eq!(b["choose"], false);
    assert_eq!(a["chooser"], "a");
    assert!(a["top"].is_null());
}

// ------------------------------------------------------------ house rules

const JUMP: Rules = Rules { jump_in: true, stack: false, stack4: false, random: false, teams: false, seven_zero: false };
const STACK: Rules = Rules { jump_in: false, stack: true, stack4: false, random: false, teams: false, seven_zero: false };
const STACK4: Rules = Rules { jump_in: false, stack: true, stack4: true, random: false, teams: false, seven_zero: false };
const BOTH: Rules = Rules { jump_in: true, stack: true, stack4: false, random: false, teams: false, seven_zero: false };
const TEAMS: Rules = Rules { jump_in: false, stack: false, stack4: false, random: false, teams: true, seven_zero: false };

/// `rigged` with house rules on (teams in lobby order: a & c against b & d).
fn rigged_with(rules: Rules, n: usize, hands: &[&[(Col, u8)]], top: (Col, u8), turn: usize) -> State {
    let mut s = rigged(n, hands, top, turn);
    s.rules = rules.fixed(n);
    if s.rules.teams {
        s.team = s.order.iter().enumerate().map(|(i, p)| (p.clone(), (i % 2) as u8)).collect();
    }
    s
}

fn started_with(n: usize, seed: u64, single: bool, rules: Rules) -> State {
    let mut s = Uno::setup(&players(n), seed);
    act(&mut s, "a", json!({"type": "mode", "single": single, "rules": rules}));
    s
}

fn jump(s: &mut State, pid: &str, c: Col, v: u8) {
    let id = id_of(s, pid, c, v);
    act(s, pid, json!({"type": "jump", "card": id}));
}

fn unchanged(s: &mut State, pid: &str, a: Value) {
    let before = serde_json::to_string(&*s).unwrap();
    act(s, pid, a.clone());
    assert_eq!(serde_json::to_string(&*s).unwrap(), before, "{pid} {a} changed nothing");
}

#[test]
fn rules_are_off_by_default_and_set_by_the_first_seat() {
    let mut s = Uno::setup(&players(4), 1);
    assert_eq!(s.rules, Rules::default());
    unchanged(&mut s, "b", json!({"type": "rules", "rules": {"jump_in": true}}));
    act(&mut s, "a", json!({"type": "rules", "rules": {"jump_in": true, "stack4": true, "teams": true}}));
    // +4 stacking needs +2 stacking; four players may play in teams.
    assert_eq!(s.rules, Rules { jump_in: true, teams: true, ..Rules::default() });
    let v = serde_json::to_value(Uno::public_view(&s)).unwrap();
    assert_eq!(v["rules"]["jump_in"], true, "the main screen shows the rules as they are picked");
    assert_eq!(v["teams_ok"], true);
    act(&mut s, "a", json!({"type": "mode", "single": true}));
    assert_eq!(s.phase, Phase::Play);
    assert!(s.rules.jump_in && s.rules.teams, "the rules picked so far stand");
    unchanged(&mut s, "a", json!({"type": "rules", "rules": {}}));
    // Teams need an even table of four or more.
    let mut s = Uno::setup(&players(3), 1);
    act(&mut s, "a", json!({"type": "mode", "single": false, "rules": {"teams": true, "stack": true, "stack4": true}}));
    assert_eq!(s.rules, STACK4);
    assert!(s.team.is_empty());
    assert_eq!(serde_json::to_value(Uno::public_view(&s)).unwrap()["teams_ok"], false);
}

// ---- jump-in

#[test]
fn jump_in_plays_out_of_turn_and_play_continues_from_the_jumper() {
    let hands: &[&[(Col, u8)]] = &[&[(B, 3), (G, 1)], &[(B, 8), (Y, 4)], &[(B, 7), (Y, 2), (Y, 3)], &[(G, 4), (G, 5)]];
    let mut s = rigged_with(JUMP, 4, hands, (B, 7), 0);
    assert_eq!(s.jump_cards("c"), vec![id_of(&s, "c", B, 7)]);
    assert!(s.jump_cards("b").is_empty(), "blue 8 is not identical");
    assert!(s.jump_cards("a").is_empty(), "the player who is up just plays");
    let b8 = id_of(&s, "b", B, 8);
    unchanged(&mut s, "b", json!({"type": "jump", "card": b8}));
    let c7 = id_of(&s, "c", B, 7);
    unchanged(&mut s, "a", json!({"type": "jump", "card": c7}));
    unchanged(&mut s, "c", json!({"type": "play", "card": c7}));
    jump(&mut s, "c", B, 7);
    assert_eq!(s.top().id, c7);
    assert_eq!(s.hand("c").len(), 2);
    assert_eq!(s.current(), "d", "play continues from the jumper; a is passed over");
    let m = s.log.iter().rev().find(|m| m.kind == "jump").unwrap();
    assert_eq!((m.by.as_str(), m.target.as_deref()), ("c", Some("a")));
    assert_eq!(total(&s), DECK_SIZE);
    // Off by default.
    let mut s = rigged(4, hands, (B, 7), 0);
    assert!(s.jump_cards("c").is_empty());
    unchanged(&mut s, "c", json!({"type": "jump", "card": c7}));
}

#[test]
fn jump_in_any_moment_even_after_a_draw_and_with_action_cards() {
    // a has drawn a card that fits and is deciding; c jumps in with a Skip.
    let mut s = rigged_with(JUMP, 4, &[&[(B, 1), (B, 2)], &[(G, 8)], &[(R, SKIP), (Y, 2)], &[(G, 4), (G, 5)]], (R, SKIP), 0);
    let i = s.deck.iter().position(|c| c.c == R && c.v == 7).unwrap();
    let c = s.deck.remove(i);
    s.deck.push(c);
    act(&mut s, "a", json!({"type": "draw"}));
    assert_eq!(s.drawn, Some(c.id));
    jump(&mut s, "c", R, SKIP);
    assert!(s.drawn.is_none());
    assert_eq!(s.current(), "a", "c's Skip skips d");
    unchanged(&mut s, "a", json!({"type": "keep"}));
    assert_eq!(s.hand("a").len(), 3, "a keeps the drawn card");
    // A jumper going out wins the round.
    let mut s = rigged_with(JUMP, 3, &[&[(B, 1), (B, 2)], &[(G, 8), (G, 9)], &[(R, 4)]], (R, 4), 0);
    s.seats.get_mut("c").unwrap().called = true;
    jump(&mut s, "c", R, 4);
    assert_eq!(s.phase, Phase::Round);
    assert_eq!(s.result.as_ref().unwrap().winner, "c");
}

#[test]
fn no_jump_in_on_a_wild_or_a_four_waiting_to_be_challenged() {
    let mut s = rigged_with(JUMP, 3, &[&[(W, WILD4), (G, 1), (B, 3)], &[(R, 2), (Y, 9)], &[(W, WILD4), (Y, 8)]], (R, 5), 0);
    let id = id_of(&s, "a", W, WILD4);
    act(&mut s, "a", json!({"type": "play", "card": id, "color": "blue"}));
    assert!(s.challenge.is_some());
    assert!(s.jump_cards("c").is_empty(), "wilds are never identical");
    let c4 = id_of(&s, "c", W, WILD4);
    unchanged(&mut s, "c", json!({"type": "jump", "card": c4}));
}

#[test]
fn jump_in_lets_you_call_uno_first_and_closes_a_catch_window() {
    let hands: &[&[(Col, u8)]] = &[&[(R, 1), (B, 2)], &[(B, 1), (G, 9), (G, 8)], &[(Y, 3), (Y, 4), (Y, 5)], &[(B, 1), (Y, 8)]];
    let mut s = rigged_with(JUMP, 4, hands, (R, 5), 0);
    play(&mut s, "a", R, 1); // a forgets UNO
    assert_eq!(s.exposed, vec!["a"]);
    // b is up. d holds a blue 1, not the red 1 on top: no jump.
    assert!(s.jump_cards("d").is_empty());
    play(&mut s, "b", B, 1);
    assert!(s.exposed.is_empty(), "b acted, the window closed");
    // c is up; d has two cards, one identical to the top: d may call UNO
    // before jumping in, and a jump-in closes a catch window like any play.
    assert!(s.can_uno("d"));
    act(&mut s, "d", json!({"type": "uno"}));
    jump(&mut s, "d", B, 1);
    assert!(s.exposed.is_empty());
    assert_eq!(s.hand("d").len(), 1);
    assert_eq!(s.current(), "a", "c was passed over");
}

// ---- stacking

#[test]
fn draw_twos_stack_and_the_player_who_cannot_draws_them_all() {
    let hands: &[&[(Col, u8)]] = &[&[(R, DRAW2), (R, 1)], &[(G, DRAW2), (R, 9), (W, WILD4)], &[(R, 3), (Y, 9)]];
    let mut s = rigged_with(STACK, 3, hands, (R, 5), 0);
    play(&mut s, "a", R, DRAW2);
    assert_eq!(s.hand("b").len(), 3, "nothing drawn yet");
    assert_eq!(s.current(), "b");
    assert_eq!(s.stack, Some(Stack { n: 2, by: "a".into() }));
    assert_eq!(s.playable("b"), vec![id_of(&s, "b", G, DRAW2)], "only a Draw Two answers it, any colour");
    unchanged(&mut s, "b", json!({"type": "draw"}));
    let r9 = id_of(&s, "b", R, 9);
    unchanged(&mut s, "b", json!({"type": "play", "card": r9}));
    let w4 = id_of(&s, "b", W, WILD4);
    unchanged(&mut s, "b", json!({"type": "play", "card": w4, "color": "red"}));
    unchanged(&mut s, "c", json!({"type": "accept"}));
    let v = serde_json::to_value(Uno::private_view(&s, "b")).unwrap();
    assert_eq!(v["facing"], 2);
    assert_eq!(v["can_draw"], false);
    play(&mut s, "b", G, DRAW2);
    assert_eq!(s.color, G);
    assert_eq!(s.current(), "c");
    assert_eq!(s.stack.as_ref().unwrap().n, 4);
    let m = s.log.last().unwrap();
    assert_eq!((m.kind.as_str(), m.n, m.target.as_deref()), ("stack", 4, Some("c")));
    let pv = serde_json::to_value(Uno::public_view(&s)).unwrap();
    assert_eq!(pv["stack"]["n"], 4, "the main screen shows the running stack");
    // c has no Draw Two: takes the stack and loses the turn.
    assert!(s.playable("c").is_empty());
    act(&mut s, "c", json!({"type": "accept"}));
    assert_eq!(s.hand("c").len(), 6);
    assert_eq!(s.seats["c"].buzz, 1);
    assert!(s.stack.is_none());
    assert_eq!(s.current(), "a");
    let m = s.log.last().unwrap();
    assert_eq!((m.kind.as_str(), m.n, m.by.as_str()), ("draw2", 4, "b"));
    assert_eq!(total(&s), DECK_SIZE);
}

#[test]
fn without_four_stacking_a_four_does_not_answer_a_two() {
    let mut s = rigged_with(STACK, 3, &[&[(R, DRAW2), (R, 1)], &[(W, WILD4), (R, 9)], &[(R, 3), (Y, 9)]], (R, 5), 0);
    play(&mut s, "a", R, DRAW2);
    assert!(s.playable("b").is_empty());
    // and a fresh +4 is the standard one: challenge or take four.
    let mut s = rigged_with(STACK, 3, &[&[(W, WILD4), (G, 1)], &[(W, WILD4), (R, 9)], &[(R, 3), (Y, 9)]], (R, 5), 0);
    let id = id_of(&s, "a", W, WILD4);
    act(&mut s, "a", json!({"type": "play", "card": id, "color": "blue"}));
    assert!(s.stack.is_none() && s.challenge.is_some());
    assert!(s.playable("b").is_empty());
    act(&mut s, "b", json!({"type": "accept"}));
    assert_eq!(s.hand("b").len(), 6);
}

#[test]
fn four_stacking_goes_on_twos_and_fours_but_no_two_on_a_four() {
    let hands: &[&[(Col, u8)]] = &[&[(R, DRAW2), (G, DRAW2), (R, 1)], &[(W, WILD4), (R, 9)], &[(W, WILD4), (Y, 9)]];
    let mut s = rigged_with(STACK4, 3, hands, (R, 5), 0);
    play(&mut s, "a", R, DRAW2);
    let w4 = id_of(&s, "b", W, WILD4);
    unchanged(&mut s, "b", json!({"type": "play", "card": w4}));
    act(&mut s, "b", json!({"type": "play", "card": w4, "color": "yellow"}));
    assert_eq!(s.color, Y);
    assert_eq!(s.stack.as_ref().unwrap().n, 6);
    assert!(s.challenge.is_none(), "a +4 on a stack can't be challenged");
    unchanged(&mut s, "c", json!({"type": "challenge"}));
    let c4 = id_of(&s, "c", W, WILD4);
    act(&mut s, "c", json!({"type": "play", "card": c4, "color": "green"}));
    assert_eq!(s.stack.as_ref().unwrap().n, 10);
    assert_eq!(s.current(), "a");
    assert!(s.playable("a").is_empty(), "no +2 on a +4");
    act(&mut s, "a", json!({"type": "accept"}));
    assert_eq!(s.hand("a").len(), 2 + 10);
    let m = s.log.last().unwrap();
    assert_eq!((m.kind.as_str(), m.n), ("wild4", 10));
    assert_eq!(s.current(), "b");
    assert_eq!(total(&s), DECK_SIZE);
}

#[test]
fn a_fresh_four_can_be_stacked_or_challenged() {
    let four = |bluff: bool| {
        let a: &[(Col, u8)] = if bluff { &[(W, WILD4), (R, 1), (B, 3)] } else { &[(W, WILD4), (G, 1), (B, 3)] };
        let mut s = rigged_with(STACK4, 3, &[a, &[(W, WILD4), (Y, 9)], &[(R, 3), (Y, 8)]], (R, 5), 0);
        let id = id_of(&s, "a", W, WILD4);
        act(&mut s, "a", json!({"type": "play", "card": id, "color": "blue"}));
        assert_eq!(s.stack.as_ref().unwrap().n, 4);
        assert!(s.challenge.is_some());
        s
    };
    // b answers with its own +4: the challenge is gone, c faces eight.
    let mut s = four(true);
    let v = serde_json::to_value(Uno::private_view(&s, "b")).unwrap();
    assert_eq!((v["respond"].as_str(), v["facing"].as_u64()), (Some("a"), Some(4)));
    let b4 = id_of(&s, "b", W, WILD4);
    act(&mut s, "b", json!({"type": "play", "card": b4, "color": "red"}));
    assert!(s.challenge.is_none());
    assert_eq!(s.stack.as_ref().unwrap().n, 8);
    act(&mut s, "c", json!({"type": "accept"}));
    assert_eq!(s.hand("c").len(), 10);
    // A caught bluff: a draws four, the stack is gone, b plays on.
    let mut s = four(true);
    act(&mut s, "b", json!({"type": "challenge"}));
    assert_eq!((s.hand("a").len(), s.hand("b").len()), (6, 2));
    assert!(s.stack.is_none());
    assert_eq!(s.current(), "b");
    // An honest four: b draws six.
    let mut s = four(false);
    act(&mut s, "b", json!({"type": "challenge"}));
    assert_eq!(s.hand("b").len(), 8);
    assert!(s.stack.is_none());
    assert_eq!(s.current(), "c");
}

#[test]
fn going_out_on_a_stack_makes_the_next_player_draw_it_all() {
    let mut s = rigged_with(STACK, 3, &[&[(R, DRAW2), (R, 1)], &[(G, DRAW2)], &[(R, 3), (Y, 9)]], (R, 5), 0);
    play(&mut s, "a", R, DRAW2);
    s.seats.get_mut("b").unwrap().called = true;
    play(&mut s, "b", G, DRAW2);
    assert_eq!(s.phase, Phase::Round);
    assert_eq!(s.result.as_ref().unwrap().hands["c"].len(), 2 + 4);
    assert!(s.stack.is_none());
    assert_eq!(total(&s), DECK_SIZE);
}

#[test]
fn a_first_card_draw_two_starts_a_stack() {
    for seed in 0..400 {
        let s = started_with(4, seed, false, STACK);
        if s.top().v == DRAW2 {
            assert_eq!(s.current(), "a");
            assert_eq!(s.stack.as_ref().unwrap().n, 2);
            assert_eq!(s.hand("a").len(), 7);
            return;
        }
    }
    panic!("no Draw Two start found");
}

// ---- jump-in with a +2

#[test]
fn jumping_in_with_a_draw_two_adds_to_the_stack() {
    // a plays red +2 on b. c holds the other red +2 and jumps in: the stack
    // becomes 4 and goes to d, the player after c; b draws nothing.
    let hands: &[&[(Col, u8)]] = &[&[(R, DRAW2), (R, 1)], &[(B, 3), (Y, 9)], &[(R, DRAW2), (G, DRAW2), (Y, 3)], &[(G, 4), (G, 5)]];
    let mut s = rigged_with(BOTH, 4, hands, (R, 5), 0);
    play(&mut s, "a", R, DRAW2);
    assert_eq!(s.current(), "b");
    assert_eq!(s.jump_cards("c"), vec![id_of(&s, "c", R, DRAW2)], "only the identical red +2, not the green one");
    let g2 = id_of(&s, "c", G, DRAW2);
    unchanged(&mut s, "c", json!({"type": "jump", "card": g2}));
    jump(&mut s, "c", R, DRAW2);
    assert_eq!(s.stack, Some(Stack { n: 4, by: "c".into() }));
    assert_eq!(s.current(), "d");
    assert_eq!(s.hand("b").len(), 2, "b is off the hook");
    let kinds: Vec<&str> = s.log.iter().rev().take(3).map(|m| m.kind.as_str()).collect();
    assert_eq!(kinds, ["stack", "play", "jump"]);
    // d can't stack (no +2): draws all four; play goes on from a.
    act(&mut s, "d", json!({"type": "accept"}));
    assert_eq!(s.hand("d").len(), 6);
    assert_eq!(s.current(), "a");
    assert_eq!(total(&s), DECK_SIZE);
}

#[test]
fn the_target_of_a_stack_can_be_jumped_over_by_the_player_after() {
    // a +2 on b; c holds the identical one... b answers first with a green +2,
    // which c can't jump (not identical), so c faces 4 and stacks normally.
    let hands: &[&[(Col, u8)]] = &[&[(R, DRAW2), (R, 1)], &[(G, DRAW2), (Y, 9)], &[(R, DRAW2), (Y, 3)], &[(G, 4), (G, 5)]];
    let mut s = rigged_with(BOTH, 4, hands, (R, 5), 0);
    play(&mut s, "a", R, DRAW2);
    play(&mut s, "b", G, DRAW2);
    assert!(s.jump_cards("c").is_empty());
    play(&mut s, "c", R, DRAW2);
    assert_eq!(s.stack.as_ref().unwrap().n, 6);
    assert_eq!(s.current(), "d");
}

#[test]
fn jumping_in_with_a_draw_two_without_stacking_hits_the_next_player() {
    // No stacking: a's +2 hits b at once, c is up; d jumps in with the
    // identical +2, which hits a (after d) and skips them: b plays.
    let hands: &[&[(Col, u8)]] = &[&[(R, DRAW2), (R, 1)], &[(B, 3), (Y, 9)], &[(Y, 3), (Y, 4)], &[(R, DRAW2), (G, 5)]];
    let mut s = rigged_with(JUMP, 4, hands, (R, 5), 0);
    play(&mut s, "a", R, DRAW2);
    assert_eq!(s.hand("b").len(), 4);
    assert_eq!(s.current(), "c");
    jump(&mut s, "d", R, DRAW2);
    assert_eq!(s.hand("a").len(), 3);
    assert_eq!(s.current(), "b");
    assert!(s.stack.is_none());
}

// ---- random order

#[test]
fn random_order_is_shuffled_by_the_seed() {
    let random = Rules { random: true, ..Rules::default() };
    let a = started_with(6, 42, false, random);
    let b = started_with(6, 42, false, random);
    assert_eq!(a.order, b.order, "the same seed gives the same order");
    let mut seen = std::collections::BTreeSet::new();
    for seed in 0..20 {
        let s = started_with(6, seed, false, random);
        let mut sorted = s.order.clone();
        sorted.sort();
        assert_eq!(sorted, ["a", "b", "c", "d", "e", "f"]);
        assert!(s.log.iter().any(|m| m.kind == "order"));
        assert_eq!(s.dealer, 5, "the first in the new order plays first (unless the start card says otherwise)");
        seen.insert(s.order.clone());
    }
    assert!(seen.len() > 10, "orders vary with the seed");
    assert_eq!(started_with(6, 42, false, Rules::default()).order, ["a", "b", "c", "d", "e", "f"]);
    let pv = serde_json::to_value(Uno::public_view(&a)).unwrap();
    assert_eq!(pv["order"], json!(a.order), "the main screen shows the order");
}

#[test]
fn random_order_with_teams_keeps_teams_alternating() {
    let rules = Rules { random: true, teams: true, ..Rules::default() };
    let mut seen = std::collections::BTreeSet::new();
    for seed in 0..30 {
        let s = started_with(8, seed, false, rules);
        for (i, p) in s.order.iter().enumerate() {
            let lobby = (p.as_bytes()[0] - b'a') as usize;
            assert_eq!(s.team[p] as usize, lobby % 2, "teams come from the lobby seats");
            let next = &s.order[(i + 1) % 8];
            assert!(!s.mates(p, next), "seed {seed}: teammates alternate");
        }
        seen.insert(s.order.clone());
    }
    assert!(seen.len() > 10);
}

// ---- teams

#[test]
fn teammates_see_each_others_hands_on_their_phones_only() {
    let s = started_with(4, 5, false, TEAMS);
    assert_eq!(s.order, ["a", "b", "c", "d"]);
    assert!(s.mates("a", "c") && s.mates("b", "d") && !s.mates("a", "b") && !s.mates("a", "a"));
    let a = serde_json::to_value(Uno::private_view(&s, "a")).unwrap();
    let partners = a["partners"].as_array().unwrap();
    assert_eq!(partners.len(), 1);
    assert_eq!(partners[0]["pid"], "c");
    assert_eq!(partners[0]["hand"].as_array().unwrap().len(), s.hand("c").len());
    assert_eq!(a["team"], 0);
    // b (other team) sees neither a's nor c's cards; the main screen no hand at all.
    let b = serde_json::to_value(Uno::private_view(&s, "b")).unwrap();
    assert_eq!(b["partners"][0]["pid"], "d");
    let bt = b.to_string();
    let tv = serde_json::to_value(Uno::public_view(&s)).unwrap().to_string();
    for p in ["a", "c"] {
        for c in s.hand(p) {
            let needle = format!("{{\"id\":{},\"c\":", c.id);
            assert!(!bt.contains(&needle), "{p}'s card {} on b's phone", c.id);
            assert!(!tv.contains(&needle), "{p}'s card {} on the main screen", c.id);
        }
    }
    assert!(!tv.contains("partners") && !tv.contains("\"hand\""));
    let spect = serde_json::to_value(Uno::private_view(&s, "zz")).unwrap();
    assert!(spect.get("partners").is_none());
    // Without teams there are no partners.
    let s = started(4, 5, false);
    let a = serde_json::to_value(Uno::private_view(&s, "a")).unwrap();
    assert_eq!(a["partners"], json!([]));
}

#[test]
fn a_team_wins_when_either_teammate_goes_out_and_scores_the_opponents() {
    let hands: &[&[(Col, u8)]] = &[&[(B, 3), (G, 1)], &[(B, 8), (Y, 4)], &[(R, 1)], &[(G, 4), (W, WILD)]];
    let mut s = rigged_with(TEAMS, 4, hands, (R, 5), 2);
    s.seats.get_mut("c").unwrap().called = true;
    play(&mut s, "c", R, 1);
    assert_eq!(s.phase, Phase::Round);
    let r = s.result.clone().unwrap();
    assert_eq!((r.winner.as_str(), r.team), ("c", Some(0)));
    assert_eq!(r.points, 8 + 4 + 4 + 50, "b's and d's hands, not partner a's");
    assert_eq!(s.team_score, [66, 0]);
    assert_eq!(s.seats["c"].score, 0, "scores are per team");
    let pv = serde_json::to_value(Uno::public_view(&s)).unwrap();
    assert_eq!(pv["team_score"], json!([66, 0]));
    assert_eq!(pv["players"]["a"]["team"], 0);
    // To 500 as a team.
    let mut s = rigged_with(TEAMS, 4, hands, (R, 5), 2);
    s.team_score = [480, 300];
    s.seats.get_mut("c").unwrap().called = true;
    play(&mut s, "c", R, 1);
    assert_eq!(s.phase, Phase::Over);
    assert_eq!((s.winner.as_deref(), s.win_team), (Some("c"), Some(0)));
    act(&mut s, "b", json!({"type": "rematch"}));
    assert_eq!(s.team_score, [0, 0]);
    assert!(s.win_team.is_none());
    assert_eq!(s.team.len(), 4, "the teams stay");
}

#[test]
fn nobody_catches_their_own_teammate() {
    let mut s = rigged_with(TEAMS, 4, &[&[(R, 1), (B, 2)], &[(R, 2), (Y, 9)], &[(R, 3), (Y, 8)], &[(G, 3), (G, 8)]], (R, 5), 0);
    play(&mut s, "a", R, 1);
    assert!(s.catchable("c").is_none());
    unchanged(&mut s, "c", json!({"type": "catch"}));
    assert_eq!(s.catchable("d").as_deref(), Some("a"));
}

// ---- bots and the house rules

const ALL_RULES: [&str; 6] = ["jump_in", "stack", "stack4", "random", "teams", "seven_zero"];

fn combo(k: usize) -> Rules {
    let v = json!(ALL_RULES.iter().enumerate().map(|(i, r)| (r.to_string(), json!(k >> i & 1 == 1))).collect::<serde_json::Map<_, _>>());
    serde_json::from_value(v).unwrap()
}

#[test]
fn bots_play_whole_games_with_every_combination_of_rules() {
    for k in 0..64 {
        let rules = combo(k);
        if rules.stack4 && !rules.stack {
            continue;
        }
        for n in [2, 3, 4, 6, 8] {
            for seed in 0..2u64 {
                let single = seed == 0 || n > 4;
                let seed = seed * 101 + k as u64 * 7 + n as u64;
                let mut s = started_with(n, seed, single, rules);
                assert_eq!(s.rules, rules.fixed(n));
                let pids = s.order.clone();
                let steps = bot_playout::<Uno>(&mut s, &pids, 80_000);
                assert_eq!(s.phase, Phase::Over, "rules {rules:?} n={n} seed={seed} steps={steps}");
                assert_eq!(total(&s), DECK_SIZE);
                if s.rules.teams {
                    let w = s.winner.clone().unwrap();
                    assert_eq!(s.win_team, Some(s.team[&w]));
                }
                if !single {
                    let best = if s.rules.teams { s.team_score[s.win_team.unwrap() as usize] } else { s.seats[s.winner.as_ref().unwrap()].score };
                    assert!(best >= GOAL);
                }
            }
        }
    }
}

#[test]
fn bots_use_the_house_rules() {
    // Over whole rounds, bots jump in and stack.
    let all = Rules { jump_in: true, stack: true, stack4: true, random: true, teams: true, seven_zero: true };
    let (mut jumps, mut stacks, mut big) = (0, 0, 0);
    for seed in 0..16 {
        let mut s = started_with(4, 300 + seed, true, all);
        let pids = s.order.clone();
        let mut last = 0;
        for _ in 0..20_000 {
            let mut acted = false;
            for p in &pids {
                let j = serde_json::to_string(&s).unwrap();
                if let Ok(Some(next)) = json_bot_step::<Uno>(&j, p) {
                    s = serde_json::from_str(&next).unwrap();
                    acted = true;
                }
            }
            for m in s.log.iter().filter(|m| m.seq > last) {
                match m.kind.as_str() {
                    "jump" => jumps += 1,
                    "stack" if m.n > 4 => {
                        stacks += 1;
                        big = big.max(m.n);
                    }
                    _ => {}
                }
            }
            last = s.seq;
            if !acted {
                break;
            }
        }
        assert_eq!(s.phase, Phase::Over);
    }
    assert!(jumps > 3, "jumps {jumps}");
    assert!(stacks > 3, "stacks {stacks} (biggest {big})");
}

#[test]
fn bot_stacks_when_it_can_and_takes_the_stack_when_not() {
    let mut s = rigged_with(STACK4, 3, &[&[(R, DRAW2), (R, 1)], &[(G, DRAW2), (W, WILD4), (R, 9)], &[(R, 3), (Y, 9)]], (R, 5), 0);
    s.seats.get_mut("a").unwrap().called = true;
    play(&mut s, "a", R, DRAW2);
    let (mut twos, mut fours) = (0, 0);
    for k in 0..40 {
        let mut t = s.clone();
        t.rng = Rng::new(k);
        match Uno::bot(&mut t, "b") {
            Some(Action::Play { card, .. }) if card == id_of(&s, "b", G, DRAW2) => twos += 1,
            Some(Action::Play { .. }) => fours += 1,
            Some(Action::Accept) => {}
            other => panic!("{other:?}"),
        }
    }
    assert!(twos > 30 && fours == 0, "a +2 before a +4: {twos} {fours}");
    play(&mut s, "b", G, DRAW2);
    assert!(matches!(Uno::bot(&mut s, "c"), Some(Action::Accept)));
    assert!(Uno::bot(&mut s, "a").is_none());
}

#[test]
fn bot_jumps_in_some_of_the_time() {
    let s = rigged_with(JUMP, 3, &[&[(B, 3), (G, 1)], &[(B, 8), (Y, 4)], &[(B, 7), (Y, 2), (Y, 3)]], (B, 7), 0);
    let mut jumps = 0;
    for k in 0..200 {
        let mut t = s.clone();
        t.rng = Rng::new(k);
        match Uno::bot(&mut t, "c") {
            Some(Action::Jump { card, .. }) => {
                assert_eq!(card, id_of(&s, "c", B, 7));
                jumps += 1;
            }
            None => {}
            other => panic!("{other:?}"),
        }
        assert!(Uno::bot(&mut t, "b").is_none());
    }
    assert!((40..160).contains(&jumps), "jumps {jumps}/200");
}

#[test]
fn bots_play_for_their_team() {
    // Never a Draw Two or Skip on a teammate (teams set up so b is a's mate).
    let mut s = rigged(4, &[&[(R, DRAW2), (R, SKIP), (R, 1), (G, 2)], &[(Y, 8), (Y, 4)], &[(G, 6), (Y, 2)], &[(G, 4), (B, 5)]], (R, 5), 0);
    s.rules = TEAMS;
    s.team = [("a", 0), ("b", 0), ("c", 1), ("d", 1)].into_iter().map(|(p, t)| (p.to_string(), t)).collect();
    for k in 0..20 {
        let mut t = s.clone();
        t.rng = Rng::new(k);
        match Uno::bot(&mut t, "a") {
            Some(Action::Play { card, .. }) => assert_eq!(card, id_of(&s, "a", R, 1)),
            other => panic!("{other:?}"),
        }
    }
    // ...while on an opponent it plays them as usual.
    s.team.clear();
    s.rules = Rules::default();
    let mut hits = 0;
    for k in 0..20 {
        let mut t = s.clone();
        t.rng = Rng::new(k);
        if let Some(Action::Play { card, .. }) = Uno::bot(&mut t, "a") {
            hits += (card != id_of(&s, "a", R, 1)) as usize;
        }
    }
    assert_eq!(hits, 20);
    // A wild in the colour of a teammate about to go out.
    let s = rigged_with(TEAMS, 4, &[&[(W, WILD), (B, 3), (B, 8), (B, 2)], &[(Y, 8), (Y, 4), (Y, 5)], &[(G, 6)], &[(G, 4), (B, 5), (Y, 1)]], (R, 5), 0);
    match Uno::bot(&mut s.clone(), "a") {
        Some(Action::Play { color, .. }) => assert_eq!(color, Some(G)),
        other => panic!("{other:?}"),
    }
    // No jumping in on a teammate's turn, and no catching them.
    let mut s = rigged_with(Rules { jump_in: true, ..TEAMS }, 4, &[&[(B, 3), (G, 1)], &[(B, 8), (Y, 4)], &[(B, 7), (Y, 2)], &[(G, 4), (G, 5)]], (B, 7), 0);
    for k in 0..50 {
        s.rng = Rng::new(k);
        assert!(Uno::bot(&mut s.clone(), "c").is_none());
    }
    // ...but jumping in with a +2 takes a stack off a teammate.
    let both_teams = Rules { jump_in: true, stack: true, teams: true, ..Rules::default() };
    let mut s = rigged_with(both_teams, 4, &[&[(B, 3), (G, 1)], &[(R, DRAW2), (Y, 4), (Y, 5)], &[(B, 8), (Y, 2)], &[(R, DRAW2), (G, 5), (G, 7)]], (R, 5), 1);
    play(&mut s, "b", R, DRAW2);
    assert_eq!(s.current(), "c");
    let mut jumps = 0;
    for k in 0..50 {
        let mut t = s.clone();
        t.rng = Rng::new(k);
        // d is c's opponent here: the stack sits on d's opponent, so d may jump in
        // with half the usual eagerness; a (c's mate) can't (no +2).
        jumps += matches!(Uno::bot(&mut t, "d"), Some(Action::Jump { .. })) as usize;
        assert!(Uno::bot(&mut t, "a").is_none());
    }
    assert!(jumps > 5, "{jumps}");
    let mut s = rigged_with(both_teams, 4, &[&[(R, DRAW2), (G, 1), (G, 2)], &[(R, DRAW2), (Y, 4), (Y, 5)], &[(B, 8), (Y, 2)], &[(G, 5), (G, 7)]], (R, 5), 1);
    play(&mut s, "b", R, DRAW2);
    // The stack is on c; a is c's teammate and jumps in to save them.
    let mut saves = 0;
    for k in 0..50 {
        let mut t = s.clone();
        t.rng = Rng::new(k);
        saves += matches!(Uno::bot(&mut t, "a"), Some(Action::Jump { .. })) as usize;
    }
    assert!(saves > 35, "{saves}");
}

#[test]
fn first_bot_picks_house_rules_now_and_then() {
    let mut picked = [0; 6];
    for seed in 0..60 {
        let mut s = Uno::setup(&players(4), seed);
        let Some(Action::Mode { single: false, rules: Some(r) }) = Uno::bot(&mut s, "a") else { panic!() };
        assert_eq!(r, r.fixed(4));
        for (i, on) in [r.jump_in, r.stack, r.stack4, r.random, r.teams, r.seven_zero].into_iter().enumerate() {
            picked[i] += on as usize;
        }
    }
    assert!(picked.iter().all(|&k| k > 5 && k < 55), "{picked:?}");
}

#[test]
fn public_view_never_shows_a_hand_with_house_rules() {
    let all = Rules { jump_in: true, stack: true, stack4: true, random: true, teams: true, seven_zero: true };
    for seed in 0..20 {
        let mut s = started_with(6, seed, false, all);
        let pids = s.order.clone();
        bot_playout::<Uno>(&mut s, &pids, (seed as usize * 13) % 120);
        if s.phase != Phase::Play {
            continue;
        }
        let mut public_ids: Vec<u64> = s.log.iter().filter_map(|m| m.card.map(|c| c.id as u64)).collect();
        public_ids.push(s.top().id as u64);
        let tv = serde_json::to_value(Uno::public_view(&s)).unwrap();
        let mut ids = vec![];
        collect_ids(&tv, &mut ids);
        for id in ids {
            assert!(public_ids.contains(&id), "seed {seed}: card {id} on the main screen");
        }
        // Each phone: its own hand and its teammates', never an opponent's.
        for me in &s.order {
            let v = serde_json::to_value(Uno::private_view(&s, me)).unwrap();
            let mut ids = vec![];
            collect_ids(&v, &mut ids);
            for id in ids {
                let owner = s.order.iter().find(|p| s.hand(p).iter().any(|c| c.id as u64 == id));
                match owner {
                    Some(o) => assert!(o == me || s.mates(me, o) || public_ids.contains(&id), "seed {seed}: {o}'s card {id} on {me}'s phone"),
                    None => assert!(public_ids.contains(&id), "seed {seed}: card {id} on {me}'s phone"),
                }
            }
        }
    }
}

// -------------------------------------------------------------------- 0/7

const SZ: Rules = Rules { jump_in: false, stack: false, stack4: false, random: false, teams: false, seven_zero: true };

fn ids(s: &State, pid: &str) -> Vec<u8> {
    let mut v: Vec<u8> = s.hand(pid).iter().map(|c| c.id).collect();
    v.sort();
    v
}

fn without(v: &[u8], id: u8) -> Vec<u8> {
    v.iter().copied().filter(|&x| x != id).collect()
}

fn seven(s: &mut State, pid: &str, c: Col, target: &str) {
    let id = id_of(s, pid, c, 7);
    act(s, pid, json!({"type": "play", "card": id, "target": target}));
}

fn kinds(s: &State) -> Vec<String> {
    s.log.iter().map(|m| m.kind.clone()).collect()
}

fn moved(s: &State) -> bool {
    kinds(s).iter().any(|k| k == "swap" || k == "rotate")
}

#[test]
fn zero_seven_is_off_by_default() {
    let mut s = rigged(3, &[&[(R, 7), (B, 2)], &[(R, 0), (Y, 9)], &[(G, 3), (Y, 8)]], (R, 5), 0);
    assert!(!s.rules.seven_zero);
    let c = ids(&s, "c");
    play(&mut s, "a", R, 7);
    assert_eq!(s.current(), "b", "a 7 needs no target without the rule");
    play(&mut s, "b", R, 0);
    assert_eq!(ids(&s, "c"), c, "no hand moved");
    assert_eq!(s.hand("a").len(), 1);
    assert_eq!(s.hand("b").len(), 1);
    assert!(!moved(&s));
}

#[test]
fn a_seven_swaps_hands_with_the_chosen_player() {
    let mut s = rigged_with(SZ, 3, &[&[(R, 7), (B, 2), (B, 3)], &[(R, 1), (Y, 9)], &[(G, 3), (Y, 8), (Y, 1), (G, 9)]], (R, 5), 0);
    let r7 = id_of(&s, "a", R, 7);
    // A target is needed: none, yourself or a stranger change nothing.
    unchanged(&mut s, "a", json!({"type": "play", "card": r7}));
    unchanged(&mut s, "a", json!({"type": "play", "card": r7, "target": "a"}));
    unchanged(&mut s, "a", json!({"type": "play", "card": r7, "target": "zz"}));
    unchanged(&mut s, "b", json!({"type": "play", "card": r7, "target": "c"}));
    let (a, c) = (ids(&s, "a"), ids(&s, "c"));
    seven(&mut s, "a", R, "c");
    assert_eq!(ids(&s, "a"), c, "a holds c's hand");
    assert_eq!(ids(&s, "c"), without(&a, r7), "c holds a's hand without the 7");
    assert_eq!(s.top().id, r7);
    assert_eq!(s.color, R);
    assert_eq!(s.current(), "b", "play goes on as usual");
    let m = s.log.last().unwrap();
    assert_eq!((m.kind.as_str(), m.by.as_str(), m.target.as_deref(), m.n), ("swap", "a", Some("c"), 4));
    assert_eq!(total(&s), DECK_SIZE);
    // Swapping with the next player is fine too, and a drawn 7 needs a target as well.
    let mut s = rigged_with(SZ, 2, &[&[(B, 2), (B, 3)], &[(R, 1), (Y, 9), (Y, 3)]], (R, 5), 0);
    let i = s.deck.iter().position(|c| c.c == R && c.v == 7).unwrap();
    let c7 = s.deck.remove(i);
    s.deck.push(c7);
    act(&mut s, "a", json!({"type": "draw"}));
    assert_eq!(s.drawn, Some(c7.id));
    unchanged(&mut s, "a", json!({"type": "play", "card": c7.id}));
    act(&mut s, "a", json!({"type": "play", "card": c7.id, "target": "b"}));
    assert_eq!(s.hand("a").len(), 3);
    assert_eq!(s.hand("b").len(), 2);
    assert_eq!(s.current(), "b");
}

#[test]
fn a_zero_passes_every_hand_on_in_the_direction_of_play() {
    let hands: &[&[(Col, u8)]] = &[&[(R, 0), (B, 2), (B, 3)], &[(Y, 1)], &[(G, 3), (Y, 8)], &[(G, 4), (G, 5), (G, 6), (G, 7)]];
    let mut s = rigged_with(SZ, 4, hands, (R, 5), 0);
    let r0 = id_of(&s, "a", R, 0);
    let before: Vec<Vec<u8>> = ["a", "b", "c", "d"].iter().map(|p| without(&ids(&s, p), r0)).collect();
    play(&mut s, "a", R, 0);
    // Clockwise: a's hand to b, b's to c, c's to d, d's to a.
    assert_eq!(ids(&s, "b"), before[0]);
    assert_eq!(ids(&s, "c"), before[1]);
    assert_eq!(ids(&s, "d"), before[2]);
    assert_eq!(ids(&s, "a"), before[3]);
    assert_eq!(s.current(), "b");
    let m = s.log.last().unwrap();
    assert_eq!((m.kind.as_str(), m.dir), ("rotate", Some(1)));
    // Counter-clockwise the other way round.
    let mut s = rigged_with(SZ, 4, hands, (R, 5), 0);
    s.dir = -1;
    play(&mut s, "a", R, 0);
    assert_eq!(ids(&s, "d"), before[0]);
    assert_eq!(ids(&s, "a"), before[1]);
    assert_eq!(ids(&s, "b"), before[2]);
    assert_eq!(ids(&s, "c"), before[3]);
    assert_eq!(s.current(), "d");
    assert_eq!(s.log.last().unwrap().dir, Some(-1));
    // With two players a 0 swaps the hands.
    let mut s = rigged_with(SZ, 2, &[&[(R, 0), (B, 2)], &[(Y, 1), (Y, 2), (Y, 3)]], (R, 5), 0);
    let r0 = id_of(&s, "a", R, 0);
    let (a, b) = (ids(&s, "a"), ids(&s, "b"));
    play(&mut s, "a", R, 0);
    assert_eq!(ids(&s, "a"), b);
    assert_eq!(ids(&s, "b"), without(&a, r0));
    assert_eq!(total(&s), DECK_SIZE);
}

#[test]
fn going_out_on_a_seven_or_a_zero_ends_the_round_without_swapping() {
    let mut s = rigged_with(SZ, 3, &[&[(R, 7)], &[(R, 1), (Y, 9)], &[(G, 3), (Y, 8)]], (R, 5), 0);
    s.seats.get_mut("a").unwrap().called = true;
    let (b, c) = (ids(&s, "b"), ids(&s, "c"));
    assert!(!s.needs_target("a", &card(R, 7)));
    let r7 = id_of(&s, "a", R, 7);
    act(&mut s, "a", json!({"type": "play", "card": r7}));
    assert_eq!(s.phase, Phase::Round);
    assert_eq!(s.result.as_ref().unwrap().winner, "a");
    assert_eq!((ids(&s, "b"), ids(&s, "c")), (b.clone(), c.clone()));
    assert!(!moved(&s));
    // A target given anyway is ignored.
    let mut s = rigged_with(SZ, 3, &[&[(R, 7)], &[(R, 1), (Y, 9)], &[(G, 3), (Y, 8)]], (R, 5), 0);
    seven(&mut s, "a", R, "b");
    assert_eq!(s.phase, Phase::Round);
    assert_eq!(ids(&s, "b"), b);
    let mut s = rigged_with(SZ, 3, &[&[(R, 0)], &[(R, 1), (Y, 9)], &[(G, 3), (Y, 8)]], (R, 5), 0);
    play(&mut s, "a", R, 0);
    assert_eq!(s.phase, Phase::Round);
    assert_eq!((ids(&s, "b"), ids(&s, "c")), (b, c));
    assert_eq!(s.result.as_ref().unwrap().points, 1 + 9 + 3 + 8);
    assert!(!moved(&s));
}

#[test]
fn a_seven_or_zero_turned_up_first_does_nothing() {
    let mut seen = 0;
    for seed in 0..300 {
        let s = started_with(3, seed, false, SZ);
        if matches!(s.top().v, 0 | 7) {
            seen += 1;
            assert!(s.order.iter().all(|p| s.hand(p).len() == HAND));
            assert!(!moved(&s));
            assert_eq!(s.turn, 0);
        }
    }
    assert!(seen > 5);
}

#[test]
fn a_jumped_in_seven_or_zero_still_swaps_or_passes() {
    let rules = Rules { jump_in: true, ..SZ };
    let mut s = rigged_with(rules, 3, &[&[(B, 3), (G, 1)], &[(B, 8), (Y, 4)], &[(B, 7), (Y, 2), (Y, 3)]], (B, 7), 0);
    let b7 = id_of(&s, "c", B, 7);
    unchanged(&mut s, "c", json!({"type": "jump", "card": b7}));
    unchanged(&mut s, "c", json!({"type": "jump", "card": b7, "target": "c"}));
    let (a, c) = (ids(&s, "a"), ids(&s, "c"));
    act(&mut s, "c", json!({"type": "jump", "card": b7, "target": "a"}));
    assert_eq!(ids(&s, "c"), a);
    assert_eq!(ids(&s, "a"), without(&c, b7));
    assert_eq!(s.current(), "a", "play goes on from the jumper");
    let k = kinds(&s);
    assert_eq!(k[k.len() - 3..], ["jump", "play", "swap"]);
    // A jumped-in 0 would pass hands on just the same, but with one 0 per
    // colour no 0 is ever identical to another. A jumped-in 7 that leaves one
    // card swaps it away.
    let mut s = rigged_with(rules, 3, &[&[(B, 3), (G, 1), (G, 2)], &[(B, 8), (Y, 4), (Y, 5)], &[(B, 7), (Y, 2)]], (B, 7), 0);
    let b7 = id_of(&s, "c", B, 7);
    act(&mut s, "c", json!({"type": "jump", "card": b7, "target": "b"}));
    assert_eq!(s.hand("b").len(), 1);
    assert_eq!(s.hand("c").len(), 3);
    assert_eq!(s.exposed, vec!["b"]);
    assert_eq!(s.current(), "a");
    // A jumped-in 7 that goes out just wins.
    let mut s = rigged_with(rules, 3, &[&[(B, 3), (G, 1)], &[(B, 8), (Y, 4)], &[(B, 7)]], (B, 7), 0);
    jump(&mut s, "c", B, 7);
    assert_eq!(s.phase, Phase::Round);
    assert_eq!(s.result.as_ref().unwrap().winner, "c");
}

#[test]
fn zero_seven_with_stacking() {
    // No 7 or 0 answers a stack: only Draw cards, or take it.
    let rules = Rules { stack: true, jump_in: true, ..SZ };
    let mut s = rigged_with(rules, 3, &[&[(R, DRAW2), (R, 1), (R, 2)], &[(R, 7), (R, 0), (B, 2)], &[(R, 7), (Y, 2), (Y, 3)]], (R, 5), 0);
    play(&mut s, "a", R, DRAW2);
    assert_eq!(s.stack.as_ref().unwrap().n, 2);
    assert!(s.playable("b").is_empty());
    let r7 = id_of(&s, "b", R, 7);
    unchanged(&mut s, "b", json!({"type": "play", "card": r7, "target": "a"}));
    assert!(s.jump_cards("c").is_empty(), "no jumping in with a 7 on a +2");
    act(&mut s, "b", json!({"type": "accept"}));
    assert_eq!(s.hand("b").len(), 5);
    // After the stack, c swaps with b, who now holds five.
    seven(&mut s, "c", R, "b");
    assert_eq!(s.hand("c").len(), 5);
    assert_eq!(s.hand("b").len(), 2);
    assert!(s.stack.is_none());
    // A stack after a swap works as before: a takes b's yellow +2, b holds a's red one.
    let rules = Rules { stack: true, ..SZ };
    let mut s = rigged_with(rules, 3, &[&[(R, 7), (R, DRAW2), (G, 1)], &[(Y, DRAW2), (B, 2)], &[(Y, 2), (Y, 3)]], (R, 5), 0);
    seven(&mut s, "a", R, "b");
    play(&mut s, "b", R, DRAW2);
    assert_eq!(s.stack.as_ref().unwrap().n, 2);
    assert!(s.playable("c").is_empty(), "c has no +2");
    act(&mut s, "c", json!({"type": "accept"}));
    assert_eq!(s.hand("c").len(), 4);
    assert_eq!(s.current(), "a");
}

#[test]
fn zero_seven_with_teams_and_the_partners_view() {
    let rules = Rules { teams: true, ..SZ };
    let hands: &[&[(Col, u8)]] = &[&[(R, 7), (R, 0), (B, 2), (B, 3)], &[(Y, 1), (Y, 2)], &[(G, 3), (G, 8), (G, 9)], &[(G, 4), (G, 5)]];
    let partner = |s: &State, me: &str| -> Vec<u8> {
        let v = serde_json::to_value(Uno::private_view(s, me)).unwrap();
        let mut x: Vec<u8> = v["partners"][0]["hand"].as_array().unwrap().iter().map(|c| c["id"].as_u64().unwrap() as u8).collect();
        x.sort();
        x
    };
    // Swapping with your own teammate is allowed.
    let mut s = rigged_with(rules, 4, hands, (R, 5), 0);
    let (a, c) = (ids(&s, "a"), ids(&s, "c"));
    seven(&mut s, "a", R, "c");
    let r7 = s.top().id;
    assert_eq!(ids(&s, "a"), c);
    assert_eq!(ids(&s, "c"), without(&a, r7));
    // Each phone sees the cards' new owners.
    assert_eq!(partner(&s, "c"), ids(&s, "a"));
    assert_eq!(partner(&s, "a"), ids(&s, "c"));
    // A swap with an opponent: b's partner d now sees b's new cards, a's partner c sees a's.
    let mut s = rigged_with(rules, 4, hands, (R, 5), 0);
    let r0 = id_of(&s, "a", R, 0);
    seven(&mut s, "a", R, "b");
    assert!(ids(&s, "b").contains(&r0), "a's cards now belong to b");
    assert_eq!(partner(&s, "d"), ids(&s, "b"));
    assert_eq!(partner(&s, "c"), ids(&s, "a"));
    let dv = serde_json::to_value(Uno::private_view(&s, "d")).unwrap().to_string();
    for id in ids(&s, "a") {
        assert!(!dv.contains(&format!("{{\"id\":{id},\"c\":")), "d never sees a's hand");
    }
    // A 0 in teams: every partner strip follows the pass.
    let mut s = rigged_with(rules, 4, hands, (R, 5), 0);
    play(&mut s, "a", R, 0);
    for (me, mate) in [("a", "c"), ("c", "a"), ("b", "d"), ("d", "b")] {
        assert_eq!(partner(&s, me), ids(&s, mate));
    }
}

#[test]
fn a_swap_that_leaves_one_card_opens_the_uno_window() {
    // a plays a 7 leaving one card and swaps it to c: c must call UNO.
    let mut s = rigged_with(SZ, 3, &[&[(R, 7), (B, 2)], &[(R, 1), (Y, 9), (Y, 4)], &[(G, 3), (Y, 8), (Y, 1)]], (R, 5), 0);
    act(&mut s, "a", json!({"type": "uno"}));
    assert!(s.seats["a"].called);
    seven(&mut s, "a", R, "c");
    assert!(!s.seats["a"].called, "the call went with the card");
    assert_eq!(s.hand("c").len(), 1);
    assert_eq!(s.exposed, vec!["c"]);
    assert!(s.can_uno("c"), "c can call it now");
    assert_eq!(s.catchable("b").as_deref(), Some("c"));
    assert_eq!(s.catchable("a").as_deref(), Some("c"));
    let pv = serde_json::to_value(Uno::public_view(&s)).unwrap();
    assert_eq!(pv["exposed"], json!(["c"]));
    assert_eq!(pv["players"]["c"]["uno"], false);
    let cv = serde_json::to_value(Uno::private_view(&s, "c")).unwrap();
    assert_eq!(cv["can_uno"], true);
    // c calls in time...
    let mut t = s.clone();
    act(&mut t, "c", json!({"type": "uno"}));
    assert!(t.exposed.is_empty());
    unchanged(&mut t, "b", json!({"type": "catch"}));
    // ...or is caught...
    let mut t = s.clone();
    act(&mut t, "b", json!({"type": "catch"}));
    assert_eq!(t.hand("c").len(), 3);
    // ...or the window closes when the next player (b) acts.
    act(&mut s, "b", json!({"type": "draw"}));
    assert!(s.catchable("a").is_none());
    // An earlier call doesn't survive a swap: b called on its one card, a takes it.
    let mut s = rigged_with(SZ, 3, &[&[(R, 7), (B, 2), (B, 4)], &[(Y, 9)], &[(G, 3), (Y, 8)]], (R, 5), 0);
    s.seats.get_mut("b").unwrap().called = true;
    seven(&mut s, "a", R, "b");
    assert_eq!(s.hand("a").len(), 1);
    assert!(!s.seats["a"].called && !s.seats["b"].called);
    assert_eq!(s.exposed, vec!["a"]);
    assert_eq!(s.catchable("c").as_deref(), Some("a"));
    // Teams: a teammate can't catch the swap's new one-card holder.
    let mut s = rigged_with(Rules { teams: true, ..SZ }, 4, &[&[(R, 7), (B, 2)], &[(R, 1), (Y, 9)], &[(G, 3), (Y, 8)], &[(G, 4), (G, 5)]], (R, 5), 0);
    seven(&mut s, "a", R, "c");
    assert_eq!(s.exposed, vec!["c"]);
    assert!(s.catchable("a").is_none(), "a and c are teammates");
    assert_eq!(s.catchable("d").as_deref(), Some("c"));
}

#[test]
fn a_pass_can_open_several_uno_windows() {
    let hands: &[&[(Col, u8)]] = &[&[(R, 0), (Y, 1)], &[(G, 2), (G, 3)], &[(B, 4)], &[(G, 5), (G, 6), (G, 7)]];
    let mut s = rigged_with(SZ, 4, hands, (R, 5), 0);
    s.seats.get_mut("c").unwrap().called = true;
    play(&mut s, "a", R, 0);
    // a's last card went to b, c's to d.
    assert_eq!(s.order.iter().map(|p| s.hand(p).len()).collect::<Vec<_>>(), vec![3, 1, 2, 1]);
    assert_eq!(s.exposed, vec!["b", "d"]);
    assert!(s.seats.values().all(|x| !x.called));
    assert_eq!(s.catchable("c").as_deref(), Some("b"));
    let pv = serde_json::to_value(Uno::public_view(&s)).unwrap();
    assert_eq!(pv["exposed"], json!(["b", "d"]));
    // Catch a chosen one, then the other.
    act(&mut s, "c", json!({"type": "catch", "target": "d"}));
    assert_eq!(s.hand("d").len(), 3);
    assert_eq!(s.exposed, vec!["b"]);
    unchanged(&mut s, "c", json!({"type": "catch", "target": "d"}));
    unchanged(&mut s, "b", json!({"type": "catch", "target": "b"}));
    act(&mut s, "a", json!({"type": "catch"}));
    assert_eq!(s.hand("b").len(), 3);
    // In teams nobody catches their teammate after a pass either.
    let mut s = rigged_with(Rules { teams: true, ..SZ }, 4, hands, (R, 5), 0);
    play(&mut s, "a", R, 0);
    assert_eq!(s.exposed, vec!["b", "d"]);
    assert!(s.catchable("b").is_none() && s.catchable("d").is_none(), "b and d are teammates");
    assert_eq!(s.catchable("a").as_deref(), Some("b"));
    // b, next up, calls UNO and then acts: d's window closes too.
    let mut s = rigged_with(SZ, 4, hands, (R, 5), 0);
    play(&mut s, "a", R, 0);
    act(&mut s, "b", json!({"type": "uno"}));
    assert_eq!(s.exposed, vec!["d"]);
    act(&mut s, "b", json!({"type": "draw"}));
    assert!(s.exposed.is_empty());
}

#[test]
fn states_saved_before_zero_seven_still_load() {
    let s = rigged_with(SZ, 3, &[&[(R, 1), (B, 2)], &[(R, 2), (Y, 9)], &[(R, 3), (Y, 8)]], (R, 5), 0);
    let mut v = serde_json::to_value(&s).unwrap();
    for (old, want) in [(json!(null), vec![]), (json!("b"), vec!["b".to_string()]), (json!(["a", "c"]), vec!["a".into(), "c".into()])] {
        v["exposed"] = old;
        v["rules"].as_object_mut().unwrap().remove("seven_zero");
        let t: State = serde_json::from_value(v.clone()).unwrap();
        assert_eq!(t.exposed, want);
        assert!(!t.rules.seven_zero);
    }
    // Actions without the new fields still parse.
    let _: Action = serde_json::from_value(json!({"type": "catch"})).unwrap();
    let _: Action = serde_json::from_value(json!({"type": "jump", "card": 3})).unwrap();
    let _: Action = serde_json::from_value(json!({"type": "play", "card": 3})).unwrap();
}

#[test]
fn bot_swaps_with_the_fewest_cards_or_its_teammate() {
    let s = rigged_with(SZ, 4, &[&[(R, 7), (B, 2), (B, 3), (B, 4), (G, 1)], &[(Y, 1), (Y, 2), (Y, 3)], &[(G, 3), (G, 8)], &[(G, 4), (G, 5), (G, 6), (G, 7)]], (R, 5), 0);
    for k in 0..20 {
        let mut t = s.clone();
        t.rng = Rng::new(k);
        match Uno::bot(&mut t, "a") {
            Some(Action::Play { card, target, .. }) => {
                assert_eq!(card, id_of(&s, "a", R, 7), "a 7 that swaps four cards for two is the best play");
                assert_eq!(target.as_deref(), Some("c"), "the fewest cards");
            }
            other => panic!("{other:?}"),
        }
    }
    // Teams (a & c against b & d): no opponent holds fewer than the bot's
    // two cards after the 7, so it swaps with its teammate.
    let rules = Rules { teams: true, ..SZ };
    let s = rigged_with(rules, 4, &[&[(R, 7), (B, 2), (B, 3)], &[(Y, 1), (Y, 2), (Y, 3)], &[(G, 3), (G, 8), (G, 9), (G, 2)], &[(G, 4), (G, 5), (G, 6)]], (R, 5), 0);
    assert_eq!(swap_pick(&s, "a", 2), "c");
    // An opponent with a single card is worth taking from.
    let s = rigged_with(rules, 4, &[&[(R, 7), (B, 2), (B, 3)], &[(Y, 1), (Y, 2), (Y, 3)], &[(G, 3), (G, 8), (G, 9)], &[(G, 4)]], (R, 5), 0);
    assert_eq!(swap_pick(&s, "a", 2), "d");
    // A 7 that would trade a small hand for a big one waits.
    let s = rigged_with(SZ, 3, &[&[(R, 7), (R, 2), (B, 9)], &[(Y, 1), (Y, 2), (Y, 3), (Y, 4)], &[(G, 3), (G, 8), (G, 9), (G, 4), (G, 5)]], (R, 5), 0);
    for k in 0..20 {
        let mut t = s.clone();
        t.rng = Rng::new(k);
        match Uno::bot(&mut t, "a") {
            Some(Action::Play { card, .. }) => assert_eq!(card, id_of(&s, "a", R, 2), "keeps the 7"),
            Some(Action::Uno) => {}
            other => panic!("{other:?}"),
        }
    }
    // A 0 is played without a target, and its jump-in with a 7 names one.
    let rules = Rules { jump_in: true, ..SZ };
    let s = rigged_with(rules, 3, &[&[(B, 3)], &[(B, 8), (Y, 4)], &[(B, 7), (Y, 2), (Y, 3)]], (B, 7), 1);
    let mut jumps = 0;
    for k in 0..40 {
        let mut t = s.clone();
        t.rng = Rng::new(k);
        if let Some(Action::Jump { target, .. }) = Uno::bot(&mut t, "c") {
            assert_eq!(target.as_deref(), Some("a"));
            jumps += 1;
        }
    }
    assert!(jumps > 5);
}

#[test]
fn bots_swap_and_pass_in_whole_games_and_never_waste_a_move() {
    let (mut swaps, mut rotates) = (0, 0);
    for (n, rules) in [(3, SZ), (4, Rules { teams: true, jump_in: true, ..SZ }), (5, Rules { stack: true, stack4: true, jump_in: true, ..SZ })] {
        for seed in 0..6 {
            let mut s = started_with(n, 900 + seed, true, rules);
            let pids = s.order.clone();
            let mut last = 0;
            for _ in 0..20_000 {
                let mut acted = false;
                for p in &pids {
                    let mut t = s.clone();
                    if let Some(a) = Uno::bot(&mut t, p) {
                        let before = serde_json::to_string(&t).unwrap();
                        let what = format!("{a:?}");
                        Uno::action(&mut t, p, a);
                        assert_ne!(serde_json::to_string(&t).unwrap(), before, "{p}: {what} was a no-op");
                        s = t;
                        acted = true;
                    }
                }
                for m in s.log.iter().filter(|m| m.seq > last) {
                    match m.kind.as_str() {
                        "swap" => swaps += 1,
                        "rotate" => rotates += 1,
                        _ => {}
                    }
                }
                last = s.seq;
                assert_eq!(total(&s), DECK_SIZE);
                if !acted {
                    break;
                }
            }
            assert_eq!(s.phase, Phase::Over, "n={n} seed={seed}");
        }
    }
    assert!(swaps > 5 && rotates > 3, "swaps {swaps}, rotates {rotates}");
}

#[test]
fn no_hand_leaks_after_swaps_and_passes() {
    let all = Rules { jump_in: true, stack: true, stack4: true, random: true, teams: true, seven_zero: true };
    let mut checked = 0;
    for (n, rules) in [(4, all), (3, SZ), (6, Rules { teams: true, ..SZ })] {
        for seed in 0..8 {
            let mut s = started_with(n, 40 + seed, true, rules);
            let pids = s.order.clone();
            let mut last = 0;
            for _ in 0..4_000 {
                let before = s.seq;
                bot_playout::<Uno>(&mut s, &pids, 1);
                if s.seq == before || s.phase != Phase::Play {
                    break;
                }
                let fresh = s.log.iter().any(|m| m.seq > last && (m.kind == "swap" || m.kind == "rotate"));
                last = s.seq;
                if !fresh {
                    continue;
                }
                checked += 1;
                let mut public_ids: Vec<u64> = s.log.iter().filter_map(|m| m.card.map(|c| c.id as u64)).collect();
                public_ids.push(s.top().id as u64);
                let tv = serde_json::to_value(Uno::public_view(&s)).unwrap();
                let mut seen = vec![];
                collect_ids(&tv, &mut seen);
                assert!(seen.iter().all(|id| public_ids.contains(id)), "a hand on the main screen after a swap");
                // The main screen shows the new counts.
                for p in &s.order {
                    assert_eq!(tv["players"][p]["cards"].as_u64().unwrap() as usize, s.hand(p).len());
                }
                for me in &s.order {
                    let v = serde_json::to_value(Uno::private_view(&s, me)).unwrap();
                    let mut mine: Vec<u64> = v["hand"].as_array().unwrap().iter().map(|c| c["id"].as_u64().unwrap()).collect();
                    mine.sort();
                    assert_eq!(mine, ids(&s, me).into_iter().map(u64::from).collect::<Vec<_>>(), "{me}'s phone shows its new hand");
                    let mut seen = vec![];
                    collect_ids(&v, &mut seen);
                    for id in seen {
                        let owner = s.order.iter().find(|p| s.hand(p).iter().any(|c| c.id as u64 == id));
                        match owner {
                            Some(o) => assert!(o == me || s.mates(me, o) || public_ids.contains(&id), "{o}'s card {id} on {me}'s phone after a swap"),
                            None => assert!(public_ids.contains(&id)),
                        }
                    }
                }
            }
        }
    }
    assert!(checked > 10, "checked {checked} swaps");
}
