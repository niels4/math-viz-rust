#!/usr/bin/env python3
"""Scoped non-blocking PostToolUse cargo check returning compiler errors via overwriteResult."""
import fcntl
import json
import os
import subprocess
import sys
from pathlib import Path


def find_owning_crate(file_path: Path, repo_root: Path) -> str | None:
    try:
        rel = file_path.resolve().relative_to(repo_root.resolve())
    except ValueError:
        return None
    parts = rel.parts
    if len(parts) >= 2 and parts[0] == "crates":
        return parts[1]
    return None


def main() -> None:
    payload = json.load(sys.stdin)
    args = payload.get("toolInput") or payload.get("tool_input") or {}
    path_str = str(args.get("Path") or args.get("path") or "")
    if not (path_str.endswith(".rs") or path_str.endswith("Cargo.toml")):
        print("{}")
        return

    cwd = Path(payload.get("cwd") or os.getcwd())
    if not (cwd / "Cargo.toml").exists():
        print("{}")
        return

    lock_path = cwd / "target" / ".cargo-lock"
    if lock_path.exists():
        try:
            with open(lock_path, "rb") as lf:
                fcntl.flock(lf.fileno(), fcntl.LOCK_EX | fcntl.LOCK_NB)
                fcntl.flock(lf.fileno(), fcntl.LOCK_UN)
        except OSError:
            print("{}")
            return

    crate = find_owning_crate(Path(path_str), cwd)
    cmd = ["cargo", "check", "--all-targets", "--message-format=short"]
    if crate:
        cmd.extend(["-p", crate])
    else:
        cmd.append("--workspace")

    proc = subprocess.run(
        cmd,
        cwd=str(cwd),
        capture_output=True,
        text=True,
        timeout=20,
    )
    if proc.returncode == 0:
        print("{}")
        return

    orig = str(payload.get("toolResponse") or payload.get("tool_response") or "")
    combined = (proc.stdout + "\n" + proc.stderr).strip().splitlines()
    snippet = "\n".join(combined[:40])
    merged = f"{orig}\n\n[PostToolUse cargo check failed ({' '.join(cmd)})]:\n{snippet}".strip()
    print(json.dumps({"overwriteResult": merged}))


if __name__ == "__main__":
    try:
        main()
    except BaseException:  # noqa: BLE001
        print("{}")
