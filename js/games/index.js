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
import stratego from './stratego.js';
import picturePoker from './picture-poker.js';
import monopoly from './monopoly.js';
import catan from './catan.js';
import risk from './risk.js';
import triominos from './triominos.js';
import dominoes from './dominoes.js';
import rolit from './rolit.js';
import chess from './chess.js';
import xiangqi from './xiangqi.js';
import go from './go.js';
import snakesLadders from './snakes-ladders.js';

export const GAMES = [battleship, stratego, picturePoker, monopoly, catan, risk, triominos, dominoes, rolit, chess, xiangqi, go, snakesLadders];

// Shown greyed out in the lobby until they are ported.
export const COMING_SOON = [];

export const gameById = (id) => GAMES.find((g) => g.id === id);

export const ICONS = {
  'battleship': '🚢',
  'stratego': '🎖️',
  'picture-poker': '🃏',
  'monopoly': '🎩',
  'catan': '🌾',
  'risk': '🌍',
  'triominos': '🔺',
  'dominoes': '🁣',
  'rolit': '🔴',
  'chess': '♞',
  'xiangqi': '帥',
  'go': '⚫',
  'snakes-ladders': '🐍',
};
export const iconFor = (idOrName) => ICONS[idOrName] || ICONS[NAME_TO_ID[idOrName]] || '🎲';
const NAME_TO_ID = { 'Battleship': 'battleship', 'Stratego': 'stratego', 'Picture Poker': 'picture-poker', 'Monopoly': 'monopoly', 'Catan': 'catan', 'Risk': 'risk', 'Triominos': 'triominos', 'Dominoes': 'dominoes', 'Rolit': 'rolit', 'Chess': 'chess', 'Xiangqi': 'xiangqi', 'Go': 'go', 'Snakes & Ladders': 'snakes-ladders' };
