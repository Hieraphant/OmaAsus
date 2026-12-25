# PART 0 -- START
# Kubuntu 26.04
Current Build Starts Here:
#   - select minimal install
#   - Manual partition
#   - partitioning: GPT, 300 MiB EFI (FAT32, /boot/efi) + the previous ext4 (/), label kubuntu_2604 -- the laptop's own layout
#   [Select Edit for booth, maintain Partition Flags]
#   - user: hieraphant
#   - password: 
#   - language: en_US
#   - timezone: America/New_York
#   - keyboard layout: English (US)
## APT

sudo apt update
sudo apt full-upgrade
sudo apt install -y \
  tio google-android-platform-tools-installer android-sdk-libsparse-utils \
  gh git glab curl wget 7zip unrar unzip zip arj lrzip lz4 cpio zstd xz-utils \
  dkms mokutil kmod bc patchelf lrzsz swig ansifilter \
  make patch cmake ninja-build shellcheck ccache build-essential pkg-config \
  gcc g++ musl-tools binutils clang clangd llvm lld flex bison dwarves sparse \
  gcc-aarch64-linux-gnu g++-aarch64-linux-gnu binutils-aarch64-linux-gnu gdb-multiarch \
  "linux-headers-$(uname -r)" device-tree-compiler libfdt-dev crash trace-cmd \
  libncurses-dev libelf-dev libdw-dev liblzma-dev libssl-dev zlib1g-dev libffi-dev \
  libfontconfig1-dev libfreetype-dev libxcb-xfixes0-dev libxkbcommon-dev \
  libwayland-dev libx11-xcb-dev libsdl1.2-dev libusb-1.0-0-dev libudev-dev libpci-dev \
  e2fsprogs f2fs-tools erofs-utils exfatprogs \
  mesa-utils vulkan-tools libgl1-mesa-dri mesa-vulkan-drivers libvulkan-dev \
  pciutils usbutils i2c-tools libdrm-tests v4l-utils alsa-utils evtest \
  linux-firmware rustup protobuf-compiler libbz2-dev libzstd-dev zig linux-headers-generic
sudo apt remove -y just

## rust
# Setup
rustup default stable
rustup target add \
  x86_64-unknown-linux-musl \
  aarch64-unknown-linux-musl \
  x86_64-unknown-linux-gnu \
  aarch64-unknown-linux-gnu
rustup component add rust-analyzer llvm-tools rust-src

## cargo

# Bootstrap sccache
mkdir -p ~/.cargo/bin
mkdir -p ~/.cargo/arm64
cargo install sccache
sudo ln -sfn "$HOME/.cargo/bin/sccache" /usr/local/bin/sccache

# Linker
cat << 'EOF' > ~/.cargo/config.toml
[build]
rustc-wrapper = "sccache"

[target.aarch64-unknown-linux-gnu]
linker = "aarch64-linux-gnu-gcc"

[target.aarch64-unknown-linux-musl]
linker = "rust-lld"
EOF

# Binaries
cargo install cargo-binstall
cargo binstall -y \
  bat ripgrep fd-find binwalk cargo-update eza alacritty \
  hexyl just ouch jaq coreutils zoxide ruff cargo-binutils cargo-zigbuild
cargo install dts-lsp payload_dumper payload_packer

# Symlinking Coreutils
sudo ln -sfn "$HOME/.cargo/bin/coreutils" /usr/local/bin/uutils

# Symlinking Everything Else (Used after new bins added to '~/.cargo/bin)
find "$HOME/.cargo/bin" -mindepth 1 -maxdepth 1 ! -name coreutils ! -name tio ! -name sudo-askpass ! -name ryzenadj -exec sudo ln -sfn -t /usr/local/bin {} +

# Removing a Dangling Symlink (Specific)
sudo find /usr/local/bin -mindepth 1 -maxdepth 1 -xtype l -name "[Target-Binary]" -delete

# Removing All Dangling Symlinks (Sweep after `cargo uninstall`)
sudo find /usr/local/bin -mindepth 1 -maxdepth 1 -xtype l -delete

