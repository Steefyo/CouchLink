"""Rewrites the registry part of js/games/index.js from the game modules in
js/games/. Used when merging game branches; run from the repo root."""
import os, re

ORDER = [
    ('battleship', 'Battleship'), ('stratego', 'Stratego'), ('picture-poker', 'Picture Poker'),
    ('monopoly', 'Monopoly'), ('catan', 'Catan'), ('risk', 'Risk'), ('triominos', 'Triominos'),
    ('dominoes', 'Dominoes'), ('rolit', 'Rolit'), ('chess', 'Chess'), ('xiangqi', 'Xiangqi'),
    ('go', 'Go'), ('snakes-ladders', 'Snakes & Ladders'),
]

p = 'js/games/index.js'
src = open(p, encoding='utf-8').read()
header = src[:src.index('import ')]
have = [(i, n) for i, n in ORDER if os.path.exists(f'js/games/{i}.js')]
var = lambda i: re.sub(r'-(\w)', lambda m: m.group(1).upper(), i)
imports = ''.join(f"import {var(i)} from './{i}.js';\n" for i, _ in have)
soon = [n for i, n in ORDER if not os.path.exists(f'js/games/{i}.js')]
soon_js = ', '.join(f"'{n}'" for n in soon)
out = f"""{header}{imports}
export const GAMES = [{', '.join(var(i) for i, _ in have)}];

// Shown greyed out in the lobby until they are ported.
export const COMING_SOON = [{soon_js}];

export const gameById = (id) => GAMES.find((g) => g.id === id);
"""
open(p, 'w', encoding='utf-8', newline='\n').write(out)
print('games:', [i for i, _ in have], 'soon:', soon)
