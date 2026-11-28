use super::*;
use couchlink_core::{bot_playout, json_action, json_bot_step, json_private_view, json_public_view, json_setup, players};
use serde_json::{json, Value};

fn act(s: &mut State, pid: &str, a: Value) {
    Backgammon::action(s, pid, serde_json::from_value(a).unwrap());
}

fn dump(s: &State) -> String {
    serde_json::to_string(s).unwrap()
}

fn fresh() -> State {
    Backgammon::setup(&players(2), 42)
}

fn started(match_to: u32) -> State {
    let mut s = fresh();
    act(&mut s, "a", json!({"type": "config", "match_to": match_to}));
    act(&mut s, "a", json!({"type": "start"}));
    s
}

fn count(s: &Side) -> u32 {
    s.iter().map(|&n| n as u32).sum()
}

fn side(cells: &[(usize, u8)]) -> Side {
    let mut s = [0; 26];
    for &(i, n) in cells {
        s[i] = n;
    }
    s
}

/// A game in progress with `seat` to move this roll, on a custom board.
fn position(seat: usize, me: Side, opp: Side, dice: [u8; 2]) -> State {
    let mut s = started(5);
    s.board[seat] = me;
    s.board[1 - seat] = opp;
    s.start_turn(seat, dice, false);
    s
}

fn bot_players() -> Vec<Player> {
    let mut p = players(2);
    for x in &mut p {
        x.bot = true;
    }
    p
}

#[test]
fn setup_and_options() {
    let mut s = fresh();
    assert_eq!(s.phase, Phase::Setup);
    assert_eq!(s.order, vec!["a", "b"]);
    assert_eq!(s.match_to, DEFAULT_MATCH);
    assert_eq!(pips(&s.board[0]), 167);
    assert_eq!(pips(&s.board[1]), 167);
    assert_eq!(count(&s.board[0]), 15);
    // Only the host changes the length, and only to a listed one.
    act(&mut s, "b", json!({"type": "config", "match_to": 7}));
    assert_eq!(s.match_to, 5);
    act(&mut s, "a", json!({"type": "config", "match_to": 4}));
    assert_eq!(s.match_to, 5);
    act(&mut s, "a", json!({"type": "config", "match_to": 0}));
    assert_eq!(s.match_to, 0);
    act(&mut s, "b", json!({"type": "start"}));
    assert_eq!(s.phase, Phase::Setup);
    act(&mut s, "a", json!({"type": "start"}));
    assert_eq!(s.phase, Phase::Opening);
    assert_eq!(s.game_no, 1);
}

#[test]
fn starting_board_from_both_sides() {
    let s = started(5);
    let v = serde_json::to_value(Backgammon::public_view(&s)).unwrap();
    let pts: Vec<i64> = v["points"].as_array().unwrap().iter().map(|x| x.as_i64().unwrap()).collect();
    // White on 24, 13, 8, 6; Black mirrored on 1, 12, 17, 19.
    assert_eq!(pts[23], 2);
    assert_eq!(pts[12], 5);
    assert_eq!(pts[7], 3);
    assert_eq!(pts[5], 5);
    assert_eq!(pts[0], -2);
    assert_eq!(pts[11], -5);
    assert_eq!(pts[16], -3);
    assert_eq!(pts[18], -5);
    assert_eq!(pts.iter().filter(|&&x| x != 0).count(), 8);
}

#[test]
fn opening_roll_decides_who_starts() {
    let mut ties = 0;
    let mut starts = 0;
    for seed in 0..60 {
        let mut s = Backgammon::setup(&players(2), seed);
        act(&mut s, "a", json!({"type": "start"}));
        act(&mut s, "a", json!({"type": "roll"}));
        let a = s.opening[0].unwrap();
        // A second roll by the same player is ignored.
        let before = dump(&s);
        act(&mut s, "a", json!({"type": "roll"}));
        assert_eq!(dump(&s), before);
        act(&mut s, "b", json!({"type": "roll"}));
        if s.phase == Phase::Opening {
            ties += 1;
            assert_eq!(s.opening, [None, None]);
            assert!(matches!(s.log.last().unwrap().ev, Ev::Tie { die } if die == a));
            continue;
        }
        starts += 1;
        assert_eq!(s.phase, Phase::Move);
        let b = match s.log.iter().find(|e| matches!(&e.ev, Ev::Opening { by, .. } if by == "b")).unwrap().ev {
            Ev::Opening { die, .. } => die,
            _ => unreachable!(),
        };
        let w = if a > b { 0 } else { 1 };
        assert_eq!(s.turn, w);
        assert_eq!(s.dice[0], a.max(b), "the winner plays their own die and the other's");
        assert_eq!(s.dice[1], a.min(b));
        assert_eq!(s.need, 2);
    }
    assert!(ties > 0 && starts > 0, "ties {ties}, starts {starts}");
}

