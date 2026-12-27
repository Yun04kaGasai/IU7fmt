#!/bin/bash
# Native macOS Installer package; no dependency downloads or system changes at build time.
set -euo pipefail
if [[ $# != 4 ]]; then echo "Usage: $0 BINARY VERSION x86_64|arm64 OUTPUT_DIR" >&2; exit 2; fi
root=$(cd "$(dirname "$0")/../.." && pwd -P)
bin=$1
version=$2
arch=$3
out=$4
[[ "$version" =~ ^[0-9]+\.[0-9]+\.[0-9]+$ ]]
[[ "$arch" == x86_64 || "$arch" == arm64 ]]
[[ -x "$bin" ]]
[[ "$(lipo -archs "$bin")" == "$arch" ]]
mkdir -p "$out"
out=$(cd "$out" && pwd -P)
stage=$(mktemp -d)
trap 'rm -rf -- "$stage"' EXIT
mkdir -p "$stage/usr/local/bin" "$stage/usr/local/share/iu7fmt"
install -m 755 "$bin" "$stage/usr/local/bin/iu7fmt"
doc="$stage/usr/local/share/iu7fmt"
install -m 755 "$root/packaging/setup-checker.py" "$doc/setup-checker.py"
for f in README.md README.ru.md README.en.md README.zh-CN.md LICENSE THIRD_PARTY_NOTICES.md; do
    install -m 644 "$root/$f" "$doc/$f"
done
mkdir -p "$doc/assets"
install -m 644 "$root/assets/bmstu-logo-card.png" "$root/assets/it7-logo.svg" "$doc/assets/"
pkg="$out/iu7fmt-$version-macos-$arch.pkg"
[[ ! -e "$pkg" ]]
pkgbuild --root "$stage" --identifier com.github.Yun04kaGasai.iu7fmt --version "$version" --install-location / "$pkg"
