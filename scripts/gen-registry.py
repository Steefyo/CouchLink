"""Rewrites the registry part of js/games/index.js from the game modules in
js/games/. Used when merging game branches; run from the repo root."""
import json, os, re

ORDER = [
    ('battleship', 'Battleship'), ('stratego', 'Stratego'), ('picture-poker', 'Picture Poker'),
    ('monopoly', 'Monopoly'), ('catan', 'Catan'), ('risk', 'Risk'), ('triominos', 'Triominos'),
    ('dominoes', 'Dominoes'), ('rolit', 'Rolit'), ('chess', 'Chess'), ('xiangqi', 'Xiangqi'),
    ('go', 'Go'), ('snakes-ladders', 'Snakes & Ladders'),
    ('uno', 'UNO'), ('texas-holdem', "Texas Hold'em"), ('blackjack', 'Blackjack'), ('baccarat', 'Baccarat'),
    ('roulette', 'Roulette'), ('bingo', 'Bingo'), ('yahtzee', 'Yahtzee'), ('ludo', 'Ludo'),
    ('backgammon', 'Backgammon'), ('liars-dice', "Liar's Dice"), ('rps', 'Rock Paper Scissors'),
    ('trivia', 'Trivia'), ('game-show', 'Game Show'), ('codenames', 'Codenames'), ('werewolf', 'Werewolf'),
    ('scrabble', 'Scrabble'), ('rummikub', 'Rummikub'), ('card-draft', 'Card Draft'), ('spell-duel', 'Spell Duel'),
    ('game-of-life', 'The Game of Life'), ('ganzenbord', 'Ganzenbord'), ('connect-four', 'Connect 4'),
    ('guess-who', 'Guess Who'), ('hangman', 'Hangman'), ('mastermind', 'Mastermind'), ('clue', 'Clue'),
    ('checkers', 'Checkers'), ('hitster', 'Hitster'), ('horse-race', 'Horse Race'), ('labyrinth', 'Labyrinth'),
    ('bridge', 'Bridge'), ('rummy', 'Rummy'), ('crazy-eights', 'Crazy Eights'), ('old-maid', 'Old Maid'),
    ('lingo', 'Lingo'), ('wordle', 'Wordle'), ('wheel-of-fortune', 'Wheel of Fortune'),
    ('millionaire', 'Who Wants to Be a Millionaire'), ('family-feud', 'Family Feud'),
    ('skip-bo', 'Skip-Bo'), ('punchline', 'Punchline'),
    ('shogi', 'Shogi'), ('thirty-seconds', '30 Seconds'), ('mahjong', 'Mahjong'),
    ('solitaire', 'Solitaire'),
]
# The lobby and the README list games A to Z ("The" doesn't count).
sort_key = lambda n: re.sub(r'^the ', '', n.lower())
ORDER.sort(key=lambda x: sort_key(x[1]))

# Lobby icon per game id (shown on the TV and phones).
ICONS = {
    'battleship': '🚢', 'stratego': '🎖️', 'picture-poker': '🃏', 'monopoly': '🎩', 'catan': '🌾',
    'risk': '🌍', 'triominos': '🔺', 'dominoes': '🁣', 'rolit': '🟠', 'chess': '♞', 'xiangqi': '帥',
    'go': '⚫', 'snakes-ladders': '🐍',
    'uno': '🟥', 'texas-holdem': '♠️', 'blackjack': '🂡', 'baccarat': '💎', 'roulette': '🔴', 'bingo': '🔢',
    'yahtzee': '🎲', 'ludo': '🏠', 'backgammon': '⚖️', 'liars-dice': '🤥', 'rps': '✂️', 'trivia': '❓',
    'game-show': '🎤', 'werewolf': '🐺', 'scrabble': '🔤', 'rummikub': '🀄',
    'card-draft': '🧺', 'spell-duel': '🪄',
    'game-of-life': '🚗', 'ganzenbord': '🪿', 'connect-four': '🟡', 'guess-who': '🧑', 'hangman': '🪢',
    'mastermind': '🧠', 'clue': '🔎', 'checkers': '⛀', 'hitster': '🎵', 'horse-race': '🏇', 'labyrinth': '🧭',
    'bridge': '🌉', 'rummy': '🃑', 'crazy-eights': '8️⃣', 'old-maid': '👵', 'codenames': '🕵️',
    'lingo': '🟩', 'wordle': '🔠', 'wheel-of-fortune': '🎡', 'millionaire': '💰', 'family-feud': '👪', 'skip-bo': '🔢',
    'punchline': '🗯️', 'shogi': '☗', 'thirty-seconds': '⏱️', 'mahjong': '🀅', 'solitaire': '🂮',
}

