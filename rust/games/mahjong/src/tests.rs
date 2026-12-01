use super::*;
use couchlink_core::{bot_playout, json_action, json_bot_step, json_private_view, json_public_view, json_setup, players};
use serde_json::{json, Value};

// ---------------------------------------------------------------- helpers

/// "1d" dots, "1b" bamboo, "1c" characters, E S W N winds, R G Wh dragons,
/// F1–F4 flowers, S1–S4 seasons.
fn tile(x: &str) -> Tile {
    match x {
        "E" => 27,
        "S" => 28,
        "W" => 29,
        "N" => 30,
        "R" => 31,
        "G" => 32,
        "Wh" => 33,
        _ if x.starts_with('F') => FLOWER1 + x[1..].parse::<u8>().unwrap() - 1,
        _ if x.starts_with('S') => SEASON1 + x[1..].parse::<u8>().unwrap() - 1,
        _ => {
            let n: u8 = x[..1].parse().unwrap();
            let s = match &x[1..] {
                "d" => 0,
                "b" => 1,
                "c" => 2,
                _ => panic!("bad tile {x}"),
            };
            s * 9 + n - 1
        }
    }
}

fn ts(x: &str) -> Vec<Tile> {
    x.split_whitespace().map(tile).collect()
}

fn cs(x: &str) -> Counts {
    counts(&ts(x))
}

fn act(s: &mut State, pid: &str, a: Value) {
    Mahjong::action(s, pid, serde_json::from_value(a).unwrap());
}

const P: [&str; 4] = ["a", "b", "c", "d"];

fn new_game(seed: u64, min: u8) -> State {
    let mut s = Mahjong::setup(&players(4), seed);
    act(&mut s, "a", json!({"type": "settings", "min_faan": min, "full": false}));
    act(&mut s, "a", json!({"type": "start"}));
    s
}

fn dealt(seed: u64, min: u8) -> State {
    let mut s = new_game(seed, min);
    act(&mut s, "a", json!({"type": "roll"}));
    assert_eq!(s.phase, Phase::Play);
    s
}

/// A hand in progress with chosen hands and wall. `turn` must discard
/// (give that seat 3n+2 tiles). The wall's front comes first.
fn rigged(hands: [&str; 4], wall: &str, turn: usize, min: u8) -> State {
    let mut s = dealt(1, min);
    for (i, h) in hands.iter().enumerate() {
        s.seats[i].hand = ts(h);
        s.seats[i].melds.clear();
        s.seats[i].flowers.clear();
        s.seats[i].discards.clear();
    }
    s.wall = ts(wall);
    s.head = 0;
    s.tail = 0;
    s.turn = turn;
    s.step = Step::Discard;
    s.drawn = Some(*s.seats[turn].hand.last().unwrap_or(&0));
    s.replacement = false;
    s.heavenly = false;
    s.window = None;
    s
}

fn discard(s: &mut State, seat: usize, t: &str) {
    let before = s.seq;
    act(s, P[seat], json!({"type": "discard", "tile": tile(t)}));
    assert_eq!(s.seq, before + 1, "discard {t} by seat {seat} accepted");
}

fn claim(s: &mut State, seat: usize, call: &str, low: Option<&str>) {
    let a = match low {
        Some(l) => json!({"type": "claim", "call": call, "low": tile(l)}),
        None => json!({"type": "claim", "call": call}),
    };
    act(s, P[seat], a);
}

fn pass(s: &mut State, seat: usize) {
    act(s, P[seat], json!({"type": "pass"}));
}

fn win(hand: &str, melds: &[Meld], flowers: &str, seat_wind: u8, self_drawn: bool) -> Option<faan::Score> {
    let f = ts(flowers);
    faan::score(&Win {
        concealed: cs(hand),
        melds,
        flowers: &f,
        seat_wind,
        prevailing: 0,
        self_drawn,
        last_tile: false,
        replacement: false,
        robbed: false,
        heavenly: false,
    })
}

fn has(s: &faan::Score, name: &str, faan: u8) -> bool {
    s.lines.iter().any(|l| l.name == name && l.faan == faan)
}

fn pung(t: &str) -> Meld {
    Meld { kind: MeldKind::Pung, tile: tile(t), claimed: Some(tile(t)), from: Some(1) }
}

fn chow(t: &str) -> Meld {
    Meld { kind: MeldKind::Chow, tile: tile(t), claimed: Some(tile(t)), from: Some(3) }
}

// ------------------------------------------------------------ tiles, deal

#[test]
fn a_set_has_144_tiles() {
    let set = full_set();
    assert_eq!(set.len(), 144);
    for k in 0..34u8 {
        assert_eq!(set.iter().filter(|&&t| t == k).count(), 4);
    }
    for b in 34..42u8 {
        assert_eq!(set.iter().filter(|&&t| t == b).count(), 1);
    }
}

#[test]
fn notation_matches_the_kinds() {
    assert_eq!(tile("1d"), 0);
    assert_eq!(tile("9c"), 26);
    assert_eq!(tile("E"), EAST);
    assert_eq!(tile("Wh"), WHITE);
    assert_eq!(tile("S4"), 41);
    assert_eq!(bonus_num(tile("F3")), 3);
    assert_eq!(bonus_num(tile("S1")), 1);
}

#[test]
fn setup_waits_for_seat_zero_then_the_dealer_rolls() {
    let mut s = Mahjong::setup(&players(4), 3);
    assert_eq!(s.phase, Phase::Setup);
    act(&mut s, "b", json!({"type": "start"}));
    assert_eq!(s.phase, Phase::Setup, "only seat 0 starts");
    act(&mut s, "a", json!({"type": "settings", "min_faan": 2, "full": true}));
    assert_eq!(s.opts.min_faan, 3, "2 is not a choice");
    act(&mut s, "a", json!({"type": "settings", "min_faan": 1, "full": true}));
    assert_eq!((s.opts.min_faan, s.opts.full), (1, true));
    act(&mut s, "a", json!({"type": "start"}));
    assert_eq!(s.phase, Phase::Roll);
    act(&mut s, "b", json!({"type": "roll"}));
    assert_eq!(s.phase, Phase::Roll, "only the dealer rolls");
    act(&mut s, "a", json!({"type": "roll"}));
    assert_eq!(s.phase, Phase::Play);
    assert!(s.dice.iter().all(|d| (1..=6).contains(d)));
}