----
# Usages
- Laptop binaries
cargo zigbuild --release
cargo install <crate>
cargo binstall <crate>
cargo install --git <repo_url>
cargo binstall --git <repo_url> <crate>
cargo install <crate> --root /path/to/directory
cargo binstall <crate> --root /path/to/directory
cargo install --git <repo_url> --root /path/to/directory
cargo binstall --git <repo_url> <crate> --root /path/to/directory

# ARM64 static binaries
- General ( use /your/staging/dir Specific path is in mind)
cargo zigbuild --release --target aarch64-unknown-linux-musl
cargo install <crate> --target aarch64-unknown-linux-musl --root ~/.cargo/arm64
cargo binstall <crate> --target aarch64-unknown-linux-musl --root ~/.cargo/arm64
cargo install --git <repo_url> --target aarch64-unknown-linux-musl --root ~/.cargo/arm64
cargo binstall --git <repo_url> <crate> --target aarch64-unknown-linux-musl --root ~/.cargo/arm64
-----

## Other

# ccache
mkdir -p /mnt/storage/Shared-Cache/ccache
ccache --set-config=cache_dir=/mnt/storage/Shared-Cache/ccache
ccache --set-config=max_size=200Gi

# TuxTalk
mkdir -p "$HOME/tmp/"
curl --proto '=https' --tlsv1.2 -fL \
  -o "$HOME/tmp/tuxtalk.deb" \
'https://github.com/ronb1964/TuxTalk/releases/download/v0.24.0/tuxtalk_0.24.0_amd64.deb'
sudo apt install -y "$HOME/tmp/tuxtalk.deb"

# Firefox
sudo curl -fsSLo /usr/share/keyrings/mozilla-archive-keyring.asc https://packages.mozilla.org/apt/repo-signing-key.gpg
echo "deb [arch=amd64,arm64 signed-by=/usr/share/keyrings/mozilla-archive-keyring.asc] https://packages.mozilla.org/apt mozilla main" | sudo tee /etc/apt/sources.list.d/mozilla.list
printf '%s\n' 'Package: firefox' 'Pin: release o=Ubuntu' 'Pin-Priority: -1' | sudo tee /etc/apt/preferences.d/firefox-no-ubuntu
sudo apt update -y
sudo apt install -y firefox:amd64

# Tailscale
curl -fsSL https://pkgs.tailscale.com/stable/ubuntu/resolute.noarmor.gpg | sudo tee /usr/share/keyrings/tailscale-archive-keyring.gpg >/dev/null
curl -fsSL https://pkgs.tailscale.com/stable/ubuntu/resolute.tailscale-keyring.list | sudo tee /etc/apt/sources.list.d/tailscale.list
sudo apt update -y
sudo apt install -y tailscale

## GIT 
# identity
git config set --global user.name "Hieraphant"
git config set --global user.email "matthew.desimone@yahoo.com"

# gh setup
gh
gh auth login

#  glab setup
glab
glab auth login


### agents 

## Claude Desktop
sudo curl -fsSLo /usr/share/keyrings/claude-desktop-archive-keyring.asc https://downloads.claude.ai/claude-desktop/key.asc
echo "deb [arch=amd64,arm64 signed-by=/usr/share/keyrings/claude-desktop-archive-keyring.asc] https://downloads.claude.ai/claude-desktop/apt/stable stable main" | sudo tee /etc/apt/sources.list.d/claude-desktop.list
sudo apt update -y
sudo apt install -y claude-desktop --no-install-recommends

## ChatGPT
mkdir -p "$HOME/tmp/"
curl --proto '=https' --tlsv1.2 -fL \
  -o "$HOME/tmp/chatgpt_amd64.deb" \
  'https://persistent.oaistatic.com/codex-app-prod/linux/deb/latest/chatgpt_amd64.deb'
  sudo apt install -y "$HOME/tmp/chatgpt_amd64.deb"
  
## CLI
curl -fsSL https://claude.ai/install.sh | bash
curl -fsSL https://chatgpt.com/codex/install.sh | sh
curl -fsSL https://antigravity.google/cli/install.sh | bash