#[test]
fn out_of_turn_and_illegal_actions_change_nothing() {
    let mut s = position(0, start_side(), start_side(), [3, 1]);
    let before = dump(&s);
    for (pid, a) in [
        ("b", json!({"type": "move", "from": 8, "die": 3})),
        ("a", json!({"type": "move", "from": 8, "die": 5})),
        ("a", json!({"type": "move", "from": 7, "die": 3})),
        ("a", json!({"type": "move", "from": 6, "die": 6})), // no bearing off with checkers outside
        ("a", json!({"type": "confirm"})),
        ("a", json!({"type": "undo"})),
        ("a", json!({"type": "double"})),
        ("b", json!({"type": "roll"})),
        ("a", json!({"type": "next"})),
        ("zz", json!({"type": "roll"})),
    ] {
        act(&mut s, pid, a.clone());
        assert_eq!(dump(&s), before, "{pid} {a}");
    }
}

#[test]
fn must_use_both_dice_when_possible() {
    // A lone runner on 10; Black holds my 4-point, so 10/4/3 is impossible
    // and only 10/9/3 plays both dice.
    let me = side(&[(10, 1), (1, 14)]);
    let opp = side(&[(21, 2), (1, 13)]);
    let mut s = position(0, me, opp, [6, 1]);
    assert_eq!(s.need, 2);
    let moves = s.next_steps();
    assert_eq!(moves, vec![Step { from: 10, to: 9, die: 1, hit: false }]);
    act(&mut s, "a", json!({"type": "move", "from": 10, "die": 1}));
    act(&mut s, "a", json!({"type": "confirm"}));
    assert_eq!(s.phase, Phase::Move, "one die is not enough");
    act(&mut s, "a", json!({"type": "move", "from": 9, "die": 6}));
    assert_eq!(s.board[0][3], 1);
    act(&mut s, "a", json!({"type": "confirm"}));
    assert_eq!(s.phase, Phase::Roll);
    assert_eq!(s.turn, 1);
}

#[test]
fn larger_die_when_only_one_can_be_played() {
    // 13/8 and 13/11 are each fine, but Black's 6-point stops both together.
    let me = side(&[(13, 1), (1, 14)]);
    let opp = side(&[(19, 2), (1, 13)]);
    let s = position(0, me, opp, [2, 5]);
    assert_eq!(s.need, 1);
    assert_eq!(s.next_steps(), vec![Step { from: 13, to: 8, die: 5, hit: false }]);
    // If only the smaller is playable, the smaller it is.
    let opp = side(&[(19, 2), (17, 2), (1, 11)]); // also blocks my 8
    let s = position(0, me, opp, [2, 5]);
    assert_eq!(s.need, 1);
    assert_eq!(s.next_steps(), vec![Step { from: 13, to: 11, die: 2, hit: false }]);
}

#[test]
fn doubles_move_four_times() {
    let mut s = position(0, start_side(), start_side(), [6, 6]);
    assert_eq!(s.left, vec![6, 6, 6, 6]);
    assert_eq!(s.need, 4);
    for from in [24, 24, 13, 13] {
        act(&mut s, "a", json!({"type": "move", "from": from, "die": 6}));
    }
    assert_eq!(s.steps.len(), 4);
    assert!(s.left.is_empty());
    assert_eq!(s.board[0][18], 2);
    assert_eq!(s.board[0][7], 2);
    act(&mut s, "a", json!({"type": "confirm"}));
    assert_eq!(s.phase, Phase::Roll);
    assert_eq!(pips(&s.board[0]), 167 - 24);
}

