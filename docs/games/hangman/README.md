# Hangman

**1–8 players.** Take turns setting a secret word on your phone; everyone else guesses letters before the balloon floats away.

| Night | Day |
| --- | --- |
| <img src="tv-night.png" alt="The main screen at night: the puzzle, the letters tried and the balloon drawing" width="420"> | <img src="tv-day.png" alt="The main screen by day: the puzzle, the letters tried and the balloon drawing" width="420"> |

<p>
  <img src="phone-guess.png" alt="A phone on its turn: the puzzle and the keyboard" width="200">
  <img src="phone-setter.png" alt="The setter's phone showing the secret word" width="200">
  <img src="phone-guess-night.png" alt="A phone waiting for its turn in night mode" width="200">
</p>

## On the main screen

The puzzle as tiles: blanks, and every letter found so far, flipping in where it appears. Below it the alphabet shows which letters were right and which were wrong, plus any wrong solves. On the left, a hot-air balloon gains one stroke for every wrong guess: the hill, the tether, the basket, the balloon, its ropes, the passenger and a waving goodbye. At the seventh the tether comes loose and the balloon floats away. A random word shows its category as a hint. The scores sit on the right, with the setter (✎) and the player guessing (▶) marked. The word is only shown once the round is over.

## On your phone

- **Setting:** type a word or short phrase (letters and spaces, 3 to 30 characters), or tap **Random word** to take one from the built-in list. Only your phone shows it while the others guess.
- **Your turn:** tap a letter on the keyboard; used letters are greyed out. Or tap **Solve the whole thing** and fill the blanks with the same keyboard.
- **Waiting:** the puzzle and the keyboard with the letters used so far. Your phone buzzes when your turn comes, when your letter is found (more for several places) and when the balloon floats away.

## Rules

- Each round one player is the setter, in seat order; everyone else guesses, one letter or one solve per turn, going round the table. With one player there is no setter and the main screen picks every word.
- A right letter scores 10 points for every place it shows up. A right solve scores 50 plus 10 for every letter place still hidden. Finding the last letter also ends the round.
- A wrong letter or a wrong solve adds a stroke. After 7 the balloon floats away and the setter scores 100.
- The host picks how many words each player sets (1 to 3; with one player, 5 to 15 words). Most points at the end wins.

## Bots

A bot setter takes a random word. A bot guesser only uses what the main screen shows: the pattern, the letters and solves tried and the category hint. It keeps the list words it knows (each bot knows its own two thirds or so of the list) that still fit, and guesses the letter most of them contain, now and then the second or third best. It solves once one known word fits and enough of it shows; for a typed word that is not on the list it goes by English letter frequency. A bot in the host seat starts the game and moves on after each round.

## Code

| Part | Where |
| --- | --- |
| Rules (Rust → wasm) | [rust/games/hangman](../../../rust/games/hangman/src/lib.rs) |
| Word list | [rust/games/hangman/src/words.rs](../../../rust/games/hangman/src/words.rs) |
| TV and phone renderers | [js/games/hangman.js](../../../js/games/hangman.js) |
| Play-through | [tests/e2e/hangman.mjs](../../../tests/e2e/hangman.mjs) |

Refresh the screenshots with `node tests/e2e/hangman.mjs --screenshots`.
