use super::*;
use couchlink_core::{bot_playout, json_action, json_bot_step, json_public_view, players};

fn new_game(n: usize, seed: u64) -> State {
    Scrabble::setup(&players(n), seed)
}

fn act(s: &mut State, pid: &str, a: Action) {
    Scrabble::action(s, pid, a)
}

/// Puts words on the board: (row, col, horizontal, word); lowercase = blank.
fn board_with(words: &[(usize, usize, bool, &str)]) -> String {
    let mut g = [b'.'; CELLS];
    for &(r, c, h, w) in words {
        for (j, b) in w.bytes().enumerate() {
            let k = if h { r * N + c + j } else { (r + j) * N + c };
            g[k] = b;
        }
    }
    g.iter().map(|&b| b as char).collect()
}

fn rack(s: &str) -> Vec<u8> {
    s.bytes().collect()
}

/// Places a word from the rack (the rack must hold its letters in order).
fn line(r: usize, c: usize, h: bool, n: usize) -> Vec<Place> {
    (0..n).map(|j| Place { i: j, r: if h { r } else { r + j }, c: if h { c + j } else { c }, l: None }).collect()
}

fn grid_of(b: &str) -> [u8; CELLS] {
    let mut g = [b'.'; CELLS];
    for (i, x) in b.bytes().enumerate() { g[i] = x; }
    g
}

/// A two-player state with chosen racks and board, a's turn.
fn fixed(board: &str, ra: &str, rb: &str) -> State {
    let mut s = new_game(2, 1);
    s.board = board.into();
    s.seats[0].rack = rack(ra);
    s.seats[1].rack = rack(rb);
    s
}

// ------------------------------------------------------------- tiles, board

#[test]
fn hundred_tiles_with_standard_counts_and_values() {
    let bag = full_bag();
    assert_eq!(bag.len(), 100);
    assert_eq!(bag.iter().filter(|&&t| t == BLANK).count(), 2);
    assert_eq!(bag.iter().filter(|&&t| t == b'E').count(), 12);
    assert_eq!(bag.iter().filter(|&&t| t == b'A').count(), 9);
    assert_eq!(bag.iter().filter(|&&t| t == b'Q').count(), 1);
    assert_eq!(value(b'Q'), 10);
    assert_eq!(value(b'Z'), 10);
    assert_eq!(value(b'X'), 8);
    assert_eq!(value(b'K'), 5);
    assert_eq!(value(b'E'), 1);
    assert_eq!(value(BLANK), 0);
    let total: i32 = bag.iter().map(|&t| value(t)).sum();
    assert_eq!(total, 187);
}

#[test]
fn deal_gives_seven_each_and_keeps_the_rest_in_the_bag() {
    let s = new_game(4, 9);
    for seat in &s.seats { assert_eq!(seat.rack.len(), 7); }
    assert_eq!(s.bag.len(), 100 - 28);
    let t = new_game(4, 10);
    assert_ne!(s.bag, t.bag, "the bag is shuffled by the seed");
}

#[test]
fn premium_layout_is_standard() {
    let p = premium_string();
    let count = |d: char| p.chars().filter(|&x| x == d).count();
    assert_eq!(count('4'), 8, "triple words");
    assert_eq!(count('3'), 17, "double words incl. the centre");
    assert_eq!(count('2'), 12, "triple letters");
    assert_eq!(count('1'), 24, "double letters");
    assert_eq!(premium(0, 0), 4);
    assert_eq!(premium(7, 7), 3);
    assert_eq!(premium(1, 5), 2);
    assert_eq!(premium(0, 3), 1);
    assert_eq!(premium(14, 11), 1);
    assert_eq!(premium(13, 13), 3);
    assert_eq!(premium(7, 14), 4);
    for r in 0..N { for c in 0..N { assert_eq!(premium(r, c), premium(c, r)); } }
}

