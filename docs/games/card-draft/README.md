# Card Draft

**2–8 players.** A picnic drafting game: everyone picks a card in secret, all the picks flip over at once on the main screen, and the rest of each hand passes on. Three rounds, best picnic wins.

| Night | Day |
| --- | --- |
| <img src="tv-night.png" alt="The main screen at night: three picnic blankets, two players locked in" width="420"> | <img src="tv-day.png" alt="The main screen by day: three picnic blankets, two players locked in" width="420"> |

<p>
  <img src="phone-hand.png" alt="A phone choosing a card from its hand" width="200">
  <img src="phone-scores.png" alt="A phone after a round, with its score by category" width="200">
  <img src="phone-locked-night.png" alt="A phone that has locked in its pick, in night mode" width="200">
</p>

## On the main screen

Everyone's picnic blanket: the cards they have taken this round, fanned out by kind with what each group scores, their total, this round's points and the Cake they have kept. While people choose, a face-down card shows who has locked in. When the last player locks in, every new card flips over at the same moment. After each round a score sheet breaks the points down by category; after the third, the final table adds the Cake bonus and names the winner. With up to four players a menu down the side explains every card.

## On your phone

- **Choosing:** your hand. Tap a card to see its rule and what it would do for your blanket right now (for example "+10 now: completes a set of three"), then **Lock in**. The phone says who the rest of the hand goes to.
- **Basket:** if you have one on your blanket, switch on **Use your Basket**, tap two cards and lock both in.
- **Locked in:** your pick stays on your phone until everyone is in. Your blanket and points so far are below the hand. The phone buzzes when the next hand arrives.
- **Between rounds:** your score by category and your place; tap **Next round**. At the end, **Play again** starts a new game.

## Rules

- 108 cards. Each round everyone gets a hand: 10 cards with 2 players, 9 with 3, 8 with 4, 7 with 5–6, 6 with 7–8.
- Everyone picks one card at the same time and puts it on their blanket; then hands pass to the left (to the right in round 2). Repeat until the hands are empty, then score the round.
- **Strawberries** (16): 5 points for each pair.
- **Sandwich** (16): 10 points for each set of three.
- **Olives** (14): 1, 3, 5, 8, 12 or 16 points for 1 to 6 or more.
- **Lemonade** (14): most this round scores 6, second most 3. A tie for most shares the 6 (no second place); a tie for second shares the 3. Shares round down.
- **Bread**: Bun (6) 2 points, Baguette (10) 3, Loaf (4) 4.
- **Jam** (6): your next Bread goes on it and scores double. Taken together with a Basket, the Jam goes down first.
- **Basket** (4): on a later pick this round, take two cards from your hand at once; the Basket then goes back into that hand and passes on.
- **Cake** (10): kept until the end of the game. Most Cake +8, least Cake −4 (ties share, rounded down; no penalty with two players, nothing when everyone has the same).
- **Watermelon** (8): 1 point for each different kind of card on your blanket this round (all Bread is one kind).
- Each round is dealt from a fresh shuffle of every card except the Cakes already kept, so even eight players never run out.
- Highest total after three rounds wins; a tie goes to the player with more Cake, and is otherwise shared.

### Bots

Bots pick one card per call by expected value: what the card scores now on their blanket, and how likely they are to complete sets later, from the cards still in circulation and the hands they have already held this round (a hand that comes back is one they passed, minus the picks they saw revealed). They weigh Lemonade and Cake majorities against the other blankets and use a Basket when the second card is worth it. Strength varies by seat: casual bots remember nothing and pick loosely, steady ones count cards, and sharp ones also deny the next player a big card. Bots tap Next round straight away.

## Code

| Part | Where |
| --- | --- |
| Rules (Rust → wasm) | [rust/games/card-draft](../../../rust/games/card-draft/src/lib.rs) |
| Main screen and phone renderers | [js/games/card-draft.js](../../../js/games/card-draft.js) |
| Play-through | [tests/e2e/card-draft.mjs](../../../tests/e2e/card-draft.mjs) |

Refresh the screenshots with `node tests/e2e/card-draft.mjs --screenshots`.
