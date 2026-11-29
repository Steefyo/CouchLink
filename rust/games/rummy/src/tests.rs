use super::*;
use couchlink_core::{bot_playout, json_action, json_bot_step, json_private_view, json_public_view, json_setup, players};
use serde_json::{json, Value};

fn act(s: &mut State, pid: &str, a: Value) {
    Rummy::action(s, pid, serde_json::from_value(a).unwrap());
}

fn started(n: usize, seed: u64, variant: &str, target: u32) -> State {
    let mut s = Rummy::setup(&players(n), seed);
    act(&mut s, "a", json!({"type": "start", "variant": variant, "target": target}));
    s
}

fn total(s: &State) -> usize {
    s.stock.len() + s.discard.len() + s.melds.iter().map(|m| m.cards.len()).sum::<usize>()
        + s.seats.values().map(|x| x.hand.len()).sum::<usize>()
}

const S: u8 = 0;
const H: u8 = 1;
const C: u8 = 2;
const D: u8 = 3;

fn c(r: u8, s: u8) -> Card {
    Card { id: s * 13 + r - 1, r, s }
}

/// A started hand with chosen hands and discard top, taken out of the
/// real deck so every card stays accounted for. `a` is to move.
fn rigged(n: usize, variant: &str, hands: &[&[(u8, u8)]], top: (u8, u8)) -> State {
    let mut s = started(n, 1, variant, 100);
    let decks = if n >= 5 { 2 } else { 1 };
    let mut pool = deck(decks);
    let mut take = |r: u8, su: u8| {
        let i = pool.iter().position(|x| x.r == r && x.s == su).expect("card left in deck");
        pool.remove(i)
    };
    let t = take(top.0, top.1);
    for (i, h) in hands.iter().enumerate() {
        let pid = s.order[i].clone();
        s.seats.get_mut(&pid).unwrap().hand = h.iter().map(|&(r, su)| take(r, su)).collect();
    }
    for i in hands.len()..n {
        let pid = s.order[i].clone();
        let k = s.deal_size();
        s.seats.get_mut(&pid).unwrap().hand = pool.split_off(pool.len() - k);
    }
    s.discard = vec![t];
    s.stock = pool;
    s.turn = 0;
    s.drawn = false;
    s.took = None;
    s.melds.clear();
    assert_eq!(total(&s), 52 * decks);
    s
}

/// Puts card (r, su) on top of the stock, swapping it out of a hand that
/// was dealt at random if need be.
fn stock_top(s: &mut State, r: u8, su: u8) {
    if let Some(i) = s.stock.iter().position(|x| x.r == r && x.s == su) {
        let k = s.stock.remove(i);
        s.stock.push(k);
        return;
    }
    let spare = s.stock.pop().unwrap();
    for seat in s.seats.values_mut() {
        if let Some(i) = seat.hand.iter().position(|x| x.r == r && x.s == su) {
            let k = std::mem::replace(&mut seat.hand[i], spare);
            s.stock.push(k);
            return;
        }
    }
    panic!("card not found");
}

fn id(s: &State, pid: &str, r: u8, su: u8) -> u8 {
    s.hand(pid).iter().find(|x| x.r == r && x.s == su).unwrap().id
}

// ------------------------------------------------------------------ melds

#[test]
fn sets_and_runs() {
    assert_eq!(meld_of(&[c(7, S), c(7, H), c(7, D)]).unwrap().0, Kind::Set);
    assert_eq!(meld_of(&[c(7, S), c(7, H), c(7, D), c(7, C)]).unwrap().0, Kind::Set);
    assert!(meld_of(&[c(7, S), c(7, H)]).is_none());
    assert!(meld_of(&[c(7, S), c(7, S), c(7, H)]).is_none(), "a set needs different suits");
    let (k, v) = meld_of(&[c(5, H), c(3, H), c(4, H)]).unwrap();
    assert_eq!(k, Kind::Run);
    assert_eq!(v.iter().map(|x| x.r).collect::<Vec<_>>(), vec![3, 4, 5]);
    // Ace low and ace high, never round the corner.
    assert!(meld_of(&[c(1, H), c(2, H), c(3, H)]).is_some());
    let (_, v) = meld_of(&[c(1, H), c(13, H), c(12, H)]).unwrap();
    assert_eq!(v.iter().map(|x| x.r).collect::<Vec<_>>(), vec![12, 13, 1]);
    assert!(meld_of(&[c(13, H), c(1, H), c(2, H)]).is_none());
    assert!(meld_of(&[c(3, H), c(4, H), c(6, H)]).is_none());
    assert!(meld_of(&[c(3, H), c(4, S), c(5, H)]).is_none());
}

