use super::*;
use couchlink_core::{json_action, json_private_view, json_public_view, json_setup, players};
use engine::square_name;
use serde_json::{json, Value};

fn sqi(name: &str) -> u8 {
    let b = name.as_bytes();
    (b[1] - b'1') * 8 + (b[0] - b'a')
}

fn act(s: &mut State, pid: &str, a: Value) {
    Chess::action(s, pid, serde_json::from_value(a).unwrap());
}

/// Plays a move for whoever is to move.
fn mv(s: &mut State, from: &str, to: &str) {
    let pid = s.turn_pid().to_string();
    act(s, &pid, json!({"type": "move", "from": sqi(from), "to": sqi(to)}));
}

fn mvp(s: &mut State, from: &str, to: &str, promo: &str) {
    let pid = s.turn_pid().to_string();
    act(s, &pid, json!({"type": "move", "from": sqi(from), "to": sqi(to), "promo": promo}));
}

/// A game with "a" as White and "b" as Black.
fn fresh() -> State {
    let mut s = Chess::setup(&players(2), 1);
    s.order = vec!["a".into(), "b".into()];
    s
}

fn from_fen(fen: &str) -> State {
    let mut s = fresh();
    s.pos = Pos::from_fen(fen).unwrap();
    s.keys = vec![s.pos.key()];
    s
}

fn public(s: &State) -> Value {
    serde_json::to_value(Chess::public_view(s)).unwrap()
}

// ------------------------------------------------------------ move generation

#[test]
fn perft_start_position() {
    let p = Pos::start();
    assert_eq!(p.perft(1), 20);
    assert_eq!(p.perft(2), 400);
    assert_eq!(p.perft(3), 8_902);
    assert_eq!(p.perft(4), 197_281);
}

#[test]
fn perft_kiwipete() {
    // Castling, pins, promotions and en passant all at once.
    let p = Pos::from_fen("r3k2r/p1ppqpb1/bn2pnp1/3PN3/1p2P3/2N2Q1p/PPPBBPPP/R3K2R w KQkq - 0 1").unwrap();
    assert_eq!(p.perft(1), 48);
    assert_eq!(p.perft(2), 2_039);
    assert_eq!(p.perft(3), 97_862);
}

#[test]
fn perft_endgame_en_passant_and_pins() {
    let p = Pos::from_fen("8/2p5/3p4/KP5r/1R3p1k/8/4P1P1/8 w - - 0 1").unwrap();
    assert_eq!(p.perft(1), 14);
    assert_eq!(p.perft(2), 191);
    assert_eq!(p.perft(3), 2_812);
    assert_eq!(p.perft(4), 43_238);
}

#[test]
fn perft_promotion_positions() {
    let p = Pos::from_fen("r3k2r/Pppp1ppp/1b3nbN/nP6/BBP1P3/q4N2/Pp1P2PP/R2Q1RK1 w kq - 0 1").unwrap();
    assert_eq!(p.perft(1), 6);
    assert_eq!(p.perft(2), 264);
    assert_eq!(p.perft(3), 9_467);
    let p = Pos::from_fen("rnbq1k1r/pp1Pbppp/2p5/8/2B5/8/PPP1NnPP/RNBQK2R w KQ - 1 8").unwrap();
    assert_eq!(p.perft(1), 44);
    assert_eq!(p.perft(2), 1_486);
    assert_eq!(p.perft(3), 62_379);
}

#[test]
fn fen_round_trip() {
    for fen in [
        engine::START_FEN,
        "r3k2r/p1ppqpb1/bn2pnp1/3PN3/1p2P3/2N2Q1p/PPPBBPPP/R3K2R w KQkq - 0 1",
        "rnbqkbnr/pp1ppppp/8/2p5/4P3/8/PPPP1PPP/RNBQKBNR w KQkq c6 0 2",
    ] {
        assert_eq!(Pos::from_fen(fen).unwrap().fen(), fen);
    }
}

// ---------------------------------------------------------------- setup

