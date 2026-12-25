"""Build a temporary Debian 13 amd64 initramfs and boot the Qt desktop tests on TCG."""
import argparse
import base64
from hashlib import sha256
import os
from pathlib import Path
import re
import shutil
import subprocess as sp
import sys
import tempfile

HERE = Path(__file__).resolve().parent
LIB = "usr/lib/x86_64-linux-gnu"
PLUGINS = f"{LIB}/qt6/plugins"


class Image:
    def __init__(self, root, stages):
        self.root = root
        self.stages = [*stages, Path("/")]
        self.binaries = []
        self.env = {"PATH": "/usr/bin:/bin", "LC_ALL": "C",
                    "LD_LIBRARY_PATH": ":".join(str(p / LIB) for p in stages)}

    def locate(self, name):
        for prefix in self.stages:
            path = prefix / name
            if path.is_file():
                return path
        raise FileNotFoundError(name)

    def copy(self, name, source=None, dynamic=True):
        path = self.root / name
        if path.exists():
            return
        src = source or self.locate(name)
        path.parent.mkdir(parents=True, exist_ok=True)
        shutil.copyfile(src, path)
        # Never transfer elevated mode bits, ACLs or file capabilities.
        path.chmod(0o755 if os.access(src, os.X_OK) else 0o644)
        if dynamic:
            self.binaries.append(src)

    def files(self, pattern, required=True):
        seen = False
        for prefix in self.stages:
            for src in prefix.glob(pattern):
                if src.is_file() and "__pycache__" not in src.parts and src.suffix != ".pyc":
                    seen = True
                    self.copy(src.relative_to(prefix), src, src.suffix == ".so")
        if required and not seen:
            raise FileNotFoundError(pattern)

    def libraries(self):
        # ldd resolves transitive dependencies of trusted build and Debian files.
        missing = set()
        for binary in sorted(set(self.binaries)):
            out = sp.check_output(["ldd", binary], text=True, env=self.env)
            for line in out.splitlines():
                match = re.match(r"\s*(\S+) => (.+) \(0x", line)
                if "=> not found" in line:
                    missing.add(line.split()[0])
                elif match:
                    self.copy(f"{LIB}/{match[1]}", Path(match[2]), False)
        if missing:
            raise RuntimeError("Missing libraries " + ", ".join(sorted(missing)))

    def build(self, build, screen, benchmark=None, helper=None, baseline=None):
        for directory in ("dev", "proc", "sys", "tmp", "run", "etc/fonts", "var/tmp", "usr/lib64",
                          "usr/share/icons/default"):
            (self.root / directory).mkdir(parents=True, exist_ok=True)
        for link, target in (("lib", "usr/lib"), ("lib64", "usr/lib64"), ("bin", "usr/bin"),
                             ("usr/bin/sh", "busybox"), ("usr/bin/python3", "python3.13")):
            path = self.root / link
            path.parent.mkdir(parents=True, exist_ok=True)
            path.symlink_to(target)
        for file, content in {
            "etc/passwd": "root:x:0:0:root:/root:/bin/sh\ntest:x:1000:1000:test:/tmp:/bin/sh",
            "etc/group": "root:x:0:\ntest:x:1000:",
            "etc/machine-id": "47815a00dd8041a098a3776cc994b19e",
            "etc/hosts": "127.0.0.1 localhost",
            "usr/share/icons/default/index.theme": "[Icon Theme]\nInherits=Adwaita",
            "etc/fonts/fonts.conf": "<fontconfig><dir>/usr/share/fonts</dir><cachedir>/tmp/fc</cachedir></fontconfig>",
        }.items():
            (self.root / file).write_text(content + "\n")
        self.copy("init", HERE / "init", False)
        (self.root / "init").chmod(0o755)
        self.copy("test/start.py", HERE / "start.py", False)
        self.copy("test/tcg/geometry.js", HERE / "geometry.js", False)
        for script in ("virtual.py", "launcher.sh", "tray.py"):
            self.copy("test/" + script, HERE.parent / script, False)
        programs = {"omaasus-qt": build/"omaasus-qt", "desktop-test": build/"desktop-test"}
        if helper:
            programs.update({"mock-test": build/"mock-test", "hardware-test": helper.resolve()})
        if baseline:
            programs["baseline/omaasus-qt"] = baseline.resolve()
        for name, binary in programs.items():
            digest = sha256(binary.read_bytes()).hexdigest()
            self.copy("build/" + name, binary)
            (self.root / "build" / (name + ".sha256")).write_text(digest)
            print("Host", name, digest, flush=True)
        self.copy("usr/lib64/ld-linux-x86-64.so.2", dynamic=False)
        self.copy("usr/bin/busybox", dynamic=False)
        for name in ("python3.13", "dbus-run-session", "dbus-daemon", "gdbus", "setpriv",
                     "kwin_wayland", "wayland-info", "kbuildsycoca6"):
            self.copy("usr/bin/" + name)
        for pattern in ("usr/lib/python3.13/**/*", "usr/lib/python3/dist-packages/gi/**/*",
                        "usr/lib/python3/dist-packages/dbus/**/*", "usr/lib/python3/dist-packages/_dbus*.so",
                        f"{LIB}/girepository-1.0/G*.typelib", "usr/share/X11/xkb/**/*",
                        "usr/lib/locale/C.utf8/**/*", "usr/share/X11/locale/compose.dir",
                        "usr/share/X11/locale/locale.dir", "usr/share/X11/locale/locale.alias",
                        "usr/share/X11/locale/en_US.UTF-8/Compose", "usr/share/icons/Adwaita/index.theme",
                        "usr/share/fonts/truetype/dejavu/DejaVuSans*.ttf", "usr/share/icons/Adwaita/cursors/*",
                        f"{LIB}/qt6/qml/QtQml/**/*", f"{LIB}/qt6/qml/QtQuick/**/*",
                        f"{LIB}/qt6/qml/QtCore/**/*"):
            self.files(pattern)
        for pattern in ("platforms/libqwayland*.so", "platforms/libqoffscreen.so", "imageformats/libqsvg.so",
                        "wayland-shell-integration/libxdg-shell.so", "wayland-shell-integration/liblayer-shell.so",
                        "wayland-decoration-client/*.so",
                        "kf6/kwindowsystem/*Wayland*.so"):
            self.files(f"{PLUGINS}/{pattern}")
        for pattern in ("iconengines/libqsvgicon.so", "org.kde.kdecoration3/org.kde.breeze.so",
                        "kf6/packagestructure/kwin*.so", "org.kde.kglobalacceld.platforms/*wayland*.so"):
            self.files(f"{PLUGINS}/{pattern}", required=False)
        if benchmark:
            self.copy("build/generic/libqhframe.so", build / "generic/libqhframe.so")
            self.copy("test/benchmark.py", HERE / "benchmark.py", False)
            (self.root / "test/plan").write_text(benchmark)
        if screen or benchmark:
            self.copy("test/screen.py", HERE / "screen.py", False)
            self.copy("usr/bin/Xvfb")
            self.copy("usr/bin/xkbcomp")
            self.files(f"{PLUGINS}/platforms/libqxcb.so")
            self.files("usr/share/X11/rgb.txt")
            self.files("usr/share/X11/XErrorDB")
        self.libraries()

    def archive(self, dest):
        paths = b"".join(os.fsencode(str(p.relative_to(self.root))) + b"\0"
                         for p in sorted(self.root.rglob("*")))
        with dest.open("wb") as stream:
            sp.run([self.locate("usr/bin/cpio"), "--null", "--create", "--quiet",
                    "--format=newc", "--owner=0:0"], input=paths, cwd=self.root, check=True, stdout=stream)
        print("Guest archive bytes", dest.stat().st_size, flush=True)


