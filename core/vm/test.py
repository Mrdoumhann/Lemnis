#!/usr/bin/env python3
"""Lemnis on the screen itself, used in a virtual computer: core/vm/build.sh,
then core/vm/test.py [use bars looks apps x11 lists own keys signs lock told crash]. Pictures of it go to
core/target/vm."""
from PIL import Image
import base64, io, itertools, re, signal, sys, time
from computer import Computer, OUT

failed = 0
# Of the 900 of the screen, what the first theme's dock leaves.
ROOM = 900 - 96
BUS = 'export DBUS_SESSION_BUS_ADDRESS=unix:path=/run/user/1000/bus; '

# A wpctl that only remembers.
FAKE_SOUND = ("#!/bin/bash\necho \"$*\" >> /tmp/wpctl\nv=$(cat /tmp/volume 2>/dev/null || echo 40)\n"
            "m=$(cat /tmp/muted 2>/dev/null || echo 0)\ncase \"$1 ${!#}\" in\n"
            "'set-volume 5%+') v=$((v+5));; 'set-volume 5%-') v=$((v-5));;\n"
            "'set-mute 0') m=0;; 'set-mute toggle') m=$((1-m));;\nesac\n"
            "echo $v > /tmp/volume; echo $m > /tmp/muted\n"
            "[ $1 = get-volume ] && { printf 'Volume: %d.%02d' $((v/100)) $((v%100)); [ $m = 1 ] && printf ' [MUTED]'; echo; }\ntrue\n")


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


def tab_y(name):
    """Where a tab is at the side of Settings: in its group, after the group's name."""
    groups = (('look', 'theme', 'canvas', 'screen', 'files', 'apps', 'keys'),
              ('mouse', 'keyboard', 'sound', 'bluetooth', 'power'),
              ('network', 'notices', 'time', 'region', 'access', 'privacy', 'users', 'about'))
    y = 6
    for group in groups:
        y += 13
        for tab in group:
            if tab == name:
                return y + 8
            y += 17
        y += 3
    raise KeyError(name)


