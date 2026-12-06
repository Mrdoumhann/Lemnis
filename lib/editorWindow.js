// The theme editor in the settings window: the page in editor/, shown by
// WebKit and served from the extension's own files, no server and no network.
// Themes saved there are the user's (the setting `user-themes`); it starts from
// Lemnis's own. Only the settings window uses this: never the Shell.
import Adw from 'gi://Adw';
import Gio from 'gi://Gio';
import GLib from 'gi://GLib';

import {TAKEN_NAMES} from './themes.js';
import {checkUserThemes, readUserThemes} from './userThemes.js';

const SCHEME = 'lemnis-editor';
const START = `${SCHEME}://app/`;
const SHELL_THEME = '/usr/share/gnome-shell/gnome-shell-theme.gresource';
const SCHEMA = 'org.gnome.shell.extensions.gnome-canvas';
const TYPES = {js: 'text/javascript', css: 'text/css', html: 'text/html', xml: 'text/xml',
    svg: 'image/svg+xml', json: 'application/json'};
const NAME = /^[A-Za-z]+\.(js|css|html)$/;
const FOLDER_ICON = /^\/adwaita\/((?:places|status)\/(?:folder|user)-?[a-z-]*)\.svg$/;

let WebKit = null;
let context = null; // one for the settings window, as the scheme is registered once
let handler = null; // what the scheme asks, for the window open now
let window = null;

const readFile = path => GLib.file_get_contents(path)[1];

class Reply extends Error {
    constructor(status, message) {
        super(message);
        this.status = status;
    }
}

function body(request) {
    const stream = request.get_http_body();
    if (!stream)
        return {};
    const parts = [];
    for (let bytes; (bytes = stream.read_bytes(65536, null)).get_size() > 0;)
        parts.push(bytes.toArray());
    const all = new Uint8Array(parts.reduce((n, p) => n + p.length, 0));
    parts.reduce((at, p) => (all.set(p, at), at + p.length), 0);
    return JSON.parse(new TextDecoder().decode(all) || '{}');
}

// What the page asks for, as in tools/theme-editor/server.py.
function answer(settings, root, request) {
    const path = request.get_path();
    const post = request.get_http_method() === 'POST';
    const themesText = () => settings.get_string('user-themes');
    const revision = () => GLib.compute_checksum_for_string(GLib.ChecksumType.SHA256,
        themesText(), -1);
    const json = value => [new TextEncoder().encode(JSON.stringify(value)), 'json'];
    if (path === '/api/config')
        return json({mode: 'user'});
    if (path === '/api/themes' && !post)
        return json({themes: readUserThemes(themesText(), TAKEN_NAMES), revision: revision()});
    if (path === '/api/themes') {
        const asked = body(request);
        if (asked.revision !== revision())
            throw new Reply(409, 'The themes have changed since this page loaded. Reload it.');
        const clean = checkUserThemes(asked.themes, TAKEN_NAMES);
        if (clean instanceof Error)
            throw new Reply(400, clean.message);
        settings.set_string('user-themes', JSON.stringify(clean));
        // The theme in use, deleted: Lemnis's default again.
        const inUse = settings.get_string('theme');
        if (inUse.startsWith('user-') && !clean.some(t => t.id === inUse))
            settings.reset('theme');
        return json({revision: revision()});
    }
    if (path === '/api/use' && post) {
        const {id} = body(request);
        if (!readUserThemes(themesText(), TAKEN_NAMES).some(t => t.id === id))
            throw new Reply(400, 'Save the theme first.');
        settings.set_string('theme', id);
        return json({ok: true});
    }
    const shell = /^\/gnome-shell-(dark|light)\.css$/.exec(path);
    if (shell) {
        const data = Gio.Resource.load(SHELL_THEME).lookup_data(
            `/org/gnome/shell/theme/gnome-shell-${shell[1]}.css`, Gio.ResourceLookupFlags.NONE);
        return [data.toArray(), 'css'];
    }
    const icon = FOLDER_ICON.exec(path);
    if (icon) {
        for (const data of [GLib.get_user_data_dir(), ...GLib.get_system_data_dirs()]) {
            const file = GLib.build_filenamev([data, 'icons', 'Adwaita', 'scalable', `${icon[1]}.svg`]);
            if (GLib.file_test(file, GLib.FileTest.EXISTS))
                return [readFile(file), 'svg'];
        }
        throw new Reply(404, 'not found');
    }
    const fixed = {
        '/': 'editor/index.html', '/sources.js': 'editor/shippedSources.js',
        '/stylesheet.css': 'stylesheet.css', '/schema.xml': `schemas/${SCHEMA}.gschema.xml`,
    }[path];
    const [, folder, name] = /^\/(editor|lib)\/([^/]+)$/.exec(path) ?? [];
    const file = fixed ?? (folder && NAME.test(name) ? `${folder}/${name}` : null);
    if (file && GLib.file_test(`${root}/${file}`, GLib.FileTest.EXISTS))
        return [readFile(`${root}/${file}`), file.split('.').pop()];
    throw new Reply(404, 'not found');
}

