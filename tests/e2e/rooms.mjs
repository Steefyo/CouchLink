// Room lifecycle: bots, leaving, closed tabs, and an emptied room.
//   node tests/e2e/rooms.mjs
import assert from 'node:assert/strict';
import { startSession } from './harness.mjs';

const seatsOnTV = (s) => s.tv.eval(`[...document.querySelectorAll('.lb-seat:not(.empty)')].map((x) => x.querySelector('b').textContent)`);

// 1. Single player: one phone adds a bot and plays Battleship against it.
{
  const s = await startSession({ players: 1 });
  try {
    const [ann] = s.phones;
    assert.equal(await s.tv.eval(`document.querySelectorAll('.lb-seat').length`), 10, 'all ten seats show');
    await ann.click('[data-addbot]');
    await s.tv.until(`document.querySelectorAll('.lb-seat.bot').length === 1`);
    await ann.click('[data-start="battleship"]:not([disabled])');
    await ann.click('[data-a="ready"]');
    await ann.until(`document.body.innerText.includes('Your turn')`, 10000);
    await ann.click('.bs-grid.aim .bs-c[data-r="0"][data-c="0"]');
    await ann.click('[data-a="fire"]:not([disabled])');
    // The bot fires back by itself and it is Ann's turn again.
    await s.tv.until(`/Robo fires at/.test(document.body.innerText)`, 10000);
    await ann.until(`document.body.innerText.includes('Your turn')`, 10000);
    console.log('single player vs bot: ok');
  } finally {
    await s.close();
  }
}

// 2. Leaving: in the lobby the seat frees at once; mid-game a bot takes over.
{
  const s = await startSession({ players: 3 });
  try {
    const [ann, ben, cas] = s.phones;
    await cas.click('[data-menu]');
    await cas.click('[data-m="leave"]');
    await s.tv.until(`document.querySelectorAll('.lb-seat:not(.empty)').length === 2`);
    await cas.until(`document.querySelector('form [name=room]')`);
    await s.sleep(2500); // no reconnect loop: still on the join form, still gone from the main screen
    assert.ok(await cas.eval(`!!document.querySelector('form [name=room]')`));
    assert.deepEqual(await seatsOnTV(s), ['Ann', 'Ben']);
    console.log('leave in lobby: ok');

    await ann.click('[data-start="battleship"]:not([disabled])');
    await ben.click('[data-menu]');
    await ben.click('[data-m="leave"]');
    await ann.until(`document.body.innerText.includes('A bot plays their seat')`, 5000);
    await ann.click('[data-a="ready"]');
    await ann.until(`document.body.innerText.includes('Your turn')`, 10000); // the bot readied up too
    console.log('leave mid-game, bot takes over: ok');

    // Back to the lobby: the bot that stood in for Ben goes away.
    await ann.click('[data-menu]');
    await ann.click('[data-m="lobby"]');
    await s.tv.until(`document.querySelector('.lb')`);
    assert.deepEqual(await seatsOnTV(s), ['Ann']);
    console.log('back to lobby: ok');
  } finally {
    await s.close();
  }
}

