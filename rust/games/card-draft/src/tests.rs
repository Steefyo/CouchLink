use super::*;
use couchlink_core::{bot_playout, json_action, json_bot_step, json_private_view, json_public_view, json_setup, players};
use serde_json::{json, Value};

fn act(s: &mut State, pid: &str, a: Value) {
    CardDraft::action(s, pid, serde_json::from_value(a).unwrap());
}

fn game(n: usize, seed: u64) -> State {
    CardDraft::setup(&players(n), seed)
}

fn pl(cards: &[Card]) -> Vec<Played> {
    let mut t = vec![];
    for &c in cards {
        place(&mut t, c);
    }
    t
}

/// Everyone takes the first card of their hand.
fn pick_all_first(s: &mut State) {
    for pid in s.order.clone() {
        act(s, &pid, json!({"type": "pick", "card": 0}));
    }
}

fn all_bots(n: usize) -> Vec<Player> {
    players(n).into_iter().map(|mut p| { p.bot = true; p }).collect()
}

// ------------------------------------------------------------------ setup

#[test]
fn deck_and_deal() {
    assert_eq!(full_deck().len(), DECK_SIZE);
    for n in 2..=8 {
        let s = game(n, n as u64);
        assert_eq!(s.phase, Phase::Pick);
        assert_eq!(s.round, 1);
        assert_eq!(s.hands.len(), n);
        assert!(s.hands.iter().all(|h| h.len() == hand_size(n)));
        assert!(n * hand_size(n) <= DECK_SIZE - 10, "every round can be dealt even with every Cake kept");
        assert_eq!(s.tableau.len(), n);
        assert_eq!(s.order.len(), n);
    }
    assert_eq!([2, 3, 4, 5, 6, 7, 8].map(hand_size), [10, 9, 8, 7, 7, 6, 6]);
    // Deals are seeded.
    assert_eq!(game(4, 9).hands, game(4, 9).hands);
    assert_ne!(game(4, 9).hands, game(4, 10).hands);
}

#[test]
fn too_many_players_are_capped_and_one_player_cannot_act() {
    let s = CardDraft::setup(&players(10), 1);
    assert_eq!(s.order.len(), 8);
    let mut one = CardDraft::setup(&players(1), 1);
    let before = serde_json::to_string(&one).unwrap();
    act(&mut one, "a", json!({"type": "pick", "card": 0}));
    assert_eq!(serde_json::to_string(&one).unwrap(), before);
    assert!(CardDraft::bot(&mut one, "a").is_none());
}

// ---------------------------------------------------------------- scoring

#[test]
fn set_scoring() {
    assert_eq!(own_score(&pl(&[Berry]))[0], 0);
    assert_eq!(own_score(&pl(&[Berry, Berry, Berry]))[0], 5);
    assert_eq!(own_score(&pl(&[Berry, Berry, Berry, Berry]))[0], 10);
    assert_eq!(own_score(&pl(&[Sandwich, Sandwich]))[1], 0);
    assert_eq!(own_score(&pl(&[Sandwich; 3]))[1], 10);
    assert_eq!(own_score(&pl(&[Sandwich; 7]))[1], 20);
    for (n, want) in [(0, 0), (1, 1), (2, 3), (3, 5), (4, 8), (5, 12), (6, 16), (9, 16)] {
        assert_eq!(own_score(&pl(&vec![Olive; n]))[2], want, "{n} olives");
    }
}

#[test]
fn bread_and_jam() {
    assert_eq!(own_score(&pl(&[Bun, Baguette, Loaf]))[4], 9);
    // Jam doubles the next Bread only.
    assert_eq!(own_score(&pl(&[Jam, Loaf, Bun]))[4], 8 + 2);
    // Bread before Jam is not doubled.
    assert_eq!(own_score(&pl(&[Loaf, Jam]))[4], 4);
    // Two Jams double two Breads.
    let t = pl(&[Jam, Jam, Baguette, Bun]);
    assert_eq!(own_score(&t)[4], 6 + 4);
    assert!(t.iter().filter(|p| p.card == Jam).all(|p| p.boost));
}

