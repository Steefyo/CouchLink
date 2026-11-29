# Go

**2 players.** Surround territory on the big board. Place your stones from your phone.

| Night | Day |
| --- | --- |
| <img src="tv-night.png" alt="The main screen at night: a 9×9 game in progress with both players, their captures and the last move" width="420"> | <img src="tv-day.png" alt="The main screen by day: the same 9×9 game in progress" width="420"> |

<p>
  <img src="phone-aim.png" alt="A phone aiming a black stone, with Place at H4 ready to confirm" width="200">
  <img src="phone-zoom.png" alt="A phone on a 19×19 board with the magnifier showing the exact intersection" width="200">
  <img src="phone-count.png" alt="A phone during counting, with territory marked and the score" width="200">
  <img src="phone-wait-night.png" alt="The other phone in night mode, waiting after losing two stones" width="200">
</p>

## On the main screen

The big board with coordinates, the last stone ringed and the ko point marked. Beside it, both players with their stone colour, captures and whose turn it is, and a headline for every move ("Ann played F5 and captured 2 stones"). New stones drop in and captured stones fade off the board; a capture of three or more stones also flashes across the board. After two passes the main screen shows the territory and a running count, and when both players accept, the territory fills in point by point before the winner is announced.

## On your phone

- **Setup:** pick 9×9 (default), 13×13 or 19×19 and swap colours if you like. Either phone can change these; then **Start**.
- **Your turn:** tap near a point. Only legal points can be picked: occupied points, suicide and the ko point are skipped. A crosshair and a ghost stone show your aim; on 13×13 and 19×19 a magnifier shows the exact intersection and arrow buttons nudge the aim one point at a time. Tap **Place at D4** to play, or **Pass**. **Resign** needs a second tap.
- **Their turn:** your phone shows the board and vibrates when you lose stones, harder for a big capture.
- **Counting:** tap a group to mark it dead or alive (the computer guesses first). **Accept count** when you agree, or **Resume play**.

## Rules

- Black moves first. Players alternate placing a stone on an empty intersection or passing.
- A group with no liberties is captured. Suicide is not allowed unless the move captures. Simple ko: you may not immediately retake a single stone that just captured a single stone.
- Two passes in a row end play. The computer marks the groups it thinks are dead; either player can change that, and both accept the count. Resuming takes back the two passes.
- Area (Chinese) scoring: your living stones plus the empty points only you surround. White gets 7.5 komi, so there are no draws. Either player may resign at any time.
- In a rematch the colours swap.

## Bots

Add a bot in the lobby to play alone. You still pick the board and tap **Start**; the bot takes the other colour. It reads the board one move ahead: it captures when it can, rescues its groups in atari, avoids self-atari, never fills its own eyes, and otherwise plays near the last move on good lines, with a little randomness. It passes once only pointless moves inside settled territory are left, or when you pass and it is ahead, and it accepts the count at once (it accepts again if you change the dead stones). The rematch is yours to start. The bot also takes over the seat of a player who leaves.

## Code

| Part | Where |
| --- | --- |
| Rules (Rust → wasm) | [rust/games/go](../../../rust/games/go/src/lib.rs) |
| TV and phone renderers | [js/games/go.js](../../../js/games/go.js) |
| Play-through | [tests/e2e/go.mjs](../../../tests/e2e/go.mjs) |

Refresh the screenshots with `node tests/e2e/go.mjs --screenshots`.
