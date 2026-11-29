# Who Wants to Be a Millionaire

**1–8 players.** Take turns in the hot seat: fifteen questions to a million, three lifelines, and the chance to walk away. Everyone else plays along on their phone.

| Night | Day |
| --- | --- |
| <img src="tv-night.png" alt="The main screen at night: the question with two answers taken away by 50:50, the audience chart, a friend's answer on the line, the money ladder and the room playing along" width="420"> | <img src="tv-day.png" alt="The main screen by day: the same moment on a light stage" width="420"> |

<p>
  <img src="phone-hotseat.png" alt="The hot-seat phone: the question, the audience chart, the friend's answer, four answer buttons with one picked, and Final answer" width="200">
  <img src="phone-play.png" alt="A phone playing along: its secret answer locked in" width="200">
  <img src="phone-call-night.png" alt="A phone being called by the hot-seat player, with the question and a countdown ring, in night mode" width="200">
</p>

## On the main screen

A dark studio with sweeping spotlights (a light studio by day). The hot-seat player and what the question is worth sit on top, the question and four answer plates (A–D) in the middle, the money ladder down the right with the current rung lit in gold and the two safe havens marked, and the lifelines under the ladder, crossed out once used. Along the bottom, everyone else playing along, with a lock as each one answers (never what they answered).

Final answer turns the chosen plate amber; a few seconds later the right answer flashes green (and a wrong one stays red), a banner calls the result and the ladder moves. Reaching 1,000 or 32,000 gets a gold "Safe haven reached" banner, the million gets confetti. Ask the Audience shows a live "2 of 3 voted" panel, then a bar chart of the votes. Phone a Friend shows the friend with a 30-second ring until they answer, then what they said. At the reveal each answer shows who played along with it, and their points float up. Bot seats show a 🤖 avatar.

## On your phone

- **Setup (host):** the first seat picks one, two or three climbs per player and starts the show.
- **In the hot seat:** your phone buzzes when it's your turn. You get the question and four big answer buttons: tap one, then **Final answer**. Below them the three lifelines (50:50, Audience, Friend: pick who to call) and **Walk away** with your winnings, both with a confirmation. After Final answer your phone reveals by itself after a few seconds, and buzzes for right, wrong, a safe haven or the million. Then **Next question** or **Done**.
- **Playing along:** everyone else gets the same question and taps a secret answer, worth 10 points per question number (question 7 is worth 70). When the audience is asked, your answer is your vote.
- **Phone a Friend:** the called phone rings and vibrates, shows the question with a 30-second ring, and offers the four answers or **No idea**.
- **Game over:** your place, money and points, and **Rematch** on any phone.

## Rules

- Each round every player climbs once, in seat order (one to three rounds). A climb is up to 15 multiple-choice questions of rising difficulty, from an original bank of 332 family-friendly questions in 15 difficulty levels; no question repeats in a room until a level runs out. Answers are shuffled.
- The ladder: 100, 200, 300, 500, **1,000**, 2,000, 4,000, 8,000, 16,000, **32,000**, 64,000, 125,000, 250,000, 500,000, 1,000,000. A wrong answer drops you to the last safe haven you passed (1,000 or 32,000, or nothing). You may walk away before locking in and keep what you have. Fifteen right answers win the million.
- Lifelines, once per climb: **50:50** takes away two wrong answers. **Ask the Audience** asks everyone else in the room; the vote closes when all have answered or the hot seat taps **Show the votes**. Playing alone, a studio audience of 100 votes instead. **Phone a Friend** calls another player, who answers or says "no idea"; the hot seat can hang up. Alone, there is nobody to phone.
- Play-along answers stay secret until the reveal and close at Final answer. A play-along answer on an answer taken away by 50:50 is cleared, so you can answer again.
- Most money over all climbs wins; play-along points break ties. The host seat can move the show along if the hot seat stalls (start a climb, close the vote, hang up, reveal, next).
- The right answer is only sent to the main screen and the phones at the reveal (or when the climber walks away). The countdowns on screen are only for pace: the rules never read a clock.

## Bots

A bot knows each answer with a chance that falls with difficulty, from about 98% on question 1 to about 30% on question 15, give or take its own general knowledge; when it doesn't know, it has a hunch that is right a bit more often than chance. In the hot seat it locks in when it is fairly sure; otherwise it uses a lifeline (the audience first on easier questions, 50:50 and a friend on harder ones, calling whoever has played along best), weighs what the audience and the friend said, and with no lifelines left compares the risk of falling to the safe haven against what it holds, so it walks away when unsure at high stakes. While people are still playing along it thinks for a few seconds before locking in. Bots in the audience play along and vote with the same knowledge, and a called bot answers what it knows, its hunch, or "no idea". A bot host starts the show and a bot climber takes the hot seat, reveals and moves on by itself.

## Code

| Part | Where |
| --- | --- |
| Rules (Rust → wasm) | [rust/games/millionaire](../../../rust/games/millionaire/src/lib.rs) |
| Question bank | [rust/games/millionaire/src/bank.rs](../../../rust/games/millionaire/src/bank.rs) |
| Main screen and phone renderers | [js/games/millionaire.js](../../../js/games/millionaire.js) |
| Play-through | [tests/e2e/millionaire.mjs](../../../tests/e2e/millionaire.mjs) |

Refresh the screenshots with `node tests/e2e/millionaire.mjs --screenshots`.