#[test]
fn the_deal_gives_fourteen_to_the_dealer_and_thirteen_to_the_rest() {
    for seed in 0..40 {
        let s = dealt(seed, 3);
        for (i, x) in s.seats.iter().enumerate() {
            assert_eq!(x.hand.len(), if i == s.dealer { 14 } else { 13 });
            assert!(x.hand.iter().all(|&t| !is_bonus(t)), "no flowers stay in a hand");
            assert!(x.flowers.iter().all(|&t| is_bonus(t)));
        }
        let held: usize = s.seats.iter().map(|x| x.hand.len() + x.flowers.len()).sum();
        assert_eq!(held + s.left(), 144);
        let flowers: usize = s.seats.iter().map(|x| x.flowers.len()).sum();
        assert_eq!(s.tail, flowers, "one replacement from the back per flower");
        assert_eq!(s.head, 53);
        assert_eq!(s.ring().iter().map(|&x| x as usize).sum::<usize>(), s.left());
        assert_eq!((s.turn, s.step), (s.dealer, Step::Discard));
    }
}

#[test]
fn a_drawn_flower_is_set_aside_and_replaced_from_the_back() {
    // Seat 0 discards; seat 1 draws F2 (front), then a replacement from the
    // back: S3 (another bonus), then 5c.
    let mut s = rigged(
        ["1d 2d 3d 4d 5d 6d 7d 8d 9d 1b 2b 3b 4b E", "1c 1c 4c 5c 6c 7c 8c 9c 2b 3b 4b 5b 6b", "1d 2d 3d 4d 5d 6d 7d 8d 9d 1b 1b 3b 4b", "N N N 1c 2c 3c 4c 5c 6c 7c 8c 9c 2d"],
        "F2 9b 9b 9b 5c S3",
        0,
        3,
    );
    discard(&mut s, 0, "E");
    assert_eq!(s.turn, 1);
    assert_eq!(s.seats[1].flowers, ts("F2 S3"));
    assert_eq!(s.seats[1].hand.len(), 14);
    assert_eq!(s.drawn, Some(tile("5c")));
    assert!(s.replacement);
    assert_eq!((s.head, s.tail), (1, 2));
    assert_eq!(s.event.as_ref().unwrap().kind, "flower");
}

// ------------------------------------------------------------ shapes

#[test]
fn win_shapes() {
    assert!(is_complete(&cs("1d 2d 3d 4d 5d 6d 7b 8b 9b E E E R R"), 4));
    assert!(is_complete(&cs("1d 1d 1d 2d 3d 4d 5d 6d 7d 8d 9d 9d 9d 5d"), 4), "nine gates shape");
    assert!(!is_complete(&cs("1d 2d 3d 4d 5d 6d 7b 8b 9b E E E R G"), 4));
    assert!(is_complete(&cs("1d 1d 3b 3b 5c 5c E E R R 9d 9d 7b 7b"), 4), "seven pairs");
    assert!(!is_complete(&cs("1d 1d 1d 1d 5c 5c E E R R 9d 9d 7b 7b"), 4), "four alike are not two pairs");
    assert!(is_complete(&cs("1d 9d 1b 9b 1c 9c E S W N R G Wh Wh"), 4), "thirteen orphans");
    assert!(!is_complete(&cs("1d 9d 1b 9b 1c 9c E S W N R G 5d Wh"), 4));
    // With exposed sets, only the rest must be complete.
    assert!(is_complete(&cs("2b 3b 4b R R"), 3 - 2));
    assert!(!is_complete(&cs("1d 1d 3b 3b 5c 5c E E"), 2), "seven pairs only with nothing exposed");
    assert_eq!(waits(&cs("1d 2d 3d 4d 5d 6d 7b 8b 9b E E E 5c"), 4), ts("5c"));
    assert_eq!(waits(&cs("2d 3d 4d 5d 6d 7b 8b 9b E E E R R"), 4), ts("1d 4d 7d"));
    assert_eq!(waits(&cs("1d 1d 1d 2d 3d 4d 5d 6d 7d 8d 9d 9d 9d"), 4).len(), 9, "nine gates waits on all nine");
}

#[test]
fn shanten_counts() {
    assert_eq!(shanten(&cs("1d 2d 3d 4d 5d 6d 7b 8b 9b E E E R R"), 4), -1);
    assert_eq!(shanten(&cs("1d 2d 3d 4d 5d 6d 7b 8b 9b E E E 5c"), 4), 0);
    assert_eq!(shanten(&cs("1d 2d 3d 4d 5d 6d 7b 8b 9b E E 5c 9c"), 4), 1);
    assert_eq!(shanten_seven_pairs(&cs("1d 1d 3b 3b 5c 5c E E R R 9d 9d 7b")), 0);
    assert_eq!(shanten_orphans(&cs("1d 9d 1b 9b 1c 9c E S W N R G Wh")), 0);
    assert_eq!(shanten_pungs(&cs("1d 1d 1d 3b 3b 3b 5c 5c 5c E E R R"), 4), 0);
    assert_eq!(shanten_regular(&cs("2b 3b R R"), 1), 0);
    // Removing a suit for a one-suit plan.
    assert_eq!(shanten_one_suit(&cs("1d 2d 3d 4d 5d 6d 7d 8d 9d E E E 5c"), 4, 0), 0);
    assert_eq!(shanten_one_suit(&cs("1d 2d 3d 4d 5d 6d 7d 8d 9d E E E 5c"), 4, 1), 6);
}

#[test]
fn shanten_agrees_with_win_detection_on_random_hands() {
    let mut rng = Rng::new(5);
    let set: Vec<Tile> = (0..34u8).flat_map(|t| [t; 4]).collect();
    for _ in 0..3000 {
        let mut v = set.clone();
        rng.shuffle(&mut v);
        let c = counts(&v[..14]);
        assert_eq!(shanten(&c, 4) == -1, is_complete(&c, 4), "{:?}", &v[..14]);
        let c13 = counts(&v[..13]);
        if c13.iter().all(|&x| x < 4) {
            assert_eq!(shanten(&c13, 4) == 0, !waits(&c13, 4).is_empty(), "{:?}", &v[..13]);
        }
    }
}