#[test]
fn word_list_is_big_and_has_the_two_letter_words() {
    assert!(words().len() >= 10_000, "{} words", words().len());
    for w in ["qi", "za", "xu", "jo", "ox", "aa", "ok", "ew"] { assert!(is_word(w), "{w}"); }
    assert!(is_word("RAVEN"));
    assert!(!is_word("zorp"));
    assert!(words().iter().all(|w| (2..=15).contains(&w.len())));
}

// ---------------------------------------------------------------- legality

#[test]
fn first_word_must_cover_the_centre_and_have_two_letters() {
    let g = [b'.'; CELLS];
    let r = rack("HANDXYZ");
    assert_eq!(evaluate(&g, &r, &line(0, 0, true, 4)).unwrap_err(), ERR_CENTRE);
    assert_eq!(evaluate(&g, &r, &line(7, 7, true, 1)).unwrap_err(), ERR_SHORT);
    let e = evaluate(&g, &r, &line(7, 4, true, 4)).unwrap();
    assert_eq!(e.words[0].word, "HAND");
    // H A N D on 7,4..7,7: centre is a double word.
    assert_eq!(e.score, (4 + 1 + 1 + 2) * 2);
}

#[test]
fn tiles_must_be_in_one_line_without_gaps_and_connected() {
    let b = grid_of(&board_with(&[(7, 5, true, "HAND")]));
    let r = rack("CATSXYZ");
    let diag = vec![Place { i: 0, r: 8, c: 5, l: None }, Place { i: 1, r: 9, c: 6, l: None }];
    assert_eq!(evaluate(&b, &r, &diag).unwrap_err(), ERR_LINE);
    let gap = vec![Place { i: 0, r: 0, c: 0, l: None }, Place { i: 1, r: 0, c: 2, l: None }];
    assert_eq!(evaluate(&b, &r, &gap).unwrap_err(), ERR_GAP);
    assert_eq!(evaluate(&b, &r, &line(0, 0, true, 3)).unwrap_err(), ERR_CONNECT);
    let taken = vec![Place { i: 0, r: 7, c: 5, l: None }];
    assert_eq!(evaluate(&b, &r, &taken).unwrap_err(), ERR_SQUARE);
    let twice = vec![Place { i: 0, r: 8, c: 5, l: None }, Place { i: 0, r: 8, c: 6, l: None }];
    assert_eq!(evaluate(&b, &r, &twice).unwrap_err(), ERR_RACK);
    // A gap filled by a board tile is fine: C _ T around the A of HAND.
    let through = vec![Place { i: 0, r: 6, c: 6, l: None }, Place { i: 2, r: 8, c: 6, l: None }];
    let e = evaluate(&b, &r, &through).unwrap();
    assert_eq!(e.words[0].word, "CAT");
}

#[test]
fn illegal_play_changes_nothing() {
    let mut s = fixed(&".".repeat(CELLS), "HANDXYZ", "AEIOUST");
    let before = serde_json::to_string(&s).unwrap();
    act(&mut s, "a", Action::Play { tiles: line(0, 0, true, 4) });
    act(&mut s, "b", Action::Play { tiles: line(7, 4, true, 4) }); // not b's turn
    act(&mut s, "a", Action::Vote { accept: true });
    act(&mut s, "a", Action::Rematch);
    assert_eq!(serde_json::to_string(&s).unwrap(), before);
}

// ----------------------------------------------------------------- scoring

#[test]
fn cross_words_and_premiums_only_count_for_new_tiles() {
    // HAND across row 7 from col 4 (centre DW already used).
    let b = grid_of(&board_with(&[(7, 4, true, "HAND")]));
    // Play "AS" down from (7,7)? D is there. Play S under D at (8,7): forms "DS"? not a word.
    // Instead play "ANT" down through A of HAND: A at (7,5); place N (8,5), T (9,5).
    let r = rack("NTXXXXX");
    let tiles = vec![Place { i: 0, r: 8, c: 5, l: None }, Place { i: 1, r: 9, c: 5, l: None }];
    let e = evaluate(&b, &r, &tiles).unwrap();
    assert_eq!(e.words.len(), 1);
    assert_eq!(e.words[0].word, "ANT");
    // (8,5) and (9,5) are plain squares... (9,5) is a triple letter: T 1*3.
    assert_eq!(premium(9, 5), 2);
    assert_eq!(e.score, 1 + 1 + 3);
}

