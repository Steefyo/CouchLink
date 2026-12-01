// Content packs (content/<id>/*.json) in a game's setup: the host's phone
// switches packs on and off, the main screen lists the ones that are on.
// A game's public view carries `packs: [{ id, name, description, count, on }]`
// (names and counts only, never the content) and takes the action
// `{ type: 'packs', ids }`; the rules keep at least one pack on.
// Styles: .cl-pack* in css/couchlink.css; a game may set --pack-on.

import { esc, onTap } from './ui.js';

const plural = (n, one, many = `${one}s`) => `${n} ${n === 1 ? one : many}`;

/** True when there is a choice to make (more than one pack). */
export const hasChoice = (packs) => (packs?.length || 0) > 1;

/** The host's toggles, or '' with a single pack. `unit` names an entry
 *  ('song', 'question'…); `off` greys them out (e.g. with "Mine only"),
 *  with `note` saying why. */
export function packToggles(packs, { unit = 'card', units, off = false, note = '' } = {}) {
  if (!hasChoice(packs)) return '';
  const on = packs.filter((p) => p.on).length;
  const rows = packs.map((p) => {
    const last = p.on && on === 1;
    return `<button class="cl-pack ${p.on ? 'on' : ''}" data-pack="${esc(p.id)}" aria-pressed="${p.on}" ${last || off ? 'disabled' : ''}>
      <span class="cl-pack-switch"></span>
      <span class="cl-pack-text"><b>${esc(p.name)}</b>${p.description ? `<small>${esc(p.description)}</small>` : ''}<small class="cl-pack-n">${plural(p.count, unit, units)}</small></span></button>`;
  }).join('');
  // Packs without descriptions (decades, levels…) fit two to a row.
  const grid = packs.every((p) => !p.description);
  return `<div class="cl-packs-cap">Packs${off && note ? ` · ${esc(note)}` : ''}</div><div class="cl-packs ${grid ? 'grid' : ''} ${off ? 'off' : ''}">${rows}</div>`;
}

/** Sends the new selection when a toggle is tapped. */
export function bindPackToggles(root, packs, send) {
  onTap(root, '[data-pack]', (b) => {
    if (b.disabled) return;
    const id = b.dataset.pack;
    const on = packs.filter((p) => p.on).map((p) => p.id);
    send({ type: 'packs', ids: on.includes(id) ? on.filter((x) => x !== id) : [...on, id] });
  });
}

/** For everyone else's phone and the main screen: the packs that are on,
 *  as small chips, or '' with a single pack. */
export function packChips(packs, { off = false } = {}) {
  if (!hasChoice(packs)) return '';
  const on = packs.filter((p) => p.on);
  return `<span class="cl-pack-chips ${off ? 'off' : ''}">${on.map((p) => `<i>${esc(p.name)}</i>`).join('')}</span>`;
}
