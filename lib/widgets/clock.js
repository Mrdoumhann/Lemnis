// A large clock, the date, and the month with today marked.
import Clutter from 'gi://Clutter';
import GnomeDesktop from 'gi://GnomeDesktop';
import St from 'gi://St';

const DAYS = ['Mo', 'Tu', 'We', 'Th', 'Fr', 'Sa', 'Su'];

export class Clock {
    constructor() {
        this.actor = new St.BoxLayout({
            style_class: 'gnome-canvas-widget-body gnome-canvas-widget-clock-body',
            orientation: Clutter.Orientation.VERTICAL,
        });
        this._time = new St.Label({
            style_class: 'gnome-canvas-widget-time', x_align: Clutter.ActorAlign.CENTER,
        });
        this._date = new St.Label({
            style_class: 'gnome-canvas-widget-date', x_align: Clutter.ActorAlign.CENTER,
        });
        this._month = new St.Widget({
            style_class: 'gnome-canvas-widget-month',
            layout_manager: new Clutter.GridLayout({column_homogeneous: true}),
            x_expand: true,
        });
        this.actor.add_child(this._time);
        this.actor.add_child(this._date);
        this.actor.add_child(this._month);
        this._shownDay = '';
        this._wall = null;
        this._update();
    }

    // The tick GNOME's own clock uses: once a minute, and right after sleep.
    setActive(active) {
        if (active && !this._wall) {
            this._wall = new GnomeDesktop.WallClock();
            this._wall.connectObject('notify::clock', () => this._update(), this);
            this._update();
        } else if (!active && this._wall) {
            this._wall.disconnectObject(this);
            this._wall = null;
        }
    }

    _update() {
        const now = new Date();
        this._time.text = now.toLocaleTimeString('en-GB', {hour: '2-digit', minute: '2-digit'});
        this._date.text = now.toLocaleDateString('en-GB',
            {weekday: 'long', day: 'numeric', month: 'long', year: 'numeric'});
        const day = now.toDateString();
        if (day !== this._shownDay) {
            this._shownDay = day;
            this._fillMonth(now);
        }
    }

    // Weeks from Monday; the days of the months around it are not shown.
    _fillMonth(now) {
        this._month.destroy_all_children();
        const grid = this._month.layout_manager;
        DAYS.forEach((name, column) => grid.attach(new St.Label({
            text: name, style_class: 'gnome-canvas-widget-weekday',
            x_align: Clutter.ActorAlign.CENTER,
        }), column, 0, 1, 1));
        const year = now.getFullYear();
        const month = now.getMonth();
        const first = (new Date(year, month, 1).getDay() + 6) % 7;
        const days = new Date(year, month + 1, 0).getDate();
        for (let day = 1; day <= days; day++) {
            const at = first + day - 1;
            const today = day === now.getDate();
            grid.attach(new St.Label({
                text: String(day),
                style_class: today ? 'gnome-canvas-widget-day gnome-canvas-widget-today'
                    : 'gnome-canvas-widget-day',
                x_align: Clutter.ActorAlign.CENTER,
            }), at % 7, 1 + Math.floor(at / 7), 1, 1);
        }
    }

    destroy() {
        this.setActive(false);
    }
}
