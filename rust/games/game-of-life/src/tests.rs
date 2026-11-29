use super::*;
use couchlink_core::{json_action, json_private_view, json_public_view, json_setup, players};
use serde_json::{json, Value};

fn game(n: usize) -> State {
    GameOfLife::setup(&players(n), 42)
}

fn act(s: &mut State, pid: &str, a: Value) {
    GameOfLife::action(s, pid, serde_json::from_value(a).unwrap());
}

fn snap(s: &State) -> String {
    serde_json::to_string(s).unwrap()
}

/// Makes the next spin come up `v`.
fn force(s: &mut State, v: u8) {
    for k in 0.. {
        let mut r = Rng::new(k);
        if r.range(1, 10) == v as i64 {
            s.rng = Rng::new(k);
            return;
        }
    }
}

fn spin(s: &mut State, pid: &str, v: u8) {
    force(s, v);
    act(s, pid, json!({"type": "spin"}));
}

fn find(kind: impl Fn(&Kind) -> bool) -> Vec<u16> {
    board().iter().filter(|q| kind(&q.kind)).map(|q| q.i).collect()
}

fn public(s: &State) -> Value {
    serde_json::to_value(GameOfLife::public_view(s)).unwrap()
}

fn pv(s: &State, pid: &str) -> Value {
    serde_json::to_value(GameOfLife::private_view(s, pid)).unwrap()
}

/// Puts player `p` on space `at` and makes it their turn to spin.
fn place(s: &mut State, p: usize, at: u16) {
    s.cur = p;
    s.players[p].pos = at;
    s.players[p].choice = None;
    s.phase = Phase::Spin;
}

// ---------------------------------------------------------------- board

#[test]
fn board_is_a_connected_path_to_retirement() {
    let b = board();
    assert_eq!(b[START as usize].kind, Kind::Start);
    for q in b {
        assert!(q.next.iter().all(|&n| (n as usize) < b.len()));
        match q.kind {
            Kind::Retire => assert!(q.next.is_empty()),
            Kind::Start | Kind::Fork => assert_eq!(q.next.len(), 2, "space {}", q.i),
            _ => assert_eq!(q.next.len(), 1, "space {}", q.i),
        }
        assert!((0..=1000).contains(&q.x) && (0..=760).contains(&q.y));
    }
    // Every space is reachable, and every route reaches retirement.
    let mut seen = vec![false; b.len()];
    let mut stack = vec![START];
    while let Some(i) = stack.pop() {
        if std::mem::replace(&mut seen[i as usize], true) {
            continue;
        }
        stack.extend(&b[i as usize].next);
    }
    assert!(seen.iter().all(|&x| x));
    assert_eq!(find(|k| *k == Kind::Retire).len(), 1);
    assert_eq!(find(|k| *k == Kind::Fork).len(), 2);
    for k in [Kind::Wedding, Kind::House, Kind::JobFair, Kind::Graduation] {
        assert_eq!(find(|x| *x == k).len(), 1);
    }
    // Route lengths: the shortest and longest trips from start to the end.
    fn lens(i: u16) -> (usize, usize) {
        let q = &board()[i as usize];
        if q.next.is_empty() {
            return (0, 0);
        }
        let r: Vec<(usize, usize)> = q.next.iter().map(|&n| lens(n)).collect();
        (1 + r.iter().map(|x| x.0).min().unwrap(), 1 + r.iter().map(|x| x.1).max().unwrap())
    }
    let (short, long) = lens(START);
    assert!(short >= 55 && long <= 85, "{short}..{long}");
    // Every space sits apart from the others.
    for a in b {
        for c in b {
            if a.i < c.i {
                let d = ((a.x - c.x) as i32).pow(2) + ((a.y - c.y) as i32).pow(2);
                assert!(d >= 40 * 40, "spaces {} and {} overlap", a.i, c.i);
            }
        }
    }
}

#[test]
fn money_formats_with_commas() {
    assert_eq!(money(0), "$0");
    assert_eq!(money(1_234_567), "$1,234,567");
    assert_eq!(money(-20_000), "-$20,000");
}

