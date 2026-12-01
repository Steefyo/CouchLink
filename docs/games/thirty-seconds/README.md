# 30 Seconds

**4–10 players in 2–5 teams.** A team explaining game. Describe five words to your team before the clock runs out, without saying them. The die takes some away; the first pawn to the finish wins.

| Night | Day |
| --- | --- |
| <img src="tv-night.png" alt="The main screen at night: the track with two pawns on their way, and five revealed words, all guessed" width="420"> | <img src="tv-day.png" alt="The main screen by day: the track with two pawns on their way, and five revealed words, all guessed" width="420"> |

<p>
  <img src="phone-card.png" alt="The explainer's phone: five big words, two of them ticked, and the clock" width="200">
  <img src="phone-card-night.png" alt="The same card in night mode" width="200">
  <img src="phone-challenge.png" alt="An opponent's phone after time-up, with Said it! buttons on the guessed words" width="200">
  <img src="phone-setup.png" alt="The host's phone: teams, word packs, track and clock" width="200">
  <img src="phone-words.png" alt="A phone pasting its own words and choosing Mine only" width="200">
</p>

## On the main screen

Before the game, the teams with their players, the word packs that are on and how many words they deal from, the track and the clock. In a turn, the track (30 or 40 squares, winding up from the start) with one pawn per team in its colour, the team strip with every team's square and who explains, and the turn panel: the explainer, the die tumbling when it is rolled, then a big countdown that ticks in the last five seconds, with how many words are guessed so far (never which). At time-up the five words are revealed with ticks, challenges appear next to the word, and the sum is shown: words guessed minus the die. The pawn then hops forward square by square. The winning team gets a banner with the final order.

## On your phone

- **Setup:** pick your team with **Join**. The host (the first person at the table) chooses the number of teams, can deal **Random teams**, switches word packs on and off, and picks the track (Short · 30, Long · 40) and the clock (30, 45 or 60 seconds), then taps **Start**. Everyone can open **Your own words** (see below).
- **Explaining:** your phone buzzes when it's your turn. Tap the die to roll it, then **Start the clock**. Your card of five big words appears; describe them one by one without saying them (or part of them) and tap each word your team guesses. Tap again to undo. Guessing all five stops the clock early.
- **Guessing:** your phone says **Guess out loud!** with the clock. Shout your guesses.
- **Other teams:** listen in. After time-up your phone shows the five words; tap **Said it!** on a guessed word if the explainer said it, or part of it.
- **After time-up:** the explainer sees any challenge and taps **Fair, drop it** or **Keep it**, then **Move N squares**. After the last turn: **Rematch** or **Change teams**.

## Rules

- 4 to 10 players in 2 to 5 teams of at least 2. Teams play in turn, starting with a random one; within a team the explainer rotates every turn.
- The die shows 0, 0, 1, 1, 2 or 2. The score of a turn is the words guessed minus the die, never below 0.
- The clock runs 30 seconds (or 45 or 60). Only the explainer sees the words; the main screen shows only the count until time is up.
- After time-up, any player of another team can challenge a guessed word. If the explainer accepts, the word doesn't count. A challenge that was settled can't be raised again.
- The team's pawn moves forward by the score. The first team to reach the finish (square 30 or 40) wins.
- Words come from the packs that are on, shuffled together; no word is dealt twice until every word has been dealt. A rematch keeps dealing fresh words.

## Word packs

The words live as data in [content/thirty-seconds](../../../content/thirty-seconds): one JSON file per pack, listed in `packs.json`. A pack has an `id`, `name`, `default` (on at setup), `lang`, `description` and `categories`, each a `name` and a list of `words`. The host's phone has a switch for each pack, and at least one stays on. A word in two packs is dealt only once.

| Pack | Words | |
| --- | --- | --- |
| English | 812 | On by default. Famous people, places, things, animals and nature, titles, sports and games, food and drink, actions. |
| Nederlands | 820 | Dutch words: bekende mensen, plaatsen, dingen, dieren, titels, sport en spel, eten en drinken, werkwoorden. |
| Kids | 245 | Simple words for young players: animals, home, outside, food, people and things to do. |

## Your own words

Before the game, on the setup screen, any phone can tap **Your own words** and paste or type words:

- One word or phrase per line, optionally with a category in front: `Family | Aunt Mary's trifle`. Lines starting with `#` are comments; empty lines are ignored.
  ```
  # our words
  Eiffel Tower
  Family | Aunt Mary's trifle
  ```
- Spaces are tidied up. A line is skipped, and the phone says which and why, when it is a duplicate (ignoring case), longer than 40 characters, has no letters, or has more than one `|`. At most 500 words and 50 kB of text are kept.
- Choose **Built-in only** (the packs; this forgets the pasted words), **Mine only** (deal only from your words; needs at least 60, a dozen cards before any repeat) or **Mix** (your words as one more pack). Then tap **Use these words**.
- The main screen shows only whose words are in use and how many ("Ann's words · 64"), never the words themselves. A word appears only when its card is revealed.
- The room keeps the words for **Rematch** and **Change teams**. Your phone remembers what you last pasted, so you can send it again next time.

## Bots

Bots fill empty seats and stand in for players who leave. A bot can't talk, so when a bot explains, its turn is played out on its own in fast-forward: it rolls, starts the clock, and gets a number of words across drawn from its own skill (about three in five on average), ticked one by one while the clock on the main screen runs down quickly. Its five words are revealed at the end like anyone's, and it leaves them up for a few seconds so people can challenge; a bot explainer accepts every challenge. Bots don't challenge, and when a person explains to bot teammates, that person ticks the words as usual. A table of bots plays the short track with very quick turns, so a demo game finishes in a few minutes.

## Code

| Part | Where |
| --- | --- |
| Rules (Rust → wasm) | [rust/games/thirty-seconds](../../../rust/games/thirty-seconds/src/lib.rs) |
| Word packs | [content/thirty-seconds](../../../content/thirty-seconds) |
| Main screen and phone renderers | [js/games/thirty-seconds.js](../../../js/games/thirty-seconds.js) |
| Play-through, including your own words | [tests/e2e/thirty-seconds.mjs](../../../tests/e2e/thirty-seconds.mjs) |

Refresh the screenshots with `node tests/e2e/thirty-seconds.mjs --screenshots`.
