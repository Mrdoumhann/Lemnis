"""A virtual computer with Lemnis on its screen: QEMU, spoken to over QMP."""
import json, pathlib, socket, subprocess, time

OUT = pathlib.Path(__file__).resolve().parent.parent / 'target/vm'


def arguments(width, height, name='', display='none', screen=None, more='', disk=OUT):
    """QEMU's, for a computer whose own files begin with that name; `disk`: the
    folder of what it starts from."""
    screen = screen or f'bochs-display,edid=on,xres={width},yres={height},vgamem=64M'
    return [
        'qemu-system-x86_64', '-enable-kvm', '-cpu', 'host', '-smp', '4', '-m', '3G',
        '-nodefaults', '-no-user-config', '-display', display, '-nic', 'none',
        '-kernel', f'{disk}/lemnis-kernel', '-initrd', f'{disk}/lemnis-initrd',
        '-append', f'root=LABEL=lemnis rw console=ttyS0 quiet selinux=0 audit=0 {more}',
        '-drive', f'file={disk}/disk.img,format=raw,if=virtio,snapshot=on',
        '-virtfs', f'local,path={OUT}/share,mount_tag=lemnis,security_model=none,readonly=on',
        '-device', screen,
        '-device', 'qemu-xhci', '-device', 'usb-kbd',
        '-device', 'usb-mouse', '-device', 'usb-tablet',
        '-device', 'virtio-serial',
        '-chardev', f'socket,id=b,path={OUT}/{name}bridge,server=on,wait=off',
        '-device', 'virtserialport,chardev=b,name=lemnis',
        '-qmp', f'unix:{OUT}/{name}qmp,server=on,wait=off',
        '-serial', f'file:{OUT}/{name}serial.log']


class Computer:
    patience = None  # seconds to wait for an answer

    def __init__(self, width=1600, height=900, extra=()):
        self.size = (width, height)
        for name in ('qmp', 'bridge'):
            (OUT / name).unlink(missing_ok=True)
        self.qemu = subprocess.Popen([*arguments(width, height), *extra])
        self._speak()

    def _speak(self, name=''):
        self._qmp = self._connect(f'{name}qmp')
        self._read()
        self.qmp('qmp_capabilities')
        self._bridge = self._connect(f'{name}bridge')

    def _connect(self, name):
        for _ in range(50):
            try:
                s = socket.socket(socket.AF_UNIX)
                s.connect(str(OUT / name))
                s.settimeout(self.patience)
                return s.makefile('rw')
            except OSError:
                time.sleep(0.1)
        raise RuntimeError(f'no {name}')

    def _read(self):
        return json.loads(self._qmp.readline())

    def qmp(self, command, **arguments):
        self._qmp.write(json.dumps({'execute': command, 'arguments': arguments}) + '\n')
        self._qmp.flush()
        while True:
            answer = self._read()
            if 'error' in answer:
                raise RuntimeError(answer['error'])
            if 'return' in answer:
                return answer['return']

    def run(self, command):
        """In the guest, as the user of Lemnis."""
        self._bridge.write(command + '\n')
        self._bridge.flush()
        lines = []
        while (line := self._bridge.readline()) != '--end\n':
            if not line:
                raise RuntimeError('the computer is off')
            lines.append(line)
        return ''.join(lines)

    def ask(self, line):
        return json.loads(self.run(
            f'echo {line} | socat -t3 - UNIX-CONNECT:$(ls -t $XDG_RUNTIME_DIR/*.lemnis | head -1)'))

    def state(self):
        return self.ask('state')

    def rested(self):
        time.sleep(0.4)
        while self.state()['moving']:
            time.sleep(0.1)
        time.sleep(0.3)
        return self.state()

    def start(self, *command):
        self.run('export WAYLAND_DISPLAY=$(basename $(ls -t $XDG_RUNTIME_DIR/*.lemnis | head -1) .lemnis) '
                 f'GDK_BACKEND=wayland; setsid {" ".join(command)} &> /tmp/app.log &')

    def shot(self, name):
        path = OUT / f'{name}.png'
        self.qmp('screendump', filename=str(path), format='png')
        return path

    # ---- its mouse and keyboard ----

    def events(self, *events):
        self.qmp('input-send-event', events=list(events))

    def to(self, x, y):
        self.events(*({'type': 'abs', 'data': {'axis': a, 'value': round(v * 32767 / (s - 1))}}
                      for a, v, s in zip('xy', (x, y), self.size)))
        time.sleep(0.02)

    def by(self, dx, dy):
        self.events(*({'type': 'rel', 'data': {'axis': a, 'value': v}} for a, v in (('x', dx), ('y', dy))))
        time.sleep(0.02)

    def button(self, down, which='left'):
        self.events({'type': 'btn', 'data': {'down': down, 'button': which}})
        time.sleep(0.05)

    def click(self, which='left'):
        self.button(True, which)
        self.button(False, which)

    def drag(self, start, end, steps=20, which='left'):
        self.to(*start)
        time.sleep(0.1)
        self.button(True, which)
        for i in range(1, steps + 1):
            self.to(*(a + (b - a) * i / steps for a, b in zip(start, end)))
        time.sleep(0.2)
        self.button(False, which)
        time.sleep(0.2)

    def keys(self, *names):
        """Pressed together, as QEMU names them: 'ctrl', 'alt', 'f3'."""
        for down in (True, False):
            for name in names if down else reversed(names):
                self.events({'type': 'key', 'data': {'down': down, 'key': {'type': 'qcode', 'data': name}}})
                time.sleep(0.03)

    def hold(self, name, down):
        """One key held down, or let go."""
        self.events({'type': 'key', 'data': {'down': down, 'key': {'type': 'qcode', 'data': name}}})
        time.sleep(0.1)

    def off(self):
        if self.qemu.poll() is None:
            self.qemu.terminate()
            self.qemu.wait(10)
