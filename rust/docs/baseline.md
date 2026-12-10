# Baseline and toolchain

Recorded 2026-12-04 at revision
`68e7c41b859b96d25e44f3dbb7ae9fc5b7499b73`, and refreshed 2026-12-07 at
`ef66e8ead0e0a5c2c5bc6371eac9826a1b0975aa`: 4,855 tracked C/C++ paths (3,555
`.c`, 6 `.cpp`, 1,292 `.h`, 2 `.hpp`) and 430 retained assembly sources (240
`.S`, 190 `.asm`).

Rebuilt 2026-12-04 to extend the reference with LLS, CPU and flag records, then
with error-string, rational, timestamp-math, intmath and common.h records, and
on 2026-12-07 with dictionary, format-setter, sample-format and pixel-descriptor
records, then with channel-layout and AVClass records, then with the 77 typed
`av_opt_set_*`/`av_opt_get_*` records, then with 5 `av_opt_show2` and 16
serialization records, then with 51 range-query and one custom-callback
`av_opt_show2` record, then with 83 array-option records plus one array
`av_opt_show2` and two array serialization records, then with 12 AVClass
wrapper and default-by-name records, then with 21 sample-format fill,
allocation, copy and silence records, then with 74 frame and side-data records,
then with 38 FIFO records, then with 45 audio-FIFO records, then with 98
timecode records, then with 673 colorspace records, then with 22 display records, then with
28 UUID records, then with 70 byte-order records, then with 35 logging
records, then with 102 memory records, then with 29 intfloat records, then with 33 MD5 and LFG records, then with 30 timestamp records, then with 4 mastering-display metadata records, then with 40 ffmath records, then with 40 stereo3d records, then with 5 sorting records, then with 11 video-encoding parameter records, and now with 28 avutil core and version records, then with 48 SHA-1/224/256 records, then with 63 SHA-384/512 records, then with 534 HMAC records, then with 21 AES records, then with 7 AES-CTR records, then with 24 RC4 records, then with 26 DES records, then with 58 MurmurHash3 records, then with 9 LZO records, then with 6 time property records. Earlier rebuilds matched their predecessors exactly and appended the new
families. This rebuild also fills plane 0 in the crop test before hashing, so
the five crop hashes no longer depend on uninitialized memory; two repeat
rebuilds then matched exactly. The 2026-12-07 sync
changed no recorded behavior: among ported sources only `common.h`'s C++ include
ordering moved, the refreshed x86 assembly copies are not selected by the win64
build, and rebuilding the original reproduced all prior records exactly; the
file now holds 17,207 records.

## Host toolchain

| Tool | Version | Role |
| --- | --- | --- |
| rustc | 1.100.0, host `x86_64-pc-windows-msvc` | Rust workspace |
| cargo | 1.100.0 | Rust workspace |
| NASM | 3.02 | retained `.asm` |
| gcc | 16.2.0 (MSYS2 UCRT64) | original build, `.S`, C reference |
| GNU Make | 4.4.1 (MSYS2) | original build |
| Python | 3.14.7 | manifest and inventory scripts |
| Git Bash | MSYS2-based shell | all commands |

No MSVC `cl.exe` is on `PATH` in this shell, so an original build with
`--toolchain=msvc` was not attempted. The Rust host links with the toolchain
rustc was installed with.

## Original build, out of tree

The original build is never run in the source tree. The recorded configuration
command is:

```sh
mkdir -p /tmp/ffbuild && cd /tmp/ffbuild
C:/path/to/FFmpeg-rust/configure --disable-everything --disable-programs \
    --disable-doc --disable-network --disable-autodetect
```

`configure` exits 0 and writes `config.h`, `config.asm` (23,565 bytes),
`ffbuild/config.mak`, and `ffbuild/config.fate`. `config.asm` is recorded as
`rust/asm/config/win64.asm` and is what the Rust assembly build consumes.

Windows/MSYS note: `configure` records the source directory as a POSIX path
(`/c/...`), both as `SRC_PATH` and on the first line of the generated `Makefile`
(`include /c/.../Makefile`). MSYS2 `make`, launched from Git Bash, cannot open
that form. Rewriting the `/c/` prefix to `C:/` in the generated `Makefile`,
`ffbuild/config.mak`, and `ffbuild/config.fate` makes the out-of-tree build work.
Only files in the temporary build directory are edited; the source tree is not.

### Results

- `configure`: exit 0; wrote `config.h`, `config.asm` (23,565 bytes),
  `ffbuild/config.mak`, and `ffbuild/config.fate`.
- `make -j8`: exit 0; produced `libavutil/libavutil.a`,
  `libavcodec/libavcodec.a`, and the other libraries. The configuration builds
  no programs.