// ---------------------------------------------------------------- setup

#[test]
fn setup_for_two_to_six() {
    for n in 2..=6 {
        let s = game(n);
        assert_eq!(s.order.len(), n);
        assert!(s.players.iter().all(|x| x.cash == START_CASH && x.pos == START && x.career.is_none()));
        // The first player starts by picking college or a career.
        assert_eq!(s.phase, Phase::Route { remaining: 0 });
        assert_eq!(s.deck.len(), DECK.len());
    }
}

#[test]
fn only_the_current_player_acts() {
    let mut s = game(3);
    let before = snap(&s);
    act(&mut s, "b", json!({"type": "route", "branch": 0}));
    act(&mut s, "b", json!({"type": "spin"}));
    act(&mut s, "zz", json!({"type": "spin"}));
    act(&mut s, "a", json!({"type": "spin"})); // must pick a route first
    act(&mut s, "a", json!({"type": "route", "branch": 5}));
    act(&mut s, "a", json!({"type": "buy", "pick": 0}));
    act(&mut s, "a", json!({"type": "rematch"}));
    assert_eq!(snap(&s), before);
}

#[test]
fn college_costs_tuition_paid_with_loans() {
    let mut s = game(2);
    act(&mut s, "a", json!({"type": "route", "branch": 0}));
    let a = &s.players[0];
    assert!(a.college);
    assert_eq!(a.loans, 2);
    assert_eq!(a.cash, START_CASH - TUITION + 2 * LOAN);
    assert_eq!(s.phase, Phase::Spin);
    // The car takes the college lane.
    spin(&mut s, "a", 1);
    assert_eq!(board()[s.players[0].pos as usize].lane, 1);
    assert_eq!(s.cur, 1);
    assert_eq!(s.phase, Phase::Route { remaining: 0 });
    act(&mut s, "b", json!({"type": "route", "branch": 1}));
    assert_eq!(s.players[1].loans, 0);
    spin(&mut s, "b", 1);
    assert_eq!(board()[s.players[1].pos as usize].lane, 2);
}

#[test]
fn stops_end_the_move_and_offer_careers() {
    let mut s = game(2);
    act(&mut s, "a", json!({"type": "route", "branch": 1}));
    spin(&mut s, "a", 10);
    assert_eq!(board()[s.players[0].pos as usize].kind, Kind::JobFair);
    let Phase::Career { options } = s.phase.clone() else { panic!("{:?}", s.phase) };
    assert_eq!(options.len(), 2);
    assert!(options.iter().all(|&c| !CAREERS[c as usize].degree));
    assert_eq!(pv(&s, "a")["opts"]["careers"].as_array().unwrap().len(), 2);
    act(&mut s, "a", json!({"type": "career", "pick": 1}));
    assert_eq!(s.players[0].career, Some(options[1]));
    assert_eq!(s.players[0].salary, CAREERS[options[1] as usize].salary);
    assert_eq!(s.cur, 1);
}

#[test]
fn graduates_pick_from_three_degree_careers() {
    let mut s = game(2);
    let grad = find(|k| *k == Kind::Graduation)[0];
    place(&mut s, 0, grad - 1);
    spin(&mut s, "a", 4);
    assert_eq!(s.players[0].pos, grad);
    let Phase::Career { options } = s.phase.clone() else { panic!() };
    assert_eq!(options.len(), 3);
    assert!(options.iter().all(|&c| CAREERS[c as usize].degree));
}

#[test]
fn paydays_pay_when_passed_and_charge_interest() {
    let mut s = game(2);
    let pay = find(|k| *k == Kind::Payday)[0];
    place(&mut s, 0, pay - 1);
    s.players[0].salary = 50_000;
    s.players[0].career = Some(0);
    s.players[0].loans = 2;
    let cash = s.players[0].cash;
    // Pass the payday and land on the event after it.
    spin(&mut s, "a", 2);
    assert_eq!(s.players[0].pos, pay + 1);
    let Kind::Event { amount, .. } = board()[pay as usize + 1].kind else { panic!() };
    assert_eq!(s.players[0].cash, cash + 50_000 - 2 * INTEREST + amount);
    assert!(s.events.iter().any(|e| matches!(e.ev, Ev::Payday { salary: 50_000, interest: 2_000, .. })));
}

