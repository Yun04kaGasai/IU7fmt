#!/bin/sh
set -eu
cd "$(dirname "$0")/.."
cargo build --locked --release
tool="$(pwd)/target/release/iu7fmt"
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT HUP INT TERM
cp examples/sample.c examples/complex.c "$work/"
before=$(sha256sum "$work"/*.c)
set +e
"$tool" check "$work" > "$work/check.log" 2>&1
rc=$?
set -e
[ "$rc" -eq 1 ]
set +e
"$tool" diff "$work" > "$work/diff.log" 2>&1
rc=$?
set -e
[ "$rc" -eq 1 ]
[ "$before" = "$(sha256sum "$work"/*.c)" ]
gcc -std=c99 "$work/sample.c" -o "$work/before"
"$tool" fix "$work"
"$tool" check "$work"
gcc -std=c99 "$work/sample.c" -o "$work/after"
[ "$("$work/before")" = "$("$work/after")" ]
hash=$(sha256sum "$work"/*.c)
"$tool" fix "$work"
[ "$hash" = "$(sha256sum "$work"/*.c)" ]
# Do not change stringification via whitespace formatting.
cat > "$work/macro.c" <<'C'
#define STR(x) #x
const char *function(void){return STR(a+b);}
C
orig=$(sha256sum "$work/macro.c")
set +e
"$tool" fix "$work/macro.c" > "$work/macro.log" 2>&1
rc=$?
set -e
[ "$rc" -eq 2 ]
[ "$orig" = "$(sha256sum "$work/macro.c")" ]
# A format change must not change the result of __LINE__.
cat > "$work/line.c" <<'C'
int main(void){return __LINE__;}
C
orig=$(sha256sum "$work/line.c")
set +e
"$tool" fix "$work/line.c" > "$work/line.log" 2>&1
rc=$?
set -e
[ "$rc" -eq 2 ]
[ "$orig" = "$(sha256sum "$work/line.c")" ]
echo "PASS: check, diff, fix, real oracle, idempotence, output parity and macro/line guards"
