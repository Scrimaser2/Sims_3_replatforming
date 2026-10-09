#!/bin/sh
set -eu

usage() {
    echo "Usage: $0 OUTPUT_DIRECTORY" >&2
    exit 2
}

[ "$#" -eq 1 ] || usage

output_dir=$1
case "$output_dir" in
    /*) ;;
    *) output_dir="$(pwd)/$output_dir" ;;
esac

script_dir=$(CDPATH= cd -- "$(dirname -- "$0")" && pwd)
repo_root=$(CDPATH= cd -- "$script_dir/.." && pwd)
cd "$repo_root"

if [ "$(uname -s)" != "Darwin" ] || [ "$(uname -m)" != "arm64" ]; then
    echo "alpha packaging requires a native macOS Apple Silicon host" >&2
    exit 1
fi

if ! git rev-parse --show-toplevel >/dev/null 2>&1; then
    echo "alpha packaging requires a Git checkout" >&2
    exit 1
fi

if ! git diff --quiet HEAD -- Cargo.toml Cargo.lock crates; then
    echo "Rust sources or Cargo inputs differ from HEAD; commit them before packaging" >&2
    exit 1
fi

untracked_inputs=$(git ls-files --others --exclude-standard -- Cargo.toml Cargo.lock crates \
    | awk '$0 !~ /(^|\/)\.DS_Store$/')
if [ -n "$untracked_inputs" ]; then
    echo "untracked Rust sources or Cargo inputs are present; commit them before packaging" >&2
    exit 1
fi

output_parent=$(dirname -- "$output_dir")
mkdir -p "$output_parent"
if [ -e "$output_dir" ]; then
    echo "output directory already exists: $output_dir" >&2
    exit 1
fi

stage_dir=$(mktemp -d "$output_parent/.replatform-alpha.XXXXXX")
cleanup() {
    if [ -n "${stage_dir:-}" ] && [ -d "$stage_dir" ]; then
        rm -rf "$stage_dir"
    fi
}
trap cleanup EXIT HUP INT TERM

target=aarch64-apple-darwin
cargo build --locked --release --target "$target" -p replatform-app --bin replatform

if [ -n "${CARGO_TARGET_DIR:-}" ]; then
    case "$CARGO_TARGET_DIR" in
        /*) target_dir=$CARGO_TARGET_DIR ;;
        *) target_dir="$repo_root/$CARGO_TARGET_DIR" ;;
    esac
else
    target_dir="$repo_root/target"
fi

binary_path="$target_dir/$target/release/replatform"
if [ ! -x "$binary_path" ]; then
    echo "Cargo completed without the expected executable: $binary_path" >&2
    exit 1
fi

cp "$binary_path" "$stage_dir/replatform"
cp "$script_dir/run-alpha-macos.sh" "$stage_dir/run-alpha-macos.sh"
chmod +x "$stage_dir/run-alpha-macos.sh"

source_revision=$(git rev-parse HEAD)
lock_sha256=$(shasum -a 256 Cargo.lock | awk '{print $1}')
binary_sha256=$(shasum -a 256 "$stage_dir/replatform" | awk '{print $1}')
rustc_version=$(rustc --version)
cargo_version=$(cargo --version)
app_version=$(sed -n 's/^version = "\([^"]*\)"$/\1/p' crates/app/Cargo.toml | head -n 1)
fixture_version=$(sed -n 's/^pub const ALPHA_NEIGHBORHOOD_SCHEMA_VERSION: u16 = \([0-9][0-9]*\);$/\1/p' crates/app/src/alpha_neighborhood.rs | head -n 1)

if [ -z "$app_version" ] || [ -z "$fixture_version" ]; then
    echo "could not read app or alpha fixture version from source" >&2
    exit 1
fi

cat > "$stage_dir/manifest.json" <<EOF
{
  "manifest_schema": "replatform-alpha-package-v1",
  "app": {
    "name": "Replatform Alpha",
    "version": "$app_version",
    "binary": "replatform",
    "binary_sha256": "$binary_sha256"
  },
  "source": {
    "git_revision": "$source_revision",
    "rust_inputs_clean_at_build": true,
    "cargo_lock_sha256": "$lock_sha256"
  },
  "build": {
    "target": "$target",
    "profile": "release",
    "rustc": "$rustc_version",
    "cargo": "$cargo_version"
  },
  "alpha_fixture": {
    "schema_version": $fixture_version,
    "sim_count": 10,
    "household_count": 3,
    "seed": 42
  },
  "content": {
    "mode": "procedural_alpha_fixture",
    "external_assets_bundled": false,
    "proprietary_assets_bundled": false
  }
}
EOF

mv "$stage_dir" "$output_dir"
stage_dir=
printf 'Alpha package created: %s\n' "$output_dir"
printf 'Launch with: %s/run-alpha-macos.sh\n' "$output_dir"
