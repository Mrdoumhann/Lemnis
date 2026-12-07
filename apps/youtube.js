// The YouTube widget's window: a bar with a search field, under it the videos
// found, and the one chosen playing in all the room there is. The pages are YouTube's own,
// with everything else hidden. Lemnis starts it and places it on the canvas;
// this talks to Lemnis in lines of JSON, out on stdout and in on stdin:
//   out: {type: 'pin' | 'above' | 'close'}, {type: 'url', url},
//        ('close': the widget is removed; its sign-in stays until signed out),
//        {type: 'ratio', ratio, extra} (a video's width over its height, 0 for
//        none; extra: how tall the bar above it is)
//   in:  {type: 'state', pinned, above}, {type: 'theme', panel, text, accent, onAccent}
// When Lemnis goes, stdin ends, and so does this.
//
// Run: gjs -m youtube.js <extension folder> <page to open or ''> <width> <height>
import Gdk from 'gi://Gdk?version=4.0';
import Gio from 'gi://Gio';
import GioUnix from 'gi://GioUnix';
import GLib from 'gi://GLib';
import GObject from 'gi://GObject';
import Gtk from 'gi://Gtk?version=4.0';
import Pango from 'gi://Pango';
import Secret from 'gi://Secret';
import Soup from 'gi://Soup?version=3.0';
import WebKit from 'gi://WebKit?version=6.0';

const APP_ID = 'io.github.mrdoumhann.Lemnis.YouTube';
const HOME = 'https://www.youtube.com/';
const BAR_HEIGHT = 30;
// How wide the search field is at its narrowest, in characters: in a window
// as wide as SEARCH_FROM. Wider, it grows by SEARCH_GROWS of what the window
// grows, and keeps SEARCH_FREE free on both sides, to move the window by.
const SEARCH_CHARS = 9;
const SEARCH_FROM = 440;
const SEARCH_GROWS = 0.5;
const SEARCH_FREE = 24;

// The bar: what is first at its start, what is last at its end, and the one
// between (the search field) in the middle, wider as the bar is.
const BarLayout = GObject.registerClass(class BarLayout extends Gtk.LayoutManager {
    vfunc_get_request_mode() {
        return Gtk.SizeRequestMode.CONSTANT_SIZE;
    }

    vfunc_measure(bar, orientation, _forSize) {
        let min = 0, nat = 0;
        for (let child = bar.get_first_child(); child; child = child.get_next_sibling()) {
            if (!child.visible)
                continue;
            const [m, n] = child.measure(orientation, -1);
            if (orientation === Gtk.Orientation.HORIZONTAL) {
                min += m;
                nat += n;
            } else {
                min = Math.max(min, m);
                nat = Math.max(nat, n);
            }
        }
        if (orientation === Gtk.Orientation.HORIZONTAL) {
            min += 2 * SEARCH_FREE;
            nat += 2 * SEARCH_FREE;
        }
        return [min, nat, -1, -1];
    }

    vfunc_allocate(bar, width, height, baseline) {
        const start = bar.get_first_child();
        const middle = start.get_next_sibling();
        const end = middle.get_next_sibling();
        const place = (child, x, w) => {
            const [, h] = child.measure(Gtk.Orientation.VERTICAL, w);
            const hh = Math.min(h, height);
            child.size_allocate(new Gdk.Rectangle({x: Math.round(x),
                y: Math.round((height - hh) / 2), width: Math.round(w), height: hh}), baseline);
        };
        const [, startW] = start.measure(Gtk.Orientation.HORIZONTAL, -1);
        const [, endW] = end.measure(Gtk.Orientation.HORIZONTAL, -1);
        const [least, narrow] = middle.measure(Gtk.Orientation.HORIZONTAL, -1);
        place(start, 0, startW);
        place(end, width - endW, endW);
        // Room for it between the two, with some free on both sides.
        const left = startW + SEARCH_FREE;
        const right = width - endW - SEARCH_FREE;
        const wanted = narrow + Math.max(0, width - (SEARCH_FROM - 2 * PAD)) * SEARCH_GROWS;
        const w = Math.max(least, Math.min(wanted, right - left));
        // In the middle, if it fits there.
        const x = Math.min(Math.max((width - w) / 2, left), right - w);
        place(middle, x, w);
    }
});
// The bar's padding on each side (its CSS).
const PAD = 4;
// Pages it may go to itself: YouTube, and Google's for signing in and for the
// question about cookies. Links anywhere else open in the browser.
const OWN_HOSTS = /^(?:(?:m|www|consent|accounts)\.youtube\.com|youtube\.com|youtu\.be|(?:accounts|consent|www)\.google\.(?:com|[a-z]{2}|co\.[a-z]{2}|com\.[a-z]{2}))$/;
const YOUTUBE_PAGE = /^https:\/\/(?:m|www)\.youtube\.com\//;
// What may be reopened: a search, or a video.
const REOPEN = /^https:\/\/(?:m|www)\.youtube\.com\/(?:results\?|watch\?)/;
// Signing in, it says what it is, as GNOME's own browser does: Google lets
// that one sign in.
const SIGN_IN_AGENT = 'Mozilla/5.0 (X11; Linux x86_64) AppleWebKit/605.1.15 ' +
    '(KHTML, like Gecko) Version/18.0 Safari/605.1.15';
const SIGN_IN = 'https://accounts.google.com/ServiceLogin?service=youtube&hl=en&' +
    'continue=https%3A%2F%2Fwww.youtube.com%2F';

