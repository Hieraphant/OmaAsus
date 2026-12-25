# Offline desktop verification

Run from a writable scratch copy of this verification kit. The development
source and compiled executable remain in their respective worktrees.
Prepare the environment with an ordinary account on x86-64 Debian 13.
The H005 kit uses Python 3 with Pillow, GCC, glibc and zlib headers, Bash,
curl, dpkg-deb and standard Debian desktop runtimes for D-Bus, X11,
Wayland, XKB, Qt 6, KDE Frameworks 6, fontconfig and DejaVu. The packer
checks linked libraries with ldd. It copies the listed runtime files
into an ephemeral initramfs. Use a clean scratch directory so no prior
extractions can influence the image.

## Copy the recipe

This document includes the complete text inputs for the H005 guest. No
binary, guest disk or installer belongs in the register. Use the following
command in a fresh writable directory. Set GUIDE to the absolute path
of this file in Ground-Master. Run the desktop check from Testing-Ground
using the executable from Building-grounds. The recipe assumes a trusted
local build and the Debian desktop libraries listed above.

~~~sh
python3 - "$GUIDE" <<'PY'
from pathlib import Path
import re, sys
text = Path(sys.argv[1]).read_text()
files = re.findall(r"^### File ([a-z0-9.]+)\n\n~~~[a-z]*\n(.*?)^~~~$", text, re.S | re.M)
assert len(files) == 11
for name, content in files:
    with Path(name).open("x") as output:
        output.write(content)
PY
~~~

The host unpacks Debian archives into this directory. Keep it outside
the source tree. Use the driver from the host and leave the guest-only
programs in the image. Do not run the guest's init or desktop driver
against a real machine. The only expected app input is simulated data.

## Preparation

Set APP to the tested release binary from Building-grounds and VERIFY to
the Testing-Ground worktree. Run the commands from the scratch kit.

```sh
export APP=/absolute/path/to/target/release/omaasus
export VERIFY=/absolute/path/to/Testing-Ground
python3 fetch.py
bash prepare.sh "$APP" kwin
```

Only fetch.py needs access to Debian. Skip downloading by providing
the hash-matched kernel as `linux` and the .deb files as `debs/<package>.deb`.
The pins in debian.sha256 came from the amd64 package index in Debian
Trixie's main archive. Verify the signed InRelease with the Debian archive
keyring, match the SHA-256 of main/binary-amd64/Packages.xz and the
installer image SHA256SUMS file, then check each listed package and the
netboot kernel. The unpacker only extracts packages into scratch. It
does not install them. The builder prints the executable and image hashes.
The tested packages include QEMU 10.0.13, SeaBIOS 1.16.3, Linux
6.12.117 and KWin 6.3.6. Debian occasionally replaces archive contents.
Use a verified cache if a download moves or its digest changes.

## Verification

```sh
bash boot.sh "$VERIFY" > desktop.log 2>&1
python3 parse.py desktop.log

bash prepare.sh "$APP" x11
bash boot.sh "$VERIFY" > x11.log 2>&1
python3 parse.py x11.log
```

QEMU uses software CPU emulation, two virtual CPUs and 1536 MiB of
memory. It starts from a kernel and an in-memory initramfs with no NIC,
host filesystem mounts, drive, KVM or attached physical hardware. The
serial stream carries the results back to the log. The guest init
creates the kernel's virtual filesystems and drops to UID 1000 with
no_new_privs before launching dbus-run-session. Xvfb provides an
in-memory target for nested KWin. The application requests Wayland
with DISPLAY unset during a KWin run. A test service owns the desktop
status notifier watcher name and acknowledges real tray registrations.

KWin runs generate ten PNGs in the directory containing the serial log.
The guest sends XTest input to the private nested desktop and visits Processor,
Graphics, Cooling, ASUS and Settings in order on Main and then Quick.
The input coordinates assume the initial centered 1100 × 700 Main and
460 × 510 Quick windows on a 1300 × 840 KWin workspace.
The parser checks the selected tab in each captured image and preserves
the raw screen image. The driver waits five seconds after selecting each
page, checks the latest Wayland title and samples the selected tab color
during decoding. A profile created in Settings must appear on the tray.
Selecting it must update the menu's radio state. Inspect every PNG for layout and review the serial log.
X11 fallback runs retain the two Dashboard captures and lifecycle checks.
Check the original PID against
the D-Bus owner before and after a second launch. Confirm CLI toggle
opens Quick, tray activation closes it, closing main keeps the service
alive, secondary activation restores main and Quit releases the name.
A missing Wayland session fails the KWin run. The X11 option is a separate test.
A successful QEMU exit by itself does not establish a passing test.
The mock watcher exercises the tray protocol, with no Plasma shell or
physical GPU involved. The guest invokes the main application in
simulation. Its second launch only forwards a window action.

## Reference inputs

### File boot.sh

