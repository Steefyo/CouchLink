# Stratego

**2 players.** Deploy your army in secret on your phone, then march on the enemy Flag. The main screen only ever shows blank tiles until two pieces collide.

| Night | Day |
| --- | --- |
| <img src="tv-night.png" alt="The main screen at night: a battle flips both ranks big over the board" width="420"> | <img src="tv-day.png" alt="The main screen by day: the blind board with a few revealed pieces and the last battle" width="420"> |

<p>
  <img src="phone-setup.png" alt="A phone deploying its army, one piece picked to swap" width="200">
  <img src="phone-move.png" alt="A phone moving a Scout, with its legal squares marked" width="200">
  <img src="phone-battle-night.png" alt="A phone in night mode after its Bomb stopped an attack" width="200">
</p>

## On the main screen

The blind board: every piece is a blank tile in its team colour, so the main screen doubles as a fair spectator view. A piece's rank appears only once it has fought, and it stays known for the rest of the game; every rank is revealed when the game ends. When a piece attacks, both ranks flip big in the middle of the board, the verdict appears, and the loser fades from its square. The side panel keeps the last battle and each army's fallen pieces.

## On your phone

- **Deploying:** your army starts in a random layout with the Flag on the back row behind Bombs. Tap two of your pieces to swap them, or **Shuffle** for a new layout. Tap **Ready** when you are happy; tap again to change it while your opponent is still deploying.
- **Your turn:** the board is turned so your army is at the bottom and shows your own ranks only. Tap a piece, then one of its marked squares; a ring means an attack.
- **Their turn:** your phone shows the board and the last battle you were in. It buzzes when one of your pieces fights, and harder when you lose one.

## Rules

- A 10×10 board with two 2×2 lakes in the middle. Each player has 40 pieces on their four back rows: Marshal (10), General (9), 2 Colonels (8), 3 Majors (7), 4 Captains (6), 4 Lieutenants (5), 4 Sergeants (4), 5 Miners (3), 8 Scouts (2), the Spy, 6 Bombs and the Flag.
- Players alternate moving one piece one square up, down, left or right, never into a lake or onto their own piece. Bombs and the Flag never move. Scouts move any distance in a straight line over empty squares and may attack at the end of the run.
- Moving onto an enemy piece attacks it: both ranks are revealed and the higher rank wins and stays; equal ranks both fall. A Bomb destroys any attacker except a Miner, who defuses it. The Spy defeats the Marshal, but only when the Spy attacks.
- Capture the enemy Flag to win. A player who cannot move any piece on their turn loses. After 200 moves in a row without a battle the game is a draw. In a rematch the other player moves first.

## Bots

Add a bot in the lobby to play alone, or let one take over the seat of a player who leaves. The bot keeps its random deployment (Flag on the back row, bombed in) and readies at once. It only knows what a player would: its own ranks, enemy ranks revealed in battle, the fallen pieces, and that an enemy piece outside its starting rows has moved (so it is no Bomb or Flag). For every legal move it weighs the expected result of a battle against what the target could be, attacks revealed weaker pieces, steps away from revealed stronger ones, probes unknown pieces with Scouts and other cheap ranks, sends Miners at revealed Bombs, and keeps the Marshal away from pieces that might be the Spy. The longer nothing happens, the bolder it gets, so games rarely end in the quiet-spell draw. It plays a solid casual game but does not plan far ahead or bluff.

## Code

| Part | Where |
| --- | --- |
| Rules (Rust → wasm) | [rust/games/stratego](../../../rust/games/stratego/src/lib.rs), bot in [bot.rs](../../../rust/games/stratego/src/bot.rs) |
| TV and phone renderers | [js/games/stratego.js](../../../js/games/stratego.js) |
| Play-through | [tests/e2e/stratego.mjs](../../../tests/e2e/stratego.mjs) |
| Against a bot | [tests/e2e/bots-stratego.mjs](../../../tests/e2e/bots-stratego.mjs) |

Refresh the screenshots with `node tests/e2e/stratego.mjs --screenshots`.
