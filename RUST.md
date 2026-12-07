# Rust Port Plan

## Purpose

This repository carries a second, independent implementation of FFmpeg in Rust,
under `rust/`.

The original C and C++ tree is the source of truth. It stays exactly as it is:
every tracked `.c`, `.cpp`, `.h`, and `.hpp` path keeps its content, location,
name, build rules, and behavior. The Rust workspace is a parallel alternative
implementation of the same behavior, written from the original sources and
validated against them. The two are not sequenced into a replacement; the C/C++
implementation remains available, buildable, and authoritative.

The goal is complete coverage: every tracked C/C++ path has a Rust counterpart
that serves the same role, for the whole project — libraries, tools, tests,
examples, table generators, platform shims, and build helpers alike. A Rust file
that wraps, includes, or links the original C implementation is not a Rust
alternative to it; it is a shell around the original.

Assembly stays assembly. Hand-written `.S` and `.asm` sources are part of the
original tree and are never translated into portable Rust. The Rust
implementation calls them.

## Read-only original tree

The original tree is read-only for this effort. Everything at the repository
root and below is protected except two things: the Rust workspace `rust/` and the
port documentation `RUST.md`.

- Do not modify, reformat, rename, move, or delete any tracked path outside
  `rust/` and `RUST.md`, including `configure`, `Makefile`, `ffbuild/*.mak`,
  headers, sources, tests, `doc/`, packaging metadata, and CI configuration —
  including adding new workflow files.
- Do not add files outside `rust/` (no generated headers, no build directories, no
  scratch outputs). Build into `rust/target` or outside the repository.
- Do not create C or C++ files anywhere in the repository.
- Run the legacy build out of tree (`mkdir -p /tmp/ffbuild && cd /tmp/ffbuild &&
  /path/to/ffmpeg/configure ...`) so that neither configure nor FATE writes into
  the source tree.
- The port never rewires the original build. Any change to `configure`,
  `Makefile`, or `ffbuild/*.mak` is outside this plan and requires separate
  maintainer authorization; it is not an implementation step here.
- If a Rust counterpart needs behavior the original gets from a defect, record the
  discrepancy in the manifest and reproduce the original behavior (or document
  and review the intentional difference). Do not fix the original source.

Enforcement: before every commit, and in every review, this must print nothing:

```sh
git status --porcelain -- . ':(exclude)rust/' ':(exclude)RUST.md'
git diff --stat HEAD -- . ':(exclude)rust/' ':(exclude)RUST.md'
```

Untracked files outside `rust/` count as violations, not as noise. A change that
touches a protected path is rejected regardless of how small or mechanical it
looks, including whitespace and line-ending normalization.

## Baseline and scope

The inventory below was taken from the Git index at revision
`ef66e8ead0e0a5c2c5bc6371eac9826a1b0975aa`. Rebuild it from the current index
before each wave and update the mapping manifest when sources are added,
removed, or renamed. These are baselines, not permanent counts: the original
tree keeps moving, and the Rust alternative follows it.

| Extension | Tracked files | Required outcome |
| --- | ---: | --- |
| `.c` | 3,555 | Rust implementation serving the same role; C file unchanged |
| `.cpp` | 6 | Rust implementation serving the same role; C++ file unchanged |
| `.h` | 1,292 | Rust module/type/constant definitions serving the same role; header unchanged |
| `.hpp` | 2 | Same as `.h` |
| **Total** | **4,855** | **Every path has a validated Rust counterpart, and none is modified** |

The C++ paths at this baseline are all inside two libraries:

- `libavdevice/decklink_common.cpp`
- `libavdevice/decklink_dec.cpp`
- `libavdevice/decklink_enc.cpp`
- `libavfilter/dnn/dnn_backend_torch.cpp`
- `libavfilter/ocio_wrapper.cpp`
- `libavfilter/ocio_wrapper.hpp`
- `libavfilter/vsrc_gfxcapture_winrt.cpp`
- `libavfilter/vsrc_gfxcapture_winrt.hpp`