~~~sh
#!/bin/bash
set -euo pipefail
TEST_DIR=$(realpath "${1:?Pass path of the verification worktree}")
cd "$(dirname "$0")"
VM=$PWD
export TMPDIR=$VM
export LD_LIBRARY_PATH="$VM/extract/usr/lib/x86_64-linux-gnu"
export QEMU_MODULE_DIR="$VM/extract/usr/lib/x86_64-linux-gnu/qemu"
echo '14159c607ad9762133db41e479dafecde1d6a5fe715a8d65d292a3262e4b6bed  linux' | sha256sum -c -
test -f extract/usr/bin/qemu-system-x86_64
QEMU="$VM/extract/usr/bin/qemu-system-x86_64"
"$QEMU" --version
cd "$TEST_DIR"
exec timeout -k 2 200 "$QEMU" -no-user-config -nodefaults \
    -machine pc -cpu max -accel tcg,thread=multi -smp 2 -m 1536M \
    -display none -monitor none -no-reboot -parallel none -serial stdio -nic none \
    -L "$VM/extract/usr/share/qemu" \
    -bios "$VM/extract/usr/share/seabios/bios-256k.bin" \
    -kernel "$VM/linux" -initrd "$VM/guest.cpio" \
    -append "console=ttyS0 quiet loglevel=3 panic=-1 rdinit=/init"
~~~

### File close.c

~~~c
#include <stdio.h>
#include <string.h>
#include <stdlib.h>
#include <unistd.h>
typedef void D;
typedef unsigned long W;
extern D *XOpenDisplay(char *);
extern W XDefaultRootWindow(D *);
extern W XInternAtom(D *, char *, int);
extern int XQueryTree(D *, W, W *, W *, W **, unsigned int *);
extern int XFetchName(D *, W, char **);
extern int XSendEvent(D *, W, int, long, void *);
extern int XFlush(D *);
typedef struct {
    int type;
    unsigned long serial;
    int send_event;
    D *display;
    W window;
    W message_type;
    int format;
    long data[5];
    long pad[24];
} E;
int main()
{
    D *d = XOpenDisplay(0);
    if (!d)
        return 1;
    W root = XDefaultRootWindow(d), r, p, *c;
    unsigned int count;
    if (!XQueryTree(d, root, &r, &p, &c, &count))
        return 2;
    for (int i = 0; i < count; i++) {
        char *name = NULL;
        if (XFetchName(d, c[i], &name) && name)
            printf("Window: %s\n", name);
        if (!name || !strstr(name, "OmaAsus"))
            continue;
        E e = { 0 };
        e.type = 33;
        e.window = c[i];
        e.display = d;
        e.message_type = XInternAtom(d, "WM_PROTOCOLS", 0);
        e.format = 32;
        e.data[0] = XInternAtom(d, "WM_DELETE_WINDOW", 0);
        XSendEvent(d, c[i], 0, 0, &e);
        XFlush(d);
        usleep(100000);
        return 0;
    }
    return 3;
}
~~~

### File debian.sha256

