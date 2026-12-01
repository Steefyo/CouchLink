// Game registry.
//
// A game is a Rust crate in rust/games/<id> (the rules, compiled to wasm and
// run only on the main screen) plus a JS module here with the renderers:
//
//   id, name, blurb       identity shown in the lobby; id = crate folder name
//   players: [min, max]   how many phones can play
//   renderTV(el, publicView, ctx)
//   renderPhone(el, privateView, ctx)   ctx.send(action) talks to the main screen
//
// ctx.players is a map pid -> { name, color } in both renderers.
// The wasm side exports setup / action / public_view / private_view
// (see rust/core/src/lib.rs); js/logic.js loads it for host.js.

import thirtySeconds from './thirty-seconds.js';
import baccarat from './baccarat.js';
import backgammon from './backgammon.js';
import battleship from './battleship.js';
import bingo from './bingo.js';
import blackjack from './blackjack.js';
import bridge from './bridge.js';
import cardDraft from './card-draft.js';
import catan from './catan.js';
import checkers from './checkers.js';
import chess from './chess.js';
import clue from './clue.js';
import codenames from './codenames.js';
import connectFour from './connect-four.js';
import crazyEights from './crazy-eights.js';
import dominoes from './dominoes.js';
import familyFeud from './family-feud.js';
import gameOfLife from './game-of-life.js';
import gameShow from './game-show.js';
import ganzenbord from './ganzenbord.js';
import go from './go.js';
import guessWho from './guess-who.js';
import hangman from './hangman.js';
import hitster from './hitster.js';
import horseRace from './horse-race.js';
import labyrinth from './labyrinth.js';
import liarsDice from './liars-dice.js';
import lingo from './lingo.js';
import ludo from './ludo.js';
import mahjong from './mahjong.js';
import mastermind from './mastermind.js';
import monopoly from './monopoly.js';
import oldMaid from './old-maid.js';
import picturePoker from './picture-poker.js';
import punchline from './punchline.js';
import risk from './risk.js';
import rps from './rps.js';
import rolit from './rolit.js';
import roulette from './roulette.js';
import rummikub from './rummikub.js';
import rummy from './rummy.js';
import scrabble from './scrabble.js';
import shogi from './shogi.js';
import skipBo from './skip-bo.js';
import snakesLadders from './snakes-ladders.js';
import solitaire from './solitaire.js';
import spellDuel from './spell-duel.js';
import stratego from './stratego.js';
import texasHoldem from './texas-holdem.js';
import triominos from './triominos.js';
import trivia from './trivia.js';
import uno from './uno.js';
import werewolf from './werewolf.js';
import wheelOfFortune from './wheel-of-fortune.js';
import millionaire from './millionaire.js';
import wordle from './wordle.js';
import xiangqi from './xiangqi.js';
import yahtzee from './yahtzee.js';

export const GAMES = [thirtySeconds, baccarat, backgammon, battleship, bingo, blackjack, bridge, cardDraft, catan, checkers, chess, clue, codenames, connectFour, crazyEights, dominoes, familyFeud, gameOfLife, gameShow, ganzenbord, go, guessWho, hangman, hitster, horseRace, labyrinth, liarsDice, lingo, ludo, mahjong, mastermind, monopoly, oldMaid, picturePoker, punchline, risk, rps, rolit, roulette, rummikub, rummy, scrabble, shogi, skipBo, snakesLadders, solitaire, spellDuel, stratego, texasHoldem, triominos, trivia, uno, werewolf, wheelOfFortune, millionaire, wordle, xiangqi, yahtzee];

// Shown greyed out in the lobby until they are ported.
export const COMING_SOON = [];

export const gameById = (id) => GAMES.find((g) => g.id === id);

