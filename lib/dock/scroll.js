// The dock's small lists scroll with the wheel, with no scrollbar: it would lie
// over the icons. Their drag-to-scroll gesture would take the drags that move a
// card.
import Clutter from 'gi://Clutter';
import St from 'gi://St';

export function dockScrollView() {
    const view = new St.ScrollView({
        hscrollbar_policy: St.PolicyType.NEVER,
        // Not shown, but still scrolled.
        vscrollbar_policy: St.PolicyType.EXTERNAL,
    });
    for (const action of view.get_actions()) {
        if (action instanceof Clutter.PanGesture)
            action.enabled = false;
    }
    return view;
}
