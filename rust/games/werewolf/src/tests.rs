use super::*;
use couchlink_core::{bot_playout, json_action, json_bot_step, json_private_view, json_public_view, json_setup, players};
use serde_json::{json, Value};

use Role::*;

fn act(s: &mut State, pid: &str, a: Value) {
    Werewolf::action(s, pid, serde_json::from_value(a).unwrap());
}
fn pick(s: &mut State, pid: &str, t: &str) {
    act(s, pid, json!({"type": "pick", "target": t}));
}
fn vote(s: &mut State, pid: &str, t: &str) {
    act(s, pid, json!({"type": "vote", "target": t}));
}
fn skip(s: &mut State, pid: &str) {
    act(s, pid, json!({"type": "skip"}));
}

/// A game with fixed roles for pids a, b, c… already in night 1.
fn game(roles: &[Role]) -> State {
    let mut s = Werewolf::setup(&players(roles.len()), 1);
    for (p, r) in s.order.clone().iter().zip(roles) {
        s.seats.get_mut(p).unwrap().role = *r;
    }
    for p in s.order.clone() {
        act(&mut s, &p, json!({"type": "ready"}));
    }
    assert_eq!(s.phase, Phase::Night);
    s
}

/// a = wolf, b = seer, c = doctor, d and e villagers.
fn five() -> State {
    game(&[Wolf, Seer, Doctor, Villager, Villager])
}

/// Everyone except `except` taps someone harmless (villagers and seer pick a).
fn others_tap(s: &mut State, skip_pids: &[&str]) {
    for p in s.order.clone() {
        if skip_pids.contains(&p.as_str()) || !s.alive(&p) {
            continue;
        }
        let t = s.night_targets(&p)[0].clone();
        pick(s, &p, &t);
    }
}

#[test]
fn role_counts_per_player_count() {
    let count = |v: &[Role], r: Role| v.iter().filter(|&&x| x == r).count();
    for n in 5..=8 {
        let m = role_mix(n);
        assert_eq!(m.len(), n);
        assert_eq!(count(&m, Wolf), if n >= 7 { 2 } else { 1 }, "{n} players");
        assert_eq!(count(&m, Seer), 1);
        assert_eq!(count(&m, Doctor), 1);
        assert_eq!(count(&m, Villager), n - 2 - count(&m, Wolf));
        // The deal itself uses the same mix.
        for seed in 0..10 {
            let s = Werewolf::setup(&players(n), seed);
            let dealt: Vec<Role> = s.seats.values().map(|x| x.role).collect();
            assert_eq!(count(&dealt, Wolf), count(&m, Wolf));
            assert_eq!(count(&dealt, Seer), 1);
            assert_eq!(count(&dealt, Doctor), 1);
            assert_eq!(s.phase, Phase::Roles);
        }
    }
}

#[test]
fn deal_is_shuffled() {
    let wolves: std::collections::BTreeSet<String> = (0..30)
        .map(|seed| {
            let s = Werewolf::setup(&players(6), seed);
            s.order.iter().find(|p| s.seats[*p].role == Wolf).unwrap().clone()
        })
        .collect();
    assert!(wolves.len() > 3);
}

#[test]
fn night_starts_when_everyone_has_seen_their_role() {
    let mut s = Werewolf::setup(&players(5), 3);
    for p in ["a", "b", "c", "d"] {
        act(&mut s, p, json!({"type": "ready"}));
    }
    assert_eq!(s.phase, Phase::Roles);
    pick(&mut s, "a", "b");
    assert!(s.wolf_picks.is_empty() && s.night_picks.is_empty(), "no picks before the night");
    act(&mut s, "e", json!({"type": "ready"}));
    assert_eq!(s.phase, Phase::Night);
    assert_eq!(s.round, 1);
}

#[test]
fn night_kill_and_seer_result() {
    let mut s = five();
    pick(&mut s, "b", "a"); // the seer looks at the wolf
    assert_eq!(s.peeks, vec![Peek { night: 1, target: "a".into(), wolf: true }]);
    pick(&mut s, "c", "c"); // the doctor protects themself
    pick(&mut s, "e", "b");
    pick(&mut s, "a", "d");
    assert_eq!(s.phase, Phase::Night, "waits for the last villager");
    pick(&mut s, "d", "e");
    assert_eq!(s.phase, Phase::Day);
    assert!(!s.alive("d"));
    assert_eq!(s.seats["d"].buzz, 1);
    let dawn = s.dawns.last().unwrap();
    assert_eq!(dawn.victim.as_deref(), Some("d"));
    assert_eq!(dawn.role, Some(Villager));
    assert!(!dawn.saved);
    let v = serde_json::to_value(Werewolf::private_view(&s, "b")).unwrap();
    assert_eq!(v["peeks"][0]["wolf"], true);
    let v = serde_json::to_value(Werewolf::private_view(&s, "e")).unwrap();
    assert_eq!(v["peeks"].as_array().unwrap().len(), 0, "only the seer sees results");
}

