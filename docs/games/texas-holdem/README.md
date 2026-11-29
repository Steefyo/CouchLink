# Texas Hold'em

**2–8 players.** No-limit poker. Your two secret cards and your chips live on your phone; the flop, the pots and every stack are on the main screen.

| Night | Day |
| --- | --- |
| <img src="tv-night.png" alt="The main screen at night: an all-in showdown with both hands turned over, the board run out and the pot going to the winner" width="420"> | <img src="tv-day.png" alt="The main screen by day: the same showdown on the felt" width="420"> |

<p>
  <img src="phone-raise.png" alt="A phone sizing a pot-sized raise with the slider and quick buttons" width="200">
  <img src="phone-turn.png" alt="A phone peeking at its two hole cards on its turn" width="200">
  <img src="phone-result-night.png" alt="A phone in night mode after the showdown" width="200">
</p>

## On the main screen

An oval felt with a seat for every player: name, stack, what they did last (call, raise, fold, all-in), the dealer button and the blinds, and two face-down cards while they are in the hand. Bets sit in front of each seat; the community cards, the pot and any side pots sit in the middle, with whose turn it is and how much they need to call. Folded players fade out and the seat to act glows. The flop, turn and river slide in and turn over. At the showdown the remaining hands flip one by one with their names; after an all-in the board then runs out street by street, slowly. The winning cards light up, the pot slides to the winner and their stack counts up. The blinds and when they next go up are in the corner.

## On your phone

- **Your cards:** two cards, face down. Hold them to peek, with your best hand named; let go and they turn back over. The board is repeated below them.
- **Your turn:** the phone buzzes and shows the price to call. **Fold**, **Check** or **Call**, or set a bet with the slider, the − / + steppers (one big blind each) or the quick buttons (Min, ½ pot, Pot, All-in) and tap **Bet** / **Raise to**.
- **After the hand:** the result appears once the main screen has played the showdown; a win buzzes the phone. Tap **Next hand** to be dealt in. When the game is over, **Rematch** starts everyone again at 1,000.

## Rules

- Everyone starts with 1,000 chips. The button moves one seat to the left every hand; the next two players post the small and the big blind. Heads-up, the button posts the small blind and acts first before the flop and last after it. Blinds start at 10 / 20 and go up every 10 hands.
- Four betting rounds: before the flop (two cards each), after the flop (three community cards), the turn and the river (one each). Fold, check, call, bet or raise; no limit. A bet or raise must be at least the big blind or the size of the last raise. Going all-in for less is always allowed, but it does not reopen the betting for players who already acted. A bet nobody calls goes back to its owner.
- All-in players can only win what they matched from each opponent: the rest forms side pots. Once no more betting is possible the rest of the board is dealt straight away.
- At the showdown every hand still in is shown, and the best five of the seven cards wins: straight flush, four of a kind, full house, flush, straight, three of a kind, two pair, pair, high card, with kickers breaking ties (A-2-3-4-5 is the lowest straight). Equal hands split the pot; an odd chip goes to the first winner left of the button.
- A player with no chips is out. The last player with chips wins.

## Bots

Bots fill empty seats or take over from players who leave. A bot only knows its own cards and the board: it deals out random boards and random hands for the players still in to estimate how often it wins, counting a player who bet or raised as stronger than random. It raises its strong hands (about 3 big blinds before the flop, half to most of the pot after), calls when the price beats its odds, checks or folds the rest, and puts in a big part of its stack only with a big hand. Now and then it bluffs.

## Code

| Part | Where |
| --- | --- |
| Rules (Rust → wasm) | [rust/games/texas-holdem](../../../rust/games/texas-holdem/src/lib.rs) |
| TV and phone renderers | [js/games/texas-holdem.js](../../../js/games/texas-holdem.js) |
| Play-through | [tests/e2e/texas-holdem.mjs](../../../tests/e2e/texas-holdem.mjs) |

Refresh the screenshots with `node tests/e2e/texas-holdem.mjs --screenshots`.
