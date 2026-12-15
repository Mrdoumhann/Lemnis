#!/usr/bin/env python3
"""Lemnis on the screen itself, used in a virtual computer: core/vm/build.sh,
then core/vm/test.py. Pictures of it go to core/target/vm."""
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

    pc.keys('ctrl', 'alt', 'backspace')
    ended = until(lambda: 'lemnis ended: 0' in pc.run('cat /tmp/lemnis.log'))
    check('Ctrl+Alt+Backspace ends it', bool(ended))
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


signal.alarm(240)
for part in (use, crash):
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
