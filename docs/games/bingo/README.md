# Bingo

**1–8 players.** Your card is on your phone and the balls are on the main screen. The first to complete a line wins the first prize, then everyone plays on for a full house.

| Night | Day |
| --- | --- |
| <img src="tv-night.png" alt="The main screen at night: a winning line being checked on the claimed card" width="420"> | <img src="tv-day.png" alt="The main screen by day: the current ball, the board of called numbers and everyone's progress" width="420"> |

<p>
  <img src="phone-card.png" alt="A phone with its bingo card, some numbers marked" width="200">
  <img src="phone-bingo.png" alt="The winner's phone after a valid BINGO, with the winning line lit" width="200">
  <img src="phone-card-night.png" alt="The same card in night mode" width="200">
</p>

## On the main screen

The ball being called, big, with its column letter, the last few balls and "Ball 20 of 75". Next to it is the board of all 75 numbers, with every called number lit and the newest one in yellow. Below that, each player shows how many numbers they still need ("one to go!"), their score, and whether a false claim has benched them. When someone claims BINGO, the game freezes and the claimed card appears on the main screen. The winning line lights up one cell at a time, with a little fanfare. A false claim gets a buzzer, a shake and the card with its missing numbers marked in red.

## On your phone

- **Your card:** tap a called number to mark it, and tap it again to unmark it. Numbers that have not been called stay unmarked. Switch on **Auto-mark** for relaxed play. Before the first ball you can choose to play one or two cards, and switch between them with the tabs.
- **BINGO!:** the big button claims the current prize. Your phone vibrates when the claim wins and buzzes when it does not.
- **The caller** (the first seat) gets **Next ball**, and **Continue** once the main screen has checked a winning card. When the round is over, any phone can start a **New round**.

## Rules

- 75-ball bingo. Each card is 5×5 with a free centre: B holds 1–15, I 16–30, N 31–45, G 46–60 and O 61–75, with no repeats. Every card on the table is different.
- A round has two prizes. First a **line**: any row, column or diagonal (a diagonal or middle row or column needs only four numbers, thanks to the free centre). Then a **full house**: the whole card.
- A claim counts only for numbers that are both marked and called. Several players who complete the prize on the same ball share it: they can still claim while the main screen is checking the first card.
- A false claim benches the player: they cannot claim again until three more balls have been drawn.
- A line scores 1 point and a full house 2. Scores carry over into the next round, which deals new cards.

## Bots

Bots can fill any seat. A bot marks one called number per tick, so it is a little slower than auto-mark, and claims BINGO the moment it really has the pattern. It never claims falsely. A bot that holds the caller's seat (when the caller leaves, or every seat is a bot) first lets the other bots finish marking and claiming, pauses a couple of ticks so people can mark their cards, then draws the next ball. While the main screen checks a winning card it waits a few ticks before it continues.

## Code

| Part | Where |
| --- | --- |
| Rules (Rust → wasm) | [rust/games/bingo](../../../rust/games/bingo/src/lib.rs) |
| TV and phone renderers | [js/games/bingo.js](../../../js/games/bingo.js) |
| Play-through | [tests/e2e/bingo.mjs](../../../tests/e2e/bingo.mjs) |

Refresh the screenshots with `node tests/e2e/bingo.mjs --screenshots`.