function respond(request, bytes, type, status = 200) {
    const response = WebKit.URISchemeResponse.new(
        Gio.MemoryInputStream.new_from_bytes(new GLib.Bytes(bytes)), bytes.length);
    response.set_content_type(`${TYPES[type] ?? 'text/plain'}; charset=utf-8`);
    response.set_status(status, null);
    request.finish_with_response(response);
}

function prepare() {
    context = new WebKit.WebContext();
    context.register_uri_scheme(SCHEME, request => {
        try {
            if (!handler)
                throw new Reply(410, 'closed');
            const [bytes, type] = handler(request);
            respond(request, bytes, type);
        } catch (e) {
            const status = e instanceof Reply ? e.status : 500;
            if (!(e instanceof Reply))
                console.error(e, 'gnome-canvas: theme editor');
            respond(request, new TextEncoder().encode(JSON.stringify({error: e.message})),
                'json', status);
        }
    });
    const security = context.get_security_manager();
    security.register_uri_scheme_as_secure(SCHEME);
    security.register_uri_scheme_as_cors_enabled(SCHEME);
}

function webView() {
    // Its own folders, readable by nobody else.
    const own = (base, ...parts) => {
        const path = GLib.build_filenamev([base, 'gnome-canvas', ...parts]);
        GLib.mkdir_with_parents(path, 0o700);
        for (const folder of [path, GLib.path_get_dirname(path)]) {
            try {
                Gio.File.new_for_path(folder).set_attribute_uint32('unix::mode', 0o700,
                    Gio.FileQueryInfoFlags.NOFOLLOW_SYMLINKS, null);
            } catch {
                // Kept as it is.
            }
        }
        return path;
    };
    const view = new WebKit.WebView({
        web_context: context,
        // Its own place for what the page keeps, such as unsaved changes.
        network_session: WebKit.NetworkSession.new(own(GLib.get_user_data_dir(), 'theme-editor'),
            own(GLib.get_user_cache_dir(), 'theme-editor')),
    });
    const settings = view.get_settings();
    settings.enable_webgl = true;
    settings.enable_developer_extras = false;
    // Nowhere but its own page.
    view.connect('decide-policy', (_view, decision, kind) => {
        if (kind === WebKit.PolicyDecisionType.RESPONSE)
            return false;
        const uri = decision.get_navigation_action().get_request().get_uri();
        if (uri.startsWith(`${SCHEME}:`))
            return false;
        decision.ignore();
        return true;
    });
    view.connect('create', () => null);
    return view;
}

// Opens the editor, or brings it up if it is open. Returns what went wrong, or
// null.
export function openThemeEditor(settings, root, parent) {
    if (window) {
        window.present();
        return null;
    }
    try {
        // Loaded only now, so that the settings open without it.
        if (!WebKit) {
            imports.gi.versions.WebKit = '6.0';
            WebKit = imports.gi.WebKit;
        }
    } catch {
        return 'The theme editor needs WebKitGTK 6.0 (webkitgtk-6.0), which is not installed.';
    }
    if (!context)
        prepare();
    handler = request => answer(settings, root, request);
    const view = webView();
    const content = new Adw.ToolbarView({content: view});
    content.add_top_bar(new Adw.HeaderBar());
    window = new Adw.Window({
        title: 'Theme editor', content, transient_for: parent, modal: false,
        default_width: 1500, default_height: 950,
    });
    window.connect('close-request', () => {
        handler = null;
        window = null;
        return false;
    });
    view.load_uri(START);
    window.present();
    return null;
}

// For tests: the window open now.
export const editorWindow = () => window;
