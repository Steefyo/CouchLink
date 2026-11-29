# Yahtzee

**1–8 players.** Your phone is the dice cup: roll, hold the dice you like, roll again, then pick a box. The dice tumble and land big on the main screen.

| Night | Day |
| --- | --- |
| <img src="tv-night.png" alt="The main screen at night: the current dice with three held, and every player's scorecard with the possible scores" width="420"> | <img src="tv-day.png" alt="The main screen by day: the same moment on the green felt, with the scorecard beside it" width="420"> |

<p>
  <img src="phone-score.png" alt="A phone on its second roll: held dice ringed, the roll button and a scorecard with a box picked" width="200">
  <img src="phone-wait.png" alt="A phone waiting while another player rolls" width="200">
  <img src="phone-score-night.png" alt="The rolling phone in night mode" width="200">
</p>

## On the main screen

A felt table with the current player's five dice, big, the held ones ringed in their colour, and three dots for the rolls used. Thrown dice tumble while held ones stay put. Beside it, the full scorecard of every player: upper section with its subtotal towards 63 and the bonus, lower section, Yahtzee bonuses and totals. The current player's column is lit, and its open boxes show what the dice would score, with the best one filled in. A Yahtzee gets a fanfare with confetti, a large straight its own banner, and the upper bonus and every +100 Yahtzee bonus a flash of their own. At the end, the final standings replace the dice.

## On your phone

- **Your turn:** tap the dice cup to roll (or shake the phone where the browser allows it without asking). The dice tumble in step with the main screen. Tap dice to hold or release them, then roll again, up to three rolls.
- **Scoring:** your scorecard is two columns of boxes, each showing what the dice would score. The box a good player would pick is outlined. Tap one, then **Score** (or **Scratch … for 0**).
- **Their turn:** the other player's dice and holds, and your own scorecard with your total. Your phone buzzes when your turn starts, with a long fanfare buzz for your Yahtzee or large straight and the bonuses.
- **Game over:** your place and total, and **Rematch** on any phone.

## Rules

- 13 rounds. On your turn roll five dice up to three times, holding any of them between rolls, then score them in one empty box. A box that does not fit scores 0 (a scratch); every box is filled exactly once.
- Upper section: ones to sixes, the sum of that face. 63 or more in the upper section earns a 35-point bonus.
- Lower section: three of a kind and four of a kind (the sum of all dice), full house 25, small straight (four in a row) 30, large straight (five in a row) 40, Yahtzee (five of a kind) 50, chance (the sum of all dice).
- Every further Yahtzee after a 50 in the Yahtzee box earns +100. Joker rules apply to any Yahtzee once the Yahtzee box is filled (with 50 or 0): it must go in the matching upper box if that is open; otherwise in any open lower box at full value (full house 25, straights 30 and 40); and only when the lower section is full, as a 0 in an open upper box.
- Highest total wins; ties share the win. In a rematch the next player starts.

## Bots

Bot seats look ahead exactly over the rolls left: for every way of holding the dice they work out the expected value of the best box at the end of the turn, and hold toward the best. Each box is valued by how much the dice beat its usual worth over a game, with a push towards the upper bonus and a penalty for scratching the Yahtzee, so bots scratch where it hurts least. They average about 235 points a game. One step at a time on the main screen: roll, set the holds, roll, score.

## Code

| Part | Where |
| --- | --- |
| Rules (Rust → wasm) | [rust/games/yahtzee](../../../rust/games/yahtzee/src/lib.rs) |
| TV and phone renderers | [js/games/yahtzee.js](../../../js/games/yahtzee.js) |
| Play-through | [tests/e2e/yahtzee.mjs](../../../tests/e2e/yahtzee.mjs) |

Refresh the screenshots with `node tests/e2e/yahtzee.mjs --screenshots`.