#[test]
fn setup_seats_two_players_and_tosses_a_coin() {
    let mut whites = std::collections::BTreeSet::new();
    for seed in 0..20 {
        let s = Chess::setup(&players(2), seed);
        assert_eq!(s.order.len(), 2);
        assert!(s.order.contains(&"a".to_string()) && s.order.contains(&"b".to_string()));
        assert_eq!(s.phase, Phase::Play);
        assert_eq!(s.pos.fen(), engine::START_FEN);
        whites.insert(s.order[0].clone());
    }
    assert_eq!(whites.len(), 2, "either player can get White");
}

#[test]
fn white_moves_first_then_turns_alternate() {
    let mut s = fresh();
    act(&mut s, "b", json!({"type": "move", "from": sqi("e7"), "to": sqi("e5")}));
    assert!(s.log.is_empty(), "Black cannot move first");
    mv(&mut s, "e2", "e4");
    assert_eq!(s.turn_pid(), "b");
    act(&mut s, "a", json!({"type": "move", "from": sqi("d2"), "to": sqi("d4")}));
    assert_eq!(s.log.len(), 1, "White cannot move twice");
    mv(&mut s, "e7", "e5");
    assert_eq!(s.turn_pid(), "a");
    assert_eq!(public(&s)["moves"], json!(["e4", "e5"]));
}

#[test]
fn illegal_and_foreign_actions_change_nothing() {
    let mut s = fresh();
    let before = serde_json::to_string(&s).unwrap();
    mv(&mut s, "e2", "e5"); // pawn three squares
    mv(&mut s, "e7", "e5"); // Black piece on White's turn
    mv(&mut s, "e1", "e2"); // own piece there
    mv(&mut s, "d1", "d5"); // through a pawn
    act(&mut s, "a", json!({"type": "move", "from": 99, "to": 12}));
    act(&mut s, "zz", json!({"type": "move", "from": sqi("e2"), "to": sqi("e4")}));
    act(&mut s, "zz", json!({"type": "resign"}));
    act(&mut s, "a", json!({"type": "rematch"}));
    act(&mut s, "a", json!({"type": "accept_draw"}));
    assert_eq!(serde_json::to_string(&s).unwrap(), before);
}

#[test]
fn moving_into_check_is_illegal() {
    // Pinned knight on e2 by the rook on e8.
    let mut s = from_fen("4r1k1/8/8/8/8/8/4N3/4K3 w - - 0 1");
    mv(&mut s, "e2", "c3");
    assert!(s.log.is_empty());
    mv(&mut s, "e1", "d2");
    assert_eq!(s.log.len(), 1);
}

// ---------------------------------------------------------------- special moves

#[test]
fn castling_both_sides_moves_the_rook() {
    let mut s = from_fen("r3k2r/pppppppp/8/8/8/8/PPPPPPPP/R3K2R w KQkq - 0 1");
    mv(&mut s, "e1", "g1");
    assert_eq!(s.log[0].san, "O-O");
    assert!(s.log[0].castle);
    assert_eq!(s.log[0].rook, Some([sqi("h1"), sqi("f1")]));
    mv(&mut s, "e8", "c8");
    assert_eq!(s.log[1].san, "O-O-O");
    let b = &public(&s)["board"];
    let b = b.as_str().unwrap().as_bytes();
    assert_eq!(b[sqi("g1") as usize], b'K');
    assert_eq!(b[sqi("f1") as usize], b'R');
    assert_eq!(b[sqi("c8") as usize], b'k');
    assert_eq!(b[sqi("d8") as usize], b'r');
    assert_eq!(b[sqi("a8") as usize], b'.');
}

