# OmaAsus 0.2.3 (FA617NT Unified) — Install, Update & Remove

Place the `Omaasus` release folder (`omaasus-0.2.3-x86_64-linux.tar.gz`, `omaasus-unified.patch`, `INSTALL.md`, `BUILD.md`, `SHA256SUMS`) at `$HOME/Omaasus`. The GUI runs as your normal user; `oma-helper` activates on demand over system D-Bus

## OmaAsus
# 1. Stop any running instance/helper and prepare directories
rm -rf "$HOME/.local/share/omaasus"
mkdir -p "$HOME/.local/share/omaasus" "$HOME/.local/bin" "$HOME/.local/share/applications"

# 2. Verify release checksums and extract directly into place
tar -xzf "$HOME/Omaasus/omaasus-0.2.3-x86_64-linux.tar.gz" \
    -C "$HOME/.local/share/omaasus" --strip-components=1
omaasus_root="$HOME/.local/share/omaasus/root"

# 3. Install root D-Bus/polkit helper (activates on demand via existing dbus.service)
sudo install -o root -g root -m 0755 \
    "$omaasus_root/usr/bin/oma-helper" /usr/bin/oma-helper
sudo install -D -o root -g root -m 0644 \
    "$omaasus_root/usr/share/dbus-1/system.d/com.omaasus.Helper1.conf" \
    /usr/share/dbus-1/system.d/com.omaasus.Helper1.conf
sudo install -D -o root -g root -m 0644 \
    "$omaasus_root/usr/share/dbus-1/system-services/com.omaasus.Helper1.service" \
    /usr/share/dbus-1/system-services/com.omaasus.Helper1.service
sudo install -D -o root -g root -m 0644 \
    "$omaasus_root/usr/share/polkit-1/actions/com.omaasus.helper.policy" \
    /usr/share/polkit-1/actions/com.omaasus.helper.policy
sudo install -D -o root -g root -m 0644 \
    "$omaasus_root/usr/lib/systemd/system/oma-helper.service" \
    /usr/lib/systemd/system/oma-helper.service
sudo systemctl daemon-reload
sudo systemctl reload dbus.service

# 4. Create symlinks and desktop entry
ln -sfn "$omaasus_root/usr/bin/omaasus" "$HOME/.local/bin/omaasus"
ln -sfn "$omaasus_root/usr/bin/oma" "$HOME/.local/bin/oma"

cat > "$HOME/.local/share/applications/omaasus.desktop" <<EOF
[Desktop Entry]
Version=1.0
Type=Application
Name=OmaAsus
GenericName=Hardware Control Center
Comment=OmaAsus Control Center
Exec="$HOME/.local/bin/omaasus" window
Icon=$HOME/.local/share/omaasus/root/usr/share/icons/hicolor/scalable/apps/omaasus.svg
Terminal=false
Categories=Settings;HardwareSettings;
StartupNotify=false
EOF

# 5. Update desktop database, refresh KDE cache & validate
update-desktop-database "$HOME/.local/share/applications" 2>/dev/null || true
command -v kbuildsycoca6 >/dev/null && kbuildsycoca6 --noincremental
desktop-file-validate "$HOME/.local/share/applications/omaasus.desktop"

## Update
Place the updated release files in $HOME/Omaasus, then stop the running app and helper:

"$HOME/.local/bin/omaasus" quit 2>/dev/null || true
sudo systemctl stop oma-helper.service 2>/dev/null || true

Then run installation steps # 1 through # 5 above

## Remove

"$HOME/.local/bin/omaasus" quit 2>/dev/null || true
sudo systemctl stop oma-helper.service 2>/dev/null || true

sudo rm -f \
    /usr/bin/oma-helper \
    /usr/share/dbus-1/system.d/com.omaasus.Helper1.conf \
    /usr/share/dbus-1/system-services/com.omaasus.Helper1.service \
    /usr/share/polkit-1/actions/com.omaasus.helper.policy \
    /usr/lib/systemd/system/oma-helper.service

rm -f \
    "$HOME/.local/bin/omaasus" \
    "$HOME/.local/bin/oma" \
    "$HOME/.local/share/applications/omaasus.desktop"
rm -rf "$HOME/.local/share/omaasus" "$HOME/.local/share/icons/hicolor"/*/apps/omaasus*

sudo systemctl daemon-reload
sudo systemctl reload dbus.service
update-desktop-database "$HOME/.local/share/applications" 2>/dev/null || true
command -v kbuildsycoca6 >/dev/null && kbuildsycoca6 --noincremental


Your `~/.config/omaasus` settings remain untouched.
