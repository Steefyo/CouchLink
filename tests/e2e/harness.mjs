// Headless browser harness: one TV tab and N phone tabs linked with
// ?local=1, driven over the Chrome DevTools Protocol. Needs Node 22+ and
// Chrome or Edge. Build the wasm first (scripts/build.sh).
//
//   import { startSession } from './harness.mjs';
//   const s = await startSession({ players: 2, game: 'battleship' });
//   await s.phones[0].click('[data-a="ready"]');
//   await s.tv.shot('out/tv.png');
//   console.log(await s.phones[1].eval('document.body.innerText'));
//   await s.theme('night');   // or 'day': switches every tab
//   const late = await s.openPhone({ join: false });   // a phone still on the join form
//   await s.close();
//
// Also a CLI that starts a game and screenshots every screen:
//   node tests/e2e/harness.mjs <game-id> <players> [out-dir]

import { spawn, spawnSync } from 'node:child_process';
import { createServer } from 'node:http';
import { existsSync, mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync, statSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { dirname, extname, join, resolve } from 'node:path';
import { fileURLToPath, pathToFileURL } from 'node:url';

const ROOT = resolve(dirname(fileURLToPath(import.meta.url)), '../..');
const MIME = {
  '.html': 'text/html', '.js': 'text/javascript', '.mjs': 'text/javascript', '.css': 'text/css',
  '.svg': 'image/svg+xml', '.wasm': 'application/wasm', '.json': 'application/json', '.png': 'image/png',
};
const sleep = (ms) => new Promise((r) => setTimeout(r, ms));

function browserPath() {
  const c = [
    process.env.BROWSER,
    'C:/Program Files/Google/Chrome/Application/chrome.exe',
    'C:/Program Files (x86)/Microsoft/Edge/Application/msedge.exe',
    'C:/Program Files/Microsoft/Edge/Application/msedge.exe',
    '/usr/bin/google-chrome', '/usr/bin/chromium', '/usr/bin/chromium-browser',
    '/Applications/Google Chrome.app/Contents/MacOS/Google Chrome',
  ].filter(Boolean);
  const p = c.find((x) => existsSync(x));
  if (!p) throw new Error('No Chrome/Edge found; set BROWSER=/path/to/chrome');
  return p;
}

function serve() {
  const server = createServer((req, res) => {
    const url = new URL(req.url, 'http://x');
    let file = join(ROOT, decodeURIComponent(url.pathname));
    if (!file.startsWith(ROOT)) { res.writeHead(403).end(); return; }
    try { if (statSync(file).isDirectory()) file = join(file, 'index.html'); } catch { /* 404 below */ }
    try {
      const body = readFileSync(file);
      res.writeHead(200, { 'content-type': MIME[extname(file)] || 'application/octet-stream', 'cache-control': 'no-store' });
      res.end(body);
    } catch {
      res.writeHead(404).end('not found');
    }
  });
  return new Promise((r) => server.listen(0, '127.0.0.1', () => r(server)));
}

class Tab {
  constructor(ws, label) {
    this.ws = ws;
    this.label = label;
    this.id = 0;
    this.pending = new Map();
    this.logs = [];
    ws.addEventListener('message', (e) => {
      const m = JSON.parse(e.data);
      if (m.id && this.pending.has(m.id)) {
        const { ok, err } = this.pending.get(m.id);
        this.pending.delete(m.id);
        if (m.error) err(new Error(m.error.message)); else ok(m.result);
      } else if (m.method === 'Runtime.consoleAPICalled') {
        const text = m.params.args.map((a) => a.value ?? a.description ?? '').join(' ');
        this.logs.push(`[${m.params.type}] ${text}`);
      } else if (m.method === 'Runtime.exceptionThrown') {
        const d = m.params.exceptionDetails;
        this.logs.push(`[exception] ${d.exception?.description || d.text}`);
      }
    });
  }

  static async open(port, url, label, { width, height, mobile }) {
    const res = await fetch(`http://127.0.0.1:${port}/json/new?about:blank`, { method: 'PUT' });
    const info = await res.json();
    const ws = new WebSocket(info.webSocketDebuggerUrl);
    await new Promise((ok, err) => { ws.onopen = ok; ws.onerror = err; });
    const t = new Tab(ws, label);
    t.targetId = info.id;
    t.port = port;
    await t.send('Runtime.enable');
    await t.send('Page.enable');
    await t.send('Emulation.setDeviceMetricsOverride', { width, height, deviceScaleFactor: 1, mobile: !!mobile });
    if (mobile) await t.send('Emulation.setTouchEmulationEnabled', { enabled: true });
    await t.send('Page.navigate', { url });
    return t;
  }

  send(method, params = {}) {
    const id = ++this.id;
    return new Promise((ok, err) => {
      this.pending.set(id, { ok, err });
      this.ws.send(JSON.stringify({ id, method, params }));
    });
  }

  /** Evaluates a JS expression in the page and returns its JSON value. */
  async eval(expr) {
    const r = await this.send('Runtime.evaluate', { expression: expr, awaitPromise: true, returnByValue: true });
    if (r.exceptionDetails) throw new Error(`${this.label}: ${r.exceptionDetails.exception?.description || r.exceptionDetails.text}`);
    return r.result.value;
  }

  /** Waits until a JS expression is truthy. */
  async until(expr, ms = 8000) {
    const end = Date.now() + ms;
    for (;;) {
      const v = await this.eval(`(() => { try { return ${expr}; } catch { return false; } })()`);
      if (v) return v;
      if (Date.now() > end) throw new Error(`${this.label}: timed out waiting for ${expr}\n${this.logs.slice(-10).join('\n')}`);
      await sleep(100);
    }
  }

  /** Clicks the first element matching a CSS selector (waits for it). */
  async click(selector, ms = 5000) {
    const sel = JSON.stringify(selector);
    await this.until(`document.querySelector(${sel})`, ms);
    await this.eval(`document.querySelector(${sel}).click()`);
    await sleep(150);
  }

  text() { return this.eval('document.body.innerText'); }

  /** Closes the tab, like a player closing it on their phone. */
  async closeTab() {
    await fetch(`http://127.0.0.1:${this.port}/json/close/${this.targetId}`);
    try { this.ws.close(); } catch { /* gone */ }
  }

  async shot(file) {
    // Background tabs barely advance CSS animations; let them settle first.
    await this.send('Page.bringToFront');
    await sleep(400);
    const { data } = await this.send('Page.captureScreenshot', { format: 'png', captureBeyondViewport: false });
    mkdirSync(dirname(resolve(file)), { recursive: true });
    writeFileSync(file, Buffer.from(data, 'base64'));
    return file;
  }
}

// Test browsers whose test was killed (e.g. by a time limit, which on Windows
// skips exit handlers) would otherwise run on forever. Each new session
// closes those first: test browsers whose parent Node process is gone.
// Only the top-level browser counts: its tab and GPU processes (--type=…)
// share the flags but have the browser, not Node, as their parent.
function reapOrphans() {
  if (process.platform !== 'win32') return;
  const ps = `$live=@{}; Get-CimInstance Win32_Process | % { $live[[int]$_.ProcessId]=$_ };
    Get-CimInstance Win32_Process -Filter "Name='msedge.exe' OR Name='chrome.exe'" |
    ? { $_.CommandLine -like '*couchlink-e2e-*' -and $_.CommandLine -like '*--remote-debugging-port*' -and $_.CommandLine -notlike '*--type=*' } |
    ? { $p=$live[[int]$_.ParentProcessId]; -not $p -or $p.Name -ne 'node.exe' } |
    % { taskkill /PID $_.ProcessId /T /F | Out-Null }`;
  try { spawnSync('powershell', ['-NoProfile', '-Command', ps], { stdio: 'ignore', timeout: 20000 }); } catch { /* best effort */ }
}

export async function startSession({ players = 2, game = null, names, peer = false, relay = false } = {}) {
  // peer: link through PeerJS / WebRTC (needs internet) instead of ?local=1.
  // relay: also force TURN-relayed links (?relay=1).
  const q = peer ? (relay ? 'relay=1' : '') : 'local=1';
  reapOrphans();
  const server = await serve();
  const base = `http://127.0.0.1:${server.address().port}`;
  const profile = mkdtempSync(join(tmpdir(), 'couchlink-e2e-'));
  const proc = spawn(browserPath(), [
    '--headless=new', '--mute-audio', '--remote-debugging-port=0', `--user-data-dir=${profile}`,
    '--no-first-run', '--no-default-browser-check', '--disable-background-timer-throttling',
    '--disable-renderer-backgrounding', '--disable-backgrounding-occluded-windows', 'about:blank',
  ], { stdio: 'ignore' });

  let port;
  for (let i = 0; i < 100 && !port; i++) {
    await sleep(100);
    try { port = +readFileSync(join(profile, 'DevToolsActivePort'), 'utf8').split('\n')[0]; } catch { /* not yet */ }
  }
  if (!port) throw new Error('browser did not start');

  // If the test dies or is killed, take the browser down with it, so no
  // headless TV or phone tabs are left running.
  const killBrowser = () => { try { proc.kill(); } catch { /* gone */ } };
  process.once('exit', killBrowser);
  for (const sig of ['SIGINT', 'SIGTERM', 'SIGHUP']) process.once(sig, () => { killBrowser(); process.exit(130); });
  process.once('uncaughtException', (e) => { killBrowser(); console.error(e); process.exit(1); });

  const tabs = [];
  const close = async () => {
    for (const t of tabs) try { t.ws.close(); } catch { /* gone */ }
    proc.kill();
    server.close();
    await sleep(300);
    try { rmSync(profile, { recursive: true, force: true }); } catch { /* locked */ }
  };

  try {
    const tv = await Tab.open(port, `${base}/host.html?${q}`, 'tv', { width: 1280, height: 720 });
    tabs.push(tv);
    const room = await tv.until(`document.querySelector('.code')?.textContent`, 10000);
    const phones = [];
    const NAMES = ['Ann', 'Ben', 'Cas', 'Dee', 'Eli', 'Fay', 'Gus', 'Hal'];
    // Opens one more phone tab; with join: false it stays on the join form.
    const openPhone = async ({ join = true, name } = {}) => {
      const i = tabs.length - 1;
      const p = await Tab.open(port, `${base}/play.html?${q}&room=${room}`, `phone${i + 1}`, { width: 390, height: 844, mobile: true });
      tabs.push(p);
      await p.until(`document.querySelector('form [name=name]')`);
      await p.eval(`window.couchlinkTheme.set(${JSON.stringify(currentTheme)})`);
      if (!join) return p;
      await p.eval(`(() => { const f = document.querySelector('form'); f.name.value = ${JSON.stringify(name || NAMES[i] || 'P' + (i + 1))}; f.requestSubmit(); })()`);
      await p.until(`document.querySelector('.ph-head')`);
      phones.push(p);
      return p;
    };
    let currentTheme = 'day';
    for (let i = 0; i < players; i++) await openPhone({ name: names?.[i] });
    await tv.until(`document.querySelectorAll('.lb-seat:not(.off):not(.empty)').length === ${players}`);
    if (game) {
      await phones[0].click(`[data-start="${game}"]:not([disabled])`);
      await tv.until(`document.getElementById('table')`);
    }
    const theme = async (t) => {
      currentTheme = t;
      for (const tab of tabs) await tab.eval(`window.couchlinkTheme.set(${JSON.stringify(t)})`);
      await sleep(250);
    };
    await theme('day');
    return { base, room, tv, phones, tabs, close, sleep, theme, openPhone, logs: () => tabs.map((t) => `--- ${t.label}\n${t.logs.join('\n')}`).join('\n') };
  } catch (e) {
    await close();
    throw e;
  }
}

// CLI: start a game and screenshot everything.
if (import.meta.url === pathToFileURL(process.argv[1]).href) {
  const [game, n = '2', out = 'tests/e2e/out'] = process.argv.slice(2);
  if (!game) { console.error('usage: node tests/e2e/harness.mjs <game-id> <players> [out-dir]'); process.exit(2); }
  const s = await startSession({ players: +n, game });
  try {
    await sleep(500);
    for (const mode of ['night', 'day']) {
      await s.theme(mode);
      console.log('tv:', await s.tv.shot(join(out, `${game}-tv-${mode}.png`)));
      for (const [i, p] of s.phones.entries()) console.log(`phone ${i + 1}:`, await p.shot(join(out, `${game}-phone${i + 1}-${mode}.png`)));
    }
    const errs = s.logs().split('\n').filter((l) => /exception|error/i.test(l));
    if (errs.length) console.log(errs.join('\n'));
  } finally {
    await s.close();
  }
}