#[test]
fn bar_checkers_enter_first() {
    let me = side(&[(25, 1), (6, 5), (8, 3), (13, 5), (24, 1)]);
    let mut s = position(0, me, start_side(), [3, 5]);
    // Only the bar may move: 25/22 (die 3) or 25/20 (die 5).
    let froms: Vec<u8> = s.next_steps().iter().map(|x| x.from).collect();
    assert!(froms.iter().all(|&f| f == BAR), "{froms:?}");
    let before = dump(&s);
    act(&mut s, "a", json!({"type": "move", "from": 13, "die": 3}));
    assert_eq!(dump(&s), before);
    act(&mut s, "a", json!({"type": "move", "from": 25, "die": 3}));
    assert_eq!(s.board[0][25], 0);
    assert_eq!(s.board[0][22], 1);
    // Now anything goes.
    assert!(s.next_steps().iter().any(|x| x.from == 13));
}

#[test]
fn closed_board_passes_the_turn() {
    let me = side(&[(25, 2), (6, 13)]);
    // Black holds all of its home board: my points 19..=24.
    let opp = side(&[(1, 2), (2, 2), (3, 2), (4, 2), (5, 2), (6, 2), (12, 3)]);
    let s = position(0, me, opp, [4, 2]);
    assert_eq!(s.phase, Phase::Roll);
    assert_eq!(s.turn, 1);
    assert!(matches!(s.log.last().unwrap().ev, Ev::Roll { blocked: true, .. }));
}

#[test]
fn hitting_sends_a_blot_to_the_bar_and_undo_brings_it_back() {
    // Black blot on its 20 = my 5.
    let opp = side(&[(20, 1), (19, 4), (13, 5), (8, 3), (6, 2)]);
    let mut s = position(0, start_side(), opp, [3, 1]);
    let start = s.board;
    act(&mut s, "a", json!({"type": "move", "from": 8, "die": 3}));
    assert_eq!(s.board[1][25], 1, "Black is on the bar");
    assert_eq!(s.board[1][20], 0);
    assert_eq!(s.buzz, [0, 1], "the hit player's phone buzzes");
    assert!(s.steps[0].hit);
    act(&mut s, "a", json!({"type": "undo"}));
    assert_eq!(s.board, start);
    assert_eq!(s.left, vec![3, 1]);
    assert!(s.steps.is_empty());
    assert!(matches!(s.log.last().unwrap().ev, Ev::Undo { .. }));
    // Hit and point on it: 8/5*, 6/5.
    act(&mut s, "a", json!({"type": "move", "from": 8, "die": 3}));
    act(&mut s, "a", json!({"type": "move", "from": 6, "die": 1}));
    act(&mut s, "a", json!({"type": "confirm"}));
    assert_eq!(s.board[0][5], 2);
    // Black must enter before anything else.
    assert_eq!(s.turn, 1);
    act(&mut s, "b", json!({"type": "roll"}));
    if s.phase == Phase::Move {
        assert!(s.next_steps().iter().all(|x| x.from == BAR));
    }
}

#[test]
fn bearing_off_rules() {
    let opp = side(&[(6, 15)]);
    // Exact roll bears off.
    let me = side(&[(5, 2), (3, 3), (0, 10)]);
    let s = position(0, me, opp, [5, 3]);
    assert!(s.next_steps().contains(&Step { from: 5, to: 0, die: 5, hit: false }));
    // A 6 bears off from the highest point (5) when nothing is above it.
    let s = position(0, me, opp, [6, 6]);
    assert!(s.next_steps().contains(&Step { from: 5, to: 0, die: 6, hit: false }));
    assert!(!s.next_steps().iter().any(|x| x.from == 3 && x.to == 0));
    // A 4 cannot bear off from 3 while the 5-point has checkers: it moves 5/1.
    let s = position(0, me, opp, [4, 4]);
    assert!(!s.next_steps().iter().any(|x| x.to == 0));
    assert!(s.next_steps().contains(&Step { from: 5, to: 1, die: 4, hit: false }));
    // Nothing comes off while a checker is outside home.
    let me = side(&[(7, 1), (5, 2), (0, 12)]);
    let s = position(0, me, opp, [6, 5]);
    assert!(!s.next_steps().iter().any(|x| x.to == 0 && x.from == 5 && x.die == 6));
    // But after bringing it in, the second die may bear off.
    let mut s = position(0, me, opp, [6, 5]);
    act(&mut s, "a", json!({"type": "move", "from": 7, "die": 6}));
    assert!(s.next_steps().contains(&Step { from: 5, to: 0, die: 5, hit: false }));
}