#[test]
fn doctor_saves_the_victim() {
    let mut s = five();
    pick(&mut s, "a", "e");
    pick(&mut s, "c", "e");
    others_tap(&mut s, &["a", "c"]);
    assert_eq!(s.phase, Phase::Day);
    assert!(s.alive("e"));
    assert_eq!(s.seats["e"].buzz, 0);
    let dawn = s.dawns.last().unwrap();
    assert!(dawn.saved && dawn.victim.is_none() && dawn.role.is_none());
}

#[test]
fn doctor_cannot_protect_the_same_player_twice_in_a_row() {
    let mut s = five();
    pick(&mut s, "c", "d");
    pick(&mut s, "a", "e");
    others_tap(&mut s, &["a", "c"]);
    assert!(!s.alive("e"));
    // Day 1: skip.
    for p in s.living() {
        skip(&mut s, &p);
    }
    assert_eq!(s.phase, Phase::Night);
    assert_eq!(s.round, 2);
    assert!(!s.night_targets("c").contains(&"d".to_string()));
    pick(&mut s, "c", "d");
    assert!(!s.night_picks.contains_key("c"), "same protection refused");
    pick(&mut s, "c", "b");
    assert_eq!(s.night_picks.get("c").map(String::as_str), Some("b"));
    let v = serde_json::to_value(Werewolf::private_view(&s, "c")).unwrap();
    assert_eq!(v["doctor_last"], "d");
}

#[test]
fn wolves_must_agree() {
    // a, b wolves; c seer; d doctor; e, f, g villagers.
    let mut s = game(&[Wolf, Wolf, Seer, Doctor, Villager, Villager, Villager]);
    pick(&mut s, "a", "b");
    assert!(s.wolf_picks.is_empty(), "wolves cannot pick a wolf");
    others_tap(&mut s, &["a", "b"]);
    pick(&mut s, "a", "e");
    pick(&mut s, "b", "f");
    assert_eq!(s.phase, Phase::Night, "disagreeing wolves keep the night going");
    let v = serde_json::to_value(Werewolf::private_view(&s, "a")).unwrap();
    assert_eq!(v["pack"], json!(["b"]));
    assert_eq!(v["pack_picks"]["b"], "f", "wolves see each other's picks");
    assert_eq!(v["agreed"], false);
    let v = serde_json::to_value(Werewolf::private_view(&s, "e")).unwrap();
    assert_eq!(v["pack_picks"], json!({}));
    assert_eq!(v["pack"], json!([]));
    pick(&mut s, "a", "f");
    assert_eq!(s.phase, Phase::Day);
    assert!(!s.alive("f"));
}

#[test]
fn non_wolf_picks_are_final_and_must_be_legal() {
    let mut s = five();
    pick(&mut s, "d", "d");
    assert!(!s.night_picks.contains_key("d"), "a villager cannot tap themself");
    pick(&mut s, "d", "zz");
    assert!(!s.night_picks.contains_key("d"));
    pick(&mut s, "d", "a");
    pick(&mut s, "d", "b");
    assert_eq!(s.night_picks["d"], "a");
    pick(&mut s, "b", "e");
    pick(&mut s, "b", "a");
    assert_eq!(s.peeks.len(), 1, "the seer looks once a night");
}

fn day_one() -> State {
    // Wolf a kills e; everyone else lives.
    let mut s = five();
    pick(&mut s, "a", "e");
    pick(&mut s, "c", "c");
    others_tap(&mut s, &["a", "c"]);
    assert_eq!(s.phase, Phase::Day);
    s
}

#[test]
fn day_vote_eliminates_the_most_voted() {
    let mut s = day_one();
    vote(&mut s, "a", "d");
    vote(&mut s, "b", "d");
    vote(&mut s, "c", "d");
    let v = serde_json::to_value(Werewolf::public_view(&s)).unwrap();
    assert_eq!(v["tally"]["d"], 3, "live tally");
    assert_eq!(v["seats"]["a"]["voted"], true);
    assert!(!v.to_string().contains("ballots\":{\"a"), "who voted for whom stays hidden");
    vote(&mut s, "d", "a");
    assert_eq!(s.phase, Phase::Night);
    assert!(!s.alive("d"));
    let verdict = s.verdicts.last().unwrap();
    assert_eq!(verdict.out.as_deref(), Some("d"));
    assert_eq!(verdict.role, Some(Villager));
    assert_eq!(verdict.ballots["d"].as_deref(), Some("a"));
    assert!(!verdict.forced && !verdict.tie);
    assert_eq!(s.round, 2);
}

