// An app with a sign beside the clock and something playing, for the tests:
// what it is told is written to /tmp/sign.log. Run with gjs.
import Gio from 'gi://Gio';
import GLib from 'gi://GLib';

const ITEM = `<node><interface name="org.kde.StatusNotifierItem">
<method name="Activate"><arg type="i" direction="in"/><arg type="i" direction="in"/></method>
<method name="SecondaryActivate"><arg type="i" direction="in"/><arg type="i" direction="in"/></method>
<property name="Title" type="s" access="read"/><property name="Status" type="s" access="read"/>
<property name="IconPixmap" type="a(iiay)" access="read"/><property name="Menu" type="o" access="read"/>
<property name="ItemIsMenu" type="b" access="read"/></interface></node>`;
const MENU = `<node><interface name="com.canonical.dbusmenu">
<method name="AboutToShow"><arg type="i" direction="in"/><arg type="b" direction="out"/></method>
<method name="GetLayout"><arg type="i" direction="in"/><arg type="i" direction="in"/><arg type="as" direction="in"/>
<arg type="u" direction="out"/><arg type="(ia{sv}av)" direction="out"/></method>
<method name="Event"><arg type="i" direction="in"/><arg type="s" direction="in"/><arg type="v" direction="in"/><arg type="u" direction="in"/></method>
</interface></node>`;
const PLAYER = `<node><interface name="org.mpris.MediaPlayer2.Player">
<method name="PlayPause"/><method name="Next"/><method name="Previous"/><method name="Stop"/>
<property name="PlaybackStatus" type="s" access="read"/></interface></node>`;

const lines = [];
function log(text) {
    lines.push(text);
    GLib.file_set_contents('/tmp/sign.log', lines.join('\n') + '\n');
}

const entry = (id, said) => new GLib.Variant('(ia{sv}av)', [id, said, []]);
const label = text => new GLib.Variant('s', text);
const layout = () => [0, {}, [
    entry(1, {label: label('_Open it')}),
    entry(2, {type: label('separator')}),
    entry(3, {label: label('Grey'), enabled: new GLib.Variant('b', false)}),
    entry(4, {label: label('_Quit')}),
]];

const bus = Gio.bus_get_sync(Gio.BusType.SESSION, null);

function serve(path, xml, got) {
    const info = Gio.DBusNodeInfo.new_for_xml(xml).interfaces[0];
    bus.register_object(path, info, (_c, _s, _p, _i, method, args, call) => {
        if (method === 'AboutToShow')
            return call.return_value(new GLib.Variant('(b)', [false]));
        if (method === 'GetLayout')
            return call.return_value(new GLib.Variant('(u(ia{sv}av))', [1, layout()]));
        if (method === 'Event') {
            const [id, what] = args.deepUnpack();
            log(`Event ${id} ${what}`);
        } else {
            log(method);
        }
        call.return_value(null);
    }, (_c, _s, _p, _i, name) => got(name), null);
}

const red = new Uint8Array(32 * 32 * 4);
for (let i = 0; i < red.length; i += 4)
    red.set([255, 220, 40, 60], i);
serve('/StatusNotifierItem', ITEM, name => ({
    Title: label('Sign app'), Status: label('Active'),
    IconPixmap: new GLib.Variant('a(iiay)', [[32, 32, red]]),
    Menu: new GLib.Variant('o', '/Menu'), ItemIsMenu: new GLib.Variant('b', false),
}[name] ?? null));
serve('/Menu', MENU, () => null);
serve('/org/mpris/MediaPlayer2', PLAYER, () => label('Playing'));
Gio.bus_own_name_on_connection(bus, 'org.mpris.MediaPlayer2.sign', Gio.BusNameOwnerFlags.NONE, null, null);
bus.call('org.kde.StatusNotifierWatcher', '/StatusNotifierWatcher', 'org.kde.StatusNotifierWatcher',
    'RegisterStatusNotifierItem', new GLib.Variant('(s)', [bus.get_unique_name()]), null,
    Gio.DBusCallFlags.NONE, -1, null, (b, result) => {
        try {
            b.call_finish(result);
            log('registered');
        } catch (e) {
            log(`refused: ${e.message}`);
        }
    });
new GLib.MainLoop(null, false).run();
