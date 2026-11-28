// Game registry.
//
// A game is a Rust crate in rust/games/<id> (the rules, compiled to wasm and
// run only on the TV) plus a JS module here with the renderers:
//
//   id, name, blurb       identity shown in the lobby; id = crate folder name
//   players: [min, max]   how many phones can play
//   renderTV(el, publicView, ctx)
//   renderPhone(el, privateView, ctx)   ctx.send(action) talks to the TV
//
// ctx.players is a map pid -> { name, color } in both renderers.
// The wasm side exports setup / action / public_view / private_view
// (see rust/core/src/lib.rs); js/logic.js loads it for host.js.

import battleship from './battleship.js';
import snakesLadders from './snakes-ladders.js';

export const GAMES = [battleship, snakesLadders];

// Shown greyed out in the lobby until they are ported.
export const COMING_SOON = [
  'Stratego', 'Picture Poker', 'Monopoly', 'Catan', 'Risk', 'Triominos',
  'Dominoes', 'Rolit', 'Chess', 'Xiangqi', 'Go',
];

export const gameById = (id) => GAMES.find((g) => g.id === id);
