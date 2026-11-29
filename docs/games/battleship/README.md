# Battleship

**2 players.** Hide your fleet on your phone, then take turns firing. Shots land on the main screen.

| Night | Day |
| --- | --- |
| <img src="tv-night.png" alt="The main screen at night: both oceans with every shot so far" width="420"> | <img src="tv-day.png" alt="The main screen by day: both oceans with every shot so far" width="420"> |

<p>
  <img src="phone-aim.png" alt="A phone aiming at the opponent's waters" width="200">
  <img src="phone-fleet.png" alt="A phone showing its own fleet" width="200">
  <img src="phone-fleet-night.png" alt="The same phone in night mode" width="200">
</p>

## On the main screen

Both oceans side by side, with every shot marked as a hit or a miss. Ships only appear once they are sunk, and every fleet is revealed when the game ends. The ocean being fired at is outlined, and the banner announces each shot and its result.

## On your phone

- **Placing:** your fleet starts in a random layout. Tap a ship to pick it up, tap a square to move it, rotate it, or shuffle the whole fleet. Tap **Ready** when you are happy.
- **Your turn:** tap a square on the targeting grid, then **Fire**.
- **Their turn:** your phone shows your own fleet and vibrates when you are hit.

## Rules

- A 10×10 grid each, with five ships: Carrier (5), Battleship (4), Cruiser (3), Submarine (3) and Destroyer (2). Ships may not overlap or leave the grid.
- Players alternate single shots, hit or miss. A ship sinks when every square of it is hit.
- The first player to sink the whole enemy fleet wins. In a rematch the other player fires first.

## Code

| Part | Where |
| --- | --- |
| Rules (Rust → wasm) | [rust/games/battleship](../../../rust/games/battleship/src/lib.rs) |
| TV and phone renderers | [js/games/battleship.js](../../../js/games/battleship.js) |
| Play-through | [tests/e2e/battleship.mjs](../../../tests/e2e/battleship.mjs) |

Refresh the screenshots with `node tests/e2e/battleship.mjs --screenshots`.
