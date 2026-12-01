use super::*;
use couchlink_core::{bot_playout, json_bot_step, players, Game};
use serde_json::Value;
use std::collections::HashSet;

type G = GameShow;

fn new(n: usize, seed: u64) -> State {
    G::setup(&players(n), seed)
}

fn act(s: &mut State, pid: &str, a: Action) {
    G::action(s, pid, a);
}

fn json(s: &State) -> String {
    serde_json::to_string(s).unwrap()
}

/// Asserts the action changes nothing.
fn illegal(s: &mut State, pid: &str, a: Action) {
    let before = json(s);
    act(s, pid, a.clone());
    assert_eq!(before, json(s), "{a:?} by {pid} should change nothing");
}

/// A free cell that is (or is not) the Jackpot.
fn cell(s: &State, jackpot: bool) -> (usize, usize) {
    for c in 0..COLS {
        for r in 0..ROWS {
            if s.board.free(c, r) && (s.board.jackpot == (c, r)) == jackpot {
                return (c, r);
            }
        }
    }
    panic!("no such cell");
}

fn ctrl(s: &State) -> String {
    s.controller().to_string()
}

fn pick(s: &mut State, jackpot: bool) -> (usize, usize) {
    let (col, row) = cell(s, jackpot);
    let c = ctrl(s);
    act(s, &c, Action::Pick { col, row });
    (col, row)
}

fn correct(s: &State) -> usize {
    s.open.as_ref().unwrap().correct
}

fn wrong_opt(s: &State) -> usize {
    let o = s.open.as_ref().unwrap();
    (0..4).find(|&i| i != o.correct && !o.struck.iter().any(|x| x.pick == i)).unwrap()
}

/// Clears the board of this round: every clue is closed with "Nobody
/// knows", the Jackpot is skipped by the host.
fn clear_board(s: &mut State) {
    let round = s.round;
    while s.phase == Phase::Pick && s.round == round && s.board.left() > 0 {
        let jp = s.board.left() == 1 && s.board.free(s.board.jackpot.0, s.board.jackpot.1);
        pick(s, jp);
        let host = s.host.clone();
        let c = ctrl(s);
        if s.phase == Phase::Wager {
            act(s, &host, Action::Reveal);
        } else {
            act(s, &c, Action::Reveal);
        }
    }
}

// ------------------------------------------------------------ the bank

#[test]
fn clue_bank_is_sane() {
    let (bank, finals) = (packs::bank(), packs::finals());
    assert!(bank.len() >= 2 * COLS, "enough categories for two boards");
    let mut names = HashSet::new();
    let mut texts = HashSet::new();
    for cat in bank {
        assert!(names.insert(cat.name.as_str()), "duplicate category {}", cat.name);
        assert_eq!(cat.clues.len(), ROWS);
        for cl in &cat.clues {
            assert!(texts.insert(cl.q.as_str()), "duplicate clue {}", cl.q);
            assert!(!cl.q.trim().is_empty() && !cl.a.trim().is_empty());
            assert_eq!(cl.w.len(), 3);
            let opts: HashSet<String> = std::iter::once(&cl.a).chain(&cl.w).map(|x| x.trim().to_lowercase()).collect();
            assert_eq!(opts.len(), 4, "four distinct options for {}", cl.q);
            assert!(cl.w.iter().all(|w| !w.trim().is_empty()));
            assert!(cl.q.len() < 120, "clue fits the main screen: {}", cl.q);
            for o in std::iter::once(&cl.a).chain(&cl.w) {
                assert!(o.len() <= 24, "option fits a phone button: {o}");
            }
        }
    }
    assert!(finals.len() >= 4);
    for f in finals {
        assert!(texts.insert(f.clue.q.as_str()));
        assert!(!f.cat.trim().is_empty());
        let opts: HashSet<&str> = std::iter::once(&f.clue.a).chain(&f.clue.w).map(|x| x.as_str()).collect();
        assert_eq!(opts.len(), 4);
    }
    assert!(bank.len() * ROWS >= 60);
}

#[test]
fn options_are_shuffled_and_hold_the_answer() {
    let mut at = HashSet::new();
    for seed in 0..40 {
        let mut s = new(2, seed);
        let (c, r) = pick(&mut s, false);
        let o = s.open.as_ref().unwrap();
        let clue = s.clue_of(c, r);
        assert_eq!(o.opts[o.correct], clue.a);
        let mut sorted = o.opts.clone();
        sorted.sort();
        let mut want: Vec<String> = std::iter::once(clue.a).chain(clue.w).map(String::from).collect();
        want.sort();
        assert_eq!(sorted, want);
        at.insert(o.correct);
    }
    assert_eq!(at.len(), 4, "the right option lands in every slot");
}

// ------------------------------------------------------------- the board

#[test]
fn setup_deals_two_boards() {
    let mut boards = HashSet::new();
    for seed in 0..20 {
        let s = new(3, seed);
        assert_eq!(s.order, vec!["a", "b", "c"]);
        assert_eq!(s.phase, Phase::Pick);
        assert_eq!(s.board.cats.len(), COLS);
        let all: HashSet<Cat> = s.board.cats.iter().chain(&s.next_cats).copied().collect();
        assert_eq!(all.len(), 2 * COLS, "round two gets fresh categories");
        assert!(s.board.jackpot.1 >= 1, "the Jackpot is never a 100 clue");
        assert_eq!(s.board.left(), COLS * ROWS);
        assert_eq!(s.host, "a");
        boards.insert(s.board.cats.clone());
    }
    assert!(boards.len() > 10, "boards vary");
}

#[test]
fn host_is_the_first_human() {
    let mut ps = players(3);
    ps[0].bot = true;
    let s = G::setup(&ps, 1);
    assert_eq!(s.host, "b");
    assert!(s.seats["a"].bot);
}

#[test]
fn control_picks_and_others_cannot() {
    let mut s = new(3, 4);
    let c = ctrl(&s);
    let other = s.order.iter().find(|p| **p != c && **p != s.host).cloned().unwrap();
    let (col, row) = cell(&s, false);
    illegal(&mut s, &other, Action::Pick { col, row });
    illegal(&mut s, &c, Action::Pick { col: 9, row: 0 });
    illegal(&mut s, &c, Action::Pick { col: 0, row: 7 });
    illegal(&mut s, "zz", Action::Pick { col, row });
    act(&mut s, &c, Action::Pick { col, row });
    assert_eq!(s.phase, Phase::Buzz);
    let o = s.open.as_ref().unwrap();
    assert_eq!((o.col, o.row, o.value), (col, row, value_of(1, row)));
    // Close it; the cell is gone.
    act(&mut s, &c, Action::Reveal);
    assert_eq!(s.phase, Phase::Pick);
    assert!(s.board.used[col][row]);
    illegal(&mut s, &c, Action::Pick { col, row });
}

