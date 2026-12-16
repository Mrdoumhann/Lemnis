#!/usr/bin/env python3
"""Lemnis chosen on GNOME's login screen, on an Arch with today's packages:
core/vm/login.py. Makes the package and the disk each time; "--new" takes the
latest packages too. Needs core/vm/build.sh once before."""
import pathlib, signal, subprocess, sys, time
from computer import Computer, OUT, arguments

HERE = pathlib.Path(__file__).resolve().parent
DISK = OUT.parent / 'vm-login'
PASSWORD = 'tester'


def make():
    DISK.mkdir(exist_ok=True)
    new = ['--no-cache', '--pull=newer'] if '--new' in sys.argv else []
    quiet = dict(check=True, stdout=subprocess.DEVNULL)
    subprocess.run(['podman', 'build', '-q', *new, '-t', 'lemnis-vm-login', HERE / 'login'], **quiet)
    package = subprocess.run([HERE.parent / 'install.sh', '--only-build'], check=True, text=True,
                             stdout=subprocess.PIPE).stdout.splitlines()[-1]
    subprocess.run(['podman', 'unshare', 'bash', '-euc', '''
        box=$(podman create -v "$1:/lemnis.pkg.tar.zst:ro" lemnis-vm-login bash -euc "
            pacman -U --noconfirm /lemnis.pkg.tar.zst
            mkdir -p /var/lib/AccountsService/users
            printf '[User]\\nSession=lemnis\\nSystemAccount=false\\n' > /var/lib/AccountsService/users/tester")
        trap 'podman rm -f "$box" > /dev/null' EXIT
        podman start -a "$box"
        root=$(podman mount "$box")
        cp "$root"/boot/lemnis-{kernel,initrd} "$2"
        rm -f "$2/disk.img"
        truncate -s 8G "$2/disk.img"
        mkfs.ext4 -q -L lemnis -d "$root" "$2/disk.img"
        podman unmount "$box" > /dev/null''', '_', package, DISK], **quiet)


class Arch(Computer):
    def __init__(self):
        self.size = (1600, 900)
        for name in ('login-qmp', 'login-bridge'):
            (OUT / name).unlink(missing_ok=True)
        self.qemu = subprocess.Popen(arguments(*self.size, name='login-', disk=DISK))
        self._speak('login-')


failed = 0


def check(what, ok, more=''):
    global failed
    failed += not ok
    print(('PASS' if ok else 'FAIL') + f': {what}' + (f' ({more})' if more != '' else ''), flush=True)


def until(test, seconds):
    end = time.time() + seconds
    while time.time() < end:
        try:
            if value := test():
                return value
        except (ValueError, KeyError):
            pass
        time.sleep(0.5)


def log_in():
    pc.keys('ret')
    time.sleep(2)
    for k in PASSWORD:
        pc.keys(k)
    pc.shot('login-password')
    pc.keys('ret')


