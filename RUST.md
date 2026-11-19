# Rust Port Plan

## Purpose

Create a Rust implementation corresponding to every tracked C and C++
implementation file and C/C++ header in this repository while keeping the
existing implementation available and unchanged. This is a parallel
implementation and migration plan, not permission to replace, rename, delete,
or silently modify the original sources.

The port must preserve FFmpeg's observable behavior, supported formats and
codecs, public interfaces where required, platform and build options, and
license obligations. A Rust file that merely wraps or includes the original C
implementation does not count as a Rust version of that implementation; any
temporary FFI bridge must be recorded as an explicit migration state.

## Repository baseline and scope

The starting inventory below is from tracked files in the repository:

| Extension | Tracked files | Required Rust coverage |
| --- | ---: | --- |
| `.c` | 3,454 | A Rust implementation or a documented, behavior-preserving Rust equivalent for each file |
| `.cpp` | 6 | A Rust implementation or a documented, behavior-preserving Rust equivalent for each file |
| `.h` | 1,253 | Rust module/interface coverage for each header, including declarations, constants, and inline logic |
| `.hpp` | 2 | Rust module/interface coverage for each header |
| **Total** | **4,715** | **Every inventoried path must reach an explicitly reviewed terminal status** |

These are planning baselines, not permanent counts. Rebuild the inventory from
the current Git index before each migration wave and update the manifest if
sources are added, removed, or renamed. The C++ implementation and header paths
at this baseline are:

- `libavdevice/decklink_common.cpp`
- `libavdevice/decklink_dec.cpp`
- `libavdevice/decklink_enc.cpp`
- `libavfilter/dnn/dnn_backend_torch.cpp`
- `libavfilter/ocio_wrapper.cpp`
- `libavfilter/ocio_wrapper.hpp`
- `libavfilter/vsrc_gfxcapture_winrt.cpp`
- `libavfilter/vsrc_gfxcapture_winrt.hpp`

### Inventory by top-level subsystem

Counts below include only the listed extension per row.

| Directory | `.c` | `.cpp` | `.h` | `.hpp` |
| --- | ---: | ---: | ---: | ---: |
| `compat/` | 5 | 0 | 16 | 0 |
| `doc/` | 25 | 0 | 0 | 0 |
| `ffbuild/` | 1 | 0 | 0 | 0 |
| `fftools/` | 30 | 0 | 16 | 0 |
| `libavcodec/` | 1,634 | 0 | 723 | 0 |
| `libavdevice/` | 51 | 3 | 16 | 0 |
| `libavfilter/` | 598 | 3 | 105 | 2 |
| `libavformat/` | 610 | 0 | 113 | 0 |
| `libavutil/` | 220 | 0 | 196 | 0 |
| `libswresample/` | 30 | 0 | 7 | 0 |
| `libswscale/` | 84 | 0 | 30 | 0 |
| `tests/` | 135 | 0 | 30 | 0 |
| `tools/` | 31 | 0 | 1 | 0 |
| **Total** | **3,454** | **6** | **1,253** | **2** |

The scope is source and header paths with the extensions listed above. The
repository also contains assembly, Objective-C, CUDA, OpenCL, shader, scripts,
and other files. Those are not additional C/C++ translation units, but their
behavior and interfaces must be accounted for when a Rust implementation
depends on them. Record each such dependency and how the port integrates with
it; do not claim support for an associated feature until it works end to end.
Template, generated-code input, platform-specific, test, example, and build
support C files remain in the inventory and must not be silently skipped.

## Non-negotiable preservation rules

1. Keep all original C, C++, and header files in place and byte-for-byte
   unchanged as part of this port. Do not convert in place, rename, delete, or
   repurpose them.
2. Add the Rust implementation alongside the existing tree, preferably under
   a new `rust/` workspace. Preserve the original relative path in the
   mapping manifest even if Rust module and crate boundaries differ.
3. Keep the existing configure/Make build and its default behavior intact
   until a separately reviewed integration change explicitly opts into Rust.
4. Make legacy and Rust builds independently selectable. Never make the
   Rust toolchain or Rust dependencies a prerequisite for the existing C
   build until that behavior is intentionally approved.
5. Do not report a file as ported merely because it compiles, has a stub, or
   calls into the original C function. Every in-scope file needs a genuine
   Rust equivalent for its role. Record remaining C-backed behavior and track
   it until the Rust implementation is complete; a deferral or disposition
   documents status but does not satisfy the port requirement.
6. Preserve source notices and determine the applicable license for each
   component before translating it. FFmpeg includes differently licensed
   components and optional features; do not assume a single license applies
   to every translated file.

## Rust workspace and source mapping proposal

