use super::*;
use couchlink_core::{bot_playout, json_action, json_bot_step, json_private_view, json_public_view, json_setup, players};
use klondike::*;
use serde_json::{json, Value};
use std::collections::BTreeSet;

const T: u64 = 1_700_000_000_000;

fn act(s: &mut State, pid: &str, a: Value) {
    Solitaire::action(s, pid, serde_json::from_value(a).unwrap());
}

fn snap(s: &State) -> String {
    serde_json::to_string(s).unwrap()
}

fn fresh(n: usize) -> State {
    Solitaire::setup(&players(n), 11)
}

fn started(n: usize) -> State {
    let mut s = fresh(n);
    act(&mut s, "a", json!({"type": "start", "t": T}));
    assert_eq!(s.phase, Phase::Play);
    s
}

fn c(code: &str) -> u8 {
    parse_code(code).unwrap_or_else(|| panic!("bad card {code}"))
}

fn cards(s: &str) -> Vec<u8> {
    s.split_whitespace().map(c).collect()
}

/// A position from (face-down, face-up) column strings, stock (bottom
/// first), waste (bottom first) and foundation counts.
fn pos(cols: &[(&str, &str)], stock: &str, waste: &str, found: [u8; 4]) -> Pos {
    let mut p = Pos::empty();
    for (i, (d, u)) in cols.iter().enumerate() {
        let d = cards(d);
        let u = cards(u);
        p.down[i] = d.len() as u8;
        for (k, &x) in d.iter().chain(&u).enumerate() {
            p.col[i][k] = x;
        }
        p.len[i] = (d.len() + u.len()) as u8;
    }
    for (k, x) in cards(stock).into_iter().enumerate() {
        p.stock[k] = x;
        p.slen += 1;
    }
    for (k, x) in cards(waste).into_iter().enumerate() {
        p.waste[k] = x;
        p.wlen += 1;
    }
    p.found = found;
    p
}

fn set(s: &mut State, pid: &str, p: &Pos) {
    let b = s.boards.get_mut(pid).unwrap();
    b.store(p);
    b.undo.clear();
    b.moves = 0;
}

fn mv(s: &mut State, pid: &str, from: u8, n: u8, to: u8, t: u64) {
    let deal = s.deal;
    act(s, pid, json!({"type": "move", "from": from, "n": n, "to": to, "deal": deal, "t": t}));
}

const D1: Rules = Rules { draw: 1, redeals: -1 };

// ------------------------------------------------------------------ deal

#[test]
fn deal_layout_is_standard_and_shared() {
    let s = started(3);
    let a = &s.boards["a"];
    for c in 0..7 {
        assert_eq!(a.tab[c].len(), c + 1);
        assert_eq!(a.down[c] as usize, c);
    }
    let mut all: Vec<u8> = a.tab.iter().flatten().copied().chain(a.stock.iter().copied()).chain(a.waste.iter().copied()).collect();
    let home = a.found_total() as usize;
    assert_eq!(all.len() + home, 52);
    all.sort();
    all.dedup();
    assert_eq!(all.len() + home, 52, "52 different cards");
    assert_eq!(s.boards["a"], s.boards["b"]);
    assert_eq!(s.boards["b"], s.boards["c"]);
    assert_eq!(s.deal, 1);
    assert_eq!(s.t0, T);
    let p = Pos::deal(5);
    assert_eq!(p.slen, 24);
    assert_eq!(p.wlen, 0);
}

#[test]
fn only_the_host_configures_and_starts() {
    let mut s = fresh(2);
    act(&mut s, "b", json!({"type": "config", "draw": 3}));
    assert_eq!(s.settings.draw, 1);
    act(&mut s, "a", json!({"type": "config", "draw": 3, "redeals": 3, "limit": 10, "winnable": false, "auto": false}));
    assert_eq!(s.settings, Settings { draw: 3, redeals: 3, winnable: false, limit: 10, auto: false });
    act(&mut s, "a", json!({"type": "config", "draw": 2, "redeals": 7, "limit": 4}));
    assert_eq!(s.settings.draw, 3, "bad values ignored");
    assert_eq!(s.settings.redeals, 3);
    assert_eq!(s.settings.limit, 10);
    let before = snap(&s);
    act(&mut s, "b", json!({"type": "start", "t": T}));
    act(&mut s, "z", json!({"type": "start", "t": T}));
    act(&mut s, "a", json!({"type": "draw", "deal": 0, "t": T}));
    assert_eq!(snap(&s), before);
    act(&mut s, "a", json!({"type": "start", "t": T}));
    assert_eq!(s.phase, Phase::Play);
    assert!(!s.verified && !s.fallback, "random deal when winnable is off");
}

