# Connect 4

**2 players.** Take turns dropping discs in your own colour into an upright grid. Four in a row wins.

| Night | Day |
| --- | --- |
| <img src="tv-night.png" alt="The main screen at night: the board with the winning four lit up and a line through them" width="420"> | <img src="tv-day.png" alt="The main screen by day: the board with the winning four lit up and a line through them" width="420"> |

<p>
  <img src="phone-pick.png" alt="A phone with a column picked and a ghost disc where it will land" width="200">
  <img src="phone-wait.png" alt="A phone waiting for the other player" width="200">
  <img src="phone-pick-night.png" alt="The same pick in night mode" width="200">
  <img src="phone-setup.png" alt="The host's options: who starts and Pop Out" width="200">
</p>

## On the main screen

The big board with both players' discs in their CouchLink colours. Each disc drops in from the top and bounces as it lands; in Pop Out a popped disc slides out of the bottom and the column drops after it. The side panel shows whose turn it is, games won at this table, the options and the last move. When someone wins, the other discs fade, the winning four light up and a line is drawn through them.

## On your phone

- **Before the game:** the host picks who starts (random, or either player) and switches Pop Out on or off. The other phone shows the choices.
- **Your turn:** tap a column (on the board or on the big arrows above it) and a ghost disc shows where it will land. Tap the same column again, or **Drop**, to play it. In Pop Out, the ⏏ buttons under your own bottom discs pick a pop the same way.
- **Their turn:** your phone shows the board and the last move. It buzzes when it is your turn, and buzzes hard when you lose.
- **After the game:** **Play again** (the other player starts), or the host can go back to the options.

## Rules

- A 7×6 grid. A disc falls to the lowest free cell of its column; a full column takes no more discs.
- Four of your discs in a line, across, up or diagonally, wins. A full board without four is a draw.
- **Pop Out** (off by default): on your turn you may instead pull one of your own discs out of the bottom row, and everything above it drops one cell. If a pop gives both players four in a row, the player who popped wins; if it gives only the opponent four, the opponent wins. A full board is no draw while the player to move can pop. A Pop Out game is drawn when the same position comes up for the third time, or after 200 moves.
- In a rematch the other player starts.

## Bots

Bots search ahead with alpha-beta negamax on bitboards: centre columns first, moves that win or make threats before quiet ones, and an evaluation that counts open threats (with odd and even row parity, and stacked threats) and central discs. Every bot takes a winning move at once and never plays a move after which the opponent can win straight away, so it always blocks an open threat it can block. Each bot seat plays at one of two levels, shown next to its name: **Normal** looks 8 moves ahead (6 in Pop Out) and **Easy** only 2, with a lot more randomness. A bot in the host seat starts the game with the options as they are.

## Code

| Part | Where |
| --- | --- |
| Rules (Rust → wasm) | [rust/games/connect-four](../../../rust/games/connect-four/src/lib.rs) |
| TV and phone renderers | [js/games/connect-four.js](../../../js/games/connect-four.js) |
| Play-through | [tests/e2e/connect-four.mjs](../../../tests/e2e/connect-four.mjs) |

Refresh the screenshots with `node tests/e2e/connect-four.mjs --screenshots`.
