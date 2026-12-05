#!/usr/bin/env python3
"""Write the cross-subsystem include map used to define crate boundaries.

The full include graph has tens of thousands of edges, almost all of them inside
one subsystem. The edges that constrain the Rust crate graph are the ones that
cross a subsystem boundary, so this map records those and the manifest's
`dependencies` column records the rest.

Output: rust/DEPENDENCY-MAP.csv, one row per (including file, included header)
pair whose top-level directory differs.
"""

import csv
from collections import Counter

from _inventory import ROOT, in_scope_includes, tracked_cpp_paths

OUTPUT = ROOT / "rust" / "DEPENDENCY-MAP.csv"
FIELDS = ("legacy_path", "from_subsystem", "include_path", "to_subsystem")


def subsystem(path):
    return path.split("/")[0] if "/" in path else "root"


def main():
    paths = tracked_cpp_paths()
    tracked = set(paths)
    rows = []
    pairs = Counter()
    for legacy_path in paths:
        source = subsystem(legacy_path)
        for include in sorted(in_scope_includes(legacy_path, tracked)):
            target = subsystem(include)
            if source == target:
                continue
            rows.append(
                {
                    "legacy_path": legacy_path,
                    "from_subsystem": source,
                    "include_path": include,
                    "to_subsystem": target,
                }
            )
            pairs[(source, target)] += 1

    with OUTPUT.open("w", newline="", encoding="utf-8") as output:
        writer = csv.DictWriter(output, fieldnames=FIELDS)
        writer.writeheader()
        writer.writerows(rows)

    print(f"Wrote {len(rows)} cross-subsystem includes to {OUTPUT.relative_to(ROOT)}")
    for (source, target), count in pairs.most_common(15):
        print(f"  {source:16} -> {target:12} {count}")


if __name__ == "__main__":
    main()