Start with a dedicated Cargo workspace under `rust/`; do not put Rust modules
inside the existing C source directories. Keep Rust crate boundaries aligned
with the existing subsystem dependency direction as much as practical:

- `libavutil`: common types, buffers, memory-safe primitives, math, logging,
  and shared utility behavior.
- `libavcodec`: codec and bitstream implementations, depending on the Rust
  utility crate.
- `libavformat`: demuxers, muxers, protocols, and format logic, depending on
  utility and codec interfaces as required.
- `libavfilter`: filter graph and filter implementations.
- `libswresample` and `libswscale`: audio resampling/mixing and image
  conversion/scaling.
- `libavdevice`: platform capture and output adapters.
- `fftools`: Rust command-line tools and their shared command support.
- Rust test/support crates as needed for fixtures, differential tests, and
  internal-only test utilities.

These names are organizational proposals, not assumptions that the C
libraries can be translated independently without interface work. Confirm
actual dependency cycles, build features, and public ABI requirements during
the architecture phase. Keep dependencies explicit and avoid introducing
cycles just to mimic C header inclusion.

Maintain a checked-in per-file manifest, for example
`rust/PORTING-MANIFEST.csv` or an equivalent machine-readable format. It must
contain at least:

| Field | Meaning |
| --- | --- |
| `legacy_path` | Exact tracked `.c`, `.cpp`, `.h`, or `.hpp` path |
| `rust_path` | Rust file(s), module, crate, or explicit disposition |
| `subsystem` | Owning library, tool, test/support area, or compatibility layer |
| `kind` | Implementation, public interface, internal header, template, test, platform-specific, or build support |
| `dependencies` | Related source/header paths, generated inputs, external libraries, and platform facilities |
| `status` | One of the migration states below |
| `validation` | Tests or equivalence checks that cover this file |
| `notes` | Decisions, feature gates, ABI constraints, license review, or remaining bridge work |

Use consistent migration states such as `not_started`, `inventory_complete`,
`design_reviewed`, `in_progress`, `implemented`, `tested`, `integrated`,
`deferred_with_reason`, and `blocked`. A file is complete only when its
behavior/interface is implemented, its relevant validation passes, and the
manifest records that evidence. A deferral is not completion: it must include
an owner, reason, affected functionality, and a plan to resolve it.

For ordinary implementation files, a starting mapping can mirror the path
below `rust/` and replace the extension with `.rs` (for example,
`libavcodec/foo.c` to `rust/src/libavcodec/foo.rs`). The final module may live
inside a crate directory instead; if so, record that actual destination in the
manifest and retain a direct link to the original path. Headers may map to
one or several Rust modules because C headers can declare types shared by many
translation units. Record every header-to-module mapping; do not create empty
`.rs` files simply to satisfy a filename count.

## Detailed execution plan

### Phase 0 — Establish the baseline and protect the legacy implementation

1. Record the repository revision, current tracked source/header inventory,
   platform/build configuration, and the existing configure, build, and test
   commands.
2. Confirm that the legacy tree remains the default and that adding the
   `rust/` directory does not change its build inputs or outputs.
3. Create the initial per-file manifest from the Git index, including all
   files in `doc/`, `tests/`, `tools/`, `compat/`, and `ffbuild/`, not only
   production library code.
4. Classify files by subsystem, public/internal interface, platform, generated
   or templated role, test/example role, and feature/configuration guards.
5. Record each current build configuration and enabled feature set that the
   migration is expected to preserve. Include platform-specific and optional
   implementations, not only the developer's local configuration.
6. Define a baseline test procedure and capture representative command-line,
   library API, format, codec, pixel/sample conversion, and error behavior for
   later differential checks.

**Exit gate:** the manifest covers every in-scope tracked file exactly once
(or provides explicit many-to-many mappings), counts reconcile with the Git
index, and the untouched legacy build/test baseline is reproducible.

### Phase 1 — Trace dependencies and define the Rust boundaries

1. Build a dependency map from C/C++ includes, symbols, build lists,
   configure-time feature checks, generated headers, and conditional
   compilation. Link each dependency to manifest paths.
2. Identify public C ABI entry points, structure layout assumptions,
   callbacks, ownership/lifetime rules, error codes, threading contracts, and
   APIs consumed outside the repository.
3. Identify code requiring intrinsics, handwritten assembly, atomics,
   alignment guarantees, custom allocators, hardware APIs, device SDKs,
   external libraries, or language-specific runtime behavior.
4. Design the Rust crate and module graph, public API strategy, feature
   representation, generated-data strategy, and cross-platform abstraction.
   Review cycles and shared types before implementation begins.
