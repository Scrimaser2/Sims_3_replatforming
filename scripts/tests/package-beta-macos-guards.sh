#!/bin/sh
set -eu

# TASK-094 beta wrapper guards: usage contract and clean-tree refusal.
# The success path requires a committed tree (alpha builder invariant) and
# is exercised at packaging time, not here.

script_dir=$(CDPATH= cd -- "$(dirname -- "$0")" && pwd)
wrapper="$script_dir/../package-beta-macos.sh"

# 1) No arguments -> usage, exit 2.
set +e
output=$("$wrapper" 2>&1)
code=$?
set -e
[ "$code" -eq 2 ] || { echo "expected exit 2, got $code" >&2; exit 1; }
case "$output" in
    *"Usage: "*package-beta-macos.sh*) ;;
    *) echo "usage text missing: $output" >&2; exit 1 ;;
esac

# 2) Shell syntax is valid.
sh -n "$wrapper" || { echo "syntax check failed" >&2; exit 1; }

# 3) Dirty tree -> alpha builder refuses before packaging anything.
repo_root=$(CDPATH= cd -- "$script_dir/../.." && pwd -P)
if ! git -C "$repo_root" diff --quiet HEAD -- Cargo.toml Cargo.lock crates scripts 2>/dev/null; then
    set +e
    output=$("$wrapper" "${TMPDIR:-/tmp}/replatform-beta-guard-out" 2>&1)
    code=$?
    set -e
    [ "$code" -eq 1 ] || { echo "expected exit 1 on dirty tree, got $code: $output" >&2; exit 1; }
    case "$output" in
        *"commit them before packaging"*) ;;
        *) echo "expected clean-tree refusal, got: $output" >&2; exit 1 ;;
    esac
fi

echo "beta packaging guards passed"