#[test]
fn watermelon_counts_kinds() {
    // Melon, Bread (2 breads = one kind), Olive: three kinds.
    assert_eq!(own_score(&pl(&[Melon, Bun, Loaf, Olive]))[5], 3);
    // Two melons score twice.
    assert_eq!(own_score(&pl(&[Melon, Melon, Berry]))[5], 4);
    assert_eq!(own_score(&pl(&[Berry]))[5], 0);
}

#[test]
fn lemonade_majorities() {
    assert_eq!(lemonade(&[3, 1, 0]), vec![6, 3, 0]);
    assert_eq!(lemonade(&[2, 2, 1]), vec![3, 3, 0], "a tie for most shares 6, no second");
    assert_eq!(lemonade(&[3, 1, 1, 1]), vec![6, 1, 1, 1], "a tie for second shares 3");
    assert_eq!(lemonade(&[0, 0]), vec![0, 0]);
    assert_eq!(lemonade(&[1, 0]), vec![6, 0]);
    assert_eq!(lemonade(&[2, 1]), vec![6, 3]);
    let tabs = vec![pl(&[Lemonade, Lemonade, Berry, Berry]), pl(&[Lemonade])];
    assert_eq!(round_scores(&tabs), vec![[5, 0, 0, 6, 0, 0], [0, 0, 0, 3, 0, 0]]);
}

#[test]
fn cake_at_the_end() {
    assert_eq!(cake_bonus(&[3, 1, 0]), vec![8, 0, -4]);
    assert_eq!(cake_bonus(&[2, 2, 0]), vec![4, 4, -4]);
    assert_eq!(cake_bonus(&[2, 0, 0]), vec![8, -2, -2]);
    assert_eq!(cake_bonus(&[1, 1, 1]), vec![0, 0, 0], "everyone ties: nothing");
    assert_eq!(cake_bonus(&[2, 1]), vec![8, 0], "no penalty with two players");
}

// ------------------------------------------------------------------ picks

#[test]
fn picks_are_simultaneous_and_hands_pass() {
    let mut s = game(3, 4);
    let hands = s.hands.clone();
    act(&mut s, "a", json!({"type": "pick", "card": 2}));
    act(&mut s, "b", json!({"type": "pick", "card": 0}));
    assert!(s.tableau.iter().all(|t| t.is_empty()), "nothing shows before everyone picks");
    assert_eq!(s.hands, hands);
    // A locked pick cannot change.
    act(&mut s, "a", json!({"type": "pick", "card": 1}));
    assert_eq!(s.chosen[0], Some(Choice { first: 2, second: None }));
    act(&mut s, "c", json!({"type": "pick", "card": 5}));
    assert_eq!(s.pick, 1);
    assert_eq!(s.tableau[0][0].card, hands[0][2]);
    assert_eq!(s.tableau[1][0].card, hands[1][0]);
    assert_eq!(s.tableau[2][0].card, hands[2][5]);
    let last = s.last.clone().unwrap();
    assert_eq!(last.cards, vec![vec![hands[0][2]], vec![hands[1][0]], vec![hands[2][5]]]);
    assert_eq!((last.seq, last.pick, last.round), (1, 1, 1));
    // Round 1 passes left: a's hand (minus the pick) is now b's.
    let mut a_rest = hands[0].clone();
    a_rest.remove(2);
    assert_eq!(s.hands[1], a_rest);
    let mut c_rest = hands[2].clone();
    c_rest.remove(5);
    assert_eq!(s.hands[0], c_rest);
    assert!(s.chosen.iter().all(|c| c.is_none()));
}

#[test]
fn illegal_actions_change_nothing() {
    let mut s = game(3, 2);
    let before = serde_json::to_string(&s).unwrap();
    act(&mut s, "zz", json!({"type": "pick", "card": 0}));
    act(&mut s, "a", json!({"type": "pick", "card": 99}));
    act(&mut s, "a", json!({"type": "pick", "card": 0, "second": 1})); // no basket
    act(&mut s, "a", json!({"type": "ready"}));
    act(&mut s, "a", json!({"type": "again"}));
    assert_eq!(serde_json::to_string(&s).unwrap(), before);
}

/// A rigged 2-player round: given hands, both start with the given blankets.
fn rigged(hands: [Vec<Card>; 2], tabs: [Vec<Card>; 2]) -> State {
    let mut s = game(2, 1);
    s.size = hands[0].len();
    s.hands = hands.to_vec();
    s.tableau = tabs.iter().map(|t| pl(t)).collect();
    s
}

