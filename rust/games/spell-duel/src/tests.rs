use super::*;
use couchlink_core::{bot_playout, json_action, json_private_view, json_public_view, json_setup, players};
use serde_json::{json, Value};

fn act(s: &mut State, pid: &str, a: Value) {
    SpellDuel::action(s, pid, serde_json::from_value(a).unwrap());
}

fn dump(s: &State) -> String {
    serde_json::to_string(s).unwrap()
}

/// Both players picked and kept: the starter's first main phase.
fn duel(seed: u64, decks: [usize; 2]) -> State {
    let mut s = SpellDuel::setup(&players(2), seed);
    act(&mut s, "a", json!({"type": "pick", "deck": decks[0]}));
    act(&mut s, "b", json!({"type": "pick", "deck": decks[1]}));
    act(&mut s, "a", json!({"type": "keep"}));
    act(&mut s, "b", json!({"type": "keep"}));
    assert_eq!(s.phase, Phase::Main);
    s
}

/// A duel where "a" is on turn with plenty of energy and empty boards.
fn board(seed: u64) -> State {
    let mut s = duel(seed, [0, 2]);
    s.turn = 0;
    for side in s.sides.values_mut() {
        side.field.clear();
        side.energy = 10;
        side.crystals = 10;
    }
    s
}

fn give(s: &mut State, pid: &str, key: &str) -> u32 {
    let uid = s.uid();
    s.side_mut(pid).hand.push(Card { uid, c: card_index(key) });
    uid
}

fn put(s: &mut State, pid: &str, key: &str) -> u32 {
    let uid = s.uid();
    let c = card_index(key);
    let d = def(c);
    s.side_mut(pid).field.push(Unit { uid, c, atk: d.atk, hp: d.hp, kw: d.kw, dmg: 0, spent: false, fresh: false });
    uid
}

fn play(s: &mut State, pid: &str, uid: u32, target: Option<String>) {
    act(s, pid, json!({"type": "play", "uid": uid, "target": target}));
}

#[test]
fn sixty_cards_in_three_schools_and_three_full_decks() {
    let real: Vec<&Def> = CARDS.iter().filter(|d| d.school < 3).collect();
    assert_eq!(real.len(), 60);
    for school in 0..3 {
        assert_eq!(real.iter().filter(|d| d.school == school).count(), 20);
    }
    let mut keys: Vec<&str> = CARDS.iter().map(|d| d.key).collect();
    keys.sort();
    keys.dedup();
    assert_eq!(keys.len(), CARDS.len(), "unique keys");
    for (i, d) in DECKS.iter().enumerate() {
        let cards = deck_cards(i);
        assert_eq!(cards.len(), DECK_SIZE, "{}", d.name);
        assert!(cards.iter().all(|&c| def(c).school == d.school));
        for k in d.show {
            card_index(k);
        }
    }
    for d in CARDS {
        assert!(d.cost >= 0 && d.cost <= 10);
        if d.kind == Kind::Creature {
            assert!(d.hp > 0, "{}", d.name);
        } else {
            assert!(!d.text.is_empty(), "{}", d.name);
        }
    }
}

#[test]
fn setup_starts_with_deck_picks() {
    let s = SpellDuel::setup(&players(2), 1);
    assert_eq!(s.phase, Phase::Pick);
    assert_eq!(s.order, vec!["a", "b"]);
    assert!(s.sides.values().all(|x| x.life == START_LIFE && x.hand.is_empty()));
}

