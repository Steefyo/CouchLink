# Mastermind

**1–8 players.** Crack a secret code of coloured pegs using black and white feedback pins. Race everyone at once to crack the main screen's code, or duel: each of you sets a code for the other.

| Night | Day |
| --- | --- |
| <img src="tv-night.png" alt="The main screen at night: three boards with feedback pins only, one player has cracked the code, the secret code hidden behind a shield" width="420"> | <img src="tv-day.png" alt="The main screen by day: the same race on wooden boards" width="420"> |

<p>
  <img src="phone-guess.png" alt="A phone composing its third guess from numbered colour pegs, with its earlier guesses and pins above" width="200">
  <img src="phone-duel.png" alt="A phone in a duel waiting for the other player, showing its own code and the other player's guesses at it" width="200">
  <img src="phone-cracked-night.png" alt="A phone that cracked the code, in night mode" width="200">
</p>

## On the main screen

One wooden board per codebreaker, with a row for every guess. While a round is on, the main screen only shows the feedback pins and how many guesses each player used: the guessed colours stay grey and the code sits behind a shield. A fresh row's pins pop in, a cracked code gets a toast and a green board, and the live placing shows next to it. In a duel each board carries a shield over the code it is cracking, and the board whose turn it is is lit. When the round ends the shield lifts, every guess shows in colour, and the round winner's board gets a crown. Stars count round wins; the final screen ranks everyone by round wins, then guesses.

## On your phone

- **Setup (first seat):** mode (race, or duel with exactly two players), 4 or 5 pegs, 6 or 8 colours, repeated colours allowed or not, 1, 3 or 5 rounds. Everyone else sees the choices.
- **Setting a code (duel):** tap colours into four (or five) slots, or tap **Random**, then **Lock in code**. You can change it until the other player locks in theirs.
- **Guessing:** tap colours to fill the row (tap a slot to move there, tap it again to empty it), then **Guess**. Your guesses stay listed with their pins and a count like 2●1○. Every peg shows its number as well as its colour. In a race you see how many guesses the others have used; in a duel you also see your own code and the other player's guesses at it.
- **Cracked it:** your phone buzzes. The host can end a race round once someone has cracked it.
- **After a round:** the code, your result, and **Next round** for the host; at the end your place and **Rematch**.

## Rules

- A code is 4 pegs from 6 colours (or 5 pegs, or 8 colours). With repeats off a code uses each colour at most once; guesses may always repeat colours. 10 guesses with 4 pegs, 12 with 5.
- After each guess: a black pin for every peg of the right colour in the right place, then a white pin for every other peg of a right colour in the wrong place. Each peg of the code and of the guess counts at most once, so duplicates are never counted twice.
- **Codebreakers race:** the main screen picks one secret code and everyone cracks it at the same time. Fewest guesses wins the round; equal guesses go to whoever finished first. The round ends when everyone has cracked it or run out of guesses (or when the host ends it after a first solve).
- **Duel:** each player sets a code for the other, then they take turns guessing; the first guesser alternates every round. Fewer guesses wins. The second guesser always gets as many guesses as the first needed, so cracking it in the same number of guesses is a drawn round.
- The match goes to the most round wins, then to the fewest guesses over all rounds (a round you did not crack counts as the limit plus one). Ties share the win.

## Bots

Bots only ever guess codes that fit every pin they have seen, and never repeat a guess. Their strength depends on the seat: a sharp bot opens with two pairs and then picks the consistent code whose worst-case answer leaves the fewest possibilities (about 4.5 guesses on the classic board); a good bot picks any consistent code at random; a loose bot sometimes forgets its older pins. In a duel a bot sets a random code. In a race, bots stay at most one guess ahead of the slowest person still cracking, so you see the pins climb side by side. With only bots at the table, the host bot starts the game and lingers a few seconds on each reveal.

## Code

| Part | Where |
| --- | --- |
| Rules (Rust → wasm) | [rust/games/mastermind](../../../rust/games/mastermind/src/lib.rs) |
| TV and phone renderers | [js/games/mastermind.js](../../../js/games/mastermind.js) |
| Play-through | [tests/e2e/mastermind.mjs](../../../tests/e2e/mastermind.mjs) |

Refresh the screenshots with `node tests/e2e/mastermind.mjs --screenshots`.
