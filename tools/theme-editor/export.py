#!/usr/bin/env python3
"""Writes the themes saved in the editor (themes/curated.json) to
lib/savedThemes.js, and what a theme is (themes/rules.json) to lib/themeRules.js, which are the themes Lemnis offers, and to
themes/ermedu-palettes.json, for use outside Lemnis. Run by the Makefile."""
import argparse
import json
import sys
from pathlib import Path

from server import ROOT, RULES, read_store

HEADER = """// The themes Lemnis offers. Made from themes/curated.json by `make saved-themes`
// (tools/theme-editor/export.py): change them in the theme editor, not here.
export const SAVED = """

RULES_HEADER = """// What a theme is: its colours, and what it may say of the background. Made
// from themes/rules.json by `make saved-themes` (tools/theme-editor/export.py),
// which the theme editor's server reads too: change them there, not here.
"""

# What each colour of a palette is for.
ROLES = {
    'base': 'window background', 'panel': 'side panel or dock', 'popup': 'menus and popups',
    'text': 'text', 'textWeak': 'secondary text', 'accent': 'accent, selection',
    'onAccent': 'text on the accent', 'ok': 'success', 'warn': 'warning', 'error': 'error',
    'series': 'six hues for graphs and labels', 'anim': 'two animation colours',
    'matrix': 'two digital rain colours: text, leading character',
    'art': 'four abstract wallpaper colours',
    'folder': 'folder icons',
    'backdrop': 'desktop background, under wallpapers and the grid',
}


def write(path, text):
    if not path.exists() or path.read_text() != text:
        path.write_text(text)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--store', type=Path, default=ROOT / 'themes' / 'curated.json')
    parser.add_argument('--out', type=Path, default=ROOT / 'lib' / 'savedThemes.js')
    parser.add_argument('--palettes', type=Path,
                        help='default: ermedu-palettes.json beside the store')
    args = parser.parse_args()
    try:
        themes, _ = read_store(args.store)
    except Exception as error:
        sys.exit(f'{args.store}: {error}')
    # Without one Lemnis would have no colours.
    if not themes:
        sys.exit(f'{args.store}: no saved themes. Save one in the editor (make themes).')
    offered = [{key: theme[key] for key in ('id', 'name', 'colors', 'look')} for theme in themes]
    text = HEADER + json.dumps(offered, indent=4, ensure_ascii=False) + ';\n'
    write(args.out, text)
    palettes = {'name': 'Ermedu', 'roles': ROLES,
                'palettes': [{'name': t['name'], 'colors': t['colors']} for t in themes]}
    write(args.palettes or args.store.with_name('ermedu-palettes.json'),
          json.dumps(palettes, indent=2, ensure_ascii=False) + '\n')
    rules = {'SCALARS': RULES['scalars'], 'LISTS': RULES['lists'], 'LOOK': RULES['look']}
    write(ROOT / 'lib' / 'themeRules.js', RULES_HEADER + ''.join(
        f'export const {name} = {json.dumps(value, ensure_ascii=False)};\n'
        for name, value in rules.items()))
    print(f'{len(themes)} saved themes -> {args.out.name}')


if __name__ == '__main__':
    main()