#[test]
fn picking_deals_seven_and_one_free_mulligan() {
    let mut s = SpellDuel::setup(&players(2), 3);
    act(&mut s, "a", json!({"type": "pick", "deck": 1}));
    act(&mut s, "a", json!({"type": "pick", "deck": 2})); // may change while waiting
    assert_eq!(s.phase, Phase::Pick);
    act(&mut s, "b", json!({"type": "pick", "deck": 7})); // no such deck
    assert_eq!(s.phase, Phase::Pick);
    act(&mut s, "b", json!({"type": "pick", "deck": 0}));
    assert_eq!(s.phase, Phase::Mulligan);
    for p in ["a", "b"] {
        assert_eq!(s.side(p).hand.len(), OPENING);
        assert_eq!(s.side(p).deck.len(), DECK_SIZE - OPENING);
    }
    assert!(s.side("a").hand.iter().all(|c| def(c.c).school == 2));
    let before: Vec<Card> = s.side("a").hand.clone();
    act(&mut s, "a", json!({"type": "mulligan"}));
    assert!(s.side("a").mulled && s.side("a").kept);
    assert_eq!(s.side("a").hand.len(), OPENING);
    assert_eq!(s.side("a").hand.len() + s.side("a").deck.len(), DECK_SIZE);
    assert_ne!(before, s.side("a").hand);
    let snap = dump(&s);
    act(&mut s, "a", json!({"type": "mulligan"}));
    assert_eq!(snap, dump(&s), "only one mulligan");
    act(&mut s, "b", json!({"type": "keep"}));
    assert_eq!(s.phase, Phase::Main);
    let first = s.active().to_string();
    assert_eq!(s.side(&first).crystals, 1);
    assert_eq!(s.side(&first).energy, 1);
    assert_eq!(s.side(&first).hand.len(), OPENING, "the first player skips the first draw");
}

#[test]
fn turns_alternate_and_gain_crystals() {
    let mut s = duel(5, [0, 1]);
    let a = s.active().to_string();
    let b = s.other(&a);
    let hand_b = s.side(&b).hand.len();
    // The other player can't act on someone else's turn.
    let snap = dump(&s);
    act(&mut s, &b, json!({"type": "end"}));
    let uid = s.side(&b).hand[0].uid;
    play(&mut s, &b, uid, None);
    assert_eq!(snap, dump(&s));
    act(&mut s, &a, json!({"type": "end"}));
    assert_eq!(s.active(), b);
    assert_eq!(s.side(&b).crystals, 1);
    assert_eq!(s.side(&b).hand.len(), hand_b + 1, "draws a card");
    act(&mut s, &b, json!({"type": "end"}));
    assert_eq!(s.side(&a).crystals, 2);
    assert_eq!(s.side(&a).energy, 2);
    for _ in 0..60 {
        let p = s.active().to_string();
        act(&mut s, &p, json!({"type": "end"}));
        if s.phase == Phase::Over {
            break;
        }
        assert!(s.side(s.active()).crystals <= MAX_CRYSTALS);
    }
    assert_eq!(s.phase, Phase::Over, "someone runs out of cards");
    assert_eq!(s.reason, "deck");
}

#[test]
fn energy_and_board_limits() {
    let mut s = board(7);
    s.side_mut("a").energy = 2;
    let titan = give(&mut s, "a", "magma-titan");
    let snap = dump(&s);
    play(&mut s, "a", titan, None);
    assert_eq!(snap, dump(&s), "can't afford it");
    let hound = give(&mut s, "a", "ash-hound");
    play(&mut s, "a", hound, None);
    assert_eq!(s.side("a").energy, 0);
    assert_eq!(s.side("a").field.len(), 1);
    s.side_mut("a").energy = 10;
    for _ in 0..6 {
        put(&mut s, "a", "cinder-imp");
    }
    let imp = give(&mut s, "a", "cinder-imp");
    let snap = dump(&s);
    play(&mut s, "a", imp, None);
    assert_eq!(snap, dump(&s), "battlefield full");
}

#[test]
fn fresh_creatures_wait_unless_swift() {
    let mut s = board(8);
    let imp = give(&mut s, "a", "cinder-imp");
    let hound = give(&mut s, "a", "ash-hound");
    play(&mut s, "a", imp, None);
    play(&mut s, "a", hound, None);
    let snap = dump(&s);
    act(&mut s, "a", json!({"type": "attack", "uids": [imp]}));
    assert_eq!(snap, dump(&s), "the imp just arrived");
    act(&mut s, "a", json!({"type": "attack", "uids": [hound]}));
    assert_eq!(s.side("b").life, START_LIFE - 2, "no blockers: straight through");
    assert_eq!(s.phase, Phase::Main);
    assert!(s.attacked);
    let snap = dump(&s);
    act(&mut s, "a", json!({"type": "attack", "uids": [hound]}));
    assert_eq!(snap, dump(&s), "one attack a turn");
}

