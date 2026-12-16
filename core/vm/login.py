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
    check('Lemnis comes up from it', bool(until(lambda: pc.state()['windows'], 40)))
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

    pc.keys('ctrl', 'alt', 'backspace')
    check('ended, the login screen is back', bool(until(lambda: not pc.run('pgrep -x lemnis') and greeter(), 20)))
    time.sleep(8)
    pc.shot('login-again')
    env = user('systemctl --user show-environment')
    check('and nothing is left of it', 'WAYLAND_DISPLAY' not in env)
    log_in()
    check('it comes up a second time', bool(until(lambda: pc.state()['windows'], 40)))

    pc.run('pkill -KILL -x lemnis')
    time.sleep(10)
    check('killed, the login screen is back', greeter() and not pc.run('pgrep -x lemnis'))
    log_in()
    check('and it comes up again', bool(until(lambda: pc.state()['windows'], 40)))


make()
signal.alarm(400)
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
