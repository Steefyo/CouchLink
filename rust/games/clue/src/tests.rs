use super::bot::{Know, View};
use super::*;
use couchlink_core::{bot_playout, json_action, json_bot_step, json_private_view, json_public_view, json_setup, players};
use serde_json::{json, Value};

fn act(s: &mut State, pid: &str, a: Value) {
    Clue::action(s, pid, serde_json::from_value(a).unwrap());
}

fn fresh(n: usize) -> State {
    Clue::setup(&players(n), 7)
}

fn snapshot(s: &State) -> String {
    serde_json::to_string(s).unwrap()
}

fn public(s: &State) -> Value {
    serde_json::to_value(Clue::public_view(s)).unwrap()
}

fn private(s: &State, pid: &str) -> Value {
    serde_json::to_value(Clue::private_view(s, pid)).unwrap()
}

/// Puts the current player into `room` with nothing done yet this turn.
fn put_in_room(s: &mut State, room: u8) {
    let me = s.current().to_string();
    let i = s.seats[&me].suspect as usize;
    s.tokens[i] = Pos::Node { node: room };
    s.step = Step::Room;
}

/// Gives player `pid` exactly `cards` (taking them from whoever held them).
fn give(s: &mut State, pid: &str, cards: &[u8]) {
    for &c in cards {
        for seat in s.seats.values_mut() {
            seat.hand.retain(|&x| x != c);
        }
        s.seats.get_mut(pid).unwrap().hand.push(c);
    }
}

#[test]
fn setup_deals_every_card_once() {
    for n in 2..=6 {
        let s = Clue::setup(&players(n), n as u64);
        assert_eq!(s.order.len(), n);
        let mut all: Vec<u8> = s.envelope.to_vec();
        for seat in s.seats.values() {
            all.extend(&seat.hand);
        }
        all.sort_unstable();
        assert_eq!(all, (0..N_CARDS).collect::<Vec<_>>(), "{n} players");
        assert_eq!(category(s.envelope[0]), 0);
        assert_eq!(category(s.envelope[1]), 1);
        assert_eq!(category(s.envelope[2]), 2);
        let sizes: Vec<usize> = s.order.iter().map(|p| s.seats[p].hand.len()).collect();
        assert!(sizes.iter().max().unwrap() - sizes.iter().min().unwrap() <= 1);
        assert_eq!(s.phase, Phase::Play);
        assert_eq!(s.step, Step::Roll);
        for p in &s.order {
            assert_eq!(s.pos_of(p), Pos::Node { node: FOYER });
        }
    }
}

#[test]
fn board_is_connected_and_corridors_have_steps() {
    for &(a, b, len) in &EDGES {
        assert!(a <= FOYER && b <= FOYER && a != b && len >= 2);
    }
    // Every room is reachable from the Foyer.
    let mut seen = vec![FOYER];
    let mut i = 0;
    while i < seen.len() {
        for (m, _, _) in exits(Pos::Node { node: seen[i] }) {
            if !seen.contains(&m) {
                seen.push(m);
            }
        }
        i += 1;
    }
    assert_eq!(seen.len(), 10);
    assert_eq!(passage_from(0), Some(8));
    assert_eq!(passage_from(6), Some(2));
    assert_eq!(passage_from(4), None);
}

#[test]
fn walking_enters_a_room_or_stops_in_the_corridor() {
    // Foyer -> Nursery is 3 steps.
    assert_eq!(walk(Pos::Node { node: FOYER }, 7, 3), Some(Pos::Node { node: 7 }));
    assert_eq!(walk(Pos::Node { node: FOYER }, 7, 12), Some(Pos::Node { node: 7 }));
    // Music Room (3) -> Wine Cellar (6) is 9 steps; edge 7 is (3, 6, 9).
    let mid = walk(Pos::Node { node: 3 }, 6, 4).unwrap();
    assert_eq!(mid, Pos::Hall { edge: 7, at: 4 });
    // From there: 5 more to the Cellar, 4 back to the Music Room.
    assert_eq!(walk(mid, 6, 5), Some(Pos::Node { node: 6 }));
    assert_eq!(walk(mid, 6, 3), Some(Pos::Hall { edge: 7, at: 7 }));
    assert_eq!(walk(mid, 3, 4), Some(Pos::Node { node: 3 }));
    assert_eq!(walk(mid, 3, 2), Some(Pos::Hall { edge: 7, at: 2 }));
    // Not adjacent: no walk.
    assert_eq!(walk(Pos::Node { node: 0 }, 8, 12), None);
    assert_eq!(walk(mid, 4, 12), None);
}

