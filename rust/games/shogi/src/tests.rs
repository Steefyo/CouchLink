use super::*;
use couchlink_core::{json_action, json_private_view, json_public_view, json_setup, players};
use serde_json::{json, Value};

fn act(s: &mut State, pid: &str, a: Value) {
    Shogi::action(s, pid, serde_json::from_value(a).unwrap());
}

/// Parses a square like "7g" (file 7, rank g).
fn at(name: &str) -> u8 {
    let b = name.as_bytes();
    let file = b[0] - b'0';
    let row = b[1] - b'a';
    row * 9 + (9 - file)
}

fn mv(s: &mut State, pid: &str, from: &str, to: &str) {
    act(s, pid, json!({"type": "move", "from": at(from), "to": at(to)}));
}

fn mvp(s: &mut State, pid: &str, from: &str, to: &str, promote: bool) {
    act(s, pid, json!({"type": "move", "from": at(from), "to": at(to), "promote": promote}));
}

fn drop(s: &mut State, pid: &str, piece: &str, to: &str) {
    act(s, pid, json!({"type": "drop", "piece": piece, "to": at(to)}));
}

fn fresh() -> State { Shogi::setup(&players(2), 42) }

/// A position from (square, letter) pairs; everything else empty.
fn custom(pieces: &[(&str, char)], hands: [Hand; 2], side: usize) -> Pos {
    let mut s = vec!['.'; 81];
    for &(q, c) in pieces {
        s[at(q) as usize] = c;
    }
    Pos::parse(&s.into_iter().collect::<String>(), hands, side)
}

/// Kings tucked out of the way of a piece on 5e.
fn with_kings(extra: &[(&str, char)], side: usize) -> Pos {
    let mut v = vec![("8i", 'K'), ("2a", 'k')];
    v.extend_from_slice(extra);
    custom(&v, [[0; 7]; 2], side)
}

fn targets(p: &Pos, from: &str) -> Vec<String> {
    let f = at(from);
    let mut v: Vec<String> = p.legal().into_iter().filter(|m| m.from == f).map(|m| square_name(m.to)).collect();
    v.sort();
    v.dedup();
    v
}

fn sorted(v: &[&str]) -> Vec<String> {
    let mut v: Vec<String> = v.iter().map(|s| s.to_string()).collect();
    v.sort();
    v
}

fn drops_of(p: &Pos, kind: u8) -> Vec<String> {
    let mut v: Vec<String> = p.legal().into_iter().filter(|m| m.is_drop() && m.drop == kind).map(|m| square_name(m.to)).collect();
    v.sort();
    v
}

fn state_with(pos: &Pos) -> State {
    let mut s = fresh();
    s.set_position(pos);
    s
}

fn hand(pairs: &[(u8, u8)]) -> Hand {
    let mut h = [0; 7];
    for &(k, n) in pairs {
        h[k as usize - 1] = n;
    }
    h
}

// ----------------------------------------------------------- the board

#[test]
fn notation_and_start() {
    assert_eq!(at("9a"), 0);
    assert_eq!(at("1i"), 80);
    assert_eq!(square_name(at("7g")), "7g");
    let s = fresh();
    assert_eq!(s.phase, Phase::Play);
    assert_eq!(s.order, vec!["a", "b"]);
    assert_eq!(s.turn, 0);
    assert_eq!(s.board, START);
    assert_eq!(s.board.chars().filter(|c| *c != '.').count(), 40);
    let p = s.pos();
    assert_eq!(p.b[at("5i") as usize], KING);
    assert_eq!(p.b[at("8h") as usize], BISHOP);
    assert_eq!(p.b[at("2h") as usize], ROOK);
    assert_eq!(p.b[at("2b") as usize], BISHOP | GOTE);
    assert_eq!(p.b[at("8b") as usize], ROOK | GOTE);
    assert_eq!(p.points(0), 27);
    assert_eq!(p.points(1), 27);
}

#[test]
fn perft_from_the_start() {
    let mut p = Pos::start();
    assert_eq!(p.perft(1), 30);
    assert_eq!(p.perft(2), 900);
    assert_eq!(p.perft(3), 25470);
    assert_eq!(p, Pos::start(), "make/unmake restores the position");
}