// --------------------------------------------------------------- faan

#[test]
fn faan_self_drawn_concealed_and_flowers() {
    let s = win("1d 2d 3d 4d 5d 6d 7b 8b 9b 2c 3c 4c 5c 5c", &[], "", 1, true).unwrap();
    assert!(has(&s, "Self-drawn", 1));
    assert!(has(&s, "Concealed hand", 1));
    assert!(has(&s, "No flowers", 1));
    assert!(has(&s, "All chows", 1));
    assert_eq!(s.faan, 4);
    // Seat South (wind 1) owns flower 2 and season 2; others don't score.
    let s = win("4d 5d 6d 7b 8b 9b 2c 3c 4c 5c 5c", &[chow("1b")], "F2 S2 F1", 1, false).unwrap();
    assert!(has(&s, "Own flower", 1));
    assert!(has(&s, "Own season", 1));
    assert!(!s.lines.iter().any(|l| l.name == "No flowers" || l.name == "Concealed hand" || l.name == "Self-drawn"));
}

#[test]
fn faan_dragons_and_winds() {
    let s = win("R R R 2d 3d 4d 6b 7b 8b 9c 9c", &[pung("S")], "F1", 1, false).unwrap();
    assert!(has(&s, "Red dragon pung", 1));
    assert!(has(&s, "Seat wind", 1), "South seat with a South pung");
    assert!(!s.lines.iter().any(|l| l.name == "Prevailing wind"));
    let s = win("E E E 2d 3d 4d 6b 7b 8b 9c 9c", &[pung("G")], "F2", 0, false).unwrap();
    assert!(has(&s, "Seat wind", 1) && has(&s, "Prevailing wind", 1), "East in the East round scores twice");
    assert!(has(&s, "Green dragon pung", 1));
    let s = win("R R R G G G Wh Wh 6b 7b 8b 9c 9c 9c", &[], "F2", 2, false).unwrap();
    assert!(has(&s, "Small dragons", 5));
    let s = win("R R R G G G 6b 6b 6b 7b 8b 9c 9c 9c", &[], "F2", 2, false).unwrap();
    assert!(!has(&s, "Small dragons", 5), "the pair must be a dragon");
    let s = win("R R R G G G Wh Wh Wh 7b 8b 9b 9c 9c", &[], "F2", 2, false).unwrap();
    assert!(has(&s, "Great dragons", 8));
    assert!(!s.lines.iter().any(|l| l.name.ends_with("dragon pung")), "great dragons replaces the pungs");
    let s = win("R R R G G G Wh Wh 1c 2c 3c 9c 9c 9c", &[], "F2", 2, false).unwrap();
    assert!(has(&s, "Small dragons", 5));
    assert!(has(&s, "Mixed one suit", 3));
    assert!(!s.lines.iter().any(|l| l.name.ends_with("dragon pung")));
}

#[test]
fn faan_hand_patterns() {
    let s = win("1d 1d 1d 5b 5b 5b 9c 9c 9c 7d 7d", &[pung("3b")], "F2", 2, false).unwrap();
    assert!(has(&s, "All pungs", 3));
    let s = win("1d 2d 3d 4d 4d 4d 7d 8d 9d E E", &[pung("N")], "F2", 2, false).unwrap();
    assert!(has(&s, "Mixed one suit", 3));
    let s = win("1d 2d 3d 4d 4d 4d 7d 8d 9d 5d 5d", &[chow("2d")], "F2", 2, false).unwrap();
    assert!(has(&s, "Pure one suit", 7));
    assert!(!s.lines.iter().any(|l| l.name == "Mixed one suit"));
    let s = win("1d 1d 3b 3b 5c 5c E E R R 9d 9d 7b 7b", &[], "F2", 2, false).unwrap();
    assert!(has(&s, "Seven pairs", 4));
    assert!(has(&s, "Concealed hand", 1));
    let s = win("1d 1d 3d 3d 5d 5d 6d 6d 7d 7d 9d 9d 8d 8d", &[], "", 2, true).unwrap();
    // 7 pure + 4 seven pairs (or a regular split) + more: capped.
    assert_eq!(s.faan, faan::LIMIT);
}

#[test]
fn faan_limit_hands() {
    let s = win("1d 9d 1b 9b 1c 9c E S W N R G Wh Wh", &[], "F2", 2, false).unwrap();
    assert!(has(&s, "Thirteen orphans", 10));
    assert_eq!(s.faan, 10);
    let s = win("E E E S S S R R R N N", &[pung("G")], "F2", 2, false).unwrap();
    assert!(has(&s, "All honours", 10));
    assert_eq!(s.faan, 10);
    let s = win("E E E S S S W W W 2d 2d", &[pung("N")], "F2", 2, false).unwrap();
    assert!(has(&s, "Great four winds", 10));
    let mut w = Win {
        concealed: cs("1d 2d 3d 4d 5d 6d 7b 8b 9b 2c 3c 4c 5c 5c"),
        melds: &[],
        flowers: &[],
        seat_wind: 0,
        prevailing: 0,
        self_drawn: true,
        last_tile: false,
        replacement: false,
        robbed: false,
        heavenly: true,
    };
    let s = faan::score(&w).unwrap();
    assert!(has(&s, "Heavenly hand", 10));
    assert_eq!(s.faan, 10);
    w.heavenly = false;
    w.last_tile = true;
    w.replacement = true;
    let s = faan::score(&w).unwrap();
    assert!(has(&s, "Last tile", 1));
    assert!(has(&s, "Replacement tile", 1));
    w.self_drawn = false;
    w.replacement = true;
    w.robbed = true;
    let s = faan::score(&w).unwrap();
    assert!(!s.lines.iter().any(|l| l.name == "Replacement tile"), "only when self-drawn");
    assert!(has(&s, "Robbing the kong", 1));
}