#[test]
fn best_arrangement_finds_least_deadwood() {
    // 7s set and a 5-6-7 hearts run share the 7♥: best is to keep the run
    // or the set, whichever leaves less.
    let h = [c(7, S), c(7, H), c(7, D), c(5, H), c(6, H), c(13, C)];
    let (d, g) = best(&h);
    // Set of 7s (7♠7♥7♦) leaves 5+6+10 = 21; run 5-6-7♥ leaves 7+7+10 = 24.
    assert_eq!(d, 21);
    assert_eq!(g.len(), 1);
    let gin = [c(1, S), c(2, S), c(3, S), c(9, H), c(9, D), c(9, C), c(10, D), c(11, D), c(12, D), c(13, D)];
    assert_eq!(deadwood(&gin), 0);
    assert_eq!(deadwood(&[c(13, S), c(1, H)]), 11);
    assert_eq!(points(&[c(1, S), c(10, H), c(12, D)]), 21);
}

// ------------------------------------------------------------------ setup

#[test]
fn deal_sizes_and_deck() {
    for (n, k, decks) in [(2, 10, 1), (3, 7, 1), (4, 7, 1), (5, 6, 2), (6, 6, 2)] {
        let s = started(n, 3, "rummy", 100);
        assert_eq!(s.phase, Phase::Play);
        for p in &s.order {
            assert_eq!(s.hand(p).len(), k, "{n} players");
        }
        assert_eq!(s.discard.len(), 1);
        assert_eq!(total(&s), 52 * decks);
        let mut ids: Vec<u8> = s.seats.values().flat_map(|x| x.hand.iter().map(|c| c.id)).collect();
        ids.sort();
        ids.dedup();
        assert_eq!(ids.len(), n * k, "ids are unique");
        assert_eq!(s.current(), "a", "the first seat plays first");
    }
    let g = started(2, 3, "gin", 100);
    assert_eq!(g.variant, Variant::Gin);
    assert_eq!(g.hand("a").len(), 10);
}

#[test]
fn setup_choices_are_checked() {
    let mut s = Rummy::setup(&players(3), 1);
    act(&mut s, "b", json!({"type": "start", "variant": "rummy", "target": 100}));
    assert_eq!(s.phase, Phase::Setup, "only the first seat chooses");
    act(&mut s, "a", json!({"type": "start", "variant": "gin", "target": 100}));
    assert_eq!(s.phase, Phase::Setup, "gin is for two");
    act(&mut s, "a", json!({"type": "start", "variant": "rummy", "target": 77}));
    assert_eq!(s.phase, Phase::Setup, "unknown target");
    act(&mut s, "a", json!({"type": "start", "variant": "rummy", "target": 250}));
    assert_eq!(s.phase, Phase::Play);
    assert_eq!(s.target, 250);
}

// --------------------------------------------------------------- the turn

#[test]
fn turn_order_draw_then_discard() {
    let mut s = started(3, 5, "rummy", 100);
    let before = s.clone();
    act(&mut s, "b", json!({"type": "draw"}));
    assert_eq!(serde_json::to_string(&s).unwrap(), serde_json::to_string(&before).unwrap(), "out of turn");
    let any = s.hand("a")[0].id;
    act(&mut s, "a", json!({"type": "discard", "card": any}));
    assert_eq!(s.hand("a").len(), 7, "must draw first");
    act(&mut s, "a", json!({"type": "draw"}));
    assert_eq!(s.hand("a").len(), 8);
    act(&mut s, "a", json!({"type": "draw"}));
    assert_eq!(s.hand("a").len(), 8, "one draw per turn");
    let d = s.hand("a")[0].id;
    act(&mut s, "a", json!({"type": "discard", "card": d}));
    assert_eq!(s.hand("a").len(), 7);
    assert_eq!(s.discard.last().unwrap().id, d);
    assert_eq!(s.current(), "b");
}