#[test]
fn every_piece_moves_as_it_should() {
    let cases: &[(char, &[&str])] = &[
        ('K', &["4d", "4e", "4f", "5d", "5f", "6d", "6e", "6f"]),
        ('G', &["4d", "5d", "6d", "4e", "6e", "5f"]),
        ('S', &["4d", "5d", "6d", "4f", "6f"]),
        ('N', &["4c", "6c"]),
        ('L', &["5a", "5b", "5c", "5d"]),
        ('P', &["5d"]),
        // Promoted pieces.
        ('T', &["4d", "5d", "6d", "4e", "6e", "5f"]),
        ('U', &["4d", "5d", "6d", "4e", "6e", "5f"]),
        ('M', &["4d", "5d", "6d", "4e", "6e", "5f"]),
        ('A', &["4d", "5d", "6d", "4e", "6e", "5f"]),
    ];
    for &(c, want) in cases {
        let p = with_kings(&[("5e", c)], 0);
        assert_eq!(targets(&p, "5e"), sorted(want), "{c}");
    }
    // Sliders on an open board.
    let rook = with_kings(&[("5e", 'R')], 0);
    assert_eq!(targets(&rook, "5e").len(), 16);
    let bishop = with_kings(&[("5e", 'B')], 0);
    assert_eq!(targets(&bishop, "5e").len(), 16);
    let dragon = with_kings(&[("5e", 'D')], 0);
    let t = targets(&dragon, "5e");
    assert_eq!(t.len(), 20);
    assert!(["4d", "6d", "4f", "6f"].iter().all(|q| t.contains(&q.to_string())), "dragon steps diagonally");
    let horse = with_kings(&[("5e", 'H')], 0);
    let t = targets(&horse, "5e");
    assert_eq!(t.len(), 20);
    assert!(["5d", "4e", "6e", "5f"].iter().all(|q| t.contains(&q.to_string())), "horse steps orthogonally");
    // Gote pieces mirror.
    let g = with_kings(&[("5e", 'g')], 1);
    assert_eq!(targets(&g, "5e"), sorted(&["4f", "5f", "6f", "4e", "6e", "5d"]));
    let s = with_kings(&[("5e", 's')], 1);
    assert_eq!(targets(&s, "5e"), sorted(&["4f", "5f", "6f", "4d", "6d"]));
    let n = with_kings(&[("5e", 'n')], 1);
    assert_eq!(targets(&n, "5e"), sorted(&["4g", "6g"]));
    let l = with_kings(&[("5e", 'l')], 1);
    assert_eq!(targets(&l, "5e"), sorted(&["5f", "5g", "5h", "5i"]));
    // Blocked and capturing sliders: a rook stops at its own piece and takes an enemy.
    let p = with_kings(&[("5e", 'R'), ("5c", 'P'), ("3e", 'p')], 0);
    let t = targets(&p, "5e");
    assert!(t.contains(&"5d".to_string()) && !t.contains(&"5c".to_string()) && !t.contains(&"5b".to_string()));
    assert!(t.contains(&"3e".to_string()) && !t.contains(&"2e".to_string()));
    // A knight jumps over pieces.
    let p = with_kings(&[("5e", 'N'), ("5d", 'p'), ("4d", 'p'), ("6d", 'p')], 0);
    assert_eq!(targets(&p, "5e"), sorted(&["4c", "6c"]));
}

#[test]
fn promotion_is_optional_or_forced() {
    let moves_to = |p: &Pos, from: &str, to: &str| -> Vec<bool> {
        let mut v: Vec<bool> = p.legal().into_iter().filter(|m| m.from == at(from) && m.to == at(to)).map(|m| m.promo).collect();
        v.sort();
        v
    };
    // Entering the zone: optional.
    let p = with_kings(&[("5d", 'S')], 0);
    assert_eq!(moves_to(&p, "5d", "5c"), vec![false, true]);
    // Leaving the zone: optional too.
    let p = with_kings(&[("5c", 'S')], 0);
    assert_eq!(moves_to(&p, "5c", "4d"), vec![false, true]);
    // Outside the zone: no promotion.
    let p = with_kings(&[("5e", 'S')], 0);
    assert_eq!(moves_to(&p, "5e", "5d"), vec![false]);
    // Pawn and lance to the last rank, knight to the last two: forced.
    let p = with_kings(&[("5b", 'P'), ("4c", 'L'), ("6d", 'N'), ("7c", 'N')], 0);
    assert_eq!(moves_to(&p, "5b", "5a"), vec![true]);
    assert_eq!(moves_to(&p, "4c", "4a"), vec![true]);
    assert_eq!(moves_to(&p, "4c", "4b"), vec![false, true]);
    assert_eq!(moves_to(&p, "6d", "7b"), vec![true]);
    assert_eq!(moves_to(&p, "7c", "8a"), vec![true]);
    let p = with_kings(&[("5e", 'N')], 0);
    assert_eq!(moves_to(&p, "5e", "4c"), vec![false, true]);
    // Gold, king and promoted pieces never promote.
    let p = with_kings(&[("5d", 'G'), ("3d", 'T')], 0);
    assert_eq!(moves_to(&p, "5d", "5c"), vec![false]);
    assert_eq!(moves_to(&p, "3d", "3c"), vec![false]);
    // Gote's zone is the bottom three ranks.
    let p = with_kings(&[("5f", 'p')], 1);
    assert_eq!(moves_to(&p, "5f", "5g"), vec![false, true]);

    // Through the game: a forced promotion must be asked for.
    let mut s = state_with(&with_kings(&[("5b", 'P')], 0));
    mvp(&mut s, "a", "5b", "5a", false);
    assert!(s.moves.is_empty(), "a pawn can't stay a pawn on the last rank");
    mvp(&mut s, "a", "5b", "5a", true);
    assert_eq!(s.moves.len(), 1);
    assert_eq!(s.board.as_bytes()[at("5a") as usize], b'T');
    assert!(s.moves[0].promote);
    // An optional one can be declined.
    let mut s = state_with(&with_kings(&[("5d", 'S')], 0));
    mv(&mut s, "a", "5d", "5c");
    assert_eq!(s.board.as_bytes()[at("5c") as usize], b'S');
    let mut s = state_with(&with_kings(&[("5d", 'S')], 0));
    mvp(&mut s, "a", "5d", "5c", true);
    assert_eq!(s.board.as_bytes()[at("5c") as usize], b'A');
    // A promotion outside the zone is refused.
    let mut s = state_with(&with_kings(&[("5e", 'S')], 0));
    mvp(&mut s, "a", "5e", "5d", true);
    assert!(s.moves.is_empty());
}

