# Snakes & Ladders

**2–6 players.** A new random board every game. Your phone is the die: tap it to roll, then watch your token hop, climb and slide on the main screen.

| Night | Day |
| --- | --- |
| <img src="tv-night.png" alt="The main screen at night: a token rides a snake or a ladder while the banner announces it" width="420"> | <img src="tv-day.png" alt="The main screen by day: the same moment, with the die, the players and the latest rolls" width="420"> |

<p>
  <img src="phone-roll.png" alt="A phone whose turn it is: a big die to tap and what each roll would do" width="200">
  <img src="phone-wait.png" alt="A phone waiting for another player's roll" width="200">
  <img src="phone-roll-night.png" alt="The rolling phone in night mode" width="200">
</p>

## On the main screen

The board with every snake, ladder and token, and a start lane underneath. The side panel shows the die, what just happened, each player's square, progress and scramble tokens, and the latest rolls. On a turn, the squares the current player can reach light up in their colour. When a roll comes in, the die tumbles, the token hops square by square, and a snake or ladder takes over: a banner announces the bite or the climb while the token slides down the snake's body or up the ladder. Scrambles fade the old snakes and ladders out and the new ones in.

## On your phone

- **Options (first player):** how many snakes and ladders, bounce back or exact roll at 100, scramble tokens each, auto-scramble every few rounds. **Draw another board** until you like it, then **Start**. Everyone else sees the options as they change.
- **Your turn:** tap the big die (or the Roll button, or shake the phone where the browser allows it). It tumbles until the main screen's die lands. Below it, every face shows where it would take you, with ladders, snakes and the winning roll marked. **Scramble the board, then roll** spends a token.
- **Their turn:** your square, ladders climbed, snake bites and tokens left. A snake bite gives a long buzz; a ladder a happy double buzz.
- **Game over:** **Rematch** on any phone (same options, new board, the next player starts), or **Change options** on the first player's phone.

## Rules

- A 10×10 board numbered 1 to 100 back and forth. Every game generates a random board with 4, 6 or 8 snakes and as many ladders. Each spans 1 to 5 rows and at most 3 columns; none starts or ends on 1 or 100, no two share a square, they never touch or cross, and no snake's head sits on 99.
- Tokens start off the board. Roll one die and move that many squares. Landing at the foot of a ladder climbs it; landing on a snake's head slides to its tail.
- Rolling a 6 gives another roll (unless it wins).
- Overshooting 100 bounces back by the extra squares (default), or with **Exact roll** the token stays put.
- Scramble tokens (0–3 each, default 1): before your roll, spend one to regenerate every snake and ladder, then roll. With auto-scramble on, the board also reshuffles after every 2, 3 or 5 full rounds.
- First to land exactly on 100 wins.

## Bots

Add bots in the lobby to fill seats, and a bot takes over the seat of anyone who leaves or whose phone is gone for a while. A bot rolls on its turn and spends a scramble token only when the leader is 30 or more squares ahead. If it holds the host seat it starts the game with the options as they are. After the game the people pick Rematch or the options.

## Code

| Part | Where |
| --- | --- |
| Rules (Rust → wasm) | [rust/games/snakes-ladders](../../../rust/games/snakes-ladders/src/lib.rs) |
| TV and phone renderers | [js/games/snakes-ladders.js](../../../js/games/snakes-ladders.js) |
| Play-through | [tests/e2e/snakes-ladders.mjs](../../../tests/e2e/snakes-ladders.mjs) |
| Play-through with bots | [tests/e2e/bots-snakes-ladders.mjs](../../../tests/e2e/bots-snakes-ladders.mjs) |

Refresh the screenshots with `node tests/e2e/snakes-ladders.mjs --screenshots`.
