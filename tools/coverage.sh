#!/bin/sh
set -eu
cd "$(dirname "$0")/.."
mkdir -p target/coverage
tools="$(rustc --print sysroot)/lib/rustlib/$(rustc -vV | sed -n 's/^host: //p')/bin"
rustc --edition=2021 --test -C instrument-coverage --remap-path-prefix="$PWD=." rust/src/lib.rs -o target/coverage/tests
log=target/coverage/tests.log
if ! LLVM_PROFILE_FILE=target/coverage/kernel.profraw target/coverage/tests --show-output > "$log"; then
    cat "$log"
    exit 1
fi
# Keep one line per named test and summarize the captured sweep counts separately.
grep -E '^(running |test )' "$log"
sort -nr "$log" | awk -F ' generated cases for ' '
    NF == 2 && $1 ~ /^[0-9]+$/ {
        total += $1
        rows[++n] = sprintf("%8d  %s", $1, $2)
    }
    END {
        if (!n) exit 1
        printf "%d generated cases across %d tests\n", total, n
        for (i = 1; i <= n; i++) print rows[i]
        print ""
    }
' > target/coverage/summary.txt
"$tools/llvm-profdata" merge -sparse target/coverage/kernel.profraw -o target/coverage/kernel.profdata
# Report the kernel modules, excluding test helpers and the Rust sysroot.
set -- target/coverage/tests -instr-profile=target/coverage/kernel.profdata '-include-filename-regex=^rust/src/[^/]+[.]rs$'
"$tools/llvm-cov" report "$@" >> target/coverage/summary.txt
cat target/coverage/summary.txt
"$tools/llvm-cov" export "$@" -format=lcov > target/coverage/lcov.info
grep -q '^SF:rust/src/lib\.rs$' target/coverage/lcov.info
"$tools/llvm-cov" show "$@" -format=html -show-line-counts-or-regions > target/coverage/index.html
cp LICENSE.txt target/coverage/LICENSE.txt
if [ -n "${GITHUB_STEP_SUMMARY:-}" ]; then
    {
        printf '%s\n' '### Rust kernel coverage' '' '```text'
        cat target/coverage/summary.txt
        printf '%s\n' '```'
    } >> "$GITHUB_STEP_SUMMARY"
fi
