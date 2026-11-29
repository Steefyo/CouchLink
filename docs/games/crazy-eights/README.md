# Crazy Eights

**2–8 players.** Match suit or rank and empty your hand first. Play classic Crazy Eights, or Pesten, the Dutch variant with stacking 2s and jokers.

| Night | Day |
| --- | --- |
| <img src="tv-night.png" alt="The main screen at night: a player is caught without calling last card" width="420"> | <img src="tv-day.png" alt="The main screen by day: a draw stack waits on the discard pile" width="420"> |

<p>
  <img src="phone-hand.png" alt="A phone on its turn, with the playable cards lit" width="200">
  <img src="phone-stack.png" alt="A phone that must take two or stack another draw card" width="200">
  <img src="phone-hand-night.png" alt="A phone in night mode on its turn" width="200">
</p>

## On the main screen

Every player along the top with their card count, a little fan of card backs and a LAST badge once they have called their last card; the player whose turn it is is outlined. In the middle, the draw pile and the discard pile inside a ring of arrows that turns with the direction of play. Beside them: the rules in play, the suit in play (or "anything goes" after a joker), the last card played, who is up and the last few things that happened. A draw stack sits on the discard pile as a red +2, +4, +7… counter. The big moments play out over the piles: a stack growing, a wild naming a new suit, a skip, a reverse spinning the ring the other way, a 7 playing again, last-card calls, catches, and the winning card with every other hand turned over for the scoring.

## On your phone

- **Rules (first player):** Crazy Eights or Pesten, to 100 points or one round, and for Crazy Eights whether you draw one card or keep drawing until one fits.
- **Your turn:** the top card, the suit in play and what fits ("Play a heart or a 9, or an eight"). Playable cards are lit and raised; tap one to play it. An eight (or a jack in Pesten) asks which suit comes next. **Draw** takes a card; if it fits you can play it or keep it.
- **Draw stack (Pesten):** when a 2 or a joker is played on you, stack your own 2 or joker on it, or tap **Take** to draw the lot.
- **Last card! (Pesten):** lights up on your turn when you could play your second-to-last card, and whenever you hold one card without having called it.
- **Catch!:** when someone holds one card without calling it, every other phone flashes a Catch button. The first tap makes them draw two.
- Your phone vibrates whenever you have to draw, and when it becomes your turn.

## Rules

- One standard 52-card deck, two for 6–8 players. The top card of the deck starts the discard pile; a special card turned up goes back into the deck. The player left of the dealer starts.
- Play a card that matches the top card by suit or by rank. You may draw instead (you must when nothing fits); a drawn card that fits may be played at once.
- **Crazy Eights:** 7 cards each with two players, 5 with more. Eights are wild: they fit on anything and you name the next suit. Chosen at the start: draw one card when nothing fits, or keep drawing until one fits.
- **Pesten:** two jokers per deck; 7 cards each with up to four players, 5 with more.
  - **2:** the next player draws two. **Joker** (fits on anything): the next player draws five. Draw cards stack: the player who has to draw may put a 2 or a joker on top instead, and the next player owes the total. Whoever takes the stack draws it all and their turn ends. After a joker anything may be played.
  - **7:** play again (another card, or draw one). **8:** the next player is skipped. **Ace:** play changes direction.
  - **Jack:** wild. It fits on anything except a draw stack, and you name the next suit.
  - **Last card:** with one card left you must call it, before playing your second-to-last card or right after. Until the next player acts, anyone can catch a player who forgot; they draw two.
- When the draw pile runs out, the discard pile (all but the top card) is shuffled into a new one. If nobody can draw or play for a whole round, the hand with the fewest points wins it.
- The first player out of cards wins the round and scores the cards left in the other hands: eights (Crazy Eights) and jokers 50, jacks in Pesten 20, other picture cards 10, aces 1, the rest their number. A final 2 or joker in Pesten still makes the next player draw.
- The first player picks the length: **to 100 points** (rounds continue, the deal passing on) or **one round**.
- Simplifications: Pesten has many house rules; this is one common set. Not used: kings playing again, "no going out on a special card", and jacks on jacks being forbidden. With two players an ace changes nothing and an 8 means you play again.

## Bots

Bots can fill any seat. A bot plays the card that keeps play in the suit it holds most of and sheds high-scoring cards early; it keeps its wilds (eights, jacks, jokers) for when nothing else fits or it is about to go out, and names the suit it holds most of. In Pesten it always stacks a 2 or a joker rather than draw (the cheapest one first), attacks with draw cards and 8s when the next player is down to one or two cards, and only plays a 7 when another card can follow. It usually calls its last card in time (sometimes late, so you can catch it) and catches anyone who forgets. It only sees its own hand and the table.

## Code

| Part | Where |
| --- | --- |
| Rules (Rust → wasm) | [rust/games/crazy-eights](../../../rust/games/crazy-eights/src/lib.rs) |
| TV and phone renderers | [js/games/crazy-eights.js](../../../js/games/crazy-eights.js) |
| Play-through | [tests/e2e/crazy-eights.mjs](../../../tests/e2e/crazy-eights.mjs) |

Refresh the screenshots with `node tests/e2e/crazy-eights.mjs --screenshots`.