#[test]
fn faan_picks_the_best_split() {
    // 111 222 333 dots can be three pungs or three chows.
    let s = win("1d 1d 1d 2d 2d 2d 3d 3d 3d 5b 5b 5b 9c 9c", &[], "F2", 2, false).unwrap();
    assert!(has(&s, "All pungs", 3));
    assert!(!s.lines.iter().any(|l| l.name == "All chows"));
}

#[test]
fn payments_double_from_the_discarder_or_once_each_when_self_drawn() {
    assert_eq!(faan::unit(0), 1);
    assert_eq!(faan::unit(3), 8);
    assert_eq!(faan::unit(13), 1024, "capped at the limit");
    assert_eq!(faan::payments(2, Some(0), 3), [-16, 0, 16, 0]);
    assert_eq!(faan::payments(1, None, 4), [-16, 48, -16, -16]);
    for f in 0..=10 {
        assert_eq!(faan::payments(3, Some(1), f).iter().sum::<i64>(), 0);
        assert_eq!(faan::payments(0, None, f).iter().sum::<i64>(), 0);
    }
}

// ------------------------------------------------------------- claims

/// Seat 0 discards 5c. Seat 1 can chow, seat 2 can pung, seat 3 can win.
fn claim_table(min: u8) -> State {
    rigged(
        [
            "1d 2d 3d 4d 5d 6d 7d 8d 9d 1b 2b 3b 9b 5c",
            "3c 4c 1b 1b 2d 2d 7d 8d 9d E E W W",
            "5c 5c 1d 1d 2b 2b 7b 8b 9b R R N N",
            "7c 7c 7c 4b 5b 6b 7b 8b 9b 3c 4c S S",
        ],
        "9b 9b 9b 9b 1c 1c 1c 1c",
        0,
        min,
    )
}

#[test]
fn claim_window_offers_only_legal_calls() {
    let mut s = claim_table(0);
    discard(&mut s, 0, "5c");
    assert_eq!(s.step, Step::Claim);
    let w = s.window.clone().unwrap();
    assert_eq!(w.opts[0], None, "not the discarder");
    let o1 = w.opts[1].clone().unwrap();
    assert_eq!(o1.chows, ts("3c"), "3-4-5 is the only chow");
    assert!(!o1.pung && o1.win.is_none());
    let o2 = w.opts[2].clone().unwrap();
    assert!(o2.pung && !o2.kong && o2.chows.is_empty());
    let o3 = w.opts[3].clone().unwrap();
    assert!(o3.win.is_some());
    assert!(o3.chows.is_empty(), "chow only from the player on your left");
    // A call a seat may not make changes nothing.
    let before = s.seq;
    claim(&mut s, 2, "chow", Some("3c"));
    claim(&mut s, 1, "pung", None);
    assert_eq!(s.seq, before);
}

#[test]
fn mahjong_beats_pung_beats_chow() {
    let mut s = claim_table(0);
    discard(&mut s, 0, "5c");
    claim(&mut s, 1, "chow", Some("3c"));
    assert_eq!(s.step, Step::Claim, "a pung or a win may still come");
    claim(&mut s, 2, "pung", None);
    assert_eq!(s.step, Step::Claim, "a win may still come");
    claim(&mut s, 3, "win", None);
    assert_eq!(s.phase, Phase::Done);
    let r = s.result.clone().unwrap();
    assert_eq!((r.winner, r.from, r.how.as_str()), (Some(3), Some(0), "discard"));
    assert!(s.seats[0].discards.last().unwrap().taken);
}

#[test]
fn pung_beats_chow_once_the_winner_passes() {
    let mut s = claim_table(0);
    discard(&mut s, 0, "5c");
    claim(&mut s, 1, "chow", Some("3c"));
    pass(&mut s, 3);
    assert_eq!(s.step, Step::Claim);
    claim(&mut s, 2, "pung", None);
    assert_eq!((s.step, s.turn), (Step::Discard, 2));
    assert_eq!(s.seats[2].melds, vec![Meld { kind: MeldKind::Pung, tile: tile("5c"), claimed: Some(tile("5c")), from: Some(0) }]);
    assert_eq!(s.seats[2].hand.len(), 11);
    assert_eq!(s.event.as_ref().unwrap().kind, "pung");
    assert_eq!(s.drawn, None, "no draw after a pung");
}

#[test]
fn a_win_settles_at_once_and_a_pung_need_not_wait_for_a_chow() {
    let mut s = claim_table(0);
    discard(&mut s, 0, "5c");
    claim(&mut s, 3, "win", None);
    assert_eq!(s.phase, Phase::Done, "nobody can beat the only win");
    let mut s = claim_table(0);
    discard(&mut s, 0, "5c");
    pass(&mut s, 3);
    claim(&mut s, 2, "pung", None);
    assert_eq!((s.step, s.turn), (Step::Discard, 2), "the chow can't beat a pung");
}

#[test]
fn chow_goes_through_when_everyone_else_passes() {
    let mut s = claim_table(0);
    discard(&mut s, 0, "5c");
    pass(&mut s, 2);
    pass(&mut s, 3);
    claim(&mut s, 1, "chow", Some("3c"));
    assert_eq!((s.step, s.turn), (Step::Discard, 1));
    assert_eq!(s.seats[1].melds[0].kind, MeldKind::Chow);
    assert_eq!(s.seats[1].melds[0].tile, tile("3c"));
    assert_eq!(s.event.as_ref().unwrap().kind, "chow");
}

#[test]
fn all_pass_and_the_next_seat_draws() {
    let mut s = claim_table(0);
    discard(&mut s, 0, "5c");
    for seat in [1, 2, 3] {
        // A pass from another window id is ignored.
        act(&mut s, P[seat], json!({"type": "pass", "id": 99999}));
        assert_eq!(s.window.as_ref().unwrap().resp[seat], None);
        pass(&mut s, seat);
    }
    assert_eq!((s.step, s.turn), (Step::Discard, 1));
    assert_eq!(s.seats[1].hand.len(), 14);
    assert_eq!(s.drawn, Some(tile("9b")));
    assert!(!s.seats[0].discards.last().unwrap().taken);
}