#[test]
fn taken_discard_cannot_go_straight_back() {
    let mut s = rigged(2, "rummy", &[&[(2, S), (9, H), (13, D)]], (5, C));
    act(&mut s, "a", json!({"type": "take"}));
    let t = id(&s, "a", 5, C);
    assert_eq!(s.took, Some(t));
    act(&mut s, "a", json!({"type": "discard", "card": t}));
    assert!(s.hand("a").iter().any(|x| x.id == t), "refused");
    let k = id(&s, "a", 13, D);
    act(&mut s, "a", json!({"type": "discard", "card": k}));
    assert_eq!(s.current(), "b");
}

#[test]
fn melding_and_laying_off() {
    let mut s = rigged(2, "rummy", &[&[(4, H), (5, H), (6, H), (9, S), (9, D), (2, C)], &[(7, H), (9, C), (1, S)]], (9, H));
    act(&mut s, "a", json!({"type": "draw"}));
    // A broken meld is refused.
    let bad = vec![id(&s, "a", 4, H), id(&s, "a", 5, H), id(&s, "a", 9, S)];
    act(&mut s, "a", json!({"type": "meld", "cards": bad}));
    assert!(s.melds.is_empty());
    let run = vec![id(&s, "a", 6, H), id(&s, "a", 4, H), id(&s, "a", 5, H)];
    act(&mut s, "a", json!({"type": "meld", "cards": run}));
    assert_eq!(s.melds.len(), 1);
    assert_eq!(s.melds[0].cards.iter().map(|x| x.r).collect::<Vec<_>>(), vec![4, 5, 6]);
    assert!(s.log.iter().any(|m| m.kind == "meld"));
    let two = id(&s, "a", 2, C);
    act(&mut s, "a", json!({"type": "discard", "card": two}));
    // b lays off the 7♥ on a's run.
    act(&mut s, "b", json!({"type": "draw"}));
    let mid = s.melds[0].id;
    let seven = id(&s, "b", 7, H);
    let nine = id(&s, "b", 9, C);
    act(&mut s, "b", json!({"type": "layoff", "card": nine, "meld": mid}));
    assert_eq!(s.melds[0].cards.len(), 3, "a 9♣ doesn't fit the run");
    act(&mut s, "b", json!({"type": "layoff", "card": seven, "meld": mid}));
    assert_eq!(s.melds[0].cards.len(), 4);
    assert_eq!(s.melds[0].cards.last().unwrap().r, 7);
    assert_eq!(total(&s), 52);
}

#[test]
fn going_out_scores_the_other_hands() {
    // a holds a set and one card: draw, meld, discard the last card.
    let mut s = rigged(3, "rummy", &[&[(8, S), (8, H), (8, D), (3, C)], &[(13, S), (12, H), (1, D)], &[(5, S), (2, D)]], (10, C));
    // Make sure a's draw is harmless: the stock top is a 2♥... just put one.
    stock_top(&mut s, 2, H);
    act(&mut s, "a", json!({"type": "draw"}));
    let set = vec![id(&s, "a", 8, S), id(&s, "a", 8, H), id(&s, "a", 8, D)];
    act(&mut s, "a", json!({"type": "meld", "cards": set}));
    let t = id(&s, "a", 3, C);
    act(&mut s, "a", json!({"type": "discard", "card": t}));
    assert_eq!(s.hand("a").len(), 1);
    // Next turn around it is a again; skip to that.
    s.turn = 0;
    s.drawn = true;
    let last = s.hand("a")[0].id;
    act(&mut s, "a", json!({"type": "discard", "card": last}));
    assert_eq!(s.phase, Phase::Hand);
    let r = s.result.clone().unwrap();
    assert_eq!(r.winner.as_deref(), Some("a"));
    assert_eq!(r.points, 10 + 10 + 1 + 5 + 2);
    assert_eq!(s.seats["a"].score, 28);
    assert!(s.seats["b"].buzz > 0, "losers' phones buzz");
    for p in ["a", "b", "c"] {
        act(&mut s, p, json!({"type": "next"}));
    }
    assert_eq!(s.phase, Phase::Play);
    assert_eq!(s.round, 2);
    assert_eq!(s.current(), "b", "the deal moves on");
}

