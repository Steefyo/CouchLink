use super::*;
use couchlink_core::{bot_playout, json_action, json_bot_step, json_private_view, json_public_view, json_setup, players};
use serde_json::{json, Value};

fn act(s: &mut State, pid: &str, a: Value) {
    SkipBo::action(s, pid, serde_json::from_value(a).unwrap());
}

fn started(n: usize, seed: u64, teams: bool, quick: bool) -> State {
    let mut s = SkipBo::setup(&players(n), seed);
    act(&mut s, "a", json!({"type": "start", "teams": teams, "quick": quick}));
    s
}

fn total(s: &State) -> usize {
    s.deck.len()
        + s.build.iter().map(Vec::len).sum::<usize>()
        + s.seats.values().map(|x| x.stock.len() + x.hand.len() + x.discards.iter().map(Vec::len).sum::<usize>()).sum::<usize>()
}

/// Takes one card of value `v` out of the draw pile, so every card stays
/// accounted for.
fn pull(s: &mut State, v: u8) -> u8 {
    let i = s.deck.iter().position(|&c| c == v).expect("card in deck");
    s.deck.remove(i)
}

/// Gives `pid` exactly this hand (the old one goes back into the deck).
fn set_hand(s: &mut State, pid: &str, cards: &[u8]) {
    let old = std::mem::take(&mut s.seats.get_mut(pid).unwrap().hand);
    s.deck.extend(old);
    let hand = cards.iter().map(|&c| pull(s, c)).collect();
    s.seats.get_mut(pid).unwrap().hand = hand;
}

/// Puts `v` on top of `pid`'s stockpile (swapping the old top into the deck).
fn set_stock_top(s: &mut State, pid: &str, v: u8) {
    let c = pull(s, v);
    let st = &mut s.seats.get_mut(pid).unwrap().stock;
    let old = st.pop().unwrap();
    st.push(c);
    s.deck.push(old);
}

/// Builds pile `p` up to `len` with cards from the deck.
fn set_pile(s: &mut State, p: usize, len: usize) {
    let old = std::mem::take(&mut s.build[p]);
    s.deck.extend(old);
    for v in 1..=len as u8 {
        let c = pull(s, v);
        s.build[p].push(c);
    }
}

fn play_hand(s: &mut State, pid: &str, card: u8, pile: usize) {
    act(s, pid, json!({"type": "play", "from": "hand", "card": card, "pile": pile}));
}

// ------------------------------------------------------------------ setup

#[test]
fn the_deck_holds_162_cards() {
    let d = full_deck();
    assert_eq!(d.len(), DECK_SIZE);
    assert_eq!(d.iter().filter(|&&c| c == WILD).count(), 18);
    for v in 1..=12 {
        assert_eq!(d.iter().filter(|&&c| c == v).count(), 12);
    }
}

#[test]
fn setup_waits_for_the_first_seat() {
    let mut s = SkipBo::setup(&players(3), 1);
    assert_eq!(s.phase, Phase::Setup);
    act(&mut s, "b", json!({"type": "start"}));
    assert_eq!(s.phase, Phase::Setup, "only the first seat starts");
    act(&mut s, "a", json!({"type": "start"}));
    assert_eq!(s.phase, Phase::Play);
}

#[test]
fn deal_sizes_follow_the_player_count() {
    for n in 2..=6 {
        for quick in [false, true] {
            let s = started(n, n as u64, false, quick);
            let want = stock_size(n, quick);
            assert_eq!(want, match (n <= 4, quick) { (true, false) => 30, (false, false) => 20, (true, true) => 15, _ => 10 });
            for p in &s.order {
                assert_eq!(s.seats[p].stock.len(), want);
                assert_eq!(s.seats[p].discards.len(), PILES);
            }
            assert_eq!(s.seats["a"].hand.len(), HAND, "the first player draws five");
            assert!(s.order[1..].iter().all(|p| s.seats[p].hand.is_empty()), "the others draw on their turn");
            assert_eq!(total(&s), DECK_SIZE);
            assert_eq!(s.current(), "a");
        }
    }
}