#[test]
fn basket_takes_two_and_goes_back_into_the_hand() {
    let mut s = rigged([vec![Loaf, Jam, Berry, Olive], vec![Olive, Olive, Olive, Olive]], [vec![Basket], vec![]]);
    // b has no basket.
    act(&mut s, "b", json!({"type": "pick", "card": 0, "second": 1}));
    assert!(s.chosen[1].is_none());
    // The same card twice is not allowed.
    act(&mut s, "a", json!({"type": "pick", "card": 0, "second": 0}));
    assert!(s.chosen[0].is_none());
    let v = serde_json::to_value(CardDraft::private_view(&s, "a")).unwrap();
    assert_eq!(v["can_basket"], true);
    act(&mut s, "a", json!({"type": "pick", "card": 0, "second": 1}));
    act(&mut s, "b", json!({"type": "pick", "card": 0}));
    // Jam was laid first, so the Loaf sits on it.
    assert_eq!(own_score(&s.tableau[0])[4], 8);
    assert!(!s.tableau[0].iter().any(|p| p.card == Basket), "the basket left the blanket");
    let last = s.last.clone().unwrap();
    assert_eq!(last.cards[0], vec![Loaf, Jam]);
    assert_eq!(last.basket, vec![true, false]);
    // Hands stay the same size: a's rest + basket went to b.
    assert_eq!(s.hands[1], vec![Berry, Olive, Basket]);
    assert_eq!(s.hands[0], vec![Olive, Olive, Olive]);
}

#[test]
fn basket_needs_two_cards_in_hand() {
    let mut s = rigged([vec![Loaf], vec![Olive]], [vec![Basket], vec![]]);
    assert!(!s.can_basket(0));
    act(&mut s, "a", json!({"type": "pick", "card": 0, "second": 0}));
    assert!(s.chosen[0].is_none());
}

#[test]
fn rounds_pass_left_right_left_and_cake_is_kept() {
    let mut s = game(3, 7);
    assert_eq!(s.dir(), 1);
    let picks = s.size;
    for _ in 0..picks {
        pick_all_first(&mut s);
    }
    assert_eq!(s.phase, Phase::Scored);
    assert_eq!(s.results.len(), 1);
    let r1 = s.results[0].clone();
    assert_eq!(r1.total, (0..3).map(|i| r1.cats[i].iter().sum::<i32>()).collect::<Vec<_>>());
    assert_eq!(s.totals, r1.total);
    assert_eq!(s.cakes, r1.cakes);
    // Tableaus stay up until everyone is ready.
    assert!(s.tableau.iter().all(|t| t.len() == picks));
    act(&mut s, "a", json!({"type": "pick", "card": 0}));
    act(&mut s, "a", json!({"type": "ready"}));
    act(&mut s, "b", json!({"type": "ready"}));
    assert_eq!(s.phase, Phase::Scored);
    act(&mut s, "c", json!({"type": "ready"}));
    assert_eq!(s.phase, Phase::Pick);
    assert_eq!(s.round, 2);
    assert_eq!(s.dir(), -1);
    assert!(s.tableau.iter().all(|t| t.is_empty()));
    let kept: u32 = s.cakes.iter().sum();
    let cakes_in_hands = s.hands.iter().flatten().filter(|&&c| c == Cake).count() as u32;
    assert!(cakes_in_hands + kept <= 10);
    // Round 2 passes right: b's hand goes to a.
    let hands = s.hands.clone();
    pick_all_first(&mut s);
    assert_eq!(s.hands[0], hands[1][1..].to_vec());
    for _ in 1..picks {
        pick_all_first(&mut s);
    }
    for p in ["a", "b", "c"] {
        act(&mut s, p, json!({"type": "ready"}));
    }
    assert_eq!(s.round, 3);
    assert_eq!(s.dir(), 1);
    for _ in 0..picks {
        pick_all_first(&mut s);
    }
    assert_eq!(s.phase, Phase::Over);
    let fin = s.fin.clone().unwrap();
    assert_eq!(fin.cake, cake_bonus(&s.cakes));
    let sums: Vec<i32> = (0..3).map(|i| s.results.iter().map(|r| r.total[i]).sum::<i32>() + fin.cake[i]).collect();
    assert_eq!(s.totals, sums);
    let best = *s.totals.iter().max().unwrap();
    assert!(fin.winners.iter().all(|&w| s.totals[w] == best));
    // No picking or readying once it is over; a new game starts fresh.
    let before = serde_json::to_string(&s).unwrap();
    act(&mut s, "a", json!({"type": "pick", "card": 0}));
    act(&mut s, "a", json!({"type": "ready"}));
    assert_eq!(serde_json::to_string(&s).unwrap(), before);
    act(&mut s, "b", json!({"type": "again"}));
    assert_eq!((s.phase, s.round, s.game), (Phase::Pick, 1, 2));
    assert!(s.totals.iter().all(|&t| t == 0) && s.cakes.iter().all(|&c| c == 0) && s.results.is_empty());
}

