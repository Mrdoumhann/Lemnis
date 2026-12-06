// Lemnis's own colour picker, as in the settings (lib/colorRow.js): shades,
// hue, the theme's colours and hex, drawn by the same code (lib/picker.js).
// Not the browser's or GNOME's picker.
import {formatColor, parseColor} from '../lib/color.js';
import {drawHues, drawShades, hsvToRgb, rgbToHsv} from '../lib/picker.js';

const WIDTH = 300;
const SHADES_HEIGHT = 200;
const HUES_HEIGHT = 22;
const clamp = v => Math.min(Math.max(v, 0), 1);
const css = (r, g, b, a) => `rgba(${r * 255}, ${g * 255}, ${b * 255}, ${a})`;

// What lib/picker.js asks of cairo, on a canvas.
const Cairo = {
    LinearGradient: class {
        constructor(...points) {
            this.points = points;
            this.stops = [];
        }

        addColorStopRGBA(at, r, g, b, a) {
            this.stops.push([at, css(r, g, b, a)]);
        }
    },
};

function cairoOn(ctx) {
    const paint = style => (ctx.fillStyle = ctx.strokeStyle = style);
    return {
        setSourceRGBA: (...rgba) => paint(css(...rgba)),
        setSource: gradient => {
            const made = ctx.createLinearGradient(...gradient.points);
            gradient.stops.forEach(([at, colour]) => made.addColorStop(at, colour));
            paint(made);
        },
        setLineWidth: width => (ctx.lineWidth = width),
        rectangle: (...box) => {
            ctx.beginPath();
            ctx.rect(...box);
        },
        arc: (...args) => {
            ctx.beginPath();
            ctx.arc(...args);
        },
        fill: () => ctx.fill(),
        stroke: () => ctx.stroke(),
    };
}

// A canvas of a fixed size that reports where it is pressed and dragged, 0..1.
function surface(height, draw, picked) {
    const canvas = document.createElement('canvas');
    canvas.style.width = `${WIDTH}px`;
    canvas.style.height = `${height}px`;
    const repaint = () => {
        const ratio = devicePixelRatio || 1;
        canvas.width = Math.round(WIDTH * ratio);
        canvas.height = Math.round(height * ratio);
        const ctx = canvas.getContext('2d');
        ctx.setTransform(ratio, 0, 0, ratio, 0, 0);
        draw(cairoOn(ctx), WIDTH, height);
    };
    const at = event => {
        const box = canvas.getBoundingClientRect();
        picked(clamp((event.clientX - box.left) / box.width),
            clamp((event.clientY - box.top) / box.height));
    };
    canvas.addEventListener('pointerdown', event => {
        canvas.setPointerCapture(event.pointerId);
        at(event);
    });
    canvas.addEventListener('pointermove', event => {
        if (canvas.hasPointerCapture(event.pointerId))
            at(event);
    });
    canvas.addEventListener('pointerup', event => picked.done?.(event));
    return {canvas, repaint};
}

let shown = null;

// Opens the picker under `anchor`. colour: where it starts. swatches: the
// theme's colours to offer. change(hex, dragging) on every change; done() when
// a drag or a typed colour is over, so that undo takes it as one step.
export function pickColour(anchor, colour, swatches, change, done) {
    shown?.close();
    let hsv = rgbToHsv(...parseColor(colour) ?? [0.3, 0.55, 1]);
    const hex = () => formatColor(...hsvToRgb(...hsv));

    const box = document.createElement('div');
    box.className = 'lemnis-picker';
    const onShades = (x, y) => set([hsv[0], x, 1 - y]);
    onShades.done = done;
    const onHues = x => set([Math.min(x, 0.999), hsv[1], hsv[2]]);
    onHues.done = done;
    const shades = surface(SHADES_HEIGHT, (cr, w, h) => drawShades(Cairo, cr, w, h, hsv),
        onShades);
    const hues = surface(HUES_HEIGHT, (cr, w, h) => drawHues(Cairo, cr, w, h, hsv[0]), onHues);
    const presets = document.createElement('div');
    presets.className = 'presets';
    for (const swatch of swatches) {
        const button = document.createElement('button');
        button.style.background = swatch;
        button.title = swatch;
        button.addEventListener('click', () => {
            set(rgbToHsv(...parseColor(swatch)));
            done();
        });
        presets.append(button);
    }
    const field = document.createElement('input');
    field.type = 'text';
    field.maxLength = 7;
    field.spellcheck = false;
    field.setAttribute('aria-label', 'Colour, hex');
    const show = () => {
        shades.repaint();
        hues.repaint();
        if (document.activeElement !== field)
            field.value = hex();
    };
    // Hue and saturation are kept here: black and grey would lose them.
    function set(next) {
        hsv = next;
        show();
        change(hex());
    }
    field.addEventListener('input', () => {
        const text = field.value.trim().replace(/^#?/, '#');
        const rgb = parseColor(text);
        field.classList.toggle('bad', !rgb || text.length !== 7);
        if (rgb && text.length === 7)
            set(rgbToHsv(...rgb));
    });
    box.append(shades.canvas, hues.canvas, presets, field);
    document.body.append(box);

    // Below the swatch, or above it if there is no room; inside the window.
    const at = anchor.getBoundingClientRect();
    const {width, height} = box.getBoundingClientRect();
    const left = Math.min(Math.max(8, at.left), innerWidth - width - 8);
    const below = at.bottom + 6 + height <= innerHeight - 8;
    box.style.left = `${left}px`;
    box.style.top = `${below ? at.bottom + 6 : Math.max(8, at.top - 6 - height)}px`;
    show();

    const outside = event => {
        if (!box.contains(event.target) && event.target !== anchor)
            close();
    };
    const keys = event => {
        if (event.key === 'Escape' || (event.key === 'Enter' && event.target === field))
            close();
    };
    function close() {
        if (shown !== handle)
            return;
        shown = null;
        done();
        box.remove();
        document.removeEventListener('pointerdown', outside, true);
        document.removeEventListener('keydown', keys, true);
    }
    document.addEventListener('pointerdown', outside, true);
    document.addEventListener('keydown', keys, true);
    const handle = {close, anchor, update: next => {
        const rgb = parseColor(next);
        if (rgb && next.toLowerCase() !== hex()) {
            hsv = rgbToHsv(...rgb);
            show();
        }
    }};
    shown = handle;
    return handle;
}

// The picker open now, if any.
export const openPicker = () => shown;
