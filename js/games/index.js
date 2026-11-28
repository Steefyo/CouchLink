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
import uno from './uno.js';
import texasHoldem from './texas-holdem.js';
import blackjack from './blackjack.js';
import baccarat from './baccarat.js';
import roulette from './roulette.js';
import bingo from './bingo.js';
import yahtzee from './yahtzee.js';
import ludo from './ludo.js';
import backgammon from './backgammon.js';
import liarsDice from './liars-dice.js';
import rps from './rps.js';
import trivia from './trivia.js';
import gameShow from './game-show.js';
import wordSpies from './word-spies.js';
import werewolf from './werewolf.js';

export const GAMES = [battleship, stratego, picturePoker, monopoly, catan, risk, triominos, dominoes, rolit, chess, xiangqi, go, snakesLadders, uno, texasHoldem, blackjack, baccarat, roulette, bingo, yahtzee, ludo, backgammon, liarsDice, rps, trivia, gameShow, wordSpies, werewolf];

// Shown greyed out in the lobby until they are ported.
export const COMING_SOON = ["Scrabble", "Rummikub", "Card Draft", "Spell Duel", "The Game of Life", "Ganzenbord", "Connect 4", "Guess Who", "Hangman", "Mastermind", "Clue", "Checkers", "Hitster", "Horse Race", "Labyrinth", "Bridge", "Rummy", "Crazy Eights", "Old Maid"];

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
  'uno': '🟥',
  'texas-holdem': '♠️',
  'blackjack': '🂡',
  'baccarat': '💎',
  'roulette': '🎡',
  'bingo': '🔢',
  'yahtzee': '🎲',
  'ludo': '🏠',
  'backgammon': '⚖️',
  'liars-dice': '🤥',
  'rps': '✂️',
  'trivia': '❓',
  'game-show': '🎤',
  'word-spies': '🕵️',
  'werewolf': '🐺',
  'scrabble': '🔤',
  'rummikub': '🀄',
  'card-draft': '🍣',
  'spell-duel': '🪄',
  'game-of-life': '🚗',
  'ganzenbord': '🪿',
  'connect-four': '🟡',
  'guess-who': '🧑',
  'hangman': '🪢',
  'mastermind': '🧠',
  'clue': '🔎',
  'checkers': '⛀',
  'hitster': '🎵',
  'horse-race': '🏇',
  'labyrinth': '🧭',
  'bridge': '🌉',
  'rummy': '🃑',
  'crazy-eights': '8️⃣',
  'old-maid': '👵',
};
export const iconFor = (idOrName) => ICONS[idOrName] || ICONS[NAME_TO_ID[idOrName]] || '🎲';
const NAME_TO_ID = { "Battleship": 'battleship', "Stratego": 'stratego', "Picture Poker": 'picture-poker', "Monopoly": 'monopoly', "Catan": 'catan', "Risk": 'risk', "Triominos": 'triominos', "Dominoes": 'dominoes', "Rolit": 'rolit', "Chess": 'chess', "Xiangqi": 'xiangqi', "Go": 'go', "Snakes & Ladders": 'snakes-ladders', "UNO": 'uno', "Texas Hold'em": 'texas-holdem', "Blackjack": 'blackjack', "Baccarat": 'baccarat', "Roulette": 'roulette', "Bingo": 'bingo', "Yahtzee": 'yahtzee', "Ludo": 'ludo', "Backgammon": 'backgammon', "Liar's Dice": 'liars-dice', "Rock Paper Scissors": 'rps', "Trivia": 'trivia', "Game Show": 'game-show', "Word Spies": 'word-spies', "Werewolf": 'werewolf', "Scrabble": 'scrabble', "Rummikub": 'rummikub', "Card Draft": 'card-draft', "Spell Duel": 'spell-duel', "The Game of Life": 'game-of-life', "Ganzenbord": 'ganzenbord', "Connect 4": 'connect-four', "Guess Who": 'guess-who', "Hangman": 'hangman', "Mastermind": 'mastermind', "Clue": 'clue', "Checkers": 'checkers', "Hitster": 'hitster', "Horse Race": 'horse-race', "Labyrinth": 'labyrinth', "Bridge": 'bridge', "Rummy": 'rummy', "Crazy Eights": 'crazy-eights', "Old Maid": 'old-maid' };