#[test]
fn ties_break_on_cake() {
    let mut s = game(2, 3);
    s.round = 3;
    s.totals = vec![10, 10];
    s.cakes = vec![0, 0];
    s.tableau = vec![pl(&[Cake]), pl(&[Bun])];
    s.hands = vec![vec![], vec![]];
    s.end_round();
    // a: +8 for most cake. b: 2 for the bun.
    assert_eq!(s.totals, vec![18, 12]);
    assert_eq!(s.fin.as_ref().unwrap().winners, vec![0]);
    let mut s = game(2, 3);
    s.round = 3;
    s.totals = vec![10, 18];
    s.cakes = vec![1, 0];
    s.tableau = vec![vec![], vec![]];
    s.end_round();
    assert_eq!(s.totals, vec![18, 18]);
    assert_eq!(s.fin.as_ref().unwrap().winners, vec![0], "tie on points: more cake wins");
}

// ------------------------------------------------------------------ views

#[test]
fn public_view_hides_hands_and_picks() {
    let s0 = game(4, 5);
    let pv = serde_json::to_string(&CardDraft::public_view(&s0)).unwrap();
    assert!(!pv.contains("\"hand\"") && !pv.contains("hands") && !pv.contains("chosen"));
    // Whatever a locks in, the main screen and other phones see the same.
    let seen = |card: usize, who: Option<&str>| {
        let mut s = s0.clone();
        act(&mut s, "a", json!({"type": "pick", "card": card}));
        match who {
            None => serde_json::to_string(&CardDraft::public_view(&s)).unwrap(),
            Some(p) => serde_json::to_string(&CardDraft::private_view(&s, p)).unwrap(),
        }
    };
    for who in [None, Some("b"), Some("zz")] {
        let views: Vec<String> = (0..4).map(|c| seen(c, who)).collect();
        assert!(views.windows(2).all(|w| w[0] == w[1]), "{who:?} learns a's pick");
    }
    // Different hands elsewhere do not change the public view.
    let mut s = s0.clone();
    s.hands.swap(1, 2);
    s.hands[3].reverse();
    assert_eq!(serde_json::to_string(&CardDraft::public_view(&s)).unwrap(), pv);
    let mut s = s0.clone();
    act(&mut s, "a", json!({"type": "pick", "card": 1}));
    let v = serde_json::to_value(CardDraft::public_view(&s)).unwrap();
    assert_eq!(v["seats"][0]["locked"], true);
    assert_eq!(v["locked"], 1);
    let me = serde_json::to_value(CardDraft::private_view(&s, "a")).unwrap();
    assert_eq!(me["chosen"], json!([1]));
    assert_eq!(me["hand"].as_array().unwrap().len(), 8);
    assert_eq!(me["pass_to"], "b");
    assert_eq!(me["pass_from"], "d");
    let sp = serde_json::to_value(CardDraft::private_view(&s, "zz")).unwrap();
    assert_eq!(sp["spectator"], true);
    assert!(sp.get("hand").is_none());
}

#[test]
fn live_score_includes_lemonade() {
    let s = rigged([vec![Bun], vec![Bun]], [vec![Lemonade, Berry, Berry], vec![]]);
    let v = serde_json::to_value(CardDraft::public_view(&s)).unwrap();
    assert_eq!(v["seats"][0]["live"], 11);
    assert_eq!(v["seats"][1]["live"], 0);
}

