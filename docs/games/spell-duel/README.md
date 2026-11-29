# Spell Duel

**2 players.** Pick a deck from one of three schools of magic, summon creatures and cast spells from your phone, and bring your rival from 20 life to 0. Every card is original to CouchLink.

| Night | Day |
| --- | --- |
| <img src="tv-night.png" alt="The main screen at night: both battlefields, life, energy, the last card played and a combat result" width="420"> | <img src="tv-day.png" alt="The main screen by day: both battlefields, life, energy, the last card played and a combat result" width="420"> |

<p>
  <img src="phone-play.png" alt="A phone with a spell picked from the hand, choosing its target" width="200">
  <img src="phone-block.png" alt="A phone choosing blockers during the other player's attack" width="200">
  <img src="phone-play-night.png" alt="The same phone in night mode" width="200">
</p>

## On the main screen

Both battlefields, one above the other, with every creature's current attack and health, keywords, and whether it has just arrived or attacked (tilted). Beside each battlefield: the player's life, energy crystals, cards in hand and in the deck (counts only), their deck's name and their charms. In the middle sits the last card played and who it was aimed at, the result of each combat (who blocked whom, what fell and the damage that got through) and a short log. Big creatures land with a splash, a lethal attack gets its own moment, and the winner is announced at the end.

## On your phone

- **Deck:** tap one of the three decks. Your rival only sees it once the duel starts.
- **Opening hand:** keep your seven cards, or take one free mulligan for seven new ones.
- **Your turn:** tap a card to see it in full, then play it; spells and some creatures ask what to aim at. **Attack…** lets you pick which creatures attack, then **End turn**.
- **Their attack:** tap an attacker, then one of your creatures to block it. The phone shows how much damage you will take. Your phone vibrates when you lose life.

## Rules

- 20 life each and a 30-card deck. Seven cards to start, with one free mulligan. A coin flip decides who starts; the starting player skips the first draw.
- Each turn you gain an energy crystal (up to 10), your energy refills, your creatures get ready, and you draw a card. Then play cards and attack once, in any order, and end the turn.
- **Creatures** stay on the battlefield (7 at most). They can't attack the turn they arrive. **Spells** happen once. **Charms** stay in front of you (4 at most) and help every turn.
- **Combat:** attacking creatures hit the other player. The defender may block each attacker with one creature that didn't attack last turn. Creatures deal damage equal to their attack at the same time; damage wears off at the end of the turn. Attackers can't block on the opponent's next turn.
- **Keywords:** **Swift** can attack the turn it arrives. **Guard**: enemy spells must aim at a Guard while you have one, and it can block flyers. **Flying** can only be blocked by flyers and Guards. **Lifelink** heals you by the damage it deals. **Trample** deals damage beyond what kills its blocker to the player.
- A hand holds at most 10 cards; extra draws burn. You lose at 0 life, or when you have to draw from an empty deck. In a rematch the loser starts.

### The decks

| Deck | School | Style |
| --- | --- | --- |
| Wildfire | Ember | Swift attackers, burn to creatures and faces, a dragon to finish |
| Stormcall | Tide | Flyers, extra cards, sending creatures back to the hand |
| Deep Roots | Grove | Big bodies with Trample, Guards, Lifelink, healing and extra crystals |

Each school has 20 different cards; a deck runs 30 of them. Simplifications compared with the big collectible card games: energy has no colours, there are no instant-speed responses (spells only on your own turn), each attacker can be blocked by one creature, and a Guard protects from spells rather than from attacks.

## Bots

A bot picks a random deck and sends back a hand with too few cheap cards. On its turn it burns for the win when it can; otherwise it scores every card it can afford (removal aims at the biggest threat it can deal with, buffs at its best attacker) and spends its energy on the set that uses the most of it, best card first. It attacks with every creature no blocker can punish, or with everything when that is lethal through any blocks, and holds creatures home when the other side could swing for lethal next turn. When blocking it prefers blocks that kill and survive, then free blocks, then even trades, and chump-blocks only to stay alive.

## Code

| Part | Where |
| --- | --- |
| Rules (Rust → wasm) | [rust/games/spell-duel](../../../rust/games/spell-duel/src/lib.rs) |
| Cards and decks | [rust/games/spell-duel/src/cards.rs](../../../rust/games/spell-duel/src/cards.rs) |
| Bot | [rust/games/spell-duel/src/bot.rs](../../../rust/games/spell-duel/src/bot.rs) |
| TV and phone renderers | [js/games/spell-duel.js](../../../js/games/spell-duel.js) |
| Play-through | [tests/e2e/spell-duel.mjs](../../../tests/e2e/spell-duel.mjs) |

Refresh the screenshots with `node tests/e2e/spell-duel.mjs --screenshots`.
