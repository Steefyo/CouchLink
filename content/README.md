# Content

Game content kept as data, so it can be edited without touching code and reused by other games later.

## Punchline card packs

`punchline/` holds one JSON file per card pack, and `punchline/packs.json` lists them in the order the setup screen shows them:

```json
{ "packs": ["base.json", "first.json", "second.json", "family.json"] }
```

A pack looks like this:

```json
{
  "id": "base",
  "name": "Base set",
  "default": true,
  "description": "The classic mix: everyday life gone gloriously wrong.",
  "prompts": [
    { "text": "The secret ingredient in Grandma's famous soup is ___.", "pick": 1 },
    { "text": "I traded ___ for ___, and I regret nothing.", "pick": 2 }
  ],
  "answers": ["a suspiciously damp sock", "forty angry pigeons"]
}
```

- `id`: short, unique across packs (lower case, no spaces). `name` and `description` appear on the phones and the main screen.
- `default`: whether the pack is switched on when a game is set up.
- `prompts`: each `text` has exactly `pick` blanks, written as three underscores `___`; `pick` is 1 or 2.
- `answers`: short phrases that read well in the middle of a sentence, so start them in lower case unless they begin with a name ("a goat in a business suit").
- No duplicate cards within a pack. A card that appears in two packs is dealt only once when both are on.

To add a pack, drop a new JSON file into `punchline/` and add its file name to `packs.json`. The rules crate (`rust/games/punchline`) embeds every listed file at build time and its tests check that each pack parses, ids are unique, no pack repeats a card and every prompt's blanks match its `pick`.

Write every card yourself: no text from commercial games. Keep the humour cheeky and absurd, never hateful, and never about real private people.