// ------------------------------------------------------------------- bots

#[test]
fn bots_play_whole_games_at_every_table_size() {
    for n in 2..=8 {
        for seed in 0..6 {
            let mut s = CardDraft::setup(&all_bots(n), seed);
            let pids = s.order.clone();
            let steps = bot_playout::<CardDraft>(&mut s, &pids, 5000);
            assert_eq!(s.phase, Phase::Over, "n={n} seed={seed}");
            let picks = hand_size(n);
            assert!(steps >= ROUNDS * picks * n / 2 && steps < 2000, "n={n} steps={steps}");
            assert_eq!(s.results.len(), ROUNDS);
            assert!(s.fin.as_ref().is_some_and(|f| !f.winners.is_empty()));
            assert!(CardDraft::bot(&mut s, &pids[0]).is_none(), "bots idle at game over");
        }
    }
}

#[test]
fn bot_never_returns_a_no_op() {
    for seed in 0..20 {
        let mut s = CardDraft::setup(&all_bots(4), seed);
        for _ in 0..300 {
            if s.phase == Phase::Over {
                break;
            }
            for pid in s.order.clone() {
                let json = serde_json::to_string(&s).unwrap();
                let mut t = s.clone();
                if let Some(a) = CardDraft::bot(&mut t, &pid) {
                    let next = json_bot_step::<CardDraft>(&json, &pid).unwrap();
                    assert!(next.is_some(), "seed {seed}: {pid} returned a no-op {a:?}");
                    s = serde_json::from_str(&next.unwrap()).unwrap();
                }
            }
        }
        assert_eq!(s.phase, Phase::Over);
    }
}

#[test]
fn bots_use_baskets() {
    let mut used = 0;
    for seed in 0..30 {
        let mut s = CardDraft::setup(&all_bots(3), seed);
        let pids = s.order.clone();
        while s.phase != Phase::Over {
            let before = s.seq;
            bot_playout::<CardDraft>(&mut s, &pids, 3);
            if s.seq != before {
                used += s.last.as_ref().unwrap().basket.iter().filter(|&&b| b).count();
            }
        }
    }
    assert!(used > 5, "baskets used {used} times");
}

#[test]
fn bots_wait_for_people() {
    let mut ps = players(3);
    ps[1].bot = true;
    ps[2].bot = true;
    let mut s = CardDraft::setup(&ps, 1);
    let json = serde_json::to_string(&s).unwrap();
    let next = json_bot_step::<CardDraft>(&json, "b").unwrap().expect("bot picks");
    assert!(json_bot_step::<CardDraft>(&next, "b").unwrap().is_none(), "one pick, then waits");
    s = serde_json::from_str(&next).unwrap();
    assert!(s.chosen[1].is_some() && s.tableau[1].is_empty());
    // A person never gets a pick made for them... unless they leave and a bot takes the seat.
    assert!(CardDraft::bot(&mut s, "a").is_some(), "a seat that became a bot can play");
}

#[test]
fn bot_does_not_peek_at_unknown_hands() {
    // At the first pick of a round no bot has seen any other hand.
    for seed in 0..30 {
        let s = game(4, seed);
        let mut base = s.clone();
        let want = CardDraft::bot(&mut base, "c");
        let mut t = s.clone();
        let mut others: Vec<Card> = [0, 1, 3].iter().flat_map(|&i| t.hands[i].clone()).collect();
        others.reverse();
        t.rng.shuffle(&mut others);
        t.rng = s.rng.clone();
        for (k, &i) in [0, 1, 3].iter().enumerate() {
            t.hands[i] = others[k * 8..(k + 1) * 8].to_vec();
        }
        assert_eq!(CardDraft::bot(&mut t, "c"), want, "seed {seed}");
        // Nor does the others' secret pick matter.
        let mut u = s.clone();
        u.chosen[0] = Some(Choice { first: 3, second: None });
        assert_eq!(CardDraft::bot(&mut u, "c"), want);
    }
}