#[test]
fn running_out_of_cash_takes_loans() {
    let mut s = game(2);
    let ev = find(|k| matches!(k, Kind::Event { amount, .. } if *amount <= -8_000))[0];
    place(&mut s, 0, ev - 1);
    s.players[0].cash = 1_000;
    spin(&mut s, "a", 1);
    let Kind::Event { amount, .. } = board()[ev as usize].kind else { panic!() };
    let a = &s.players[0];
    assert!(a.cash >= 0 && a.cash < LOAN);
    assert_eq!(a.cash - a.loans as i64 * LOAN, 1_000 + amount);
    // Repaying: only on your own turn, with enough cash.
    s.cur = 0;
    s.phase = Phase::Spin;
    s.players[0].cash = 25_000;
    let loans = s.players[0].loans;
    act(&mut s, "a", json!({"type": "repay"}));
    assert_eq!(s.players[0].loans, loans - 1);
    assert_eq!(s.players[0].cash, 15_000);
}

#[test]
fn forks_pause_the_move_for_a_choice() {
    let mut s = game(2);
    let fork = find(|k| *k == Kind::Fork)[0];
    place(&mut s, 0, fork - 2);
    s.players[0].career = Some(0);
    spin(&mut s, "a", 5);
    assert_eq!(s.players[0].pos, fork);
    assert_eq!(s.phase, Phase::Route { remaining: 3 });
    assert_eq!(public(&s)["phase"]["lanes"], json!([3, 4]));
    act(&mut s, "a", json!({"type": "route", "branch": 1}));
    let q = &board()[s.players[0].pos as usize];
    assert_eq!(q.lane, 4, "on the Wanderlust route");
    assert_eq!(q.i, board()[fork as usize].next[1] + 2);
    // Landing exactly on a fork: choose at the start of the next turn.
    place(&mut s, 1, fork - 1);
    spin(&mut s, "b", 1);
    assert_eq!(s.players[1].pos, fork);
    s.cur = 1;
    s.begin_turn();
    assert_eq!(s.phase, Phase::Route { remaining: 0 });
}

#[test]
fn insurance_covers_risks() {
    let mut s = game(2);
    let risk = find(|k| matches!(k, Kind::Risk { cover: Cover::Car, .. }))[0];
    place(&mut s, 0, risk - 1);
    s.players[0].car = true;
    let cash = s.players[0].cash;
    spin(&mut s, "a", 1);
    assert_eq!(s.players[0].cash, cash);
    place(&mut s, 1, risk - 1);
    s.players[1].cash = 100_000;
    spin(&mut s, "b", 1);
    let Kind::Risk { amount, .. } = board()[risk as usize].kind else { panic!() };
    assert_eq!(s.players[1].cash, 100_000 - amount);

    // The insurance office sells what you lack.
    let office = find(|k| *k == Kind::Insure)[0];
    place(&mut s, 0, office - 1);
    s.players[0].car = false;
    s.players[0].houses = vec![0];
    s.players[0].cash = 100_000;
    spin(&mut s, "a", 1);
    assert_eq!(s.phase, Phase::Insure);
    let o = pv(&s, "a")["opts"].clone();
    assert_eq!((o["car"].as_i64(), o["home"].as_i64()), (Some(CAR_COVER), Some(HOME_COVER)));
    act(&mut s, "a", json!({"type": "cover", "cover": "car"}));
    assert_eq!(s.phase, Phase::Insure);
    act(&mut s, "a", json!({"type": "cover", "cover": "car"})); // already covered: nothing
    assert_eq!(s.players[0].cash, 100_000 - CAR_COVER);
    act(&mut s, "a", json!({"type": "cover", "cover": "home"}));
    assert!(s.players[0].home && s.players[0].car);
    assert_eq!(s.cur, 1, "nothing left to buy ends the turn");
}