# Lobby sections, in the order they show.
CATEGORIES = [
    ('board', 'Board games', ['battleship', 'stratego', 'monopoly', 'catan', 'risk', 'chess', 'xiangqi', 'go', 'shogi', 'checkers',
        'backgammon', 'ludo', 'snakes-ladders', 'rolit', 'game-of-life', 'ganzenbord', 'connect-four', 'labyrinth',
        'clue', 'guess-who', 'mastermind']),
    ('cards', 'Card games', ['uno', 'texas-holdem', 'bridge', 'rummy', 'crazy-eights', 'old-maid', 'card-draft', 'spell-duel', 'skip-bo', 'solitaire']),
    ('casino', 'Casino', ['blackjack', 'baccarat', 'roulette', 'picture-poker']),
    ('dice', 'Dice', ['yahtzee', 'liars-dice', 'horse-race']),
    ('tiles', 'Tiles & words', ['triominos', 'dominoes', 'rummikub', 'mahjong', 'scrabble', 'hangman', 'lingo', 'wordle']),
    ('party', 'Party & quiz', ['trivia', 'game-show', 'millionaire', 'family-feud', 'wheel-of-fortune', 'codenames',
        'werewolf', 'bingo', 'hitster', 'punchline', 'thirty-seconds', 'rps']),
]

p = 'js/games/index.js'
src = open(p, encoding='utf-8').read()
header = src[:src.index('import ')]
have = [(i, n) for i, n in ORDER if os.path.exists(f'js/games/{i}.js')]
var = lambda i: re.sub(r'-(\w)', lambda m: m.group(1).upper(), i)
imports = ''.join(f"import {var(i)} from './{i}.js';\n" for i, _ in have)
soon = [n for i, n in ORDER if not os.path.exists(f'js/games/{i}.js')]
soon_js = ', '.join(json.dumps(n, ensure_ascii=False) for n in soon)
icons = ''.join(f"  '{i}': '{ICONS[i]}',\n" for i, _ in ORDER)
names = ', '.join(f"{json.dumps(n, ensure_ascii=False)}: '{i}'" for i, n in ORDER)
cats = json.dumps([{'id': cid, 'name': cname, 'games': ids} for cid, cname, ids in CATEGORIES], ensure_ascii=False)
out = f"""{header}{imports}
export const GAMES = [{', '.join(var(i) for i, _ in have)}];

// Shown greyed out in the lobby until they are ported.
export const COMING_SOON = [{soon_js}];

export const gameById = (id) => GAMES.find((g) => g.id === id);

export const ICONS = {{
{icons}}};
export const iconFor = (idOrName) => ICONS[idOrName] || ICONS[NAME_TO_ID[idOrName]] || '🎲';
const NAME_TO_ID = {{ {names} }};

/** Lobby sections: [{{ id, name, games: [ids or names of games not built yet] }}]. */
export const CATEGORIES = {cats};
export const categoryOf = (idOrName) => (CATEGORIES.find((c) => c.games.includes(idOrName) || c.games.includes(NAME_TO_ID[idOrName])) || CATEGORIES[0]).id;
"""
open(p, 'w', encoding='utf-8', newline='\n').write(out)
print('games:', [i for i, _ in have], 'soon:', soon)

# README games table, between the <!-- games --> markers.
def players_of(i):
    m = re.search(r'players:\s*\[\s*(\d+)\s*,\s*(\d+)\s*\]', open(f'js/games/{i}.js', encoding='utf-8').read())
    if not m: return '?'
    a, b = m.groups()
    return a if a == b else f'{a}–{b}'

rows = ['| | Game | Players | On the main screen |', '| --- | --- | --- | --- |']
for i, n in have:
    doc = f'docs/games/{i}'
    thumb = f'<img src="{doc}/tv-night.png" width="220" alt="{n} on the main screen">' if os.path.exists(f'{doc}/tv-night.png') else ''
    link = f'[{n}]({doc}/README.md)' if os.path.exists(f'{doc}/README.md') else n
    rows.append(f'| {ICONS[i]} | **{link}** | {players_of(i)} | {thumb} |')
if soon:
    rows.append(f"| | {', '.join(soon)} | | Coming soon |")
table = '\n'.join(rows)
r = open('README.md', encoding='utf-8').read()
if '<!-- games -->' not in r:
    a = r.index('## Games')
    b = r.index('\n## ', a + 1)
    r = r[:a] + '## Games\n\n<!-- games -->\n<!-- /games -->\n' + r[b:]
a = r.index('<!-- games -->') + len('<!-- games -->')
b = r.index('<!-- /games -->')
r = r[:a] + '\n' + table + '\n' + r[b:]
open('README.md', 'w', encoding='utf-8', newline='\n').write(r)
