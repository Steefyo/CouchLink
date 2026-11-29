# Wordle

**1–8 players.** Everyone races to guess the same hidden five-letter word on their own phone. The main screen shows only the colours.

| Night | Day |
| --- | --- |
| <img src="tv-night.png" alt="The main screen at night: each player's colour rows without letters, one player has solved it" width="420"> | <img src="tv-day.png" alt="The main screen by day: each player's colour rows without letters, one player has solved it" width="420"> |

<p>
  <img src="phone-guess.png" alt="A phone with two coloured guesses and a coloured keyboard" width="200">
  <img src="phone-reveal.png" alt="A phone after the round: the word and the points scored" width="200">
  <img src="phone-guess-night.png" alt="Another phone guessing, in night mode" width="200">
</p>

## On the main screen

One card per player with their colour rows, but no letters, like a shared result grid. Each card shows how many guesses that player has used and a medal once they solve it, and the leaderboard sits alongside. When the round ends, the hidden word flips in big, every card fills in its letters and the points appear.

## On your phone

- **Setup:** the host picks 3, 5 or 10 rounds and starts.
- **Guessing:** type on the on-screen keyboard and tap **Enter**. Your guesses and colours stay on your phone, and the keyboard colours each letter by what you have learned. A guess that isn't in the word list doesn't count, and the row shakes.
- **Solved or out:** your phone buzzes and waits for the others. The host can end the round early once someone has finished.
- **Reveal:** the word and your points. The host moves on to the next round.

## Rules

- Each round has one hidden word, the same for everyone, and each player gets six guesses. Guesses must be real five-letter words from the game's list.
- Green: the right letter in the right place. Yellow: the letter is in the word, but somewhere else. Grey: it isn't in the word. A repeated letter only gets as many colours as the word holds it: guessing SPEED against ABIDE colours one E yellow and the other grey.
- Solving with guess *n* scores (7 − *n*) × 100: 600 for a first-guess solve, down to 100 on the sixth. The first three players to solve get +50, +30 and +15 on top. Not solving scores nothing.
- The round ends when everyone has solved it or run out of guesses, or when the host ends it. After the last round the most points win; ties share the win. Words don't repeat until the list runs out, also across rematches.

## Bots

Bots only use their own guesses and colours. Each bot seat has its own style: a casual bot picks any word that still fits and now and then forgets its older clues; a steady bot picks the fitting word with the most common letters; a sharp bot picks the guess that splits the remaining words best, even a word that can't be the answer. Bots think for several seconds per guess, so people have a fair race (twice as fast when only bots play).

## Code

| Part | Where |
| --- | --- |
| Rules (Rust → wasm) | [rust/games/wordle](../../../rust/games/wordle/src/lib.rs) |
| Word lists and solver | [rust/games/wordle/src/words.rs](../../../rust/games/wordle/src/words.rs) |
| TV and phone renderers | [js/games/wordle.js](../../../js/games/wordle.js) |
| Play-through | [tests/e2e/wordle.mjs](../../../tests/e2e/wordle.mjs) |

Refresh the screenshots with `node tests/e2e/wordle.mjs --screenshots`.
