#!/usr/bin/env python3
"""Stop gate: enforce fmt, clippy -D warnings, and nextest when Rust files are dirty."""
import json
import os
import subprocess
import sys
from pathlib import Path


def main() -> None:
    payload = json.load(sys.stdin)
    if payload.get("continuationActive"):
        print("{}")
        return
    if payload.get("fullyIdle") is False:
        print("{}")
        return
    reason = payload.get("terminationReason")
    if reason is not None and reason != "NO_TOOL_CALL":
        print("{}")
        return

    cwd = Path(payload.get("cwd") or os.getcwd())
    if not (cwd / "Cargo.toml").exists():
        print("{}")
        return

    st = subprocess.run(
        ["git", "status", "--porcelain"],
        cwd=str(cwd),
        capture_output=True,
        text=True,
        timeout=10,
    )
    dirty_rust = any(
        line.strip().endswith((".rs", "Cargo.toml", "Cargo.lock"))
        for line in st.stdout.splitlines()
    )
    if not dirty_rust:
        print("{}")
        return

    checks = [
        ["cargo", "fmt", "--check"],
        ["cargo", "clippy", "--workspace", "--all-targets", "--", "-D", "warnings"],
        ["cargo", "nextest", "run", "--no-fail-fast"],
    ]
    for cmd in checks:
        proc = subprocess.run(
            cmd,
            cwd=str(cwd),
            capture_output=True,
            text=True,
            timeout=90,
        )
        if proc.returncode != 0:
            out = (proc.stdout + "\n" + proc.stderr).strip().splitlines()[-35:]
            msg = f"Stop gate failed on `{' '.join(cmd)}`:\n" + "\n".join(out)
            print(json.dumps({"decision": "continue", "reason": msg}))
            return

    print("{}")


if __name__ == "__main__":
    try:
        main()
    except BaseException:  # noqa: BLE001
        print("{}")
