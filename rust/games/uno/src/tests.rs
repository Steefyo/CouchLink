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
    s.exposed = None;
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
    assert!(s.exposed.is_none());
    assert!(s.catchable("b").is_none());
    let v = serde_json::to_value(Uno::public_view(&s)).unwrap();
    assert_eq!(v["players"]["a"]["uno"], true);
}

#[test]
fn forgetting_uno_can_be_caught_for_two() {
    let mut s = rigged(3, &[&[(R, 1), (B, 2)], &[(R, 2), (Y, 9)], &[(R, 3), (Y, 8)]], (R, 5), 0);
    play(&mut s, "a", R, 1);
    assert_eq!(s.exposed.as_deref(), Some("a"));
    assert!(s.catchable("a").is_none(), "no catching yourself");
    assert_eq!(s.catchable("c").as_deref(), Some("a"), "anyone can catch, not only the next player");
    act(&mut s, "c", json!({"type": "catch"}));
    assert_eq!(s.hand("a").len(), 3);
    assert_eq!(s.seats["a"].buzz, 1);
    assert!(s.exposed.is_none());
    act(&mut s, "b", json!({"type": "catch"}));
    assert_eq!(s.hand("a").len(), 3, "caught once");
    assert_eq!(s.current(), "b", "catching doesn't change the turn");
}

#[test]
fn a_late_call_still_counts_until_someone_catches() {
    let mut s = rigged(3, &[&[(R, 1), (B, 2)], &[(R, 2), (Y, 9)], &[(R, 3), (Y, 8)]], (R, 5), 0);
    play(&mut s, "a", R, 1);
    act(&mut s, "a", json!({"type": "uno"}));
    assert!(s.exposed.is_none());
    act(&mut s, "b", json!({"type": "catch"}));
    assert_eq!(s.hand("a").len(), 1);
}

#[test]
fn the_window_closes_when_the_next_player_acts() {
    let mut s = rigged(3, &[&[(R, 1), (B, 2)], &[(R, 2), (Y, 9), (Y, 7)], &[(R, 3), (Y, 8)]], (R, 5), 0);
    play(&mut s, "a", R, 1);
    play(&mut s, "b", R, 2);
    assert!(s.exposed.is_none());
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
                    // bots chose "to 500"
                    assert!(s.seats[&w].score >= GOAL);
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
    assert!(matches!(Uno::bot(&mut s, "a"), Some(Action::Mode { single: false })));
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
        // Every card id on the TV is the top card or one that was played.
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
                assert!(!text.contains(&needle) || public_ids.contains(&(c.id as u64)), "hand card {} on the TV", c.id);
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
    assert_eq!(pv["exposed"], "a");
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