#[test]
fn captures_go_to_hand_unpromoted() {
    let mut s = state_with(&with_kings(&[("5e", 'R'), ("5c", 'd')], 0));
    mv(&mut s, "a", "5e", "5c"); // take the dragon (and promote? optional: no)
    assert_eq!(s.hands[0], hand(&[(ROOK, 1)]));
    assert_eq!(s.moves[0].captured, Some('d'));
    let v = Shogi::public_view(&s);
    assert_eq!(v.hands, ["R".to_string(), String::new()]);
    // A tokin comes back as a pawn.
    let mut s = state_with(&with_kings(&[("5e", 'G'), ("5d", 't')], 0));
    mv(&mut s, "a", "5e", "5d");
    assert_eq!(hand_string(&s.hands[0]), "P");
}

#[test]
fn drops_and_their_restrictions() {
    // A pawn in hand, a pawn already on file 5 (nifu), a tokin on file 3 (allowed).
    let p = custom(&[("5i", 'K'), ("5a", 'k'), ("5g", 'P'), ("3d", 'T')], [hand(&[(PAWN, 1), (LANCE, 1), (KNIGHT, 1), (GOLD, 1)]), [0; 7]], 0);
    let pawns = drops_of(&p, PAWN);
    assert!(!pawns.iter().any(|q| q.starts_with('5')), "nifu: no pawn on file 5");
    assert!(pawns.contains(&"3e".to_string()), "a tokin does not count as a pawn");
    assert!(!pawns.iter().any(|q| q.ends_with('a')), "no pawn on the last rank");
    assert!(!drops_of(&p, LANCE).iter().any(|q| q.ends_with('a')));
    assert!(!drops_of(&p, KNIGHT).iter().any(|q| q.ends_with('a') || q.ends_with('b')));
    assert!(drops_of(&p, KNIGHT).contains(&"1c".to_string()));
    let golds = drops_of(&p, GOLD);
    assert_eq!(golds.len(), 81 - 4, "a gold may go on any empty square");
    assert!(!golds.contains(&"5g".to_string()), "only on empty squares");

    // Through the game: the piece leaves the hand, an illegal drop changes nothing.
    let mut s = state_with(&p);
    drop(&mut s, "a", "P", "5e");
    drop(&mut s, "a", "N", "4b");
    drop(&mut s, "a", "R", "4e"); // not in hand
    drop(&mut s, "a", "K", "4e");
    drop(&mut s, "a", "PP", "4e");
    drop(&mut s, "a", "G", "5g"); // occupied
    assert!(s.moves.is_empty());
    drop(&mut s, "a", "N", "4c");
    assert_eq!(s.moves.len(), 1);
    assert_eq!(s.moves[0].from, None);
    assert_eq!(s.moves[0].piece, 'N');
    assert_eq!(s.board.as_bytes()[at("4c") as usize], b'N');
    assert_eq!(hand_string(&s.hands[0]), "GLP");
    // Gote drops with a lower-case letter too.
    let p = custom(&[("5i", 'K'), ("5a", 'k')], [[0; 7], hand(&[(SILVER, 1)])], 1);
    let mut s = state_with(&p);
    drop(&mut s, "b", "s", "5e");
    assert_eq!(s.board.as_bytes()[at("5e") as usize], b's');
    // Gote's dead squares are at the bottom.
    let p = custom(&[("5i", 'K'), ("5a", 'k')], [[0; 7], hand(&[(PAWN, 1), (KNIGHT, 1)])], 1);
    assert!(!drops_of(&p, PAWN).iter().any(|q| q.ends_with('i')));
    assert!(!drops_of(&p, KNIGHT).iter().any(|q| q.ends_with('i') || q.ends_with('h')));
}