### Inventory by top-level subsystem

Counts include nested directories; the assembly column is listed for planning
only, because those files are retained rather than translated.

| Directory | `.c` | `.cpp` | `.h` | `.hpp` | C/C++ paths | assembly (retained) |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| `compat/` | 5 | 0 | 16 | 0 | 21 | 0 |
| `doc/` | 25 | 0 | 0 | 0 | 25 | 0 |
| `ffbuild/` | 1 | 0 | 0 | 0 | 1 | 0 |
| `fftools/` | 32 | 0 | 18 | 0 | 50 | 0 |
| `libavcodec/` | 1,676 | 0 | 749 | 0 | 2,425 | 296 |
| `libavdevice/` | 51 | 3 | 16 | 0 | 70 | 0 |
| `libavfilter/` | 607 | 3 | 110 | 2 | 722 | 51 |
| `libavformat/` | 633 | 0 | 117 | 0 | 750 | 0 |
| `libavutil/` | 225 | 0 | 198 | 0 | 423 | 31 |
| `libswresample/` | 30 | 0 | 7 | 0 | 37 | 7 |
| `libswscale/` | 91 | 0 | 30 | 0 | 121 | 35 |
| `tests/` | 148 | 0 | 30 | 0 | 178 | 10 |
| `tools/` | 31 | 0 | 1 | 0 | 32 | 0 |
| **Total** | **3,555** | **6** | **1,292** | **2** | **4,855** | **430** |

Template sources, generated-code inputs, platform-specific files, tests,
examples, and build-support C files are all in scope. None may be skipped
silently because it is not shipped runtime library code; each needs the Rust
equivalent of its role (a Rust test for a C test program, a Rust generator for a
generated table, and so on).

### Assembly (retained)

The repository tracks 430 assembly sources: 240 `.S` (preprocessed assembly) and
190 x86 `.asm` (nasm/yasm syntax). Their distribution:

| Directory | `.S` | `.asm` |
| --- | ---: | ---: |
| `libavcodec/` | 181 | 115 |
| `libavfilter/` | 8 | 43 |
| `libavutil/` | 19 | 12 |
| `libswresample/` | 4 | 3 |
| `libswscale/` | 21 | 14 |
| `tests/` (including `checkasm`) | 7 | 3 |

