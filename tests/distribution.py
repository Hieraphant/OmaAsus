"""Exercise the documented per-user package lifecycle on a disposable checkout."""
import argparse
from pathlib import Path
import shutil
import subprocess as sp
import sys
import tempfile

sys.dont_write_bytecode = True
from virtual import environment

SOURCE = Path(__file__).resolve().parents[1]
GUIDES = Path("Install-Build-Directions/Cuurent")
ARCHIVE = "omaasus-qt-x86_64-linux.tar.gz"
APP = "omaasus-qt"
ICON = "omaasus.svg"


def require(condition, detail):
    if not condition:
        raise RuntimeError(detail)


def exercise(root, build):
    env = environment(root)
    env.update(DBUS_SESSION_BUS_ADDRESS="disabled:", GIT_CONFIG_NOSYSTEM="1",
               GIT_ALLOW_PROTOCOL="file", GIT_TERMINAL_PROMPT="0")
    home = Path(env["HOME"])
    source = root / "fixture"
    checkout = home / "OmaAsus-Qt"
    release = home / "OmaAsus-Qt-Release"
    data = home / ".local/share"
    dest = data / APP
    link = home / ".local/bin" / APP
    entry = data / "applications/omaasus-qt-harness.desktop"

    def run(*args, cwd=root, fail=False):
        response = sp.run(args, cwd=cwd, env=env, capture_output=True, text=True, timeout=45)
        require(response.returncode == (1 if fail else 0), f"{args}: {response.stderr}")
        return response.stdout

    # Only the guides, icon and revision metadata enter the local Git fixture.
    revision = run("git", "rev-parse", "HEAD", cwd=SOURCE).strip() if (SOURCE / ".git").exists() else "source snapshot (no .git)"
    print("Source:", revision, "Local fixture only, same release binary for both installs.")
    run("git", "init", "-b", "Qt-Harness", source)
    for path in (GUIDES / "BUILD.md", GUIDES / "INSTALL.md", Path("resources") / ICON):
        (source / path).parent.mkdir(parents=True, exist_ok=True)
        shutil.copyfile(SOURCE / path, source / path)
    run("git", "add", ".", cwd=source)
    for path in (release, dest, link.parent, entry.parent):
        path.mkdir(parents=True)
    unrelated = [link.with_name("omaasus"), data / "omaasus/settings", home / "Omaasus/BUILD.md"]
    for path in unrelated:
        path.parent.mkdir(parents=True, exist_ok=True)
        path.write_text("preserve")

    def refresh():
        run("update-desktop-database", entry.parent)
        run("kbuildsycoca6", "--noincremental")

    for operation in ("install", "update"):
        run("git", "-c", "user.name=Fixture", "-c", "user.email=test@example.invalid",
            "commit", "--allow-empty", "-m", operation, cwd=source)
        if operation == "install":
            run("git", "clone", "--single-branch", "-b", "Qt-Harness", source, checkout)
        else:
            run("git", "pull", "--ff-only", "origin", "Qt-Harness", cwd=checkout)
            (dest / APP).write_bytes(b"stale payload")
        head = run("git", "rev-parse", "HEAD", cwd=checkout)
        require(head == run("git", "rev-parse", "HEAD", cwd=source), "checkout revision")
        (release / "REVISION").write_text(head)
        run("tar", "-czf", release / ARCHIVE, "-C", build, APP, "-C", checkout / "resources", ICON)
        run("install", "-m", "0644", checkout / GUIDES / "BUILD.md", checkout / GUIDES / "INSTALL.md", release)
        sums = run("sha256sum", ARCHIVE, "REVISION", "BUILD.md", "INSTALL.md", cwd=release)
        (release / "SHA256SUMS").write_text(sums)
        if operation == "install":
            archive = release / ARCHIVE
            clean = archive.read_bytes()
            archive.write_bytes(clean + b"corruption")
            require("FAILED" in run("sha256sum", "-c", "SHA256SUMS", cwd=release, fail=True), "corruption undetected")
            archive.write_bytes(clean)
            print("Passed: corrupted archive rejected by checksum check")
        run("sha256sum", "-c", "SHA256SUMS", cwd=release)
        run("tar", "-xzf", release / ARCHIVE, "-C", dest, APP, ICON)
        (dest / APP).chmod(0o755)
        if operation == "install":
            link.write_text("preserve")
            run("ln", "-sT", dest / APP, link, fail=True)
            require(link.read_text() == "preserve", "link collision overwrote existing command")
            link.unlink()
            run("ln", "-sT", dest / APP, link)
        require(link.readlink() == dest / APP and link.read_bytes() == (build / APP).read_bytes(), "target payload")
        require((dest / ICON).read_bytes() == (SOURCE / "resources" / ICON).read_bytes(), "icon mismatch")
        # Read only the desktop entry as data. Never run shell commands from a document.
        template = (release / "INSTALL.md").read_text().split("<<EOF\n", 1)[1].split("\nEOF\n", 1)[0]
        entry.write_text(template.replace("$HOME", str(home)) + "\n")
        run("desktop-file-validate", entry)
        lines = entry.read_text().splitlines()
        require(all(line in lines for line in (f'Exec="{link}"', f'Exec="{link}" --toggle', f"Icon={dest / ICON}")), "desktop paths")
        refresh()
        require("--toggle" in run(link, "--help"), "installed launcher help")
        print(f"Passed: {operation}, desktop entry and offscreen --help")
    print("Installed bytes (file sizes):", {p.name: p.stat().st_size for p in (dest / APP, dest / ICON, entry)},
          "link bytes:", link.lstat().st_size)
    for path in (link, entry, dest / APP, dest / ICON):
        path.unlink()
    dest.rmdir()
    refresh()
    for name in (ARCHIVE, "SHA256SUMS", "BUILD.md", "INSTALL.md", "REVISION"):
        (release / name).unlink()
    release.rmdir()
    shutil.rmtree(checkout)
    cache = home / ".cache/omaasus-qt-harness"
    if cache.exists():
        shutil.rmtree(cache)
    require(not any(home.rglob("omaasus-qt*")), "residual installed files")
    require(all(p.read_text() == "preserve" for p in unrelated), "unrelated user data changed")
    print("Passed: removal, optional cleanup and preservation of unrelated files")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("build", type=Path)
    args = parser.parse_args()
    with tempfile.TemporaryDirectory(prefix="oma-install-") as tmp:
        exercise(Path(tmp), args.build.resolve())