#[test]
fn uchifuzume_a_pawn_drop_may_not_mate() {
    // Gote's king in the corner, boxed in by its own knight and silver; a
    // sente lance guards 1b. Dropping a pawn on 1b would mate: illegal.
    let boxed = [("1a", 'k'), ("2a", 'n'), ("2b", 's'), ("1c", 'L'), ("5i", 'K')];
    let p = custom(&boxed, [hand(&[(PAWN, 1), (GOLD, 1)]), [0; 7]], 0);
    assert!(!drops_of(&p, PAWN).contains(&"1b".to_string()), "pawn-drop mate");
    assert!(drops_of(&p, PAWN).contains(&"2c".to_string()));
    // Any other piece may drop for mate.
    assert!(drops_of(&p, GOLD).contains(&"1b".to_string()));
    let mut s = state_with(&p);
    drop(&mut s, "a", "P", "1b");
    assert!(s.moves.is_empty());
    drop(&mut s, "a", "G", "1b");
    assert_eq!(s.phase, Phase::Over);
    assert_eq!(s.reason, Some(Reason::Checkmate));
    assert_eq!(s.winner.as_deref(), Some("a"));

    // With 2b open the king can step away, so the pawn drop is a legal check.
    let open = [("1a", 'k'), ("2a", 'n'), ("1c", 'L'), ("5i", 'K')];
    let p = custom(&open, [hand(&[(PAWN, 1)]), [0; 7]], 0);
    assert!(drops_of(&p, PAWN).contains(&"1b".to_string()));
    let mut s = state_with(&p);
    drop(&mut s, "a", "P", "1b");
    assert_eq!(s.moves.len(), 1);
    assert!(s.moves[0].check);
    assert_eq!(s.phase, Phase::Play);
    // Unguarded, the king may simply take the pawn: legal as well.
    let p = custom(&[("1a", 'k'), ("2a", 'n'), ("2b", 's'), ("5i", 'K')], [hand(&[(PAWN, 1)]), [0; 7]], 0);
    assert!(drops_of(&p, PAWN).contains(&"1b".to_string()));
}

#[test]
fn no_move_may_leave_the_king_in_check() {
    // A gote rook pins Sente's silver to the king.
    let p = custom(&[("5i", 'K'), ("5g", 'S'), ("5a", 'r'), ("1a", 'k')], [[0; 7]; 2], 0);
    assert_eq!(targets(&p, "5g"), vec!["5f"], "a pinned silver may only move along the pin");
    // In check: every legal answer gets out of check, drops included.
    let p = custom(&[("5i", 'K'), ("5a", 'r'), ("1a", 'k')], [hand(&[(GOLD, 1)]), [0; 7]], 0);
    assert!(p.checked());
    let legal = p.legal();
    assert!(legal.iter().any(|m| m.is_drop() && m.to == at("5e")), "a drop can block");
    assert!(!legal.iter().any(|m| m.is_drop() && m.to == at("4e")), "a drop elsewhere does not help");
    for m in legal {
        let mut q = p.clone();
        q.make(m);
        assert!(!q.in_check(0), "{m:?} leaves the king in check");
    }
    // The king may not step next to an enemy lance's line or a knight's jump.
    let p = custom(&[("5i", 'K'), ("4a", 'l'), ("6f", 'n'), ("1a", 'k')], [[0; 7]; 2], 0);
    let t = targets(&p, "5i");
    assert!(!t.contains(&"4h".to_string()) && !t.contains(&"4i".to_string()), "lance file: {t:?}");
    assert!(!t.contains(&"5h".to_string()), "knight jump: {t:?}");
    assert!(t.contains(&"6h".to_string()));
}

#[test]
fn turn_order_and_illegal_actions() {
    let mut s = fresh();
    mv(&mut s, "b", "3c", "3d"); // gote first: out of turn
    mv(&mut s, "a", "7g", "7e"); // pawn two steps
    mv(&mut s, "zz", "7g", "7f"); // not seated
    act(&mut s, "a", json!({"type": "move", "from": 200, "to": 3}));
    drop(&mut s, "a", "P", "5e"); // nothing in hand
    assert!(s.moves.is_empty());
    assert_eq!(s.board, START);
    mv(&mut s, "a", "7g", "7f");
    assert_eq!(s.turn, 1);
    mv(&mut s, "a", "2g", "2f"); // sente again
    assert_eq!(s.moves.len(), 1);
    mv(&mut s, "b", "3c", "3d");
    assert_eq!(s.turn, 0);
    assert_eq!(s.last.as_ref().unwrap().by, "b");
    assert_eq!(s.last.as_ref().unwrap().seq, 2);
    // The bishops face each other: Sente takes, promoting, and has a bishop in hand.
    mvp(&mut s, "a", "8h", "2b", true);
    assert_eq!(s.moves[2].captured, Some('b'));
    assert_eq!(hand_string(&s.hands[0]), "B");
    assert_eq!(s.board.as_bytes()[at("2b") as usize], b'H');
    mv(&mut s, "b", "3a", "2b"); // silver takes the horse back
    assert_eq!(hand_string(&s.hands[1]), "B");
    // Sente drops the bishop.
    drop(&mut s, "a", "B", "4e");
    assert_eq!(s.moves.len(), 5);
    assert!(s.hands[0].iter().all(|&n| n == 0));
}

#[test]
fn checkmate_ends_the_game_and_buzzes() {
    // Head-on gold mate: the gold drops on 5b, guarded by the lance.
    let p = custom(&[("5a", 'k'), ("5d", 'L'), ("5i", 'K'), ("4a", 'n'), ("6a", 'n')], [hand(&[(GOLD, 1)]), [0; 7]], 0);
    let mut s = state_with(&p);
    drop(&mut s, "a", "G", "5b");
    assert!(s.last.as_ref().unwrap().mv.check);
    assert_eq!(s.phase, Phase::Over);
    assert_eq!(s.reason, Some(Reason::Checkmate));
    assert_eq!(s.winner.as_deref(), Some("a"));
    assert!(s.last.as_ref().unwrap().mate);
    assert_eq!(s.buzz["b"], 1);
    assert!(Shogi::public_view(&s).check);
    // Nothing moves after the end.
    let board = s.board.clone();
    mv(&mut s, "b", "5a", "4b");
    assert_eq!(s.board, board);
}

