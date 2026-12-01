# Shogi

**2 players.** Japanese chess: Sente (Black) against Gote (White) on the main screen, each phone shows the board from its own side. Captured pieces change sides and can be dropped back in.

| Night | Day |
| --- | --- |
| <img src="tv-night.png" alt="The main screen at night with kanji labels: Gote has dropped a bishop to give check, both hands hold captured pieces" width="420"> | <img src="tv-day.png" alt="The main screen by day with Western labels: the checked king glows red, the move list and both komadai beside the board" width="420"> |

<p>
  <img src="phone-promote.png" alt="Sente's phone asking whether the bishop should promote after taking the bishop on 2b" width="200">
  <img src="phone-check.png" alt="Sente's phone in check, with the bishop in hand picked up and the three blocking squares lit" width="200">
  <img src="phone-check-night.png" alt="The same phone in night mode, with kanji labels" width="200">
</p>

## On the main screen

The board from Sente's side, with each player's hand (komadai) beside it: Gote's at the top left, Sente's at the bottom right. Pieces are pentagonal wooden tiles that point at the opponent. The last move is marked and slides into place, a dropped piece flies out of the hand, and a captured piece flies into the captor's hand. A promotion flips the piece over with a golden flash and a 成 stamp; a check stamps 王手 and the checked king glows red. Beside the board: a card per player, the last move in words, the recent moves and a legend of how every piece moves. When a position has repeated, or a king has reached the enemy camp, a note shows the count.

## On your phone

- **Your move:** the board is turned so your side is at the bottom. Tap a piece and its legal squares light up (a dot for a move, a frame for a capture), then tap one. Tap a piece in your hand to see where it may be dropped. When promotion is optional, a prompt asks **Promote** or **Keep**; when it is forced, it just happens.
- **Their move:** your phone shows the board, both hands and the last move, and vibrates when you are put in check.
- **Labels:** switch every screen between **Western** (letters with a small diagram of the piece's moves; promoted pieces in red with a +) and **Kanji** (王/玉, 飛, 角, 金, 銀, 桂, 香, 歩, and in red 龍, 馬, 全, 圭, 杏, と). Western is the default. **How the pieces move** opens the legend.
- **Resign** asks for a second tap. After the game, **Rematch** swaps sides.

## Rules

- A 9×9 board. Sente moves first. King: one step any way. Rook: any distance straight. Bishop: any distance diagonally. Gold: one step except diagonally back. Silver: one step forward or diagonally. Knight: two forward and one aside, jumping. Lance: any distance straight forward. Pawn: one step forward (it also captures that way).
- The last three ranks are the promotion zone. A rook, bishop, silver, knight, lance or pawn that moves into, out of or within it may promote. It must when it could never move again: a pawn or lance on the last rank, a knight on the last two. Dragon: rook plus one step diagonally. Horse: bishop plus one step straight. Promoted silver, knight, lance and pawn (tokin) move as a gold.
- A captured piece goes to the captor's hand, unpromoted. Instead of moving you may drop a piece from your hand on any empty square, unpromoted, except: no second unpromoted pawn of yours on a file; no drop where the piece could never move; no pawn drop that gives immediate checkmate. Other drops may mate.
- No move may leave your own king in check. Checkmate wins (a player with no legal move at all also loses). A player may resign.
- **Sennichite:** the same position (board, both hands, side to move) for the fourth time ends the game as a draw, except that a player who gave check with every move since the first of those four loses (perpetual check).
- **Impasse (simplified jishogi):** when both kings stand in their promotion zones and the player to move is not in check, the game ends and is counted: rook and bishop (promoted or not) 5 points, every other piece except the king 1, on the board and in hand. Below 24 points loses; with 24 or more each, it is a draw.
- A game that reaches 400 moves is a draw.

## Bots

Add a bot in the lobby to play alone, or let one take over the seat of a player who leaves. The bot searches up to three moves deep (alpha-beta with iterative deepening and a node budget, plus captures until the position is quiet), drops included. It judges positions by material, counting pieces in hand a little higher than on the board and promoted pieces by how they move, plus golds and silvers guarding its king, pieces bearing on the enemy king and pushed pawns. It takes free pieces, spots mates in one (drop mates too) and defends against them, promotes when it pays, and steers away from positions it has already played, so sennichite and losing by perpetual check are rare. Small random bonuses make each game different. Each move takes a few milliseconds. It plays a tactically alert beginner's game without long-term plans.

## Code

| Part | Where |
| --- | --- |
| Rules (Rust → wasm) | [rust/games/shogi](../../../rust/games/shogi/src/lib.rs), board and moves in [engine.rs](../../../rust/games/shogi/src/engine.rs), bot in [bot.rs](../../../rust/games/shogi/src/bot.rs) |
| Main screen and phone renderers | [js/games/shogi.js](../../../js/games/shogi.js) |
| Play-through | [tests/e2e/shogi.mjs](../../../tests/e2e/shogi.mjs) |

Refresh the screenshots with `node tests/e2e/shogi.mjs --screenshots`.
