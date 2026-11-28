//! Shared plumbing for CouchLink games.
//!
//! A game implements [`Game`]. The TV keeps the state as JSON and calls the
//! four functions that [`export_game!`] exports to JavaScript. Phones never
//! load the wasm: they only receive the private view the TV sends them.
//!
//! Rules every game follows:
//! - The state is plain serde data with a top-level `order: Vec<String>`
//!   holding the pids of the seated players (the TV uses it for "waiting for…").
//! - `public_view` is what the TV shows. It never contains hidden
//!   information (hands, unrevealed pieces, tile racks, the deck order…).
//! - `private_view` is what one phone shows: the public table plus that
//!   player's own secrets and whatever its buttons need (e.g. legal moves).
//!   A pid that is not seated gets a spectator view.
//! - Illegal or out-of-turn actions leave the state unchanged.
//! - All randomness comes from an [`Rng`] stored in the state.
//! - Bots: a game that sets `BOTS = true` implements [`Game::bot`], which
//!   picks a legal action for a seated player. The TV runs bots for empty
//!   seats (single player) and for players who leave mid-game.

use serde::{de::DeserializeOwned, Deserialize, Serialize};

pub use serde;
pub use serde_json;
pub use wasm_bindgen;

/// A seated player, as the TV passes them to `setup`.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct Player {
    pub pid: String,
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub color: String,
    /// Played by the TV, not a phone. Games rarely need to look at this.
    #[serde(default)]
    pub bot: bool,
}

impl Player {
    pub fn new(pid: &str) -> Self {
        Player { pid: pid.to_string(), name: pid.to_string(), color: String::new(), bot: false }
    }
}

/// For tests: players with pids "a", "b", "c", …
pub fn players(n: usize) -> Vec<Player> {
    (0..n).map(|i| Player::new(&((b'a' + i as u8) as char).to_string())).collect()
}

pub trait Game {
    /// Full game state, kept by the TV and passed back in on every call.
    type State: Serialize + DeserializeOwned;
    /// An action sent by a phone, usually an enum with `#[serde(tag = "type")]`.
    type Action: DeserializeOwned;
    /// What the TV shows.
    type Public: Serialize;
    /// What one phone shows.
    type Private: Serialize;

    fn setup(players: &[Player], seed: u64) -> Self::State;
    fn action(state: &mut Self::State, pid: &str, action: Self::Action);
    fn public_view(state: &Self::State) -> Self::Public;
    fn private_view(state: &Self::State, pid: &str) -> Self::Private;

    /// Whether this game can fill seats with bots.
    const BOTS: bool = false;

    /// The action a bot in seat `pid` takes now, or `None` when that seat
    /// has nothing to do (not its turn, waiting for others…). It may use the
    /// state's `Rng`. Called repeatedly, one action at a time, so a bot that
    /// needs several steps returns them one by one. It must only return
    /// legal actions: one that changes nothing counts as "nothing to do".
    fn bot(_state: &mut Self::State, _pid: &str) -> Option<Self::Action> {
        None
    }
}

// ------------------------------------------------------------ JSON bridge
//
// The wasm exports call these. They are plain Rust so tests can use them.

fn parse<T: DeserializeOwned>(what: &str, json: &str) -> Result<T, String> {
    serde_json::from_str(json).map_err(|e| format!("bad {what}: {e}"))
}

fn dump<T: Serialize>(v: &T) -> Result<String, String> {
    serde_json::to_string(v).map_err(|e| e.to_string())
}

pub fn json_setup<G: Game>(players_json: &str, seed: u64) -> Result<String, String> {
    let players: Vec<Player> = parse("players", players_json)?;
    dump(&G::setup(&players, seed))
}

/// Applies one action. A malformed action is an error (the TV keeps its old
/// state); a well-formed but illegal one changes nothing.
pub fn json_action<G: Game>(state_json: &str, pid: &str, action_json: &str) -> Result<String, String> {
    let mut state: G::State = parse("state", state_json)?;
    let action: G::Action = parse("action", action_json)?;
    G::action(&mut state, pid, action);
    dump(&state)
}

pub fn json_public_view<G: Game>(state_json: &str) -> Result<String, String> {
    let state: G::State = parse("state", state_json)?;
    dump(&G::public_view(&state))
}

pub fn json_private_view<G: Game>(state_json: &str, pid: &str) -> Result<String, String> {
    let state: G::State = parse("state", state_json)?;
    dump(&G::private_view(&state, pid))
}

/// Runs one bot step for `pid`: the new state, or `None` when the bot has
/// nothing to do or its action changed nothing.
pub fn json_bot_step<G: Game>(state_json: &str, pid: &str) -> Result<Option<String>, String> {
    if !G::BOTS {
        return Ok(None);
    }
    let mut state: G::State = parse("state", state_json)?;
    let Some(action) = G::bot(&mut state, pid) else { return Ok(None) };
    let before = dump(&state)?;
    G::action(&mut state, pid, action);
    let after = dump(&state)?;
    Ok(if after == before { None } else { Some(after) })
}

