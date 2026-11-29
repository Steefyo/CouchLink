# Guess Who

**2 players** (or 3–8 as a free-for-all). Everyone secretly gets one of 24 people. Ask yes-or-no questions, flip faces down on your phone, and name your opponent's person before they name yours.

| Night | Day |
| --- | --- |
| <img src="tv-night.png" alt="The main screen at night: the 24 people, the latest question and answer, faces left and the question log" width="420"> | <img src="tv-day.png" alt="The main screen by day: the people with the asked trait lit up" width="420"> |

<p>
  <img src="phone-ask.png" alt="A phone picking a question" width="200">
  <img src="phone-board.png" alt="A phone with faces flipped down" width="200">
  <img src="phone-board-night.png" alt="The same board in night mode" width="200">
</p>

## On the main screen

All 24 people, with whose turn it is above them. When a question is asked, the main screen shows it with a big Yes or No and lights up everyone who has that trait. Each player's panel shows how many faces are still standing on their board, never which ones. The question log runs down the right. A final guess plays a reveal: the guessed card flips over to show whether it was right, and at the end every secret person is shown.

## On your phone

- **Your person** stays at the top of your phone, and only there.
- **Your turn:** pick a question (face, hair, hair colour or clothes) and ask it. The game answers truthfully, so nobody can lie. Your phone shows how many faces would stay on a yes or a no.
- **After the answer:** tap faces to flip them down (or back up), or tap **Flip all that don't fit**, then **End turn**.
- **Make a guess** at any point in your turn: tap a face and confirm. The loser's phone buzzes.
- With more than two players you pick whom to ask, and keep a board for each opponent.

## Rules

- Each player is dealt one of the 24 people at random (two players may get the same one).
- On your turn ask one yes/no question about a visible trait, or name a person. You may also guess right after your answer.
- A right guess knocks that opponent out; a wrong guess knocks you out. With two players that settles the game; with more, the last player left wins. In a rematch the next player starts.
- Simplifications: questions come from a fixed list of 22 visible traits, and flipping is your own bookkeeping (the game never flips for you unless you ask it to).

## Bots

A bot keeps its board in line with every answer given, guesses as soon as one person is left (or gambles between the last two when an opponent's board is down to one face), and otherwise asks the question that splits the people it still has closest to half. With several opponents it questions the one it is closest to finding. It only uses the public answers and its own board.

## Code

| Part | Where |
| --- | --- |
| Rules (Rust → wasm) | [rust/games/guess-who](../../../rust/games/guess-who/src/lib.rs) (people and questions in [cast.rs](../../../rust/games/guess-who/src/cast.rs)) |
| TV and phone renderers | [js/games/guess-who.js](../../../js/games/guess-who.js) |
| Play-through | [tests/e2e/guess-who.mjs](../../../tests/e2e/guess-who.mjs) |

Refresh the screenshots with `node tests/e2e/guess-who.mjs --screenshots`.