#[test]
fn ties_and_skips_eliminate_nobody() {
    let mut s = day_one();
    vote(&mut s, "a", "b");
    vote(&mut s, "b", "a");
    vote(&mut s, "c", "a");
    vote(&mut s, "d", "b");
    assert_eq!(s.phase, Phase::Night);
    assert_eq!(s.living().len(), 4);
    assert!(s.verdicts[0].tie && s.verdicts[0].out.is_none());

    let mut s = day_one();
    skip(&mut s, "a");
    skip(&mut s, "b");
    vote(&mut s, "c", "a");
    skip(&mut s, "d");
    assert_eq!(s.living().len(), 4, "skip on top");
    assert!(!s.verdicts[0].tie);
    assert_eq!(s.verdicts[0].ballots["a"], None);
}

#[test]
fn votes_can_change_until_the_vote_closes() {
    let mut s = day_one();
    vote(&mut s, "b", "d");
    vote(&mut s, "b", "a");
    assert_eq!(s.votes["b"].as_deref(), Some("a"));
    vote(&mut s, "b", "b");
    assert_eq!(s.votes["b"].as_deref(), Some("a"), "no voting for yourself");
}

#[test]
fn host_can_end_the_vote() {
    let mut s = day_one();
    assert_eq!(s.host, "a");
    vote(&mut s, "b", "a");
    vote(&mut s, "c", "a");
    act(&mut s, "b", json!({"type": "close"}));
    assert_eq!(s.phase, Phase::Day, "only the host may close");
    act(&mut s, "a", json!({"type": "close"}));
    assert_eq!(s.phase, Phase::Over, "the wolf was voted out");
    assert_eq!(s.winner, Some(Team::Village));
    assert!(s.verdicts[0].forced);
}

#[test]
fn host_is_the_first_human() {
    let mut ps = players(5);
    ps[0].bot = true;
    ps[1].bot = true;
    assert_eq!(Werewolf::setup(&ps, 1).host, "c");
}

#[test]
fn village_wins_when_the_wolves_are_dead() {
    let mut s = day_one();
    for p in ["b", "c", "d"] {
        vote(&mut s, p, "a");
    }
    vote(&mut s, "a", "b");
    assert_eq!(s.phase, Phase::Over);
    assert_eq!(s.winner, Some(Team::Village));
    let v = serde_json::to_value(Werewolf::public_view(&s)).unwrap();
    assert_eq!(v["seats"]["b"]["role"], "seer", "every role revealed at the end");
}

#[test]
fn wolves_win_when_they_equal_the_rest() {
    let mut s = day_one(); // a wolf; b, c, d alive
    vote(&mut s, "a", "b");
    vote(&mut s, "b", "c");
    vote(&mut s, "c", "b");
    vote(&mut s, "d", "b");
    assert!(!s.alive("b"));
    assert_eq!(s.phase, Phase::Night);
    // Night 2: a kills d, the doctor protects themself again… not allowed: c protected c.
    pick(&mut s, "c", "c");
    assert!(!s.night_picks.contains_key("c"));
    pick(&mut s, "c", "a");
    pick(&mut s, "d", "a");
    pick(&mut s, "a", "d");
    assert_eq!(s.phase, Phase::Over);
    assert_eq!(s.winner, Some(Team::Wolves));
}

#[test]
fn dead_players_cannot_act() {
    let mut s = day_one(); // e is dead
    vote(&mut s, "e", "a");
    skip(&mut s, "e");
    assert!(s.votes.is_empty());
    for p in ["a", "b", "c"] {
        skip(&mut s, p);
    }
    assert_eq!(s.phase, Phase::Day, "the dead do not count towards the vote");
    skip(&mut s, "d");
    assert_eq!(s.phase, Phase::Night);
    pick(&mut s, "e", "a");
    assert!(s.night_picks.is_empty());
    assert!(s.night_targets("e").is_empty());
    let mut t = s.clone();
    assert!(Werewolf::bot(&mut t, "e").is_none());
    let v = serde_json::to_value(Werewolf::private_view(&s, "e")).unwrap();
    assert_eq!(v["alive"], false);
    assert_eq!(v["ghost"]["a"], "wolf", "ghosts see every role");
}

