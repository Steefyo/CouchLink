use super::*;
use couchlink_core::{bot_playout, json_action, json_bot_step, json_private_view, json_public_view, json_setup, players};
use serde_json::{json, Value};

fn act(s: &mut State, pid: &str, a: Value) {
    Roulette::action(s, pid, serde_json::from_value(a).unwrap());
}

fn bet(s: &mut State, pid: &str, spot: &str, amount: u32) {
    act(s, pid, json!({"type": "bet", "spot": spot, "amount": amount}));
}

fn game(n: usize) -> State {
    Roulette::setup(&players(n), 42)
}

fn dump(s: &State) -> String {
    serde_json::to_string(s).unwrap()
}

fn pv(s: &State) -> Value {
    serde_json::to_value(Roulette::public_view(s)).unwrap()
}

fn me(s: &State, pid: &str) -> Value {
    serde_json::to_value(Roulette::private_view(s, pid)).unwrap()
}

/// Chips a seat owns in total: in front of them plus on the felt.
fn owned(s: &State, pid: &str) -> u32 {
    s.seats[pid].chips + s.seats[pid].on_table()
}

fn assert_books_balance(s: &State) {
    for (pid, x) in &s.seats {
        let bought = START_CHIPS as i64 * (1 + x.rebuys as i64);
        assert_eq!(owned(s, pid) as i64, bought + x.net, "{pid}: chips + felt = buy-ins + net");
    }
}

// ---------------------------------------------------------------- the felt

#[test]
fn the_table_has_every_european_spot_once() {
    let spots = all_spots();
    let count = |k: Kind| spots.iter().filter(|s| s.kind == k).count();
    assert_eq!(count(Kind::Straight), 37);
    assert_eq!(count(Kind::Split), 60, "57 between numbers + 0-1, 0-2, 0-3");
    assert_eq!(count(Kind::Street), 14, "12 streets + trios 0-1-2 and 0-2-3");
    assert_eq!(count(Kind::Corner), 23, "22 corners + the first four");
    assert_eq!(count(Kind::Line), 11);
    assert_eq!(count(Kind::Dozen), 3);
    assert_eq!(count(Kind::Column), 3);
    assert_eq!(spots.len(), 157);
    let mut keys: Vec<&str> = spots.iter().map(|s| s.key.as_str()).collect();
    keys.sort();
    keys.dedup();
    assert_eq!(keys.len(), 157, "keys are unique");
    for s in spots {
        assert_eq!(spot(&s.key), Some(s));
        let size = match s.kind {
            Kind::Straight => 1,
            Kind::Split => 2,
            Kind::Street => 3,
            Kind::Corner => 4,
            Kind::Line => 6,
            Kind::Dozen | Kind::Column => 12,
            _ => 18,
        };
        assert_eq!(s.nums.len(), size, "{}", s.key);
    }
}

#[test]
fn pays_the_european_odds() {
    let table = [
        (Kind::Straight, 35),
        (Kind::Split, 17),
        (Kind::Street, 11),
        (Kind::Corner, 8),
        (Kind::Line, 5),
        (Kind::Dozen, 2),
        (Kind::Column, 2),
        (Kind::Red, 1),
        (Kind::Black, 1),
        (Kind::Odd, 1),
        (Kind::Even, 1),
        (Kind::Low, 1),
        (Kind::High, 1),
    ];
    for (k, p) in table {
        assert_eq!(k.payout(), p, "{k:?}");
    }
}

