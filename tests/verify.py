"""Build from this checkout in disposable user directories, then run independent suites."""
import argparse
import os
from pathlib import Path
import shutil
import subprocess as sp
import sys
import tempfile

sys.dont_write_bytecode = True
from virtual import BLOCKED, environment

TESTS = Path(__file__).resolve().parent
SOURCE = TESTS.parent


def development(root):
    env = environment(root)
    for key in ("CMAKE_PREFIX_PATH", "PKG_CONFIG_PATH"):
        if key in os.environ:
            env[key] = os.environ[key]
    # Resolve any existing Rust toolchain before changing HOME. No rustup
    # initialization or toolchain installs in the temporary home.
    if shutil.which("rustup"):
        result = sp.run(["rustup", "which", "cargo"], capture_output=True, text=True)
        if result.returncode == 0:
            env["PATH"] = str(Path(result.stdout.strip()).parent) + os.pathsep + env["PATH"]
    # Use the same Cargo cache and network settings as the documented build.
    # A staged directory source can supply the crates for an offline run.
    for key in ("CARGO_NET_OFFLINE", "CARGO_HTTP_CAINFO", "HTTPS_PROXY", "HTTP_PROXY", "NO_PROXY"):
        if key in os.environ:
            env[key] = os.environ[key]
    env.update(CARGO_HOME=os.environ.get("CARGO_HOME", str(Path.home() / ".cargo")),
               DBUS_SESSION_BUS_ADDRESS="disabled:", QT_SCALE_FACTOR="1")
    return env


def verify(root, offscreen):
    env = development(root)
    build = root / "build"
    for cmd in (["cmake", "-S", SOURCE, "-B", build, "-G", "Ninja",
                 "-DCMAKE_BUILD_TYPE=Release", "-DENABLE_PLASMA=ON", "-DBUILD_TESTING=ON",
                 "-DCMAKE_REQUIRE_FIND_PACKAGE_LayerShellQt=ON",
                 "-DCMAKE_REQUIRE_FIND_PACKAGE_KF6GlobalAccel=ON"],
                ["cmake", "--build", build, "--parallel", "4", "--target", "all", "workload"]):
        sp.run(cmd, env=env, cwd=root, check=True, timeout=900)
    # The separate virtual runner preflights Unix sockets before starting a bus.
    cases = [
        ("offscreen", ["ctest", "--test-dir", build, "-R", "^(telemetry|windows|scaled|recorder)$",
                       "--no-tests=error", "--output-on-failure"]),
        ("distribution", [sys.executable, TESTS / "distribution.py", build]),
        ("measurements", [sys.executable, TESTS / "measure.py", build]),
    ]
    if not offscreen:
        cases.append(("private bus", [sys.executable, TESTS / "virtual.py", build, "--bus-only"]))
        cases.append(("desktop", [sys.executable, TESTS / "virtual.py", build]))
    status = 0
    for name, cmd in cases:
        try:
            code = sp.run(cmd, env=env, cwd=root, timeout=450).returncode
        except (OSError, sp.TimeoutExpired) as exc:
            print(exc, file=sys.stderr)
            code = 1
        print(name, {0: "Passed", BLOCKED: "Blocked"}.get(code, "Failed"), flush=True)
        if code:
            status = BLOCKED if code == BLOCKED and status != 1 else 1
    return status


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--offscreen", action="store_true", help="omit virtual desktop tests")
    args = parser.parse_args()
    with tempfile.TemporaryDirectory(prefix="oma-") as path:
        sys.exit(verify(Path(path), args.offscreen))
