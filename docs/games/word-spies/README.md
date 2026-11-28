# Word Spies

**4–8 players.** Two teams, one-word clues. Only the spymasters see the secret key, on their own phones.

| Night | Day |
| --- | --- |
| <img src="tv-night.png" alt="The TV at night: the 25 words, Orange's clue and both teams" width="420"> | <img src="tv-day.png" alt="The TV by day: the 25 words, Orange's clue and both teams" width="420"> |

<p>
  <img src="phone-key.png" alt="A spymaster's phone: the key and a clue being typed" width="200">
  <img src="phone-guess.png" alt="A guesser's phone: the grid to vote on" width="200">
  <img src="phone-key-night.png" alt="The spymaster's phone in night mode" width="200">
</p>

## On the TV

The 25 words, with flipped cards in their colour. Above them, the current clue in big letters and how many guesses are left; at the sides, each team with the words it still has to find, its spymaster and guessers, and its clues so far. Guessers' votes gather on the cards as small dots in their colours, and a card flips when the team agrees. Finding the assassin darkens the whole screen. When the round ends the TV shows the full key.

## On your phone

- **Teams:** players are split into two even teams and the first player of each is spymaster. Join the other team or take your team's spymaster seat, then tap **Start**.
- **Spymaster:** your phone shows the key, the colour of every card, with revealed cards faded. On your turn, type a one-word clue, pick a number with − and +, and tap **Give clue**. The phone tells you right away if the clue is not allowed.
- **Guesser:** your phone shows the grid. On your team's turn, tap a word to vote for it (tap it again to take the vote back); it flips once every guesser on your team has picked it. **End turn** works the same way. Your phone vibrates when your team guesses wrong.

## Rules

- 25 words in a 5×5 grid. The secret key gives the starting team 9 words, the other team 8, with 7 bystanders and 1 assassin.
- On its turn a team's spymaster gives one clue word and a number. The clue must be a single word, and not a face-down word on the board, part of one, or its plural.
- The team may guess up to the number plus one. It must guess at least once, may stop at any time, and its turn ends on any word that is not its own. A guess on the other team's word counts for them.
- The first team to find all its words wins. The team that finds the assassin loses at once.
- **Rematch** deals new words, the next player in each team becomes spymaster and the other team starts. **Change teams** goes back to picking teams.

## Bots

Bots can fill any seat, so one or two people can play with bots. Every word in the list carries a few hand-written associations (apple: fruit, red, tree). A bot spymaster clues with the association shared by most of its team's face-down words, never one shared with the assassin, and avoids those shared with the other team's words or bystanders. Bot guessers vote for words that carry the clue. They never see the key. For a person's clue they look for words with related associations or similar spelling, and if nothing fits they make one careful guess and end the turn. A bot guesser on a team with people goes along with its teammates' votes.

## Code

| Part | Where |
| --- | --- |
| Rules (Rust → wasm) | [rust/games/word-spies](../../../rust/games/word-spies/src/lib.rs) |
| Word list and associations | [rust/games/word-spies/src/words.txt](../../../rust/games/word-spies/src/words.txt) |
| TV and phone renderers | [js/games/word-spies.js](../../../js/games/word-spies.js) |
| Play-through | [tests/e2e/word-spies.mjs](../../../tests/e2e/word-spies.mjs) |

Refresh the screenshots with `node tests/e2e/word-spies.mjs --screenshots`.