~~~text
5e841d0723a657fd8bc2e9e1a085d24f47fcb3e4a0f94762e6c38b429f22fbb1  pool/main/q/qemu/qemu-system-x86_10.0.13+ds-0+deb13u1_amd64.deb
a0e03c526cc09d4c2ab20aa19a8c12e916cdc49a170acb16a6563c28f70eafd3  pool/main/q/qemu/qemu-system-data_10.0.13+ds-0+deb13u1_all.deb
2b590534250b940f43222eeab9a8f57f337a9d9a73fc412a43ab8cd07a7e56f6  pool/main/s/seabios/seabios_1.16.3-2_all.deb
490c8a2d116001a5f3b0a6d7a7aabf6a7b629366590dc5c3f75b078e931dd129  pool/main/liba/libaio/libaio1t64_0.3.113-8+b1_amd64.deb
775187a7be26bb0b076d1979a02163b943dbc13eb4adb0efc503223a03c75422  pool/main/c/capstone/libcapstone5_5.0.7-1~deb13u1_amd64.deb
8e37034d7864807ae2063efcc82fc79aad59069546212e6e0908ed67f9f7e107  pool/main/d/device-tree-compiler/libfdt1_1.7.2-2+b1_amd64.deb
7d972d6958e915ce602e4b90debc6b4b91a01dfea1fe003d0b013756e7d9d863  pool/main/p/pmdk/libpmem1_1.13.1-1.1+b1_amd64.deb
6125698173f8be0d0de01ff897a0df3c5e50fb09f70238b26dd6574aaa0934e1  pool/main/libs/libslirp/libslirp0_4.8.0-1+deb13u1_amd64.deb
4b589c00c7a51172aace2cb2fb3d3ff32daf86c644023126dcfcaa840cc941ea  pool/main/libu/liburing/liburing2_2.9-1_amd64.deb
01291e2c8e28e91eac6b59c983a3a44e29ad0ddb8622699fbb84cbd5f26334a4  pool/main/v/vdeplug4/libvdeplug2t64_4.0.1-5.1+b1_amd64.deb
05b578fead365a81141fe834c3b3b6df89d17a050784a237f736489fbd426105  pool/main/libe/libexecs/libexecs1_1.4-2+b2_amd64.deb
fe60a05d42e61cb9f49a90b872aa5ca569363b13459ee0d405243c37a7de7c93  pool/main/n/ndctl/libndctl6_81-1_amd64.deb
6296eb5c976743ba0defb7a061ef081238ca072cf569c6bb96fd3f9095c58a30  pool/main/n/ndctl/libdaxctl1_81-1_amd64.deb
893d87bf159b6de077a929fc796a73c39f837d45310b2076e3eeebebb80552b6  pool/main/x/xorg-server/xvfb_21.1.16-1.3+deb13u4_amd64.deb
3329691c414a820fe10462a3cb8188c3aa89e9ead08f3e7672ba0458245307f2  pool/main/k/kwin/kwin-wayland_6.3.6-1+deb13u1_amd64.deb
fb48fa6cfc5a2389d5142d7e5f36ea36ecc2a75fb992cb8bbbb0e839879d59a2  pool/main/k/kwin/libkwin6_6.3.6-1+deb13u1_amd64.deb
aa74afe6028a2d6376f0ebf797d2d23984112ab0f56fe5f08fae095e6f7b96fb  pool/main/k/kglobalacceld/libkglobalacceld0_6.3.6-1_amd64.deb
5780b00abad71a019fb75b93e5d8007bb06603d7bb26a90ffea32359258f53f8  pool/main/k/kscreenlocker/libkscreenlocker6_6.3.5-1_amd64.deb
06094fad361549c888ed9a1525fc707d21516a943ab75029bc39d89ec222dbd1  pool/main/k/kwayland/libkwaylandclient6_6.3.4-1_amd64.deb
276499e21615e56a5641a8d4e066339721e4d15c83577e73830b68924c061035  pool/main/p/plasma-activities/libplasmaactivities6_6.3.4-1_amd64.deb
04bab53e3b8056be1ca5f068d72f2d99b7fb3ba4b5cda42d7668e149f78ee0da  pool/main/q/qt6-sensors/libqt6sensors6_6.8.2-3_amd64.deb
c56e8a2c860bba9f401bfd815dc9bf2077f462041bd716d20c182451abca4230  pool/main/libq/libqaccessibilityclient/libqaccessibilityclient-qt6-0_0.6.0-3_amd64.deb
30c385de33ce79c966b5ecc68f95e39eadb5010cd9b5c21a297be5ae7d536361  pool/main/k/kf6-ksvg/libkf6svg6_6.13.0-1_amd64.deb
ff1f8de2f888dfa358dcfca54434defb7de86386d4053cc964eba354e7ee504e  pool/main/k/kf6-kidletime/libkf6idletime6_6.13.0-1_amd64.deb
24ca1425c163bc8e5314304b62296a669a2f66ebf7e4a68c2d6671d0d9146e4e  pool/main/libx/libxcb/libxcb-damage0_1.17.0-2+b1_amd64.deb
~~~

### File fetch.py

~~~python
"""Stage SHA256-pinned Debian Trixie files in the current scratch directory."""
from concurrent.futures import ThreadPoolExecutor
from hashlib import sha256
from pathlib import Path
import subprocess
base = 'https://deb.debian.org/debian/'
kernel = 'dists/trixie/main/installer-amd64/current/images/netboot/debian-installer/amd64/linux'
entries = [line.split() for line in Path('debian.sha256').read_text().splitlines()]
entries.append(('14159c607ad9762133db41e479dafecde1d6a5fe715a8d65d292a3262e4b6bed', kernel))
Path('debs').mkdir(exist_ok=True)

def download(entry):
    checksum, path = entry
    name = Path(path).name.split('_')[0]
    f = Path('linux') if path == kernel else Path('debs', name + '.deb')
    if not f.is_file():
        print('Downloading', path, flush=True)
        subprocess.run(['curl', '--fail', '--silent', '--show-error', '--retry', '2', '--max-time', '900', '--output', str(f) + '.part', base + path], check=True)
        Path(str(f) + '.part').replace(f)
    if sha256(f.read_bytes()).hexdigest() != checksum:
        raise ValueError(f'Invalid SHA256 for {f}. Check the release index before using another package.')
    return f
with ThreadPoolExecutor(3) as pool:
    files = list(pool.map(download, entries))
for f in files:
    if f.suffix == '.deb':
        subprocess.run(['dpkg-deb', '-x', str(f), 'extract'], check=True)
print('Verified', len(files), 'files.')
~~~

### File init.c

