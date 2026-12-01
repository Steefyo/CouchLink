# Mahjong

**4 players** (bots fill any empty seats, so one to four people can play). Hong Kong (Cantonese) mahjong with a simple faan count: your tiles are on your phone, and the wall, the discards and every claim are on the main screen.

| Night | Day |
| --- | --- |
| <img src="tv-night.png" alt="The main screen at night: the wall as a square ring, exposed sets and discards at every seat, the prevailing wind in the middle" width="420"> | <img src="tv-day.png" alt="The main screen by day: the wall as a square ring, exposed sets and discards at every seat, the prevailing wind in the middle" width="420"> |

<p>
  <img src="phone-turn.png" alt="A phone on its turn, one tile picked to discard" width="200">
  <img src="phone-claim.png" alt="A phone offered a claim on a discard, with a countdown" width="200">
  <img src="phone-turn-night.png" alt="The same phone in night mode" width="200">
</p>

## On the main screen

The table seen from above. The wall is a square ring of stacks of two that shrinks as tiles are drawn; the stack the next tile comes from glows and a dot marks the replacement end. Outside the wall each seat shows its exposed sets (a concealed kong as four face-down tiles), its flowers and seasons, and one back per tile in its hand. In the corner on each seat's right is its name plate with its seat wind, score and the Dealer tag; the seat whose turn it is glows. Inside the wall each seat's discards build up in a grid in front of it, the latest one lit, and the middle holds the prevailing wind, the tiles left and the dice. Pung, Chow, Kong and Mahjong appear as a big banner in the claimer's colour. At a win the winning hand is laid out with the winning tile lit, beside the faan list and what everyone pays; a drawn hand says so. Alongside: the round and hand number, the scores, the dealer, whose turn it is with the last discard (or the claim window and its countdown), and a log of the last moves.

Tiles come in two faces, switched from any phone: **Classic** (dot and bamboo patterns, Chinese numerals and wind glyphs, with small corner numbers) and **Easy-read** (a big number or letter on every tile and dragons labelled Red, Green, White). All tile art is drawn for CouchLink.

## On your phone