#[test]
fn teams_only_with_four_or_six() {
    assert!(!started(3, 1, true, false).teams);
    assert!(!started(5, 1, true, false).teams);
    let s = started(4, 1, true, false);
    assert!(s.teams);
    assert_eq!(s.mate("a").as_deref(), Some("c"));
    assert_eq!(s.mate("b").as_deref(), Some("d"));
    let s = started(6, 1, true, false);
    assert_eq!(s.mate("a").as_deref(), Some("d"));
    assert_eq!(s.mate("c").as_deref(), Some("f"));
    assert_eq!(s.team("e"), Some(1));
}

// --------------------------------------------------------------- legality

#[test]
fn building_piles_go_up_one_at_a_time() {
    let mut s = started(2, 3, false, false);
    set_hand(&mut s, "a", &[1, 2, 5, 9, WILD]);
    play_hand(&mut s, "a", 5, 0);
    assert!(s.build[0].is_empty(), "a pile starts with a 1");
    play_hand(&mut s, "a", 1, 0);
    play_hand(&mut s, "a", 2, 0);
    assert_eq!(s.build[0], vec![1, 2]);
    play_hand(&mut s, "a", 9, 0);
    assert_eq!(s.build[0].len(), 2, "9 doesn't go on a 2");
    play_hand(&mut s, "a", WILD, 0);
    assert_eq!(s.build[0].len(), 3, "a wild counts as the 3");
    assert_eq!(s.log.last().unwrap().value, 3);
    play_hand(&mut s, "a", 3, 0);
    assert_eq!(s.build[0].len(), 3, "no 3 on a wild that was a 3");
    assert!(fits(4, 3) && fits(WILD, 0) && !fits(WILD, 12));
    assert_eq!(total(&s), DECK_SIZE);
}

#[test]
fn out_of_turn_and_out_of_phase_actions_change_nothing() {
    let mut s = SkipBo::setup(&players(2), 4);
    let before = serde_json::to_string(&s).unwrap();
    play_hand(&mut s, "a", 1, 0);
    act(&mut s, "a", json!({"type": "rematch"}));
    act(&mut s, "zz", json!({"type": "start"}));
    assert_eq!(serde_json::to_string(&s).unwrap(), before);

    let mut s = started(2, 4, false, false);
    let before = serde_json::to_string(&s).unwrap();
    act(&mut s, "b", json!({"type": "discard", "card": 1, "pile": 0}));
    act(&mut s, "b", json!({"type": "play", "from": "stock", "pile": 0}));
    act(&mut s, "a", json!({"type": "play", "from": "mate_stock", "pile": 0}));
    act(&mut s, "a", json!({"type": "play", "from": "discard", "i": 0, "pile": 0}));
    act(&mut s, "a", json!({"type": "play", "from": "hand", "card": 1, "pile": 9}));
    act(&mut s, "a", json!({"type": "pass"}));
    act(&mut s, "a", json!({"type": "rematch"}));
    act(&mut s, "a", json!({"type": "start"}));
    let c = s.seats["a"].hand[0];
    act(&mut s, "a", json!({"type": "discard", "card": c, "pile": 4}));
    let missing = (1..=12).find(|v| !s.seats["a"].hand.contains(v)).unwrap();
    act(&mut s, "a", json!({"type": "discard", "card": missing, "pile": 0}));
    assert_eq!(serde_json::to_string(&s).unwrap(), before);
}

#[test]
fn discarding_ends_the_turn_and_the_next_player_draws() {
    let mut s = started(3, 5, false, false);
    let c = s.seats["a"].hand[0];
    act(&mut s, "a", json!({"type": "discard", "card": c, "pile": 2}));
    assert_eq!(s.seats["a"].discards[2], vec![c]);
    assert_eq!(s.seats["a"].hand.len(), HAND - 1);
    assert_eq!(s.current(), "b");
    assert_eq!(s.seats["b"].hand.len(), HAND);
    // Next time round, a is topped back up to five.
    for p in ["b", "c"] {
        let c = s.seats[p].hand[0];
        act(&mut s, p, json!({"type": "discard", "card": c, "pile": 0}));
    }
    assert_eq!(s.current(), "a");
    assert_eq!(s.seats["a"].hand.len(), HAND);
    assert_eq!(total(&s), DECK_SIZE);
}

