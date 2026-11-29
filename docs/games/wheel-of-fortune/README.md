# Wheel of Fortune

**1–8 players (3 is classic).** Flick the wheel on your phone, call letters and solve the phrase on the main screen. The highest bank wins.

| Night | Day |
| --- | --- |
| <img src="tv-night.png" alt="The main screen at night: the wheel, the puzzle board with its category and the contestants' money" width="420"> | <img src="tv-day.png" alt="The main screen by day: the wheel, the puzzle board with its category and the contestants' money" width="420"> |

<p>
  <img src="phone-spin.png" alt="A phone on its turn: flick the wheel, buy a vowel or solve" width="200">
  <img src="phone-solve.png" alt="A phone filling the blanks to solve the puzzle" width="200">
  <img src="phone-watch-night.png" alt="A phone watching another player's turn in night mode" width="200">
</p>

## On the main screen

The wheel on the left: 24 wedges of cash, a big top wedge (2,500, then 3,500, then 5,000), two Bankrupts, a Lose a Turn and a Free Spin. When someone spins, it turns past its pegs with a tick each, the pointer flicks, and it slows to a stop on a wedge. Next to it the puzzle board: four rows of fourteen tiles with the category above. Called letters light up one tile at a time and turn over. The alphabet below shows which letters were found and which missed, and a banner tells what just happened. Along the bottom every contestant's round money and bank, with Free Spin tokens as a star and the player on turn outlined. Bankrupt shakes your seat, and a solve turns the whole board over and banks the money. In the bonus round a sealed envelope takes the wheel's place, and it opens on the final scores.

## On your phone

- **Your turn:** flick the wheel (or tap it, or the **Spin** button). A harder flick spins longer, but where it lands is up to the wheel. Or **Buy a vowel**, or **Solve**.
- **After a cash wedge:** call a consonant on the keyboard; used letters are marked.
- **Solving:** fill the blanks with the same keyboard, then **Solve!**
- **Bonus round:** pick three consonants and a vowel, then fill the blanks for your one try (or pass).
- **Waiting:** the board and the letters called. Your phone buzzes when your turn comes, on Bankrupt and Lose a Turn, and on every solve.

## Rules

- Each round is one puzzle from the built-in list (over 350, in 15 categories). Turns go round the table; each round starts one seat further.
- **Spin**, then call a consonant: every place it shows up earns the wedge's value in round money, and you go again. None, and the turn passes. Bankrupt loses your round money and the turn; Lose a Turn passes it; Free Spin gives you a token and another spin. When only vowels are left, the wheel is closed.
- **Buy a vowel** for 250 of your round money and keep the turn if it is there. With only vowels left and less than 250, it is free.
- **Solve:** right banks your round money (at least 1,000) and ends the round; the others lose their round money. Wrong passes the turn. Whoever finds the last letter solves it too.
- A Free Spin token is used up by itself to keep your turn after a missed letter, Lose a Turn or a wrong solve, but not on Bankrupt.
- The host picks 3, 4 or 5 puzzles and the bonus round on or off. In the bonus round the leader gets a short puzzle with R, S, T, L, N and E shown, picks three consonants and a vowel, and has one try to win the envelope (10,000 to 40,000). Highest bank wins.

## Bots

A bot only knows what its phone shows: the board, the letters called, the wrong solves, the category and its own money. Until enough of the board shows (each bot has its own eye, between a quarter and a half of the letters) it calls the most common consonant left. After that it thinks of the puzzles it knows (each bot knows about 70 % of the list) that fit, calls the consonant that fills the most blanks in them, buys a useful vowel when it has money to spare, and solves once one puzzle is left and most of it shows. With only vowels left it buys them. In the bonus round it picks letters the same way and solves only when it is sure, now and then blanking under the lights. A bot in the host seat starts the game and moves on after each puzzle.

## Code

| Part | Where |
| --- | --- |
| Rules (Rust → wasm) | [rust/games/wheel-of-fortune](../../../rust/games/wheel-of-fortune/src/lib.rs) |
| Puzzle list | [rust/games/wheel-of-fortune/src/puzzles.rs](../../../rust/games/wheel-of-fortune/src/puzzles.rs) |
| Main screen and phone renderers | [js/games/wheel-of-fortune.js](../../../js/games/wheel-of-fortune.js) |
| Play-through | [tests/e2e/wheel-of-fortune.mjs](../../../tests/e2e/wheel-of-fortune.mjs) |

Refresh the screenshots with `node tests/e2e/wheel-of-fortune.mjs --screenshots`.