#[test]
fn every_number_is_covered_by_the_right_outside_bets() {
    for n in 0..=36u8 {
        let wins = |key: &str| spot(key).unwrap().covers(n);
        let real = n > 0;
        assert_eq!(wins("red"), real && REDS.contains(&n), "{n} red");
        assert_eq!(wins("black"), real && !REDS.contains(&n), "{n} black");
        assert_eq!(wins("odd"), real && n % 2 == 1, "{n} odd");
        assert_eq!(wins("even"), real && n % 2 == 0, "{n} even");
        assert_eq!(wins("low"), (1..=18).contains(&n), "{n} low");
        assert_eq!(wins("high"), (19..=36).contains(&n), "{n} high");
        for d in 1..=3u8 {
            assert_eq!(wins(&format!("dozen:{d}")), real && (n - 1) / 12 + 1 == d, "{n} dozen {d}");
            assert_eq!(wins(&format!("column:{d}")), real && (n - 1) % 3 + 1 == d, "{n} column {d}");
        }
        assert_eq!(color_of(n), if n == 0 { "green" } else if REDS.contains(&n) { "red" } else { "black" });
    }
}

#[test]
fn every_number_is_covered_by_the_right_inside_bets() {
    let spots = all_spots();
    for n in 0..=36u8 {
        let covering = |k: Kind| spots.iter().filter(|s| s.kind == k && s.covers(n)).count();
        assert_eq!(covering(Kind::Straight), 1, "{n}");
        if n == 0 {
            assert_eq!(covering(Kind::Split), 3, "0-1, 0-2, 0-3");
            assert_eq!(covering(Kind::Street), 2, "the two trios");
            assert_eq!(covering(Kind::Corner), 1, "the first four");
            assert_eq!(covering(Kind::Line), 0);
            continue;
        }
        // Layout: 12 streets of three; position 0 is the 1-4-7 column.
        let (row, pos) = ((n - 1) / 3, (n - 1) % 3);
        let sideways = (pos > 0) as usize + (pos < 2) as usize;
        let along = (row > 0) as usize + (row < 11) as usize;
        let zero = (n <= 3) as usize;
        assert_eq!(covering(Kind::Split), sideways + along + zero, "{n} splits");
        let trios = match n {
            1 | 3 => 1,
            2 => 2,
            _ => 0,
        };
        assert_eq!(covering(Kind::Street), 1 + trios, "{n} streets");
        assert_eq!(covering(Kind::Corner), sideways * along + zero, "{n} corners");
        assert_eq!(covering(Kind::Line), along, "{n} six lines");
        let street = format!("street:{}-{}-{}", 3 * row + 1, 3 * row + 2, 3 * row + 3);
        assert!(spot(&street).unwrap().covers(n));
    }
}

#[test]
fn every_bet_returns_stake_plus_payout_on_every_number() {
    for s in all_spots() {
        let mut total = 0;
        for n in 0..=36u8 {
            let r = s.returns(n, 10);
            let expect = if s.covers(n) {
                10 * (s.kind.payout() + 1)
            } else if n == 0 && s.kind.even_money() {
                5
            } else {
                0
            };
            assert_eq!(r, expect, "{} on {n}", s.key);
            total += s.returns(n, 2);
        }
        // Over all 37 pockets every bet returns 36 units per unit (the house
        // edge is the zero), plus half back on even-money bets with la partage.
        let partage = if s.kind.even_money() { 1 } else { 0 };
        assert_eq!(total, 72 + partage, "{}", s.key);
    }
}