/// Plays a game with bots in every seat until no bot acts for a round, or
/// `max_steps` actions, updating `state`. Returns the number of steps.
/// Handy for testing a game's bot.
pub fn bot_playout<G: Game>(state: &mut G::State, pids: &[String], max_steps: usize) -> usize
where
    G::State: Clone,
{
    let mut steps = 0;
    while steps < max_steps {
        let mut acted = false;
        for pid in pids {
            let json = serde_json::to_string(&*state).expect("state serialises");
            if let Ok(Some(next)) = json_bot_step::<G>(&json, pid) {
                *state = serde_json::from_str(&next).expect("state parses");
                steps += 1;
                acted = true;
            }
        }
        if !acted {
            break;
        }
    }
    steps
}

/// Exports a game to JavaScript with wasm-bindgen:
/// `setup(players_json, seed)`, `action(state_json, pid, action_json)`,
/// `public_view(state_json)`, `private_view(state_json, pid)`,
/// `bot_step(state_json, pid)` (new state JSON, or "" for no action) and
/// `has_bots()`.
/// Each returns a JSON string or throws an error string.
#[macro_export]
macro_rules! export_game {
    ($game:ty) => {
        #[doc(hidden)]
        #[$crate::wasm_bindgen::prelude::wasm_bindgen(wasm_bindgen = $crate::wasm_bindgen, js_name = setup)]
        pub fn __couchlink_setup(players: &str, seed: f64) -> Result<String, String> {
            $crate::json_setup::<$game>(players, seed as u64)
        }

        #[doc(hidden)]
        #[$crate::wasm_bindgen::prelude::wasm_bindgen(wasm_bindgen = $crate::wasm_bindgen, js_name = action)]
        pub fn __couchlink_action(state: &str, pid: &str, action: &str) -> Result<String, String> {
            $crate::json_action::<$game>(state, pid, action)
        }

        #[doc(hidden)]
        #[$crate::wasm_bindgen::prelude::wasm_bindgen(wasm_bindgen = $crate::wasm_bindgen, js_name = public_view)]
        pub fn __couchlink_public_view(state: &str) -> Result<String, String> {
            $crate::json_public_view::<$game>(state)
        }

        #[doc(hidden)]
        #[$crate::wasm_bindgen::prelude::wasm_bindgen(wasm_bindgen = $crate::wasm_bindgen, js_name = bot_step)]
        pub fn __couchlink_bot_step(state: &str, pid: &str) -> Result<String, String> {
            Ok($crate::json_bot_step::<$game>(state, pid)?.unwrap_or_default())
        }

        #[doc(hidden)]
        #[$crate::wasm_bindgen::prelude::wasm_bindgen(wasm_bindgen = $crate::wasm_bindgen, js_name = has_bots)]
        pub fn __couchlink_has_bots() -> bool {
            <$game as $crate::Game>::BOTS
        }

        #[doc(hidden)]
        #[$crate::wasm_bindgen::prelude::wasm_bindgen(wasm_bindgen = $crate::wasm_bindgen, js_name = private_view)]
        pub fn __couchlink_private_view(state: &str, pid: &str) -> Result<String, String> {
            $crate::json_private_view::<$game>(state, pid)
        }
    };
}

// -------------------------------------------------------------------- Rng

/// Small serialisable PRNG (SplitMix64). Keep one in the game state.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct Rng {
    s: u64,
}

impl Rng {
    pub fn new(seed: u64) -> Self {
        Rng { s: seed ^ 0x2545_F491_4F6C_DD1D }
    }

    pub fn next_u64(&mut self) -> u64 {
        self.s = self.s.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.s;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }

    /// Uniform in `0..n`. Panics if `n == 0`.
    pub fn below(&mut self, n: usize) -> usize {
        assert!(n > 0, "Rng::below(0)");
        (((self.next_u64() >> 11) as u128 * n as u128) >> 53) as usize
    }

    /// Uniform in `lo..=hi`.
    pub fn range(&mut self, lo: i64, hi: i64) -> i64 {
        lo + self.below((hi - lo + 1) as usize) as i64
    }

    /// A six-sided die, 1..=6.
    pub fn d6(&mut self) -> u8 {
        self.below(6) as u8 + 1
    }

    /// Uniform in `[0, 1)`.
    pub fn f64(&mut self) -> f64 {
        (self.next_u64() >> 11) as f64 / (1u64 << 53) as f64
    }

    pub fn chance(&mut self, p: f64) -> bool {
        self.f64() < p
    }

    pub fn shuffle<T>(&mut self, v: &mut [T]) {
        for i in (1..v.len()).rev() {
            let j = self.below(i + 1);
            v.swap(i, j);
        }
    }

    pub fn pick<'a, T>(&mut self, v: &'a [T]) -> Option<&'a T> {
        if v.is_empty() { None } else { Some(&v[self.below(v.len())]) }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rng_is_deterministic_and_covers_a_die() {
        let mut a = Rng::new(7);
        let mut b = Rng::new(7);
        for _ in 0..1000 {
            assert_eq!(a.next_u64(), b.next_u64());
        }
        let mut seen = [false; 6];
        for _ in 0..600 {
            let d = a.d6();
            assert!((1..=6).contains(&d));
            seen[d as usize - 1] = true;
        }
        assert!(seen.iter().all(|&x| x));
    }

    #[test]
    fn rng_round_trips_through_json() {
        let mut r = Rng::new(3);
        r.next_u64();
        let mut r2: Rng = serde_json::from_str(&serde_json::to_string(&r).unwrap()).unwrap();
        assert_eq!(r.next_u64(), r2.next_u64());
    }
}
