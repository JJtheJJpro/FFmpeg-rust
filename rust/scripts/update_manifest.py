#!/usr/bin/env python3
"""Generate the Rust porting manifest from the tracked Git source inventory."""

import csv
import subprocess
from pathlib import Path


ROOT = Path(__file__).resolve().parents[2]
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
EXTENSIONS = {".c", ".cpp", ".h", ".hpp"}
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


def main():
    result = subprocess.run(
        ["git", "ls-files", "-z"],
        cwd=ROOT,
        check=True,
        capture_output=True,
    )
    paths = sorted(
        path.decode("utf-8")
        for path in result.stdout.split(b"\0")
        if path and Path(path.decode("utf-8")).suffix in EXTENSIONS
    )

    with MANIFEST.open("w", newline="", encoding="utf-8") as manifest:
        writer = csv.DictWriter(manifest, fieldnames=FIELDS)
        writer.writeheader()
        for legacy_path in paths:
            path = Path(legacy_path)
            subsystem = path.parts[0] if len(path.parts) > 1 else "root"
            package = PACKAGE_BY_SUBSYSTEM.get(subsystem, "support")
            is_header = path.suffix in {".h", ".hpp"}
            rust_path = (
                Path("rust")
                / "crates"
                / f"ffmpeg-rust-{package}"
                / "src"
                / ("headers" if is_header else "")
                / path.with_suffix(".rs")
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

            writer.writerow(
                {
                    "legacy_path": legacy_path,
                    "rust_path": rust_path.as_posix(),
                    "subsystem": subsystem,
                    "kind": kind,
                    "dependencies": "",
                    "status": "not_started",
                    "validation": "",
                    "notes": "Provisional target; Rust behavior is not implemented.",
                }
            )

    print(f"Wrote {len(paths)} rows to {MANIFEST.relative_to(ROOT)}")


if __name__ == "__main__":
    main()
