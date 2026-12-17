#!/usr/bin/env python3
"""Local issue-report collector (TASK-087 criterion 8, owned by TASK-094).

Privacy-first contract:
- the exact bundle composition is previewed before anything is written;
- logs are included by default but can be excluded;
- save data is included only after an explicit --include-save;
- after writing, the bundle is reopened and every manifest entry is
  re-hashed against the real payload.

The final release-candidate receipt still requires running this on a
packaged candidate; this script makes that receipt reproducible.
"""

from __future__ import annotations

import argparse
import datetime
import hashlib
import json
import platform
import shutil
import subprocess
import sys
from pathlib import Path

COLLECTOR_SCHEMA = "replatform-issue-report-v1"


def sha256(path: Path) -> str:
    digest = hashlib.sha256()
    with path.open("rb") as handle:
        for chunk in iter(lambda: handle.read(1024 * 1024), b""):
            digest.update(chunk)
    return digest.hexdigest()


def command_output(argv: list[str]) -> str | None:
    try:
        result = subprocess.run(argv, capture_output=True, text=True, check=True)
    except (OSError, subprocess.CalledProcessError):
        return None
    return result.stdout.strip()


def host_metadata() -> dict:
    return {
        "mac_model": command_output(["sysctl", "-n", "hw.model"]) or "unavailable",
        "macos_version": command_output(["sw_vers", "-productVersion"]) or "unavailable",
        "arch": host_arch(),
    }


def candidate_metadata(path: Path | None) -> dict:
    if path is None:
        return {"source": "unavailable"}
    data = json.loads(path.read_text(encoding="utf-8"))
    # Alpha/beta manifests keep provenance under `source`/`build`/`app`;
    # older fixtures used flat top-level fields. Accept both shapes.
    source = data.get("source", {})
    build = data.get("build", {})
    app = data.get("app", {})
    toolchain = data.get("toolchain", {})
    return {
        "source": str(path),
        "source_revision": data.get(
            "source_revision", source.get("revision", source.get("git_revision", "unavailable"))
        ),
        "binary_sha256": data.get(
            "binary_sha256",
            app.get("binary_sha256", data.get("binary", {}).get("sha256", "unavailable")),
        ),
        "rustc": toolchain.get("rustc", build.get("rustc", data.get("rustc_version", "unavailable"))),
        "cargo": toolchain.get("cargo", build.get("cargo", data.get("cargo_version", "unavailable"))),
        "manifest_schema": data.get(
            "beta_schema", data.get("manifest_schema", "unavailable")
        ),
        "target": build.get("target", "unavailable"),
        "macos_sdk": build.get("macos_sdk", "unavailable"),
    }


def host_arch() -> str:
    # Python may itself run translated (e.g. x86_64 under Rosetta); report the
    # real host architecture, not the interpreter's.
    return command_output(["uname", "-m"]) or platform.machine() or "unavailable"


def planned_files(args: argparse.Namespace) -> tuple[list[tuple[str, Path]], list[dict]]:
    entries: list[tuple[str, Path]] = []
    excluded: list[dict] = []
    if args.logs is not None and not args.exclude_logs:
        entries.append(("logs", args.logs))
    elif args.logs is not None:
        excluded.append({"role": "logs", "reason": "excluded by --exclude-logs"})
    else:
        excluded.append({"role": "logs", "reason": "no logs path provided"})
    if args.include_save is not None:
        entries.append(("save", args.include_save))
    else:
        excluded.append(
            {"role": "save", "reason": "save payload requires explicit --include-save"}
        )
    return entries, excluded


def bundle_paths(entries: list[tuple[str, Path]]) -> list[tuple[str, Path, str]]:
    """Resolve (role, source, relative destination) for files and directories."""
    resolved: list[tuple[str, Path, str]] = []
    for role, source in entries:
        if source.is_dir():
            for path in sorted(source.rglob("*")):
                if path.is_file():
                    relative = path.relative_to(source)
                    resolved.append((role, path, f"{role}/{relative.as_posix()}"))
        elif source.is_file():
            resolved.append((role, source, f"{role}/{source.name}"))
        else:
            raise SystemExit(f"collector: {role} path does not exist: {source}")
    return resolved


def build_metadata(args: argparse.Namespace) -> dict:
    metadata = {
        "seed": args.seed,
        "day": args.day,
        "repro_steps": args.repro,
        "build_version": args.build_version,
        "build_digest": args.build_digest,
    }
    metadata.update(host_metadata())
    metadata.update(candidate_metadata(args.candidate_manifest))
    return metadata


