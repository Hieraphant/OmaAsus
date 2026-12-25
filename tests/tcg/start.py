"""Guest entry point after the boot-time UID change. No live hardware mode."""
import hashlib
import os
from pathlib import Path
import subprocess
import sys
import tempfile

import virtual

if os.getuid() != 1000 or os.geteuid() != 1000 or os.getgid() != 1000 or os.getgroups():
    sys.exit("Expected the disposable desktop account")
status = dict(line.split(":", 1) for line in Path("/proc/self/status").read_text().splitlines())
if int(status["CapEff"], 16) or int(status["NoNewPrivs"]) != 1:
    sys.exit("Unexpected test privileges")
if set(os.listdir("/sys/class/net")) - {"lo"}:
    sys.exit("Unexpected network interface")
print(f"Offline TCG desktop uid={os.getuid()} gid={os.getgid()}", flush=True)
hardware = Path("/build/hardware-test")
programs = ["omaasus-qt", "desktop-test"]
if Path("/build/baseline/omaasus-qt").is_file():
    programs.append("baseline/omaasus-qt")
if hardware.is_file():
    programs.extend(["mock-test", "hardware-test"])
for name in programs:
    binary = Path("/build") / name
    digest = hashlib.sha256(binary.read_bytes()).hexdigest()
    if digest != binary.with_suffix(".sha256").read_text():
        sys.exit(f"Guest hash mismatch for {name}")
    print("Guest verified", name, digest, flush=True)

if Path("/test/screen.py").is_file():
    sys.exit(subprocess.call([sys.executable, "-B", "/test/screen.py"]))

if hardware.is_file():
    # This is the upstream test binary with a synthetic authority, system
    # services and virtual hardware, never the installed system helper.
    with tempfile.TemporaryDirectory() as directory:
        root = Path(directory)
        config = virtual.private_bus_config(root)
        test_name = "protocol::tests::private_session_mock_helper"
        test = subprocess.run(["dbus-run-session", f"--config-file={config}", "--",
                               hardware, "--ignored", "--exact", test_name],
                              env=dict(virtual.environment(root), FA617NT_PRIVATE_TEST="1"),
                              stdout=subprocess.PIPE, text=True, timeout=120)
        print(test.stdout, flush=True)
        if test.returncode or f"test {test_name} ... ok" not in test.stdout.splitlines():
            sys.exit("H009 private helper test failed or missing")
suite = [sys.executable, "-B", "/test/virtual.py", "/build", "--slow"]
print("Checking the offscreen launcher on its own bus", flush=True)
result = subprocess.call([*suite, "--bus-only"])
if result:
    sys.exit(result)
print("Checking Wayland in a fresh session", flush=True)
sys.exit(subprocess.call([*suite, "--frames"]))
