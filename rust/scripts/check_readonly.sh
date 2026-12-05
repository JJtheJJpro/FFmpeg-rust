#!/bin/sh
# Fail if anything outside rust/ (and the port documentation) changed.
# See the "Read-only original tree" section of ../RUST.md.
set -eu

root=$(CDPATH= cd -- "$(dirname -- "$0")/../.." && pwd)
cd "$root"

status=$(git status --porcelain -- . ':(exclude)rust/' ':(exclude)RUST.md')
diff=$(git diff --stat HEAD -- . ':(exclude)rust/' ':(exclude)RUST.md')

if [ -n "$status" ] || [ -n "$diff" ]; then
    echo "read-only violation: paths outside rust/ and RUST.md changed" >&2
    if [ -n "$status" ]; then
        printf '%s\n' "$status" >&2
    fi
    if [ -n "$diff" ]; then
        printf '%s\n' "$diff" >&2
    fi
    exit 1
fi

echo "ok: original tree unchanged"