#[test]
fn a_parallel_play_scores_every_cross_word() {
    // AT at row 7, cols 7-8. Play "TO" at row 8 cols 7-8 is not good; use
    // "ON" under "AT"? AO no. Board: "HE" at (7,7). Play "AX" below: forms HA, EX, AX.
    let b = grid_of(&board_with(&[(7, 7, true, "HE")]));
    let r = rack("AXQQQQQ");
    let tiles = vec![Place { i: 0, r: 8, c: 7, l: None }, Place { i: 1, r: 8, c: 8, l: None }];
    let e = evaluate(&b, &r, &tiles).unwrap();
    let names: Vec<&str> = e.words.iter().map(|w| w.word.as_str()).collect();
    assert_eq!(names, vec!["AX", "HA", "EX"]);
    // (8,8) is a double letter: X counts 16 wherever it is new.
    assert_eq!(premium(8, 8), 1);
    assert_eq!(e.words[0].score, 1 + 16);
    assert_eq!(e.words[1].score, 4 + 1);
    assert_eq!(e.words[2].score, 1 + 16);
    assert_eq!(e.score, 17 + 5 + 17);
    assert!(e.all_known());
}

#[test]
fn blanks_score_zero_and_need_a_letter() {
    let g = [b'.'; CELLS];
    let r = rack("?AT");
    let mut t = line(7, 6, true, 3);
    assert_eq!(evaluate(&g, &r, &t).unwrap_err(), ERR_BLANK);
    t[0].l = Some("c".into());
    let e = evaluate(&g, &r, &t).unwrap();
    assert_eq!(e.words[0].word, "CAT");
    assert!(e.cells[0].blank);
    assert_eq!(e.score, (0 + 1 + 1) * 2);
}

#[test]
fn bingo_adds_fifty() {
    let g = [b'.'; CELLS];
    let r = rack("PLAYERS");
    let e = evaluate(&g, &r, &line(7, 1, true, 7)).unwrap();
    assert!(e.bingo);
    // P L A Y E R S from (7,1): (7,3) DL on A, (7,7) DW on S.
    assert_eq!(e.score, (3 + 1 + 2 + 4 + 1 + 1 + 1) * 2 + 50);
}

#[test]
fn triple_word_square_triples_the_word() {
    // TOY down col 0 from row 0? It must connect: board "TO" at (1,0)? Build:
    // O at (1,0) on the board; play T at (0,0) TW and Y at (2,0).
    let b = grid_of(&board_with(&[(1, 0, true, "OX")]));
    let r = rack("TYZZZZZ");
    let tiles = vec![Place { i: 0, r: 0, c: 0, l: None }, Place { i: 1, r: 2, c: 0, l: None }];
    let e = evaluate(&b, &r, &tiles).unwrap();
    assert_eq!(e.words[0].word, "TOY");
    assert_eq!(e.score, (1 + 1 + 4) * 3);
}

// ---------------------------------------------------------- turns and flow

#[test]
fn a_play_scores_refills_and_passes_the_turn() {
    let mut s = fixed(&".".repeat(CELLS), "RAVENXY", "AEIOUST");
    let bag = s.bag.len();
    act(&mut s, "a", Action::Play { tiles: line(7, 3, true, 5) });
    assert_eq!(s.board.chars().filter(|&c| c != '.').count(), 5);
    assert_eq!(s.seats[0].rack.len(), 7);
    assert_eq!(s.bag.len(), bag - 5);
    assert!(s.seats[0].score > 0);
    assert_eq!(s.turn, 1);
    assert_eq!(s.last.as_ref().unwrap().eval.words[0].word, "RAVEN");
    assert_eq!(s.log.last().unwrap().kind, Kind::Play);
}