#[test]
fn a_turn_rolls_moves_and_ends() {
    let mut s = fresh(3);
    let a = s.order[0].clone();
    let b = s.order[1].clone();
    // Out of turn and out of step: nothing.
    let before = snapshot(&s);
    act(&mut s, &b, json!({"type": "roll"}));
    act(&mut s, &a, json!({"type": "move", "to": 7}));
    act(&mut s, &a, json!({"type": "end_turn"}));
    act(&mut s, &a, json!({"type": "suggest", "suspect": 0, "weapon": 6}));
    act(&mut s, &a, json!({"type": "passage"}));
    assert_eq!(snapshot(&s), before);

    act(&mut s, &a, json!({"type": "roll"}));
    let roll = s.roll.unwrap();
    assert!(roll.sum >= 2 && roll.sum <= 12 && roll.dice[0] + roll.dice[1] == roll.sum);
    assert_eq!(s.step, Step::Move);
    // Rolling twice does nothing.
    let before = snapshot(&s);
    act(&mut s, &a, json!({"type": "roll"}));
    act(&mut s, &a, json!({"type": "move", "to": 0}));
    assert_eq!(snapshot(&s), before);
    // The Nursery is 3 steps away: any roll gets there.
    act(&mut s, &a, json!({"type": "move", "to": 7}));
    assert_eq!(s.pos_of(&a), Pos::Node { node: 7 });
    assert_eq!(s.step, Step::Room);
    act(&mut s, &a, json!({"type": "end_turn"}));
    assert_eq!(s.current(), b);
    assert_eq!(s.step, Step::Roll);
    assert!(s.roll.is_none());
}

#[test]
fn stopping_in_a_corridor_ends_the_move() {
    let mut s = fresh(3);
    let a = s.order[0].clone();
    let i = s.seats[&a].suspect as usize;
    s.tokens[i] = Pos::Node { node: 3 };
    s.step = Step::Move;
    s.roll = Some(Roll { dice: [1, 2], sum: 3, seq: 1 });
    act(&mut s, &a, json!({"type": "move", "to": 6}));
    assert_eq!(s.pos_of(&a), Pos::Hall { edge: 7, at: 3 });
    assert_eq!(s.step, Step::End);
    // No suggestion from a corridor.
    let before = snapshot(&s);
    act(&mut s, &a, json!({"type": "suggest", "suspect": 0, "weapon": 6}));
    assert_eq!(snapshot(&s), before);
    act(&mut s, &a, json!({"type": "end_turn"}));
    assert_ne!(s.current(), a);
}

#[test]
fn secret_passage_takes_you_to_the_opposite_corner() {
    let mut s = fresh(3);
    let a = s.order[0].clone();
    let i = s.seats[&a].suspect as usize;
    // No passage from the Foyer.
    let before = snapshot(&s);
    act(&mut s, &a, json!({"type": "passage"}));
    assert_eq!(snapshot(&s), before);
    s.tokens[i] = Pos::Node { node: 0 };
    assert_eq!(public(&s)["passage"], 8);
    assert_eq!(private(&s, &a)["can"]["passage"], 8);
    act(&mut s, &a, json!({"type": "passage"}));
    assert_eq!(s.pos_of(&a), Pos::Node { node: 8 });
    assert_eq!(s.step, Step::Room);
}

