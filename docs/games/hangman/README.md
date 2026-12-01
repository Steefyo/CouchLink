# Hangman

**1–8 players.** Take turns setting a secret word on your phone; everyone else guesses letters before the balloon floats away.

| Night | Day |
| --- | --- |
| <img src="tv-night.png" alt="The main screen at night: the puzzle, the letters tried and the balloon drawing" width="420"> | <img src="tv-day.png" alt="The main screen by day: the puzzle, the letters tried and the balloon drawing" width="420"> |

<p>
  <img src="phone-guess.png" alt="A phone on its turn: the puzzle and the keyboard" width="200">
  <img src="phone-setter.png" alt="The setter's phone showing the secret word" width="200">
  <img src="phone-guess-night.png" alt="A phone waiting for its turn in night mode" width="200">
  <img src="phone-own.png" alt="The Your own words sheet: a pasted list, the count of good words and skipped lines, and the three modes" width="200">
</p>

## On the main screen

The puzzle as tiles: blanks, and every letter found so far, flipping in where it appears. Below it the alphabet shows which letters were right and which were wrong, plus any wrong solves. On the left, a hot-air balloon gains one stroke for every wrong guess: the hill, the tether, the basket, the balloon, its ropes, the passenger and a waving goodbye. At the seventh the tether comes loose and the balloon floats away. A random word shows its category as a hint (a word from your own list shows its own category, or whose list it came from). Before the game, the main screen shows which list random words come from and how many words it has, never the words. The scores sit on the right, with the setter (✎) and the player guessing (▶) marked. The word is only shown once the round is over.

## On your phone

- **Before the game:** anyone can tap **Your own words** to bring a list (see below). The host picks the number of rounds and taps **Start**.
- **Setting:** type a word or short phrase (letters and spaces, 3 to 30 characters), or tap **Random word** to take one from the room's list. Only your phone shows it while the others guess.
- **Your turn:** tap a letter on the keyboard; used letters are greyed out. Or tap **Solve the whole thing** and fill the blanks with the same keyboard.
- **Waiting:** the puzzle and the keyboard with the letters used so far. Your phone buzzes when your turn comes, when your letter is found (more for several places) and when the balloon floats away.

## Rules

- Each round one player is the setter, in seat order; everyone else guesses, one letter or one solve per turn, going round the table. With one player there is no setter and the main screen picks every word.
- A right letter scores 10 points for every place it shows up. A right solve scores 50 plus 10 for every letter place still hidden. Finding the last letter also ends the round.
- A wrong letter or a wrong solve adds a stroke. After 7 the balloon floats away and the setter scores 100.
- The host picks how many words each player sets (1 to 3; with one player, 5 to 15 words). Most points at the end wins.

## Card packs

The built-in words (602 words and short phrases in twelve categories) are the "Base set" pack in [content/hangman](../../../content/hangman) (see [content/README.md](../../../content/README.md)). When there is more than one pack, the host's phone gets a toggle per pack in the setup (at least one stays on) and the main screen lists the packs that are on; random words come only from those, and **Mix** adds your own words to them.

## Your own words

Before the first round any phone can tap **Your own words** and paste a list, one entry per line:

```
# our family words
Pets | Biscuit the dog
Places | the old pier
pizza friday
```

Each line is a word or phrase (letters and spaces, 3 to 30 characters), optionally after a category and `|`; the category is shown as the hint while that word is played. Lines starting with `#` are comments. The phone counts the good words as you type and lists skipped lines with the reason (other characters, repeats, too long). Up to 500 words are kept. Then pick where random words come from:

- **Built-in only:** the game's own list.
- **Mine only:** only your words (at least 5). They all come up once before any repeats.
- **Mix:** each random word is yours about half the time.

Random words are the ones the main screen picks with one player and the ones a setter (or a bot setter) takes with **Random word**; a setter can still type any word. The main screen only shows "Ann's words · 30", never the list. Your phone remembers the text and the mode for next time, and a rematch keeps the room's list.

## Bots

A bot setter takes a random word. A bot guesser only uses what the main screen shows: the pattern, the letters and solves tried and the category hint. It keeps the list words it knows (each bot knows its own two thirds or so of the list) that still fit, and guesses the letter most of them contain, now and then the second or third best. It solves once one known word fits and enough of it shows; for a typed word that is not on the list, or one of the room's own words (which bots never know), it goes by English letter frequency. A bot in the host seat starts the game and moves on after each round.

## Code

| Part | Where |
| --- | --- |
| Rules (Rust → wasm) | [rust/games/hangman](../../../rust/games/hangman/src/lib.rs) |
| Word list (packs) | [content/hangman](../../../content/hangman) |
| TV and phone renderers | [js/games/hangman.js](../../../js/games/hangman.js) |
| Play-through | [tests/e2e/hangman.mjs](../../../tests/e2e/hangman.mjs) |

Refresh the screenshots with `node tests/e2e/hangman.mjs --screenshots`.
