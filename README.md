# CouchLink

Party and board games where **the main screen is the table and your phone is your hand**.

Open CouchLink on a TV or laptop, scan the QR code with your phones, and play. Phones link straight to the main screen over WebRTC (via [PeerJS](https://peerjs.com)), so it runs as a plain static site with no server and no installs.

| The main screen | Your phone |
| --- | --- |
| <img src="docs/lobby/tv-night.png" alt="The main screen lobby: join code, seats, a preview of the selected game and every game" width="560"> | <img src="docs/lobby/phone-join-night.png" alt="Joining from a phone" width="150"> <img src="docs/lobby/phone-pick-day.png" alt="The lead phone picking a game" width="150"> |

Every screen has a Day and a Night mode.

## Play

1. On the main screen: open [steefyo.github.io/CouchLink](https://steefyo.github.io/CouchLink/) and pick **Host on this screen**.
2. On each phone: scan the QR code, or open the site and type the 4-letter room code.
3. The first phone to join picks the game: tap **Play** on a game, or tap the game itself for its details. Switch to **Everyone votes** to let the table decide; the most-voted game starts once every phone has voted.

The main screen previews the game being looked at, with its blurb and whether it fits the table ("Fits your 4 players", "Needs 1 more"). A game short of players offers **Fill with bots & start**. With a mouse or keyboard you can browse on the main screen too: arrow keys move through the games, Enter previews one, D starts its demo and / searches.

Phones that drop out (screen lock, refresh) rejoin as the same player automatically.

No one around? Add bots from the lobby to play alone, or watch a demo, where bots play on the main screen until someone new joins:

- **Watch a demo** in the main screen's header (or on the lead phone) shuffles through every game that has bots.
- **▶ Demo** on a game's card (hover it, or press D on it) and **Watch a demo** in a game's details on the lead phone loop that one game, with new bots each round.
- The demo bar switches between **Shuffle** and **Loop**, has **Next game** or **Replay**, a menu to jump to another game, and **Stop demo**.
- `host.html?demo=<game-id>` (e.g. `?demo=chess`) opens straight into a looping demo of that game; `?demo=1` starts the shuffle.

| An empty table | A demo |
| --- | --- |
| <img src="docs/lobby/tv-empty-day.png" alt="The main screen waiting for phones, with a big join code" width="420"> | <img src="docs/lobby/tv-demo-night.png" alt="A demo of UNO with the demo bar on top" width="420"> |

## Games

<!-- games -->
| | Game | Players | On the main screen |
| --- | --- | --- | --- |
| ⏱️ | **[30 Seconds](docs/games/thirty-seconds/README.md)** | 4–10 | <img src="docs/games/thirty-seconds/tv-night.png" width="220" alt="30 Seconds on the main screen"> |
| 💎 | **[Baccarat](docs/games/baccarat/README.md)** | 1–8 | <img src="docs/games/baccarat/tv-night.png" width="220" alt="Baccarat on the main screen"> |
| ⚖️ | **[Backgammon](docs/games/backgammon/README.md)** | 2 | <img src="docs/games/backgammon/tv-night.png" width="220" alt="Backgammon on the main screen"> |
| 🚢 | **[Battleship](docs/games/battleship/README.md)** | 2 | <img src="docs/games/battleship/tv-night.png" width="220" alt="Battleship on the main screen"> |
| 🔢 | **[Bingo](docs/games/bingo/README.md)** | 1–8 | <img src="docs/games/bingo/tv-night.png" width="220" alt="Bingo on the main screen"> |
| 🂡 | **[Blackjack](docs/games/blackjack/README.md)** | 1–7 | <img src="docs/games/blackjack/tv-night.png" width="220" alt="Blackjack on the main screen"> |
| 🌉 | **[Bridge](docs/games/bridge/README.md)** | 4 | <img src="docs/games/bridge/tv-night.png" width="220" alt="Bridge on the main screen"> |
| 🧺 | **[Card Draft](docs/games/card-draft/README.md)** | 2–8 | <img src="docs/games/card-draft/tv-night.png" width="220" alt="Card Draft on the main screen"> |
| 🌾 | **[Catan](docs/games/catan/README.md)** | 3–4 | <img src="docs/games/catan/tv-night.png" width="220" alt="Catan on the main screen"> |
| ⛀ | **[Checkers](docs/games/checkers/README.md)** | 2 | <img src="docs/games/checkers/tv-night.png" width="220" alt="Checkers on the main screen"> |
| ♞ | **[Chess](docs/games/chess/README.md)** | 2 | <img src="docs/games/chess/tv-night.png" width="220" alt="Chess on the main screen"> |
| 🔎 | **[Clue](docs/games/clue/README.md)** | 2–6 | <img src="docs/games/clue/tv-night.png" width="220" alt="Clue on the main screen"> |
| 🕵️ | **[Codenames](docs/games/codenames/README.md)** | 4–8 | <img src="docs/games/codenames/tv-night.png" width="220" alt="Codenames on the main screen"> |
| 🟡 | **[Connect 4](docs/games/connect-four/README.md)** | 2 | <img src="docs/games/connect-four/tv-night.png" width="220" alt="Connect 4 on the main screen"> |
| 8️⃣ | **[Crazy Eights](docs/games/crazy-eights/README.md)** | 2–8 | <img src="docs/games/crazy-eights/tv-night.png" width="220" alt="Crazy Eights on the main screen"> |
| 🁣 | **[Dominoes](docs/games/dominoes/README.md)** | 2–4 | <img src="docs/games/dominoes/tv-night.png" width="220" alt="Dominoes on the main screen"> |
| 👪 | **[Family Feud](docs/games/family-feud/README.md)** | 2–8 | <img src="docs/games/family-feud/tv-night.png" width="220" alt="Family Feud on the main screen"> |
| 🚗 | **[The Game of Life](docs/games/game-of-life/README.md)** | 2–6 | <img src="docs/games/game-of-life/tv-night.png" width="220" alt="The Game of Life on the main screen"> |
| 🎤 | **[Game Show](docs/games/game-show/README.md)** | 1–8 | <img src="docs/games/game-show/tv-night.png" width="220" alt="Game Show on the main screen"> |
| 🪿 | **[Ganzenbord](docs/games/ganzenbord/README.md)** | 2–6 | <img src="docs/games/ganzenbord/tv-night.png" width="220" alt="Ganzenbord on the main screen"> |
| ⚫ | **[Go](docs/games/go/README.md)** | 2 | <img src="docs/games/go/tv-night.png" width="220" alt="Go on the main screen"> |
| 🧑 | **[Guess Who](docs/games/guess-who/README.md)** | 2–8 | <img src="docs/games/guess-who/tv-night.png" width="220" alt="Guess Who on the main screen"> |
| 🪢 | **[Hangman](docs/games/hangman/README.md)** | 1–8 | <img src="docs/games/hangman/tv-night.png" width="220" alt="Hangman on the main screen"> |
| 🎵 | **[Hitster](docs/games/hitster/README.md)** | 2–8 | <img src="docs/games/hitster/tv-night.png" width="220" alt="Hitster on the main screen"> |
| 🏇 | **[Horse Race](docs/games/horse-race/README.md)** | 2–8 | <img src="docs/games/horse-race/tv-night.png" width="220" alt="Horse Race on the main screen"> |
| 🧭 | **[Labyrinth](docs/games/labyrinth/README.md)** | 2–4 | <img src="docs/games/labyrinth/tv-night.png" width="220" alt="Labyrinth on the main screen"> |
| 🤥 | **[Liar's Dice](docs/games/liars-dice/README.md)** | 2–8 | <img src="docs/games/liars-dice/tv-night.png" width="220" alt="Liar's Dice on the main screen"> |
| 🟩 | **[Lingo](docs/games/lingo/README.md)** | 1–8 | <img src="docs/games/lingo/tv-night.png" width="220" alt="Lingo on the main screen"> |
| 🏠 | **[Ludo](docs/games/ludo/README.md)** | 2–4 | <img src="docs/games/ludo/tv-night.png" width="220" alt="Ludo on the main screen"> |
| 🀅 | **[Mahjong](docs/games/mahjong/README.md)** | 4 | <img src="docs/games/mahjong/tv-night.png" width="220" alt="Mahjong on the main screen"> |
| 🧠 | **[Mastermind](docs/games/mastermind/README.md)** | 1–8 | <img src="docs/games/mastermind/tv-night.png" width="220" alt="Mastermind on the main screen"> |
| 🎩 | **[Monopoly](docs/games/monopoly/README.md)** | 2–6 | <img src="docs/games/monopoly/tv-night.png" width="220" alt="Monopoly on the main screen"> |
| 👵 | **[Old Maid](docs/games/old-maid/README.md)** | 2–8 | <img src="docs/games/old-maid/tv-night.png" width="220" alt="Old Maid on the main screen"> |
| 🃏 | **[Picture Poker](docs/games/picture-poker/README.md)** | 1–6 | <img src="docs/games/picture-poker/tv-night.png" width="220" alt="Picture Poker on the main screen"> |
| 🗯️ | **[Punchline](docs/games/punchline/README.md)** | 3–10 | <img src="docs/games/punchline/tv-night.png" width="220" alt="Punchline on the main screen"> |
| 🌍 | **[Risk](docs/games/risk/README.md)** | 2–6 | <img src="docs/games/risk/tv-night.png" width="220" alt="Risk on the main screen"> |
| ✂️ | **[Rock Paper Scissors](docs/games/rps/README.md)** | 2–8 | <img src="docs/games/rps/tv-night.png" width="220" alt="Rock Paper Scissors on the main screen"> |
| 🟠 | **[Rolit](docs/games/rolit/README.md)** | 2–4 | <img src="docs/games/rolit/tv-night.png" width="220" alt="Rolit on the main screen"> |
| 🔴 | **[Roulette](docs/games/roulette/README.md)** | 1–8 | <img src="docs/games/roulette/tv-night.png" width="220" alt="Roulette on the main screen"> |
| 🀄 | **[Rummikub](docs/games/rummikub/README.md)** | 2–4 | <img src="docs/games/rummikub/tv-night.png" width="220" alt="Rummikub on the main screen"> |
| 🃑 | **[Rummy](docs/games/rummy/README.md)** | 2–6 | <img src="docs/games/rummy/tv-night.png" width="220" alt="Rummy on the main screen"> |
| 🔤 | **[Scrabble](docs/games/scrabble/README.md)** | 2–4 | <img src="docs/games/scrabble/tv-night.png" width="220" alt="Scrabble on the main screen"> |
| ☗ | **[Shogi](docs/games/shogi/README.md)** | 2 | <img src="docs/games/shogi/tv-night.png" width="220" alt="Shogi on the main screen"> |
| 🔢 | **[Skip-Bo](docs/games/skip-bo/README.md)** | 2–6 | <img src="docs/games/skip-bo/tv-night.png" width="220" alt="Skip-Bo on the main screen"> |
| 🐍 | **[Snakes & Ladders](docs/games/snakes-ladders/README.md)** | 2–6 | <img src="docs/games/snakes-ladders/tv-night.png" width="220" alt="Snakes & Ladders on the main screen"> |
| 🂮 | **[Solitaire](docs/games/solitaire/README.md)** | 1–10 | <img src="docs/games/solitaire/tv-night.png" width="220" alt="Solitaire on the main screen"> |
| 🪄 | **[Spell Duel](docs/games/spell-duel/README.md)** | 2 | <img src="docs/games/spell-duel/tv-night.png" width="220" alt="Spell Duel on the main screen"> |
| 🎖️ | **[Stratego](docs/games/stratego/README.md)** | 2 | <img src="docs/games/stratego/tv-night.png" width="220" alt="Stratego on the main screen"> |
| ♠️ | **[Texas Hold'em](docs/games/texas-holdem/README.md)** | 2–8 | <img src="docs/games/texas-holdem/tv-night.png" width="220" alt="Texas Hold'em on the main screen"> |
| 🔺 | **[Triominos](docs/games/triominos/README.md)** | 2–4 | <img src="docs/games/triominos/tv-night.png" width="220" alt="Triominos on the main screen"> |
| ❓ | **[Trivia](docs/games/trivia/README.md)** | 1–8 | <img src="docs/games/trivia/tv-night.png" width="220" alt="Trivia on the main screen"> |
| 🟥 | **[UNO](docs/games/uno/README.md)** | 2–8 | <img src="docs/games/uno/tv-night.png" width="220" alt="UNO on the main screen"> |
| 🐺 | **[Werewolf](docs/games/werewolf/README.md)** | 5–8 | <img src="docs/games/werewolf/tv-night.png" width="220" alt="Werewolf on the main screen"> |
| 🎡 | **[Wheel of Fortune](docs/games/wheel-of-fortune/README.md)** | 1–8 | <img src="docs/games/wheel-of-fortune/tv-night.png" width="220" alt="Wheel of Fortune on the main screen"> |
| 💰 | **[Who Wants to Be a Millionaire](docs/games/millionaire/README.md)** | 1–8 | <img src="docs/games/millionaire/tv-night.png" width="220" alt="Who Wants to Be a Millionaire on the main screen"> |
| 🔠 | **[Wordle](docs/games/wordle/README.md)** | 1–8 | <img src="docs/games/wordle/tv-night.png" width="220" alt="Wordle on the main screen"> |
| 帥 | **[Xiangqi](docs/games/xiangqi/README.md)** | 2 | <img src="docs/games/xiangqi/tv-night.png" width="220" alt="Xiangqi on the main screen"> |
| 🎲 | **[Yahtzee](docs/games/yahtzee/README.md)** | 1–8 | <img src="docs/games/yahtzee/tv-night.png" width="220" alt="Yahtzee on the main screen"> |
<!-- /games -->

## Hosting on GitHub Pages

`.github/workflows/pages.yml` runs on every push to `main`. It installs Rust, the `wasm32-unknown-unknown` target and wasm-bindgen-cli, runs the rules tests, builds the wasm and deploys the site. The build output is never committed.

One-time setup: in the repository go to **Settings → Pages → Build and deployment** and set **Source** to **GitHub Actions**. The site is then served at `https://<user>.github.io/CouchLink/`.

### Phones on mobile data (TURN)

Phones on the same Wi-Fi as the main screen link directly. A phone on mobile data usually needs a TURN relay. The site reads its relay settings at deploy time from the repository's **Settings → Secrets and variables → Actions**:

| Name | Kind | Value |
| --- | --- | --- |
| `TURN_CREDENTIALS_URL` | Secret | A URL that returns ICE servers as JSON, such as Metered.ca's TURN credentials URL with its API key |
| `TURN_URLS` | Variable | Or a fixed server: comma-separated `turn:` / `turns:` URLs |
| `TURN_USERNAME` | Variable | Username for those URLs |
| `TURN_CREDENTIAL` | Secret | Password for those URLs |

The values end up in the published page, because browsers need them to use the relay. Use credentials meant for browsers, such as Metered's API-key URL, which hands out short-lived ones. On a phone, the ⋯ menu shows whether it is linked directly or through the relay. Add `?relay=1` to a page's URL to force the relay, or run `RELAY=1 node tests/e2e/peer.mjs` after putting the same settings in `js/config.js` locally.

## Developing

The rules of every game are written in Rust and compiled to WebAssembly; the pages, rendering and networking are plain HTML/CSS/JS. Only the main screen runs the rules. Phones just draw the views the main screen sends them.

Build the wasm into `pkg/` (not committed), then serve the folder with any static server:

```sh
scripts/build.sh            # needs Rust, the wasm32-unknown-unknown target and wasm-bindgen-cli 0.2.130
scripts/build-docker.sh     # the same, inside a Rust container
python3 -m http.server 8000
```

A game's built-in content (cards, questions, words, songs) lives as JSON packs in `content/<id>/`, listed in `content/<id>/packs.json`, and is embedded into the crate at build time; edit or add a pack there without touching Rust, and the host's phone shows a toggle per pack in the setup. See [content/README.md](content/README.md).

Add `?local=1` to the URL (e.g. `http://localhost:8000/host.html?local=1`) to link tabs of one browser through `BroadcastChannel` instead of the network. Each tab is then its own phone, so a main-screen tab and several phone tabs side by side make a full table.

Tests:

```sh
cargo test --manifest-path rust/Cargo.toml --workspace   # rules
node tests/e2e/battleship.mjs                            # main screen + phones in headless Chrome/Edge (build first)
node tests/e2e/harness.mjs <game-id> <players>           # screenshot every screen of a fresh game
```

### Layout

```
index.html            landing page (host or join)
host.html             the main screen
play.html             the phone controller
js/net.js             PeerJS + local transports
js/host.js            rooms, players, lobby; keeps the game state (the main screen is authoritative)
js/logic.js           loads each game's wasm rules for the main screen
js/play.js            phone shell: join, reconnect, lobby, menu
js/games/index.js     game registry
js/games/<id>.js      a game's main-screen and phone renderers
rust/core             the Game trait, JSON bridge, wasm export macro, seeded RNG
rust/content          content packs: embeds content/<id>/*.json into a game crate, shared pack type
content/<id>/         a game's built-in cards, questions or words as JSON packs (see content/README.md)
js/packs.js           the setup's pack toggles (host's phone) and pack chips (main screen)
rust/games/<id>       a game's rules, one crate per game, with cargo tests
scripts/              wasm build
tests/e2e/            headless browser harness and play-throughs
vendor/               PeerJS and qrcode-generator (MIT)
```

### Adding a game

1. **Rules**: a crate in `rust/games/<id>` named `couchlink-<id>` (`crate-type = ["cdylib", "rlib"]`) that implements `couchlink_core::Game` and ends with `export_game!(MyGame);`. The workspace picks it up automatically. See `rust/core/src/lib.rs` for the contract and `rust/games/battleship` for a full example:
   - `setup(players, seed)` builds the state. It must have a top-level `order` with the seated pids, and keep an `Rng` for any randomness.
   - `action(state, pid, action)` applies one phone action. Illegal or out-of-turn actions change nothing.
   - `public_view(state)` is the main screen. It never holds hidden information.
   - `private_view(state, pid)` is one phone: the table plus that player's secrets and whatever its buttons need, such as legal moves. Unseated pids get a spectator view.
   - Bots: set `const BOTS: bool = true` and implement `bot(state, pid)`, returning one legal action for that seat or `None`. The main screen calls it about once a second for bot seats: seats filled from the lobby, and seats of players who left mid-game. `couchlink_core::bot_playout` plays a whole game with bots, which makes a good test.
2. **Renderers**: `js/games/<id>.js` exporting `{ id, name, blurb, players: [min, max], renderTV, renderPhone }`. Add the id, name and icon to `scripts/gen-registry.py` and run `python scripts/gen-registry.py`, which writes `js/games/index.js` and the games table above. Renderers get `ctx.players[pid].bot` to mark bot seats. A module may set `botDelay` (ms between bot moves, default 1100) when its animations take longer.
3. **Tests**: cargo tests for the rules, including that `public_view` leaks nothing.

Day / Night: every device has a toggle (TV header, landing page, phone menu) and follows the system setting until it is used. All colours come from the tokens at the top of `css/couchlink.css`, so a game's stylesheet uses those tokens, or defines its own under both `[data-theme=day]` and `[data-theme=night]`.

Design rules: the main screen is the public table and the phone is your hand. Where a game has dice, the phone is the dice (tap to roll). Big moments play out on the main screen, and the affected player's phone vibrates.