#[test]
fn going_out_by_melding_everything() {
    let mut s = rigged(2, "rummy", &[&[(1, S), (2, S), (3, S)]], (4, S));
    act(&mut s, "a", json!({"type": "take"}));
    let all: Vec<u8> = s.hand("a").iter().map(|x| x.id).collect();
    act(&mut s, "a", json!({"type": "meld", "cards": all}));
    assert_eq!(s.phase, Phase::Hand);
    assert_eq!(s.result.as_ref().unwrap().winner.as_deref(), Some("a"));
    assert_eq!(s.melds[0].cards.len(), 4);
}

#[test]
fn reaching_the_target_ends_the_game() {
    let mut s = rigged(2, "rummy", &[&[(1, S), (2, S), (3, S)]], (4, S));
    s.seats.get_mut("a").unwrap().score = 95;
    act(&mut s, "a", json!({"type": "take"}));
    let all: Vec<u8> = s.hand("a").iter().map(|x| x.id).collect();
    act(&mut s, "a", json!({"type": "meld", "cards": all}));
    assert_eq!(s.phase, Phase::Over);
    assert_eq!(s.winner.as_deref(), Some("a"));
    act(&mut s, "b", json!({"type": "rematch"}));
    assert_eq!(s.phase, Phase::Setup);
    assert_eq!(s.seats["a"].score, 0);
}

#[test]
fn single_hand_game() {
    let mut s = started(2, 9, "rummy", 0);
    let pids = s.order.clone();
    bot_playout::<Rummy>(&mut s, &pids, 5000);
    assert_eq!(s.phase, Phase::Over);
    assert_eq!(s.round, 1);
}

#[test]
fn empty_stock_turns_the_pile_over_then_voids() {
    let mut s = started(2, 4, "rummy", 100);
    let mut moved: Vec<Card> = s.stock.drain(..).collect();
    let top = s.discard.pop().unwrap();
    s.discard = moved.drain(..5).collect();
    s.discard.push(top);
    s.seats.get_mut("b").unwrap().hand.extend(moved);
    act(&mut s, "a", json!({"type": "draw"}));
    assert_eq!(s.flips, 1);
    assert_eq!(s.discard.len(), 1);
    assert_eq!(s.stock.len(), 4);
    assert!(s.log.iter().any(|m| m.kind == "flip"));
    // Nothing to turn over: the hand is void.
    s.stock.clear();
    s.drawn = false;
    act(&mut s, "a", json!({"type": "draw"}));
    assert_eq!(s.phase, Phase::Hand);
    assert_eq!(s.result.as_ref().unwrap().kind, "void");
    assert_eq!(s.seats["a"].score + s.seats["b"].score, 0);
}

// -------------------------------------------------------------------- gin

const GIN_A: &[(u8, u8)] = &[(1, S), (2, S), (3, S), (9, H), (9, D), (9, C), (10, D), (11, D), (12, D), (4, H)];