#[test]
fn several_winners_the_next_in_turn_order_wins() {
    // Seats 2 and 3 both wait on 5c; seat 2 is closer to seat 0.
    let mut s = rigged(
        [
            "1d 2d 3d 4d 5d 6d 7d 8d 9d 1b 2b 3b 9b 5c",
            "1c 1b 1b 2d 2d 7d 8d 9d E E W W N",
            "1d 2d 3d 4b 5b 6b 7b 8b 9b 3c 4c R R",
            "1d 2d 3d 4b 5b 6b 7b 8b 9b 3c 4c S S",
        ],
        "9b 9b",
        0,
        0,
    );
    discard(&mut s, 0, "5c");
    claim(&mut s, 3, "win", None);
    assert_eq!(s.phase, Phase::Play, "seat 2 may still win first");
    claim(&mut s, 2, "win", None);
    assert_eq!(s.result.as_ref().unwrap().winner, Some(2));
}

#[test]
fn no_claim_when_nobody_can_use_the_discard() {
    let mut s = claim_table(0);
    discard(&mut s, 0, "9b");
    assert_eq!((s.step, s.turn), (Step::Discard, 1), "straight on to the next draw");
}

#[test]
fn the_minimum_faan_decides_whether_a_win_is_offered() {
    // Seat 3's win on 5c is worth: concealed 1, no flowers 1, nothing else.
    let mut s = claim_table(3);
    discard(&mut s, 0, "5c");
    assert_eq!(s.window.as_ref().unwrap().opts[3].as_ref().and_then(|o| o.win), None);
    let s2 = claim_table(1);
    let f = s2.score_with(3, tile("5c"), false).unwrap().faan;
    assert_eq!(f, 2);
    let mut s2 = s2;
    discard(&mut s2, 0, "5c");
    assert_eq!(s2.window.as_ref().unwrap().opts[3].as_ref().and_then(|o| o.win), Some(2));
    // A self-drawn win needs the minimum too.
    let mut s = rigged(["1d 2d 3d 4b 5b 6b 7b 8b 9b 3c 4c 5c S S", "1c", "1c", "1c"], "9b", 0, 3);
    s.seats[0].melds.clear();
    s.seats[0].flowers = ts("F2");
    s.opts.min_faan = 3;
    let f = s.score_self(0).unwrap().faan;
    assert_eq!(f, 3, "self-drawn, concealed, all chows");
    assert_eq!(s.can_self_draw(0), Some(3));
    s.seats[0].flowers.clear();
    s.seats[0].melds.push(chow("1c"));
    s.seats[0].hand = ts("1d 2d 3d 4b 5b 6b 7b 8b 9b S S");
    assert_eq!(s.score_self(0).unwrap().faan, 3, "self-drawn, no flowers, all chows");
    s.seats[0].hand = ts("1d 2d 3d 4b 5b 6b 7b 7b 7b S S");
    assert_eq!(s.score_self(0).unwrap().faan, 2);
    assert_eq!(s.can_self_draw(0), None);
    let before = s.seq;
    act(&mut s, "a", json!({"type": "mahjong"}));
    assert_eq!(s.seq, before);
}

#[test]
fn a_hand_completed_by_a_claim_is_won_as_a_claim() {
    let mut s = claim_table(0);
    discard(&mut s, 0, "5c");
    pass(&mut s, 3);
    claim(&mut s, 2, "pung", None);
    assert_eq!(s.can_self_draw(2), None);
}

// -------------------------------------------------------------- kongs

#[test]
fn concealed_kong_draws_a_replacement_from_the_back() {
    let mut s = rigged(["R R R R 1d 2d 3d 4d 5d 6d 7b 8b 9b E", "1c", "1c", "1c"], "1c 2c 3c 4c 9d", 0, 3);
    assert_eq!(s.kong_options(0), ts("R"));
    act(&mut s, "a", json!({"type": "kong", "tile": tile("R")}));
    let x = &s.seats[0];
    assert_eq!(x.melds[0].kind, MeldKind::ConcealedKong);
    assert_eq!(x.hand.len(), 11);
    assert_eq!(s.drawn, Some(tile("9d")));
    assert!(s.replacement);
    assert_eq!(s.tail, 1);
    assert_eq!(s.step, Step::Discard);
    // Everyone else sees four face-down tiles.
    let v = public(&s);
    assert_eq!(v.seats[0].melds[0].tile, None);
    assert_eq!(private(&s, "a").melds[0].tile, tile("R"));
}

#[test]
fn claimed_kong_draws_a_replacement() {
    let mut s = rigged(["1d 2d 3d 4d 5d 6d 7d 8d 9d 1b 2b 3b 9b R", "R R R 1c 2c 3c 4c 5c 6c 7c 8c 9c E", "1c", "1c"], "2b 3b 4b 9d", 0, 3);
    discard(&mut s, 0, "R");
    let o = s.window.as_ref().unwrap().opts[1].clone().unwrap();
    assert!(o.pung && o.kong);
    claim(&mut s, 1, "kong", None);
    assert_eq!(s.turn, 1);
    assert_eq!(s.seats[1].melds[0].kind, MeldKind::Kong);
    assert_eq!(s.seats[1].hand.len(), 11);
    assert_eq!(s.drawn, Some(tile("9d")));
    assert_eq!(s.event.as_ref().unwrap().kind, "kong");
}

#[test]
fn added_kong_and_robbing_it() {
    // Seat 1 has an exposed pung of 5c and draws the fourth; seat 2 waits
    // on 5c (3c 4c) and robs it.
    let mut s = rigged(
        ["1c", "5c 1d 2d 3d 4d 5d 6d 7b 8b 9b 2b", "1d 2d 3d 4b 5b 6b 7b 8b 9b 3c 4c S S", "1c"],
        "9d 9d 9d 9d",
        1,
        0,
    );
    s.seats[1].melds.push(pung("5c"));
    assert_eq!(s.kong_options(1), ts("5c"));
    act(&mut s, "b", json!({"type": "kong", "tile": tile("5c")}));
    assert_eq!(s.step, Step::Rob);
    let w = s.window.clone().unwrap();
    assert!(w.rob);
    assert!(w.opts[2].as_ref().unwrap().win.is_some());
    assert!(w.opts[3].is_none());
    claim(&mut s, 2, "win", None);
    let r = s.result.clone().unwrap();
    assert_eq!((r.winner, r.from, r.how.as_str()), (Some(2), Some(1), "robbed"));
    assert!(has(r.score.as_ref().unwrap(), "Robbing the kong", 1));
    assert_eq!(s.seats[1].melds[0].kind, MeldKind::Pung, "the pung stays a pung");
}

