# Baccarat

**1–8 players.** Punto Banco against the bank. Bet on Player, Banker or Tie from your phone; the cards are squeezed open on the main screen.

| Night | Day |
| --- | --- |
| <img src="tv-night.png" alt="The main screen at night: Player wins, both hands with their third cards, every seat's bets and payouts, and the bead road" width="420"> | <img src="tv-day.png" alt="The main screen by day: the same coup with the bets settled" width="420"> |

<p>
  <img src="phone-bet.png" alt="A phone with chips on the Banker and the Tie" width="200">
  <img src="phone-result.png" alt="A phone showing a win and the betting mat for the next coup" width="200">
  <img src="phone-result-night.png" alt="The same phone in night mode" width="200">
</p>

## On the main screen

The table: the shoe with the cards left, the Player and Banker hands, and a seat for everyone with their stack and the chips they have down. When the bets are in, four cards slide out of the shoe face down and are squeezed open one at a time, Player first. The totals appear, a natural or a pair is called out, and third cards are dealt sideways. Then the result banner lands, the winning hand lights up, and each seat's payout rises from its chips. The side panel holds the bead road of the current shoe with the Player / Banker / Tie tally, the shoe gauge with its cut card, and the payout table.

## On your phone

- **Betting:** your phone is your chip rack and betting mat. Pick a chip (5, 25, 100, 500, 1K), then tap Player, Banker, Tie, Player Pair or Banker Pair to put it there. **Clear** takes your chips back, **Pass** sits the coup out, and **Bet** locks your bets in.
- **No more bets:** once someone has locked in, a 15-second countdown runs on the main screen and every phone. When it runs out, chips on your mat are locked in, an empty mat passes, and the coup is dealt.
- **The result:** your phone shows your win or loss once the cards have turned on the main screen, and vibrates when you win. Out of chips? **Rebuy** for 1000.

## Rules

- An 8-deck shoe. A fresh shoe is shuffled, its first card is turned and that many cards are burned (tens and faces burn 10), and the cut card goes in 14–22 cards from the end. When the shoe reaches the cut card it is reshuffled before the next coup, and the bead road starts over.
- Aces count 1, 2–9 their face value, tens and faces 0. A hand counts only the last digit of its total.
- Player and Banker get two cards each. An 8 or 9 on either side is a natural and both stand. Otherwise the Player draws on 0–5 and stands on 6–7. If the Player stood, the Banker draws on 0–5. If the Player drew, the Banker draws on 0–2; on 3 unless the Player's third card is an 8; on 4 against 2–7; on 5 against 4–7; on 6 against 6–7; and stands on 7.
- Closest to 9 wins. Player pays 1:1, Banker 1:1 minus 5% commission (rounded down), Tie 8:1, and Player and Banker bets push on a tie. Player Pair and Banker Pair pay 11:1 when that hand's first two cards have the same rank.
- Everyone starts with 1000 chips. A coup is dealt when every player with chips has locked in or passed (or the countdown runs out), with at least one bet down.

**Bots** bet a modest 3–8% of their stack on the Banker or the Player, now and then a small Tie, and lock in straight away. A broke bot rebuys. A bot that takes over a seat with chips already on the mat locks them in.

## Code

| Part | Where |
| --- | --- |
| Rules (Rust → wasm) | [rust/games/baccarat](../../../rust/games/baccarat/src/lib.rs) |
| TV and phone renderers | [js/games/baccarat.js](../../../js/games/baccarat.js) |
| Play-through | [tests/e2e/baccarat.mjs](../../../tests/e2e/baccarat.mjs) |

Refresh the screenshots with `node tests/e2e/baccarat.mjs --screenshots`.
