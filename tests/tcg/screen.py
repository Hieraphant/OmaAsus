"""Guest-only capture of nested KWin's whole display. The client is Wayland only."""
import base64
import contextlib
import hashlib
import os
from pathlib import Path
import struct
import subprocess as sp
import sys
import tempfile
import time
import zlib

import dbus
import virtual

WIDTH, HEIGHT = 1800, 1080


def png_from_xwd(path):
    # Xvfb dumps XWD files in network byte order with little-endian BGRX pixels.
    data = path.read_bytes()
    h = struct.unpack_from(">25I", data)
    if h[1:6] != (7, 2, 24, WIDTH, HEIGHT) or h[7] != 0 or h[11:13] != (32, WIDTH * 4):
        raise ValueError(f"Unexpected XWD format {h}")
    pix = data[h[0] + h[19] * 12:]
    if len(pix) != WIDTH * HEIGHT * 4:
        raise ValueError("Incomplete framebuffer")
    rgb = bytearray(WIDTH * HEIGHT * 3)
    for i in range(3):
        rgb[i::3] = pix[2-i::4]
    stride = WIDTH * 3
    rows = b"".join(b"\0" + rgb[i:i+stride] for i in range(0, len(rgb), stride))

    def chunk(name, content):
        return struct.pack(">I", len(content)) + name + content + struct.pack(">I", zlib.crc32(name + content))

    header = struct.pack(">2I5B", WIDTH, HEIGHT, 8, 2, 0, 0, 0)
    return (b"\x89PNG\r\n\x1a\n" + chunk(b"IHDR", header) +
            chunk(b"IDAT", zlib.compress(rows, 3)) + chunk(b"IEND", b""))


@contextlib.contextmanager
def launch(cmd, **kwargs):
    with sp.Popen(cmd, **kwargs) as process:
        try:
            yield process
        finally:
            if process.poll() is None:
                process.terminate()
                try:
                    process.wait(timeout=10)
                except sp.TimeoutExpired:
                    process.kill()


def capture():
    if os.environ.get("OMAASUS_ISOLATED_ROOT") != str(Path.cwd()) or "DISPLAY" in os.environ:
        sys.exit("Expected a private session")
    # Only KWin receives an X display. Xvfb is its in-memory output backend.
    name = ":42"
    desktop = ["kwin_wayland", "--x11-display", name, "--no-lockscreen", "--no-kactivities",
               "--width", str(WIDTH), "--height", str(HEIGHT), "--socket", virtual.DISPLAY]
    target = ["Xvfb", name, "-screen", "0", f"{WIDTH}x{HEIGHT}x24", "-nolisten", "tcp",
              "-noreset", "-extension", "GLX", "-fbdir", str(Path.cwd())]
    with contextlib.ExitStack() as stack:
        (Path(os.environ["XDG_CONFIG_HOME"]) / "kwinrc").write_text(
            "[Compositing]\nBackend=QPainter\n[org.kde.kdecoration2]\nNoPlugin=true\n")
        x = stack.enter_context(launch(target))
        for _ in range(600):
            if Path("/tmp/.X11-unix/X42").is_socket():
                break
            if x.poll() is not None:
                sys.exit("Display initialization failed")
            time.sleep(0.05)
        env = dict(os.environ, DISPLAY=name, QT_QPA_PLATFORM="xcb")
        compositor = stack.enter_context(launch(desktop, env=env))
        virtual.WIDTH, virtual.HEIGHT = WIDTH, HEIGHT
        virtual.ready(compositor)
        virtual.observe_frames()
        bus = dbus.SessionBus(private=True)
        # Position the ordinary window on the guest desktop for an unobscured
        # view. Quick retains its native layer-shell placement and dimensions.
        manager = dbus.Interface(bus.get_object("org.kde.KWin", "/Scripting"), "org.kde.kwin.Scripting")
        script = Path("layout.js")
        script.write_text("""workspace.windowAdded.connect(w => {
            if (String(w.resourceClass) !== 'omaasus-qt' || !String(w.caption).startsWith('OmaAsus')) return;
            const rect = w.frameGeometry;
            rect.x = 16;
            rect.y = 16;
            w.frameGeometry = rect;
        });""")
        number = manager.loadScript(str(script.absolute()))
        if number < 0:
            sys.exit("Could not load the KWin placement script")
        dbus.Interface(bus.get_object("org.kde.KWin", f"/Scripting/Script{number}"), "org.kde.kwin.Script").run()
        binary = "/build/omaasus-qt"
        if Path("/test/plan").is_file():
            import benchmark
            benchmark.run(binary, Path("/test/plan").read_text())
            bus.close()
            return
        app = stack.enter_context(launch([binary]))
        service = "org.omaasus.QtHarness"
        if not virtual.wait_for(service, 30):
            sys.exit("No launcher")
        sp.run([binary, "--toggle"], timeout=120, check=True)
        if bus.call_blocking("org.freedesktop.DBus", "/org/freedesktop/DBus",
                             "org.freedesktop.DBus", "GetConnectionUnixProcessID", "s", (service,)) != app.pid:
            sys.exit("Owner changed")
        print("Capture PID", app.pid, os.environ["QT_QPA_PLATFORM"], flush=True)
        for _ in range(32):
            time.sleep(0.5)
            if any(p.poll() is not None for p in (x, compositor, app)):
                break
        print("Xvfb, KWin, app", x.poll(), compositor.poll(), app.poll(), flush=True)
        if any(p.poll() is not None for p in (x, compositor, app)):
            sys.exit("Desktop closed before capture")
        result = png_from_xwd(Path("Xvfb_screen0"))
        bus.close()
    print("QHFRAME", hashlib.sha256(result).hexdigest(), flush=True)
    encoded = base64.b64encode(result)
    for start in range(0, len(encoded), 1024):
        print("QHPNG", encoded[start:start+1024].decode("ascii"))
    print("Frame complete", flush=True)


if __name__ == "__main__":
    if os.getuid() != 1000 or not Path("/build/omaasus-qt.sha256").is_file():
        sys.exit("Guest only")
    if "--child" in sys.argv:
        capture()
    else:
        with tempfile.TemporaryDirectory(prefix="shot-") as directory:
            sys.exit(virtual.isolated(Path(directory), Path("/build"), False, True, child=Path(__file__)))
