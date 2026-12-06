// A card that is one thing to click: a click on its own surface, beside the
// buttons in it, does what its button does.
import Clutter from 'gi://Clutter';
import St from 'gi://St';

import * as PanelMenu from 'resource:///org/gnome/shell/ui/panelMenu.js';

// Whether the event is on the card itself, not on a button in it.
export function onSurface(actor, event) {
    for (let a = global.stage.get_event_actor(event); a && a !== actor; a = a.get_parent()) {
        if (a instanceof St.Button || a instanceof PanelMenu.ButtonBox)
            return false;
    }
    return true;
}

export function onSurfaceClick(actor, clicked) {
    actor.reactive = actor.track_hover = true;
    // On release: a press may be the start of dragging the card.
    let pressed = false;
    const primary = event => event.get_button() === Clutter.BUTTON_PRIMARY &&
        onSurface(actor, event);
    actor.connect('button-press-event', (_a, event) => {
        pressed = primary(event);
        return Clutter.EVENT_PROPAGATE;
    });
    actor.connect('button-release-event', (_a, event) => {
        const was = pressed;
        pressed = false;
        if (was && primary(event))
            clicked();
        return Clutter.EVENT_PROPAGATE;
    });
    actor.connect('notify::hover', () => {
        if (!actor.hover)
            pressed = false;
    });
}
