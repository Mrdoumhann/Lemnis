// The colour picker's maths and drawing, shared by the preferences (GTK) and
// the group colour dialog (GNOME Shell). No imports, so both can use it and it
// can be tested with plain gjs. The cairo module is passed in.

export const PRESETS = ['#508cff', '#46be78', '#ebaa3c', '#e15a64', '#aa78f0', '#8c96a5',
    '#ffffff', '#202025'];

// All values 0..1.
export function hsvToRgb(h, s, v) {
    const channel = n => {
        const k = (n + h * 6) % 6;
        return v - v * s * Math.max(0, Math.min(k, 4 - k, 1));
    };
    return [channel(5), channel(3), channel(1)];
}

export function rgbToHsv(r, g, b) {
    const max = Math.max(r, g, b);
    const span = max - Math.min(r, g, b);
    let h = 0;
    if (span) {
        if (max === r)
            h = ((g - b) / span + 6) % 6;
        else if (max === g)
            h = (b - r) / span + 2;
        else
            h = (r - g) / span + 4;
    }
    return [h / 6, max ? span / max : 0, max];
}

function ring(cr, x, y, radius) {
    cr.setLineWidth(2);
    cr.setSourceRGBA(0, 0, 0, 0.7);
    cr.arc(x, y, radius + 1.5, 0, 2 * Math.PI);
    cr.stroke();
    cr.setSourceRGBA(1, 1, 1, 1);
    cr.arc(x, y, radius, 0, 2 * Math.PI);
    cr.stroke();
}

function fill(cr, width, height, source) {
    cr.setSource(source);
    cr.rectangle(0, 0, width, height);
    cr.fill();
}

// Saturation across, brightness up, at one hue.
export function drawShades(Cairo, cr, width, height, [h, s, v]) {
    cr.setSourceRGBA(...hsvToRgb(h, 1, 1), 1);
    cr.rectangle(0, 0, width, height);
    cr.fill();
    const white = new Cairo.LinearGradient(0, 0, width, 0);
    white.addColorStopRGBA(0, 1, 1, 1, 1);
    white.addColorStopRGBA(1, 1, 1, 1, 0);
    fill(cr, width, height, white);
    const black = new Cairo.LinearGradient(0, 0, 0, height);
    black.addColorStopRGBA(0, 0, 0, 0, 0);
    black.addColorStopRGBA(1, 0, 0, 0, 1);
    fill(cr, width, height, black);
    ring(cr, s * width, (1 - v) * height, 6);
}

export function drawHues(Cairo, cr, width, height, hue) {
    const rainbow = new Cairo.LinearGradient(0, 0, width, 0);
    for (let i = 0; i <= 6; i++)
        rainbow.addColorStopRGBA(i / 6, ...hsvToRgb((i / 6) % 1, 1, 1), 1);
    fill(cr, width, height, rainbow);
    const x = Math.min(Math.max(hue * width, height / 2), width - height / 2);
    ring(cr, x, height / 2, height / 2 - 3);
}
