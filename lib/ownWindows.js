// Windows that are Lemnis's own, though another program shows them: the
// YouTube widget's, and the folder chooser GNOME opens for the images widget.
// The dock does not show their apps as running.
const own = new Set();
const listeners = new Set();

export function markOwn(win, isOwn = true) {
    if (isOwn === own.has(win))
        return;
    if (isOwn)
        own.add(win);
    else
        own.delete(win);
    listeners.forEach(listener => listener());
}

export function isOwn(win) {
    return own.has(win);
}

// Call listener when the set changes; returns what stops that.
export function onOwnChanged(listener) {
    listeners.add(listener);
    return () => listeners.delete(listener);
}
