# Ludo

**2–4 players.** Mensch ärgere dich nicht: your phone is the die, the main screen is the board. Roll a 6 to get out, race your four pawns round and home, and knock everyone else back to their yard on the way.

| Night | Day |
| --- | --- |
| <img src="tv-night.png" alt="The main screen at night: the cross-shaped board with every pawn, the die and the moves the roll allows" width="420"> | <img src="tv-day.png" alt="The main screen by day: the cross-shaped board with every pawn, the die and the moves the roll allows" width="420"> |

<p>
  <img src="phone-move.png" alt="A phone after a roll, showing the legal moves as big buttons" width="200">
  <img src="phone-wait.png" alt="A phone waiting for its turn" width="200">
  <img src="phone-move-night.png" alt="The same moves in night mode" width="200">
</p>

## On the main screen

The whole board: four yards in the players' colours, the 40-square track with each start square marked by an arrow, the four home columns and every pawn. The side panel shows the die, who is rolling and what the roll allows ("can bring a pawn out or move pawn 2, knocking out Ben"), and how many pawns each player has home. After a roll the possible landing squares light up on the board, with a red cross where a move would knock someone out, so the whole couch can shout advice. Pawns hop square by square; a knocked-out pawn flies back to its yard. Knock-outs, entering the home column and getting all four pawns home play out as big moments. Bot seats are marked 🤖.

## On your phone

- **Your turn:** tap the big die (or shake the phone). It tumbles in step with the die on the main screen.
- **After the roll:** only the legal moves appear, as big buttons: "Bring out a new pawn", "Move pawn 3 · knock out Ben", "into the home column". You can also tap a glowing pawn on the small board.
- **Waiting:** a small copy of the board and your stats. When someone knocks your pawn out, your phone groans and buzzes.

## Rules

Mensch ärgere dich nicht, with free choice of move:

- Four pawns each start in the yard. A 6 brings a pawn out onto your start square. Two players sit opposite each other.
- Pawns run clockwise once round the 40-square track, then up your own 4-square home column. The home column needs the exact count, and you may not jump over your own pawns inside it.
- Landing on an opponent's pawn knocks it back to its yard (also on its start square). You may never land on your own pawn. The home column is safe.
- A 6 always gives another roll. With no pawn on the track (and any pawns in the home column packed at the far end) you get three tries to roll a 6.
- You must move if you can, but which move is up to you: bringing a pawn out on a 6 and knocking pawns out are never forced. With no legal move the turn passes.
- The first player with all four pawns home wins; the others play on for the places until one is left. In a rematch the next player starts.

## Bots

Bots roll, then score every legal move: knocking out a pawn (the further it had got, the better) comes first, then finishing, bringing a pawn out and entering the home column. They move pawns away from opponents up to six squares behind them, avoid stopping where one could hit them, clear their own start square when pawns are waiting, and otherwise push the leading pawn on. Ties are broken at random.

## Code

| Part | Where |
| --- | --- |
| Rules (Rust → wasm) | [rust/games/ludo](../../../rust/games/ludo/src/lib.rs) |
| TV and phone renderers | [js/games/ludo.js](../../../js/games/ludo.js) |
| Play-through | [tests/e2e/ludo.mjs](../../../tests/e2e/ludo.mjs) |

Refresh the screenshots with `node tests/e2e/ludo.mjs --screenshots`.