def use():
    user = lambda command: pc.run(f'DBUS_SESSION_BUS_ADDRESS=unix:path=/run/user/1000/bus {command}')
    greeter = lambda: 'gnome-shell' in pc.run('ps -eo comm')
    check('the login screen comes up', bool(until(greeter, 60)))
    time.sleep(12)
    pc.shot('login-screen')
    log_in()
    check('Lemnis comes up from it', bool(until(pc.state, 40)))
    time.sleep(3)
    pc.shot('login-lemnis')
    check('the session is told so', 'active' == user('systemctl --user is-active graphical-session.target').strip())
    env = user('systemctl --user show-environment')
    check('services know where it is', 'WAYLAND_DISPLAY=wayland-' in env and 'XDG_CURRENT_DESKTOP=Lemnis' in env)
    scheme = user('busctl --user call org.freedesktop.portal.Desktop /org/freedesktop/portal/desktop '
                  'org.freedesktop.portal.Settings ReadOne ss org.freedesktop.appearance color-scheme 2>&1')
    owner = user('busctl --user status org.freedesktop.Notifications')
    check('what apps say comes to it', 'Comm=lemnis' in owner, owner[:200])
    check('the portals answer', scheme.startswith('v '), scheme.strip())
    check('passwords can be kept', 'org.freedesktop.secrets' in user('busctl --user list'))

    s = pc.state()
    check('with nothing open', s['windows'] == [] and s['dock']['shown'])
    check('what the user has start by itself did', bool(until(lambda: pc.run('cat /tmp/started 2>/dev/null').strip() == 'Lemnis', 10)), user('systemctl --user list-units "app-*" --no-pager'))
    check('and not what is for GNOME', not pc.run('ls /tmp/started-gnome 2>/dev/null'))
    check('it begins as GNOME was', 'left-handed = ' in pc.run('cat ~/.config/lemnis/settings'), pc.run('cat ~/.config/lemnis/settings'))

    pc.keys('meta_l', 'ret')
    check('a terminal is found', bool(until(lambda: pc.state()['windows'], 20)))
    time.sleep(2)
    asked = lambda: pc.state()['asked']
    who = lambda: pc.run('cat /tmp/who 2>&1; echo').split()
    pc.keys('w')
    pc.keys('ret')
    check('a password for the system is asked for', bool(until(asked, 15)), asked())
    pc.keys('x')
    pc.keys('ret')
    check('a wrong one is said to be', bool(until(lambda: asked() and asked()['wrong'], 15)), asked())
    for k in PASSWORD:
        pc.keys(k)
    pc.keys('ret')
    check('the right one does', bool(until(lambda: who()[:1] == ['0'], 15)) and asked() is None, (who(), asked()))
    pc.run('rm /tmp/who')
    pc.keys('w')
    pc.keys('ret')
    until(asked, 15)
    pc.keys('esc')
    check('Esc is a no', bool(until(lambda: '126' in who(), 10)), who())
    pc.run('root:rm -f /run/faillock/tester')

    pc.keys('meta_l', 'l')
    locked = lambda: pc.state()['locked']
    check('it locks, by the rules of its package', bool(until(locked, 5)) and 'include' in pc.run('cat /etc/pam.d/lemnis'))
    pc.keys('x')
    pc.keys('ret')
    check('not for a wrong password', bool(until(lambda: locked()['about'], 10)), locked())
    for k in PASSWORD:
        pc.keys(k)
    pc.keys('ret')
    check('but for that of the login', bool(until(lambda: locked() is None, 10)))
    def attempt(word):
        until(lambda: not locked()['checking'], 10)
        for k in word:
            pc.keys(k)
        pc.keys('ret')
        time.sleep(0.5)
    pc.run('root:loginctl lock-sessions')
    check('the system can lock it', bool(until(locked, 5)))
    for _ in range(2):
        attempt('x')
    attempt(PASSWORD)
    check('two mistakes are forgiven', bool(until(lambda: locked() is None, 10)), locked())
    # What sudo leaves behind after a mistake is not for the user to read.
    pc.run('root:rm -f /run/faillock/tester; install -m 600 /dev/null /run/faillock/tester')
    pc.keys('meta_l', 'l')
    until(locked, 5)
    attempt(PASSWORD)
    check('so are those made elsewhere', bool(until(lambda: locked() is None, 10)), locked())
    pc.run('root:rm -f /run/faillock/tester')
    pc.keys('meta_l', 'l')
    until(locked, 5)
    for _ in range(4):
        attempt('x')
    until(lambda: not locked()['checking'], 10)
    attempt(PASSWORD)
    time.sleep(3)
    print('after four mistakes:', locked(), flush=True)
    pc.shot('login-faillock')
    pc.run('root:loginctl unlock-sessions')
    check('and there is a way back', bool(until(lambda: locked() is None, 5)))
    pc.run('root:rm -f /run/faillock/tester')
    check('sleep waits for the lock', 'Lemnis' in user('systemd-inhibit --list 2>&1'))

    # What Lemnis brings is for Lemnis.
    opens = lambda desktop: [user(f'XDG_CURRENT_DESKTOP={desktop} gio mime {k} 2>&1 | head -1').split(': ')[-1].strip()
                             for k in ('inode/directory', 'image/png')]
    check('in Lemnis its own apps open folders and pictures', opens('Lemnis') == ['lemnis-files.desktop', 'lemnis-pictures.desktop'], opens('Lemnis'))
    check('on GNOME they do not', not any('lemnis' in o for o in opens('GNOME')), opens('GNOME'))

    # A real NetworkManager, and a network that asks for a password.
    print(pc.run('root:air 2>&1 | tail -3'))
    pc.ask('show-all')
    user('for p in $(pgrep -x alacritty); do kill $p; done')
    until(lambda: not pc.state()['windows'], 5)
    # From the dock: what is started elsewhere is not of the session, and may not.
    pc.to(*until(lambda: pc.state()['dock']['signs']['network'], 10)['at'])
    pc.click()
    until(lambda: pc.state()['windows'][-1]['app'] == 'lemnis-settings', 10)
    check('it is seen in the air', bool(until(lambda: 'Air' in user('nmcli -t -f SSID device wifi list'), 40)))
    time.sleep(5)
    s = pc.rested()
    w, zoom = s['windows'][-1], s['camera']['zoom']
    pc.shot('login-air')
    pc.to((w['x'] + 2 * 160 - s['camera']['x']) * zoom, (w['y'] + 32 + 2 * 99 - s['camera']['y']) * zoom)
    pc.click()
    for k in (*'secret', '1', '2', 'ret'):
        pc.keys(k)
    joined = until(lambda: 'wlan0:connected:Air' in user('nmcli -t -f DEVICE,STATE,CONNECTION device'), 30)
    time.sleep(2)
    pc.shot('login-joined')
    check('a network is joined with its password', bool(joined), user('nmcli -t -f DEVICE,STATE,CONNECTION device'))
    pc.keys('meta_l', 'q')

    pc.keys('ctrl', 'alt', 'backspace')
    check('ended, the login screen is back', bool(until(lambda: not pc.run('pgrep -x lemnis') and greeter(), 20)))
    time.sleep(8)
    pc.shot('login-again')
    env = user('systemctl --user show-environment')
    check('and nothing is left of it', 'WAYLAND_DISPLAY' not in env)
    log_in()
    check('it comes up a second time', bool(until(pc.state, 40)))

    pc.run('pkill -KILL -x lemnis')
    time.sleep(10)
    check('killed, the login screen is back', greeter() and not pc.run('pgrep -x lemnis'))
    log_in()
    check('and it comes up again', bool(until(pc.state, 40)))


if '--as-is' not in sys.argv:
    make()
signal.alarm(500)
pc = Arch()
try:
    use()
finally:
    if failed:
        pc.shot('login-failed')
        print(pc.run('root: journalctl -b --no-pager | grep -iE "lemnis|gdm|portal" | tail -40'))
    pc.off()
    # Gigabytes, and made anew each time.
    (DISK / 'disk.img').unlink()
print('FAILED' if failed else 'ALL PASS', failed or '')
sys.exit(bool(failed))
