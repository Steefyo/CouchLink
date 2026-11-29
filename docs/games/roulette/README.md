# Roulette

**1–8 players.** Everyone bets at once from their phone. The wheel spins on the main screen, the ball drops into a pocket and the winning chips pay out.

| Night | Day |
| --- | --- |
| <img src="tv-night.png" alt="The main screen at night: the wheel with the ball on 9, and the felt with the winning chips paid out" width="420"> | <img src="tv-day.png" alt="The main screen by day: the same spin, the winning number lit up on the felt" width="420"> |

<p>
  <img src="phone-bets.png" alt="A phone's betting mat with chips on 17, the 17/20 split and red" width="200">
  <img src="phone-result.png" alt="A phone after a spin, showing what it won" width="200">
  <img src="phone-result-night.png" alt="A winning phone in night mode" width="200">
</p>

## On the main screen

The wheel on the left with the recent numbers below it, and the felt on the right with everyone's chips in their own colour, plus a seat for every player with their chips and whether they are betting, ready or sitting out. When the last player is ready the wheel turns, the ball rolls the other way, drops and bounces into a pocket. Then the number lights up on the felt, along with every outside box it wins; winning stacks grow and show what they paid, losing chips fade, and the banner names the biggest winners.

## On your phone

- **Betting:** pick a chip (5, 25, 100, 500 or 1k) and tap the felt to stack it. The mat stands upright, one finger-wide number per cell, with the dozens down the left, the even-money boxes down the right and the columns at the bottom. Switch between **Number**, **Split**, **Street**, **Corner** and **Six line**: a split or corner takes two taps (the first number, then a glowing neighbour), a street one tap on its row. Trios and the first four start from the zero.
- **Undo**, **Clear** and **Repeat** (last spin's bets), then **Ready**, or **Pass this spin**. Changed your mind? **Change my bets** until the wheel spins.
- **The spin:** bets lock while the ball rolls. When it lands your phone shows the number and what you won, and vibrates if a bet hit. Out of chips? **Rebuy** for another 1000.

## Rules

- A European single-zero wheel: 0–36, the zero green.
- Inside bets: straight up 35:1, split 17:1, street 11:1 (also the trios 0-1-2 and 0-2-3), corner 8:1 (also the first four 0-1-2-3), six line 5:1.
- Outside bets: dozens and columns 2:1; red or black, odd or even, 1–18 or 19–36 1:1.
- Zero loses every outside bet, with **la partage**: even-money bets get half their stake back (rounded down).
- Everyone starts with 1000 chips. Chips leave your stack when you put them down; a winning bet returns its stake plus the payout. Any amount up to your stack is allowed.
- With friends: everyone bets at the same time. The ball goes in once every player with chips has tapped Ready or passed, then the next round opens at once. A player with no chips and nothing on the felt sits out until they rebuy.

## Bots

Add bots in the lobby to fill seats, and a bot takes over the seat of anyone who leaves or whose phone is gone for a while, so the wheel never waits on an empty chair. A bot stakes about a tenth of its chips a spin over one to four bets, mostly colours, odd/even, halves, dozens and columns with its bigger chips, and now and then a straight up, split, corner or line with a small one. Then it taps Ready. It sits a spin out once in a while, goes all in on a colour with its last few chips, and rebuys when broke.

## Code

| Part | Where |
| --- | --- |
| Rules (Rust → wasm) | [rust/games/roulette](../../../rust/games/roulette/src/lib.rs) |
| TV and phone renderers | [js/games/roulette.js](../../../js/games/roulette.js) |
| Play-through, with a bots table | [tests/e2e/roulette.mjs](../../../tests/e2e/roulette.mjs) |

Refresh the screenshots with `node tests/e2e/roulette.mjs --screenshots`.