## Antigravity 2.0
# 1. Prepare directories and temp workspace
rm -rf "$HOME/.local/share/antigravity"
mkdir -p "$HOME/.local/share/antigravity" "$HOME/.local/bin" "$HOME/.local/share/applications" "$HOME/tmp"

# 2. Download the Hub tarball (update Url when appropriate)
curl -fL --connect-timeout 15 'https://storage.googleapis.com/antigravity-public/antigravity-hub/2.42.0-6194469217894400/linux-x64/Antigravity.tar.gz' \
    -o "$HOME/tmp/Antigravity.tar.gz"

# 3. Extract directly into place, fetch icon, and clean temp workspace
tar -xzf "$HOME/tmp/Antigravity.tar.gz" -C "$HOME/.local/share/antigravity" --strip-components=1
curl -fsSL https://cdn.jsdelivr.net/gh/selfhst/icons/png/google-antigravity.png \
    -o "$HOME/.local/share/antigravity/icon.png"
rm -rf "$HOME/tmp"

# 4. Create symlink and desktop entry
ln -sfn "$HOME/.local/share/antigravity/antigravity-app" "$HOME/.local/bin/antigravity"

cat > "$HOME/.local/share/applications/antigravity.desktop" <<EOF
[Desktop Entry]
Version=1.0
Type=Application
Name=Antigravity
GenericName=Antigravity Desktop App
Comment=Google Antigravity 2.0
Exec=$HOME/.local/bin/antigravity --no-sandbox %U
Icon=$HOME/.local/share/antigravity/icon.png
Terminal=false
Categories=Development;
StartupNotify=true
StartupWMClass=Antigravity
EOF

# 5. Update desktop database, refresh KDE cache & validate
update-desktop-database "$HOME/.local/share/applications" 2>/dev/null || true
command -v kbuildsycoca6 >/dev/null && kbuildsycoca6 --noincremental
desktop-file-validate "$HOME/.local/share/applications/antigravity.desktop"

### AMD 
## GRUB
sudo nano /etc/default/grub
GRUB_CMDLINE_LINUX_DEFAULT='quiet splash amdgpu.ppfeaturemask=0xffffffff amd_pstate=active'
sudo update-grub

## ryzen_smu mok
# The key pair (downloaded Drive into ~/Downloads):
sudo install -d -m 0755 /var/lib/shim-signed/mok
sudo install -o root -g root -m 0644 ~/Downloads/MOK.der /var/lib/shim-signed/mok/MOK.der
sudo install -o root -g root -m 0600 ~/Downloads/MOK.priv /var/lib/shim-signed/mok/MOK.priv
rm ~/Downloads/MOK.der ~/Downloads/MOK.priv
mokutil --sb-state
mokutil --test-key /var/lib/shim-signed/mok/MOK.der
# ryzen_smu
cd "$HOME"
git clone https://github.com/amkillam/ryzen_smu.git
cd ryzen_smu
sudo make dkms-install
ls /lib/modules
dkms status ryzen_smu
sudo modprobe ryzen_smu
modinfo ryzen_smu | grep sig_key
# expect 0D:99:CA:58:60:BA:53:9F:7D:54:A4:04:29:35:DF:23:B2:39:A5:A5
cat /sys/kernel/ryzen_smu_drv/version          # expect 4.69.63.0

-For any kernel from the first list that has no installed line in the second:
sudo dkms install ryzen_smu/0.1.7 -k <that kernel>
- Then check the signer (it should say hieraphant-asustufgaminga16fa61 Secure Boot Module Signature key):
modinfo -F signer ryzen_smu
Expected: hieraphant-asustufgaminga16fa61 Secure Boot Module Signature key

## RyzenAdj
cd "$HOME"
git clone https://github.com/FlyGoat/RyzenAdj.git
cd RyzenAdj
cmake -B build -DCMAKE_BUILD_TYPE=Release
cmake --build build -j"$(nproc)"
sudo install -o root -g root -m 4755 build/ryzenadj /usr/local/bin/ryzenadj
ryzenadj --info