#[test]
fn suggestion_asks_clockwise_and_the_first_holder_shows_privately() {
    let mut s = fresh(4);
    let [a, b, c, d] = [0, 1, 2, 3].map(|i| s.order[i].clone());
    // A suggests suspect 1, weapon 7 in the Chapel (room 5 -> card 17).
    let (sus, wpn, room) = (1u8, 7u8, room_card(5));
    s.envelope = [0, 6, 12];
    give(&mut s, &a, &[]);
    // B holds none of them, C holds two, D one.
    for seat in [&b, &c, &d] {
        s.seats.get_mut(seat).unwrap().hand.retain(|x| ![sus, wpn, room].contains(x));
    }
    give(&mut s, &c, &[wpn, room]);
    give(&mut s, &d, &[sus]);
    put_in_room(&mut s, 5);
    act(&mut s, &a, json!({"type": "suggest", "suspect": sus, "weapon": wpn}));
    assert_eq!(s.phase, Phase::Disprove);
    let p = s.pending.clone().unwrap();
    assert_eq!(p.passed, vec![b.clone()]);
    assert_eq!(p.asking.as_deref(), Some(c.as_str()));
    // The suspect token and the weapon were brought to the Chapel.
    assert_eq!(s.tokens[sus as usize], Pos::Node { node: 5 });
    assert_eq!(s.weapons[(wpn - 6) as usize], 5);
    // B's suspect (1) was named: B is summoned and buzzed.
    assert!(s.seats[&b].summoned);
    assert_eq!(s.pos_of(&b), Pos::Node { node: 5 });

    // C's phone offers exactly the two matching cards.
    let cv = private(&s, &c);
    let mut offer: Vec<u64> = cv["can"]["show"].as_array().unwrap().iter().map(|x| x.as_u64().unwrap()).collect();
    offer.sort_unstable();
    assert_eq!(offer, vec![wpn as u64, room as u64]);
    assert!(private(&s, &d)["can"]["show"].as_array().unwrap().is_empty());

    // Wrong player, card not held, card not in the suggestion: nothing.
    let before = snapshot(&s);
    act(&mut s, &d, json!({"type": "show", "card": sus}));
    act(&mut s, &c, json!({"type": "show", "card": sus}));
    let other = s.seats[&c].hand.iter().copied().find(|x| ![sus, wpn, room].contains(x)).unwrap();
    act(&mut s, &c, json!({"type": "show", "card": other}));
    act(&mut s, &a, json!({"type": "end_turn"}));
    assert_eq!(snapshot(&s), before);

    act(&mut s, &c, json!({"type": "show", "card": room}));
    assert_eq!(s.phase, Phase::Play);
    assert_eq!(s.step, Step::End);
    assert_eq!(s.seats[&a].seen, vec![Seen { card: room, from: c.clone(), seq: p.seq }]);
    assert_eq!(s.seats[&c].showed[0].to, a);
    // Only A's phone learns the card.
    assert_eq!(private(&s, &a)["reveal"]["card"], room);
    assert!(private(&s, &b)["reveal"].is_null());
    assert!(private(&s, &c)["reveal"].is_null());
    let tv = public(&s);
    assert_eq!(tv["pending"]["shown_by"], c.as_str());
    assert!(tv["pending"].get("card").is_none());
    match s.history.last().unwrap() {
        Event::Suggestion { shown_by, passed, .. } => {
            assert_eq!(shown_by.as_deref(), Some(c.as_str()));
            assert_eq!(passed, &vec![b.clone()]);
        }
        _ => panic!("suggestion recorded"),
    }
    act(&mut s, &a, json!({"type": "end_turn"}));
    // B was summoned into the Chapel: may suggest there without rolling.
    assert_eq!(s.current(), b);
    assert!(private(&s, &b)["can"]["suggest"].as_bool().unwrap());
    act(&mut s, &b, json!({"type": "suggest", "suspect": 0, "weapon": 6}));
    assert!(s.pending.is_some());
}

#[test]
fn nobody_can_disprove() {
    let mut s = fresh(3);
    let a = s.order[0].clone();
    let r = room_card(1);
    for seat in s.seats.values_mut() {
        seat.hand.retain(|x| ![2, 8, r].contains(x));
    }
    give(&mut s, &a, &[r]);
    put_in_room(&mut s, 1);
    act(&mut s, &a, json!({"type": "suggest", "suspect": 2, "weapon": 8}));
    let p = s.pending.clone().unwrap();
    assert_eq!(s.phase, Phase::Play);
    assert!(p.done && p.shown_by.is_none() && p.asking.is_none());
    assert_eq!(p.passed.len(), 2);
    assert_eq!(s.step, Step::End);
}

#[test]
fn suggesting_only_the_suspect_or_weapon_category_is_checked() {
    let mut s = fresh(3);
    let a = s.order[0].clone();
    put_in_room(&mut s, 2);
    let before = snapshot(&s);
    act(&mut s, &a, json!({"type": "suggest", "suspect": 7, "weapon": 6}));
    act(&mut s, &a, json!({"type": "suggest", "suspect": 0, "weapon": 13}));
    act(&mut s, &a, json!({"type": "suggest", "suspect": 0, "weapon": 99}));
    act(&mut s, &a, json!({"type": "accuse", "suspect": 0, "weapon": 6, "room": 3}));
    act(&mut s, &a, json!({"type": "accuse", "suspect": 0, "weapon": 6, "room": 40}));
    act(&mut s, &a, json!({"type": "mark", "card": 30, "mark": 1}));
    act(&mut s, &a, json!({"type": "mark", "card": 3, "mark": 9}));
    act(&mut s, "zz", json!({"type": "roll"}));
    assert_eq!(snapshot(&s), before);
}

