// Links a phone to the main screen over the real network (PeerJS + WebRTC), not
// ?local=1. Needs internet.
//   node tests/e2e/peer.mjs
//   RELAY=1 node tests/e2e/peer.mjs   force relayed links: checks the TURN
//                                     server set in js/config.js works
import assert from 'node:assert/strict';
import { startSession } from './harness.mjs';

const relay = !!process.env.RELAY;
const s = await startSession({ players: 1, peer: true, relay });
try {
  const [ann] = s.phones;
  await ann.click('[data-addbot]');
  await ann.click('[data-start="battleship"]:not([disabled])');
  await ann.click('[data-a="ready"]', 15000);
  await ann.until(`document.body.innerText.includes('Your turn')`, 15000);
  await ann.click('[data-menu]');
  const route = await ann.until(`document.querySelector('[data-route]')?.textContent`, 10000);
  console.log('phone menu:', route);
  assert.match(route, relay ? /through a relay/ : /Linked to the main screen (directly|through a relay)/);
  const errors = s.logs().split('\n').filter((l) => /\[exception\]/.test(l));
  assert.deepEqual(errors, [], 'no page errors');
  console.log('peer e2e: ok');
} finally {
  await s.close();
}