#[test]
fn unseated_players_get_a_spectator_view_and_cannot_act() {
    let mut s = five();
    pick(&mut s, "zz", "a");
    assert!(s.night_picks.is_empty());
    let v = serde_json::to_value(Werewolf::private_view(&s, "zz")).unwrap();
    assert_eq!(v["spectator"], true);
    assert!(v.get("role").is_none());
    assert!(v.get("ghost").is_none());
}

#[test]
fn rematch_deals_again() {
    let mut s = day_one();
    for p in ["b", "c", "d"] {
        vote(&mut s, p, "a");
    }
    vote(&mut s, "a", "b");
    assert_eq!(s.phase, Phase::Over);
    let mut deals = std::collections::BTreeSet::new();
    for _ in 0..8 {
        act(&mut s, "c", json!({"type": "rematch"}));
        assert_eq!(s.phase, Phase::Roles);
        assert!(s.seats.values().all(|x| x.alive && !x.ready));
        assert!(s.dawns.is_empty() && s.verdicts.is_empty() && s.peeks.is_empty() && s.winner.is_none());
        assert_eq!(s.round, 1);
        deals.insert(s.order.iter().map(|p| format!("{:?}", s.seats[p].role)).collect::<Vec<_>>().join(","));
        s.phase = Phase::Over;
    }
    assert!(deals.len() > 1, "new deals");
    act(&mut s, "c", json!({"type": "rematch"}));
    act(&mut s, "c", json!({"type": "rematch"}));
    assert_eq!(s.phase, Phase::Roles, "rematch only from the end screen");
}

#[test]
fn public_view_never_holds_living_roles() {
    // Swapping the roles of living players must not change what the main screen sees,
    // nor what an uninvolved living villager's phone sees.
    // (players, role swaps, an uninvolved living villager)
    for (n, swaps, watcher) in [(5, vec![("a", "b")], "d"), (7, vec![("a", "e"), ("c", "d")], "f")] {
        let roles: Vec<Role> = role_mix(n);
        let mut s = game(&roles);
        // a(,b) wolves, then seer, doctor, villagers. Get to day 1 with a death.
        let victim = s.order.last().unwrap().clone();
        for w in s.living_wolves() {
            pick(&mut s, &w, &victim);
        }
        for p in s.order.clone() {
            if s.role(&p) != Some(Wolf) {
                let t = s.night_targets(&p).into_iter().find(|t| *t != victim).unwrap();
                pick(&mut s, &p, &t);
            }
        }
        assert_eq!(s.phase, Phase::Day, "{n}");
        vote(&mut s, "c", "d");
        let watcher = watcher.to_string();
        assert_eq!(s.role(&watcher), Some(Villager));
        let before_tv = serde_json::to_string(&Werewolf::public_view(&s)).unwrap();
        let before_ph = serde_json::to_string(&Werewolf::private_view(&s, &watcher)).unwrap();
        let mut t = s.clone();
        for (x, y) in &swaps {
            let rx = t.seats[*x].role;
            let ry = t.seats[*y].role;
            t.seats.get_mut(*x).unwrap().role = ry;
            t.seats.get_mut(*y).unwrap().role = rx;
        }
        assert_eq!(serde_json::to_string(&Werewolf::public_view(&t)).unwrap(), before_tv, "{n}: TV leaks a role");
        assert_eq!(serde_json::to_string(&Werewolf::private_view(&t, &watcher)).unwrap(), before_ph, "{n}: phone leaks a role");

        // And directly: no living seat has a role on the main screen.
        let v = serde_json::to_value(Werewolf::public_view(&s)).unwrap();
        for p in s.living() {
            assert!(v["seats"][&p]["role"].is_null());
        }
        assert_eq!(v["seats"][&victim]["role"], "villager");
        // Other living players' phones show only their own role.
        for p in s.living() {
            let pv = serde_json::to_value(Werewolf::private_view(&s, &p)).unwrap();
            assert!(pv["ghost"].is_null());
            for q in s.living() {
                assert!(pv["seats"][&q]["role"].is_null());
            }
        }
    }
}

#[test]
fn night_view_hides_who_is_still_picking() {
    let mut s = five();
    pick(&mut s, "a", "d");
    let v = serde_json::to_value(Werewolf::public_view(&s)).unwrap();
    assert_eq!(v["acted_in"], 1);
    assert!(!v.to_string().contains("\"d\":\"") && v.get("wolf_picks").is_none());
}