~~~c
#include <unistd.h>
#include <stdio.h>
#include <grp.h>
#include <stdlib.h>
#include <sys/prctl.h>
#include <sys/mount.h>
#include <sys/stat.h>
#include <sys/wait.h>
#include <sys/reboot.h>
int main(void)
{
    if (getpid() != 1)
        return 2;
    if (mount("proc", "/proc", "proc", 0, 0) || mount("sysfs", "/sys", "sysfs", 0, 0)
        || mount("devtmpfs", "/dev", "devtmpfs", 0, 0)) {
        perror("mount");
        return 2;
    }
    mkdir("/dev/shm", 01777);
    chmod("/dev/shm", 01777);
    setenv("PATH", "/usr/bin:/bin", 1);
    setenv("HOME", "/home/qa", 1);
    setenv("XDG_RUNTIME_DIR", "/run/user/1000", 1);
    setenv("USER", "qa", 1);
    setenv("LANG", "C", 1);
    setenv("LC_ALL", "C.UTF-8", 1);
    int child = fork();
    if (!child) {
        if (setgroups(0, NULL) || setgid(1000) || setuid(1000)
            || prctl(PR_SET_NO_NEW_PRIVS, 1, 0, 0, 0) || chdir("/home/qa")) {
            perror("drop");
            _exit(3);
        }
        printf("Desktop UID %d GID %d\n", getuid(), getgid());
        fflush(stdout);
        execl("/usr/bin/dbus-run-session", "dbus-run-session", "--", "/bin/sh", "/qa.sh", NULL);
        perror("session");
        _exit(4);
    }
    int s = 0, p;
    while ((p = wait(&s)) != -1 && p != child) {
    }
    printf("H005 VM SESSION COMPLETED %d\n", s);
    fflush(stdout);
    reboot(RB_POWER_OFF);
    while (1)
        pause();
}
~~~

### File pack.py

~~~python
"""Build a minimal in-memory Linux root for one trusted application binary."""
import os, pathlib, re, stat, subprocess, sys
P = pathlib.Path
if len(sys.argv) != 3 or sys.argv[2] not in ("kwin", "x11"):
    raise SystemExit("Usage: python3 pack.py APP kwin|x11")
lib = P('/usr/lib/x86_64-linux-gnu')
extract = P('extract').resolve()
dest = pathlib.Path('guest.cpio')

def local(p):
    return extract / str(p).lstrip('/')

def resolve(p):
    if local(p).is_file():
        return local(p)
    return P(p)
env = {**os.environ, 'LD_LIBRARY_PATH': str(local(lib))}
written = set()
fh = open(dest, 'wb')

def pad(n):
    if n % 4:
        fh.write(b'\x00' * (4 - n % 4))

# Emit a newc record without mounting an image or creating device files.
def data(path, content, mode=stat.S_IFREG | 0o644, uid=0, dev=(0, 0)):
    path = str(path).lstrip('/')
    if path in written:
        return
    if '/' in path:
        dir(path.rsplit('/', 1)[0])
    written.add(path)
    p = path.encode() + b'\x00'
    hdr = b'070701' + ''.join(('%08x' % v for v in [len(written), mode, uid, uid, 1, 1, len(content), 0, 0, dev[0], dev[1], len(p), 0])).encode()
    fh.write(hdr)
    fh.write(p)
    pad(len(hdr) + len(p))
    fh.write(content)
    pad(len(content))

def dir(path, mode=0o755, uid=0):
    data(path, b'', stat.S_IFDIR | mode, uid)

def file(path, src=None):
    if str(path).lstrip('/') in written:
        return
    src = P(src) if src else resolve(path)
    data(path, src.read_bytes(), stat.S_IFREG | src.stat().st_mode & 0o777)

# Only stage explicitly selected executables and runtime libraries.
def elf(path, src=None):
    if str(path).lstrip('/') in written:
        return
    src = P(src) if src else resolve(path)
    file(path, src)
    l = subprocess.check_output(['ldd', str(src)], env=env, text=True, stderr=subprocess.STDOUT)
    if 'not found' in l:
        raise RuntimeError(l)
    for line in l.splitlines():
        m = re.search('(?:=> |^\\s*)(/[^ ]+) \\(0x', line)
        if m:
            f = P(m[1])
            if not str(f).startswith(('/lib', '/usr/lib', str(local(lib)))):
                raise RuntimeError(f)
            if 'ld-linux-x86' in f.name:
                file('/lib64/' + f.name, f)
            else:
                file('/lib/x86_64-linux-gnu/' + f.name, f)

def tree(base):
    for p in P(base).rglob('*'):
        if p.is_file():
            file(p)

# All account details, machine identity and filesystem metadata belong to the VM.
for d in ['dev', 'proc', 'sys', 'var', 'etc', 'run', 'run/dbus', 'usr/share', 'usr/bin', 'usr/lib']:
    dir(d)
for d in ['tmp', 'tmp/.X11-unix', 'tmp/.ICE-unix', 'var/tmp']:
    dir(d, 0o1777)
for d in ['home/qa', 'home/qa/.config', 'home/qa/.cache', 'run/user/1000']:
    dir(d, 0o700, 1000)
