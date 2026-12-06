// Every colour rule of the stylesheet, from a theme. St has no variables, so
// the Shell is given the finished text. stylesheet.css has the shapes. No GNOME
// imports.
import {channels, meterColours, mix} from './themes.js';

export function themeCss(t) {
    const text = alpha => `rgba(${channels(t.text)}, ${alpha})`;
    const accent = alpha => `rgba(${channels(t.accent)}, ${alpha})`;
    const panel = alpha => `rgba(${channels(t.panel)}, ${alpha})`;
    const popup = alpha => `rgba(${channels(t.popup)}, ${alpha})`;
    const rules = [
        ['.gnome-canvas-app:hover', {'background-color': text(0.12)}],
        ['.gnome-canvas-app:focus-app', {'background-color': text(0.2)}],
        ['.gnome-canvas-app-dot', {'background-color': t.text}],

        ['.gnome-canvas-launcher-shade', {'background-color': 'rgba(0, 0, 0, 0.35)'}],
        ['.gnome-canvas-launcher',
            {'background-color': popup(0.97), 'border': `1px solid ${text(0.1)}`}],
        ['.gnome-canvas-launcher-search',
            {'color': t.text, 'background-color': text(0.08), 'caret-color': t.text,
                'selection-background-color': accent(0.45)}],
        ['.gnome-canvas-launcher-search:focus', {'box-shadow': `inset 0 0 0 2px ${accent(0.8)}`}],
        ['.gnome-canvas-launcher-app', {'color': t.text}],
        ['.gnome-canvas-launcher-app:hover, .gnome-canvas-launcher-app:selected',
            {'background-color': text(0.12)}],
        ['.gnome-canvas-launcher-folder', {'background-color': text(0.1)}],
        ['.gnome-canvas-launcher-app:drop', {'background-color': accent(0.35)}],
        ['.gnome-canvas-launcher-back', {'color': t.text, 'background-color': text(0.08)}],
        ['.gnome-canvas-launcher-back:hover, .gnome-canvas-launcher-back:drop',
            {'background-color': text(0.18)}],
        ['.gnome-canvas-launcher-folder-name',
            {'color': t.text, 'background-color': text(0.05), 'caret-color': t.text,
                'selection-background-color': accent(0.45)}],

        // Lemnis's own menus, not GNOME's.
        ['.gnome-canvas-menu .popup-menu-content',
            {'background-color': t.popup, 'color': t.text, 'border': `1px solid ${text(0.08)}`}],
        ['.gnome-canvas-menu .popup-menu-item', {'color': t.text}],
        ['.gnome-canvas-menu .popup-menu-item:hover, .gnome-canvas-menu .popup-menu-item:focus, ' +
            '.gnome-canvas-menu .popup-menu-item:selected', {'background-color': text(0.1)}],
        ['.gnome-canvas-menu .popup-menu-item:insensitive', {'color': text(0.4)}],

        ['.gnome-canvas-group-button:hover', {'background-color': text(0.16)}],

        ['.gnome-canvas-toast', {'color': t.text, 'background-color': panel(0.94)}],

        // On the black welcome screen the theme only marks the button.
        ['.gnome-canvas-welcome-button', {'border': `1px solid ${t.accent}`}],
        ['.gnome-canvas-welcome-button:hover, .gnome-canvas-welcome-button:focus',
            {'background-color': accent(0.28)}],

        ['.gnome-canvas-size-badge',
            {'color': t.text, 'background-color': panel(0.96), 'border': `1px solid ${text(0.16)}`}],
        ['.gnome-canvas-size-screen', {'border-color': text(0.45)}],
        ['.gnome-canvas-size-part', {'background-color': t.accent}],

        ['.gnome-canvas-selection-band',
            {'background-color': accent(0.18), 'border': `1px solid ${accent(0.9)}`}],
        ['.gnome-canvas-selected',
            {'background-color': accent(0.14), 'border': `2px solid ${t.accent}`}],
        ['.gnome-canvas-pin', {'color': t.onAccent, 'background-color': t.accent,
            'border': `1px solid ${text(0.25)}`}],
        ['.gnome-canvas-pin:hover', {'background-color': mix(t.accent, t.onAccent, 0.15)}],
        // GNOME's class, for its shape; the colours are ours.
        ['.tile-preview.gnome-canvas-snap-preview',
            {'background-color': accent(0.3), 'border': `1px solid ${t.accent}`}],
        ['.gnome-canvas-align-guide', {'background-color': accent(0.7)}],
        ['.gnome-canvas-swatch', {'border': `1px solid ${text(0.35)}`}],

        ['.gnome-canvas-column', {'background-color': t.panel, 'color': t.text}],
        ['.gnome-canvas-column, .gnome-canvas-column.gnome-canvas-at-left, ' +
            '.gnome-canvas-column.gnome-canvas-at-top, ' +
            '.gnome-canvas-column.gnome-canvas-at-bottom', {'border-color': text(0.09)}],
        ['.gnome-canvas-tray .panel-button', {'color': t.text, 'background-color': 'transparent'}],
        ['.gnome-canvas-tray .panel-button:hover', {'background-color': text(0.1)}],
        ['.gnome-canvas-tray .panel-button:active, .gnome-canvas-tray .panel-button:checked',
            {'background-color': text(0.18)}],
        ['.gnome-canvas-handle',
            {'background-color': panel(0.92), 'border': `1px solid ${text(0.16)}`,
                'color': t.text}],
        ['.gnome-canvas-handle:hover', {'background-color': mix(t.panel, t.text, 0.16)}],

        ['.gnome-canvas-card',
            {'background-color': panel(0.82), 'border': `1px solid ${text(0.1)}`,
                'color': t.text}],
        ['.gnome-canvas-column .gnome-canvas-card', {'background-color': text(0.045)}],
        ['.gnome-canvas-dim', {'color': t.textWeak}],
        ['.gnome-canvas-add', {'color': text(0.75)}],
        ['.gnome-canvas-clock:hover, .gnome-canvas-disk:hover, ' +
            '.gnome-canvas-perf-card:hover, .gnome-canvas-tray.gnome-canvas-solo:hover, ' +
            '.gnome-canvas-tile:hover', {'box-shadow': `inset 0 0 0 100px ${text(0.07)}`}],
        ['.gnome-canvas-clock:active, .gnome-canvas-perf-card:active, ' +
            '.gnome-canvas-tray.gnome-canvas-solo:active, ' +
            '.gnome-canvas-column .gnome-canvas-tray.gnome-canvas-solo:active',
        {'box-shadow': `inset 0 0 0 100px ${text(0.13)}`}],
        ['.gnome-canvas-row:hover, .gnome-canvas-icon-button:hover',
            {'background-color': text(0.1)}],
        // A disk's whole box lights up, not just what is behind its icon.
        ['.gnome-canvas-disk .gnome-canvas-row:hover', {'background-color': 'transparent'}],
        ['.gnome-canvas-bar', {'background-color': text(0.14)}],
        ['.gnome-canvas-bar-fill', {'background-color': t.accent}],
        ['.gnome-canvas-bar-fill.gnome-canvas-fill-full', {'background-color': t.error}],
        ['.gnome-canvas-bar-fill.gnome-canvas-fill-high', {'background-color': t.warn}],
        ...Object.entries(meterColours(t)).map(([kind, colour]) =>
            [`.gnome-canvas-bar-fill.gnome-canvas-fill-${kind}`, {'background-color': colour}]),
        ['.gnome-canvas-drop', {'background-color': t.accent}],
        // The only button in the card: the card lights up in its place.
        ['.gnome-canvas-column .gnome-canvas-tray.gnome-canvas-solo .panel-button:hover, ' +
            '.gnome-canvas-column .gnome-canvas-tray.gnome-canvas-solo .panel-button:active, ' +
            '.gnome-canvas-column .gnome-canvas-tray.gnome-canvas-solo .panel-button:checked',
        {'background-color': 'transparent'}],
        ['.gnome-canvas-graph-note', {'color': 'rgba(127, 127, 127, 1)'}],

        ['.gnome-canvas-widget', {'color': t.text, 'background-color': panel(0.86),
            'border': `1px solid ${text(0.12)}`, 'box-shadow': '0 2px 10px rgba(0, 0, 0, 0.25)'}],
        ['.gnome-canvas-widget-bar', {'background-color': panel(0.92), 'color': t.text}],
        ['.gnome-canvas-widget-button:hover, .gnome-canvas-media-button:hover, ' +
            '.gnome-canvas-media-title-button:hover, .gnome-canvas-media-link:hover',
        {'background-color': text(0.12)}],
        ['.gnome-canvas-media-action', {'background-color': text(0.08)}],
        ['.gnome-canvas-media-action:hover', {'background-color': text(0.16)}],
        ['.gnome-canvas-media-buttons .gnome-canvas-media-volume', {'-barlevel-active-background-color': t.accent,
            '-barlevel-background-color': text(0.16)}],
        ['.gnome-canvas-media-button:checked',
            {'background-color': t.accent, 'color': t.onAccent}],
        ['.gnome-canvas-widget-button:checked',
            {'background-color': t.accent, 'color': t.onAccent}],
        ['.gnome-canvas-widget-grip', {'background-color': text(0.35)}],
        ['.gnome-canvas-widget-weekday', {'color': t.textWeak}],
        ['.gnome-canvas-widget-today', {'background-color': t.accent, 'color': t.onAccent}],
        // As the dock's graphs are when they open from its card.
        ['.gnome-canvas-widget-monitor',
            {'background-color': t.popup, 'border': `1px solid ${text(0.08)}`}],
        ['.gnome-canvas-images-choose', {'color': t.onAccent, 'background-color': t.accent}],
        ['.gnome-canvas-clipboard-search', {'color': t.text, 'background-color': text(0.08)}],
        ['.gnome-canvas-clipboard-item:hover, .gnome-canvas-clipboard-small:hover, ' +
            '.gnome-canvas-clipboard-clear:hover', {'background-color': text(0.12)}],
        ['.gnome-canvas-clipboard-row', {'background-color': text(0.04)}],
        ['.gnome-canvas-clipboard-starred .gnome-canvas-clipboard-small:first-child',
            {'color': t.accent}],
        ['.gnome-canvas-images-board', {'background-color': mix(t.panel, '#000000', 0.25)}],
    ];
    return rules.map(([selector, declarations]) => `${selector} {\n${
        Object.entries(declarations).map(([k, v]) => `    ${k}: ${v};`).join('\n')}\n}\n`)
        .join('\n');
}
