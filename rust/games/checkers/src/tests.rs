use super::*;
use couchlink_core::{json_action, json_bot_step, json_private_view, json_public_view, json_setup, players, Player};
use engine::{BK, BM, EMPTY, WK, WM};
use serde_json::{json, Value};

fn act(s: &mut State, pid: &str, a: Value) {
    Checkers::action(s, pid, serde_json::from_value(a).unwrap());
}

/// A game in play with "a" as White and "b" as Black ("a" picks the rules).
fn fresh(variant: Variant) -> State {
    let mut s = Checkers::setup(&players(2), 1);
    s.order = vec!["a".into(), "b".into()];
    s.host = "a".into();
    act(&mut s, "a", json!({"type": "rules", "variant": variant}));
    act(&mut s, "a", json!({"type": "start"}));
    assert_eq!(s.phase, Phase::Play);
    s
}

/// An empty board of `variant` with pieces at (row, col) cells.
fn board(variant: Variant, pieces: &[(usize, usize, u8)], black_to_move: bool) -> Pos {
    let n = variant.size();
    let mut b = [EMPTY; 100];
    for &(r, c, p) in pieces {
        assert_eq!((r + c) % 2, 1, "({r},{c}) is a light square");
        b[r * n + c] = p;
    }
    Pos { variant, b, black: black_to_move }
}

fn with_pos(variant: Variant, pos: Pos) -> State {
    let mut s = fresh(variant);
    s.keys = vec![pos.key()];
    s.pos = pos;
    s
}

fn cell(variant: Variant, r: usize, c: usize) -> u8 {
    (r * variant.size() + c) as u8
}

fn paths(p: &Pos) -> Vec<Vec<u8>> {
    let mut v: Vec<Vec<u8>> = p.legal().into_iter().map(|m| m.path().to_vec()).collect();
    v.sort();
    v
}

fn public(s: &State) -> Value {
    serde_json::to_value(Checkers::public_view(s)).unwrap()
}

/// Plays whichever legal move goes from `from` to `to` (square numbers).
fn mv(s: &mut State, from: u32, to: u32) {
    let pid = s.turn_pid().to_string();
    let (f, t) = (s.pos.cell_of(from), s.pos.cell_of(to));
    let m = s.pos.legal().into_iter().find(|m| m.from() == f && m.to() == t).unwrap_or_else(|| panic!("{from}-{to} is not legal"));
    act(s, &pid, json!({"type": "move", "path": m.path()}));
}

// ------------------------------------------------------------ move generation

#[test]
fn perft_english_start() {
    let p = Pos::start(Variant::English);
    let counts: Vec<u64> = (1..=6).map(|d| p.perft(d)).collect();
    assert_eq!(counts, vec![7, 49, 302, 1_469, 7_361, 36_768]);
}

#[test]
fn perft_international_start() {
    let p = Pos::start(Variant::International);
    let counts: Vec<u64> = (1..=5).map(|d| p.perft(d)).collect();
    assert_eq!(counts, vec![9, 81, 658, 4_265, 27_117]);
}

#[test]
fn start_positions() {
    let p = Pos::start(Variant::International);
    assert_eq!(p.count(false), (20, 0));
    assert_eq!(p.count(true), (20, 0));
    assert!(!p.black, "White opens in international draughts");
    let p = Pos::start(Variant::English);
    assert_eq!(p.count(false), (12, 0));
    assert_eq!(p.count(true), (12, 0));
    assert!(p.black, "Black opens in English draughts");
    // The bottom-left corner is a playing square in both.
    assert_eq!(p.b[7 * 8], WM);
    assert_eq!(Pos::start(Variant::International).b[90], WM);
}

#[test]
fn square_numbers() {
    let p = Pos::start(Variant::International);
    assert_eq!(p.cell_of(1), 1);
    assert_eq!(p.cell_of(5), 9);
    assert_eq!(p.cell_of(6), 10);
    assert_eq!(p.cell_of(46), 90);
    assert_eq!(p.cell_of(50), 98);
    for n in 1..=50 {
        assert_eq!(p.number(p.cell_of(n)), n);
    }
    let e = Pos::start(Variant::English);
    assert_eq!(e.cell_of(1), 1);
    assert_eq!(e.cell_of(29), 56);
    assert_eq!(e.cell_of(32), 62);
    for n in 1..=32 {
        assert_eq!(e.number(e.cell_of(n)), n);
    }
}

