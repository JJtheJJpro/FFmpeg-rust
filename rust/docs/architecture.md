# Rust architecture and boundaries

This is the Phase 1 design the port follows: crate boundaries, where code and
assembly live, how the C ABI and `unsafe` are confined, and how configure-time
feature selection is represented. The assembly integration it describes is
implemented for win64; everything else is the structure later phases fill in.

## Crate graph

| Crate | Legacy sources | Role |
| --- | --- | --- |
| `ffmpeg-rust-avutil` | `libavutil/` | types, memory, math, logging, checksums, CPU dispatch |
| `ffmpeg-rust-avcodec` | `libavcodec/` | codecs, bitstreams, parsers, DSP dispatch |
| `ffmpeg-rust-avformat` | `libavformat/` | demuxers, muxers, protocols |
| `ffmpeg-rust-avfilter` | `libavfilter/` | graph scheduling and filters |
| `ffmpeg-rust-swresample` | `libswresample/` | resampling and mixing |
| `ffmpeg-rust-swscale` | `libswscale/` | image conversion and scaling |
| `ffmpeg-rust-avdevice` | `libavdevice/` | platform capture and output |
| `ffmpeg-rust-fftools` | `fftools/` | command-line tools |
| `ffmpeg-rust-support` | `compat/`, `doc/`, `ffbuild/`, `tests/`, `tools/` | shims, examples, generators, tests |

The dependency direction follows the original libraries. `rust/DEPENDENCY-MAP.csv`
records every cross-subsystem `#include` (10,926 edges at the baseline), which is
the evidence for the ordering rather than an assumption:

```text
libavcodec   -> libavutil     4,367
libavfilter  -> libavutil     2,513
libavformat  -> libavutil     1,796
libavformat  -> libavcodec      407
tests        -> libavutil       331
libswscale   -> libavutil       321
fftools      -> libavutil       270
libavdevice  -> libavutil       179
...
```

Regenerate it with `python scripts/gen_dependency_map.py`. Includes inside one
subsystem stay in the manifest's `dependencies` column; only boundary-crossing
edges are listed in the map. No cycle exists in the original include graph at
this level, and the port must not introduce one just to mirror header inclusion.

## Placement

- Implementation and header files mirror the legacy path below their crate,
  relative to the subsystem: `libavcodec/ac3dec.c` maps to
  `crates/ffmpeg-rust-avcodec/src/ac3dec.rs`.
- A header maps to the same module as its implementation, because a Rust module
  carries its header's declarations: `libavutil/lls.h` and `libavutil/lls.c`
  both target `crates/ffmpeg-rust-avutil/src/lls.rs`. There is no separate
  header tree.
- Assembly bindings live in the owning crate (`src/x86/`, with the CPU
  detection and initializer counterparts in `cpu.rs` and `lls_init.rs`) and
  declare the symbols with `unsafe extern "C"`.
- The assembly itself is the byte-identical copy in `rust/asm/<legacy path>`.
- The Rust build chooses sources per nasm output format in
  `rust/asm/selection/<format>.txt` and reads the configure-generated
  `rust/asm/config/<format>.asm`.

No empty `.rs` file exists to pad a file count: a module appears when it has a
counterpart worth compiling.

## C ABI strategy

There is no C ABI between Rust components. `extern "C"` appears only where the
boundary is real:

- call into retained assembly, declared in the owning crate, with the calling
  convention the assembly expects (`cglobal` on win64 uses the x64 C convention);
- call platform runtime functions that Rust does not provide, behind one safe
  wrapper per function: `bprint`'s `crt::strftime_into` is the first, taking
  `&CStr` and `&mut [u8]` so NUL termination and the destination length are
  enforced by its signature;
- Phase 6 export of the libraries: `#[unsafe(no_mangle)]` entry points in a
  narrow `src/abi/` module with `#[repr(C)]` types.

