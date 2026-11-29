# The Game of Life

**2–6 players.** Spin your way down a winding life path, from your first day to retirement. The richest retiree wins.

| Night | Day |
| --- | --- |
| <img src="tv-night.png" alt="The main screen at night: the life path with every car, the spinner and everyone's money" width="420"> | <img src="tv-day.png" alt="The main screen by day: the life path with every car, the spinner and everyone's money" width="420"> |

<p>
  <img src="phone-route.png" alt="A phone choosing between college and a career" width="200">
  <img src="phone-career.png" alt="A phone picking a career or a house" width="200">
  <img src="phone-spin.png" alt="A phone with the spinner, ready to spin" width="200">
  <img src="phone-life-night.png" alt="A phone at night showing money, career, family and action cards" width="200">
</p>

## On the main screen

The whole life path: College and Career lanes at the start, then the long road with its two forks (Family Way or Wanderlust, Easy Street or the High Road), down to Retire. Each player is a car in their colour, with a peg for themselves, their partner and every child. The spinner sits beside the board with coloured dots on the numbers people invested in, above the status line, what the current space does, and every player's cash, career, salary, family, houses, cover, loans and how many action cards they hold. Paydays, weddings, babies, new careers, houses, gambles and retirements pop up over the board.

## On your phone

- **Your turn:** tap or flick the spinner. It spins on your phone and on the main screen, and your car drives off.
- **Decisions:** college or career, which route at a fork, which career, which house, insurance and investments. Each one comes as big buttons.
- **Your life:** cash, salary, loans, career, family, houses, cover and investment numbers.
- **Action cards:** face-down cards only you can see. Play them before you spin.
- Your phone buzzes on your turn and on the big moments: weddings, babies, careers, houses, big wins and bills, and loans.

## Rules

- Everyone starts with $20,000. On the first turn choose **College** ($40,000 tuition, then pick one of three degree careers at Graduation) or **Career** (straight to the Job Fair: one of two careers, lower salaries).
- Spin 1–10 and move. **Paydays** pay your salary whenever you pass or land on one, minus $1,000 interest per loan.
- **Stops** end your move: Graduation, Job Fair, Wedding (spin; every other player gives $1,000 per point), Buy a House (pick one of two; mandatory) and Retire. At a **fork** you pick a route, then finish your move.
- Spaces: life events (gain or lose money, some per child), babies and twins (up to five kids), action cards, pay rises, the insurance office (car cover $8,000, home cover $15,000), the investment desk ($30,000 for a number; it pays you $8,000 whenever anyone spins it), open houses (buy another house), disasters (paid unless you have the matching cover) and gambles (spin again: 6 or more wins).
- When you run short, the bank lends you $10,000 at a time. Repay a loan for $10,000 before any spin.
- Action cards: Tailwind (+3 on your next move), Side Hustle, Pay Rise, Windfall, Family Fund, Cover Voucher and Market Tip.
- **Retirement:** spin once per house to sell it (1–5 the low price, 6–10 the high price), repay your loans, collect $25,000 per child and $10,000 per unplayed action card, plus a bonus by arrival: $80,000, $50,000, $30,000, $20,000, then $10,000. Your investments keep paying while the others finish. When everyone has retired, the most cash wins.

## Bots

Bots usually go to college, take the highest-paying career, and take the risky route at a fork when they are well behind the leader or rich enough to shrug off a loss. They buy the best house they can afford while keeping a cash reserve, buy a second house only with plenty to spare, take insurance and investments when they are cheap compared with their cash, play their action cards and repay loans when they have spare money.

## Code

| Part | Where |
| --- | --- |
| Rules (Rust → wasm) | [rust/games/game-of-life](../../../rust/games/game-of-life/src/lib.rs) |
| TV and phone renderers | [js/games/game-of-life.js](../../../js/games/game-of-life.js) |
| Play-through | [tests/e2e/game-of-life.mjs](../../../tests/e2e/game-of-life.mjs) |

Refresh the screenshots with `node tests/e2e/game-of-life.mjs --screenshots`.
