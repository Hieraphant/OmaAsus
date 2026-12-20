"""Compare a Kubuntu amd64 inventory against Qt-Harness package names.

Use dpkg -l, apt list --installed, or a desktop manifest.
Reports presence only, without resolving versions, dependencies or rustup.
"""

import argparse
import re
from pathlib import Path

GROUPS = {
    "Checkout": "git",
    "Compile with Plasma": (
        "build-essential cmake ninja-build cargo rustc qt6-declarative-dev "
        "liblayershellqtinterface-dev libkf6globalaccel-dev"
    ),
    "Run on Plasma Wayland": (
        "libqt6widgets6 libqt6waylandclient6 libqt6wlshellintegration6 "
        "qml6-module-qtquick-controls qml6-module-qtquick-layouts qt6-svg-plugins "
        "liblayershellqtinterface6 layer-shell-qt libkf6globalaccel6"
    ),
    "Menu installation": "desktop-file-utils libkf6service-bin",
    "Test utilities": "python3",
    "Private bus and tray tests": "dbus-daemon libglib2.0-bin python3-dbus python3-gi",
    "Virtual compositor tests": "kwin-wayland wayland-utils libgl1-mesa-dri",
}


def installed(lines):
    names = set()
    for line in lines:
        fields = line.replace("|", " ").replace("`", "").split()
        if fields and fields[0] in ("ii", "hi", "-", "*"):
            fields.pop(0)
        if not fields or fields[0] in ("rc", "un", "iU", "iF"):
            continue
        name, _, suite = fields[0].partition("/")
        if suite and ("[installed" not in line or "i386" in fields):
            continue
        package, _, arch = name.partition(":")
        if arch in ("", "amd64", "all") and re.fullmatch(r"[a-z0-9][a-z0-9+.-]+", package):
            names.add(package)
    return names


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("inventory", type=Path)
    args = parser.parse_args()
    names = installed(args.inventory.read_text(encoding="utf-8-sig").splitlines())
    if not names.intersection("bash coreutils dpkg apt libc6".split()):
        parser.error("No base packages detected. Use a complete installed package list.")
    print("Named packages absent from the inventory (versions and dependencies unchecked)")
    for group, packages in GROUPS.items():
        missing = [pkg for pkg in packages.split() if pkg not in names]
        print(f"{group}: {' '.join(missing) or 'none'}")


if __name__ == "__main__":
    main()