5. Decide which boundaries must retain a stable C ABI and how any temporary
   C/Rust interoperability is isolated. Keep unsafe FFI in narrow adapter
   modules, with documented ownership, pointer validity, synchronization,
   and error invariants.
6. Specify naming and placement conventions for translated code, tests,
   generated tables, platform code, and feature-gated implementations.

**Exit gate:** architecture review approves crate boundaries, API/ABI
compatibility strategy, cross-language bridge policy, and the handling plan
for every external/platform/generated dependency.

### Phase 2 — Add the Rust workspace without changing legacy behavior

1. Add Cargo workspace metadata beneath `rust/`, with no changes to the
   default C build path.
2. Add crate skeletons and module declarations that compile without claiming
   unimplemented functionality is supported. Keep incomplete modules clearly
   gated or unexported.
3. Configure formatting, linting, unit/integration-test commands, and the
   supported Rust toolchain in repository documentation/CI where appropriate.
4. Add reproducible feature flags that correspond to supported build
   configurations. Make optional dependencies and platform support explicit.
5. Add a CI job that checks the Rust workspace separately from the existing
   C build, leaving the existing CI matrix and default behavior intact.
6. Verify that Rust-disabled builds still work in environments without Cargo.

**Exit gate:** the new workspace checks successfully, existing build/test
commands are unchanged and pass, and Rust is opt-in.

### Phase 3 — Port shared foundations and public data types

1. Translate the foundational `libavutil` interfaces first: scalar and enum
   definitions, error conventions, timestamps, logging, buffers, reference
   ownership, memory/alignment behavior, math, and common data structures.
2. Translate corresponding internal headers and inline helpers together with
   their implementations so there is a single source of truth in Rust.
3. Replace manual memory management with ownership and borrowing where this
   preserves observable semantics. Use explicit checked arithmetic and
   validation wherever the C behavior depends on bounds or integer overflow.
4. Preserve required C-compatible layouts and calling conventions only where
   they are part of a documented or exercised ABI; verify layouts rather than
   assuming Rust defaults match C.
5. Build property tests and focused tests for allocation/refcount behavior,
   overflow, bit operations, parsing, error propagation, and concurrency.
6. Update each manifest row as implementation and tests land; do not bulk-mark
   a directory complete.

**Exit gate:** the foundational Rust APIs are tested, ABI-dependent layouts
are verified, and dependent crates can build against the Rust interfaces.

### Phase 4 — Port the multimedia libraries in dependency order

Work in small, reviewable feature groups. The sequence below is a dependency
guide, not a mandate to port every file in one subsystem before testing:

1. `libavcodec`: bit readers/writers, parsers, shared codec infrastructure,
   then individual decoders, encoders, DSP paths, and codec-specific tables.
2. `libavformat`: shared I/O and packet/container infrastructure, protocols,
   then individual demuxers and muxers.
3. `libswresample` and `libswscale`: shared conversion primitives and
   resampling/scaling paths, then format- and architecture-specific variants.
4. `libavfilter`: graph scheduling and common filter infrastructure, then
   individual filters and hardware-backed variants.
5. `libavdevice`: shared device handling, then each platform-specific capture
   and output backend.
6. `fftools`: shared option/error/reporting infrastructure, then each tool
   and its runtime behavior.
7. `compat/`, `ffbuild/`, `tools/`, `doc/`, and `tests/`: create Rust
   equivalents for every in-scope source/header file, including generators,
   test helpers, examples, and build utilities. Match the file's role rather
   than treating every file as runtime library code (for example, provide a
   Rust test for a C test program or a Rust generator for generated tables).
   Record that mapping explicitly; a disposition explains the implementation
   strategy but does not exempt a file from Rust coverage.

For every file group:

- Port implementation logic and all relevant internal/public header
  definitions together; preserve semantics, not C syntax.
- Preserve bit-exact output where FFmpeg tests or external compatibility
  require it. Document any intentionally different behavior and get it
  reviewed before integration.
- Retain feature gates and platform restrictions. Do not replace a missing
  platform implementation with a success-shaped stub.
- Translate templates and table generators into an appropriate Rust
  generation or compile-time mechanism, and validate the generated data
  against the legacy output.
- Keep architecture-specific optimized paths only when their behavior and
  dispatch are tested. Use a tested generic implementation as a fallback when
  appropriate; do not claim performance parity without benchmarks.
- Record any temporary call into legacy C as `in_progress` or another
  non-terminal bridge state in the manifest.

**Exit gate for each group:** all mapped files have reviewed Rust coverage,
the relevant Rust tests pass, and differential tests cover the supported
behavior before the next dependent group is declared integrated.

### Phase 5 — Preserve compatibility and integrate incrementally

1. Keep legacy symbols, headers, and default library artifacts unchanged
   during the parallel-port period.