#[test]
fn check_buzzes_the_checked_phone() {
    let p = custom(&[("5a", 'k'), ("1e", 'R'), ("5i", 'K')], [[0; 7]; 2], 0);
    let mut s = state_with(&p);
    mv(&mut s, "a", "1e", "1a");
    assert!(s.moves[0].check);
    assert_eq!(s.phase, Phase::Play);
    assert_eq!(s.buzz["b"], 1);
    let me: Value = serde_json::to_value(Shogi::private_view(&s, "b")).unwrap();
    assert_eq!(me["buzz"], 1);
    assert_eq!(me["check"], true);
    assert!(!me["moves"].as_array().unwrap().is_empty());
}

#[test]
fn sennichite_is_a_draw() {
    let mut s = fresh();
    // Both golds step out and back: the start position comes round again.
    for i in 0..12 {
        let (pid, from, to) = match i % 4 {
            0 => ("a", "4i", "4h"),
            1 => ("b", "6a", "6b"),
            2 => ("a", "4h", "4i"),
            _ => ("b", "6b", "6a"),
        };
        assert_eq!(s.phase, Phase::Play, "still playing before move {i}");
        mv(&mut s, pid, from, to);
    }
    assert_eq!(s.moves.len(), 12);
    assert_eq!(s.phase, Phase::Over);
    assert_eq!(s.reason, Some(Reason::Repetition));
    assert_eq!(s.winner, None);
    assert_eq!(Shogi::public_view(&s).repeats, 4);
}

#[test]
fn perpetual_check_loses() {
    let p = custom(&[("5a", 'k'), ("9e", 'R'), ("5i", 'K')], [[0; 7]; 2], 0);
    let mut s = state_with(&p);
    let cycle = [("a", "9e", "9a"), ("b", "5a", "5b"), ("a", "9a", "9b"), ("b", "5b", "5a"), ("a", "9b", "9a")];
    mv(&mut s, cycle[0].0, cycle[0].1, cycle[0].2);
    for i in 0..12 {
        let (pid, from, to) = cycle[1 + i % 4];
        assert_eq!(s.phase, Phase::Play, "move {i}");
        mv(&mut s, pid, from, to);
    }
    assert_eq!(s.moves.len(), 13);
    assert!(s.moves.iter().filter(|m| m.side == 0).all(|m| m.check));
    assert_eq!(s.phase, Phase::Over);
    assert_eq!(s.reason, Some(Reason::Perpetual));
    assert_eq!(s.winner.as_deref(), Some("b"), "the checking side loses");
}

#[test]
fn sennichite_counts_hands() {
    // The same board with different hands is a different position.
    let a = custom(&[("5a", 'k'), ("5i", 'K')], [hand(&[(PAWN, 1)]), [0; 7]], 0);
    let b = custom(&[("5a", 'k'), ("5i", 'K')], [[0; 7], hand(&[(PAWN, 1)])], 0);
    assert_ne!(a.key(), b.key());
    let c = custom(&[("5a", 'k'), ("5i", 'K')], [hand(&[(PAWN, 1)]), [0; 7]], 1);
    assert_ne!(a.key(), c.key(), "side to move counts");
    assert!(a.key() < 1 << 53);
}

#[test]
fn impasse_by_points() {
    // Sente's king walks into the camp where Gote's king already is in its own.
    let rich = [hand(&[(ROOK, 2), (BISHOP, 2), (PAWN, 4)]), hand(&[(PAWN, 3)])];
    let p = custom(&[("5d", 'K'), ("5g", 'k')], rich, 0);
    let mut s = state_with(&p);
    assert_eq!(Shogi::public_view(&s).camp, [false, true]);
    mv(&mut s, "a", "5d", "5c");
    assert_eq!(s.phase, Phase::Over);
    assert_eq!(s.reason, Some(Reason::Impasse));
    assert_eq!(s.winner.as_deref(), Some("a"), "24 points against 3");
    assert_eq!(Shogi::public_view(&s).points, [24, 3]);

    // Both with 24 or more: a draw.
    let even = [hand(&[(ROOK, 2), (BISHOP, 2), (PAWN, 4)]), hand(&[(GOLD, 4), (SILVER, 4), (KNIGHT, 4), (LANCE, 4), (PAWN, 8)])];
    let mut s = state_with(&custom(&[("5d", 'K'), ("5g", 'k')], even, 0));
    mv(&mut s, "a", "5d", "5c");
    assert_eq!(s.reason, Some(Reason::Impasse));
    assert_eq!(s.winner, None);

    // Not while the side to move is in check: both kings are in camp, but
    // the rook checks; the count comes once Gote has stepped out of check.
    let p = custom(&[("5c", 'K'), ("1g", 'k'), ("2a", 'R')], rich, 0);
    let mut s = state_with(&p);
    mv(&mut s, "a", "2a", "1a");
    assert!(s.moves[0].check);
    assert_eq!(s.phase, Phase::Play);
    mv(&mut s, "b", "1g", "2h");
    assert_eq!(s.phase, Phase::Over);
    assert_eq!(s.reason, Some(Reason::Impasse));
    assert_eq!(s.winner.as_deref(), Some("a"));
}