fn win_with(opp: Side, cube: u32) -> State {
    let me = side(&[(1, 1), (0, 14)]);
    let mut s = position(0, me, opp, [1, 2]);
    s.cube = cube;
    act(&mut s, "a", json!({"type": "move", "from": 1, "die": 2}));
    act(&mut s, "a", json!({"type": "confirm"}));
    assert_eq!(s.phase, Phase::Over);
    s
}

#[test]
fn scoring_single_gammon_backgammon() {
    let s = win_with(side(&[(6, 5), (0, 10)]), 1);
    assert_eq!(s.result, Some(GameResult { winner: 0, points: 1, kind: Kind::Single }));
    let s = win_with(side(&[(6, 15)]), 1);
    assert_eq!(s.result.as_ref().unwrap().kind, Kind::Gammon);
    assert_eq!(s.score, [2, 0]);
    // A Black checker in White's home board (its 19..=24).
    let s = win_with(side(&[(6, 14), (22, 1)]), 2);
    assert_eq!(s.result, Some(GameResult { winner: 0, points: 6, kind: Kind::Backgammon }));
    let s = win_with(side(&[(6, 14), (25, 1)]), 1);
    assert_eq!(s.result.as_ref().unwrap().kind, Kind::Backgammon);
    assert!(matches!(s.log.last().unwrap().ev, Ev::Win { points: 3, kind: Kind::Backgammon, .. }));
}

#[test]
fn doubling_cube_offer_take_drop() {
    let mut s = started(5);
    s.phase = Phase::Roll;
    s.turn = 0;
    assert!(s.can_double());
    act(&mut s, "b", json!({"type": "double"}));
    assert_eq!(s.phase, Phase::Roll, "only the player to roll doubles");
    act(&mut s, "a", json!({"type": "double"}));
    assert_eq!(s.phase, Phase::Doubled);
    act(&mut s, "a", json!({"type": "take"}));
    assert_eq!(s.phase, Phase::Doubled, "the doubler cannot take");
    act(&mut s, "b", json!({"type": "take"}));
    assert_eq!((s.cube, s.cube_owner, s.phase), (2, Some(1), Phase::Roll));
    // Only the owner may redouble.
    assert!(!s.can_double());
    act(&mut s, "a", json!({"type": "double"}));
    assert_eq!(s.phase, Phase::Roll);
    s.turn = 1;
    act(&mut s, "b", json!({"type": "double"}));
    act(&mut s, "a", json!({"type": "drop"}));
    assert_eq!(s.phase, Phase::Over);
    assert_eq!(s.result, Some(GameResult { winner: 1, points: 2, kind: Kind::Drop }));
    assert_eq!(s.score, [0, 2]);
    // Next game: fresh cube, opening roll.
    act(&mut s, "a", json!({"type": "next"}));
    assert_eq!((s.phase, s.cube, s.cube_owner, s.game_no), (Phase::Opening, 1, None, 2));
}

