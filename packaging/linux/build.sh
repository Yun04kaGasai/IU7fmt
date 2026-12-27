#!/usr/bin/env bash
# Produce distro-native packages from a single static Linux Rust executable.
# Requires Python 3, binutils (readelf), and nFPM (tested with v2.49.0).
set -euo pipefail
export LC_ALL=C

if [[ $# != 4 ]]; then
    echo "Usage: $0 STATIC_ELF VERSION amd64|arm64 OUTPUT_DIR" >&2
    exit 2
fi
root=$(cd -- "$(dirname -- "$0")/../.." && pwd -P)
binary=$(realpath -- "$1")
version=${2#v}
case "$3" in
    amd64|x86_64) arch=amd64; deb_arch=amd64; native_arch=x86_64; machine='Advanced Micro Devices X86-64' ;;
    arm64|aarch64) arch=arm64; deb_arch=arm64; native_arch=aarch64; machine='AArch64' ;;
    *) echo "Unsupported Linux architecture: $3" >&2; exit 2 ;;
esac
[[ "$version" =~ ^[0-9]+\.[0-9]+\.[0-9]+$ ]] || { echo "Use a stable x.y.z version" >&2; exit 2; }
[[ -f "$binary" && -x "$binary" ]] || { echo "Not an executable file: $binary" >&2; exit 2; }
command -v readelf >/dev/null
command -v python3 >/dev/null
nfpm=${NFPM:-nfpm}
command -v "$nfpm" >/dev/null || {
    echo 'nFPM missing. Install the pinned build tool: go install github.com/goreleaser/nfpm/v2/cmd/nfpm@v2.49.0' >&2
    exit 2
}

# A static ELF is essential: the same executable must work on glibc and musl distributions.
elf_header=$(readelf -h "$binary")
elf_program=$(readelf -l "$binary")
elf_dynamic=$(readelf -d "$binary")
if ! grep -Eq 'Class:[[:space:]]+ELF64$' <<<"$elf_header" ||
   ! grep -Eq "Machine:[[:space:]]+${machine}$" <<<"$elf_header" ||
   grep -Eq '(^|[[:space:]])INTERP([[:space:]]|$)' <<<"$elf_program" ||
   grep -Fq '(NEEDED)' <<<"$elf_dynamic"; then
    echo "Expected a statically linked $native_arch Linux ELF (no interpreter or shared libraries)." >&2
    exit 2
fi

mkdir -p -- "$4"
output=$(cd -- "$4" && pwd -P)
work=$(mktemp -d)
trap 'rm -rf -- "$work"' EXIT

# JSON is valid YAML and avoids quoting/escaping errors in user-controlled paths.
# Package dependency names are intentionally per ecosystem instead of assuming
# the Fedora package names exist on Debian/Arch/Alpine.
python3 - "$root" "$binary" "$version" "$arch" "$work" <<'PYTHON'
import json
import sys
from pathlib import Path

root, binary, version, arch, output = sys.argv[1:]
root = Path(root)
output = Path(output)

files = [
    (Path(binary), "/usr/bin/iu7fmt", 0o755),
    (root / "packaging/setup-checker.py", "/usr/share/iu7fmt/setup-checker.py", 0o644),
    (root / "README.md", "/usr/share/doc/iu7fmt/README.md", 0o644),
    (root / "README.ru.md", "/usr/share/doc/iu7fmt/README.ru.md", 0o644),
    (root / "README.en.md", "/usr/share/doc/iu7fmt/README.en.md", 0o644),
    (root / "README.zh-CN.md", "/usr/share/doc/iu7fmt/README.zh-CN.md", 0o644),
    (root / "assets/bmstu-logo-card.png", "/usr/share/doc/iu7fmt/assets/bmstu-logo-card.png", 0o644),
    (root / "assets/it7-logo.svg", "/usr/share/doc/iu7fmt/assets/it7-logo.svg", 0o644),
    (root / "packaging/linux/README.md", "/usr/share/doc/iu7fmt/README-linux.md", 0o644),
    (root / "LICENSE", "/usr/share/licenses/iu7fmt/LICENSE", 0o644),
]
# Keep optional, project-generated third-party notices when present.
notice = root / "THIRD_PARTY_NOTICES.md"
if notice.is_file():
    files.append((notice, "/usr/share/doc/iu7fmt/THIRD_PARTY_NOTICES.md", 0o644))

for source, _, _ in files:
    if not source.is_file():
        raise SystemExit(f"Missing package file: {source}")

dependencies = {
    # Versioned tools are accepted by iu7fmt as well as unversioned ones.
    "deb": [
        "clang (>= 1:19) | clang-19 | clang-20 | clang-21 | clang-22 | clang-23",
        "clang-format (>= 1:19) | clang-format-19 | clang-format-20 | clang-format-21 | clang-format-22 | clang-format-23",
        "python3", "g++",
    ],
    # RPM's file-provides mechanism lets DNF and Zypper resolve the actual
    # vendor-specific package owning each required executable.
    "rpm": [
        "/usr/bin/clang", "/usr/bin/clang-format", "/usr/bin/python3", "/usr/bin/g++",
    ],
    "archlinux": ["clang>=19", "python", "gcc"],
    "apk": ["clang", "clang-extra-tools", "python3", "g++", "musl-dev"],
}

for packager, deps in dependencies.items():
    contents = [
        {"src": str(source), "dst": destination, "file_info": {"mode": mode}}
        for source, destination, mode in files
    ]
    if packager == "deb":
        contents.append({
            "src": str(root / "LICENSE"),
            "dst": "/usr/share/doc/iu7fmt/copyright",
            "file_info": {"mode": 0o644},
        })
    config = {
        "name": "iu7fmt",
        "arch": arch,
        "platform": "linux",
        "version": version,
        "release": "1",
        "section": "devel",
        "priority": "optional",
        "maintainer": "IU7fmt contributors",
        "description": "Formatter and style checker for IU7 C coursework. The reference CodeChecker is built locally from a user-supplied archive.",
        "homepage": "https://github.com/Yun04kaGasai/IU7fmt",
        "license": "GPL-3.0-only",
        "rpm": {"buildhost": "iu7fmt-build", "packager": "IU7fmt contributors"},
        "archlinux": {"packager": "IU7fmt contributors"},
        "contents": contents,
        "depends": deps,
    }
    # nFPM treats executable mode as uint; JSON integer 493 == octal 0755.
    with (output / f"{packager}.yaml").open("w", encoding="utf-8") as file:
        json.dump(config, file, indent=2)
PYTHON

declare -A names=(
    [deb]="iu7fmt_${version}-1_${deb_arch}.deb"
    [rpm]="iu7fmt-${version}-1.${native_arch}.rpm"
    [archlinux]="iu7fmt-${version}-1-${native_arch}.pkg.tar.zst"
    [apk]="iu7fmt-${version}-r1.${native_arch}.apk"
)
for format in deb rpm archlinux apk; do
    name=${names[$format]}
    if [[ -e "$output/$name" ]]; then
        echo "Refusing to overwrite package: $output/$name" >&2
        exit 2
    fi
    "$nfpm" package --config "$work/$format.yaml" --packager "$format" --target "$work/$name"
    [[ -s "$work/$name" ]] || { echo "Missing generated package: $name" >&2; exit 1; }
done
# Publish only after every package was generated successfully.
for format in deb rpm archlinux apk; do
    name=${names[$format]}
    mv --no-clobber "$work/$name" "$output/$name"
    [[ ! -e "$work/$name" ]] || { echo "Package destination appeared: $output/$name" >&2; exit 2; }
    printf '%s\n' "$output/$name"
done
