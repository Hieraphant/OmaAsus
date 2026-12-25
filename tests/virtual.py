"""Run the desktop checks under a private bus and KWin, or only the bus checks."""
import argparse
import os
from pathlib import Path
import re
import shutil
import signal
import socket
import subprocess as sp
import sys
import tempfile
import time
from urllib.parse import quote, unquote

HERE = Path(__file__).resolve().parent
PYTHON = "/usr/bin/python3"  # Kubuntu's python3-dbus and python3-gi
DISPLAY = "wayland-omaasus-test"
WIDTH, HEIGHT = 1800, 1080
BLOCKED = 77


def probe(directory):
    path = str(directory / "probe")
    with socket.socket(socket.AF_UNIX) as server, socket.socket(socket.AF_UNIX) as client:
        server.settimeout(2)
        client.settimeout(2)
        server.bind(path)
        server.listen(1)
        client.connect(path)
        server.accept()[0].close()
    os.unlink(path)


def environment(root):
    # Retain explicitly staged libraries and tools, never a login session's bus or display.
    env = {k: os.environ[k] for k in ("PATH", "LD_LIBRARY_PATH", "QT_PLUGIN_PATH",
           "QML_IMPORT_PATH", "QML2_IMPORT_PATH", "KWIN_COMPOSE", "XCURSOR_THEME") if k in os.environ}
    home = root / "Test User"
    paths = dict(HOME=home, XDG_CONFIG_HOME=home / ".config", XDG_CACHE_HOME=home / ".cache",
                 XDG_DATA_HOME=home / ".local/share", XDG_STATE_HOME=home / ".local/state",
                 XDG_RUNTIME_DIR=root / "run", TMPDIR=root / "tmp")
    for key, path in paths.items():
        path.mkdir(mode=0o700, parents=True)
        env[key] = str(path)
    env.update(LC_ALL="C.UTF-8", XDG_CURRENT_DESKTOP="KDE", KDE_SESSION_VERSION="6",
               DBUS_SYSTEM_BUS_ADDRESS="disabled:", LIBGL_ALWAYS_SOFTWARE="1",
               QT_QUICK_BACKEND="software", QT_QPA_PLATFORM="offscreen")
    return env


def private_bus_config(root):
    address = "unix:path=" + quote(str(root / "bus"))
    # No activation directories. Only processes started by this test provide services.
    config = root / "bus.conf"
    config.write_text(f"""<busconfig>
      <type>session</type><listen>{address}</listen><auth>EXTERNAL</auth>
      <policy context="default">
        <allow own="*"/><allow send_destination="*"/><allow receive_sender="*"/>
      </policy>
    </busconfig>""")
    return config


def isolated(root, build, bus_only, slow=False, frames=False, child=None):
    try:
        probe(root)
    except OSError as error:
        print(f"Blocked: Unix stream socket preflight: {error}")
        return BLOCKED

    tools = ["dbus-run-session", "dbus-daemon", "gdbus", PYTHON]
    if not bus_only:
        tools.extend(["kwin_wayland", "wayland-info"])
    missing = [tool for tool in tools if not shutil.which(tool)]
    if missing:
        print("Blocked: missing", *missing)
        return BLOCKED

    env = environment(root)
    env["OMAASUS_ISOLATED_ROOT"] = str(root)
    if slow:
        # TCG may spend tens of seconds in the loader alone.
        env["OMAASUS_TEST_SLOW"] = "1"
    if not bus_only:
        env.update(QT_QPA_PLATFORM="wayland", XDG_SESSION_TYPE="wayland", WAYLAND_DISPLAY=DISPLAY)

    config = private_bus_config(root)
    cmd = ["dbus-run-session", f"--config-file={config}", "--", PYTHON,
           child or Path(__file__).resolve(), build, "--child"]
    if bus_only:
        cmd.append("--bus-only")
    if frames:
        cmd.append("--frames")
    proc = sp.Popen(cmd, env=env, cwd=root, start_new_session=True)
    try:
        return proc.wait(timeout=1800 if slow else 390)
    finally:
        # Catch descendants left behind by a failed or interrupted test.
        for sig in (signal.SIGTERM, signal.SIGKILL):
            try:
                os.killpg(proc.pid, sig)
            except ProcessLookupError:
                break
            time.sleep(0.3)
        proc.wait(timeout=5)


