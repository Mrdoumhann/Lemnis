#!/usr/bin/env python3
"""The theme editor's server reads what Lemnis reads: a theme with any of
Lemnis's backgrounds is kept, one with another is refused, and one saved
before themes had a folder or background colour gets them. On a store made
here, in a folder of its own: never themes/curated.json."""
import copy
import json
import sys
import tempfile
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent.parent / 'tools' / 'theme-editor'))
from server import LOOK, ROOT, read_store  # noqa: E402

failures = 0


def check(name, ok):
    global failures
    if not ok:
        failures += 1
        print(f'FAIL {name}')


saved = json.loads((ROOT / 'themes' / 'curated.json').read_text())['themes'][0]
with tempfile.TemporaryDirectory() as folder:
    store = Path(folder) / 'store.json'

    def read(theme):
        store.write_text(json.dumps({'version': 1, 'themes': [theme]}))
        return read_store(store)[0][0]

    for kind in LOOK['background-animation']:
        theme = copy.deepcopy(saved)
        theme['look'] = {'background-animation': kind, 'art-opacity': 40}
        check(f'a theme with {kind} is kept', read(theme)['look']['background-animation'] == kind)
    theme = copy.deepcopy(saved)
    theme['look'] = {'background-animation': 'fireworks'}
    try:
        read(theme)
        check('a background Lemnis has not is refused', False)
    except ValueError:
        pass
    old = copy.deepcopy(saved)
    del old['colors']['folder'], old['colors']['backdrop']
    kept = read(old)['colors']
    check('an old theme gets its folder and background colours',
          kept['folder'] == old['colors']['accent'] and kept['backdrop'] == old['colors']['base'])

js = (ROOT / 'lib' / 'themeRules.js').read_text()
check('lib/themeRules.js is made from themes/rules.json',
      json.dumps(json.loads((ROOT / 'themes' / 'rules.json').read_text())['look'],
                 ensure_ascii=False) in js)
if failures:
    sys.exit(1)
print('theme store: all tests passed')