#[test]
fn investments_pay_whoever_spins_them() {
    let mut s = game(3);
    let office = find(|k| *k == Kind::Invest)[0];
    place(&mut s, 0, office - 1);
    s.players[0].cash = 100_000;
    spin(&mut s, "a", 1);
    assert_eq!(s.phase, Phase::Invest);
    act(&mut s, "a", json!({"type": "invest", "number": 11}));
    assert_eq!(s.phase, Phase::Invest);
    act(&mut s, "a", json!({"type": "invest", "number": 7}));
    assert_eq!(s.invest[6], Some(0));
    assert_eq!(s.players[0].cash, 100_000 - INVEST_PRICE);
    // Someone else spins a 7.
    place(&mut s, 1, 20);
    let cash = s.players[0].cash;
    spin(&mut s, "b", 7);
    assert_eq!(s.players[0].cash, cash + DIVIDEND);
    assert_eq!(public(&s)["invest"][6], json!("a"));
}

#[test]
fn babies_join_the_car_up_to_five() {
    let mut s = game(2);
    let twins = find(|k| matches!(k, Kind::Baby { n: 2, .. }))[0];
    place(&mut s, 0, twins - 1);
    spin(&mut s, "a", 1);
    assert_eq!(s.players[0].kids, 2);
    place(&mut s, 0, twins - 1);
    s.players[0].kids = 4;
    spin(&mut s, "a", 1);
    assert_eq!(s.players[0].kids, 5);
}

#[test]
fn wedding_gifts_come_from_everyone_else() {
    let mut s = game(3);
    let w = find(|k| *k == Kind::Wedding)[0];
    place(&mut s, 0, w - 3);
    s.players[0].career = Some(0);
    spin(&mut s, "a", 10); // stops at the wedding
    assert_eq!(s.players[0].pos, w);
    assert!(s.players[0].married);
    assert_eq!(s.phase, Phase::Spinfor { why: Why::Wedding });
    let cash: Vec<i64> = s.players.iter().map(|x| x.cash).collect();
    spin(&mut s, "a", 4);
    assert_eq!(s.players[0].cash, cash[0] + 8_000);
    assert_eq!(s.players[1].cash, cash[1] - 4_000);
    assert_eq!(s.players[2].cash, cash[2] - 4_000);
}

#[test]
fn houses_are_bought_with_loans_if_needed() {
    let mut s = game(2);
    let h = find(|k| *k == Kind::House)[0];
    place(&mut s, 0, h - 1);
    s.players[0].cash = 10_000;
    spin(&mut s, "a", 3);
    let Phase::House { options, optional: false } = s.phase.clone() else { panic!("{:?}", s.phase) };
    act(&mut s, "a", json!({"type": "done"})); // mandatory: no skipping
    assert!(matches!(s.phase, Phase::House { .. }));
    act(&mut s, "a", json!({"type": "buy", "pick": 0}));
    let price = HOUSES[options[0] as usize].price;
    let a = &s.players[0];
    assert_eq!(a.houses, vec![options[0]]);
    assert_eq!(a.cash - a.loans as i64 * LOAN, 10_000 - price);
    // An open house may be skipped.
    let open = find(|k| *k == Kind::Open)[0];
    place(&mut s, 0, open - 1);
    spin(&mut s, "a", 1);
    assert!(matches!(s.phase, Phase::House { optional: true, .. }));
    act(&mut s, "a", json!({"type": "done"}));
    assert_eq!(s.cur, 1);
}

#[test]
fn gambles_spin_again() {
    let mut s = game(2);
    let g = *find(|k| matches!(k, Kind::Gamble { .. })).iter().find(|&&g| board()[g as usize - 1].next == vec![g]).unwrap();
    let Kind::Gamble { win, lose, .. } = board()[g as usize].kind else { panic!() };
    place(&mut s, 0, g - 1);
    s.players[0].cash = 100_000;
    spin(&mut s, "a", 1);
    assert!(matches!(s.phase, Phase::Spinfor { why: Why::Gamble { .. } }));
    spin(&mut s, "a", 6);
    assert_eq!(s.players[0].cash, 100_000 + win);
    place(&mut s, 0, g - 1);
    spin(&mut s, "a", 1);
    spin(&mut s, "a", 5);
    assert_eq!(s.players[0].cash, 100_000 + win - lose);
}

