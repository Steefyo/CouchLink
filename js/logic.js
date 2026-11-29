// Loads each game's rules, compiled from Rust to WebAssembly (pkg/<id>/).
// Only the main screen loads these; phones just render the views the main screen sends.
//
// The wasm side works on JSON strings. This wrapper turns them into the
// plain-object API host.js uses:
//   setup(players) -> state
//   action(state, pid, a) -> new state (throws on a malformed action)
//   publicView(state), privateView(state, pid)
//   botStep(state, pid) -> new state, or null when that bot has nothing to do
//   hasBots: whether the game can seat bots

const loaded = new Map(); // id -> logic
const failed = new Map(); // id -> error message

async function load(id) {
  const mod = await import(new URL(`../pkg/${id}/logic.js`, import.meta.url).href);
  await mod.default(); // fetches and instantiates logic_bg.wasm next to it
  const J = JSON.stringify, P = JSON.parse;
  return {
    setup: (players) => P(mod.setup(J(players), Math.floor(Math.random() * 2 ** 52))),
    action: (state, pid, a) => P(mod.action(J(state), String(pid), J(a ?? null))),
    publicView: (state) => P(mod.public_view(J(state))),
    privateView: (state, pid) => P(mod.private_view(J(state), String(pid))),
    botStep: (state, pid) => {
      const next = mod.bot_step?.(J(state), String(pid));
      return next ? P(next) : null;
    },
    hasBots: !!mod.has_bots?.(),
  };
}

/** Loads every game's wasm. A game that fails to load is left out. */
export async function loadAll(ids) {
  await Promise.all(ids.map(async (id) => {
    try {
      loaded.set(id, await load(id));
    } catch (e) {
      failed.set(id, String(e?.message || e));
      console.warn(`[couchlink] rules for ${id} did not load (run scripts/build.sh?)`, e);
    }
  }));
}

export const logicFor = (id) => loaded.get(id);
export const loadError = (id) => failed.get(id);