#[test]
fn bots_play_whole_games() {
    let mut wins = [0, 0];
    for n in 5..=8 {
        for seed in 0..40 {
            let mut s = Werewolf::setup(&players(n), seed);
            let pids = s.order.clone();
            let steps = bot_playout::<Werewolf>(&mut s, &pids, 5000);
            assert_eq!(s.phase, Phase::Over, "{n} players, seed {seed}");
            assert!(steps < 5000);
            match s.winner.unwrap() {
                Team::Village => wins[0] += 1,
                Team::Wolves => wins[1] += 1,
            }
        }
    }
    assert!(wins[0] > 10 && wins[1] > 10, "both sides win sometimes: {wins:?}");
}

#[test]
fn bots_play_their_roles() {
    // A wolf bot never targets a wolf and follows its pack; the doctor never
    // repeats; the seer votes for a wolf it found.
    let mut s = game(&[Wolf, Wolf, Seer, Doctor, Villager, Villager, Villager]);
    pick(&mut s, "a", "g");
    let Some(Action::Pick { target }) = Werewolf::bot(&mut s, "b") else { panic!() };
    assert_eq!(target, "g", "follows the pack");
    for _ in 0..30 {
        let mut t = s.clone();
        let Some(Action::Pick { target }) = Werewolf::bot(&mut t, "c") else { panic!() };
        assert_ne!(target, "c");
        let mut t = s.clone();
        t.doctor_last = Some("e".into());
        let Some(Action::Pick { target }) = Werewolf::bot(&mut t, "d") else { panic!() };
        assert_ne!(target, "e");
    }
    // Bots do one thing at a time and nothing once done.
    pick(&mut s, "b", "g");
    assert!(Werewolf::bot(&mut s, "a").is_none());
    assert!(Werewolf::bot(&mut s, "b").is_none());
    pick(&mut s, "c", "a"); // the seer finds wolf a
    assert!(Werewolf::bot(&mut s, "c").is_none());
    for p in ["d", "e", "f", "g"] {
        let a = Werewolf::bot(&mut s, p).unwrap();
        Werewolf::action(&mut s, p, a);
    }
    assert_eq!(s.phase, Phase::Day);
    let Action::Vote { target } = Werewolf::bot(&mut s, "c").unwrap() else { panic!() };
    assert_eq!(target, "a", "the seer votes for the wolf it found");
    for _ in 0..20 {
        let mut t = s.clone();
        if let Action::Vote { target } = Werewolf::bot(&mut t, "a").unwrap() {
            assert_ne!(target, "b", "wolves don't vote for their pack");
        }
    }
}

#[test]
fn bot_waits_when_idle() {
    let s = day_one();
    let json = serde_json::to_string(&s).unwrap();
    assert!(json_bot_step::<Werewolf>(&json, "e").unwrap().is_none(), "dead");
    let mut t = s.clone();
    skip(&mut t, "b");
    let json = serde_json::to_string(&t).unwrap();
    assert!(json_bot_step::<Werewolf>(&json, "b").unwrap().is_none(), "already voted");
    assert!(json_bot_step::<Werewolf>(&json, "c").unwrap().is_some());
}

#[test]
fn json_bridge_round_trip() {
    let st = json_setup::<Werewolf>(r#"[{"pid":"a","name":"A"},{"pid":"b"},{"pid":"c"},{"pid":"d"},{"pid":"e","bot":true}]"#, 9).unwrap();
    let st = json_action::<Werewolf>(&st, "a", r#"{"type":"ready"}"#).unwrap();
    assert!(json_action::<Werewolf>(&st, "a", r#"{"type":"nonsense"}"#).is_err());
    let parsed: State = serde_json::from_str(&st).unwrap();
    assert_eq!(serde_json::to_string(&parsed).unwrap(), st);
    let pv: Value = serde_json::from_str(&json_public_view::<Werewolf>(&st).unwrap()).unwrap();
    assert_eq!(pv["seats"]["a"]["ready"], true);
    assert_eq!(pv["phase"], "roles");
    assert_eq!(pv["host"], "a");
    let me: Value = serde_json::from_str(&json_private_view::<Werewolf>(&st, "b").unwrap()).unwrap();
    assert_eq!(me["ready"], false);
    assert!(me["role"].is_string());
    let mut st = st;
    let s: State = serde_json::from_str(&st).unwrap();
    let pids = s.order.clone();
    for _ in 0..400 {
        let mut moved = false;
        for p in &pids {
            if let Some(next) = json_bot_step::<Werewolf>(&st, p).unwrap() {
                st = next;
                moved = true;
            }
        }
        if !moved {
            break;
        }
    }
    let end: Value = serde_json::from_str(&json_public_view::<Werewolf>(&st).unwrap()).unwrap();
    assert_eq!(end["phase"], "over");
}
