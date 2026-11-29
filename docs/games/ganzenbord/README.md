# Ganzenbord

**2–6 players.** The Game of the Goose, the classic Dutch race round a spiral of 63 squares. Your phone is the dice: tap to roll, then watch your goose hop, fly on from the geese, and dodge the well, the prison and death on the main screen.

| Night | Day |
| --- | --- |
| <img src="tv-night.png" alt="The main screen at night: the spiral board with a big moment announced in a banner" width="420"> | <img src="tv-day.png" alt="The main screen by day: the same moment, with the dice, the players and the latest throws" width="420"> |

<p>
  <img src="phone-roll.png" alt="A phone whose turn it is: two dice to tap and where each total would take you" width="200">
  <img src="phone-wait.png" alt="A phone waiting for another player's throw" width="200">
  <img src="phone-roll-night.png" alt="The rolling phone in night mode" width="200">
</p>

## On the main screen

An illustrated spiral board: 62 squares winding clockwise inwards from the start circle in the corner to the golden finish, 63, in the middle. Goose squares show a goose; the bridge, inn, well, maze, prison and death (a gravestone) have their own pictures. The side panel shows the two dice, what just happened, each player's square and progress (with Herberg, Put or Gevangenis badges for anyone resting or stuck), a legend of the special squares with their Dutch names, and the latest throws. On a turn, the squares the current player can reach light up in their colour. When a throw comes in, the dice tumble, the token hops square by square, and banners announce each big moment: **Gans!** for every goose in a chain, the bridge, the maze, death sending the token home, falling in the well or prison, a rescue, and the winner.

## On your phone

- **Before the game:** the special squares and what they do. The first player taps **Start**.
- **Your turn:** tap the two big dice (or **Roll the dice**). They tumble until the main screen's dice land. Below them, every total from 2 to 12 shows where it would take you, with geese, hazards and the winning throw marked.
- **Waiting:** your square, how many geese you have ridden and how often you met death. In the well, the prison or the inn the phone says so and how you get out.
- Your phone buzzes on every goose, the bridge, the maze, death, the well, the prison, a rescue and a win.
- **Game over:** **Rematch** on any phone; the next player starts.

## Rules

- Tokens start off the board. Throw two dice and move the total. Doubles have no special effect. Tokens may share squares.
- **Gans (goose)** on 5, 9, 14, 18, 23, 27, 32, 36, 41, 45, 50, 54 and 59: move on again by the same total, in the same direction. Geese can chain.
- **First throw** of the game only: 6+3 goes straight to 26, 5+4 straight to 53 (otherwise a 9 would fly from goose to goose to 63).
- **6 Brug (bridge):** on to 12.
- **19 Herberg (inn):** miss one turn.
- **31 Put (well)** and **52 Gevangenis (prison):** you wait there until another player lands on the same square; they free you and take your place. If every player is waiting in the well or prison, the one who has waited longest is let out so the game can go on.
- **42 Doolhof (maze):** back to 39.
- **58 Dood (death):** back to the start. (The first-throw specials do not come back.)
- **63** must be reached exactly. Extra pips bounce you back from 63, and a goose met on the way back sends you back further by the same total.
- The first player on 63 wins.

## Bots

Add bots in the lobby to fill seats, and a bot takes over the seat of anyone who leaves. There are no choices in the Game of the Goose, so a bot simply throws on its turn. A bot in the first seat starts the game, so an all-bot table plays by itself. After the game the people pick Rematch.

## Code

| Part | Where |
| --- | --- |
| Rules (Rust → wasm) | [rust/games/ganzenbord](../../../rust/games/ganzenbord/src/lib.rs) |
| TV and phone renderers | [js/games/ganzenbord.js](../../../js/games/ganzenbord.js) |
| Play-through | [tests/e2e/ganzenbord.mjs](../../../tests/e2e/ganzenbord.mjs) |

Refresh the screenshots with `node tests/e2e/ganzenbord.mjs --screenshots`.
