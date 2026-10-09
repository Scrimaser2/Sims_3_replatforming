#!/bin/sh
set -eu

script_dir=$(CDPATH= cd -- "$(dirname -- "$0")" && pwd)
repo_root=$(CDPATH= cd -- "$script_dir/../.." && pwd)
test_root=$(mktemp -d "${TMPDIR:-/private/tmp}/replatform-alpha-guards.XXXXXX")
fixture_repo="$test_root/repo"
fake_bin="$test_root/bin"

cleanup() {
    rm -rf "$test_root"
}
trap cleanup EXIT HUP INT TERM

mkdir -p "$fixture_repo/scripts" "$fixture_repo/crates/app/src" "$fake_bin" \
    "$test_root/home" "$test_root/cargo-home"
cp "$repo_root/scripts/package-alpha-macos.sh" "$fixture_repo/scripts/"
printf '[workspace]\n' > "$fixture_repo/Cargo.toml"
: > "$fixture_repo/Cargo.lock"
printf 'version = "0.1.0"\n' > "$fixture_repo/crates/app/Cargo.toml"
printf 'pub const ALPHA_NEIGHBORHOOD_SCHEMA_VERSION: u16 = 1;\n' \
    > "$fixture_repo/crates/app/src/alpha_neighborhood.rs"

cat > "$fake_bin/uname" <<'EOF'
#!/bin/sh
case "$1" in
    -s) echo Darwin ;;
    -m) echo arm64 ;;
    *) exit 2 ;;
esac
EOF
cat > "$fake_bin/rustc" <<'EOF'
#!/bin/sh
[ "$1" = --version ] || exit 2
echo 'rustc 1.94.0 (test)'
EOF
cat > "$fake_bin/cargo" <<'EOF'
#!/bin/sh
if [ "$1" = --version ]; then
    echo 'cargo 1.94.0 (test)'
    exit 0
fi
# Simulate success so a stale default-target artifact would be copied by a packager
# that failed to reject CARGO_BUILD_TARGET_DIR.
exit 0
EOF
cat > "$fake_bin/xcrun" <<'EOF'
#!/bin/sh
case "$*" in
    '--sdk macosx --show-sdk-version') echo 26.5 ;;
    '--find clang') echo "$ALPHA_TEST_CLANG" ;;
    *) exit 2 ;;
esac
EOF
cat > "$fake_bin/xcode-select" <<'EOF'
#!/bin/sh
[ "$1" = -p ] || exit 2
echo /Library/Developer/CommandLineTools
EOF
cat > "$fake_bin/clang" <<'EOF'
#!/bin/sh
[ "$1" = --version ] || exit 2
echo 'Apple clang version 21.0.0 (test)'
EOF
chmod +x "$fake_bin"/*

git -C "$fixture_repo" init -q
git -C "$fixture_repo" config user.name alpha-guard-test
git -C "$fixture_repo" config user.email alpha-guard-test@invalid
git -C "$fixture_repo" add Cargo.toml Cargo.lock crates scripts
git -C "$fixture_repo" commit -qm 'fixture for alpha packaging guard tests'

mkdir -p "$fixture_repo/target/aarch64-apple-darwin/release"
printf 'stale artifact must not be packaged\n' \
    > "$fixture_repo/target/aarch64-apple-darwin/release/replatform"
chmod +x "$fixture_repo/target/aarch64-apple-darwin/release/replatform"

if (
    cd "$fixture_repo"
    PATH="$fake_bin:$PATH" \
    HOME="$test_root/home" \
    CARGO_HOME="$test_root/cargo-home" \
    ALPHA_TEST_CLANG="$fake_bin/clang" \
    CARGO_BUILD_TARGET_DIR="$test_root/alternate-target" \
        ./scripts/package-alpha-macos.sh "$test_root/alias-package"
) > "$test_root/alias.log" 2>&1; then
    echo 'FAIL: CARGO_BUILD_TARGET_DIR was accepted with a stale default artifact' >&2
    exit 1
fi
if ! grep -Fq 'build override CARGO_BUILD_TARGET_DIR' "$test_root/alias.log"; then
    cat "$test_root/alias.log" >&2
    echo 'FAIL: target-dir alias did not fail at the expected guard' >&2
    exit 1
fi
if [ -e "$test_root/alias-package" ]; then
    echo 'FAIL: package output was created after rejecting CARGO_BUILD_TARGET_DIR' >&2
    exit 1
fi

mkdir -p "$fixture_repo/.cargo"
printf 'include = ["../../outside.toml"]\n' > "$fixture_repo/.cargo/config.toml"
printf '[build]\njobs = 1\n' > "$test_root/outside.toml"
git -C "$fixture_repo" add .cargo/config.toml
git -C "$fixture_repo" commit -qm 'fixture with external Cargo config include'

if (
    cd "$fixture_repo"
    PATH="$fake_bin:$PATH" \
    HOME="$test_root/home" \
    CARGO_HOME="$test_root/cargo-home" \
    ALPHA_TEST_CLANG="$fake_bin/clang" \
        ./scripts/package-alpha-macos.sh "$test_root/include-package"
) > "$test_root/include.log" 2>&1; then
    echo 'FAIL: external Cargo config include was accepted' >&2
    exit 1
fi
if ! grep -Fq 'does not permit Cargo config includes' "$test_root/include.log"; then
    cat "$test_root/include.log" >&2
    echo 'FAIL: config include did not fail at the expected guard' >&2
    exit 1
fi
if [ -e "$test_root/include-package" ]; then
    echo 'FAIL: package output was created after rejecting config include' >&2
    exit 1
fi

cat > "$fixture_repo/.cargo/config.toml" <<'EOF'
"inclu\u0064e" = ["../../outside.toml"]
EOF
git -C "$fixture_repo" add .cargo/config.toml
git -C "$fixture_repo" commit -qm 'fixture with escaped external Cargo config include key'

if (
    cd "$fixture_repo"
    PATH="$fake_bin:$PATH" \
    HOME="$test_root/home" \
    CARGO_HOME="$test_root/cargo-home" \
    ALPHA_TEST_CLANG="$fake_bin/clang" \
        ./scripts/package-alpha-macos.sh "$test_root/escaped-include-package"
) > "$test_root/escaped-include.log" 2>&1; then
    echo 'FAIL: escaped external Cargo config include was accepted' >&2
    exit 1
fi
if ! grep -Fq 'does not permit Cargo config includes' "$test_root/escaped-include.log"; then
    cat "$test_root/escaped-include.log" >&2
    echo 'FAIL: escaped config include did not fail at the expected guard' >&2
    exit 1
fi
if [ -e "$test_root/escaped-include-package" ]; then
    echo 'FAIL: package output was created after rejecting escaped config include' >&2
    exit 1
fi

echo 'PASS: target-dir alias cannot package a stale default artifact'
echo 'PASS: project Cargo config cannot include external settings'
echo 'PASS: escaped TOML include key is rejected'