// ----------------------------------------------------------------- moves

#[test]
fn tableau_moves_follow_the_rules() {
    let p = pos(
        &[("", "8S"), ("", "7H"), ("", "7C"), ("", ""), ("4D", "QH JS TD"), ("", "KC"), ("", "9D")],
        "",
        "",
        [0; 4],
    );
    assert!(p.legal(D1, Mv::new(1, 1, 0)), "red 7 on black 8");
    assert!(!p.legal(D1, Mv::new(2, 1, 0)), "black 7 on black 8");
    assert!(!p.legal(D1, Mv::new(6, 1, 0)), "9 on 8");
    assert!(p.legal(D1, Mv::new(0, 1, 6)), "black 8 on red 9");
    assert!(!p.legal(D1, Mv::new(1, 1, 3)), "only kings to an empty column");
    assert!(p.legal(D1, Mv::new(5, 1, 3)), "king to an empty column");
    assert!(p.legal(D1, Mv::new(4, 3, 5)), "a run Q-J-10 onto the black king");
    assert!(!p.legal(D1, Mv::new(4, 4, 5)), "no face-down cards in a run");
    assert!(!p.legal(D1, Mv::new(4, 2, 5)), "J-10 does not go on a king");
    assert!(!p.legal(D1, Mv::new(0, 1, 0)), "not onto itself");
    assert!(!p.legal(D1, Mv::new(0, 1, WASTE)), "nothing onto the waste");
    assert!(!p.legal(D1, Mv::new(0, 0, 6)), "zero cards");
    // Moving the run turns the 4 of diamonds up; undo turns it back.
    let mut q = p;
    let rec = q.apply(D1, Mv::new(4, 3, 5)).unwrap();
    assert!(rec.flipped());
    assert_eq!(q.down[4], 0);
    assert_eq!(q.face_up(4), &[c("4D")]);
    assert_eq!(q.face_up(5), &cards("KC QH JS TD")[..]);
    q.undo(rec);
    assert_eq!(q, p);
}

#[test]
fn foundation_moves_both_ways() {
    let p = pos(&[("", "AH"), ("", "2H"), ("", "2C"), ("", "4S"), ("", ""), ("", ""), ("", "")], "", "3D", [0, 2, 0, 0]);
    assert!(p.legal(D1, Mv::new(0, 1, FOUND + 2)), "ace home");
    assert!(!p.legal(D1, Mv::new(1, 1, FOUND + 2)), "two before the ace");
    assert!(!p.legal(D1, Mv::new(0, 1, FOUND)), "wrong suit");
    assert!(p.legal(D1, Mv::new(WASTE, 1, FOUND + 1)), "3D from the waste onto 2D");
    assert!(!p.legal(D1, Mv::new(WASTE, 2, FOUND + 1)), "one card at a time");
    assert!(!p.legal(D1, Mv::new(2, 1, FOUND)), "2C needs the club ace");
    assert!(p.legal(D1, Mv::new(WASTE, 1, 3)), "3D from the waste onto 4S");
    // Back down from a foundation: the 2D onto nothing black 3 here, so no.
    assert!(!p.legal(D1, Mv::new(FOUND + 1, 1, 3)));
    let q = pos(&[("", "3S"), ("", ""), ("", ""), ("", ""), ("", ""), ("", ""), ("", "")], "", "", [0, 2, 0, 0]);
    assert!(q.legal(D1, Mv::new(FOUND + 1, 1, 0)), "2D back onto 3S");
    assert!(!q.legal(D1, Mv::new(FOUND + 1, 1, FOUND + 1)));
    assert!(!q.legal(D1, Mv::new(FOUND, 1, 0)), "empty foundation");

    // Through the game: foundation to tableau counts as a move (and the
    // card does not go straight back up automatically).
    let mut s = started(1);
    let mut q2 = q;
    q2.stock[0] = c("KD");
    q2.slen = 1;
    set(&mut s, "a", &q2);
    mv(&mut s, "a", FOUND + 1, 1, 0, T + 1000);
    let b = &s.boards["a"];
    assert_eq!(b.found, [0, 1, 0, 0]);
    assert_eq!(b.tab[0], cards("3S 2D"));
    assert_eq!(b.moves, 1);
    assert_eq!(b.last, "down");
}