#[test]
fn castling_is_refused_through_check_out_of_check_and_after_moving() {
    // Black bishop on c4 covers f1.
    let mut s = from_fen("4k3/8/8/8/2b5/8/8/R3K2R w KQ - 0 1");
    mv(&mut s, "e1", "g1");
    assert!(s.log.is_empty(), "f1 is attacked");
    mv(&mut s, "e1", "c1");
    assert_eq!(s.log.len(), 1, "queenside is fine");

    // In check.
    let mut s = from_fen("4k3/8/8/8/8/8/4r3/R3K2R w KQ - 0 1");
    mv(&mut s, "e1", "g1");
    assert!(s.log.is_empty());

    // The king has moved and come back.
    let mut s = from_fen("4k3/8/8/8/8/8/8/R3K2R w KQ - 0 1");
    mv(&mut s, "e1", "e2");
    mv(&mut s, "e8", "e7");
    mv(&mut s, "e2", "e1");
    mv(&mut s, "e7", "e8");
    mv(&mut s, "e1", "g1");
    assert_eq!(s.log.len(), 4, "castling rights are gone");

    // The rook has been captured on its corner.
    let mut s = from_fen("4k3/8/8/8/8/8/6b1/R3K2R b KQ - 0 1");
    mv(&mut s, "g2", "h1");
    mv(&mut s, "e1", "g1");
    assert_eq!(s.log.len(), 1);
}

#[test]
fn en_passant_only_right_after_the_double_step() {
    let mut s = fresh();
    for (f, t) in [("e2", "e4"), ("a7", "a6"), ("e4", "e5"), ("d7", "d5")] {
        mv(&mut s, f, t);
    }
    mv(&mut s, "e5", "d6");
    let last = s.log.last().unwrap();
    assert_eq!(last.san, "exd6");
    assert!(last.en_passant);
    assert_eq!(last.captured, Some('p'));
    assert_eq!(public(&s)["board"].as_str().unwrap().as_bytes()[sqi("d5") as usize], b'.');
    assert_eq!(public(&s)["captured"]["white"], "p");

    // Too late: one move in between.
    let mut s = fresh();
    for (f, t) in [("e2", "e4"), ("a7", "a6"), ("e4", "e5"), ("d7", "d5"), ("h2", "h3"), ("h7", "h6")] {
        mv(&mut s, f, t);
    }
    mv(&mut s, "e5", "d6");
    assert_eq!(s.log.len(), 6);
}

#[test]
fn promotion_needs_a_choice_and_allows_underpromotion() {
    let mut s = from_fen("8/4P2k/8/8/8/8/8/4K3 w - - 0 1");
    mv(&mut s, "e7", "e8");
    assert!(s.log.is_empty(), "no piece chosen");
    mvp(&mut s, "e7", "e8", "x");
    assert!(s.log.is_empty(), "nonsense piece");
    mvp(&mut s, "e7", "e8", "n");
    assert_eq!(s.log[0].san, "e8=N");
    assert_eq!(s.log[0].promo, Some('N'));
    assert_eq!(public(&s)["board"].as_str().unwrap().as_bytes()[sqi("e8") as usize], b'N');

    let mut s = from_fen("8/4P2k/8/8/8/8/8/4K3 w - - 0 1");
    mvp(&mut s, "e7", "e8", "q");
    assert_eq!(s.log[0].san, "e8=Q");
    // A promotion is not allowed on a normal move.
    let mut s = fresh();
    mvp(&mut s, "e2", "e4", "q");
    assert!(s.log.is_empty());
}

#[test]
fn phone_marks_promotions_once_per_square() {
    let s = from_fen("3r3k/4P3/8/8/8/8/8/4K3 w - - 0 1");
    let v = serde_json::to_value(Chess::private_view(&s, "a")).unwrap();
    let promos: Vec<&Value> = v["legal"].as_array().unwrap().iter().filter(|m| m["promo"] == true).collect();
    assert_eq!(promos.len(), 2, "e8 and exd8, each listed once");
}

#[test]
fn san_disambiguates() {
    let s = from_fen("4k3/8/8/8/8/8/4K3/R6R w - - 0 1");
    let m = Mv { from: sqi("a1"), to: sqi("d1"), promo: 0 };
    assert_eq!(s.pos.san(m), "Rad1");
    let s = from_fen("4k3/8/8/R7/8/8/8/R3K3 w - - 0 1");
    let m = Mv { from: sqi("a1"), to: sqi("a3"), promo: 0 };
    assert_eq!(s.pos.san(m), "R1a3");
    let s = from_fen("4k3/8/8/8/8/8/1N3N2/4K3 w - - 0 1");
    let m = Mv { from: sqi("b2"), to: sqi("d3"), promo: 0 };
    assert_eq!(s.pos.san(m), "Nbd3");
}