#[test]
fn the_host_can_pick_for_the_controller() {
    let mut s = new(3, 5);
    s.control = 1;
    let (col, row) = cell(&s, false);
    act(&mut s, "a", Action::Pick { col, row });
    assert_eq!(s.phase, Phase::Buzz);
    assert_eq!(ctrl(&s), "b", "control does not move");
}

// --------------------------------------------------------------- buzzing

#[test]
fn first_buzz_wins_and_late_buzzes_queue() {
    let mut s = new(4, 6);
    pick(&mut s, false);
    act(&mut s, "c", Action::Buzz);
    assert_eq!(s.phase, Phase::Answer);
    assert_eq!(s.open.as_ref().unwrap().answerer.as_deref(), Some("c"));
    assert_eq!(s.seats["c"].won, 1);
    assert_eq!(s.buzz_seq, 1);
    act(&mut s, "a", Action::Buzz);
    act(&mut s, "d", Action::Buzz);
    illegal(&mut s, "a", Action::Buzz);
    assert_eq!(s.open.as_ref().unwrap().buzzes, vec!["c", "a", "d"]);
    // Only the buzz winner answers.
    let k = correct(&s);
    illegal(&mut s, "a", Action::Answer { opt: k });
    illegal(&mut s, "c", Action::Answer { opt: 4 });
    assert_eq!(s.seats["a"].won, 0);
}

#[test]
fn right_answer_scores_and_takes_control() {
    let mut s = new(3, 7);
    s.control = 0;
    let (col, row) = pick(&mut s, false);
    act(&mut s, "b", Action::Buzz);
    let k = correct(&s);
    act(&mut s, "b", Action::Answer { opt: k });
    assert_eq!(s.seats["b"].score, value_of(1, row));
    assert_eq!(s.seats["b"].right, 1);
    assert_eq!(ctrl(&s), "b");
    assert_eq!(s.phase, Phase::Pick);
    assert!(s.board.used[col][row]);
    let l = s.last.as_ref().unwrap();
    assert_eq!(l.how, How::Right);
    assert_eq!(l.by.as_deref(), Some("b"));
    assert_eq!(l.answer, l.opts[l.correct]);
    assert!(s.open.is_none());
}

#[test]
fn wrong_answer_costs_and_lets_others_buzz_again() {
    let mut s = new(3, 8);
    s.control = 0;
    let (_, row) = pick(&mut s, false);
    let v = value_of(1, row);
    act(&mut s, "b", Action::Buzz);
    let w = wrong_opt(&s);
    act(&mut s, "b", Action::Answer { opt: w });
    assert_eq!(s.seats["b"].score, -v);
    assert_eq!(s.seats["b"].wrong, 1);
    assert_eq!(s.phase, Phase::Buzz, "the others may buzz again");
    let o = s.open.as_ref().unwrap();
    assert_eq!(o.struck, vec![Strike { pid: "b".into(), pick: w }]);
    assert!(o.answerer.is_none() && o.buzzes.is_empty());
    illegal(&mut s, "b", Action::Buzz);
    illegal(&mut s, "b", Action::Pass);
    act(&mut s, "c", Action::Buzz);
    // The struck option can't be picked again.
    illegal(&mut s, "c", Action::Answer { opt: w });
    let k = correct(&s);
    act(&mut s, "c", Action::Answer { opt: k });
    assert_eq!(s.seats["c"].score, v);
    assert_eq!(ctrl(&s), "c");
    let l = s.last.as_ref().unwrap();
    assert_eq!(l.struck.len(), 1);
}

#[test]
fn everyone_wrong_reveals_the_answer() {
    let mut s = new(2, 9);
    s.control = 0;
    pick(&mut s, false);
    act(&mut s, "a", Action::Buzz);
    let w = wrong_opt(&s);
    act(&mut s, "a", Action::Answer { opt: w });
    act(&mut s, "b", Action::Buzz);
    let w = wrong_opt(&s);
    act(&mut s, "b", Action::Answer { opt: w });
    assert_eq!(s.phase, Phase::Pick);
    assert_eq!(s.last.as_ref().unwrap().how, How::Nobody);
    assert_eq!(ctrl(&s), "a", "control stays");
}

#[test]
fn no_free_points_for_the_last_option() {
    let mut s = new(5, 10);
    pick(&mut s, false);
    for p in ["a", "b", "c"] {
        act(&mut s, p, Action::Buzz);
        let w = wrong_opt(&s);
        act(&mut s, p, Action::Answer { opt: w });
    }
    assert_eq!(s.phase, Phase::Pick, "only the answer was left");
    assert_eq!(s.last.as_ref().unwrap().struck.len(), 3);
}

#[test]
fn nobody_knows() {
    // Everyone passes.
    let mut s = new(3, 11);
    pick(&mut s, false);
    act(&mut s, "a", Action::Pass);
    illegal(&mut s, "a", Action::Pass);
    illegal(&mut s, "a", Action::Buzz);
    act(&mut s, "b", Action::Pass);
    assert_eq!(s.phase, Phase::Buzz);
    act(&mut s, "c", Action::Pass);
    assert_eq!(s.phase, Phase::Pick);
    assert_eq!(s.last.as_ref().unwrap().how, How::Nobody);
    assert!(s.seats.values().all(|x| x.score == 0));

    // The controller says "Nobody knows"; someone else can't.
    let mut s = new(3, 12);
    s.control = 1;
    pick(&mut s, false);
    illegal(&mut s, "c", Action::Reveal);
    act(&mut s, "b", Action::Reveal);
    assert_eq!(s.phase, Phase::Pick);

    // The host closes a stalled answer, without a penalty.
    let mut s = new(3, 13);
    pick(&mut s, false);
    act(&mut s, "b", Action::Buzz);
    illegal(&mut s, "c", Action::Reveal);
    illegal(&mut s, "b", Action::Reveal);
    act(&mut s, "a", Action::Reveal);
    assert_eq!(s.phase, Phase::Pick);
    assert_eq!(s.seats["b"].score, 0);

    // But the host can't dodge their own answer.
    let mut s = new(3, 14);
    pick(&mut s, false);
    act(&mut s, "a", Action::Buzz);
    illegal(&mut s, "a", Action::Reveal);
}

// --------------------------------------------------------------- jackpot