#[test]
fn illegal_moves_change_nothing() {
    let mut s = started(2);
    let p = pos(&[("", "8S"), ("", "8C"), ("", ""), ("", ""), ("", ""), ("", ""), ("", "")], "5H", "", [0; 4]);
    set(&mut s, "a", &p);
    let before = snap(&s);
    mv(&mut s, "a", 0, 1, 1, T + 10);
    mv(&mut s, "a", 0, 1, 2, T + 10);
    mv(&mut s, "a", 9, 1, 0, T + 10);
    mv(&mut s, "a", 0, 5, 3, T + 10);
    act(&mut s, "a", json!({"type": "move", "from": 0, "n": 1, "to": 1, "deal": 99, "t": T}));
    act(&mut s, "a", json!({"type": "undo", "deal": 1, "t": T + 10}));
    act(&mut s, "b", json!({"type": "end", "deal": 1, "t": T + 10}));
    act(&mut s, "a", json!({"type": "next", "deal": 1, "t": T + 10}));
    act(&mut s, "a", json!({"type": "settings"}));
    assert_eq!(snap(&s), before, "non-host end, wrong phase and illegal moves are ignored");
}

#[test]
fn draw_one_and_three_with_redeal_limits() {
    let p = pos(&[("", ""); 7], "AC 2C 3C 4C 5C", "", [0; 4]);
    // Draw 1: top of the stock (5C) first.
    let mut q = p;
    q.apply(D1, DRAW).unwrap();
    assert_eq!(q.waste_cards(), &[c("5C")]);
    // Draw 3: three at once, the third on top; then the last two.
    let r3 = Rules { draw: 3, redeals: 1 };
    let mut q = p;
    let rec = q.apply(r3, DRAW).unwrap();
    assert_eq!(rec.drew(), 3);
    assert_eq!(q.waste_cards(), &cards("5C 4C 3C")[..]);
    q.apply(r3, DRAW).unwrap();
    assert_eq!(q.waste_cards(), &cards("5C 4C 3C 2C AC")[..]);
    assert_eq!(q.slen, 0);
    // Turn the waste over (one redeal allowed): the same order again.
    let rec = q.apply(r3, DRAW).unwrap();
    assert_eq!(rec.drew(), 0);
    assert_eq!(q.passes, 1);
    assert_eq!(q.stock_cards(), &cards("AC 2C 3C 4C 5C")[..]);
    q.apply(r3, DRAW).unwrap();
    q.apply(r3, DRAW).unwrap();
    assert!(!q.can_draw(r3), "no redeals left");
    assert!(q.apply(r3, DRAW).is_none());
    assert!(q.can_draw(Rules { draw: 3, redeals: -1 }), "unlimited redeals");
    // Undo of the turn-over puts the waste back.
    let mut u = p;
    for _ in 0..5 {
        u.apply(D1, DRAW).unwrap();
    }
    let before = u;
    let rec = u.apply(D1, DRAW).unwrap();
    u.undo(rec);
    assert_eq!(u, before);
    // Nothing to draw at all.
    assert!(!pos(&[("", ""); 7], "", "", [0; 4]).can_draw(D1));

    // Through the game, with Draw 3 and one redeal.
    let mut s = fresh(1);
    act(&mut s, "a", json!({"type": "config", "draw": 3, "redeals": 1, "winnable": false}));
    act(&mut s, "a", json!({"type": "start", "t": T}));
    let deal = s.deal;
    for _ in 0..8 {
        act(&mut s, "a", json!({"type": "draw", "deal": deal, "t": T + 5}));
    }
    let b = &s.boards["a"];
    assert_eq!(b.passes, 0);
    assert_eq!(b.stock.len(), 0);
    act(&mut s, "a", json!({"type": "draw", "deal": deal, "t": T + 5}));
    assert_eq!(s.boards["a"].passes, 1);
    let v = Solitaire::public_view(&s);
    assert_eq!(v.boards["a"].redeals_left, 0);
    for _ in 0..8 {
        act(&mut s, "a", json!({"type": "draw", "deal": deal, "t": T + 5}));
    }
    let before = snap(&s);
    act(&mut s, "a", json!({"type": "draw", "deal": deal, "t": T + 5}));
    assert_eq!(snap(&s), before, "no second redeal");
}