export const ICONS = {
  'thirty-seconds': '⏱️',
  'baccarat': '💎',
  'backgammon': '⚖️',
  'battleship': '🚢',
  'bingo': '🔢',
  'blackjack': '🂡',
  'bridge': '🌉',
  'card-draft': '🧺',
  'catan': '🌾',
  'checkers': '⛀',
  'chess': '♞',
  'clue': '🔎',
  'codenames': '🕵️',
  'connect-four': '🟡',
  'crazy-eights': '8️⃣',
  'dominoes': '🁣',
  'family-feud': '👪',
  'game-of-life': '🚗',
  'game-show': '🎤',
  'ganzenbord': '🪿',
  'go': '⚫',
  'guess-who': '🧑',
  'hangman': '🪢',
  'hitster': '🎵',
  'horse-race': '🏇',
  'labyrinth': '🧭',
  'liars-dice': '🤥',
  'lingo': '🟩',
  'ludo': '🏠',
  'mahjong': '🀅',
  'mastermind': '🧠',
  'monopoly': '🎩',
  'old-maid': '👵',
  'picture-poker': '🃏',
  'punchline': '🗯️',
  'risk': '🌍',
  'rps': '✂️',
  'rolit': '🟠',
  'roulette': '🔴',
  'rummikub': '🀄',
  'rummy': '🃑',
  'scrabble': '🔤',
  'shogi': '☗',
  'skip-bo': '🔢',
  'snakes-ladders': '🐍',
  'solitaire': '🂮',
  'spell-duel': '🪄',
  'stratego': '🎖️',
  'texas-holdem': '♠️',
  'triominos': '🔺',
  'trivia': '❓',
  'uno': '🟥',
  'werewolf': '🐺',
  'wheel-of-fortune': '🎡',
  'millionaire': '💰',
  'wordle': '🔠',
  'xiangqi': '帥',
  'yahtzee': '🎲',
};
export const iconFor = (idOrName) => ICONS[idOrName] || ICONS[NAME_TO_ID[idOrName]] || '🎲';
const NAME_TO_ID = { "30 Seconds": 'thirty-seconds', "Baccarat": 'baccarat', "Backgammon": 'backgammon', "Battleship": 'battleship', "Bingo": 'bingo', "Blackjack": 'blackjack', "Bridge": 'bridge', "Card Draft": 'card-draft', "Catan": 'catan', "Checkers": 'checkers', "Chess": 'chess', "Clue": 'clue', "Codenames": 'codenames', "Connect 4": 'connect-four', "Crazy Eights": 'crazy-eights', "Dominoes": 'dominoes', "Family Feud": 'family-feud', "The Game of Life": 'game-of-life', "Game Show": 'game-show', "Ganzenbord": 'ganzenbord', "Go": 'go', "Guess Who": 'guess-who', "Hangman": 'hangman', "Hitster": 'hitster', "Horse Race": 'horse-race', "Labyrinth": 'labyrinth', "Liar's Dice": 'liars-dice', "Lingo": 'lingo', "Ludo": 'ludo', "Mahjong": 'mahjong', "Mastermind": 'mastermind', "Monopoly": 'monopoly', "Old Maid": 'old-maid', "Picture Poker": 'picture-poker', "Punchline": 'punchline', "Risk": 'risk', "Rock Paper Scissors": 'rps', "Rolit": 'rolit', "Roulette": 'roulette', "Rummikub": 'rummikub', "Rummy": 'rummy', "Scrabble": 'scrabble', "Shogi": 'shogi', "Skip-Bo": 'skip-bo', "Snakes & Ladders": 'snakes-ladders', "Solitaire": 'solitaire', "Spell Duel": 'spell-duel', "Stratego": 'stratego', "Texas Hold'em": 'texas-holdem', "Triominos": 'triominos', "Trivia": 'trivia', "UNO": 'uno', "Werewolf": 'werewolf', "Wheel of Fortune": 'wheel-of-fortune', "Who Wants to Be a Millionaire": 'millionaire', "Wordle": 'wordle', "Xiangqi": 'xiangqi', "Yahtzee": 'yahtzee' };

/** Lobby sections: [{ id, name, games: [ids or names of games not built yet] }]. */
export const CATEGORIES = [{"id": "board", "name": "Board games", "games": ["battleship", "stratego", "monopoly", "catan", "risk", "chess", "xiangqi", "go", "shogi", "checkers", "backgammon", "ludo", "snakes-ladders", "rolit", "game-of-life", "ganzenbord", "connect-four", "labyrinth", "clue", "guess-who", "mastermind"]}, {"id": "cards", "name": "Card games", "games": ["uno", "texas-holdem", "bridge", "rummy", "crazy-eights", "old-maid", "card-draft", "spell-duel", "skip-bo", "solitaire"]}, {"id": "casino", "name": "Casino", "games": ["blackjack", "baccarat", "roulette", "picture-poker"]}, {"id": "dice", "name": "Dice", "games": ["yahtzee", "liars-dice", "horse-race"]}, {"id": "tiles", "name": "Tiles & words", "games": ["triominos", "dominoes", "rummikub", "mahjong", "scrabble", "hangman", "lingo", "wordle"]}, {"id": "party", "name": "Party & quiz", "games": ["trivia", "game-show", "millionaire", "family-feud", "wheel-of-fortune", "codenames", "werewolf", "bingo", "hitster", "punchline", "thirty-seconds", "rps"]}];
export const categoryOf = (idOrName) => (CATEGORIES.find((c) => c.games.includes(idOrName) || c.games.includes(NAME_TO_ID[idOrName])) || CATEGORIES[0]).id;
