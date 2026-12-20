# OmaAsus Qt Harness (FA617NT) — Install, Run, Update & Remove

Start with [BUILD.md](BUILD.md) steps 1–5 on the same Kubuntu machine. These commands install only for your user. The launcher is **OmaAsus Qt Harness** and the command is `omaasus-qt`. The existing `omaasus`, `oma`, helper, profiles and hardware settings stay untouched.

## Install

Quit the Qt harness with **Ctrl+Q** or **Settings → Quit** if it is running. Closing the window can leave it in the tray. Run the entire block in Bash without `sudo`.

```bash
(
    set -e

    # 1. Prepare the user paths and check for a conflicting command
    cd "$HOME/OmaAsus-Qt-Release"
    data="${XDG_DATA_HOME:-$HOME/.local/share}"
    root="$data/omaasus-qt"
    bin="$HOME/.local/bin/omaasus-qt"
    entry="$data/applications/omaasus-qt-harness.desktop"
    if [[ -e "$bin" || -L "$bin" ]] && [[ "$(readlink "$bin")" != "$root/omaasus-qt" ]]; then
        echo "Another file already uses $bin. Stopping." >&2
        exit 1
    fi

    # 2. Verify the archive and extract the two files into a temporary directory
    sha256sum -c SHA256SUMS
    stage=$(mktemp -d)
    trap 'rm -rf -- "$stage"' EXIT
    tar -xzf omaasus-qt-x86_64-linux.tar.gz -C "$stage" omaasus-qt omaasus.svg

    # 3. Install the executable, icon and command symlink
    mkdir -p "$root" "$HOME/.local/bin" "$data/applications"
    install -m 0755 "$stage/omaasus-qt" "$root/omaasus-qt"
    install -m 0644 "$stage/omaasus.svg" "$root/omaasus.svg"
    ln -sfnT "$root/omaasus-qt" "$bin"

    # 4. Create the Plasma menu entry and Quick action
    cat > "$stage/omaasus-qt-harness.desktop" <<EOF
[Desktop Entry]
Version=1.0
Type=Application
Name=OmaAsus Qt Harness
Comment=FA617NT desktop simulation
Exec="$bin"
Icon=$root/omaasus.svg
Terminal=false
Categories=Settings;HardwareSettings;
StartupNotify=false
Actions=Quick;

[Desktop Action Quick]
Name=Toggle Quick
Exec="$bin" --toggle
EOF

    # 5. Validate the launcher and refresh the desktop menu
    desktop-file-validate "$stage/omaasus-qt-harness.desktop"
    install -m 0644 "$stage/omaasus-qt-harness.desktop" "$entry"
    update-desktop-database "$data/applications"
    if command -v kbuildsycoca6 >/dev/null; then
        kbuildsycoca6 --noincremental
    fi
)
```

## Run

Launch **OmaAsus Qt Harness** from the Plasma menu or start the main window in Konsole.

```bash
"$HOME/.local/bin/omaasus-qt"
```

From a second tab, toggle Quick. This also works as a shortcut command using the full path to the executable.

```bash
"$HOME/.local/bin/omaasus-qt" --toggle
```

The tray icon says **OmaAsus Qt · Simulation**. Left-click toggles Quick, middle-click opens the main window and right-click offers **Quit OmaAsus Qt**. With a session bus, another launch talks to the running copy. Quit the build-folder copy before checking the installed one.

## Update

1. Quit **OmaAsus Qt**. Leave your regular OmaAsus running.
2. Pull the latest Qt branch. This stops if the checkout is on another branch, has local changes or cannot fast-forward.

```bash
(
    set -e
    cd "$HOME/OmaAsus-Qt"
    if [[ "$(git branch --show-current)" != Qt-Harness || -n "$(git status --porcelain)" ]]; then
        git status --short --branch
        echo "Check the branch and save local work before updating." >&2
        exit 1
    fi
    git pull --ff-only origin Qt-Harness
)
```

3. Repeat [BUILD.md steps 3–5](BUILD.md#3-configure-a-release-build-with-plasma-support) to build, test and replace the archive. Skip the optional launch.
4. Repeat the [Install](#install) block, then [Run](#run). No uninstall is needed.

## Remove

If you assigned a shortcut in the app, choose **Settings → Edit shortcut → Clear** first. Remove any separate custom shortcut you created in Plasma. Then **quit the Qt harness**. The following block removes the installed copy and launcher. It keeps your checkout and archive.

```bash
(
    set -e
    data="${XDG_DATA_HOME:-$HOME/.local/share}"
    root="$data/omaasus-qt"
    bin="$HOME/.local/bin/omaasus-qt"

    if [[ "$(readlink "$bin")" == "$root/omaasus-qt" ]]; then
        rm -- "$bin"
    fi
    rm -f -- "$root/omaasus-qt" "$root/omaasus.svg" \
        "$data/applications/omaasus-qt-harness.desktop"
    if [[ -d "$root" ]]; then
        rmdir --ignore-fail-on-non-empty "$root"
    fi
    if [[ -d "$data/applications" ]]; then
        update-desktop-database "$data/applications"
    fi
    if command -v kbuildsycoca6 >/dev/null; then
        kbuildsycoca6 --noincremental
    fi
)
```

### Optional cleanup

Qt can create a cache even when you run directly from the build folder. After quitting, use this to remove just the harness cache. Confirm the prompt if it exists.

```bash
(
    cache="${XDG_CACHE_HOME:-$HOME/.cache}/omaasus-qt-harness"
    if [[ -d "$cache" ]]; then
        rm -rI -- "$cache"
    fi
)
```

Delete the generated archive, checksums and guide copies. These files are independent of the installed app.

```bash
(
    set -e
    cd "$HOME/OmaAsus-Qt-Release"
    rm -f -- omaasus-qt-x86_64-linux.tar.gz REVISION BUILD.md INSTALL.md SHA256SUMS
    cd "$HOME"
    rmdir --ignore-fail-on-non-empty "$HOME/OmaAsus-Qt-Release"
)
```

Delete the **entire Qt checkout**, including its build folder, ignored files and local Git history, only when you no longer need them. Review the status and any local commits first. Confirm the removal prompt only if you have saved everything you want to keep.

```bash
(
    set -e
    cd "$HOME"
    repo="$HOME/OmaAsus-Qt"
    [[ -d "$repo/.git" && "$(git -C "$repo" branch --show-current)" == Qt-Harness ]] || {
        echo "Expected a Qt-Harness checkout at $repo. Stopping." >&2
        exit 1
    }
    git -C "$repo" status --short --branch --ignored
    git -C "$repo" log --oneline --branches --not --remotes
    rm -rI -- "$repo"
)
```

The cleanup leaves shared Qt, KDE and development packages installed.
