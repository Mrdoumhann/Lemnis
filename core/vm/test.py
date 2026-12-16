#!/usr/bin/env python3
"""Lemnis on the screen itself, used in a virtual computer: core/vm/build.sh,
then core/vm/test.py [use bars looks told crash]. Pictures of it go to
core/target/vm."""
import signal, sys, time
from computer import Computer, OUT

failed = 0


def check(what, ok, more=''):
    global failed
    failed += not ok
    print(('PASS' if ok else 'FAIL') + f': {what}' + (f' ({more})' if more != '' else ''), flush=True)


def until(test, seconds=10):
    end = time.time() + seconds
    while time.time() < end:
        try:
            if value := test():
                return value
        except (ValueError, KeyError, StopIteration):
            pass
        time.sleep(0.2)


def near(a, b, by=2):
    return abs(a - b) <= by


def picture(name):
    """What is on the screen now."""
    from PIL import Image
    return Image.open(pc.shot(name)).convert('RGB')


def alike(a, b):
    from PIL import ImageChops
    box = ImageChops.difference(a, b).point(lambda v: 255 if v > 24 else 0).convert('L')
    return sum(1 for v in box.get_flattened_data() if v) / (a.width * a.height)


def use():
    check('Lemnis comes up on the screen', bool(until(pc.state, 30)))
    s = pc.state()
    check('as large as the monitor', s['screen'] == {'width': 1600, 'height': 900}, s['screen'])
    window = lambda title: next(w for w in pc.state()['windows'] if title in (w['title'] or '') or title == w['app'])

    # The mouse: one that says where it is, and one that says how far it went.
    pc.to(800, 450)
    pc.by(30, -20)
    time.sleep(0.2)
    p = pc.state()['pointer']
    check('a mouse moves the pointer', p['x'] > 805 and p['y'] < 445, p)
    def around(x, y):
        return picture('pointer').crop((x - 4, y - 4, x + 28, y + 28))
    pc.to(400, 300)
    time.sleep(0.3)
    there, empty = around(400, 300), around(700, 300)
    pc.to(700, 300)
    time.sleep(0.3)
    check('and it is seen to move, with nothing else going on',
          alike(there, around(400, 300)) > 0.02 and alike(empty, around(700, 300)) > 0.02)
    for _ in range(40):
        pc.by(-120, -120)
    time.sleep(0.2)
    p = pc.state()['pointer']
    check('and not out of the screen', p == {'x': 0, 'y': 0}, p)

    pc.keys('meta_l', 'ret')
    foot = until(lambda: window('foot'), 15)
    check('Super+Enter opens a terminal', bool(foot))
    s = pc.rested()
    foot = window('foot')
    check('in the middle, in use', foot['focused'] and near(foot['x'] + foot['width'] / 2 - s['camera']['x'], 800, 3))

    pc.start('foot', '-a', 'typed', '-T', 'Typed', 'bash', '-c', '"read x; echo \\$x > /tmp/typed; sleep 999"')
    typed = until(lambda: window('Typed'), 15)
    pc.rested()
    for k in ('g', 'u', 'semicolon', 'o', 'a', 'ret'):
        pc.keys(k)
    time.sleep(0.5)
    text = pc.run('cat /tmp/typed').strip()
    check('the Turkish keyboard writes', text == 'guşoa', text)

    pc.start('gnome-text-editor', '--standalone')
    check('a GNOME app opens', bool(until(lambda: window('Text Editor'), 25)))
    s = pc.rested()
    boxes = [(w['x'], w['y'], w['x'] + w['width'], w['y'] + w['height']) for w in s['windows']]
    apart = all(a[2] <= b[0] or b[2] <= a[0] or a[3] <= b[1] or b[3] <= a[1]
                for i, a in enumerate(boxes) for b in boxes[i + 1:])
    check('three windows, side by side', len(boxes) == 3 and apart)

    pc.keys('meta_l', '0')
    s = pc.rested()
    zoom = s['camera']['zoom']
    check('Super+0 shows them all', zoom < 1, f'{zoom:.2f}')
    pc.shot('all')

    at = lambda w, x, y: ((w['x'] + x - s['camera']['x']) * zoom, (w['y'] + y - s['camera']['y']) * zoom)
    foot = window('foot')
    start = at(foot, foot['width'] / 2, foot['height'] / 2)
    pc.to(*start)
    pc.events({'type': 'key', 'data': {'down': True, 'key': {'type': 'qcode', 'data': 'meta_l'}}})
    pc.drag(start, (start[0] + 40, start[1] + 120))
    pc.events({'type': 'key', 'data': {'down': False, 'key': {'type': 'qcode', 'data': 'meta_l'}}})
    after = window('foot')
    check('Super and the mouse move a window', near(after['y'] - foot['y'], 120 / zoom, 3) and after['focused'],
          f"{after['x'] - foot['x']:.0f},{after['y'] - foot['y']:.0f}")

    before = pc.rested()['camera']
    pc.drag((20, 880), (320, 780))
    after = pc.rested()['camera']
    check('the empty canvas is dragged', near((before['x'] - after['x']) * zoom, 300, 4))
    pc.to(20, 880)
    for _ in range(2):
        pc.click('wheel-up')
    closer = pc.rested()['camera']['zoom']
    check('and zoomed with the wheel', closer > zoom * 1.2, f'{zoom:.2f} → {closer:.2f}')

    # A page that changes all the time must not take more than its share, nor
    # an idle desktop anything.
    ticks = lambda: sum(map(int, pc.run("cut -d' ' -f14,15 /proc/$(pgrep -x lemnis)/stat").split()))
    pc.rested()
    time.sleep(2)
    t = ticks()
    time.sleep(4)
    idle = (ticks() - t) / 4
    check('at rest it does next to nothing', idle < 4, f'{idle:.1f}% of a processor')

    # Away to another terminal and back, more than once.
    pc.to(1500, 60)
    pc.keys('meta_l', '0')
    pc.rested()
    time.sleep(1)
    here = picture('before')
    for i in range(3):
        pc.keys('ctrl', 'alt', 'f3')
        time.sleep(1.5)
        if i == 0:
            away = picture('away')
            check('Ctrl+Alt+F3 goes to another terminal', alike(here, away) > 0.05)
        pc.keys('ctrl', 'alt', 'f1')
        time.sleep(1.5)
    back = alike(here, picture('back'))
    check('Ctrl+Alt+F1 comes back to the same picture', back < 0.01, f'{back:.2%} differs')
    pc.to(700, 450)
    time.sleep(0.2)
    check('and the mouse works', near(pc.state()['pointer']['x'], 700))
    pc.keys('meta_l', '1')
    check('and the keyboard', pc.rested()['camera']['zoom'] == 1)

    # The monitor's cable, out and in.
    pc.run('root: echo off > /sys/class/drm/card0-Virtual-1/status; udevadm trigger -c change /sys/class/drm/card0')
    time.sleep(1.5)
    check('without a monitor it goes on', len(pc.state()['windows']) == 3)
    pc.run('root: echo detect > /sys/class/drm/card0-Virtual-1/status; udevadm trigger -c change /sys/class/drm/card0')
    time.sleep(1.5)
    pc.keys('meta_l', '0')
    pc.rested()
    pc.to(1500, 60)
    time.sleep(0.5)
    again = alike(here, picture('replugged'))
    check('plugged in again, the picture is back', again < 0.01, f'{again:.2%} differs')

    # One that asks about what is not saved, and so does not close yet.
    pc.run("""echo 'import Gtk from "gi://Gtk?version=4.0"; import GLib from "gi://GLib"; Gtk.init();
        const w = new Gtk.Window({title: "Unsaved"}); w.connect("close-request", () => true); w.present();
        new GLib.MainLoop(null, false).run();' | tr -d '\\n' > /tmp/unsaved.js""".replace('\n', ' '))
    pc.start('gjs', '-m', '/tmp/unsaved.js')
    check('an app that will not close is opened', bool(until(lambda: window('Unsaved'), 15)))
    pc.keys('ctrl', 'alt', 'backspace')
    time.sleep(6.5)
    left = [w['title'] for w in pc.state()['windows']]
    check('Ctrl+Alt+Backspace closes the others and stays for it', left == ['Unsaved'], left)
    pc.keys('ctrl', 'alt', 'backspace')
    time.sleep(0.5)
    pc.keys('ctrl', 'alt', 'backspace')
    ended = until(lambda: 'lemnis ended: 0' in pc.run('cat /tmp/lemnis.log'))
    check('pressed twice, it ends all the same', bool(ended))
    time.sleep(1)
    check('its apps end too', pc.run('pgrep -x foot') == '')
    log = pc.run('cat /tmp/lemnis.log')
    # Smithay puts back all the card had before, which this card refuses; the
    # kernel brings the text terminal back, as is checked below.
    known = 'Failed to restore previous state'
    bad = [l for l in log.splitlines() if ('ERROR' in l and known not in l) or 'panicked' in l]
    check('no errors, the end included', not bad, ' | '.join(bad[:4]))
    left = picture('ended')
    check('and the text terminal is back', alike(here, left) > 0.05)


