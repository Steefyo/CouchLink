# Codenames

**4–8 players.** Two teams, one-word clues. Only the spymasters see the secret key, on their own phones.

| Night | Day |
| --- | --- |
| <img src="tv-night.png" alt="The main screen at night: the 25 words, Orange's clue and both teams" width="420"> | <img src="tv-day.png" alt="The main screen by day: the 25 words, Orange's clue and both teams" width="420"> |

<p>
  <img src="phone-key.png" alt="A spymaster's phone: the key and a clue being typed" width="200">
  <img src="phone-guess.png" alt="A guesser's phone: the grid to vote on" width="200">
  <img src="phone-key-night.png" alt="The spymaster's phone in night mode" width="200">
  <img src="phone-words.png" alt="A phone pasting its own word list and choosing Mine only" width="200">
</p>

## On the main screen

The 25 words, with flipped cards in their colour. Above them, the current clue in big letters and how many guesses are left; at the sides, each team with the words it still has to find, its spymaster and guessers, and its clues so far. Guessers' votes gather on the cards as small dots in their colours, and a card flips when the team agrees. Finding the assassin darkens the whole screen. When the round ends the main screen shows the full key.

## On your phone

- **Teams:** players are split into two even teams and the first player of each is spymaster. Join the other team or take your team's spymaster seat, then tap **Start**. Anyone can tap **Word list** first to play with their own words (see below).
- **Spymaster:** your phone shows the key, the colour of every card, with revealed cards faded. On your turn, type a one-word clue, pick a number with − and +, and tap **Give clue**. The phone tells you right away if the clue is not allowed.
- **Guesser:** your phone shows the grid. On your team's turn, tap a word to vote for it (tap it again to take the vote back); it flips once every guesser on your team has picked it. **End turn** works the same way. Your phone vibrates when your team guesses wrong.

## Rules

- 25 words in a 5×5 grid. The secret key gives the starting team 9 words, the other team 8, with 7 bystanders and 1 assassin.
- On its turn a team's spymaster gives one clue word and a number. The clue must be a single word, and not a face-down word on the board, part of one, or its plural.
- The team may guess up to the number plus one. It must guess at least once, may stop at any time, and its turn ends on any word that is not its own. A guess on the other team's word counts for them.
- The first team to find all its words wins. The team that finds the assassin loses at once.
- **Rematch** deals new words, the next player in each team becomes spymaster and the other team starts. **Change teams** goes back to picking teams.

## Card packs

The built-in words come as packs in [content/codenames](../../../content/codenames) (see [content/README.md](../../../content/README.md)): today one, the **Base set** of 553 everyday words, each with a few associations the bots use. When there is more than one pack, the setup on every phone gets a switch per pack (at least one stays on, and the packs on must hold 25 words); the main screen lists the packs that are on next to the word count. **Mix** deals your words alongside the packs that are on; **Mine only** ignores the packs.

## Word lists

Before a round, on the team screen, any phone can tap **Word list** and paste its own words:

- Separate words with commas, spaces or new lines. When the text has commas, semicolons or new lines, each piece between them is one entry and may be a short phrase (`ice cream, hot dog`); text without any of those is split on spaces.
- Each entry is trimmed and lower-cased, with 2 to 20 characters: letters (any alphabet, accents too), with single spaces or hyphens between them (`t-rex`). Anything else is skipped, and the phone says how many and which. Duplicates are dropped, ignoring case. At most 400 words are kept.
- Choose **Built-in only** (the game's own words, from the packs that are on; this forgets the pasted words), **Mine only** (deal only from your words; needs at least 25) or **Mix** (up to 13 of your words, the rest built-in). Then tap **Use this list**.
- The main screen shows which list is in use and how many words it has, never the words themselves; nor do the other phones. Words appear only when they are dealt.
- The room keeps the list for **Rematch** and **Change teams**. Your phone remembers what you last pasted, so you can send it again in the next game.
- After a rematch the deal prefers words from the list that were not on the last board; a list of exactly 25 deals the same words again in new places.
- Clue rules work the same on custom words. A phrase also blocks its parts and its joined form: with `ice cream` on the board, `cream`, `creams`, `ice` and `icecream` are not allowed.

<img src="tv-words.png" alt="The main screen before the deal: Ann's list, 30 words, and no words shown" width="420">

## Bots

Bots can fill any seat, so one or two people can play with bots. Every word in the list carries a few hand-written associations (apple: fruit, red, tree). A bot spymaster clues with the association shared by most of its team's face-down words, never one shared with the assassin, and avoids those shared with the other team's words or bystanders. Bot guessers vote for words that carry the clue. They never see the key. For a person's clue they look for words with related associations or similar spelling, and if nothing fits they make one careful guess and end the turn. A bot guesser on a team with people goes along with its teammates' votes.

**With your own words the bots play worse.** A pasted word has no hand-written associations, unless it happens to be one of the built-in words. When no association clue fits, a bot spymaster tries every word it knows (built-in words and associations) and keeps one that its guessers would link to its own word and to nothing else, never to the assassin. Failing that it makes up a word that starts like one of its own words and like no other card (`quinoy` for quinoa) and clues it for 1. Bot guessers match spelling for words they do not know: a clue that starts like a word points at it. They never see the key, so a person's clue on custom words usually gets one careful guess. Bots still finish every game, but expect one word per clue.

## Code

| Part | Where |
| --- | --- |
| Rules (Rust → wasm) | [rust/games/codenames](../../../rust/games/codenames/src/lib.rs) |
| Word list and associations | [content/codenames](../../../content/codenames) |
| TV and phone renderers | [js/games/codenames.js](../../../js/games/codenames.js) |
| Play-through, including a pasted list | [tests/e2e/codenames.mjs](../../../tests/e2e/codenames.mjs) |

Refresh the screenshots with `node tests/e2e/codenames.mjs --screenshots`.
