# Old Maid

**2–8 players.** Pair off your cards, draw blind from your neighbour, and don't get stuck with the odd queen.

| Night | Day |
| --- | --- |
| <img src="tv-night.png" alt="The main screen at night: four hands as fanned card backs round the table and the pairs on the pile" width="420"> | <img src="tv-day.png" alt="The main screen by day: four hands as fanned card backs round the table and the pairs on the pile" width="420"> |

<p>
  <img src="phone-draw.png" alt="A phone on its turn, eyeing a card in the neighbour's hand" width="200">
  <img src="phone-offer.png" alt="A phone whose hand is being drawn from" width="200">
  <img src="phone-draw-night.png" alt="The same turn in night mode" width="200">
</p>

## On the main screen

Everyone sits round an oval table with their hand as fanned card backs, in the order they hold it. The player drawing is ringed in gold, the player being drawn from in dashed purple, and the card being eyed lifts out of their fan, so the couch can watch the holder's face. A drawn card slides face down from one hand to the next. When it makes a pair, the pair lands face up on the pile in the middle. When the old maid changes hands it looks like any other draw. Players who run out of cards get a **Safe!** badge. At the end of a round the last card is flipped over: the odd queen, and who was left holding it, with the tally of queens so far.

## On your phone

- **Start:** the first player picks 1, 3 or 5 rounds.
- **Your turn:** your neighbour's hand appears as card backs. Tap one to eye it (it lifts on the main screen too), tap it again or **Take this card** to draw it. Your phone tells you what you took and whether it made a pair.
- **Your hand:** face up, in the order the others draw from it. Tap a card, then tap where it should go, or use **Shuffle** and **Sort**. Your hand is locked while someone is picking from it, and the card they are eyeing is marked. When someone takes a card from you, your phone shows which one.
- **End of a round:** the Old Maid's phone vibrates. Everyone taps **Next round**, and after the last round **Play again**.

## Rules

- A 52-card deck with the queen of clubs taken out, so one queen can never be paired. All 51 cards are dealt, starting with the first drawer.
- Everyone throws away their pairs: two cards of the same rank, any suits. Three of a kind throws away two and keeps one.
- In turn, draw one card face down from the next player who still holds cards. A new pair goes on the pile. Play passes to the next player who still holds cards.
- A player whose hand runs out is safe. The last player holding a card holds the odd queen and is the Old Maid.
- Over 1, 3 or 5 rounds, each Old Maid gets a mark. The fewest marks wins. Each round the first drawer moves one seat on.
- Simplification: pairs are thrown away automatically, as soon as they are dealt or drawn.

## Bots

The only real choice in Old Maid is which card to take, and the backs give nothing away, so a bot takes a random one. It eyes a card first, and now and then changes its mind once before drawing, so the table gets its moment of suspense. Bots shuffle their own hand from time to time, more often while they hold the queen. They never look at another hand.

## Code

| Part | Where |
| --- | --- |
| Rules (Rust → wasm) | [rust/games/old-maid](../../../rust/games/old-maid/src/lib.rs) |
| TV and phone renderers | [js/games/old-maid.js](../../../js/games/old-maid.js) |
| Play-through | [tests/e2e/old-maid.mjs](../../../tests/e2e/old-maid.mjs) |

Refresh the screenshots with `node tests/e2e/old-maid.mjs --screenshots`.