#[test]
fn captures_are_compulsory_and_english_lets_you_pick_any() {
    let v = Variant::English;
    // Man A can take two, man B one. Both are allowed, quiet moves are not.
    let p = board(v, &[(6, 1, WM), (5, 2, BM), (3, 4, BM), (6, 5, WM), (5, 6, BM)], false);
    assert_eq!(
        paths(&p),
        vec![vec![cell(v, 6, 1), cell(v, 4, 3), cell(v, 2, 5)], vec![cell(v, 6, 5), cell(v, 4, 7)]]
    );
}

#[test]
fn international_majority_rule() {
    let v = Variant::International;
    let p = board(v, &[(6, 1, WM), (5, 2, BM), (3, 4, BM), (6, 7, WM), (5, 8, BM)], false);
    let legal = p.legal();
    assert_eq!(legal.len(), 1, "only the capture taking the most pieces");
    assert_eq!(legal[0].path(), vec![cell(v, 6, 1), cell(v, 4, 3), cell(v, 2, 5)]);
    assert_eq!(legal[0].caps(), vec![cell(v, 5, 2), cell(v, 3, 4)]);
}

#[test]
fn majority_counts_pieces_not_kings() {
    let v = Variant::International;
    // One way takes a king, the other two men: the two men must be taken.
    let p = board(v, &[(6, 1, WM), (5, 2, BM), (3, 4, BM), (6, 7, WM), (5, 8, BK)], false);
    let legal = p.legal();
    assert_eq!(legal.len(), 1);
    assert_eq!(legal[0].caps().len(), 2);
}

#[test]
fn men_capture_backwards_only_in_international() {
    let pieces = [(4, 3, WM), (5, 4, BM), (0, 1, BM)];
    let i = board(Variant::International, &pieces, false);
    assert_eq!(paths(&i), vec![vec![cell(Variant::International, 4, 3), cell(Variant::International, 6, 5)]]);
    let e = board(Variant::English, &pieces, false);
    assert!(e.legal().iter().all(|m| !m.is_capture()), "English men never take backwards");
    assert_eq!(e.legal().len(), 2);
}

#[test]
fn men_move_forwards_only() {
    for v in [Variant::International, Variant::English] {
        let p = board(v, &[(4, 3, WM), (0, 1, BM)], false);
        assert_eq!(paths(&p), vec![vec![cell(v, 4, 3), cell(v, 3, 2)], vec![cell(v, 4, 3), cell(v, 3, 4)]]);
        let p = board(v, &[(4, 3, BM), (7, 0, WM)], true);
        assert_eq!(paths(&p), vec![vec![cell(v, 4, 3), cell(v, 5, 2)], vec![cell(v, 4, 3), cell(v, 5, 4)]]);
    }
}

#[test]
fn flying_kings_in_international_short_kings_in_english() {
    let v = Variant::International;
    let p = board(v, &[(9, 0, WK), (0, 9, BM)], false);
    assert_eq!(p.legal().len(), 8, "a king flies along the open diagonal");
    let p = board(v, &[(9, 0, WK), (5, 4, BM)], false);
    let legal = p.legal();
    assert_eq!(legal.len(), 5, "it may land on any empty square beyond");
    assert!(legal.iter().all(|m| m.caps() == [cell(v, 5, 4)]));
    // Not if the square right behind is taken.
    let p = board(v, &[(9, 0, WK), (5, 4, BM), (4, 5, BM)], false);
    assert!(p.legal().iter().all(|m| !m.is_capture()));

    let v = Variant::English;
    let p = board(v, &[(4, 3, WK), (0, 7, BM)], false);
    assert_eq!(p.legal().len(), 4, "an English king steps one square any way");
    let p = board(v, &[(7, 0, WK), (4, 3, BM)], false);
    assert!(p.legal().iter().all(|m| !m.is_capture()), "and only jumps an adjacent piece");
}