#[test]
fn match_play_and_the_crawford_rule() {
    let mut s = started(3);
    s.score = [1, 0];
    s.phase = Phase::Roll;
    s.turn = 0;
    s.cube = 1;
    act(&mut s, "a", json!({"type": "double"}));
    act(&mut s, "b", json!({"type": "drop"}));
    assert_eq!(s.score, [2, 0]);
    assert!(s.match_winner.is_none());
    act(&mut s, "b", json!({"type": "next"}));
    assert!(s.crawford, "the leader reached match point: Crawford game");
    s.phase = Phase::Roll;
    s.turn = 1;
    assert!(!s.can_double());
    let before = dump(&s);
    act(&mut s, "b", json!({"type": "double"}));
    assert_eq!(dump(&s), before);
    // Black wins the Crawford game; doubling is back after it.
    let me = side(&[(1, 1), (0, 14)]);
    s.board = [side(&[(6, 5), (0, 10)]), me];
    s.start_turn(1, [2, 1], false);
    act(&mut s, "b", json!({"type": "move", "from": 1, "die": 2}));
    act(&mut s, "b", json!({"type": "confirm"}));
    assert_eq!(s.score, [2, 1]);
    act(&mut s, "a", json!({"type": "next"}));
    assert!(!s.crawford, "post-Crawford");
    s.phase = Phase::Roll;
    assert!(s.can_double());
    // A gammon to finish the match.
    let mut t = s.clone();
    t.board = [side(&[(1, 1), (0, 14)]), side(&[(6, 15)])];
    t.start_turn(0, [2, 1], false);
    act(&mut t, "a", json!({"type": "move", "from": 1, "die": 2}));
    act(&mut t, "a", json!({"type": "confirm"}));
    assert_eq!(t.score, [4, 1]);
    assert_eq!(t.match_winner, Some(0));
    // A new match starts from zero; the host can change the length first.
    let mut u = t.clone();
    act(&mut u, "b", json!({"type": "settings"}));
    assert_eq!(u.phase, Phase::Over);
    act(&mut u, "a", json!({"type": "settings"}));
    assert_eq!(u.phase, Phase::Setup);
    act(&mut t, "b", json!({"type": "next"}));
    assert_eq!((t.score, t.match_winner, t.game_no, t.phase), ([0, 0], None, 1, Phase::Opening));
}

#[test]
fn single_game_mode_ends_after_one_game() {
    let mut s = started(0);
    s.cube = 4;
    s.board = [side(&[(1, 1), (0, 14)]), side(&[(6, 5), (0, 10)])];
    s.start_turn(0, [3, 1], false);
    act(&mut s, "a", json!({"type": "move", "from": 1, "die": 3}));
    act(&mut s, "a", json!({"type": "confirm"}));
    assert_eq!(s.score, [4, 0]);
    assert_eq!(s.match_winner, Some(0));
}

#[test]
fn legal_steps_always_complete_a_maximal_turn() {
    // Random play: every listed step keeps a full turn possible.
    for seed in 0..40 {
        let mut s = Backgammon::setup(&players(2), seed);
        act(&mut s, "a", json!({"type": "config", "match_to": 0}));
        act(&mut s, "a", json!({"type": "start"}));
        let mut rng = Rng::new(seed);
        for _ in 0..3000 {
            let pid = s.order[s.turn].clone();
            match s.phase {
                Phase::Opening => {
                    let p = if s.opening[0].is_none() { "a" } else { "b" };
                    act(&mut s, p, json!({"type": "roll"}));
                }
                Phase::Roll => act(&mut s, &pid, json!({"type": "roll"})),
                Phase::Move => {
                    let moves = s.next_steps();
                    if moves.is_empty() {
                        assert_eq!(s.steps.len(), s.need as usize);
                        act(&mut s, &pid, json!({"type": "confirm"}));
                    } else {
                        let m = *rng.pick(&moves).unwrap();
                        act(&mut s, &pid, json!({"type": "move", "from": m.from, "die": m.die}));
                    }
                }
                Phase::Over => break,
                _ => unreachable!(),
            }
            assert_eq!(count(&s.board[0]), 15);
            assert_eq!(count(&s.board[1]), 15);
            // Never both colours on one point.
            for g in 1..=24 {
                assert!(s.board[0][g] == 0 || s.board[1][25 - g] == 0);
            }
        }
        assert_eq!(s.phase, Phase::Over, "seed {seed}");
    }
}