// ---------------------------------------------------------------- endings

#[test]
fn fools_mate() {
    let mut s = fresh();
    for (f, t) in [("f2", "f3"), ("e7", "e5"), ("g2", "g4")] {
        mv(&mut s, f, t);
    }
    assert_eq!(s.phase, Phase::Play);
    mv(&mut s, "d8", "h4");
    assert_eq!(s.phase, Phase::Over);
    let last = s.log.last().unwrap();
    assert_eq!(last.san, "Qh4#");
    assert!(last.check && last.mate);
    assert_eq!(s.result, Some(Outcome { winner: Some("b".into()), reason: Reason::Checkmate }));
    let v = public(&s);
    assert_eq!(v["check"], true);
    assert_eq!(v["check_sq"], sqi("e1"));
    assert_eq!(v["result"]["text"], "by checkmate");
    // Nothing moves after the end.
    mv(&mut s, "e1", "f2");
    assert_eq!(s.log.len(), 4);
}

#[test]
fn check_is_announced() {
    let mut s = fresh();
    for (f, t) in [("e2", "e4"), ("f7", "f6"), ("d1", "h5")] {
        mv(&mut s, f, t);
    }
    let v = public(&s);
    assert_eq!(v["check"], true);
    assert_eq!(v["last"]["san"], "Qh5+");
    assert_eq!(v["check_sq"], sqi("e8"));
    let p = serde_json::to_value(Chess::private_view(&s, "b")).unwrap();
    // Only g6 blocks.
    assert_eq!(p["legal"].as_array().unwrap().len(), 1);
}

#[test]
fn stalemate_is_a_draw() {
    let mut s = from_fen("7k/8/5K2/6Q1/8/8/8/8 w - - 0 1");
    mv(&mut s, "g5", "g6");
    assert_eq!(s.phase, Phase::Over);
    assert_eq!(s.result, Some(Outcome { winner: None, reason: Reason::Stalemate }));
}

#[test]
fn threefold_repetition_is_a_draw() {
    let mut s = fresh();
    for _ in 0..2 {
        for (f, t) in [("g1", "f3"), ("g8", "f6"), ("f3", "g1"), ("f6", "g8")] {
            mv(&mut s, f, t);
        }
    }
    assert_eq!(s.phase, Phase::Over);
    assert_eq!(s.log.len(), 8);
    assert_eq!(s.result.as_ref().unwrap().reason, Reason::Repetition);
}

#[test]
fn ep_square_without_a_capture_does_not_spoil_repetition() {
    // 1.e4 leaves an e3 square nobody can take on, so the start of the
    // repetition already counts.
    let mut s = fresh();
    mv(&mut s, "e2", "e4");
    for _ in 0..2 {
        for (f, t) in [("g8", "f6"), ("g1", "f3"), ("f6", "g8"), ("f3", "g1")] {
            mv(&mut s, f, t);
        }
    }
    assert_eq!(s.result.as_ref().map(|r| r.reason), Some(Reason::Repetition));
}

#[test]
fn fifty_move_rule() {
    let mut s = from_fen("4k3/8/8/8/8/8/8/R3K3 w - - 99 80");
    mv(&mut s, "a1", "a2");
    assert_eq!(s.result.as_ref().unwrap().reason, Reason::Fifty);
    // A pawn move resets the count.
    let mut s = from_fen("4k3/8/8/8/8/8/P7/R3K3 w - - 99 80");
    mv(&mut s, "a2", "a3");
    assert_eq!(s.phase, Phase::Play);
    assert_eq!(s.pos.halfmove, 0);
}

