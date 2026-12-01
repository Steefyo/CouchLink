# Solitaire

**1–10 players.** Klondike as a race: everyone plays the same deal on their own phone, and the main screen shows who is getting there first. Alone, it is a relaxing game of patience with the whole board big on the main screen.

| Night | Day |
| --- | --- |
| <img src="tv-night.png" alt="The main screen at night: a mini board per player with cards home, cards to uncover, moves and time, and the standings" width="420"> | <img src="tv-day.png" alt="The main screen by day: the same race" width="420"> |

<p>
  <img src="phone-board.png" alt="A phone with the full Klondike board" width="200">
  <img src="phone-select.png" alt="A run selected, with the column it can go to lit up" width="200">
  <img src="phone-board-night.png" alt="Another phone in night mode" width="200">
</p>

## On the main screen

A mini board per player: their face-up cards, stock and foundations, a big bar of cards home, how many cards are still face down, moves and time. The standings sit beside the boards, with the deal clock (or the time left) on top. When someone gets all 52 cards home, the classic cascade of bouncing cards plays across the main screen. Alone, the main screen shows your whole board big, with your time, moves and what is left to uncover. Face-down cards and the stock never appear, only their counts.

## On your phone

- **Setup:** the host picks Draw 1 or Draw 3, the redeals (unlimited, 3 or 1), an optional time limit (5, 10 or 15 minutes), winnable deals only, and whether safe cards go home by themselves. Then **Deal**.
- **Playing:** tap a card or a run to pick it up; the places it can go light up; tap one to move it there. You can also drag it. Double-tap a card to send it home. Tap the stock to draw, or to turn the waste back over. **Undo** as often as you like (each undo counts as a move). When nothing helps any more, the phone says **No moves left**; undo or **Give up**.
- **After the deal:** your result and place. **Next deal** on any phone; the host can also go back to the settings.

## Rules

- Standard Klondike: seven columns of one to seven cards, the top one face up; the other 24 cards form the stock. Columns build down in alternating colours, a face-up run moves as one, and only a king (with what lies on it) goes into an empty column. Foundations build up by suit from the ace. A card may come back down from a foundation onto a column.
- Draw 1 or 3 cards at a time; an empty stock turns the waste back over, as often as the redeal setting allows.
- When everything is face up and the stock and waste are empty, the rest goes home by itself. With the setting on, safe cards (ones no other card will need to sit on) go home after each move.
- **Winnable deals:** the main screen checks each deal with a solver and only deals one it could win. If it finds none quickly, it deals a random one and says so.
- **Ranking:** players who finish, by time (then fewer moves); then everyone else by cards home, then fewer moves. A deal ends when everyone has finished or given up, when the time limit runs out, or when the host ends it.

## Bots

A bot plays its own copy of the deal, seeing only what a player sees. It sends cards home, moves runs to turn face-down cards up (kings into empty columns, keeping a space free for a king that needs one), splits runs to free a card for its foundation or to make room for the waste card, plays the waste card, and otherwise draws. It gives up when there are no moves left or when it has gone round the stock a few times without getting anywhere. Bots make about one move a second each.

## Code

| Part | Where |
| --- | --- |
| Rules (Rust → wasm) | [rust/games/solitaire](../../../rust/games/solitaire/src/lib.rs) |
| Main screen and phone renderers | [js/games/solitaire.js](../../../js/games/solitaire.js) |
| Play-through | [tests/e2e/solitaire.mjs](../../../tests/e2e/solitaire.mjs) |

Refresh the screenshots with `node tests/e2e/solitaire.mjs --screenshots`.