#[test]
fn gin_knock_rules() {
    let mut s = rigged(2, "gin", &[GIN_A, &[(13, S), (13, H), (13, C), (5, H), (6, H), (7, H), (2, D), (3, D), (8, C), (6, C)]], (5, S));
    stock_top(&mut s, 13, D);
    act(&mut s, "a", json!({"type": "draw"}));
    // Gin-ready hand with the drawn card: discard whatever makes the best knock.
    let ks = s.knocks("a");
    assert!(ks.iter().any(|k| k.0 == id(&s, "a", 4, H) && k.1 == 0), "{ks:?}");
    let four = id(&s, "a", 4, H);
    act(&mut s, "a", json!({"type": "knock", "card": four}));
    assert_eq!(s.phase, Phase::Hand, "gin settles at once");
    let r = s.result.clone().unwrap();
    assert_eq!(r.kind, "gin");
    // b's 13s, 5-6-7♥ melded; 2 3 ♦ 8♣ 6♣ = 19 deadwood
    assert_eq!(r.dead["b"], 19);
    assert_eq!(r.points, GIN_BONUS + 19);
    assert_eq!(s.seats["a"].score, 44);
}

#[test]
fn knock_layoff_and_undercut() {
    // a: three melds and a 5♣ + 4♥ deadwood... knocks with 9 (5♣ 4♥).
    let a: &[(u8, u8)] = &[(1, S), (2, S), (3, S), (9, H), (9, D), (9, C), (10, D), (11, D), (12, D), (5, C)];
    let b: &[(u8, u8)] = &[(13, D), (4, S), (9, S), (7, C), (7, H), (7, D), (2, H), (3, H), (1, H), (1, D)];
    let mut s = rigged(2, "gin", &[a, b], (13, C));
    // Fix the stock top so a draws the 4♥.
    stock_top(&mut s, 4, H);
    act(&mut s, "a", json!({"type": "draw"}));
    let too_high = id(&s, "a", 4, H);
    // Keeping the 5♣ and dropping 4♥ leaves 5: fine. Try an illegal knock: dropping 1♠ leaves 2+3+5+4=14.
    let ace = id(&s, "a", 1, S);
    act(&mut s, "a", json!({"type": "knock", "card": ace}));
    assert_eq!(s.phase, Phase::Play, "more than 10 deadwood can't knock");
    act(&mut s, "a", json!({"type": "knock", "card": too_high}));
    assert_eq!(s.phase, Phase::Layoff);
    let k = s.knock.clone().unwrap();
    assert_eq!(k.points, 5);
    assert!(!k.gin);
    assert_eq!(s.melds.len(), 3);
    assert!(s.hand("a").is_empty(), "the knocker's cards are on the table");
    assert_eq!(total(&s) + k.dead.len(), 52);
    // The defender lays off K♦ (on 10-J-Q♦), 4♠ (on A-2-3♠), 9♠ (on the 9s).
    for (r, su) in [(13, D), (4, S), (9, S)] {
        let card = id(&s, "b", r, su);
        let lay = s.layoffs("b");
        let (_, meld) = *lay.iter().find(|x| x.0 == card).expect("fits");
        act(&mut s, "b", json!({"type": "layoff", "card": card, "meld": meld}));
    }
    assert_eq!(s.knock.as_ref().unwrap().laid.len(), 3);
    // a can't lay off or finish for b.
    act(&mut s, "a", json!({"type": "done"}));
    assert_eq!(s.phase, Phase::Layoff);
    act(&mut s, "b", json!({"type": "done"}));
    let r = s.result.clone().unwrap();
    // b: 7s melded, A-2-3♥ melded, A♦ = 1 left: undercut 25 + 4.
    assert_eq!(r.dead["b"], 1);
    assert_eq!(r.kind, "undercut");
    assert_eq!(r.winner.as_deref(), Some("b"));
    assert_eq!(r.points, UNDERCUT_BONUS + 4);
    assert!(s.seats["a"].buzz > 0);
}

#[test]
fn gin_void_with_two_left() {
    let mut s = started(2, 2, "gin", 100);
    let extra: Vec<Card> = s.stock.drain(3..).collect();
    s.discard.splice(0..0, extra);
    act(&mut s, "a", json!({"type": "draw"}));
    assert_eq!(s.stock.len(), 2);
    let ids = s.discards("a");
    // A plain discard, not a knock.
    act(&mut s, "a", json!({"type": "discard", "card": ids[0]}));
    assert_eq!(s.phase, Phase::Hand);
    assert_eq!(s.result.as_ref().unwrap().kind, "void");
}