#[test]
fn insufficient_material() {
    // Taking the last rook leaves king and bishop against king.
    let mut s = from_fen("4k3/8/8/8/8/8/3r4/2B1K3 w - - 0 1");
    mv(&mut s, "e1", "d2");
    assert_eq!(s.result.as_ref().unwrap().reason, Reason::Material);
    for (fen, dead) in [
        ("4k3/8/8/8/8/8/8/4K3 w - - 0 1", true),
        ("4k3/8/8/8/8/8/8/3NK3 w - - 0 1", true),
        ("4k3/8/8/8/8/8/8/2B1K1b1 w - - 0 1", true),  // c1 and g1 both dark
        ("4k3/8/8/8/8/8/8/2B1Kb2 w - - 0 1", false), // c1 dark, f1 light
        ("4k3/8/8/8/8/8/8/2NNK3 w - - 0 1", false),
        ("4k3/8/8/8/8/8/P7/4K3 w - - 0 1", false),
    ] {
        assert_eq!(Pos::from_fen(fen).unwrap().insufficient_material(), dead, "{fen}");
    }
}

#[test]
fn resignation() {
    let mut s = fresh();
    mv(&mut s, "e2", "e4");
    act(&mut s, "a", json!({"type": "resign"}));
    assert_eq!(s.result, Some(Outcome { winner: Some("b".into()), reason: Reason::Resignation }));
    act(&mut s, "b", json!({"type": "resign"}));
    assert_eq!(s.result.as_ref().unwrap().winner.as_deref(), Some("b"));
}

#[test]
fn draw_offers() {
    let mut s = fresh();
    act(&mut s, "a", json!({"type": "offer_draw"}));
    assert_eq!(s.draw_offer.as_deref(), Some("a"));
    act(&mut s, "a", json!({"type": "accept_draw"}));
    assert_eq!(s.phase, Phase::Play, "cannot accept your own offer");
    act(&mut s, "b", json!({"type": "decline_draw"}));
    assert_eq!(s.draw_offer, None);

    // Offering stands while the offerer moves; the opponent's move declines it.
    act(&mut s, "a", json!({"type": "offer_draw"}));
    mv(&mut s, "e2", "e4");
    assert_eq!(s.draw_offer.as_deref(), Some("a"));
    mv(&mut s, "e7", "e5");
    assert_eq!(s.draw_offer, None);

    act(&mut s, "b", json!({"type": "offer_draw"}));
    act(&mut s, "a", json!({"type": "accept_draw"}));
    assert_eq!(s.result, Some(Outcome { winner: None, reason: Reason::Agreement }));

    // Two crossing offers are an agreement.
    let mut s = fresh();
    act(&mut s, "a", json!({"type": "offer_draw"}));
    act(&mut s, "b", json!({"type": "offer_draw"}));
    assert_eq!(s.result.as_ref().unwrap().reason, Reason::Agreement);
}

#[test]
fn rematch_swaps_colours() {
    let mut s = fresh();
    act(&mut s, "a", json!({"type": "resign"}));
    act(&mut s, "b", json!({"type": "rematch"}));
    assert_eq!(s.phase, Phase::Play);
    assert_eq!(s.order, vec!["b".to_string(), "a".to_string()]);
    assert_eq!(s.round, 2);
    assert!(s.log.is_empty() && s.result.is_none());
    assert_eq!(s.pos.fen(), engine::START_FEN);
    assert_eq!(s.turn_pid(), "b");
}

// ---------------------------------------------------------------- views

#[test]
fn private_views() {
    let s = fresh();
    let a = serde_json::to_value(Chess::private_view(&s, "a")).unwrap();
    assert_eq!(a["color"], "white");
    assert_eq!(a["my_turn"], true);
    assert_eq!(a["legal"].as_array().unwrap().len(), 20);
    assert_eq!(a["opp"], "b");
    let b = serde_json::to_value(Chess::private_view(&s, "b")).unwrap();
    assert_eq!(b["color"], "black");
    assert_eq!(b["my_turn"], false);
    assert_eq!(b["legal"].as_array().unwrap().len(), 0);
    let z = serde_json::to_value(Chess::private_view(&s, "zz")).unwrap();
    assert_eq!(z["spectator"], true);
    assert!(z.get("legal").is_none());
    assert_eq!(z["board"], a["board"]);
}

