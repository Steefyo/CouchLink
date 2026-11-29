# Liar's Dice

**2–8 players.** Five secret dice under your cup, on your phone. Bid on what's under everyone's cups, or call the liar, and watch the cups lift on the main screen.

| Night | Day |
| --- | --- |
| <img src="tv-night.png" alt="The main screen at night: every cup lifted after a Liar! call, the matching dice lit up and the verdict" width="420"> | <img src="tv-day.png" alt="The main screen by day: the same reveal, the count reached and who loses a die" width="420"> |

<p>
  <img src="phone-bid.png" alt="A phone on its turn: its five dice, the bid steppers, Bid, Liar! and Spot on" width="200">
  <img src="phone-roll.png" alt="A phone rolling its cup, with the Spot on house rule switch" width="200">
  <img src="phone-bid-night.png" alt="The same turn in night mode" width="200">
</p>

## On the main screen

A cup for every player, showing how many dice it hides but never their faces, with the player whose turn it is outlined. The current bid sits big in the middle with the number of dice in play, and the round's bidding history runs down the side. When someone calls **Liar!** or **Spot on**, the cups lift one by one: the dice that count towards the bid light up, a counter adds them up against the bid, and then the verdict lands, with the loser's seat shaking as a die drops off. The reveal stays up while everyone rolls for the next round.

## On your phone

- **Rolling:** tap the cup, or shake the phone, to roll your dice for the round. Before the first round anyone can switch the **Spot on** house rule on or off.
- **Your dice:** they stay under a cup; hold it to peek, or tap **Keep the cup lifted**. Dice that count towards the current bid are outlined.
- **Your turn:** pick a face and step the quantity (it starts at the smallest legal raise), then **Bid**, or call **Liar!** or **Spot on!** on the bid before yours.
- **After a challenge:** the phone shows the verdict once the main screen gets there, and vibrates if you lost a die.

## Rules

- Everyone starts with five dice and rolls them in secret each round. A bid says "at least this many dice of this face" across all the dice in play.
- Ones are wild: they count towards every other face. A bid on ones counts only ones.
- Each bid must raise the last one: a higher quantity, or the same quantity of a higher face. To bid ones you may halve the quantity, rounded up (5 fives → 3 ones); to leave ones you must more than double it (3 ones → 7 of any face). Nobody opens a round on ones, and no bid may exceed the dice in play.
- **Liar!**: if there are at least as many as bid, the caller loses a die, otherwise the bidder does. **Spot on** (house rule, on by default): exactly right and the caller wins a die back (up to five), otherwise the caller loses one.
- Whoever lost or won a die opens the next round. A player with no dice is out; the last player with dice wins. In a rematch the winner opens.

**Bots** can fill empty seats from the lobby and take over for players who leave. A bot rolls straight away and bids on probabilities: it knows its own dice, assumes each other die matches a face with chance 1/3 (1/6 for ones), and assumes anyone who bid a face holds one. It raises with the bid most likely to be true, calls Liar! when a challenge is more likely to win than its best raise, calls Spot on when the exact count is likely, and bluffs now and then.

## Code

| Part | Where |
| --- | --- |
| Rules (Rust → wasm) | [rust/games/liars-dice](../../../rust/games/liars-dice/src/lib.rs) |
| TV and phone renderers | [js/games/liars-dice.js](../../../js/games/liars-dice.js) |
| Play-through | [tests/e2e/liars-dice.mjs](../../../tests/e2e/liars-dice.mjs) |

Refresh the screenshots with `node tests/e2e/liars-dice.mjs --screenshots`.