#[test]
fn gin_has_no_table_melds_before_a_knock() {
    let mut s = started(2, 6, "gin", 100);
    act(&mut s, "a", json!({"type": "draw"}));
    let cand = candidates(s.hand("a"));
    if let Some(m) = cand.first() {
        let ids: Vec<u8> = m.iter().map(|&i| s.hand("a")[i].id).collect();
        act(&mut s, "a", json!({"type": "meld", "cards": ids}));
    }
    assert!(s.melds.is_empty());
    assert!(s.meldable("a").is_empty());
}

// -------------------------------------------------------------------- bots

#[test]
fn bots_play_whole_games() {
    for n in 2..=6 {
        for seed in 0..3u64 {
            let mut s = started(n, seed, "rummy", 100);
            let pids = s.order.clone();
            let steps = bot_playout::<Rummy>(&mut s, &pids, 60_000);
            assert_eq!(s.phase, Phase::Over, "rummy {n} players seed {seed} after {steps} steps");
            assert!(s.winner.is_some());
            assert!(s.order.iter().any(|p| s.seats[p].score >= 100));
        }
    }
    for seed in 0..6u64 {
        let mut s = started(2, seed, "gin", 100);
        let pids = s.order.clone();
        let steps = bot_playout::<Rummy>(&mut s, &pids, 60_000);
        assert_eq!(s.phase, Phase::Over, "gin seed {seed} after {steps} steps");
        assert!(s.order.iter().any(|p| s.seats[p].score >= 100));
    }
}

#[test]
fn all_bot_table_starts_itself() {
    for seed in 0..6 {
        let mut s = Rummy::setup(&players(2), seed);
        let pids = s.order.clone();
        bot_playout::<Rummy>(&mut s, &pids, 60_000);
        assert_eq!(s.phase, Phase::Over);
    }
}

#[test]
fn bot_never_returns_a_no_op() {
    for (n, v) in [(2, "gin"), (2, "rummy"), (4, "rummy"), (6, "rummy")] {
        let mut s = started(n, 11, v, 100);
        for _ in 0..3000 {
            let mut acted = false;
            for p in s.order.clone() {
                let before = serde_json::to_string(&s).unwrap();
                let mut probe = s.clone();
                if let Some(a) = Rummy::bot(&mut probe, &p) {
                    Rummy::action(&mut probe, &p, a);
                    assert_ne!(serde_json::to_string(&probe).unwrap(), before, "{v}: bot {p} no-op in {:?}", s.phase);
                    s = probe;
                    acted = true;
                }
            }
            if !acted {
                break;
            }
        }
        assert_eq!(s.phase, Phase::Over);
    }
}

#[test]
fn bot_takes_a_discard_that_completes_a_meld() {
    let mut s = rigged(2, "gin", &[&[(5, H), (6, H), (12, S), (13, C), (2, D), (9, S), (10, C), (3, S), (8, D), (11, H)]], (7, H));
    assert!(matches!(Rummy::bot(&mut s, "a"), Some(Action::Take)));
    let mut s = rigged(2, "gin", &[&[(5, H), (6, S), (12, S), (13, C), (2, D), (9, S), (10, C), (3, S), (8, D), (11, H)]], (1, C));
    assert!(matches!(Rummy::bot(&mut s, "a"), Some(Action::Draw)));
}