#[test]
fn discard_tops_and_the_stockpile_can_be_played() {
    let mut s = started(2, 6, false, false);
    set_hand(&mut s, "a", &[1, 4, 7, 8, 9]);
    act(&mut s, "a", json!({"type": "discard", "card": 1, "pile": 3}));
    let c = s.seats["b"].hand[0];
    act(&mut s, "b", json!({"type": "discard", "card": c, "pile": 0}));
    let six = pull(&mut s, 6);
    s.seats.get_mut("a").unwrap().discards[3].insert(0, six);
    // a's discard pile 3 is [6, 1]: only the 1 is playable.
    act(&mut s, "a", json!({"type": "play", "from": "discard", "i": 3, "pile": 1}));
    assert_eq!(s.build[1], vec![1]);
    assert_eq!(s.seats["a"].discards[3], vec![6]);
    set_stock_top(&mut s, "a", 2);
    let left = s.seats["a"].stock.len();
    act(&mut s, "a", json!({"type": "play", "from": "stock", "pile": 1}));
    assert_eq!(s.build[1], vec![1, 2]);
    assert_eq!(s.seats["a"].stock.len(), left - 1);
    let m = s.log.last().unwrap();
    assert_eq!((m.kind.as_str(), m.from, m.n), ("play", Some(Src::Stock), (left - 1) as u32));
    assert_eq!(total(&s), DECK_SIZE);
}

#[test]
fn an_empty_hand_mid_turn_draws_five_more() {
    let mut s = started(2, 7, false, false);
    set_hand(&mut s, "a", &[1, 2, 3, 4, 5]);
    for v in 1..=5 {
        play_hand(&mut s, "a", v, 0);
    }
    assert_eq!(s.build[0].len(), 5);
    assert_eq!(s.seats["a"].hand.len(), HAND);
    assert_eq!(s.current(), "a", "still a's turn");
    assert!(s.log.iter().any(|m| m.kind == "refill" && m.n == 5));
}

#[test]
fn a_pile_reaching_twelve_is_cleared_into_the_draw_pile() {
    let mut s = started(2, 8, false, false);
    set_pile(&mut s, 2, 11);
    set_hand(&mut s, "a", &[12, 3, 3, 3, 3]);
    let deck = s.deck.len();
    play_hand(&mut s, "a", 12, 2);
    assert!(s.build[2].is_empty());
    assert_eq!(s.deck.len(), deck + 12);
    let m = s.log.last().unwrap();
    assert_eq!((m.kind.as_str(), m.pile), ("complete", Some(2)));
    assert_eq!(total(&s), DECK_SIZE);
    // A wild can also be the 12.
    set_pile(&mut s, 1, 11);
    set_hand(&mut s, "a", &[WILD, 3, 3, 3, 3]);
    play_hand(&mut s, "a", WILD, 1);
    assert!(s.build[1].is_empty());
}

#[test]
fn emptying_the_stockpile_wins() {
    let mut s = started(2, 9, false, true);
    let st = &mut s.seats.get_mut("a").unwrap().stock;
    let rest: Vec<u8> = st.drain(..st.len() - 1).collect();
    s.deck.extend(rest);
    set_stock_top(&mut s, "a", 1);
    act(&mut s, "a", json!({"type": "play", "from": "stock", "pile": 0}));
    assert_eq!(s.phase, Phase::Over);
    assert_eq!(s.winners, vec!["a".to_string()]);
    assert_eq!(s.log.last().unwrap().kind, "win");
    let pv = SkipBo::private_view(&s, "b");
    assert!(pv.mine.as_ref().unwrap().can_rematch);
    // Rematch: a fresh deal, the next player starts.
    act(&mut s, "b", json!({"type": "rematch"}));
    assert_eq!(s.phase, Phase::Play);
    assert_eq!(s.current(), "b");
    assert!(s.winners.is_empty());
    assert_eq!(s.seats["a"].stock.len(), 15);
    assert_eq!(total(&s), DECK_SIZE);
    assert_eq!(s.games, 2);
}

#[test]
fn back_to_the_options() {
    let mut s = started(2, 9, false, true);
    s.phase = Phase::Over;
    act(&mut s, "b", json!({"type": "rules"}));
    assert_eq!(s.phase, Phase::Over, "only the first seat");
    act(&mut s, "a", json!({"type": "rules"}));
    assert_eq!(s.phase, Phase::Setup);
    act(&mut s, "a", json!({"type": "start", "quick": false}));
    assert_eq!(s.seats["b"].stock.len(), 30);
    assert_eq!(total(&s), DECK_SIZE);
}