data('dev/console', b'', stat.S_IFCHR | 0o600, dev=(5, 1))
data('etc/passwd', b'root:x:0:0:Boot:/:/bin/sh\nqa:x:1000:1000:QA:/home/qa:/bin/sh\n')
data('etc/group', b'root:x:0:\nqa:x:1000:\n')
data('etc/hosts', b'127.0.0.1 localhost (none)\n')
data('etc/machine-id', b'edd9916f51e54a54957bb4e12ca90e66\n')
data('etc/nsswitch.conf', b'passwd: files\ngroup: files\nhosts: files\n')
data('etc/fonts/fonts.conf', b'<fontconfig><dir>/usr/share/fonts/truetype/dejavu</dir><cachedir>/tmp/fonts</cachedir><alias><family>sans-serif</family><prefer><family>DejaVu Sans</family></prefer></alias><alias><family>monospace</family><prefer><family>DejaVu Sans Mono</family></prefer></alias></fontconfig>')
for e in ['init', 'watch', 'snap', 'close']:
    elf('/' + e, e)
elf('/bin/sh', '/usr/bin/dash')
for e in 'dbus-run-session dbus-daemon gdbus dbus-send xkbcomp xwininfo cat sleep grep tr tee head tail wc sed id env kill timeout ls'.split():
    if P('/usr/bin/' + e).exists():
        elf('/usr/bin/' + e)
for p in ['/usr/share/dbus-1/session.conf', '/usr/share/X11/rgb.txt']:
    file(p)
tree('/usr/share/X11/xkb')
tree('/usr/share/X11/locale')
tree('/usr/lib/locale/C.utf8')
file('/usr/share/X11/XErrorDB')
for s in ['Sans', 'Sans-Bold', 'SansMono', 'SansMono-Bold']:
    file('/usr/share/fonts/truetype/dejavu/DejaVu' + s + '.ttf')
# winit and related crates also load some libraries dynamically.
for pattern in 'libX11.so.6 libX11-xcb.so.1 libXrandr.so.2 libXcursor.so.1 libXi.so.6 ' \
        'libXrender.so.1 libXext.so.6 libXfixes.so.3 libxkbcommon.so.0 libxkbcommon-x11.so.0 libxkbfile.so.1 ' \
        'libxcb*.so.* libwayland-*.so.* libfontconfig.so.1 ' \
        'libXinerama.so.1 libXss.so.1 libXxf86vm.so.1 libfreetype.so.6'.split():
    for f in lib.glob(pattern):
        if not re.search('\\.so\\.\\d+\\.\\d+', f.name):
            elf('/lib/x86_64-linux-gnu/' + f.name, f)
file('/qa.sh', 'qa.sh')
elf('/usr/bin/omaasus', sys.argv[1])
elf('/usr/bin/Xvfb')
if sys.argv[2] == 'kwin':
    elf('/usr/bin/kwin_wayland')
    for name in ['platforms/libqxcb.so', 'platforms/libqoffscreen.so', 'platforms/libqminimal.so', 'platforms/libqwayland-generic.so']:
        p = lib / 'qt6/plugins' / name
        if resolve(p).is_file():
            elf(p)
    data('home/qa/.config/kwinrc', b'[Compositing]\nBackend=QPainter\n[Windows]\nPlacement=Centered\n[org.kde.kdecoration2]\nNoPlugin=true\n', uid=1000)
data('TRAILER!!!', b'', 0)
fh.close()
print(len(written), 'items,', dest.stat().st_size, 'bytes')
~~~

### File parse.py

~~~python
"""Decode Xvfb screen captures and verify both window lifecycles."""
import base64
from pathlib import Path
import re
import sys
import zlib
from PIL import Image

source = Path(sys.argv[1])
log = source.read_bytes().decode('utf8', errors='replace').replace('\r', '')
wayland = 'WAYLAND session' in log
pages = ('Processor','Graphics','Cooling','ASUS','Settings') if wayland else ('Dashboard',)
expected = [(surface,page) for surface in ('Main','Quick') for page in pages]
labels = re.findall(r'^Capture (Main|Quick) (\w+)$', log, re.MULTILINE)
captures = []
issues = []
frame = r'IMAGE (\d+) (\d+) (\d+) (\d+)\n([A-Za-z0-9+/=\n]+)ENDIMAGE'


def capture(match):
    width, height, stride, size = map(int, match.groups()[:4])
    raw = base64.b64decode(match[5])
    if len(raw) != size or (width, height, stride) != (1320, 860, 5280):
        raise ValueError('Unexpected or incomplete capture')
    data = zlib.decompress(raw)
    image = Image.frombytes('RGB', (width, height), data, 'raw', 'BGRX', stride)
    if len(image.convert('L').getcolors(256)) < 20:
        raise ValueError('Blank or incomplete window')
    surface,page = labels[len(captures)]
    out = source.with_name(f'{source.stem}-{surface.lower()}-{page.lower()}.png')
    if wayland:
        # Check highlighted nav geometry independently from live telemetry,
        # which can change even when a click failed to switch tabs.
        index = pages.index(page)
        if surface == 'Main':
            x,y = (382,560,739,916,1095)[index],167
        else:
            x,y = ((650,251),(797,251),(503,289),(650,289),(797,289))[index]
        r,g,b = image.getpixel((x-60,y))
        if abs(r-119)>10 or abs(g-216)>10 or abs(b-177)>10:
            issues.append(f'Check active {surface} {page} tab at {x-60},{y} in {out}')
    image.save(out)
    captures.append(data)
    return f'Saved {out}'


