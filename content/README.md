# Content

Game content kept as data, so it can be edited without touching code. Every content game has a folder here named after its id, with one JSON file per pack and a `packs.json` that lists them in the order the setup screen shows them:

```json
{ "packs": ["base.json", "family.json"] }
```

Dictionary games (Lingo, Wordle, Scrabble) use word lists, not packs, and are not here.

## Every pack

```json
{
  "id": "base",
  "name": "Base set",
  "default": true,
  "description": "One line for the setup screen.",
  "...": "the game's own records, see below"
}
```

- `id`: short, unique within the game, lower case, no spaces (`a-z`, `0-9`, `-`, `_`).
- `name`: shown on the phones and the main screen. `description` (optional) is shown under it on the host's phone; packs without one sit two to a row.
- `default`: switched on when a game is set up. The default packs reproduce the game as it was before packs existed.
- No entry twice within a pack. An entry that appears in two packs is dealt only once when both are on.

When a game has more than one pack, the host's phone shows a toggle per pack in the setup and the main screen lists the packs that are on and the number of entries. At least one pack stays on, and the game's own minimums still apply (enough songs, words or categories for a game). The "Your own …" lists combine with them: **Mix** deals from the packs that are on plus the room's own list, **Mine only** ignores the packs.

To add a pack, drop a JSON file into the game's folder and add its file name to `packs.json`. The game crate embeds every listed file at build time (`rust/content`, called from the crate's `build.rs`; the build fails on a missing file or a file without `id` and `name`), and its tests check that each pack parses, ids are unique and nothing repeats.

Write everything yourself: no text from commercial games or quiz books. Facts must be correct and not tied to the news. Keep it family friendly unless a pack says otherwise.

## Records per game

### punchline

```json
"prompts": [{ "text": "I traded ___ for ___, and I regret nothing.", "pick": 2 }],
"answers": ["a suspiciously damp sock"]
```

Each prompt has exactly `pick` blanks, written as three underscores `___`; `pick` is 1 or 2. Answers read well in the middle of a sentence, so start them in lower case unless they begin with a name. Keep the humour cheeky and absurd, never hateful, and never about real private people.

### thirty-seconds

```json
"lang": "en",
"categories": [{ "name": "Animals", "words": ["Cat", "Polar bear"] }]
```

`lang` is the language code of the words (`en`, `nl`). Words are what a player describes against the clock: names, things and places, capitalised as on a card, at most 40 characters. No word twice within a pack; a word in two packs is dealt once.

### trivia

```json
"questions": [{ "category": "geography", "question": "…?", "answer": "Right", "wrong": ["Wrong 1", "Wrong 2", "Wrong 3"] }]
```

`category` is one of `general`, `geography`, `science`, `history`, `sport`, `music`, `film`, `food`, `nature`, `tech` (the categories players pick from each round). Exactly three wrong answers; the game shuffles them.

### millionaire

```json
"questions": [{ "level": 1, "question": "…?", "answer": "Right", "wrong": ["Wrong 1", "Wrong 2", "Wrong 3"] }]
```

`level` is the rung of the money ladder, 1 ("a child knows this") to 15 ("a quiz champion hesitates"). A pack set needs questions for every level.

### game-show

```json
"categories": [{ "name": "Space", "clues": [{ "clue": "…", "answer": "Right", "wrong": ["…", "…", "…"] }] }],
"finals": [{ "category": "Planets", "clue": "…", "answer": "Right", "wrong": ["…", "…", "…"] }]
```

Each category has exactly five clues, easiest (100) first. Clues are statements; the answer is what they describe. `finals` are the Final round questions.

### family-feud

```json
"surveys": [{ "question": "Name something people take to the beach.", "answers": [
  { "text": "Towel", "points": 32, "also": ["beach towel", "towels"] }
] }]
```

Answers top first, with invented survey `points`. `text` is what the board shows; `also` (optional) lists other wordings the answer matcher accepts.

### hangman

```json
"categories": [{ "name": "Animals", "words": ["elephant", "polar bear"] }]
```

Words and short phrases, lower case, letters and single spaces only. The category is the hint on the main screen.

### wheel-of-fortune

```json
"categories": [{ "name": "Phrase", "puzzles": ["BREAK A LEG"] }]
```

Upper case; letters A to Z, spaces, apostrophes, hyphens and `&`. Every puzzle must fit the board (four rows of fourteen). The category is always shown.

### codenames

```json
"words": [{ "word": "dog", "tags": ["pet", "animal", "bone"] }]
```

One lower-case word per card (a pack needs at least 25), with two to four association `tags`: bot spymasters clue with a tag, and bot guessers look for words carrying the clue as a tag.

### hitster

```json
"songs": [{ "title": "Mona Lisa", "artist": "Nat King Cole", "year": 1950 }]
```

Facts only, no lyrics: the year the original recording was first released. Leave out songs whose year is open to debate (album one year, single the next; re-recordings). One pack per decade.
