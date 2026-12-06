// The order of the running apps' tiles. No GNOME imports.

// Apps keep their places for as long as they run, whichever has the focus; new
// ones join at the end.
export function stableOrder(order, running) {
    const now = new Set(running);
    const kept = order.filter(id => now.has(id));
    const known = new Set(kept);
    return [...kept, ...running.filter(id => !known.has(id))];
}