These files stay assembly, stay where they are, and are never edited by this
effort. See [Assembly and ISA-specific code policy](#assembly-and-isa-specific-code-policy).

### Other non-C/C++ sources

The tree also contains 5 Objective-C `.m`, 10 CUDA `.cu`, 14 OpenCL `.cl`, 69
`.glsl` shader, and 7 `.v` sources, plus scripts and build descriptions. They are
not C/C++ translation units, so the port does not translate them and does not
modify them. Every one that a Rust implementation depends on must be recorded as
a dependency and must work end to end before the dependent feature is claimed as
working.

## Conversion rules

1. **The original tree is read-only.** Nothing outside `rust/` and `RUST.md`
   changes — see [Read-only original tree](#read-only-original-tree). No
   deletions, no renames, no in-place edits, no build-file changes, ever, as part
   of this port.
2. **Parallel, not replacement.** The Rust workspace is a second implementation
   that coexists with the original. Both must remain buildable and correct. There
   is no cutover step and no removal phase.
3. **No Rust shell over C.** The Rust counterpart may not `include!`/bindgen the
   original sources or link the original C objects to supply its behavior. A
   temporary bridge is a non-terminal manifest state and must be resolved before
   its milestone closes. Assembly is the one deliberate exception, because it is
   explicitly out of translation scope.
4. **Headers get Rust counterparts too.** A header's declarations, constants, and
   inline logic are reproduced as Rust modules, types, and functions that serve
   the same role. The header itself stays where it is, untouched.
5. **Behavior first.** The Rust alternative matches semantics: observable
   behavior, bit-exact output where tests or external compatibility require it,
   error codes, diagnostics, feature gates, platform restrictions, and any ABI
   that outside consumers rely on.
6. **Assembly stays assembly.** See the next section. Never claim a file is
   covered by rewriting its assembly into portable Rust.
7. **Two builds, no shared build machinery.** The Rust alternative builds from
   `rust/` with Cargo and produces its own artifacts. The original configure/Make
   build is untouched and remains the project build. Nothing is added to
   `configure`, `Makefile`, or `ffbuild/*.mak`.
8. **Licensing is per component.** FFmpeg mixes differently licensed parts and
   optional features; determine the applicable license before translating and
   carry the notices and attribution into the Rust files.
9. **Coverage is the finish line, not substitution.** The port is complete when
   every in-scope path has a validated Rust counterpart and the protected tree is
   byte-for-byte unchanged.

## Assembly and ISA-specific code policy

- The `.S` and `.asm` sources are read-only inputs. The Rust build assembles them
  from byte-identical copies under `rust/asm/` (verified with `cmp` against the
  originals) into its own artifacts; it never edits, moves, or regenerates the
  originals or the copies in place.
- Rust declares the symbols with `extern "C"` in the owning module and calls them
  exactly as the C code does.
- Assembly is built from the Rust build: `.S` through `cc` or `global_asm!`
  (whichever preserves its preprocessing and include behavior), `.asm` through
  nasm/yasm invocations that mirror the flags `configure` selects per
  architecture. Output goes to `rust/target`, never into the source tree.
- `.S` files are C-preprocessed and use `#if`, `#include`, and generated config
  headers. Reproduce that preprocessing in the Rust build, or express the
  conditions with `cfg`, so build-time selection matches the original build.
- Inline assembly and intrinsics inside a C function are reproduced with
  `core::arch::asm!` (documented operands, clobbers, options) or `core::arch`
  intrinsics inside the Rust file. Replacing them with portable scalar Rust is a
  separate, benchmarked decision — not part of this port.
- CPU detection and dispatch (`av_get_cpu_flags` and the per-ISA `*_init_*`
  routines) becomes Rust dispatch code that selects the same assembly symbols,
  honoring the same build-time and run-time gating. Unsupported ISA/platform
  combinations keep failing the same way they do now.
- Assembly is never modified to accommodate the Rust build. If a required symbol
  or flag cannot be reached without editing an assembly source, that is a blocker
  to record, not an edit to make.
- Assembly changes are out of scope; validating the Rust dispatch against them is
  in scope and uses `checkasm` from the original build.

## Rust workspace and mapping

The workspace lives under `rust/` and does not place Rust modules inside the
original source directories. Crate boundaries follow the existing subsystem
dependency direction:

- `ffmpeg-rust-avutil`: common types, buffers, memory-safe primitives, math,
  logging, and shared utility behavior.
- `ffmpeg-rust-avcodec`: codecs, bitstreams, parsers, and DSP dispatch.
- `ffmpeg-rust-avformat`: demuxers, muxers, protocols, and format logic.
- `ffmpeg-rust-avfilter`: filter graph and filters.
- `ffmpeg-rust-swresample`, `ffmpeg-rust-swscale`: resampling/mixing and image
  conversion/scaling.
- `ffmpeg-rust-avdevice`: platform capture and output adapters.
- `ffmpeg-rust-fftools`: the command-line tools and their shared support.
- `ffmpeg-rust-support`: examples, generators, tests, and compatibility shims.

These names are organizational, not a claim that the C libraries can be
translated independently without interface work. Confirm dependency cycles,
build features, and public ABI requirements during the architecture phase, and
do not introduce crate cycles just to mimic C header inclusion.

For ordinary implementation files, the starting mapping mirrors the legacy path
below the owning crate and replaces the extension with `.rs` (for example,
`libavcodec/ac3dec.c` to
`rust/crates/ffmpeg-rust-avcodec/src/libavcodec/ac3dec.rs`). Headers may map to
one or several Rust modules because a C header can declare types shared by many
translation units; record every header-to-module mapping. Do not create empty
`.rs` files to satisfy a filename count.

## Per-file manifest

Maintain the checked-in manifest (`rust/PORTING-MANIFEST.csv`, generated by
`rust/scripts/update_manifest.py`) as the source of truth for scope and
progress. Each in-scope C/C++ path gets exactly one row, or an explicit
many-to-many mapping. Fields:

| Field | Meaning |
| --- | --- |
| `legacy_path` | Exact tracked `.c`, `.cpp`, `.h`, or `.hpp` path (never modified) |
| `rust_path` | Rust file(s), module, or crate that provides the alternative |
| `subsystem` | Owning library, tool, test/support area, or compatibility layer |
| `kind` | Implementation, public interface, internal header, template, test, platform-specific, or build support |
| `dependencies` | Related legacy paths, assembly sources, generated inputs, external libraries, and platform facilities |
| `status` | One of the migration states below |
| `validation` | Differential, FATE, property, or golden checks that cover this file |
| `notes` | Decisions, feature gates, ABI constraints, license review, discrepancies from the original |

Migration states: `not_started`, `inventory_complete`, `design_reviewed`,
`in_progress`, `implemented`, `tested`, `verified` (behavior matched against the
original and covered by validation), plus `deferred_with_reason` and `blocked`.
A file reaches `verified` when its Rust counterpart exists, its validation
passes, and no behavior is supplied by the original C. A deferral is not
completion: it needs an owner, a reason, the affected functionality, and a plan.

Assembly sources do not get rows of their own; they are recorded in the
`dependencies` column of every C/C++ row that calls into them, so the retained
assembly surface is auditable from the manifest.

## Execution plan

### Phase 0 — Baseline, inventory, and the differential reference

1. Record the original revision, the tracked inventory, supported platform/build
   configurations, and the current configure, build, and test commands.
2. Confirm the baseline is reproducible: build out of tree, run FATE, and record
   the representative command-line and library checks the Rust alternative will be
   compared against. The original sources are the permanent differential
   reference, so this baseline is documentation of expected results, not a
   rescue copy.
3. Generate the manifest from the Git index, covering `doc/`, `tests/`, `tools/`,
   `compat/`, and `ffbuild/`, not only production library code.
4. Classify files by subsystem, interface role, platform, generated or templated
   role, test/example role, and feature guards; record which files depend on
   retained assembly.
5. Ship the read-only check as `rust/scripts/check_readonly.sh` and document it, so
   every later change can be verified against it.

**Exit gate:** the manifest covers every in-scope tracked file exactly once,
counts reconcile with the Git index (4,855 paths at this baseline), the baseline
test results are recorded, and `git status` outside `rust/` is clean.

### Phase 1 — Trace dependencies and define the Rust boundaries

1. Build a dependency map from includes, symbols, build lists, configure-time
   feature checks, generated headers, and conditional compilation, and link each
   dependency to manifest paths.
2. Identify public C ABI entry points, struct layouts, callbacks,
   ownership/lifetime rules, error codes, threading contracts, and APIs consumed
   outside the repository.
3. Identify code requiring intrinsics, assembly, atomics, alignment guarantees,
   custom allocators, hardware APIs, device SDKs, and external libraries.
4. Design the crate and module graph, public API strategy, feature
   representation, generated-data strategy, and cross-platform abstraction.
5. Decide where a C ABI must be exposed, and confine `extern "C"` entry points and
   `unsafe` to narrow modules with documented ownership, pointer validity,
   synchronization, and error invariants.
6. Specify naming and placement for translated code, tests, generated tables,
   platform code, feature-gated modules, and the assembly bindings they call.

**Exit gate:** architecture review approves crate boundaries, ABI strategy,
assembly integration, and the handling plan for every external, platform, and
generated dependency.

### Phase 2 — Rust workspace and assembly build

1. Add the Cargo workspace under `rust/` with crate skeletons that compile
   without claiming unimplemented functionality; keep incomplete modules gated
   or unexported.
2. Integrate the retained assembly read-only: build scripts that assemble `.S` and
   `.asm` from the copies in `rust/asm/` with the per-architecture flags
   `configure` selects, and `extern "C"` symbol bindings in the owning crates.
3. Configure formatting, linting, tests, and the supported toolchain in `rust/`
   with the commands documented in `rust/README.md`, separate from the original
   build.
4. Ship the read-only check as `rust/scripts/check_readonly.sh`, which fails when
   anything outside `rust/` and `RUST.md` changes. Do not add or modify repository
   CI configuration to host it: those files are protected, and adopting the script
   in CI is a separate maintainer change, not part of this plan.
5. Do not touch the original build path.

**Exit gate:** the workspace and assembly build check successfully, the original
build and tests are unchanged and pass, and the read-only check is enforced.

### Phase 3 — Port the shared foundations

1. Translate `libavutil` first: scalar and enum definitions, error conventions,
   timestamps, logging, buffers, reference ownership, memory and alignment
   behavior, math, and common data structures.
2. Translate internal header declarations and inline helpers together with their
   implementations so the Rust side has a single source of truth, while the
   original header stays untouched.
3. Replace manual memory management with ownership and borrowing where that
   preserves observable semantics; use explicit checked arithmetic wherever the
   C behavior depends on bounds or overflow.
4. Preserve required C-compatible layouts and calling conventions only where they
   are part of an exercised ABI, and verify layouts instead of assuming Rust
   defaults match C.
5. Add focused and property tests for allocation/refcount behavior, overflow,
   bit operations, parsing, error propagation, and concurrency.
6. Move each manifest row to `verified` as its slice lands; never bulk-mark a
   directory complete.

**Exit gate:** foundational Rust APIs are tested, ABI-dependent layouts are
verified, differential checks match the original, and dependent crates build
against the Rust interfaces.

### Phase 4 — Port the multimedia libraries in dependency order

Work in small, reviewable feature groups. The sequence is a dependency guide,
not a mandate to finish one subsystem before testing anything:

1. `libavcodec`: bit readers/writers, parsers, shared codec infrastructure, then
   individual decoders, encoders, DSP paths, and codec tables, with dispatch into
   retained assembly.
2. `libavformat`: shared I/O and packet/container infrastructure, protocols, then
   individual demuxers and muxers.
3. `libswresample` and `libswscale`: shared conversion primitives and
   resampling/scaling paths, then format- and architecture-specific variants.
4. `libavfilter`: graph scheduling and shared filter infrastructure, then
   individual filters and hardware-backed variants.
5. `libavdevice`: shared device handling, then each platform backend, including
   the Decklink and WinRT sources currently written in C++.
6. `fftools`: shared option/error/reporting infrastructure, then each tool.

For every file group:

- Reproduce implementation logic together with its internal and public header
  definitions; preserve semantics, not C syntax.
- Preserve bit-exact output where FATE or external compatibility requires it.
  Document and review any intentional behavior difference before claiming
  equivalence.
- Retain feature gates and platform restrictions. Never replace a missing
  platform implementation with a success-shaped stub.
- Translate templates and table generators into an appropriate Rust generation or
  compile-time mechanism, and validate generated data against the original
  output. The original generator stays untouched.
- Keep architecture-specific optimized paths behind the same tested dispatch,
  calling the same retained assembly, with a tested generic fallback where the
  original build has one. Do not claim performance parity without benchmarks.
- Leave every original file exactly as it was; the manifest records the mapping,
  the validation, and any discrepancy.
- Where the Rust version needs the same object list `ffbuild/*.mak` encodes, keep
  that list inside `rust/` (for example a build script manifest) instead of
  editing the original build description.

**Exit gate for each group:** every mapped file has a reviewed Rust counterpart,
its tests pass, differential checks cover the supported behavior, and no
protected path changed.

### Phase 5 — Port tools, tests, examples, and build helpers

1. `doc/examples` and `doc/` C programs get Rust counterparts with the same
   behavior and documentation, living under `rust/`; the originals stay.
2. `tests/` C programs and helpers get Rust counterparts; FATE reference outputs
   stay where they are, because tests print actual results and FATE compares
   them.
3. `ffbuild/bin2c.c` and similar generators get Rust equivalents used by the Rust
   build only.
4. `compat/` shims get Rust modules implementing the same platform behavior,
   preserving the configuration conditions that select them.

**Exit gate:** every in-scope file outside the libraries has a Rust counterpart
exercised by tests or by the Rust build, and the protected tree is unchanged.

### Phase 6 — Deliver the Rust alternative

1. Make the Rust build produce its libraries and tools from `rust/`, including
   the retained assembly, honoring the same configure-time options, feature
   flags, symbol names where a public ABI is required, and packaging metadata
   kept on the Rust side.
2. Provide explicit `extern "C"` entry points for any ABI the Rust artifacts must
   expose, and verify symbol names, calling conventions, ownership, layouts,
   error mapping, and thread safety.
3. Do not link the Rust artifacts into the original configure/Make build. A mixed
   artifact would require editing the protected build files, which is outside this
   plan and needs separate maintainer authorization; record it as `blocked` with
   that reason if it becomes necessary.
4. Keep the two artifacts independently buildable and testable, and run the
   differential suite against the original build rather than a merged build.
5. Measure binary size, startup, throughput, memory use, and build requirements
   against the original build and publish the findings with the alternative.

**Exit gate:** the Rust build produces complete artifacts that pass FATE and the
differential suite on the supported matrix, the original build is untouched and
still passes, and both are documented as available.

### Phase 7 — Final audit

1. Reconcile the manifest against the tracked inventory: every in-scope path has
   a Rust counterpart in a terminal state.
2. Confirm the protected tree is pristine: the enforcement commands print
   nothing, and the original sources, headers, assembly, and build files are
   byte-for-byte as they were at the baseline revision.
3. Verify the retained assembly surface: every `.S`/`.asm` file is unchanged,
   assembled by the Rust build, dispatched, and clean under `checkasm`.
4. Confirm no Rust artifact leaks into the original tree (no generated files, no
   build directories, no stray outputs).
5. Publish the alternative: build instructions, supported features and limits,
   divergences from the original, license obligations, and how to compare against
   the original build.

**Exit gate:** the Rust alternative is complete, documented, and independently
buildable, and the original tree is provably untouched.

## Verification and acceptance

1. Run FATE against the Rust artifacts with the same inputs, options, and feature
   configuration as the original; compare outputs, metadata, return codes,
   diagnostics, and error cases.
2. Use the original build as the permanent differential reference for parsers,
   codecs, formats, conversions, and tools. The reference is always available
   because the original sources are never removed.
3. Use golden tests for bitstreams, packet/frame properties, timestamps,
   pixel/sample data, and generated tables.
4. Add fuzz and property tests for untrusted media inputs and boundary-heavy
   parsers; failures must be contained and reported, not converted into
   valid-looking output.
5. Run sanitizers, Miri, and concurrency tests over `unsafe` boundaries, and audit
   unsafe blocks for documented invariants.
6. Test supported operating systems, architectures, optional dependencies,
   hardware acceleration, and feature combinations. Mark unavailable targets as
   blocked rather than inferring support from a successful host build.
7. Benchmark important hot paths, including the assembly-backed ones, against the
   original build and check regressions against agreed thresholds. Benchmarks
   guide optimization; they never weaken correctness tests.

**Final acceptance criteria:**

- Every in-scope `.c`, `.cpp`, `.h`, and `.hpp` path has a manifest row in a
  terminal state and a validated Rust counterpart serving the same role.
- No tracked path outside `rust/` and `RUST.md` is added, modified, renamed, or
  deleted relative to the baseline revision; the enforcement commands print
  nothing.
- The retained `.S` and `.asm` sources are unchanged and are assembled and
  dispatched by the Rust build, with `checkasm` clean.
- The Rust artifacts reproduce FATE and the differential suite for the supported
  platform and feature matrix, independently of the original build.
- Public ABI behavior, intentional behavioral differences, performance findings,
  license obligations, and remaining limitations are documented in `rust/`.

## Risks and required mitigations

| Risk | Mitigation |
| --- | --- |
| The original tree keeps receiving upstream changes, so the Rust alternative drifts | Record the baseline revision in the manifest, rebase the mapping when sources are added or renamed, and run the differential suite against the current original build on every change |
| Duplicate implementations double the maintenance cost | Treat the original as authoritative, keep the Rust side organized by the same paths, and make the differential suite cheap enough to run on every change |
| A "Rust version" quietly becomes a wrapper over the C implementation | Review every unsafe/FFI boundary; a manifest row is `verified` only when no behavior comes from the original C, with assembly as the sole intended exception |
| Read-only rule gets violated by incidental edits (formatting, line endings, generated files) | Enforce the documented `git status`/`git diff` check in review and via `rust/scripts/check_readonly.sh`; treat untracked files outside `rust/` as violations |
| Repository CI configuration is itself a protected path, so the port cannot add a CI job of its own | Ship the checks as scripts under `rust/`, run them before every commit and in review, and leave wiring them into CI to a separate maintainer change |
| Scope is thousands of files and many independently optional features | Maintain the generated manifest; migrate in small dependency-ordered slices; track subsystem and platform coverage separately |
| C pointer and lifetime assumptions do not translate mechanically | Define ownership at API boundaries, prefer safe Rust internally, and isolate and audit the `unsafe` that remains |
| Bit-exact media behavior can regress subtly | FATE plus differential, property, and golden tests for every slice |
| Configure macros and generated sources define behavior | Inventory configurations and generators early; reproduce feature selection and generated outputs in the Rust build without touching the originals |
| Assembly build flags and preprocessing are easy to lose in the Rust build | Mirror how `configure` selects assembler and flags per architecture; verify with `checkasm` on each supported target; never edit the assembly sources to fit |
| SIMD, assembly, GPU, and device integrations are platform-specific | Keep explicit feature gates, tested fallbacks, and per-target validation instead of extrapolating from one machine |
| Consumers want one mixed artifact built by the original build | Out of scope by the read-only rule; record as `blocked` and require separate maintainer authorization for any build-file change |
| Translated components have different license terms | Review notices and licensing per file and component, and preserve attribution and distribution requirements |
| Contributor disruption while both trees exist | Document the read-only rule prominently, keep the original build the default, and publish the Rust toolchain requirements in `rust/` |

## Progress tracking and review rules

- The manifest is the source of truth; directory-level percentages alone are
  insufficient.
- Update the manifest, tests, and validation evidence in the same change as each
  Rust slice. There are no deletions to coordinate.
- Keep pull requests small enough to review, and run targeted tests for the
  modified behavior plus the relevant integration and differential suite.
- Every port change is reviewed for the read-only rule before its technical
  content; a diff touching a protected path is rejected outright.
- Require review from maintainers familiar with both the FFmpeg subsystem and
  Rust safety/FFI for public interfaces, unsafe code, and build integration.
- Do not mark a slice complete while any of its behavior still comes from the
  original C, and note that assembly-backed behavior is expected and recorded.
- Recount tracked sources at the start and end of each milestone, explain
  inventory changes, and never rewrite the baseline without audit history.
