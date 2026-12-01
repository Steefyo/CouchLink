# Family Feud

**2–8 players.** Two families, one survey. Buzz in on your phone, type what you think most people said, and watch your answer flip over on the main screen.

| Night | Day |
| --- | --- |
| <img src="tv-night.png" alt="The main screen at night: three answers flipped over on the board, the bank, a strike and the last answer said" width="420"> | <img src="tv-day.png" alt="The main screen by day: three strikes, and the other family about to steal" width="420"> |

<p>
  <img src="phone-teams.png" alt="The host's phone before the start: both families, move buttons and the Fast Money switch" width="200">
  <img src="phone-buzz.png" alt="A phone at the face-off: the question and a giant BUZZ button" width="200">
  <img src="phone-answer.png" alt="The phone that buzzed first: a text box for the answer" width="200">
  <img src="phone-questions.png" alt="Your own questions: pasted survey lines, a live count and the Mine only / Mix choice" width="200">
  <img src="phone-judge.png" alt="The host's phone: accept or reject an answer the board did not recognise" width="200">
  <img src="phone-answer-night.png" alt="A phone in night mode" width="200">
</p>

## On the main screen

Both families with their members and scores, the round with its multiplier, and the bank for the round. Below the survey question sits the answer board: numbered blue slots that flip over with the answer and its points, edged in the colour of the family that found it. Every miss slams a big red X onto the screen, and the strikes of the family in control stay lit under the board next to the last answer someone gave. The buzz winner's name flashes in their family's colour. When a round ends, the whole board is revealed and a banner shows who took the bank. Fast Money gets its own board of five answers and a meter up to 100.

## On your phone

- **Before the start:** both families. Tap **Join the …** to switch; the host can move anyone (bots too) with ⇄ and switch Fast Money off. Anyone can bring **Your own questions** (below). Any phone starts the game.
- **Face-off:** the two players at the buzzers get a giant BUZZ button (it fires on touch-down).
- **Your turn:** the question and a text box. Type your answer and tap **Answer** (or press Enter). The phone buzzes when your answer is on the board, and the whole family's phones buzz on a strike.
- **Not on the board:** your family can **Ask the host to accept** it, or **Take the strike**. The host's phone vibrates and shows **Accept it** / **Reject: strike**.
- **Won the face-off:** **Play** or **Pass**.
- After a round anyone taps **Next round**; at the end, **Rematch** goes back to picking families.

## Card packs

The built-in surveys live in [content/family-feud](../../../content/family-feud) as JSON packs (see [content/README.md](../../../content/README.md)). Today there is one, the **Base set** with 144 surveys. When more packs are added, the host's phone gets a toggle per pack while families are picked; at least one stays on, and the packs on must hold enough surveys for four rounds and Fast Money. The main screen then lists the packs that are on and the number of questions. **Mix** deals your questions alongside the packs on; **Mine only** ignores the packs.

## Your own questions

Before the start, any player can tap **Your own questions** and paste a survey, one question per line:

```
Name a pizza topping | Cheese = 40 | Pepperoni / salami = 30 | Mushrooms = 15 | Olives
# lines starting with # are comments
```

The question comes first, then 3 to 8 answers separated by `|`. `= 38` gives an answer its points (1 to 100); answers without points get descending defaults (about 100 in all), and the board always shows the most popular first. `/` adds other wordings that count as the same answer. The phone counts the questions as you type and lists skipped lines with the reason (too few answers, an answer twice, bad points…). Up to 500 questions or 50 kB.

- **Built-in only:** the game's own survey.
- **Mine only:** just your questions; needs 4, one per round. Fast Money uses what is left (up to five), and the goal shrinks with it (20 points a question); with nothing left it is skipped.
- **Mix:** your questions and built-in ones take turns, yours first.

The main screen and the other phones only show whose list is in use and how many questions it has ("Ann's questions · 12"); a question appears when its round starts and its answers when they are found. The phone remembers your last list and choice, and a rematch keeps the room's list. Bots have never seen your survey, so they come up with its answers less often.

## Rules

- Players are dealt into two families alternately; switch freely before the start. Four rounds, worth single, single, double and triple points.
- **Face-off:** one member of each family (the next one each round) is at the buzzers. The first buzz answers. The top answer wins the face-off at once; otherwise the other player answers too and the higher answer wins. If both miss, the buzzers open again. The winner plays or passes.
- **Play:** the family in control answers in turn, member after member. A hidden answer flips over and its points go into the bank; an answer that isn't on the board, or is already showing, is a strike. Uncover the whole board to win the bank.
- **Steal:** after three strikes the other family gets one answer. On the board: they win the bank plus that answer. Otherwise the family in control keeps the bank. The bank is multiplied by the round's multiplier.
- **Typed answers** are matched generously: case, spacing, punctuation, "a/the", plurals and small typos don't matter, each answer has a list of accepted wordings, and a longer answer containing one ("a big beach umbrella") counts. When nothing matches, the host decides; an accepted answer counts as the closest answer still hidden.
- **Fast Money** (house rule, on by default, simplified): the winning family answers five new questions, one member after another, with no strikes. Each answer scores its points; reaching 100 wins Fast Money. It does not change the final scores, and a tie skips it.
- The built-in survey: 144 original, family-friendly questions with 4–8 answers each. The "survey" numbers are invented for the game and add up to about 100.

**Bots** can fill empty seats from the lobby and take over for players who leave. Each bot has its own feel for what people say. At the buzzers it waits a few bot steps before buzzing, so people reading the question get a fair chance first. When it answers it either knows (more likely early in a round, less when only the rare answers are left) and names a hidden answer, favouring popular ones and going for the top answer in a face-off, or it says something that isn't on the board, now and then repeating an answer already showing. It always plays after winning a face-off and never appeals; as host it trusts the matcher and rejects. On a survey of your own it guesses right less often (40% at best). With only bots at the table, the host bot starts the game.

## Code

| Part | Where |
| --- | --- |
| Rules (Rust → wasm) | [rust/games/family-feud](../../../rust/games/family-feud/src/lib.rs) |
| Answer matching | [rust/games/family-feud/src/matcher.rs](../../../rust/games/family-feud/src/matcher.rs) |
| Survey bank (packs) | [content/family-feud](../../../content/family-feud) |
| Main screen and phone renderers | [js/games/family-feud.js](../../../js/games/family-feud.js) |
| Play-through | [tests/e2e/family-feud.mjs](../../../tests/e2e/family-feud.mjs) |

Refresh the screenshots with `node tests/e2e/family-feud.mjs --screenshots`.
