#!/usr/bin/env python3
"""The theme editor's page (editor/), served to this computer only, for making
Lemnis's own themes. This server is a development tool and not part of the
extension; in the settings the same page is Lemnis's own (lib/editorWindow.js).

It hands the page the extension's own colour code (lib/) and GNOME's stylesheet,
keeps the saved themes in themes/curated.json, and on request puts a theme into
the installed Lemnis's Custom colours.
"""
import argparse
import hashlib
import json
import os
import re
import subprocess
import threading
import webbrowser
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
from pathlib import Path

HERE = Path(__file__).resolve().parent
ROOT = HERE.parent.parent
PAGE = ROOT / 'editor'
SCHEMA = 'org.gnome.shell.extensions.gnome-canvas'
SCHEMA_DIR = (Path.home() / '.local/share/gnome-shell/extensions'
              / 'lemnis@mrdoumhann.github.io/schemas')
SHELL_THEME = '/usr/share/gnome-shell/gnome-shell-theme.gresource'

FILES = {
    '/': PAGE / 'index.html',
    **{f'/editor/{name}': PAGE / name
       for name in ('editor.js', 'scene.js', 'model.js', 'backdrop.js', 'editor.css',
                    'scene.css', 'colourPicker.js')},
    # What it starts from: the palettes. The settings' editor has Lemnis's themes.
    '/sources.js': HERE / 'sources.js',
    '/palettes.js': HERE / 'palettes.js',
    **{f'/lib/{name}': ROOT / 'lib' / name
       for name in ('color.js', 'themes.js', 'savedThemes.js', 'themeCss.js',
                    'menuCss.js', 'gtkCss.js', 'shaders.js', 'gridMarks.js',
                    'geometry.js', 'matrixGlyphs.js', 'textureData.js', 'folderIcons.js',
                    'userThemes.js', 'themeRules.js', 'picker.js')},
    # For the settings' defaults, which the backgrounds are shown with.
    '/schema.xml': ROOT / 'schemas' / f'{SCHEMA}.gschema.xml',
    '/stylesheet.css': ROOT / 'stylesheet.css',
}
# Adwaita's folder icons, which Lemnis colours.
ADWAITA = Path('/usr/share/icons/Adwaita/scalable')
FOLDER_ICON = re.compile(r'/adwaita/((?:places|status)/(?:folder|user)-?[a-z-]*)\.svg')
TYPES = {'.html': 'text/html', '.svg': 'image/svg+xml', '.js': 'text/javascript', '.css': 'text/css',
         '.xml': 'text/xml'}

HEX = re.compile(r'#[0-9a-fA-F]{6}')
# What a theme is, as Lemnis has it (themes/rules.json, also lib/themeRules.js).
RULES = json.loads((ROOT / 'themes' / 'rules.json').read_text())
SCALARS = tuple(RULES['scalars'])
LISTS = RULES['lists']
LOOK = {key: tuple(allowed) for key, allowed in RULES['look'].items()}
CUSTOM_KEY = re.compile(r'theme-custom-(base|text|accent|panel|popup|text-weak|'
                        r'on-accent|series[1-6]|ok|warn|error)')

lock = threading.Lock()


def is_hex(value):
    return isinstance(value, str) and HEX.fullmatch(value) is not None


def check_look(name, look):
    if look is None:
        return {}
    if not isinstance(look, dict):
        raise ValueError(f'{name}: the background settings are not a list of values')
    clean = {}
    for key, value in look.items():
        allowed = LOOK.get(key)
        if allowed is None:
            raise ValueError(f'{name}: {key} is not a background setting')
        if isinstance(allowed[0], str):
            ok = value in allowed
        else:
            ok = isinstance(value, int) and not isinstance(value, bool) \
                and allowed[0] <= value <= allowed[1]
        if not ok:
            raise ValueError(f'{name}: {value!r} is not right for {key}')
        clean[key] = value
    return clean