print(re.sub(frame, capture, log))
if labels != expected or len(captures) != len(expected):
    raise SystemExit(f'Expected all pages in order, got {labels}, {len(captures)} captures')
if len(set(captures)) != len(expected):
    issues.append('Identical captures found')
if 'H005 END' not in log or 'H005 VM SESSION COMPLETED 0' not in log:
    raise SystemExit('Guest did not complete the desktop test')
if re.findall(r'Open windows (\d+) expected', log) != list('121011'):
    raise SystemExit('Incorrect window lifecycle')
if issues:
    raise SystemExit('\n'.join(issues))
print('Desktop run passed. Inspect the PNGs for layout.')
~~~

### File prepare.sh

~~~sh
#!/bin/bash
set -euo pipefail
exe=$(realpath "$1")
cd "$(dirname "$0")"
export TMPDIR="$PWD"
test -x "$exe"
gcc -O2 -o init init.c
gcc -O2 -o watch watch.c -l:libdbus-1.so.3
gcc -O2 -o snap snap.c -l:libX11.so.6 -l:libXtst.so.6 -lz
gcc -O2 -o close close.c -l:libX11.so.6
python3 pack.py "$exe" "${2:-kwin}"
sha256sum "$exe" guest.cpio
~~~

### File qa.sh

~~~sh
#!/bin/sh
# Guest driver. Xvfb is the capture target for nested KWin, never a host display.
set -eu
[ "$(id -u)" -eq 1000 ]
echo "H005 BEGIN"
id
export DISPLAY=:42 QT_QPA_PLATFORM=xcb KWIN_COMPOSE=Q QT_QUICK_BACKEND=software
export XKB_DEFAULT_LAYOUT=us XDG_CURRENT_DESKTOP=KDE LC_ALL=C.UTF-8 LANG=C.UTF-8
export QT_PLUGIN_PATH=/usr/lib/x86_64-linux-gnu/qt6/plugins XCURSOR_THEME=default
export RUST_BACKTRACE=1 RUST_LOG=warn

wait_for() {
    count=0
    until [ -e "$1" ]; do
        if [ "$count" -ge 25 ]; then
            echo "Timeout waiting for $1"
            tail -15 "$2"
            exit 2
        fi
        sleep .5
        count=$((count+1))
    done
}

Xvfb :42 -screen 0 1320x860x24 -nolisten tcp -noreset -extension GLX >/tmp/x.log 2>&1 &
wait_for /tmp/.X11-unix/X42 /tmp/x.log
xwininfo -root | head
/watch &
if [ -x /usr/bin/kwin_wayland ]; then
    export XDG_SESSION_TYPE=wayland
    kwin_wayland --x11-display :42 --no-lockscreen --width 1300 --height 840 \
        --socket qa-wayland >/tmp/kwin.log 2>&1 &
    wait_for "$XDG_RUNTIME_DIR/qa-wayland" /tmp/kwin.log
    tail -10 /tmp/kwin.log
    export WAYLAND_DISPLAY=qa-wayland WINIT_UNIX_BACKEND=wayland
    echo "WAYLAND session"
else
    export WINIT_UNIX_BACKEND=x11 XDG_SESSION_TYPE=x11
    echo "X11 session"
fi

app() {
    if [ "$XDG_SESSION_TYPE" = wayland ]; then
        unset DISPLAY
        export WAYLAND_DEBUG=client
    fi
    exec omaasus "$@"
}
call() {
    dest=$1 path=$2 method=$3
    shift 3
    gdbus call --session --dest "$dest" --object-path "$path" --method "$method" "$@"
}
owner() {
    call org.freedesktop.DBus /org/freedesktop/DBus \
        org.freedesktop.DBus.GetConnectionUnixProcessID io.github.Hieraphant.OmaAsus
}
check_windows() {
    kill -0 "$pid"
    result=$(owner)
    echo "Owner $result"
    [ "$result" = "(uint32 $pid,)" ]
    if [ "$XDG_SESSION_TYPE" = wayland ]; then
        opened=$(grep -cE 'xdg_surface#[0-9]+\.get_toplevel' /tmp/app.log || :)
        closed=$(grep -cE 'xdg_toplevel#[0-9]+\.destroy' /tmp/app.log || :)
        actual=$((opened-closed))
        grep -E 'set_title|xdg_toplevel#[0-9]+\.destroy|damage_buffer' /tmp/app.log | tail -5
    else
        xwininfo -root -tree > /tmp/windows
        head -15 /tmp/windows
        actual=$(grep -c 'OmaAsus' /tmp/windows || :)
    fi
    echo "Open windows $actual expected $1"
    [ "$actual" -eq "$1" ]
}
item() {
    call "$tray" /StatusNotifierItem "org.kde.StatusNotifierItem.$1" 0 0
}
menu() {
    call "$tray" /MenuBar com.canonical.dbusmenu.GetLayout 0 1 "['label']" | tee /tmp/menu
}
select_menu() {
    entry=$(sed -n "s/.*(\\([0-9][0-9]*\\), {['\"]label['\"]: <['\"]$1['\"]>}.*/\\1/p" /tmp/menu)
    [ -n "$entry" ]
    echo "Menu $entry $1"
    call "$tray" /MenuBar com.canonical.dbusmenu.Event "$entry" clicked "<0>" 0
}