#[test]
fn jackpot_wager_limits_and_scoring() {
    let mut s = new(3, 15);
    s.control = 1;
    let (_, row) = pick(&mut s, true);
    assert_eq!(s.phase, Phase::Wager);
    let v = G::public_view(&s);
    let clue = v.clue.as_ref().unwrap();
    assert!(clue.jackpot && clue.text.is_empty() && clue.opts.is_empty(), "the clue waits for the wager");
    illegal(&mut s, "b", Action::Buzz);
    illegal(&mut s, "c", Action::Wager { amount: 100 });
    illegal(&mut s, "b", Action::Wager { amount: 4 });
    illegal(&mut s, "b", Action::Wager { amount: 501 });
    act(&mut s, "b", Action::Wager { amount: 500 });
    assert_eq!(s.phase, Phase::Answer);
    illegal(&mut s, "c", Action::Buzz);
    let k = correct(&s);
    act(&mut s, "b", Action::Answer { opt: k });
    assert_eq!(s.seats["b"].score, 500);
    assert!(s.last.as_ref().unwrap().jackpot);
    let _ = row;

    // With a big score you may wager it all; wrong loses the wager.
    let mut s = new(2, 16);
    s.control = 0;
    s.seats.get_mut("a").unwrap().score = 1200;
    pick(&mut s, true);
    illegal(&mut s, "a", Action::Wager { amount: 1201 });
    act(&mut s, "a", Action::Wager { amount: 1200 });
    let w = wrong_opt(&s);
    act(&mut s, "a", Action::Answer { opt: w });
    assert_eq!(s.seats["a"].score, 0);
    assert_eq!(s.phase, Phase::Pick, "nobody else buzzes on a Jackpot");
    assert_eq!(s.last.as_ref().unwrap().how, How::Wrong);

    // The host can skip a stalled wager.
    let mut s = new(2, 17);
    s.control = 1;
    pick(&mut s, true);
    illegal(&mut s, "b", Action::Reveal);
    act(&mut s, "a", Action::Reveal);
    assert_eq!(s.phase, Phase::Pick);
    assert_eq!(s.last.as_ref().unwrap().how, How::Skipped);
}

// ----------------------------------------------------------------- final

#[test]
fn final_wagers_and_answers_stay_secret() {
    let mut s = new(3, 18);
    clear_board(&mut s);
    assert_eq!(s.phase, Phase::FinalWager);
    s.seats.get_mut("a").unwrap().score = 1000;
    s.seats.get_mut("b").unwrap().score = 600;
    s.seats.get_mut("c").unwrap().score = -200;

    let v = G::public_view(&s);
    let f = v.fin.as_ref().unwrap();
    assert!(!f.cat.is_empty() && f.text.is_empty() && f.opts.is_empty(), "only the category before the wagers");

    illegal(&mut s, "a", Action::Wager { amount: 1001 });
    illegal(&mut s, "a", Action::Wager { amount: -1 });
    illegal(&mut s, "c", Action::Wager { amount: 1 });
    act(&mut s, "a", Action::Wager { amount: 777 });
    illegal(&mut s, "a", Action::Wager { amount: 5 });
    act(&mut s, "c", Action::Wager { amount: 0 });

    let pub_json = serde_json::to_string(&G::public_view(&s)).unwrap();
    assert!(!pub_json.contains("777"), "wagers are secret");
    let b_json = serde_json::to_string(&G::private_view(&s, "b")).unwrap();
    assert!(!b_json.contains("777"), "another phone can't see a wager");
    let a_view = G::private_view(&s, "a");
    assert_eq!(a_view.mine.as_ref().unwrap().my_wager, Some(777));
    assert_eq!(G::public_view(&s).fin.unwrap().wagered, vec!["a", "c"]);

    act(&mut s, "b", Action::Wager { amount: 600 });
    assert_eq!(s.phase, Phase::FinalAnswer);
    let v = G::public_view(&s);
    assert!(!v.fin.as_ref().unwrap().text.is_empty());
    assert_eq!(v.fin.as_ref().unwrap().opts.len(), 4);

    let k = s.fin.as_ref().unwrap().correct;
    let w = (k + 1) % 4;
    act(&mut s, "a", Action::Answer { opt: w });
    illegal(&mut s, "a", Action::Answer { opt: k });
    act(&mut s, "b", Action::Answer { opt: k });
    let pv = G::private_view(&s, "c");
    assert_eq!(pv.mine.as_ref().unwrap().my_pick, None);
    let c_json = serde_json::to_value(&pv).unwrap();
    assert!(c_json["fin"].get("picks").is_none() && c_json["fin"].get("correct").is_none());
    assert_eq!(G::private_view(&s, "b").mine.unwrap().my_pick, Some(k));

    act(&mut s, "c", Action::Answer { opt: k });
    assert_eq!(s.phase, Phase::Over);
    assert_eq!(s.seats["a"].score, 1000 - 777);
    assert_eq!(s.seats["b"].score, 1200);
    assert_eq!(s.seats["c"].score, -200);
    assert_eq!(s.winners, vec!["b"]);
    let r = s.result.as_ref().unwrap();
    assert_eq!(r.correct, k);
    assert_eq!(r.rows.len(), 3);
    assert!(r.rows.iter().any(|x| x.pid == "a" && x.wager == 777 && !x.right && x.after == 223));
}

#[test]
fn host_closes_a_stalled_final() {
    let mut s = new(3, 19);
    clear_board(&mut s);
    s.seats.get_mut("b").unwrap().score = 400;
    act(&mut s, "b", Action::Wager { amount: 400 });
    illegal(&mut s, "b", Action::Reveal);
    act(&mut s, "a", Action::Reveal);
    assert_eq!(s.phase, Phase::FinalAnswer);
    let k = s.fin.as_ref().unwrap().correct;
    act(&mut s, "b", Action::Answer { opt: k });
    act(&mut s, "a", Action::Reveal);
    assert_eq!(s.phase, Phase::Over);
    assert_eq!(s.seats["b"].score, 800);
    assert_eq!(s.winners, vec!["b"]);
    let r = s.result.as_ref().unwrap();
    assert!(r.rows.iter().any(|x| x.pid == "c" && x.pick.is_none() && x.wager == 0));
}

#[test]
fn ties_share_the_win() {
    let mut s = new(2, 20);
    clear_board(&mut s);
    act(&mut s, "a", Action::Reveal);
    act(&mut s, "a", Action::Reveal);
    assert_eq!(s.phase, Phase::Over);
    assert_eq!(s.winners, vec!["a", "b"]);
}