def bars():
    """The title bar Lemnis draws: foot leaves it to the desktop."""
    until(pc.state, 30)
    pc.start('foot', '-T', 'Barred')
    until(lambda: pc.state()['windows'], 15)
    pc.rested()
    one = lambda: pc.state()['windows'][0]
    check('the title bar is Lemnis\'s', one()['bar'] == 32)

    def on(x, y):
        """A point of the window, from its top left, or its right and bottom if negative."""
        s = pc.state()
        w = s['windows'][0]
        px = w['x'] + (x if x >= 0 else w['width'] + x) - s['camera']['x']
        py = w['y'] + (y if y >= 0 else w['height'] + y) - s['camera']['y']
        return px, py

    w = one()
    pc.drag(on(200, 16), tuple(a + b for a, b in zip(on(200, 16), (90, 60))))
    v = one()
    check('its title bar moves a window', near(v['x'] - w['x'], 90) and near(v['y'] - w['y'], 60))
    camera = pc.rested()['camera']
    pc.to(*on(200, 16))
    pc.click()
    time.sleep(0.6)
    check('a click on it moves nothing', pc.rested()['camera'] == camera and one()['x'] == v['x'])

    start = on(-1, 200)
    start = (start[0] + 4, start[1])
    pc.drag(start, (start[0] + 120, start[1]))
    pc.rested()
    r = one()
    check('its edge makes it wider', near(r['width'] - v['width'], 120, 12) and r['x'] == v['x'] and r['height'] == v['height'],
          f"{v['width']:.0f} → {r['width']:.0f}")

    pc.to(*on(200, 16))
    pc.click()
    pc.click()
    s = pc.rested()
    check('a double click fills the screen', near(one()['width'], 1600, 12) and near(one()['height'], 900, 24)
          and near(s['camera']['y'], one()['y'], 12), one())
    pc.to(*on(-44, 16))
    time.sleep(0.3)
    pc.shot('bar')
    pc.click()
    pc.rested()
    check('its button brings it back', near(one()['width'], r['width']) and near(one()['height'], r['height']), one())

    pc.to(*on(-16, 16))
    pc.button(True)
    pc.to(*on(200, 16))
    pc.button(False)
    time.sleep(0.5)
    check('let go elsewhere, the close button does nothing', len(pc.state()['windows']) == 1)
    pc.to(*on(-16, 16))
    pc.click()
    check('and pressed, it closes', bool(until(lambda: not pc.state()['windows'], 5)))