- **Setup:** the first seat picks the minimum faan (0, 1 or 3) and the length (East round only, or all four winds), then starts. The dealer rolls the dice on their phone each hand.
- **Your hand**, sorted (or in the order you got the tiles, with **Auto-sort** off), the tile you just drew outlined at the end. Tap a tile to pick it, tap it again to discard it.
- **Your turn:** **Mahjong!** when you may win on the tile you drew, and **Kong** buttons for a concealed kong or for adding a tile to an exposed pung.
- **Claims:** when someone discards a tile you can use, the buttons for the calls you may make appear (Mahjong with its faan, Kong, Pung, and Chow with a choice of which tiles), plus **Pass**, with a 6-second countdown that passes for you.
- **Ready hint:** on your turn a dot marks every discard that leaves you ready, and picking one shows the tiles you would then win on; while you wait, your winning tiles are shown with how many are still unseen (dimmed when they don't reach the minimum faan).
- **The other seats**, small: their exposed sets, flowers, tile count and score.
- After a hand: the result, the faan and what you win or pay, then **Next hand**. At the end, the final standings and **Rematch**.
- Your phone vibrates on your turn, when a claim is offered, and at a win.

## Rules

- **Tiles:** 144: dots, bamboo and characters 1–9, four of each; East, South, West and North winds and Red, Green and White dragons, four of each; four flowers and four seasons, one of each.
- **Seats:** East, South, West, North in the lobby order; the first seat deals first. Play goes counterclockwise (bottom, right, top, left on the main screen). The dealer is East; the other seat winds follow.
- **Dealing:** the dealer rolls three dice to choose where the wall breaks. The dealer gets 14 tiles, everyone else 13. A flower or season is set aside face up at once and replaced with a tile from the back end of the wall (also later in the hand).
- **A turn:** draw a tile, then discard one. There is no dead wall: every tile can be drawn.
- **Claims:** after a discard, every other seat that can use it gets a claim window (6 seconds on a phone). Mahjong beats everything (if two seats can win, the first in turn order after the discarder wins); then Pung or Kong (any seat); then Chow (only the next seat). A claimed set is exposed and the claimer discards next; a claimed kong first draws a replacement. The window closes as soon as nobody still deciding could beat the best call made. After the wall's last tile only Mahjong can be claimed.
- **Kongs:** on your turn you may declare a concealed kong (four in your hand) or add the fourth tile to an exposed pung; every kong draws a replacement tile from the back, and needs a tile left to draw. Another seat may **rob** a kong being added if that tile wins for them. Concealed kongs can't be robbed.
- **Winning:** four sets (pungs, kongs or chows) and a pair, or **Seven pairs** (seven different pairs, nothing exposed), or **Thirteen orphans** (one of each 1, 9, wind and dragon plus one more of them). The hand must reach the minimum faan. A hand completed by a claim must be won as a claim.
- **Faan**, counted on the best way to split the hand; a hand is worth at most 10 (the limit):

  | Faan | For |
  | --- | --- |
  | 1 | Self-drawn |
  | 1 | Concealed hand (nothing claimed; concealed kongs are fine) |
  | 1 | Each pung or kong of dragons |
  | 1 | Pung or kong of your seat wind; 1 more for the prevailing wind |
  | 1 | Each flower or season with your seat's number (East 1 … North 4) |
  | 1 | No flowers or seasons at all |
  | 1 | All chows (four chows and any pair) |
  | 3 | All pungs |
  | 3 | Mixed one suit (one suit plus honours) |
  | 7 | Pure one suit |
  | 4 | Seven pairs |
  | 5 | Small dragons: two dragon pungs and a dragon pair (instead of the dragon pungs' faan) |
  | 8 | Great dragons: three dragon pungs (instead of the dragon pungs' faan) |
  | 1 | Last tile: winning on the wall's last tile, or on the discard after it |
  | 1 | Replacement tile: self-drawn on the tile after a kong or a flower |
  | 1 | Robbing the kong |
  | 10 | Limit hands: Thirteen orphans, All honours, Great four winds (four wind pungs), Heavenly hand (the dealer wins on the deal) |

- **Payments:** a hand worth *f* faan is worth 2^*f* points (at most 2^10 = 1024). On a discard (or a robbed kong) the discarder pays the winner double; self-drawn, each of the other three pays once. A drawn hand pays nothing. Scores start at 0.
- **The deal:** if the dealer wins they deal again; otherwise, a drawn hand included, the next seat deals. When the deal has gone all the way round the prevailing wind moves on. The game is the East round only (default) or all four winds; then the highest score wins. **Rematch** starts again from East.
- Simplifications: no dead wall, no robbing a concealed kong, no penalties (the phone only offers legal calls), no small four winds, nine gates or other limit hands beyond the four above.

## Bots

Bots take empty seats and stand in for anyone who leaves. They count shanten (how many tiles from ready) over several plans at once: a free hand (marked down by however many faan it can't show yet: dragon and wind pungs, flowers, concealed and self-drawn), one suit, all pungs, seven pairs and thirteen orphans, so they steer toward a hand that reaches the minimum. They discard the tile that keeps that count lowest, then the one that leaves the most unseen tiles to improve the hand, then, when an opponent shows two or more exposed sets, the safest one (tiles that player discarded, honours already seen). They claim a set only when it brings the hand closer (a scoring honour pung also when it keeps it level), declare free kongs, and always take a win they may make. A bot sees only its own tiles and what is on the table.

## Code

| Part | Where |
| --- | --- |
| Rules (Rust → wasm) | [rust/games/mahjong](../../../rust/games/mahjong/src/lib.rs) |
| Main screen and phone renderers | [js/games/mahjong.js](../../../js/games/mahjong.js) |
| Play-through | [tests/e2e/mahjong.mjs](../../../tests/e2e/mahjong.mjs) |

Refresh the screenshots with `node tests/e2e/mahjong.mjs --screenshots`.
