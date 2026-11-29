# Rock Paper Scissors

**2–8 players.** A knockout tournament. Pick your throw in secret on your phone; both hands are revealed on the main screen at the same moment.

| Night | Day |
| --- | --- |
| <img src="tv-night.png" alt="The main screen at night: the bracket and a semi-final throw revealed" width="420"> | <img src="tv-day.png" alt="The main screen by day: the bracket and a semi-final throw revealed" width="420"> |

<p>
  <img src="phone-pick.png" alt="A phone with three huge buttons: rock, paper, scissors" width="200">
  <img src="phone-predict.png" alt="A waiting player's phone predicting the winner of the live match" width="200">
  <img src="phone-locked-night.png" alt="A phone with its pick locked in, in night mode" width="200">
</p>

## On the main screen

The bracket on the left, with scores, byes, knocked-out players struck through and the live match outlined in gold. On the right, the live match: both players, their wins so far and their earlier throws. While players choose, the main screen only shows who has locked in. Once both have thrown it counts down "Rock… Paper… Scissors… Shoot!" and reveals both hands at once, with the winner of the throw highlighted. A finished match stays on screen for a moment before the next one comes up, and the champion gets a trophy and confetti. Prediction points show along the bottom.

## On your phone

- **Rules:** before the tournament any player picks how long each match is (one throw, best of 3 or best of 5) and whether to add Lizard and Spock, then taps **Start the tournament**.
- **Your match:** three huge buttons (five with Lizard and Spock). Tap one and it locks in; the phone says when your opponent has picked. Your phone buzzes on each beat of the countdown, shows the result, and buzzes again if you lost the throw.
- **Waiting or knocked out:** your phone says where you are in the bracket. Until the first point of the live match is won you can predict its winner; a right guess scores a prediction point, just for fun.
- **Champion:** the winner's phone celebrates; anyone can tap **New tournament** to go back to the rules.

## Rules

- A single-elimination bracket, seeded at random. When the number of players is not 2, 4 or 8, some players get a bye into the second round; byes are spread over the bracket.
- Matches are played one at a time, in bracket order, so everyone watches every throw on the main screen.
- Both players pick in secret. A pick cannot be changed once locked in, and the throw resolves when both have picked. Rock beats scissors, scissors beats paper, paper beats rock. A tie is thrown again and does not count.
- With Lizard and Spock: scissors cuts paper, paper covers rock, rock crushes lizard, lizard poisons Spock, Spock smashes scissors, scissors decapitates lizard, lizard eats paper, paper disproves Spock, Spock vaporizes rock, and rock crushes scissors.
- The first to win 1, 2 or 3 throws (one throw, best of 3, best of 5) wins the match and moves on. The winner of the final is the champion.

## Bots

Bots can fill any seat, so one person can play a tournament against bots. A bot throws as soon as its match is live. It never sees its opponent's pick: it only looks at the throws already revealed in the match, and since people often repeat themselves, it leans slightly towards a hand that beats its opponent's last throw (four times in ten, but not right after a tie), otherwise it picks at random. Bots don't predict, and a table of only bots starts its own tournament.

## Code

| Part | Where |
| --- | --- |
| Rules (Rust → wasm) | [rust/games/rps](../../../rust/games/rps/src/lib.rs) |
| TV and phone renderers | [js/games/rps.js](../../../js/games/rps.js) |
| Play-through | [tests/e2e/rps.mjs](../../../tests/e2e/rps.mjs) |

Refresh the screenshots with `node tests/e2e/rps.mjs --screenshots`.