def budget(seconds):
    return seconds * 6 if os.environ.get("OMAASUS_TEST_SLOW") == "1" else seconds


def wait_for(name, seconds):
    seconds = budget(seconds)
    return sp.run(["gdbus", "wait", "--session", "--timeout", str(seconds), name],
                  timeout=seconds + 2).returncode == 0


def ready(kwin):
    if not wait_for("org.kde.KWin", 60):
        raise RuntimeError("KWin did not acquire its bus name")
    path = Path(os.environ["XDG_RUNTIME_DIR"]) / DISPLAY
    for _ in range(100):
        if kwin.poll() is not None:
            raise RuntimeError(f"KWin exited with {kwin.returncode}")
        if path.is_socket():
            break
        time.sleep(0.05)
    else:
        raise RuntimeError("KWin did not create its private Wayland socket")
    info = sp.check_output(["wayland-info"], text=True, timeout=budget(10))
    if "wl_output" not in info or not re.search(rf"width:\s*{WIDTH}\b.*height:\s*{HEIGHT}\b", info):
        raise RuntimeError("unexpected virtual output dimensions")
    print(f"Passed: KWin {DISPLAY} {WIDTH}x{HEIGHT}", flush=True)
    shortcuts = wait_for("org.kde.kglobalaccel", 5)
    print("KGlobalAccel service:", "ready" if shortcuts else "unavailable", flush=True)
    return shortcuts


def desktop(cmd):
    # Capture only this test client's protocol. Keep Qt diagnostics visible.
    with tempfile.TemporaryFile(mode="w+t", errors="replace") as trace:
        try:
            result = sp.run(cmd, env=dict(os.environ, WAYLAND_DEBUG="client"),
                            timeout=budget(90), stderr=trace).returncode
        finally:
            trace.seek(0)
            requests = []
            for line in trace:
                if not re.match(r"^\[\s*\d+\.\d+\]", line) or ".error(" in line:
                    sys.stderr.write(line)
                elif " -> " in line:
                    requests.append(line)
    if result not in (0, BLOCKED):
        return result
    if not requests:
        print("Blocked: Wayland client tracing unavailable")
        return BLOCKED

    # zwlr_layer_surface_v1 uses bit masks and margins in top/right/bottom/left order.
    quick = {}
    seen = set()
    for line in requests:
        new = re.search(r"\.get_layer_surface\(new id zwlr_layer_surface_v1([#@]\d+),", line)
        if new:
            quick.pop(new[1], None)
            if '"fa617nt-quick"' in line:
                quick[new[1]] = {}
        request = re.search(r"zwlr_layer_surface_v1([#@]\d+)\.set_(anchor|margin)\(([^)]*)\)", line)
        if request and request[1] in quick:
            props = quick[request[1]]
            props[request[2]] = request[3].replace(" ", "")
            if len(props) == 2:
                seen.add((props["anchor"], props["margin"]))
    required = {("5", "12,0,0,12"), ("1", "12,0,0,0"), ("9", "12,12,0,0")}
    if not quick and result == BLOCKED:
        return BLOCKED
    if not required.issubset(seen):
        print("Failed: missing Quick Wayland anchor/margin requests", sorted(required - seen))
        return 1
    print("Passed: Quick left, center and right layer-shell requests with margins")
    return result


