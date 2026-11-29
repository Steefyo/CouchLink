# Bridge

**4 players** (bots fill any empty seats, so one to four people can play). Contract bridge, North–South against East–West: bid on your phone, play the tricks on the main screen. Scored as Chicago, four deals a round.

| Night | Day |
| --- | --- |
| <img src="tv-night.png" alt="The main screen at night: dummy face up, a trick on the table, the contract and the score sheet" width="420"> | <img src="tv-day.png" alt="The main screen by day: dummy face up, a trick on the table, the contract and the score sheet" width="420"> |

<p>
  <img src="phone-bid.png" alt="A phone with the bidding box open" width="200">
  <img src="phone-dummy.png" alt="Declarer's phone, choosing a card from dummy" width="200">
  <img src="phone-play-night.png" alt="A phone in night mode on its turn, with the legal cards lit" width="200">
</p>

## On the main screen

The four seats around the table, each with its player, compass point, vulnerability and role (dealer, declarer, dummy); the seat whose turn it is is outlined. Hidden hands show only as card backs. During the auction the middle holds the bidding table, call by call. Once the opening lead is down, dummy's hand lies face up at its seat in suit columns and shrinks as it is played, and the trick builds up in the middle, the winning card outlined. The final contract, and making it or going down, play out large over the table. When a deal ends, every hand is turned face up with its high-card points beside a breakdown of the score. Alongside: the deal number, who is vulnerable, the contract with both sides' tricks against the target, the bidding, and the Chicago score sheet with the part scores carried.

## On your phone

- **Your hand**, sorted by suit, with your high-card points during the auction.
- **Bidding:** on your turn the bidding box opens with every bid that is still legal, plus Pass, Double (X) and Redouble (XX) when they are allowed. Tap a call, then confirm it.
- **Playing:** on your turn the cards you may play are lit. Tap one to pick it, then tap it again or **Play**. As declarer you also play dummy's cards: when it is dummy's turn, dummy's hand lights up on your phone. As dummy your phone shows your cards and the trick while your partner plays them.
- **The small table** shows the trick so far, the tricks won by your side and theirs, and how many you need.
- After a deal: made or down, the score and its breakdown, both sides' totals, and **Next deal**. After four deals, **New round**.
- Your phone vibrates when it is your turn, when you become declarer or make the opening lead, and when a deal is scored.

## Rules

- A standard 52-card deck, 13 cards each. North–South play against East–West. The dealer calls first; the deal moves one seat clockwise each deal.
- **Auction:** each call is a bid (1–7 in ♣ ♦ ♥ ♠ NT, each higher than the last bid), Pass, Double (only the opponents' last bid, not yet doubled) or Redouble (only a double of your side's bid). Three passes after a bid end the auction; four passes at the start pass the deal out and the same dealer deals again. A new bid cancels any double.
- **Contract:** the last bid. Declarer is the player of that side who first named its strain; their partner is dummy. The player on declarer's left leads, then dummy goes face up and declarer plays both hands.
- **Play:** follow suit if you can, otherwise play any card. The highest trump wins the trick, else the highest card of the suit led. The winner leads next.
- **Scoring (Chicago):** four deals a round. Vulnerability: nobody on deal 1, the dealer's side on deals 2 and 3, both on deal 4.
  - Contract tricks: ♣ ♦ 20 each, ♥ ♠ 30 each, NT 40 for the first and 30 after; doubled ×2, redoubled ×4. They count toward game.
  - Part scores carry over within the round; reaching 100 trick points makes a game, worth 300 (500 vulnerable), and wipes both sides' part scores. A part score made on deal 4 that does not complete a game earns 100.
  - Overtricks: their trick value undoubled; 100 each doubled (200 vulnerable), twice that redoubled. Making a doubled contract adds 50, redoubled 100.
  - Slams: small slam 500 (750 vulnerable), grand slam 1000 (1500 vulnerable).
  - Undertricks: 50 each (100 vulnerable). Doubled, not vulnerable: 100, 300, 500, then 300 more each; vulnerable: 200, then 300 more each. Redoubled: twice the doubled figures.
  - After four deals the side with more points wins the round; **New round** deals four more.
- Simplifications: no honours bonuses, no claims, no undo, and no rubber scoring.

## Bots

Bots can take any seat, and a bot plays for anyone who leaves. They bid a modest Standard American: points are high cards plus length (shortness once a fit is found), 1NT shows 15–17 and 2NT 20–21 balanced, other hands with 13+ points open their longer five-card major or longer minor, weak twos and three-level preempts show a good long suit; partners raise with three-card major support (6–9, 10–12 limit, 13+ game), bid a new four-card suit or 1NT/2NT/3NT by strength, and use Stayman over 1NT. They overcall with a good five-card suit, make takeout doubles and 1NT overcalls, double for penalty when the defence looks strong, and otherwise place the contract from the points and fit partner has shown (game at 25, slam only on promised strength). In play, declarer ruffs in the short trump hand, draws trumps, cashes sure winners when that is safe and sets up long suits; defenders lead partner's suit, the top of a sequence or fourth best, play second hand low, third hand high, cover an honour with an honour, win cheaply in fourth seat, ruff and overruff, and discard from their weakest suit. A bot only sees its own hand, dummy once it is down, the cards played and the bidding.

## Code

| Part | Where |
| --- | --- |
| Rules (Rust → wasm) | [rust/games/bridge](../../../rust/games/bridge/src/lib.rs) |
| TV and phone renderers | [js/games/bridge.js](../../../js/games/bridge.js) |
| Play-through | [tests/e2e/bridge.mjs](../../../tests/e2e/bridge.mjs) |

Refresh the screenshots with `node tests/e2e/bridge.mjs --screenshots`.