#[test]
fn english_man_crowned_mid_jump_stops() {
    let v = Variant::English;
    let p = board(v, &[(2, 1, WM), (1, 2, BM), (1, 4, BM)], false);
    let legal = p.legal();
    assert_eq!(legal.len(), 1);
    assert_eq!(legal[0].path(), vec![cell(v, 2, 1), cell(v, 0, 3)]);
    assert!(legal[0].promote);
    assert_eq!(p.make(&legal[0]).b[cell(v, 0, 3) as usize], WK);
}

#[test]
fn international_man_passing_the_crown_row_is_not_crowned() {
    let v = Variant::International;
    let p = board(v, &[(2, 1, WM), (1, 2, BM), (1, 4, BM)], false);
    let legal = p.legal();
    assert_eq!(legal.len(), 1);
    assert_eq!(legal[0].path(), vec![cell(v, 2, 1), cell(v, 0, 3), cell(v, 2, 5)]);
    assert!(!legal[0].promote);
    let after = p.make(&legal[0]);
    assert_eq!(after.b[cell(v, 2, 5) as usize], WM);
    assert_eq!(after.count(true), (0, 0));
    // Ending on the crown row does crown.
    let p = board(v, &[(2, 1, WM), (1, 2, BM)], false);
    assert!(p.legal()[0].promote);
}

#[test]
fn taken_pieces_stay_until_the_move_ends() {
    // Turkish strike: a king may not jump the same piece twice, and pieces
    // already jumped still block the way.
    let v = Variant::International;
    let p = board(v, &[(9, 0, WK), (7, 2, BM), (3, 6, BM), (1, 6, BM), (5, 6, BM)], false);
    for m in p.legal() {
        let mut c = m.caps().to_vec();
        c.sort();
        c.dedup();
        assert_eq!(c.len(), m.caps().len(), "no piece taken twice: {:?}", m);
    }
}

#[test]
fn king_multi_capture_in_international() {
    let v = Variant::International;
    // The king takes (7,2) and must stop on (3,6), the one square from which it can take (4,7) too.
    let p = board(v, &[(9, 0, WK), (7, 2, BM), (4, 7, BM)], false);
    let legal = p.legal();
    assert!(!legal.is_empty());
    assert!(legal.iter().all(|m| m.caps().len() == 2), "{legal:?}");
    assert!(legal.iter().all(|m| m.path()[1] == cell(v, 3, 6)), "{legal:?}");
}

// ---------------------------------------------------------------- setup

#[test]
fn setup_tosses_a_coin_and_the_host_picks_the_rules() {
    let mut whites = std::collections::BTreeSet::new();
    for seed in 0..20 {
        let s = Checkers::setup(&players(2), seed);
        assert_eq!(s.phase, Phase::Setup);
        assert_eq!(s.host, "a");
        assert_eq!(s.variant, Variant::International);
        whites.insert(s.order[0].clone());
    }
    assert_eq!(whites.len(), 2, "either player can get White");

    let mut s = Checkers::setup(&players(2), 3);
    act(&mut s, "b", json!({"type": "rules", "variant": "english"}));
    act(&mut s, "b", json!({"type": "start"}));
    act(&mut s, "b", json!({"type": "swap"}));
    assert_eq!(s.variant, Variant::International, "only the first seat chooses");
    assert_eq!(s.phase, Phase::Setup);
    let order = s.order.clone();
    act(&mut s, "a", json!({"type": "swap"}));
    assert_eq!(s.order, vec![order[1].clone(), order[0].clone()]);
    act(&mut s, "a", json!({"type": "rules", "variant": "english"}));
    assert_eq!(public(&s)["size"], 8);
    assert_eq!(public(&s)["board"].as_str().unwrap().len(), 64);
    act(&mut s, "a", json!({"type": "start"}));
    assert_eq!(s.phase, Phase::Play);
    assert_eq!(s.turn_pid(), s.order[1], "Black opens in English draughts");
}

