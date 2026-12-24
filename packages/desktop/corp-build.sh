#!/usr/bin/env bash
# Builds the corporate Windows release of OpenCode Corp: the steps of the "Сборка" section of
# CORP.md, in one command.
#
#   corp-build.sh [output directory]        (default: dist/)
#
#   <out>/OpenCode-Corp-<version>-windows-x64.tar.zst    the app: opencode-desktop.exe,
#                                                       opencode-desktop.dll, i18n/, the toast icon, licenses
#   <out>/OpenCode-Corp-<version>-windows-x64-setup.exe  the setup, with that archive embedded
#   <out>/SHA256SUMS
#
# Needs: Rust (rust-toolchain.toml), MSVC Build Tools with the Windows SDK, Git Bash, Windows' own
# `tar.exe` (bsdtar, which writes the zstd payload the installer reads), python3 for the SQLite
# build script.
set -euo pipefail

cd "$(dirname "${BASH_SOURCE[0]}")"
export PATH="$HOME/.cargo/bin:$PATH"
unset NODE_TLS_REJECT_UNAUTHORIZED

# The build's identity everywhere: its window title, install folder, AppUserModelID and URL scheme.
version="${OPENCODE_RUNE_VERSION:-2.6.7}"
export OPENCODE_RUNE_VERSION="$version" OPENCODE_RUNE_BUILD_CHANNEL=corp
export OPENCODE_RUNE_WINDOW_TITLE="OpenCode Corp" OPENCODE_RUNE_BUNDLE_ID="ai.opencode.corp"
export OPENCODE_RUNE_URL_SCHEME="opencode-corp" OPENCODE_RUNE_BUNDLE_ASSETS=1

target=x86_64-pc-windows-msvc
name="OpenCode-Corp-$version-windows-x64"
mkdir -p "${1:-dist}"
out="$(cd "${1:-dist}" && pwd)"

# The app is a library beside a small exe (apps/desktop-thin): Windows checks a never-seen
# library less than a never-seen exe of the same size.
cargo build --profile release-thin -p opencode-desktop-library --target "$target"
cargo build --profile release-thin -p opencode-desktop-thin --target "$target"
bin="target/$target/release-thin"

stage="$(mktemp -d)"
trap 'rm -rf "$stage"' EXIT
# The library is this exe's own path with `.dll` for `.exe`.
cp "$bin/opencode-desktop-thin.exe" "$stage/opencode-desktop.exe"
cp "$bin/opencode_desktop_app.dll" "$stage/opencode-desktop.dll"
# The languages other than English, which is inside the library.
cp -r "$bin/i18n" "$stage/i18n"
cp apps/desktop/assets/icon-dev/art-512.png "$stage/notification-icon.png"
cp LICENSE THIRD_PARTY_NOTICES.md "$stage/"

entries=(opencode-desktop.exe opencode-desktop.dll i18n notification-icon.png LICENSE THIRD_PARTY_NOTICES.md)
# Windows' bsdtar, not Git Bash's GNU `tar` first in PATH: only it writes the restricted pax
# format the installer's reader takes.
"$SYSTEMROOT/System32/tar.exe" --format paxr --zstd -cf "$out/$name.tar.zst" -C "$stage" -- "${entries[@]}"

OPENCODE_RUNE_SETUP_PAYLOAD="$(cygpath -w "$out/$name.tar.zst")" \
  cargo build --profile release-thin -p opencode-rune-setup --target "$target"
cp "$bin/opencode-rune-setup.exe" "$out/$name-setup.exe"

(cd "$out" && sha256sum "$name.tar.zst" "$name-setup.exe" > SHA256SUMS)
echo "built $out/$name.tar.zst and $out/$name-setup.exe"