// Runs before YouTube's own code on every page.
const SCRIPT = `
(() => {
    // WebKit says a video is in picture-in-picture once its window has been
    // resized, and YouTube's page pauses such a video. There is none here.
    for (const proto of [HTMLVideoElement.prototype, HTMLMediaElement.prototype]) {
        for (const name of ['webkitSupportsPresentationMode', 'webkitSetPresentationMode',
            'webkitPresentationMode'])
            delete proto[name];
    }
    try {
        Object.defineProperty(Document.prototype, 'pictureInPictureEnabled', {get: () => false});
    } catch {}
    // A window much smaller than the screen is taken for a phone's floating
    // one too. To the page, this window is as big as the screen.
    try {
        Object.defineProperty(window, 'outerWidth', {get: () => screen.width, configurable: true});
        Object.defineProperty(window, 'outerHeight', {get: () => screen.height, configurable: true});
    } catch {}

    // Small players are given less unless they ask for more: ask for 1080p, until
    // another is chosen in the player's settings (it keeps that one here).
    try {
        if (location.hostname.endsWith('youtube.com') && !localStorage.getItem('yt-player-quality')) {
            const now = Date.now();
            localStorage.setItem('yt-player-quality', JSON.stringify({
                data: JSON.stringify({quality: 1080, previousQuality: 1080}),
                expiration: now + 365 * 86400000, creation: now,
            }));
        }
    } catch {}

    // Which page it is, for the style sheet: a video, or a list.
    const root = document.documentElement;
    let ratio = -1;
    const post = r => {
        if (r !== ratio) {
            ratio = r;
            window.webkit.messageHandlers.lemnis.postMessage(JSON.stringify({ratio: r}));
        }
    };
    const measure = () => {
        const video = document.querySelector('#movie_player video');
        if (video?.videoWidth && video.videoHeight && root.dataset.lemnis === 'watch')
            post(video.videoWidth / video.videoHeight);
    };
    const mark = () => {
        const watching = location.pathname === '/watch';
        root.dataset.lemnis = watching ? 'watch' : 'list';
        if (watching) {
            measure();
            noNext();
        } else {
            // Not on in a corner of the list: stopped.
            document.getElementById('movie_player')?.stopVideo?.();
            post(0);
        }
    };
    // No video after this one by itself: the player's autoplay switch off.
    const noNext = (tries = 20) => {
        const toggle = document.querySelector('.ytp-autonav-toggle-button');
        if (toggle?.getAttribute('aria-checked') === 'true')
            toggle.click();
        else if (!toggle && tries > 0)
            setTimeout(() => noNext(tries - 1), 500);
    };
    for (const name of ['pushState', 'replaceState']) {
        const original = history[name];
        history[name] = function (...args) {
            const result = original.apply(this, args);
            mark();
            return result;
        };
    }
    window.addEventListener('popstate', mark);
    document.addEventListener('yt-navigate-finish', mark);
    // How loud, for the bar's button.
    document.addEventListener('volumechange', e => {
        const video = e.target;
        if (video instanceof HTMLVideoElement)
            window.webkit.messageHandlers.lemnis.postMessage(
                JSON.stringify({volume: video.muted ? 0 : video.volume}));
    }, true);
    document.addEventListener('loadedmetadata', measure, true);
    document.addEventListener('resize', measure, true);
    mark();
})();
`;

