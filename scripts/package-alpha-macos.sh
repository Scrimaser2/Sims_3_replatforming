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
repo_root=$(CDPATH= cd -- "$script_dir/.." && pwd -P)
cd "$repo_root"

if [ "$(uname -s)" != "Darwin" ] || [ "$(uname -m)" != "arm64" ]; then
    echo "alpha packaging requires a native macOS Apple Silicon host" >&2
    exit 1
fi

if ! git rev-parse --show-toplevel >/dev/null 2>&1; then
    echo "alpha packaging requires a Git checkout" >&2
    exit 1
fi

source_revision=$(git rev-parse HEAD)
input_paths="Cargo.toml Cargo.lock crates scripts"
if [ -L "$repo_root/.cargo" ]; then
    echo "alpha packaging does not permit a symlinked project .cargo directory" >&2
    exit 1
fi
if [ -d .cargo ]; then
    input_paths="$input_paths .cargo"
fi

if ! git diff --quiet "$source_revision" -- $input_paths; then
    echo "build or package inputs differ from HEAD; commit them before packaging" >&2
    exit 1
fi

untracked_inputs=$(git ls-files --others -- $input_paths \
    | awk '$0 !~ /(^|\/)\.DS_Store$/')
if [ -n "$untracked_inputs" ]; then
    echo "untracked build or package inputs are present; commit them before packaging" >&2
    exit 1
fi

rustc_version=$(rustc --version)
cargo_version=$(cargo --version)
case "$rustc_version" in
    "rustc 1.94.0 "*) ;;
    *) echo "alpha packaging requires rustc 1.94.0 (found: $rustc_version)" >&2; exit 1 ;;
esac
case "$cargo_version" in
    "cargo 1.94.0 "*) ;;
    *) echo "alpha packaging requires cargo 1.94.0 (found: $cargo_version)" >&2; exit 1 ;;
esac
for variable in RUSTC RUSTUP_TOOLCHAIN CFLAGS CXXFLAGS CC CXX AR ARFLAGS RANLIB \
    CC_aarch64_apple_darwin CXX_aarch64_apple_darwin SDKROOT MACOSX_DEPLOYMENT_TARGET \
    RUSTFLAGS CARGO_ENCODED_RUSTFLAGS CARGO_BUILD_RUSTFLAGS \
    RUSTC_WRAPPER RUSTC_WORKSPACE_WRAPPER CARGO_BUILD_RUSTC \
    CARGO_BUILD_RUSTC_WRAPPER CARGO_BUILD_RUSTC_WORKSPACE_WRAPPER CARGO_BUILD_TARGET \
    CARGO_BUILD_TARGET_DIR \
    CARGO_TARGET_AARCH64_APPLE_DARWIN_LINKER CARGO_TARGET_AARCH64_APPLE_DARWIN_RUSTFLAGS; do
    eval "value=\${$variable:-}"
    if [ -n "$value" ]; then
        echo "alpha packaging does not permit build override $variable" >&2
        exit 1
    fi
done

profile_overrides=$(env | sed -n 's/^\(CARGO_PROFILE_[A-Za-z0-9_]*\)=.*/\1/p')
if [ -n "$profile_overrides" ]; then
    echo "alpha packaging does not permit Cargo profile overrides: $profile_overrides" >&2
    exit 1
fi

check_external_cargo_config() {
    config_path=$1
    if [ -f "$config_path" ]; then
        case "$config_path" in
            "$repo_root/.cargo/config"|"$repo_root/.cargo/config.toml")
                if [ -L "$config_path" ]; then
                    echo "alpha packaging does not permit symlinked project Cargo config: $config_path" >&2
                    exit 1
                fi
                # Cargo includes are not part of the revision-bound config input set.
                if grep -Eq "^[[:space:]]*([\"']include[\"']|include)[[:space:]]*=" "$config_path"; then
                    echo "alpha packaging does not permit Cargo config includes: $config_path" >&2
                    exit 1
                fi
                ;;
            *) echo "alpha packaging does not permit external Cargo config: $config_path" >&2; exit 1 ;;
        esac
    fi
}