#[test]
fn added_kong_completes_when_nobody_robs() {
    let mut s = rigged(
        ["1c", "5c 1d 2d 3d 4d 5d 6d 7b 8b 9b 2b", "1d 2d 3d 4b 5b 6b 7b 8b 9b 3c 4c S S", "1c"],
        "9d 9d 9d 8d",
        1,
        0,
    );
    s.seats[1].melds.push(pung("5c"));
    act(&mut s, "b", json!({"type": "kong", "tile": tile("5c")}));
    pass(&mut s, 2);
    assert_eq!(s.step, Step::Discard);
    assert_eq!(s.seats[1].melds[0].kind, MeldKind::Kong);
    assert_eq!(s.drawn, Some(tile("8d")));
    assert_eq!(s.seats[1].hand.len(), 11);
    // Winning on the replacement tile scores it.
    let mut s = rigged(["1c", "5c 1d 2d 3d 4d 5d 6d 7b 8b 9b 2b", "1c", "1c"], "9d 9d 9d 2b", 1, 0);
    s.seats[1].melds.push(pung("5c"));
    act(&mut s, "b", json!({"type": "kong", "tile": tile("5c")}));
    assert_eq!(s.step, Step::Discard);
    act(&mut s, "b", json!({"type": "mahjong"}));
    let r = s.result.clone().unwrap();
    assert!(has(r.score.as_ref().unwrap(), "Replacement tile", 1));
}

#[test]
fn no_kong_without_a_tile_left_to_replace_it() {
    let s = rigged(["R R R R 1d 2d 3d 4d 5d 6d 7b 8b 9b E", "1c", "1c", "1c"], "", 0, 3);
    assert!(s.kong_options(0).is_empty());
}

// ------------------------------------------------------- hand and round

#[test]
fn a_self_drawn_win_pays_from_everyone_and_the_dealer_stays() {
    let mut s = rigged(["1d 2d 3d 4b 5b 6b 7b 8b 9b 3c 4c 5c S S", "1c", "1c", "1c"], "9b", 0, 3);
    s.dealer = 0;
    act(&mut s, "a", json!({"type": "mahjong"}));
    let r = s.result.clone().unwrap();
    assert_eq!(r.how, "self_drawn");
    let f = r.score.as_ref().unwrap().faan;
    assert_eq!(f, 4, "self-drawn, concealed, no flowers, all chows");
    assert_eq!(r.pay, [48, -16, -16, -16]);
    assert_eq!(s.seats.iter().map(|x| x.score).collect::<Vec<_>>(), vec![48, -16, -16, -16]);
    for p in P {
        act(&mut s, p, json!({"type": "next"}));
    }
    assert_eq!((s.phase, s.dealer, s.repeat, s.hand_no), (Phase::Roll, 0, 1, 2));
}

#[test]
fn a_non_dealer_win_or_a_draw_moves_the_deal_and_the_east_round_ends() {
    // North deals and the hand is drawn.
    let mut s = claim_table(0);
    s.dealer = 3;
    s.head = s.wall.len();
    discard(&mut s, 0, "5c");
    pass(&mut s, 3);
    assert_eq!(s.result.as_ref().unwrap().winner, None);
    for p in P {
        act(&mut s, p, json!({"type": "next"}));
    }
    assert_eq!(s.phase, Phase::Over, "after North deals, the East round is over");
    act(&mut s, "c", json!({"type": "rematch"}));
    assert_eq!((s.phase, s.dealer, s.prevailing, s.hand_no), (Phase::Roll, 0, 0, 1));
    assert!(s.seats.iter().all(|x| x.score == 0));

    let mut s = claim_table(0);
    s.dealer = 0;
    discard(&mut s, 0, "5c");
    claim(&mut s, 3, "win", None);
    for p in P {
        act(&mut s, p, json!({"type": "next"}));
    }
    assert_eq!((s.phase, s.dealer, s.repeat), (Phase::Roll, 1, 0));
}

#[test]
fn a_full_game_moves_the_prevailing_wind() {
    let mut s = claim_table(0);
    s.opts.full = true;
    s.dealer = 3;
    s.head = s.wall.len();
    discard(&mut s, 0, "5c");
    pass(&mut s, 3);
    for p in P {
        act(&mut s, p, json!({"type": "next"}));
    }
    assert_eq!((s.phase, s.dealer, s.prevailing), (Phase::Roll, 0, 1));
    assert_eq!(public(&s).prevailing, 1);
}

#[test]
fn an_exhausted_wall_is_a_draw() {
    let mut s = rigged(["1d 2d 3d 4d 5d 6d 7d 8d 9d 1b 2b 3b 9b N", "1c", "1c", "1c"], "", 0, 3);
    s.dealer = 0;
    discard(&mut s, 0, "N");
    assert_eq!(s.phase, Phase::Done);
    let r = s.result.clone().unwrap();
    assert_eq!((r.winner, r.how.as_str(), r.pay), (None, "draw", [0; 4]));
    assert!(r.hand.is_empty(), "nothing is revealed on a draw");
    for p in P {
        act(&mut s, p, json!({"type": "next"}));
    }
    assert_eq!(s.dealer, 1, "the deal moves on after a draw");
}

#[test]
fn the_last_discard_can_still_be_won_but_not_claimed_for_a_set() {
    let mut s = claim_table(0);
    s.head = s.wall.len();
    discard(&mut s, 0, "5c");
    let w = s.window.clone().unwrap();
    assert!(w.opts[1].is_none() && w.opts[2].is_none());
    claim(&mut s, 3, "win", None);
    assert!(has(s.result.as_ref().unwrap().score.as_ref().unwrap(), "Last tile", 1));
}