#[test]
fn right_accusation_wins_and_reveals_the_envelope() {
    let mut s = fresh(3);
    let a = s.order[0].clone();
    assert!(public(&s)["solution"].is_null());
    let [x, y, z] = s.envelope;
    act(&mut s, &a, json!({"type": "accuse", "suspect": x, "weapon": y, "room": z}));
    assert_eq!(s.phase, Phase::Over);
    assert_eq!(s.winner.as_deref(), Some(a.as_str()));
    assert_eq!(public(&s)["solution"], json!([x, y, z]));
    // Rematch: new deal, next player first, round 2.
    act(&mut s, &a, json!({"type": "rematch"}));
    assert_eq!(s.phase, Phase::Play);
    assert_eq!(s.round, 2);
    assert_ne!(s.order[0], a);
    assert!(s.history.is_empty());
}

#[test]
fn wrong_accusation_puts_you_out_but_you_still_show() {
    let mut s = fresh(3);
    let [a, b, c] = [0, 1, 2].map(|i| s.order[i].clone());
    let [x, y, z] = s.envelope;
    let wrong = if z == room_card(0) { room_card(1) } else { room_card(0) };
    act(&mut s, &a, json!({"type": "accuse", "suspect": x, "weapon": y, "room": wrong}));
    assert!(s.seats[&a].out);
    assert_eq!(s.phase, Phase::Play);
    assert_eq!(s.current(), b);
    // The main screen shows the accusation and that it was wrong, not the envelope.
    let tv = public(&s);
    assert!(tv["solution"].is_null());
    assert_eq!(tv["history"][0]["correct"], false);
    // A's turns are skipped.
    act(&mut s, &b, json!({"type": "roll"}));
    let to = move_options(s.pos_of(&b), s.roll.unwrap().sum)[0].to;
    act(&mut s, &b, json!({"type": "move", "to": to}));
    act(&mut s, &b, json!({"type": "end_turn"}));
    assert_eq!(s.current(), c);
    act(&mut s, &c, json!({"type": "roll"}));
    let to = move_options(s.pos_of(&c), s.roll.unwrap().sum)[0].to;
    act(&mut s, &c, json!({"type": "move", "to": to}));
    act(&mut s, &c, json!({"type": "end_turn"}));
    assert_eq!(s.current(), b);
    // A still has to show cards: C suggests one of A's cards.
    let card = s.seats[&a].hand[0];
    s.turn = 2;
    s.step = Step::Room;
    let sus = if category(card) == 0 { card } else { x };
    let wpn = if category(card) == 1 { card } else { y };
    let room = if category(card) == 2 { card - 12 } else { z - 12 };
    // Clear B's matching cards so A is asked.
    let triple = [sus, wpn, room_card(room)];
    let b_cards: Vec<u8> = s.seats[&b].hand.iter().copied().filter(|c| triple.contains(c)).collect();
    give(&mut s, &c, &b_cards);
    let ci = s.seats[&c].suspect as usize;
    s.tokens[ci] = Pos::Node { node: room };
    act(&mut s, &c, json!({"type": "suggest", "suspect": sus, "weapon": wpn}));
    assert_eq!(s.pending.as_ref().unwrap().asking.as_deref(), Some(a.as_str()));
    act(&mut s, &a, json!({"type": "show", "card": card}));
    assert_eq!(s.seats[&c].seen.last().unwrap().card, card);
    // B accuses wrongly too: C is the last detective standing and wins.
    s.turn = 1;
    s.step = Step::Roll;
    s.pending = None;
    act(&mut s, &b, json!({"type": "accuse", "suspect": x, "weapon": y, "room": wrong}));
    assert_eq!(s.phase, Phase::Over);
    assert_eq!(s.winner.as_deref(), Some(c.as_str()));
}