#[test]
fn blocking_trample_lifelink_and_flying() {
    let mut s = board(9);
    let bear = put(&mut s, "a", "oakheart-bear"); // 4/4 trample
    let stag = put(&mut s, "a", "dawn-stag"); // 2/3 lifelink
    let drake = put(&mut s, "a", "blaze-drake"); // 3/3 flying
    let imp = put(&mut s, "b", "spark-runner"); // 1/1
    let turtle = put(&mut s, "b", "moss-turtle"); // 1/4 guard
    let wolf = put(&mut s, "b", "ridge-wolf"); // 3/3
    s.side_mut("a").life = 10;
    act(&mut s, "a", json!({"type": "attack", "uids": [bear, stag, drake]}));
    assert_eq!(s.phase, Phase::Block);
    // A ground creature can't block a flyer; the attacker can't block.
    let snap = dump(&s);
    act(&mut s, "b", json!({"type": "block", "pairs": [[wolf, drake]]}));
    assert_eq!(snap, dump(&s));
    act(&mut s, "a", json!({"type": "block", "pairs": []}));
    assert_eq!(snap, dump(&s));
    act(&mut s, "b", json!({"type": "block", "pairs": [[imp, bear], [wolf, stag], [turtle, drake]]}));
    assert_eq!(s.phase, Phase::Main);
    // Bear tramples 3 over the runner; the stag hits the wolf and heals 2.
    assert_eq!(s.side("b").life, START_LIFE - 3);
    assert_eq!(s.side("a").life, 10 + 2);
    let b_field: Vec<u32> = s.side("b").field.iter().map(|u| u.uid).collect();
    assert_eq!(b_field, vec![turtle, wolf], "imp died, turtle (4) survives the drake (3)");
    assert!(s.side("a").unit(stag).is_none(), "the wolf kills the stag");
    assert_eq!(s.side("b").unit(wolf).unwrap().dmg, 2);
    let e = s.log.iter().rev().find(|e| e.kind == "combat").unwrap();
    assert_eq!(e.hits.len(), 3);
    assert_eq!(e.n, 3);
    // Damage wears off at the end of the turn; attackers can't block.
    act(&mut s, "a", json!({"type": "end"}));
    assert_eq!(s.side("b").unit(wolf).unwrap().dmg, 0);
    assert!(s.side("a").unit(bear).unwrap().spent);
    let fresh = put(&mut s, "a", "acorn-sprite");
    act(&mut s, "b", json!({"type": "attack", "uids": [wolf]}));
    // The bear and the drake attacked last turn; the sprite can block.
    let pv = SpellDuel::private_view(&s, "a");
    let opts = &pv.mine.unwrap().block.unwrap().options;
    assert!(opts.iter().find(|o| o.uid == bear).unwrap().can.is_empty());
    assert!(opts.iter().find(|o| o.uid == drake).unwrap().can.is_empty());
    assert_eq!(opts.iter().find(|o| o.uid == fresh).unwrap().can, vec![wolf]);
}

