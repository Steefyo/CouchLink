# Clue

**2–6 players.** A murder at Marrowby Hall. Roll the dice on your phone, walk to a room, suggest who did it there and with what, and keep your detective notebook secret.

| Night | Day |
| --- | --- |
| <img src="tv-night.png" alt="The main screen at night: the house, a suggestion and who has passed" width="420"> | <img src="tv-day.png" alt="The main screen by day: the house, a suggestion and who has passed" width="420"> |

<p>
  <img src="phone-suggest.png" alt="A phone picking a suspect and a weapon for a suggestion" width="200">
  <img src="phone-show.png" alt="A phone choosing which card to show" width="200">
  <img src="phone-notebook.png" alt="The detective notebook, with a card that was shown" width="200">
  <img src="phone-show-night.png" alt="The same choice in night mode" width="200">
</p>

## On the main screen

The house: nine rooms in a 3×3 plan and the Foyer, joined by corridors whose steps are marked, with secret passages in the corners. Every player's token, the four unplayed suspects and the six weapons stand where they are. After a roll, the rooms within reach light up. A suggestion fills the screen, then the side panel follows it around the table: who had no card, who is choosing, and "Ben showed Ann a card", never which card. An accusation gets the big reveal: the three named cards turn over and are stamped **Solved!** or **Wrong**. The envelope itself only opens when the case is solved.

## On your phone

- **Who you are:** each seat plays one of the six suspects, shown at the top.
- **Your turn:** tap the dice to roll, then pick a corridor: **Enter the Gallery** if the roll gets you there, or **Walk toward…** to stop part way. In a corner room you may take the secret passage instead of rolling.
- **In a room:** pick a suspect and a weapon to suggest (the room is the one you are in), or end your turn. The card shown to you appears only on your phone.
- **Asked to show:** when you can disprove a suggestion, your phone buzzes and offers the matching cards; pick one. It notes cards you already showed that player.
- **Accuse** at any point in your turn: pick all three, then tap again to confirm.
- **Notebook:** every card, with your own cards and the cards shown to you crossed off automatically, your own marks (✗ cleared, ? maybe, ✓ suspect), and the suggestions so far.

## Rules

- 21 cards: 6 suspects (Ada Thistlewood, Major Crane, Dr. Moreau, Rex Holloway, Odette Finch, Prof. Quill), 6 weapons (letter opener, poisoned teacup, bronze bust, garden shears, fire poker, croquet mallet) and 9 rooms. One of each kind goes into the envelope; the rest are dealt out as evenly as possible.
- Everyone starts in the Foyer. On your turn roll two dice and walk one corridor: if the roll covers the steps left, you enter the room at its end (entering a room ends your move), otherwise you stop in the corridor and carry on next turn, in either direction. Instead of rolling you may take the secret passage between the Observatory and the Boathouse, or the Greenhouse and the Wine Cellar. You must leave a room on your turn, unless a suggestion brought you there: then you may suggest in it without moving.
- In a room you may suggest a suspect and a weapon in that room. Both are brought to the room. Going clockwise, the first player holding any of the three cards shows the suggester exactly one of them, privately; the others before them say they have none.
- An accusation names any suspect, weapon and room. Right: you win and the envelope is revealed. Wrong: you are out, take no more turns, and still show cards. If only one detective is left, they win.
- **Simplifications:** the board is a graph of rooms and corridors instead of a grid of squares, tokens never block each other, and every corridor runs between two rooms (or the Foyer).
- **Bots** keep a full deduction table: for every card and every player (and the envelope) whether they hold it, from their own hand, the cards shown to them, who could not disprove which suggestion, who showed a card for which three, each hand's size and wrong accusations. They head for rooms whose card is still unknown, suggest unknown cards (or cards they hold or know are in the envelope, to force answers about the rest), show the card they have already shown that player whenever they can, and accuse only when the table pins down all three cards.

## Code

| Part | Where |
| --- | --- |
| Rules (Rust → wasm) | [rust/games/clue](../../../rust/games/clue/src/lib.rs) |
| TV and phone renderers | [js/games/clue.js](../../../js/games/clue.js) |
| Play-through | [tests/e2e/clue.mjs](../../../tests/e2e/clue.mjs) |

Refresh the screenshots with `node tests/e2e/clue.mjs --screenshots`.