#[test]
fn out_of_turn_and_out_of_phase_actions_change_nothing() {
    let mut s = dealt(2, 3);
    let snap = serde_json::to_string(&s).unwrap();
    let t = s.seats[1].hand[0];
    act(&mut s, "b", json!({"type": "discard", "tile": t}));
    act(&mut s, "a", json!({"type": "discard", "tile": 41}));
    act(&mut s, "a", json!({"type": "pass"}));
    act(&mut s, "a", json!({"type": "next"}));
    act(&mut s, "a", json!({"type": "rematch"}));
    act(&mut s, "a", json!({"type": "roll"}));
    let t0 = s.seats[0].hand[0];
    act(&mut s, "z", json!({"type": "discard", "tile": t0}));
    assert_eq!(serde_json::to_string(&s).unwrap(), snap);
}

#[test]
fn heavenly_hand_for_the_dealer_on_the_deal() {
    let mut s = dealt(3, 3);
    s.seats[0].hand = ts("1d 2d 3d 4b 5b 6b 7b 8b 9b 3c 4c 5c S S");
    s.drawn = None;
    assert!(s.heavenly);
    assert_eq!(s.can_self_draw(0), Some(10));
    act(&mut s, "a", json!({"type": "mahjong"}));
    assert!(has(s.result.as_ref().unwrap().score.as_ref().unwrap(), "Heavenly hand", 10));
}

// ---------------------------------------------------------------- views

#[test]
fn public_view_hides_hands_wall_and_concealed_kongs() {
    let mut s = dealt(4, 3);
    // Same table, different hidden tiles: the public view can't tell.
    let mut t = s.clone();
    let mut pool: Vec<Tile> = t.seats.iter().flat_map(|x| x.hand.clone()).collect();
    pool.extend(t.wall[t.head..t.wall.len() - t.tail].iter().copied());
    t.rng.shuffle(&mut pool);
    let mut i = 0;
    for x in &mut t.seats {
        for h in x.hand.iter_mut() {
            *h = pool[i];
            i += 1;
        }
    }
    let (h, tl) = (t.head, t.tail);
    let n = t.wall.len();
    for w in t.wall[h..n - tl].iter_mut() {
        *w = pool[i];
        i += 1;
    }
    t.rng = s.rng.clone();
    assert_eq!(serde_json::to_string(&public(&s)).unwrap(), serde_json::to_string(&public(&t)).unwrap());
    let pv = serde_json::to_value(public(&s)).unwrap();
    let text = pv.to_string();
    assert!(!text.contains("\"hand\":["), "no hands in the public view");
    assert!(pv["wall"].get("tiles").is_none());
    assert_eq!(pv["seats"][0]["tiles"], 14);
    // A concealed kong shows no face.
    s.seats[1].melds.push(Meld { kind: MeldKind::ConcealedKong, tile: tile("R"), claimed: None, from: None });
    assert_eq!(public(&s).seats[1].melds[0].tile, None);
    // And a phone only sees its own hand.
    let pb = serde_json::to_value(private(&s, "b")).unwrap();
    assert_eq!(pb["hand"].as_array().unwrap().len(), s.seats[1].hand.len());
    let pa = private(&s, "a");
    assert_eq!(pa.table.seats[1].melds[0].tile, None);
    let spec = private(&s, "zz");
    assert!(spec.spectator && spec.hand.is_empty());
}

#[test]
fn phones_get_their_options_and_ready_hints() {
    let mut s = claim_table(0);
    let p = private(&s, "a");
    assert!(p.my_turn && p.can_discard);
    assert!(p.ready_after.iter().any(|r| r.discard == tile("5c") || r.discard == tile("9b")));
    discard(&mut s, 0, "5c");
    let p3 = private(&s, "d");
    let c = p3.claim.unwrap();
    assert!(c.opts.win.is_some());
    assert_eq!(c.answered, None);
    let p1 = private(&s, "b");
    assert_eq!(p1.claim.unwrap().opts.chows, ts("3c"));
    // Seat 3 waits on 2c and 5c.
    let w: Vec<Tile> = p3.waits.iter().map(|w| w.tile).collect();
    assert_eq!(w, ts("2c 5c"));
    assert!(p3.waits.iter().all(|w| w.self_drawn > w.discard));
}

// ----------------------------------------------------------------- bots

fn pids() -> Vec<String> {
    P.iter().map(|p| p.to_string()).collect()
}

#[test]
fn bots_play_whole_games() {
    for seed in 0..12u64 {
        for min in [0u8, 1, 3] {
            let mut s = Mahjong::setup(&players(4), seed * 7 + min as u64);
            s.opts.min_faan = min;
            bot_playout::<Mahjong>(&mut s, &pids(), 200_000);
            assert_eq!(s.phase, Phase::Over, "seed {seed} min {min}");
            assert_eq!(s.seats.iter().map(|x| x.score).sum::<i64>(), 0);
            assert!(s.history.len() >= 4);
            for r in &s.history {
                if let Some(sc) = &r.score {
                    assert!(sc.faan >= min);
                }
            }
        }
    }
}

#[test]
fn bots_win_hands_at_three_faan() {
    let mut wins = 0;
    let mut hands = 0;
    for seed in 100..120u64 {
        let mut s = Mahjong::setup(&players(4), seed);
        bot_playout::<Mahjong>(&mut s, &pids(), 200_000);
        assert_eq!(s.phase, Phase::Over);
        hands += s.history.len();
        wins += s.history.iter().filter(|r| r.winner.is_some()).count();
    }
    eprintln!("bots won {wins} of {hands} hands");
    assert!(wins * 2 > hands, "bots win most hands: {wins} of {hands}");
}

#[test]
fn bots_play_all_four_winds() {
    let mut s = Mahjong::setup(&players(4), 77);
    s.opts.full = true;
    bot_playout::<Mahjong>(&mut s, &pids(), 400_000);
    assert_eq!(s.phase, Phase::Over);
    assert!(s.history.len() >= 16);
}

