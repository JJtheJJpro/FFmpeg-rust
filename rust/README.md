# Rust workspace

This is the workspace for the parallel Rust implementation described in
[`../RUST.md`](../RUST.md). The original C/C++ tree is the source of truth and is
read-only: Rust here is an alternative implementation of the same behavior, not a
replacement for it, and nothing outside `rust/` (and `../RUST.md`) may be
modified, renamed, or deleted.

The goal is full coverage: every tracked `.c`, `.cpp`, `.h`, and `.hpp` file has
a Rust counterpart under this workspace that serves the same role.

Assembly stays assembly. `asm/` holds byte-identical copies of the 430 tracked
`.S` and `.asm` sources; the Rust build assembles them and calls them through
`extern "C"`. They are never translated into portable Rust and never edited.

Repository CI configuration is not modified: the checks this workspace needs are
scripts here, run locally and in review.

## Status

Progress: 2.29%

| Area | State |
| --- | --- |
| `ffmpeg-rust-avutil` — `adler32`, `aes`, `aes_ctr`, `audio_fifo`, `avstring`, `avutil`, `base64`, `bprint`, `bswap`, `buffer`, `channel_layout`, `common`, `cpu`, `crc`, `csp`, `des`, `dict`, `display`, `error`, `eval`, `ffmath`, `fifo`, `frame`, `hmac`, `imgutils`, `intfloat`, `intmath`, `intreadwrite`, `lfg`, `lls`, `log`, `lzo`, `mastering_display_metadata`, `mathematics`, `md5`, `mem`, `murmur3`, `opt`, `parseutils`, `pixdesc`, `pixfmt`, `qsort`, `rational`, `rc4`, `samplefmt`, `sha`, `sha512`, `side_data`, `stereo3d`, `time`, `timecode`, `timestamp`, `utils`, `uuid`, `version`, `video_enc_params` | Ported, 298 unit tests and 106 compiled-C reference tests passing, 111 manifest rows `verified` |
| Assembly build — `libavutil/x86/{cpuid,emms,lls,crc}.asm` | Assembled by `build.rs` and linked; 6 differential tests passing |
| Compiled-C reference — `tests/data/avutil-reference.txt` | 17,207 records from the original `libavutil.a`, replayed by `tests/c_reference.rs` |
| `asm/` (430 files) | Copied and verified byte-identical; win64 selection is the only one wired |
| `DEPENDENCY-MAP.csv` | 10,938 cross-subsystem includes at the baseline |
| All other crates | Organizational boundaries only, no ported behavior |
| `libavutil/{cpu.c,cpu.h,x86/cpu.c,x86/cpu.h,x86/lls_init.c}` | CPU flag detection and parsing, core count, alignment, the SSE2/AVX/FMA3 lls dispatch and the x86 CPUEXT predicate families; `verified` |
| `libavutil/{error.c,error.h,rational.c,rational.h,mathematics.c,mathematics.h}` | AVERROR codes and `av_strerror`, exact rational arithmetic, and the gcd/rescale/timebase helpers with `av_bessel_i0`; `verified` |
| `libavutil/{bswap.h,intreadwrite.h}` | Byte swaps and native conversions, plus checked big-, little- and native-endian reads and writes for 8/16/24/32/48/64-bit values, 16/32/64/128-bit copy and zero helpers, and 64-bit swap; `verified` (short buffers return `None`; aligned names are aliases because safe slices need no alignment) |
| `libavutil/{common.h,intmath.h,intmath.c}` | Clipping, saturation and rounding helpers, popcount/parity, integer logarithms and bit counts, and the UTF-8/UTF-16 conversions; `verified` |
| `libavutil/intfloat.h` | Integer/float bit reinterpretation for 32- and 64-bit values with `av_int2float`, `av_float2int`, `av_int2double` and `av_double2int`; `verified` (the union type punning becomes `from_bits`/`to_bits`, so NaN payloads and negative zero keep their exact bits) |
| `libavutil/{md5.c,md5.h}` | MD5 hashing with buffered updates and one-shot digests; `verified` (`Md5` owns its context and `finalize` consumes it; `av_md5_alloc` and `av_md5_size` have no Rust equivalent) |
| `libavutil/{sha.c,sha.h}` | SHA-1, SHA-224 and SHA-256 with the original buffering, padding and big-endian digests; `verified` (`Sha` owns its context and `finalize` consumes it; `av_sha_alloc` and `av_sha_size` have no Rust equivalent) |
| `libavutil/{sha512.c,sha512.h}` | SHA-512/224, SHA-512/256, SHA-384 and SHA-512 with the original buffering, padding and big-endian digests; `verified` (`Sha512` owns its context and `finalize` consumes it; `av_sha512_alloc` and `av_sha512_size` have no Rust equivalent; the 128-bit length field keeps its high half zero because the original counts only 64 bits) |
| `libavutil/{hmac.c,hmac.h}` | HMAC over MD5, SHA-1, SHA-224, SHA-256, SHA-384 and SHA-512, including keys longer than the block size, the inner and outer pads, streaming updates and the output-length check; `verified` (`Hmac::new` combines `av_hmac_alloc` and `av_hmac_init`; dropping it replaces `av_hmac_free`; `av_hmac_calc` is a free function) |
| `libavutil/{murmur3.c,murmur3.h}` | MurmurHash3 x64 128-bit with the default seed, seeded init, streaming updates and little-endian digest; `verified` (`Murmur3::new` replaces alloc and init; `new_seeded` takes a seed; `finalize` consumes the context; 58 records cover both init forms, block boundaries and chunked updates) |
| `libavutil/{aes.c,aes.h}` | AES-128, AES-192 and AES-256 key expansion and block encryption/decryption in ECB and CBC modes; `verified` (`Aes::new` takes the key, width and direction; `crypt` and `crypt_in_place` cover separate and aliasing buffers; dropping the context replaces `av_free(ctx)`; the unused `av_aes_crypt` direction argument is not exposed) |
| `libavutil/{aes_ctr.c,aes_ctr.h}` | AES-128 CTR with the original 8-byte IV and 8-byte block counter, counter increments, full-IV setters, chunked streaming and in-place use; `verified` (`AesCtr::new` replaces alloc and init; dropping it replaces `av_aes_ctr_free`; `set_random_iv` is not ported because it uses OS randomness, so callers supply the IV; short keys and outputs return `AVERROR(EINVAL)`) |
| `libavutil/{des.c,des.h}` | DES and triple DES with ECB and CBC modes and CBC-MAC; `verified` (`Des::new` takes an 8-byte or 24-byte key and replaces alloc and init; dropping it replaces `av_free`; `crypt` and `crypt_in_place` take an optional CBC IV, and `mac` returns the CBC-MAC; the unused init `decrypt` argument is not exposed; short outputs and non-block lengths return `AVERROR(EINVAL)`) |
| `libavutil/{rc4.c,rc4.h}` | RC4 keystream generation and encryption/decryption with the original key schedule and byte state; `verified` (`Rc4::new` replaces alloc and init; dropping it replaces `av_free`; `crypt` and `crypt_in_place` cover separate and aliasing buffers, and `keystream` covers the `src == NULL` form; the unused `iv` and `decrypt` arguments are not exposed; empty keys and short outputs return `AVERROR(EINVAL)`) |
| `libavutil/{lzo.c,lzo.h}` | LZO 1x decompression with the original error flags and bounded slices; `verified` (`av_lzo1x_decode` returns written and read counts and `AV_LZO_*` flags; the original input and output padding is not required, and short inputs set `AV_LZO_INPUT_DEPLETED`; 9 records cover valid streams and output-full, empty, invalid-back-reference and header-error cases) |
| `libavutil/{lfg.c,lfg.h}` | Lagged Fibonacci and multiplicative generators seeded from a 32-bit seed or binary data, plus the Box-Muller Gaussian pair; `verified` (`Lfg` owns its state; `from_data` returns `Result` and rejects lengths over `UINT_MAX / 128` with `AVERROR(EINVAL)`) |
| `libavutil/{mem.c,mem.h}` | Checked size multiplication, the `INT_MAX` block limit, fallible zero-filled `Vec<u8>` allocation and realloc helpers, `av_strdup`/`av_strndup`/`av_memdup`, the repeating `av_memcpy_backptr` copy and the `av_fast_realloc`/`av_fast_malloc` growth policy; `verified` (blocks are owned by `Vec`; `av_free`/`av_freep` become `drop`, dynarray adds become `Vec::push`, and `av_malloc`/`av_realloc` zero new bytes where the original leaves them uninitialized) |
| `libavutil/{log.c,log.h}` | Levels, flags, categories, `AV_LOG_C`, device-category predicates, the default item/category helpers, `av_log`/`av_vlog`/`av_log_once`, level and flag state, callbacks, line formatting, the default stderr sink with time/date prefixes and repeat suppression, and the sample/missing-feature helpers; `verified` (`LogContext` replaces object pointers, callbacks receive a formatted message, colors and the terminal-only interim repeat line are omitted, prefixes have no pointer values, and time/date prefixes use the Windows CRT) |
| `libavutil/{avstring.c,avstring.h}` | String prefixes, searches, copies, tokenizing, path helpers, escaping and UTF-8 decoding with the recorded DOS path rules; `verified` (`av_sscanf` stays with the unported `avsscanf.c`) |
| `libavutil/{bprint.c,bprint.h}` | Progressive buffers with the original truncation, count-only and automatic modes, escaping, and CRT-backed `strftime` on Windows; `verified` |
| `libavutil/{buffer.c,buffer.h,buffer_internal.h}` | Reference-counted buffers with read-only flags, copy-on-write sharing, reallocatable in-place growth, reference queries and opaque values, plus fixed-size pools with custom allocators, reuse and deferred `pool_free`; `verified` (`BufferRef` is an `Arc`; dropping it replaces `av_buffer_unref`, and `Vec` ownership replaces the C free callback and `av_buffer_default_free`) |
| `libavutil/{fifo.c,fifo.h}` | Fixed-size-element FIFOs with wrap-around storage, byte-slice reads and writes, peek/drain/reset, exact auto-grow limits, and write/read callbacks with partial counts; `verified` (invalid lengths and drains return `AVERROR(EINVAL)`; dropping a `Fifo` replaces `av_fifo_freep2`) |
| `libavutil/{audio_fifo.c,audio_fifo.h}` | Sample-level audio FIFOs over owned byte FIFOs: planar formats use one FIFO per channel and packed formats use one interleaved FIFO; write grows to `2 * (current + requested)`, with read, peek, peek_at, drain, reset and realloc following the C clamps; `verified` (invalid allocations, negative counts, bad plane counts, short planes and invalid offsets return `AVERROR(EINVAL)`; internal FIFO failures map to `AVERROR_BUG`; dropping `AudioFifo` replaces `av_audio_fifo_free`) |
| `libavutil/{frame.c,frame.h,frame_internal.h,side_data.c,side_data.h}` | Frame defaults, audio/video buffer allocation, ref/move/clone/replace, writable copy-on-write handling, plane and buffer lookup, cropping, side-data arrays with the 39 descriptors, and `ff_frame_get_video_buffer` with a Rust allocator closure; `verified` (hardware paths that need unported `hwcontext` return `AVERROR(ENOSYS)`; `private_ref` is an `Arc`; non-refcounted planes are owned `Vec`s) |
| `libavutil/{dict.c,dict.h}` | Key/value dictionaries with case and suffix matching, overwrite/append/multikey/dedup, deletion order, parsing, copying and escaped serialization; `verified` |
| `libavutil/{eval.c,eval.h}` | The expression parser and evaluator with the original precedence, built-ins, ten variables, SFC64 randomness, taylor/root and `av_strtod` postfixes; `verified` (`print()` has no log sink) |
| `libavutil/{imgutils.c,imgutils.h}` | Max pixel steps, line and plane sizing, pointer/array setup, owned image allocation, plane and image copying (including the uncached and `copy2` wrappers), buffer-size, image-size and SAR checks, and color/black fills; `verified` (slices and owned buffers replace pointer outputs; invalid lengths return errors; PAL8 allocation leaves a zeroed palette where the original leaves it uninitialized) |
| `libavutil/{channel_layout.c,channel_layout.h}` | The standard-layout table and masks, channel-layout types, custom/mask/default/standard/copy/check helpers, channel lookup and indexing, subset/compare/ambisonic order/retype, the full string parser and describer, and channel names/descriptions; `verified` |
| `libavutil/opt.c` | `av_opt_eval_flags()` and the flags path of `set_string_number()`, the other numeric types through `set_string_number()`, the boolean, string, binary, dictionary, image-size, video-rate, color, duration, pixel-format, sample-format and channel-layout setters, and the AVClass machinery (lookup, children, defaults, set/get, flags, defaults checks, copy/free, dictionaries and from-string parsing), the typed set/get helpers, show/serialize, the range-query API (default ranges, per-class callbacks and multi-component selection), and the array option API (`AVOptionArrayDef`, array defaults, escaped splitting, `av_opt_get_array_size`, `av_opt_get_array`, `av_opt_set_array` insert/replace/remove, conversions, copy/free and array show/serialize), and the `av_opt_set_dict`/`av_opt_set_dict2` and `av_opt_is_set_to_default`/`av_opt_is_set_to_default_by_name` wrappers; `verified` |
| `libavutil/{pixdesc.c,pixdesc.h,pixfmt.h}` | The full 270-format pixel descriptor catalog with name lookup, iteration, fixed-width format strings and derived-bit helpers; image-line read/write for 8/16/32-bit and packed bitstream layouts; color range/primaries/transfer/space/chroma/alpha names, reverse lookups and chroma positions; the loss flags, `av_get_pix_fmt_loss` and `av_find_best_pix_fmt_of_2`; the pixel-format and color enum constants; `verified` |
| `libavutil/{samplefmt.c,samplefmt.h}` | The sample-format catalog, metadata queries, format strings, buffer sizing, and the fill/allocation/copy/silence helpers with owned plane buffers; `verified` |
| `libavutil/{parseutils.c,parseutils.h}` | Ratio, video size/rate and color parsing, small strptime, timegm, parse_time and info tags; `verified` (local-time/now branches are CRT-backed unit tests) |
| `libavutil/{display.c,display.h}` | Display rotation extraction and setup plus horizontal and vertical matrix flips over the original 16.16/2.30 layout; `verified` (the matrix is a fixed nine-element array; rotation results allow one ULP of libm difference) |
| `libavutil/{csp.c,csp.h}` | Luma coefficients and color-primary tables, gamut-description lookup and round-trip detection, approximate TRC/EOTF gamma tables, and the full set of transfer and display EOTF functions in both directions; `verified` (table and function pointers become `Option` values; recorded floating-point values allow at most one ULP of libm difference) |
| `libavutil/{uuid.c,uuid.h}` | Standard, range and URN UUID parsing with ASCII case folding, lowercase serialization, equality, copy and nil helpers; `verified` (UUIDs are fixed 16-byte arrays; parsing returns `Result<Uuid, i32>` and serialization returns `String`) |
| `libavutil/{time.c,time.h}` | Wall-clock and monotonic microsecond clocks, the monotonic predicate and microsecond sleep; `verified` (`av_gettime` returns Unix-epoch microseconds, `av_gettime_relative` uses a process-local `Instant` base, `av_usleep` is infallible on supported platforms; 6 property records cover the monotonic flag, positive wall clock, relative order and sleep returns) |
| `libavutil/{timecode.c,timecode.h,timecode_internal.c,timecode_internal.h}` | NTSC drop-frame adjustment, frame-rate checks, SMPTE field packing and unpacking, the `hh:mm:ss[:;.]ff`, SMPTE and MPEG strings, and component/string initialization; `verified` (string functions return `String`; the original warning log has no sink; initializers return `Result<Timecode, i32>`) |
| `libavutil/{timestamp.c,timestamp.h}` | Timestamp and timestamp-time strings with `NOPTS` handling, adaptive decimal precision, trailing-zero trimming and the 32-byte C buffer limit; `verified` (functions return `String` and take the timebase by value; `av_ts_make_time_string2` merges into `av_ts_make_time_string`) |
| `libavutil/{mastering_display_metadata.c,mastering_display_metadata.h}` | HDR mastering-display and content-light structs with the C defaults, C-layout byte conversion and frame side-data creation; `verified` (`av_mastering_display_metadata_alloc` and the `_alloc_size` variants become `Default` and the `*_METADATA_SIZE` constants; `create_side_data` returns the `FrameSideData` and writes the default payload) |
| `libavutil/{stereo3d.c,stereo3d.h}` | The Stereo3D type, view and primary-eye constants, the C-layout `AVStereo3D` struct with its defaults, byte conversion, all three name tables with reverse lookup, and frame side-data creation; `verified` (alloc and `_alloc_size` become `Default` and `AV_STEREO3D_SIZE`; lookups return `Option`; `create_side_data` returns the `FrameSideData`) |
| `libavutil/ffmath.h` | Fast `10^x` for double and float plus `x^y` for positive float inputs, through the original `M_LOG2_10` and log/exp formulas; `verified` (results can differ from the C math library by one ULP) |
| `libavutil/qsort.h` | The unstable `AV_QSORT` (`av_qsort`) and stable `AV_MSORT` (`av_msort`) as generic slice functions with an `i32` comparator; `verified` (the temporary merge buffer stays internal and equal keys keep their order in `av_msort`) |
| `libavutil/{avutil.h,utils.c}` | Media and picture type values and strings, time-base and lambda constants, `AV_NOPTS_VALUE`, `av_x_if_null`, `av_fourcc_make_string` and the deprecated FPU assertion; `verified` (lookups return `Option`; FourCC text returns `String`) |
| `libavutil/{version.h,version.c}` | The version components, `AV_VERSION_INT` helpers, `LIBAVUTIL_VERSION`/`LIBAVUTIL_IDENT` and `avutil_version`, plus the build-info functions; `verified` (build-info strings describe the Rust build, not the C build) |
| `libavutil/{video_enc_params.c,video_enc_params.h}` | Frame and block quantization parameters, the `AV_VIDEO_ENC_PARAMS_*` type values, the C header and block layout, allocation with an owned block array, byte conversion and frame side-data creation; `verified` (the per-block array becomes a `Vec`; allocation returns `Result`; `create_side_data` returns the `FrameSideData`) |
| Everything else in the manifest | `not_started` (4,744 rows) |