// All but the videos found, and on a video's page all but the video.
const STYLE = `
#masthead-container, tp-yt-app-drawer#guide, ytd-mini-guide-renderer, ytd-miniplayer,
#chip-bar, ytd-search-header-renderer, ytd-feed-filter-chip-bar-renderer,
ytd-reel-shelf-renderer, ytd-rich-shelf-renderer, grid-shelf-view-model, ytm-shorts-lockup-view-model,
ytd-video-renderer:has(a[href^="/shorts/"]),
ytd-ad-slot-renderer, ytd-in-feed-ad-layout-renderer, ytd-promoted-sparkles-web-renderer,
ytd-promoted-video-renderer, ytd-search-pyv-renderer, ytd-statement-banner-renderer,
ytd-mealbar-promo-renderer, ytd-background-promo-renderer, ytd-banner-promo-renderer,
ytd-horizontal-card-list-renderer, ytd-shelf-renderer, ytd-clarification-renderer,
ytd-info-panel-container-renderer, ytd-search-refinement-card-renderer, #survey {
    display: none !important;
}
ytd-app { --ytd-masthead-height: 0px !important; }
/* Each video found: its picture across the window, its title under it. */
ytd-video-renderer #dismissible { flex-direction: column !important; }
ytd-video-renderer ytd-thumbnail.ytd-video-renderer {
    width: 100% !important; max-width: none !important; min-width: 0 !important;
    flex: none !important; margin: 0 0 8px !important;
}
ytd-video-renderer .text-wrapper { max-width: none !important; width: 100% !important; min-width: 0 !important; }
ytd-video-renderer { margin-top: 12px !important; }
ytd-expandable-metadata-renderer, ytd-video-renderer .metadata-snippet-container,
ytd-video-renderer .metadata-snippet-container-one-line,
ytd-video-renderer ytd-badge-supported-renderer { display: none !important; }
ytd-search #container.ytd-search { padding: 0 12px !important; }
#page-manager.ytd-app { margin-top: 0 !important; }

/* Outside a video, the page is see-through: the widget's own body shows, as
   every widget's does. */
html:not([data-lemnis="watch"]), html:not([data-lemnis="watch"]) body,
html:not([data-lemnis="watch"]) ytd-app, html:not([data-lemnis="watch"]) #content.ytd-app,
html:not([data-lemnis="watch"]) ytd-page-manager, html:not([data-lemnis="watch"]) ytd-search,
html:not([data-lemnis="watch"]) ytd-browse {
    background: transparent !important;
    --yt-spec-base-background: transparent !important;
    --yt-spec-general-background-a: transparent !important;
}

/* A video: over all of it. */
html[data-lemnis="watch"], html[data-lemnis="watch"] body {
    overflow: hidden !important; background: #000 !important;
}
html[data-lemnis="watch"] #below, html[data-lemnis="watch"] #secondary {
    display: none !important;
}
html[data-lemnis="watch"] #movie_player {
    position: fixed !important; inset: 0 !important;
    width: 100vw !important; height: 100vh !important; z-index: 10000 !important;
}
html[data-lemnis="watch"] #movie_player .html5-video-container {
    position: absolute !important; inset: 0 !important;
    width: 100% !important; height: 100% !important;
}
html[data-lemnis="watch"] #cinematics, html[data-lemnis="watch"] #cinematics-container {
    display: none !important;
}
html[data-lemnis="watch"] #movie_player video {
    width: 100% !important; height: 100% !important; left: 0 !important; top: 0 !important;
    object-fit: contain !important;
}
/* No other videos at its end, and no buttons for sizes there are not. */
.html5-endscreen, .ytp-endscreen-content, .ytp-ce-element, .ytp-autonav-endscreen-countdown-overlay,
.ytp-autonav-toggle-button-container, .ytp-size-button, .ytp-miniplayer-button,
.ytp-pip-button, .ytp-pause-overlay { display: none !important; }
/* YouTube's own questions over it (the one about cookies among them), and
   the shade behind them under them: on a par, the shade comes later in the
   page and takes their clicks. */
tp-yt-iron-overlay-backdrop { z-index: 20000 !important; }
ytd-popup-container, tp-yt-paper-dialog, ytd-consent-bump-v2-lightbox { z-index: 20001 !important; }
`;

// Browsers whose sign-in it can use: where their files are, under the home
// folder, and the name of their cookies' password in the keyring.
const BROWSERS = [
    {id: 'brave', name: 'Brave', folders: ['.config/BraveSoftware/Brave-Browser'], keyring: 'brave'},
    {id: 'chrome', name: 'Chrome', folders: ['.config/google-chrome'], keyring: 'chrome'},
    {id: 'chromium', name: 'Chromium', folders: ['.config/chromium'], keyring: 'chromium'},
    {id: 'firefox', name: 'Firefox', folders: ['.mozilla/firefox', '.config/mozilla/firefox']},
];
// Where Chromium's kind keep that password.
const KEYRING_SCHEMA = new Secret.Schema('chrome_libsecret_os_crypt_password_v2',
    Secret.SchemaFlags.DONT_MATCH_NAME, {application: Secret.SchemaAttributeType.STRING});
const SAME_SITE = {none: Soup.SameSitePolicy.NONE, lax: Soup.SameSitePolicy.LAX,
    strict: Soup.SameSitePolicy.STRICT};

// The browsers that are there, each with its folder. For tests,
// LEMNIS_BROWSER_ROOT=<id>:<folder> stands for them all.
function browsersHere() {
    const test = GLib.getenv('LEMNIS_BROWSER_ROOT');
    if (test) {
        const [id, ...rest] = test.split(':');
        const browser = BROWSERS.find(b => b.id === id);
        return browser ? [{...browser, folder: rest.join(':')}] : [];
    }
    const found = [];
    for (const browser of BROWSERS) {
        const folder = browser.folders.map(f => GLib.build_filenamev([GLib.get_home_dir(), f]))
            .find(f => GLib.file_test(f, GLib.FileTest.IS_DIR));
        if (folder)
            found.push({...browser, folder});
    }
    return found;
}

// The keyring's password for a browser's cookies, or '' if it has none there.
function keyringPassword(browser) {
    return new Promise(resolve => {
        if (!browser.keyring) {
            resolve('');
            return;
        }
        const test = GLib.getenv('LEMNIS_BROWSER_ROOT');
        if (test) {
            resolve(GLib.getenv('LEMNIS_BROWSER_KEY') ?? '');
            return;
        }
        Secret.password_lookup(KEYRING_SCHEMA, {application: browser.keyring}, null,
            (_s, result) => {
                try {
                    resolve(Secret.password_lookup_finish(result) ?? '');
                } catch {
                    resolve('');
                }
            });
    });
}

// Its YouTube and Google cookies: resolves to a list, or {error}.
function browserCookies(browser) {
    return keyringPassword(browser).then(password => new Promise(resolve => {
        let process;
        try {
            process = Gio.Subprocess.new(['python3', own(root, 'apps', 'browserCookies.py'),
                browser.id, browser.folder],
            Gio.SubprocessFlags.STDIN_PIPE | Gio.SubprocessFlags.STDOUT_PIPE);
        } catch (e) {
            resolve({error: `Python 3 is needed: ${e.message}`});
            return;
        }
        process.communicate_utf8_async(`${password}\n`, null, (_p, result) => {
            try {
                const [, out] = process.communicate_utf8_finish(result);
                resolve(JSON.parse(out));
            } catch (e) {
                resolve({error: e.message});
            }
        });
    }));
}

