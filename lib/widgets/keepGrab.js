// A widget that holds the keyboard (a note being written in, a search) is
// moved from one layer to another: taken off the stage for a moment, its
// grab would be lost while GNOME still counted it, and the canvas would take
// no wheel or press after. So the grab is let go, the widget moved, and the
// grab taken again, with the cursor where it was.
import Shell from 'gi://Shell';

import * as Main from 'resource:///org/gnome/shell/ui/main.js';

// What a grab that could not be taken again is, for the widget to stop as
// it does when a grab ends, without letting go of one.
export const LOST = Symbol('grab lost');

// owner: {_grab, actor, grabLost()}; entry: the St.Entry typed in.
export function keepGrab(owner, entry, move) {
    if (!owner._grab) {
        move();
        return;
    }
    const text = entry.clutter_text;
    const cursor = text.get_cursor_position();
    const bound = text.get_selection_bound();
    Main.popModal(owner._grab);
    owner._grab = null;
    try {
        move();
    } finally {
        try {
            owner._grab = Main.pushModal(owner.actor, {actionMode: Shell.ActionMode.POPUP});
            entry.grab_key_focus();
            text.set_selection(bound, cursor);
        } catch (e) {
            console.error(e, 'gnome-canvas: a widget could not take the keyboard again');
            owner._grab = LOST;
            owner.grabLost();
        }
    }
}
