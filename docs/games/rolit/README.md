# Rolit

**2–4 players.** Drop a ball next to the others, trap a line of rival colours and watch it roll over to yours. When the tray is full, the most balls wins.

| Night | Day |
| --- | --- |
| <img src="tv-night.png" alt="The main screen at night: the tray mid-game, scores and the last move" width="420"> | <img src="tv-day.png" alt="The main screen by day: the tray mid-game, scores and the last move" width="420"> |

<p>
  <img src="phone-pick.png" alt="A phone on its turn with a square picked and the balls it would roll pulsing" width="200">
  <img src="phone-wait.png" alt="A phone waiting while another player chooses" width="200">
  <img src="phone-pick-night.png" alt="The same pick in night mode" width="200">
</p>

## On the main screen

The big tray with coordinates, every player's score and a bar of the colours on the board. Faint dots show where the current player may go, and the side panel says whether a capture is forced. When a ball lands, the captured balls roll over in a cascade outward from it, a "+N" callout pops up for big captures, and each player's gain or loss flashes next to their score. At the end the ranking appears over the tray.

## On your phone

- **Your turn:** the tray with your legal squares ringed in your colour; the number in each is how many balls it would roll. Tap one to preview it (the balls that would roll pulse), then tap it again or press **Place**.
- **Their turn:** the same tray, the scores and what the last move did to you. Your phone vibrates when you lose three or more balls in one move.
- **The end:** your result and **Play again**, which starts a new round with the next player going first.

## Rules

- An 8×8 tray starts with four balls in the middle: red d4, yellow e4, green e5, blue d5. Each player plays one colour (matched to their CouchLink colour where possible). With two players they take a diagonal pair, red + green or yellow + blue, and the other two balls stay as neutrals; with three, one colour is neutral.
- On your turn place a ball of your colour on an empty square touching any ball (diagonals count).
- Every straight line (in any of the eight directions) of other colours, neutrals included, enclosed between the new ball and one of yours rolls over to your colour.
- If any square would capture, you must capture. Otherwise you may place on any touching square.
- Players move in seat order; the first player of the first round is drawn at random. The game ends when the tray is full, and the colour with the most balls wins (ties share the win).

## Bots

Add bots in the lobby to fill seats. A bot rolls as many balls as it can, grabs a corner whenever one is on offer, and avoids squares that hand an opponent a corner on their next turn or sit diagonally next to an empty corner. It plays as soon as its turn comes, and the rematch is left to the people. A bot also takes over the seat of a player who leaves.

## Code

| Part | Where |
| --- | --- |
| Rules (Rust → wasm) | [rust/games/rolit](../../../rust/games/rolit/src/lib.rs) |
| TV and phone renderers | [js/games/rolit.js](../../../js/games/rolit.js) |
| Play-through | [tests/e2e/rolit.mjs](../../../tests/e2e/rolit.mjs) |

Refresh the screenshots with `node tests/e2e/rolit.mjs --screenshots`.
