# Catan

**3–4 players.** Settle the island, roll for resources, trade and build. Your cards stay on your phone; the dice roll on the main screen.

| Night | Day |
| --- | --- |
| <img src="tv-night.png" alt="The main screen at night: the island with roads and settlements, the dice, and each player's points and card counts" width="420"> | <img src="tv-day.png" alt="The main screen by day: the island with the current player's legal road spots lit up" width="420"> |

<p>
  <img src="phone-hand.png" alt="A phone showing its resource cards and what it can build" width="200">
  <img src="phone-build.png" alt="A phone picking a road spot on the mini-map" width="200">
  <img src="phone-dice-night.png" alt="A phone in night mode: tap the dice to roll" width="200">
</p>

## On the main screen

The island with its harbours, number tokens, roads, settlements, cities and the robber. The dice tumble in when the current player rolls and the hexes that produce light up. Next to the board: whose turn it is, every player's public points, card count, development cards, knights and road length, who holds the Longest Road and the Largest Army, and a short log. Card types never appear on the main screen, only counts. A 7 and every robbery get a big banner, and the robbed player's row shakes. While a player picks a spot on their phone, the legal spots glow on the main screen.

## On your phone

- **Opening:** pick a corner on the mini-map, then a road next to it. Tap a glowing spot, then confirm.
- **Your turn:** tap the dice to roll (or play a Knight first). Then build from the list (it shows what is ready and what is missing), buy and play development cards, trade with the bank and harbours, or offer a trade to everyone or one player. **End turn** when you are done.
- **Robber:** pick a hex on the mini-map and, if several players are there, whom to rob. With more than 7 cards after a 7, your phone asks which cards to discard.
- **Their turn:** your phone shows what you collected, trade offers made to you (accept or decline), and vibrates when you are robbed or must discard.

## Rules

- The classic 19-hex island: 4 forest, 3 hills, 4 pasture, 4 fields, 3 mountains and the desert, shuffled with their number tokens so no 6 and 8 touch. Nine harbours: four 3:1 and five 2:1, one per resource.
- Opening in snake order (1, 2, 3, 3, 2, 1): a settlement and a road each time. The second settlement collects one card from each hex it touches.
- Every roll pays each settlement 1 and each city 2 cards from matching hexes, except the hex with the robber. If the bank runs short of a resource, nobody gets it unless only one player is owed it.
- A 7: everyone with more than 7 cards discards half (rounded down), then the roller moves the robber and steals one random card from a player next to it.
- Costs: road = wood + brick; settlement = wood + brick + sheep + wheat; city = 2 wheat + 3 ore; development card = sheep + wheat + ore. Settlements keep a corner's distance from each other and must touch your road; each player has 15 roads, 5 settlements and 4 cities.
- Development cards (14 Knights, 2 Road Building, 2 Year of Plenty, 2 Monopoly, 5 Victory Points): one per turn, not on the turn you buy it; a Knight may be played before rolling. Victory Point cards stay hidden and count by themselves.
- Bank trades at 4:1, 3:1 with a generic harbour, 2:1 with that resource's harbour. Players trade any cards on the current player's turn.
- Longest Road (at least 5 in a row; opponents' buildings break a road) and Largest Army (at least 3 knights) are worth 2 points each and change hands only to someone who beats the holder.
- The first player to reach 10 points on their turn wins. A new game starts with the next player.

## Bots

Add bots in the lobby to fill seats, and a bot takes over the seat of anyone who leaves mid-game. A bot (🤖 on the main screen) opens on the corners with the most pips and the widest mix of resources, builds cities first, then settlements, roads towards free corners when it has none, and development cards; it trades with the bank and its harbours only when that completes the build it is saving for. On a 7 it discards what that build needs least and puts the robber on the leader's best hex, never on its own. It plays a Knight when the robber blocks it or to take the Largest Army. It declines trade offers unless it gets more cards than it gives without hurting its next build.

## Code

| Part | Where |
| --- | --- |
| Rules (Rust → wasm) | [rust/games/catan](../../../rust/games/catan/src/lib.rs) |
| TV and phone renderers | [js/games/catan.js](../../../js/games/catan.js) |
| Play-through | [tests/e2e/catan.mjs](../../../tests/e2e/catan.mjs) |
| Bots | [bot.rs](../../../rust/games/catan/src/bot.rs), [tests/e2e/bots-catan.mjs](../../../tests/e2e/bots-catan.mjs) |

Refresh the screenshots with `node tests/e2e/catan.mjs --screenshots`.
