// Main-screen fit check: runs each game's demo and, at common TV and laptop
// sizes, reports anything cut off (outside the window, or clipped by a box
// with overflow) and writes screenshots to tests/e2e/out/fit/.
//   node tests/e2e/fit.mjs [ids...] [--sizes=1280x720,1920x1080] [--night]
// A box that crops on purpose (a log dropping old lines) can opt out with data-fit-ok.
import { mkdirSync, writeFileSync } from 'node:fs';
import { startSession } from './harness.mjs';

const args = process.argv.slice(2);
const opt = (k) => args.find((a) => a.startsWith(`--${k}=`))?.split('=')[1];
const SIZES = (opt('sizes') || '1280x720,1366x768,1536x730,1536x864,1920x960,1920x1080,2560x1440')
  .split(',').map((s) => s.split('x').map(Number));
const OUT = 'tests/e2e/out/fit';
mkdirSync(OUT, { recursive: true });

// Runs in the page: elements of the game that are cut off. Only the outermost
// cut-off element of each branch is listed, so one clipped card is one entry.
const MEASURE = `(() => {
  const vw = innerWidth, vh = innerHeight, cut = [];
  const root = document.getElementById('table') || document.querySelector('.tv-game') || document.body;
  const page = document.scrollingElement;
  const pageScroll = page.scrollWidth > vw + 1 || page.scrollHeight > vh + 1;
  const name = (el) => el.tagName.toLowerCase() + (el.id ? '#' + el.id : '') +
    (typeof el.className === 'string' && el.className.trim() ? '.' + el.className.trim().split(/\\s+/).slice(0, 3).join('.') : '');
  const flagged = new Set();
  for (const el of root.querySelectorAll('*')) {
    const r = el.getBoundingClientRect();
    if (r.width < 6 || r.height < 6) continue;
    const cs = getComputedStyle(el);
    if (cs.visibility === 'hidden' || cs.display === 'none' || +cs.opacity === 0) continue;
    // A box that crops on purpose (a log that drops old lines) carries data-fit-ok.
    if (el.closest('[data-fit-ok]')) continue;
    // Things in motion (a falling disc, confetti) are meant to cross edges.
    if (el.getAnimations().some((a) => a.playState === 'running')) continue;
    // Spinning things (a roulette wheel) have a larger box than they look; skip them.
    let p = el, skip = false;
    for (; p && p !== root; p = p.parentElement) {
      if (flagged.has(p) && p !== el) { skip = true; break; }
      const t = getComputedStyle(p).transform;
      if (t && t !== 'none' && !t.startsWith('matrix(1, 0, 0, 1')) { skip = true; break; }
    }
    if (skip) continue;
    const why = [];
    if (r.right > vw + 2 || r.bottom > vh + 2 || r.left < -2 || r.top < -2) why.push('off-screen');
    for (let a = el.parentElement; a && a !== document.body; a = a.parentElement) {
      const s = getComputedStyle(a);
      if (s.overflowX === 'visible' && s.overflowY === 'visible') continue;
      const c = a.getBoundingClientRect();
      if (r.right > c.right + 3 || r.bottom > c.bottom + 3 || r.left < c.left - 3 || r.top < c.top - 3)
        why.push((/auto|scroll/.test(s.overflowX + s.overflowY) ? 'scrolls in ' : 'clipped by ') + name(a));
      break;
    }
    if (why.length) { flagged.add(el); cut.push(name(el) + ' (' + why.join(', ') + ')'); }
  }
  return { pageScroll, cut };
})()`;

const s = await startSession({ players: 0 });
if (args.includes('--night')) await s.theme('night');
const ids = args.filter((a) => !a.startsWith('--'));
const games = ids.length ? ids : await s.tv.eval(`import('./js/games/index.js').then((m) => m.GAMES.map((g) => g.id))`);
const report = {};
try {
  for (const id of games) {
    await s.tv.send('Emulation.setDeviceMetricsOverride', { width: 1280, height: 720, deviceScaleFactor: 1, mobile: false });
    await s.tv.eval(`window.couchlinkDemo(${JSON.stringify(id)})`);
    await s.sleep(7000); // let the bots get the table going
    report[id] = {};
    for (const [w, h] of SIZES) {
      await s.tv.send('Emulation.setDeviceMetricsOverride', { width: w, height: h, deviceScaleFactor: 1, mobile: false });
      await s.sleep(900);
      const m = await s.tv.eval(MEASURE);
      await s.tv.shot(`${OUT}/${id}-${w}x${h}.png`);
      report[id][`${w}x${h}`] = m;
      const bad = m.pageScroll || m.cut.length;
      console.log(`${id} ${w}x${h}: ${bad ? `${m.pageScroll ? 'PAGE SCROLLS; ' : ''}${m.cut.length} cut` : 'ok'}${m.cut.length ? ' — ' + m.cut.slice(0, 4).join('; ') : ''}`);
    }
  }
} finally {
  writeFileSync(`${OUT}/report.json`, JSON.stringify(report, null, 2));
  await s.close();
}
