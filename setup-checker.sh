#!/bin/sh
# Build the original user-provided reference implementation locally.
set -eu
[ "$#" -eq 1 ] || { echo "usage: $0 CodeChecker-master.zip" >&2; exit 2; }
archive=$(realpath -- "$1")
cd "$(dirname "$0")"
mkdir -p vendor
if [ -e vendor/CodeChecker-master ]; then
    echo "vendor/CodeChecker-master already exists; use existing source" >&2
else
    unzip -q "$archive" "CodeChecker-master/CodeChecker/*" "CodeChecker-master/std_headers/*" -d vendor
fi
make -C vendor/CodeChecker-master/CodeChecker -j2
