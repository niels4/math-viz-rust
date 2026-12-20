#!/usr/bin/env python3
"""Fail-safe PreToolUse oracle-protection and git-safety gate for Antigravity."""
import json
import os
import re
import sys


def deny(reason: str) -> None:
    print(json.dumps({"decision": "deny", "reason": reason}))
    sys.exit(0)


def main() -> None:
    payload = json.load(sys.stdin)
    tool = payload.get("toolName") or payload.get("tool_name") or ""
    args = payload.get("toolInput") or payload.get("tool_input") or {}

    if tool in ("edit_file", "write_file"):
        path = str(args.get("Path") or args.get("path") or "")
        norm = path.replace("\\", "/")
        if "/tests/goldens/" in norm or norm.startswith("tests/goldens/"):
            deny("Editing golden test artifacts is blocked without explicit user approval.")
        print("{}")
        return

    if tool == "run_command":
        cmd = str(args.get("CommandLine") or args.get("command") or "")
        blocked_patterns = [
            (r"INSTA_UPDATE\s*=\s*(always|unseen|force)", "Auto-updating insta snapshots is blocked without user approval."),
            (r"TWENTY_TWENTY\s*=\s*overwrite", "Overwriting twenty-twenty golden images is blocked without user approval."),
            (r"git\s+commit\b.*--no-verify", "Bypassing git hooks with --no-verify is blocked."),
            (r"git\s+clean\b.*-[a-zA-Z]*[xX]", "Destructive git clean -x/-X is blocked."),
            (r"git\s+reset\s+--hard\b", "Destructive git reset --hard is blocked."),
            (r"tests/goldens/", "Modifying tests/goldens/ via shell is blocked without user approval."),
        ]
        for pat, reason in blocked_patterns:
            if re.search(pat, cmd):
                deny(reason)

    print("{}")


if __name__ == "__main__":
    try:
        main()
    except BaseException as exc:  # noqa: BLE001
        deny(f"pre_tool_use hook error (fail-closed): {exc}")
