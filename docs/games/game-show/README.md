# Game Show

**1–8 players.** A quiz board on the main screen and a buzzer in every hand. Pick a clue, be first to buzz, pick the right answer, and wager it all on the final clue.

| Night | Day |
| --- | --- |
| <img src="tv-night.png" alt="The main screen at night: Ben wins the buzz, his name flashes over the clue and its four options" width="420"> | <img src="tv-day.png" alt="The main screen by day: the answer revealed, Ben's wrong pick struck out and Cas scoring 100" width="420"> |

<p>
  <img src="phone-pick.png" alt="A phone in control: the board as rows of values to tap, with the second-round house rule" width="200">
  <img src="phone-buzz.png" alt="A phone with the clue and a giant BUZZ button" width="200">
  <img src="phone-answer.png" alt="The phone that won the buzz: four answer buttons" width="200">
  <img src="phone-buzz-night.png" alt="The buzzer in night mode" width="200">
  <img src="phone-own.png" alt="A phone pasting its own board: three categories and a final clue ready, one line skipped, Mine only chosen" width="200">
</p>

## On the main screen

The studio board: six categories with five values each, emptying as clues are played. A picked clue fills the screen with its four options. The moment someone wins the buzz, the screen flashes in their colour with their name, big, and the podiums below show who buzzed 1st, 2nd and so on, who passed and who is locked out. A wrong pick is struck out with the player's name and the buzzers open again; when the clue closes, the right option lights up green with who scored. The Jackpot bursts onto the screen, and the final clue shows its category while everyone wagers, then the clue, then every wager and answer at once with the winner.

## On your phone

- **In control:** the board as one row of values per category. Tap a value to open that clue. Before the first clue anyone in control can switch on a second round.
- **Before the first clue** every phone has **Your own clues** to paste a board of your own (see below).
- **Buzzing:** a giant BUZZ button (it fires on touch-down), or **I don't know** to sit the clue out. Buzzing after someone else still counts, as 2nd, 3rd…
- **Answering:** the phone vibrates when you win the buzz and shows four big answer buttons; a wrong answer buzzes the phone.
- **Wagers:** the Jackpot and the final wager use a stepper with Min, Half and All in. Your final wager and answer stay on your phone until the reveal.
- **The host** (the first player at the table) can pick for an idle controller, reveal a stalled clue's answer, skip a Jackpot, and close the final wagers or answers, so the game never stalls.

## Rules

- A board of 6 categories × 5 clues worth 100 to 500, drawn from a bank of 18 categories. A house rule adds a second round with a fresh board at double values, started by the lowest score.
- The player in control picks a clue and everyone may buzz. The first buzz to reach the main screen answers by picking one of four options: right adds the value and takes control, wrong takes the value away, locks that player out and opens the buzzers again.
- The clue closes with its answer shown when everyone left has passed, nobody is left to buzz, only the right option remains, the controller taps **Nobody knows**, or the host reveals it. Control stays where it was.
- One clue per board hides the **Jackpot**: only the controller plays it, wagering 5 up to their score or the board's top value, whichever is more.
- **Final clue:** everyone wagers 0 up to their score in secret, then answers in secret. Right adds the wager, wrong (or no answer) takes it away. The highest score wins; ties share the win. A rematch deals a new board.
- Answers are multiple choice because typed answers can't be judged reliably, and buzz order is the order the actions arrive, as the rules never read a clock.

## Card packs

The built-in clues live in [content/game-show](../../../content/game-show) as JSON packs (see [content/README.md](../../../content/README.md)). Today there is one, the **Base set**: 18 categories of five clues and 8 final clues. When more packs are added, the host or the player in control gets a toggle per pack on their phone before the first clue; at least one stays on, and the packs on must hold six categories and a final clue. The main screen then lists the packs that are on. **Mix** fills the board from your categories first and the packs on after; **Mine only** ignores the packs.

## Your own clues

Before the first clue is picked, any phone can tap **Your own clues** and paste a board:

```text
# A line starting with # is a comment
Colours | Mixing blue and yellow paint gives this colour. | Green | Purple | Orange | Brown
Numbers | How many legs does a spider have? | 8 | 6 | 10
Final | Planets | The planet closest to the Sun. | Mercury | Venus | Mars | Earth
```

- One clue per line: `Category | Question | right answer | wrong | wrong | wrong`, with two or three wrong answers (a clue with two shows three options). The options are shuffled every time.
- Five clues make a category, and their order sets their value: the first is the 100 clue, the fifth the 500. A sixth clue in a category is skipped, and a category with fewer than five is left out. Categories match ignoring case.
- A line starting with `Final |` is a final clue: `Final | Category | Question | right | wrong | wrong [| wrong]`. With several, one is drawn.
- Spaces are tidied; empty lines are ignored. A line is skipped when it has the wrong number of fields, an empty field, two equal answers, or is too long (category 40, question 200, answer 40 characters); the phone lists the skipped lines and why as you type. At most 500 clues and 50,000 characters are read.
- Choose **Built-in only** (the game's own clues; this forgets the pasted ones), **Mine only** or **Mix**, then tap **Use these clues**:
  - **Mine only** needs at least two full categories. It deals up to six of them; with fewer, the board simply has fewer columns (two categories make a 2 × 5 board). The second-round house rule needs a second board of at least two more categories, so it is only offered with eight or more.
  - **Mix** puts your categories on the board first (up to six) and fills the rest with built-in ones, never one named like yours. A final clue alone is enough for Mix.
  - In both, a pasted final clue replaces the built-in one; without one the final comes from the built-in set.
- The Jackpot hides among your clues as usual.
- The main screen shows only whose clues are in use and how many ("Ann's clues · 3 categories, 15 clues + final"), plus who is still editing. Clues appear only when they are picked, the final category only when the final starts, a second board's categories only in round two; the other phones see no more than the main screen.
- While someone has the editor open, a bot in control waits (up to a few minutes) before picking the first clue.
- The room keeps the clues for **Rematch**. Your phone remembers what you last pasted and which mode you chose, so you can send it again next time.

<img src="tv-own.png" alt="The main screen before the first clue: a three-column board of Ann's own categories and the line Ann's clues, 3 categories, 15 clues plus final" width="420">

**Bots** can fill empty seats from the lobby and take over for players who leave. Each bot has its own general knowledge. When a clue opens it decides whether it knows the answer and draws a reaction time of a few bot steps, so it never buzzes the moment a clue opens and people reading the clue get a fair chance first. It buzzes mostly when it knows, passes otherwise, and answers right when it knows or guesses among the options left. In control it takes the lowest clue in a random category. It wagers big on a Jackpot it knows. In the final it goes all in when trailing and, when leading, wagers just enough to stay ahead of a doubled second place. A bot can't know the answers to your own clues: on those it knows the answer only now and then (about one clue in five), has a go at a guess more often, and so answers right about half the time it buzzes; an all-bot table still plays your board to the end.

## Code

| Part | Where |
| --- | --- |
| Rules (Rust → wasm) | [rust/games/game-show](../../../rust/games/game-show/src/lib.rs) |
| Clue bank (packs) | [content/game-show](../../../content/game-show) |
| Your own clues (parsing) | [rust/games/game-show/src/custom.rs](../../../rust/games/game-show/src/custom.rs) |
| TV and phone renderers | [js/games/game-show.js](../../../js/games/game-show.js) |
| Play-through | [tests/e2e/game-show.mjs](../../../tests/e2e/game-show.mjs) |

Refresh the screenshots with `node tests/e2e/game-show.mjs --screenshots`.