#[test]
fn partners_share_stockpiles_and_discards_and_win_together() {
    let mut s = started(4, 10, true, true);
    // a plays from c's stockpile and discard piles, never b's.
    set_stock_top(&mut s, "c", 1);
    act(&mut s, "a", json!({"type": "play", "from": "mate_stock", "pile": 0}));
    assert_eq!(s.build[0].len(), 1);
    assert_eq!(s.log.last().unwrap().from, Some(Src::MateStock));
    let c2 = pull(&mut s, 2);
    s.seats.get_mut("c").unwrap().discards[1].push(c2);
    act(&mut s, "a", json!({"type": "play", "from": "mate_discard", "i": 1, "pile": 0}));
    assert_eq!(s.build[0].len(), 2);
    // a empties their own stockpile: no win while c still has cards.
    let st = &mut s.seats.get_mut("a").unwrap().stock;
    let rest: Vec<u8> = st.drain(..st.len() - 1).collect();
    s.deck.extend(rest);
    set_stock_top(&mut s, "a", 3);
    act(&mut s, "a", json!({"type": "play", "from": "stock", "pile": 0}));
    assert_eq!(s.phase, Phase::Play);
    assert!(s.seats["a"].stock.is_empty());
    // Then c's last card wins for both.
    let st = &mut s.seats.get_mut("c").unwrap().stock;
    let rest: Vec<u8> = st.drain(..st.len() - 1).collect();
    s.deck.extend(rest);
    set_stock_top(&mut s, "c", 4);
    act(&mut s, "a", json!({"type": "play", "from": "mate_stock", "pile": 0}));
    assert_eq!(s.phase, Phase::Over);
    assert_eq!(s.winners, vec!["a".to_string(), "c".to_string()]);
    assert_eq!(total(&s), DECK_SIZE);
}

#[test]
fn a_blocked_game_ends_with_the_fewest_stockpile_cards() {
    let mut s = started(2, 11, false, false);
    // Empty the draw pile into the building piles' way: hands are emptied.
    let mut parked = std::mem::take(&mut s.deck);
    for p in ["a", "b"] {
        parked.append(&mut s.seats.get_mut(p).unwrap().hand);
    }
    s.seats.get_mut("b").unwrap().stock.pop().map(|c| parked.push(c));
    // Nothing on the stock tops fits: make them 12s on empty piles.
    for p in ["a", "b"] {
        let st = &mut s.seats.get_mut(p).unwrap().stock;
        let old = st.pop().unwrap();
        let i = parked.iter().position(|&c| c == 12).unwrap();
        st.push(parked.remove(i));
        parked.push(old);
    }
    s.seats.get_mut("a").unwrap().discards[0] = parked;
    // Keep the discard top useless too.
    s.seats.get_mut("a").unwrap().discards[0].push(12);
    assert!(s.deck.is_empty());
    for _ in 0..4 {
        let p = s.current().to_string();
        act(&mut s, &p, json!({"type": "pass"}));
    }
    assert_eq!(s.phase, Phase::Over);
    assert!(s.stalemate);
    assert_eq!(s.winners, vec!["b".to_string()], "b has one card fewer");
}

// -------------------------------------------------------------------- bot

#[test]
fn the_bot_plays_its_stockpile_card_first() {
    let mut s = started(2, 12, false, false);
    set_pile(&mut s, 0, 4);
    set_stock_top(&mut s, "a", 5);
    set_hand(&mut s, "a", &[1, 5, 6, 7, 8]);
    assert_eq!(SkipBo::bot(&mut s, "a"), Some(Action::Play { from: Src::Stock, card: 0, i: 0, pile: 0 }));
}

#[test]
fn the_bot_chains_hand_cards_to_reach_its_stockpile() {
    let mut s = started(2, 13, false, false);
    set_pile(&mut s, 1, 2);
    set_stock_top(&mut s, "a", 6);
    set_stock_top(&mut s, "b", 11);
    set_hand(&mut s, "a", &[3, 4, 5, 9, WILD]);
    for _ in 0..3 {
        let a = SkipBo::bot(&mut s, "a").unwrap();
        assert!(matches!(a, Action::Play { from: Src::Hand, pile: 1, .. }), "{a:?}");
        SkipBo::action(&mut s, "a", a);
    }
    assert_eq!(SkipBo::bot(&mut s, "a"), Some(Action::Play { from: Src::Stock, card: 0, i: 0, pile: 1 }));
    assert!(s.seats["a"].hand.contains(&WILD), "no wild needed");
}