def check_themes(themes):
    """The list as it is to be written, or ValueError."""
    if not isinstance(themes, list):
        raise ValueError('themes must be a list')
    ids, names, clean = set(), set(), []
    for theme in themes:
        ident, name = theme.get('id'), theme.get('name')
        if not (isinstance(ident, str) and re.fullmatch(r'[a-z0-9-]+', ident)):
            raise ValueError('a theme has no usable id')
        if not (isinstance(name, str) and name.strip()):
            raise ValueError('a theme has no name')
        if ident == 'custom' or name.strip().lower() == 'custom':
            raise ValueError('"Custom" is taken: it is one\u2019s own theme in Lemnis')
        if ident in ids or name.strip().lower() in names:
            raise ValueError(f'"{name}" is there twice')
        ids.add(ident)
        names.add(name.strip().lower())
        colours = theme.get('colors', {})
        for key in SCALARS:
            if not is_hex(colours.get(key)):
                raise ValueError(f'{name}: {key} is not a colour')
        for key, length in LISTS.items():
            value = colours.get(key)
            if not (isinstance(value, list) and len(value) == length
                    and all(map(is_hex, value))):
                raise ValueError(f'{name}: {key} needs {length} colours')
        source = theme.get('source')
        clean.append({
            'id': ident, 'name': name.strip(),
            'source': source if isinstance(source, str) else None,
            'colors': {key: colours[key] for key in (*SCALARS, *LISTS)},
            'look': check_look(name, theme.get('look')),
        })
    return clean


def read_store(path):
    """(themes, revision). A file that cannot be read is an error, never empty:
    saving over it would lose what is in it."""
    if not path.exists():
        return [], ''
    raw = path.read_bytes()
    themes = json.loads(raw)['themes']
    # Saved before themes had a folder colour: the accent, as it was then.
    for theme in themes:
        colours = theme.get('colors')
        if isinstance(colours, dict) and 'folder' not in colours:
            colours['folder'] = colours.get('accent')
        # And before a background base: the base.
        if isinstance(colours, dict) and 'backdrop' not in colours:
            colours['backdrop'] = colours.get('base')
    return check_themes(themes), hashlib.sha256(raw).hexdigest()


def write_store(path, themes):
    path.parent.mkdir(parents=True, exist_ok=True)
    if path.exists():
        path.with_name(path.name + '.bak').write_bytes(path.read_bytes())
    new = path.with_name(path.name + '.new')
    new.write_text(json.dumps({'version': 1, 'themes': themes}, indent=2,
                              ensure_ascii=False) + '\n')
    os.replace(new, path)
    return hashlib.sha256(path.read_bytes()).hexdigest()


def shell_css(name):
    from gi.repository import Gio
    resource = Gio.Resource.load(SHELL_THEME)
    data = resource.lookup_data(f'/org/gnome/shell/theme/{name}',
                                Gio.ResourceLookupFlags.NONE)
    return data.get_data()


def gsettings(*args):
    env = {**os.environ, 'GSETTINGS_SCHEMA_DIR': str(SCHEMA_DIR)}
    done = subprocess.run(['gsettings', *args], env=env, capture_output=True,
                          text=True, timeout=10)
    if done.returncode:
        raise RuntimeError(done.stderr.strip() or 'gsettings failed')
    return done.stdout.strip()


def copy_to_custom(values, backup):
    if not SCHEMA_DIR.is_dir():
        raise RuntimeError('Lemnis is not installed')
    if not values or not all(CUSTOM_KEY.fullmatch(k) and is_hex(v)
                             for k, v in values.items()):
        raise ValueError('not the Custom theme’s colours')
    # What was there before this editor first wrote, kept once.
    if not backup.exists():
        before = {key: gsettings('get', SCHEMA, key).strip("'")
                  for key in ['theme', *values]}
        backup.parent.mkdir(parents=True, exist_ok=True)
        backup.write_text(json.dumps(before, indent=2) + '\n')
    for key, value in values.items():
        gsettings('set', SCHEMA, key, value)
    gsettings('set', SCHEMA, 'theme', 'custom')