def check_frames(frames):
    # Require the same process to have displayed main and Quick. KWin
    # decorates the main window, so only Quick has exact geometry here.
    targets = {"desktop-test": {(12, 12, 360, 410), (720, 12, 360, 410), (1428, 12, 360, 410),
                                (1324, 16, 460, 510)},
               "omaasus-qt": {(1224, 16, 560, 1040)}}
    for name, required in targets.items():
        if not any("main" in seen and required <= seen
                   for (binary, pid), seen in frames.items() if binary == name):
            print("Missing KWin frames for", name, "expected main and", sorted(required))
            return False
        print("Passed KWin geometry for", name, sorted(required))
    return True


def run(args, work):
    image = Image(work / "root", [p.resolve() for p in args.stage])
    names = ("Dashboard", "Processor", "Graphics", "Cooling-Custom", "ASUS", "Settings", "Failure", "Retry", "Processor-APU")
    captured = []
    plan = "mock-gallery" if args.mock else "gallery" if args.gallery else args.benchmark
    if args.compare_startup:
        plan = "compare"
    image.build(args.build.resolve(), args.screen, plan, args.helper_test, args.compare_startup)
    archive = work / "guest.cpio"
    image.archive(archive)
    if args.prepare_only:
        return 0
    # Qt 6.8.2's raster path in KWin faults on an emulated AVX2 masked
    # load during the extra 360x410 placement probes. Keep the capture
    # and timing model unchanged on the nested QPainter output.
    cpu = "max" if args.screen or plan else "Nehalem"
    cmd = [image.locate("usr/bin/qemu-system-x86_64"), "-machine", "pc", "-accel", "tcg",
           "-cpu", cpu, "-smp", "3", "-m", "2560", "-nodefaults", "-no-user-config",
           "-nic", "none", "-display", "none", "-monitor", "none", "-serial", "stdio",
           "-no-reboot", "-bios", image.locate("usr/share/seabios/bios-256k.bin"),
           "-L", image.locate("usr/share/qemu/linuxboot_dma.bin").parent,
           "-kernel", args.kernel.resolve(), "-initrd", archive,
           "-append", "console=ttyS0 quiet loglevel=4 random.trust_cpu=on panic=1"]
    with sp.Popen(cmd, cwd=work, env=image.env, stdin=sp.DEVNULL,
                  stdout=sp.PIPE, stderr=sp.STDOUT) as qemu:
        code = None
        frames = {}
        png = bytearray()
        expected = None
        for line in qemu.stdout:
            if (args.screen or args.gallery) and line.startswith(b"QHPNG "):
                png.extend(base64.b64decode(line[6:].strip(), validate=True))
                continue
            if line.startswith(b"QHFRAME "):
                expected = line.split()[1].decode()
            if args.gallery and line.startswith(b"Frame complete "):
                index = int(line.split()[-1])
                if index != len(captured) or expected != sha256(png).hexdigest():
                    raise ValueError("Corrupt or out-of-order frame")
                captured.append(bytes(png))
                png.clear()
            sys.stdout.buffer.write(line)
            sys.stdout.buffer.flush()
            match = re.fullmatch(rb"OMAASUS_GUEST_EXIT=(\d+)", line.strip())
            if match:
                code = int(match[1])
            frame = re.search(rb"OmaAsusFrame (\d+) (-?\d+) (-?\d+) (\d+) (\d+) (desktop-test|omaasus-qt) (.*)", line)
            if frame:
                seen = frames.setdefault((frame[6].decode(), int(frame[1])), set())
                if frame[7].startswith(b"OmaAsus "):
                    seen.add("main")
                else:
                    seen.add(tuple(map(int, frame.groups()[1:5])))
        if qemu.wait() or code is None:
            return 1
        if code == 0 and args.compare_startup:
            return 0 if sum("main" in seen for seen in frames.values()) == 12 else 1
        if code == 0 and (args.benchmark or args.gallery):
            pairs = [rects for (name, _), rects in frames.items() if name == "omaasus-qt"]
            if not any("main" in rects and (1324, 16, 460, 510) in rects for rects in pairs):
                print("Missing benchmark geometry", pairs)
                return 1
            if args.gallery:
                if len(captured) != len(names):
                    return 1
                args.gallery.mkdir(parents=True, exist_ok=True)
                for i, (name, content) in enumerate(zip(names, captured), 1):
                    with (args.gallery / f"{i}-{name}.png").open("xb") as out:
                        out.write(content)
            return 0
        if code == 0 and args.screen:
            if expected != sha256(png).hexdigest() or not any(
                "main" in seen and (1224, 16, 560, 1040) in seen
                for (binary, pid), seen in frames.items() if binary == "omaasus-qt"
            ):
                print("Missing or corrupt frame, or both windows were not observed")
                return 1
            with args.screen.open("xb") as out:
                out.write(png)
            return 0
        if code == 0 and not check_frames(frames):
            return 1
        return code


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("build", type=Path)
    parser.add_argument("--kernel", required=True, type=Path)
    parser.add_argument("--stage", action="append", type=Path, default=[],
                        help="additional extracted Debian package tree, searched before /")
    parser.add_argument("--prepare-only", action="store_true", help="check guest assembly without booting")
    parser.add_argument("--mock", action="store_true", help="use isolated H009 hardware for --gallery")
    parser.add_argument("--helper-test", type=Path, help="trusted H009 Rust test binary for the private desktop boot")
    mode = parser.add_mutually_exclusive_group()
    mode.add_argument("--compare-startup", type=Path, metavar="BASELINE",
                      help="alternate the current and an earlier trusted release for startup only")
    mode.add_argument("--gallery", type=Path, help="capture nine release states in the specified directory")
    mode.add_argument("--benchmark", choices=("sync", "full", "probe"), help="instrument the release inside nested KWin")
    mode.add_argument("--screen", type=Path, help="capture the release in a separate nested KWin boot")
    args = parser.parse_args()
    if (args.mock and not args.gallery) or (args.helper_test and (args.gallery or args.screen or args.benchmark or args.compare_startup)):
        parser.error("Use --mock only with --gallery, and --helper-test only in desktop boots")
    if os.geteuid() == 0:
        parser.error("Run as a regular user")
    if not args.kernel.is_file():
        parser.error("Expected a Linux bzImage at --kernel")
    with tempfile.TemporaryDirectory(prefix="omaasus-tcg-") as tmp:
        sys.exit(run(args, Path(tmp)))