#[test]
fn the_host_is_the_first_person_not_a_lobby_bot() {
    let mut ps = players(2);
    ps[0].bot = true;
    let s = Checkers::setup(&ps, 1);
    assert_eq!(s.host, "b");
}

#[test]
fn turns_alternate_and_moves_are_recorded() {
    let mut s = fresh(Variant::International);
    let before = s.log.len();
    let path = json!([s.pos.cell_of(17), s.pos.cell_of(21)]);
    act(&mut s, "b", json!({"type": "move", "path": path}));
    assert_eq!(s.log.len(), before, "Black cannot open");
    mv(&mut s, 32, 28);
    assert_eq!(s.turn_pid(), "b");
    mv(&mut s, 19, 23);
    mv(&mut s, 28, 19); // forced: the only capture
    assert_eq!(public(&s)["moves"], json!(["32-28", "19-23", "28x19"]));
    assert_eq!(s.log[2].taken, "b");
    assert_eq!(s.buzz, [0, 1], "Black lost a piece");
    assert_eq!(public(&s)["must_take"], true, "Black has to take back");
    mv(&mut s, 14, 23);
    assert_eq!(s.buzz, [1, 1]);
    assert_eq!(public(&s)["pieces"]["white"], json!([19, 0]));
}

#[test]
fn illegal_and_foreign_actions_change_nothing() {
    let mut s = fresh(Variant::International);
    let before = serde_json::to_string(&s).unwrap();
    let c = |n| s.pos.cell_of(n);
    let (c36, c31, c27, c22, c17, c21) = (c(36), c(31), c(27), c(22), c(17), c(21));
    act(&mut s, "a", json!({"type": "move", "path": [c36, c31]})); // own piece there
    act(&mut s, "a", json!({"type": "move", "path": [c27, c22, c17]}));
    act(&mut s, "a", json!({"type": "move", "path": [c17, c21]})); // Black's man
    act(&mut s, "a", json!({"type": "move", "path": [200, 3]}));
    act(&mut s, "a", json!({"type": "move", "path": []}));
    act(&mut s, "zz", json!({"type": "resign"}));
    act(&mut s, "a", json!({"type": "rematch"}));
    act(&mut s, "a", json!({"type": "start"}));
    act(&mut s, "a", json!({"type": "rules", "variant": "english"}));
    act(&mut s, "a", json!({"type": "accept_draw"}));
    assert_eq!(serde_json::to_string(&s).unwrap(), before);
}

#[test]
fn a_capture_must_be_taken() {
    let mut s = fresh(Variant::International);
    mv(&mut s, 32, 28);
    mv(&mut s, 19, 23);
    let n = s.log.len();
    let (a, b) = (s.pos.cell_of(31), s.pos.cell_of(27));
    act(&mut s, "a", json!({"type": "move", "path": [a, b]}));
    assert_eq!(s.log.len(), n, "a quiet move is refused while a capture is on");
}

// ------------------------------------------------------------------ endings

#[test]
fn taking_the_last_piece_wins() {
    let v = Variant::English;
    let mut s = with_pos(v, board(v, &[(6, 1, WM), (5, 2, BM)], false));
    act(&mut s, "a", json!({"type": "move", "path": [cell(v, 6, 1), cell(v, 4, 3)]}));
    assert_eq!(s.phase, Phase::Over);
    assert_eq!(s.result.as_ref().unwrap().winner.as_deref(), Some("a"));
    assert_eq!(s.result.as_ref().unwrap().reason, Reason::NoMoves);
}

#[test]
fn a_blocked_side_loses() {
    let v = Variant::English;
    // Black's only man is walled in next to White's back row.
    let mut s = with_pos(v, board(v, &[(6, 1, BM), (7, 0, WM), (7, 2, WM), (5, 0, WM), (5, 2, WM), (4, 5, WM)], false));
    act(&mut s, "a", json!({"type": "move", "path": [cell(v, 4, 5), cell(v, 3, 4)]}));
    assert_eq!(s.result.as_ref().unwrap().reason, Reason::NoMoves);
    assert_eq!(s.result.as_ref().unwrap().winner.as_deref(), Some("a"));
}

