#!/usr/bin/env python3
"""Generate the Rust porting manifest from the tracked Git source inventory.

The manifest has one row per tracked .c/.cpp/.h/.hpp file. The `dependencies`
column lists the in-scope headers that file includes, so a manifest row points at
the legacy paths its port depends on.

Paths are relative to the file's subsystem: `libavutil/lls.c` and
`libavutil/lls.h` both target `crates/ffmpeg-rust-avutil/src/lls.rs`, because a
Rust module carries the declarations of its header, and a `foo_internal.h`
header belongs to that same `foo` module because there is no separate header
tree.

`--merge` keeps the recorded status, validation, and notes of paths that are
already listed, so regenerating after an upstream merge does not erase progress.
`--check` only verifies that the manifest path set still matches the Git index.
"""

import argparse
import csv
import sys
from pathlib import Path

from _inventory import ROOT, in_scope_includes, tracked_cpp_paths

MANIFEST = ROOT / "rust" / "PORTING-MANIFEST.csv"
PACKAGE_BY_SUBSYSTEM = {
    "libavutil": "avutil",
    "libavcodec": "avcodec",
    "libavformat": "avformat",
    "libavfilter": "avfilter",
    "libswresample": "swresample",
    "libswscale": "swscale",
    "libavdevice": "avdevice",
    "fftools": "fftools",
}
FIELDS = (
    "legacy_path",
    "rust_path",
    "subsystem",
    "kind",
    "dependencies",
    "status",
    "validation",
    "notes",
)
PROVISIONAL_NOTE = "Provisional target; Rust behavior is not implemented."


def build_row(legacy_path, tracked, previous):
    path = Path(legacy_path)
    parts = path.parts
    subsystem = parts[0] if len(parts) > 1 else "root"
    package = PACKAGE_BY_SUBSYSTEM.get(subsystem, "support")
    is_header = path.suffix in {".h", ".hpp"}
    relative = Path(*parts[1:]) if len(parts) > 1 else path
    # `foo_internal.h` describes the internals of the `foo` module, which is
    # where its declarations live (`base64_internal.h` -> `base64.rs`).
    if is_header and relative.stem.endswith("_internal"):
        relative = relative.with_name(
            relative.stem[: -len("_internal")] + relative.suffix
        )
    rust_path = (
        Path("rust")
        / "crates"
        / f"ffmpeg-rust-{package}"
        / "src"
        / relative.with_suffix(".rs")
    )

    if is_header:
        kind = "header"
    elif subsystem in {"tests", "doc"}:
        kind = "test_or_documentation_support"
    elif subsystem in {"tools", "ffbuild"}:
        kind = "build_or_tool_support"
    elif subsystem == "compat":
        kind = "compatibility_support"
    else:
        kind = "implementation"

    row = {
        "legacy_path": legacy_path,
        "rust_path": rust_path.as_posix(),
        "subsystem": subsystem,
        "kind": kind,
        "dependencies": ";".join(sorted(in_scope_includes(legacy_path, tracked))),
        "status": "not_started",
        "validation": "",
        "notes": PROVISIONAL_NOTE,
    }
    if previous is not None:
        row["status"] = previous.get("status") or row["status"]
        row["validation"] = previous.get("validation", "")
        row["notes"] = previous.get("notes") or row["notes"]
    return row


def read_previous():
    if not MANIFEST.is_file():
        return {}
    with MANIFEST.open(newline="", encoding="utf-8") as manifest:
        return {row["legacy_path"]: row for row in csv.DictReader(manifest)}


def check(paths):
    if not MANIFEST.is_file():
        print(f"missing {MANIFEST}", file=sys.stderr)
        return 1
    with MANIFEST.open(newline="", encoding="utf-8") as manifest:
        recorded = [row["legacy_path"] for row in csv.DictReader(manifest)]
    expected = set(paths)
    actual = set(recorded)
    status = 0
    for missing in sorted(expected - actual):
        print(f"missing row: {missing}", file=sys.stderr)
        status = 1
    for extra in sorted(actual - expected):
        print(f"stale row: {extra}", file=sys.stderr)
        status = 1
    if len(recorded) != len(actual):
        print("duplicate rows in the manifest", file=sys.stderr)
        status = 1
    if status == 0:
        print(f"ok: {len(recorded)} manifest rows match the Git index")
    return status


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument(
        "--merge",
        action="store_true",
        help="keep recorded status, validation, and notes for existing paths",
    )
    parser.add_argument(
        "--check",
        action="store_true",
        help="only verify that the manifest matches the Git index",
    )
    args = parser.parse_args()

    paths = tracked_cpp_paths()
    if args.check:
        return check(paths)

    tracked = set(paths)
    previous = read_previous() if args.merge else {}
    rows = [build_row(path, tracked, previous.get(path)) for path in paths]

    with MANIFEST.open("w", newline="", encoding="utf-8") as manifest:
        writer = csv.DictWriter(manifest, fieldnames=FIELDS)
        writer.writeheader()
        writer.writerows(rows)

    tracked_progress = sum(1 for row in rows if row["status"] != "not_started")
    preserved = " (merge)" if args.merge else ""
    print(
        f"Wrote {len(rows)} rows to {MANIFEST.relative_to(ROOT)}{preserved}; "
        f"{tracked_progress} rows have progress recorded"
    )
    return 0


if __name__ == "__main__":
    sys.exit(main())
