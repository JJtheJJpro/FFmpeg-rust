# Rust workspace

This is an opt-in Rust workspace for the parallel FFmpeg port described in
[`../RUST.md`](../RUST.md). It does not participate in the existing
`configure`/Make build. The crate skeletons intentionally expose no FFmpeg
functionality; they are organizational boundaries, not completed ports.

## Check the workspace

Run these commands from this directory with stable Rust 1.99 or newer:

```sh
cargo fmt --all -- --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
```

Regenerate the initial source mapping from the Git index after changing the
tracked C/C++ source or header inventory:

```sh
python scripts/update_manifest.py
```

The manifest records planned Rust locations and `not_started` status only.
It does not claim that any source has been translated or validated.

## Initial inventory

The initial mapping was generated from the Git index at revision
`0b952386a08b626e8e5807761499cb8d1c4763b3`. It contains 4,715 paths:
3,454 `.c`, 6 `.cpp`, 1,253 `.h`, and 2 `.hpp` files. Regenerate the manifest
from the current index when the tracked source/header inventory changes.