#[test]
fn marks_are_private_and_kept() {
    let mut s = fresh(3);
    let b = s.order[1].clone();
    act(&mut s, &b, json!({"type": "mark", "card": 4, "mark": 3}));
    assert_eq!(s.seats[&b].marks[4], 3);
    assert_eq!(private(&s, &b)["marks"][4], 3);
    assert!(public(&s).get("marks").is_none());
    assert_eq!(private(&s, &s.order[0].clone())["marks"][4], 0);
}

/// Every key in a JSON value, recursively.
fn keys(v: &Value, out: &mut Vec<String>) {
    match v {
        Value::Object(m) => {
            for (k, x) in m {
                out.push(k.clone());
                keys(x, out);
            }
        }
        Value::Array(a) => a.iter().for_each(|x| keys(x, out)),
        _ => {}
    }
}

/// One bot action, by whichever seat has something to do.
fn step_once(s: &mut State) {
    for p in s.order.clone() {
        if let Some(a) = Clue::bot(s, &p) {
            Clue::action(s, &p, a);
            return;
        }
    }
}

/// Plays bots for a while and returns a state mid-game with a card shown.
fn midgame(n: usize, seed: u64) -> State {
    let mut s = Clue::setup(&players(n), seed);
    for _ in 0..400 {
        step_once(&mut s);
        if s.phase == Phase::Disprove {
            break;
        }
    }
    assert_eq!(s.phase, Phase::Disprove, "seed {seed}: reached a suggestion");
    let asker = s.pending.as_ref().unwrap().asking.clone().unwrap();
    let a = Clue::bot(&mut s, &asker).unwrap();
    Clue::action(&mut s, &asker, a);
    s
}

#[test]
fn tv_view_holds_no_hidden_information() {
    for n in [2, 3, 6] {
        let s = midgame(n, 11 + n as u64);
        let tv = public(&s);
        let mut k = vec![];
        keys(&tv, &mut k);
        for bad in ["hand", "envelope", "seen", "showed", "marks", "card", "reveal", "show"] {
            assert!(!k.iter().any(|x| x == bad), "{n} players: TV view has `{bad}`");
        }
        assert!(tv["solution"].is_null());

        // The main screen view does not change when the hidden information does:
        // swap hands, change the envelope and the card that was shown.
        let mut t = s.clone();
        let p0 = t.order[0].clone();
        let p1 = t.order[1].clone();
        let h0 = t.seats[&p0].hand.clone();
        let h1 = t.seats[&p1].hand.clone();
        if h0.len() == h1.len() {
            t.seats.get_mut(&p0).unwrap().hand = h1;
            t.seats.get_mut(&p1).unwrap().hand = h0;
        }
        t.envelope = [(t.envelope[0] + 1) % 6, 6 + (t.envelope[1] - 5) % 6, 12 + (t.envelope[2] - 11) % 9];
        for seat in t.seats.values_mut() {
            for x in seat.seen.iter_mut() {
                x.card = (x.card + 1) % N_CARDS;
            }
            for x in seat.showed.iter_mut() {
                x.card = (x.card + 1) % N_CARDS;
            }
            seat.marks = vec![2; N_CARDS as usize];
        }
        assert_eq!(public(&t), tv, "{n} players: TV view depends on hidden information");
    }
}

#[test]
fn phones_see_only_their_own_secrets() {
    let s = midgame(4, 5);
    let p = s.pending.clone().unwrap();
    let by = p.by.clone();
    let shower = p.shown_by.clone().unwrap();
    for pid in &s.order {
        let v = private(&s, pid);
        let hand: Vec<u8> = serde_json::from_value(v["hand"].clone()).unwrap();
        assert_eq!(hand, s.seats[pid].hand, "own hand");
        let mut k = vec![];
        keys(&v, &mut k);
        assert!(!k.iter().any(|x| x == "envelope" || x == "hands" || x == "seats_hands"));
        // A bystander's view does not depend on which card was shown.
        if *pid != by && *pid != shower {
            let mut t = s.clone();
            let seen = &mut t.seats.get_mut(&by).unwrap().seen;
            seen.last_mut().unwrap().card = (seen.last().unwrap().card + 1) % N_CARDS;
            let showed = &mut t.seats.get_mut(&shower).unwrap().showed;
            showed.last_mut().unwrap().card = (showed.last().unwrap().card + 1) % N_CARDS;
            assert_eq!(private(&t, pid), v, "bystander {pid}");
            assert!(v["reveal"].is_null());
        }
    }
    assert_eq!(private(&s, &by)["reveal"]["from"], shower.as_str());
    let spect = private(&s, "zz");
    assert_eq!(spect["spectator"], true);
    assert!(spect.get("hand").is_none());
}

