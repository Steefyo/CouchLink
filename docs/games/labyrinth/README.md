# Labyrinth

**2–4 players.** Push the maze around, then race through it to the treasures only your phone knows about.

| Night | Day |
| --- | --- |
| <img src="tv-night.png" alt="The main screen at night: the maze, a treasure just found, and each player's finds" width="420"> | <img src="tv-day.png" alt="The main screen by day: the maze, the spare tile and each player's finds" width="420"> |

<p>
  <img src="phone-push.png" alt="A phone previewing a push: the shifted maze with the reachable squares highlighted" width="200">
  <img src="phone-walk.png" alt="A phone picking a square to walk to" width="200">
  <img src="phone-wait-night.png" alt="A phone in night mode waiting while another player pushes" width="200">
</p>

## On the main screen

The 7×7 maze with every token, the 12 entry points round the edge (the one that would undo the last push is crossed out), the spare tile, and each player's treasures found so far. A push slides the whole row or column across the board, with the pushed-out tile leaving at the far end; a token riding it wraps round to the other side with a big "rides round!" moment. Walks hop square by square, and a found treasure pops up large with its name.

## On your phone

- **Your secret card:** the treasure you are hunting now, how many you have found and how many are left. It glows on your board when the push or walk can reach it.
- **Push:** tap the spare tile (or the arrows beside it) to turn it, then tap an arrow round the board. The phone previews the shifted maze and highlights every square you could walk to afterwards. Tap **Push** when you like it.
- **Walk:** tap a highlighted square and **Walk there**, or **Stay here**.
- **Their turn:** your board follows along; your phone buzzes when a push sends your token round, and when you find a treasure.

## Rules

- 49 tiles on a 7×7 board plus one spare: straights, corners and T-junctions. The 16 tiles where an odd row meets an odd column are fixed (the corners are the four start corners); rows and columns 2, 4 and 6 slide.
- 24 treasures (our own set: lantern, compass, anchor, teapot and friends) sit on tiles. Each player is dealt a secret stack: 12 each with 2 players, 8 with 3, 6 with 4.
- On your turn, first turn the spare tile and push it in at one of the 12 entry points, but never straight back where the previous push came out. The tile at the far end is pushed out and becomes the new spare; any token on it moves round to the tile just pushed in.
- Then walk any distance along connected corridors, or stay. Tokens may share squares.
- End your walk on your current treasure to find it and take your next card. Treasures can only be found at the end of a walk.
- With every treasure found, the first player back on their own start corner wins. In a rematch, the next player round the table starts.

## Bots

A bot tries every rotation of the spare at every open entry point and keeps the push that brings its goal (its treasure, or its corner once it has found everything) in reach; failing that, the push that lets it get closest. It also avoids pushes that open the way home for an opponent who has found everything, which everyone can see on the main screen. Then it walks onto its goal or to the reachable square nearest to it. It only uses its own card and the public table.

## Code

| Part | Where |
| --- | --- |
| Rules (Rust → wasm) | [rust/games/labyrinth](../../../rust/games/labyrinth/src/lib.rs) |
| Main screen and phone renderers | [js/games/labyrinth.js](../../../js/games/labyrinth.js) |
| Play-through | [tests/e2e/labyrinth.mjs](../../../tests/e2e/labyrinth.mjs) |

Refresh the screenshots with `node tests/e2e/labyrinth.mjs --screenshots`.
