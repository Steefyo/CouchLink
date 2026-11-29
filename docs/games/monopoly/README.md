# Monopoly

**2–6 players.** Your phone is the dice and your wallet. Tap to roll, and the roll plays out on the main screen square by square. Buy, build, bid and deal from your phone.

| Night | Day |
| --- | --- |
| <img src="tv-night.png" alt="The main screen at night: the board mid-roll, with the dice, tokens and everyone's cash" width="420"> | <img src="tv-day.png" alt="The main screen by day: the board with owned deeds, the deed in play and the latest moves" width="420"> |

<p>
  <img src="phone-buy.png" alt="A phone deciding whether to buy a deed" width="200">
  <img src="phone-offer.png" alt="A phone with a private trade offer" width="200">
  <img src="phone-roll-night.png" alt="A phone ready to roll, in night mode" width="200">
</p>

## On the main screen

The classic board with every deed, owner strip, house and hotel, and the tokens. When someone rolls, the dice tumble in the middle of the board and the token hops square by square. Chance and Community Chest cards flip over in the middle, and big moments get a banner: paying rent (a big one shakes), going to jail, auction results with every sealed bid revealed, deals, and bankruptcy. Beside the board: everyone's cash, deeds and jail status, the deed in play with its rents, and the latest moves. Sealed bids and the terms of a trade never appear on the main screen; it only says who is negotiating.

## On your phone

- **Your turn:** a big dice button. Tap to roll; the phone shows "Watch the main screen" while the roll plays out, then the decision it leads to. In jail you can roll for doubles, pay $50 or use a Get Out of Jail Free card.
- **Buying:** the deed card with its rents, then **Buy** or **Auction**.
- **Auctions:** everyone bids at once in secret on their own phone; the highest bid wins.
- **Your deeds:** tap one to build a house or hotel, sell a building, mortgage or lift a mortgage.
- **Trading:** on your turn, pick a player, the deeds and cash on each side, and send a private offer. Only the two of you see it.
- **Debts:** when you can't pay, sell and mortgage (or let the phone do it in one tap), or declare bankruptcy.
- Your phone vibrates when it's your turn, when an offer arrives, and on big moments: paying big rent, going to jail, going bankrupt.

## Rules

- The classic Atlantic City board and prices. Everyone starts with $1,500 and collects $200 for passing GO.
- Landing on an unowned deed: buy it at its price, or it goes to a sealed-bid auction among all players (ties go to the first bidder from the current player; no bids leaves it with the bank).
- Rent doubles on unimproved lots of a full colour set. Railroads $25/$50/$100/$200 by how many the owner has; utilities 4× the dice, or 10× with both. Mortgaged deeds charge no rent.
- Houses and hotels: only on a full, unmortgaged set, built and sold evenly, at the printed price (sold back at half). The bank has 32 houses and 12 hotels.
- Mortgages pay half the price; lifting one costs that plus 10%. A set with buildings can't be mortgaged or traded.
- Doubles roll again; three doubles in a row go to jail. In jail: roll for doubles (up to three tries, then pay $50 and move), pay $50 first, or use a card.
- The 16 classic Chance and 16 Community Chest cards, shuffled, with Get Out of Jail Free cards kept until used. Income Tax $200, Luxury Tax $100. Free Parking is just a rest.
- Can't pay? Raise the cash or go bankrupt. Bankrupt to a player: they get your cash, deeds (still mortgaged) and cards, and your buildings are sold to the bank for them. Bankrupt to the bank: your deeds return to the bank unmortgaged.
- The last player standing wins. **New game** starts a fresh one with the next player going first.

## Bots

Add bots in the lobby to fill seats, and a bot takes over the seat of anyone who leaves mid-game. A bot (🤖 on the main screen) rolls, buys when its cash stays above a reserve for rent (more freely early on, and always when a deed completes or blocks a set), bids in auctions up to what a deed is worth to it, builds evenly on its full sets, pays bail early in the game and sits in jail late, and settles debts by mortgaging loose deeds, then selling houses from its cheapest set, going bankrupt only when nothing is left. Once a turn it may offer cash for the one deed missing from a set. Offers made to it are accepted only when clearly in its favour.

## Code

| Part | Where |
| --- | --- |
| Rules (Rust → wasm) | [rust/games/monopoly](../../../rust/games/monopoly/src/lib.rs) |
| TV and phone renderers | [js/games/monopoly.js](../../../js/games/monopoly.js) |
| Play-through | [tests/e2e/monopoly.mjs](../../../tests/e2e/monopoly.mjs) |
| Bots | [bot.rs](../../../rust/games/monopoly/src/bot.rs), [tests/e2e/bots-monopoly.mjs](../../../tests/e2e/bots-monopoly.mjs) |

Refresh the screenshots with `node tests/e2e/monopoly.mjs --screenshots`.
