# Xiangqi

**2 players.** Chinese chess: Red against Black on the main screen, each phone shows the board from its own side. Cross the river and trap the enemy general.

| Night | Day |
| --- | --- |
| <img src="tv-night.png" alt="The main screen at night: a cannon gives check and the 將軍 stamp pops up over the board" width="420"> | <img src="tv-day.png" alt="The main screen by day: the checked general glows red, with the move list and captures beside the board" width="420"> |

<p>
  <img src="phone-move.png" alt="Red's phone with a horse picked up and its legal points lit" width="200">
  <img src="phone-check.png" alt="Black's phone in check, picking the horse that can take the checking cannon" width="200">
  <img src="phone-check-night.png" alt="The same phone in night mode" width="200">
</p>

## On the main screen

The whole board with Red at the bottom, the last move marked and slid into place, and captured pieces fading away. Beside it: a card per player with the pieces they have taken, the headline of the last move and the move list. A check stamps 將軍 over the board and the checked general glows red; checkmate, a player with no moves, a resignation or an agreed draw ends the game with a result stamp.

## On your phone

- **Your move:** the board is turned so your side is at the bottom. Tap one of your pieces and its legal points light up (a dot for a move, a ring for a capture), then tap a point to move. Tap elsewhere to put the piece down.
- **Their move:** your phone shows the board and the last move, and vibrates when you are put in check.
- **Offer draw / Resign:** a draw offer appears on the other phone to accept or decline; resign asks for a second tap. After the game, **Rematch** swaps colours.

## Rules

- A 9×10 board of points; pieces stand on the intersections. Red moves first.
- **General** (帥/將) one point orthogonally, inside its palace. **Advisor** (仕/士) one point diagonally, inside the palace.
- **Elephant** (相/象) exactly two points diagonally, never across the river, and blocked if the point in between (the elephant's eye) is taken.
- **Horse** (傌/馬) one point straight then one diagonally outward, blocked if the first point (the horse's leg) is taken.
- **Chariot** (俥/車) any distance in a straight line. **Cannon** (炮/砲) moves like a chariot but captures only by jumping exactly one piece (the screen).
- **Soldier** (兵/卒) one point forward; after crossing the river it may also step sideways. It never moves back.
- The two generals may never face each other on an open file (the flying general), and no move may leave your own general in check.
- Checkmate wins. A player with no legal move loses, even when not in check. Players may also resign or agree a draw. Repetition and perpetual check are not enforced, as in the original.

## Bots

Add a bot in the lobby to play alone, or let one take over the seat of a player who leaves. The bot searches up to three moves deep (alpha-beta, plus captures until the position is quiet) and judges positions by material, soldiers across the river, active horses and chariots, and a central cannon. It takes free pieces, spots mates in one and defends against them, and steers away from positions it has already played. It declines draw offers, except in a long game where nothing has been taken for 60 moves; then it accepts, and offers a draw itself while its opponent thinks. Small random bonuses make each game different. It plays a tactically alert beginner's game without long-term plans.

## Code

| Part | Where |
| --- | --- |
| Rules (Rust → wasm) | [rust/games/xiangqi](../../../rust/games/xiangqi/src/lib.rs), bot in [bot.rs](../../../rust/games/xiangqi/src/bot.rs) |
| TV and phone renderers | [js/games/xiangqi.js](../../../js/games/xiangqi.js) |
| Play-through | [tests/e2e/xiangqi.mjs](../../../tests/e2e/xiangqi.mjs) |
| Against a bot | [tests/e2e/bots-xiangqi.mjs](../../../tests/e2e/bots-xiangqi.mjs) |

Refresh the screenshots with `node tests/e2e/xiangqi.mjs --screenshots`.