- `make fate`: 104 checkasm tests ran against that build with no failure. The
  run then reached `fate-source`, which launches one `git grep` per tracked
  header (1,292 processes at this baseline) and was stopped after several
  minutes; no content failure was reported before the stop. This is a Windows
  process-spawn cost of the source check and is unrelated to the Rust tree,
  which the check does not scan (it greps the Git index).
- `rust/scripts/gen_avutil_reference.sh /tmp/ffbuild`: compiled the reference
  driver against the produced `libavutil.a` and wrote 4,794 records to
  `rust/tests/data/avutil-reference.txt`.

## Differential reference

`rust/tests/data/avutil-reference.txt` holds adler32, base64 encode/decode, CRC,
LLS solve, CPU detection, error-string, rational and timestamp-math results
produced by the compiled original: empty inputs, group boundaries, a short
output buffer, invalid characters, an embedded NUL, least-squares models from
order 0 to 32 with different thresholds, and `av_get_cpu_flags()` /
`av_cpu_max_align()` next to the CPUID signature they were derived from, every
`AV_CPU_FLAG_*` value from `cpu.h`, the return value and flags of a corpus of
`av_parse_cpu_caps()` inputs, including expression operands, the 77 `X86_*`, `EXTERNAL_*` and `INLINE_*`
predicates from `x86/cpu.h` on ten flag vectors that separate each base bit,
every SLOW bit, the SLOW-bits-only case and the AVXSLOW-without-AVX case, every
`AVERROR_*` description on five buffer sizes (including truncation, the empty
buffer and the unknown-code fallback), gcd results, rescaling across the
clamping, rounding and 128-bit-product paths, `av_reduce`/`av_d2q`/`av_cmp_q`
and the other rational helpers, stateful `av_rescale_delta` runs,
`av_add_stable`, `av_compare_ts`/`av_compare_mod`, `av_bessel_i0`, the integer
logarithm and bit-count helpers, the `common.h` clipping, saturation,
rounding and UTF-8/UTF-16 conversions, dictionary overwrite/append/multikey/
dedup/deletion order, lookups, parsing, escaped serialization and copying, and
expression parse/eval results (including depth errors, variables, taylor,
root and consecutive SFC64 draws) plus `av_strtod` values and tails, ratio,
video size/rate and color parsing with the full color-name table, and option
setters through `av_opt_set()` with real option tables (flags and CPU-cap
expressions, image size, video rate, color, duration, boolean, string, binary,
dictionaries, the numeric types, the pixel and sample formats and channel
layouts), the 42 standard channel layouts with every channel, 39 channel-layout
parse forms, comparisons, indices, subsets and retypes, AVClass defaults,
lookup, children, flags, copying/freeing, dictionaries and from-string parsing,
default and callback-dispatched range queries with multi-component selection,
array defaults and escaped splitting, array get/set/insert/replace/remove
operations with their conversions, range and size errors, defaults checks,
show2, serialization, copy and free, the complete 270-entry pixel-descriptor
catalog with every name and alias lookup and the derived per-format helpers,
the sample-format constants, metadata, format strings and buffer sizes, and FIFO
creation, wrapping, growth, auto-grow limits, callbacks and error paths, and
audio-FIFO allocation, planar and packed writes, peek/read, growth, realloc,
drain, reset and error paths, timecode frame-rate, drop-frame, SMPTE field,
string and parse results, and the logging level, flag and category constants,
item helpers and formatted log lines, and the memory size, limit, duplication,
backptr, growth and realloc results. The Rust port recomputes every record in
`crates/ffmpeg-rust-avutil/tests/c_reference.rs` and requires an exact match; LLS
coefficients, variances and Bessel results are compared as raw `f64` bit
patterns, and the CPU record is only compared on the CPU it was recorded from.
The C driver is written to a temporary directory and never into this
repository; regenerate with `rust/scripts/gen_avutil_reference.sh [build-dir]`.

## Rust checks

Run from `rust/`:

```sh
cargo fmt --all -- --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
```

`cargo test` runs 410 libavutil tests: 298 unit tests, 106 records replayed from
the compiled original (`tests/c_reference.rs`), and 6 assembly tests
(`tests/x86_asm.rs`) that check CPUID against `core::arch`,
`update_lls`/`evaluate_lls` against scalar references, and the kernels each set
of forced CPU flags selects.

## Supported matrix

| Target | Assembly | Status |
| --- | --- | --- |
| `x86_64-pc-windows-msvc` | nasm, `win64` | assembled and tested |
| other x86_64/x86 targets | none yet | no selection/config file; builds without assembly |
| non-x86 targets | none | out of assembly scope |

Absence from this table is not support. A target is added by recording its
configure-generated `config.asm` and a selection file, then exercising the
symbols, exactly as win64 was.