2. If binary compatibility is required, provide explicit Rust `extern "C"`
   adapters for selected APIs and verify symbol names, calling convention,
   ownership, structure layout, error mapping, and thread safety.
3. Build Rust-backed components behind an explicit opt-in build option.
   Retain the legacy implementation as a selectable fallback until the
   replacement has passed the relevant platform and feature matrix.
4. Avoid linking two implementations of the same exported symbol into one
   artifact. Define ownership of each symbol and implementation at build time.
5. Migrate one API or feature slice at a time. Measure binary size, startup,
   throughput, memory use, and build requirements before expanding the
   default Rust surface.
6. Update installation, packaging, documentation, and downstream build
   guidance only when the corresponding Rust feature is actually available.

**Exit gate:** both legacy-only and Rust-enabled configurations build
independently, and any mixed configuration has a documented, tested ownership
boundary with no duplicate or missing symbols.

### Phase 6 — Verify parity, portability, and completeness

1. Run the existing FATE suite against legacy and Rust implementations using
   the same inputs, options, and feature configuration. Compare outputs,
   metadata, return codes, diagnostics, and error cases.
2. Add focused Rust tests for every translated parser, codec/format path,
   conversion operation, public interface, and platform-specific behavior.
3. Use golden and differential testing for bitstreams, packet/frame
   properties, timestamps, pixel/sample data, and generated tables.
4. Add fuzz/property testing for untrusted media inputs and boundary-heavy
   parsers. Confirm failures are contained and reported, not silently
   converted into valid-looking outputs.
5. Run sanitizer and concurrency tests on FFI boundaries and unsafe code;
   audit unsafe blocks for documented invariants.
6. Test supported operating systems, architectures, optional dependencies,
   hardware acceleration, and feature combinations. Mark unavailable targets
   as blocked rather than inferring support from a successful host build.
7. Benchmark important hot paths and check regressions against agreed
   thresholds. Use benchmarks to guide optimization, not to weaken correctness
   tests.
8. Reconcile the manifest against the current tracked-file inventory. Search
   for unmapped paths, untested implementations, stale bridge states, duplicate
   exported symbols, and undocumented deferrals.

**Final acceptance criteria:**

- Every in-scope `.c`, `.cpp`, `.h`, and `.hpp` path has an explicit mapping in
  the manifest and a reviewed Rust counterpart or equivalent.
- There are no silent exclusions, stubs counted as complete ports, or
  untracked C-backed behaviors represented as Rust implementations.
- Legacy source files remain in their original locations and the original
  build path remains available.
- Rust and legacy builds, relevant tests, differential checks, and the
  supported platform/feature matrix pass.
- Public API/ABI changes, behavior differences, performance expectations,
  license obligations, and any remaining limitations are documented.

## Risks and required mitigations

| Risk | Mitigation |
| --- | --- |
| Scope is thousands of files and many independently optional features | Maintain a generated, per-file manifest; migrate in small dependency-ordered slices; track subsystem and platform coverage separately |
| C pointer and lifetime assumptions do not translate mechanically | Define ownership at API boundaries, prefer safe Rust internally, and isolate/audit required unsafe FFI |
| Bit-exact media behavior can regress subtly | Use FATE plus differential, property, and golden tests before marking a slice complete |
| Configure macros and generated sources define behavior | Inventory configurations and generators early; reproduce generated outputs and feature selection in the Rust build |
| SIMD, assembly, GPU, and device integrations are platform-specific | Keep explicit feature gates and tested fallbacks; validate each target rather than extrapolating from one machine |
| Existing applications rely on C ABI, layouts, or symbols | Preserve the legacy ABI and verify any Rust adapters with ABI/layout and downstream integration tests |
| Optional dependencies or toolchain requirements disrupt users | Keep Rust opt-in until approved; retain a Rust-free legacy build and document minimum toolchain/dependency requirements |
| Translated components have different license terms | Review notices and licensing per file/component and preserve applicable attribution and distribution requirements |

## Progress tracking and review rules

- The manifest is the source of truth for scope and completion; directory-level
  percentages alone are insufficient.
- Update the manifest and tests in the same change as each ported slice.
- Keep pull requests small enough to review and run targeted tests for the
  modified behavior plus the relevant integration suite.
- Require review from maintainers familiar with both the FFmpeg subsystem and
  Rust safety/FFI for public interfaces, unsafe code, and build integration.
- Do not remove legacy code as part of routine porting. A future removal
  proposal must be separate, explicitly authorized, and backed by compatibility
  and support-policy decisions.
- Recount tracked sources at the start and end of each milestone; explain
  inventory changes rather than rewriting the baseline without audit history.
