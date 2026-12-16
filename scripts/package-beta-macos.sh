#!/bin/sh
set -eu

# Beta candidate packaging (TASK-094): wraps the alpha builder for
# provenance/clean-tree guarantees, then adds beta manifest fields and a
# known-issues file. Refuses (via the alpha builder) on a dirty tree:
# a beta candidate is built only from a committed revision.

usage() {
    echo "Usage: $0 OUTPUT_DIRECTORY" >&2
    exit 2
}

[ "$#" -eq 1 ] || usage
output_dir=$1

script_dir=$(CDPATH= cd -- "$(dirname -- "$0")" && pwd)

"$script_dir/package-alpha-macos.sh" "$output_dir"

manifest="$output_dir/manifest.json"
[ -f "$manifest" ] || { echo "beta packaging: alpha manifest missing at $manifest" >&2; exit 1; }

python3 - "$manifest" <<'PY'
import json, sys
path = sys.argv[1]
with open(path, encoding="utf-8") as handle:
    manifest = json.load(handle)
manifest["beta_schema"] = "replatform-beta-package-v1"
manifest["minimum_macos"] = "14"
manifest["minimum_ram_gb"] = 8
manifest["supported_platforms"] = ["macos-arm64"]
manifest["unsupported_platforms"] = ["macos-intel", "windows", "linux"]
manifest["known_issues_file"] = "known-issues.md"
with open(path, "w", encoding="utf-8") as handle:
    json.dump(manifest, handle, indent=2, sort_keys=True)
    handle.write("\n")
PY

cat > "$output_dir/known-issues.md" <<'MD'
# Beta candidate known issues

Format per issue: Status / Owner / Workaround / Reproduction.

- Unsupported platforms: Intel Mac, Windows, Linux (macOS arm64 only).
  Status: known. Owner: TASK-094 gate. Workaround: none (unsupported).
  Reproduction: build/launch attempt on unsupported platform.
- I-8: historical ledgers retain documented hard lifetime caps; archival
  separation is deferred (cap-crossing at scale not demonstrated).
  Status: known. Owner: TASK-100 follow-up. Workaround: typed capacity
  errors; save/load of existing saves unaffected below caps.
  Reproduction: exceed a documented lifetime cap in a long run.
- GUI visual acceptance evidence is collected per TASK-093 on the target
  configuration; headless presentation tests are not a substitute.
  Status: open until target-config capture. Owner: TASK-093.
  Workaround: headless presentation suites (not GUI acceptance).
  Reproduction: launch without screen-recording permission.
- REPO-05: remaining scenario decomposition in headless/demographic
  modules is deferred; behavior is unchanged.
  Status: known. Owner: TASK-103 follow-up. Workaround: none needed.
  Reproduction: source layout inspection.
- Save schema v1 only; incompatible saves fail with a typed error and are
  never destroyed automatically.
  Status: known. Owner: persistence. Workaround: keep older builds'
  saves; use matching build version.
  Reproduction: load a newer-schema save in an older build.
MD

echo "beta candidate packaged in $output_dir"
