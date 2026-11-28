// Game registry.
//
// A game is a plain object. The TV owns the state; phones only see views.
//
//   id, name, blurb       identity shown in the lobby
//   players: [min, max]   how many phones can play
//   setup(players)        -> state (must be JSON-serialisable)
//                          players = [{ pid, name, color }]
//   action(state, pid, a) mutate state for an action sent from a phone
//   publicView(state)     -> what the TV shows (no secrets)
//   privateView(state, pid) -> what one phone shows (its own secrets only)
//   renderTV(el, publicView, ctx)
//   renderPhone(el, privateView, ctx)   ctx.send(action) talks to the TV
//
// ctx.players is a map pid -> { name, color } in both renderers.

import battleship from './battleship.js';

export const GAMES = [battleship];

// Shown greyed out in the lobby until they are ported.
export const COMING_SOON = [
  'Stratego', 'Picture Poker', 'Monopoly', 'Catan', 'Risk', 'Triominos',
  'Dominoes', 'Rolit', 'Chess', 'Xiangqi', 'Go', 'Snakes & Ladders',
];

export const gameById = (id) => GAMES.find((g) => g.id === id);
