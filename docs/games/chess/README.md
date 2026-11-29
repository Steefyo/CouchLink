# Chess

**2 players.** The classic, with the main screen as the board. Your phone shows the board from your side: tap a piece, then one of its lit squares.

| Night | Day |
| --- | --- |
| <img src="tv-night.png" alt="The main screen at night: the board with Black in check, captured pieces and the move list" width="420"> | <img src="tv-day.png" alt="The main screen by day: the board with Black in check, captured pieces and the move list" width="420"> |

<p>
  <img src="phone-move.png" alt="White's phone with the bishop picked up and its legal squares lit" width="200">
  <img src="phone-check.png" alt="Black's phone, in check, seen from Black's side" width="200">
  <img src="phone-check-night.png" alt="The same phone in night mode" width="200">
</p>

## On the main screen

The big board with White at the bottom. The last move is highlighted and slides into place, and the side to move has its card outlined in the player's colour. Each card shows the pieces that player has taken and their material lead. On the right: the last move in large type and the move list. A check flashes **Check!** over the board and the checked king glows red; checkmate, resignation and draws cover the board with the result.

## On your phone

- **Your move:** tap one of your pieces and its legal squares light up (dots for moves, rings for captures). Tap a lit square to move. A pawn reaching the last rank opens a picker: Queen, Rook, Bishop or Knight.
- **Their move:** the board stays on your side, with the last move highlighted. Your phone gives a short buzz when it is your turn and a strong one when you are in check.
- **Draws and resigning:** offer a draw (your opponent's phone shows Accept / Decline; making a move declines it), or resign with two taps.
- **After the game:** Rematch starts a new game with colours swapped.

## Rules

- A coin toss decides who plays White, and White moves first.
- All standard moves, including castling (not out of, through or into check, and not after the king or that rook has moved), en passant on the move right after a double step, and promotion to any piece.
- A move that leaves your own king in check is not allowed.
- Checkmate wins. Stalemate, threefold repetition, the fifty-move rule and insufficient material (bare kings, a single minor piece, or only bishops on one square colour) are drawn automatically, as in the original. A draw can also be agreed, and a player can resign.
- Moves are recorded in standard algebraic notation. There are no clocks, as in the original.

## Bots

Add a bot in the lobby to play alone, or let one take over the seat of a player who leaves. The bot searches up to three moves deep (alpha-beta, plus captures until the position is quiet) and judges positions by material, central pieces, advanced pawns and a sheltered king. It takes free pieces, spots mates in one and defends against them, promotes to a queen, avoids repeating positions when ahead, and declines draw offers. Small random bonuses make each game different. It thinks for a few hundredths of a second, so it plays like a keen club beginner: tactically alert over a couple of moves, but without long-term plans.

## Code

| Part | Where |
| --- | --- |
| Rules (Rust → wasm) | [rust/games/chess](../../../rust/games/chess/src/lib.rs), bot in [bot.rs](../../../rust/games/chess/src/bot.rs) |
| TV and phone renderers | [js/games/chess.js](../../../js/games/chess.js) |
| Play-through | [tests/e2e/chess.mjs](../../../tests/e2e/chess.mjs) |
| Against a bot | [tests/e2e/bots-chess.mjs](../../../tests/e2e/bots-chess.mjs) |

Refresh the screenshots with `node tests/e2e/chess.mjs --screenshots`.
