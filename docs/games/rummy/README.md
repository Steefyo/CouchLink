# Rummy

**2–6 players.** Draw, meld sets and runs, lay off on the table and be the first to empty your hand. Two players can play Gin Rummy instead: knock low, go gin, and watch out for the undercut.

| Night | Day |
| --- | --- |
| <img src="tv-night.png" alt="The main screen at night: a Gin Rummy knock with the knocker's melds and deadwood" width="420"> | <img src="tv-day.png" alt="The main screen by day: melds on the table, the stock and the discard pile" width="420"> |

<p>
  <img src="phone-hand.png" alt="A phone with its best melds underlined in colour and a card selected" width="200">
  <img src="phone-result.png" alt="A phone after a Gin Rummy hand" width="200">
  <img src="phone-layoff-night.png" alt="The defender's phone at night, laying off on the knocker's melds" width="200">
</p>

## On the main screen

Everyone's seat with the number of cards they hold and their score, the stock with its count, and the top of the discard pile. The melds on the table are laid out in rows, each tagged with the colour of the player who put it down, and new cards slide in as they are melded or laid off. In Gin Rummy the melds only appear when someone knocks, together with the knocker's deadwood. Big melds, going out, knocks, gin and undercuts flash up in the middle; at the end of a hand every remaining hand is revealed with its points next to the race to the target.

## On your phone

- **Start:** the first player picks Rummy (to 100, to 250 or one hand) or, with two players, Gin Rummy (to 100 or one hand).
- **Your hand:** sort it by suit or by rank. The melds that leave you the least deadwood are underlined in colour, and your deadwood is counted for you.
- **Your turn:** draw from the stock or take the discard. Then tap cards to select them: tap a suggested meld (or select three or more cards and tap **Meld**), select one card and tap **Lay off** or a lit meld on the table, and select one card to **Discard**. In Gin Rummy select a card and tap **Knock** (or **Gin!**) when the cards you keep allow it.
- **Defending a knock:** select a card and lay it off on the knocker's melds, then tap **Done**.
- Your phone vibrates when it is your turn, when someone knocks against you, and when you lose a hand.

## Rules

**Rummy**
- One 52-card deck, two for 5–6 players. 10 cards each with 2 players, 7 with 3–4, 6 with 5–6. One card starts the discard pile; the rest is the stock.
- On your turn draw from the stock or take the top discard. Then you may meld sets (3 or 4 cards of one rank in different suits) and runs (3 or more in sequence in one suit) and lay off single cards on any meld on the table. End by discarding; a card just taken from the pile can't go straight back.
- The ace is low (A-2-3) or high (Q-K-A) in a run, never both (no K-A-2).
- The first player with no cards left, by melding, laying off or a last discard, wins the hand and scores the cards left in the other hands: aces 1, number cards their value, J Q K 10. The game runs to the chosen target.
- When the stock runs out, the discard pile below its top card is turned over, unshuffled, as the new stock. After the third time (or with nothing to turn over) the hand ends without a score.

**Gin Rummy**
- Two players, 10 cards each. Draw from the stock or take the discard, then discard.
- Knock instead of a plain discard when the 10 cards you keep leave 10 points of deadwood or less. Your cards are arranged into the melds that leave the least deadwood. With no deadwood it is gin: 25 points plus the defender's deadwood.
- After a knock (not gin) the defender may lay off on the knocker's melds. Knocker lower: the knocker scores the difference. Defender equal or lower: an undercut, the defender scores the difference plus 25.
- When only two cards are left in the stock after a discard, the hand is void. First to 100 wins.

Simplifications: no "rummy" bonus for going out in one turn; in Gin Rummy no upcard ritual on the first turn (the first player simply draws or takes it), no big gin, and no game, box or shutout bonuses.

## Bots

Bots keep the cards that build toward sets and runs: they take the discard only when it completes a meld (and lowers their deadwood) or, in Rummy, fits a meld on the table. They meld and lay off whenever they can, and discard the card that leaves the least deadwood, preferring high cards with no partner. In Gin Rummy they go gin when they can and knock with 6 or less deadwood, or with 10 or less once the stock runs low. As the defender they lay off every card that lowers their deadwood.

## Code

| Part | Where |
| --- | --- |
| Rules (Rust → wasm) | [rust/games/rummy](../../../rust/games/rummy/src/lib.rs) |
| TV and phone renderers | [js/games/rummy.js](../../../js/games/rummy.js) |
| Play-through | [tests/e2e/rummy.mjs](../../../tests/e2e/rummy.mjs) |

Refresh the screenshots with `node tests/e2e/rummy.mjs --screenshots`.
