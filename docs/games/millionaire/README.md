# Who Wants to Be a Millionaire

**1–8 players.** Take turns in the hot seat: fifteen questions to a million, three lifelines, and the chance to walk away. Everyone else plays along on their phone.

| Night | Day |
| --- | --- |
| <img src="tv-night.png" alt="The main screen at night: the question with two answers taken away by 50:50, the audience chart, a friend's answer on the line, the money ladder and the room playing along" width="420"> | <img src="tv-day.png" alt="The main screen by day: the same moment on a light stage" width="420"> |

<p>
  <img src="phone-hotseat.png" alt="The hot-seat phone: the question, the audience chart, the friend's answer, four answer buttons with one picked, and Final answer" width="200">
  <img src="phone-play.png" alt="A phone playing along: its secret answer locked in" width="200">
  <img src="phone-call-night.png" alt="A phone being called by the hot-seat player, with the question and a countdown ring, in night mode" width="200">
  <img src="phone-own.png" alt="Your own questions: pasted questions, a count with one skipped line and why, and the three modes" width="200">
</p>

## On the main screen

A dark studio with sweeping spotlights (a light studio by day). The hot-seat player and what the question is worth sit on top, the question and four answer plates (A–D) in the middle, the money ladder down the right with the current rung lit in gold and the two safe havens marked, and the lifelines under the ladder, crossed out once used. Along the bottom, everyone else playing along, with a lock as each one answers (never what they answered).

Final answer turns the chosen plate amber; a few seconds later the right answer flashes green (and a wrong one stays red), a banner calls the result and the ladder moves. Reaching 1,000 or 32,000 gets a gold "Safe haven reached" banner, the million gets confetti. Ask the Audience shows a live "2 of 3 voted" panel, then a bar chart of the votes. Phone a Friend shows the friend with a 30-second ring until they answer, then what they said. At the reveal each answer shows who played along with it, and their points float up. Bot seats show a 🤖 avatar.

## On your phone

- **Setup (host):** the first seat picks one, two or three climbs per player and starts the show. Any phone can open **Your own questions** first (see below).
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

## Card packs

The built-in questions live in [content/millionaire](../../../content/millionaire) as JSON packs (see [content/README.md](../../../content/README.md)); today there is one, the **Base set** of 332 questions across the fifteen levels. When there is more than one pack, the host's phone gets a toggle for each in the setup; at least one stays on, and the packs that are on must have a question for every rung of the ladder. The main screen then lists the packs that are on. With **Mix** your own questions are asked alongside the packs that are on; **Mine only** ignores the packs.

## Your own questions

Before the show starts, any player can tap **Your own questions** on their phone and paste or type questions, one per line:

```
Question | right answer | wrong 1 | wrong 2 | wrong 3
Category | Question | right answer | wrong 1 | wrong 2 | wrong 3
12 | Question | right answer | wrong 1 | wrong 2
```

- Two or three wrong answers; the answers are shuffled each time. A question with two wrong answers gets a 50:50 that takes away one of them.
- **Difficulty:** start a line with a number from 1 to 15 to put it on that rung of the ladder. Lines without a number climb the ladder in the order you write them: the first is asked first, the last at the top (with 15 such questions, one per rung).
- An optional leading `Category |` is allowed (it is not shown). `#` starts a comment; empty lines are ignored; spaces are tidied. Up to 500 questions or 50 kB; questions up to 160 characters, answers up to 40.
- The phone counts the valid questions as you type and lists skipped lines with the reason (missing answers, a level outside 1–15, two equal answers, the same question twice…).
- **Built-in only**, **Mine only** (needs at least 15, one full climb; a rung without one of yours takes the nearest level) or **Mix** (on each rung where you have an unasked question, it's asked about half the time; the rest are built-in).
- The phone remembers the text and the mode for next time, and a rematch keeps the room's questions. The main screen only shows which list is in use and how many ("Ben's questions · 15"); a question is only seen when it is asked.
- Bots can't know your questions the way they know the built-in ones: they get them right about 60% of the time on the first rungs and less higher up, so an all-bot table still finishes.

## Bots

A bot knows each answer with a chance that falls with difficulty, from about 98% on question 1 to about 30% on question 15, give or take its own general knowledge; when it doesn't know, it has a hunch that is right a bit more often than chance. In the hot seat it locks in when it is fairly sure; otherwise it uses a lifeline (the audience first on easier questions, 50:50 and a friend on harder ones, calling whoever has played along best), weighs what the audience and the friend said, and with no lifelines left compares the risk of falling to the safe haven against what it holds, so it walks away when unsure at high stakes. While people are still playing along it thinks for a few seconds before locking in. Bots in the audience play along and vote with the same knowledge, and a called bot answers what it knows, its hunch, or "no idea". A bot host starts the show and a bot climber takes the hot seat, reveals and moves on by itself.

## Code

| Part | Where |
| --- | --- |
| Rules (Rust → wasm) | [rust/games/millionaire](../../../rust/games/millionaire/src/lib.rs) |
| Question bank (packs) | [content/millionaire](../../../content/millionaire) |
| Main screen and phone renderers | [js/games/millionaire.js](../../../js/games/millionaire.js) |
| Play-through | [tests/e2e/millionaire.mjs](../../../tests/e2e/millionaire.mjs) |

Refresh the screenshots with `node tests/e2e/millionaire.mjs --screenshots`.