#[test]
fn exchange_needs_seven_in_the_bag() {
    let mut s = fixed(&".".repeat(CELLS), "QQQQQQQ", "AEIOUST");
    let bag = s.bag.len();
    act(&mut s, "a", Action::Exchange { idx: vec![0, 1, 2] });
    assert_eq!(s.turn, 1);
    assert_eq!(s.bag.len(), bag);
    assert_eq!(s.seats[0].rack.len(), 7);
    assert_eq!(s.scoreless, 1);
    // b cannot exchange with only 6 left.
    s.bag.truncate(6);
    let before = serde_json::to_string(&s).unwrap();
    act(&mut s, "b", Action::Exchange { idx: vec![0] });
    assert_eq!(serde_json::to_string(&s).unwrap(), before);
    act(&mut s, "b", Action::Pass);
    assert_eq!(s.turn, 0);
    assert_eq!(s.scoreless, 2);
}

#[test]
fn six_scoreless_turns_end_the_game_and_subtract_racks() {
    let mut s = fixed(&".".repeat(CELLS), "QAAAAAA", "ZEEEEEE");
    s.seats[0].score = 30;
    s.seats[1].score = 20;
    for i in 0..6 {
        let p = if i % 2 == 0 { "a" } else { "b" };
        assert_eq!(s.phase, Phase::Play);
        act(&mut s, p, Action::Pass);
    }
    assert_eq!(s.phase, Phase::Over);
    let end = s.end.as_ref().unwrap();
    assert_eq!(end.reason, EndReason::Scoreless);
    assert_eq!(s.seats[0].score, 30 - 16);
    assert_eq!(s.seats[1].score, 20 - 16);
    assert_eq!(s.winners, vec!["a".to_string()]);
}

#[test]
fn going_out_with_an_empty_bag_collects_the_other_racks() {
    let mut s = fixed(&board_with(&[(7, 5, true, "HAND")]), "AT", "QZ");
    s.bag.clear();
    // A T down from the A of HAND: A(7,6) is on the board; place T at (8,6)? "AT".
    let tiles = vec![Place { i: 1, r: 8, c: 6, l: None }];
    let e = evaluate(&s.grid(), &s.seats[0].rack, &tiles).unwrap();
    assert_eq!(e.words[0].word, "AT");
    act(&mut s, "a", Action::Play { tiles });
    assert_eq!(s.phase, Phase::Play, "one tile still on the rack");
    act(&mut s, "b", Action::Pass);
    // a plays its last tile: A next to... put A at (6,5) above H: "AH".
    let tiles = vec![Place { i: 0, r: 6, c: 5, l: None }];
    let before = s.seats[0].score;
    let e = evaluate(&s.grid(), &s.seats[0].rack, &tiles).unwrap();
    act(&mut s, "a", Action::Play { tiles });
    assert_eq!(s.phase, Phase::Over);
    let end = s.end.as_ref().unwrap();
    assert_eq!(end.reason, EndReason::Out);
    assert_eq!(end.out.as_deref(), Some("a"));
    assert_eq!(s.seats[0].score, before + e.score + 20);
    assert_eq!(s.seats[1].score, -20);
}

