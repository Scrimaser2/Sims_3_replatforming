#!/usr/bin/env python3
"""Guard tests for scripts/collect-issue-report.py (TASK-094).

Exercises privacy defaults, explicit save opt-in, log exclusion, preview
abort, payload verification and tamper detection on temporary fixtures.
"""

from __future__ import annotations

import json
import subprocess
import sys
import tempfile
from pathlib import Path

SCRIPT = Path(__file__).resolve().parent.parent / "collect-issue-report.py"


def run(args: list[str], stdin: str | None = None) -> subprocess.CompletedProcess:
    return subprocess.run(
        [sys.executable, str(SCRIPT), *args],
        input=stdin,
        capture_output=True,
        text=True,
    )


def check(condition: bool, message: str) -> None:
    if not condition:
        raise SystemExit(f"guard failed: {message}")


def main() -> int:
    with tempfile.TemporaryDirectory() as temp:
        root = Path(temp)
        logs = root / "logs"
        logs.mkdir()
        (logs / "runtime.log").write_text("tick 1\n", encoding="utf-8")
        (logs / "nested.log").write_text("tick 2\n", encoding="utf-8")
        save = root / "save.json"
        save.write_text('{"schema_version":1}\n', encoding="utf-8")
        manifest = root / "manifest.json"
        manifest.write_text(
            json.dumps(
                {
                    # Real alpha/beta manifest shape (nested provenance).
                    "manifest_schema": "replatform-alpha-package-v1",
                    "beta_schema": "replatform-beta-package-v1",
                    "source": {"git_revision": "deadbeef"},
                    "app": {"binary_sha256": "abc123"},
                    "build": {
                        "rustc": "rustc 1.94.0",
                        "cargo": "cargo 1.94.0",
                        "target": "aarch64-apple-darwin",
                        "macos_sdk": "26.5",
                    },
                }
            ),
            encoding="utf-8",
        )

        # 1. Preview abort writes nothing.
        output = root / "aborted"
        result = run(["--output", str(output), "--logs", str(logs)], stdin="n\n")
        check(result.returncode == 1, "preview abort should exit 1")
        check(not output.exists() or not any(output.iterdir()), "aborted bundle must be empty")

        # 2. Defaults: logs included, save excluded with an explicit reason.
        bundle = root / "bundle-default"
        result = run(
            [
                "--output",
                str(bundle),
                "--logs",
                str(logs),
                "--candidate-manifest",
                str(manifest),
                "--seed",
                "42",
                "--day",
                "7",
                "--repro",
                "open save, press key",
                "--yes",
            ]
        )
        check(result.returncode == 0, f"default collection failed: {result.stderr}")
        check((bundle / "logs/runtime.log").is_file(), "logs must be included by default")
        check(not (bundle / "save").exists(), "save must not be included by default")
        data = json.loads((bundle / "manifest.json").read_text(encoding="utf-8"))
        check(
            any(item["role"] == "save" for item in data["excluded"]),
            "excluded save reason must be recorded",
        )
        check(data["metadata"]["seed"] == "42", "seed metadata")
        check(data["metadata"]["source_revision"] == "deadbeef", "source revision from nested manifest")
        check(data["metadata"]["binary_sha256"] == "abc123", "binary digest from nested manifest")
        check(data["metadata"]["rustc"] == "rustc 1.94.0", "rustc from build section")
        check(data["metadata"]["cargo"] == "cargo 1.94.0", "cargo from build section")
        check(data["metadata"]["manifest_schema"] == "replatform-beta-package-v1", "beta schema preferred")
        check(data["metadata"]["target"] == "aarch64-apple-darwin", "target metadata")
        check(data["metadata"]["arch"] != "", "host arch recorded")
        check(run(["--verify", str(bundle)]).returncode == 0, "fresh bundle verifies")

        # 3. Explicit save opt-in.
        with_save = root / "bundle-save"
        result = run(
            [
                "--output",
                str(with_save),
                "--logs",
                str(logs),
                "--include-save",
                str(save),
                "--yes",
            ]
        )
        check(result.returncode == 0, f"save opt-in failed: {result.stderr}")
        check((with_save / "save/save.json").is_file(), "opted-in save must be present")
        check(run(["--verify", str(with_save)]).returncode == 0, "save bundle verifies")

        # 4. Log exclusion.
        no_logs = root / "bundle-no-logs"
        result = run(
            [
                "--output",
                str(no_logs),
                "--logs",
                str(logs),
                "--exclude-logs",
                "--include-save",
                str(save),
                "--yes",
            ]
        )
        check(result.returncode == 0, f"log exclusion failed: {result.stderr}")
        check(not (no_logs / "logs").exists(), "excluded logs must be absent")
        data = json.loads((no_logs / "manifest.json").read_text(encoding="utf-8"))
        check(
            any(item["role"] == "logs" for item in data["excluded"]),
            "log exclusion reason must be recorded",
        )

        # 5. Tampered payload is detected.
        tampered = with_save / "save/save.json"
        tampered.write_text("tampered\n", encoding="utf-8")
        result = run(["--verify", str(with_save)])
        check(result.returncode == 1, "tampered payload must fail verification")
        check("digest mismatch" in result.stderr, "tamper must name digest mismatch")

        # 6. Unlisted payload is detected.
        (bundle / "logs/extra.log").write_text("extra\n", encoding="utf-8")
        result = run(["--verify", str(bundle)])
        check(result.returncode == 1, "unlisted payload must fail verification")
        check("unlisted payload" in result.stderr, "unlisted payload must be named")

        # 7. Non-empty output is refused.
        result = run(["--output", str(bundle), "--yes"])
        check(result.returncode == 2, "non-empty output must exit 2")

    print("collector guards passed")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
