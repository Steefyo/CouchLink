# Risk

**2 to 6 players.** Conquer the world. Your territory cards stay hidden on your phone, and your phone is your dice.

| Night | Day |
| --- | --- |
| <img src="tv-night.png" alt="The main screen at night: the world map with every army, and a dice battle playing out" width="420"> | <img src="tv-day.png" alt="The main screen by day: the world map with every army, and a dice battle playing out" width="420"> |

<p>
  <img src="phone-attack.png" alt="A phone picking how many dice to attack with" width="200">
  <img src="phone-defend.png" alt="The defender's phone, ready to roll the defence" width="200">
  <img src="phone-cards.png" alt="A phone holding territory cards" width="200">
  <img src="phone-cards-night.png" alt="The same phone in night mode" width="200">
</p>

## On the main screen

The world map: 42 territories in six continents, each marked in its owner's colour with its army count, and the continent bonuses printed beside each continent (a dot shows who holds it). The territory the current player picks on their phone is ringed, and an arrow points at the target. Every dice battle plays out big over the map: the attacker's and defender's dice tumble in, the losing dice fade, the losses appear, and a conquered territory flashes. Eliminations and card trades get a banner. The side panel shows whose turn and which phase it is, the last battle, every player's territories, armies and **how many** cards they hold (never which), the value of the next set, and the latest events.

## On your phone

- **Deploying:** everyone deploys at once. Tap a territory, then **+1**, **+3** or **All**, or **Auto-place the rest**.
- **Reinforcing:** the same, with your income for the turn. Your cards are at the bottom: tap three (or **Pick best set**) and **Trade**. A card showing a territory you own is marked **+2**.
- **Attacking:** a list of your territories that can attack, then their enemy neighbours (both highlighted on the main screen). Choose 1 to 3 dice and **tap to roll**, or **Blitz** to keep rolling until you win or have one army left. Then choose how many armies march in.
- **Defending:** when you are attacked your phone buzzes and becomes your dice: tap **Roll 2 dice** or **Roll 1 die**. If you don't, it rolls the most dice for you after 9 seconds (and the attacker's phone does so after 14, in case yours is asleep).
- **Fortifying:** pick a territory, a connected territory of yours and how many armies, or skip. Either ends your turn.
- Your phone vibrates when your turn starts, when you are attacked, when you lose armies, and longer when you lose a territory.

## Rules

- Territories are dealt out at random with one army each. Players start with 40 (2 players), 35, 30, 25 or 20 (6 players) armies and deploy the rest on their own territories.
- Each turn: **reinforce** with territories ÷ 3 (at least 3) plus every continent you hold entirely (North America 5, South America 2, Europe 5, Africa 3, Asia 7, Australia 2), then **attack**, then **fortify** once.
- Attacking needs at least 2 armies; you roll up to 3 dice but always one fewer than your armies. The defender rolls 1 or 2 dice (no more than their armies). Highest dice are compared in pairs; the defender wins ties. Each lost comparison costs one army.
- Taking a territory: move in at least as many armies as dice you rolled. If you conquered at least one territory during your turn you draw a card at the end of your attacks.
- Cards: 42 territory cards (infantry, cavalry, artillery) and 2 wilds. A set is three alike, one of each, or any two with a wild. Sets are worth 4, 6, 8, 10, 12, 15 armies, then 5 more each time, counted over the whole game. If you own a territory on a traded card you get 2 extra armies there. With 5 or more cards you must trade at the start of your turn.
- Eliminating a player gives you their cards. If that leaves you with 6 or more you trade at once, down to 4 or fewer, and place those armies before attacking on.
- The player who holds all 42 territories wins. A rematch deals a new map, and the next player starts.

Differences from the original: deployment is simultaneous instead of one army at a time in turn, and a 2-player game has no neutral armies (each player starts with 40).

## Bots

Add bots in the lobby to fill seats, and a bot takes over the seat of anyone who leaves mid-game. A bot (🤖 on the main screen) deploys on the borders of the continent it is closest to holding, trades in card sets as soon as it has one, attacks only with clearly more armies than the defender (finishing continents and weak players first), moves enough armies into a conquest to keep pushing, and fortifies by moving interior armies to its most threatened border. When attacked it rolls the most defence dice allowed straight away.

## Code

| Part | Where |
| --- | --- |
| Rules (Rust → wasm) | [rust/games/risk](../../../rust/games/risk/src/lib.rs) |
| TV and phone renderers | [js/games/risk.js](../../../js/games/risk.js) |
| Play-through | [tests/e2e/risk.mjs](../../../tests/e2e/risk.mjs) |
| Bots | [bot.rs](../../../rust/games/risk/src/bot.rs), [tests/e2e/bots-risk.mjs](../../../tests/e2e/bots-risk.mjs) |

Refresh the screenshots with `node tests/e2e/risk.mjs --screenshots`.