#[test]
fn move_limit_is_a_draw() {
    let mut s = fresh();
    for i in 0..(MOVE_LIMIT - 1) {
        s.moves.push(Mv { side: (i % 2) as u8, from: Some(0), to: 0, piece: 'P', promote: false, captured: None, check: false });
    }
    mv(&mut s, "a", "7g", "7f");
    assert_eq!(s.phase, Phase::Over);
    assert_eq!(s.reason, Some(Reason::Limit));
    assert_eq!(s.winner, None);
}

#[test]
fn resign_labels_and_rematch() {
    let mut s = fresh();
    act(&mut s, "b", json!({"type": "labels", "style": "kanji"}));
    assert_eq!(s.labels, Labels::Kanji);
    act(&mut s, "zz", json!({"type": "labels", "style": "western"}));
    assert_eq!(s.labels, Labels::Kanji, "only seated players");
    mv(&mut s, "a", "7g", "7f");
    act(&mut s, "zz", json!({"type": "resign"}));
    assert_eq!(s.phase, Phase::Play);
    act(&mut s, "a", json!({"type": "rematch"}));
    assert_eq!(s.phase, Phase::Play, "no rematch mid-game");
    act(&mut s, "b", json!({"type": "resign"}));
    assert_eq!(s.phase, Phase::Over);
    assert_eq!(s.winner.as_deref(), Some("a"));
    assert_eq!(s.reason, Some(Reason::Resign));
    mv(&mut s, "b", "3c", "3d");
    assert_eq!(s.moves.len(), 1);

    act(&mut s, "zz", json!({"type": "rematch"}));
    assert_eq!(s.phase, Phase::Over);
    act(&mut s, "a", json!({"type": "rematch"}));
    assert_eq!(s.phase, Phase::Play);
    assert_eq!(s.order, vec!["b", "a"], "colours swap");
    assert_eq!(s.board, START);
    assert!(s.moves.is_empty());
    assert_eq!(s.seen.len(), 1);
    assert_eq!(s.round, 2);
    assert_eq!(s.labels, Labels::Kanji, "labels stay");
    assert!(matches!(Shogi::bot(&mut s, "b"), Some(_)), "b plays Sente now");
}

#[test]
fn views_and_spectators() {
    let s = fresh();
    let sente: Value = serde_json::to_value(Shogi::private_view(&s, "a")).unwrap();
    assert_eq!(sente["side"], "sente");
    assert_eq!(sente["my_turn"], true);
    assert_eq!(sente["moves"].as_array().unwrap().len(), 30);
    assert_eq!(sente["labels"], "western");
    let gote: Value = serde_json::to_value(Shogi::private_view(&s, "b")).unwrap();
    assert_eq!(gote["side"], "gote");
    assert_eq!(gote["my_turn"], false);
    assert!(gote["moves"].as_array().unwrap().is_empty());
    let spect: Value = serde_json::to_value(Shogi::private_view(&s, "zz")).unwrap();
    assert_eq!(spect["spectator"], true);
    assert!(spect.get("moves").is_none());
    assert_eq!(spect["board"], START);

    // Promotion modes and drops in the phone view.
    let p = with_kings(&[("5b", 'P'), ("4d", 'S'), ("6e", 'G')], 0);
    let mut s = state_with(&p);
    s.hands[0] = hand(&[(PAWN, 1)]);
    let v: Value = serde_json::to_value(Shogi::private_view(&s, "a")).unwrap();
    let moves = v["moves"].as_array().unwrap();
    let mode = |f: &str, t: &str| moves.iter().find(|m| m[0] == at(f) && m[1] == at(t)).map(|m| m[2].as_u64().unwrap());
    assert_eq!(mode("5b", "5a"), Some(2));
    assert_eq!(mode("4d", "4c"), Some(1));
    assert_eq!(mode("6e", "6d"), Some(0));
    let pawn_drops = v["drops"]["P"].as_array().unwrap();
    assert!(!pawn_drops.iter().any(|x| x.as_u64().unwrap() % 9 == 4), "nifu on file 5");
    assert!(!pawn_drops.is_empty());
}

#[test]
fn public_view_holds_only_the_table() {
    let mut s = fresh();
    mv(&mut s, "a", "7g", "7f");
    let v = serde_json::to_value(Shogi::public_view(&s)).unwrap();
    let obj = v.as_object().unwrap();
    for k in ["moves", "drops", "rng", "buzz", "me", "side", "seen", "my_turn"] {
        assert!(!obj.contains_key(k), "public view leaks {k}");
    }
    assert_eq!(v["turn"], "b");
    assert_eq!(v["sente"], "a");
    assert_eq!(v["last"]["from"], at("7g"));
    assert_eq!(v["last"]["piece"], "P");
    assert_eq!(v["ply"], 1);
    // The phone view is the public table plus its own extras, nothing else.
    let me = serde_json::to_value(Shogi::private_view(&s, "b")).unwrap();
    for (k, x) in obj {
        assert_eq!(&me[k], x, "{k} differs on the phone");
    }
    let extra: Vec<&String> = me.as_object().unwrap().keys().filter(|k| !obj.contains_key(*k)).collect();
    let mut extra: Vec<&str> = extra.iter().map(|s| s.as_str()).collect();
    extra.sort();
    assert_eq!(extra, vec!["buzz", "drops", "me", "moves", "my_turn", "opp", "side"]);
}