#[test]
fn threefold_repetition_draws() {
    let v = Variant::English;
    let mut s = with_pos(v, board(v, &[(7, 0, WK), (0, 7, BK)], true));
    let shuffle = [((0, 7), (1, 6)), ((7, 0), (6, 1)), ((1, 6), (0, 7)), ((6, 1), (7, 0))];
    for i in 0..8 {
        assert_eq!(s.phase, Phase::Play, "ply {i}");
        let ((r, c), (r2, c2)) = shuffle[i % 4];
        let pid = s.turn_pid().to_string();
        act(&mut s, &pid, json!({"type": "move", "path": [cell(v, r, c), cell(v, r2, c2)]}));
    }
    assert_eq!(s.phase, Phase::Over);
    assert_eq!(s.result.as_ref().unwrap().reason, Reason::Repetition);
    assert_eq!(s.result.as_ref().unwrap().winner, None);
}

#[test]
fn no_progress_draws_and_man_moves_reset_it() {
    for v in [Variant::International, Variant::English] {
        let mut s = with_pos(v, board(v, &[(7, 0, WK), (5, 2, WM), (0, 1, BK)], false));
        s.quiet = v.quiet_limit() - 2;
        act(&mut s, "a", json!({"type": "move", "path": [cell(v, 5, 2), cell(v, 4, 3)]}));
        assert_eq!(s.quiet, 0, "a man moved");
        s.quiet = v.quiet_limit() - 1;
        let pid = s.turn_pid().to_string();
        act(&mut s, &pid, json!({"type": "move", "path": [cell(v, 0, 1), cell(v, 1, 0)]}));
        assert_eq!(s.phase, Phase::Over);
        assert_eq!(s.result.as_ref().unwrap().reason, Reason::NoProgress);
    }
}

#[test]
fn resign_draw_offers_and_rematch() {
    let mut s = fresh(Variant::English);
    act(&mut s, "a", json!({"type": "offer_draw"}));
    assert_eq!(s.draw_offer.as_deref(), Some("a"));
    act(&mut s, "a", json!({"type": "accept_draw"}));
    assert_eq!(s.phase, Phase::Play, "you cannot accept your own offer");
    act(&mut s, "b", json!({"type": "decline_draw"}));
    assert!(s.draw_offer.is_none());
    act(&mut s, "b", json!({"type": "offer_draw"}));
    act(&mut s, "a", json!({"type": "accept_draw"}));
    assert_eq!(s.result.as_ref().unwrap().reason, Reason::Agreement);

    act(&mut s, "b", json!({"type": "rematch"}));
    assert_eq!(s.phase, Phase::Setup);
    assert_eq!(s.order, vec!["b".to_string(), "a".to_string()], "colours swap");
    assert_eq!(s.variant, Variant::English, "the rules stay as they were");
    assert_eq!(s.round, 2);
    act(&mut s, "a", json!({"type": "start"}));
    act(&mut s, "b", json!({"type": "resign"}));
    assert_eq!(s.result.as_ref().unwrap().winner.as_deref(), Some("a"));
}

// ------------------------------------------------------------------- views

#[test]
fn private_view_lists_whole_moves_for_the_side_to_move() {
    let mut s = fresh(Variant::International);
    let me: Value = serde_json::to_value(Checkers::private_view(&s, "a")).unwrap();
    assert_eq!(me["my_turn"], true);
    assert_eq!(me["color"], "white");
    assert_eq!(me["chooser"], true);
    assert_eq!(me["legal"].as_array().unwrap().len(), 9);
    let them: Value = serde_json::to_value(Checkers::private_view(&s, "b")).unwrap();
    assert_eq!(them["legal"], json!([]));
    assert_eq!(them["chooser"], false);
    let spy: Value = serde_json::to_value(Checkers::private_view(&s, "zz")).unwrap();
    assert_eq!(spy["spectator"], true);
    assert!(spy.get("legal").is_none());

    mv(&mut s, 32, 28);
    mv(&mut s, 19, 23);
    let me: Value = serde_json::to_value(Checkers::private_view(&s, "a")).unwrap();
    let legal = me["legal"].as_array().unwrap();
    assert_eq!(legal.len(), 1);
    assert_eq!(legal[0]["caps"], json!([s.pos.cell_of(23)]));
    assert_eq!(legal[0]["path"], json!([s.pos.cell_of(28), s.pos.cell_of(19)]));
}