Layout-sensitive types get compile-time assertions. `LlsModel` in
`ffmpeg-rust-avutil::lls` asserts the offsets of `coeff`, `variance`,
`indep_count`, and the function pointers, plus the total size, against
`libavutil/lls.h`, because the assembly addresses the arrays with a fixed
stride. A type is never assumed to match C because both are `repr(C)`; the
offsets are checked. `bprint::Tm` and `parseutils::Tm` are the exceptions that cannot be checked at
compile time: both repeat the Windows CRT's `struct tm` layout. The compiled-C
`strftime` records check that layout, and the parse-time local/current-date
tests exercise the CRT calls through `parseutils::Tm`.

## Unsafe policy

- `unsafe` is confined to assembly bindings, the safe platform-runtime wrappers
  (currently `bprint`'s `crt::strftime_into`), and, later, the C ABI module.
  Library logic is safe Rust, and the bprint buffer logic contains no `unsafe`.
- The workspace sets `unsafe_op_in_unsafe_fn = "deny"`; every `unsafe` block has
  a `SAFETY:` comment and every `unsafe fn` documents its preconditions under
  `# Safety`.
- Safe wrappers own the invariants: alignment, lengths, and CPU-feature checks.
  Raw assembly entry points stay `unsafe` until the module that guarantees their
  preconditions exists (for example `lls`'s ownership of its model buffer).
- `unsafe` is never used to silence the borrow checker or to share state between
  threads.

## Feature selection

- Build scripts derive cfgs from the Cargo target. The assembly script currently
  emits `cfg(ffmpeg_rust_asm)` only when the target's nasm format has a selection
  and the sources assemble.
- Configure-level feature gates (`CONFIG_*`, `HAVE_*`) are mirrored as Rust cfgs
  or Cargo features driven by a checked-in Rust-side configuration, never by
  reading or editing the original `config.h` at build time. A feature that
  changes ABI, layout, or available symbols is compile-time only.
- Optional components keep failing closed: an unavailable backend is absent, not
  a success-shaped stub.

## Assembly integration

`ffmpeg-rust-avutil/build.rs` mirrors the original rule in `ffbuild/common.mak`:

```text
nasm -f <win64|elf64|macho64|...> -I<asm root>/ -I<source dir>/ -P<config.asm> -o <obj>
```

- The target's nasm format comes from `CARGO_CFG_TARGET_ARCH`/`_OS`.
- `NASM` overrides the assembler path; otherwise `nasm` must be on `PATH`. A
  target that has a selection but no assembler fails the build, matching
  configure requiring yasm/nasm when x86asm is enabled. A target with no
  selection assembles nothing and does not define `cfg(ffmpeg_rust_asm)`.
- `config.asm` is the unmodified output of the original `configure` (see
  `asm/config/README.md` for provenance and regeneration).
- Objects are emitted under `OUT_DIR`, never into the source tree, and linked
  with `cargo:rustc-link-arg`. That covers this crate's libraries, tests, and
  examples. Before another crate calls these symbols, the objects must be packed
  into a static archive (`cargo:rustc-link-lib`) so the link metadata
  propagates; that is the next build-integration step.
- `.S` sources are not built on win64, which is what `configure` selects for this
  target (nasm `.asm` only). ELF targets need the C preprocessor plus `config.h`
  and are not wired yet; they keep no selection file and therefore build nothing.

## Generated data

Table generators are ported to Rust and run by the Rust build; the original
generators stay untouched. Generated tables are validated against the original
output. `crc` already takes this route: its 257-entry tables are generated in
Rust and compared with the hardcoded tables in `libavutil/crc.c`.

## Validation model

- Unit and property tests for pure logic.
- Differential checks against the original implementation: recorded results
  from the compiled `libavutil.a` (`tests/c_reference.rs`, 2,838 records today;
  `lls` solve output and `av_bessel_i0` are compared as raw `f64` bit patterns,
  and the CPU record only on the CPU it was recorded from), and the retained
  assembly against scalar Rust references (CPUID, `update_lls`, `evaluate_lls`).
- FATE and the differential suite run against the original build, never a merged
  artifact.

## Open items

- `.S` preprocessing for ELF/Mach-O targets (config headers, include paths).
- Archive-based propagation of assembled objects to dependent crates.
- CPU detection and dispatch (`av_get_cpu_flags`, `*_init_*`) so callers select
  the same suffixed assembly symbols the C build does.
- Extending the compiled-C reference to each further slice as it lands.