#[test]
fn second_round_doubles_and_trailing_player_picks() {
    let mut s = new(3, 21);
    act(&mut s, "b", Action::Rule { second: true });
    assert_eq!(s.rounds, 2);
    let next = s.next_cats.clone();
    pick(&mut s, false);
    let c = ctrl(&s);
    act(&mut s, &c, Action::Reveal);
    illegal(&mut s, "a", Action::Rule { second: false });
    clear_board(&mut s);
    // clear_board stops at the round change.
    assert_eq!(s.round, 2);
    assert_eq!(s.phase, Phase::Pick);
    assert!(s.last.as_ref().unwrap().round_over);
    assert_eq!(s.board.cats, next);
    assert_eq!(s.board.left(), COLS * ROWS);
    assert_eq!(G::public_view(&s).board[0].cells[4].value, 1000);
    s.seats.get_mut("a").unwrap().score = 300;
    s.seats.get_mut("b").unwrap().score = -100;
    s.seats.get_mut("c").unwrap().score = 50;
    let (_, row) = pick(&mut s, false);
    assert_eq!(s.open.as_ref().unwrap().value, value_of(2, row));
    act(&mut s, "a", Action::Buzz);
    let k = correct(&s);
    act(&mut s, "a", Action::Answer { opt: k });
    assert_eq!(s.seats["a"].score, 300 + value_of(2, row));
    clear_board(&mut s);
    assert_eq!(s.phase, Phase::FinalWager);
}

#[test]
fn second_round_starts_with_the_lowest_score() {
    let mut s = new(3, 22);
    act(&mut s, "a", Action::Rule { second: true });
    s.seats.get_mut("c").unwrap().score = -500;
    clear_board(&mut s);
    assert_eq!(s.round, 2);
    assert_eq!(ctrl(&s), "c");
}

#[test]
fn rematch_deals_a_new_board() {
    let mut s = new(2, 23);
    clear_board(&mut s);
    act(&mut s, "a", Action::Reveal);
    illegal(&mut s, "a", Action::Rematch);
    act(&mut s, "a", Action::Reveal);
    let old = s.board.cats.clone();
    s.seats.get_mut("b").unwrap().score = 50;
    act(&mut s, "b", Action::Rematch);
    assert_eq!(s.phase, Phase::Pick);
    assert_eq!(s.game, 2);
    assert!(s.seats.values().all(|x| x.score == 0));
    assert_eq!(s.board.left(), COLS * ROWS);
    assert_ne!(s.board.cats, old);
    assert!(s.last.is_none() && s.result.is_none() && s.winners.is_empty());
}

#[test]
fn illegal_actions_change_nothing() {
    let mut s = new(3, 24);
    illegal(&mut s, "a", Action::Buzz);
    illegal(&mut s, "a", Action::Answer { opt: 0 });
    illegal(&mut s, "a", Action::Wager { amount: 100 });
    illegal(&mut s, "a", Action::Rematch);
    illegal(&mut s, "a", Action::Pass);
    illegal(&mut s, "zz", Action::Wait);
    pick(&mut s, false);
    illegal(&mut s, "a", Action::Pick { col: 0, row: 0 });
    illegal(&mut s, "a", Action::Wager { amount: 100 });
    illegal(&mut s, "a", Action::Answer { opt: 0 });
    illegal(&mut s, "a", Action::Rule { second: true });
}

// ------------------------------------------------------------------ bots

#[test]
fn bots_finish_games_for_every_table_size() {
    for n in 1..=8 {
        for seed in 0..4 {
            let mut s = new(n, 100 + seed);
            if seed % 2 == 1 {
                act(&mut s, "a", Action::Rule { second: true });
            }
            let pids = s.order.clone();
            bot_playout::<G>(&mut s, &pids, 20000);
            assert_eq!(s.phase, Phase::Over, "{n} bots, seed {seed}");
            assert_eq!(s.played, 30 * s.rounds);
            assert!(!s.winners.is_empty());
            let right: u32 = s.seats.values().map(|x| x.right).sum();
            assert!(right > 5, "bots get some right");
            // And a rematch plays out too.
            act(&mut s, "a", Action::Rematch);
            bot_playout::<G>(&mut s, &pids, 20000);
            assert_eq!(s.phase, Phase::Over);
            assert_eq!(s.game, 2);
        }
    }
}

#[test]
fn bots_never_buzz_the_moment_a_clue_opens() {
    for seed in 0..30 {
        let mut s = new(4, 200 + seed);
        pick(&mut s, false);
        let before = json(&s);
        for p in s.order.clone() {
            let mut t: State = serde_json::from_str(&before).unwrap();
            let a = G::bot(&mut t, &p);
            assert!(matches!(a, Some(Action::Wait)), "{p}: {a:?}");
        }
        // One bot step later still nobody has buzzed.
        let next = json_bot_step::<G>(&before, "a").unwrap().unwrap();
        let t: State = serde_json::from_str(&next).unwrap();
        assert_eq!(t.phase, Phase::Buzz);
        assert_eq!(t.clock, 1);
    }
}

#[test]
fn bots_wait_for_a_human() {
    // a is a person; bots decide but the clue stays open for a.
    let mut ps = players(3);
    ps[1].bot = true;
    ps[2].bot = true;
    let mut s = G::setup(&ps, 300);
    s.control = 0;
    pick(&mut s, false);
    let bots = vec!["b".to_string(), "c".to_string()];
    bot_playout::<G>(&mut s, &bots, 200);
    // Either a bot buzzed in (and answered), or both passed and a still may buzz.
    if s.phase == Phase::Buzz {
        assert_eq!(s.eligible(), vec!["a"]);
        act(&mut s, "a", Action::Pass);
        assert_eq!(s.phase, Phase::Pick);
    } else {
        assert_eq!(s.phase, Phase::Pick);
    }
    // A human controller is never picked for.
    if ctrl(&s) == "a" {
        let before = json(&s);
        bot_playout::<G>(&mut s, &bots, 200);
        assert_eq!(before, json(&s));
    }
}

#[test]
fn bot_final_wagers_are_sensible() {
    let mut s = new(3, 400);
    clear_board(&mut s);
    s.seats.get_mut("a").unwrap().score = 2000;
    s.seats.get_mut("b").unwrap().score = 800;
    s.seats.get_mut("c").unwrap().score = -300;
    let wager = |s: &mut State, p: &str| match G::bot(s, p) {
        Some(Action::Wager { amount }) => amount,
        x => panic!("{x:?}"),
    };
    assert_eq!(wager(&mut s, "a"), 0, "a runaway leader risks nothing");
    assert_eq!(wager(&mut s, "b"), 800, "trailing goes all in");
    assert_eq!(wager(&mut s, "c"), 0);
    s.seats.get_mut("a").unwrap().score = 1000;
    assert_eq!(wager(&mut s, "a"), 601, "the leader covers a doubled second place");
}

