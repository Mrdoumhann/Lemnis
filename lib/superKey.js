// Makes the Super key call our handler instead of opening GNOME's overview.
// GNOME connected its handler first, so it is blocked rather than overridden.
import GObject from 'gi://GObject';
import Gio from 'gi://Gio';

export class SuperKey {
    constructor(handler) {
        this._shell = GObject.signal_handler_find(global.display, {signalId: 'overlay-key'});
        if (!this._shell)
            throw new Error('no overlay-key handler found');
        GObject.signal_handler_block(global.display, this._shell);
        const a11y = new Gio.Settings({schema_id: 'org.gnome.desktop.a11y.keyboard'});
        this._ours = global.display.connect('overlay-key', () => {
            // With sticky keys, Super alone is a modifier being latched.
            if (!a11y.get_boolean('stickykeys-enable'))
                handler();
        });
    }

    destroy() {
        global.display.disconnect(this._ours);
        GObject.signal_handler_unblock(global.display, this._shell);
    }
}
