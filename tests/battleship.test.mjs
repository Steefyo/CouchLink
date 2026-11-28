// Rules check for Battleship: node tests/battleship.test.mjs
import assert from 'node:assert/strict';
import bs, { randomFleet, fleetValid, shipCells } from '../js/games/battleship.js';

for (let i = 0; i < 500; i++) assert.ok(fleetValid(randomFleet()), 'random fleets are legal');

const s = bs.setup([{ pid: 'a' }, { pid: 'b' }]);
assert.equal(s.phase, 'place');

// Illegal move (off board) is ignored.
const before = JSON.stringify(s.sides.a.ships);
bs.action(s, 'a', { type: 'move', ship: 'carrier', r: 0, c: 8, dir: 'h' });
assert.equal(JSON.stringify(s.sides.a.ships), before);

bs.action(s, 'a', { type: 'ready' });
assert.equal(s.phase, 'place');
bs.action(s, 'b', { type: 'ready' });
assert.equal(s.phase, 'fire');

// The TV view never leaks unsunk ships.
assert.equal(bs.publicView(s).boards.b.sunk.length, 0);
// A phone sees only its own fleet.
assert.ok(bs.privateView(s, 'a').fleet.length === 5 && !('fleet' in bs.publicView(s)));

// Out-of-turn shots are ignored.
bs.action(s, 'b', { type: 'fire', r: 0, c: 0 });
assert.equal(s.sides.a.shots.length, 0);

// Player a sinks everything; b always misses somewhere fresh.
const targets = s.sides.b.ships.flatMap(shipCells);
const bCells = new Set(s.sides.a.ships.flatMap(shipCells).map(([r, c]) => r * 10 + c));
const misses = [];
for (let k = 0; k < 100; k++) if (!bCells.has(k)) misses.push([Math.floor(k / 10), k % 10]);
for (const [r, c] of targets) {
  if (s.phase !== 'fire') break;
  bs.action(s, 'a', { type: 'fire', r, c });
  if (s.phase === 'fire') bs.action(s, 'b', { type: 'fire', r: misses[0][0], c: misses.shift()[1] });
}
assert.equal(s.phase, 'over');
assert.equal(s.winner, 'a');
assert.equal(bs.publicView(s).boards.b.sunk.length, 5, 'fleets revealed at the end');

bs.action(s, 'b', { type: 'rematch' });
assert.equal(s.phase, 'place');
assert.equal(s.order[0], 'b', 'other player starts the rematch');
JSON.stringify(s); // state must stay serialisable

console.log('battleship: all checks passed');