#[test]
fn guard_shields_from_enemy_spells() {
    let mut s = board(10);
    let wolf = put(&mut s, "b", "ridge-wolf");
    let flick = give(&mut s, "a", "ember-flick");
    let t = legal_targets(&s, "a", card_index("ember-flick"));
    assert!(t.contains(&Target::Player("b".into())) && t.contains(&Target::Unit(wolf)));
    let turtle = put(&mut s, "b", "moss-turtle");
    let t = legal_targets(&s, "a", card_index("ember-flick"));
    assert_eq!(t, vec![Target::Unit(turtle)], "only the Guard");
    let snap = dump(&s);
    play(&mut s, "a", flick, Some("p:b".into()));
    assert_eq!(snap, dump(&s));
    play(&mut s, "a", flick, Some(format!("u:{turtle}")));
    assert_eq!(s.side("b").unit(turtle).unwrap().dmg, 2);
    // A spell that needs a target can't be cast without one.
    let spear = give(&mut s, "a", "scorch-spear");
    let snap = dump(&s);
    play(&mut s, "a", spear, None);
    assert_eq!(snap, dump(&s));
    play(&mut s, "a", spear, Some(format!("u:{turtle}")));
    assert!(s.side("b").unit(turtle).is_none());
    let e = s.log.last().unwrap();
    assert_eq!(e.kind, "cast");
    assert_eq!(e.fallen, vec![card_index("moss-turtle")]);
}

#[test]
fn spells_and_charms_do_what_they_say() {
    let mut s = board(11);
    let hand0 = s.side("a").hand.len();
    let riddle = give(&mut s, "a", "riddle-of-the-deep");
    play(&mut s, "a", riddle, None);
    assert_eq!(s.side("a").hand.len(), hand0 + 2);
    // Bounce: a card goes home, a token vanishes.
    let wolf = put(&mut s, "b", "ridge-wolf");
    let sap = put(&mut s, "b", "sapling");
    let wave = give(&mut s, "a", "great-wave");
    let bh = s.side("b").hand.len();
    play(&mut s, "a", wave, None);
    assert!(s.side("b").field.is_empty());
    assert_eq!(s.side("b").hand.len(), bh + 1);
    assert!(s.side("b").hand.iter().any(|c| c.uid == wolf));
    let _ = sap;
    // Summon, buff all, aura.
    s.side_mut("a").energy = 10;
    let swarm = give(&mut s, "a", "sapling-swarm");
    play(&mut s, "a", swarm, None);
    assert_eq!(s.side("a").field.len(), 3);
    let heart = give(&mut s, "a", "heart-of-the-wild");
    play(&mut s, "a", heart, None);
    let u = &s.side("a").field[0];
    assert_eq!((s.side("a").atk(u), s.side("a").hp(u)), (2, 2));
    // Sweep kills only what it should.
    let cind = give(&mut s, "b", "cinderfall");
    s.turn = 1;
    s.side_mut("b").energy = 10;
    play(&mut s, "b", cind, None);
    assert!(s.side("a").field.is_empty(), "2/2 saplings burn");
    // Upkeep charm: healing at the start of the turn.
    s.turn = 0;
    s.side_mut("a").energy = 10;
    let shrine = give(&mut s, "a", "verdant-shrine");
    play(&mut s, "a", shrine, None);
    s.side_mut("a").life = 10;
    act(&mut s, "a", json!({"type": "end"}));
    act(&mut s, "b", json!({"type": "end"}));
    assert_eq!(s.side("a").life, 12);
    // Ramp.
    s.side_mut("a").energy = 10;
    let seer = give(&mut s, "a", "wild-seer");
    let c0 = s.side("a").crystals;
    play(&mut s, "a", seer, None);
    assert_eq!(s.side("a").crystals, (c0 + 1).min(MAX_CRYSTALS));
}

#[test]
fn hand_limit_burns_draws() {
    let mut s = board(12);
    while s.side("a").hand.len() < HAND_MAX {
        give(&mut s, "a", "cinder-imp");
    }
    let riddle = give(&mut s, "a", "riddle-of-the-deep");
    let g = s.side("a").grave;
    play(&mut s, "a", riddle, None);
    assert_eq!(s.side("a").hand.len(), HAND_MAX);
    assert_eq!(s.side("a").grave, g + 3, "the riddle and both drawn cards burned");
    assert!(s.log.iter().any(|e| e.kind == "burn"));
}

