# Rummikub

**2 to 4 players.** Lay sets and runs of numbered tiles and rearrange the whole table to get rid of your rack. Your rack and a private draft of the table are on your phone; the main screen shows the table everyone shares.

| Night | Day |
| --- | --- |
| <img src="tv-night.png" alt="The main screen at night: sets and runs on the table, rack counts and the pool" width="420"> | <img src="tv-day.png" alt="The main screen by day: sets and runs on the table, rack counts and the pool" width="420"> |

<p>
  <img src="phone-turn.png" alt="A phone on its turn: the table, the rack and the Draw button" width="200">
  <img src="phone-draft.png" alt="A phone half-way through rearranging: one group marked invalid, a tile picked up" width="200">
  <img src="phone-draft-night.png" alt="The same draft in night mode" width="200">
</p>

## On the main screen

The table: every set and run, sized to fit however busy it gets, with a joker showing the number it stands for. Tiles just laid from a rack drop in and stay outlined until the next play. The side panel shows whose turn it is, how many tiles each player holds (never which), who has made their first meld, the running totals, the last moves and the pool. A first meld of 40 or more, a joker taken from the table and going out get a big callout; at the end of a round the racks are revealed in a score table.

## On your phone

- **Your rack**, sorted by colour (Sort 789) or by number (Sort 777); the tile you drew last is marked *new*.
- **Your draft of the table:** tap tiles to pick them up, from your rack or (after your first meld) from any group on the table, then tap **+** on a group or **New group** to drop them there. Every group shows a live check mark with its kind and value, or what is wrong with it. **Back to rack** returns your own tiles; **Undo all** goes back to the start of the turn.
- **Done** lights up only when every group is valid and you laid at least one tile (and, for a first meld, 30 points or more). Nothing reaches the main screen until you tap it. With nothing to lay, tap **Draw a tile**.
- **Waiting:** plan ahead in your draft; it resets when the table changes. Your phone buzzes when your turn comes and on your big moments.

## Rules

- 106 tiles: the numbers 1 to 13 in four colours, twice, and two jokers. Everyone gets 14; the rest is the pool.
- A **set** is 3 or 4 tiles of one number in different colours. A **run** is 3 or more consecutive numbers of one colour (13 does not wrap to 1). A joker stands in for any tile.
- Your **first meld** comes from your own rack only: new groups worth at least 30 points together, with the table left as it is.
- After that you may rearrange the table freely: add to groups, split them, move tiles between them, or take a joker by putting what it stands for in its place. At the end of your turn every group must be valid, every tile that was on the table must still be there, and at least one tile must come from your rack.
- If you can't or won't lay a tile, draw one and your turn ends. With the pool empty you pass.
- The first player to empty their rack wins the round. Everyone else loses the points left in their rack (a joker costs 30) and the winner gains them all. If the pool is empty and everyone passes in a row, the smallest rack wins the difference to every other rack.
- **Play again** deals a new round with the next player first; the totals carry on.

Simplifications: there is no turn timer, and a joker taken from the table only has to stay on the table (it need not be played with two tiles from your rack).

## Bots

Add bots in the lobby to fill seats. A bot only looks at its own rack and the table. Before its first meld it searches its rack for the combination of sets and runs worth 30 or more that lays the most tiles. After that it greedily lays new groups from its rack, extends groups on the table, splits a run to fit a tile in the middle, borrows spare tiles (the end of a long run, one of a set of four) to build a new group with its own tiles, and swaps a tile in for a joker to use the joker elsewhere. When nothing fits it draws. After a round the people tap **Play again**; a table of bots alone deals on by itself. A bot also takes over the seat of a player who leaves.

## Code

| Part | Where |
| --- | --- |
| Rules (Rust → wasm) | [rust/games/rummikub](../../../rust/games/rummikub/src/lib.rs) |
| Main screen and phone renderers | [js/games/rummikub.js](../../../js/games/rummikub.js) |
| Play-through | [tests/e2e/rummikub.mjs](../../../tests/e2e/rummikub.mjs) |

Refresh the screenshots with `node tests/e2e/rummikub.mjs --screenshots`.