def looks():
    """The themes, and that their pixels stay clean at any zoom."""
    until(pc.state, 30)
    pc.start('foot', '-T', '"Çığ, grid.rs — İş"')
    until(lambda: pc.state()['windows'], 15)
    pc.start('foot', '-T', '"Видео 夜 — Player"')
    until(lambda: len(pc.state()['windows']) == 2, 15)
    s = pc.rested()
    names = pc.ask('theme')
    check('it starts in the first theme', len(names) > 4 and s['theme'] == names[0], names)

    def bar(title, name):
        s = pc.state()
        w, c = next(w for w in s['windows'] if title in w['title']), s['camera']
        x, y = ((w['x'] - c['x']) * c['zoom'], (w['y'] - c['y']) * c['zoom'])
        return picture(name).crop((round(x), round(y), round(x + w['width'] * c['zoom']), round(y + 32 * c['zoom'])))

    def look_at(title, zoom):
        w = next(w for w in pc.state()['windows'] if title in w['title'])
        pc.ask(f"fly {round(w['x']) - 100} {round(w['y']) - 100} {zoom}")
        pc.rested()
        time.sleep(0.3)

    pc.to(1500, 880)
    previous = None
    for name in names:
        check(f'{name}: is worn', pc.ask(f'theme {name}') == {'ok': True} and pc.state()['theme'] == name)
        look_at('grid', 1)
        whole = bar('grid', 'look-' + name.replace(' ', '-'))
        check(f'{name}: not as the one before', previous is None or whole.size != previous.size or alike(whole, previous) > 0.05)
        previous = whole
        if name == 'Nineties':
            continue
        w, h = whole.size
        px = whole.load()
        blocks = [len({px[x + a, y + b] for a in (0, 1) for b in (0, 1)}) for x in range(0, w - 1, 2) for y in range(0, h - 1, 2)]
        check(f'{name}: at 100% a pixel is 2x2 of one colour', max(blocks) == 1, f'{sum(b > 1 for b in blocks)} of {len(blocks)} mixed')
        pure = {c for _, c in whole.getcolors(1 << 20)}
        look_at('grid', 0.75)
        smaller = bar('grid', 'look-smaller')
        w, h = smaller.size
        px = smaller.load()
        is_pure = lambda c: any(max(abs(a - b) for a, b in zip(c, p)) <= 2 for p in pure)
        # A pixel is 1.5 of the screen's: these rows are each inside of one.
        rows = [[is_pure(px[x, y]) for x in range(w)] for y in (3, 9, 11, 15)]
        blurred = sum(1 for r in rows for x in range(1, w - 1) if not any(r[x - 1:x + 2]))
        check(f'{name}: at 75% only edges are mixed', blurred == 0, f'{blurred} too many')
    check('a theme that is not there is refused', 'error' in pc.ask('theme none such') and pc.state()['theme'] == names[-1])
    pc.ask(f'theme {names[0]}')
    look_at('Player', 1)
    written = bar('Player', 'look-ordinary')
    tab = written.crop((20, 6, 200, 28))
    whites = sum(n for n, c in tab.getcolors(1 << 20) if min(c) > 180)
    check('a title the pixel font cannot write is in an ordinary one', whites > 120, whites)
    pc.keys('meta_l', 't')
    time.sleep(0.3)
    check('Super+T wears the next', pc.state()['theme'] == names[1])
    check('and it is kept', f'theme = {names[1]}' in pc.run('cat ~/.config/lemnis/settings'))
    pc.keys('meta_l', '0')
    pc.rested()
    pc.shot('look-night')