#[test]
fn zero_takes_outside_bets_but_halves_even_money() {
    let mut s = game(1);
    for (spot, amount) in [
        ("red", 100),
        ("odd", 50),
        ("low", 25),
        ("dozen:1", 100),
        ("column:2", 100),
        ("straight:0", 10),
        ("split:0-2", 10),
        ("street:0-1-2", 10),
        ("corner:0-1-2-3", 10),
        ("straight:17", 10),
    ] {
        bet(&mut s, "a", spot, amount);
    }
    assert_eq!(s.seats["a"].chips, 1000 - 425);
    s.resolve(0);
    let paid: BTreeMap<String, u32> = s.last.as_ref().unwrap().bets.iter().map(|b| (b.spot.clone(), b.returned)).collect();
    assert_eq!(paid["red"], 50);
    assert_eq!(paid["odd"], 25);
    assert_eq!(paid["low"], 12, "half of 25, rounded down");
    assert_eq!(paid["dozen:1"], 0);
    assert_eq!(paid["column:2"], 0);
    assert_eq!(paid["straight:0"], 360);
    assert_eq!(paid["split:0-2"], 180);
    assert_eq!(paid["street:0-1-2"], 120);
    assert_eq!(paid["corner:0-1-2-3"], 90);
    assert_eq!(paid["straight:17"], 0);
    let r = s.seats["a"].result.clone().unwrap();
    assert_eq!((r.staked, r.returned, r.net, r.won), (425, 837, 412, true));
    assert_eq!(r.best, Some(Bet { spot: "straight:0".into(), amount: 360 }));
    assert_eq!(s.seats["a"].chips, 575 + 837);
    assert_books_balance(&s);
}

#[test]
fn a_win_on_seventeen_pays_like_the_sketch() {
    let mut s = game(2);
    bet(&mut s, "a", "straight:17", 5);
    bet(&mut s, "a", "black", 25);
    bet(&mut s, "b", "red", 100);
    s.resolve(17);
    assert_eq!(s.seats["a"].result.as_ref().unwrap().returned, 5 * 36 + 50);
    assert_eq!(s.seats["a"].chips, 1000 - 30 + 230);
    assert_eq!(s.seats["b"].chips, 900);
    assert!(!s.seats["b"].result.as_ref().unwrap().won);
    assert_eq!((s.seats["a"].buzz, s.seats["b"].buzz), (1, 0), "only the winner's phone buzzes");
    assert_books_balance(&s);
}

// -------------------------------------------------------------- validation

#[test]
fn illegal_bets_change_nothing() {
    let mut s = game(2);
    bet(&mut s, "a", "red", 100);
    let before = dump(&s);
    for (spot, amount) in [
        ("split:1-5", 10),
        ("split:2-1", 10),
        ("split:3-4", 10),
        ("split:0-4", 10),
        ("corner:1-2-3-4", 10),
        ("corner:3-4-6-7", 10),
        ("street:2-3-4", 10),
        ("line:1-2-3-4-5", 10),
        ("line:34-35-36-37-38-39", 10),
        ("straight:37", 10),
        ("dozen:4", 10),
        ("column:0", 10),
        ("green", 10),
        ("", 10),
        ("red", 0),
        ("black", 901),
    ] {
        bet(&mut s, "a", spot, amount);
        assert_eq!(dump(&s), before, "{spot} × {amount}");
    }
    bet(&mut s, "zed", "red", 10);
    act(&mut s, "zed", json!({"type": "ready"}));
    assert_eq!(dump(&s), before, "unseated pids do nothing");
    bet(&mut s, "a", "black", 900);
    assert_eq!(s.seats["a"].chips, 0, "every last chip can go on the felt");
}

#[test]
fn ready_needs_chips_down_and_locks_the_bets() {
    let mut s = game(2);
    let before = dump(&s);
    act(&mut s, "a", json!({"type": "ready"}));
    act(&mut s, "a", json!({"type": "unready"}));
    act(&mut s, "a", json!({"type": "rebuy"}));
    act(&mut s, "a", json!({"type": "undo"}));
    act(&mut s, "a", json!({"type": "repeat"}));
    assert_eq!(dump(&s), before, "nothing to ready, undo, repeat or rebuy");
    bet(&mut s, "a", "red", 100);
    act(&mut s, "a", json!({"type": "ready"}));
    assert_eq!(s.seats["a"].status, Status::Ready);
    let locked = dump(&s);
    bet(&mut s, "a", "black", 100);
    act(&mut s, "a", json!({"type": "undo"}));
    act(&mut s, "a", json!({"type": "clear"}));
    act(&mut s, "a", json!({"type": "pass"}));
    assert_eq!(dump(&s), locked, "a ready seat can't touch its chips");
    act(&mut s, "a", json!({"type": "unready"}));
    assert_eq!(s.seats["a"].status, Status::Betting);
    bet(&mut s, "a", "black", 100);
    assert_eq!(s.seats["a"].on_table(), 200);
}

