# Backgammon

**2 players.** Your phone is the dice cup and move picker. Race your fifteen checkers home and off the board on the main screen, with the doubling cube raising the stakes.

| Night | Day |
| --- | --- |
| <img src="tv-night.png" alt="The main screen at night: the board, the dice, the cube and both players' pip counts" width="420"> | <img src="tv-day.png" alt="The main screen by day: the board, the dice, the cube and both players' pip counts" width="420"> |

<p>
  <img src="phone-move.png" alt="A phone moving: one checker picked, its destinations lit" width="200">
  <img src="phone-double.png" alt="A phone deciding on a double: take or drop" width="200">
  <img src="phone-move-night.png" alt="The same move in night mode" width="200">
</p>

## On the main screen

The whole board: the points, the bar in the middle, the borne-off trays on the right and the doubling cube beside the board on its owner's side. The dice tumble in the mover's half and land with the roll; used dice fade. Checkers slide from point to point as they are played, a hit checker flies to the bar, and point numbers follow the player to move. Each player's card shows their pips, checkers borne off, checkers on the bar and match score. The story card says what was rolled and played, with a short log of recent turns. Big moments pop up: **Hit!**, doubles, a blocked roll, a double offered (it stays up until it is answered) and the result, with **Gammon!** and **Backgammon!** spelled out.

## On your phone

- **Setup:** the first player picks a match to 3, 5, 7 or 9 points, or a single game where the cube sets the stakes.
- **Rolling:** tap the dice (or **Roll**). They tumble on your phone and the main screen at the same time. Before rolling you may **Double** when the cube is yours to turn.
- **Moving:** your board is turned so you always move up the left and down into your home board at the bottom right. Checkers you can move glow; tap one to light up where it can go (a red ring means a hit), then tap the destination. **Undo** takes back a step; **Confirm** ends the turn once all playable dice are used.
- **A double offered to you** pops up only on your phone: **Take** or **Drop**. Your phone also buzzes when you are hit, when you are doubled, when you roll doubles and when your turn starts.

## Rules

- Standard setup: 2 checkers on your 24-point, 5 on the 13, 3 on the 8 and 5 on the 6. Each player moves towards their own home board (points 1–6).
- Opening roll: each player rolls one die; the higher plays both dice as their first move. Ties roll again.
- Each die moves one checker that many points, onto a point with no more than one opposing checker. Doubles are played four times.
- Both dice must be used if any legal sequence does that; if only one can be played, it must be the larger one when possible. A roll with no legal move passes the turn.
- Landing on a lone opposing checker (a blot) hits it to the bar. Checkers on the bar must re-enter in the opponent's home board before any other move.
- Once all fifteen checkers are home, they may be borne off: exactly, or with a higher die from the highest occupied point.
- The first player to bear off all fifteen wins one point, a **gammon** (two) if the loser has borne off none, or a **backgammon** (three) if the loser also has a checker on the bar or in the winner's home board. The cube multiplies the result.
- Doubling cube: before rolling, a player who owns the cube (or anyone while it is in the middle) may double. The opponent takes (and owns the cube at the new value) or drops (and loses at the old value).
- Matches are played to the chosen number of points. When a player first reaches one point short of the match, the next game is the Crawford game, with no doubling. A single game ends after one game, scored with the cube.

## Bots

A bot rolls, lists every complete legal way to play the roll and scores each final position with a heuristic: the pip race, the chance and cost of its blots being hit next roll (worked out over all 36 rolls), points made (home-board, bar and anchor points weigh more), primes, hits and closed boards, tall stacks, and a plain pip-and-bear-off count once the armies have passed. It plays the best one step by step, with a little noise so it does not always choose the same. It doubles at roughly a 68% winning chance and takes below about 77% for the doubler (a pip-count rule in a pure race), never offers a dead cube, doubles at once when trailing after the Crawford game, and always takes when dropping would lose the match anyway. Between games, a bot waits for a person to tap **Next game**.

## Code

| Part | Where |
| --- | --- |
| Rules (Rust → wasm) | [rust/games/backgammon](../../../rust/games/backgammon/src/lib.rs) |
| TV and phone renderers | [js/games/backgammon.js](../../../js/games/backgammon.js) |
| Play-through | [tests/e2e/backgammon.mjs](../../../tests/e2e/backgammon.mjs) |

Refresh the screenshots with `node tests/e2e/backgammon.mjs --screenshots`.