#[test]
fn undo_is_unlimited_and_counts_as_a_move() {
    let mut s = started(1);
    s.settings.auto = false;
    let start = s.boards["a"].clone();
    let deal = s.deal;
    for _ in 0..30 {
        act(&mut s, "a", json!({"type": "draw", "deal": deal, "t": T + 5}));
    }
    assert_eq!(s.boards["a"].moves, 30);
    for _ in 0..30 {
        act(&mut s, "a", json!({"type": "undo", "deal": deal, "t": T + 5}));
    }
    let b = &s.boards["a"];
    assert_eq!(b.moves, 60, "each undo counts");
    assert_eq!((&b.tab, &b.down, &b.stock, &b.waste, b.found, b.passes), (&start.tab, &start.down, &start.stock, &start.waste, start.found, start.passes));
    let before = snap(&s);
    act(&mut s, "a", json!({"type": "undo", "deal": deal, "t": T + 5}));
    assert_eq!(snap(&s), before, "nothing left to undo");
}

#[test]
fn automatic_moves_go_home_and_undo_together() {
    let mut s = started(1);
    // Moving the 5S off reveals... nothing; the AH and 2H waiting are played home.
    let p = pos(&[("", "6D 5S"), ("", "AH"), ("2H", "6H"), ("", ""), ("", ""), ("", ""), ("", "")], "KD", "", [0; 4]);
    set(&mut s, "a", &p);
    mv(&mut s, "a", 0, 1, 2, T + 100);
    let b = &s.boards["a"];
    assert_eq!(b.tab[2], cards("2H 6H 5S"));
    // The ace went home automatically after the move.
    assert_eq!(b.found, [0, 0, 1, 0]);
    let n = b.undo.len();
    assert!(b.undo[n - 1].auto() && !b.undo[n - 2].auto());
    act(&mut s, "a", json!({"type": "undo", "deal": 1, "t": T + 200}));
    let b = s.boards["a"].pos();
    assert_eq!(b, p, "undo takes back the move and its automatic moves");

    // With automatic moves off, nothing goes home by itself.
    let mut s = fresh(1);
    act(&mut s, "a", json!({"type": "config", "auto": false}));
    act(&mut s, "a", json!({"type": "start", "t": T}));
    set(&mut s, "a", &p);
    mv(&mut s, "a", 0, 1, 2, T + 100);
    assert_eq!(s.boards["a"].found, [0; 4]);
}

// ------------------------------------------------------------ the finish

fn nearly_done() -> Pos {
    // Everything home except the hearts from 10 up and the black kings;
    // the 10 of hearts waits in the waste, the rest sits face up.
    let mut p = pos(&[("", "KS QH"), ("", "KC"), ("", "KH JH"), ("", ""), ("", ""), ("", ""), ("", "")], "", "TH", [12, 13, 9, 12]);
    p.passes = 0;
    p
}

#[test]
fn win_detection_and_auto_finish() {
    let mut s = started(2);
    set(&mut s, "a", &nearly_done());
    set(&mut s, "b", &nearly_done());
    // Ben gets there first: he takes 40 s.
    mv(&mut s, "b", WASTE, 1, FOUND + 2, T + 40_000);
    let b = &s.boards["b"];
    assert_eq!(b.status, Status::Won, "the rest went home by itself");
    assert_eq!(b.found_total(), 52);
    assert_eq!(b.end_ms, Some(40_000));
    assert_eq!(b.last, "won");
    assert_eq!(s.phase, Phase::Play, "Ann still plays");
    // A won game takes no more moves or undos.
    let before = snap(&s);
    act(&mut s, "b", json!({"type": "undo", "deal": 1, "t": T + 41_000}));
    assert_eq!(snap(&s), before);
    mv(&mut s, "a", WASTE, 1, FOUND + 2, T + 65_000);
    assert_eq!(s.phase, Phase::Over);
    assert_eq!(s.finishers, vec!["b".to_string(), "a".to_string()]);
    assert_eq!(s.rank("b"), 1);
    assert_eq!(s.rank("a"), 2);
    assert_eq!(s.tally["b"].firsts, 1);
    assert_eq!(s.tally["a"].solved, 1);
    assert_eq!(s.tally["a"].best_ms, Some(65_000));
    // Next deal, any player.
    act(&mut s, "b", json!({"type": "next", "deal": 1, "t": T + 90_000}));
    assert_eq!(s.phase, Phase::Play);
    assert_eq!(s.deal, 2);
    assert_eq!(s.t0, T + 90_000);
    assert!(s.boards.values().all(|b| b.playing() && b.moves == 0));
    assert_eq!(s.tally["a"].played, 1);
}

