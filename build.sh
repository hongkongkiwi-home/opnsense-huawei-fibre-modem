#!/bin/sh
# Build os-huawei-fibre-modem as a FreeBSD package using opnsense/plugins.
#
# Requires FreeBSD (or bmake):
#   ./build.sh [repo-dir] [plugins-checkout-dir]
set -e

REPO=$(cd "$(dirname "$0")" && pwd)
PLUGINS=${2:-"${TMPDIR:-/tmp}/opnsense-plugins-$$"}

if [ ! -d "$PLUGINS/Mk" ]; then
    git clone --depth 1 https://github.com/opnsense/plugins "$PLUGINS"
fi

rm -rf "$PLUGINS/net/huawei-fibre-modem"
mkdir -p "$PLUGINS/net"
cp -a "$REPO" "$PLUGINS/net/huawei-fibre-modem"
rm -rf "$PLUGINS/net/huawei-fibre-modem/.git"

make -C "$PLUGINS/net/huawei-fibre-modem" package

echo ">>> Package(s):"
find "$PLUGINS/net/huawei-fibre-modem/work/pkg" -type f -name '*.pkg' 2>/dev/null || true