#[test]
fn bots_play_whole_matches() {
    for seed in 0..12 {
        let mut s = Backgammon::setup(&bot_players(), seed);
        let pids = s.order.clone();
        let steps = bot_playout::<Backgammon>(&mut s, &pids, 40_000);
        assert_eq!(s.phase, Phase::Over, "seed {seed} after {steps} steps");
        let w = s.match_winner.expect("match decided");
        assert!(s.score[w] >= 5);
        assert!(s.game_no >= 1);
        assert_eq!(count(&s.board[0]), 15);
    }
}

#[test]
fn bots_use_the_cube_and_win_gammons() {
    let mut tally: BTreeMap<&str, u32> = BTreeMap::new();
    for seed in 0..12 {
        let mut s = Backgammon::setup(&bot_players(), 500 + seed);
        let pids = s.order.clone();
        let mut seen = 0;
        for _ in 0..40_000 {
            let mut acted = false;
            for pid in &pids {
                if let Some(a) = Backgammon::bot(&mut s, pid) {
                    Backgammon::action(&mut s, pid, a);
                    acted |= s.seq != seen || s.phase == Phase::Opening;
                }
                for e in s.log.iter().filter(|e| e.seq > seen) {
                    let k = match &e.ev {
                        Ev::Double { .. } => "double",
                        Ev::Take { .. } => "take",
                        Ev::Drop { .. } => "drop",
                        Ev::Win { kind: Kind::Gammon | Kind::Backgammon, .. } => "gammon",
                        Ev::Win { .. } => "game",
                        Ev::Step { step, .. } if step.hit => "hit",
                        _ => continue,
                    };
                    *tally.entry(k).or_default() += 1;
                }
                seen = s.seq;
            }
            if !acted || s.match_winner.is_some() {
                break;
            }
        }
        assert!(s.match_winner.is_some());
    }
    println!("{tally:?}");
    assert!(tally.get("double").copied().unwrap_or(0) >= 3, "{tally:?}");
    assert!(tally.get("take").copied().unwrap_or(0) >= 1, "{tally:?}");
    assert!(tally.get("hit").copied().unwrap_or(0) >= 20, "{tally:?}");
}

#[test]
fn bots_play_a_single_game() {
    for seed in 0..10 {
        let mut s = Backgammon::setup(&bot_players(), 100 + seed);
        s.match_to = 0;
        let pids = s.order.clone();
        bot_playout::<Backgammon>(&mut s, &pids, 10_000);
        assert_eq!(s.phase, Phase::Over);
        assert!(s.match_winner.is_some());
    }
}

#[test]
fn bots_wait_for_people_between_games() {
    // A human seat at the table: the bot does not skip the result screen.
    let mut s = started(5);
    s.board = [side(&[(1, 1), (0, 14)]), side(&[(6, 5), (0, 10)])];
    s.start_turn(0, [2, 1], false);
    act(&mut s, "a", json!({"type": "move", "from": 1, "die": 2}));
    act(&mut s, "a", json!({"type": "confirm"}));
    assert_eq!(s.phase, Phase::Over);
    assert!(Backgammon::bot(&mut s, "b").is_none());
    // And never acts out of turn.
    let mut t = position(0, start_side(), start_side(), [3, 1]);
    let json = dump(&t);
    assert!(json_bot_step::<Backgammon>(&json, "b").unwrap().is_none());
    assert!(Backgammon::bot(&mut t, "a").is_some());
}

#[test]
fn bot_makes_the_five_point_with_three_one() {
    let mut made = 0;
    for seed in 0..20 {
        let mut s = position(0, start_side(), start_side(), [3, 1]);
        s.rng = Rng::new(seed);
        for _ in 0..3 {
            let a = Backgammon::bot(&mut s, "a").unwrap();
            Backgammon::action(&mut s, "a", a);
        }
        if s.board[0][5] == 2 {
            made += 1;
        }
    }
    assert!(made >= 18, "8/5 6/5 is the book play ({made}/20)");
}

