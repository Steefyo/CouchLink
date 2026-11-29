"""Players see "the main screen", never "the TV". Rewrites user-facing
wording in pages, renderers, rules text, tests and docs (code identifiers
such as renderTV stay). Run from the repo root; safe to run again."""
import pathlib, re

ROOTS = ['index.html', 'host.html', 'play.html', 'README.md', 'js', 'tests/e2e', 'docs', 'rust/games']
EXT = {'.js', '.mjs', '.html', '.md', '.rs', '.txt'}
RULES = [
    (r'CouchLink · TV', 'CouchLink · Main screen'),
    (r'\bthe TV\b', 'the main screen'),
    (r'\bThe TV\b', 'The main screen'),
    (r'\bon TV\b', 'on the main screen'),
    (r'\bthe TV’s\b', 'the main screen’s'),
]
changed = 0
for root in ROOTS:
    p = pathlib.Path(root)
    files = [p] if p.is_file() else [f for f in p.rglob('*') if f.suffix in EXT and 'out' not in f.parts and 'target' not in f.parts]
    for f in files:
        s = f.read_text(encoding='utf-8')
        t = s
        for a, b in RULES:
            t = re.sub(a, b, t)
        if t != s:
            f.write_text(t, encoding='utf-8', newline='\n')
            changed += 1
print(f'{changed} files reworded')
