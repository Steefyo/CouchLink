# Triominos

**2 to 4 players.** Match the numbers on the corners of triangular tiles. The main screen numbers every open spot; your phone tells you which of them your tile fits.

| Night | Day |
| --- | --- |
| <img src="tv-night.png" alt="The main screen at night: the board with every open spot numbered, scores and tile counts" width="420"> | <img src="tv-day.png" alt="The main screen by day: the board with every open spot numbered, scores and tile counts" width="420"> |

<p>
  <img src="phone-turn.png" alt="A phone on its turn: a tile picked and the spots it fits" width="200">
  <img src="phone-waiting.png" alt="A waiting phone planning ahead" width="200">
  <img src="phone-turn-night.png" alt="The same turn in night mode" width="200">
</p>

## On the main screen

The board, with every open spot marked and numbered in reading order, never hinting at who can fill it. The side panel shows each player's score and how many tiles they hold (never which), whose turn it is and how many tiles they have drawn, the last moves and the pool. A new tile lands with a spin and the scorer's total pops; bridges, hexagons, triple openings and going out get a big callout, and the end of each round brings up a score table.

## On your phone

- **Your rack:** tiles that fit somewhere are bright, the rest are dimmed; freshly drawn tiles are marked *new*.
- **Your turn:** tap a tile and buttons light up for every spot it fits, already rotated, each with a preview of the tile as it will land and what it scores (bonuses flagged). Tap a spot to play there. If nothing fits, draw (−5) or pass.
- **Waiting:** tap a tile to plan ahead and see where it would fit right now. Your phone buzzes when your turn comes, on your bonuses and at the end of a round.

## Rules

- 56 tiles, every combination of three numbers from 0 to 5, rising clockwise. 2 players get 9 tiles each, 3 or 4 players 7 each; the rest is the pool.
- The highest triple opens (with no triples, the highest tile), with any tile. Opening with a triple scores +10, with 0-0-0 +40.
- A tile goes next to the board along at least one side, and every corner must match all the numbers it touches. It scores the sum of its numbers, plus 40 for a **bridge** (one side and the opposite corner touch the board) or 50 / 60 / 70 for completing one / two / three **hexagons**.
- Instead of playing you may draw, up to 3 tiles a turn, −5 each. After 3 draws you may pass for −10; with an empty pool, passing is free.
- Going out scores +25 plus every number left in the other racks. If the pool is empty and nobody can move, the lowest rack collects the difference to each other rack.
- Rounds continue until someone reaches 400 points; the highest score wins. A new game starts with the next player first.

## Bots

Add bots in the lobby to fill seats. A bot only looks at its own rack and the table: it places the tile and spot that score the most, bonuses included (bridges, hexagons, opening triples), draws when nothing fits, and passes when it must. Between rounds the people tap **Next round**, so everyone can read the results; a table of bots alone deals on by itself. A bot also takes over the seat of a player who leaves.

## Code

| Part | Where |
| --- | --- |
| Rules (Rust → wasm) | [rust/games/triominos](../../../rust/games/triominos/src/lib.rs) |
| TV and phone renderers | [js/games/triominos.js](../../../js/games/triominos.js) |
| Play-through | [tests/e2e/triominos.mjs](../../../tests/e2e/triominos.mjs) |

Refresh the screenshots with `node tests/e2e/triominos.mjs --screenshots`.