#[test]
fn malformed_actions_are_errors() {
    let st = json_setup::<Roulette>(&serde_json::to_string(&players(1)).unwrap(), 1).unwrap();
    assert!(json_action::<Roulette>(&st, "a", r#"{"type":"bet","spot":"red"}"#).is_err());
    assert!(json_action::<Roulette>(&st, "a", r#"{"type":"bet","spot":"red","amount":-5}"#).is_err());
    assert!(json_action::<Roulette>(&st, "a", r#"{"type":"double"}"#).is_err());
}

// --------------------------------------------------------- chip accounting

#[test]
fn chips_move_with_bets_undo_clear_and_repeat() {
    let mut s = game(1);
    bet(&mut s, "a", "red", 25);
    bet(&mut s, "a", "red", 25);
    bet(&mut s, "a", "straight:7", 5);
    assert_eq!((s.seats["a"].chips, s.seats["a"].on_table()), (945, 55));
    assert_eq!(pv(&s)["seats"]["a"]["bets"], json!([{"spot": "red", "amount": 50}, {"spot": "straight:7", "amount": 5}]));
    act(&mut s, "a", json!({"type": "undo"}));
    assert_eq!((s.seats["a"].chips, s.seats["a"].on_table()), (950, 50));
    act(&mut s, "a", json!({"type": "clear"}));
    assert_eq!((s.seats["a"].chips, s.seats["a"].on_table()), (1000, 0));
    bet(&mut s, "a", "dozen:1", 100);
    bet(&mut s, "a", "split:8-11", 10);
    s.resolve(30);
    assert_eq!(s.seats["a"].chips, 890);
    assert_eq!(s.seats["a"].prev, vec![Bet { spot: "dozen:1".into(), amount: 100 }, Bet { spot: "split:8-11".into(), amount: 10 }]);
    assert_eq!(me(&s, "a")["prev_total"], 110);
    act(&mut s, "a", json!({"type": "repeat"}));
    assert_eq!((s.seats["a"].chips, s.seats["a"].on_table()), (780, 110));
    s.resolve(11);
    assert_eq!(s.seats["a"].chips, 780 + 300 + 180);
    assert_books_balance(&s);
}

#[test]
fn repeat_needs_enough_chips() {
    let mut s = game(1);
    bet(&mut s, "a", "red", 600);
    s.resolve(2);
    assert_eq!(s.seats["a"].chips, 400);
    let before = dump(&s);
    act(&mut s, "a", json!({"type": "repeat"}));
    assert_eq!(dump(&s), before);
    assert_eq!(me(&s, "a")["can_repeat"], false);
}

#[test]
fn going_broke_then_rebuying() {
    let mut s = game(2);
    bet(&mut s, "a", "red", 1000);
    act(&mut s, "a", json!({"type": "ready"}));
    act(&mut s, "b", json!({"type": "pass"}));
    assert_eq!(s.round, 2);
    let n = s.last.as_ref().unwrap().number;
    if is_red(n) {
        s.seats.get_mut("a").unwrap().chips = 0; // force the loss for this test
        s.seats.get_mut("a").unwrap().net = -1000;
    }
    assert!(s.seats["a"].broke());
    assert_eq!(me(&s, "a")["can_rebuy"], true);
    assert_eq!(me(&s, "a")["can_pass"], false);
    // The wheel doesn't wait for a broke seat.
    assert_eq!(pv(&s)["waiting"], json!(["b"]));
    bet(&mut s, "b", "odd", 5);
    act(&mut s, "b", json!({"type": "ready"}));
    assert_eq!(s.round, 3, "spun without the broke player");
    act(&mut s, "a", json!({"type": "rebuy"}));
    assert_eq!((s.seats["a"].chips, s.seats["a"].rebuys), (1000, 1));
    act(&mut s, "a", json!({"type": "rebuy"}));
    assert_eq!(s.seats["a"].chips, 1000, "only when broke");
    assert_books_balance(&s);
}

#[test]
fn everyone_broke_waits_for_rebuys() {
    let mut s = game(2);
    for p in ["a", "b"] {
        let x = s.seats.get_mut(p).unwrap();
        x.chips = 0;
        x.net = -1000;
    }
    assert_eq!(pv(&s)["waiting"], json!(["a", "b"]));
    act(&mut s, "a", json!({"type": "pass"}));
    assert_eq!(s.round, 1, "no spin with nobody able to play");
    act(&mut s, "a", json!({"type": "rebuy"}));
    assert_eq!(pv(&s)["waiting"], json!(["a"]));
}

// -------------------------------------------------------------- round flow

#[test]
fn the_wheel_spins_once_everyone_is_ready_or_passed() {
    let mut s = game(3);
    bet(&mut s, "a", "red", 100);
    act(&mut s, "a", json!({"type": "ready"}));
    assert_eq!(pv(&s)["waiting"], json!(["b", "c"]));
    bet(&mut s, "b", "straight:17", 25);
    act(&mut s, "b", json!({"type": "ready"}));
    assert_eq!(s.round, 1);
    assert!(s.last.is_none());
    bet(&mut s, "c", "black", 50);
    act(&mut s, "c", json!({"type": "pass"}));
    assert_eq!(s.seats["c"].chips, 1000, "passing takes your chips back");
    assert_eq!(s.round, 2);
    let last = s.last.clone().unwrap();
    assert_eq!(last.seq, 1);
    assert_eq!(s.history, vec![last.number]);
    assert_eq!(last.bets.len(), 2);
    assert!(last.results.contains_key("a") && last.results.contains_key("b") && !last.results.contains_key("c"));
    assert!(s.seats["c"].result.is_none());
    for x in s.seats.values() {
        assert_eq!(x.status, Status::Betting, "the next round opens");
        assert!(x.bets.is_empty());
    }
    assert_eq!(pv(&s)["waiting"], json!(["a", "b", "c"]));
    assert_books_balance(&s);
}

#[test]
fn a_table_of_passes_still_spins() {
    let mut s = game(2);
    act(&mut s, "a", json!({"type": "pass"}));
    act(&mut s, "b", json!({"type": "pass"}));
    assert_eq!(s.round, 2);
    assert!(s.last.as_ref().unwrap().bets.is_empty());
}

#[test]
fn spins_are_seeded_and_cover_the_wheel() {
    let mut seen = [0u32; 37];
    let mut s = game(1);
    for _ in 0..2000 {
        act(&mut s, "a", json!({"type": "pass"}));
        seen[s.last.as_ref().unwrap().number as usize] += 1;
    }
    assert!(seen.iter().all(|&k| k > 20), "every pocket comes up: {seen:?}");
    assert_eq!(s.history.len(), HISTORY);
    let mut t = game(1);
    for _ in 0..2000 {
        act(&mut t, "a", json!({"type": "pass"}));
    }
    assert_eq!(s.history, t.history, "same seed, same numbers");
}

#[test]
fn the_wheel_holds_every_number_once() {
    let mut w = WHEEL.to_vec();
    w.sort();
    assert_eq!(w, (0..=36).collect::<Vec<u8>>());
    // Colours alternate around the wheel.
    for i in 1..36 {
        assert_ne!(is_red(WHEEL[i]), is_red(WHEEL[i + 1]));
    }
}

// ------------------------------------------------------------------ views

#[test]
fn views_never_hold_the_rng() {
    let mut s = game(3);
    bet(&mut s, "a", "red", 100);
    let p = serde_json::to_string(&Roulette::public_view(&s)).unwrap();
    assert!(!p.contains("rng") && !p.contains("\"s\""), "the next spin can't be predicted from the main screen");
    for pid in ["a", "b", "zed"] {
        let m = serde_json::to_string(&Roulette::private_view(&s, pid)).unwrap();
        assert!(!m.contains("rng"));
    }
    let v = pv(&s);
    assert_eq!(v["order"], json!(["a", "b", "c"]));
    assert_eq!(v["seats"]["a"]["on_table"], 100);
    assert_eq!(v["seats"]["a"]["chips"], 900);
    assert_eq!(v["la_partage"], true);
    assert!(v["last"].is_null());
}

#[test]
fn phone_view_has_its_buttons_and_spectators_watch() {
    let mut s = game(2);
    let a = me(&s, "a");
    assert_eq!(a["me"], "a");
    assert_eq!(a["chips"], 1000);
    assert_eq!((a["can_bet"].as_bool(), a["can_ready"].as_bool(), a["can_pass"].as_bool()), (Some(true), Some(false), Some(true)));
    bet(&mut s, "a", "corner:1-2-4-5", 25);
    let a = me(&s, "a");
    assert_eq!(a["bets"], json!([{"spot": "corner:1-2-4-5", "amount": 25}]));
    assert_eq!((a["can_undo"].as_bool(), a["can_ready"].as_bool()), (Some(true), Some(true)));
    act(&mut s, "a", json!({"type": "ready"}));
    let a = me(&s, "a");
    assert_eq!((a["status"].as_str(), a["can_bet"].as_bool(), a["can_unready"].as_bool()), (Some("ready"), Some(false), Some(true)));
    let spec = me(&s, "zed");
    assert_eq!(spec["spectator"], true);
    assert!(spec.get("chips").is_none());
    assert_eq!(spec["seats"]["a"]["on_table"], 25);
    assert!(me(&s, "a").get("spectator").is_none());
}

#[test]
fn the_last_spin_is_on_the_tv() {
    let mut s = game(2);
    bet(&mut s, "a", "straight:5", 5);
    bet(&mut s, "b", "low", 25);
    s.resolve(5);
    let v = pv(&s);
    assert_eq!(v["last"]["number"], 5);
    assert_eq!(v["last"]["color"], "red");
    assert_eq!(v["last"]["seq"], 1);
    assert_eq!(v["last"]["bets"], json!([
        {"pid": "a", "spot": "straight:5", "amount": 5, "returned": 180},
        {"pid": "b", "spot": "low", "amount": 25, "returned": 50},
    ]));
    assert_eq!(v["last"]["results"]["a"]["net"], 175);
    assert_eq!(v["history"], json!([5]));
    assert_eq!(v["round"], 2);
}

#[test]
fn json_bridge_round_trip() {
    let st = json_setup::<Roulette>(&serde_json::to_string(&players(2)).unwrap(), 9).unwrap();
    let st = json_action::<Roulette>(&st, "a", r#"{"type":"bet","spot":"split:17-20","amount":25}"#).unwrap();
    let st = json_action::<Roulette>(&st, "a", r#"{"type":"ready"}"#).unwrap();
    let st = json_action::<Roulette>(&st, "b", r#"{"type":"pass"}"#).unwrap();
    let parsed: State = serde_json::from_str(&st).unwrap();
    assert_eq!(serde_json::to_string(&parsed).unwrap(), st, "state survives a JSON round trip");
    assert_eq!(parsed.round, 2);
    let p: Value = serde_json::from_str(&json_public_view::<Roulette>(&st).unwrap()).unwrap();
    assert_eq!(p["last"]["bets"][0]["spot"], "split:17-20");
    let m: Value = serde_json::from_str(&json_private_view::<Roulette>(&st, "a").unwrap()).unwrap();
    assert_eq!(m["prev_total"], 25);
}

// ------------------------------------------------------------------- bots

#[test]
fn bots_play_long_sessions_at_every_table_size() {
    for n in 1..=8 {
        for seed in [1, 2024] {
            let mut s = Roulette::setup(&players(n), seed);
            let pids = s.order.clone();
            let steps = bot_playout::<Roulette>(&mut s, &pids, 2000);
            assert!(steps >= 2000, "{n} bots never get stuck");
            assert!(s.round > 2000 / (6 * n as u32), "{n} bots, seed {seed}: only {} rounds", s.round);
            assert_books_balance(&s);
            for x in s.seats.values() {
                assert!(x.bets.len() <= 4);
            }
        }
    }
}

#[test]
fn bots_mix_their_bets_and_stay_within_budget() {
    let mut s = Roulette::setup(&players(4), 5);
    let pids = s.order.clone();
    let mut kinds = std::collections::BTreeSet::new();
    let mut spins = 0;
    let mut seq = 0;
    for _ in 0..6000 {
        if let Some(l) = &s.last {
            if l.seq != seq {
                seq = l.seq;
                spins += 1;
                for b in &l.bets {
                    kinds.insert(format!("{:?}", spot(&b.spot).unwrap().kind));
                }
            }
        }
        // Before each step: nobody bets more than about a tenth of their chips.
        for x in s.seats.values() {
            let total = x.chips + x.on_table();
            assert!(x.on_table() <= ((total / 10) / 5 * 5).max(5), "a bot stakes about a tenth of its chips");
        }
        bot_playout::<Roulette>(&mut s, &pids, 1);
    }
    assert!(spins > 100);
    for k in ["Red", "Black", "Odd", "Even", "Low", "High", "Dozen", "Column", "Straight", "Split", "Corner"] {
        assert!(kinds.contains(k), "bots sometimes bet {k}: {kinds:?}");
    }
}

#[test]
fn bot_rebuys_when_broke_and_idles_when_ready() {
    let mut s = game(3);
    {
        let a = s.seats.get_mut("a").unwrap();
        a.chips = 0;
        a.net = -1000;
    }
    assert!(matches!(Roulette::bot(&mut s, "a"), Some(Action::Rebuy)));
    bet(&mut s, "b", "red", 5);
    act(&mut s, "b", json!({"type": "ready"}));
    assert!(Roulette::bot(&mut s, "b").is_none(), "a ready seat has nothing to do");
    assert!(Roulette::bot(&mut s, "zed").is_none());
}

#[test]
fn bot_bets_its_last_few_chips() {
    let mut s = game(1);
    {
        let a = s.seats.get_mut("a").unwrap();
        a.chips = 3;
        a.net = -997;
    }
    let first: State = serde_json::from_str(&json_bot_step::<Roulette>(&dump(&s), "a").unwrap().unwrap()).unwrap();
    let a = &first.seats["a"];
    assert!(first.round == 2 || (a.on_table() == 3 && a.chips == 0), "passes, or puts its last 3 chips on a colour");
    assert!(a.bets.iter().all(|b| b.spot == "red" || b.spot == "black"));
    assert_books_balance(&first);
}

#[test]
fn a_bot_taking_any_seat_unblocks_the_table() {
    // Two phones are ready; the third player walks off and a bot takes over.
    let mut s = game(3);
    for p in ["a", "b"] {
        bet(&mut s, p, "even", 25);
        act(&mut s, p, json!({"type": "ready"}));
    }
    bet(&mut s, "c", "straight:3", 5);
    let mut steps = 0;
    while s.round == 1 && steps < 10 {
        let st = dump(&s);
        if let Some(next) = json_bot_step::<Roulette>(&st, "c").unwrap() {
            s = serde_json::from_str(&next).unwrap();
        }
        steps += 1;
    }
    assert_eq!(s.round, 2, "the bot finished c's round");
    assert_books_balance(&s);
}
