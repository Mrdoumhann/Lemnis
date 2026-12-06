// Lays the dock's three sections along it: one at each end and one in the
// middle of the dock, however unequal the other two are.
import Clutter from 'gi://Clutter';
import GObject from 'gi://GObject';

import {placeZones} from './layout.js';

export const ZoneLayout = GObject.registerClass(
class LemnisZoneLayout extends Clutter.LayoutManager {
    _init() {
        super._init();
        this.horizontal = false;
        this.gap = 12;
    }

    // [min, natural] along the dock, or across it.
    _preferred(child, along, forSize) {
        return along === this.horizontal
            ? child.get_preferred_width(forSize) : child.get_preferred_height(forSize);
    }

    _size(container, widthwise, forSize) {
        const along = widthwise === this.horizontal;
        const sizes = container.get_children().map(
            child => this._preferred(child, along, along ? forSize : -1));
        if (!along)
            return [0, 1].map(i => Math.max(0, ...sizes.map(s => s[i])));
        const gaps = this.gap * Math.max(sizes.filter(s => s[1] > 0).length - 1, 0);
        return [0, 1].map(i => sizes.reduce((sum, s) => sum + s[i], gaps));
    }

    vfunc_get_preferred_width(container, forHeight) {
        return this._size(container, true, forHeight);
    }

    vfunc_get_preferred_height(container, forWidth) {
        return this._size(container, false, forWidth);
    }

    vfunc_allocate(container, box) {
        const children = container.get_children();
        const length = this.horizontal ? box.get_width() : box.get_height();
        const across = this.horizontal ? box.get_height() : box.get_width();
        const sizes = children.map(child => {
            const [min, natural] = this._preferred(child, true, across);
            // Rounded up: a pixel's fraction short and a label is cut off.
            return {min: Math.ceil(min), natural: Math.ceil(natural)};
        });
        // The middle of the whole dock, which has its buttons before this.
        const dock = container.get_parent().allocation;
        const centre = this.horizontal
            ? dock.get_width() / 2 - container.allocation.x1
            : dock.get_height() / 2 - container.allocation.y1;
        placeZones(length, sizes, this.gap, centre).forEach(([at, size], i) => {
            const child = new Clutter.ActorBox();
            if (this.horizontal) {
                child.set_origin(box.x1 + at, box.y1);
                child.set_size(size, across);
            } else {
                child.set_origin(box.x1, box.y1 + at);
                child.set_size(across, size);
            }
            children[i].allocate(child);
        });
    }
});
