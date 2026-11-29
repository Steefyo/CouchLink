# Picture Poker

**1–6 players.** Everyone plays their own five secret cards against the dealer on the main screen. Swap, raise, draw, then watch every hand flip at the showdown.

| Night | Day |
| --- | --- |
| <img src="tv-night.png" alt="The main screen at night: the dealer's hand and three players' hands at the showdown, with ranks and payouts" width="420"> | <img src="tv-day.png" alt="The main screen by day: the same showdown, every hand turned over with its payout" width="420"> |

<p>
  <img src="phone-choose.png" alt="A phone picking cards to swap, with the bet raised to 3" width="200">
  <img src="phone-result.png" alt="A winning phone after the showdown, with the dealer's hand below its own" width="200">
  <img src="phone-result-night.png" alt="A phone in night mode after the showdown" width="200">
</p>

## On the main screen

The dealer's five cards across the top of the felt and a seat for every player below, with their coins, their bet and whether they are still choosing or how many cards they drew. Every hand stays face down until the showdown. Then the dealer's cards turn one by one with its rank, and each player's hand flips in turn with its rank and payout, while winning seats light up and their coins count up. The pay table and the picture order sit beside the table.

## On your phone

- **Between hands:** your coins, bet and win streak. Tap **Deal** to put in 1 coin for the next hand. Out of coins? **New game** starts you again with 10.
- **Choosing:** your five cards, with matching pictures outlined in gold and your current hand named. Tap cards to mark them for swapping, tap **Bet +1** to raise (up to 5), then **Draw**.
- **Showdown:** your result appears when your hand turns over on the main screen, next to the dealer's hand. The phone vibrates on a win, or on a big loss (a bet of 3 or more, or your last coin).

## Rules

- A deck holds 30 cards: five each of six pictures, ranked Star, Crown, Clover, Flower, Mushroom, Cloud (high to low).
- Each hand costs 1 coin. Before drawing you may raise your bet one coin at a time, up to 5. Swap any of your cards once.
- The dealer draws after everyone: it keeps any pair or better and swaps the rest. With nothing, it keeps only its highest card, a Star or a Crown.
- Only matching pictures count: Five of a Kind, Four of a Kind, Full House, Three of a Kind, Two Pair, One Pair, Junk. On the same hand the higher picture of the main group wins, then of the second group. Junk against junk is a tie.
- Beat the dealer and you win bet × multiplier plus your bet back: One Pair ×2, Two Pair ×3, Three of a Kind ×4, Full House ×6, Four of a Kind ×8, Five of a Kind ×16. A tie returns your bet; a loss keeps it. Everyone starts with 10 coins, and a purse holds at most 99.
- With friends: each player plays the dealer on their own, all from one shuffled shoe (one deck per three hands at the table, so a solo game uses exactly the original deck). A hand starts once every player with coins has tapped Deal; a player who is out of coins sits out until they start a new game.

## Bots

Add bots in the lobby to fill seats, and a bot takes over the seat of anyone who leaves or whose phone is gone for a while, so the table never waits on an empty chair: the bot deals in, starts a new game when it is broke, and plays its hand in one go. It keeps any pair or better and swaps the rest; with junk it keeps a lone Star or Crown, like the dealer. It raises on strong hands: to 5 with a Full House or better, 4 with Three of a Kind, 3 with Two Pair and 2 with a pair of Crowns or Stars. A seat that a bot takes over mid-hand keeps any raise already made.

## Code

| Part | Where |
| --- | --- |
| Rules (Rust → wasm) | [rust/games/picture-poker](../../../rust/games/picture-poker/src/lib.rs) |
| TV and phone renderers | [js/games/picture-poker.js](../../../js/games/picture-poker.js) |
| Play-through | [tests/e2e/picture-poker.mjs](../../../tests/e2e/picture-poker.mjs) |
| Play-through with bots | [tests/e2e/bots-picture-poker.mjs](../../../tests/e2e/bots-picture-poker.mjs) |

Refresh the screenshots with `node tests/e2e/picture-poker.mjs --screenshots`.
