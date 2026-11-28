# CouchLink

Party and board games where **the TV is the table and your phone is your hand**.

Open CouchLink on a TV or laptop, scan the QR code with your phones, and play. Phones link straight to the TV over WebRTC (via [PeerJS](https://peerjs.com)), so it runs as a plain static site with no server and no installs.

## Play

1. On the TV: open the site and pick **Host on this screen**.
2. On each phone: scan the QR code, or open the site and type the 4-letter room code.
3. The first phone to join picks the game.

Phones that drop out (screen lock, refresh) rejoin as the same player automatically.

## Games

| Game | Players | Status |
| --- | --- | --- |
| Battleship | 2 | Playable |
| Stratego, Picture Poker, Monopoly, Catan, Risk, Triominos, Dominoes, Rolit, Chess, Xiangqi, Go, Snakes & Ladders | – | Coming soon |

## Hosting on GitHub Pages

Settings → Pages → *Deploy from a branch* → `main` / root. The site will be at `https://<user>.github.io/CouchLink/`.

## Developing

Any static file server works:

```sh
python3 -m http.server 8000
```

Add `?local=1` to the URL (e.g. `http://localhost:8000/host.html?local=1`) to link tabs of one browser through `BroadcastChannel` instead of the network — handy for testing with a TV tab and several phone tabs side by side.

Rules tests: `node tests/battleship.test.mjs`

### Layout

```
index.html          landing page (host or join)
host.html           the TV
play.html           the phone controller
js/net.js           PeerJS + local transports
js/host.js          rooms, players, lobby, game state (the TV is authoritative)
js/play.js          phone shell: join, reconnect, lobby, menu
js/games/index.js   game registry and the game module contract
js/games/*.js       one file per game
vendor/             PeerJS and qrcode-generator (MIT)
```

### Adding a game

A game is one module exporting `setup`, `action`, `publicView`, `privateView`, `renderTV` and `renderPhone` (see `js/games/index.js`). The TV keeps the state and runs `action` for every phone input; the TV only ever renders the public view, and each phone gets only its own private view, so hidden information never leaves the TV.