#[test]
fn public_view_holds_no_hidden_or_internal_data() {
    let mut s = fresh();
    mv(&mut s, "e2", "e4");
    let v = public(&s);
    for k in ["rng", "keys", "legal", "me", "color", "pos"] {
        assert!(v.get(k).is_none(), "public view leaks {k}");
    }
    let text = v.to_string();
    assert!(!text.contains("\"rng\"") && !text.contains("\"legal\""));
    assert_eq!(v["board"].as_str().unwrap().len(), 64);
    assert_eq!(v["turn"], "b");
    assert_eq!(v["to_move"], "black");
    assert_eq!(v["last"]["san"], "e4");
    assert_eq!(v["fen"], "rnbqkbnr/pppppppp/8/8/4P3/8/PPPP1PPP/RNBQKBNR b KQkq e3 0 1");
}

#[test]
fn captured_pieces_and_material() {
    let mut s = fresh();
    for (f, t) in [("e2", "e4"), ("d7", "d5"), ("e4", "d5"), ("d8", "d5"), ("b1", "c3"), ("d5", "a2"), ("a1", "a2")] {
        mv(&mut s, f, t);
    }
    let v = public(&s);
    assert_eq!(v["captured"]["white"], "qp");
    assert_eq!(v["captured"]["black"], "PP");
    assert_eq!(v["material"], 9 - 1);
}