// ---------------------------------------------------------------- cards

#[test]
fn action_cards_stay_on_the_phone() {
    let mut s = game(2);
    let card = find(|k| *k == Kind::Action)[0];
    place(&mut s, 0, card - 1);
    s.deck = vec![Card::Windfall, Card::Tailwind];
    spin(&mut s, "a", 1);
    assert_eq!(s.players[0].hand, vec![Card::Tailwind]);
    let pubj = serde_json::to_string(&GameOfLife::public_view(&s)).unwrap();
    assert!(!pubj.contains("tailwind") && !pubj.contains("Tailwind"), "the main screen never sees a held card");
    assert!(!pubj.contains("windfall") && !pubj.contains("\"deck\""), "nor the deck");
    assert_eq!(public(&s)["players"][0]["cards"], 1);
    assert_eq!(pv(&s, "a")["hand"][0]["title"], "Tailwind");
    assert_eq!(pv(&s, "b")["hand"].as_array().unwrap().len(), 0);
    assert!(pv(&s, "zz")["spectator"].as_bool().unwrap());
    // Played on your own turn before spinning.
    place(&mut s, 0, 30);
    act(&mut s, "b", json!({"type": "play", "card": 0}));
    assert_eq!(s.players[0].hand.len(), 1);
    act(&mut s, "a", json!({"type": "play", "card": 0}));
    assert_eq!(s.players[0].boost, 3);
    spin(&mut s, "a", 2);
    assert!(s.events.iter().any(|e| matches!(e.ev, Ev::Move { ref path, .. } if path.len() >= 2)));
    assert_eq!(s.players[0].boost, 0);
}

#[test]
fn cards_have_their_effects() {
    let mut s = game(2);
    place(&mut s, 0, 30);
    s.players[0].career = Some(0);
    s.players[0].salary = 30_000;
    s.players[0].married = true;
    s.players[0].kids = 2;
    s.players[0].hand = vec![Card::Family, Card::Raise, Card::Voucher, Card::Tip, Card::Hustle];
    let cash = s.players[0].cash;
    for _ in 0..5 {
        act(&mut s, "a", json!({"type": "play", "card": 0}));
    }
    let a = &s.players[0];
    assert!(a.hand.is_empty());
    assert_eq!(a.salary, 40_000);
    assert!(a.car && a.home);
    assert_eq!(a.cash, cash + 40_000 + 20_000);
    assert_eq!(s.invest.iter().filter(|o| **o == Some(0)).count(), 1);
    // A second voucher has nothing to give.
    s.players[0].hand = vec![Card::Voucher];
    act(&mut s, "a", json!({"type": "play", "card": 0}));
    assert_eq!(s.players[0].hand.len(), 1);
}

// ----------------------------------------------------------- retirement

