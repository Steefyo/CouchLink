# UNO

**2–8 players.** Match colours and numbers from the hand on your phone, hit the next player with a +2 or a +4, and don't forget to shout UNO.

| Night | Day |
| --- | --- |
| <img src="tv-night.png" alt="The TV at night: a player is caught without calling UNO" width="420"> | <img src="tv-day.png" alt="The TV by day: the discard pile, the colour in play and everyone's card count" width="420"> |

<p>
  <img src="phone-hand.png" alt="A phone on its turn, with the playable cards lit" width="200">
  <img src="phone-catch.png" alt="A phone flashing the Catch button" width="200">
  <img src="phone-hand-night.png" alt="A phone in night mode, waiting for its turn" width="200">
</p>

## On the TV

Every player along the top with their card count, a little fan of card backs and an UNO badge once they have called it; the player whose turn it is is outlined. In the middle, the draw pile and the discard pile glowing in the colour in play, inside a ring of arrows that turns with the direction of play. Beside them: the colour, the last card played, who is up and the last few things that happened. The big moments play out in the middle: a +2 or +4 landing (the victim's seat shakes and shows the cards drawn), a skip, a reverse spinning the ring the other way, UNO calls, catches, challenges, and the winning card with every other hand turned over for the scoring.

## On your phone

- **Your turn:** the top card and what fits ("Play a red or a 7"). Playable cards are lit and raised; tap one to play it. A wild asks for the colour. **Draw** takes one card; if it fits you can play it or keep it.
- **UNO!:** lights up on your turn when you could play your second-to-last card, and whenever you hold one card without having called it. Call it before or right after you play.
- **Catch!:** when someone holds one card without calling UNO, every other phone flashes a Catch button. The first tap makes them draw two.
- **Wild Draw Four:** if one is played on you, choose **Draw 4** or **Challenge**.
- Your phone vibrates whenever you have to draw, and when it becomes your turn.

## Rules

- A standard 108-card deck: in each of red, yellow, green and blue one 0, two each of 1–9, Skip, Reverse and Draw Two; plus four Wild and four Wild Draw Four. Seven cards each; the top card of the deck starts the discard pile.
- Play a card that matches the top card by colour, number or symbol, or a Wild. You may draw one card instead (you must when nothing fits); a drawn card that fits may be played at once.
- **Skip:** the next player misses their turn. **Reverse:** play changes direction; with two players it acts as a Skip. **Draw Two:** the next player draws two and misses their turn. **Wild:** choose the colour.
- **Wild Draw Four:** choose the colour; the next player draws four and misses their turn. It is only allowed when you hold no card of the colour in play, so the next player may challenge: a bluffer draws the four instead (and the challenger plays on), an honest player makes the challenger draw six and miss their turn.
- **UNO:** call it with one card left. Anyone can catch a player who forgot, until the next player acts; the forgetful player draws two.
- When the draw pile runs out, the discard pile (all but the top card) is shuffled into a new one.
- The first player out of cards wins the round and scores the cards left in the other hands: numbers at face value, Skip / Reverse / Draw Two 20, Wilds 50. A final Draw Two or Draw Four still makes the next player draw.
- The first player picks the length on their phone: **to 500 points** (rounds continue, the deal passing on, until someone reaches 500) or **one round**.
- Simplifications: no stacking of Draw cards (as in the official rules), and a Wild turned up as the first card goes back into the deck. The first card otherwise counts as if the dealer had played it.

## Bots

Bots can fill any seat. A bot plays the card that keeps play in the colour it holds most of and sheds high-scoring cards early; it saves its wilds for when nothing else fits, and turns on Skips, Reverses and Draw cards when the next player is down to one or two cards. It never bluffs a Wild Draw Four, challenges one now and then, picks the colour it holds most of after a wild, usually calls UNO in time (sometimes late, so you can catch it) and catches anyone who forgets. It only sees its own hand and the table.

## Code

| Part | Where |
| --- | --- |
| Rules (Rust → wasm) | [rust/games/uno](../../../rust/games/uno/src/lib.rs) |
| TV and phone renderers | [js/games/uno.js](../../../js/games/uno.js) |
| Play-through | [tests/e2e/uno.mjs](../../../tests/e2e/uno.mjs) |

Refresh the screenshots with `node tests/e2e/uno.mjs --screenshots`.
