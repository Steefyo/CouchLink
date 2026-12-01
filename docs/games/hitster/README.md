# Hitster

**2–8 players** (or teams sharing a phone). A music timeline game without the music: every card is a well-known song told by its facts. Slot each song into your own timeline by the year it came out. First to 10 cards wins.

| Night | Day |
| --- | --- |
| <img src="tv-night.png" alt="The main screen at night: the year of the card has flipped over, the active player's wrong pick burns in their timeline, and the challenger who got it right takes the card into their own row" width="420"> | <img src="tv-day.png" alt="The same reveal by day on a warm cream stage" width="420"> |

<p>
  <img src="phone-place.png" alt="A phone on its turn: the card at the top, the player's timeline as a vertical list with a gap picked" width="200">
  <img src="phone-challenge-night.png" alt="A phone at night challenging another player's placement by picking a different gap" width="200">
  <img src="phone-result.png" alt="A phone after the reveal: the year, the song and who got the card" width="200">
  <img src="phone-own.png" alt="The Your own songs sheet: a pasted list, the count of good cards and skipped lines, and the three modes" width="200">
</p>

## On the main screen

The card in play sits in a record sleeve with a spinning vinyl: title and artist, and four question marks where the year goes. Beside it, whose turn it is, their tokens and cards, and what is happening ("Cas says: before 1967", with the players still deciding whether to challenge). Below, the active player's timeline, big, with every card's year, title and artist; once they have placed, a striped ghost card shows their pick, and challengers' coins mark the gaps they chose. Every other player has a row with their tokens, how many cards they have, and their timeline as year chips coloured by decade.

The reveal is the big moment: the year flips over on the sleeve, then the card drops into place in the timeline (glowing green), or the ghost shakes, chars and burns. When a challenger was right, the card lands in their row instead. A right exact year is called out. At the end, the winner's whole timeline and everyone's chips, with confetti. Bot seats show a 🤖 avatar.

## On your phone

- **Setup (host):** the first seat picks the cards to win (5, 8, 10 or 12) and what the card shows (title and artist, or a hard mode with only the artist or only the title), then starts. Anyone can tap **Your own songs** first (see below).
- **Your turn:** the card at the top and your timeline as a list, oldest first, with a gap between every two cards ("Place it between 1965 and 1983"). Tap a gap, optionally tick **Name the exact year too** and set it with the − / + buttons, then **Place it**. **Skip this card** swaps it for a fresh one for a token. Your phone buzzes when it is your turn.
- **Someone else's turn:** once they have placed, you see their timeline with their pick. Tap another gap and **Challenge** for a token, or **Pass**. The active player and the host can **Reveal now** instead of waiting.
- **Reveal:** the year, the song and the verdict ("Right!", "Your challenge won!", "Not quite"). The phones of the active player and the challengers buzz: a happy triple buzz when they get the card, a long one when they don't. The active player (or the host) moves on.
- **Game over:** your place and your timeline, and **Rematch** on any phone.

## Rules

- Everyone starts with one card face up (its year showing) and 2 tokens (at most 5).
- On your turn a card is drawn. You see its title and artist, never its year (in the hard modes, also not the title or the artist), and slot it into your timeline. Equal years may go on either side.
- Once you have placed it, every other player with a token may challenge: spend one token and pick a different gap in *your* timeline. Each gap can hold one challenge. The reveal comes when everyone who could challenge has challenged or passed, or when you or the host reveal early.
- Right: the card stays in your timeline. If you also named the exact year, you earn a token. Wrong: the first challenger who picked a right gap takes the card into their own timeline, where it belongs; otherwise the card burns. Challenge tokens are spent either way.
- On your turn you may spend a token to skip the card and draw a fresh one.
- The first to reach the target (10 by default, the starting card included) wins. Burned and skipped cards are out of the game; if the cards run out, the longest timeline wins (ties share). In a rematch the next seat starts.
- The built-in deck has 594 well-known songs from 1950 to 2024, across pop, rock, soul, disco, hip-hop, country, dance and Latin, by the year the original recording first came out. Songs whose year is open to debate (an album one year and the single the next, re-recordings) are left out. There are no lyrics and no audio.

## Card packs

The built-in songs come in eight packs, one per decade from the 1950s to the 2020s, all switched on by default. The host's phone has a toggle for each pack in the setup ("Packs", with the number of songs); at least one stays on. The main screen lists the packs that are on and the number of songs. With **Mix** your own songs are dealt alongside the packs that are on; **Mine only** ignores the packs. The packs live in [content/hitster](../../../content/hitster) (see [content/README.md](../../../content/README.md)).

## Your own songs

Before the game any phone can tap **Your own songs** and paste a list, one card per line:

```
# Family hits
Our Wedding Song | The Band at the Barn | 1994
Grandad's Favourite | The Village Choir | 1962
```

Each line is the title, the artist and the year (four digits, 1900–2030), separated by `|`. Lines starting with `#` are comments. The phone counts the good cards as you type and lists skipped lines with the reason (a missing field, a bad year, a repeat, too long). Up to 500 cards are kept. Then pick:

- **Built-in only:** the game's own songs, from the packs that are on.
- **Mine only:** only your cards (at least 20). A short list may run out before anyone reaches the target; then the longest timeline wins.
- **Mix:** every other card dealt is one of yours, the rest come from the packs that are on.

Your cards are marked ✍️ on the main screen when they come up. Before the game the main screen only shows "Ann's songs · 40", never the cards. Your phone remembers the text and the mode for next time, and a rematch keeps the room's list.

## Bots

Bot seats have a fuzzy memory: each bot "remembers" a song's year as the true year give or take a few years, with its own spread between 1.5 and 6.5 years, and the same answer every time it looks at that card. On its turn a bot places the card in the gap its memory points to and names that year. On others' turns it works out how likely the placement is right; it challenges, on its own best gap, when it thinks the placement is likely wrong (under 30%) and its gap likely right (50% or more), and passes otherwise. With the room's own cards a bot can't know the year: it guesses around the average year of the room's cards it has seen (its own first) with a wide spread, so it rarely challenges them. A bot in the host seat starts the game, and bots move on after their own reveal has had a few seconds on screen. Bots never skip and never bring a list.

## Code

| Part | Where |
| --- | --- |
| Rules (Rust → wasm) | [rust/games/hitster](../../../rust/games/hitster/src/lib.rs) |
| Built-in songs (one pack per decade) | [content/hitster](../../../content/hitster) |
| TV and phone renderers | [js/games/hitster.js](../../../js/games/hitster.js) |
| Play-through | [tests/e2e/hitster.mjs](../../../tests/e2e/hitster.mjs) |

Refresh the screenshots with `node tests/e2e/hitster.mjs --screenshots`.
