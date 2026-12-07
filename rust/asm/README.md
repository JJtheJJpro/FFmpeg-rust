# Assembly sources (copy)

Byte-identical copies of every assembly source tracked by the original tree:
430 files (240 `.S`, 190 `.asm`, 7,004,182 bytes) at revision
`ef66e8ead0e0a5c2c5bc6371eac9826a1b0975aa`, laid out under the same relative
paths.

Assembly stays assembly. These files are inputs to the Rust build, which
assembles them and calls the resulting symbols through `extern "C"`; they are not
translated into portable Rust. The originals under `libav*/`, `tests/` and
`compat/` are untouched and remain authoritative — see the "Read-only original
tree" section of [`../RUST.md`](../RUST.md).

## Why a copy exists

The Rust build must not reach into, or write inside, the original tree, and it
must not modify `configure`/Make to build these objects. Keeping the sources
here gives the workspace a self-contained assembly surface.

## Keeping the copy honest

The copy is verified against the originals, not trusted:

```sh
# from the repository root, must print nothing
git ls-files '*.S' '*.asm' | while read -r f; do cmp -s "$f" "rust/asm/$f" || echo "drift: $f"; done
```

Re-copy after merging the original branch:

```sh
git ls-files '*.S' '*.asm' | while read -r f; do mkdir -p "rust/asm/$(dirname "$f")"; cp "$f" "rust/asm/$f"; done
```

## How the build uses them

`crates/ffmpeg-rust-avutil/build.rs` mirrors the original rule from
`ffbuild/common.mak`:

```text
nasm -f <format> -I<asm root>/ -I<source dir>/ -P<config.asm> -o <object>
```

- `selection/<nasm format>.txt` lists the sources to assemble for that output
  format. Only `win64` exists so far: `libavutil/x86/cpuid.asm`, `emms.asm`,
  `lls.asm`, and `crc.asm`.
- `config/<nasm format>.asm` is the `config.asm` that `configure` generates for
  that target; see [`config/README.md`](config/README.md) for provenance.
- Objects go to Cargo's `OUT_DIR` and are linked into the crate's tests and
  binaries. Nothing is written next to the sources, here or in the original
  tree.

`win64` is the only wired target. `.S` sources are not assembled for win64,
because that is what `configure` selects there (nasm `.asm` only); ELF targets
need C preprocessing plus `config.h` and are not wired yet. A target without a
selection file builds no assembly and does not define `cfg(ffmpeg_rust_asm)`.

## Status

Four `libavutil` sources are assembled and exercised by
`crates/ffmpeg-rust-avutil/tests/x86_asm.rs` (6 tests: CPUID against
`core::arch`, `update_lls`/`evaluate_lls` against scalar references, the
kernels `avpriv_init_lls()` selects, and an `emms` smoke test). The remaining
426 files are copied but not yet selected by any build.
