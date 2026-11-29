// Small synthesized sounds (Web Audio, no files): sound('turn'), 'card',
// 'dice', 'alert', 'win', 'lose', 'tick'. Each device has its own on/off
// switch (soundOn / setSound), on by default. Browsers only allow audio
// after the first tap, so sounds before that are silently skipped.

const KEY = 'couchlink-sound';
let ctx = null;

export const soundOn = () => {
  try { return localStorage.getItem(KEY) !== 'off'; } catch { return true; }
};
export function setSound(on) {
  try { localStorage.setItem(KEY, on ? 'on' : 'off'); } catch { /* private mode */ }
  if (on) sound('tick');
}

function audio() {
  if (!ctx) {
    const AC = window.AudioContext || window.webkitAudioContext;
    if (!AC) return null;
    ctx = new AC();
  }
  if (ctx.state === 'suspended') ctx.resume().catch(() => {});
  return ctx.state === 'running' ? ctx : null;
}
// Unlock on the first touch or click.
for (const ev of ['pointerdown', 'keydown']) addEventListener(ev, () => audio(), { once: true, capture: true });

function tone(a, { f = 660, to = f, at = 0, len = 0.12, vol = 0.18, type = 'sine' }) {
  const t = a.currentTime + at;
  const o = a.createOscillator();
  const g = a.createGain();
  o.type = type;
  o.frequency.setValueAtTime(f, t);
  if (to !== f) o.frequency.exponentialRampToValueAtTime(to, t + len);
  g.gain.setValueAtTime(0.0001, t);
  g.gain.exponentialRampToValueAtTime(vol, t + 0.01);
  g.gain.exponentialRampToValueAtTime(0.0001, t + len);
  o.connect(g).connect(a.destination);
  o.start(t);
  o.stop(t + len + 0.02);
}

function noise(a, { at = 0, len = 0.05, vol = 0.25, hp = 1800 }) {
  const t = a.currentTime + at;
  const buf = a.createBuffer(1, Math.ceil(a.sampleRate * len), a.sampleRate);
  const d = buf.getChannelData(0);
  for (let i = 0; i < d.length; i++) d[i] = (Math.random() * 2 - 1) * (1 - i / d.length);
  const src = a.createBufferSource();
  const f = a.createBiquadFilter();
  const g = a.createGain();
  src.buffer = buf;
  f.type = 'highpass';
  f.frequency.value = hp;
  g.gain.value = vol;
  src.connect(f).connect(g).connect(a.destination);
  src.start(t);
}

const SOUNDS = {
  turn: (a) => { tone(a, { f: 660, len: 0.12 }); tone(a, { f: 990, at: 0.11, len: 0.18 }); },
  card: (a) => noise(a, { len: 0.06, vol: 0.3, hp: 2500 }),
  dice: (a) => { for (let i = 0; i < 5; i++) noise(a, { at: i * 0.055 + Math.random() * 0.02, len: 0.035, vol: 0.28, hp: 1200 }); },
  alert: (a) => { tone(a, { f: 880, len: 0.09, type: 'square', vol: 0.08 }); tone(a, { f: 880, at: 0.13, len: 0.09, type: 'square', vol: 0.08 }); },
  win: (a) => [523, 659, 784, 1047].forEach((f, i) => tone(a, { f, at: i * 0.1, len: 0.22 })),
  lose: (a) => { tone(a, { f: 330, to: 220, len: 0.35, type: 'triangle', vol: 0.2 }); },
  tick: (a) => tone(a, { f: 1200, len: 0.05, vol: 0.1 }),
};

export function sound(name) {
  if (!soundOn() || !SOUNDS[name]) return;
  const a = audio();
  if (a) try { SOUNDS[name](a); } catch { /* audio not available */ }
}