#[test]
fn bot_remembers_hands_it_passed() {
    // 2 players, pick 2: the hand coming back is the one b held at pick 1.
    let mut s = game(2, 3);
    pick_all_first(&mut s);
    let e = expected_offers(&s, 1, true);
    // The hand a holds now is b's old hand: b knows exactly what is in it.
    let mut want = [0f64; KINDS];
    let size = s.hands[1].len() as f64;
    for j in 1..s.hands[1].len() {
        let h = if j % 2 == 1 { &s.hands[0] } else { &s.hands[1] };
        for c in h {
            want[c.kind()] += (size - j as f64) / size;
        }
    }
    for k in 0..KINDS {
        assert!((e[k] - want[k]).abs() < 1e-9, "kind {k}: {} vs {}", e[k], want[k]);
    }
    // At the first pick b knows nothing about a's hand.
    let s0 = game(2, 3);
    let e0 = expected_offers(&s0, 1, true);
    let mut t = s0.clone();
    t.hands[0] = vec![Cake; 10];
    assert_eq!(expected_offers(&t, 1, true), e0);
}

#[test]
fn bot_values() {
    // The second strawberry beats a lone sandwich at the last pick.
    let mut s = rigged([vec![Berry, Sandwich], vec![Bun, Bun]], [vec![Berry], vec![]]);
    s.size = 2;
    let (c, _) = bot_pick(&mut s, 0, 2);
    assert_eq!(s.hands[0][c], Berry);
    // A Loaf on a free Jam beats an olive.
    let mut s = rigged([vec![Olive, Loaf, Berry], vec![Bun, Bun, Bun]], [vec![Jam], vec![]]);
    let (c, _) = bot_pick(&mut s, 0, 2);
    assert_eq!(s.hands[0][c], Loaf);
    // The third sandwich is worth 10.
    let mut s = rigged([vec![Olive, Sandwich, Melon], vec![Bun, Bun, Bun]], [vec![Sandwich, Sandwich], vec![]]);
    let (c, _) = bot_pick(&mut s, 0, 2);
    assert_eq!(s.hands[0][c], Sandwich);
}

#[test]
fn sharp_bots_beat_random_pickers() {
    let mut bot = 0i64;
    let mut random = 0i64;
    for seed in 0..40 {
        let mut s = game(3, seed);
        // Seat "b" (sharp) vs two random pickers.
        assert_eq!(skill("c"), 0);
        assert_eq!(skill("b"), 2);
        while s.phase != Phase::Over {
            if s.phase == Phase::Scored {
                for p in ["a", "b", "c"] {
                    act(&mut s, p, json!({"type": "ready"}));
                }
                continue;
            }
            for (i, p) in ["a", "b", "c"].iter().enumerate() {
                if i == 1 {
                    let a = CardDraft::bot(&mut s, p).unwrap();
                    CardDraft::action(&mut s, p, a);
                } else {
                    let k = s.rng.below(s.hands[i].len());
                    act(&mut s, p, json!({"type": "pick", "card": k}));
                }
            }
        }
        bot += s.totals[1] as i64;
        random += (s.totals[0] + s.totals[2]) as i64 / 2;
    }
    assert!(bot > random * 14 / 10, "bot {bot} vs random {random}");
}

#[test]
fn json_bridge_round_trip() {
    let st = json_setup::<CardDraft>(r#"[{"pid":"a","name":"A","color":"blue"},{"pid":"b"},{"pid":"c","bot":true}]"#, 9).unwrap();
    let st = json_action::<CardDraft>(&st, "a", r#"{"type":"pick","card":2}"#).unwrap();
    assert!(json_action::<CardDraft>(&st, "a", r#"{"type":"nonsense"}"#).is_err());
    let parsed: State = serde_json::from_str(&st).unwrap();
    assert_eq!(serde_json::to_string(&parsed).unwrap(), st);
    let pv: Value = serde_json::from_str(&json_public_view::<CardDraft>(&st).unwrap()).unwrap();
    assert_eq!(pv["phase"], "pick");
    assert_eq!(pv["dir"], "left");
    assert_eq!(pv["seats"].as_array().unwrap().len(), 3);
    let me: Value = serde_json::from_str(&json_private_view::<CardDraft>(&st, "a").unwrap()).unwrap();
    assert_eq!(me["me"], "a");
    assert_eq!(me["hand"].as_array().unwrap().len(), 9);
}