#[test]
fn lethal_ends_the_duel_and_rematch_lets_the_loser_start() {
    let mut s = board(13);
    let titan = put(&mut s, "a", "magma-titan");
    s.side_mut("b").life = 6;
    act(&mut s, "a", json!({"type": "attack", "uids": [titan]}));
    assert_eq!(s.phase, Phase::Over);
    assert_eq!(s.winner.as_deref(), Some("a"));
    assert_eq!(s.reason, "life");
    let combat = s.log.iter().find(|e| e.kind == "combat").unwrap();
    assert!(combat.lethal);
    let snap = dump(&s);
    act(&mut s, "a", json!({"type": "end"}));
    assert_eq!(snap, dump(&s), "nothing after the end");
    act(&mut s, "b", json!({"type": "rematch"}));
    assert_eq!(s.phase, Phase::Pick);
    assert_eq!(s.starter, 1);
    assert_eq!(s.round, 2);
    assert_eq!(s.side("a").prev, Some(0));
    assert!(s.sides.values().all(|x| x.life == START_LIFE && x.field.is_empty() && x.pick.is_none()));
}

#[test]
fn drawing_from_an_empty_deck_loses() {
    let mut s = board(14);
    s.side_mut("b").deck.clear();
    act(&mut s, "a", json!({"type": "end"}));
    assert_eq!(s.phase, Phase::Over);
    assert_eq!(s.winner.as_deref(), Some("a"));
    assert_eq!(s.reason, "deck");
}

#[test]
fn creature_entry_targets_are_optional() {
    let mut s = board(15);
    let wolf = put(&mut s, "b", "ridge-wolf");
    let archer = give(&mut s, "a", "flare-archer");
    play(&mut s, "a", archer, Some(format!("u:{wolf}")));
    assert_eq!(s.side("b").unit(wolf).unwrap().dmg, 1);
    let binder = give(&mut s, "a", "wavebinder");
    play(&mut s, "a", binder, None);
    assert!(s.side("a").unit(binder).is_some());
    assert!(s.side("b").unit(wolf).is_some(), "skipped the bounce");
}

#[test]
fn bots_play_whole_duels() {
    for seed in 0..40 {
        let mut s = SpellDuel::setup(&players(2), seed);
        let pids: Vec<String> = s.order.clone();
        let steps = bot_playout::<SpellDuel>(&mut s, &pids, 5000);
        assert_eq!(s.phase, Phase::Over, "seed {seed} stuck after {steps} steps in {:?}", s.phase);
        assert!(s.winner.is_some());
        assert!(s.turn_no < 80, "seed {seed}: {} turns", s.turn_no);
    }
}

#[test]
fn bots_win_by_fighting_not_only_by_decking() {
    let mut by_life = 0;
    for seed in 100..130 {
        let mut s = SpellDuel::setup(&players(2), seed);
        let pids = s.order.clone();
        bot_playout::<SpellDuel>(&mut s, &pids, 5000);
        if s.reason == "life" {
            by_life += 1;
        }
    }
    assert!(by_life >= 24, "{by_life}/30 duels won on life");
}

#[test]
fn bot_never_returns_a_no_op() {
    for seed in 0..15 {
        let mut s = SpellDuel::setup(&players(2), seed);
        for _ in 0..3000 {
            let mut acted = false;
            for pid in s.order.clone() {
                let mut probe = s.clone();
                if let Some(a) = SpellDuel::bot(&mut probe, &pid) {
                    let before = dump(&probe);
                    SpellDuel::action(&mut probe, &pid, a.clone());
                    assert_ne!(before, dump(&probe), "seed {seed}: {pid} returned a no-op {a:?}");
                    s = probe;
                    acted = true;
                }
            }
            if !acted {
                break;
            }
        }
        assert_eq!(s.phase, Phase::Over);
        let w = s.winner.clone().unwrap();
        assert!(SpellDuel::bot(&mut s.clone(), &w).is_none(), "idle at game over");
    }
}