#[test]
fn random_games_play_to_a_legal_end() {
    // Full simulated games through the JSON bridge, like the main screen plays them.
    let mut rng = Rng::new(5);
    let mut ended = 0;
    for g in 0..12 {
        let mut st = json_setup::<Chess>(r#"[{"pid":"a"},{"pid":"b"}]"#, g).unwrap();
        for _ply in 0..400 {
            let state: State = serde_json::from_str(&st).unwrap();
            if state.phase == Phase::Over {
                break;
            }
            let pid = state.turn_pid().to_string();
            let me: Value = serde_json::from_str(&json_private_view::<Chess>(&st, &pid).unwrap()).unwrap();
            let legal = me["legal"].as_array().unwrap();
            assert!(!legal.is_empty());
            let m = &legal[rng.below(legal.len())];
            let promo = if m["promo"] == true { ["q", "r", "b", "n"][rng.below(4)] } else { "" };
            let a = json!({"type": "move", "from": m["from"], "to": m["to"], "promo": promo});
            let next = json_action::<Chess>(&st, &pid, &a.to_string()).unwrap();
            assert_ne!(next, st, "a listed legal move must be accepted");
            st = next;
        }
        let state: State = serde_json::from_str(&st).unwrap();
        if state.phase == Phase::Over {
            ended += 1;
            let r = state.result.unwrap();
            assert_eq!(r.winner.is_some(), r.reason == Reason::Checkmate);
        }
        // Every SAN ends with # only on the final move.
        for (i, rec) in state.log.iter().enumerate() {
            assert_eq!(rec.san.ends_with('#'), rec.mate);
            if rec.mate {
                assert_eq!(i, state.log.len() - 1);
            }
            assert!(square_name(rec.to).len() == 2);
        }
    }
    assert!(ended > 0, "random games do finish");
}

#[test]
fn json_bridge_round_trip() {
    let st = json_setup::<Chess>(r#"[{"pid":"a","name":"A","color":"blue"},{"pid":"b"}]"#, 9).unwrap();
    let state: State = serde_json::from_str(&st).unwrap();
    let white = state.order[0].clone();
    let st2 = json_action::<Chess>(&st, &white, &json!({"type":"move","from":12,"to":28}).to_string()).unwrap();
    assert_ne!(st, st2);
    assert!(json_action::<Chess>(&st2, "a", r#"{"type":"nonsense"}"#).is_err());
    let back: State = serde_json::from_str(&st2).unwrap();
    assert_eq!(serde_json::to_string(&back).unwrap(), st2);
    let pv: Value = serde_json::from_str(&json_public_view::<Chess>(&st2).unwrap()).unwrap();
    assert_eq!(pv["moves"], json!(["e4"]));
    let black = back.order[1].clone();
    let me: Value = serde_json::from_str(&json_private_view::<Chess>(&st2, &black).unwrap()).unwrap();
    assert_eq!(me["my_turn"], true);
    assert_eq!(me["legal"].as_array().unwrap().len(), 20);
}

// -------------------------------------------------------------------- bots

/// The bot's move as (from, to) square names.
fn bot_move(s: &mut State) -> (String, String) {
    let pid = s.turn_pid().to_string();
    match Chess::bot(s, &pid) {
        Some(Action::Move { from, to, .. }) => (square_name(from), square_name(to)),
        other => panic!("expected a move, got {other:?}"),
    }
}

#[test]
fn bots_play_whole_games() {
    for seed in 0..4 {
        let mut s = Chess::setup(&players(2), seed);
        let pids = s.order.clone();
        let steps = couchlink_core::bot_playout::<Chess>(&mut s, &pids, 3000);
        // bot_playout stops early if a bot's action changed nothing, so
        // reaching the end means every bot move was legal.
        assert_eq!(s.phase, Phase::Over, "seed {seed} after {steps} steps");
        assert_eq!(steps, s.log.len());
        assert!(Chess::bot(&mut s, &pids[0]).is_none() && Chess::bot(&mut s, &pids[1]).is_none(), "humans pick the rematch");
    }
}

#[test]
fn bot_waits_for_its_turn_and_declines_draws() {
    let mut s = fresh();
    let json = serde_json::to_string(&s).unwrap();
    assert!(couchlink_core::json_bot_step::<Chess>(&json, "b").unwrap().is_none());
    assert!(couchlink_core::json_bot_step::<Chess>(&json, "zz").unwrap().is_none());
    assert!(matches!(Chess::bot(&mut s, "a"), Some(Action::Move { .. })));
    act(&mut s, "a", json!({"type": "offer_draw"}));
    assert!(matches!(Chess::bot(&mut s, "b"), Some(Action::DeclineDraw)));
    let json = serde_json::to_string(&s).unwrap();
    let next: State = serde_json::from_str(&couchlink_core::json_bot_step::<Chess>(&json, "b").unwrap().unwrap()).unwrap();
    assert!(next.draw_offer.is_none() && next.phase == Phase::Play);
}

#[test]
fn bot_takes_a_free_queen() {
    let mut s = from_fen("4k3/8/8/3q4/8/8/8/3RK3 w - - 0 1");
    assert_eq!(bot_move(&mut s), ("d1".into(), "d5".into()));
    // As Black too: the knight takes the hanging queen.
    let mut s = from_fen("4k3/8/2n5/8/3Q4/8/8/4K3 b - - 0 1");
    assert_eq!(bot_move(&mut s), ("c6".into(), "d4".into()));
}

#[test]
fn bot_mates_in_one() {
    let mut s = from_fen("6k1/5ppp/8/8/8/8/8/R5K1 w - - 0 1");
    assert_eq!(bot_move(&mut s), ("a1".into(), "a8".into()));
}

#[test]
fn bot_avoids_a_mate_in_one() {
    // Back rank: Re1 mates unless White makes room or covers e1. Nxa7 is bait.
    for seed in 0..8 {
        let mut s = from_fen("4r1k1/p4ppp/8/1N6/8/8/5PPP/6K1 w - - 0 1");
        s.rng = Rng::new(seed);
        let pid = s.turn_pid().to_string();
        let a = Chess::bot(&mut s, &pid).unwrap();
        Chess::action(&mut s, &pid, a);
        assert_eq!(s.log.len(), 1);
        for m in s.pos.legal() {
            let n = s.pos.make(m);
            assert!(!(n.in_check() && n.legal().is_empty()), "seed {seed}: {} allows mate", s.log[0].san);
        }
    }
}

#[test]
fn bot_promotes() {
    let mut s = from_fen("8/4P1k1/8/8/8/8/8/4K3 w - - 0 1");
    let pid = s.turn_pid().to_string();
    match Chess::bot(&mut s, &pid) {
        Some(Action::Move { from, to, promo }) => {
            assert_eq!((square_name(from).as_str(), square_name(to).as_str()), ("e7", "e8"));
            assert_eq!(promo.as_deref(), Some("q"));
        }
        other => panic!("{other:?}"),
    }
}