#[test]
fn finishable_needs_everything_face_up() {
    assert!(!nearly_done().finishable(), "a card in the waste");
    let mut p = nearly_done();
    p.apply(D1, Mv::new(WASTE, 1, FOUND + 2)).unwrap();
    assert!(p.finishable());
    let q = pos(&[("KS", "QH"), ("", ""), ("", ""), ("", ""), ("", ""), ("", ""), ("", "")], "", "", [0; 4]);
    assert!(!q.finishable(), "a face-down card");
}

// ---------------------------------------------------------------- ranking

#[test]
fn ranking_by_time_then_cards_home_then_moves() {
    let mut s = started(5);
    for p in ["a", "b", "c", "d", "e"] {
        set(&mut s, p, &nearly_done());
    }
    // b wins in 90 s, a in 120 s.
    mv(&mut s, "b", WASTE, 1, FOUND + 2, T + 90_000);
    mv(&mut s, "a", WASTE, 1, FOUND + 2, T + 120_000);
    assert_eq!(s.boards["b"].end_ms, Some(90_000));
    assert_eq!(s.boards["a"].end_ms, Some(120_000));
    // c and d give up with the same cards home; d used fewer moves; e has
    // fewer cards home.
    s.settings.auto = false;
    let mut cd = Pos::deal(3);
    cd.found = [1, 0, 0, 0];
    set(&mut s, "c", &cd);
    set(&mut s, "d", &cd);
    set(&mut s, "e", &Pos::deal(3));
    let deal = s.deal;
    act(&mut s, "c", json!({"type": "draw", "deal": deal, "t": T + 130_000}));
    act(&mut s, "c", json!({"type": "draw", "deal": deal, "t": T + 130_000}));
    act(&mut s, "c", json!({"type": "giveup", "deal": deal, "t": T + 131_000}));
    act(&mut s, "d", json!({"type": "giveup", "deal": deal, "t": T + 132_000}));
    act(&mut s, "e", json!({"type": "giveup", "deal": deal, "t": T + 133_000}));
    assert_eq!(s.phase, Phase::Over);
    let ranks: Vec<u32> = ["a", "b", "c", "d", "e"].iter().map(|p| s.rank(p)).collect();
    assert_eq!(ranks, vec![2, 1, 4, 3, 5]);
    assert_eq!(s.boards["c"].status, Status::Out);
    let v = Solitaire::public_view(&s);
    assert_eq!(v.boards["b"].rank, 1);
}

#[test]
fn time_limit_ends_the_deal() {
    let mut s = fresh(2);
    act(&mut s, "a", json!({"type": "config", "limit": 5}));
    act(&mut s, "a", json!({"type": "start", "t": T}));
    set(&mut s, "a", &nearly_done());
    mv(&mut s, "a", WASTE, 1, FOUND + 2, T + 299_000);
    assert_eq!(s.boards["a"].status, Status::Won);
    // Ben's phone notices the time is up.
    act(&mut s, "b", json!({"type": "tick", "t": T + 300_500}));
    assert_eq!(s.phase, Phase::Over);
    assert_eq!(s.boards["b"].status, Status::Time);
    assert_eq!(s.boards["b"].end_ms, Some(300_000));
    assert_eq!(s.rank("a"), 1);
    // A tick before the limit only moves the clock.
    let mut s = fresh(1);
    act(&mut s, "a", json!({"type": "config", "limit": 5}));
    act(&mut s, "a", json!({"type": "start", "t": T}));
    act(&mut s, "a", json!({"type": "tick", "t": T + 1000}));
    assert_eq!(s.phase, Phase::Play);
    assert_eq!(s.elapsed(), 1000);
    let before = snap(&s);
    act(&mut s, "a", json!({"type": "tick", "t": T + 500}));
    assert_eq!(snap(&s), before, "an older tick changes nothing");
}

#[test]
fn host_can_end_and_go_back_to_settings() {
    let mut s = started(2);
    act(&mut s, "a", json!({"type": "end", "deal": 1, "t": T + 5000}));
    assert_eq!(s.phase, Phase::Over);
    assert!(s.boards.values().all(|b| b.status == Status::Out));
    act(&mut s, "b", json!({"type": "settings"}));
    assert_eq!(s.phase, Phase::Over);
    act(&mut s, "a", json!({"type": "settings"}));
    assert_eq!(s.phase, Phase::Setup);
}