#[test]
fn bot_takes_lethal_and_blocks_to_survive() {
    let mut s = board(16);
    let wolf = put(&mut s, "a", "ridge-wolf");
    s.side_mut("b").life = 3;
    s.side_mut("a").hand.clear();
    assert_eq!(SpellDuel::bot(&mut s, "a"), Some(Action::Attack { uids: vec![wolf] }));
    // Burn to the face for the win.
    let burst = give(&mut s, "a", "molten-burst");
    assert_eq!(SpellDuel::bot(&mut s, "a"), Some(Action::Play { uid: burst, target: Some("p:b".into()) }));
    // Blocking: chump the big attacker rather than die.
    let mut s = board(17);
    let titan = put(&mut s, "a", "magma-titan");
    let sprite = put(&mut s, "b", "acorn-sprite");
    s.side_mut("b").life = 5;
    s.side_mut("a").hand.clear();
    act(&mut s, "a", json!({"type": "attack", "uids": [titan]}));
    assert_eq!(s.phase, Phase::Block);
    // Trample: the 1/2 sprite only soaks 2 of 6, still 4 < 5.
    assert_eq!(SpellDuel::bot(&mut s, "b"), Some(Action::Block { pairs: vec![[sprite, titan]] }));
    // Removal aims at the biggest threat it can kill.
    let mut s = board(18);
    let imp = put(&mut s, "b", "cinder-imp");
    let drake = put(&mut s, "b", "blaze-drake");
    s.side_mut("a").hand.clear();
    let spear = give(&mut s, "a", "scorch-spear");
    let _ = imp;
    assert_eq!(SpellDuel::bot(&mut s, "a"), Some(Action::Play { uid: spear, target: Some(format!("u:{drake}")) }));
}

#[test]
fn bot_spends_energy_along_the_curve() {
    let mut s = board(19);
    s.side_mut("a").hand.clear();
    s.side_mut("a").energy = 5;
    let _one = give(&mut s, "a", "cinder-imp");
    let four = give(&mut s, "a", "blaze-drake");
    let three = give(&mut s, "a", "lava-brute");
    let two = give(&mut s, "a", "ash-hound");
    // 5 energy: 3 + 2 (or 4 + 1) uses everything; it plays the best card of that set first.
    let first = SpellDuel::bot(&mut s, "a").unwrap();
    let Action::Play { uid, .. } = first else { panic!("{first:?}") };
    assert!([four, three, two].contains(&uid));
    SpellDuel::action(&mut s, "a", first);
    let second = SpellDuel::bot(&mut s, "a").unwrap();
    SpellDuel::action(&mut s, "a", second);
    assert_eq!(s.side("a").energy, 0);
}

