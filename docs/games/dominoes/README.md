# Dominoes

**2–4 players.** The double-six Draw game. Your tiles stay on your phone; the line of play grows on the main screen.

| Night | Day |
| --- | --- |
| <img src="tv-night.png" alt="The main screen at night: the line of play with its two numbered open ends, scores and tile counts" width="420"> | <img src="tv-day.png" alt="The main screen by day: the line of play with its two numbered open ends, scores and tile counts" width="420"> |

<p>
  <img src="phone-turn.png" alt="A phone on its turn: a tile picked and the end it fits lit up" width="200">
  <img src="phone-waiting.png" alt="A waiting phone planning ahead" width="200">
  <img src="phone-turn-night.png" alt="The same turn in night mode" width="200">
</p>

## On the main screen

The line of play on the felt, laid out as a snake when it gets long, with crosswise doubles. Its two open ends are dashed slots numbered **1** and **2**. The side panel shows each player's score and how many tiles they hold (never which), whose turn it is, the last move and the boneyard count. The newest tile drops in with a highlight. Going out (**Domino!**) and a blocked line are the big moments: a card pops up over the felt with every hand revealed, the pips left and the points scored.

## On your phone

- **Your turn:** the open ends are shown at the top. Tap a tile, then **End 1** or **End 2**; only the ends it fits light up, and tiles that fit nowhere are dimmed. The opener picks any tile.
- **Stuck:** if nothing fits you **Draw a tile** from the boneyard, one at a time, until something does. The new tile glows. With the boneyard empty you **Pass**.
- **Their turn:** tap a tile to see where it would fit right now. Your phone vibrates when it is your turn and when the hand ends.
- **End of hand:** the result and the scores, and **Next hand** for anyone to deal again.

## Rules

- 28 tiles, 0·0 to 6·6. Seven each for two players, five each for three or four; the rest is the boneyard.
- The opener plays any tile. Then each player in turn plays one tile with a matching number on either open end. Doubles lie crosswise.
- If you can't play you draw from the boneyard until you can; with the boneyard empty you pass. You may not draw or pass while you have a move.
- **Going out:** the player who plays their last tile scores the pips left in every other hand.
- **Blocked:** when the boneyard is empty and nobody can play, the lightest hand scores the difference to each other hand. A tie for the lightest hand scores nothing.
- Scores carry over from hand to hand, and the next player in turn opens the next hand.

## Bots

Add bots in the lobby to fill seats, and a bot takes over the seat of anyone who leaves or whose phone is gone for a while. A bot plays its heaviest playable tile, puts a double down first when two tiles weigh the same, and of two ways to lay a tile picks the one that leaves ends it can still match. It draws and passes only when it has to. It sees only its own tiles, the line and the size of the boneyard. When a hand ends the people at the table tap Next hand, so nobody misses the revealed hands; only a table of bots deals on by itself.

## Code

| Part | Where |
| --- | --- |
| Rules (Rust → wasm) | [rust/games/dominoes](../../../rust/games/dominoes/src/lib.rs) |
| TV and phone renderers | [js/games/dominoes.js](../../../js/games/dominoes.js) |
| Play-through | [tests/e2e/dominoes.mjs](../../../tests/e2e/dominoes.mjs) |
| Play-through with bots | [tests/e2e/bots-dominoes.mjs](../../../tests/e2e/bots-dominoes.mjs) |

Refresh the screenshots with `node tests/e2e/dominoes.mjs --screenshots`.