#[test]
fn bot_discards_the_highest_loose_card_and_knocks_gin() {
    let mut s = rigged(2, "rummy", &[&[(5, H), (6, H), (7, H), (13, C), (2, D)]], (1, C));
    act(&mut s, "a", json!({"type": "draw"}));
    // First it melds, then discards the king.
    let a1 = Rummy::bot(&mut s, "a").unwrap();
    assert!(matches!(a1, Action::Meld { .. }));
    Rummy::action(&mut s, "a", a1);
    while let Some(Action::Meld { .. }) | Some(Action::Layoff { .. }) = Rummy::bot(&mut s.clone(), "a") {
        let a = Rummy::bot(&mut s, "a").unwrap();
        Rummy::action(&mut s, "a", a);
    }
    if s.phase == Phase::Play && s.current() == "a" {
        match Rummy::bot(&mut s, "a") {
            Some(Action::Discard { card }) => assert_eq!(s.hand("a").iter().find(|x| x.id == card).unwrap().r, 13),
            other => panic!("{other:?}"),
        }
    }
    let mut g = rigged(2, "gin", &[GIN_A], (8, C));
    stock_top(&mut g, 13, D);
    act(&mut g, "a", json!({"type": "draw"}));
    match Rummy::bot(&mut g, "a") {
        Some(Action::Knock { card }) => assert_eq!(g.hand("a").iter().find(|x| x.id == card).unwrap().r, 4),
        other => panic!("{other:?}"),
    }
}

#[test]
fn bots_are_fast() {
    let s = started(2, 3, "rummy", 100);
    let t = std::time::Instant::now();
    for _ in 0..200 {
        let p = s.current().to_string();
        let _ = Rummy::bot(&mut s.clone(), &p);
    }
    assert!(t.elapsed().as_millis() < 2000);
}

// -------------------------------------------------------------------- json

#[test]
fn json_bridge_round_trip() {
    let st = json_setup::<Rummy>(&serde_json::to_string(&players(3)).unwrap(), 4).unwrap();
    let st = json_action::<Rummy>(&st, "a", r#"{"type":"start","variant":"rummy","target":100}"#).unwrap();
    let st = json_action::<Rummy>(&st, "a", r#"{"type":"draw"}"#).unwrap();
    let v: Value = serde_json::from_str(&json_private_view::<Rummy>(&st, "a").unwrap()).unwrap();
    assert_eq!(v["hand"].as_array().unwrap().len(), 8);
    assert_eq!(v["discards"].as_array().unwrap().len(), 8);
    let spec: Value = serde_json::from_str(&json_private_view::<Rummy>(&st, "zz").unwrap()).unwrap();
    assert_eq!(spec["spectator"], true);
    assert!(spec.get("hand").is_none());
    let next = json_bot_step::<Rummy>(&st, "a").unwrap().expect("the bot acts");
    let _: State = serde_json::from_str(&next).unwrap();
    assert!(json_action::<Rummy>(&st, "a", r#"{"type":"nope"}"#).is_err());
}

#[test]
fn public_view_holds_no_hands() {
    for v in ["rummy", "gin"] {
        let mut s = started(2, 8, v, 100);
        let pids = s.order.clone();
        for _ in 0..40 {
            let pv = json_public_view::<Rummy>(&serde_json::to_string(&s).unwrap()).unwrap();
            assert!(!pv.contains("\"hand\""), "no hand field");
            let val: Value = serde_json::from_str(&pv).unwrap();
            // No card in anyone's hand appears in the view, except a card just
            // taken from the discard pile (everyone saw it).
            let mut shown: Vec<u64> = vec![];
            fn collect(v: &Value, out: &mut Vec<u64>) {
                match v {
                    Value::Object(m) => {
                        if let (Some(id), Some(_), Some(_)) = (m.get("id"), m.get("r"), m.get("s")) {
                            out.push(id.as_u64().unwrap());
                        }
                        m.values().for_each(|x| collect(x, out));
                    }
                    Value::Array(a) => a.iter().for_each(|x| collect(x, out)),
                    _ => {}
                }
            }
            if s.phase == Phase::Play {
                collect(&val, &mut shown);
                let took = s.took;
                for p in &pids {
                    for c in s.hand(p) {
                        // A taken card is in the log, public.
                        let public = Some(c.id) == took || s.log.iter().any(|m| m.kind == "take" && m.cards.iter().any(|x| x.id == c.id));
                        if !public {
                            assert!(!shown.contains(&(c.id as u64)), "card {c:?} of {p} leaked");
                        }
                    }
                }
            }
            let p = s.current().to_string();
            match Rummy::bot(&mut s, &p) {
                Some(a) => Rummy::action(&mut s, &p, a),
                None => break,
            }
        }
    }
}