#[test]
fn a_bot_never_returns_an_action_that_changes_nothing() {
    for seed in 0..6u64 {
        let mut s = Mahjong::setup(&players(4), seed);
        for _ in 0..5000 {
            let mut acted = false;
            for p in P {
                let mut probe = s.clone();
                if let Some(a) = Mahjong::bot(&mut probe, p) {
                    let before = serde_json::to_string(&probe).unwrap();
                    Mahjong::action(&mut probe, p, a.clone());
                    assert_ne!(serde_json::to_string(&probe).unwrap(), before, "seed {seed}: {a:?} by {p} is a no-op");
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
fn a_seat_can_turn_into_a_bot_mid_hand() {
    let mut s = dealt(9, 3);
    // Human seats a and b play a few turns by hand, then everyone is a bot.
    for _ in 0..3 {
        let seat = s.turn;
        if s.step == Step::Discard {
            let t = s.seats[seat].hand[0];
            act(&mut s, P[seat], json!({"type": "discard", "tile": t}));
        }
        while s.step != Step::Discard && s.phase == Phase::Play {
            for p in P {
                act(&mut s, p, json!({"type": "pass"}));
            }
        }
    }
    bot_playout::<Mahjong>(&mut s, &pids(), 200_000);
    assert_eq!(s.phase, Phase::Over);
}

#[test]
fn bots_claim_valuable_pungs_and_take_wins() {
    // Seat 1 holds a pair of red dragons: it pungs a discarded red.
    let mut s = rigged(["1d 2d 3d 4d 5d 6d 7d 8d 9d 1b 2b 3b 9b R", "R R 1c 2c 3c 5c 6c 7c 2d 4d 7b 8b N", "1c", "1c"], "2b 3b 4b 9d", 0, 3);
    discard(&mut s, 0, "R");
    let a = Mahjong::bot(&mut s, "b").unwrap();
    assert!(matches!(a, Action::Claim { call: Call::Pung, .. }), "{a:?}");
    let mut s = claim_table(0);
    discard(&mut s, 0, "5c");
    let a = Mahjong::bot(&mut s, "d").unwrap();
    assert!(matches!(a, Action::Claim { call: Call::Win, .. }));
    let mut s = rigged(["1d 2d 3d 4b 5b 6b 7b 8b 9b 3c 4c 5c S S", "1c", "1c", "1c"], "9b", 0, 0);
    assert!(matches!(Mahjong::bot(&mut s, "a"), Some(Action::Mahjong)));
}

#[test]
fn bots_discard_the_loose_tile() {
    let mut s = rigged(["1d 2d 3d 4d 5d 6d 7b 8b 9b R R R 5c N", "1c", "1c", "1c"], "9b", 0, 3);
    let a = Mahjong::bot(&mut s, "a").unwrap();
    // N and 5c are both loose; N is worth nothing to South-less seat East… both
    // keep the hand ready; the bot keeps one and discards the other.
    match a {
        Action::Discard { tile: t } => assert!(t == tile("N") || t == tile("5c"), "{t}"),
        _ => panic!("{a:?}"),
    }
}

#[test]
fn bots_are_fast() {
    let mut worst = std::time::Duration::ZERO;
    for seed in 0..3u64 {
        let mut s = Mahjong::setup(&players(4), seed);
        for _ in 0..3000 {
            let mut acted = false;
            for p in P {
                let t0 = std::time::Instant::now();
                let a = Mahjong::bot(&mut s, p);
                worst = worst.max(t0.elapsed());
                if let Some(a) = a {
                    Mahjong::action(&mut s, p, a);
                    acted = true;
                }
            }
            if !acted {
                break;
            }
        }
    }
    eprintln!("slowest bot call {worst:?}");
    // Debug builds are slow; wasm release is many times faster than this.
    assert!(worst.as_millis() < 150, "slowest bot call {worst:?}");
}

// ----------------------------------------------------------------- json

#[test]
fn json_round_trip() {
    let st = json_setup::<Mahjong>(r#"[{"pid":"a","name":"A","color":"blue"},{"pid":"b"},{"pid":"c","bot":true},{"pid":"d","bot":true}]"#, 9).unwrap();
    let st = json_action::<Mahjong>(&st, "a", r#"{"type":"settings","min_faan":1,"full":true}"#).unwrap();
    let st = json_action::<Mahjong>(&st, "a", r#"{"type":"start"}"#).unwrap();
    let st = json_action::<Mahjong>(&st, "a", r#"{"type":"roll"}"#).unwrap();
    assert!(json_action::<Mahjong>(&st, "a", r#"{"type":"nonsense"}"#).is_err());
    let s: State = serde_json::from_str(&st).unwrap();
    assert_eq!(serde_json::to_string(&s).unwrap(), st);
    assert_eq!(s.opts.min_faan, 1);
    let pv: Value = serde_json::from_str(&json_public_view::<Mahjong>(&st).unwrap()).unwrap();
    assert_eq!(pv["phase"], "play");
    assert_eq!(pv["seats"].as_array().unwrap().len(), 4);
    let me: Value = serde_json::from_str(&json_private_view::<Mahjong>(&st, "a").unwrap()).unwrap();
    assert_eq!(me["hand"].as_array().unwrap().len(), 14);
    assert_eq!(me["my_turn"], true);
    let t = me["hand"][0].as_u64().unwrap();
    let st2 = json_action::<Mahjong>(&st, "a", &format!(r#"{{"type":"discard","tile":{t}}}"#)).unwrap();
    assert_ne!(st2, st);
    let st3 = json_action::<Mahjong>(&st2, "a", r#"{"type":"faces","easy":false}"#).unwrap();
    let pv: Value = serde_json::from_str(&json_public_view::<Mahjong>(&st3).unwrap()).unwrap();
    assert_eq!(pv["opts"]["easy"], false);
    // A bot step from JSON moves a bot seat along eventually.
    let mut j = st3;
    for _ in 0..50 {
        for p in ["c", "d", "a", "b"] {
            if let Some(n) = json_bot_step::<Mahjong>(&j, p).unwrap() {
                j = n;
            }
        }
    }
    let s: State = serde_json::from_str(&j).unwrap();
    assert!(s.seq > 4);
}