def observe_frames():
    import dbus
    bus = dbus.SessionBus(private=True)
    try:
        manager = dbus.Interface(bus.get_object("org.kde.KWin", "/Scripting"), "org.kde.kwin.Scripting")
        number = manager.loadScript(str(HERE / "tcg" / "geometry.js"))
        if number < 0:
            raise RuntimeError("Could not load KWin geometry observer")
        observer = bus.get_object("org.kde.KWin", f"/Scripting/Script{number}")
        dbus.Interface(observer, "org.kde.kwin.Script").run()
    finally:
        bus.close()


def session(build, bus_only, frames=False):
    expected = "unix:path=" + str(Path.cwd() / "bus")
    address = os.environ.get("DBUS_SESSION_BUS_ADDRESS", "").split(",")[0]
    if os.environ.pop("OMAASUS_ISOLATED_ROOT", None) != str(Path.cwd()) or unquote(address) != expected:
        raise RuntimeError("refusing a non-test session bus")
    if not wait_for("org.freedesktop.DBus", 5):
        raise RuntimeError("private session bus is not responding")
    os.environ["OMAASUS_PRIVATE_SESSION"] = "1"
    print("Passed: private session bus", flush=True)
    app = build / "omaasus-qt"
    checks = [("launcher", ["sh", "-x", HERE / "launcher.sh", app])]
    status = 0
    kwin = None
    try:
        if not bus_only:
            kwin = sp.Popen(["kwin_wayland", "--virtual", "--no-lockscreen",
                             "--no-kactivities", "--width", str(WIDTH),
                             "--height", str(HEIGHT), "--socket", DISPLAY])
            if not ready(kwin):
                status = BLOCKED
            if sp.run([PYTHON, "-c", "import dbus; from gi.repository import GLib"], timeout=budget(10)).returncode:
                print("Blocked: simulated tray needs python3-dbus and python3-gi", flush=True)
                status = BLOCKED
            else:
                checks.append(("simulated tray", [PYTHON, HERE / "tray.py", app]))
                if frames:
                    observe_frames()
                    os.environ["OMAASUS_CHECK_FRAMES"] = "1"
            if (build / "mock-test").is_file():
                checks.insert(0, ("shared hardware mock", [build / "mock-test"]))
            checks.insert(0, ("desktop", [build / "desktop-test"]))
        for name, cmd in checks:
            print("Starting", name, flush=True)
            try:
                code = desktop(cmd) if name == 'desktop' else sp.run(cmd, timeout=budget(90)).returncode
            except sp.TimeoutExpired as error:
                print(f"Failed: {name} timed out: {error}", flush=True)
                code = 1
            if kwin and kwin.poll() is not None:
                raise RuntimeError(f"KWin exited during {name} with status {kwin.returncode}")
            print({0: "Passed", BLOCKED: "Blocked"}.get(code, "Failed"), name, flush=True)
            if code and status != 1:
                status = BLOCKED if code == BLOCKED else 1
        return status
    finally:
        if kwin and kwin.poll() is None:
            kwin.terminate()
            try:
                kwin.wait(timeout=5)
            except sp.TimeoutExpired:
                kwin.kill()
                kwin.wait()


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("build", type=Path)
    parser.add_argument("--bus-only", action="store_true", help="test just the launcher offscreen")
    parser.add_argument("--slow", action="store_true", help="extend service waits on emulated CPUs")
    parser.add_argument("--frames", action="store_true", help="observe frame geometry on virtual KWin")
    parser.add_argument("--child", action="store_true", help=argparse.SUPPRESS)
    args = parser.parse_args()
    if args.frames and args.bus_only:
        parser.error("--frames requires the private KWin session")
    if args.child:
        return session(args.build, args.bus_only, args.frames)
    with tempfile.TemporaryDirectory(prefix="oma-") as root:
        return isolated(Path(root), args.build.resolve(), args.bus_only, args.slow, args.frames)


if __name__ == "__main__":
    signal.signal(signal.SIGTERM, signal.default_int_handler)
    try:
        sys.exit(main())
    except (OSError, RuntimeError, sp.SubprocessError, KeyboardInterrupt) as error:
        print(f"Failed: {error}", file=sys.stderr)
        sys.exit(1)