## Check the workspace

Run these commands from this directory with stable Rust 1.99 or newer:

```sh
cargo fmt --all -- --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
```

The assembly build needs NASM on `PATH` (or in `NASM`; tested with 3.02). It
assembles only the sources listed in `asm/selection/<nasm format>.txt`, using the
configure-generated `asm/config/<nasm format>.asm`; see
[`docs/architecture.md`](docs/architecture.md) and
[`asm/config/README.md`](asm/config/README.md). A target with a selection but no
assembler fails the build rather than silently dropping the assembly.

The compiled-C reference vectors are regenerated from an out-of-tree build of
the original tree (see [`docs/baseline.md`](docs/baseline.md)):

```sh
rust/scripts/gen_avutil_reference.sh /tmp/ffbuild
```

It writes the driver to a temporary directory, never into this repository.

## Check the read-only rule

Before every commit, from anywhere:

```sh
rust/scripts/check_readonly.sh
```

It exits non-zero naming anything that changed outside `rust/` and `RUST.md`.
Untracked files outside those paths count as violations. Build into
`rust/target` or outside the repository; run the original build out of tree so
`configure` and FATE write nothing into the source tree.

## Mapping manifest

`PORTING-MANIFEST.csv` records one row per in-scope legacy path: its Rust
destination, subsystem, the in-scope headers it includes, status, validation, and
notes. Regenerate it from the Git index after the tracked C/C++ inventory
changes:

```sh
python scripts/update_manifest.py --merge
python scripts/update_manifest.py --check
```

`--merge` keeps the recorded status, validation, and notes of paths that are
already listed, so regenerating after an upstream merge keeps the `verified` rows
and any other progress. Without it, every row is reset to `not_started`.
`--check` verifies that the rows still match the Git index and exits non-zero on
a missing, stale, or duplicate row.

Cross-subsystem includes are also written to `DEPENDENCY-MAP.csv`, which is the
evidence for the crate boundaries:

```sh
python scripts/gen_dependency_map.py
```

## Documentation

- [`docs/baseline.md`](docs/baseline.md) — toolchain, out-of-tree configure
  command, supported matrix.
- [`docs/architecture.md`](docs/architecture.md) — crate graph, ABI and `unsafe`
  policy, assembly integration, feature selection.
- [`asm/README.md`](asm/README.md) — provenance of the assembly copy and how it
  is kept honest.
- [`asm/config/README.md`](asm/config/README.md) — how `config.asm` was produced.

## Inventory baseline

The manifest and this section were generated from the Git index at revision
`ef66e8ead0e0a5c2c5bc6371eac9826a1b0975aa`: 4,855 C/C++ paths (3,555 `.c`, 6
`.cpp`, 1,292 `.h`, 2 `.hpp`), one manifest row each. The 430 assembly sources
(240 `.S`, 190 `.asm`) are retained and appear only as dependencies in the
manifest.

The original tree keeps moving: this baseline is a net 30 C/C++ paths and 2
assembly files above revision `8531b6f` (the Ogg demuxer/muxer split, the
`vc1dsp`/x86 cleanup, the DTS generator, API tests, and the latest SBR, Vulkan
and frame-test changes). Re-run the inventory, refresh these counts, and
regenerate the manifest whenever the original branch is merged.

## Working on a slice

1. Read the original implementation and its headers; reproduce their behavior and
   error codes, and leave the originals untouched.
2. Call retained assembly through `extern "C"` bindings in the owning crate, keep
   CPU dispatch behaving as it does today, and do not edit the assembly.
3. Validate with the tests that cover the behavior, plus FATE or differential
   checks against the original build where the output must be bit-exact.
4. Set the manifest row to `verified` with the validation that proves it, then
   regenerate with `python scripts/update_manifest.py --merge`.
5. Run `scripts/check_readonly.sh` from the repository root.

Anything that still gets behavior from the original C is `in_progress`, not done.
Assembly-backed behavior is expected and is recorded in the `dependencies`
column.