def alike(a, b, apart=24):
    from PIL import ImageChops
    box = ImageChops.difference(a, b).point(lambda v: 255 if v > apart else 0).convert('L')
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
    check('in the middle, in use', foot['focused'] and near(foot['x'] + foot['width'] / 2 - s['camera']['x'], 800, 3)
          and near(foot['y'] + foot['height'] / 2 - s['camera']['y'], ROOM / 2, 3))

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
    # It slides onto the grid as it is let go.
    check('Super and the mouse move a window', near(after['y'] - foot['y'], 120 / zoom, 19) and after['focused']
          and after['x'] % 40 == 0 and after['y'] % 40 == 0,
          f"{after['x'] - foot['x']:.0f},{after['y'] - foot['y']:.0f}")

    before = pc.rested()['camera']
    pc.drag((20, 740), (320, 640), which='middle')
    after = pc.rested()['camera']
    check('the empty canvas is dragged', near((before['x'] - after['x']) * zoom, 300, 4))
    pc.to(20, 740)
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
    check('the title bar is Lemnis\'s', one()['bar'] == 48)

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
    # Let go, it slides onto the grid.
    onto = lambda v: round(v / 40) * 40
    check('its title bar moves a window', v['x'] == onto(w['x'] + 90) and v['y'] == onto(w['y'] + 60), (w, v))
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
    check('a double click fills the screen', near(one()['width'], 1600, 12) and near(one()['height'], ROOM, 24)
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
    check('it starts in the first theme', len(names) >= 2 and s['theme'] == names[0], names)

    def bar(title, name):
        s = pc.state()
        w, c = next(w for w in s['windows'] if title in w['title']), s['camera']
        x, y = ((w['x'] - c['x']) * c['zoom'], (w['y'] - c['y']) * c['zoom'])
        return picture(name).crop((round(x), round(y), round(x + w['width'] * c['zoom']), round(y + w['bar'] * c['zoom'])))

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
        check(f'{name}: not as the one before', previous is None or whole.size != previous.size or alike(whole, previous, 6) > 0.05)
        previous = whole
        w, h = whole.size
        px = whole.load()
        blocks = [len({px[x + a, y + b] for a in (0, 1) for b in (0, 1)}) for x in range(0, w - 1, 2) for y in range(0, h - 1, 2)]
        check(f'{name}: its edges are smooth', sum(b > 1 for b in blocks) > 20, f'{sum(b > 1 for b in blocks)} mixed')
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


def apps():
    """The dock and the shelf."""
    until(pc.state, 30)
    dock = lambda: pc.state()['dock']
    shelf = lambda: pc.state()['shelf']
    item = lambda id: next((a for a in dock()['apps'] if a['id'] == id), None)
    check('the dock has apps to begin with', bool(until(lambda: len(dock()['apps']) >= 2)), dock()['apps'])
    check('and is at the bottom', dock()['shown'] and dock()['top'] == ROOM)
    pc.to(800, 300)
    time.sleep(0.4)
    pc.shot('dock')

    pc.keys('meta_l')
    check('Super alone opens the shelf', bool(until(shelf, 3)))
    everything = shelf()['found']
    time.sleep(0.3)
    pc.shot('shelf')
    for k in ('f', 'o', 'o'):
        pc.keys(k)
    s = shelf()
    check('typing finds', s['searched'] == 'foo' and 0 < s['found'] < everything and s['cards'][0]['id'] == 'foot', s)
    pc.keys('esc')
    check('Escape forgets the words', shelf()['searched'] == '' and shelf()['found'] == everything)
    pc.keys('esc')
    check('and again, the shelf is away', shelf() is None)
    pc.keys('meta_l', 'a')
    check('so do Super and A', bool(shelf()) and shelf()['searched'] == '')
    for k in ('f', 'o', 'o', 't', 'ret'):
        pc.keys(k)
    check('Enter opens what is found', bool(until(lambda: pc.state()['windows'], 10)) and shelf() is None)
    pc.rested()
    foot = item('foot')
    check('and the dock shows it as open', bool(foot) and foot['windows'] == 1, dock()['apps'])
    camera = pc.state()['camera']
    pc.keys('meta_l', 'left')
    pc.rested()
    check('a key with Super opens no shelf', shelf() is None)

    # A second app, then back to the first from the dock.
    editor = item('org.gnome.TextEditor')
    if editor:
        pc.to(*editor['at'])
        pc.click()
    check('a click in the dock opens an app', bool(editor) and bool(until(lambda: len(pc.state()['windows']) == 2, 25)))
    pc.rested()
    focused = lambda: next((w['app'] for w in pc.state()['windows'] if w['focused']), None)
    check('it is in use', focused() == 'org.gnome.TextEditor', focused())
    pc.to(*item('foot')['at'])
    pc.click()
    pc.rested()
    check('a click on an open one goes to it', focused() == 'foot' and len(pc.state()['windows']) == 2, focused())

    # Filled, a window is above the dock; with all of the screen, over it.
    pc.keys('meta_l', 'f')
    s = pc.rested()
    w = next(w for w in s['windows'] if w['focused'])
    check('a filled window ends where the dock begins', near(w['height'], ROOM, 20) and w['y'] + w['height'] - s['camera']['y'] <= ROOM + 1, w)
    pc.run("printf '[Tall]\\nbase = Lemnis\\ndock-height = 60\\n' > ~/.config/lemnis/themes")
    pc.ask('theme Tall')
    time.sleep(0.5)
    taller = next(w for w in pc.state()['windows'] if w['focused'])
    pc.ask('theme Lemnis')
    time.sleep(0.5)
    again = next(w for w in pc.state()['windows'] if w['focused'])
    check('and follows a dock of another height', taller['height'] < w['height'] and again['height'] == w['height'],
          f"{w['height']:.0f}, {taller['height']:.0f}, {again['height']:.0f}")
    pc.to(1590, ROOM + 60)
    pc.click()
    time.sleep(0.3)
    check('a click beside the dock is the canvas\'s: nothing moves', pc.state()['camera'] == s['camera'], (pc.state()['camera'], s['camera']))
    pc.drag((30, ROOM + 60), (400, ROOM + 60))
    check('and a drag there selects, it does not pan', pc.rested()['camera'] == s['camera'])
    pc.to(*item('foot')['at'])
    pc.click()
    pc.rested()
    pc.keys('meta_l', 'f')
    pc.rested()
    # A menu opened close to the dock.
    e = next(w for w in pc.state()['windows'] if w['app'] == 'org.gnome.TextEditor')
    pc.ask(f"fly {e['x'] - 400} {e['y'] + e['height'] - ROOM + 4} 1")
    pc.rested()
    # Down from here it would end on the screen, but under the dock.
    pc.to(700, 430)
    time.sleep(0.4)
    pc.click()
    time.sleep(0.8)
    plain = picture('menu-before')
    pc.click('right')
    time.sleep(1)
    menu = picture('menu')
    open_now = any(w['menu'] for w in pc.state()['windows'])
    strip = lambda i: i.crop((0, ROOM - 100, 1600, ROOM))
    check('a menu stays above the dock', open_now and alike(plain, menu) > 0.002 and alike(strip(plain), strip(menu)) == 0,
          f"{alike(plain, menu):.1%}, {alike(strip(plain), strip(menu)):.1%} at the dock, open {open_now}, "
          f"{[(w['app'], round(w['x']), round(w['y']), round(w['width']), round(w['height']), w['menu']) for w in pc.state()['windows']]}, {pc.state()['camera']}")
    pc.keys('esc')
    time.sleep(0.4)
    pc.start('foot', '--fullscreen', '-T', 'Whole')
    until(lambda: len(pc.state()['windows']) == 3, 15)
    s = pc.rested()
    whole = next(w for w in s['windows'] if w['title'] == 'Whole')
    check('a window with the whole screen has the dock\'s place too', not s['dock']['shown'] and whole['bar'] == 0
          and near(whole['height'], 900, 20) and near(whole['y'], s['camera']['y'], 12), whole)
    pc.shot('fullscreen')
    pc.keys('meta_l', 'q')
    until(lambda: len(pc.state()['windows']) == 2, 5)
    check('and gives it back', pc.rested()['dock']['shown'])
    pc.to(*item('foot')['at'])
    if focused() != 'foot':
        pc.click()
        pc.rested()

    # Kept in the dock, and not.
    pc.keys('meta_l')
    until(shelf, 3)
    for k in ('f', 'o', 'o'):
        pc.keys(k)
    card = shelf()['cards'][0]
    pc.to(*card['at'])
    before = len(dock()['apps'])
    kept = lambda: 'foot' in pc.run('grep ^dock ~/.config/lemnis/settings')
    pc.click('right')
    time.sleep(0.2)
    check('a right click takes it out of the dock', not kept() and shelf() is not None)
    pc.click('right')
    time.sleep(0.2)
    check('and another keeps it there', kept())
    pc.to(40, 40)
    pc.click()
    time.sleep(0.2)
    check('a click beside the shelf closes it, and does no more', shelf() is None and focused() == 'foot')
    for name in pc.ask('theme'):
        pc.ask(f'theme {name}')
        pc.keys('meta_l')
        until(shelf, 3)
        time.sleep(0.3)
        pc.shot('shelf-' + name.replace(' ', '-'))
        pc.keys('meta_l')
        time.sleep(0.2)
    check('Super closes it too', shelf() is None)
    log = pc.run('cat /tmp/lemnis.log')
    bad = [l for l in log.splitlines() if 'ERROR' in l or 'panicked' in l or 'not drawn' in l]
    check('no errors', not bad, ' | '.join(bad[:4]))
    print(next((l for l in log.splitlines() if 'apps are read' in l), ''))


def x11():
    """An app of the older kind."""
    until(pc.state, 30)
    running = lambda: pc.run('pgrep -x Xwayland; true').strip()
    check('nothing runs for X11 apps until there is one', not running())
    pc.run('echo typed in X11 > /home/tester/old.txt')
    pc.start('env', 'DISPLAY=:0', 'GDK_BACKEND=x11', 'GSK_RENDERER=cairo', 'gnome-text-editor', '--standalone', '/home/tester/old.txt')
    window = lambda: next((w for w in pc.state()['windows'] if w['width'] > 0), None)
    check('one opens', bool(until(window, 40)), pc.run('tail -5 /tmp/lemnis.log'))
    check('by X11', bool(running()))
    s = pc.rested()
    time.sleep(2)
    print(window(), flush=True)
    pc.shot('x11')
    w = window()
    pc.to(int(w['x'] - s['camera']['x']) + 300, int(w['y'] - s['camera']['y']) + 250)
    pc.click()
    for k in 'abc':
        pc.keys(k)
    pc.keys('ctrl', 's')
    time.sleep(0.5)
    check('it has the mouse and the keyboard', bool(until(lambda: 'abc' in pc.run('cat /home/tester/old.txt; echo'), 5)), pc.run('cat /home/tester/old.txt; echo'))
    pc.click('right')
    time.sleep(1)
    pc.shot('x11-menu')
    pc.keys('esc')
    size = window()['width']
    pc.keys('meta_l', 'f')
    check('it fills the screen', bool(until(lambda: window()['width'] > size, 5)), window())
    pc.rested()
    time.sleep(1)
    pc.shot('x11-filled')
    pc.keys('meta_l', 'q')
    check('and closes', bool(until(lambda: not window(), 8)))
    pc.run('pkill -x Xwayland; pkill -f xwayland-satellite; true')
    time.sleep(2.5)
    pc.start('env', 'DISPLAY=:0', 'GDK_BACKEND=x11', 'GSK_RENDERER=cairo', 'gnome-text-editor', '--standalone')
    check('also after what was between them failed', bool(until(window, 40)))
    no_errors()


def lists():
    """What was copied, passwords for the system, and what to do with the computer."""
    until(pc.state, 30)
    menu = lambda: pc.state()['menu']
    asked = lambda: pc.state()['asked']
    texts = lambda: [r['text'] for r in menu()['rows']]
    pc.keys('meta_l', 'v')
    check('nothing was copied yet', bool(until(menu, 3)) and menu()['count'] == 0)
    pc.keys('esc')
    check('Esc closes the list', menu() is None)
    pc.start('gnome-text-editor', '--standalone')
    until(lambda: pc.state()['windows'], 20)
    pc.rested()
    time.sleep(1)
    for word in ('abc', 'xyz'):
        for k in word:
            pc.keys(k)
        pc.keys('ctrl', 'a')
        pc.keys('ctrl', 'c')
        time.sleep(0.4)
        pc.keys('delete')
    pc.keys('meta_l', 'v')
    until(menu, 3)
    check('what was copied is there, the last first', texts() == ['xyz', 'abc'], menu())
    time.sleep(0.3)
    pc.shot('copied')
    pc.keys('down')
    pc.keys('ret')
    time.sleep(0.2)
    pc.keys('ctrl', 'v')
    time.sleep(0.3)
    pc.keys('ctrl', 'a')
    pc.keys('ctrl', 'x')
    time.sleep(0.4)
    pc.keys('meta_l', 'v')
    check('one is copied again', bool(until(menu, 3)) and texts() == ['abc', 'xyz'], menu())
    pc.keys('esc')
    # Programs without a window, as wl-copy in a terminal.
    way = 'WAYLAND_DISPLAY=$(cd /run/user/1000 && ls wayland-? | head -1) timeout 3 '
    pasted = pc.run(way + 'wl-paste 2>&1').strip()
    check('what an app copied, a terminal reads', pasted == 'abc', pasted)
    pc.run('printf from-a-terminal | ' + way.replace('timeout 3 ', '') + 'wl-copy >/dev/null 2>&1')
    time.sleep(0.4)
    pc.keys('meta_l', 'v')
    check('what a terminal copied is there too, and no window came for it',
          bool(until(menu, 3)) and texts()[0] == 'from-a-terminal' and len(pc.state()['windows']) == 1, menu())
    pc.keys('esc')
    pc.keys('ctrl', 'v')
    time.sleep(0.3)
    pc.keys('ctrl', 'a')
    pc.keys('ctrl', 'c')
    time.sleep(0.3)
    check('and an app puts it in', pc.run(way + 'wl-paste').strip() == 'from-a-terminal')
    pc.run('pkill -f gnome-text-editor; true')
    until(lambda: not pc.state()['windows'], 8)
    time.sleep(0.8)
    put('#!/bin/bash\nread x; echo "$x" > /tmp/pasted; pkexec id -u > /tmp/who 2>&1; echo "ended $?" >> /tmp/who\n', '/usr/local/bin/w', 755)
    pc.keys('meta_l', 'ret')
    until(lambda: pc.state()['windows'], 10)
    pc.rested()
    time.sleep(1)
    def pkexec():
        pc.run('rm -f /tmp/who; true')
        pc.keys('w')
        pc.keys('ret')
        time.sleep(0.4)
    pkexec()
    pc.keys('ctrl', 'shift', 'v')
    time.sleep(0.2)
    pc.keys('ret')
    check('it can be pasted when its app is closed', bool(until(lambda: pc.run('cat /tmp/pasted 2>&1').strip() == 'from-a-terminal', 4)), pc.run('cat /tmp/pasted 2>&1'))

    pc.run('root:echo root:rr | chpasswd')
    who = lambda: pc.run('cat /tmp/who 2>&1; echo').split()
    check('a password for the system is asked for', bool(until(asked, 15)), pc.run('tail -4 /tmp/lemnis.log'))
    print(asked(), flush=True)
    time.sleep(0.3)
    pc.shot('asked')
    for k in 'no':
        pc.keys(k)
    time.sleep(0.2)
    pc.shot('asked-typed')
    pc.keys('ret')
    check('a wrong one is said to be', bool(until(lambda: asked() and asked()['wrong'], 12)), asked())
    pc.shot('asked-wrong')
    pc.keys('r')
    pc.keys('r')
    pc.keys('ret')
    check('the right one does', bool(until(lambda: who()[:1] == ['0'], 12)) and asked() is None, (who(), asked()))
    pkexec()
    pc.keys('ret')
    until(asked, 15)
    pc.keys('meta_l', 'l')
    time.sleep(0.4)
    check('locked, it is not seen', pc.state()['locked'] is not None)
    pc.shot('asked-locked')
    pc.keys('ret')
    until(lambda: pc.state()['locked'] is None, 8)
    check('and waits', bool(asked()))
    pc.keys('esc')
    check('Esc is a no', bool(until(lambda: 'ended' in who(), 8)) and who()[-1] in ('126', '127') and asked() is None, who())

    sign = pc.state()['dock']['signs']['computer']['at']
    for name in pc.ask('theme'):
        pc.ask(f'theme {name}')
        pc.to(*sign)
        pc.click()
        until(menu, 3)
        time.sleep(0.3)
        pc.shot('computer-' + name.replace(' ', '-'))
        pc.click()
        time.sleep(0.2)
    check('the sign opens and closes the list', menu() is None)
    pc.ask('theme Lemnis')
    pc.keys('meta_l', 'esc')
    check('so does Super+Esc', bool(until(menu, 3)) and texts()[-1] == 'Shut down', menu())
    pc.to(*menu()['rows'][0]['at'])
    pc.click()
    check('Lock locks', bool(until(lambda: pc.state()['locked'], 3)))
    pc.keys('ret')
    until(lambda: pc.state()['locked'] is None, 8)
    no_errors()
    pc.keys('meta_l', 'esc')
    until(menu, 3)
    pc.keys('end')
    pc.keys('ret')
    check('Shut down does', bool(until(lambda: pc.qemu.poll() is not None, 40)))


STATUS_SOUND = '''#!/bin/bash
echo "$*" >> /tmp/wpctl
[ "$1" = status ] && cat << 'E'
PipeWire 'pipewire-0' [1.6.0]
Audio
 ├─ Devices:
 │      42. Built-in Audio                      [alsa]
 ├─ Sinks:
 │  *   52. Speakers                            [vol: 0.40]
 │      53. Monitor, by HDMI                    [vol: 1.00 MUTED]
 ├─ Sources:
 │  *   54. Microphone                          [vol: 0.75]
 └─ Streams:
Video
E
true
'''
FAKE_RCLONE = '''#!/bin/bash
echo "$@" >> /tmp/rclone-args
env | grep '^RCLONE_CONFIG_LEMNISNET_' | sort >> /tmp/rclone-env
case "$1" in
  obscure) cat > /dev/null; echo "hidden-pass" ;;
  mount) mkdir -p "$3/Remote Folder"; echo hello > "$3/remote.txt" ;;
esac
'''
FAKE_FUSERMOUNT = '''#!/bin/bash
echo "$@" >> /tmp/fuse-args
rm -rf "$2"/*
'''
FAKE_BLUETOOTH = '''#!/bin/bash
echo "$*" >> /tmp/btctl
case "$1" in
show) printf 'Controller 00:AA:BB:CC:DD:EE (public)\\n\\tPowered: yes\\n';;
devices) printf 'Device 00:11:22:33:44:55 Headphones\\nDevice AA:BB:CC:DD:EE:FF Speaker\\n';;
info) case "$2" in 00:11*) printf '\\tPaired: yes\\n\\tConnected: no\\n';; *) printf '\\tPaired: no\\n';; esac;;
esac
'''
FAKE_TIMEDATE = '''#!/bin/bash
echo "$*" >> /tmp/timedate
case "$1" in
show) printf 'Timezone=Europe/Istanbul\\nNTP=yes\\n';;
list-timezones) printf 'Europe/Berlin\\nEurope/Istanbul\\nEurope/London\\n';;
esac
true
'''
FAKE_LOCALE = '''#!/bin/bash
echo "$*" >> /tmp/localectl
case "$1" in
status) printf '   System Locale: LANG=en_US.UTF-8\\n       VC Keymap: us\\n';;
list-locales) printf 'de_DE.UTF-8\\nen_US.UTF-8\\ntr_TR.UTF-8\\n';;
esac
true
'''
FAKE_PROFILES = '''#!/bin/bash
echo "$*" >> /tmp/profiles
[ "$1" = list ] && printf '  performance:\\n    CpuDriver:\\tintel_pstate\\n\\n* balanced:\\n    CpuDriver:\\tintel_pstate\\n\\n  power-saver:\\n    CpuDriver:\\tintel_pstate\\n'
true
'''
FAKE_NETWORK = '''#!/bin/bash
case "$*" in
*TYPE,STATE*) printf 'wifi:connected:Home\\nloopback:connected:lo\\n';;
'radio wifi') echo enabled;;
*TYPE,NAME*) echo 802-11-wireless:Home;;
*list*) printf '*:80:WPA2:Home\\n :55:WPA2:Café\\\\: 5\\n :30::Open air\\n';;
*connect*) echo "$*" > /tmp/nmcli.join; read -r p; echo "password $p" >> /tmp/nmcli.join;;
esac
'''


def own():
    """The apps Lemnis brings, and the settings it hears of as they change."""
    until(pc.state, 30)
    window = lambda app: next(w for w in pc.state()['windows'] if w['app'] == app)
    setting = lambda: pc.run('cat ~/.config/lemnis/settings 2>/dev/null')

    def to(app, x, y):
        """A place in an app's window, in Lemnis pixels."""
        s, w = pc.rested(), window(app)
        zoom = s['camera']['zoom']
        pc.to((w['x'] + 2 * x + 1 - s['camera']['x']) * zoom, (w['y'] + w['bar'] + 2 * y + 1 - s['camera']['y']) * zoom)
        time.sleep(0.15)

    def press(app, x, y, button='left'):
        to(app, x, y)
        pc.click(button)
        time.sleep(0.4)

    def right(app, x, y):
        press(app, x, y, 'right')

    def item(app, y, i, many):
        """Of a menu opened at y with so many in it, the i-th: menus stay on the page."""
        w = window(app)
        top = min(y, (w['height'] - w['bar']) / 2 - (many * 17 + 4) - 2)
        press(app, 175, top + 2 + 17 * i + 8)

    # ---- settings ----
    pc.start('env', 'PATH=$HOME/own:$PATH', 'lemnis-own', 'settings')
    check('the settings open', bool(until(lambda: window('lemnis-settings'), 10)))
    pc.rested()
    for i, name in enumerate(('look', 'theme', 'screen', 'mouse', 'keyboard', 'sound', 'network', 'apps', 'keys', 'canvas', 'files', 'bluetooth', 'power', 'time', 'region', 'notices', 'access', 'privacy', 'users', 'about')):
        press('lemnis-settings', 30, tab_y(name))
        time.sleep(0.6)
        pc.shot('settings-' + name)
    press('lemnis-settings', 30, tab_y('look'))
    before = picture('before')
    press('lemnis-settings', 112 + 14 + 120, 60)
    check('a theme is chosen', 'theme = Lemnis dark' in setting(), setting())
    check('and seen at once', alike(before, picture('after')) > 0.3)
    press('lemnis-settings', 30, tab_y('screen'))
    listed = [l for l in pc.run('cat /run/user/1000/lemnis-monitors').split('\n') if l]
    others = [i for i, l in enumerate(listed) if not l.startswith('* ')]
    check('the screen says what sizes it has', len(listed) > 1 and len(others) == len(listed) - 1, listed)
    if others:
        was = pc.state()['screen']
        press('lemnis-settings', 180, 110 + 9 + 18 * others[0])
        time.sleep(2)
        mode = listed[others[0]].split(' ')[1]
        check('another size is chosen', f'mode = {mode}' in setting() and pc.state()['screen'] != was, (mode, was, pc.state()['screen'], setting()))
        pc.shot('settings-mode')
        # The pointer is mapped to 1600 x 900, so it is not clicked at this size: given back in the file.
        was_mode = next(l.split(' ')[1] for l in listed if l.startswith('* '))
        pc.run(f"sed -i '/^mode/d' ~/.config/lemnis/settings; echo 'mode = {was_mode}' >> ~/.config/lemnis/settings")
        time.sleep(2)
        check('and can be given back', pc.state()['screen'] == was, (was, pc.state()['screen']))
    press('lemnis-settings', 112 + 14 + 70, 38)
    check('larger', 'scale = 1.25' in setting(), setting())
    time.sleep(0.5)
    pc.shot('settings-larger')
    dark = picture('dark')
    dark = picture('dark')
    pc.run("sed -i 's/^scale.*/scale = 1/; s/^theme.*/theme = Lemnis/' ~/.config/lemnis/settings")
    time.sleep(0.6)
    check('written by hand, it is heard too', alike(dark, picture('paper')) > 0.3)
    # ---- a theme of one's own ----
    press('lemnis-settings', 30, tab_y('theme'))
    themes = lambda: pc.run('cat ~/.config/lemnis/themes 2>/dev/null')
    said = lambda key: next((l.split('=', 1)[1].strip() for l in themes().split('\n') if l.startswith(key + ' ')), '')
    pc.shot('editor-frame')
    # Window: the title in the middle.
    press('lemnis-settings', 194, 40)
    pc.shot('editor-window')
    press('lemnis-settings', 279, 168)
    check('a change to one of Lemnis\'s makes a copy', '[My Lemnis]' in themes() and said('centred') == 'yes'
          and pc.state()['theme'] == 'My Lemnis', (themes(), pc.state()['theme']))
    beside = lambda shot: shot.crop((0, 0, 260, 700))
    # Colours: the accent, by its hue.
    press('lemnis-settings', 148, 40)
    pc.shot('editor-colours')
    before = picture('own-before')
    w = window('lemnis-settings')
    s = pc.rested()
    zoom = s['camera']['zoom']
    at = lambda x, y: ((w['x'] + 2 * x - s['camera']['x']) * zoom, (w['y'] + w['bar'] + 2 * y - s['camera']['y']) * zoom)
    was = said('accent')
    pc.drag(at(220, 299), at(400, 299))
    time.sleep(0.8)
    changed = said('accent')
    check('its colour is changed, and seen at once', changed != was and alike(before, picture('own-after')) > 0.01,
          (was, changed, f"{alike(before, picture('own-after')):.1%}"))
    press('lemnis-settings', 144, 381)
    check('a drag is taken back as one', said('accent') == was, (was, said('accent')))
    press('lemnis-settings', 184, 381)
    check('and made again', said('accent') == changed, (changed, said('accent')))
    pc.keys('ctrl', 'z')
    time.sleep(0.4)
    check('Ctrl+Z too', said('accent') == was, (was, said('accent')))
    # The canvas: another pattern, farther apart, and a blend.
    press('lemnis-settings', 383, 40)
    before = beside(picture('canvas-before'))
    press('lemnis-settings', 414, 67)
    press('lemnis-settings', 271, 108)
    press('lemnis-settings', 276, 148)
    pc.shot('editor-canvas')
    check('the canvas takes another pattern, spacing and blend', (said('canvas'), said('spacing'), said('blend')) == ('board', '2', 'down')
          and alike(before, beside(picture('canvas-after')), 6) > 0.05, (themes(), f"{alike(before, beside(picture('canvas-after')), 6):.1%}"))
    # A picture behind it, chosen among the pictures.
    pc.run("mkdir -p ~/Pictures && gjs -c \"const P=imports.gi.GdkPixbuf.Pixbuf;const p=P.new(0,false,8,320,200);"
           "p.fill(0xe07020ff);p.savev(imports.gi.GLib.get_home_dir()+'/Pictures/backdrop.png','png',[],[]);\"")
    press('lemnis-settings', 341, 168)
    pc.shot('editor-pictures')
    press('lemnis-settings', 220, 113)
    press('lemnis-settings', 230, 208)
    time.sleep(1.5)
    shot = picture('canvas-picture')
    corner = shot.getpixel((40, 450))
    check('a picture is behind the canvas', said('picture').endswith('/Pictures/backdrop.png') and said('over') == 'no'
          and abs(corner[0] - 224) < 12 and abs(corner[1] - 112) < 12 and abs(corner[2] - 32) < 12, (said('picture'), said('over'), corner, pc.run('grep -i picture /tmp/lemnis.log | tail -3; ls -la ~/Pictures')))
    press('lemnis-settings', 493, 168)
    time.sleep(0.6)
    check('and taken away', said('picture') == '' and picture('canvas-no-picture').getpixel((40, 450)) != corner)
    # Apps: the rows, the icons, the sides and the cards.
    press('lemnis-settings', 308, 40)
    pc.shot('editor-apps')
    # Fonts: of titles, found by a part of their name.
    press('lemnis-settings', 342, 40)
    pc.shot('editor-text')
    press('lemnis-settings', 280, 71)
    for k in 'mono':
        pc.keys(k)
    time.sleep(0.4)
    pc.shot('editor-fonts')
    pc.keys('ret')
    time.sleep(0.6)
    check('titles are in another font', 'Mono' in said('title-font'), said('title-font'))
    pc.shot('settings-own-theme')
    # Looking at what cannot be called up.
    press('lemnis-settings', 367, 381)
    for n in range(6):
        pc.shot(f'editor-preview-{n}')
        press('lemnis-settings', 515, 71)
    press('lemnis-settings', 149, 71)
    pc.keys('meta_l', 't')
    time.sleep(0.4)
    check('Super+T goes round them too', pc.state()['theme'] == 'Lemnis', pc.state()['theme'])
    pc.run("sed -i 's/^theme.*/theme = Lemnis dark/' ~/.config/lemnis/settings")
    time.sleep(0.4)
    press('lemnis-settings', 30, tab_y('keyboard'))
    for k in ('u', 's', 'a'):
        pc.keys(k)
    time.sleep(0.3)
    pc.shot('settings-search')
    pc.run("echo 'keyboard = us' >> ~/.config/lemnis/settings")
    pc.start('foot', '-T', 'Typed', 'bash', '-c', '"read x; echo \\$x > /tmp/typed; sleep 999"')
    until(lambda: next(w for w in pc.state()['windows'] if w['title'] == 'Typed'), 10)
    pc.rested()
    pc.keys('semicolon')
    pc.keys('ret')
    time.sleep(0.4)
    check('another keyboard, at once', pc.run('cat /tmp/typed').strip() == ';', pc.run('cat /tmp/typed'))
    pc.run('pkill foot')
    pc.run("sed -i 's/^keyboard.*/keyboard = tr/; s/^theme.*/theme = Lemnis/' ~/.config/lemnis/settings")
    pc.run('pkill lemnis-own')
    until(lambda: not pc.state()['windows'])

    # ---- the sound and the network ----
    put(STATUS_SOUND, '/usr/local/bin/wpctl', 755)
    put(FAKE_NETWORK, '/usr/local/bin/nmcli', 755)
    pc.start('env', 'PATH=$HOME/own:$PATH', 'lemnis-own', 'settings', 'sound')
    until(lambda: window('lemnis-settings'), 10)
    pc.rested()
    time.sleep(0.6)
    pc.shot('settings-sound')
    press('lemnis-settings', 112 + 14 + 180, 12 + 16 + 36 + 13)
    time.sleep(0.5)
    said = pc.run('cat /tmp/wpctl')
    check('the slider sets the sound', 'set-volume 52 0.' in said)
    press('lemnis-settings', 180, 12 + 16 + 18 + 9)
    time.sleep(0.3)
    check('another device is used', 'set-default 53' in pc.run('cat /tmp/wpctl'))
    press('lemnis-settings', 30, tab_y('network'))
    time.sleep(0.8)
    pc.shot('settings-network')
    press('lemnis-settings', 180, 90 + 18 + 9)
    for k in ('s', 'e', 'c', '1'):
        pc.keys(k)
    time.sleep(0.3)
    pc.shot('settings-password')
    pc.keys('ret')
    time.sleep(0.8)
    asked = pc.run('cat /tmp/nmcli.join')
    check('a network is joined, its password among no words', asked.split('\n')[:2] ==
          ['--ask --wait 30 device wifi connect Café: 5', 'password sec1'], asked)
    pc.run('pkill lemnis-own')
    until(lambda: not pc.state()['windows'])

    # ---- bluetooth, the battery, and about ----
    put(FAKE_BLUETOOTH, '/usr/local/bin/bluetoothctl', 755)
    put(FAKE_PROFILES, '/usr/local/bin/powerprofilesctl', 755)
    pc.run('rm -f /tmp/btctl /tmp/profiles; mkdir -p /tmp/supply/BAT0 /tmp/supply/AC; cd /tmp/supply/BAT0; echo Battery > type; echo 50 > capacity; '
           'echo Discharging > status; echo 30000000 > energy_now; echo 15000000 > power_now; echo 60000000 > energy_full; echo Mains > ../AC/type; echo 0 > ../AC/online')
    pc.start('env', 'PATH=$HOME/own:$PATH', 'LEMNIS_POWER_SUPPLY=/tmp/supply', 'lemnis-own', 'settings', 'bluetooth')
    until(lambda: window('lemnis-settings'), 10)
    pc.rested()
    time.sleep(1)
    pc.shot('settings-bluetooth')
    press('lemnis-settings', 180, 52 + 9)
    time.sleep(0.8)
    check('a device that is known is joined', 'connect 00:11:22:33:44:55' in pc.run('cat /tmp/btctl') and 'pair' not in pc.run('cat /tmp/btctl'), pc.run('cat /tmp/btctl'))
    press('lemnis-settings', 180, 52 + 18 + 9)
    time.sleep(0.8)
    said = pc.run('cat /tmp/btctl')
    check('one that is new is paired, trusted, joined', all(w in said for w in ('pair AA:BB:CC:DD:EE:FF', 'trust AA:BB:CC:DD:EE:FF', 'connect AA:BB:CC:DD:EE:FF')), said)
    press('lemnis-settings', 490, 52 + 9)
    time.sleep(0.8)
    check('and one is forgotten', 'remove 00:11:22:33:44:55' in pc.run('cat /tmp/btctl'), pc.run('cat /tmp/btctl'))
    press('lemnis-settings', 30, tab_y('power'))
    time.sleep(1)
    pc.shot('settings-power')
    press('lemnis-settings', 180, 98 + 9)
    time.sleep(0.8)
    check('a power mode is chosen', 'set performance' in pc.run('cat /tmp/profiles'), pc.run('cat /tmp/profiles'))
    pc.shot('settings-about-before')
    put(FAKE_TIMEDATE, '/usr/local/bin/timedatectl', 755)
    put(FAKE_LOCALE, '/usr/local/bin/localectl', 755)
    pc.run('rm -f /tmp/timedate /tmp/localectl')
    press('lemnis-settings', 30, tab_y('time'))
    time.sleep(1)
    pc.shot('settings-time')
    press('lemnis-settings', 180, 28 + 8)
    time.sleep(0.8)
    check('the time is no longer set from the network', 'set-ntp false' in pc.run('cat /tmp/timedate'), pc.run('cat /tmp/timedate'))
    for k in 'berl':
        pc.keys(k)
    time.sleep(0.4)
    press('lemnis-settings', 180, 92 + 9)
    time.sleep(0.8)
    check('a time zone is chosen after a search', 'set-timezone Europe/Berlin' in pc.run('cat /tmp/timedate'), pc.run('cat /tmp/timedate'))
    press('lemnis-settings', 30, tab_y('region'))
    time.sleep(1)
    pc.shot('settings-region')
    press('lemnis-settings', 180, 52 + 9)
    time.sleep(0.8)
    check('a language is chosen', 'set-locale LANG=de_DE.UTF-8' in pc.run('cat /tmp/localectl'), pc.run('cat /tmp/localectl'))
    press('lemnis-settings', 30, tab_y('notices'))
    time.sleep(0.5)
    pc.shot('settings-notices')
    press('lemnis-settings', 180, 28 + 8)
    time.sleep(0.6)
    check('not to be disturbed is kept', 'do-not-disturb = yes' in setting(), setting())
    press('lemnis-settings', 180, 28 + 8)
    time.sleep(0.4)
    press('lemnis-settings', 30, tab_y('access'))
    time.sleep(0.5)
    pc.shot('settings-access')
    press('lemnis-settings', 180, 128 + 8)
    time.sleep(0.6)
    check('high contrast is a theme', 'theme = Lemnis contrast' in setting(), setting())
    pc.shot('settings-contrast')
    press('lemnis-settings', 180, 128 + 8)
    time.sleep(0.4)
    check('and goes back', 'theme = Lemnis\n' in setting() + '\n', setting())
    pc.run('mkdir -p ~/.local/share; printf \'<?xml version="1.0"?>\\n<xbel version="1.0">\\n<bookmark href="file:///home/tester/Work/one.txt" added="2026-01-01T00:00:00Z" modified="2026-01-01T00:00:00Z" visited="2026-01-01T00:00:00Z"><info/></bookmark>\\n</xbel>\\n\' > ~/.local/share/recently-used.xbel')
    press('lemnis-settings', 30, tab_y('privacy'))
    time.sleep(0.5)
    pc.shot('settings-privacy')
    press('lemnis-settings', 150, 46 + 8)
    time.sleep(0.5)
    check('the recent files are cleared', 'one.txt' not in pc.run('cat ~/.local/share/recently-used.xbel'), pc.run('cat ~/.local/share/recently-used.xbel'))
    press('lemnis-settings', 30, tab_y('users'))
    time.sleep(0.5)
    pc.shot('settings-users')
    press('lemnis-settings', 30, tab_y('about'))
    time.sleep(0.5)
    pc.shot('settings-about')
    pc.run('pkill lemnis-own; rm -rf /tmp/supply')
    until(lambda: not pc.state()['windows'])

    # ---- files ----
    png = io.BytesIO()
    Image.linear_gradient('L').resize((900, 600)).convert('RGB').save(png, 'PNG')
    pc.run('mkdir -p ~/Work/Inner ~/Other; cd ~/Work; echo one > one.txt; echo two > two.txt; echo x > .hid; '
           f'echo {base64.b64encode(png.getvalue()).decode()} | base64 -d > a.png; cp a.png b.png')
    files = lambda folder: pc.run(f'ls {folder}').split('\n')[:-1]
    row = lambda i: 26 + 14 + 18 * i + 9
    pc.start('env', 'PATH=$HOME/own:$PATH', 'lemnis-own', 'files', '/home/tester/Work')
    check('the files open', bool(until(lambda: window('lemnis-files'), 10)))
    pc.rested()
    time.sleep(0.5)
    pc.shot('files')
    press('lemnis-files', 160, row(3))
    pc.keys('ctrl', 'c')
    press('lemnis-files', 160, row(0))
    pc.keys('ret')
    time.sleep(0.5)
    check('a folder opens', window('lemnis-files')['title'] == 'Inner', window('lemnis-files')['title'])
    pc.keys('ctrl', 'v')
    check('copied', bool(until(lambda: files('~/Work/Inner') == ['one.txt'], 5)), files('~/Work/Inner'))
    pc.keys('ctrl', 'v')
    time.sleep(0.4)
    pc.keys('ret')
    check('and not over the one there', bool(until(lambda: len(files('~/Work/Inner')) == 2, 5)), files('~/Work/Inner'))
    pc.shot('files-copied')
    pc.keys('ctrl', 'x')
    pc.keys('alt', 'up')
    time.sleep(0.5)
    pc.keys('ctrl', 'v')
    check('cut, it goes', bool(until(lambda: 'one (2).txt' in files('~/Work') and files('~/Work/Inner') == ['one.txt'], 5)),
          files('~/Work'))
    time.sleep(0.5)
    pc.keys('f2')
    pc.keys('ctrl', 'backspace')
    for k in ('n', 'e', 'w', 'ret'):
        pc.keys(k)
    time.sleep(0.5)
    check('given a name, its ending kept', 'new.txt' in files('~/Work'), files('~/Work'))
    pc.keys('delete')
    check('thrown away', bool(until(lambda: 'new.txt' not in files('~/Work'), 5)))
    press('lemnis-files', 30, 12 + 17 * 3)
    pc.shot('files-trash')
    press('lemnis-files', 160, row(0))
    right('lemnis-files', 160, row(0))
    pc.shot('files-menu')
    press('lemnis-files', 175, row(0) + 10)
    check('and put back', bool(until(lambda: 'new.txt' in files('~/Work'), 5)), files('~/Work'))
    press('lemnis-files', 128 + 6 + 22 + 8, 12)
    time.sleep(0.4)
    s, w = pc.rested(), window('lemnis-files')
    at = lambda x, y: (w['x'] + 2 * x - s['camera']['x'], w['y'] + w['bar'] + 2 * y - s['camera']['y'])
    names = files('~/Work')
    pc.to(*at(160, row(4)))
    pc.button(True)
    for i in range(12):
        pc.to(*at(160 + i, row(4) - i * (row(4) - row(0)) / 11))
        time.sleep(0.03)
    pc.shot('files-drag')
    pc.button(False)
    # One of that name is there: both kept.
    time.sleep(0.5)
    pc.keys('ret')
    check('dragged into a folder', bool(until(lambda: len(files('~/Work')) == len(names) - 1, 5)), files('~/Work/Inner'))
    # With Ctrl held it is copied: the one dragged stays where it was.
    kept, inner = files('~/Work'), files('~/Work/Inner')
    pc.to(*at(160, row(4)))
    pc.hold('ctrl', True)
    pc.button(True)
    for i in range(12):
        pc.to(*at(160 + i, row(4) - i * (row(4) - row(0)) / 11))
        time.sleep(0.03)
    pc.button(False)
    time.sleep(0.5)
    pc.hold('ctrl', False)
    check('dragged with Ctrl it is copied', bool(until(lambda: len(files('~/Work/Inner')) == len(inner) + 1, 5)) and len(files('~/Work')) == len(kept),
          (files('~/Work'), files('~/Work/Inner')))
    # The address: written, completed, copied, pasted.
    way = 'WAYLAND_DISPLAY=$(cd /run/user/1000 && ls wayland-? | head -1) timeout 3 '
    title = lambda: window('lemnis-files')['title']
    copy = lambda text: pc.run(f'printf {text} | ' + way.replace('timeout 3 ', '') + 'wl-copy >/dev/null 2>&1')
    copy('/home/tester/Ot')
    time.sleep(0.3)
    pc.keys('ctrl', 'l')
    pc.keys('ctrl', 'v')
    time.sleep(0.4)
    pc.keys('tab')
    time.sleep(0.3)
    pc.shot('files-address')
    pc.keys('ret')
    time.sleep(0.5)
    check('an address written, its name completed', title() == 'Other', title())
    pc.keys('ctrl', 'l')
    pc.keys('ctrl', 'c')
    time.sleep(0.4)
    copied = pc.run(way + 'wl-paste').strip()
    check('and copied', copied == '/home/tester/Other', copied)
    pc.keys('esc')
    right('lemnis-files', 200, 12)
    pc.shot('files-address-menu')
    pc.keys('esc')
    copy('/home/tester/Work/Inner')
    time.sleep(0.3)
    pc.keys('ctrl', 'l')
    pc.keys('ctrl', 'v')
    time.sleep(0.4)
    for k in ('shift', 'left'), ('shift', 'left'), ('shift', 'left'), ('shift', 'left'), ('shift', 'left'), ('shift', 'left'):
        pc.keys(*k)
    pc.keys('backspace')
    pc.keys('ret')
    time.sleep(0.5)
    check('one pasted in it, a part chosen and taken away', title() == 'Work', title())
    pc.keys('ctrl', '2')
    thumbs = lambda: pc.run('ls ~/.cache/thumbnails/large 2>/dev/null').split()
    check('as a grid, pictures are seen small, and kept for every app', bool(until(lambda: len(thumbs()) == 2, 8)), thumbs())
    time.sleep(0.5)
    pc.shot('files-grid')
    pc.keys('ctrl', '1')
    time.sleep(0.3)
    # Kept at the side, starred, and tabs.
    pc.keys('ctrl', 'd')
    check('a folder is kept at the side, where other apps see it too',
          bool(until(lambda: 'file:///home/tester/Work' in pc.run('cat ~/.config/gtk-3.0/bookmarks 2>&1'), 4)),
          pc.run('cat ~/.config/gtk-3.0/bookmarks 2>&1'))
    two = next(i for i, n in enumerate(sorted(n for n in files('~/Work') if not n.startswith('.'))) if n == 'two.txt')
    right('lemnis-files', 160, row(two))
    item('lemnis-files', row(two), 10, 13)
    check('a file is starred', 'two.txt' in pc.run('cat ~/.local/share/lemnis/starred 2>&1'), pc.run('cat ~/.local/share/lemnis/starred 2>&1'))
    press('lemnis-files', 30, 12 + 17)
    time.sleep(0.4)
    check('and found among the starred', title() == 'Starred', title())
    pc.keys('ctrl', 't')
    press('lemnis-files', 30, 12 + 17 * 2)
    time.sleep(0.4)
    pc.shot('files-tabs')
    check('a new tab goes elsewhere', title() == 'Home', title())
    wide = window('lemnis-files')['width'] // 2
    press('lemnis-files', wide - 12, 26 + 9)
    pc.shot('files-tab-list')
    press('lemnis-files', wide - 40, 26 + 9 + 10)
    check('the list of tabs goes to one of them', title() == 'Starred', title())
    pc.keys('ctrl', 'pgdn')
    time.sleep(0.3)
    pc.keys('ctrl', 'pgup')
    time.sleep(0.3)
    check('the one before is as it was', title() == 'Starred', title())
    pc.keys('ctrl', 'w')
    time.sleep(0.3)
    check('closed, the other is left', title() == 'Home' and window('lemnis-files') is not None, title())
    pc.keys('f9')
    time.sleep(0.3)
    pc.shot('files-no-side')
    pc.keys('f9')
    copy('/home/tester/Work')
    time.sleep(0.3)
    pc.keys('ctrl', 'l')
    pc.keys('ctrl', 'v')
    pc.keys('ret')
    time.sleep(0.4)
    # Copied beside itself, undone, and done again.
    names = sorted(n for n in files('~/Work') if not n.startswith('.'))
    press('lemnis-files', 160, row(names.index('two.txt')))
    pc.keys('ctrl', 'c')
    time.sleep(0.2)
    pc.keys('ctrl', 'v')
    check('a copy beside itself', bool(until(lambda: 'two (2).txt' in files('~/Work'), 5)), files('~/Work'))
    pc.keys('ctrl', 'z')
    check('undone, it is in the trash', bool(until(lambda: 'two (2).txt' not in files('~/Work'), 5))
          and 'two (2).txt' in pc.run('ls ~/.local/share/Trash/files'), files('~/Work'))
    pc.keys('ctrl', 'shift', 'z')
    check('and done again', bool(until(lambda: 'two (2).txt' in files('~/Work'), 5)), files('~/Work'))
    # What it is, and who may do what.
    names = sorted(n for n in files('~/Work') if not n.startswith('.'))
    press('lemnis-files', 160, row(names.index('two.txt')))
    pc.keys('ctrl', 'i')
    time.sleep(0.5)
    pc.shot('files-properties')
    pc.keys('esc')
    time.sleep(0.3)
    right('lemnis-files', 160, row(names.index('two.txt')))
    item('lemnis-files', row(names.index('two.txt')), 1, 13)
    time.sleep(0.3)
    pc.shot('files-open-with')
    pc.keys('esc')
    check('properties and open with come and go', window('lemnis-files') is not None)
    # Where one of the same name is.
    pc.run('echo old > ~/Other/two.txt')
    names = sorted(n for n in files('~/Work') if not n.startswith('.'))
    press('lemnis-files', 160, row(names.index('two.txt')))
    pc.keys('ctrl', 'c')
    press('lemnis-files', 30, 12 + 17 * 2)
    time.sleep(0.3)
    press('lemnis-files', 160, row(0))
    pc.keys('ret')
    time.sleep(0.4)
    check('to the other folder', title() == 'Other', title())
    pc.keys('ctrl', 'v')
    time.sleep(0.5)
    pc.shot('files-same-name')
    check('asked first, nothing is done', files('~/Other') == ['two.txt'], files('~/Other'))
    pc.keys('ret')
    check('both kept', bool(until(lambda: 'two (2).txt' in files('~/Other'), 5)), files('~/Other'))
    pc.keys('ctrl', 'v')
    time.sleep(0.4)
    pc.keys('r')
    check('replaced: the old one in the trash',
          bool(until(lambda: pc.run('cat ~/Other/two.txt').strip() == 'two', 5)) and 'old' in pc.run('cat ~/.local/share/Trash/files/two.txt*'),
          pc.run('cat ~/Other/two.txt; ls ~/.local/share/Trash/files'))
    pc.keys('ctrl', 'z')
    check('and undone: the old one back', bool(until(lambda: pc.run('cat ~/Other/two.txt').strip() == 'old', 5)),
          pc.run('cat ~/Other/two.txt; ls ~/Other'))
    copy('/home/tester/Work')
    time.sleep(0.3)
    pc.keys('ctrl', 'l')
    pc.keys('ctrl', 'v')
    pc.keys('ret')
    time.sleep(0.4)
    # Chosen by a pattern, renamed together, put in an archive and taken out.
    chosen_files = lambda: sorted(p.rsplit('/', 1)[-1] for p in pc.run(way + 'wl-paste -t text/uri-list').split())
    pc.keys('ctrl', 's')
    for k in ('end', 'p', 'n', 'g', 'ret'):
        pc.keys(k)
    pc.keys('ctrl', 'c')
    time.sleep(0.3)
    check('those called *.png are chosen', chosen_files() == ['a.png', 'b.png'], chosen_files())
    pc.keys('f2')
    time.sleep(0.4)
    pc.shot('files-rename-many')
    pc.keys('ret')
    check('renamed together, numbered', bool(until(lambda: {'a 1.png', 'b 2.png'} <= set(files('~/Work')), 5)), files('~/Work'))
    pc.keys('ctrl', 'z')
    check('and back as they were', bool(until(lambda: {'a.png', 'b.png'} <= set(files('~/Work')), 5)), files('~/Work'))
    press('lemnis-files', 160, row(0))
    right('lemnis-files', 160, row(0))
    item('lemnis-files', row(0), 10, 15)
    time.sleep(0.3)
    pc.shot('files-compress')
    pc.keys('ret')
    check('a folder put in an archive', bool(until(lambda: 'Inner.zip' in files('~/Work'), 8)), (files('~/Work'), pc.run('tail -3 /tmp/app.log')))
    # As Files has them: folders first, then by name, large letters or small.
    listed = sorted((n for n in pc.run('ls -1p ~/Work').split('\n') if n), key=lambda n: (not n.endswith('/'), n.lower()))
    names = [n.rstrip('/') for n in listed]
    press('lemnis-files', 160, row(names.index('Inner.zip')))
    right('lemnis-files', 160, row(names.index('Inner.zip')))
    pc.shot('files-archive-menu')
    item('lemnis-files', row(names.index('Inner.zip')), 2, 15)
    check('and taken out beside it', bool(until(lambda: 'Inner (2)' in files('~/Work'), 8))
          and files('"/home/tester/Work/Inner (2)"') == files('~/Work/Inner'), files('~/Work'))
    pc.run('rm -rf ~/Work/Inner.zip "/home/tester/Work/Inner (2)"')
    # Where GNOME Files has them: folders open in place, the views, the search, the main menu, the preferences.
    pc.run('mkdir -p ~/Work/Inner/deep; echo n > ~/Work/Inner/deep/n.txt; echo m > ~/Work/Inner/m.txt')
    time.sleep(0.6)
    wide = window('lemnis-files')['width'] // 2
    high = (window('lemnis-files')['height'] - window('lemnis-files')['bar']) // 2
    arrow = 128 + 1 + 2 + 7
    press('lemnis-files', arrow, row(0))
    time.sleep(0.4)
    pc.shot('files-expanded')
    press('lemnis-files', 200, row(1))
    pc.keys('ctrl', 'c')
    time.sleep(0.3)
    check('a folder opened in place shows what is in it', chosen_files() == ['deep'], chosen_files())
    press('lemnis-files', 200, row(0))
    pc.keys('left')
    time.sleep(0.4)
    press('lemnis-files', 200, row(1))
    pc.keys('ctrl', 'c')
    time.sleep(0.3)
    check('and closed with the left key', chosen_files() == ['a.png'], chosen_files())
    press('lemnis-files', 200, row(0))
    pc.keys('right')
    time.sleep(0.3)
    pc.keys('right')
    time.sleep(0.3)
    pc.keys('ctrl', 'c')
    time.sleep(0.3)
    check('opened with the right key, which goes in', chosen_files() == ['deep'], chosen_files())
    press('lemnis-files', 200, row(0))
    pc.keys('left')
    time.sleep(0.3)
    # The view menu: sorted the other way round.
    press('lemnis-files', wide - 34, 13)
    pc.shot('files-view-menu')
    press('lemnis-files', wide - 130, 27 + 2 + 17 * 4 + 8)
    time.sleep(0.4)
    press('lemnis-files', 200, row(1))
    pc.keys('ctrl', 'c')
    time.sleep(0.3)
    check('Z-A sorts the other way round', chosen_files() == ['two.txt'], chosen_files())
    press('lemnis-files', wide - 34, 13)
    press('lemnis-files', wide - 130, 27 + 2 + 17 * 3 + 8)
    time.sleep(0.4)
    press('lemnis-files', 200, row(1))
    pc.keys('ctrl', 'c')
    time.sleep(0.3)
    check('and A-Z back', chosen_files() == ['a.png'], chosen_files())
    # The search is a button, and its field is where the path was.
    before = picture('before-search')
    press('lemnis-files', wide - 73, 13)
    pc.shot('files-search-open')
    check('the search button opens its field', alike(before, picture('after-search')) > 0.0005, alike(before, picture('after-search')))
    pc.keys('esc')
    time.sleep(0.3)
    check('and Esc closes it', alike(before, picture('after-esc')) < 0.001, alike(before, picture('after-esc')))
    # The main menu: the keys, who made it, the preferences.
    press('lemnis-files', wide - 15, 13)
    pc.shot('files-main-menu')
    press('lemnis-files', wide - 80, 27 + 2 + 17 * 6 + 8)
    time.sleep(0.4)
    pc.shot('files-shortcuts')
    pc.keys('esc')
    press('lemnis-files', wide - 15, 13)
    press('lemnis-files', wide - 80, 27 + 2 + 17 * 7 + 8)
    time.sleep(0.4)
    pc.shot('files-about')
    pc.keys('esc')
    press('lemnis-files', wide - 15, 13)
    press('lemnis-files', wide - 80, 27 + 2 + 17 * 5 + 8)
    time.sleep(0.4)
    pc.shot('files-preferences')
    press('lemnis-files', 200, 32 + 28 + 8)
    time.sleep(0.4)
    check('a preference is kept', 'files-folders-first = no' in pc.run('cat ~/.config/lemnis/settings'), pc.run('cat ~/.config/lemnis/settings'))
    press('lemnis-files', 200, 32 + 28 + 8)
    time.sleep(0.4)
    check('and given back', 'files-folders-first = yes' in pc.run('cat ~/.config/lemnis/settings'), pc.run('cat ~/.config/lemnis/settings'))
    pc.keys('esc')
    time.sleep(0.3)
    # What was thrown away can be got back from the line that says so.
    pc.run('echo t > ~/Work/toast.txt')
    time.sleep(0.6)
    names = sorted((n for n in files('~/Work') if not n.startswith('.')), key=lambda n: (n != 'Inner', n.lower()))
    press('lemnis-files', 200, row(names.index('toast.txt')))
    pc.keys('delete')
    check('thrown away', bool(until(lambda: 'toast.txt' not in files('~/Work'), 5)))
    time.sleep(0.5)
    pc.shot('files-toast')
    press('lemnis-files', wide - 33, high - 18 + 9)
    check('and got back with Undo', bool(until(lambda: 'toast.txt' in files('~/Work'), 5)), files('~/Work'))
    pc.run('rm -f ~/Work/toast.txt')
    # Other Locations, and a server opened as a folder.
    put(FAKE_RCLONE, '/usr/local/bin/rclone', 755)
    put(FAKE_FUSERMOUNT, '/usr/local/bin/fusermount3', 755)
    pc.run('rm -f /tmp/rclone-args /tmp/rclone-env /tmp/fuse-args')
    press('lemnis-files', 30, 12 + 17 * 5 + 16)
    time.sleep(0.5)
    check('Other Locations is a place', title() == 'Other Locations', title())
    pc.shot('files-other-locations')
    press('lemnis-files', wide - 124, high - 18 + 9)
    time.sleep(0.4)
    pc.shot('files-connect')
    pc.run(f'printf sftp://tester@nas/share | ' + way.replace('timeout 3 ', '') + 'wl-copy >/dev/null 2>&1')
    time.sleep(0.3)
    pc.keys('ctrl', 'v')
    pc.keys('ret')
    time.sleep(0.5)
    pc.shot('files-connect-password')
    for k in ('p', 'w', 'ret'):
        pc.keys(k)
    check('a server is opened as a folder', bool(until(lambda: title() == 'sftp-nas-share', 8)), (title(), pc.run('cat /tmp/rclone-args /tmp/rclone-env 2>&1')))
    asked = pc.run('cat /tmp/rclone-args')
    environment = pc.run('cat /tmp/rclone-env')
    check('with its user and its password kept out of the words', 'RCLONE_CONFIG_LEMNISNET_HOST=nas' in environment
          and 'RCLONE_CONFIG_LEMNISNET_USER=' in environment and 'RCLONE_CONFIG_LEMNISNET_PASS=hidden-pass' in environment
          and 'pw' not in asked.replace('LEMNISNET', ''), (asked, environment))
    pc.shot('files-server')
    check('and what is on it is seen', 'Remote Folder' in pc.run('ls /run/user/1000/lemnis-net/sftp-nas-share'), pc.run('ls /run/user/1000/lemnis-net'))
    press('lemnis-files', 119, 12 + 17 * 5 + 16)
    check('and let go of from the side', bool(until(lambda: '-u' in pc.run('cat /tmp/fuse-args 2>&1'), 6)), pc.run('cat /tmp/fuse-args 2>&1'))
    time.sleep(0.5)
    press('lemnis-files', 30, 12 + 17 * 2)
    time.sleep(0.4)
    pc.keys('ctrl', 'l')
    pc.keys('ctrl', 'a')
    pc.run(f'printf /home/tester/Work | ' + way.replace('timeout 3 ', '') + 'wl-copy >/dev/null 2>&1')
    time.sleep(0.3)
    pc.keys('ctrl', 'v')
    pc.keys('ret')
    time.sleep(0.5)
    # A script from the scripts folder is run on what is chosen, in the folder.
    pc.run("mkdir -p ~/.local/share/lemnis/scripts; printf '#!/bin/sh\\necho \"$PWD $1\" > /tmp/script-ran\\n' > ~/.local/share/lemnis/scripts/Tell; chmod +x ~/.local/share/lemnis/scripts/Tell; rm -f /tmp/script-ran")
    time.sleep(0.5)
    listed = sorted((n for n in pc.run('ls -1p ~/Work').split('\n') if n), key=lambda n: (not n.endswith('/'), n.lower()))
    two = [n.rstrip('/') for n in listed].index('two.txt')
    press('lemnis-files', 160, row(two))
    right('lemnis-files', 160, row(two))
    item('lemnis-files', row(two), 2, 14)
    time.sleep(0.4)
    item('lemnis-files', row(two), 0, 2)
    check('a script is run on what is chosen', bool(until(lambda: 'Work' in pc.run('cat /tmp/script-ran 2>&1') and 'two.txt' in pc.run('cat /tmp/script-ran 2>&1'), 5)),
          pc.run('cat /tmp/script-ran 2>&1'))
    pc.run('rm -rf ~/.local/share/lemnis/scripts')
    pc.run('rm -f "/home/tester/Work/two (2).txt"; mkdir -p ~/Work/Inner/deep; echo needle > ~/Work/Inner/deep/spotme.txt')
    for k in 'spotme':
        pc.keys(k)
    time.sleep(2)
    pc.shot('files-search-deep')
    pc.keys('ret')
    titled = lambda: next((w for w in pc.state()['windows'] if 'spotme' in (w['title'] or '')), None)
    check('found in a folder inside, and opened', bool(until(titled, 10)), ([w['title'] for w in pc.state()['windows']], pc.run('tail -5 /tmp/app.log')))
    pc.run('pkill -f gnome-text-editor')
    until(lambda: not titled(), 5)
    time.sleep(0.5)
    pc.keys('esc')
    time.sleep(0.3)
    pc.keys('a')
    time.sleep(0.4)
    pc.shot('files-search')
    pc.keys('ret')
    check('a picture opens', bool(until(lambda: window('lemnis-pictures'), 10)), pc.run('cat /tmp/app.log'))
    pc.rested()
    time.sleep(0.6)
    pc.shot('pictures')
    pc.keys('right')
    time.sleep(0.5)
    check('and the next one', window('lemnis-pictures')['title'] == 'b.png', window('lemnis-pictures')['title'])
    pc.keys('1')
    pc.keys('r')
    to('lemnis-pictures', 200, 150)
    for _ in range(4):
        pc.click('wheel-up')
    time.sleep(0.4)
    pc.shot('pictures-near')
    # Large ones, one after the other.
    Image.effect_noise((6000, 4000), 60).convert('RGB').save(large := io.BytesIO(), 'JPEG', quality=70)
    (OUT / 'share/large.jpg').write_bytes(large.getvalue())
    pc.run('mkdir ~/Large; cp /opt/lemnis/large.jpg ~/Large/a.jpg; cp ~/Large/a.jpg ~/Large/b.jpg; pkill lemnis-own')
    (OUT / 'share/large.jpg').unlink()
    until(lambda: not pc.state()['windows'])
    used = lambda what: int(pc.run(f"grep {what} /proc/$(pgrep -x lemnis-own | head -1)/status").split()[1]) // 1024
    pc.start('env', 'PATH=$HOME/own:$PATH', 'lemnis-own', 'pictures', '/home/tester/Large/a.jpg')
    until(lambda: window('lemnis-pictures'), 10)
    time.sleep(3)
    one = used('VmRSS')
    pc.events({'type': 'key', 'data': {'down': True, 'key': {'type': 'qcode', 'data': 'right'}}})
    time.sleep(3)
    pc.events({'type': 'key', 'data': {'down': False, 'key': {'type': 'qcode', 'data': 'right'}}})
    time.sleep(3)
    check('large pictures, gone through fast, do not fill the memory', used('VmHWM') < 700,
          f"one {one} MB, after {used('VmRSS')} MB, at most {used('VmHWM')} MB")
    ticks = lambda: sum(map(int, pc.run("cat /proc/$(pgrep -x lemnis-own | head -1)/stat | cut -d' ' -f14,15").split()))
    t = ticks()
    time.sleep(5)
    check('left alone, they do next to nothing', ticks() - t < 5, ticks() - t)
    print('memory:', pc.run("grep -h Pss_Anon /proc/$(pgrep -x lemnis)/smaps_rollup; for p in $(pgrep lemnis-own); do tr '\\0' ' ' < /proc/$p/cmdline; grep -h Rss /proc/$p/smaps_rollup; done"))


def tell(*arguments, **more):
    """An app's notice; the number it is given."""
    name, title, body, actions, hints, time_, old = (
        more.get(k, d) for k, d in (('app', 'Messages'), ('title', 'Hello'), ('body', ''), ('actions', '[]'),
                                    ('hints', '{}'), ('time', -1), ('old', 0)))
    q = lambda t: "'" + t + "'"
    out = pc.run(BUS + 'gdbus call --session --dest org.freedesktop.Notifications --object-path '
                 '/org/freedesktop/Notifications --method org.freedesktop.Notifications.Notify '
                 f'"{q(name)}" {old} "{q("")}" "{q(title)}" "{q(body)}" "{actions}" "{hints}" -- {time_}')
    found = re.search(r'uint32 (\d+)', out)
    return int(found[1]) if found else out


def keys():
    """The sound, pictures of the screen, and what apps have to say."""
    until(pc.state, 30)
    until(lambda: pc.state()['dock']['apps'], 10)

    # ---- the sound: a wpctl that only remembers ----
    put(FAKE_SOUND, '/usr/local/bin/wpctl', 755)
    level = lambda: pc.state()['level']
    pc.keys('volumeup')
    l = until(level, 3)
    check('the key turns the sound up', bool(l) and near(l['value'], 0.45, 0.001) and not l['off'], l)
    pc.shot('level')
    asked = pc.run('cat /tmp/wpctl')
    check('but never above its full', '-l 1.0' in asked and 'SINK' in asked, asked)
    pc.keys('audiomute')
    time.sleep(0.3)
    check('another silences it', (level() or {}).get('off') is True, level())
    pc.shot('level-off')
    down = lambda on: pc.events({'type': 'key', 'data': {'down': on, 'key': {'type': 'qcode', 'data': 'volumedown'}}})
    before = float(pc.run('cat /tmp/volume'))
    down(True)
    time.sleep(1)
    down(False)
    time.sleep(0.3)
    held = float(pc.run('cat /tmp/volume'))
    time.sleep(0.5)
    check('held, it goes on, and stops when let go', before - held >= 15 and float(pc.run('cat /tmp/volume')) == held, (before, held))
    check('the sign goes away', bool(until(lambda: level() is None, 4)))

    # ---- pictures ----
    folder = '~/Pictures/Screenshots'
    files = lambda: [f for f in pc.run(f'ls {folder} 2>/dev/null').splitlines() if f]

    def fetch(name):
        """The picture as Lemnis kept it."""
        data = pc.run(f'base64 -w0 "$HOME/Pictures/Screenshots/{name}"; echo')
        return Image.open(io.BytesIO(base64.b64decode(data))).convert('RGB')

    pc.start('foot')
    until(lambda: pc.state()['windows'], 15)
    pc.rested()
    pc.to(40, 300)
    time.sleep(1.2)
    pc.keys('print')
    until(files, 8)
    time.sleep(0.5)
    names = files()
    check('a picture of the screen is kept', len(names) == 1 and bool(re.fullmatch(r'Screenshot \d{4}-\d\d-\d\d \d\d-\d\d-\d\d\.png', names[0])), names)
    s = pc.state()
    said = s['notices']
    check('and said to be', len(said) == 1 and said[0]['title'] == 'Screenshot saved', said)
    pc.shot('taken')
    own = fetch(names[0])
    pc.to(*said[0]['close'])
    pc.click()
    time.sleep(0.3)
    check('its × puts that away', pc.state()['notices'] == [])
    pc.to(40, 300)
    time.sleep(0.3)
    real = picture('real')
    # The pointer is on the screen, not in the picture, and nothing else.
    apart = [(x, y) for x, y in itertools.product(range(0, 1600, 3), range(0, 880, 3))
             if max(abs(a - b) for a, b in zip(own.getpixel((x, y)), real.getpixel((x, y)))) > 8]
    outside = [p for p in apart if not (36 <= p[0] <= 70 and 296 <= p[1] <= 335)]
    check('it is what is on the screen, the right way up, without the pointer',
          own.size == (1600, 900) and len(outside) < 60 and own.getpixel((40, 300)) != (0, 0, 0), (own.size, len(apart), outside[:4]))

    pc.run("root:printf '#!/bin/sh\\necho \\\"$1\\\" > /tmp/opened\\n' > /usr/local/bin/xdg-open; chmod 755 /usr/local/bin/xdg-open")
    w = pc.state()['windows'][0]
    c = pc.state()['camera']
    pc.keys('alt', 'print')
    until(lambda: len(files()) == 2, 8)
    time.sleep(0.4)
    part = fetch(files()[-1])
    check('Alt: only the window in use', near(part.size[0], w['width'], 2) and near(part.size[1], w['height'], 2), (part.size, w))

    whole = part
    far = {'x': w['x'] + 200, 'y': w['y'] - 300}
    pc.ask(f"fly {far['x']} {far['y']} 0.5")
    pc.rested()
    count = len(files())
    pc.keys('alt', 'print')
    until(lambda: len(files()) > count, 8)
    time.sleep(0.4)
    part = fetch(files()[-1])
    check('as big as it is, also far away and half out of view', part.size == whole.size and alike(part, whole) < 0.01,
          (part.size, whole.size))
    pc.run(f'rm "$HOME/Pictures/Screenshots/{files()[-1]}"')
    pc.ask(f"fly {c['x']} {c['y']} 1")
    pc.rested()
    pc.keys('alt', 'print')
    until(lambda: len(files()) > count, 8)
    time.sleep(0.4)
    pc.run(f'rm "$HOME/Pictures/Screenshots/{files()[0]}"')
    pc.to(*pc.state()['notices'][0]['at'])
    pc.click()
    time.sleep(0.5)
    opened = pc.run('cat /tmp/opened').strip().strip('"')
    check('a press on what is said opens the picture', opened.endswith('/Pictures/Screenshots/' + files()[-1]), opened)
    pc.to(40, 300)
    pc.keys('shift', 'print')
    time.sleep(0.3)
    check('Shift: the part is chosen first', pc.state()['picking'])
    pc.keys('esc')
    time.sleep(0.2)
    check('or not, after all', not pc.state()['picking'] and len(files()) == 2)
    pc.keys('shift', 'print')
    time.sleep(0.2)
    pc.to(300, 200)
    pc.button(True)
    for i in range(1, 11):
        pc.to(300 + 40 * i, 200 + 25 * i)
    time.sleep(0.2)
    pc.shot('picking')
    pc.button(False)
    until(lambda: len(files()) == 3, 8)
    time.sleep(0.4)
    part = fetch(files()[-1])
    check('what is drawn around is taken', part.size == (400, 250), part.size)
    check('and nothing was dragged by it', pc.state()['camera'] == c and not pc.state()['picking'])
    plain = real.crop((300, 200, 700, 450))
    check('without the shade and the line', alike(part, plain) < 0.02, f'{alike(part, plain):.1%}')

    # ---- what was copied, in an app ----
    look = ("import Gtk from 'gi://Gtk?version=4.0';import Gdk from 'gi://Gdk';import GLib from 'gi://GLib';"
            "Gtk.init();const w=new Gtk.Window();w.present();GLib.timeout_add(0,1500,()=>{const c=w.get_clipboard();"
            "c.read_texture_async(null,(o,r)=>{try{const t=c.read_texture_finish(r);print('COPIED',t.width,t.height)}"
            "catch(e){print('NOT',e.message)}loop.quit()});return false});const loop=new GLib.MainLoop(null,false);loop.run();")
    pc.run('echo ' + base64.b64encode(look.encode()).decode() + ' | base64 -d > /tmp/look.js')
    pc.start('gjs', '-m', '/tmp/look.js')
    got = until(lambda: next((l for l in pc.run('cat /tmp/app.log').splitlines() if l.startswith(('COPIED', 'NOT'))), None), 20)
    check('and an app can paste it', got == 'COPIED 400 250', got)
    time.sleep(1)

    # ---- what apps say ----
    notices = lambda: pc.state()['notices']
    for n in notices():
        pc.to(*n['close'])
        pc.click()
        time.sleep(0.1)
    pc.to(40, 300)
    pc.run(BUS + 'setsid gdbus monitor --session --dest org.freedesktop.Notifications > /tmp/heard 2>&1 &')
    time.sleep(0.5)
    heard = lambda: pc.run('cat /tmp/heard')
    pc.run('true')
    one = tell(title='Dinner at eight?', body='The table is kept until a quarter past. Will you come, or shall I ask the others first?',
               actions="['default', 'Open', 'yes', 'Yes', 'no', 'No']")
    n = until(notices, 3)
    check('an app can say something', isinstance(one, int) and bool(n) and n[0]['id'] == one and n[0]['title'] == 'Dinner at eight?', (one, n))
    check('with buttons', bool(n) and len(n[0]['buttons']) == 2, n)
    two = tell(app='foot', title='Say it again, İğdır', body='a <b>b</b>\\nnext line', hints="{'urgency': <byte 2>, 'x': <(1, 'a', [<2>])>}", time=0)
    time.sleep(0.3)
    n = notices()
    check('the newest is above the others', [x['id'] for x in n] == [two, one] and n[0]['urgent'], n)
    pc.shot('notices')
    again = tell(title='Dinner at nine!', old=one)
    n = notices()
    check('it can be said anew in its place', again == one and [x['title'] for x in n] == ['Say it again, İğdır', 'Dinner at nine!'], n)
    tell(title='Dinner?', body='x', old=one, actions="['yes', 'Yes', 'no', 'No']")
    pc.to(*notices()[1]['buttons'][1])
    time.sleep(0.2)
    pc.shot('notices-over')
    pc.click()
    time.sleep(0.4)
    h = heard()
    check('a press on a button is told to the app', f"ActionInvoked (uint32 {one}, 'no')" in h and f'NotificationClosed (uint32 {one}, uint32 2)' in h, h[-400:])
    s = pc.state()
    check('and is nobody else\'s', [x['id'] for x in s['notices']] == [two] and s['camera'] == c)
    pc.ask(f"fly {c['x'] + 3000} {c['y']} 1")
    pc.rested()
    pc.to(*notices()[0]['at'])
    pc.click()
    pc.rested()
    s = pc.state()
    check('a press on the card goes to the app', s['notices'] == [] and abs(s['camera']['x'] - c['x']) < 1600, (s['camera'], c))
    pc.to(40, 300)
    three = tell(title='Soon gone', time=2000)
    check('one goes by itself when its time is over', bool(until(lambda: not notices(), 5)) and f'(uint32 {three}, uint32 1)' in heard())
    four = tell(title='Read slowly', time=2000)
    pc.to(*notices()[0]['at'])
    time.sleep(3)
    check('but not under the pointer', len(notices()) == 1)
    pc.run(BUS + 'gdbus call --session --dest org.freedesktop.Notifications --object-path /org/freedesktop/Notifications '
           f'--method org.freedesktop.Notifications.CloseNotification {four}')
    time.sleep(0.3)
    check('an app can take it back', notices() == [] and f'(uint32 {four}, uint32 3)' in heard())
    info = pc.run(BUS + 'gdbus call --session --dest org.freedesktop.Notifications --object-path /org/freedesktop/Notifications --method org.freedesktop.Notifications.GetServerInformation')
    check('it says who it is', "'Lemnis'" in info and "'1.2'" in info, info)
    wrong = pc.run(BUS + 'busctl --user call org.freedesktop.Notifications /org/freedesktop/Notifications org.freedesktop.Notifications Notify su a 1; '
                   'busctl --user call org.freedesktop.Notifications /org/freedesktop/Notifications org.freedesktop.Notifications Dance')
    check('what is wrong is refused', wrong.count('Not understood') == 1 and wrong.count('no such method') == 1, wrong)
    pc.to(40, 300)
    for i in range(40):
        tell(title=f'Number {i}', body='one two three ' * 100)
    n = notices()
    check('however many they are, they fit', 1 < len(n) <= 4 and n[0]['title'] == 'Number 39', [x['title'] for x in n])
    pc.shot('many')

    # ---- while a window has the whole screen ----
    pc.run(BUS + 'for i in $(seq 1 60); do gdbus call --session --dest org.freedesktop.Notifications --object-path '
           '/org/freedesktop/Notifications --method org.freedesktop.Notifications.CloseNotification $i; done > /dev/null')
    until(lambda: not notices(), 5)
    pc.start('foot', '--fullscreen')
    until(lambda: not pc.state()['dock']['shown'], 15)
    pc.rested()
    tell(title='Later', time=2000)
    urgent = tell(title='Now', hints="{'urgency': <byte 2>}")
    time.sleep(2.6)
    check('over a film only what is urgent', [x['title'] for x in notices()] == ['Now'], notices())
    pc.keys('meta_l', 'q')
    until(lambda: pc.state()['dock']['shown'], 5)
    time.sleep(0.3)
    check('the rest waits until it is over', [x['title'] for x in notices()] == ['Now', 'Later'], notices())
    # Not to be disturbed: only what is urgent is shown, the rest is kept in the bell.
    for n in notices():
        pc.run(BUS + f'gdbus call --session --dest org.freedesktop.Notifications --object-path /org/freedesktop/Notifications --method org.freedesktop.Notifications.CloseNotification {n["id"]} > /dev/null')
    until(lambda: not notices(), 5)
    pc.run("echo 'do-not-disturb = yes' >> ~/.config/lemnis/settings")
    time.sleep(0.8)
    tell(title='Quiet', time=5000)
    urgent = tell(title='Loud', hints="{'urgency': <byte 2>}")
    time.sleep(0.8)
    check('not to be disturbed, only what is urgent is shown', [x['title'] for x in notices()] == ['Loud'], notices())
    pc.run("sed -i '/^do-not-disturb/d' ~/.config/lemnis/settings")
    time.sleep(0.8)
    check('and all of it again when it is over', 'Quiet' in [x['title'] for x in notices()], notices())

    for name in pc.ask('theme'):
        pc.ask(f'theme {name}')
        tell(title='Merhaba dünya', body='A few words more, and 今日は', old=urgent, actions="['yes', 'Yes', 'no', 'No']")
        pc.keys('volumeup')
        time.sleep(0.4)
        pc.shot('notice-' + name.replace(' ', '-'))
    log = pc.run('cat /tmp/lemnis.log')
    bad = [l for l in log.splitlines() if any(b in l for b in ('ERROR', 'panicked', 'not drawn', 'cannot notify'))]
    check('no errors', not bad, ' | '.join(bad[:4]))


def lock():
    """The lock screen: what is seen, what is heard, and the way back."""
    until(pc.state, 30)
    locked = lambda: pc.state()['locked']
    pc.run("root:echo 'tester:kaş7' | chpasswd")
    pc.start('foot', 'bash', '-c', '"cat > /tmp/heard-keys"')
    until(lambda: pc.state()['windows'], 15)
    pc.rested()
    pc.to(700, 400)
    pc.click()
    pc.keys('a')
    pc.keys('ret')
    time.sleep(0.5)
    check('the app hears the keyboard', pc.run('cat /tmp/heard-keys') == 'a\n')
    before = picture('lock-before')

    # Locked with a menu-like thing open, a button down, and a window being moved.
    pc.keys('meta_l')
    until(lambda: pc.state()['shelf'], 3)
    pc.ask('lock')
    time.sleep(0.5)
    check('it is locked, whatever was open', bool(locked()) and pc.state()['shelf'] is None)
    dark = picture('locked')
    inside = pc.state()['windows'][0]
    bare = dark.crop((460, 180, 560, 300))
    check('nothing of the canvas is seen', alike(before, dark) > 0.1 and
          sorted(bare.getcolors(10000))[-1][0] > 0.85 * bare.size[0] * bare.size[1], len(bare.getcolors(10000)))
    tell(title='A secret', body='nobody should read')
    pc.start('foot', '-T', 'Later')
    until(lambda: len(pc.state()['windows']) == 2, 10)
    time.sleep(0.5)
    still = picture('locked-still')
    clock = lambda i: i.crop((0, 0, 1600, 300))
    camera = pc.state()['camera']
    check('nor of what comes meanwhile', alike(clock(dark), clock(still)) == 0 and alike(dark, still) < 0.01)
    for keys in (('b',), ('ret',), ('meta_l',), ('meta_l', 'ret'), ('meta_l', 'q'), ('meta_l', 'a'), ('ctrl', 'alt', 'backspace'),
                 ('print',), ('shift', 'print'), ('meta_l', 't'), ('alt', 'f4'), ('ctrl', 'c')):
        pc.keys(*keys)
        time.sleep(0.1)
    pc.drag((700, 400), (900, 500))
    pc.click('right')
    time.sleep(3)
    s = pc.state()
    check('no key and no button does anything', bool(s['locked']) and len(s['windows']) == 2 and s['shelf'] is None
          and not s['picking'] and s['theme'] == 'Lemnis' and s['camera'] == camera
          and pc.run('cat /tmp/heard-keys') == 'a\n' and not pc.run('ls ~/Pictures/Screenshots 2>/dev/null'), s)
    check('a wrong password is said to be wrong', bool(s['locked']) and s['locked']['about'] != '', s['locked'])
    pc.shot('locked-wrong')
    plain = picture('caps-off')
    pc.keys('caps_lock')
    time.sleep(0.3)
    check('Caps Lock is told', alike(plain, picture('caps-on')) > 0.0005)
    pc.keys('caps_lock')
    pc.keys('esc')
    for k in ('k', 'a', '7'):
        pc.keys(k)
    pc.shot('locked-typed')
    pc.keys('ret')
    time.sleep(0.2)
    asked = pc.run('cat /tmp/lemnis.log; ls /proc/$(pgrep -x lemnis)/fd | wc -l')
    time.sleep(3)
    check('nor does one nearly right open it', bool(locked()))
    check('what was typed is not written anywhere', 'ka7' not in asked)
    pc.run("root:echo 'tester:ka7' | chpasswd")
    for k in ('k', 'a', 'x', 'backspace', '7', 'kp_enter'):
        pc.keys(k)
    check('the right one does', bool(until(lambda: locked() is None, 5)))
    s = pc.rested()
    check('and all is as it was, with what came since', len(s['windows']) == 2 and len(s['notices']) == 1)
    later = next(w for w in s['windows'] if w['title'] == 'Later')
    check('that came is in use', later['focused'])
    pc.to(int(inside['x'] - s['camera']['x']) + 300, int(inside['y'] - s['camera']['y']) + 200)
    pc.click()
    pc.rested()
    pc.keys('b')
    pc.keys('ret')
    time.sleep(0.4)
    check('and apps hear the keyboard again', pc.run('cat /tmp/heard-keys') == 'a\nb\n', pc.run('cat /tmp/heard-keys'))
    s = pc.rested()
    pc.shot('unlocked')

    # A press held while it locks, and by the system.
    pc.to(int(inside['x'] - s['camera']['x']) + 300, int(inside['y'] - s['camera']['y']) + 10)
    pc.button(True)
    pc.run('root:loginctl lock-sessions')
    check('the system can lock it', bool(until(locked, 5)))
    at = pc.state()['windows']
    pc.by(300, 100)
    pc.button(False)
    check('and what was held is let go', [(w['x'], w['y']) for w in pc.state()['windows']] == [(w['x'], w['y']) for w in at])
    # Another user of the computer, who says it is the system that speaks.
    pc.run('root:useradd -m other 2>/dev/null')
    put(FORGED, '/tmp/forged.js')
    session = pc.run("busctl call org.freedesktop.login1 /org/freedesktop/login1 org.freedesktop.login1.Manager ListSessions -j"
                     " | tr ',' '\\n' | grep -o '/org/freedesktop/login1/session/[^\\\"]*'").split()
    lemnis = pc.run("busctl list --no-pager | grep ' lemnis ' | grep -o '^:[0-9.]*'").split()
    told_ = ''
    for name in lemnis:
        for path in session:
            told_ += pc.run(f'root:runuser -u other -- gjs -m /tmp/forged.js {name} {path} Unlock 2>&1')
    time.sleep(1)
    check('but nobody who only says to be the system', bool(lemnis) and bool(session) and 'sent' in told_ and bool(locked()), (lemnis, session, told_))
    pc.run('root:loginctl unlock-sessions')
    check('and open it', bool(until(lambda: locked() is None, 5)))
    for name in lemnis:
        for path in session:
            pc.run(f'root:runuser -u other -- gjs -m /tmp/forged.js {name} {path} Lock 2>&1')
    time.sleep(1)
    check('nor can they lock it', locked() is None)
    pc.keys('meta_l', 'l')
    check('Super+L locks', bool(until(locked, 3)))
    pc.run("root:passwd -d tester")
    pc.keys('ret')
    check('without a password, Enter is enough', bool(until(lambda: locked() is None, 5)))
    open_files = lambda: int(pc.run('ls /proc/$(pgrep -x lemnis)/fd | wc -l'))
    files = open_files()
    for name in pc.ask('theme'):
        pc.ask(f'theme {name}')
        pc.ask('lock')
        pc.keys('a')
        time.sleep(0.3)
        pc.shot('lock-' + name.replace(' ', '-'))
        pc.run('root:loginctl unlock-sessions')
        until(lambda: locked() is None, 5)
    pc.ask('theme Lemnis')
    check('locking leaves nothing behind', open_files() <= files, (files, open_files()))

    # Before it sleeps.
    check('the computer waits for it before it sleeps', 'Lemnis' in pc.run('systemd-inhibit --list 2>&1'))
    pc.ask('show-all')
    pc.rested()
    open_ = picture('sleep-before')
    no_errors()
    # Twice: the second time it waits only if it asked to again.
    pc.run('root:(sleep 0.5; systemctl suspend; sleep 14; systemctl suspend) > /dev/null 2>&1 &')
    # Keys pressed as it goes to sleep are not kept for the password.
    def typing():
        pc.keys('x')
        return pc.qmp('query-status')['status'] == 'suspended'
    asleep = until(typing, 15)
    if asleep:
        time.sleep(1)
        pc.qmp('system_wakeup')
    # The bridge does not survive this sleep: from here on by what is seen.
    seen = []
    for i in range(12):
        seen.append(picture(f'sleep-{i}'))
        time.sleep(0.25)
    far = [alike(open_, p) for p in seen]
    check('it sleeps, and wakes locked, with not one look at the canvas', bool(asleep) and min(far) > 0.05, [f'{f:.0%}' for f in far])
    time.sleep(3)
    pc.keys('ret')
    time.sleep(2)
    # Where nothing that was told comes or goes, nor the dock.
    windows = lambda p: p.crop((0, 140, 1600, 780))
    changed = alike(windows(open_), windows(picture('sleep-after')))
    check('and opens as before', changed < 0.01, f'{changed:.1%}')
    asleep = until(lambda: pc.qmp('query-status')['status'] == 'suspended', 25)
    if asleep:
        time.sleep(1)
        pc.qmp('system_wakeup')
    far = []
    for i in range(8):
        far.append(alike(open_, picture(f'sleep-again-{i}')))
        time.sleep(0.25)
    check('the next time too', bool(asleep) and min(far) > 0.05, [f'{f:.0%}' for f in far])


FORGED = """
import Gio from 'gi://Gio'; import System from 'system';
const [name, path, member] = ARGV, bus = Gio.bus_get_sync(Gio.BusType.SYSTEM, null);
bus.emit_signal(name, path, 'org.freedesktop.login1.Session', member, null);
bus.flush_sync(null); print('sent');
"""
NETWORK = """
import Gio from 'gi://Gio'; import GLib from 'gi://GLib';
const xml = `<node><interface name="org.freedesktop.NetworkManager"><property name="PrimaryConnectionType" type="s" access="read"/>
<property name="PrimaryConnection" type="o" access="read"/></interface>
<interface name="org.freedesktop.NetworkManager.Connection.Active"><property name="Id" type="s" access="read"/></interface></node>`;
const info = Gio.DBusNodeInfo.new_for_xml(xml), read = () => GLib.file_get_contents('/tmp/net')[1];
const kind = () => new TextDecoder().decode(read()).trim();
const bus = Gio.bus_get_sync(Gio.BusType.SYSTEM, null);
const get = (b, s, p, i, name) => name === 'Id' ? new GLib.Variant('s', 'Ev Ağı') : name === 'PrimaryConnection'
    ? new GLib.Variant('o', '/active') : new GLib.Variant('s', kind());
bus.register_object('/org/freedesktop/NetworkManager', info.interfaces[0], null, get, null);
bus.register_object('/active', info.interfaces[1], null, get, null);
Gio.bus_own_name_on_connection(bus, 'org.freedesktop.NetworkManager', 0, null, null);
let last = kind();
GLib.timeout_add(0, 200, () => { if (kind() !== last) { last = kind();
    bus.emit_signal(null, '/org/freedesktop/NetworkManager', 'org.freedesktop.DBus.Properties', 'PropertiesChanged',
        new GLib.Variant('(sa{sv}as)', ['org.freedesktop.NetworkManager', {PrimaryConnectionType: new GLib.Variant('s', last)}, []])); }
    return true; });
new GLib.MainLoop(null, false).run();
"""
POLICY = """<!DOCTYPE busconfig PUBLIC "-//freedesktop//DTD D-Bus Bus Configuration 1.0//EN" "http://www.freedesktop.org/standards/dbus/1.0/busconfig.dtd">
<busconfig><policy user="root"><allow own="org.freedesktop.NetworkManager"/></policy>
<policy context="default"><allow send_destination="org.freedesktop.NetworkManager"/></policy></busconfig>"""


def put(text, path, mode=644):
    pc.run(f'root:echo {base64.b64encode(text.encode()).decode()} | base64 -d > {path}; chmod {mode} {path}')


def signs():
    """What the dock says beside the clock."""
    until(pc.state, 30)
    until(lambda: pc.state()['dock']['apps'], 10)
    signs = lambda: {k: v for k, v in pc.state()['dock']['signs'].items() if k != 'computer'}
    check('what is not there has no sign', signs() == {}, signs())
    put(FAKE_SOUND, '/usr/local/bin/wpctl', 755)
    put(NETWORK, '/tmp/network.js')
    put(POLICY, '/etc/dbus-1/system.d/network.conf')
    pc.run('root:echo 802-11-wireless > /tmp/net; systemctl reload dbus-broker; sleep 1; setsid gjs -m /tmp/network.js > /tmp/network.log 2>&1 &')
    until(lambda: 'NetworkManager' in pc.run('busctl list'), 10)
    # Lemnis, from its start.
    pc.run('root:pkill -KILL -t tty1')
    time.sleep(2)
    until(lambda: pc.state()['dock']['apps'], 30)
    s = until(lambda: len(signs()) == 2 and signs(), 5)
    check('the sound and the network have theirs', bool(s) and s['sound']['says'] == 'Sound: 40%' and s['network']['says'] == 'Wi-Fi: Ev Ağı', signs())
    pc.run('root:echo 802-3-ethernet > /tmp/net')
    check('another network is seen at once', bool(until(lambda: signs()['network']['says'] == 'Ev Ağı', 4)), signs())
    pc.shot('signs-wired')
    pc.run('root:echo > /tmp/net')
    check('and none', bool(until(lambda: signs()['network']['says'] == 'No network', 4)), signs())
    pc.run('root:echo 802-11-wireless > /tmp/net')
    pc.to(*signs()['sound']['at'])
    pc.click()
    check('a press silences', bool(until(lambda: signs()['sound']['says'] == 'Sound: off', 3)), signs())
    pc.click()
    until(lambda: signs()['sound']['says'] == 'Sound: 40%', 3)
    for _ in range(2):
        pc.button(True, 'wheel-up')
        pc.button(False, 'wheel-up')
    check('the wheel turns it up', bool(until(lambda: signs()['sound']['says'] == 'Sound: 50%', 3)), signs())
    pc.run('echo 20 > /tmp/volume')
    pc.to(40, 300)
    time.sleep(0.3)
    pc.to(*signs()['network']['at'])
    check('what another changed is seen by one who looks', bool(until(lambda: signs()['sound']['says'] == 'Sound: 20%', 3)), signs())
    time.sleep(0.3)
    pc.shot('signs')
    pc.to(40, 300)
    notices = lambda: [n['title'] for n in pc.state()['notices']]
    for i in range(6):
        tell(title=f'Missed {i}', time=1, actions="['yes', 'Yes']")
    tell(title='Not worth it', time=1, hints="{'transient': <true>}")
    check('what nobody saw has a bell', bool(until(lambda: not notices() and 'missed' in signs(), 20)) and
          signs()['missed']['says'] == '6 notifications missed', signs())
    pc.shot('signs-missed')
    pc.to(*signs()['missed']['at'])
    pc.click()
    time.sleep(0.3)
    n = notices()
    check('a press shows them', n == ['Missed 5', 'Missed 4', 'Missed 3', 'Missed 2'] and not pc.state()['notices'][0]['buttons'], n)
    pc.shot('missed')
    pc.to(*pc.state()['notices'][0]['at'])
    for _ in range(2):
        pc.button(True, 'wheel-down')
        pc.button(False, 'wheel-down')
    time.sleep(0.2)
    check('the wheel, the older ones', notices()[-1] == 'Missed 0', notices())
    pc.to(*pc.state()['notices'][0]['close'])
    pc.click()
    time.sleep(0.2)
    check('each can be put away', signs()['missed']['says'] == '5 notifications missed', signs())
    pc.to(*signs()['missed']['at'])
    pc.click()
    time.sleep(0.2)
    check('another press hides them', notices() == [] and signs()['missed']['says'] == '5 notifications missed', signs())
    pc.click('right')
    time.sleep(0.2)
    check('the right button forgets them', 'missed' not in signs(), signs())
    for name in pc.ask('theme'):
        pc.ask(f'theme {name}')
        tell(title='x', time=1)
        until(lambda: 'missed' in signs(), 5)
        time.sleep(0.2)
        pc.shot('signs-' + name.replace(' ', '-'))
    no_errors()


def no_errors():
    log = pc.run('cat /tmp/lemnis.log')
    bad = [l for l in log.splitlines() if any(b in l for b in ('ERROR', 'panicked', 'not drawn', 'cannot notify', 'not listened'))]
    check('no errors', not bad, ' | '.join(bad[:4]))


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
    # It answers a moment before it is seen.
    time.sleep(2)
    here = picture('running')
    pc.run('pkill -KILL -x lemnis')
    time.sleep(2)
    check('killed, it leaves the text terminal', alike(here, picture('killed')) > 0.002
          and 'lemnis ended: 137' in pc.run('cat /tmp/lemnis.log'))
    for k in ('t', 'o', 'u', 'c', 'h', 'spc', 'x', 'ret'):
        pc.keys(k)
    time.sleep(0.5)
    check('where one can write', pc.run('ls ~/x 2>&1').strip().endswith('/x') and 'No such' not in pc.run('ls ~/x 2>&1'))


def chooser():
    """Other apps open and save with our files, and show theirs in them."""
    until(pc.state, 30)
    session = '$(basename $(ls -t $XDG_RUNTIME_DIR/*.lemnis | head -1) .lemnis)'
    for name in ('lemnis.portal', 'lemnis-portals.conf', 'org.freedesktop.impl.portal.desktop.lemnis.service'):
        text = open(f'session/{name}').read().replace('/usr/bin/lemnis-own', '/home/tester/own/lemnis-own')
        text = '\n'.join(l for l in text.split('\n') if not l.startswith('SystemdService'))
        to = {'lemnis.portal': '/usr/share/xdg-desktop-portal/portals', 'lemnis-portals.conf': '/usr/share/xdg-desktop-portal'}
        put(text, f"{to.get(name, '/usr/share/dbus-1/services')}/{name}")
    # Without a login screen there is no graphical session to wait for: by hand.
    pc.run(f'systemctl --user set-environment XDG_CURRENT_DESKTOP=Lemnis WAYLAND_DISPLAY={session}')
    pc.run(f'export XDG_CURRENT_DESKTOP=Lemnis WAYLAND_DISPLAY={session}; '
           'setsid /usr/libexec/xdg-desktop-portal -v &> /tmp/portal.log & sleep 1')
    pc.run('mkdir -p ~/Docs; cd ~/Docs; echo a > a.txt; echo b > b.txt; mkdir -p Inner')
    put("""imports.gi.versions.Gtk = '4.0';
const {Gtk, Gio, GLib} = imports.gi;
Gtk.init();
const loop = GLib.MainLoop.new(null, false);
const d = new Gtk.FileDialog({title: 'A thing'});
d.set_initial_folder(Gio.File.new_for_path(GLib.get_home_dir() + '/Docs'));
const done = said => { GLib.file_set_contents('/tmp/chosen', said); loop.quit(); };
const end = f => (o, r) => { try { done(f(r).get_path()); } catch (e) { done('cancelled'); } };
if (ARGV[0] === 'open') d.open(null, null, end(r => d.open_finish(r)));
else { d.set_initial_name(ARGV[1]); d.save(null, null, end(r => d.save_finish(r))); }
loop.run();
""", '/tmp/ask.js')
    chooser = lambda: next((w for w in pc.state()['windows'] if w.get('app') == 'lemnis-chooser'), None)
    said = lambda: pc.run('cat /tmp/chosen 2>/dev/null; echo').strip()

    def ask(*words):
        pc.run('rm -f /tmp/chosen')
        pc.start('gjs', '/tmp/ask.js', *words)
        shown = until(chooser, 20)
        pc.rested()
        time.sleep(0.6)
        return shown

    check('an app asks to open: ours is the window', bool(ask('open')), (pc.state()['windows'], pc.run('cat /tmp/app.log; journalctl --user --no-pager | grep -i lemnis-own | tail -5')))
    pc.shot('chooser-open')
    pc.keys('down')
    pc.keys('down')
    pc.keys('ret')
    check('a file is chosen for it', bool(until(lambda: said() == '/home/tester/Docs/a.txt', 8)), said())
    ask('save', 'new.txt')
    pc.shot('chooser-save')
    pc.keys('ret')
    check('it saves where and as it said', bool(until(lambda: said() == '/home/tester/Docs/new.txt', 8)), said())
    ask('save', 'a.txt')
    pc.keys('ret')
    time.sleep(0.4)
    pc.shot('chooser-replace')
    check('one that is there is not put over at once', chooser() is not None and said() == '', said())
    pc.keys('ret')
    check('but when it is said so', bool(until(lambda: said() == '/home/tester/Docs/a.txt', 8)), said())
    ask('open')
    pc.keys('esc')
    check('Escape says no', bool(until(lambda: said() == 'cancelled', 8)), said())
    pc.run("gdbus call --session --dest org.freedesktop.FileManager1 --object-path /org/freedesktop/FileManager1 "
           "--method org.freedesktop.FileManager1.ShowItems \"['file:///home/tester/Docs/b.txt']\" ''")
    files = lambda: next((w for w in pc.state()['windows'] if w.get('app') == 'lemnis-files'), None)
    check('"Show in folder" opens its folder', bool(until(files, 10)) and files()['title'] == 'Docs', pc.state()['windows'])
    pc.shot('show-in-folder')


def arrange():
    """Windows sized and put in order, the screen's corners, and notes."""
    until(pc.state, 30)
    for title in ('One', 'Two'):
        pc.start('foot', '-T', title)
        until(lambda: any(w['title'] == title for w in pc.state()['windows']), 15)
    window = lambda title: next(w for w in pc.state()['windows'] if w['title'] == title)

    def on(x, y):
        """A place on the canvas, on the screen."""
        c = pc.rested()['camera']
        return ((x - c['x']) * c['zoom'], (y - c['y']) * c['zoom'])

    def bar(title):
        w = window(title)
        return on(w['x'] + w['width'] / 3, w['y'] + w['bar'] / 2)

    c = pc.rested()['camera']
    was = window('Two')
    start = bar('Two')
    pc.drag(start, (start[0] + 37, start[1] + 53))
    pc.rested()
    now = window('Two')
    check('a window let go slides onto the grid', now['x'] % 40 == 0 and now['y'] % 40 == 0, (now['x'], now['y']))

    pc.to(*bar('Two'))
    pc.button(True)
    pc.to(400, 400)
    pc.to(1, 400)
    time.sleep(0.3)
    pc.shot('edge-shown')
    pc.button(False)
    time.sleep(0.8)
    half, c = window('Two'), pc.rested()['camera']
    check('let go at the left edge it takes that half', near(half['width'], 800, 12) and near(half['height'], ROOM, 24)
          and near(half['x'], c['x'], 2) and near(half['y'], c['y'], 2), (half, c))
    start = bar('Two')
    pc.drag(start, (start[0] + 500, start[1] + 100))
    time.sleep(0.8)
    check('and dragged off it has its size again', near(window('Two')['width'], was['width'], 12), (window('Two')['width'], was['width']))

    before = window('Two')['width']
    pc.to(*bar('Two'))
    pc.button(True)
    pc.to(*(a + 20 for a in bar('Two')))
    pc.click('wheel-up')
    time.sleep(0.5)
    pc.button(False)
    time.sleep(0.8)
    check('the wheel makes a held window wider', window('Two')['width'] > before + 40, (before, window('Two')['width']))

    pc.keys('meta_l', '0')
    pc.rested()
    pc.keys('meta_l', 'minus')
    pc.rested()
    pc.drag((10, 10), (1590, 780))
    menu = lambda: pc.state().get('menu')
    check('a box round windows asks what to do with them', bool(until(menu, 5)) and menu()['kind'] == 'Chosen', pc.state().get('menu'))
    pc.shot('chosen')
    row = lambda text: next(r for r in menu()['rows'] if r['text'] == text)
    places = lambda: {t: (window(t)['x'], window(t)['y']) for t in ('One', 'Two')}
    scattered = places()

    def do(text):
        r = row(text)
        pc.to(*r['at'])
        pc.click()
        time.sleep(0.8)

    do('In a row')
    check('in a row, tops in line', window('One')['y'] == window('Two')['y'] and places() != scattered, places())
    pc.drag((10, 10), (1590, 780))
    until(menu, 5)
    do('Undo arrange')
    check('and put back', places() == scattered, (places(), scattered))

    c = pc.rested()['camera']
    pc.ask(f"fly {c['x']} {c['y']} 1")
    s = pc.rested()
    pc.to(800, 450)
    pc.to(0, 0)
    time.sleep(1)
    shown = pc.rested()['camera']
    pc.shot('corner')
    check('the top left corner shows all windows', shown != s['camera'], (s['camera'], shown))
    pc.to(800, 450)
    pc.to(0, 0)
    time.sleep(1)
    check('and again goes back', near(pc.rested()['camera']['zoom'], s['camera']['zoom'], 0.01)
          and near(pc.rested()['camera']['x'], s['camera']['x'], 2), (s['camera'], pc.state()['camera']))
    pc.to(800, 450)

    pc.ask('show-all')
    pc.rested()
    pc.run("sed -i '/^corner-top-right/d' ~/.config/lemnis/settings; echo 'corner-top-right = reveal' >> ~/.config/lemnis/settings")
    time.sleep(1)
    was = places()
    pc.to(1599, 0)
    time.sleep(1)
    pc.rested()
    pc.shot('spread')
    check('spread out, each is moved beside the others', pc.state()['windows'] and places() != was, (was, places()))
    pc.keys('esc')
    time.sleep(0.8)
    check('and put back where it was', places() == was, (was, places()))
    pc.to(800, 450)

    # ---- notes ----
    pc.run('pkill foot; true')
    time.sleep(0.5)
    files = lambda: pc.run('cat ~/.local/share/gnome-canvas/notes/*.json 2>/dev/null; echo')
    pc.start('env', 'PATH=$HOME/own:$PATH', 'lemnis-own', 'notes')
    notes = lambda: [w for w in pc.state()['windows'] if w['app'] == 'lemnis-notes']
    check('the notes open', bool(until(notes, 10)))
    pc.rested()
    w = notes()[0]
    pc.to(*on(w['x'] + 2 * (w['width'] / 2 - 31), w['y'] + w['bar'] + 2 * 17))
    pc.click()
    check('a new note has a window of its own', bool(until(lambda: len(notes()) == 2, 10)), notes())
    time.sleep(1.5)
    pc.rested()
    for k in ('t', 'e', 'a'):
        pc.keys(k)
    pc.keys('ret')
    for k in ('e', 'g', 'g'):
        pc.keys(k)
    check('what is written is kept in its file', bool(until(lambda: '"text":"tea\\negg"' in files(), 5)), files())
    pc.keys('ctrl', 'z')
    check('and taken back', bool(until(lambda: '"text":"tea\\n"' in files(), 5)), files())
    pc.shot('notes')

    # ---- the canvas's page of the settings ----
    pc.run('pkill -f "lemnis-own note"; true')
    time.sleep(0.5)
    pc.start('env', 'PATH=$HOME/own:$PATH', 'lemnis-own', 'settings', 'canvas')
    settings = lambda: next(w for w in pc.state()['windows'] if w['app'] == 'lemnis-settings')
    until(settings, 10)
    pc.rested()
    w = settings()
    # The third switch: the wheel sizes a moved window.
    pc.to(*on(w['x'] + 2 * 220, w['y'] + w['bar'] + 2 * (28 + 2 * 19 + 8)))
    pc.click()
    kept = lambda: pc.run('cat ~/.config/lemnis/settings* 2>/dev/null; echo')
    check('a switch there is kept', bool(until(lambda: 'wheel-size = no' in kept(), 5)), kept())
    pc.shot('canvas-settings')

    # ---- the size a new window opens at ----
    pc.run("printf 'new-height = full\\nsize-rules = half-one quarter half\\n' >> ~/.config/lemnis/settings")
    time.sleep(1)
    for app in ('tall-one', 'half-one'):
        pc.start('foot', '-a', app, '-T', app)
        until(lambda: any(w['title'] == app for w in pc.state()['windows']), 15)
        time.sleep(1)
    pc.rested()
    tall, half = window('tall-one'), window('half-one')
    check('a new window has all the height', near(tall['height'], ROOM - 32, 24), tall)
    check('an app with a size of its own has that', near(half['width'], 392, 16) and near(half['height'], (ROOM - 32) / 2, 24), half)

    # ---- the trash, as a shortcut of the dock asks for it ----
    pc.start('env', 'PATH=$HOME/own:$PATH', 'lemnis-own', 'files', 'trash:///')
    check('the trash opens', bool(until(lambda: any(w['app'] == 'lemnis-files' and w['title'] == 'Trash' for w in pc.state()['windows']), 10)),
          [w['title'] for w in pc.state()['windows']])
    pc.rested()
    pc.shot('trash')
    pc.run('pkill -f "lemnis-own files"; true')
    time.sleep(0.5)

    # ---- the measures in the dock ----
    pc.run("echo 'dock-perf = yes' >> ~/.config/lemnis/settings")
    check('the processor and memory are in the dock', bool(until(lambda: 'perf' in pc.state()['dock']['signs'], 8)), pc.state()['dock']['signs'])

    # ---- folders of apps ----
    pc.run("echo 'app-folders = Tools: foot, lemnis-notes' >> ~/.config/lemnis/settings")
    time.sleep(1)
    pc.keys('meta_l')
    shelf = lambda: pc.state()['shelf']
    until(shelf, 5)
    check('a folder of apps comes first', bool(until(lambda: shelf()['cards'][0]['id'] == 'folder:Tools', 8)), shelf())
    pc.to(*shelf()['cards'][0]['at'])
    pc.click()
    check('a press opens it', bool(until(lambda: sorted(c['id'] for c in shelf()['cards']) == ['foot', 'lemnis-notes'], 5)), shelf())
    pc.shot('folder')
    pc.keys('esc')
    check('and Escape goes back', bool(until(lambda: shelf()['cards'][0]['id'] == 'folder:Tools', 5)), shelf())
    pc.keys('esc')
    time.sleep(0.5)

    # ---- the canvas rains ----
    pc.run('pkill foot; true')
    pc.run("printf '[Rainy]\\nbase = Lemnis dark\\ncanvas = rain\\ndot = #3fdc6a\\n' > ~/.config/lemnis/themes; "
           "sed -i '/^theme /d' ~/.config/lemnis/settings; echo 'theme = Rainy' >> ~/.config/lemnis/settings")
    time.sleep(2)
    first = picture('rain').crop((0, 0, 1600, 700))
    time.sleep(1)
    check('the canvas rains', first.tobytes() != picture('rain').crop((0, 0, 1600, 700)).tobytes())


def tray():
    """An app's sign beside the clock, its list, and the keys for what plays."""
    until(pc.state, 30)
    pc.start('gjs', '-m', '/opt/lemnis/sign.js')
    told = lambda: pc.run('cat /tmp/sign.log 2>/dev/null; echo')
    signs = lambda: pc.state()['dock']['signs']
    check('an app shows its sign beside the clock', bool(until(lambda: 'tray(0)' in signs(), 15)), (signs(), told()))
    sign = signs()['tray(0)']
    check('by its name', sign['says'] == 'Sign app', sign)
    pc.shot('tray')
    pc.to(*sign['at'])
    pc.click()
    check('a press is told to it', bool(until(lambda: 'Activate\n' in told(), 5)), told())
    pc.click('right')
    menu = lambda: pc.state().get('menu')
    check('the right button brings its list', bool(until(menu, 5)) and [r['text'] for r in menu()['rows']] == ['Open it', 'Grey', 'Quit'], menu())
    pc.shot('tray-list')
    pc.to(*menu()['rows'][2]['at'])
    pc.click()
    check('and the row chosen is told to it', bool(until(lambda: 'Event 4 clicked' in told(), 5)), told())
    # The virtual keyboard has no keys for what plays: asked as they would.
    for key, said in (('play', 'PlayPause'), ('next', 'Next'), ('previous', 'Previous')):
        pc.ask(f'media {key}')
        check(f'{key} is told to what plays', bool(until(lambda: f'{said}\n' in told(), 5)), told())
    pc.run('pkill -f sign.js; true')
    check('and the sign goes with the app', bool(until(lambda: 'tray(0)' not in signs(), 8)), signs())


chosen = [p for p in (use, bars, looks, apps, x11, lists, own, chooser, keys, signs, lock, told, crash, arrange, tray) if p.__name__ in sys.argv[1:] or not sys.argv[1:]]
def hung(*_):
    raise TimeoutError('a part did not end')


signal.signal(signal.SIGALRM, hung)
for part in chosen:
    # No part hangs for ever.
    signal.alarm(600)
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
