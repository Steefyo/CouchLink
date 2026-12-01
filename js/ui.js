// Small DOM helpers shared by the main screen, the phone and the games.

import { sound } from './sound.js';

export { sound } from './sound.js';

export function esc(s) {
  return String(s ?? '').replace(/[&<>"']/g, (c) => ({
    '&': '&amp;', '<': '&lt;', '>': '&gt;', '"': '&quot;', "'": '&#39;',
  }[c]));
}

/** Run fn(el, event) when an element matching selector inside root is tapped. */
export function onTap(root, selector, fn) {
  root.addEventListener('click', (e) => {
    const el = e.target.closest(selector);
    if (el && root.contains(el)) fn(el, e);
  });
}

/** Buzzes the phone and plays a matching sound: a short buzz is "your
 *  turn", a longer one or a pattern is an alert. Games can also call
 *  sound('card'), sound('dice'), sound('win')… directly. */
export function vibrate(pattern, { silent = false } = {}) {
  try { navigator.vibrate?.(pattern); } catch { /* not supported */ }
  if (silent) return;
  const total = [].concat(pattern).reduce((a, b) => a + (+b || 0), 0);
  sound(total <= 80 ? 'turn' : 'alert');
}

export const COLS = 'ABCDEFGHIJ';
export const cellName = (r, c) => COLS[c] + (r + 1);

export const PLAYER_COLORS = [
  { id: 'blue', hex: '#2F6FEB', soft: '#E7EEFD', ink: '#1A4BB3' },
  { id: 'orange', hex: '#E8742A', soft: '#FBEBDD', ink: '#8A3D0B' },
  { id: 'green', hex: '#2E9E5B', soft: '#E1F3E8', ink: '#1B6B3C' },
  { id: 'purple', hex: '#8B5CF6', soft: '#EFE8FE', ink: '#5B2FC2' },
  { id: 'red', hex: '#E0454B', soft: '#FCE6E7', ink: '#9E2126' },
  { id: 'teal', hex: '#14A3A8', soft: '#DDF4F4', ink: '#0B6A6E' },
  { id: 'yellow', hex: '#D9A21B', soft: '#FAF1D9', ink: '#7A5A08' },
  { id: 'pink', hex: '#E0569B', soft: '#FCE6F1', ink: '#9A2563' },
  { id: 'brown', hex: '#A0673A', soft: '#F4E9DF', ink: '#6B3F1C' },
  { id: 'slate', hex: '#64748B', soft: '#E9EDF2', ink: '#3B4657' },
];

export const colorById = (id) => PLAYER_COLORS.find((c) => c.id === id) || PLAYER_COLORS[0];

/** Loads css/games/<id>.css once, so each game can keep its own styles. */
export function useGameCss(id) {
  const href = new URL(`../css/games/${id}.css`, import.meta.url).href;
  if (document.querySelector(`link[href="${href}"]`)) return;
  const l = document.createElement('link');
  l.rel = 'stylesheet';
  l.href = href;
  document.head.append(l);
}

/** A round avatar with the player's initial in their colour. */
export function avatar(name, colorId, cls = '') {
  const c = colorById(colorId);
  const initial = esc((String(name || '?').trim()[0] || '?').toUpperCase());
  return `<span class="av ${cls}" style="--pc:${c.hex}">${initial}</span>`;
}

// A game's main-screen screenshot (docs/games/<id>/tv-<mode>.png), for the
// lobby previews. Probed lazily; a missing file is remembered, and the other
// mode's screenshot stands in. Returns a loaded URL, or null while unknown
// (onReady runs once the probe settles) or when there is none.
const shots = new Map(); // src -> 'loading' | 'ok' | 'missing'
export function gameShot(id, onReady) {
  const mode = document.documentElement.dataset.theme === 'night' ? 'night' : 'day';
  const other = mode === 'night' ? 'day' : 'night';
  for (const m of [mode, other]) {
    const src = new URL(`../docs/games/${id}/tv-${m}.png`, import.meta.url).href;
    const st = shots.get(src);
    if (st === 'ok') return src;
    if (st === 'missing') continue;
    if (!st) {
      shots.set(src, 'loading');
      const im = new Image();
      im.decoding = 'async';
      im.onload = () => { shots.set(src, 'ok'); onReady?.(); };
      im.onerror = () => { shots.set(src, 'missing'); onReady?.(); };
      im.src = src;
    }
    return null;
  }
  return null;
}