#[test]
fn json_bridge_round_trip() {
    let st = json_setup::<Shogi>(r#"[{"pid":"a","name":"A","color":"blue"},{"pid":"b"}]"#, 9).unwrap();
    let st = json_action::<Shogi>(&st, "a", &format!(r#"{{"type":"move","from":{},"to":{}}}"#, at("7g"), at("7f"))).unwrap();
    assert!(json_action::<Shogi>(&st, "a", r#"{"type":"nonsense"}"#).is_err());
    let back: State = serde_json::from_str(&st).unwrap();
    assert_eq!(serde_json::to_string(&back).unwrap(), st);
    let pv: Value = serde_json::from_str(&json_public_view::<Shogi>(&st).unwrap()).unwrap();
    assert_eq!(pv["turn"], "b");
    assert_eq!(pv["recent"].as_array().unwrap().len(), 1);
    let me: Value = serde_json::from_str(&json_private_view::<Shogi>(&st, "b").unwrap()).unwrap();
    assert_eq!(me["my_turn"], true);
    assert_eq!(me["moves"].as_array().unwrap().len(), 30);
    // Keys survive a trip through a JavaScript number.
    for seen in &back.seen {
        assert_eq!(seen.key as f64 as u64, seen.key);
    }
}

#[test]
fn random_games_stay_consistent() {
    let mut rng = Rng::new(5);
    let mut over = 0;
    for g in 0..12 {
        let mut s = Shogi::setup(&players(2), g);
        for _ in 0..500 {
            if s.phase == Phase::Over {
                break;
            }
            let pid = s.order[s.turn].clone();
            let v = Shogi::private_view(&s, &pid).mine.unwrap();
            let total = v.moves.len() + v.drops.values().map(|d| d.len()).sum::<usize>();
            assert!(total > 0);
            let n = s.moves.len();
            // Prefer captures and drops so material changes hands.
            let caps: Vec<_> = v.moves.iter().filter(|m| s.board.as_bytes()[m[1] as usize] != b'.').collect();
            if !v.drops.is_empty() && (v.moves.is_empty() || rng.chance(0.3)) {
                let (k, sqs) = v.drops.iter().nth(rng.below(v.drops.len())).unwrap();
                act(&mut s, &pid, json!({"type": "drop", "piece": k, "to": sqs[rng.below(sqs.len())]}));
            } else {
                let m = if !caps.is_empty() && rng.chance(0.7) { *caps[rng.below(caps.len())] } else { v.moves[rng.below(v.moves.len())] };
                let promote = m[2] == 2 || (m[2] == 1 && rng.chance(0.7));
                act(&mut s, &pid, json!({"type": "move", "from": m[0], "to": m[1], "promote": promote}));
            }
            assert_eq!(s.moves.len(), n + 1, "a listed move is legal");
            // Both kings stay, and the 40 pieces are all accounted for.
            assert_eq!(s.board.matches('K').count(), 1);
            assert_eq!(s.board.matches('k').count(), 1);
            let on_board = s.board.chars().filter(|c| *c != '.').count();
            let in_hand: u8 = s.hands.iter().flatten().sum();
            assert_eq!(on_board + in_hand as usize, 40);
            // No two unpromoted pawns of a side on one file.
            for (c, side) in [('P', 0), ('p', 1)] {
                let mut files = [0; 9];
                for (i, ch) in s.board.chars().enumerate() {
                    if ch == c {
                        files[i % 9] += 1;
                    }
                }
                assert!(files.iter().all(|&n| n <= 1), "nifu for side {side}");
            }
        }
        if s.phase == Phase::Over {
            over += 1;
        }
    }
    assert!(over > 0, "some random games end");
}

// ---------------------------------------------------------------- bots

/// Plays like the main screen: each tick, the first seat whose bot acts moves the game on.
fn tv_playout(s: &mut State, max: usize) -> usize {
    let pids = s.order.clone();
    let mut steps = 0;
    while steps < max {
        let json = serde_json::to_string(&*s).unwrap();
        let Some(next) = pids.iter().find_map(|p| couchlink_core::json_bot_step::<Shogi>(&json, p).unwrap()) else {
            break;
        };
        *s = serde_json::from_str(&next).unwrap();
        steps += 1;
    }
    steps
}

fn bot_move(s: &mut State) -> Action {
    let pid = s.order[s.turn].clone();
    Shogi::bot(s, &pid).expect("a bot move")
}

#[test]
fn bots_play_whole_games() {
    let mut reasons = vec![];
    for seed in 0..3 {
        let mut s = Shogi::setup(&players(2), seed);
        let steps = tv_playout(&mut s, MOVE_LIMIT + 10);
        // The playout stops early if a bot's action changed nothing.
        assert_eq!(s.phase, Phase::Over, "seed {seed} after {steps} steps");
        assert_eq!(steps, s.moves.len());
        reasons.push(s.reason.unwrap());
        let pids = s.order.clone();
        assert!(pids.iter().all(|p| Shogi::bot(&mut s, p).is_none()), "humans pick the rematch");
    }
    assert!(reasons.contains(&Reason::Checkmate), "bots mate each other: {reasons:?}");
    // The core's playout only ever sees actions that change the state.
    let mut s = Shogi::setup(&players(2), 9);
    let pids = s.order.clone();
    let steps = couchlink_core::bot_playout::<Shogi>(&mut s, &pids, 60);
    assert_eq!(steps, s.moves.len());
    assert!(steps == 60 || s.phase == Phase::Over);
}

#[test]
fn bot_waits_for_its_turn() {
    let mut s = fresh();
    let json = serde_json::to_string(&s).unwrap();
    assert!(couchlink_core::json_bot_step::<Shogi>(&json, "b").unwrap().is_none());
    assert!(couchlink_core::json_bot_step::<Shogi>(&json, "zz").unwrap().is_none());
    assert!(matches!(Shogi::bot(&mut s, "a"), Some(Action::Move { .. })));
}

#[test]
fn bot_takes_a_free_rook() {
    let p = custom(&[("5i", 'K'), ("5e", 'B'), ("5a", 'k'), ("2b", 'r'), ("9c", 'p')], [[0; 7]; 2], 0);
    let mut s = state_with(&p);
    match bot_move(&mut s) {
        Action::Move { from, to, .. } => assert_eq!((square_name(from), square_name(to)), ("5e".into(), "2b".into())),
        a => panic!("expected the capture, got {a:?}"),
    }
}

#[test]
fn bot_mates_with_a_drop() {
    let p = custom(&[("5a", 'k'), ("5d", 'L'), ("5i", 'K'), ("4a", 'n'), ("6a", 'n'), ("1c", 'p')], [hand(&[(GOLD, 1), (PAWN, 1)]), [0; 7]], 0);
    for seed in 0..4 {
        let mut s = state_with(&p);
        s.rng = Rng::new(seed);
        let a = bot_move(&mut s);
        Shogi::action(&mut s, "a", a);
        assert_eq!(s.reason, Some(Reason::Checkmate), "seed {seed}: {:?}", s.moves);
    }
}

#[test]
fn bot_avoids_a_mate_in_one() {
    // Gote threatens G*5h mate (the gold guarded by the silver on 5g); the
    // pawn on 9c is bait for Sente's rook.
    let p = custom(
        &[("5i", 'K'), ("4i", 'N'), ("6i", 'N'), ("5g", 's'), ("1a", 'k'), ("9d", 'R'), ("9c", 'p')],
        [[0; 7], hand(&[(GOLD, 1)])],
        0,
    );
    for seed in 0..6 {
        let mut s = state_with(&p);
        s.rng = Rng::new(seed);
        let a = bot_move(&mut s);
        Shogi::action(&mut s, "a", a);
        assert_eq!(s.moves.len(), 1);
        let mut pos = s.pos();
        for m in pos.legal() {
            let cap = pos.make(m);
            assert!(!(pos.checked() && pos.legal().is_empty()), "seed {seed}: {:?} allows mate by {m:?}", s.moves[0]);
            pos.unmake(m, cap);
        }
    }
}

#[test]
fn bot_promotes_and_drops_sensibly() {
    // A pawn on 3d with nothing in its way: pushing it promotes.
    let p = custom(&[("5i", 'K'), ("1a", 'k'), ("1c", 'p'), ("3d", 'P'), ("9g", 'P')], [[0; 7]; 2], 0);
    let mut s = state_with(&p);
    if let Action::Move { from, to, promote } = bot_move(&mut s) {
        if from == at("3d") && to == at("3c") {
            assert!(promote, "a pawn entering the camp promotes");
        }
    }
    // Every bot action in a game with pieces in hand is accepted.
    let mut s = fresh();
    let pids = s.order.clone();
    let steps = couchlink_core::bot_playout::<Shogi>(&mut s, &pids, 80);
    assert_eq!(steps, s.moves.len());
}

/// `cargo test --release -p couchlink-shogi -- --ignored --nocapture`: how
/// long bot calls take and how bot games end.
#[test]
#[ignore]
fn bot_timing() {
    for seed in 0..6 {
        let mut s = Shogi::setup(&players(2), seed);
        let mut worst = 0f64;
        let mut total = 0f64;
        let mut n = 0;
        while s.phase == Phase::Play {
            let pid = s.order[s.turn].clone();
            let t = std::time::Instant::now();
            let a = Shogi::bot(&mut s, &pid).unwrap();
            let ms = t.elapsed().as_secs_f64() * 1000.0;
            worst = worst.max(ms);
            total += ms;
            n += 1;
            Shogi::action(&mut s, &pid, a);
        }
        println!("seed {seed}: {:?} winner {:?} after {} moves; avg {:.1} ms, worst {:.1} ms", s.reason, s.winner, s.moves.len(), total / n as f64, worst);
    }
}