# XTest on the private Xvfb target supplies input to nested KWin. The
# application itself runs on Wayland with no DISPLAY in its environment.
page() {
    echo "Navigate $1 $2 at $3 $4"
    /snap click "$3" "$4"
    # Allow the release, title change and compositor presentation to complete.
    sleep 5
    grep 'set_title' /tmp/app.log | tail -1 | grep -F " · $2"
    kill -0 "$pid"
    grep 'set_title' /tmp/app.log | tail -2
    echo "Capture $1 $2"
    /snap
}

app --simulate >/tmp/app.log 2>&1 &
pid=$!
echo "Started PID $pid"
wait_for /tmp/tray /tmp/app.log
tray=$(head -1 /tmp/tray)
# Allow several telemetry intervals for the charts to populate.
sleep 15
check_windows 1
call "$tray" /StatusNotifierItem org.freedesktop.DBus.Properties.Get \
    org.kde.StatusNotifierItem Id | grep 'omaasus-fa617nt'
menu
if [ "$XDG_SESSION_TYPE" = wayland ]; then
    page Main Processor 382 167
    page Main Graphics 560 167
    page Main Cooling 739 167
    page Main ASUS 916 167
    page Main Settings 1095 167
else
    echo "Capture Main Dashboard"
    /snap
fi
echo "CLI toggle"
(app toggle) >/tmp/toggle.log 2>&1
sleep 3
check_windows 2
if [ "$XDG_SESSION_TYPE" = wayland ]; then
    page Quick Processor 650 251
    page Quick Graphics 797 251
    page Quick Cooling 503 289
    page Quick ASUS 650 289
    page Quick Settings 797 289
else
    echo "Capture Quick Dashboard"
    /snap
fi
echo "Activating tray to close Quick"
item Activate
sleep 2
check_windows 1
if [ "$XDG_SESSION_TYPE" = wayland ]; then
    echo "Create local profile in Settings"
    /snap click 702 291
    sleep 2
    menu
    grep -q "New profile" /tmp/menu
    select_menu "New profile"
    sleep 2
    call "$tray" /MenuBar com.canonical.dbusmenu.GetLayout 0 1 "['label', 'toggle-state']" | tee /tmp/menuchecked
    grep -E 'New profile[^}]*toggle-state[^}]*<1>|toggle-state[^}]*<1>[^}]*New profile' /tmp/menuchecked
fi
echo "Closing main"
if [ "$XDG_SESSION_TYPE" = wayland ]; then /snap key; else /close; fi
sleep 2
check_windows 0
echo "Tray secondary to restore main"
item SecondaryActivate
sleep 2
check_windows 1
echo "Second instance main"
(app --simulate) >/tmp/second.log 2>&1
check_windows 1
menu
select_menu "Quit OmaAsus"
sleep 2
if kill -0 "$pid" 2>/dev/null; then
    echo "Still alive"
    tail -15 /tmp/app.log
    exit 13
fi
wait "$pid"
if owner >/tmp/owner 2>&1; then exit 14; fi
grep -q 'NameHasNoOwner' /tmp/owner
echo "H005 END"
~~~

### File snap.c