#[test]
fn the_bot_fills_a_gap_with_a_wild_only_for_its_stockpile() {
    let mut s = started(2, 14, false, false);
    set_stock_top(&mut s, "a", 4);
    set_stock_top(&mut s, "b", 10);
    set_hand(&mut s, "a", &[1, 3, 9, 9, WILD]);
    let a = SkipBo::bot(&mut s, "a").unwrap();
    SkipBo::action(&mut s, "a", a);
    let a = SkipBo::bot(&mut s, "a").unwrap();
    assert_eq!(a, Action::Play { from: Src::Hand, card: WILD, i: 0, pile: 0 });
    // Without a stockpile card to reach, the wild stays in hand.
    let mut s = started(2, 14, false, false);
    set_stock_top(&mut s, "a", 12);
    set_stock_top(&mut s, "b", 10);
    set_hand(&mut s, "a", &[9, 9, 9, 9, WILD]);
    let a = SkipBo::bot(&mut s, "a").unwrap();
    assert!(matches!(a, Action::Discard { card: 9, .. }), "{a:?}");
}

#[test]
fn the_bot_does_not_set_up_an_opponents_stockpile() {
    let mut s = started(2, 15, false, false);
    set_stock_top(&mut s, "a", 12);
    set_stock_top(&mut s, "b", 2);
    set_hand(&mut s, "a", &[1, 9, 9, 9, 9]);
    let a = SkipBo::bot(&mut s, "a").unwrap();
    assert!(matches!(a, Action::Discard { .. }), "a 1 would let b play their 2: {a:?}");
}

#[test]
fn the_bot_discards_into_descending_runs() {
    let mut s = started(2, 16, false, false);
    set_stock_top(&mut s, "a", 12);
    set_stock_top(&mut s, "b", 12);
    set_pile(&mut s, 0, 0);
    let c = pull(&mut s, 9);
    s.seats.get_mut("a").unwrap().discards[2].push(c);
    set_hand(&mut s, "a", &[8, 11, 11, 11, 11]);
    // 11s could start an empty pile, but 8 on 9 continues a run.
    assert_eq!(SkipBo::bot(&mut s, "a"), Some(Action::Discard { card: 8, pile: 2 }));
}

#[test]
fn bots_play_whole_games() {
    for n in 2..=6 {
        for teams in [false, true] {
            if teams && !teams_ok(n) {
                continue;
            }
            for seed in 0..4 {
                let mut s = started(n, seed * 31 + n as u64, teams, seed % 2 == 1);
                let pids = s.order.clone();
                let steps = bot_playout::<SkipBo>(&mut s, &pids, 60_000);
                assert_eq!(s.phase, Phase::Over, "n={n} teams={teams} seed={seed} after {steps} steps");
                assert!(!s.winners.is_empty());
                assert_eq!(total(&s), DECK_SIZE);
                if !s.stalemate {
                    let w = &s.winners[0];
                    assert!(s.seats[w].stock.is_empty());
                }
            }
        }
    }
}

#[test]
fn an_all_bot_table_starts_by_itself() {
    let mut s = SkipBo::setup(&players(4), 9);
    assert!(SkipBo::bot(&mut s, "b").is_none());
    let pids = s.order.clone();
    bot_playout::<SkipBo>(&mut s, &pids, 60_000);
    assert_eq!(s.phase, Phase::Over);
    assert!(SkipBo::bot(&mut s, "a").is_none(), "idle at game over");
}

#[test]
fn bot_never_returns_a_no_op() {
    for seed in 0..10 {
        let n = 2 + seed as usize % 5;
        let mut s = started(n, seed, teams_ok(n) && seed % 3 == 0, true);
        for _ in 0..5000 {
            if s.phase == Phase::Over {
                break;
            }
            let mut acted = false;
            for p in s.order.clone() {
                let Some(a) = SkipBo::bot(&mut s, &p) else { continue };
                let before = serde_json::to_string(&s).unwrap();
                SkipBo::action(&mut s, &p, a.clone());
                assert_ne!(serde_json::to_string(&s).unwrap(), before, "no-op {a:?}");
                acted = true;
            }
            assert!(acted, "someone always moves");
        }
        assert_eq!(s.phase, Phase::Over);
    }
}

