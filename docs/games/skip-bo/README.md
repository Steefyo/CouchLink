# Skip-Bo

**2–6 players.** Build the shared piles in the middle from 1 up to 12, and be the first to empty your stockpile. Play alone or in teams of two.

| Night | Day |
| --- | --- |
| <img src="tv-night.png" alt="The main screen at night: four building piles, the draw pile and every player's stockpile and discard piles" width="420"> | <img src="tv-day.png" alt="The main screen by day: the same table mid-game" width="420"> |

<p>
  <img src="phone-play.png" alt="A phone on its turn: a hand card picked and the building pile it fits lit up" width="200">
  <img src="phone-discard.png" alt="A phone ending its turn: the discard piles lit as targets" width="200">
  <img src="phone-play-night.png" alt="A phone in night mode on its turn, with a card picked" width="200">
</p>

## On the main screen

The four building piles sit in the middle next to the draw pile, each showing its top card, how far it has climbed and what goes on next; a wild shows the value it stands for. Around them every player has a panel with their stockpile (the face-up top card and how many cards are left), their four discard piles fanned out so every card in them can be read, and how many cards they hold. The player whose turn it is is outlined, and the latest play is written along the top. The big moments play out over the piles: a stockpile card being played, a pile reaching 12 and sweeping back into the draw pile, and the winner, with everyone's stockpile count.

## On your phone

- **Options (first player):** 30-card stockpiles (20 with five or six players) or a quick game with half that, and with four or six players whether to play in teams.
- **Your turn:** your hand of five, your stockpile and your four discard piles, under the building piles. Tap a card (in your hand, the top of your stockpile or a discard pile), then a lit building pile to play it. Cards that fit somewhere are edged in gold. Tap the card again, or **Put it back**, to change your mind.
- **Ending your turn:** tap a hand card, then one of your discard piles.
- **Teams:** your partner's stockpile and discard piles are shown under your hand, and you can play from them too.
- The other players' stockpile tops and counts run along the bottom. Your phone vibrates when your turn starts, when a pile you finish reaches 12, when your partner plays from your stockpile, and at the end of the game.

## Rules

- 162 cards: twelve sets of 1–12 and 18 wilds. Each player gets a face-down stockpile, 30 cards with two to four players and 20 with five or six, with only its top card face up. The rest is the draw pile.
- At the start of your turn you draw up to five cards in hand.
- The four building piles are shared. A pile starts with a 1 and goes up one at a time to 12; a wild counts as whatever comes next. A pile that reaches 12 is cleared and shuffled back into the draw pile.
- On your turn play as many cards as you like onto the building piles, from your hand, the top of your stockpile (the next card is then turned up) and the tops of your four discard piles. If you empty your hand mid-turn you draw five more.
- End your turn by putting one hand card on one of your discard piles. Only the top card of a discard pile can be played.
- The first player to empty their stockpile wins.
- **Teams** (four or six players): partners sit opposite each other in the turn order. You may also play from your partner's stockpile and discard piles, but never their hand, and you discard onto your own piles. A team wins when both stockpiles are empty.
- Simplifications: one game rather than a points match. If the draw pile is empty and two whole rounds go by without a card played on a building pile, the game ends and the fewest stockpile cards left wins (a tie shares the win). A player with no cards and nothing to draw ends the turn with **Pass**.

## Bots

Bots can fill any seat. A bot plays a stockpile card (its own, or its partner's) the moment it fits. Otherwise it looks for a chain that unlocks its stockpile card: the missing values in a row, taken from its discard tops first and then its hand, with a wild only to fill a gap (at most two, three when the stockpile is nearly gone). Without such a chain it plays "free" cards from its discard piles and hand, but not when that leaves a pile one below an opponent's stockpile top; it always finishes a pile at 12, and when the draw pile runs dry it plays on regardless so the table never stalls. It ends its turn by discarding onto a pile whose top is one higher (building a descending run) or the same, puts high cards on empty piles, avoids burying low cards and keeps its wilds. It only sees its own hand and the table.

## Code

| Part | Where |
| --- | --- |
| Rules (Rust → wasm) | [rust/games/skip-bo](../../../rust/games/skip-bo/src/lib.rs) |
| Main screen and phone renderers | [js/games/skip-bo.js](../../../js/games/skip-bo.js) |
| Play-through | [tests/e2e/skip-bo.mjs](../../../tests/e2e/skip-bo.mjs) |

Refresh the screenshots with `node tests/e2e/skip-bo.mjs --screenshots`.