#[test]
fn public_view_holds_no_private_data() {
    let mut s = fresh(Variant::International);
    mv(&mut s, 32, 28);
    let v = public(&s);
    for k in ["legal", "rng", "me", "my_turn", "keys", "chooser"] {
        assert!(v.get(k).is_none(), "public view leaks {k}");
    }
    let text = v.to_string();
    assert!(!text.contains("\"rng\"") && !text.contains("\"legal\""));
    assert_eq!(v["board"].as_str().unwrap().len(), 100);
    assert_eq!(v["turn"], "b");
    assert_eq!(v["last"]["notation"], "32-28");
}

#[test]
fn json_bridge_round_trip() {
    let st = json_setup::<Checkers>(r#"[{"pid":"a","name":"A","color":"blue"},{"pid":"b"}]"#, 9).unwrap();
    let st = json_action::<Checkers>(&st, "a", r#"{"type":"start"}"#).unwrap();
    let state: State = serde_json::from_str(&st).unwrap();
    let white = state.order[0].clone();
    let path = json!([state.pos.cell_of(32), state.pos.cell_of(28)]);
    let st2 = json_action::<Checkers>(&st, &white, &json!({"type": "move", "path": path}).to_string()).unwrap();
    assert_ne!(st, st2);
    assert!(json_action::<Checkers>(&st2, "a", r#"{"type":"nonsense"}"#).is_err());
    let back: State = serde_json::from_str(&st2).unwrap();
    assert_eq!(serde_json::to_string(&back).unwrap(), st2);
    let pv: Value = serde_json::from_str(&json_public_view::<Checkers>(&st2).unwrap()).unwrap();
    assert_eq!(pv["moves"], json!(["32-28"]));
    let black = back.order[1].clone();
    let me: Value = serde_json::from_str(&json_private_view::<Checkers>(&st2, &black).unwrap()).unwrap();
    assert_eq!(me["my_turn"], true);
}

// -------------------------------------------------------------------- bots

#[test]
fn bots_play_whole_games_in_both_variants() {
    for variant in [Variant::International, Variant::English] {
        for seed in 0..3 {
            let mut ps = players(2);
            ps.iter_mut().for_each(|p: &mut Player| p.bot = true);
            let mut s = Checkers::setup(&ps, seed);
            if variant == Variant::English {
                let host = s.host.clone();
                act(&mut s, &host, json!({"type": "rules", "variant": "english"}));
            }
            let pids = s.order.clone();
            let steps = couchlink_core::bot_playout::<Checkers>(&mut s, &pids, 1_000);
            // bot_playout stops early if a bot's action changed nothing, so
            // reaching the end means every bot move was legal.
            assert_eq!(s.phase, Phase::Over, "{variant:?} seed {seed} after {steps} steps");
            assert_eq!(steps, s.log.len() + 1, "one start, then only moves");
            assert!(Checkers::bot(&mut s, &pids[0]).is_none() && Checkers::bot(&mut s, &pids[1]).is_none());
        }
    }
}

#[test]
fn bot_never_returns_a_no_op() {
    let mut s = fresh(Variant::International);
    for _ in 0..30 {
        if s.phase != Phase::Play {
            break;
        }
        let pid = s.turn_pid().to_string();
        let json = serde_json::to_string(&s).unwrap();
        let next = json_bot_step::<Checkers>(&json, &pid).unwrap().expect("the bot moves on its turn");
        s = serde_json::from_str(&next).unwrap();
    }
}

#[test]
fn bot_waits_for_its_turn_and_declines_draws() {
    let mut s = fresh(Variant::International);
    let json = serde_json::to_string(&s).unwrap();
    assert!(json_bot_step::<Checkers>(&json, "b").unwrap().is_none());
    assert!(json_bot_step::<Checkers>(&json, "zz").unwrap().is_none());
    assert!(matches!(Checkers::bot(&mut s, "a"), Some(Action::Move { .. })));
    act(&mut s, "a", json!({"type": "offer_draw"}));
    assert!(matches!(Checkers::bot(&mut s, "b"), Some(Action::DeclineDraw)));
}

#[test]
fn bot_in_setup_only_starts_from_the_first_seat() {
    let mut s = Checkers::setup(&players(2), 5);
    assert!(Checkers::bot(&mut s, "b").is_none());
    // The chooser left and a bot took the seat: it starts the game.
    assert!(matches!(Checkers::bot(&mut s, "a"), Some(Action::Start)));
}

fn bot_path(s: &mut State) -> Vec<u8> {
    let pid = s.turn_pid().to_string();
    match Checkers::bot(s, &pid) {
        Some(Action::Move { path }) => path,
        other => panic!("expected a move, got {other:?}"),
    }
}

#[test]
fn bot_respects_the_majority_rule() {
    let v = Variant::International;
    let mut s = with_pos(v, board(v, &[(6, 1, WM), (5, 2, BM), (3, 4, BM), (6, 7, WM), (5, 8, BM), (0, 9, BM)], false));
    assert_eq!(bot_path(&mut s), vec![cell(v, 6, 1), cell(v, 4, 3), cell(v, 2, 5)]);
}

#[test]
fn bot_prefers_the_bigger_capture_in_english() {
    let v = Variant::English;
    let mut s = with_pos(v, board(v, &[(6, 1, WM), (5, 2, BM), (3, 4, BM), (6, 5, WM), (5, 6, BM), (0, 1, BM)], false));
    assert_eq!(bot_path(&mut s), vec![cell(v, 6, 1), cell(v, 4, 3), cell(v, 2, 5)]);
}

#[test]
fn bot_does_not_hang_a_piece() {
    // English, White to move: stepping to (4,3) would let Black jump it.
    let v = Variant::English;
    let mut s = with_pos(v, board(v, &[(5, 4, WM), (7, 0, WM), (3, 2, BM), (0, 7, BM)], false));
    for _ in 0..5 {
        let p = bot_path(&mut s);
        let after = s.pos.make(&s.pos.legal().into_iter().find(|m| m.path() == p.as_slice()).unwrap());
        assert!(after.legal().iter().all(|m| !m.is_capture()), "the bot left a piece to be taken: {p:?}");
    }
}

#[test]
fn bot_crowns_when_it_can() {
    let v = Variant::English;
    let mut s = with_pos(v, board(v, &[(1, 2, WM), (7, 0, WM), (4, 7, BM)], false));
    let p = bot_path(&mut s);
    assert_eq!(p[0], cell(v, 1, 2));
    assert!([cell(v, 0, 1), cell(v, 0, 3)].contains(&p[1]));
}

#[test]
fn bot_is_fast_in_a_busy_position() {
    // A crowded middlegame; release builds are several times faster.
    let mut s = fresh(Variant::International);
    for (f, t) in [(32, 28), (19, 23), (28, 19), (14, 23), (33, 29), (20, 24), (29, 20), (15, 24)] {
        mv(&mut s, f, t);
    }
    let start = std::time::Instant::now();
    let _ = bot_path(&mut s);
    assert!(start.elapsed().as_millis() < 2_000, "{:?}", start.elapsed());
}

#[test]
fn bot_kings_are_counted() {
    let v = Variant::International;
    let p = board(v, &[(5, 4, WK), (0, 1, BM)], false);
    assert!(bot::eval(&p) > 200);
    let p = board(v, &[(5, 4, WK), (0, 1, BM)], true);
    assert!(bot::eval(&p) < -200);
}

#[test]
fn any_capture_matches_the_move_list() {
    for variant in [Variant::International, Variant::English] {
        let mut s = fresh(variant);
        for _ in 0..120 {
            if s.phase != Phase::Play {
                break;
            }
            let legal = s.pos.legal();
            assert_eq!(s.pos.any_capture(), legal[0].is_capture());
            let pid = s.turn_pid().to_string();
            let a = Checkers::bot(&mut s, &pid).unwrap();
            Checkers::action(&mut s, &pid, a);
        }
    }
}
