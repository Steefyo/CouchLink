# Lingo

**1–8 players.** Guess the word from its first letter in five rows, in two teams or each for themselves, then draw balls for your Lingo card. English or Nederlands.

| Night | Day |
| --- | --- |
| <img src="tv-night.png" alt="The main screen at night: the word grid after a row that didn't count, with the bonus letter shown" width="420"> | <img src="tv-day.png" alt="The main screen by day: the word grid, the scores and the Lingo card of the team on turn" width="420"> |

<p>
  <img src="phone-guess.png" alt="A phone typing a bonus guess on the on-screen keyboard" width="200">
  <img src="phone-draw.png" alt="A phone drawing balls for its Lingo card" width="200">
  <img src="phone-guess-night.png" alt="The same guess in night mode" width="200">
</p>

## On the main screen

The word grid, quiz-show style: the first letter is given, and every row shows its feedback. A letter in the right place gets a red square, a letter that is in the word somewhere else gets a yellow circle, and a letter not in the word stays plain. The square and the circle also differ in shape and brightness, so they read for colour-blind players. Letters found in the right place carry down into the next row as hints. Next to the grid: who is typing, the row countdown, the scores, and the Lingo card of the side on turn. After a solve the card fills the screen while the balls roll out of the pot, up to **Lingo!** The word itself only appears once it is solved or the round is over.

## On your phone

- **Setup:** the host picks the word list (English or Nederlands), 5 or 6 letters, the format and how many words to play. In team play everyone taps Team A or Team B.
- **Your row:** the first letter is locked in and known letters show as hints. Type on the keyboard (letters coloured by what the main screen has shown), then Enter. A bar counts down your 45 seconds.
- **Drawing:** after your solve, tap **Draw a ball** for each ball; your phone vibrates on the golden ball, a red ball and a Lingo.

## Rules

- **Format:** with two teams, the teams start a word in turn and the team mates take the rows in turn. Each for themselves, every player starts words in turn. A player alone plays five words a lap. One lap is four words in team play and two per player otherwise.
- **A round:** a 5-letter word (or 6) whose first letter is given. The side on turn has five rows. A guess must be on the word list and start with the given letter. If it isn't, or the countdown runs out, the turn passes at once.
- **Bonus letter:** after a row that doesn't count, a time-out or a fifth wrong row, the next side gets one guess with one more letter revealed. In team play that is the other team, each for themselves the next player, and a player alone gets it themselves.
- **Points:** 100, 80, 60, 40 or 20 for solving in row 1 to 5, and 30 for a bonus-letter solve.
- **Lingo card:** every side has a 5×5 card with 8 numbers marked at the start. In team play the cards use odd and even numbers. After a solve, the solver draws up to two balls from a pot holding the card's open numbers (green), three red balls and one golden ball. A green ball marks its number. The golden ball scores 50 and is a free draw. A red ball ends the drawing. A full row, column or diagonal is **Lingo!**: 100 points, and the side gets a fresh card for the next word.
- The most points after the last word wins. Rematch from any phone.
- **Word lists:** written for CouchLink. They hold about 1,600 English and 970 Dutch 5-letter secret words, plus about 450 English and 90 Dutch extra forms (plurals, verb forms) that count as guesses but are never the secret, and 680 English and 550 Dutch 6-letter words. Dutch IJ counts as two letters, and words with accents are left out.

**Bots** keep every list word that fits what the main screen shows: the given and bonus letters, and the feedback of every row that counted. They never see the word. Each bot seat has a fixed strength. A casual bot knows 70% of the list and picks any word that fits. A good one knows 88% and prefers words with common letters. A sharp one knows every word and picks the guess that splits the remaining words best (it solves most words in about four rows). Bots draw their own balls, and a bot host moves on after each word.

## Code

| Part | Where |
| --- | --- |
| Rules (Rust → wasm) | [rust/games/lingo](../../../rust/games/lingo/src/lib.rs) |
| Word lists | [rust/games/lingo/src/words](../../../rust/games/lingo/src/words) |
| TV and phone renderers | [js/games/lingo.js](../../../js/games/lingo.js) |
| Play-through | [tests/e2e/lingo.mjs](../../../tests/e2e/lingo.mjs) |

Refresh the screenshots with `node tests/e2e/lingo.mjs --screenshots`.