#[test]
fn bot_hits_a_loose_blot_in_its_home() {
    // A Black blot on my 4-point and my checkers ready to hit and cover.
    let opp = side(&[(21, 1), (19, 4), (13, 5), (8, 3), (6, 2)]);
    let mut hits = 0;
    for seed in 0..10 {
        let mut s = position(0, start_side(), opp, [4, 2]);
        s.rng = Rng::new(seed);
        for _ in 0..3 {
            let a = Backgammon::bot(&mut s, "a").unwrap();
            Backgammon::action(&mut s, "a", a);
        }
        if s.board[1][25] == 1 {
            hits += 1;
        }
    }
    assert!(hits >= 8, "{hits}/10");
}

#[test]
fn bot_cube_decisions() {
    // A huge race lead: double; the opponent drops.
    let mut s = started(0);
    s.phase = Phase::Roll;
    s.turn = 0;
    s.board = [side(&[(3, 5), (2, 5), (1, 5)]), side(&[(24, 5), (20, 5), (13, 5)])];
    assert!(matches!(Backgammon::bot(&mut s, "a"), Some(Action::Double)));
    act(&mut s, "a", json!({"type": "double"}));
    assert!(matches!(Backgammon::bot(&mut s, "b"), Some(Action::Drop)));
    // Even race: no double.
    let mut s = started(0);
    s.phase = Phase::Roll;
    s.turn = 0;
    s.board = [side(&[(6, 5), (5, 5), (4, 5)]), side(&[(6, 5), (5, 5), (4, 5)])];
    assert!(matches!(Backgammon::bot(&mut s, "a"), Some(Action::Roll)));
    // A slight edge is a take.
    s.phase = Phase::Doubled;
    assert!(matches!(Backgammon::bot(&mut s, "b"), Some(Action::Take)));
}

#[test]
fn public_view_has_everything_the_tv_needs_and_no_rng() {
    let s = position(1, start_side(), start_side(), [5, 2]);
    let v = serde_json::to_value(Backgammon::public_view(&s)).unwrap();
    assert!(v.get("rng").is_none());
    assert!(v.get("moves").is_none(), "legal moves are for the phone");
    assert_eq!(v["turn"], "b");
    assert_eq!(v["pips"][0], 167);
    assert_eq!(v["dice"], json!([5, 2]));
    assert_eq!(v["cube"], 1);
    assert_eq!(v["bar"], json!([0, 0]));
    assert_eq!(v["log"].as_array().unwrap().last().unwrap()["type"], "roll");
    let me = serde_json::to_value(Backgammon::private_view(&s, "b")).unwrap();
    assert_eq!(me["my_seat"], 1);
    assert!(!me["moves"].as_array().unwrap().is_empty());
    assert_eq!(me["can_confirm"], false);
    let other = serde_json::to_value(Backgammon::private_view(&s, "a")).unwrap();
    assert!(other["moves"].as_array().unwrap().is_empty());
    assert!(other.get("spectator").is_none());
    let spect = serde_json::to_value(Backgammon::private_view(&s, "zz")).unwrap();
    assert_eq!(spect["spectator"], true);
    assert!(spect.get("moves").is_none());
}

#[test]
fn json_bridge_round_trip() {
    let st = json_setup::<Backgammon>(r#"[{"pid":"a","name":"A","color":"blue"},{"pid":"b","bot":true}]"#, 9).unwrap();
    let st = json_action::<Backgammon>(&st, "a", r#"{"type":"config","match_to":3}"#).unwrap();
    let st = json_action::<Backgammon>(&st, "a", r#"{"type":"start"}"#).unwrap();
    let st = json_action::<Backgammon>(&st, "a", r#"{"type":"roll"}"#).unwrap();
    assert!(json_action::<Backgammon>(&st, "a", r#"{"type":"nonsense"}"#).is_err());
    let back: State = serde_json::from_str(&st).unwrap();
    assert_eq!(serde_json::to_string(&back).unwrap(), st);
    assert_eq!(back.bots, [false, true]);
    let pv: Value = serde_json::from_str(&json_public_view::<Backgammon>(&st).unwrap()).unwrap();
    assert_eq!(pv["match_to"], 3);
    assert_eq!(pv["log"][0]["type"], "opening");
    let me: Value = serde_json::from_str(&json_private_view::<Backgammon>(&st, "b").unwrap()).unwrap();
    assert_eq!(me["can_roll"], true);
    assert_eq!(me["is_host"], false);
}
