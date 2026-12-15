#!/usr/bin/env python3
"""Lemnis on a screen of its own, in a window: core/vm/dev.py. With the window
open, again: compiles and starts the new Lemnis in it. Closing the window turns
the virtual computer off; nothing in it is kept."""
import os, pathlib, subprocess, sys, time
from computer import Computer, OUT, arguments

HERE = pathlib.Path(__file__).resolve().parent
NAME = 'lemnis-vm-window'
SIZE = (1600, 900)


def podman(*args, **options):
    return subprocess.run(['podman', *args], text=True, capture_output=True, **options)


def is_open():
    return podman('container', 'exists', NAME).returncode == 0


class Window(Computer):
    patience = 30

    def __init__(self):
        self.size = SIZE
        self._speak('window-')


def open_window():
    subprocess.run(['podman', 'build', '-q', '-t', NAME, HERE / 'window'], check=True, stdout=subprocess.DEVNULL)
    for name in ('window-qmp', 'window-bridge'):
        (OUT / name).unlink(missing_ok=True)
    wayland = pathlib.Path(os.environ['XDG_RUNTIME_DIR'], os.environ.get('WAYLAND_DISPLAY', 'wayland-0'))
    podman('run', '--detach', '--rm', '--name', NAME, '--userns=keep-id', '--network=none',
           '--security-opt', 'label=disable', '--device', '/dev/kvm',
           '--tmpfs', '/run/lemnis:mode=1777', '-v', f'{wayland}:/run/lemnis/wayland-0',
           '-e', 'XDG_RUNTIME_DIR=/run/lemnis', '-e', 'WAYLAND_DISPLAY=wayland-0',
           '-e', 'GDK_BACKEND=wayland', '-v', f'{OUT}:{OUT}', NAME,
           *arguments(*SIZE, name='window-', display='gtk,gl=off,show-menubar=off',
                      # The desktop around keeps Super for itself.
                      more='lemnis.mod=alt'), check=True)


def process(pc):
    return pc.run('pgrep -x lemnis').strip()


def main():
    began = time.time()
    if subprocess.run([HERE / 'build.sh']).returncode:
        sys.exit('It does not compile; an open window keeps the Lemnis it has.')
    before = None
    if is_open():
        pc = Window()
        before = process(pc)
        # The login ends, and the terminal logs in again by itself.
        pc.run('root:pkill -KILL -t tty1')
    else:
        open_window()
        pc = Window()
    for _ in range(150):
        time.sleep(0.2)
        try:
            if process(pc) not in ('', before) and pc.state():
                print(f'Lemnis is up ({time.time() - began:.0f} s).')
                return
        except ValueError:
            pass
    sys.exit('Lemnis did not come up:\n' + pc.run('tail -20 /tmp/lemnis.log'))


if __name__ == '__main__':
    try:
        main()
    except (OSError, RuntimeError) as e:
        sys.exit(f'The virtual computer does not answer ({e}). Close its window and try again.')
