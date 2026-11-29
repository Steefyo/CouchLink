# Werewolf

**5–8 players.** Secret roles on your phones, wolves hunting by night, a vote by day. The main screen is the narrator, so nobody has to sit out as moderator.

| Night | Day |
| --- | --- |
| <img src="tv-night.png" alt="The main screen at night: the village circle around the fire, one player dead with their role shown" width="420"> | <img src="tv-day.png" alt="The main screen by day: the village circle with the live vote tally" width="420"> |

<p>
  <img src="phone-vote.png" alt="A phone voting by day, its role hidden behind the hold-to-peek card" width="200">
  <img src="phone-peek.png" alt="The Seer holding the card at night: role, tonight's question and last night's result" width="200">
  <img src="phone-peek-night.png" alt="The same phone in night mode" width="200">
</p>

## On the main screen

The village sits in a circle around the fire, under a starry sky at night and a warm one by day. The middle says what happens now: "Night 2, everyone tap your phone" with how many are done, or "Day 2" with how many have voted. Dead players turn grey and show their role; living players' roles never appear. By day each name collects a live vote count (who voted for whom stays hidden until the vote closes). The side panel narrates: who is left, how many werewolves are still among you, what happened this morning and how yesterday's vote went, ballot by ballot. Big moments take over the screen: dawn with the victim's role flipping over (or "Nobody died tonight"), the village's verdict, and the winner. Bot seats wear a 🤖.

## On your phone

- **Your role** sits behind a striped card: hold it to peek, let go to hide it. Werewolves also see their pack, the Seer their results, the Doctor last night's protection.
- **Night:** every phone shows the same screen, "Tap a name" and a grid of the living. Everyone taps, villagers too, so busy thumbs give nothing away. What your tap means is written under the card.
- **Day:** vote for a name or skip; you can change your vote until it closes. The host (the first player seated) can end the vote early so an absent player never stalls the game.
- **Dead:** your phone vibrates and becomes a ghost view with every role. Ghosts don't vote.

## Rules

- Roles by player count: 5–6 players get 1 werewolf, 7–8 get 2; always one Seer and one Doctor; the rest are Villagers (5: 1/1/1/2, 6: 1/1/1/3, 7: 2/1/1/3, 8: 2/1/1/4). Everyone taps **Got it** after seeing their role, then night falls.
- **Night:** the werewolves pick a victim and must all pick the same player (they can change picks until they agree). The Seer looks at one player and learns whether they are a werewolf. The Doctor protects one player (themself allowed), never the same one two nights running. Villagers tap any name, which does nothing. The night ends when every living player has tapped and the wolves agree.
- **Dawn:** the victim dies and their role is revealed, unless the Doctor protected them.
- **Day:** discuss out loud, then everyone alive votes on their phone. The vote closes when all living players have voted or the host ends it. The name with the most votes is eliminated and its role revealed; a tie, or Skip on top, eliminates nobody.
- The village wins when every werewolf is dead; the werewolves win when they equal or outnumber everyone else. **Play again** deals new roles.

## Bots

Bots play their role with only what their seat may know. Werewolves pick a victim (preferring anyone who voted against a wolf) and follow their pack's newest pick so they always agree; the Seer looks at players it hasn't checked and votes for any wolf it found; the Doctor protects someone, sometimes itself; villagers tap a random name at night. By day, wolves pile onto whoever has votes, and the village votes for players whose past votes hit revealed villagers, follows the tally, and sometimes skips.

## Code

| Part | Where |
| --- | --- |
| Rules (Rust → wasm) | [rust/games/werewolf](../../../rust/games/werewolf/src/lib.rs) |
| TV and phone renderers | [js/games/werewolf.js](../../../js/games/werewolf.js) |
| Play-through | [tests/e2e/werewolf.mjs](../../../tests/e2e/werewolf.mjs) |

Refresh the screenshots with `node tests/e2e/werewolf.mjs --screenshots`.