config_dir=$repo_root
while :; do
    check_external_cargo_config "$config_dir/.cargo/config"
    check_external_cargo_config "$config_dir/.cargo/config.toml"
    [ "$config_dir" = / ] && break
    config_dir=$(dirname "$config_dir")
done
cargo_home_config=${CARGO_HOME:-$HOME/.cargo}
check_external_cargo_config "$cargo_home_config/config"
check_external_cargo_config "$cargo_home_config/config.toml"

sdk_version=$(xcrun --sdk macosx --show-sdk-version)
if [ "$sdk_version" != "26.5" ]; then
    echo "alpha packaging requires macOS SDK 26.5 (found: $sdk_version)" >&2
    exit 1
fi
developer_dir=$(xcode-select -p)
if [ "$developer_dir" != "/Library/Developer/CommandLineTools" ]; then
    echo "alpha packaging requires /Library/Developer/CommandLineTools (found: $developer_dir)" >&2
    exit 1
fi
clang_path=$(xcrun --find clang)
clang_version=$("$clang_path" --version | sed -n '1p')
case "$clang_version" in
    "Apple clang version 21.0.0 "*) ;;
    *) echo "alpha packaging requires Apple clang 21.0.0 (found: $clang_version)" >&2; exit 1 ;;
esac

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
if [ -n "${CARGO_TARGET_DIR:-}" ]; then
    case "$CARGO_TARGET_DIR" in
        /*) target_dir=$CARGO_TARGET_DIR ;;
        *) target_dir="$repo_root/$CARGO_TARGET_DIR" ;;
    esac
else
    target_dir="$repo_root/target"
fi

cargo build --locked --release --target "$target" --target-dir "$target_dir" \
    -p replatform-app --bin replatform

if [ "$(git rev-parse HEAD)" != "$source_revision" ] || ! git diff --quiet "$source_revision" -- $input_paths; then
    echo "source revision or build/package inputs changed during build" >&2
    exit 1
fi
untracked_inputs=$(git ls-files --others -- $input_paths \
    | awk '$0 !~ /(^|\/)\.DS_Store$/')
if [ -n "$untracked_inputs" ]; then
    echo "untracked build or package inputs appeared during build" >&2
    exit 1
fi

binary_path="$target_dir/$target/release/replatform"
if [ ! -x "$binary_path" ]; then
    echo "Cargo completed without the expected executable: $binary_path" >&2
    exit 1
fi

cp "$binary_path" "$stage_dir/replatform"
cp "$script_dir/run-alpha-macos.sh" "$stage_dir/run-alpha-macos.sh"
chmod +x "$stage_dir/run-alpha-macos.sh"

lock_sha256=$(shasum -a 256 Cargo.lock | awk '{print $1}')
binary_sha256=$(shasum -a 256 "$stage_dir/replatform" | awk '{print $1}')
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
    "build_package_inputs_clean_at_build": true,
    "verified_input_roots": ["Cargo.toml", "Cargo.lock", "crates/", "scripts/", ".cargo/ when present"],
    "cargo_lock_sha256": "$lock_sha256"
  },
  "build": {
    "target": "$target",
    "profile": "release",
    "rustc": "$rustc_version",
    "cargo": "$cargo_version",
    "macos_sdk": "$sdk_version",
    "developer_directory": "$developer_dir",
    "clang": "$clang_version",
    "build_flag_overrides": "rejected",
    "cargo_profile_environment_overrides": "rejected",
    "cargo_config_policy": "revision_bound_project_config_without_include"
  },
  "alpha_fixture": {
    "schema_version": $fixture_version,
    "sim_count": 10,
    "household_count": 3,
    "seed": 42
  },
  "content": {
    "mode": "procedural_alpha_fixture",
    "asset_inventory": [],
    "asset_inventory_status": "no_external_asset_files",
    "license": "not_applicable_no_distributed_asset_files",
    "provenance": {
      "type": "generated_by_project_code",
      "source": "crates/app/src/alpha_neighborhood.rs",
      "fixture_schema_version": $fixture_version,
      "seed": 42
    }
  }
}
EOF

mv "$stage_dir" "$output_dir"
stage_dir=
printf 'Alpha package created: %s\n' "$output_dir"
printf 'Launch with: %s/run-alpha-macos.sh\n' "$output_dir"