const [root = '', given = '', widthArg = '440', heightArg = '560'] = ARGV;
// Kept from when it showed the pages for phones: the same page for computers.
const startPage = given.replace(/^https:\/\/m\.youtube\.com\//, HOME);
const own = (...parts) => GLib.build_filenamev(parts);
// A browser tab at most this often for pages that send it elsewhere by
// themselves.
const OUTSIDE_MS = 3000;
// Sent away from its own pages twice within this, it stops.
const BOUNCE_MS = 30000;

// A folder of its own that nobody else may read (the sign-in is kept there),
// made so, or made so again.
function privateFolder(path) {
    GLib.mkdir_with_parents(path, 0o700);
    try {
        Gio.File.new_for_path(path).set_attribute_uint32('unix::mode', 0o700,
            Gio.FileQueryInfoFlags.NOFOLLOW_SYMLINKS, null);
    } catch (e) {
        printerr(`youtube: ${path}: ${e.message}`);
    }
    return path;
}

function isOwn(uri) {
    try {
        const host = GLib.Uri.parse(uri, GLib.UriFlags.NONE).get_host() ?? '';
        return OWN_HOSTS.test(host);
    } catch {
        return false;
    }
}

// Where a link through YouTube's redirect (in descriptions, comments) leads,
// or null.
function leadsTo(uri) {
    try {
        const parsed = GLib.Uri.parse(uri, GLib.UriFlags.NONE);
        if (!/^(?:www\.|m\.)?youtube\.com$/.test(parsed.get_host() ?? '') ||
            parsed.get_path() !== '/redirect')
            return null;
        const q = GLib.Uri.parse_params(parsed.get_query() ?? '', -1, '&',
            GLib.UriParamsFlags.NONE)?.q;
        return q && /^https?:\/\//i.test(q) ? q : null;
    } catch {
        return null;
    }
}

function send(message) {
    print(JSON.stringify(message));
}

const escape = text => String(text).replace(/[&<>"';]/g, c => `&#${c.charCodeAt(0)};`);

const app = new Gtk.Application({
    application_id: APP_ID, flags: Gio.ApplicationFlags.NON_UNIQUE,
});

app.connect('activate', () => {
    const icon = name => Gtk.Image.new_from_gicon(Gio.FileIcon.new(
        Gio.File.new_for_path(own(root, 'icons', `lemnis-${name}-symbolic.svg`))));
    const button = (child, tooltip, action, toggle = false) => {
        const b = toggle ? new Gtk.ToggleButton({tooltip_text: tooltip})
            : new Gtk.Button({tooltip_text: tooltip});
        b.set_child(typeof child === 'string' ? Gtk.Image.new_from_icon_name(child) : child);
        b.set_focus_on_click(false);
        b.connect('clicked', action);
        return b;
    };
    let theme = {panel: '#242424', text: '#ffffff', accent: '#3584e4', onAccent: '#ffffff'};

    // What the pages keep (signing in, the answer about cookies), in a place
    // of its own.
    // Readable by nobody else: the Google sign-in is there.
    privateFolder(own(GLib.get_user_data_dir(), 'gnome-canvas'));
    privateFolder(own(GLib.get_user_cache_dir(), 'gnome-canvas'));
    const session = WebKit.NetworkSession.new(
        privateFolder(own(GLib.get_user_data_dir(), 'gnome-canvas', 'youtube')),
        privateFolder(own(GLib.get_user_cache_dir(), 'gnome-canvas', 'youtube')));
    // Nothing is downloaded.
    session.connect('download-started', (_s, download) => download.cancel());
    session.get_cookie_manager().set_persistent_storage(
        own(GLib.get_user_data_dir(), 'gnome-canvas', 'youtube', 'cookies.sqlite'),
        WebKit.CookiePersistentStorage.SQLITE);
    const content = new WebKit.UserContentManager();
    // On YouTube's own pages only: Google's (signing in, the question about
    // cookies) keep their look, white and readable.
    content.add_style_sheet(new WebKit.UserStyleSheet(STYLE,
        WebKit.UserContentInjectedFrames.TOP_FRAME, WebKit.UserStyleLevel.USER,
        ['https://www.youtube.com/*', 'https://m.youtube.com/*'], null));
    content.add_script(new WebKit.UserScript(SCRIPT,
        WebKit.UserContentInjectedFrames.TOP_FRAME, WebKit.UserScriptInjectionTime.START,
        null, null));
    content.register_script_message_handler('lemnis', null);
    // A video chosen plays at once, with its sound.
    const view = new WebKit.WebView({network_session: session, user_content_manager: content,
        website_policies: new WebKit.WebsitePolicies({autoplay: WebKit.AutoplayPolicy.ALLOW}),
        vexpand: true, hexpand: true});
    // See-through where a page is: the window's body shows. Google's own
    // pages (signing in, the question about cookies) are white, as they
    // expect to be: their text is dark.
    const clear = new Gdk.RGBA();
    clear.parse('rgba(0,0,0,0)');
    const white = new Gdk.RGBA();
    white.parse('#ffffff');
    view.set_background_color(clear);
    const settings = view.get_settings();
    // WebKit's own: the pages for computers.
    const ownAgent = settings.user_agent;
    settings.enable_developer_extras = false;
    settings.media_playback_requires_user_gesture = false;

    // Links away from YouTube go to the browser; so do new windows.
    // Only web pages: a page could link to any other kind of address, and
    // each opens what this computer has for it.
    // A link clicked opens at once; a page sending this elsewhere by itself,
    // no more often than OUTSIDE_MS.
    let lastOutside = 0;
    const outside = (uri, byItself = false) => {
        if (!/^https?:\/\//i.test(uri))
            return;
        const now = GLib.get_monotonic_time() / 1000;
        if (byItself && now - lastOutside < OUTSIDE_MS)
            return;
        if (byItself)
            lastOutside = now;
        // For tests: said, not opened.
        if (GLib.getenv('LEMNIS_YT_OUTSIDE'))
            printerr(`YTOUTSIDE ${uri}`);
        else
            Gio.AppInfo.launch_default_for_uri_async(uri, null, null, null);
    };
    // No camera, microphone, place, notifications or anything else asked for.
    view.connect('permission-request', (_v, request) => {
        request.deny();
        return true;
    });
    view.connect('decide-policy', (_v, decision, kind) => {
        // Only what it shows itself: nothing to save.
        if (kind === WebKit.PolicyDecisionType.RESPONSE) {
            // A page of another site, not to be shown here: refused before
            // any of it runs, and kept out of the history (the check once
            // it is shown, below, is for what this misses).
            const uri = decision.get_request().get_uri();
            if (decision.is_main_frame_main_resource() && !signingIn &&
                /^https?:\/\//i.test(uri) && !isOwn(uri)) {
                decision.ignore();
                sentAway(uri);
                return true;
            }
            if (decision.is_mime_type_supported())
                return false;
            decision.ignore();
            return true;
        }
        const action = decision.get_navigation_action();
        const uri = action.get_request().get_uri();
        // Not clicked: as often as a page sending it away by itself.
        const byItself = !action.is_user_gesture();
        // A link in a description goes through YouTube's own redirect: where
        // it leads opens in the browser, and the video stays.
        const away = leadsTo(uri);
        if (away) {
            outside(away, byItself);
            decision.ignore();
            return true;
        }
        if (kind === WebKit.PolicyDecisionType.NEW_WINDOW_ACTION) {
            if (isOwn(uri))
                view.load_uri(uri);
            else
                outside(uri, byItself);
            decision.ignore();
            return true;
        }
        if (action.get_navigation_type() === WebKit.NavigationType.LINK_CLICKED && !isOwn(uri)) {
            outside(uri, byItself);
            decision.ignore();
            return true;
        }
        return false;
    });

    const search = new Gtk.SearchEntry({placeholder_text: 'Search', tooltip_text: 'Search YouTube'});
    search.connect('activate', () => {
        const words = search.text.trim();
        if (words)
            view.load_uri(`${HOME}results?search_query=${encodeURIComponent(words)}`);
    });
    const back = button(icon('back'), 'Back', () => view.go_back());
    back.sensitive = false;
    let quiet = false; // while Lemnis says how they are
    const pin = button(icon('pin'), 'Pin to canvas', () => !quiet && send({type: 'pin'}), true);
    const above = button(icon('above'), 'In front of windows',
        () => !quiet && send({type: 'above'}), true);
    // Removes the widget; the sign-in stays, for the next one, until signed
    // out.
    const close = button(icon('close'), 'Close', () => send({type: 'close'}));
    // Signing in: with YouTube Premium, no adverts.
    let signingIn = false;
    let lastList = '';
    // Signed in here, or as a browser on this computer is: its cookies for
    // YouTube and Google, copied into this window's own.
    const signInWithGoogle = () => {
        signingIn = true;
        settings.user_agent = SIGN_IN_AGENT;
        view.load_uri(SIGN_IN);
    };
    const cookies = session.get_cookie_manager();
    const useBrowser = async browser => {
        showStart(`Signing in as in ${browser.name}…`);
        const list = await browserCookies(browser);
        if (!Array.isArray(list)) {
            showStart(`${browser.name}'s sign-in could not be used. ${list?.error ?? ''}`);
            return;
        }
        const now = Date.now() / 1000;
        const adding = list.filter(c => !c.expires || c.expires > now).map(c => new Promise(done => {
            const cookie = Soup.Cookie.new(c.name, c.value, c.domain, c.path || '/', -1);
            if (c.expires)
                cookie.set_expires(GLib.DateTime.new_from_unix_utc(c.expires));
            cookie.set_secure(!!c.secure);
            cookie.set_http_only(!!c.httpOnly);
            if (SAME_SITE[c.sameSite] !== undefined)
                cookie.set_same_site_policy(SAME_SITE[c.sameSite]);
            cookies.add_cookie(cookie, null, (_m, result) => {
                try {
                    cookies.add_cookie_finish(result);
                } catch {
                    // One fewer.
                }
                done();
            });
        }));
        await Promise.all(adding);
        const signed = list.some(c => /^(?:__Secure-[13]PSID|SID|SAPISID)$/.test(c.name));
        if (!signed) {
            showStart(`${browser.name} is not signed in to YouTube.`);
            return;
        }
        checkSignedIn();
        if (lastList)
            view.load_uri(lastList);
        else
            showStart(`Signed in as in ${browser.name}. Look for a video above.`);
    };
    // Signed in or not, as its cookies say: the menu offers signing in, or
    // out.
    const SIGNED = /^(?:LOGIN_INFO|SID|SAPISID|__Secure-[13]PSID|__Secure-3PAPISID)$/;
    const checkSignedIn = () => {
        cookies.get_cookies(HOME, null, (_m, result) => {
            let list = [];
            try {
                list = cookies.get_cookies_finish(result);
            } catch {
                // None known.
            }
            setSignedIn(list.some(c => SIGNED.test(c.get_name())));
        });
    };
    // Signing out: all the window kept goes, the sign-in with it.
    const signOut = () => {
        session.get_website_data_manager().clear(WebKit.WebsiteDataTypes.ALL, 0, null,
            (manager, result) => {
                try {
                    manager.clear_finish(result);
                } catch (e) {
                    printerr(`youtube: signing out: ${e.message}`);
                }
                setSignedIn(false);
                lastList = '';
                showStart('Signed out. Look for a video above.');
                checkSignedIn();
            });
    };
    const menuBox = new Gtk.Box({orientation: Gtk.Orientation.VERTICAL, spacing: 2});
    const signInMenu = new Gtk.Popover({child: menuBox});
    const menuItem = (label, action) => {
        const item = new Gtk.Button({label, css_classes: ['flat']});
        item.get_child().xalign = 0;
        item.connect('clicked', () => {
            signInMenu.popdown();
            action();
        });
        menuBox.append(item);
    };
    const signIn = new Gtk.MenuButton({child: icon('account'),
        tooltip_text: 'Sign in to YouTube', popover: signInMenu});
    function setSignedIn(on) {
        for (let child = menuBox.get_first_child(); child;) {
            const next = child.get_next_sibling();
            menuBox.remove(child);
            child = next;
        }
        if (on) {
            menuItem('Sign out', signOut);
        } else {
            for (const browser of browsersHere())
                menuItem(`Use ${browser.name}'s sign-in`, () => useBrowser(browser));
            menuItem('Sign in with Google', signInWithGoogle);
        }
        signIn.tooltip_text = on ? 'Signed in to YouTube' : 'Sign in to YouTube';
        if (GLib.getenv('LEMNIS_YT_DEBUG'))
            printerr(`YTSIGNED ${on}`);
    }
    setSignedIn(false);
    checkSignedIn();
    // How loud: the video's own sound, not the computer's.
    let quietVolume = false;
    const volume = new Gtk.ScaleButton({
        adjustment: new Gtk.Adjustment({lower: 0, upper: 1, step_increment: 0.05,
            page_increment: 0.1, value: 1}),
        icons: ['audio-volume-muted-symbolic', 'audio-volume-high-symbolic',
            'audio-volume-low-symbolic', 'audio-volume-medium-symbolic'],
        tooltip_text: 'Volume', visible: false,
    });
    volume.connect('value-changed', (_b, value) => {
        if (quietVolume)
            return;
        view.evaluate_javascript(`((v) => {
            const player = document.getElementById('movie_player');
            const video = document.querySelector('#movie_player video');
            if (v > 0) {
                player?.unMute?.();
                player?.setVolume?.(Math.round(v * 100));
                if (video) {
                    video.muted = false;
                    video.volume = v;
                }
            } else {
                player?.mute?.();
                if (video)
                    video.muted = true;
            }
        })(${Number(value) || 0})`, -1, null, null, null, null);
    });

    // The search field in the middle, no wider than it needs to be: the bar
    // around it is free to move the window by.
    // 12px between icons, with their padding, as in the other widgets' bars.
    const buttons = new Gtk.Box({spacing: 4});
    for (const part of [volume, signIn, pin, above, close])
        buttons.append(part);
    search.width_chars = 6;
    search.max_width_chars = SEARCH_CHARS;
    const bar = new Gtk.Box({css_classes: ['lemnis-bar'], height_request: BAR_HEIGHT,
        layout_manager: new BarLayout()});
    for (const part of [back, search, buttons])
        bar.append(part);
    // Moved by its bar, which is above the page, not over it: the player's
    // own buttons at its top stay free.
    const handle = new Gtk.WindowHandle({child: bar});
    // Off YouTube's own pages (signing in, Google's question about cookies):
    // where it is, and whether the connection is safe, as a browser's
    // address bar says, for there is none.
    const whereIcon = new Gtk.Image();
    const whereHost = new Gtk.Label({xalign: 0, hexpand: true,
        ellipsize: Pango.EllipsizeMode.END});
    const where = new Gtk.Box({spacing: 6, css_classes: ['lemnis-where'], visible: false});
    where.append(whereIcon);
    where.append(whereHost);
    const showWhere = () => {
        const uri = view.get_uri() ?? '';
        let host = '';
        try {
            host = GLib.Uri.parse(uri, GLib.UriFlags.NONE).get_host() ?? '';
        } catch {
            // Not a web page.
        }
        where.visible = !!host && !YOUTUBE_PAGE.test(uri);
        view.set_background_color(where.visible ? white : clear);
        if (!where.visible)
            return;
        const [tls, , errors] = view.get_tls_info();
        const safe = uri.startsWith('https://') && tls && errors === 0;
        whereIcon.icon_name = safe ? 'channel-secure-symbolic' : 'channel-insecure-symbolic';
        whereHost.label = safe ? host : `Not secure: ${host}`;
        where.tooltip_text = safe ? `Connected safely to ${host}` : `The connection to ${host} is not safe`;
        if (GLib.getenv('LEMNIS_YT_DEBUG'))
            printerr(`YTWHERE ${whereHost.label} ${whereIcon.icon_name}`);
    };
    const column = new Gtk.Box({orientation: Gtk.Orientation.VERTICAL});
    column.append(handle);
    column.append(where);
    column.append(view);

    const win = new Gtk.ApplicationWindow({
        application: app, title: 'YouTube', css_classes: ['lemnis-youtube'],
        default_width: Number(widthArg) || 440, default_height: Number(heightArg) || 560,
    });
    // No title bar: the bar above is the widget's.
    win.set_titlebar(new Gtk.Box({visible: false}));
    win.set_child(column);
    // Closed (its × or Alt+F4): Lemnis ends it and keeps the widget, to open
    // again from the canvas menu or at the next login.
    win.connect('close-request', () => {
        send({type: 'close'});
        return true;
    });

    let watching = false;
    const setWatching = on => {
        watching = on;
        volume.visible = on;
    };

    content.connect('script-message-received::lemnis', (_c, value) => {
        let message;
        try {
            message = JSON.parse(value.to_string());
        } catch {
            return;
        }
        if ('volume' in message) {
            quietVolume = true;
            volume.value = Math.min(Math.max(Number(message.volume) || 0, 0), 1);
            quietVolume = false;
            return;
        }
        let ratio = Number(message.ratio);
        if (!Number.isFinite(ratio) || ratio < 0)
            return;
        ratio = Math.min(ratio, 4);
        setWatching(ratio > 0);
        send({type: 'ratio', ratio, extra: handle.get_height() || BAR_HEIGHT});
    });

    // A page that goes elsewhere by itself (a redirect, a script): only to
    // YouTube's and Google's own pages, but while signing in; anywhere else
    // opens in the browser instead, and this goes back to where it was. A
    // page's address is known here once it starts to come in.
    // A page of YouTube's sent it to another site by itself: that site opens
    // in the browser. Sent away again soon after, it stops on a page of its
    // own instead, and nothing more opens: a page sending it away each time it
    // loads cannot keep it going. True when it stopped.
    let lastBlock = -Infinity;
    const sentAway = uri => {
        const now = GLib.get_monotonic_time() / 1000;
        const again = now - lastBlock < BOUNCE_MS;
        lastBlock = now;
        if (!again) {
            outside(uri, true);
            return false;
        }
        const kept = startText;
        showStart('A page kept sending this away from YouTube, so it was stopped. ' +
            'Look for a video above.');
        startText = kept;
        return true;
    };
    // What the check before it is shown misses: back to the page before.
    view.connect('load-changed', (_v, event) => {
        if (event !== WebKit.LoadEvent.COMMITTED && event !== WebKit.LoadEvent.FINISHED)
            return;
        const uri = view.get_uri() ?? '';
        if (event === WebKit.LoadEvent.FINISHED && YOUTUBE_PAGE.test(uri))
            checkSignedIn();
        if (event === WebKit.LoadEvent.COMMITTED && /^https?:\/\//i.test(uri) &&
            !isOwn(uri) && !signingIn) {
            view.stop_loading();
            if (sentAway(uri))
                return;
            if (view.can_go_back())
                view.go_back();
            else
                view.load_uri(HOME);
            return;
        }
        showWhere();
    });

    view.connect('notify::uri', () => {
        back.sensitive = view.can_go_back();
        showWhere();
        const uri = view.get_uri() ?? '';
        // Back from signing in.
        if (signingIn && YOUTUBE_PAGE.test(uri)) {
            signingIn = false;
            settings.user_agent = ownAgent;
            if (lastList)
                view.load_uri(lastList);
            else
                showStart();
            return;
        }
        if (REOPEN.test(uri))
            send({type: 'url', url: uri});
        if (/^https:\/\/(?:m|www)\.youtube\.com\/results\?/.test(uri))
            lastList = uri;
        if (!/^https:\/\/(?:m|www)\.youtube\.com\/watch\?/.test(uri) && watching) {
            setWatching(false);
            send({type: 'ratio', ratio: 0, extra: 0});
        }
    });

    // Before anything is looked for.
    let startText = 'Look for a video above.';
    const showStart = (text = startText) => {
        startText = text;
        view.load_html(`<!DOCTYPE html><html><body style="margin:0;height:100vh;display:flex;
            align-items:center;justify-content:center;background:transparent;
            color:${escape(theme.text)};font:15px sans-serif;opacity:0.85">
            <p style="max-width:80%;text-align:center">${escape(startText)}</p></body></html>`,
        'about:blank');
    };

    // Lemnis's colours.
    const css = new Gtk.CssProvider();
    Gtk.StyleContext.add_provider_for_display(Gdk.Display.get_default(), css,
        Gtk.STYLE_PROVIDER_PRIORITY_APPLICATION);
    const paint = t => {
        css.load_from_string(`
            /* As every widget in the Shell (lib/themeCss.js): its body and bar as
               see-through, the same line around it and the same shadow, not GTK's. */
            window.lemnis-youtube, window.lemnis-youtube:backdrop {
                border-radius: 14px; background: alpha(${t.panel}, 0.86);
                border: 1px solid alpha(${t.text}, 0.12); outline: none;
                box-shadow: 0 2px 10px rgba(0, 0, 0, 0.25); }
            .lemnis-bar { background-color: alpha(${t.panel}, 0.92); color: ${t.text}; padding: 3px 4px; }
            .lemnis-where { background-color: alpha(${t.panel}, 0.92); color: ${t.text}; padding: 2px 10px 4px; font-size: 0.9em; }
            .lemnis-bar button, .lemnis-bar scalebutton > button,
            .lemnis-bar menubutton > button { min-width: 16px; min-height: 16px; padding: 4px; border-radius: 7px;
                background: none; box-shadow: none; border: none; color: ${t.text}; }
            .lemnis-bar button:hover { background-color: alpha(${t.text}, 0.12); }
            .lemnis-bar button:checked { background-color: ${t.accent}; color: ${t.onAccent}; }
            .lemnis-bar button:disabled { opacity: 0.4; }
            .lemnis-bar entry { background-color: alpha(${t.text}, 0.08); color: ${t.text};
                border-radius: 8px; min-height: 24px; padding-top: 0; padding-bottom: 0; box-shadow: none; }
            .lemnis-bar entry:focus-within { outline: 2px solid alpha(${t.accent}, 0.8); outline-offset: -2px; }
        `);
    };
    paint(theme);

    // What Lemnis says.
    const input = new Gio.DataInputStream({
        base_stream: new GioUnix.InputStream({fd: 0, close_fd: false}),
    });
    const read = () => input.read_line_async(GLib.PRIORITY_DEFAULT, null, (_s, result) => {
        let line;
        try {
            [line] = input.read_line_finish_utf8(result);
        } catch {
            line = null;
        }
        if (line === null) {
            app.quit();
            return;
        }
        try {
            const message = JSON.parse(line);
            if (message.type === 'state') {
                quiet = true;
                pin.active = !!message.pinned;
                above.active = !!message.above;
                quiet = false;
                pin.tooltip_text = message.pinned ? 'Unpin from canvas' : 'Pin to canvas';
                above.tooltip_text = message.above ? 'Back behind windows' : 'In front of windows';
            } else if (message.type === 'theme') {
                theme = message;
                paint(theme);
                if (!YOUTUBE_PAGE.test(view.get_uri() ?? ''))
                    showStart();
            }
        } catch (e) {
            printerr(`youtube: ${e.message}`);
        }
        read();
    });
    read();

    // For tests: answers YouTube's question about cookies, opens a page, and
    // says every half second how the video is.
    const debug = GLib.getenv('LEMNIS_YT_DEBUG');
    if (debug) {
        const js = code => view.evaluate_javascript(code, -1, null, null, null, null);
        // A script put in this file is run, once, on the page shown.
        const jsFile = GLib.getenv('LEMNIS_YT_JSFILE');
        if (jsFile) {
            GLib.timeout_add(GLib.PRIORITY_DEFAULT, 500, () => {
                try {
                    const [, bytes] = GLib.file_get_contents(jsFile);
                    GLib.unlink(jsFile);
                    const code = new TextDecoder().decode(bytes);
                    if (code === '!signout') {
                        signOut();
                    } else if (code === '!signin') {
                        const cookie = Soup.Cookie.new('LOGIN_INFO', 'test', '.youtube.com', '/', 3600);
                        cookie.set_secure(true);
                        cookies.add_cookie(cookie, null, () => checkSignedIn());
                    }
                    else
                        js(code);
                } catch {
                    // None now.
                }
                return true;
            });
        }
        // A script run on every page of YouTube's that loads.
        const every = GLib.getenv('LEMNIS_YT_EVERY');
        if (every) {
            view.connect('load-changed', (_v, event) => {
                if (event === WebKit.LoadEvent.FINISHED && YOUTUBE_PAGE.test(view.get_uri() ?? ''))
                    js(every);
            });
        }
        GLib.timeout_add(GLib.PRIORITY_DEFAULT, 6000, () => {
            js(`[...document.querySelectorAll('button')].find(b => /Reject all/i.test(b.textContent))?.click()`);
            GLib.timeout_add(GLib.PRIORITY_DEFAULT, 4000, () => {
                if (debug === 'signin')
                    signInWithGoogle();
                else if (debug === 'browser')
                    useBrowser(browsersHere()[0]);
                else if (debug.startsWith('js:'))
                    js(debug.slice(3));
                else
                    view.load_uri(debug);
                return false;
            });
            return false;
        });
        GLib.timeout_add(GLib.PRIORITY_DEFAULT, 1000, () => {
            view.evaluate_javascript(`JSON.stringify({href: location.href, mode: document.documentElement.dataset.lemnis,
                paused: document.querySelector('video')?.paused, muted: document.querySelector('video')?.muted, vol: document.querySelector('video')?.volume,
                t: document.querySelector('video')?.currentTime,
                h: document.querySelector('video')?.videoHeight})`,
            -1, null, null, null, (o, r) => {
                let out;
                try {
                    out = o.evaluate_javascript_finish(r).to_string();
                } catch (e) {
                    out = e.message;
                }
                printerr(`YTDBG ${out}`);
                const box = w => {
                    const [, r] = w.compute_bounds(win);
                    return `${Math.round(r.get_width())}x${Math.round(r.get_height())}`;
                };
                const image = close.get_first_child();
                printerr(`YTBAR bar=${box(bar)} button=${box(close)} icon=${image ? box(image) : '?'} search=${box(search)}`);
            });
            return true;
        });
    }

    if (REOPEN.test(startPage) && !debug) {
        view.load_uri(startPage);
    } else if (debug) {
        view.load_uri(HOME);
    } else {
        showStart();
        search.grab_focus();
    }
    win.present();
});

app.run([]);
