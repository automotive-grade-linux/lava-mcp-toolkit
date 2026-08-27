#!/usr/bin/env python3
# SPDX-License-Identifier: Apache-2.0
# Copyright 2026 lava-toolkit contributors
"""One-off maintenance script: insert SPDX-License-Identifier headers across
the tree. Not part of the toolkit's runtime code -- kept for future files.
Idempotent: skips any file that already has an SPDX-License-Identifier line
in its first 5 lines.

Usage:
  python3 scripts/add-spdx-headers.py          insert missing headers
  python3 scripts/add-spdx-headers.py --check  report-only, exit 1 if any
                                                file is missing a header
                                                (used by CI; never writes)
"""
import os
import sys

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))

SPDX = "SPDX-License-Identifier: Apache-2.0"
COPYRIGHT = "Copyright 2026 lava-toolkit contributors"

# extension -> (comment_prefix, needs_shebang_handling)
LINE_COMMENT = {
    ".go": "//",
    ".rs": "//",
    ".cpp": "//",
    ".hpp": "//",
    ".py": "#",
    ".sh": "#",
    ".yml": "#",  # e.g. .github/workflows/*.yml -- but see SKIP_PATH_PREFIXES
}
# files matched by exact basename rather than extension
NAMED_FILES = {
    "Makefile": "#",
    "go.mod": "//",
    "Cargo.toml": "#",
    "Dockerfile": "#",
    "docker-compose.yml": "#",
    "Caddyfile": "#",
}

SKIP_DIRS = {".git", "target", "__pycache__", "node_modules"}
SKIP_EXACT = {"Cargo.lock"}  # generated, not original expression
# Data/example content, not implementation code: job/test-definition YAML
# that gets submitted verbatim to LAVA, and the SBOM data files. A stray
# "# SPDX..." comment at the top wouldn't break LAVA (it strips comments),
# but these are meant to be copy-pastable example content, not "our code",
# so they're deliberately excluded from the automatic sweep.
SKIP_PATH_PREFIXES = ("templates/", "sbom/")


def already_has_spdx(lines):
    return any("SPDX-License-Identifier" in l for l in lines[:5])


def header_lines(prefix):
    return [f"{prefix} {SPDX}\n", f"{prefix} {COPYRIGHT}\n"]


def insert_after_shebang(lines, prefix):
    if lines and lines[0].startswith("#!"):
        return [lines[0]] + header_lines(prefix) + [""] + lines[1:] if False else \
               [lines[0]] + header_lines(prefix) + ["\n"] + lines[1:]
    return header_lines(prefix) + ["\n"] + lines


def process_file(path, prefix, check_only=False):
    with open(path, "r", encoding="utf-8") as f:
        lines = f.readlines()
    if already_has_spdx(lines):
        return "skip (already has SPDX)"
    if check_only:
        return "missing"
    new_lines = insert_after_shebang(lines, prefix)
    with open(path, "w", encoding="utf-8") as f:
        f.writelines(new_lines)
    return "updated"


def main():
    check_only = "--check" in sys.argv[1:]
    updated, skipped, missing = 0, 0, 0
    for dirpath, dirnames, filenames in os.walk(ROOT):
        dirnames[:] = [d for d in dirnames if d not in SKIP_DIRS]
        for fname in filenames:
            full = os.path.join(dirpath, fname)
            rel = os.path.relpath(full, ROOT)
            if fname in SKIP_EXACT or rel.startswith(SKIP_PATH_PREFIXES):
                continue
            _, ext = os.path.splitext(fname)
            prefix = None
            if fname in NAMED_FILES:
                prefix = NAMED_FILES[fname]
            elif ext in LINE_COMMENT:
                prefix = LINE_COMMENT[ext]
            if prefix is None:
                continue
            result = process_file(full, prefix, check_only=check_only)
            rel = os.path.relpath(full, ROOT)
            if result == "updated":
                updated += 1
                print(f"updated: {rel}")
            elif result == "missing":
                missing += 1
                print(f"MISSING SPDX header: {rel}")
            else:
                skipped += 1
                print(f"skipped: {rel} ({result})")

    if check_only:
        print(f"\n{missing} missing, {skipped} already OK")
        if missing > 0:
            print("Run: python3 scripts/add-spdx-headers.py   (without --check) to fix.")
            sys.exit(1)
        return

    print(f"\n{updated} updated, {skipped} skipped")


if __name__ == "__main__":
    main()