// ------------------------------------------------------------------ stuck

#[test]
fn stuck_detection() {
    // No moves at all: two black kings on face-down cards, nothing to draw.
    let dead = pos(&[("2C", "KS"), ("2S", "KC"), ("", ""), ("", ""), ("", ""), ("", ""), ("", "")], "", "", [0; 4]);
    // (the empty columns take a king, but that does not turn anything up…
    // actually it does: KS off 2C turns 2C up.) So build a real dead end:
    assert_eq!(can_progress(&dead, D1, 1000), Some(true));
    let dead = pos(&[("2C", "5S"), ("2S", "5C"), ("3H", "9H"), ("3D", "9D"), ("4H", "JD"), ("4D", "JH"), ("AH", "QD")], "", "", [0; 4]);
    assert_eq!(can_progress(&dead, D1, 1000), Some(false));
    // A stock card that fits is progress only if it leads somewhere: the
    // 4H from the stock can go on 5S, and then nothing turns up… still stuck.
    let p = pos(&[("2C", "5S"), ("2S", "5C"), ("3H", "9H"), ("3D", "9D"), ("4H", "JD"), ("4D", "JH"), ("AH", "QD")], "AS", "", [0; 4]);
    assert_eq!(can_progress(&p, D1, 1000), Some(true), "the ace in the stock can go home");

    let mut s = started(1);
    set(&mut s, "a", &dead);
    // Re-evaluate via an undo-able action: a draw is impossible, so give the
    // board a stock card that does nothing and draw it.
    let mut p2 = dead;
    p2.stock[0] = c("8C");
    p2.slen = 1;
    set(&mut s, "a", &p2);
    act(&mut s, "a", json!({"type": "draw", "deal": 1, "t": T + 10}));
    assert!(s.boards["a"].stuck);
    let v = Solitaire::public_view(&s);
    assert!(v.boards["a"].stuck);
    act(&mut s, "a", json!({"type": "giveup", "deal": 1, "t": T + 20}));
    assert_eq!(s.phase, Phase::Over);
}

// ----------------------------------------------------------------- solver

/// Replays a deal's proof through the game's actions (automatic moves on,
/// so the steps the game makes by itself are skipped) and checks the win.
fn replay_proof(s: &mut State, pid: &str) {
    let deal = s.deal;
    let proof = s.proof.clone();
    assert!(!proof.is_empty());
    for (i, st) in proof.iter().enumerate() {
        if st[3] == 1 {
            continue;
        }
        let before = s.boards[pid].seq;
        if st[0] == STOCK {
            act(s, pid, json!({"type": "draw", "deal": deal, "t": T + 1000 + i as u64}));
        } else {
            mv(s, pid, st[0], st[1], st[2], T + 1000 + i as u64);
        }
        assert_ne!(s.boards[pid].seq, before, "step {i} {st:?} was legal");
    }
    assert_eq!(s.boards[pid].status, Status::Won);
}

#[test]
fn winnable_deals_replay_to_a_win() {
    for (draw, redeals) in [(1, -1), (3, -1), (3, 3), (1, 1)] {
        for seed in 0..4u64 {
            let mut s = Solitaire::setup(&players(1), seed);
            act(&mut s, "a", json!({"type": "config", "draw": draw, "redeals": redeals}));
            act(&mut s, "a", json!({"type": "start", "t": T}));
            if !s.verified {
                assert!(s.fallback);
                continue;
            }
            replay_proof(&mut s, "a");
            assert_eq!(s.phase, Phase::Over);
        }
    }
}

#[test]
fn solver_solves_known_deals() {
    // Seeds the solver proves quickly (found once, kept as a regression set).
    let mut solved = 0;
    for seed in 0..40u64 {
        let p = Pos::deal(seed);
        if let (Some(line), _) = solve(&p, D1, 20_000) {
            solved += 1;
            // The line really wins on the plain position.
            let mut q = p;
            for (m, _) in &line {
                assert!(q.apply(D1, *m).is_some(), "seed {seed}: {m:?}");
            }
            assert!(q.won() || q.finishable());
        }
    }
    assert!(solved >= 24, "only {solved}/40 deals solved");
    // A trivially won position is solved at once.
    let mut p = nearly_done();
    p.apply(D1, Mv::new(WASTE, 1, FOUND + 2)).unwrap();
    let line = solve(&p, D1, 10).0.expect("solved");
    assert!(line.iter().all(|(_, auto)| *auto), "only safe cards going home");
}

