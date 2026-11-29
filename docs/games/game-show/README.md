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
</p>

## On the main screen

The studio board: six categories with five values each, emptying as clues are played. A picked clue fills the screen with its four options. The moment someone wins the buzz, the screen flashes in their colour with their name, big, and the podiums below show who buzzed 1st, 2nd and so on, who passed and who is locked out. A wrong pick is struck out with the player's name and the buzzers open again; when the clue closes, the right option lights up green with who scored. The Jackpot bursts onto the screen, and the final clue shows its category while everyone wagers, then the clue, then every wager and answer at once with the winner.

## On your phone

- **In control:** the board as one row of values per category. Tap a value to open that clue. Before the first clue anyone in control can switch on a second round.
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

**Bots** can fill empty seats from the lobby and take over for players who leave. Each bot has its own general knowledge. When a clue opens it decides whether it knows the answer and draws a reaction time of a few bot steps, so it never buzzes the moment a clue opens and people reading the clue get a fair chance first. It buzzes mostly when it knows, passes otherwise, and answers right when it knows or guesses among the options left. In control it takes the lowest clue in a random category. It wagers big on a Jackpot it knows. In the final it goes all in when trailing and, when leading, wagers just enough to stay ahead of a doubled second place.

## Code

| Part | Where |
| --- | --- |
| Rules (Rust → wasm) | [rust/games/game-show](../../../rust/games/game-show/src/lib.rs) |
| Clue bank | [rust/games/game-show/src/clues.rs](../../../rust/games/game-show/src/clues.rs) |
| TV and phone renderers | [js/games/game-show.js](../../../js/games/game-show.js) |
| Play-through | [tests/e2e/game-show.mjs](../../../tests/e2e/game-show.mjs) |

Refresh the screenshots with `node tests/e2e/game-show.mjs --screenshots`.