#[test]
fn unknown_word_goes_to_a_vote_and_majority_accepts() {
    let mut s = new_game(3, 4);
    s.seats[0].rack = rack("ZORPAAA");
    let tiles = line(7, 5, true, 4);
    act(&mut s, "a", Action::Play { tiles: tiles.clone() });
    assert_eq!(s.phase, Phase::Vote);
    assert_eq!(s.board, ".".repeat(CELLS), "nothing placed while the table votes");
    let pv = Scrabble::private_view(&s, "b");
    assert!(pv.can_vote);
    assert!(!Scrabble::private_view(&s, "a").can_vote);
    act(&mut s, "a", Action::Vote { accept: true }); // the player cannot vote
    act(&mut s, "b", Action::Vote { accept: true });
    assert_eq!(s.phase, Phase::Vote, "one of two is not a majority yet");
    act(&mut s, "c", Action::Vote { accept: true });
    assert_eq!(s.phase, Phase::Play);
    assert_eq!(s.turn, 1);
    assert!(s.board.contains("ZORP"));
    assert!(s.log.last().unwrap().voted);
}

#[test]
fn rejected_play_returns_the_tiles_and_loses_the_turn() {
    let mut s = new_game(2, 4);
    s.seats[0].rack = rack("ZORPAAA");
    let buzz = s.seats[0].buzz;
    act(&mut s, "a", Action::Play { tiles: line(7, 5, true, 4) });
    act(&mut s, "b", Action::Vote { accept: false });
    assert_eq!(s.phase, Phase::Play);
    assert_eq!(s.turn, 1);
    assert_eq!(s.seats[0].rack, rack("ZORPAAA"));
    assert_eq!(s.seats[0].score, 0);
    assert_eq!(s.seats[0].buzz, buzz + 1);
    assert_eq!(s.board, ".".repeat(CELLS));
    assert_eq!(s.scoreless, 1);
    assert_eq!(s.log.last().unwrap().kind, Kind::Rejected);
}

#[test]
fn a_tied_vote_rejects() {
    let mut s = new_game(3, 4);
    s.seats[0].rack = rack("ZORPAAA");
    act(&mut s, "a", Action::Play { tiles: line(7, 5, true, 4) });
    act(&mut s, "b", Action::Vote { accept: true });
    act(&mut s, "c", Action::Vote { accept: false });
    assert_eq!(s.phase, Phase::Play);
    assert_eq!(s.log.last().unwrap().kind, Kind::Rejected);
}

#[test]
fn preview_reports_the_score_and_errors_privately() {
    let mut s = fixed(&".".repeat(CELLS), "RAVENXY", "AEIOUST");
    act(&mut s, "a", Action::Preview { tiles: line(7, 3, true, 5) });
    let v = Scrabble::private_view(&s, "a");
    let p = v.preview.unwrap();
    let e = p.eval.unwrap();
    assert_eq!(e.words[0].word, "RAVEN");
    assert_eq!(e.score, evaluate(&s.grid(), &s.seats[0].rack, &line(7, 3, true, 5)).unwrap().score);
    assert!(Scrabble::private_view(&s, "b").preview.is_none());
    assert!(Scrabble::public_view(&s).placing);
    act(&mut s, "a", Action::Preview { tiles: line(0, 0, true, 2) });
    let p = Scrabble::private_view(&s, "a").preview.unwrap();
    assert_eq!(p.error.as_deref(), Some(ERR_CENTRE));
}

#[test]
fn rematch_deals_a_fresh_game_and_rotates_the_start() {
    let mut s = new_game(3, 2);
    for _ in 0..6 {
        let p = s.seats[s.turn].pid.clone();
        act(&mut s, &p, Action::Pass);
    }
    assert_eq!(s.phase, Phase::Over);
    act(&mut s, "b", Action::Rematch);
    assert_eq!(s.phase, Phase::Play);
    assert_eq!(s.order, vec!["b", "c", "a"]);
    assert_eq!(s.seats[0].pid, "b");
    assert_eq!(s.bag.len(), 100 - 21);
    assert!(s.seats.iter().all(|x| x.score == 0 && x.rack.len() == 7));
    assert_eq!(s.round, 2);
}

// --------------------------------------------------------------------- bot