~~~c
#include <stdio.h>
#include <string.h>
#include <stdlib.h>
#include <unistd.h>
#include <zlib.h>
typedef void Display;
typedef unsigned long Window;
extern Display *XOpenDisplay(char *);
extern Window XDefaultRootWindow(Display *);
extern void *XGetImage(Display *, Window, int, int, unsigned int, unsigned int, unsigned long, int);
extern int XDisplayWidth(Display *, int);
extern int XDisplayHeight(Display *, int);
extern int XTestFakeKeyEvent(Display *, unsigned int, int, unsigned long);
extern int XTestFakeMotionEvent(Display *, int, int, int, unsigned long);
extern int XTestFakeButtonEvent(Display *, unsigned int, int, unsigned long);
extern int XFlush(Display *);
extern unsigned char XKeysymToKeycode(Display *, unsigned long);
int main(int argc, char **argv)
{
    if (!getenv("DISPLAY") || strcmp(getenv("DISPLAY"), ":42"))
        return 4;
    Display *d = XOpenDisplay(NULL);
    if (!d) {
        perror("display");
        return 1;
    }
    if (argc == 4 && !strcmp(argv[1], "click")) {
        int x = atoi(argv[2]), y = atoi(argv[3]);
        if (x <= 0 || y <= 0 || x >= XDisplayWidth(d, 0) || y >= XDisplayHeight(d, 0))
            return 5;
        if (!XTestFakeMotionEvent(d, 0, x, y, 0))
            return 6;
        XFlush(d);
        usleep(250000);
        if (!XTestFakeButtonEvent(d, 1, 1, 0) || !XTestFakeButtonEvent(d, 1, 0, 100))
            return 7;
        XFlush(d);
        usleep(250000);
        return 0;
    }
    if (argc == 2 && !strcmp(argv[1], "key")) {
        unsigned int a = XKeysymToKeycode(d, 0xffe9), f4 = XKeysymToKeycode(d, 0xffc1);
        XTestFakeKeyEvent(d, a, 1, 0);
        XTestFakeKeyEvent(d, f4, 1, 0);
        XTestFakeKeyEvent(d, f4, 0, 0);
        XTestFakeKeyEvent(d, a, 0, 0);
        XFlush(d);
        usleep(100000);
        return 0;
    }
    if (argc != 1)
        return 8;
    int w = XDisplayWidth(d, 0), h = XDisplayHeight(d, 0);
    typedef struct {
        int width, height, xoff, format;
        unsigned char *data;
        int order, unit, bitorder, pad, depth, stride, bpp;
    } XImage;
    XImage *im = XGetImage(d, XDefaultRootWindow(d), 0, 0, w, h, ~0UL, 2);
    if (!im || im->bpp != 32)
        return 2;
    uLong bytes = im->stride * h, avail = compressBound(bytes);
    unsigned char *buf = malloc(avail);
    if (compress2(buf, &avail, im->data, bytes, 1) != Z_OK)
        return 3;
    printf("IMAGE %d %d %d %lu\n", w, h, im->stride, avail);
    const char *b = "ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    for (int i = 0; i < avail; i += 3) {
        unsigned n = buf[i] << 16;
        if (i + 1 < avail)
            n += buf[i + 1] << 8;
        if (i + 2 < avail)
            n += buf[i + 2];
        putchar(b[(n >> 18) & 63]);
        putchar(b[(n >> 12) & 63]);
        putchar(i + 1 < avail ? b[(n >> 6) & 63] : '=');
        putchar(i + 2 < avail ? b[n & 63] : '=');
        if (i % 120 == 117)
            putchar('\n');
    }
    puts("\nENDIMAGE");
    return 0;
}
~~~

### File watch.c

~~~c
#include <stdio.h>
#include <string.h>
#include <unistd.h>
typedef void Conn;
typedef void Msg;
extern Conn *dbus_bus_get(int, void *);
extern int dbus_bus_request_name(Conn *, const char *, int, void *);
extern int dbus_connection_read_write(Conn *, int);
extern Msg *dbus_connection_pop_message(Conn *);
extern const char *dbus_message_get_sender(Msg *);
extern const char *dbus_message_get_member(Msg *);
extern const char *dbus_message_get_interface(Msg *);
extern int dbus_message_get_type(Msg *);
extern int dbus_message_get_args(Msg *, void *, ...);
extern Msg *dbus_message_new_method_return(Msg *);
extern void dbus_message_unref(Msg *);
extern int dbus_connection_send(Conn *, Msg *, void *);
extern void dbus_connection_flush(Conn *);
int main()
{
    Conn *c = dbus_bus_get(0, NULL);
    if (!c || dbus_bus_request_name(c, "org.kde.StatusNotifierWatcher", 4, NULL) != 1)
        return 2;
    puts("Watcher ready");
    fflush(stdout);
    while (dbus_connection_read_write(c, 100)) {
        Msg *m;
        while ((m = dbus_connection_pop_message(c))) {
            if (dbus_message_get_type(m) == 1) {
                const char *op = dbus_message_get_member(m), *id = NULL;
                printf("Watcher called %s\n", op);
                fflush(stdout);
                if (!strcmp(op, "RegisterStatusNotifierItem")
                    && dbus_message_get_args(m, NULL, 's', &id, 0)) {
                    FILE *f = fopen("/tmp/tray", "w");
                    const char *name = (*id == '/') ? dbus_message_get_sender(m) : id;
                    fprintf(f, "%s\n", name);
                    fclose(f);
                    printf("Tray %s\n", name);
                    fflush(stdout);
                }
                Msg *reply = dbus_message_new_method_return(m);
                dbus_connection_send(c, reply, NULL);
                dbus_connection_flush(c);
                dbus_message_unref(reply);
            }
            dbus_message_unref(m);
        }
    }
}
~~~