// 3. Closing the tab removes the player from the lobby after the grace period,
//    and the last person leaving empties the room.
{
  const s = await startSession({ players: 2 });
  try {
    const [ann, ben] = s.phones;
    await ann.click('[data-addbot]');
    await ben.closeTab();
    await s.tv.until(`document.querySelectorAll('.lb-seat.off').length === 1`, 5000);
    await s.tv.until(`document.querySelectorAll('.lb-seat:not(.empty)').length === 2`, 30000);
    console.log('closed tab leaves the lobby: ok');
    await ann.click('[data-menu]');
    await ann.click('[data-m="leave"]');
    await s.tv.until(`document.querySelectorAll('.lb-seat:not(.empty)').length === 0`, 5000);
    console.log('last one out empties the room: ok');
  } finally {
    const errors = s.logs().split('\n').filter((l) => /\[(exception|error)\]/.test(l));
    await s.close();
    assert.deepEqual(errors, [], 'no page errors');
  }
}
// 4. A locked phone (frozen tab): the main screen notices the silence, and the phone
//    takes its seat back when it wakes up.
{
  const s = await startSession({ players: 2 });
  try {
    const [, ben] = s.phones;
    await ben.send('Page.setWebLifecycleState', { state: 'frozen' });
    await s.tv.until(`document.querySelectorAll('.lb-seat.off').length === 1`, 25000);
    await ben.send('Page.setWebLifecycleState', { state: 'active' });
    await s.tv.until(`document.querySelectorAll('.lb-seat.off').length === 0 && document.querySelectorAll('.lb-seat:not(.empty)').length === 2`, 20000);
    console.log('frozen phone drops and comes back: ok');
  } finally {
    await s.close();
  }
}
// 5. A game can't start with more people than it seats.
{
  const s = await startSession({ players: 3 });
  try {
    const [ann] = s.phones;
    assert.ok(await s.tv.eval(`document.querySelector('[data-game="battleship"]').classList.contains('wait')`));
    assert.match(await s.tv.eval(`document.querySelector('[data-game="battleship"]').innerText`), /max 2|too many players/i);
    // The preview on the main screen can't start it either.
    await s.tv.click('[data-pick="battleship"]');
    assert.ok(await s.tv.eval(`document.querySelector('.lb-hero [data-start="battleship"]').disabled`));
    assert.match(await s.tv.eval(`document.querySelector('.lb-hero').textContent`), /Too many players \(max 2\)/);
    assert.ok(await ann.eval(`document.querySelector('[data-start="battleship"]').disabled`));
    await ann.eval(`document.querySelector('[data-start="battleship"]').disabled = false; document.querySelector('[data-start="battleship"]').click()`);
    await s.sleep(800);
    assert.ok(await s.tv.eval(`!!document.querySelector('.lb')`), 'still in the lobby');
    console.log('too many players: ok');
  } finally {
    await s.close();
  }
}
// 6. Voting: everyone votes, the most-voted game starts once all have voted.
{
  const s = await startSession({ players: 2 });
  try {
    const [ann, ben] = s.phones;
    await ann.click('[data-pickmode="vote"]');
    await ben.until(`document.querySelector('[data-vote="chess"]')`);
    await ann.click('[data-vote="chess"]:not([disabled])');
    await s.tv.until(`document.body.innerText.includes('1 of 2 voted')`);
    await s.tv.until(`document.querySelectorAll('[data-game="chess"] .lb-vote').length === 1`);
    await s.tv.until(`document.querySelector('[data-hero="chess"]')?.textContent.includes('Leading the vote')`);
    await ben.click('[data-vote="chess"]:not([disabled])');
    await s.tv.until(`!document.querySelector('.lb') && document.querySelector('.brand .muted')?.textContent.includes('Chess')`);
    await ann.click('[data-menu]');
    assert.ok(await ann.eval(`!!document.querySelector('[data-m="sound"]')`), 'sound switch in the menu');
    console.log('voting: ok');
  } finally {
    await s.close();
  }
}
// 7. Too few people: "Fill with bots & start" adds just enough bots (Bridge
//    seats exactly 4) and starts, from the lead phone or the main screen.
{
  const s = await startSession({ players: 2 });
  try {
    const [ann, ben] = s.phones;
    assert.ok(!(await ben.eval(`!!document.querySelector('[data-fillstart]')`)), 'only the lead phone can fill');
    assert.equal(await ann.eval(`!!document.querySelector('[data-fillstart="battleship"]')`), false, 'Battleship fits already');
    await ann.click('[data-open="bridge"]');
    assert.match(await ann.eval(`document.querySelector('.pl-sheet [data-fillstart="bridge"]').textContent`), /Fill with 2 bots/);
    await ann.click('.pl-sheet [data-fillstart="bridge"]');
    await s.tv.until(`document.querySelector('.brand .muted')?.textContent.includes('Bridge')`);
    assert.equal(await s.tv.eval(`JSON.parse(sessionStorage.getItem('couchlink-host')).players.filter((p) => p.bot).length`), 2, 'two bots added');
    console.log('fill with bots from the phone: ok');
    await ann.click('[data-menu]');
    await ann.click('[data-m="lobby"]');
    await s.tv.until(`document.querySelector('.lb')`);
    // Now with the bots seated, Mahjong (exactly 4) fits; back to 2 people for the main screen.
    for (const b of await s.tv.eval(`[...document.querySelectorAll('[data-kick]')].map((x) => x.dataset.kick)`)) await s.tv.click(`[data-kick="${b}"]`);
    await s.tv.until(`document.querySelectorAll('.lb-seat.bot').length === 0`);
    await s.tv.click('[data-pick="mahjong"]');
    await s.tv.click('.lb-hero [data-fillstart="mahjong"]');
    await s.tv.until(`document.querySelector('.brand .muted')?.textContent.includes('Mahjong')`);
    console.log('fill with bots from the main screen: ok');
  } finally {
    await s.close();
  }
}
console.log('rooms e2e: ok');