// ----------------------------------------------------------------- views

#[test]
fn json_round_trip() {
    let mut s = new(4, 500);
    pick(&mut s, false);
    act(&mut s, "b", Action::Buzz);
    let j = json(&s);
    let back: State = serde_json::from_str(&j).unwrap();
    assert_eq!(j, json(&back));
    let next = couchlink_core::json_action::<G>(&j, "b", r#"{"type":"answer","opt":2}"#).unwrap();
    assert_ne!(next, j);
    assert!(couchlink_core::json_action::<G>(&j, "b", r#"{"type":"nope"}"#).is_err());
    couchlink_core::json_public_view::<G>(&j).unwrap();
    couchlink_core::json_private_view::<G>(&j, "zz").unwrap();
}

#[test]
fn spectators_get_a_view() {
    let s = new(2, 501);
    let v = serde_json::to_value(G::private_view(&s, "zz")).unwrap();
    assert_eq!(v["spectator"], true);
    assert!(v.get("me").is_none());
    assert!(v["board"].is_array());
}

/// Every object in a view: no key may hold the answer of an open clue.
fn keys(v: &Value, path: &str, out: &mut Vec<String>) {
    match v {
        Value::Object(m) => {
            for (k, x) in m {
                let p = format!("{path}.{k}");
                out.push(p.clone());
                keys(x, &p, out);
            }
        }
        Value::Array(a) => a.iter().for_each(|x| keys(x, &format!("{path}[]"), out)),
        _ => {}
    }
}

#[test]
fn views_never_leak_the_answer() {
    for n in [1, 3, 6] {
        let mut s = new(n, 600 + n as u64);
        act(&mut s, "a", Action::Rule { second: n == 3 });
        let pids = s.order.clone();
        let mut steps = 0;
        let mut seen_open = 0;
        while s.phase != Phase::Over && steps < 20000 {
            let mut acted = false;
            for p in &pids {
                let j = json(&s);
                if let Ok(Some(next)) = json_bot_step::<G>(&j, p) {
                    s = serde_json::from_str(&next).unwrap();
                    acted = true;
                    steps += 1;
                    check_views(&s, &pids);
                    if s.open.is_some() {
                        seen_open += 1;
                    }
                }
            }
            assert!(acted);
        }
        assert_eq!(s.phase, Phase::Over);
        assert!(seen_open > 30);
    }
}

fn check_views(s: &State, pids: &[String]) {
    let mut views = vec![serde_json::to_value(G::public_view(s)).unwrap()];
    for p in pids.iter().map(|p| p.as_str()).chain(["zz"]) {
        views.push(serde_json::to_value(G::private_view(s, p)).unwrap());
    }
    for v in &views {
        let mut ks = vec![];
        keys(v, "", &mut ks);
        for k in &ks {
            assert!(!k.starts_with(".clue.") || !k.contains("correct"), "open clue leaks {k}");
            assert!(!k.starts_with(".fin.") || !(k.contains("correct") || k.contains("picks") || k.contains("wagers")), "final leaks {k}");
            assert!(!k.contains("knows") && !k.contains("acc") && !k.contains("rng") && !k.contains("jackpot_cell"), "leaks {k}");
        }
        // The Jackpot cell is never marked before it is found.
        assert!(v.get("board").unwrap().to_string().find("jackpot").is_none());
        if let Some(o) = &s.open {
            if let Some(l) = v.get("last").filter(|l| !l.is_null()) {
                assert_ne!(l["seq"].as_u64(), Some(o.seq as u64), "the open clue's answer is not in last");
            }
        }
        if s.phase != Phase::Over {
            assert!(v["result"].is_null());
        }
    }
    // Others' final wagers and picks only on their own phone.
    if let Some(f) = &s.fin {
        for p in pids {
            let v = serde_json::to_value(G::private_view(s, p)).unwrap();
            assert_eq!(v["my_wager"].as_i64(), f.wagers.get(p).copied());
        }
    }
}

// ------------------------------------------------------- your own clues

/// A pasted board: `cats` full categories (three wrong answers in even
/// ones, two in odd ones) and `finals` final clues.
fn own_text(cats: usize, finals: usize) -> String {
    let mut t = String::from("# our board\n\n");
    for c in 0..cats {
        for r in 0..ROWS {
            let wrong = if c % 2 == 0 { format!("W{c}{r}x | W{c}{r}y | W{c}{r}z") } else { format!("W{c}{r}x | W{c}{r}y") };
            t += &format!("Cat{c} | Own clue {c}-{r}? | R{c}{r} | {wrong}\n");
        }
    }
    for f in 0..finals {
        t += &format!("Final | FinCat{f} | Own final {f}? | FR{f} | FW{f}a | FW{f}b | FW{f}c\n");
    }
    t
}

fn custom(s: &mut State, pid: &str, mode: ListMode, text: &str) {
    act(s, pid, Action::Custom { mode, text: text.to_string() });
}

#[test]
fn parse_reads_categories_finals_and_comments() {
    let p = custom::parse_board(&own_text(3, 2));
    assert_eq!(p.cats.len(), 3);
    assert_eq!(p.clues(), 15);
    assert_eq!(p.finals.len(), 2);
    assert!(p.skipped.is_empty(), "{:?}", p.skipped);
    assert_eq!(p.cats[0].clues[0], OwnClue { q: "Own clue 0-0?".into(), a: "R00".into(), w: vec!["W00x".into(), "W00y".into(), "W00z".into()] });
    assert_eq!(p.cats[1].clues[4].w.len(), 2);
    assert_eq!(p.finals[1].cat, "FinCat1");
    // Values by order; spaces collapsed; categories match ignoring case.
    let t = "  Rivers |  Longest   river? | Nile | Amazon | Rhine\nrivers|b?|1|2|3\nRIVERS|c?|1|2|3\nRivers|d?|1|2|3\nRivers|e?|1|2|3\n";
    let p = custom::parse_board(t);
    assert_eq!(p.cats.len(), 1);
    assert_eq!(p.cats[0].name, "Rivers");
    assert_eq!(p.cats[0].clues[0].q, "Longest river?");
    assert_eq!(p.cats[0].clues[4].q, "e?");
}

#[test]
fn parse_reports_skipped_lines() {
    let long = "x".repeat(custom::MAX_Q + 1);
    let mut t = own_text(1, 0);
    t += "Cat0 | sixth? | a | b | c\n"; // line 8: full already
    t += "Short | only? | a | b\n"; // too few fields
    t += "Short | q1? | a | b | b\n"; // answers differ
    t += "Short | q2? |  | b | c\n"; // empty field
    t += &format!("Short | {long} | a | b | c\n"); // too long
    t += "Short | q3? | a | b | c | d | e\n"; // too many fields
    t += "Half | q? | a | b | c\n"; // a short category
    t += "Final | q? | a | b\n"; // a final without a category
    let p = custom::parse_board(&t);
    assert_eq!(p.cats.len(), 1);
    assert!(p.finals.is_empty());
    let s = p.skipped.join("\n");
    assert!(s.contains("Line 8: Cat0 already has 5 clues"), "{s}");
    assert!(s.contains("Line 9: needs Category"), "{s}");
    assert!(s.contains("Line 10: the answers must all differ"), "{s}");
    assert!(s.contains("Line 11: a field is empty"), "{s}");
    assert!(s.contains("Line 12: the question is too long"), "{s}");
    assert!(s.contains("Line 13: needs Category"), "{s}");
    assert!(s.contains("Line 15: needs Final"), "{s}");
    assert!(s.contains("Half: 1 of 5 clues"), "{s}");
    assert_eq!(p.skipped.len(), 8);
}

#[test]
fn parse_caps_size() {
    let big = own_text(120, 0);
    let p = custom::parse_board(&big);
    assert!(p.clues() <= custom::MAX_CLUES);
    assert!(p.skipped.iter().any(|x| x.contains("limit")));
    let huge = "y".repeat(custom::MAX_TEXT * 3);
    let p = custom::parse_board(&huge);
    assert!(p.cats.is_empty() && p.skipped.len() == 1);
}

#[test]
fn mine_needs_two_full_categories() {
    let mut s = new(2, 700);
    illegal(&mut s, "b", Action::Custom { mode: ListMode::Mine, text: own_text(1, 1) });
    illegal(&mut s, "b", Action::Custom { mode: ListMode::Mix, text: "nonsense".into() });
    custom(&mut s, "b", ListMode::Mine, &own_text(2, 0));
    assert_eq!(s.mode, ListMode::Mine);
    assert_eq!(s.board.cats.len(), 2, "a smaller board shows fewer columns");
    assert!(s.board.cats.iter().all(|c| matches!(c, Cat::Own { .. })));
    assert_eq!(s.board.left(), 2 * ROWS);
    assert!(s.board.jackpot.0 < 2 && s.board.jackpot.1 >= 1);
    let v = G::public_view(&s);
    assert_eq!((v.list.cats, v.list.clues, v.list.by.as_deref()), (2, 10, Some("b")));
    assert!(!v.can_rule, "no second board to play");
    act(&mut s, "a", Action::Rule { second: true });
    assert_eq!(s.rounds, 1);
}

#[test]
fn mine_deals_round_two_from_spare_categories() {
    let mut s = new(3, 701);
    act(&mut s, "a", Action::Rule { second: true });
    custom(&mut s, "c", ListMode::Mine, &own_text(9, 0));
    assert_eq!(s.board.cats.len(), COLS);
    assert_eq!(s.next_cats.len(), 3);
    assert_eq!(s.rounds, 2);
    let all: HashSet<Cat> = s.board.cats.iter().chain(&s.next_cats).copied().collect();
    assert_eq!(all.len(), 9);
    clear_board(&mut s);
    assert_eq!(s.round, 2);
    assert_eq!(s.board.cats.len(), 3);
    clear_board(&mut s);
    assert_eq!(s.phase, Phase::FinalWager);
    // Seven categories: no lone one-column second board.
    let mut s = new(2, 702);
    custom(&mut s, "a", ListMode::Mine, &own_text(7, 0));
    assert!(s.next_cats.is_empty());
    // A Mine table that turned the rule on before pasting a small board.
    let mut s = new(2, 703);
    act(&mut s, "a", Action::Rule { second: true });
    custom(&mut s, "a", ListMode::Mine, &own_text(3, 0));
    assert_eq!(s.rounds, 1);
}

#[test]
fn mix_fills_the_board_with_built_in_categories() {
    for seed in 0..10 {
        let mut s = new(2, 710 + seed);
        custom(&mut s, "a", ListMode::Mix, &own_text(2, 0));
        assert_eq!(s.board.cats.len(), COLS);
        let own = s.board.cats.iter().filter(|c| matches!(c, Cat::Own { .. })).count();
        assert_eq!(own, 2);
        assert_eq!(s.next_cats.len(), COLS);
        assert!(s.next_cats.iter().all(|c| matches!(c, Cat::Bank(_))));
        let all: HashSet<Cat> = s.board.cats.iter().chain(&s.next_cats).copied().collect();
        assert_eq!(all.len(), 2 * COLS);
    }
    // A built-in category of the same name stays off the board.
    for seed in 0..10 {
        let mut s = new(2, 722 + seed);
        custom(&mut s, "a", ListMode::Mix, &own_text(2, 0).replace("Cat0", "numbers"));
        for c in s.board.cats.iter().chain(&s.next_cats) {
            if let Cat::Bank(k) = c {
                assert_ne!(packs::bank()[*k].name, "Numbers");
            }
        }
    }
    // A final clue alone is enough for Mix: built-in board, own final.
    let mut s = new(2, 720);
    custom(&mut s, "a", ListMode::Mix, &own_text(0, 1));
    assert!(s.board.cats.iter().all(|c| matches!(c, Cat::Bank(_))));
    clear_board(&mut s);
    assert_eq!(G::public_view(&s).fin.unwrap().cat, "FinCat0");
    // Back to built-in forgets the room's clues.
    let mut s = new(2, 721);
    custom(&mut s, "a", ListMode::Mine, &own_text(3, 1));
    custom(&mut s, "b", ListMode::Builtin, "");
    assert!(s.own.is_empty() && s.own_finals.is_empty() && s.list_by.is_none());
    assert_eq!(s.board.cats.len(), COLS);
}

#[test]
fn own_clues_play_with_three_options_and_the_jackpot() {
    let mut s = new(2, 730);
    custom(&mut s, "a", ListMode::Mine, &own_text(2, 1));
    // Category 1 (two wrong answers each) is wherever Cat1 landed.
    let col = (0..2).find(|&c| s.cat_name(c) == "Cat1").unwrap();
    let c = ctrl(&s);
    let row = if s.board.jackpot == (col, 0) { 1 } else { 0 };
    act(&mut s, &c, Action::Pick { col, row });
    assert!(!s.open.as_ref().unwrap().jackpot);
    let o = s.open.as_ref().unwrap();
    assert_eq!(o.opts.len(), 3);
    assert_eq!(o.opts[o.correct], format!("R1{row}"));
    illegal(&mut s, "a", Action::Custom { mode: ListMode::Builtin, text: String::new() });
    // Wrong once: two left, others may buzz; wrong twice: revealed.
    act(&mut s, "a", Action::Buzz);
    let w = wrong_opt(&s);
    act(&mut s, "a", Action::Answer { opt: w });
    assert_eq!(s.phase, Phase::Buzz);
    act(&mut s, "b", Action::Buzz);
    let w = wrong_opt(&s);
    act(&mut s, "b", Action::Answer { opt: w });
    assert_eq!(s.phase, Phase::Pick);
    assert_eq!(s.last.as_ref().unwrap().answer, format!("R1{row}"));
    // The Jackpot sits on one of the room's clues.
    let (jc, jr) = s.board.jackpot;
    assert!(matches!(s.board.cats[jc], Cat::Own { .. }));
    let c = ctrl(&s);
    act(&mut s, &c, Action::Pick { col: jc, row: jr });
    assert_eq!(s.phase, Phase::Wager);
    // The final is the room's own.
    let host = s.host.clone();
    act(&mut s, &host, Action::Reveal);
    clear_board(&mut s);
    assert_eq!(s.phase, Phase::FinalWager);
    act(&mut s, &host, Action::Reveal);
    let v = G::public_view(&s);
    assert_eq!(v.fin.as_ref().unwrap().text, "Own final 0?");
    act(&mut s, &host, Action::Reveal);
    assert_eq!(s.result.as_ref().unwrap().answer, "FR0");
}

#[test]
fn rematch_keeps_the_rooms_clues() {
    let mut s = new(2, 740);
    custom(&mut s, "b", ListMode::Mine, &own_text(4, 2));
    let pids = s.order.clone();
    bot_playout::<G>(&mut s, &pids, 20000);
    assert_eq!(s.phase, Phase::Over);
    act(&mut s, "a", Action::Rematch);
    assert_eq!(s.mode, ListMode::Mine);
    assert_eq!(s.own.len(), 4);
    assert_eq!(s.board.cats.len(), 4);
    assert!(G::public_view(&s).can_custom);
}

#[test]
fn bots_finish_games_with_own_clues() {
    for n in 1..=8 {
        for seed in 0..3u64 {
            let mut s = new(n, 750 + seed + 10 * n as u64);
            let (mode, cats) = match seed {
                0 => (ListMode::Mine, 2),
                1 => (ListMode::Mine, 14),
                _ => (ListMode::Mix, 3),
            };
            act(&mut s, "a", Action::Rule { second: true });
            custom(&mut s, "a", mode, &own_text(cats, 1));
            let pids = s.order.clone();
            bot_playout::<G>(&mut s, &pids, 30000);
            assert_eq!(s.phase, Phase::Over, "{n} bots, {mode:?}");
            assert!(!s.winners.is_empty());
            let want = if seed == 0 { 10 } else { 60 };
            assert_eq!(s.played, want);
            assert!(s.result.as_ref().unwrap().cat.starts_with("FinCat"));
        }
    }
}

#[test]
fn bots_rarely_know_the_rooms_answers() {
    // Every clue is the room's own: bots answer right far less often.
    let rate = |s: &State| {
        let r: u32 = s.seats.values().map(|x| x.right).sum();
        let w: u32 = s.seats.values().map(|x| x.wrong).sum();
        (r, r + w)
    };
    let (mut own, mut bank) = ((0, 0), (0, 0));
    for seed in 0..12 {
        let mut s = new(4, 800 + seed);
        custom(&mut s, "a", ListMode::Mine, &own_text(6, 0));
        let pids = s.order.clone();
        bot_playout::<G>(&mut s, &pids, 30000);
        let (r, n) = rate(&s);
        own = (own.0 + r, own.1 + n);
        let mut s = new(4, 800 + seed);
        bot_playout::<G>(&mut s, &pids, 30000);
        let (r, n) = rate(&s);
        bank = (bank.0 + r, bank.1 + n);
    }
    let (o, b) = (own.0 as f64 / own.1 as f64, bank.0 as f64 / bank.1 as f64);
    assert!(o > 0.3 && o < 0.65 && b > 0.75, "own {o:.2} vs bank {b:.2}");
}

#[test]
fn a_bot_controller_holds_the_first_pick_while_someone_edits() {
    let mut ps = players(2);
    ps[1].bot = true;
    let mut s = G::setup(&ps, 900);
    s.control = 1;
    act(&mut s, "a", Action::Edit { on: true });
    assert_eq!(G::public_view(&s).editing, vec!["a"]);
    let bots = vec!["b".to_string()];
    bot_playout::<G>(&mut s, &bots, 50);
    assert_eq!(s.played, 0);
    assert!(s.open.is_none(), "still waiting");
    custom(&mut s, "a", ListMode::Mine, &own_text(3, 0));
    assert!(s.editing.is_empty());
    bot_playout::<G>(&mut s, &bots, 5);
    assert!(s.open.is_some(), "picks once the editor is closed");
    // Editing is only possible during setup and ends with the first pick.
    illegal(&mut s, "a", Action::Edit { on: true });
    // A player who leaves with the editor open: the bot closes it.
    let mut s = G::setup(&ps, 901);
    act(&mut s, "a", Action::Edit { on: true });
    assert!(matches!(G::bot(&mut s, "a"), Some(Action::Edit { on: false })));
    act(&mut s, "a", Action::Edit { on: false });
    assert!(s.editing.is_empty());
    // And a forgotten editor does not hold the game for ever.
    let mut s = G::setup(&ps, 902);
    s.control = 1;
    act(&mut s, "a", Action::Edit { on: true });
    bot_playout::<G>(&mut s, &bots, EDIT_HOLD as usize + 10);
    assert!(s.played > 0 || s.open.is_some());
}

#[test]
fn own_clues_never_show_before_they_are_played() {
    for (mode, cats) in [(ListMode::Mine, 9), (ListMode::Mix, 2)] {
        let mut s = new(3, 950);
        act(&mut s, "a", Action::Rule { second: true });
        custom(&mut s, "b", mode, &own_text(cats, 2));
        let pids = s.order.clone();
        let mut steps = 0;
        while s.phase != Phase::Over && steps < 30000 {
            let mut acted = false;
            for p in &pids {
                let j = json(&s);
                if let Ok(Some(next)) = json_bot_step::<G>(&j, p) {
                    s = serde_json::from_str(&next).unwrap();
                    acted = true;
                    steps += 1;
                    check_views(&s, &pids);
                    check_own_hidden(&s, &pids);
                }
            }
            assert!(acted);
        }
        assert_eq!(s.phase, Phase::Over);
    }
}

/// No view holds the text of a clue of the room's own that is not on the
/// screen yet: unplayed questions and answers, round-two categories, the
/// final before its turn.
fn check_own_hidden(s: &State, pids: &[String]) {
    let mut views = vec![serde_json::to_string(&G::public_view(s)).unwrap()];
    for p in pids.iter().map(|p| p.as_str()).chain(["zz"]) {
        views.push(serde_json::to_string(&G::private_view(s, p)).unwrap());
    }
    let open = s.open.as_ref().filter(|_| s.phase != Phase::Wager).map(|o| (o.col, o.row));
    let mut hidden: Vec<String> = vec![];
    for (c, cat) in s.board.cats.iter().enumerate() {
        if let Cat::Own { own } = cat {
            for (r, cl) in s.own[*own].clues.iter().enumerate() {
                if open != Some((c, r)) && !s.board.used[c][r] {
                    hidden.push(format!("\"{}\"", cl.q));
                    hidden.push(format!("\"{}\"", cl.a));
                }
            }
        }
    }
    for cat in &s.next_cats {
        if let Cat::Own { own } = cat {
            hidden.push(format!("\"{}\"", s.own[*own].name));
            hidden.push(format!("\"{}\"", s.own[*own].clues[0].q));
        }
    }
    let final_up = matches!(s.phase, Phase::FinalAnswer | Phase::Over);
    let final_cat = matches!(s.phase, Phase::FinalWager | Phase::FinalAnswer | Phase::Over);
    for f in &s.own_finals {
        if !final_up {
            hidden.push(format!("\"{}\"", f.clue.q));
            hidden.push(format!("\"{}\"", f.clue.a));
        }
        if !final_cat {
            hidden.push(format!("\"{}\"", f.cat));
        }
    }
    for v in &views {
        for h in &hidden {
            assert!(!v.contains(h.as_str()), "{:?}: view shows {h}", s.phase);
        }
    }
}

// ------------------------------------------------------------------ packs

fn ids(v: &[&str]) -> Vec<String> {
    v.iter().map(|s| s.to_string()).collect()
}

#[test]
fn every_pack_parses_with_no_duplicates() {
    let files = couchlink_content::pack_list(packs::PACKS_JSON).unwrap();
    assert_eq!(files, packs::PACK_FILES.iter().map(|f| f.0).collect::<Vec<_>>());
    let all: Vec<packs::Pack> = couchlink_content::parse_all(packs::PACK_FILES).unwrap();
    assert_eq!(all.len(), packs::packs().len(), "every pack loads");
    for p in &all {
        assert!(p.categories.iter().all(|c| c.clues.len() == ROWS), "{}: five clues a category", p.id);
        let dup = couchlink_content::duplicates(p.categories.iter().map(|c| &c.name));
        assert!(dup.is_empty(), "{}: duplicate categories {dup:?}", p.id);
        let clues = p.categories.iter().flat_map(|c| c.clues.iter().map(|q| &q.q)).chain(p.finals.iter().map(|f| &f.clue.q));
        let dup = couchlink_content::duplicates(clues);
        assert!(dup.is_empty(), "{}: duplicate clues {dup:?}", p.id);
    }
    assert!(all.iter().any(|p| p.default));
}

/// The clues as they were before they moved to content/game-show: the
/// default packs deal exactly the same boards.
#[test]
fn default_packs_are_the_old_bank() {
    assert_eq!(packs::packs().iter().map(|p| p.id.as_str()).collect::<Vec<_>>(), vec!["base"]);
    assert_eq!((packs::bank().len(), packs::finals().len()), (18, 8));
    assert_eq!(packs::bank()[0].name, "Space");
    assert_eq!(packs::bank()[0].clues[0].a, "The Sun");
    assert_eq!(packs::finals()[0].cat, "Planets");
    let on = packs::default_packs();
    assert_eq!(packs::pool_cats(&on), (0..18).collect::<Vec<_>>());
    assert_eq!(packs::pool_finals(&on), (0..8).collect::<Vec<_>>());
    let s = new(3, 5);
    assert_eq!(s.packs, on);
    let v = G::public_view(&s);
    assert_eq!(v.list.builtin, 90);
    assert_eq!((v.packs.len(), v.packs[0].count, v.packs[0].on), (1, 90, true));
}

#[test]
fn packs_toggle_before_the_first_clue_only() {
    let mut s = new(3, 11);
    let host = s.host.clone();
    let other = s.order.iter().find(|p| **p != host && **p != ctrl(&s)).unwrap().clone();
    illegal(&mut s, &other, Action::Packs { ids: ids(&["base"]) });
    illegal(&mut s, &host, Action::Packs { ids: vec![] });
    illegal(&mut s, &host, Action::Packs { ids: ids(&["nope"]) });
    // Choosing again re-deals from the packs on.
    act(&mut s, &host, Action::Packs { ids: ids(&["base", "nope"]) });
    assert_eq!(s.packs, ids(&["base"]));
    assert_eq!(s.board.cats.len(), COLS);
    assert!(s.board.cats.iter().chain(&s.next_cats).all(|c| matches!(c, Cat::Bank(k) if *k < packs::bank().len())));
    let c = ctrl(&s);
    act(&mut s, &c, Action::Packs { ids: ids(&["base"]) });
    pick(&mut s, false);
    illegal(&mut s, &host, Action::Packs { ids: ids(&["base"]) });
}

#[test]
fn packs_combine_with_own_clues() {
    let mut s = new(2, 31);
    let host = s.host.clone();
    act(&mut s, &host, Action::Packs { ids: ids(&["base"]) });
    custom(&mut s, "a", ListMode::Mix, &own_text(2, 0));
    let v = G::public_view(&s);
    assert_eq!((v.list.cats, v.list.builtin), (2, 90));
    assert!(s.board.cats.iter().any(|c| matches!(c, Cat::Bank(_))), "Mix fills up from the packs");
    custom(&mut s, "a", ListMode::Mine, &own_text(2, 0));
    assert!(s.board.cats.iter().all(|c| matches!(c, Cat::Own { .. })), "Mine only ignores the packs");
    assert_eq!(s.packs, ids(&["base"]));
}
