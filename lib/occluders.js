// The parts of the screen that windows hide, where the background need not be
// drawn.
import Meta from 'gi://Meta';

import * as Main from 'resource:///org/gnome/shell/ui/main.js';

import {hiding} from './regions.js';

// More than the corners of GNOME's windows are rounded by, at 100% zoom.
const CORNER = 16;
const TYPES = [Meta.WindowType.NORMAL, Meta.WindowType.DIALOG,
    Meta.WindowType.MODAL_DIALOG];

export function windowOccluders() {
    // GNOME shows the windows somewhere else than where they are.
    if (Main.overview.visible)
        return [];
    const result = [];
    for (const actor of global.get_window_actors()) {
        const win = actor.meta_window;
        // A window that is see-through as a whole, or fading in or out, hides
        // nothing. GNOME does not tell which windows are see-through inside.
        if (!win || !actor.visible || !actor.mapped || !actor.has_allocation() ||
            actor.get_paint_opacity() < 255 || !TYPES.includes(win.window_type))
            continue;
        const frame = win.get_frame_rect();
        const buffer = win.get_buffer_rect();
        const [x, y] = actor.get_transformed_position();
        const [width, height] = actor.get_transformed_size();
        const sx = width / actor.width;
        const sy = height / actor.height;
        // The frame is what is seen; around it the buffer has the shadow.
        const rect = hiding([x + (frame.x - buffer.x) * sx, y + (frame.y - buffer.y) * sy,
            frame.width * sx, frame.height * sy], CORNER * sx);
        if (rect)
            result.push(rect);
    }
    return result;
}
