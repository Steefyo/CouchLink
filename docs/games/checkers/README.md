# Checkers

**2 players.** Draughts with the main screen as the board: international 10×10 (Dammen) or English 8×8 checkers. Your phone shows the board from your side; tap a piece, pick where it goes, confirm.

| Night | Day |
| --- | --- |
| <img src="tv-night.png" alt="The main screen at night: the 10×10 board with the last move's path, pieces taken and the move list" width="420"> | <img src="tv-day.png" alt="The main screen by day: the 10×10 board with the last move's path, pieces taken and the move list" width="420"> |

<p>
  <img src="phone-rules.png" alt="The first player's phone choosing between international and English rules" width="200">
  <img src="phone-capture.png" alt="Black's phone with a compulsory capture planned: the path is drawn and the piece to be taken crossed out" width="200">
  <img src="phone-move-night.png" alt="White's phone in night mode, planning a capture" width="200">
</p>

## On the main screen

The big board with White at the bottom. Each move slides along its path square by square, the path stays drawn until the next move, and taken pieces leave the board one by one as the piece passes them. A man reaching the far row is crowned with a big **Crowned!** moment, and a capture of three or more pieces flashes the count over the board. The cards on the left show each player's men and kings, the pieces they have taken, and **Must capture** when a capture is compulsory. On the right: the last move in large type and the move list in standard notation (`32-28`, `28x19`). Near the end of the no-progress limit the footer counts down to the draw; the result covers the board at the end.

## On your phone

- **Before the game:** the first person at the table picks the rules: International (the default) or English, and can swap colours. The other phone shows the choice.
- **Your move:** pieces that can move glow. Tap one and its destinations light up (red for captures). Tap a destination and the whole move is drawn on the board, with the pieces it takes crossed out; tap **Move** or **Take N pieces** to play it. A capture with only one possible piece is picked up for you. When two routes end on the same square, tap it again (or **Other route**) to switch.
- **Their move:** the board stays on your side with their last move drawn. Your phone buzzes when you lose pieces, and taps when it is your turn.
- **Draws and resigning:** offer a draw (your opponent's phone shows Accept / Decline; moving declines it), or resign with two taps. After the game, Rematch goes back to the rules screen with colours swapped.

## Rules

- **International draughts:** a 10×10 board with 20 men each; White moves first. Men move one square diagonally forwards and capture forwards and backwards. Kings fly: they move any distance along an open diagonal, and capture a piece any distance away, landing on any empty square beyond it.
- **English draughts:** an 8×8 board with 12 men each; Black moves first. Men move and capture forwards only. Kings move and capture one square in any diagonal direction.
- Captures are compulsory, and a capturing piece keeps jumping while it can; the whole sequence is one move. In international draughts you must choose a sequence that takes the most pieces (kings count as one); in English you may choose any.
- Taken pieces are removed when the move ends: they cannot be jumped twice and block the way until then.
- A man ending its move on the far row is crowned. In English draughts a man that reaches the far row while capturing is crowned and stops there; in international draughts a man that only passes through the far row during a capture stays a man.
- A player who cannot move (no pieces left, or all blocked) loses.
- Draws: the same position three times with the same player to move; 25 moves each (international) or 40 moves each (English) without a capture or a man moving; or agreement. A player can resign.

## Bots

Add a bot in the lobby to play alone, or let one take over the seat of a player who leaves. The bot searches up to six moves ahead (alpha-beta) and follows every capture sequence to the end before judging a position, so it does not stop counting in the middle of an exchange. It values material (a king is worth about three men in international draughts and under two in English), men moving up the board, the centre and a guarded back row, and trades down when it is ahead. It only picks from the legal moves, so it always respects compulsory and majority captures. It avoids repeating positions when ahead and declines draw offers, and small random bonuses make each game different. On a bots-only table, the bot in the first seat starts the game with the international rules.

## Code

| Part | Where |
| --- | --- |
| Rules (Rust → wasm) | [rust/games/checkers](../../../rust/games/checkers/src/lib.rs), moves in [engine.rs](../../../rust/games/checkers/src/engine.rs), bot in [bot.rs](../../../rust/games/checkers/src/bot.rs) |
| TV and phone renderers | [js/games/checkers.js](../../../js/games/checkers.js) |
| Play-through | [tests/e2e/checkers.mjs](../../../tests/e2e/checkers.mjs) |

Refresh the screenshots with `node tests/e2e/checkers.mjs --screenshots`.