#[test]
fn winnable_seed_search_stays_fast() {
    let t = std::time::Instant::now();
    let mut verified = 0;
    let n = 12;
    for seed in 0..n {
        let mut rng = Rng::new(seed);
        let s = Settings { draw: if seed % 2 == 0 { 1 } else { 3 }, ..Settings::default() };
        if pick_deal(&mut rng, &s).1 {
            verified += 1;
        }
    }
    let ms = t.elapsed().as_millis();
    eprintln!("{verified}/{n} verified in {ms} ms");
    assert!(verified >= n - 1, "{verified}/{n} verified");
    // Debug build; the wasm release build is many times faster.
    assert!(ms < 30_000, "seed search took {ms} ms");
}

// ------------------------------------------------------------ hidden info

/// Every card code ("QH", "TD"…) in a JSON string.
fn codes_in(json: &str) -> BTreeSet<String> {
    let b = json.as_bytes();
    let mut out = BTreeSet::new();
    for i in 0..b.len().saturating_sub(3) {
        if b[i] == b'"' && b[i + 3] == b'"' && b"A23456789TJQK".contains(&b[i + 1]) && b"CDHS".contains(&b[i + 2]) {
            out.insert(String::from_utf8_lossy(&b[i + 1..i + 3]).to_string());
        }
    }
    out
}

fn visible(s: &State) -> BTreeSet<String> {
    let show = if s.settings.draw == 3 { 3 } else { 1 };
    let mut out = BTreeSet::new();
    for b in s.boards.values() {
        for (c, col) in b.tab.iter().enumerate() {
            for &x in &col[b.down[c] as usize..] {
                out.insert(code(x));
            }
        }
        for &x in &b.waste[b.waste.len().saturating_sub(show)..] {
            out.insert(code(x));
        }
    }
    out
}

#[test]
fn views_hold_no_face_down_cards_or_stock_order() {
    for draw in [1, 3] {
        let mut s = fresh(2);
        act(&mut s, "a", json!({"type": "config", "draw": draw}));
        act(&mut s, "a", json!({"type": "start", "t": T}));
        for step in 0..60 {
            let ok = visible(&s);
            let views = [
                serde_json::to_string(&Solitaire::public_view(&s)).unwrap(),
                serde_json::to_string(&Solitaire::private_view(&s, "a")).unwrap(),
                serde_json::to_string(&Solitaire::private_view(&s, "b")).unwrap(),
                serde_json::to_string(&Solitaire::private_view(&s, "zz")).unwrap(),
            ];
            for v in &views {
                let shown = codes_in(v);
                assert!(shown.is_subset(&ok), "step {step}: hidden cards shown: {:?}", shown.difference(&ok).collect::<Vec<_>>());
                assert!(!v.contains("\"proof\"") && !v.contains("\"seed\"") && !v.contains("\"stock\":["));
            }
            // Face-down and stock cards exist and are not in the view.
            let hidden: Vec<String> = s.boards["a"].stock.iter().map(|&x| code(x)).collect();
            if step == 0 {
                assert!(hidden.iter().any(|h| !ok.contains(h)));
            }
            let Some(a) = Solitaire::bot(&mut s, "a") else { break };
            Solitaire::action(&mut s, "a", a);
        }
    }
}

// ------------------------------------------------------------------- bots

fn all_bots(n: usize) -> Vec<Player> {
    let mut ps = players(n);
    for p in &mut ps {
        p.bot = true;
    }
    ps
}

#[test]
fn bots_play_whole_games_at_every_table_size() {
    for n in 1..=10 {
        for seed in [1u64, 2] {
            let mut s = Solitaire::setup(&all_bots(n), seed * 31 + n as u64);
            let pids = s.order.clone();
            let steps = bot_playout::<Solitaire>(&mut s, &pids, 30_000);
            assert_eq!(s.phase, Phase::Over, "{n} bots, seed {seed}: over after {steps} steps");
            assert!(s.boards.values().all(|b| !b.playing()));
        }
    }
}

