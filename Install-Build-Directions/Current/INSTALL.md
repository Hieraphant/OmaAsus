# OmaAsus Qt Harness (FA617NT) — Install, Run, Update & Remove

Start with [BUILD.md](BUILD.md) steps 1–5. Run one command at a time as your normal desktop user. These paths use Kubuntu’s default user directories. Your regular OmaAsus installation and helper can stay running.

## Install

### 1. Quit the Qt harness and prepare the directories

Use **Ctrl+Q** or **Settings → Quit**. Closing the window can leave the Qt harness in the tray.

```bash
mkdir -p "$HOME/.local/share/omaasus-qt" "$HOME/.local/bin" "$HOME/.local/share/applications"
```

### 2. Verify checksums and extract directly into place

```bash
cd "$HOME/OmaAsus-Qt-Release"
```

```bash
sha256sum -c SHA256SUMS
```

Continue only when all four files report `OK`.

```bash
tar -xzf "$HOME/OmaAsus-Qt-Release/omaasus-qt-x86_64-linux.tar.gz" -C "$HOME/.local/share/omaasus-qt" omaasus-qt omaasus.svg
```

```bash
chmod 0755 "$HOME/.local/share/omaasus-qt/omaasus-qt"
```

### 3. Create the command link on first install

Skip this step on updates. On a first install, stop on `File exists` and check the existing link before continuing.

```bash
ln -sT "$HOME/.local/share/omaasus-qt/omaasus-qt" "$HOME/.local/bin/omaasus-qt"
```

### 4. Create the Plasma desktop entry

Paste the entire `cat` command through the final `EOF`. The lines between them are the contents of the desktop file.

```bash
cat > "$HOME/.local/share/applications/omaasus-qt-harness.desktop" <<EOF
[Desktop Entry]
Version=1.0
Type=Application
Name=OmaAsus Qt Harness
Comment=FA617NT read-only telemetry with simulation by default
Exec="$HOME/.local/bin/omaasus-qt"
Icon=$HOME/.local/share/omaasus-qt/omaasus.svg
Terminal=false
Categories=Settings;HardwareSettings;
StartupNotify=false
Actions=Quick;

[Desktop Action Quick]
Name=Toggle Quick
Exec="$HOME/.local/bin/omaasus-qt" --toggle
EOF
```

### 5. Validate the launcher and refresh Plasma

```bash
desktop-file-validate "$HOME/.local/share/applications/omaasus-qt-harness.desktop"
```

```bash
update-desktop-database "$HOME/.local/share/applications"
```

```bash
kbuildsycoca6 --noincremental
```

## Run

The menu starts in simulation. Launch **OmaAsus Qt Harness** from the Plasma menu or open the main window from Konsole as the signed-in user. Simulation and fixture profiles last until Quit. In live read-only mode, explicit profile saves and the default use `$XDG_CONFIG_HOME/omaasus-qt-harness/profiles-v1.json` (normally under `~/.config`). Uninstall leaves this user file in place. Drafts are never written to hardware.

```bash
"$HOME/.local/bin/omaasus-qt"
```

In another Konsole tab, toggle Quick.

```bash
"$HOME/.local/bin/omaasus-qt" --toggle
```

Left-click the **OmaAsus Qt · Simulation** tray icon to toggle Quick. Middle-click opens the main window. Right-click and choose **Quit OmaAsus Qt** to exit.

To change the source, quit first. The command-line option `--fixture /path/to/tree` reads a local fixture. The optional `--read-only` mode invokes the installed RyzenAdj report command. The documented installation makes that executable setuid root. Use simulation or a fixture for unprivileged verification. Never combine these options. Inaccessible readings show an error. The application never falls back to simulated data.

## Update

Quit the Qt harness. Check your checkout before pulling.

```bash
git -C "$HOME/OmaAsus-Qt" status --short --branch
```

Continue on `Qt-Harness` with a clean working tree.

```bash
git -C "$HOME/OmaAsus-Qt" pull --ff-only origin Qt-Harness
```

Repeat [BUILD.md steps 3–5](BUILD.md#3-configure-a-release-build-with-plasma-support), skipping the optional launch. Repeat [Install](#install) steps 1, 2, 4 and 5. The existing link still points to the updated executable. Then [run the harness](#run).

## Remove

Clear any assigned shortcut under **Settings → Edit shortcut → Clear**. Remove any custom Plasma shortcut you created separately. Quit the Qt harness.

Check that the link points to `$HOME/.local/share/omaasus-qt/omaasus-qt` before removing it.

```bash
readlink "$HOME/.local/bin/omaasus-qt"
```

```bash
unlink "$HOME/.local/bin/omaasus-qt"
```

```bash
rm -f "$HOME/.local/share/applications/omaasus-qt-harness.desktop"
```

```bash
rm -f "$HOME/.local/share/omaasus-qt/omaasus-qt" "$HOME/.local/share/omaasus-qt/omaasus.svg"
```

```bash
rmdir "$HOME/.local/share/omaasus-qt"
```

```bash
update-desktop-database "$HOME/.local/share/applications"
```

```bash
kbuildsycoca6 --noincremental
```

### Optional cleanup

Choose only the items you want to delete. Leave the build and release directories before removing them.

```bash
cd "$HOME"
```

**Qt harness cache**

```bash
rm -rI -- "$HOME/.cache/omaasus-qt-harness"
```

**Local archive, checksums and guide copies**

```bash
rm -f "$HOME/OmaAsus-Qt-Release/omaasus-qt-x86_64-linux.tar.gz" "$HOME/OmaAsus-Qt-Release/REVISION" "$HOME/OmaAsus-Qt-Release/SHA256SUMS"
```

```bash
rm -f "$HOME/OmaAsus-Qt-Release/BUILD.md" "$HOME/OmaAsus-Qt-Release/INSTALL.md"
```

```bash
rmdir "$HOME/OmaAsus-Qt-Release"
```

**Entire Qt checkout and build folder**

Review the branch, local files and unpushed commits first.

```bash
git -C "$HOME/OmaAsus-Qt" status --short --branch --ignored
```

```bash
git -C "$HOME/OmaAsus-Qt" log --oneline --branches --not --remotes
```

Confirm the next command only after saving any work you want to keep. It deletes the whole checkout, including local Git history and ignored files.

```bash
rm -rI -- "$HOME/OmaAsus-Qt"
```

Shared Qt, KDE and development packages remain installed.
