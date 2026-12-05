"""Shared inventory helpers for the Rust port scripts."""

import re
import subprocess
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
EXTENSIONS = {".c", ".cpp", ".h", ".hpp"}
_INCLUDE = re.compile(rb'^[ \t]*#[ \t]*include[ \t]+"([^"]+)"', re.MULTILINE)


def tracked_cpp_paths():
    """Every tracked .c, .cpp, .h, and .hpp path, sorted."""
    result = subprocess.run(
        ["git", "ls-files", "-z"],
        cwd=ROOT,
        check=True,
        capture_output=True,
    )
    paths = (raw.decode("utf-8") for raw in result.stdout.split(b"\0") if raw)
    return sorted(path for path in paths if Path(path).suffix in EXTENSIONS)


def in_scope_includes(legacy_path, tracked):
    """The in-scope headers `legacy_path` includes with quotes.

    Includes are resolved relative to the including file and to the repository
    root, the two forms the original tree uses (for example `"crc.h"` and
    `"libavutil/crc.h"`). Only tracked C/C++ paths are returned.
    """
    text = (ROOT / legacy_path).read_bytes()
    found = set()
    for raw in _INCLUDE.findall(text):
        include = raw.decode("utf-8", "replace")
        for candidate in (Path(legacy_path).parent / include, Path(include)):
            normalized = _normalize(candidate)
            if normalized in tracked:
                found.add(normalized)
    return found


def _normalize(path):
    parts = []
    for part in path.as_posix().split("/"):
        if part in ("", "."):
            continue
        if part == "..":
            if parts:
                parts.pop()
            continue
        parts.append(part)
    return "/".join(parts)