#[test]
fn bots_win_a_fair_share_of_winnable_deals() {
    let mut won = 0;
    for seed in 0..30u64 {
        let mut s = Solitaire::setup(&all_bots(1), seed);
        s.settings.limit = 0;
        let pids = s.order.clone();
        bot_playout::<Solitaire>(&mut s, &pids, 5_000);
        assert_eq!(s.phase, Phase::Over);
        if s.boards["a"].status == Status::Won {
            won += 1;
            assert!(s.boards["a"].end_ms.unwrap() > 0, "bot time advances");
        }
    }
    eprintln!("bots won {won}/30");
    assert!(won >= 5, "bots won only {won}/30");
}

#[test]
fn bot_never_returns_a_no_op_and_only_uses_what_it_sees() {
    let mut s = Solitaire::setup(&all_bots(3), 4);
    for _ in 0..800 {
        let mut acted = false;
        for p in s.order.clone() {
            let json = snap(&s);
            if let Some(a) = Solitaire::bot(&mut s.clone(), &p) {
                let mut t = s.clone();
                Solitaire::action(&mut t, &p, a);
                assert_ne!(snap(&t), json, "bot {p} returned a no-op in {:?}", s.phase);
                s = t;
                acted = true;
            }
        }
        if !acted {
            break;
        }
    }
    assert_eq!(s.phase, Phase::Over);
    // Shuffling the hidden cards (stock order and face-down cards) never
    // changes the bot's choice.
    for seed in 0..30u64 {
        let p = Pos::deal(seed);
        let m = bot_move(&p, D1);
        let mut q = p;
        let mut hidden: Vec<u8> = q.stock_cards().to_vec();
        for c in 0..COLS {
            hidden.extend_from_slice(&q.col[c][..q.down[c] as usize]);
        }
        hidden.reverse();
        let mut k = 0;
        for i in 0..q.slen as usize {
            q.stock[i] = hidden[k];
            k += 1;
        }
        for c in 0..COLS {
            for i in 0..q.down[c] as usize {
                q.col[c][i] = hidden[k];
                k += 1;
            }
        }
        assert_eq!(bot_move(&q, D1), m, "seed {seed}");
    }
}

#[test]
fn a_bot_takes_over_a_seat_mid_game() {
    let mut s = started(2);
    let deal = s.deal;
    act(&mut s, "b", json!({"type": "draw", "deal": deal, "t": T + 3000}));
    let pids = s.order.clone();
    bot_playout::<Solitaire>(&mut s, &pids, 20_000);
    assert_eq!(s.phase, Phase::Over);
    assert!(s.clock > T + 3000);
}

// ------------------------------------------------------------------- json

#[test]
fn json_round_trip() {
    let ps = serde_json::to_string(&players(3)).unwrap();
    let mut st = json_setup::<Solitaire>(&ps, 9).unwrap();
    st = json_action::<Solitaire>(&st, "a", &json!({"type": "start", "t": T}).to_string()).unwrap();
    st = json_action::<Solitaire>(&st, "b", &json!({"type": "draw", "deal": 1, "t": T + 9}).to_string()).unwrap();
    assert!(json_action::<Solitaire>(&st, "a", "{\"type\":\"nope\"}").is_err());
    let s: State = serde_json::from_str(&st).unwrap();
    assert_eq!(serde_json::to_string(&s).unwrap(), st);
    let pv: Value = serde_json::from_str(&json_public_view::<Solitaire>(&st).unwrap()).unwrap();
    assert_eq!(pv["phase"], "play");
    assert_eq!(pv["boards"]["b"]["moves"], 1);
    let me: Value = serde_json::from_str(&json_private_view::<Solitaire>(&st, "a").unwrap()).unwrap();
    assert_eq!(me["spectator"], false);
    assert!(me["moves"].is_array());
    let spec: Value = serde_json::from_str(&json_private_view::<Solitaire>(&st, "zz").unwrap()).unwrap();
    assert_eq!(spec["spectator"], true);
    assert!(json_bot_step::<Solitaire>(&st, "a").unwrap().is_some());
}

#[test]
#[ignore]
fn bot_strength() {
    let mut won = 0;
    for seed in 0..60u64 {
        let mut s = Solitaire::setup(&all_bots(1), seed + 1000);
        s.settings.limit = 0;
        let pids = s.order.clone();
        bot_playout::<Solitaire>(&mut s, &pids, 5_000);
        if s.boards["a"].status == Status::Won {
            won += 1;
        }
    }
    eprintln!("bot strength: {won}/60");
}
