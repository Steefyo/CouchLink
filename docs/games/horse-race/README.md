# Horse Race

**2–8 players.** The classic dice betting game. Eleven horses, 2 to 12, race on lanes as long as the dice odds. Your tickets stay secret on your phone, and your phone is the dice.

| Night | Day |
| --- | --- |
| <img src="tv-night.png" alt="The main screen at night: the racetrack with four scratched horses, the others spread along their lanes, the pot and every player's chips" width="420"> | <img src="tv-day.png" alt="The main screen by day: the same race in progress" width="420"> |

<p>
  <img src="phone-roll.png" alt="A phone whose turn it is: two dice to tap, chips, the pot and the player's secret tickets" width="200">
  <img src="phone-tickets.png" alt="A phone waiting: its tickets grouped by horse, with each horse's progress" width="200">
  <img src="phone-tickets-night.png" alt="The same phone in night mode" width="200">
</p>

## On the main screen

The racetrack: eleven lanes from a starting stall, each with as many steps as its horse is likely to be rolled (17 for the 7, 3 for the 2 and the 12) and a chequered finish at its end. The side panel shows the dice and what just happened, the pot, the four scratch slots with their penalties, and every player's chips and ticket count (never the tickets themselves). When a roll comes in, the dice tumble, then a horse gallops one step, gets scratched with its penalty tag, or coins fly from the roller into the pot. When the fourth horse is scratched, the race is off. The winning horse brings a camera flash and a photo-finish card with the payouts, and coins fly back to the winners. After the last race, the final standings.

## On your phone

- **Options (first player):** 3, 5 or 10 races, then **Start**. Everyone else sees the choice and a short summary of the rules.
- **Your turn:** tap the two big dice (or the Roll button). They tumble until the main screen's dice land.
- **Always:** your chips, the pot, the race number, the scratched horses with their penalties, and your secret tickets grouped by horse, each with how far that horse still has to go. Tickets of scratched horses are shown crossed out.
- **Buzzes:** a short buzz on your turn, one when you pay a penalty, and a long buzz with a fanfare when your horse wins.
- **Between races:** how much you won, and **Next race** on any phone. **Game over:** **Rematch** on any phone, or **Change options** on the first player's phone.

## Rules

Horse Race (also known as Pay Me) has many house variants. CouchLink plays this one:

- Horses 2 to 12 need 3, 6, 8, 11, 14, 17, 14, 11, 8, 6 and 3 steps to finish.
- Everyone starts with 20 chips.
- **Tickets:** at the start of each race the 44 cards from 2 to Queen of a standard deck are shuffled and all dealt out, starting with that race's first roller, so some players may hold one more. The card's rank is the horse: 2 to 10, Jack = 11, Queen = 12. Each horse has four tickets.
- **Scratching:** players take turns rolling two dice. The first four different totals scratch those horses, with penalties of 1, 2, 3 and 4 chips in the order they were scratched. Rolling a horse that is already scratched costs the roller its penalty, paid into the pot.
- **They're off:** once the fourth horse is scratched, tickets of scratched horses are worthless and go back to the deck. (Some house rules also make those tickets pay their penalty; with 20 chips each that can empty a purse before the race starts, so CouchLink leaves it out.)
- **Racing:** turns continue in order. Each roll moves that horse one step, or, if it is scratched, the roller pays its penalty into the pot.
- **Winning a race:** the first horse to reach the end of its lane wins. The pot is split into four equal shares, one for each ticket of that horse. Chips that don't divide by four stay in the pot for the next race.
- **Broke:** you never pay more than you have. A player with no chips pays nothing and keeps playing their tickets.
- Each new race starts with the next player. After the last race, the player with the most chips wins; a tie shares the win. A rematch starts again at 20 chips each.

## Bots

Add bots in the lobby to fill seats, and a bot takes over the seat of anyone who leaves. There are no choices to make in Horse Race, so a bot simply rolls on its turn and pays whatever it owes. A bot in the first player's seat starts the game with the options as they are and starts each next race. After the last race the people pick Rematch or the options.

## Code

| Part | Where |
| --- | --- |
| Rules (Rust → wasm) | [rust/games/horse-race](../../../rust/games/horse-race/src/lib.rs) |
| TV and phone renderers | [js/games/horse-race.js](../../../js/games/horse-race.js) |
| Play-through | [tests/e2e/horse-race.mjs](../../../tests/e2e/horse-race.mjs) |

Refresh the screenshots with `node tests/e2e/horse-race.mjs --screenshots`.
