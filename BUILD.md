# OmaAsus 0.2.3 (FA617NT Unified) — Source Build, Archive & Patch Verification

`omaasus-unified.patch`, `omaasus-0.2.3-x86_64-linux.tar.gz`, `INSTALL.md`, `BUILD.md`, and `SHA256SUMS` in `$HOME/Omaasus` mutually verify one another across steps `# 1`–`# 5`.

## Omaasus
# 1. Verify release checksums and prepare the source workspace
(cd "$HOME/Omaasus" && sha256sum -c SHA256SUMS)
rm -rf "$HOME/tmp/omaasus-build"
mkdir -p "$HOME/tmp"
git clone https://github.com/Mhsbrian/OmaAsus.git "$HOME/tmp/omaasus-build"
cd "$HOME/tmp/omaasus-build"
git checkout --detach 5cb904754ea2c3e2fd11f3db76e2450f3f35cc40

# 2. Apply the unified patch
git apply --check "$HOME/Omaasus/omaasus-unified.patch"
git apply --index "$HOME/Omaasus/omaasus-unified.patch"
git commit -m "Apply OmaAsus FA617 unified changes"

# 3. Check formatting, lint and tests
cargo fmt --all --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace

# 4. Build the release binaries
cargo build --release

# 5. Create the archive, source patch and checksums
./packaging/make-tarball.sh "$PWD/target/release" "$HOME/Omaasus"
git diff --binary 5cb904754ea2c3e2fd11f3db76e2450f3f35cc40 HEAD \
    > "$HOME/Omaasus/omaasus-unified.patch"
install -m 0644 INSTALL.md BUILD.md "$HOME/Omaasus/"

cd "$HOME/Omaasus"
sha256sum omaasus-0.2.3-x86_64-linux.tar.gz omaasus-unified.patch \
    INSTALL.md BUILD.md > SHA256SUMS
sha256sum -c SHA256SUMS
tar -tzf omaasus-0.2.3-x86_64-linux.tar.gz

After building, install or update from `$HOME/Omaasus` with [INSTALL.md](INSTALL.md), then optionally clean up the build directory with `rm -rf "$HOME/tmp/omaasus-build"`.
