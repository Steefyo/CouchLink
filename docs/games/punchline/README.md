# Punchline

**3–10 players.** A fill-in-the-blank party game. The judge reveals a prompt, everyone else answers with the funniest card in their hand, and the judge picks a winner.

| Night | Day |
| --- | --- |
| <img src="tv-night.png" alt="The main screen at night: the prompt card and three anonymous answers while the judge picks" width="420"> | <img src="tv-day.png" alt="The main screen by day: the prompt card and three anonymous answers while the judge picks" width="420"> |

<p>
  <img src="phone-hand.png" alt="A phone with ten answer cards, one picked to fill the blank" width="200">
  <img src="phone-judge.png" alt="The judge's phone: every answer filled into the prompt, one chosen" width="200">
  <img src="phone-hand-night.png" alt="The hand in night mode" width="200">
  <img src="phone-setup.png" alt="The host's phone: card packs, target score and the house rule" width="200">
  <img src="phone-cards.png" alt="A phone pasting its own cards and choosing Mine only" width="200">
</p>

## On the main screen

Before the game, the card packs that are switched on with their card counts, the size of the whole deck, the target score and the house rule. In a round, the prompt card in big letters with the judge's name, and a face-down card for each player who has answered (who, never what). When every answer is in, the answers fan out one by one, shuffled and anonymous, while the judge reads them. The winning answer is written into the prompt with a burst of confetti and the winner's name. Scores run along the bottom, with the judge outlined.

## On your phone

- **Setup:** the host (the first person at the table) switches card packs on and off, picks 5, 7 or 10 points and turns the house rule on or off, then taps **Start**. Everyone can open **Your own cards** (see below).
- **Answering:** the prompt at the top fills in as you tap a card from your hand of ten. For a **Pick 2** prompt tap two cards in order; they are numbered 1 and 2, and tapping one again takes it back. Tap **Play this card**. Your phone buzzes when a new prompt is up.
- **Judging:** your phone shows the prompt and who has answered. Once all answers are in it buzzes and lists each answer written into the prompt. Read them out loud, tap the funniest and tap **This one wins**.
- **The reveal:** the winner's phone buzzes and cheers. Anyone can tap **Next round**; after the last round, **Rematch** or **Change packs**.

## Rules

- Everyone holds 10 answer cards. The judge rotates one seat each round, starting with a random seat.
- The judge's prompt has one or two blanks. Every other player hands in one answer card, or two in order for a Pick 2. Answers can't be taken back.
- The answers are shown shuffled and anonymous. The judge picks one, and its author wins the prompt card as a point. Only the winner is named.
- Used answers go to a discard pile and every hand is refilled to 10. When the answer deck runs out, the discard pile is shuffled into a new one.
- The first player to reach the target score (5, 7 or 10; 7 by default) wins. If the prompts run out first, the highest score wins, and a tie shares the win.
- **House rule, Swap hand** (off by default): once a round, before answering, spend one point to swap your whole hand for ten new cards.
- **Rematch** deals new cards with the same packs and options; **Change packs** goes back to the setup.

## Card packs

The cards live as data in [content/punchline](../../../content/punchline): one JSON file per pack, listed in `packs.json` (see the [format](../../../content/README.md)). The host's phone has a switch for each pack, and at least one stays on. A card that appears in two packs is dealt only once.

| Pack | Prompts | Answers | |
| --- | --- | --- | --- |
| Base set | 104 | 340 | On by default. Everyday life gone gloriously wrong. |
| First expansion | 47 | 138 | Work, home and other grown-up disasters. |
| Second expansion | 46 | 131 | Space, history, legends and the deeply weird. |
| Family edition | 45 | 145 | Clean, silly jokes that are fine for kids. |

A deck needs at least 5 prompts and 12 answers per player, so hands can always be refilled. Every pack on its own is enough for a full table.

## Your own cards

Before the game, on the setup screen, any phone can tap **Your own cards** and paste or type cards:

- One card per line. A line that starts with `?` is a prompt: write each blank as `___` (three or more underscores), two blanks at most, and the number of blanks is how many answers it takes. A prompt without a blank gets one at the end. Every other line is an answer. Lines starting with `#` are comments.
  ```
  ? The best thing about Mondays is ___.
  ? I swapped ___ for ___.
  a goose in a tuxedo
  ```
- Spaces are tidied up. A line is skipped, and the phone says which and why, when it is a duplicate (ignoring case), too long (160 characters for a prompt, 80 for an answer), a prompt with more than two blanks, or an answer with a blank in it. At most 500 cards and 50 kB of text are kept.
- Choose **Built-in only** (the packs; this forgets the pasted cards), **Mine only** (deal only from your cards; needs at least 5 prompts and 12 answers per player) or **Mix** (your cards as one more pack next to those switched on). Then tap **Use these cards**.
- The main screen shows only whose cards are in use and how many prompts and answers there are, never the cards themselves; nor do the other phones. A card appears only when it is played.
- The room keeps the cards for **Rematch** and **Change packs**. Your phone remembers what you last pasted, so you can send it again next time.

## Bots

Bots fill empty seats and stand in for players who leave. A bot answers with the cards it rates best for the prompt: longer and more unusual phrases, words shared with the prompt, and some chance, so it plays your own cards just as well as the packs. A bot judge waits a moment per answer so people can read them, then picks by its own taste: a preference seeded per game and per judge, with a slight liking for longer answers. A bot next in line to judge starts the next round after a few seconds. A table of bots plays to 5 points.

## Code

| Part | Where |
| --- | --- |
| Rules (Rust → wasm) | [rust/games/punchline](../../../rust/games/punchline/src/lib.rs) |
| Card packs | [content/punchline](../../../content/punchline) |
| Main screen and phone renderers | [js/games/punchline.js](../../../js/games/punchline.js) |
| Play-through, including your own cards | [tests/e2e/punchline.mjs](../../../tests/e2e/punchline.mjs) |

Refresh the screenshots with `node tests/e2e/punchline.mjs --screenshots`.