#[test]
fn retirement_sells_houses_repays_loans_and_ends_the_game() {
    let mut s = game(2);
    let end = find(|k| *k == Kind::Retire)[0];
    // b is already retired.
    s.players[1].retired = true;
    s.players[1].place = 1;
    s.players[1].cash = 300_000;
    s.retired = 1;
    place(&mut s, 0, end - 2);
    let a = &mut s.players[0];
    a.cash = 100_000;
    a.loans = 3;
    a.kids = 2;
    a.houses = vec![0, 1];
    a.hand = vec![Card::Tailwind];
    spin(&mut s, "a", 9);
    assert_eq!(s.players[0].pos, end);
    assert_eq!(s.phase, Phase::Spinfor { why: Why::Sell { house: 0 } });
    spin(&mut s, "a", 8); // high
    assert_eq!(s.phase, Phase::Spinfor { why: Why::Sell { house: 1 } });
    spin(&mut s, "a", 2); // low
    let a = &s.players[0];
    assert!(a.retired && a.loans == 0 && a.houses.is_empty() && a.hand.is_empty());
    assert_eq!(a.place, 2);
    let want = 100_000 + HOUSES[0].high + HOUSES[1].low - 3 * LOAN + 2 * KID_GIFT + CARD_BONUS + PLACE_BONUS[1];
    assert_eq!(a.cash, want);
    let w = if want > 300_000 { 0 } else { 1 };
    assert_eq!(s.phase, Phase::Over { winners: vec![w] });
    assert!(GameOfLife::bot(&mut s, "a").is_none());
    // A rematch starts afresh, the next player first.
    act(&mut s, "b", json!({"type": "rematch"}));
    assert_eq!(s.round, 2);
    assert_eq!(s.order, vec!["b".to_string(), "a".to_string()]);
    assert!(s.players.iter().all(|x| x.pos == START && !x.retired));
}

#[test]
fn retired_players_are_skipped() {
    let mut s = game(3);
    s.players[1].retired = true;
    s.cur = 0;
    s.next_turn();
    assert_eq!(s.cur, 2);
    s.next_turn();
    assert_eq!(s.cur, 0);
}

// ----------------------------------------------------------------- bots

#[test]
fn bots_play_whole_games() {
    for n in 2..=6 {
        for seed in 0..6u64 {
            let mut s = GameOfLife::setup(&players(n), seed * 31 + n as u64);
            let ps = s.order.clone();
            let steps = couchlink_core::bot_playout::<GameOfLife>(&mut s, &ps, 20_000);
            assert!(s.over(), "{n} players seed {seed}: stuck after {steps} steps in {:?}", s.phase);
            assert!(s.players.iter().all(|x| x.retired && x.loans == 0));
            let places: std::collections::BTreeSet<u8> = s.players.iter().map(|x| x.place).collect();
            assert_eq!(places.len(), n);
            for pid in &ps {
                assert!(GameOfLife::bot(&mut s, pid).is_none());
            }
        }
    }
}

#[test]
fn bot_actions_always_change_the_state() {
    for seed in 0..10u64 {
        let mut s = GameOfLife::setup(&players(4), seed);
        let ps = s.order.clone();
        for _ in 0..3000 {
            if s.over() {
                break;
            }
            let mut acted = false;
            for pid in &ps {
                let mut probe = s.clone();
                if let Some(a) = GameOfLife::bot(&mut probe, pid) {
                    let before = snap(&probe);
                    GameOfLife::action(&mut probe, pid, a.clone());
                    assert_ne!(snap(&probe), before, "bot {pid} played a no-op {a:?} in {:?}", s.phase);
                    s = probe;
                    acted = true;
                    break;
                }
            }
            assert!(acted, "nobody acts in {:?}", s.phase);
        }
        assert!(s.over());
    }
}

#[test]
fn bots_pick_sensibly() {
    let mut s = game(2);
    s.phase = Phase::Career { options: vec![0, 4] };
    assert_eq!(GameOfLife::bot(&mut s, "a"), Some(Action::Career { pick: 1 }));
    s.phase = Phase::House { options: vec![8, 0], optional: false };
    s.players[0].cash = 100_000;
    assert_eq!(GameOfLife::bot(&mut s, "a"), Some(Action::Buy { pick: 1 }), "the affordable one");
    s.players[0].cash = 1_000;
    assert_eq!(GameOfLife::bot(&mut s, "a"), Some(Action::Buy { pick: 1 }), "the cheapest when broke");
    s.phase = Phase::House { options: vec![8, 0], optional: true };
    assert_eq!(GameOfLife::bot(&mut s, "a"), Some(Action::Done));
    s.phase = Phase::Insure;
    assert_eq!(GameOfLife::bot(&mut s, "a"), Some(Action::Done), "no cover when broke");
    s.players[0].cash = 60_000;
    assert_eq!(GameOfLife::bot(&mut s, "a"), Some(Action::Cover { cover: Cover::Car }));
    assert_eq!(GameOfLife::bot(&mut s, "b"), None, "not b's turn");
}