def told():
    """The system ends it, as when the computer is turned off."""
    until(pc.state, 30)
    pc.start('foot', 'bash', '-c', '"trap \'echo saved > /tmp/saved; exit\' HUP; while :; do sleep 0.1; done"')
    until(lambda: pc.state()['windows'], 15)
    time.sleep(1)
    pc.run('pkill -TERM -x lemnis')
    check('told to end, it ends as it should', bool(until(lambda: 'lemnis ended: 0' in pc.run('cat /tmp/lemnis.log'), 8)))
    check('and its apps had time to save', 'saved' in pc.run('cat /tmp/saved'))


def crash():
    """The worst: it dies in the middle of drawing. The screen must be usable."""
    until(pc.state, 30)
    here = picture('running')
    pc.run('pkill -KILL -x lemnis')
    time.sleep(2)
    check('killed, it leaves the text terminal', alike(here, picture('killed')) > 0.002
          and 'lemnis ended: 137' in pc.run('cat /tmp/lemnis.log'))
    for k in ('t', 'o', 'u', 'c', 'h', 'spc', 'x', 'ret'):
        pc.keys(k)
    time.sleep(0.5)
    check('where one can write', pc.run('ls ~/x 2>&1').strip().endswith('/x') and 'No such' not in pc.run('ls ~/x 2>&1'))


signal.alarm(480)
chosen = [p for p in (use, bars, looks, told, crash) if p.__name__ in sys.argv[1:] or not sys.argv[1:]]
for part in chosen:
    pc = Computer()
    try:
        part()
    finally:
        if failed:
            try:
                print(pc.run('tail -15 /tmp/lemnis.log'))
            except Exception as e:
                print(e)
        pc.off()
print('FAILED' if failed else 'ALL PASS', failed or '')
sys.exit(bool(failed))