def preview(metadata: dict, resolved: list[tuple[str, Path, str]], excluded: list[dict]) -> None:
    print("Issue report preview")
    print("  metadata:")
    for key, value in metadata.items():
        print(f"    {key}: {value}")
    print("  included files:")
    for role, source, destination in resolved:
        print(f"    [{role}] {source} -> {destination} ({source.stat().st_size} bytes)")
    print("  excluded:")
    for item in excluded:
        print(f"    [{item['role']}] {item['reason']}")


def write_bundle(
    output: Path,
    metadata: dict,
    resolved: list[tuple[str, Path, str]],
    excluded: list[dict],
    confirmed: bool,
) -> None:
    output.mkdir(parents=True)
    entries = []
    for role, source, destination in resolved:
        target = output / destination
        target.parent.mkdir(parents=True, exist_ok=True)
        shutil.copyfile(source, target)
        entries.append(
            {
                "role": role,
                "path": destination,
                "source": str(source),
                "sha256": sha256(target),
                "bytes": target.stat().st_size,
            }
        )
    (output / "metadata.json").write_text(
        json.dumps(metadata, indent=2, sort_keys=True) + "\n", encoding="utf-8"
    )
    manifest = {
        "collector_schema": COLLECTOR_SCHEMA,
        "created_utc": datetime.datetime.now(datetime.timezone.utc).isoformat(),
        "preview_confirmed": confirmed,
        "metadata": metadata,
        "entries": entries,
        "excluded": excluded,
    }
    (output / "manifest.json").write_text(
        json.dumps(manifest, indent=2, sort_keys=True) + "\n", encoding="utf-8"
    )


def verify_bundle(output: Path) -> list[str]:
    manifest_path = output / "manifest.json"
    if not manifest_path.is_file():
        return ["manifest.json is missing"]
    manifest = json.loads(manifest_path.read_text(encoding="utf-8"))
    problems: list[str] = []
    listed = {entry["path"] for entry in manifest["entries"]}
    for entry in manifest["entries"]:
        path = output / entry["path"]
        if not path.is_file():
            problems.append(f"missing entry: {entry['path']}")
            continue
        if path.stat().st_size != entry["bytes"]:
            problems.append(f"size mismatch: {entry['path']}")
        if sha256(path) != entry["sha256"]:
            problems.append(f"digest mismatch: {entry['path']}")
    for path in sorted(output.rglob("*")):
        if not path.is_file():
            continue
        relative = path.relative_to(output).as_posix()
        if relative in {"manifest.json", "metadata.json"}:
            continue
        if relative not in listed:
            problems.append(f"unlisted payload: {relative}")
    return problems


def parse_args(argv: list[str]) -> argparse.Namespace:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--output", type=Path, help="new/empty bundle directory")
    parser.add_argument("--logs", type=Path, help="log file or directory")
    parser.add_argument("--exclude-logs", action="store_true")
    parser.add_argument("--include-save", type=Path, help="explicit opt-in save payload")
    parser.add_argument("--candidate-manifest", type=Path)
    parser.add_argument("--seed", default="unavailable")
    parser.add_argument("--day", default="unavailable")
    parser.add_argument("--repro", default="not provided")
    parser.add_argument("--build-version", default="unavailable")
    parser.add_argument("--build-digest", default="unavailable")
    parser.add_argument("--yes", action="store_true", help="confirm the preview non-interactively")
    parser.add_argument("--verify", type=Path, help="re-verify an existing bundle and exit")
    return parser.parse_args(argv)


def main(argv: list[str]) -> int:
    args = parse_args(argv)
    if args.verify is not None:
        problems = verify_bundle(args.verify)
        if problems:
            for problem in problems:
                print(f"verify: {problem}", file=sys.stderr)
            return 1
        print(f"verified: {args.verify}")
        return 0
    if args.output is None:
        print("collector: --output is required", file=sys.stderr)
        return 2
    if args.output.exists() and any(args.output.iterdir()):
        print(f"collector: output is not empty: {args.output}", file=sys.stderr)
        return 2
    entries, excluded = planned_files(args)
    resolved = bundle_paths(entries)
    metadata = build_metadata(args)
    preview(metadata, resolved, excluded)
    if not args.yes:
        answer = input("Write this bundle? [y/N] ").strip().lower()
        if answer not in {"y", "yes"}:
            print("collector: aborted by user; nothing written")
            return 1
    write_bundle(args.output, metadata, resolved, excluded, confirmed=True)
    problems = verify_bundle(args.output)
    if problems:
        for problem in problems:
            print(f"verify: {problem}", file=sys.stderr)
        return 1
    print(f"collected: {args.output}")
    return 0


if __name__ == "__main__":
    raise SystemExit(main(sys.argv[1:]))