#[test]
fn a_seat_can_turn_into_a_bot_mid_game() {
    let mut s = started(3, 17, false, false);
    let c = s.seats["a"].hand[0];
    play_hand(&mut s, "a", c, 0);
    let pids = s.order.clone();
    bot_playout::<SkipBo>(&mut s, &pids, 60_000);
    assert_eq!(s.phase, Phase::Over);
}

#[test]
fn the_bot_is_fast() {
    let mut s = started(6, 18, true, false);
    let t = std::time::Instant::now();
    let mut k = 0;
    while s.phase == Phase::Play && k < 2000 {
        let p = s.current().to_string();
        let a = SkipBo::bot(&mut s, &p).unwrap();
        SkipBo::action(&mut s, &p, a);
        k += 1;
    }
    assert!(t.elapsed().as_secs_f64() / (k as f64) < 0.005, "{k} moves in {:?}", t.elapsed());
}

// ------------------------------------------------------------------ views

#[test]
fn json_bridge_round_trip() {
    let st = json_setup::<SkipBo>(&serde_json::to_string(&players(3)).unwrap(), 5).unwrap();
    let st = json_action::<SkipBo>(&st, "a", r#"{"type":"start","teams":false,"quick":true}"#).unwrap();
    let s: State = serde_json::from_str(&st).unwrap();
    assert_eq!(s.phase, Phase::Play);
    assert!(json_action::<SkipBo>(&st, "a", r#"{"type":"nonsense"}"#).is_err());
    let again: State = serde_json::from_str(&serde_json::to_string(&s).unwrap()).unwrap();
    assert_eq!(serde_json::to_string(&again).unwrap(), st);
    assert!(json_bot_step::<SkipBo>(&st, "a").unwrap().is_some(), "the bot moves");
    assert!(json_bot_step::<SkipBo>(&st, "b").unwrap().is_none(), "not b's turn");
    assert!(json_bot_step::<SkipBo>(&st, "zz").unwrap().is_none());
    let pv: Value = serde_json::from_str(&json_public_view::<SkipBo>(&st).unwrap()).unwrap();
    assert_eq!(pv["players"]["a"]["hand"], 5);
    assert_eq!(pv["build"].as_array().unwrap().len(), 4);
    let me: Value = serde_json::from_str(&json_private_view::<SkipBo>(&st, "a").unwrap()).unwrap();
    assert_eq!(me["hand"].as_array().unwrap().len(), 5);
    assert_eq!(me["my_turn"], true);
    let spec: Value = serde_json::from_str(&json_private_view::<SkipBo>(&st, "zz").unwrap()).unwrap();
    assert_eq!(spec["spectator"], true);
    assert!(spec.get("hand").is_none());
}

#[test]
fn the_public_view_hides_hands_stockpiles_and_the_deck() {
    let mut s = started(4, 19, true, false);
    let pids = s.order.clone();
    bot_playout::<SkipBo>(&mut s, &pids, 40);
    let pv = serde_json::to_value(SkipBo::public_view(&s)).unwrap();
    let text = pv.to_string();
    assert!(pv["deck"].is_u64(), "the draw pile is a count");
    for p in &s.order {
        let x = &pv["players"][p];
        assert!(x["hand"].is_u64(), "hands are counts");
        assert!(x["stock"].is_u64(), "stockpiles are counts");
        assert_eq!(x["top"], json!(s.seats[p].stock.last()));
        let keys: Vec<&String> = x.as_object().unwrap().keys().collect();
        assert_eq!(keys.len(), 6, "{keys:?}");
    }
    assert!(!text.contains("\"rng\""));
    // A teammate's view still holds only your own hand.
    let me = serde_json::to_value(SkipBo::private_view(&s, "a")).unwrap();
    assert_eq!(me["hand"], json!(s.seats["a"].hand));
    assert!(me["players"]["c"]["hand"].is_u64());
}