#[test]
fn deduction_uses_passes_hand_sizes_and_shown_cards() {
    // 3 players, 6 cards each. Me = a.
    let mut s = fresh(3);
    let [a, b, c] = [0, 1, 2].map(|i| s.order[i].clone());
    let view = View::of(&s, &a).unwrap();
    let k = Know::build(&view);
    for &card in &s.seats[&a].hand {
        assert!(k.known(card));
        assert!(!k.in_envelope(card));
    }
    assert!(k.solution().is_none());
    // B and C both pass on a suggestion of three cards A does not hold: they
    // are in the envelope.
    let (sus, wpn, room) = (s.envelope[0], s.envelope[1], s.envelope[2]);
    s.history.push(Event::Suggestion { seq: 1, by: a.clone(), suspect: sus, weapon: wpn, room, passed: vec![b.clone(), c.clone()], shown_by: None });
    let k = Know::build(&View::of(&s, &a).unwrap());
    assert_eq!(k.solution(), Some(s.envelope));

    // From B's view: C showed A one of three cards; B holds two of them, so C holds the third.
    let mut s = fresh(3);
    let (x, y, z) = (0u8, 6u8, 12u8);
    s.envelope = [1, 7, 13];
    for seat in s.seats.values_mut() {
        seat.hand.retain(|v| ![x, y, z].contains(v));
    }
    give(&mut s, &b, &[x, y]);
    give(&mut s, &c, &[z]);
    s.history.push(Event::Suggestion { seq: 1, by: a.clone(), suspect: x, weapon: y, room: z, passed: vec![], shown_by: Some(c.clone()) });
    let k = Know::build(&View::of(&s, &b).unwrap());
    assert!(k.known(z), "C must hold the room card");
}

#[test]
fn bot_accuses_only_when_certain() {
    let mut s = fresh(3);
    let a = s.order[0].clone();
    match Clue::bot(&mut s, &a) {
        Some(Action::Roll) => {}
        other => panic!("bot should roll, got {other:?}"),
    }
    let b = s.order[1].clone();
    let c = s.order[2].clone();
    let [x, y, z] = s.envelope;
    s.history.push(Event::Suggestion { seq: 1, by: a.clone(), suspect: x, weapon: y, room: z, passed: vec![b, c], shown_by: None });
    match Clue::bot(&mut s, &a) {
        Some(Action::Accuse { suspect, weapon, room }) => assert_eq!([suspect, weapon, room], [x, y, z]),
        other => panic!("bot should accuse, got {other:?}"),
    }
}

#[test]
fn bot_shows_a_card_it_already_showed_that_player() {
    let mut s = fresh(3);
    let [a, b, _] = [0, 1, 2].map(|i| s.order[i].clone());
    s.envelope = [5, 11, 20];
    for seat in s.seats.values_mut() {
        seat.hand.retain(|v| ![0, 6, 12].contains(v));
    }
    give(&mut s, &b, &[0, 6, 12]);
    s.seats.get_mut(&b).unwrap().showed.push(Showed { card: 6, to: a.clone(), seq: 1 });
    put_in_room(&mut s, 0);
    act(&mut s, &a, json!({"type": "suggest", "suspect": 0, "weapon": 6}));
    assert_eq!(s.pending.as_ref().unwrap().asking.as_deref(), Some(b.as_str()));
    match Clue::bot(&mut s, &b) {
        Some(Action::Show { card }) => assert_eq!(card, 6),
        other => panic!("bot should show, got {other:?}"),
    }
}

#[test]
fn bot_ignores_other_players_hands() {
    // Same seat knowledge, different hidden hands elsewhere: same choices.
    let mut checked = 0;
    for seed in 0..10 {
        let mut s = Clue::setup(&players(4), seed);
        step_once(&mut s);
        step_once(&mut s);
        let me = s.current().to_string();
        let mut t = s.clone();
        let mut others: Vec<String> = t.order.iter().filter(|p| **p != me).cloned().collect();
        others.sort_by_key(|p| t.seats[p].hand.len());
        let h0 = t.seats[&others[0]].hand.clone();
        let h1 = t.seats[&others[1]].hand.clone();
        if h0.len() != h1.len() || !t.history.is_empty() {
            continue;
        }
        t.seats.get_mut(&others[0]).unwrap().hand = h1;
        t.seats.get_mut(&others[1]).unwrap().hand = h0;
        let x = serde_json::to_string(&Clue::bot(&mut s, &me)).unwrap();
        let y = serde_json::to_string(&Clue::bot(&mut t, &me)).unwrap();
        assert_eq!(x, y, "seed {seed}");
        checked += 1;
    }
    assert!(checked >= 3, "checked {checked} seeds");
}