class Handler(BaseHTTPRequestHandler):
    store = ROOT / 'themes' / 'curated.json'
    backup = ROOT / '.dev' / 'custom-before-theme-editor.json'

    def log_message(self, *args):
        pass

    def _send(self, status, body, kind='application/json'):
        if not isinstance(body, bytes):
            body = json.dumps(body).encode()
        self.send_response(status)
        self.send_header('Content-Type', f'{kind}; charset=utf-8')
        self.send_header('Content-Length', str(len(body)))
        self.send_header('Cache-Control', 'no-store')
        self.end_headers()
        self.wfile.write(body)

    def _local(self):
        """Only this page may ask: not another site open in the same browser,
        by its own name for this address or by writing to it."""
        hosts = {f'{h}:{self.server.server_port}' for h in ('127.0.0.1', 'localhost')}
        origin = self.headers.get('Origin')
        return (self.headers.get('Host') in hosts and
                (origin is None or origin.removeprefix('http://') in hosts))

    def do_GET(self):
        if not self._local():
            return self._send(403, {'error': 'refused'})
        path = self.path.split('?')[0]
        try:
            if path == '/api/config':
                return self._send(200, {'mode': 'dev'})
            if path == '/api/themes':
                with lock:
                    themes, revision = read_store(self.store)
                return self._send(200, {'themes': themes, 'revision': revision})
            if re.fullmatch(r'/gnome-shell-(dark|light)\.css', path):
                return self._send(200, shell_css(path[1:]), 'text/css')
            icon = FOLDER_ICON.fullmatch(path)
            if icon and (ADWAITA / f'{icon[1]}.svg').is_file():
                return self._send(200, (ADWAITA / f'{icon[1]}.svg').read_bytes(),
                                  'image/svg+xml')
            if path in FILES:
                file = FILES[path]
                return self._send(200, file.read_bytes(),
                                  TYPES.get(file.suffix, 'text/html'))
        except Exception as error:  # told to the page, which shows it
            return self._send(500, {'error': str(error)})
        return self._send(404, {'error': 'not found'})

    def do_POST(self):
        if not self._local() or self.headers.get_content_type() != 'application/json':
            return self._send(403, {'error': 'refused'})
        try:
            body = json.loads(self.rfile.read(int(self.headers['Content-Length'])))
            if self.path == '/api/themes':
                with lock:
                    _, revision = read_store(self.store)
                    if body.get('revision') != revision:
                        return self._send(409, {'error':
                            'The saved themes have changed since this page loaded. '
                            'Reload the page.'})
                    revision = write_store(self.store, check_themes(body['themes']))
                return self._send(200, {'revision': revision})
            if self.path == '/api/custom':
                copy_to_custom(body['values'], self.backup)
                return self._send(200, {'ok': True})
        except Exception as error:
            return self._send(400, {'error': str(error)})
        return self._send(404, {'error': 'not found'})


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--port', type=int, default=8765)
    parser.add_argument('--no-open', action='store_true')
    parser.add_argument('--store', type=Path, help='where the themes are saved')
    args = parser.parse_args()
    if args.store:
        Handler.store = args.store.resolve()
    try:
        server = ThreadingHTTPServer(('127.0.0.1', args.port), Handler)
    except OSError as error:
        raise SystemExit(f'Port {args.port} cannot be used ({error.strerror}). '
                         'Is the editor already running? Or pass --port.')
    address = f'http://127.0.0.1:{args.port}/'
    print(f'Open: {address}\nSaved themes: {Handler.store}\nCtrl+C stops it.',
          flush=True)
    if not args.no_open:
        threading.Timer(0.3, webbrowser.open, [address]).start()
    try:
        server.serve_forever()
    except KeyboardInterrupt:
        pass


if __name__ == '__main__':
    main()
