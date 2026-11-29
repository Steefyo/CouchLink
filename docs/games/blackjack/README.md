# Blackjack

**1–7 players.** Everyone plays against the dealer on the main screen. Bet with chips on your phone, then hit, stand, double or split.

| Night | Day |
| --- | --- |
| <img src="tv-night.png" alt="The main screen at night: the dealer's up card and hole card above every player's face-up hand" width="420"> | <img src="tv-day.png" alt="The main screen by day: the dealer's up card and hole card above every player's face-up hand" width="420"> |

<p>
  <img src="phone-bet.png" alt="A phone placing a bet with chip buttons" width="200">
  <img src="phone-play.png" alt="A phone on its turn: Hit, Stand, Double, Split and Surrender" width="200">
  <img src="phone-result-night.png" alt="A phone in night mode showing the result of the hand" width="200">
</p>

## On the main screen

The dealer at the top with the up card and a face-down hole card, and every seat along the rail with its cards, total, bet and chips. Like a real table all players' hands are face up. The seat to act is outlined in gold and the banner names it, with the hand total against the dealer's up card. When the last player is done the dealer turns the hole card over slowly, draws, and the results pop up on every hand at once. A small shoe gauge shows how far the shoe has gone and where the cut card sits.

## On your phone

- **Betting:** tap chips (10, 50, 100, 250) to build your bet, then **Deal**. Your last bet stays up, so the next hand is one tap. Out of chips? **New game** buys you back in.
- **Insurance:** with an ace showing, choose **Insure** (half your bet) or **No thanks**.
- **Your turn:** your cards and total against the dealer's up card, with **Hit**, **Stand**, **Double**, **Split** and **Surrender**, and what basic strategy would do. The phone buzzes when it is your turn.
- **Results:** shown on every phone the moment the dealer is done; your phone vibrates on a blackjack and on a bust.

## Rules

- A six-deck shoe with a cut card 60–90 cards from the end; once it comes out, the shoe is reshuffled before the next deal.
- Everyone starts with $1,000. Bets are $10–$500. The cards go out once every player with chips has tapped Deal.
- Blackjack pays 3 to 2. With an ace or a ten showing the dealer peeks for blackjack, and with an ace players may first take insurance, which pays 2 to 1.
- Players act in seat order. Double on any first two cards (one more card). Split equal values up to four hands, double after a split allowed; split aces get one card each and can't be split again, and 21 after a split is not a blackjack. Surrender the first two cards of an unsplit hand for half the bet back.
- The dealer stands on all 17s, soft 17 included.

## Bots

Bots bet $10–$50 (twice that with a big stack), never take insurance, and play basic strategy for a six-deck shoe with the dealer standing on soft 17: they split, double and surrender where the chart says to. They fill empty seats from the lobby and take over the seats of players who leave.

## Code

| Part | Where |
| --- | --- |
| Rules (Rust → wasm) | [rust/games/blackjack](../../../rust/games/blackjack/src/lib.rs) |
| TV and phone renderers | [js/games/blackjack.js](../../../js/games/blackjack.js) |
| Play-through | [tests/e2e/blackjack.mjs](../../../tests/e2e/blackjack.mjs) |

Refresh the screenshots with `node tests/e2e/blackjack.mjs --screenshots`.
