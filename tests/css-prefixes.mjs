// Each game's stylesheet must own its class prefix and its theme variables:
// all game styles stay loaded once used, so two games sharing a prefix
// (Rolit and Roulette both used rl-) restyle each other.
//   node tests/css-prefixes.mjs
import { readFileSync, readdirSync } from 'node:fs';

const dir = 'css/games';
const prefixes = new Map(); // "rl" -> Set of game ids
const vars = new Map(); // "--rl-felt" set at theme level -> Set of game ids
const add = (m, k, id) => (m.get(k) || m.set(k, new Set()).get(k)).add(id);
for (const f of readdirSync(dir).filter((f) => f.endsWith('.css'))) {
  const id = f.slice(0, -4);
  const css = readFileSync(`${dir}/${f}`, 'utf8').replace(/\/\*[\s\S]*?\*\//g, '');
  // Prefixed classes like .ab-board that start a selector (modifiers chained
  // onto another class, like .ab-card.from-n, don't count).
  for (const [, p] of css.matchAll(/(?:^|[\s,>+~(])\.([a-z][a-z0-9]{1,4})-[a-z0-9]/gm)) add(prefixes, p, id);
  // Custom properties set on :root, html, body or [data-theme=…].
  for (const [, sel, body] of css.matchAll(/([^{}]+)\{([^{}]*)\}/g)) {
    const top = sel.split(',').some((s) => /^\s*(:root|html|body|\[data-theme=\w+\])\s*$/.test(s));
    if (top) for (const [, v] of body.matchAll(/(--[\w-]+)\s*:/g)) add(vars, v, id);
  }
}
// Prefixes shared by the platform itself (couchlink.css) are fine to reuse.
const shared = new Set(['cl', 'tv', 'lb', 'ph', 'demo', 'btn', 'av', 'is', 'has']);
const bad = [];
for (const [p, ids] of prefixes) if (ids.size > 1 && !shared.has(p)) bad.push(`.${p}- used by ${[...ids].join(', ')}`);
for (const [v, ids] of vars) if (ids.size > 1) bad.push(`${v} set by ${[...ids].join(', ')}`);
if (bad.length) { console.log(bad.join('\n')); process.exit(1); }
console.log('css prefixes: ok');