#[test]
fn json_round_trip_and_bridge() {
    let st = json_setup::<SpellDuel>(r#"[{"pid":"a","name":"A","color":"blue"},{"pid":"b"}]"#, 9).unwrap();
    let st = json_action::<SpellDuel>(&st, "a", r#"{"type":"pick","deck":0}"#).unwrap();
    let st = json_action::<SpellDuel>(&st, "b", r#"{"type":"pick","deck":1}"#).unwrap();
    let s: State = serde_json::from_str(&st).unwrap();
    assert_eq!(s.phase, Phase::Mulligan);
    assert_eq!(serde_json::to_string(&s).unwrap(), st);
    assert!(json_action::<SpellDuel>(&st, "a", r#"{"type":"bogus"}"#).is_err());
    let pv: Value = serde_json::from_str(&json_private_view::<SpellDuel>(&st, "a").unwrap()).unwrap();
    assert_eq!(pv["hand"].as_array().unwrap().len(), OPENING);
    assert_eq!(pv["can_mull"], true);
    let spect: Value = serde_json::from_str(&json_private_view::<SpellDuel>(&st, "zz").unwrap()).unwrap();
    assert_eq!(spect["spectator"], true);
    assert!(spect.get("hand").is_none());
    json_public_view::<SpellDuel>(&st).unwrap();
}

#[test]
fn public_view_holds_no_hidden_information() {
    let mut s = board(20);
    // Cards that appear nowhere public: one in a hand, one on top of a deck.
    s.side_mut("a").hand.clear();
    give(&mut s, "a", "great-wave");
    let uid = s.uid();
    s.side_mut("b").deck.push(Card { uid, c: card_index("riptide-grasp") });
    let public = serde_json::to_string(&SpellDuel::public_view(&s)).unwrap();
    assert!(!public.contains("great-wave") && !public.contains("Great Wave"));
    assert!(!public.contains("riptide-grasp"));
    let v: Value = serde_json::from_str(&public).unwrap();
    assert_eq!(v["sides"]["a"]["hand"], 1);
    assert!(v["sides"]["b"]["deck"].is_number());
    let mine = serde_json::to_string(&SpellDuel::private_view(&s, "a")).unwrap();
    assert!(mine.contains("great-wave"));
    let theirs = serde_json::to_string(&SpellDuel::private_view(&s, "b")).unwrap();
    assert!(!theirs.contains("great-wave") && !theirs.contains("riptide-grasp"));
    // Deck picks stay secret until both have picked.
    let mut s = SpellDuel::setup(&players(2), 2);
    act(&mut s, "a", json!({"type": "pick", "deck": 1}));
    let v: Value = serde_json::to_value(SpellDuel::public_view(&s)).unwrap();
    assert_eq!(v["sides"]["a"]["picked"], true);
    assert!(v["sides"]["a"]["deck_name"].is_null());
}

#[test]
fn private_view_lists_playable_cards_and_targets() {
    let mut s = board(21);
    s.side_mut("a").hand.clear();
    s.side_mut("a").energy = 2;
    let wolf = put(&mut s, "b", "ridge-wolf");
    let flick = give(&mut s, "a", "ember-flick");
    let titan = give(&mut s, "a", "magma-titan");
    let pv = SpellDuel::private_view(&s, "a").mine.unwrap();
    let f = pv.hand.iter().find(|h| h.uid == flick).unwrap();
    assert!(f.playable && f.need);
    assert!(f.targets.contains(&format!("u:{wolf}")) && f.targets.contains(&"p:b".to_string()));
    let t = pv.hand.iter().find(|h| h.uid == titan).unwrap();
    assert!(!t.playable);
    assert_eq!(t.why, "energy");
    let pb = SpellDuel::private_view(&s, "b").mine.unwrap();
    assert!(pb.hand.iter().all(|h| !h.playable && h.why == "turn"));
}

#[test]
fn every_deck_can_win() {
    // Bots pick decks at random; count wins per deck over many duels.
    let mut wins = [0; 3];
    let mut games = [0; 3];
    let mut turns = 0;
    let n = 150;
    for seed in 0..n {
        let mut s = SpellDuel::setup(&players(2), 1000 + seed);
        let pids = s.order.clone();
        bot_playout::<SpellDuel>(&mut s, &pids, 5000);
        let w = s.winner.clone().unwrap();
        for p in &pids {
            games[s.side(p).pick.unwrap()] += 1;
        }
        wins[s.side(&w).pick.unwrap()] += 1;
        turns += s.turn_no;
    }
    eprintln!("wins {wins:?} of {games:?}, {:.1} turns a duel", turns as f64 / n as f64);
    for d in 0..3 {
        let rate = wins[d] as f64 / games[d] as f64;
        assert!(rate > 0.3 && rate < 0.7, "deck {d} wins {rate:.2}");
    }
}

#[test]
#[ignore]
fn matchups() {
    for (x, y) in [(0, 1), (0, 2), (1, 2), (0, 0)] {
        let (mut wx, mut life) = (0, 0);
        for seed in 0..100 {
            let mut s = SpellDuel::setup(&players(2), 5000 + seed);
            act(&mut s, "a", json!({"type": "pick", "deck": x}));
            act(&mut s, "b", json!({"type": "pick", "deck": y}));
            let pids = s.order.clone();
            bot_playout::<SpellDuel>(&mut s, &pids, 5000);
            if s.winner.as_deref() == Some("a") { wx += 1; }
            if s.reason == "life" { life += 1; }
        }
        eprintln!("{x} vs {y}: {wx}/100, {life} on life");
    }
}