#[test]
fn seats_can_turn_into_bots_mid_game() {
    let mut s = game(3);
    act(&mut s, "a", json!({"type": "route", "branch": 1}));
    // a leaves: the bot takes over the same pid from here.
    let ps = s.order.clone();
    couchlink_core::bot_playout::<GameOfLife>(&mut s, &ps, 20_000);
    assert!(s.over());
}

// ----------------------------------------------------------------- json

#[test]
fn json_round_trip() {
    let st = json_setup::<GameOfLife>(r#"[{"pid":"a","name":"Ann"},{"pid":"b","name":"Ben"}]"#, 9).unwrap();
    let st = json_action::<GameOfLife>(&st, "a", r#"{"type":"route","branch":0}"#).unwrap();
    let st = json_action::<GameOfLife>(&st, "a", r#"{"type":"spin"}"#).unwrap();
    let s: State = serde_json::from_str(&st).unwrap();
    assert_eq!(s.cur, 1);
    assert!(json_action::<GameOfLife>(&st, "a", r#"{"type":"fly"}"#).is_err());
    let v: Value = serde_json::from_str(&json_public_view::<GameOfLife>(&st).unwrap()).unwrap();
    assert_eq!(v["players"][0]["name"], "Ann");
    assert!(v["board"].as_array().unwrap().len() > 80);
    let p: Value = serde_json::from_str(&json_private_view::<GameOfLife>(&st, "b").unwrap()).unwrap();
    assert_eq!(p["me"], "b");
    assert_eq!(p["opts"]["route"], json!([1, 2]));
}

#[test]
fn public_view_never_holds_hands_or_the_deck() {
    let mut s = game(4);
    let ps = s.order.clone();
    for _ in 0..400 {
        couchlink_core::bot_playout::<GameOfLife>(&mut s, &ps, 1);
        let held: Vec<Card> = s.players.iter().flat_map(|x| x.hand.clone()).collect();
        if held.is_empty() {
            continue;
        }
        let v = public(&s);
        let text = serde_json::to_string(&v).unwrap();
        assert!(!text.contains("\"hand\"") && !text.contains("\"deck\"") && !text.contains("\"rng\""));
        // Card titles only show up in the public view once played.
        let played: Vec<Card> = s.events.iter().filter_map(|e| if let Ev::Play { card, .. } = e.ev { Some(card) } else { None }).collect();
        for c in held {
            if !played.contains(&c) {
                assert!(!text.contains(&format!("\"card\":{}", serde_json::to_string(&c).unwrap())));
                assert!(!text.contains(c.text()));
            }
        }
    }
}

#[test]
fn phones_tapping_first_options_finish_games() {
    for seed in 0..40u64 {
        let mut s = GameOfLife::setup(&players(3), seed);
        for _ in 0..5000 {
            if s.over() {
                break;
            }
            let pid = s.pid(s.cur);
            let v = pv(&s, &pid);
            let o = &v["opts"];
            let a = if !o["route"].as_array().unwrap().is_empty() {
                json!({"type": "route", "branch": seed % 2})
            } else if !o["careers"].as_array().unwrap().is_empty() {
                json!({"type": "career", "pick": 0})
            } else if !o["houses"].as_array().unwrap().is_empty() {
                json!({"type": "buy", "pick": 0})
            } else if o["car"].is_i64() {
                json!({"type": "cover", "cover": "car"})
            } else if !o["invest"].as_array().unwrap().is_empty() {
                json!({"type": "invest", "number": o["invest"][0]})
            } else if o["done"].as_bool().unwrap() {
                json!({"type": "done"})
            } else if let Some(k) = v["hand"].as_array().unwrap().iter().position(|h| h["playable"].as_bool().unwrap()) {
                json!({"type": "play", "card": k})
            } else {
                json!({"type": "spin"})
            };
            act(&mut s, &pid, a);
        }
        assert!(s.over(), "seed {seed}");
    }
}