#[test]
fn generator_finds_only_legal_known_plays() {
    let b = grid_of(&board_with(&[(7, 4, true, "HAND"), (8, 7, false, "OG")]));
    let r = rack("RETAINS");
    let moves = all_moves(&b, &r);
    assert!(moves.len() > 50, "{} moves", moves.len());
    for m in &moves {
        let e = evaluate(&b, &r, &m.tiles).expect("legal");
        assert!(e.all_known(), "{:?}", e.words);
        assert_eq!(e.score, m.score);
    }
}

#[test]
fn bot_finds_the_best_play_in_a_small_position() {
    // Rack Q I and junk; QI on a triple letter beats everything else.
    let b = grid_of(&board_with(&[(7, 6, true, "AT")]));
    let r = rack("QI");
    let moves = all_moves(&b, &r);
    let best = moves.iter().max_by_key(|m| m.score).unwrap();
    // Brute force: every placement of one or two rack tiles.
    let mut brute = 0;
    for k1 in 0..CELLS {
        for i1 in 0..2 {
            let one = vec![Place { i: i1, r: k1 / N, c: k1 % N, l: None }];
            if let Ok(e) = evaluate(&b, &r, &one) { if e.all_known() { brute = brute.max(e.score); } }
            for k2 in 0..CELLS {
                let two = vec![one[0].clone(), Place { i: 1 - i1, r: k2 / N, c: k2 % N, l: None }];
                if let Ok(e) = evaluate(&b, &r, &two) { if e.all_known() { brute = brute.max(e.score); } }
            }
        }
    }
    assert_eq!(best.score, brute);
    assert!(best.score >= 11);

    // The strong setting picks it most of the time.
    let mut hits = 0;
    for seed in 0..20 {
        let mut ms = moves.clone();
        let i = bot::choose(&mut ms, 0, &mut Rng::new(seed)).unwrap();
        if ms[i].score == brute { hits += 1; }
    }
    assert!(hits >= 12, "{hits} of 20");
}

#[test]
fn bot_uses_a_blank_for_a_bingo() {
    let g = [b'.'; CELLS];
    let r = rack("PLAYER?");
    let moves = all_moves(&g, &r);
    let best = moves.iter().max_by_key(|m| m.score).unwrap();
    assert_eq!(best.tiles.len(), 7, "best is a bingo: {}", best.word);
    assert!(best.score > 50);
}

#[test]
fn bot_exchanges_or_passes_when_nothing_fits() {
    let mut s = fixed(&".".repeat(CELLS), "QQQQQQ?", "AEIOUST");
    // ? alone with Qs: "QI"? needs I; with a blank: Q + blank-I works. Use no blank:
    s.seats[0].rack = rack("QQQQVVV");
    let a = Scrabble::bot(&mut s, "a");
    assert!(matches!(a, Some(Action::Exchange { .. })), "{a:?}");
    s.bag.truncate(3);
    let a = Scrabble::bot(&mut s, "a");
    assert!(matches!(a, Some(Action::Pass)));
    assert!(Scrabble::bot(&mut s, "b").is_none(), "not b's turn");
}

#[test]
fn bots_wait_for_humans_then_follow_their_vote() {
    let mut ps = players(3);
    ps[2].bot = true;
    let mut s = Scrabble::setup(&ps, 3);
    s.seats[0].rack = rack("ZORPAAA");
    act(&mut s, "a", Action::Play { tiles: line(7, 5, true, 4) });
    assert!(Scrabble::bot(&mut s, "c").is_none(), "waits for b");
    act(&mut s, "b", Action::Vote { accept: true });
    for seed in 0..10 {
        let mut t = s.clone();
        t.rng = Rng::new(seed);
        assert!(matches!(Scrabble::bot(&mut t, "c"), Some(Action::Vote { accept: true })));
    }
    // A seat a person left (not a lobby bot) votes on its own.
    let mut s2 = Scrabble::setup(&players(3), 3);
    s2.seats[0].rack = rack("ZORPAAA");
    act(&mut s2, "a", Action::Play { tiles: line(7, 5, true, 4) });
    assert!(matches!(Scrabble::bot(&mut s2, "b"), Some(Action::Vote { .. })));
}

