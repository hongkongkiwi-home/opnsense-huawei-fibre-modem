#!/bin/sh
# Build Rust CLI and os-huawei-fibre-modem FreeBSD package using opnsense/plugins.
#
# Requires FreeBSD with rust + git:
#   ./build.sh [repo-dir] [plugins-checkout-dir]
set -e

REPO=$(cd "$(dirname "$0")" && pwd)
PLUGINS=${2:-"${TMPDIR:-/tmp}/opnsense-plugins-$$"}

cargo build --release --manifest-path "$REPO/cli/Cargo.toml"

if [ ! -d "$PLUGINS/Mk" ]; then
    git clone --depth 1 https://github.com/opnsense/plugins "$PLUGINS"
fi

rm -rf "$PLUGINS/net/huawei-fibre-modem"
mkdir -p "$PLUGINS/net"
cp -a "$REPO" "$PLUGINS/net/huawei-fibre-modem"
mkdir -p "$PLUGINS/net/huawei-fibre-modem/src/bin"
cp "$REPO/cli/target/release/huawei-fibre-modem" "$PLUGINS/net/huawei-fibre-modem/src/bin/huawei-fibre-modem"
chmod 0755 "$PLUGINS/net/huawei-fibre-modem/src/bin/huawei-fibre-modem"
rm -rf "$PLUGINS/net/huawei-fibre-modem/.git" "$PLUGINS/net/huawei-fibre-modem/cli"

make -C "$PLUGINS/net/huawei-fibre-modem" package

echo ">>> Package(s):"
find "$PLUGINS/net/huawei-fibre-modem/work/pkg" -type f -name '*.pkg' 2>/dev/null || true