#[test]
fn bots_play_whole_games() {
    for n in 2..=6 {
        let mut turns = 0;
        for seed in 0..12u64 {
            let mut s = Clue::setup(&players(n), seed * 31 + n as u64);
            let pids = s.order.clone();
            bot_playout::<Clue>(&mut s, &pids, 5000);
            assert_eq!(s.phase, Phase::Over, "{n} players, seed {seed}");
            let w = s.winner.clone().unwrap();
            // Bots only accuse when certain, so the winner solved it.
            match s.history.last().unwrap() {
                Event::Accusation { by, correct, .. } => assert!(*correct && *by == w),
                e => panic!("game ended without an accusation: {e:?}"),
            }
            assert!(s.seats.values().all(|x| !x.out), "no bot accused wrongly");
            turns += s.turns;
        }
        println!("{n} players: {} turns on average", turns / 12);
        // Games end in a sensible number of turns.
        assert!(turns / 12 < 25 * n as u32, "{n} players average {} turns", turns / 12);
    }
}

#[test]
fn bot_steps_always_change_the_state() {
    for seed in 0..5 {
        let mut s = Clue::setup(&players(4), seed);
        for _ in 0..1500 {
            if s.phase == Phase::Over {
                break;
            }
            let mut acted = false;
            for p in s.order.clone() {
                let mut t = s.clone();
                if let Some(a) = Clue::bot(&mut t, &p) {
                    let before = snapshot(&t);
                    Clue::action(&mut t, &p, a.clone());
                    assert_ne!(snapshot(&t), before, "seed {seed}: {p} proposed a no-op {a:?}");
                    s = t;
                    acted = true;
                    break;
                }
            }
            assert!(acted, "seed {seed}: some bot must act until the game is over");
        }
        assert_eq!(s.phase, Phase::Over);
    }
}

#[test]
fn bots_wait_when_it_is_not_their_turn() {
    let mut s = fresh(3);
    let b = s.order[1].clone();
    assert!(Clue::bot(&mut s, &b).is_none());
    assert!(Clue::bot(&mut s, "zz").is_none());
    assert!(json_bot_step::<Clue>(&snapshot(&s), &b).unwrap().is_none());
}

#[test]
fn bot_takes_over_mid_game_and_rematch_after_bots_finish() {
    let mut s = Clue::setup(&players(3), 3);
    let a = s.order[0].clone();
    // A human plays a turn, then becomes a bot.
    act(&mut s, &a, json!({"type": "roll"}));
    let pids = s.order.clone();
    bot_playout::<Clue>(&mut s, &pids, 5000);
    assert_eq!(s.phase, Phase::Over);
    act(&mut s, &a, json!({"type": "rematch"}));
    assert_eq!(s.phase, Phase::Play);
}

#[test]
fn json_bridge_round_trip() {
    let st = json_setup::<Clue>(r#"[{"pid":"a","name":"Ann","color":"blue"},{"pid":"b"},{"pid":"c"}]"#, 4).unwrap();
    let st = json_action::<Clue>(&st, "a", r#"{"type":"roll"}"#).unwrap();
    assert!(json_action::<Clue>(&st, "a", r#"{"type":"nonsense"}"#).is_err());
    let pv: Value = serde_json::from_str(&json_public_view::<Clue>(&st).unwrap()).unwrap();
    assert_eq!(pv["step"], "move");
    assert_eq!(pv["options"].as_array().unwrap().len(), 3);
    assert_eq!(pv["board"]["rooms"].as_array().unwrap().len(), 9);
    let me: Value = serde_json::from_str(&json_private_view::<Clue>(&st, "b").unwrap()).unwrap();
    assert_eq!(me["hand"].as_array().unwrap().len(), 6);
    assert_eq!(me["can"]["roll"], false);
    let next = json_bot_step::<Clue>(&st, "a").unwrap().unwrap();
    let s: State = serde_json::from_str(&next).unwrap();
    assert_ne!(s.step, Step::Move);
}

