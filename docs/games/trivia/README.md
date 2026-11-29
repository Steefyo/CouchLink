# Trivia

**1–8 players.** A quiz show: the question and four colour-coded answers go up on the main screen, your phone is the buzzer. Right answers score, the fastest right answers score more.

| Night | Day |
| --- | --- |
| <img src="tv-night.png" alt="The main screen at night: a revealed question with the right answer lit, who picked what, and points arriving on the leaderboard" width="420"> | <img src="tv-day.png" alt="The main screen by day: the same reveal on a light lavender stage" width="420"> |

<p>
  <img src="phone-answer.png" alt="A phone with four big coloured answer buttons, each with its shape and answer text" width="200">
  <img src="phone-result.png" alt="A phone after the reveal: not quite, with the right answer shown" width="200">
  <img src="phone-answer-night.png" alt="The answer buttons in night mode" width="200">
</p>

## On the main screen

The question, big, with its category and four answers in coloured slots, each with its own shape (▲ ◆ ● ■) so colour-blind players can follow. A countdown ring runs for 20 seconds as a pacing aid, and a row of avatars lights up as players lock in ("2 of 3"). At the reveal the right answer stays lit and the others dim, every answer shows who picked it and how many, the fastest right answer is called out, and the points fly onto the leaderboard beside the question. Between questions a full scoreboard reshuffles, with each player's gain and how many places they moved. At the end a podium with confetti. Bot seats show a 🤖 avatar.

## On your phone

- **Setup (host):** the first seat picks 5, 10, 15 or 20 questions, and mixed categories or a category pick each round, then starts the quiz. Everyone else sees the settings.
- **Category pick:** when picking is on, the player whose turn it is picks one of three categories.
- **Question:** four big coloured buttons with their shapes and the answer texts. Tap one to lock it in; your choice stays lit. The host also has **Reveal now**, so one absent player can't stall the room.
- **Reveal:** "Right! +150" with your speed bonus, or the right answer if you missed it. Your phone buzzes: a quick triple buzz when right, a long one when wrong. The host moves on to the scoreboard and the next question.
- **Game over:** your place and score, and **Rematch** on any phone.

## Rules

- A quiz of 5, 10, 15 or 20 multiple-choice questions (10 by default), from an original bank of 287 family-friendly questions in ten categories: general knowledge, geography, science, history, sport, music, film & TV, food & drink, nature and technology. Each question's answers are shuffled.
- Mixed mode never asks two questions of the same category in a row. In pick mode the players take turns picking from three categories.
- Everyone answers once; the first tap counts. The reveal comes when everyone has answered, or when the host taps **Reveal now**.
- A right answer scores 100. The first three right answers, in the order they came in, earn a speed bonus of +50, +30 and +15. Wrong or missing answers score 0.
- Highest total after the last question wins; ties share the win. A rematch brings questions not asked yet in this room.
- The rules never read a clock: the countdown on the main screen is only for pace.

## Bots

Bot seats model knowledge: each bot has its own accuracy between 55% and 75%, nudged up or down by up to 10% per category, and otherwise picks a wrong answer at random. Bots answer one after another in a shuffled order, a second or two apart, so they don't all buzz at once. A bot in the host seat starts the quiz and moves on after the reveal and the scoreboard have had a few seconds on screen.

## Code

| Part | Where |
| --- | --- |
| Rules (Rust → wasm) | [rust/games/trivia](../../../rust/games/trivia/src/lib.rs) |
| Question bank | [rust/games/trivia/src/bank.rs](../../../rust/games/trivia/src/bank.rs) |
| TV and phone renderers | [js/games/trivia.js](../../../js/games/trivia.js) |
| Play-through | [tests/e2e/trivia.mjs](../../../tests/e2e/trivia.mjs) |

Refresh the screenshots with `node tests/e2e/trivia.mjs --screenshots`.
