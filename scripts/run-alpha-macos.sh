#!/bin/sh
set -eu

script_dir=$(CDPATH= cd -- "$(dirname -- "$0")" && pwd)
binary="$script_dir/replatform"

if [ ! -x "$binary" ]; then
    echo "alpha executable is missing or not executable: $binary" >&2
    exit 1
fi

exec "$binary" "$@"
