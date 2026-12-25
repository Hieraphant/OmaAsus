"""Guest entry point after the boot-time UID change. No live hardware mode."""
import hashlib
import os
from pathlib import Path
import subprocess
import sys

if os.getuid() != 1000 or os.geteuid() != 1000 or os.getgid() != 1000 or os.getgroups():
    sys.exit("Expected the disposable desktop account")
status = dict(line.split(":", 1) for line in Path("/proc/self/status").read_text().splitlines())
if int(status["CapEff"], 16) or int(status["NoNewPrivs"]) != 1:
    sys.exit("Unexpected test privileges")
if set(os.listdir("/sys/class/net")) - {"lo"}:
    sys.exit("Unexpected network interface")
print(f"Offline TCG desktop uid={os.getuid()} gid={os.getgid()}", flush=True)
for name in ("omaasus-qt", "desktop-test"):
    binary = Path("/build") / name
    digest = hashlib.sha256(binary.read_bytes()).hexdigest()
    if digest != binary.with_suffix(".sha256").read_text():
        sys.exit(f"Guest hash mismatch for {name}")
    print("Guest verified", name, digest, flush=True)

if Path("/test/screen.py").is_file():
    sys.exit(subprocess.call([sys.executable, "-B", "/test/screen.py"]))

suite = [sys.executable, "-B", "/test/virtual.py", "/build", "--slow"]
print("Checking the offscreen launcher on its own bus", flush=True)
result = subprocess.call([*suite, "--bus-only"])
if result:
    sys.exit(result)
print("Checking Wayland in a fresh session", flush=True)
sys.exit(subprocess.call([*suite, "--frames"]))