#[test]
fn bot_move_is_fast() {
    let b = grid_of(&board_with(&[(7, 3, true, "RAVENS"), (8, 5, false, "OTION"), (3, 8, false, "STONE")]));
    let t = std::time::Instant::now();
    let moves = all_moves(&b, &rack("SE??RTA"));
    let ms = t.elapsed().as_millis();
    assert!(!moves.is_empty());
    // Generous for debug builds; release wasm is far quicker.
    assert!(ms < 2000, "{ms} ms for {} moves", moves.len());
}

#[test]
fn bots_play_whole_games_for_two_to_four_seats() {
    for n in 2..=4 {
        for seed in [1u64, 7] {
            let mut ps = players(n);
            for p in ps.iter_mut() { p.bot = true; }
            let mut s = Scrabble::setup(&ps, seed);
            let pids: Vec<String> = s.order.clone();
            let steps = bot_playout::<Scrabble>(&mut s, &pids, 2000);
            assert_eq!(s.phase, Phase::Over, "{n} seats, seed {seed}: {steps} steps");
            assert!(!s.winners.is_empty());
            assert!(s.board.chars().filter(|&c| c != '.').count() > 20);
            // Every word on the board came from the list (bots never vote it in).
            assert!(s.log.iter().all(|e| !e.voted));
        }
    }
}

// ------------------------------------------------------------- json, views

#[test]
fn json_round_trip_and_actions() {
    let s = new_game(2, 5);
    let json = serde_json::to_string(&s).unwrap();
    let back: State = serde_json::from_str(&json).unwrap();
    assert_eq!(serde_json::to_string(&back).unwrap(), json);
    let next = json_action::<Scrabble>(&json, "a", r#"{"type":"pass"}"#).unwrap();
    let st: State = serde_json::from_str(&next).unwrap();
    assert_eq!(st.turn, 1);
    let p = json_action::<Scrabble>(&json, "a", r#"{"type":"preview","tiles":[{"i":0,"r":7,"c":7,"l":"a"}]}"#).unwrap();
    let st: State = serde_json::from_str(&p).unwrap();
    assert_eq!(st.seats[0].preview.len(), 1);
    assert!(json_action::<Scrabble>(&json, "a", r#"{"type":"nope"}"#).is_err());
    let mut ps = players(2);
    ps[1].bot = true;
    let s = Scrabble::setup(&ps, 5);
    let json = serde_json::to_string(&s).unwrap();
    assert!(json_bot_step::<Scrabble>(&json, "a").unwrap().is_some(), "the bot seat in turn order still acts for a");
}

#[test]
fn public_view_never_contains_racks_or_bag_order() {
    let mut s = new_game(3, 11);
    s.seats[0].rack = rack("ZORPAAA");
    act(&mut s, "a", Action::Preview { tiles: line(7, 5, true, 4) });
    let pv = json_public_view::<Scrabble>(&serde_json::to_string(&s).unwrap()).unwrap();
    assert!(!pv.contains("rack"));
    assert!(!pv.contains("\"preview\""));
    assert!(!pv.contains("ZORP"));
    let bag: String = s.bag.iter().map(|&b| b as char).collect();
    assert!(!pv.contains(&bag[..8]));
    let v: serde_json::Value = serde_json::from_str(&pv).unwrap();
    assert_eq!(v["bag"], serde_json::json!(s.bag.len()));
    // Private: only my own rack.
    let me = serde_json::to_value(Scrabble::private_view(&s, "b")).unwrap();
    let mine: Vec<String> = s.seats[1].rack.iter().map(|&b| (b as char).to_string()).collect();
    assert_eq!(me["rack"], serde_json::json!(mine));
    assert!(me["preview"].is_null());
    let spec = Scrabble::private_view(&s, "zz");
    assert!(spec.spectator);
    assert!(spec.rack.is_empty());
}
