# Scrabble

**2–4 players.** Lay words from your private rack on your phone, then watch them land on the main screen.

| Night | Day |
| --- | --- |
| <img src="tv-night.png" alt="The main screen at night: the board, the scores, the bag and the last play" width="420"> | <img src="tv-day.png" alt="The main screen by day: the board, the scores, the bag and the last play" width="420"> |

<p>
  <img src="phone-place.png" alt="A phone laying a word with its live score" width="200">
  <img src="phone-vote.png" alt="A phone voting on a word that is not in the word list" width="200">
  <img src="phone-place-night.png" alt="The same phone in night mode" width="200">
</p>

## On the main screen

The full board with its premium squares, every player's score and tile count, and the tiles left in the bag. The last play lights up yellow: its letters land one by one and the premium squares under them pop, while the side panel shows the word, its cross-words and the points. A bingo or a triple-word play gets a big call-out. While a word is up for a vote, its tiles blink on the board and the main screen shows who has voted.

## On your phone

- **Your rack** stays on your phone only. Tap a tile, then a square (or a square, then a tile), or drag a tile onto the board. Tap a tile on the board to take it back. A blank asks which letter it stands for.
- **The board** is a private copy: **Zoom in** for bigger squares. Only submitted words reach the main screen.
- **Live score:** as you lay tiles the phone shows the main word and its score (e.g. "RAVEN 24"), the cross-words, a bingo, or what is wrong with the placement. **Submit** shows the points too.
- **Shuffle** and **Recall** sort out the rack; **Exchange tiles** swaps the ones you pick, and **Pass** skips the turn.
- The phone vibrates when your turn starts and when your word is voted down.

## Rules

- A standard 15×15 board with double and triple letter and word squares and a double-word star in the middle; 100 tiles with the usual letters and values, two of them blank (worth 0). Everyone holds 7 tiles; the first seat in the lobby starts.
- A play puts tiles in one row or column with no gaps (tiles already on the board may fill them) and touches the tiles already there. The first word covers the centre star.
- Every word formed scores: the main word and each cross-word. Premium squares only count for the tiles placed this turn. Using all 7 tiles adds 50 points (a bingo).
- Instead of playing you may exchange tiles (only while 7 or more are in the bag) or pass.
- **Word list and voting:** words come from a list built into the game (about 11,000 common English words of 2 to 8 letters, all the standard two-letter words included). Words in the list are accepted at once. A word that is not in the list goes to a vote on the other phones: if more than half of them accept, the play stands; otherwise (a tie included) the tiles go back to the rack and the turn is lost. The list was written by hand rather than taken from an official dictionary, so it misses many real words and may hold the odd oddity; the vote is there to settle those at the table.
- The game ends when the bag is empty and a player uses their last tile: everyone else loses the value of their remaining tiles and the player who went out gains it all. It also ends after six scoreless turns in a row (passes, exchanges, rejected words), with each rack counting against its owner. The highest score wins. In a rematch the next player starts.

## Bots

Bots fill empty seats from the lobby and stand in for players who leave. A bot finds every legal play of words from the list (a trie with anchor squares and cross-checks), then picks: a strong bot plays the best score most of the time, steadier and more casual seats choose among good but not always the best plays. With nothing to play it exchanges (keeping blanks and an S) or passes. In a vote, a lobby bot waits for the people at the table and follows their verdict, and otherwise accepts about half the time. Bots only play listed words, so they never start a vote.

## Code

| Part | Where |
| --- | --- |
| Rules, word list and bot (Rust → wasm) | [rust/games/scrabble](../../../rust/games/scrabble/src/lib.rs) |
| TV and phone renderers | [js/games/scrabble.js](../../../js/games/scrabble.js) |
| Play-through | [tests/e2e/scrabble.mjs](../../../tests/e2e/scrabble.mjs) |

Refresh the screenshots with `node tests/e2e/scrabble.mjs --screenshots`.
