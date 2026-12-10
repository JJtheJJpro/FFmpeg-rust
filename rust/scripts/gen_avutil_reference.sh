#!/bin/sh
# Regenerate the compiled-C reference vectors for the ported libavutil functions.
#
# The driver below is written to a temporary directory, never into this
# repository, and links the libavutil.a produced by an out-of-tree build of the
# original tree (see docs/baseline.md):
#
#   mkdir -p /tmp/ffbuild && cd /tmp/ffbuild
#   C:/path/to/FFmpeg-rust/configure --disable-everything --disable-programs \
#       --disable-doc --disable-network --disable-autodetect
#   make -j8
#
# Usage: rust/scripts/gen_avutil_reference.sh [/tmp/ffbuild]
set -eu

root=$(CDPATH= cd -- "$(dirname -- "$0")/../.." && pwd)
build=${1:-/tmp/ffbuild}
source_tree=${FFMPEG_SOURCE:-$root}
cc=${CC:-gcc}
output=$root/rust/tests/data/avutil-reference.txt

if [ ! -f "$build/libavutil/libavutil.a" ]; then
    echo "no libavutil.a in $build; configure and build the original tree there first" >&2
    exit 1
fi

tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT INT TERM

cat > "$tmp/reference.c" <<'EOF'
#include <cpuid.h>
#include <inttypes.h>
#include <limits.h>
#include <stddef.h>
#include <stdarg.h>
#include <stdint.h>
#include <stdio.h>
#include <string.h>
#include <time.h>

#include "libavutil/adler32.h"
#include "libavutil/aes.h"
#include "libavutil/aes_ctr.h"
#include "libavutil/audio_fifo.h"
#include "libavutil/avstring.h"
#include "libavutil/avutil.h"
#include "libavutil/avutil.h"
#include "libavutil/base64.h"
#include "libavutil/bprint.h"
#include "libavutil/bswap.h"
#include "libavutil/buffer.h"
#include "libavutil/channel_layout.h"
#include "libavutil/common.h"
#include "libavutil/cpu.h"
#include "libavutil/csp.h"
#include "libavutil/des.h"
#include "libavutil/dict.h"
#include "libavutil/display.h"
#include "libavutil/eval.h"
#include "libavutil/ffmath.h"
#include "libavutil/intmath.h"
#include "libavutil/x86/cpu.h"
#include "libavutil/crc.h"
#include "libavutil/error.h"
#include "libavutil/fifo.h"
#include "libavutil/frame.h"
#include "libavutil/hmac.h"
#include "libavutil/imgutils.h"
#include "libavutil/imgutils_internal.h"
#include "libavutil/intfloat.h"
#include "libavutil/intreadwrite.h"
#include "libavutil/lfg.h"
#include "libavutil/md5.h"
#include "libavutil/murmur3.h"
#include "libavutil/lls.h"
#include "libavutil/log.h"
#include "libavutil/lzo.h"
#include "libavutil/mastering_display_metadata.h"
#include "libavutil/mathematics.h"
#include "libavutil/mem.h"
#include "libavutil/opt.h"
#include "libavutil/timestamp.h"
#include "libavutil/parseutils.h"
#include "libavutil/pixdesc.h"
#include "libavutil/qsort.h"
#include "libavutil/rc4.h"
#include "libavutil/rational.h"
#include "libavutil/samplefmt.h"
#include "libavutil/sha.h"
#include "libavutil/sha512.h"
#include "libavutil/stereo3d.h"
#include "libavutil/time.h"
#include "libavutil/video_enc_params.h"
#include "libavutil/side_data.h"
#include "libavutil/timecode.h"
#include "libavutil/timecode_internal.h"
#include "libavutil/uuid.h"

static uint8_t data[512];

static void print_hex(const uint8_t *data, int size)
{
    for (int i = 0; i < size; i++)
        printf("%02x", data[i]);
}

static uint64_t fnv1a(const uint8_t *data, size_t size)
{
    uint64_t hash = 1469598103934665603ULL;
    for (size_t i = 0; i < size; i++) {
        hash ^= data[i];
        hash *= 1099511628211ULL;
    }
    return hash;
}

static void img_fill_pattern(uint8_t *data, size_t size)
{
    for (size_t i = 0; i < size; i++)
        data[i] = (uint8_t)(i * 37 + 11);
}

static uint64_t bits_of(double value)
{
    uint64_t bits;
    memcpy(&bits, &value, sizeof(bits));
    return bits;
}

static void print_f64(double value)
{
    printf(" %016" PRIx64, bits_of(value));
}

/* Record the detected CPU flags together with the CPUID signature they were
 * derived from, so the Rust test can tell whether the record applies. */
static void cpu_record(void)
{
    unsigned int eax, ebx, ecx, edx;
    int family = 0, model = 0;

    __cpuid(0, eax, ebx, ecx, edx);
    if (eax >= 1) {
        unsigned int a, b, c, d;
        __cpuid(1, a, b, c, d);
        family = ((a >> 8) & 0xf) + ((a >> 20) & 0xff);
        model = ((a >> 4) & 0xf) + ((a >> 12) & 0xf0);
    }

    printf("cpu %08x %08x %08x %d %d %d %d\n", ebx, edx, ecx, family, model,
           av_get_cpu_flags(), (int)av_cpu_max_align());
}

/* Every AV_CPU_FLAG_* value from libavutil/cpu.h, so the port's constants can
 * be compared with the header they were taken from. AV_CPU_FLAG_FORCE is
 * 0x80000000, so the cast to int records it the way the port stores it. */
static void cpu_flag_values(void)
{
#define FLAG(name) printf("flag %s %d\n", #name, (int)AV_CPU_FLAG_##name)
    FLAG(FORCE);
    FLAG(MMX);
    FLAG(MMXEXT);
    FLAG(MMX2);
    FLAG(3DNOW);
    FLAG(SSE);
    FLAG(SSE2);
    FLAG(SSE2SLOW);
    FLAG(3DNOWEXT);
    FLAG(SSE3);
    FLAG(SSE3SLOW);
    FLAG(SSSE3);
    FLAG(SSSE3SLOW);
    FLAG(ATOM);
    FLAG(SSE4);
    FLAG(SSE42);
    FLAG(AESNI);
    FLAG(CLMUL);
    FLAG(AVX);
    FLAG(AVXSLOW);
    FLAG(XOP);
    FLAG(FMA4);
    FLAG(CMOV);
    FLAG(AVX2);
    FLAG(FMA3);
    FLAG(BMI1);
    FLAG(BMI2);
    FLAG(AVX512);
    FLAG(AVX512ICL);
    FLAG(AVXVNNI);
    FLAG(SLOW_GATHER);
    FLAG(ALTIVEC);
    FLAG(VSX);
    FLAG(POWER8);
    FLAG(ARMV5TE);
    FLAG(ARMV6);
    FLAG(ARMV6T2);
    FLAG(VFP);
    FLAG(VFPV3);
    FLAG(NEON);
    FLAG(ARMV8);
    FLAG(VFP_VM);
    FLAG(DOTPROD);
    FLAG(I8MM);
    FLAG(SVE);
    FLAG(SVE2);
    FLAG(SME);
    FLAG(ARM_CRC);
    FLAG(SME2);
    FLAG(SME_I16I64);
    FLAG(SETEND);
    FLAG(PMULL);
    FLAG(EOR3);
    FLAG(ARM_AES);
    FLAG(MMI);
    FLAG(MSA);
    FLAG(LSX);
    FLAG(LASX);
    FLAG(RVI);
    FLAG(RVV_I32);
    FLAG(RVV_F32);
    FLAG(RVV_I64);
    FLAG(RVV_F64);
    FLAG(RVB_BASIC);
    FLAG(RV_ZVBB);
    FLAG(RV_MISALIGNED);
    FLAG(RVB);
    FLAG(SIMD128);
#undef FLAG
}

/* Parse a corpus of -cpuflags strings, recording the return value and the
 * resulting flags. Each call goes through av_opt_eval_flags() and the flags
 * branch of set_string_number(), including expression operands. */
static void cpu_caps_records(void)
{
    static const char *const cases[] = {
        "mmx", "+mmx", "-mmx", "mmx+avx2-avx", "sse2+avx", "avx2-sse2",
        "pentium4-sse2", "pentium3", "pentium2", "k6", "k62", "athlon",
        "athlonxp", "k8", "sse4.1", "sse4.2", "avx512icl", "avxvnni",
        "slowgather", "3dnowext", "all", "none", "default", "min", "max",
        "all+mmx", "none+avx", "default+sse", "0", "16", "0x10", "0X1f",
        "4294967295", "4294967296", "1.5", "0.001", "-1", "+1", "16+1",
        "1+sse2", "sse2+1", "", "+", "-", "sse2+", "bogus", "sse2+bogus",
        "sse2,sse3", "SSE2", "flags", "sse2*2", "sse2+avx2*2",
        "sse2*2+avx2", "sse2*2-1", "+sse2*2", "-sse2*2", "+1.5",
        "7-1.5", "1.9", "2^4", "default+avx", "all-avx", "3dnow",
        "3dnow*2",
    };

    for (unsigned i = 0; i < sizeof(cases) / sizeof(*cases); i++) {
        unsigned flags = 0;
        int ret = av_parse_cpu_caps(&flags, cases[i]);
        printf("caps %s %d %08x\n", cases[i][0] ? cases[i] : "\"\"", ret, flags);
    }
}

/* Every CPUEXT predicate from libavutil/x86/cpu.h, in header order. */
#define X86_CPU_EXTS(X) \
    X(X86_MMX) X(X86_MMXEXT) X(X86_SSE) \
    X(X86_SSE2) X(X86_SSE2_FAST) X(X86_SSE2_SLOW) \
    X(X86_SSE3) X(X86_SSE3_FAST) X(X86_SSE3_SLOW) \
    X(X86_SSSE3) X(X86_SSSE3_FAST) X(X86_SSSE3_SLOW) \
    X(X86_SSE4) X(X86_SSE42) \
    X(X86_AVX) X(X86_AVX_FAST) X(X86_AVX_SLOW) \
    X(X86_XOP) X(X86_FMA3) X(X86_FMA4) X(X86_AVX2) \
    X(X86_AESNI) X(X86_CLMUL) X(X86_AVX512) X(X86_AVXVNNI) \
    X(EXTERNAL_MMX) X(EXTERNAL_MMXEXT) X(EXTERNAL_SSE) \
    X(EXTERNAL_SSE2) X(EXTERNAL_SSE2_FAST) X(EXTERNAL_SSE2_SLOW) \
    X(EXTERNAL_SSE3) X(EXTERNAL_SSE3_FAST) X(EXTERNAL_SSE3_SLOW) \
    X(EXTERNAL_SSSE3) X(EXTERNAL_SSSE3_FAST) X(EXTERNAL_SSSE3_SLOW) \
    X(EXTERNAL_SSE4) X(EXTERNAL_SSE42) \
    X(EXTERNAL_AVX) X(EXTERNAL_AVX_FAST) X(EXTERNAL_AVX_SLOW) \
    X(EXTERNAL_XOP) X(EXTERNAL_FMA3) X(EXTERNAL_FMA3_FAST) X(EXTERNAL_FMA3_SLOW) \
    X(EXTERNAL_FMA4) \
    X(EXTERNAL_AVX2) X(EXTERNAL_AVX2_FAST) X(EXTERNAL_AVX2_SLOW) \
    X(EXTERNAL_AESNI) X(EXTERNAL_CLMUL) X(EXTERNAL_AVX512) \
    X(EXTERNAL_AVX512ICL) X(EXTERNAL_AVXVNNI) \
    X(INLINE_MMX) X(INLINE_MMXEXT) X(INLINE_SSE) \
    X(INLINE_SSE2) X(INLINE_SSE2_FAST) X(INLINE_SSE2_SLOW) \
    X(INLINE_SSE3) X(INLINE_SSE3_FAST) X(INLINE_SSE3_SLOW) \
    X(INLINE_SSSE3) X(INLINE_SSSE3_FAST) X(INLINE_SSSE3_SLOW) \
    X(INLINE_SSE4) X(INLINE_SSE42) \
    X(INLINE_AVX) X(INLINE_AVX_FAST) X(INLINE_AVX_SLOW) \
    X(INLINE_XOP) X(INLINE_FMA3) X(INLINE_FMA4) X(INLINE_AVX2) X(INLINE_AESNI)

/* Evaluate every predicate on vectors that separate the base bits, each SLOW
 * bit, the SLOW-bits-only case, and the FMA3/AVX2 case with AVXSLOW but no AVX. */
static void x86_cpu_ext_records(void)
{
    static const unsigned bases =
        AV_CPU_FLAG_MMX | AV_CPU_FLAG_MMXEXT | AV_CPU_FLAG_SSE |
        AV_CPU_FLAG_SSE2 | AV_CPU_FLAG_SSE3 | AV_CPU_FLAG_SSSE3 |
        AV_CPU_FLAG_SSE4 | AV_CPU_FLAG_SSE42 | AV_CPU_FLAG_AVX |
        AV_CPU_FLAG_XOP | AV_CPU_FLAG_FMA3 | AV_CPU_FLAG_FMA4 |
        AV_CPU_FLAG_AVX2 | AV_CPU_FLAG_AESNI | AV_CPU_FLAG_CLMUL |
        AV_CPU_FLAG_AVX512 | AV_CPU_FLAG_AVX512ICL | AV_CPU_FLAG_AVXVNNI;
    static const unsigned slowdowns =
        AV_CPU_FLAG_SSE2SLOW | AV_CPU_FLAG_SSE3SLOW |
        AV_CPU_FLAG_SSSE3SLOW | AV_CPU_FLAG_AVXSLOW;
    static const unsigned vectors[] = {
        0,
        bases,
        bases | AV_CPU_FLAG_SSE2SLOW,
        bases | AV_CPU_FLAG_SSE3SLOW,
        bases | AV_CPU_FLAG_SSSE3SLOW,
        bases | AV_CPU_FLAG_AVXSLOW,
        bases | slowdowns,
        slowdowns,
        AV_CPU_FLAG_FMA3 | AV_CPU_FLAG_AVX2 | AV_CPU_FLAG_AVXSLOW,
        0xFFFFFFFFu,
    };

    for (unsigned i = 0; i < sizeof(vectors) / sizeof(*vectors); i++) {
#define X86_CPU_EXT_RECORD(name) \
        printf("x86ext %s %08x %d\n", #name, vectors[i], !!(name(vectors[i])));
        X86_CPU_EXTS(X86_CPU_EXT_RECORD);
#undef X86_CPU_EXT_RECORD
    }
}

/* Every AVERROR_* tag and the errno values the error table describes, on
 * buffer sizes that exercise truncation, the empty buffer and the generic
 * "Error number" fallback. The untouched 0xAA bytes are printed too, so the
 * port's write behavior is compared and not only the text. */
static void error_records(void)
{
    static const int codes[] = {
        AVERROR_BSF_NOT_FOUND, AVERROR_BUG, AVERROR_BUG2,
        AVERROR_BUFFER_TOO_SMALL, AVERROR_DECODER_NOT_FOUND,
        AVERROR_DEMUXER_NOT_FOUND, AVERROR_ENCODER_NOT_FOUND, AVERROR_EOF,
        AVERROR_EXIT, AVERROR_EXTERNAL, AVERROR_FILTER_NOT_FOUND,
        AVERROR_INPUT_CHANGED, AVERROR_INVALIDDATA, AVERROR_MUXER_NOT_FOUND,
        AVERROR_OPTION_NOT_FOUND, AVERROR_OUTPUT_CHANGED, AVERROR_PATCHWELCOME,
        AVERROR_PROTOCOL_NOT_FOUND, AVERROR_STREAM_NOT_FOUND, AVERROR_UNKNOWN,
        AVERROR_EXPERIMENTAL,
        AVERROR_INPUT_CHANGED | AVERROR_OUTPUT_CHANGED,
        AVERROR_HTTP_BAD_REQUEST, AVERROR_HTTP_UNAUTHORIZED,
        AVERROR_HTTP_FORBIDDEN, AVERROR_HTTP_NOT_FOUND,
        AVERROR_HTTP_TOO_MANY_REQUESTS, AVERROR_HTTP_OTHER_4XX,
        AVERROR_HTTP_SERVER_ERROR,
        -E2BIG, -EACCES, -EAGAIN, -EBADF, -EBUSY, -ECHILD, -EDEADLK, -EDOM,
        -EEXIST, -EFAULT, -EFBIG, -EILSEQ, -EINTR, -EINVAL, -EIO, -EISDIR,
        -EMFILE, -EMLINK, -ENAMETOOLONG, -ENFILE, -ENODEV, -ENOENT, -ENOEXEC,
        -ENOLCK, -ENOMEM, -ENOSPC, -ENOSYS, -ENOTDIR, -ENOTEMPTY, -ENOTTY,
        -ENXIO, -EPERM, -EPIPE, -ERANGE, -EROFS, -ESPIPE, -ESRCH, -EXDEV,
        -12345, 12345, 0,
    };
    static const size_t sizes[] = { 64, 1, 0, 4, 16 };

    for (unsigned i = 0; i < sizeof(codes) / sizeof(*codes); i++) {
        for (unsigned j = 0; j < sizeof(sizes) / sizeof(*sizes); j++) {
            uint8_t buf[64];
            memset(buf, 0xAA, sizeof(buf));
            int ret = av_strerror(codes[i], (char *)buf, sizes[j]);
            printf("err %d %d %d ", codes[i], (int)sizes[j], ret);
            print_hex(buf, sizeof(buf));
            printf("\n");
        }
    }
}

/* GCD, rescaling and the rational helpers, with the extreme values that take
 * each internal path. */
static void mathematics_records(void)
{
    typedef struct { int64_t a, b; } GCDCase;
    typedef struct { int64_t a, b, c; int rnd; } RescaleCase;
    typedef struct { int64_t a; int bn, bd, cn, cd, rnd; } RescaleQCase;
    typedef struct { int64_t ts_a; int an, ad; int64_t ts_b; int bn, bd; } CompareTsCase;
    typedef struct { uint64_t a, b, mod; } CompareModCase;
    typedef struct { int64_t num, den, max; } ReduceCase;
    typedef struct { AVRational q, q1, q2; } NearerCase;
    typedef struct { const char *name; AVRational q; AVRational list[6]; } NearestCase;
    typedef struct { AVRational a, b, def; int max_den; } GcdQCase;
    typedef struct { int tsn, tsd; int64_t ts; int incn, incd; int64_t inc; } AddStableCase;

    static const GCDCase gcd_cases[] = {
        { 0, 0 }, { 0, 7 }, { 7, 0 }, { 12, 18 }, { -12, 18 }, { 12, -18 },
        { -12, -18 }, { 1, 1 }, { 1, INT64_MAX }, { INT64_MAX, 1 },
        { INT64_MIN, 1 }, { 1, INT64_MIN }, { INT64_MIN, INT64_MIN },
        { 1LL << 40, 1LL << 20 },
        { 0x0123456789ABCDEFLL, 0x0F0F0F0F0F0F0F0FLL },
    };
    static const RescaleCase rescale_cases[] = {
        { 3, 1, 2, AV_ROUND_ZERO }, { 3, 1, 2, AV_ROUND_INF },
        { 3, 1, 2, AV_ROUND_DOWN }, { 3, 1, 2, AV_ROUND_UP },
        { 3, 1, 2, AV_ROUND_NEAR_INF },
        { -3, 1, 2, AV_ROUND_ZERO }, { -3, 1, 2, AV_ROUND_INF },
        { -3, 1, 2, AV_ROUND_DOWN }, { -3, 1, 2, AV_ROUND_UP },
        { -3, 1, 2, AV_ROUND_NEAR_INF },
        { 7, 3, 2, AV_ROUND_ZERO }, { 7, 3, 2, AV_ROUND_INF },
        { 7, 3, 2, AV_ROUND_DOWN }, { 7, 3, 2, AV_ROUND_UP },
        { 7, 3, 2, AV_ROUND_NEAR_INF },
        { 0, 7, 3, AV_ROUND_NEAR_INF }, { 1, 0, 1, AV_ROUND_NEAR_INF },
        { 1, 1, 0, AV_ROUND_NEAR_INF }, { 1, 1, -1, AV_ROUND_NEAR_INF },
        { 1, -1, 1, AV_ROUND_NEAR_INF }, { 1, 1, 1, 4 }, { 1, 1, 1, 6 },
        { INT64_MAX, 1, 2, AV_ROUND_NEAR_INF },
        { INT64_MIN, 1, 2, AV_ROUND_NEAR_INF },
        { INT64_MAX, 1, 2, AV_ROUND_NEAR_INF | AV_ROUND_PASS_MINMAX },
        { INT64_MIN, 1, 2, AV_ROUND_NEAR_INF | AV_ROUND_PASS_MINMAX },
        { INT64_MAX, 1, 2, AV_ROUND_ZERO | AV_ROUND_PASS_MINMAX },
        { (int64_t)INT_MAX, 2, 3, AV_ROUND_NEAR_INF },
        { (int64_t)INT_MAX + 1, 2, 3, AV_ROUND_NEAR_INF },
        { (int64_t)INT_MAX + 1, INT_MAX, INT_MAX, AV_ROUND_NEAR_INF },
        { 5000000000LL, 3, 7, AV_ROUND_NEAR_INF },
        { 123456789012345LL, 4000000007LL, 4000000000LL, AV_ROUND_NEAR_INF },
        { 123456789012345LL, 4000000007LL, 3LL, AV_ROUND_NEAR_INF },
        { -123456789012345LL, 4000000007LL, 4000000000LL, AV_ROUND_ZERO },
        { -123456789012345LL, 4000000007LL, 4000000000LL, AV_ROUND_DOWN },
        { INT64_MAX, INT64_MAX, 1, AV_ROUND_NEAR_INF },
        { INT64_MAX, INT64_MAX, INT64_MAX, AV_ROUND_NEAR_INF },
    };
    static const RescaleQCase rescale_q_cases[] = {
        { 1, 1, 1000, 1, 1, AV_ROUND_NEAR_INF },
        { 1000, 1, 1000, 1, 1, AV_ROUND_NEAR_INF },
        { 1, 1001, 30000, 1, 1000, AV_ROUND_NEAR_INF },
        { 30000, 1, 30000, 1, 1000, AV_ROUND_DOWN },
        { -1, 1, 1000, 1, 1, AV_ROUND_ZERO },
        { 1000000, 1, 1, 1, 90000, AV_ROUND_NEAR_INF },
        { 3, 0, 1, 1, 1, AV_ROUND_NEAR_INF },
        { 3, 1, 1, 0, 1, AV_ROUND_NEAR_INF },
    };
    static const CompareTsCase compare_ts_cases[] = {
        { 0, 1, 1000, 0, 1, 1000 },
        { 1, 1, 1000, 2, 1, 1000 },
        { 2, 1, 1000, 1, 1, 1000 },
        { 30000, 1, 30000, 1000, 1, 1000 },
        { 1, 1001, 30000, 1, 1, 30 },
        { -1, 1, 1, 1, 1, 1 },
        { INT64_MAX, 1, 1, 0, 1, 1 },
        { 0, 1, 1, INT64_MAX, 1, 1 },
    };
    static const CompareModCase compare_mod_cases[] = {
        { 0x11, 0x02, 0x10 }, { 0x11, 0x02, 0x20 }, { 0, 0, 16 },
        { UINT64_MAX, 0, 16 }, { 1000, 900, 1024 },
        { UINT64_MAX, UINT64_MAX, 1ULL << 32 },
    };
    static const ReduceCase reduce_cases[] = {
        { 1, 2, INT_MAX }, { 2, 4, INT_MAX }, { 3, 7, 10 },
        { 30000, 1001, INT_MAX }, { 1, 3, 1 }, { -1, 3, INT_MAX },
        { 1, -3, INT_MAX }, { -1, -3, INT_MAX }, { 0, 0, INT_MAX },
        { INT_MAX, INT_MAX, INT_MAX }, { INT64_MAX, 3, INT_MAX },
        { 3, INT64_MAX, INT_MAX }, { 123456789, 987654321, 1000 },
        { 1, 0, INT_MAX },
    };
    static const AVRational q_pairs[][2] = {
        { { 1, 2 }, { 1, 3 } }, { { -1, 2 }, { 1, 3 } },
        { { 1, 2 }, { -1, 3 } }, { { 0, 1 }, { 5, 7 } },
        { { INT_MAX, 1 }, { 1, INT_MAX } },
        { { 1, INT_MAX }, { INT_MAX, 1 } },
        { { INT_MAX, 1 }, { 2, 1 } }, { { 30000, 1001 }, { 1001, 30000 } },
        { { 3, 4 }, { 3, 4 } }, { { -3, 4 }, { 4, 3 } },
    };
    static const NearerCase nearer_cases[] = {
        { { 1, 3 }, { 2, 5 }, { 3, 7 } },
        { { 1, 3 }, { 3, 7 }, { 2, 5 } },
        { { 1, 2 }, { 1, 3 }, { 2, 3 } },
        { { 0, 1 }, { -1, 2 }, { 1, 2 } },
        { { 30000, 1001 }, { 2997, 100 }, { 2997, 101 } },
    };
    static const NearestCase nearest_cases[] = {
        { "thirds", { 1, 3 }, { { 1, 2 }, { 2, 5 }, { 3, 7 }, { 5, 12 }, { 0, 0 } } },
        { "fps", { 24000, 1001 }, { { 24, 1 }, { 25, 1 }, { 30000, 1001 }, { 24000, 1001 }, { 0, 0 } } },
        { "zeros", { 0, 1 }, { { -1, 2 }, { 0, 1 }, { 1, 2 }, { 0, 0 } } },
        { "tie", { 1, 2 }, { { 1, 3 }, { 2, 3 }, { 0, 0 } } },
    };
    static const AVRational q2intfloat_cases[] = {
        { 0, 0 }, { 0, 1 }, { 1, 0 }, { -1, 0 }, { 1, 1 }, { -1, 1 },
        { 1, 2 }, { 1, 3 }, { 30000, 1001 }, { -30000, 1001 },
        { INT_MAX, 1 }, { 1, INT_MAX }, { 123456, 789 }, { 2, 3 },
    };
    static const GcdQCase gcd_q_cases[] = {
        { { 1, 3 }, { 1, 6 }, { 0, 1 }, 100 },
        { { 1, 3 }, { 1, 6 }, { 9, 9 }, 4 },
        { { 2, 4 }, { 3, 6 }, { 0, 1 }, 100 },
        { { 0, 1 }, { 0, 1 }, { 0, 1 }, 100 },
        { { 30000, 1001 }, { 30000, 1001 }, { 0, 1 }, 100000 },
    };
    static const double d2q_values[] = {
        0.0, -0.0, 0.5, -0.5, 1.0, 1.0 / 3.0, 29.97, -29.97, 23.976,
        1e9, 2147483646.0, 1e-9, 1e-30, 123.456789, 1e30, -1e30,
    };
    static const int d2q_maxima[] = { 1, 10, 1000, INT_MAX };
    static const double bessel_values[] = {
        0.0, -0.0, 0.5, -0.5, 1.0, 3.75, 14.999999, 15.0, 15.000001,
        100.0, -100.0, 1e-8,
    };
    static const AddStableCase add_stable_cases[] = {
        { 1, 1000, 0, 1, 3, 1 },
        { 1, 1000, 333, 1, 3, 1 },
        { 1, 1000, 667, 1, 3, 1 },
        { 1, 1000, 0, 1, 1000, 7 },
        { 1, 90000, 0, 1001, 30000, 1 },
        { 1, 90000, 90000, 1001, 30000, 2 },
        { 1, 1000, 0, 1, 1000, -1 },
    };

    for (unsigned i = 0; i < sizeof(gcd_cases) / sizeof(*gcd_cases); i++)
        printf("gcd %" PRId64 " %" PRId64 " %" PRId64 "\n",
               gcd_cases[i].a, gcd_cases[i].b,
               av_gcd(gcd_cases[i].a, gcd_cases[i].b));

    for (unsigned i = 0; i < sizeof(rescale_cases) / sizeof(*rescale_cases); i++) {
        const RescaleCase *c = &rescale_cases[i];
        printf("rescale %" PRId64 " %" PRId64 " %" PRId64 " %d %" PRId64 "\n",
               c->a, c->b, c->c, c->rnd,
               av_rescale_rnd(c->a, c->b, c->c, (enum AVRounding)c->rnd));
    }

    for (unsigned i = 0; i < sizeof(rescale_q_cases) / sizeof(*rescale_q_cases); i++) {
        const RescaleQCase *c = &rescale_q_cases[i];
        printf("rescaleq %" PRId64 " %d %d %d %d %d %" PRId64 "\n",
               c->a, c->bn, c->bd, c->cn, c->cd, c->rnd,
               av_rescale_q_rnd(c->a, (AVRational){ c->bn, c->bd },
                                (AVRational){ c->cn, c->cd },
                                (enum AVRounding)c->rnd));
    }

    for (unsigned i = 0; i < sizeof(compare_ts_cases) / sizeof(*compare_ts_cases); i++) {
        const CompareTsCase *c = &compare_ts_cases[i];
        printf("comparets %" PRId64 " %d %d %" PRId64 " %d %d %d\n",
               c->ts_a, c->an, c->ad, c->ts_b, c->bn, c->bd,
               av_compare_ts(c->ts_a, (AVRational){ c->an, c->ad }, c->ts_b,
                             (AVRational){ c->bn, c->bd }));
    }

    for (unsigned i = 0; i < sizeof(compare_mod_cases) / sizeof(*compare_mod_cases); i++) {
        const CompareModCase *c = &compare_mod_cases[i];
        printf("comparemod %016" PRIx64 " %016" PRIx64 " %016" PRIx64
               " %" PRId64 "\n", c->a, c->b, c->mod,
               av_compare_mod(c->a, c->b, c->mod));
    }

    for (unsigned i = 0; i < sizeof(reduce_cases) / sizeof(*reduce_cases); i++) {
        const ReduceCase *c = &reduce_cases[i];
        int num = 0, den = 0;
        int exact = av_reduce(&num, &den, c->num, c->den, c->max);
        printf("reduce %" PRId64 " %" PRId64 " %" PRId64 " %d %d %d\n",
               c->num, c->den, c->max, exact, num, den);
    }

    for (unsigned i = 0; i < sizeof(q_pairs) / sizeof(*q_pairs); i++) {
        AVRational a = q_pairs[i][0], b = q_pairs[i][1];
        AVRational results[4] = {
            av_mul_q(a, b), av_div_q(a, b), av_add_q(a, b), av_sub_q(a, b),
        };
        static const char *const names[4] = { "mul", "div", "add", "sub" };
        for (int j = 0; j < 4; j++)
            printf("qop %s %d %d %d %d %d %d\n", names[j], a.num, a.den,
                   b.num, b.den, results[j].num, results[j].den);
    }

    for (unsigned i = 0; i < sizeof(q_pairs) / sizeof(*q_pairs); i++)
        printf("cmpq %d %d %d %d %d\n", q_pairs[i][0].num, q_pairs[i][0].den,
               q_pairs[i][1].num, q_pairs[i][1].den,
               av_cmp_q(q_pairs[i][0], q_pairs[i][1]));

    for (unsigned i = 0; i < sizeof(q_pairs) / sizeof(*q_pairs); i++)
        printf("q2d %d %d %016" PRIx64 "\n", q_pairs[i][0].num,
               q_pairs[i][0].den,
               bits_of(av_q2d(q_pairs[i][0])));

    for (unsigned i = 0; i < sizeof(d2q_values) / sizeof(*d2q_values); i++) {
        for (unsigned j = 0; j < sizeof(d2q_maxima) / sizeof(*d2q_maxima); j++) {
            AVRational q = av_d2q(d2q_values[i], d2q_maxima[j]);
            printf("d2q %016" PRIx64 " %d %d %d\n", bits_of(d2q_values[i]),
                   d2q_maxima[j], q.num, q.den);
        }
    }

    for (unsigned i = 0; i < sizeof(nearer_cases) / sizeof(*nearer_cases); i++) {
        const NearerCase *c = &nearer_cases[i];
        printf("nearer %d %d %d %d %d %d %d\n", c->q.num, c->q.den,
               c->q1.num, c->q1.den, c->q2.num, c->q2.den,
               av_nearer_q(c->q, c->q1, c->q2));
    }

    for (unsigned i = 0; i < sizeof(nearest_cases) / sizeof(*nearest_cases); i++) {
        const NearestCase *c = &nearest_cases[i];
        printf("nearest %s %d %d %d\n", c->name, c->q.num, c->q.den,
               av_find_nearest_q_idx(c->q, c->list));
    }

    for (unsigned i = 0; i < sizeof(q2intfloat_cases) / sizeof(*q2intfloat_cases); i++)
        printf("q2intfloat %d %d %08" PRIx32 "\n", q2intfloat_cases[i].num,
               q2intfloat_cases[i].den, av_q2intfloat(q2intfloat_cases[i]));

    for (unsigned i = 0; i < sizeof(gcd_q_cases) / sizeof(*gcd_q_cases); i++) {
        const GcdQCase *c = &gcd_q_cases[i];
        AVRational q = av_gcd_q(c->a, c->b, c->max_den, c->def);
        printf("gcdq %d %d %d %d %d %d %d %d %d\n", c->a.num, c->a.den,
               c->b.num, c->b.den, c->max_den, c->def.num, c->def.den,
               q.num, q.den);
    }

    for (unsigned i = 0; i < sizeof(add_stable_cases) / sizeof(*add_stable_cases); i++) {
        const AddStableCase *c = &add_stable_cases[i];
        printf("addstable %d %d %" PRId64 " %d %d %" PRId64 " %" PRId64 "\n",
               c->tsn, c->tsd, c->ts, c->incn, c->incd, c->inc,
               av_add_stable((AVRational){ c->tsn, c->tsd }, c->ts,
                             (AVRational){ c->incn, c->incd }, c->inc));
    }

    for (unsigned i = 0; i < sizeof(bessel_values) / sizeof(*bessel_values); i++)
        printf("bessel %016" PRIx64 " %016" PRIx64 "\n",
               bits_of(bessel_values[i]), bits_of(av_bessel_i0(bessel_values[i])));
}

/* intmath.h: logarithms, bit counts and parity. */
static void intmath_records(void)
{
    static const unsigned log2_values[] = {
        0, 1, 2, 3, 4, 7, 8, 15, 16, 255, 256, 257, 65535, 65536,
        0x7fffffff, 0x80000000, 0xfffffffe, 0xffffffff,
    };
    static const unsigned clz_values[] = {
        1, 2, 3, 4, 7, 8, 255, 256, 65535, 65536,
        0x7fffffff, 0x80000000, 0xffffffff,
    };
    static const int ctz_values[] = {
        1, 2, 3, 4, 6, 8, 12, 0x40, 0x8000, 0x40000000, INT_MIN,
    };
    static const int64_t ctzll_values[] = {
        1, 2, 3, 1LL << 32, 1LL << 40, INT64_MIN, INT64_MAX,
    };
    static const uint32_t parity_values[] = {
        0, 1, 2, 3, 7, 0xffff, 0x80000000, 0xffffffff,
    };

    for (unsigned i = 0; i < sizeof(log2_values) / sizeof(*log2_values); i++) {
        unsigned v = log2_values[i];
        printf("log2 %08x %d\n", v, av_log2(v));
        printf("log2_16 %08x %d\n", v, av_log2_16bit(v));
    }
    for (unsigned i = 0; i < sizeof(clz_values) / sizeof(*clz_values); i++)
        printf("clz %08x %u\n", clz_values[i], ff_clz(clz_values[i]));
    for (unsigned i = 0; i < sizeof(ctz_values) / sizeof(*ctz_values); i++)
        printf("ctz %08x %d\n", (unsigned)ctz_values[i], ff_ctz(ctz_values[i]));
    for (unsigned i = 0; i < sizeof(ctzll_values) / sizeof(*ctzll_values); i++)
        printf("ctzll %016" PRIx64 " %d\n", (uint64_t)ctzll_values[i],
               ff_ctzll(ctzll_values[i]));
    for (unsigned i = 0; i < sizeof(parity_values) / sizeof(*parity_values); i++)
        printf("parity %08x %d\n", parity_values[i], av_parity(parity_values[i]));
}

static uint32_t float_bits(float value)
{
    uint32_t bits;
    memcpy(&bits, &value, sizeof(bits));
    return bits;
}

/* common.h: clipping, saturation, rounding, bit counts and UTF conversion. */
static void common_records(void)
{
    static const int clip_cases[][3] = {
        { INT_MIN, -10, 10 }, { -20, -10, 10 }, { -10, -10, 10 },
        { 0, -10, 10 }, { 10, -10, 10 }, { 20, -10, 10 },
        { INT_MAX, -10, 10 }, { 5, 10, -10 },
    };
    static const int64_t clip64_cases[][3] = {
        { INT64_MIN, -10, 10 }, { -20, -10, 10 }, { 0, -10, 10 },
        { 20, -10, 10 }, { INT64_MAX, -10, 10 },
    };
    static const int clip8_values[] = {
        INT_MIN, -300, -129, -128, -1, 0, 1, 127, 128, 255, 256, 300, INT_MAX,
    };
    static const int clip16_values[] = {
        INT_MIN, -70000, -32769, -32768, -1, 0, 1, 32767, 32768, 65535,
        65536, 70000, INT_MAX,
    };
    static const int64_t clipl_values[] = {
        INT64_MIN, -2147483649LL, -2147483648LL, -1, 0, 1,
        2147483647LL, 2147483648LL, INT64_MAX, 1LL << 40,
    };
    static const struct { int a, p; } intp2_cases[] = {
        { INT_MIN, 0 }, { -9, 3 }, { -8, 3 }, { -1, 3 }, { 0, 3 },
        { 7, 3 }, { 8, 3 }, { INT_MAX, 0 }, { INT_MAX, 30 }, { -1, 30 },
    };
    static const struct { int a, p; } uintp2_cases[] = {
        { INT_MIN, 0 }, { -1, 3 }, { 0, 3 }, { 7, 3 }, { 8, 3 },
        { INT_MAX, 30 }, { -1, 31 }, { INT_MAX, 31 },
    };
    static const struct { unsigned a, p; } zero_extend_cases[] = {
        { 0xffffffffu, 0 }, { 0xffffffffu, 1 }, { 0xffffffffu, 8 },
        { 0x12345678u, 16 }, { 0xffffffffu, 31 },
    };
    static const struct { int a, b; } sat32_cases[] = {
        { 0, 0 }, { 1, 2 }, { INT_MAX, 1 }, { INT_MAX, INT_MAX },
        { INT_MIN, -1 }, { INT_MIN, INT_MIN }, { INT_MAX, INT_MIN },
    };
    static const struct { int a, b; } satd32_cases[] = {
        { 0, 0 }, { 0, INT_MAX }, { 0, INT_MIN }, { INT_MAX, 1 },
        { INT_MIN, -1 }, { 1, 1 },
    };
    static const struct { int64_t a, b; } sat64_cases[] = {
        { 0, 0 }, { INT64_MAX, 1 }, { INT64_MIN, -1 }, { 1, 2 },
        { INT64_MAX, INT64_MIN }, { INT64_MIN, INT64_MAX },
    };
    static const float clipf_cases[][3] = {
        { 0.0f, -1.0f, 1.0f }, { 2.0f, -1.0f, 1.0f },
        { -2.0f, -1.0f, 1.0f }, { NAN, -1.0f, 1.0f },
        { INFINITY, -1.0f, 1.0f }, { -INFINITY, -1.0f, 1.0f },
        { 0.0f, 10.0f, -10.0f }, { 0.0f, NAN, 1.0f },
    };
    static const double clipd_cases[][3] = {
        { 0.0, -1.0, 1.0 }, { 2.0, -1.0, 1.0 }, { -2.0, -1.0, 1.0 },
        { 1e300, -1.0, 1.0 }, { -1e300, -1.0, 1.0 },
        { 0.0, 10.0, -10.0 },
    };
    static const int ceillog2_values[] = {
        0, 1, 2, 3, 4, 5, 7, 8, 9, 16, 17, 1024, 1025, INT_MAX,
    };
    static const uint32_t popcount_values[] = {
        0, 1, 2, 3, 7, 0xffff, 0x80000000, 0xffffffff,
    };
    static const uint64_t popcount64_values[] = {
        0, 1, 0x8000000000000001ULL, 0xffffffffffffffffULL,
    };
    static const struct { int a, b; } rshift_cases[] = {
        { 7, 1 }, { 3, 1 }, { -3, 1 }, { -4, 1 }, { -7, 0 },
        { 12345, 7 }, { -12345, 7 },
    };
    static const struct { int a, b; } rounded_div_cases[] = {
        { 7, 2 }, { -7, 2 }, { 1, 1 }, { -1, 2 }, { 12345, 7 }, { -12345, 7 },
    };
    static const struct { int a, b; } ceil_rshift_cases[] = {
        { 7, 1 }, { -7, 1 }, { 0, 0 }, { -1, 0 }, { 12345, 7 }, { -12345, 7 },
    };
    static const struct { int a, b; } ffudiv_cases[] = {
        { 5, 3 }, { -5, 3 }, { 6, 3 }, { -6, 3 }, { 12345, 7 }, { -12345, 7 },
    };
    static const int abs_values[] = { -7, 0, 7, INT_MAX };
    static const int sign_values[] = { -7, 0, 7, INT_MAX };
    static const int nabs_values[] = { INT_MIN, -7, 0, 7 };
    static const int absu_values[] = { INT_MIN, -7, 0, 7 };
    static const int64_t abs64u_values[] = { INT64_MIN, -7, 0, 7, INT64_MAX };
    static const struct { int len; uint8_t bytes[8]; } utf8_cases[] = {
        { 1, { 0x41 } },
        { 2, { 0xC3, 0xA9 } },
        { 3, { 0xE2, 0x82, 0xAC } },
        { 4, { 0xF0, 0x9F, 0x98, 0x80 } },
        { 1, { 0x80 } },
        { 1, { 0xFE } },
        { 2, { 0xC3, 0x28 } },
        { 2, { 0xE2, 0x82 } },
        { 2, { 0xC0, 0x80 } },
        { 5, { 0xF8, 0x88, 0x80, 0x80, 0x80 } },
    };
    static const struct { int len; uint16_t words[4]; } utf16_cases[] = {
        { 1, { 0x0041 } },
        { 1, { 0xFFFF } },
        { 2, { 0xD83D, 0xDE00 } },
        { 1, { 0xD800 } },
        { 1, { 0xDC00 } },
        { 2, { 0xD800, 0x0041 } },
    };
    static const uint32_t put_utf8_values[] = {
        0, 0x41, 0x7F, 0x80, 0xE9, 0x20AC, 0x800, 0xFFFF, 0x10000,
        0x1F600, 0x10FFFF, 0x7FFFFFFF,
    };
    static const uint32_t put_utf16_values[] = {
        0, 0x41, 0xFFFF, 0x10000, 0x1F600, 0x10FFFF,
    };

    for (unsigned i = 0; i < sizeof(clip_cases) / sizeof(*clip_cases); i++) {
        const int *c = clip_cases[i];
        printf("clip %d %d %d %d\n", c[0], c[1], c[2], av_clip(c[0], c[1], c[2]));
    }
    for (unsigned i = 0; i < sizeof(clip64_cases) / sizeof(*clip64_cases); i++) {
        const int64_t *c = clip64_cases[i];
        printf("clip64 %" PRId64 " %" PRId64 " %" PRId64 " %" PRId64 "\n",
               c[0], c[1], c[2], av_clip64(c[0], c[1], c[2]));
    }
    for (unsigned i = 0; i < sizeof(clip8_values) / sizeof(*clip8_values); i++) {
        int v = clip8_values[i];
        printf("clipu8 %d %d\n", v, (int)av_clip_uint8(v));
        printf("clipi8 %d %d\n", v, (int)av_clip_int8(v));
    }
    for (unsigned i = 0; i < sizeof(clip16_values) / sizeof(*clip16_values); i++) {
        int v = clip16_values[i];
        printf("clipu16 %d %d\n", v, (int)av_clip_uint16(v));
        printf("clipi16 %d %d\n", v, (int)av_clip_int16(v));
    }
    for (unsigned i = 0; i < sizeof(clipl_values) / sizeof(*clipl_values); i++)
        printf("clipl %" PRId64 " %d\n", clipl_values[i],
               av_clipl_int32(clipl_values[i]));
    for (unsigned i = 0; i < sizeof(intp2_cases) / sizeof(*intp2_cases); i++)
        printf("clipintp2 %d %d %d\n", intp2_cases[i].a, intp2_cases[i].p,
               av_clip_intp2(intp2_cases[i].a, intp2_cases[i].p));
    for (unsigned i = 0; i < sizeof(uintp2_cases) / sizeof(*uintp2_cases); i++)
        printf("clipuintp2 %d %d %u\n", uintp2_cases[i].a, uintp2_cases[i].p,
               av_clip_uintp2(uintp2_cases[i].a, uintp2_cases[i].p));
    for (unsigned i = 0; i < sizeof(zero_extend_cases) / sizeof(*zero_extend_cases); i++)
        printf("zeroextend %08x %u %08x\n", zero_extend_cases[i].a,
               zero_extend_cases[i].p,
               av_zero_extend(zero_extend_cases[i].a, zero_extend_cases[i].p));
    for (unsigned i = 0; i < sizeof(sat32_cases) / sizeof(*sat32_cases); i++) {
        int a = sat32_cases[i].a, b = sat32_cases[i].b;
        printf("satadd32 %d %d %d\n", a, b, av_sat_add32(a, b));
        printf("satsub32 %d %d %d\n", a, b, av_sat_sub32(a, b));
    }
    for (unsigned i = 0; i < sizeof(satd32_cases) / sizeof(*satd32_cases); i++) {
        int a = satd32_cases[i].a, b = satd32_cases[i].b;
        printf("satdadd32 %d %d %d\n", a, b, av_sat_dadd32(a, b));
        printf("satdsub32 %d %d %d\n", a, b, av_sat_dsub32(a, b));
    }
    for (unsigned i = 0; i < sizeof(sat64_cases) / sizeof(*sat64_cases); i++) {
        int64_t a = sat64_cases[i].a, b = sat64_cases[i].b;
        printf("satadd64 %" PRId64 " %" PRId64 " %" PRId64 "\n",
               a, b, av_sat_add64(a, b));
        printf("satsub64 %" PRId64 " %" PRId64 " %" PRId64 "\n",
               a, b, av_sat_sub64(a, b));
    }
    for (unsigned i = 0; i < sizeof(clipf_cases) / sizeof(*clipf_cases); i++) {
        const float *c = clipf_cases[i];
        float result = av_clipf(c[0], c[1], c[2]);
        printf("clipf %08x %08x %08x %08x\n", float_bits(c[0]),
               float_bits(c[1]), float_bits(c[2]), float_bits(result));
    }
    for (unsigned i = 0; i < sizeof(clipd_cases) / sizeof(*clipd_cases); i++) {
        const double *c = clipd_cases[i];
        double result = av_clipd(c[0], c[1], c[2]);
        printf("clipd %016" PRIx64 " %016" PRIx64 " %016" PRIx64 " %016" PRIx64 "\n",
               bits_of(c[0]), bits_of(c[1]), bits_of(c[2]), bits_of(result));
    }
    for (unsigned i = 0; i < sizeof(ceillog2_values) / sizeof(*ceillog2_values); i++)
        printf("ceillog2 %d %d\n", ceillog2_values[i],
               av_ceil_log2(ceillog2_values[i]));
    for (unsigned i = 0; i < sizeof(popcount_values) / sizeof(*popcount_values); i++)
        printf("popcount %08x %d\n", popcount_values[i],
               av_popcount(popcount_values[i]));
    for (unsigned i = 0; i < sizeof(popcount64_values) / sizeof(*popcount64_values); i++)
        printf("popcount64 %016" PRIx64 " %d\n", popcount64_values[i],
               av_popcount64(popcount64_values[i]));
    for (unsigned i = 0; i < sizeof(popcount_values) / sizeof(*popcount_values); i++)
        printf("parity32 %08x %d\n", popcount_values[i],
               av_parity(popcount_values[i]));
    for (unsigned i = 0; i < sizeof(rshift_cases) / sizeof(*rshift_cases); i++)
        printf("rshift %d %d %d\n", rshift_cases[i].a, rshift_cases[i].b,
               RSHIFT(rshift_cases[i].a, rshift_cases[i].b));
    for (unsigned i = 0; i < sizeof(rounded_div_cases) / sizeof(*rounded_div_cases); i++)
        printf("roundeddiv %d %d %d\n", rounded_div_cases[i].a, rounded_div_cases[i].b,
               ROUNDED_DIV(rounded_div_cases[i].a, rounded_div_cases[i].b));
    for (unsigned i = 0; i < sizeof(ceil_rshift_cases) / sizeof(*ceil_rshift_cases); i++)
        printf("ceilrshift %d %d %d\n", ceil_rshift_cases[i].a, ceil_rshift_cases[i].b,
               AV_CEIL_RSHIFT(ceil_rshift_cases[i].a, ceil_rshift_cases[i].b));
    for (unsigned i = 0; i < sizeof(ffudiv_cases) / sizeof(*ffudiv_cases); i++) {
        int a = ffudiv_cases[i].a, b = ffudiv_cases[i].b;
        printf("ffudiv %d %d %d\n", a, b, FFUDIV(a, b));
        printf("ffumod %d %d %d\n", a, b, FFUMOD(a, b));
    }
    for (unsigned i = 0; i < sizeof(abs_values) / sizeof(*abs_values); i++)
        printf("ffabs %d %d\n", abs_values[i], FFABS(abs_values[i]));
    for (unsigned i = 0; i < sizeof(sign_values) / sizeof(*sign_values); i++)
        printf("ffsign %d %d\n", sign_values[i], FFSIGN(sign_values[i]));
    for (unsigned i = 0; i < sizeof(nabs_values) / sizeof(*nabs_values); i++)
        printf("ffnabs %d %d\n", nabs_values[i], FFNABS(nabs_values[i]));
    for (unsigned i = 0; i < sizeof(absu_values) / sizeof(*absu_values); i++)
        printf("ffabsu %d %u\n", absu_values[i], FFABSU(absu_values[i]));
    for (unsigned i = 0; i < sizeof(abs64u_values) / sizeof(*abs64u_values); i++)
        printf("ffabs64u %" PRId64 " %" PRIu64 "\n", abs64u_values[i],
               FFABS64U(abs64u_values[i]));
    for (unsigned i = 0; i < sizeof(utf8_cases) / sizeof(*utf8_cases); i++) {
        uint32_t value = 0;
        int pos = 0, ok = 1;
        GET_UTF8(value, pos < utf8_cases[i].len ? utf8_cases[i].bytes[pos++] : 0,
                 ok = 0; goto utf8_done;);
utf8_done:
        printf("utf8 ");
        print_hex(utf8_cases[i].bytes, utf8_cases[i].len);
        printf(" %d %d %08" PRIx32 "\n", ok, pos, value);
    }
    for (unsigned i = 0; i < sizeof(utf16_cases) / sizeof(*utf16_cases); i++) {
        uint32_t value = 0;
        int pos = 0, ok = 1;
        GET_UTF16(value, pos < utf16_cases[i].len ? utf16_cases[i].words[pos++] : 0,
                  ok = 0; goto utf16_done;);
utf16_done:
        printf("utf16 %d", utf16_cases[i].len);
        for (int j = 0; j < utf16_cases[i].len; j++)
            printf(" %04x", (unsigned)utf16_cases[i].words[j]);
        printf(" %d %d %08" PRIx32 "\n", ok, pos, value);
    }
    for (unsigned i = 0; i < sizeof(put_utf8_values) / sizeof(*put_utf8_values); i++) {
        uint8_t out[8];
        uint8_t tmp;
        int len = 0;
        PUT_UTF8(put_utf8_values[i], tmp, out[len++] = tmp;);
        printf("pututf8 %08" PRIx32 " %d ", put_utf8_values[i], len);
        print_hex(out, len);
        printf("\n");
    }
    for (unsigned i = 0; i < sizeof(put_utf16_values) / sizeof(*put_utf16_values); i++) {
        uint16_t out[4];
        uint16_t tmp;
        int len = 0;
        PUT_UTF16(put_utf16_values[i], tmp, out[len++] = tmp;);
        printf("pututf16 %08" PRIx32 " %d", put_utf16_values[i], len);
        for (int j = 0; j < len; j++)
            printf(" %04x", (unsigned)out[j]);
        printf("\n");
    }
}

/* A stateful av_rescale_delta() run: one line per call, with the value of the
 * `last` state variable afterwards. */
static void delta_sequence(const char *name, AVRational in_tb,
                           AVRational fs_tb, AVRational out_tb,
                           int64_t first_last)
{
    static const struct { int64_t ts; int duration; } steps[] = {
        { 0, 480 }, { 480, 480 }, { 960, 441 }, { 1401, 480 }, { 1881, 960 },
    };
    int64_t last = first_last;

    for (unsigned i = 0; i < sizeof(steps) / sizeof(*steps); i++) {
        int64_t out = av_rescale_delta(in_tb, steps[i].ts, fs_tb,
                                       steps[i].duration, &last, out_tb);
        printf("delta %s %u %" PRId64 " %d %" PRId64 " %" PRId64 "\n",
               name, i, steps[i].ts, steps[i].duration, out, last);
    }
}

static void delta_records(void)
{
    delta_sequence("audio", (AVRational){ 1, 48000 }, (AVRational){ 1, 48000 },
                   (AVRational){ 1, 1000 }, AV_NOPTS_VALUE);
    delta_sequence("audio0", (AVRational){ 1, 48000 }, (AVRational){ 1, 48000 },
                   (AVRational){ 1, 1000 }, 0);
    delta_sequence("same", (AVRational){ 1, 1000 }, (AVRational){ 1, 1000 },
                   (AVRational){ 1, 1000 }, AV_NOPTS_VALUE);
    delta_sequence("coarse", (AVRational){ 1, 100 }, (AVRational){ 1, 1000 },
                   (AVRational){ 1, 1000 }, AV_NOPTS_VALUE);
    delta_sequence("video", (AVRational){ 1001, 30000 }, (AVRational){ 1, 90000 },
                   (AVRational){ 1, 90000 }, AV_NOPTS_VALUE);
}

/* Solve one model whose covariance comes from deterministic samples, and print
 * the coefficients and residual variances as bit patterns. */
static void lls_case(const char *name, int count, double threshold,
                     int min_order, int samples)
{
    LLSModel model;
    memset(&model, 0, sizeof(model));
    model.indep_count = count;

    for (int s = 0; s < samples; s++) {
        double var[MAX_VARS + 1];
        for (int i = 0; i <= count; i++)
            var[i] = (double)((s * 37 + i * 13 + 7) % 29) * 0.125 - 1.5;
        for (int i = 0; i <= count; i++)
            for (int j = i; j <= count; j++)
                model.covariance[i][j] += var[i] * var[j];
    }

    avpriv_solve_lls(&model, threshold, (unsigned short)min_order);

    printf("lls %s %d %d %d %016" PRIx64, name, count, min_order, samples,
           bits_of(threshold));
    for (int j = 0; j < count; j++)
        for (int i = 0; i <= j; i++)
            print_f64(model.coeff[j][i]);
    for (int j = 0; j < count; j++)
        print_f64(model.variance[j]);
    printf("\n");
}

static void print_avstring(const char *s)
{
    if (!s || !*s) {
        printf("-");
        return;
    }
    print_hex((const uint8_t *)s, (int)strlen(s));
}

static void print_nullable(const char *s)
{
    if (!s) {
        printf("n");
        return;
    }
    print_avstring(s);
}

static void print_hex_or_dash(const uint8_t *data, int size)
{
    if (size <= 0) {
        printf("-");
        return;
    }
    print_hex(data, size);
}

/* avstring.h: prefixes, searches, copies, tokenizing and path helpers. */
static void avstring_records(void)
{
    static const char *const prefix_cases[][2] = {
        { "foobar", "foo" }, { "foobar", "bar" }, { "foobar", "" },
        { "foo", "foobar" }, { "FooBar", "foo" }, { "", "abc" },
        { "foobar", "FOO" },
    };
    static const char *const search_cases[][2] = {
        { "FooBar", "bar" }, { "FooBar", "" }, { "abcabc", "cab" },
        { "abc", "abcd" }, { "", "a" }, { "aaaa", "aa" },
    };
    static const struct { const char *haystack, *needle; int length; } nstr_cases[] = {
        { "abcabc", "cab", 5 }, { "abcabc", "cab", 4 },
        { "abcabc", "", 0 },  { "abcabc", "abc", 3 },
        { "abcabc", "abc", 2 }, { "abc", "b", 3 },
    };
    static const char *const copy_srcs[] = { "hello", "", "abcdefghij" };
    static const int copy_sizes[] = { 0, 1, 2, 5, 8, 16 };
    static const char *const cat_dsts[] = { "", "ab", "abcdefg" };
    static const char *const cat_srcs[] = { "", "cd", "hijklmn" };
    static const int cat_sizes[] = { 0, 1, 2, 4, 8, 16, 5 };
    static const int catf_sizes[] = { 4, 8, 16 };
    static const struct { const char *s; int length; } nlen_cases[] = {
        { "abc", 8 }, { "abc", 2 }, { "", 0 }, { "abcdef", 4 }, { "", 3 },
    };
    static const char *const token_cases[] = {
        "  a\\ b'c d'  ,rest", "   '  '  ,", "\\  x", "plain",
        "unterminated'quote", "", ",", "a\\", "'a b'c", "  \\ ,x",
    };
    static const char *const case_pairs[][2] = {
        { "abc", "ABC" }, { "abc", "abd" }, { "", "a" }, { "a", "" },
        { "aBc", "AbC" }, { "abc", "abcd" }, { "ABC", "abc" },
    };
    static const int ncase_ns[] = { 0, 1, 2, 3, 5 };
    static const struct { const char *s, *from, *to; } replace_cases[] = {
        { "aBcabc", "AB", "x" }, { "aBcabc", "BC", "xy" },
        { "abc", "b", "" }, { "abc", "", "x" }, { "", "a", "b" },
        { "aaaa", "aa", "b" },
    };
    static const char *const path_cases[] = {
        "a/b/c", "a\\b\\c", "C:file", "C:\\dir\\", "plain", "", "/",
        "\\", "C:",
    };
    static const struct { const char *name, *names; } name_cases[] = {
        { "H264", "MPEG4,H264" }, { "h264", "MPEG4,h264" },
        { "anything", "ALL" }, { "anything", "ALLX" },
        { "anything", "-ALL" }, { "H264", "-H264,H264" },
        { "", "MPEG4" }, { "", "," }, { "H264", "-H264,ALL" },
        { "H265", "-H264,ALL" }, { "H264", "MPEG4,HEVC" },
        { "H264", "" }, { "h264", "mpeg4,H264,hevc" },
        { "h264", "h263,h264" },
        { "a,b", "a,b" }, { "b,c", "a,b,c" },
        { "a,b", "a,bc" }, { "a,b", "-a,b" },
        { "a", "ab" },
    };
    static const struct { const char *path, *component; } append_cases[] = {
        { "a", "b" }, { "a/", "b" }, { "a", "/b" }, { "a/", "/b" },
        { "", "b" }, { "a", "" }, { NULL, "b" }, { "a", NULL },
    };
    static const struct { const char *src, *special; int mode, flags; } escape_cases[] = {
        { "a b", NULL, AV_ESCAPE_MODE_BACKSLASH, 0 },
        { "a b", NULL, AV_ESCAPE_MODE_BACKSLASH, AV_ESCAPE_FLAG_WHITESPACE },
        { " a ", NULL, AV_ESCAPE_MODE_BACKSLASH, 0 },
        { " a ", NULL, AV_ESCAPE_MODE_BACKSLASH, AV_ESCAPE_FLAG_STRICT },
        { "x,y", ",", AV_ESCAPE_MODE_BACKSLASH, 0 },
        { "x,y", ",", AV_ESCAPE_MODE_BACKSLASH, AV_ESCAPE_FLAG_STRICT },
        { "it's", NULL, AV_ESCAPE_MODE_BACKSLASH, 0 },
        { "it's", NULL, AV_ESCAPE_MODE_QUOTE, 0 },
        { "a\nb", NULL, AV_ESCAPE_MODE_BACKSLASH, 0 },
        { "", NULL, AV_ESCAPE_MODE_BACKSLASH, 0 },
        { "x", NULL, AV_ESCAPE_MODE_AUTO, 0 },
        { "x", NULL, 99, 0 },
        { "<a&b>", NULL, AV_ESCAPE_MODE_XML, 0 },
        { "\"'", NULL, AV_ESCAPE_MODE_XML, 0 },
        { "\"'", NULL, AV_ESCAPE_MODE_XML,
          AV_ESCAPE_FLAG_XML_SINGLE_QUOTES | AV_ESCAPE_FLAG_XML_DOUBLE_QUOTES },
        { "a'b c", "b", AV_ESCAPE_MODE_BACKSLASH, 0 },
    };
    static const struct { const char *s; int length; unsigned flags; } utf8_cases[] = {
        { "\xc3\xa9x", 3, 0 },
        { "plain", 5, 0 },
        { "\x80x", 2, 0 },
        { "\xc3", 1, 0 },
        { "\xc0\xaf", 2, 0 },
        { "\xed\xa0\x80", 3, 0 },
        { "\xed\xa0\x80", 3, AV_UTF8_FLAG_ACCEPT_SURROGATES },
        { "\xef\xbf\xbf", 3, 0 },
        { "\x01", 1, 0 },
        { "\x01", 1, AV_UTF8_FLAG_EXCLUDE_XML_INVALID_CONTROL_CODES },
        { "\xf4\x90\x80\x80", 4, 0 },
        { "\xf4\x90\x80\x80", 4, AV_UTF8_FLAG_ACCEPT_ALL },
        { "", 0, 0 },
        { "\xfe", 1, 0 },
        { "\xe2\x82", 2, 0 },
    };
    static const struct { const char *name, *list; char separator; } list_cases[] = {
        { "a", "a|b|c", '|' }, { "b", "a|b|c", '|' },
        { "d", "a|b|c", '|' }, { "a", "", '|' },
        { "aa", "aa,bb", ',' }, { "a", "aa,bb", ',' },
        { "bc", "ab,bc,cd", ',' }, { "x", "x", ',' },
        { "", "a", '|' }, { "", "", '|' }, { "a", "a,", ',' },
        { "a,", "a", ',' }, { "abc", "ab|abc", '|' },
    };
    static const int char_values[] = {
        0, 1, '0', '9', 'a', 'F', 'g', ' ', '\n', 127, 128,
    };

    for (unsigned i = 0; i < sizeof(prefix_cases) / sizeof(*prefix_cases); i++) {
        const char *rest = NULL;
        int ok = av_strstart(prefix_cases[i][0], prefix_cases[i][1], &rest);
        printf("strstart ");
        print_avstring(prefix_cases[i][0]);
        printf(" ");
        print_avstring(prefix_cases[i][1]);
        printf(" %d ", !!ok);
        print_avstring(rest);
        printf("\n");

        rest = NULL;
        ok = av_stristart(prefix_cases[i][0], prefix_cases[i][1], &rest);
        printf("stristart ");
        print_avstring(prefix_cases[i][0]);
        printf(" ");
        print_avstring(prefix_cases[i][1]);
        printf(" %d ", !!ok);
        print_avstring(rest);
        printf("\n");
    }

    for (unsigned i = 0; i < sizeof(search_cases) / sizeof(*search_cases); i++) {
        const char *match = av_stristr(search_cases[i][0], search_cases[i][1]);
        printf("stristr ");
        print_avstring(search_cases[i][0]);
        printf(" ");
        print_avstring(search_cases[i][1]);
        printf(" %d\n", match ? (int)(match - search_cases[i][0]) : -1);
    }

    for (unsigned i = 0; i < sizeof(nstr_cases) / sizeof(*nstr_cases); i++) {
        const char *match = av_strnstr(nstr_cases[i].haystack, nstr_cases[i].needle,
                                       (size_t)nstr_cases[i].length);
        printf("strnstr ");
        print_avstring(nstr_cases[i].haystack);
        printf(" ");
        print_avstring(nstr_cases[i].needle);
        printf(" %d %d\n", nstr_cases[i].length,
               match ? (int)(match - nstr_cases[i].haystack) : -1);
    }

    for (unsigned i = 0; i < sizeof(copy_srcs) / sizeof(*copy_srcs); i++) {
        for (unsigned j = 0; j < sizeof(copy_sizes) / sizeof(*copy_sizes); j++) {
            char buf[16];
            memset(buf, 0xAA, sizeof(buf));
            size_t ret = av_strlcpy(buf, copy_srcs[i], (size_t)copy_sizes[j]);
            printf("strlcpy ");
            print_avstring(copy_srcs[i]);
            printf(" %d ", copy_sizes[j]);
            print_hex_or_dash((const uint8_t *)buf, copy_sizes[j]);
            printf(" %d\n", (int)ret);
        }
    }

    for (unsigned i = 0; i < sizeof(cat_dsts) / sizeof(*cat_dsts); i++) {
        for (unsigned j = 0; j < sizeof(cat_srcs) / sizeof(*cat_srcs); j++) {
            for (unsigned k = 0; k < sizeof(cat_sizes) / sizeof(*cat_sizes); k++) {
                /* The size is the destination buffer size; a NUL-terminated
                   string cannot occupy more bytes than that. */
                if (cat_sizes[k] < (int)strlen(cat_dsts[i]) + 1 && cat_dsts[i][0])
                    continue;
                char buf[16];
                memset(buf, 0xAA, sizeof(buf));
                strcpy(buf, cat_dsts[i]);
                size_t ret = av_strlcat(buf, cat_srcs[j], (size_t)cat_sizes[k]);
                printf("strlcat ");
                print_avstring(cat_dsts[i]);
                printf(" ");
                print_avstring(cat_srcs[j]);
                printf(" %d ", cat_sizes[k]);
                print_hex_or_dash((const uint8_t *)buf, cat_sizes[k]);
                printf(" %d\n", (int)ret);
            }
        }
    }

    for (unsigned i = 0; i < sizeof(catf_sizes) / sizeof(*catf_sizes); i++) {
        char buf[16];
        memset(buf, 0xAA, sizeof(buf));
        strcpy(buf, "ab");
        size_t ret = av_strlcatf(buf, (size_t)catf_sizes[i], "%s:%d", "c", -7);
        printf("strlcatf %d ", catf_sizes[i]);
        print_hex((const uint8_t *)buf, catf_sizes[i]);
        printf(" %d\n", (int)ret);
    }

    {
        char *formatted = av_asprintf("%s:%d", "xy", 42);
        printf("asprintf ");
        print_avstring(formatted);
        printf("\n");
        av_free(formatted);
    }

    for (unsigned i = 0; i < sizeof(nlen_cases) / sizeof(*nlen_cases); i++) {
        printf("strnlen ");
        print_avstring(nlen_cases[i].s);
        printf(" %d %d\n", nlen_cases[i].length,
               (int)av_strnlen(nlen_cases[i].s, (size_t)nlen_cases[i].length));
    }

    for (unsigned i = 0; i < sizeof(token_cases) / sizeof(*token_cases); i++) {
        const char *buf = token_cases[i];
        char *token = av_get_token(&buf, ",");
        printf("token ");
        print_avstring(token_cases[i]);
        printf(" ");
        print_avstring(token);
        printf(" ");
        print_avstring(buf);
        printf("\n");
        av_free(token);
    }

    {
        char buf[] = ",,a,bc,,d,";
        char *save = NULL;
        printf("strtok ");
        print_hex((const uint8_t *)buf, (int)sizeof(buf) - 1);
        printf(" ");
        for (char *token = av_strtok(buf, ",", &save); token;
             token = av_strtok(NULL, ",", &save)) {
            printf(" ");
            print_avstring(token);
        }
        printf(" ");
        print_hex((const uint8_t *)buf, (int)sizeof(buf) - 1);
        printf("\n");
    }

    for (unsigned i = 0; i < sizeof(case_pairs) / sizeof(*case_pairs); i++) {
        printf("casecmp ");
        print_avstring(case_pairs[i][0]);
        printf(" ");
        print_avstring(case_pairs[i][1]);
        printf(" %d\n", av_strcasecmp(case_pairs[i][0], case_pairs[i][1]));
        for (unsigned n = 0; n < sizeof(ncase_ns) / sizeof(*ncase_ns); n++) {
            printf("ncasecmp ");
            print_avstring(case_pairs[i][0]);
            printf(" ");
            print_avstring(case_pairs[i][1]);
            printf(" %d %d\n", ncase_ns[n],
                   av_strncasecmp(case_pairs[i][0], case_pairs[i][1],
                                  (size_t)ncase_ns[n]));
        }
    }

    for (unsigned i = 0; i < sizeof(replace_cases) / sizeof(*replace_cases); i++) {
        char *replaced = av_strireplace(replace_cases[i].s, replace_cases[i].from,
                                       replace_cases[i].to);
        printf("strireplace ");
        print_avstring(replace_cases[i].s);
        printf(" ");
        print_avstring(replace_cases[i].from);
        printf(" ");
        print_avstring(replace_cases[i].to);
        printf(" ");
        print_avstring(replaced);
        printf("\n");
        av_free(replaced);
    }

    for (unsigned i = 0; i < sizeof(path_cases) / sizeof(*path_cases); i++) {
        printf("basename ");
        print_avstring(path_cases[i]);
        printf(" ");
        print_avstring(av_basename(path_cases[i]));
        printf("\n");
    }
    for (unsigned i = 0; i < sizeof(path_cases) / sizeof(*path_cases); i++) {
        char buf[64];
        strcpy(buf, path_cases[i]);
        printf("dirname ");
        print_avstring(path_cases[i]);
        printf(" ");
        print_avstring(av_dirname(buf));
        printf("\n");
    }

    for (unsigned i = 0; i < sizeof(name_cases) / sizeof(*name_cases); i++) {
        printf("match_name ");
        print_avstring(name_cases[i].name);
        printf(" ");
        print_avstring(name_cases[i].names);
        printf(" %d\n", !!av_match_name(name_cases[i].name, name_cases[i].names));
    }

    for (unsigned i = 0; i < sizeof(append_cases) / sizeof(*append_cases); i++) {
        char *joined = av_append_path_component(append_cases[i].path,
                                                append_cases[i].component);
        printf("append_path ");
        print_nullable(append_cases[i].path);
        printf(" ");
        print_nullable(append_cases[i].component);
        printf(" ");
        print_nullable(joined);
        printf("\n");
        av_free(joined);
    }

    for (unsigned i = 0; i < sizeof(escape_cases) / sizeof(*escape_cases); i++) {
        char *escaped = NULL;
        int ret = av_escape(&escaped, escape_cases[i].src, escape_cases[i].special,
                            escape_cases[i].mode, escape_cases[i].flags);
        printf("escape ");
        print_avstring(escape_cases[i].src);
        printf(" ");
        if (escape_cases[i].special)
            print_avstring(escape_cases[i].special);
        else
            printf("-");
        printf(" %d %d ", escape_cases[i].mode, escape_cases[i].flags);
        print_avstring(escaped);
        printf(" %d\n", ret);
        av_free(escaped);
    }

    for (unsigned i = 0; i < sizeof(utf8_cases) / sizeof(*utf8_cases); i++) {
        const uint8_t *start = (const uint8_t *)utf8_cases[i].s;
        const uint8_t *p = start;
        int32_t codepoint = -12345;
        int ret = av_utf8_decode(&codepoint, &p, start + utf8_cases[i].length,
                                 utf8_cases[i].flags);
        printf("utf8_decode ");
        print_hex_or_dash(start, utf8_cases[i].length);
        printf(" %u %d %d %d\n", utf8_cases[i].flags, ret, (int)codepoint,
               (int)(p - start));
    }

    for (unsigned i = 0; i < sizeof(list_cases) / sizeof(*list_cases); i++) {
        printf("match_list ");
        print_avstring(list_cases[i].name);
        printf(" ");
        print_avstring(list_cases[i].list);
        printf(" %c %d\n", list_cases[i].separator,
               !!av_match_list(list_cases[i].name, list_cases[i].list,
                               list_cases[i].separator));
    }

    for (unsigned i = 0; i < sizeof(char_values) / sizeof(*char_values); i++) {
        int c = char_values[i];
        printf("char %d %d %d %d %d %d %d\n", c, !!av_isdigit(c),
               !!av_isgraph(c), !!av_isspace(c), av_toupper(c), av_tolower(c),
               !!av_isxdigit(c));
    }
}

/* bprint.h: growth, truncation, count-only mode, escaping and strftime. */
static void bprint_records(void)
{
    static const struct { unsigned size_init, size_max; } init_cases[] = {
        { 0, 0 }, { 0, 1 }, { 0, UINT_MAX }, { 0, 8 }, { 0, 100 },
        { 2000, 1 }, { 2000, 4000 }, { 4000, 1000 },
    };
    for (unsigned i = 0; i < sizeof(init_cases) / sizeof(*init_cases); i++) {
        AVBPrint b;
        av_bprint_init(&b, init_cases[i].size_init, init_cases[i].size_max);
        printf("bprint_init %u %u %u %u %u %d\n",
               init_cases[i].size_init, init_cases[i].size_max,
               b.len, b.size, b.size_max, !!av_bprint_is_complete(&b));
        av_bprint_finalize(&b, NULL);
    }

    static const struct { unsigned size_max; const char *data; } append_cases[] = {
        { 8, "abcdefghijklmnopqrst" },
        { 100, "abcdefghij" },
        { UINT_MAX, "abcdefghijklmnopqrst" },
        { 2000, "abcdefghij" },
    };
    for (unsigned i = 0; i < sizeof(append_cases) / sizeof(*append_cases); i++) {
        AVBPrint b;
        char *out = NULL;
        unsigned len = (unsigned)strlen(append_cases[i].data);
        av_bprint_init(&b, 0, append_cases[i].size_max);
        av_bprint_append_data(&b, append_cases[i].data, len);
        printf("bprint_append %u ", append_cases[i].size_max);
        print_hex((const uint8_t *)append_cases[i].data, (int)len);
        printf(" %u %u %d ", b.len, b.size, !!av_bprint_is_complete(&b));
        av_bprint_finalize(&b, &out);
        print_avstring(out);
        printf(" %zu\n", out ? strlen(out) : 0);
        av_free(out);
    }

    static const struct { unsigned size_max; unsigned char c; unsigned n; } char_cases[] = {
        { UINT_MAX, '-', 3 }, { 8, 'x', 20 }, { 16, 'z', 16 },
    };
    for (unsigned i = 0; i < sizeof(char_cases) / sizeof(*char_cases); i++) {
        AVBPrint b;
        char *out = NULL;
        av_bprint_init(&b, 0, char_cases[i].size_max);
        av_bprint_chars(&b, (char)char_cases[i].c, char_cases[i].n);
        printf("bprint_chars %u %02x %u %u %u %d ",
               char_cases[i].size_max, char_cases[i].c, char_cases[i].n,
               b.len, b.size, !!av_bprint_is_complete(&b));
        av_bprint_finalize(&b, &out);
        print_avstring(out);
        printf(" %zu\n", out ? strlen(out) : 0);
        av_free(out);
    }

    static const struct { unsigned size_max; const char *text; int value; } printf_cases[] = {
        { UINT_MAX, "xy", 42 }, { 8, "abcdefgh", 123456 }, { 0, "count", 7 },
    };
    for (unsigned i = 0; i < sizeof(printf_cases) / sizeof(*printf_cases); i++) {
        AVBPrint b;
        char *out = NULL;
        av_bprint_init(&b, 0, printf_cases[i].size_max);
        av_bprintf(&b, "%s|%d", printf_cases[i].text, printf_cases[i].value);
        printf("bprint_printf %u ", printf_cases[i].size_max);
        print_hex((const uint8_t *)printf_cases[i].text,
                  (int)strlen(printf_cases[i].text));
        printf(" %d %u %u %d ", printf_cases[i].value, b.len, b.size,
               !!av_bprint_is_complete(&b));
        if (printf_cases[i].size_max)
            av_bprint_finalize(&b, &out);
        print_avstring(out);
        printf(" %zu\n", out ? strlen(out) : 0);
        av_free(out);
    }

    {
        /* A 2000-byte limit equal to the data length: the terminator takes the
         * last slot, so the string loses its final byte. */
        uint8_t big[2000];
        AVBPrint b;
        char *out = NULL;
        memset(big, 'x', sizeof(big));
        av_bprint_init(&b, 0, 2000);
        av_bprint_append_data(&b, (const char *)big, sizeof(big));
        printf("bprint_exact %u %u %d ", b.len, b.size,
               !!av_bprint_is_complete(&b));
        av_bprint_finalize(&b, &out);
        printf("%zu\n", out ? strlen(out) : 0);
        av_free(out);
    }

    static const struct { unsigned size_max, request; } get_cases[] = {
        { 8, 100 }, { 4000, 2000 }, { UINT_MAX, 100 }, { 0, 5 },
    };
    for (unsigned i = 0; i < sizeof(get_cases) / sizeof(*get_cases); i++) {
        AVBPrint b;
        unsigned char *mem = NULL;
        unsigned actual = 0;
        av_bprint_init(&b, 0, get_cases[i].size_max);
        av_bprint_get_buffer(&b, get_cases[i].request, &mem, &actual);
        printf("bprint_get %u %u %u %u %u %d %d\n",
               get_cases[i].size_max, get_cases[i].request, actual,
               b.size, b.len, !!av_bprint_is_complete(&b), mem != NULL);
        av_bprint_finalize(&b, NULL);
    }

    static const struct { unsigned size_max; const char *data; } clear_cases[] = {
        { UINT_MAX, "abcdef" }, { 8, "abcdefghij" }, { 0, "abc" },
    };
    for (unsigned i = 0; i < sizeof(clear_cases) / sizeof(*clear_cases); i++) {
        AVBPrint b;
        char *out = NULL;
        av_bprint_init(&b, 0, clear_cases[i].size_max);
        av_bprint_append_data(&b, clear_cases[i].data,
                              (unsigned)strlen(clear_cases[i].data));
        av_bprint_clear(&b);
        printf("bprint_clear %u %u %u %d ", clear_cases[i].size_max, b.len,
               b.size, !!av_bprint_is_complete(&b));
        if (clear_cases[i].size_max)
            av_bprint_finalize(&b, &out);
        print_avstring(out);
        printf(" %zu\n", out ? strlen(out) : 0);
        av_free(out);
    }

    static const struct { int mode, flags; const char *special, *src; unsigned size_max; } escape_cases[] = {
        { AV_ESCAPE_MODE_BACKSLASH, 0, NULL, "a b'c", UINT_MAX },
        { AV_ESCAPE_MODE_QUOTE, 0, NULL, "a'b", 8 },
        { AV_ESCAPE_MODE_XML, AV_ESCAPE_FLAG_XML_SINGLE_QUOTES, "'", "a'b", 8 },
        { AV_ESCAPE_MODE_BACKSLASH, AV_ESCAPE_FLAG_WHITESPACE, " ,", "a b,c", 8 },
    };
    for (unsigned i = 0; i < sizeof(escape_cases) / sizeof(*escape_cases); i++) {
        AVBPrint b;
        char *out = NULL;
        av_bprint_init(&b, 1, escape_cases[i].size_max);
        av_bprint_escape(&b, escape_cases[i].src, escape_cases[i].special,
                         escape_cases[i].mode, escape_cases[i].flags);
        printf("bprint_escape %u %d %d ", escape_cases[i].size_max,
               escape_cases[i].mode, escape_cases[i].flags);
        if (escape_cases[i].special)
            print_hex((const uint8_t *)escape_cases[i].special,
                      (int)strlen(escape_cases[i].special));
        else
            printf("-");
        printf(" ");
        print_hex((const uint8_t *)escape_cases[i].src,
                  (int)strlen(escape_cases[i].src));
        printf(" %u %u %d ", b.len, b.size, !!av_bprint_is_complete(&b));
        av_bprint_finalize(&b, &out);
        print_avstring(out);
        printf(" %zu\n", out ? strlen(out) : 0);
        av_free(out);
    }

    static const char *const fmts[] = { "%Y-%m-%d %H:%M:%S", "%H:%M", "%Y" };
    for (unsigned i = 0; i < sizeof(fmts) / sizeof(*fmts); i++) {
        AVBPrint b;
        char *out = NULL;
        struct tm tm = { 0 };
        tm.tm_year = 124;
        tm.tm_mon = 1;
        tm.tm_mday = 29;
        tm.tm_hour = 13;
        tm.tm_min = 45;
        tm.tm_sec = 6;
        av_bprint_init(&b, 0, UINT_MAX);
        av_bprint_strftime(&b, fmts[i], &tm);
        printf("bprint_strftime ");
        print_hex((const uint8_t *)fmts[i], (int)strlen(fmts[i]));
        printf(" %u %u %d ", b.len, b.size, !!av_bprint_is_complete(&b));
        av_bprint_finalize(&b, &out);
        print_avstring(out);
        printf(" %zu\n", out ? strlen(out) : 0);
        av_free(out);
    }

    {
        /* Bounded: strftime fails, growth is impossible, so the local 1 KiB
         * fallback formats the text and the append truncates it. */
        AVBPrint b;
        char *out = NULL;
        struct tm tm = { 0 };
        tm.tm_year = 124;
        tm.tm_mon = 0;
        tm.tm_mday = 2;
        av_bprint_init(&b, 1, 8);
        av_bprint_strftime(&b, "%Y-%m-%d", &tm);
        printf("bprint_strftime_bounded %u %u %d ", b.len, b.size,
               !!av_bprint_is_complete(&b));
        av_bprint_finalize(&b, &out);
        print_avstring(out);
        printf(" %zu\n", out ? strlen(out) : 0);
        av_free(out);
    }

    {
        /* 300 "%Y" specifiers expand past the local 1 KiB buffer, so the
         * truncation-marker path runs. */
        char fmt[601];
        AVBPrint b;
        char *out = NULL;
        struct tm tm = { 0 };
        for (int i = 0; i < 300; i++)
            memcpy(fmt + 2 * i, "%Y", 2);
        fmt[600] = 0;
        tm.tm_year = 124;
        av_bprint_init(&b, 1, 8);
        av_bprint_strftime(&b, fmt, &tm);
        printf("bprint_strftime_marker %u %u %d ", b.len, b.size,
               !!av_bprint_is_complete(&b));
        av_bprint_finalize(&b, &out);
        print_avstring(out);
        printf(" %zu\n", out ? strlen(out) : 0);
        av_free(out);
    }

    {
        AVBPrint b;
        av_bprint_init(&b, 0, 0);
        av_bprint_chars(&b, 'x', 0xFFFFFFF0u);
        unsigned first = b.len;
        av_bprint_chars(&b, 'x', 0x20);
        printf("bprint_grow %u %u %u %d\n", first, b.len, b.size,
               !!av_bprint_is_complete(&b));
        av_bprint_finalize(&b, NULL);
    }
}

/* Dictionary scenarios: the final entry order, lookup results and serialized
 * strings for each flag combination. */
static void dict_pairs(const AVDictionary *d)
{
    const AVDictionaryEntry *entry = NULL;
    while ((entry = av_dict_iterate(d, entry))) {
        printf(" ");
        print_avstring(entry->key);
        printf(" ");
        print_avstring(entry->value);
    }
}

static void dict_record(const char *name, int ret, const AVDictionary *d)
{
    printf("dict %s %d %d", name, ret, av_dict_count(d));
    dict_pairs(d);
    printf("\n");
}

static void dict_get_record(const char *name, const AVDictionary *d,
                            const char *key, int flags)
{
    const AVDictionaryEntry *entry = NULL;
    printf("dict_get %s", name);
    while ((entry = av_dict_get(d, key, entry, flags))) {
        printf(" ");
        print_avstring(entry->key);
        printf(" ");
        print_avstring(entry->value);
    }
    printf("\n");
}

static void dict_string_record(const char *name, int ret, const char *out)
{
    printf("dict_string %s %d ", name, ret);
    print_nullable(out);
    printf("\n");
}

static void dict_records(void)
{
    {
        AVDictionary *d = NULL;
        int ret = av_dict_set(&d, "a", "1", 0);
        ret = av_dict_set(&d, "b", "2", 0);
        ret = av_dict_set(&d, "c", "3", 0);
        ret = av_dict_set(&d, "b", "9", 0);
        dict_record("order", ret, d);
        av_dict_free(&d);
    }
    {
        AVDictionary *d = NULL;
        int ret = av_dict_set(&d, "a", "1", 0);
        ret = av_dict_set(&d, "b", "2", 0);
        ret = av_dict_set(&d, "a", "3", AV_DICT_APPEND);
        dict_record("append", ret, d);
        av_dict_free(&d);
    }
    {
        AVDictionary *d = NULL;
        int ret = av_dict_set(&d, "a", "1", 0);
        ret = av_dict_set(&d, "a", "2", AV_DICT_DONT_OVERWRITE);
        dict_record("overwrite", ret, d);
        ret = av_dict_set(&d, "a", NULL, AV_DICT_DONT_OVERWRITE);
        dict_record("overwrite_delete", ret, d);
        av_dict_free(&d);
    }
    {
        AVDictionary *d = NULL;
        int ret = av_dict_set(&d, "a", "1", 0);
        ret = av_dict_set(&d, "a", "2", AV_DICT_MULTIKEY);
        ret = av_dict_set(&d, "a", "2", AV_DICT_MULTIKEY | AV_DICT_DEDUP);
        ret = av_dict_set(&d, "a", "3", AV_DICT_MULTIKEY | AV_DICT_DEDUP);
        dict_record("multi", ret, d);
        ret = av_dict_set(&d, "a", NULL, AV_DICT_MULTIKEY);
        dict_record("multi_delete", ret, d);
        av_dict_free(&d);
    }
    {
        AVDictionary *d = NULL;
        int ret = av_dict_set(&d, "a", "1", 0);
        ret = av_dict_set(&d, "b", "2", 0);
        ret = av_dict_set(&d, "c", "3", 0);
        ret = av_dict_set(&d, "b", NULL, 0);
        dict_record("delete", ret, d);
        ret = av_dict_set(&d, "a", NULL, 0);
        ret = av_dict_set(&d, "c", NULL, 0);
        dict_record("delete_all", ret, d);
        av_dict_free(&d);
    }
    {
        AVDictionary *d = NULL;
        int ret = av_dict_set(&d, "", "v", 0);
        dict_record("empty_key", ret, d);
        dict_get_record("empty_key_get", d, "", 0);
        av_dict_free(&d);
    }
    {
        AVDictionary *d = NULL;
        int ret = av_dict_set_int(&d, "x", -42, 0);
        dict_record("set_int", ret, d);
        av_dict_free(&d);
    }
    {
        AVDictionary *d = NULL;
        av_dict_set(&d, "Foo", "1", 0);
        av_dict_set(&d, "foo:bar", "2", 0);
        av_dict_set(&d, "FOO2", "3", 0);
        dict_record("lookup_dict", 0, d);
        dict_get_record("lookup_plain", d, "foo", 0);
        dict_get_record("lookup_case", d, "FOO", AV_DICT_MATCH_CASE);
        dict_get_record("lookup_suffix", d, "foo:", AV_DICT_IGNORE_SUFFIX);
        dict_get_record("lookup_suffix_all", d, "", AV_DICT_IGNORE_SUFFIX);
        dict_get_record("lookup_suffix_case", d, "FOO", AV_DICT_IGNORE_SUFFIX);
        av_dict_free(&d);
    }
    {
        AVDictionary *d = NULL;
        int ret = av_dict_parse_string(&d, "a=1,b=2,c=3", "=", ",", 0);
        dict_record("parse_ok", ret, d);
        av_dict_free(&d);
    }
    {
        AVDictionary *d = NULL;
        int ret = av_dict_parse_string(&d, "a\\,b=c\\,d,x=' y '", "=", ",", 0);
        dict_record("parse_escaped", ret, d);
        av_dict_free(&d);
    }
    {
        AVDictionary *d = NULL;
        int ret = av_dict_parse_string(&d, "a=1,b", "=", ",", 0);
        dict_record("parse_partial", ret, d);
        av_dict_free(&d);
    }
    {
        AVDictionary *d = NULL;
        char *out = NULL;
        av_dict_set(&d, "a", "1", 0);
        av_dict_set(&d, "b", "2", 0);
        int ret = av_dict_get_string(d, &out, ':', ',');
        dict_string_record("string_basic", ret, out);
        av_free(out);
        av_dict_free(&d);
    }
    {
        AVDictionary *d = NULL;
        char *out = NULL;
        av_dict_set(&d, "a,b", "c:d", 0);
        av_dict_set(&d, "e\\f", " g ", 0);
        int ret = av_dict_get_string(d, &out, ':', ',');
        dict_string_record("string_escape", ret, out);
        av_free(out);
        av_dict_free(&d);
    }
    {
        AVDictionary *d = NULL;
        char *out = NULL;
        int ret = av_dict_get_string(d, &out, ':', ':');
        dict_string_record("string_same_sep", ret, out);
        ret = av_dict_get_string(d, &out, '\\', ',');
        dict_string_record("string_backslash", ret, out);
        ret = av_dict_get_string(d, &out, 0, ',');
        dict_string_record("string_nul", ret, out);
        av_free(out);
        av_dict_free(&d);
    }
    {
        AVDictionary *d = NULL;
        char *out = NULL;
        int ret = av_dict_get_string(d, &out, ':', ',');
        dict_string_record("string_empty", ret, out);
        av_free(out);
        av_dict_free(&d);
    }
    {
        AVDictionary *d = NULL;
        char *out = NULL;
        av_dict_set(&d, "", "", 0);
        int ret = av_dict_get_string(d, &out, ':', ',');
        dict_string_record("string_empty_pair", ret, out);
        av_free(out);
        av_dict_free(&d);
    }
    {
        AVDictionary *src = NULL, *dst = NULL;
        av_dict_set(&src, "a", "1", 0);
        av_dict_set(&src, "b", "2", 0);
        int ret = av_dict_copy(&dst, src, 0);
        dict_record("copy_plain", ret, dst);
        av_dict_free(&src);
        av_dict_free(&dst);
    }
    {
        AVDictionary *src = NULL, *dst = NULL;
        av_dict_set(&src, "A", "1", AV_DICT_MATCH_CASE);
        av_dict_set(&src, "a", "2", AV_DICT_MATCH_CASE);
        dict_record("copy_source", 0, src);
        int ret = av_dict_copy(&dst, src, 0);
        dict_record("copy_case_dupes", ret, dst);
        av_dict_free(&src);
        av_dict_free(&dst);
    }
    {
        AVDictionary *src = NULL, *dst = NULL;
        av_dict_set(&src, "a:b", "2", 0);
        av_dict_set(&src, "a", "1", 0);
        int ret = av_dict_copy(&dst, src, AV_DICT_IGNORE_SUFFIX);
        dict_record("copy_ignore_suffix", ret, dst);
        av_dict_free(&src);
        av_dict_free(&dst);
    }
}

static double eval_dummy1(void *opaque, double a)
{
    (void)opaque;
    return a;
}

static double eval_dummy2(void *opaque, double a, double b)
{
    (void)opaque;
    return a + b;
}

static void eval_record(const char *expression)
{
    AVExpr *e = NULL;
    int ret = av_expr_parse(&e, expression, NULL, NULL, NULL, NULL, NULL, 0, NULL);
    printf("expr ");
    print_hex((const uint8_t *)expression, (int)strlen(expression));
    printf(" %d", ret);
    if (ret >= 0) {
        double value = av_expr_eval(e, NULL, NULL);
        printf(" %016" PRIx64, bits_of(value));
    } else {
        printf(" -");
    }
    printf("\n");
    av_expr_free(e);
}

/* Expression parsing and evaluation, av_strtod postfixes, counting and the
 * stateful PRNG. */
static void eval_records(void)
{
    static const char *const expressions[] = {
        "1+2*3", "(1+2)*3", "2^3^2", "-2^2", "1--2", "7/2", "1/0",
        "1;2;3", "2^0.5", "PI", "E", "PHI", "QP2LAMBDA",
        "sqrt(9)", "sin(PI/2)", "cos(0)", "tan(0)", "atan(1)",
        "asin(1)", "acos(1)", "exp(1)", "log(E)", "abs(-3)",
        "sinh(1)", "cosh(1)", "tanh(1)", "floor(1.9)", "ceil(1.1)",
        "trunc(-1.9)", "round(1.5)", "round(-1.5)", "sgn(-4)",
        "not(0)", "not(2)", "isnan(0/0)", "isinf(1/0)",
        "mod(7,3)", "mod(-7,3)", "mod(1,0)", "max(2,3)", "min(2,3)",
        "eq(2,2)", "gt(2,1)", "gte(2,2)", "lt(2,1)", "lte(2,2)",
        "hypot(3,4)", "gcd(12,18)", "gcd(-12,18)", "pow(2,10)",
        "bitand(6,3)", "bitor(6,3)", "atan2(1,1)",
        "if(1,10,20)", "if(0,10,20)", "if(1,10)",
        "ifnot(0,10,20)", "between(2,1,3)", "clip(5,0,3)",
        "clip(0/0,0,3)", "lerp(10,20,0.5)", "squish(0)", "gauss(0)",
        "st(0,7);ld(0)", "st(0,7);st(1,3);ld(0)+ld(1)",
        "taylor(ld(0),1)", "root(ld(0)^2-2,2)", "random(0)",
        "randomi(0,1,10)", "sin()", "sin(1,2)", "foo", "1+",
        "(1+2", "2**3", "unknown(1)",
    };
    static const char *const numbers[] = {
        "1", "1.5", "-3.25", "1e3", "1e", "1.", ".5", "0x10",
        "0X1f", "0x", "0xFFFFFFFF", "0x100000000", "1KB", "1KiB",
        "1K", "1k", "1M", "1MiB", "1B", "1MB", "1G", "1GB",
        "1GiB", "-3dB", "3dB", "1dB", "1db", "1d", "1c", "1m",
        "1u", "1n", "1p", "1f", "1a", "1z", "1y", "1YiB", "1E",
        "1P", "1T", "1Z", "1Y", " 5", "5x", "1e309", "1e-400",
        "9007199254740993", "inf", "-inf", "nan", "-nan",
        "1.5e2KB",
    };

    for (unsigned i = 0; i < sizeof(expressions) / sizeof(*expressions); i++)
        eval_record(expressions[i]);

    {
        char deep[512];
        int length = 0;
        for (int i = 0; i < 150; i++)
            length += snprintf(deep + length, sizeof(deep) - length, "1+");
        snprintf(deep + length, sizeof(deep) - length, "1");
        eval_record(deep);
    }
    {
        char deep[512];
        int length = 0;
        for (int i = 0; i < 101; i++)
            deep[length++] = '(';
        deep[length++] = '1';
        for (int i = 0; i < 101; i++)
            deep[length++] = ')';
        deep[length] = 0;
        eval_record(deep);
    }

    {
        static const char *const names[] = { "a", "b", NULL };
        static const double values[] = { 10, 4 };
        AVExpr *e = NULL;
        unsigned counts[2] = { 0, 0 };
        int ret = av_expr_parse(&e, "a+b*2+a", names, NULL, NULL, NULL, NULL, 0, NULL);
        int count_ret = ret >= 0 ? av_expr_count_vars(e, counts, 2) : ret;
        printf("expr_const %d", ret);
        if (ret >= 0) {
            double value = av_expr_eval(e, values, NULL);
            printf(" %016" PRIx64, bits_of(value));
        } else {
            printf(" -");
        }
        printf(" %d %u %u\n", count_ret, counts[0], counts[1]);
        av_expr_free(e);
    }
    {
        static const char *const names[] = { "f", NULL };
        static double (* const funcs[])(void *, double) = { eval_dummy1, NULL };
        AVExpr *e = NULL;
        unsigned count[1] = { 0 };
        int ret = av_expr_parse(&e, "f(1)+f(2)+f(3)", NULL, names, funcs,
                                NULL, NULL, 0, NULL);
        int count_ret = ret >= 0 ? av_expr_count_func(e, count, 1, 1) : ret;
        printf("expr_func %d", ret);
        if (ret >= 0) {
            double value = av_expr_eval(e, NULL, NULL);
            printf(" %016" PRIx64, bits_of(value));
        } else {
            printf(" -");
        }
        printf(" %d %u\n", count_ret, count[0]);
        av_expr_free(e);
    }
    {
        AVExpr *e = NULL;
        int ret = av_expr_parse(&e, "random(0)", NULL, NULL, NULL, NULL, NULL, 0, NULL);
        printf("expr_random %d", ret);
        if (ret >= 0) {
            double first = av_expr_eval(e, NULL, NULL);
            double second = av_expr_eval(e, NULL, NULL);
            printf(" %016" PRIx64 " %016" PRIx64, bits_of(first), bits_of(second));
        }
        printf("\n");
        av_expr_free(e);
    }

    for (unsigned i = 0; i < sizeof(numbers) / sizeof(*numbers); i++) {
        char *tail = NULL;
        double value = av_strtod(numbers[i], &tail);
        printf("strtod ");
        print_hex((const uint8_t *)numbers[i], (int)strlen(numbers[i]));
        printf(" %016" PRIx64 " %d\n", bits_of(value),
               (int)(tail - numbers[i]));
    }
}

typedef struct OptTest {
    const AVClass *class;
    int size[2];
    AVRational rate;
    uint8_t color[4];
    int64_t duration;
} OptTest;

static const AVOption opt_test_options[] = {
    { "size",  NULL, offsetof(OptTest, size),  AV_OPT_TYPE_IMAGE_SIZE, { .str = NULL  }, 0, 0,       0 },
    { "rate",  NULL, offsetof(OptTest, rate),  AV_OPT_TYPE_VIDEO_RATE, { .str = "25"  }, 0, INT_MAX, 0 },
    { "color", NULL, offsetof(OptTest, color), AV_OPT_TYPE_COLOR,      { .str = "red" }, 0, 0,       0 },
    { "duration", NULL, offsetof(OptTest, duration), AV_OPT_TYPE_DURATION,
      { .i64 = 0 }, -10000000, 10000000, 0 },
    { "duration_wide", NULL, offsetof(OptTest, duration), AV_OPT_TYPE_DURATION,
      { .i64 = 0 }, INT64_MIN, INT64_MAX, 0 },
    { NULL },
};

static const AVClass opt_test_class = {
    .class_name = "opt-test",
    .item_name  = av_default_item_name,
    .option     = opt_test_options,
    .version    = LIBAVUTIL_VERSION_INT,
};

static void print_opt_value(const char *value)
{
    if (!value)
        printf("n");
    else if (!*value)
        printf("-");
    else
        print_hex((const uint8_t *)value, (int)strlen(value));
}

/* The IMAGE_SIZE, VIDEO_RATE and COLOR string setters, exercised through
 * av_opt_set() with a real option table. */
static void opt_string_setter_records(void)
{
    static const char *const sizes[] = {
        "vga", "1920x1080", "none", "", "bad", "1920", NULL,
    };
    static const char *const rates[] = {
        "ntsc", "30000/1001", "29.97", "0", "bad", "30000/1001x",
    };
    static const char *const colors[] = {
        "red", "#10203080", "none", "bogus", "#102030@0.5", "#-ff000", "#+ff0000", NULL,
    };

    for (unsigned i = 0; i < sizeof(sizes) / sizeof(*sizes); i++) {
        OptTest obj = { &opt_test_class, { 11, 22 }, { 33, 44 }, { 1, 2, 3, 4 }, 777 };
        int ret = av_opt_set(&obj, "size", sizes[i], 0);
        printf("optsize ");
        print_opt_value(sizes[i]);
        printf(" %d %d %d\n", ret, obj.size[0], obj.size[1]);
    }
    for (unsigned i = 0; i < sizeof(rates) / sizeof(*rates); i++) {
        OptTest obj = { &opt_test_class, { 11, 22 }, { 33, 44 }, { 1, 2, 3, 4 }, 777 };
        int ret = av_opt_set(&obj, "rate", rates[i], 0);
        printf("optrate ");
        print_opt_value(rates[i]);
        printf(" %d %d %d\n", ret, obj.rate.num, obj.rate.den);
    }
    for (unsigned i = 0; i < sizeof(colors) / sizeof(*colors); i++) {
        OptTest obj = { &opt_test_class, { 11, 22 }, { 33, 44 }, { 1, 2, 3, 4 }, 777 };
        int ret = av_opt_set(&obj, "color", colors[i], 0);
        printf("optcolor ");
        print_opt_value(colors[i]);
        printf(" %d %02x%02x%02x%02x\n", ret,
               obj.color[0], obj.color[1], obj.color[2], obj.color[3]);
    }
}

/* The AV_OPT_TYPE_DURATION branch of opt_set_elem(). */
static void opt_duration_records(void)
{
    static const struct { const char *name; const char *value; } cases[] = {
        { "duration", "1.5" },
        { "duration", "-2.5" },
        { "duration", "11" },
        { "duration", "-11" },
        { "duration", "bad" },
        { "duration", "" },
        { "duration", NULL },
        { "duration", "1:2:3" },
        { "duration", "1.5ms" },
        { "duration_wide", "1:2:3.5" },
        { "duration_wide", "9223372036854.775807" },
        { "duration_wide", "-9223372036854.775807" },
        { "duration_wide", "9223372036854.775808" },
        { "duration_wide", "bad" },
    };

    for (unsigned i = 0; i < sizeof(cases) / sizeof(*cases); i++) {
        OptTest obj = { &opt_test_class, { 11, 22 }, { 33, 44 }, { 1, 2, 3, 4 }, 777 };
        int ret = av_opt_set(&obj, cases[i].name, cases[i].value, 0);
        printf("optduration ");
        print_hex((const uint8_t *)cases[i].name, (int)strlen(cases[i].name));
        printf(" ");
        print_opt_value(cases[i].value);
        printf(" %d %" PRId64 "\n", ret, obj.duration);
    }
}

typedef struct OptScalarTest {
    const AVClass *class;
    int b;
    char *str;
    uint8_t *bin;
    int bin_len;
    int i;
    unsigned u;
    int64_t i64;
    uint64_t u64;
    float f;
    double d;
    AVRational q;
    AVDictionary *dict;
    int pix_fmt;
    int sample_fmt;
} OptScalarTest;

static const AVOption opt_scalar_options[] = {
    { "bool", NULL, offsetof(OptScalarTest, b), AV_OPT_TYPE_BOOL, { .i64 = 0 }, -1, 1, 0 },
    { "bool_wide", NULL, offsetof(OptScalarTest, b), AV_OPT_TYPE_BOOL, { .i64 = 0 }, INT_MIN, INT_MAX, 0 },
    { "string", NULL, offsetof(OptScalarTest, str), AV_OPT_TYPE_STRING, { .str = "def" }, 0, 0, 0 },
    { "binary", NULL, offsetof(OptScalarTest, bin), AV_OPT_TYPE_BINARY, { .str = NULL }, 0, 0, 0 },
    { "int", NULL, offsetof(OptScalarTest, i), AV_OPT_TYPE_INT, { .i64 = 7 }, -100, 100, 0 },
    { "uint", NULL, offsetof(OptScalarTest, u), AV_OPT_TYPE_UINT, { .i64 = 7 }, 0, UINT_MAX, 0 },
    { "int64", NULL, offsetof(OptScalarTest, i64), AV_OPT_TYPE_INT64, { .i64 = 7 }, INT64_MIN, INT64_MAX, 0 },
    { "uint64", NULL, offsetof(OptScalarTest, u64), AV_OPT_TYPE_UINT64, { .i64 = 7 }, 0, UINT64_MAX, 0 },
    { "float", NULL, offsetof(OptScalarTest, f), AV_OPT_TYPE_FLOAT, { .dbl = 1.5 }, -10, 10, 0 },
    { "double", NULL, offsetof(OptScalarTest, d), AV_OPT_TYPE_DOUBLE, { .dbl = 1.5 }, -10, 10, 0 },
    { "rational", NULL, offsetof(OptScalarTest, q), AV_OPT_TYPE_RATIONAL, { .dbl = 1.0 / 3.0 }, -100, 100, 0 },
    { "dict", NULL, offsetof(OptScalarTest, dict), AV_OPT_TYPE_DICT, { .str = NULL }, 0, 0, 0 },
    { "pix_fmt", NULL, offsetof(OptScalarTest, pix_fmt), AV_OPT_TYPE_PIXEL_FMT, { .i64 = AV_PIX_FMT_NONE }, -1, AV_PIX_FMT_NB - 1, 0 },
    { "pix_fmt_0", NULL, offsetof(OptScalarTest, pix_fmt), AV_OPT_TYPE_PIXEL_FMT, { .i64 = 0 }, 0, 0, 0 },
    { "pix_fmt_tight", NULL, offsetof(OptScalarTest, pix_fmt), AV_OPT_TYPE_PIXEL_FMT, { .i64 = AV_PIX_FMT_RGB24 }, AV_PIX_FMT_RGB24, AV_PIX_FMT_BGR24, 0 },
    { "sample_fmt", NULL, offsetof(OptScalarTest, sample_fmt), AV_OPT_TYPE_SAMPLE_FMT, { .i64 = AV_SAMPLE_FMT_NONE }, -1, AV_SAMPLE_FMT_NB - 1, 0 },
    { "sample_fmt_0", NULL, offsetof(OptScalarTest, sample_fmt), AV_OPT_TYPE_SAMPLE_FMT, { .i64 = 0 }, 0, 0, 0 },
    { "sample_fmt_tight", NULL, offsetof(OptScalarTest, sample_fmt), AV_OPT_TYPE_SAMPLE_FMT, { .i64 = AV_SAMPLE_FMT_U8 }, AV_SAMPLE_FMT_U8, AV_SAMPLE_FMT_S16, 0 },
    { "num", NULL, offsetof(OptScalarTest, i), AV_OPT_TYPE_INT, { .i64 = 0 }, 0, 100, 0, "num" },
    { "one", "help", 0, AV_OPT_TYPE_CONST, { .i64 = 1 }, 0, 0, 0, "num" },
    { "two", "help", 0, AV_OPT_TYPE_CONST, { .i64 = 2 }, 0, 0, 0, "num" },
    { NULL },
};

static const AVClass opt_scalar_class = {
    .class_name = "opt-scalar-test",
    .item_name  = av_default_item_name,
    .option     = opt_scalar_options,
    .version    = LIBAVUTIL_VERSION_INT,
};

/* The sentinel values distinguish an untouched field from a stored value. */
static OptScalarTest new_scalar(void)
{
    OptScalarTest obj = {
        &opt_scalar_class, 77, NULL, NULL, 0, 888, 888, 888, 888, 1.75f, 2.75, { 3, 4 }, NULL, 777, 777,
    };
    return obj;
}

/* The AV_OPT_TYPE_BOOL branch, with both the -1..1 and wide bounds. */
static void opt_bool_records(void)
{
    static const struct { const char *name; const char *value; } cases[] = {
        { "bool", "auto" }, { "bool", "true" }, { "bool", "yes" },
        { "bool", "enable" }, { "bool", "enabled" }, { "bool", "on" },
        { "bool", "false" }, { "bool", "no" }, { "bool", "disable" },
        { "bool", "disabled" }, { "bool", "off" }, { "bool", "1" },
        { "bool", "0" }, { "bool", "-1" }, { "bool", "2" },
        { "bool", " 1" }, { "bool", "1 " }, { "bool", "1x" },
        { "bool", "" }, { "bool", "TRUE" }, { "bool", NULL },
        { "bool_wide", "2" }, { "bool_wide", "-5" },
        { "bool_wide", "2147483647" },
    };

    for (unsigned i = 0; i < sizeof(cases) / sizeof(*cases); i++) {
        OptScalarTest obj = new_scalar();
        int ret = av_opt_set(&obj, cases[i].name, cases[i].value, 0);
        printf("optbool ");
        print_opt_value(cases[i].name);
        printf(" ");
        print_opt_value(cases[i].value);
        printf(" %d %d\n", ret, obj.b);
    }
}

/* The AV_OPT_TYPE_STRING and AV_OPT_TYPE_BINARY branches. */
static void opt_string_records(void)
{
    static const char *const strings[] = {
        "hello", "", "with space", "x=y", NULL,
    };
    static const char *const binaries[] = {
        "00ff10", "DEADBEEF", "", "0", "0g", "abcdef", "ABCDEF",
        "00ff10ff", NULL,
    };

    for (unsigned i = 0; i < sizeof(strings) / sizeof(*strings); i++) {
        OptScalarTest obj = new_scalar();
        int ret = av_opt_set(&obj, "string", strings[i], 0);
        printf("optstr ");
        print_opt_value(strings[i]);
        printf(" %d ", ret);
        print_opt_value(obj.str);
        printf("\n");
        av_free(obj.str);
    }

    for (unsigned i = 0; i < sizeof(binaries) / sizeof(*binaries); i++) {
        OptScalarTest obj = new_scalar();
        int ret = av_opt_set(&obj, "binary", binaries[i], 0);
        printf("optbin ");
        print_opt_value(binaries[i]);
        printf(" %d %d ", ret, obj.bin_len);
        if (obj.bin_len > 0)
            print_hex(obj.bin, obj.bin_len);
        else
            printf("-");
        printf("\n");
        av_free(obj.bin);
    }
}

/* The AV_OPT_TYPE_DICT branch of opt_set_elem(); keys and values are printed
 * as hex because they may contain spaces or separators. */
static void opt_dict_records(void)
{
    static const char *const cases[] = {
        NULL, "", "a=1", "a=1:b=2", "a=1:b=2:c=3", "a=1:a=2",
        "a=1:b", ":a=1", "=1", "a=", "a=1:", "a=1::b=2",
        "a=1=2", "a=1,b=2", "a=1\\:b=2", "a\\=1:b=2",
        " a = 1 : b = 2 ", "a=1: b=2", "a=1:b=2:", "a==1",
    };

    for (unsigned i = 0; i < sizeof(cases) / sizeof(*cases); i++) {
        OptScalarTest obj = new_scalar();
        int ret = av_opt_set(&obj, "dict", cases[i], 0);
        const AVDictionaryEntry *entry = NULL;

        printf("optdict ");
        print_opt_value(cases[i]);
        printf(" %d %d", ret, av_dict_count(obj.dict));
        while ((entry = av_dict_iterate(obj.dict, entry))) {
            printf(" ");
            print_hex((const uint8_t *)entry->key, (int)strlen(entry->key));
            printf(" ");
            print_hex((const uint8_t *)entry->value, (int)strlen(entry->value));
        }
        printf("\n");
        av_dict_free(&obj.dict);
    }
}

/* The AV_OPT_TYPE_PIXEL_FMT and AV_OPT_TYPE_SAMPLE_FMT branches of
 * opt_set_elem(), including names, numeric fallbacks and the bounds handling. */
static void opt_format_records(void)
{
    static const char *const options[] = {
        "pix_fmt", "pix_fmt_0", "pix_fmt_tight",
        "sample_fmt", "sample_fmt_0", "sample_fmt_tight",
    };
    static const char *const values[] = {
        NULL, "none", "", "yuv420p", "gray8", "rgb32", "bgr32", "yuv420p10",
        "yuv420p10le", "bogus", "u8", "s16", "fltp", "dsd",
        "0", "1", "3", "8", "12", "13", "16", "269", "270", "-1", "+8",
        " 8", "8 ", "0x10", "010", "08", "0x", "-0", "00",
        "0x80000000", "1e2", "16.0",
        "2147483647", "2147483648", "-2147483649",
    };

    for (unsigned o = 0; o < sizeof(options) / sizeof(*options); o++) {
        for (unsigned i = 0; i < sizeof(values) / sizeof(*values); i++) {
            OptScalarTest obj = new_scalar();
            int ret = av_opt_set(&obj, options[o], values[i], 0);
            printf("optfmt ");
            print_opt_value(options[o]);
            printf(" ");
            print_opt_value(values[i]);
            printf(" %d %d %d\n", ret, obj.pix_fmt, obj.sample_fmt);
        }
    }
}

/* The numeric branches of set_string_number(). */
static void opt_number_records(void)
{
    static const struct { const char *name; const char *value; } cases[] = {
        { "int", "5" }, { "int", "-5" }, { "int", "+5" },
        { "int", " 5" }, { "int", "5 " }, { "int", "5.5" },
        { "int", "4.5" }, { "int", "0x10" }, { "int", "100" },
        { "int", "101" }, { "int", "-101" }, { "int", "max" },
        { "int", "min" }, { "int", "default" }, { "int", "none" },
        { "int", "bogus" }, { "int", NULL },
        { "num", "one" }, { "num", "two*3" }, { "num", "one+two" },
        { "num", "default+5" }, { "num", "min" }, { "num", "max" },
        { "uint", "5" }, { "uint", "-1" }, { "uint", "4294967295" },
        { "uint", "4294967296" },
        { "int64", "9223372036854775807" },
        { "int64", "9223372036854775808" },
        { "int64", "-9223372036854775808" },
        { "int64", "-9223372036854775809" },
        { "int64", "1e3" }, { "int64", "bogus" },
        { "uint64", "18446744073709551615" },
        { "uint64", "18446744073709551616" },
        { "uint64", "9223372036854775808" },
        { "uint64", "-1" },
        { "float", "1.25" }, { "float", "-1.25" }, { "float", "1e2" },
        { "float", "10" }, { "float", "11" }, { "float", "0.1" },
        { "float", "nan" }, { "float", "inf" },
        { "double", "1.25" }, { "double", "-1.25" },
        { "double", "1e2" }, { "double", "10" }, { "double", "11" },
        { "rational", "1/3" }, { "rational", "2/4" },
        { "rational", "30000/1001" }, { "rational", "0.5" },
        { "rational", "1:2" }, { "rational", "1 /3" },
        { "rational", "1/3x" }, { "rational", "-1/3" },
        { "rational", "5" }, { "rational", "0/5" },
        { "rational", "bogus" },
    };

    for (unsigned i = 0; i < sizeof(cases) / sizeof(*cases); i++) {
        OptScalarTest obj = new_scalar();
        int ret = av_opt_set(&obj, cases[i].name, cases[i].value, 0);
        printf("optnum ");
        print_opt_value(cases[i].name);
        printf(" ");
        print_opt_value(cases[i].value);
        printf(" %d ", ret);
        if (!strcmp(cases[i].name, "int") || !strcmp(cases[i].name, "num"))
            printf("%d\n", obj.i);
        else if (!strcmp(cases[i].name, "uint"))
            printf("%u\n", obj.u);
        else if (!strcmp(cases[i].name, "int64"))
            printf("%" PRId64 "\n", obj.i64);
        else if (!strcmp(cases[i].name, "uint64"))
            printf("%" PRIu64 "\n", obj.u64);
        else if (!strcmp(cases[i].name, "float"))
            printf("%08" PRIx32 "\n", float_bits(obj.f));
        else if (!strcmp(cases[i].name, "double"))
            printf("%016" PRIx64 "\n", bits_of(obj.d));
        else
            printf("%d %d\n", obj.q.num, obj.q.den);
    }
}

/* libavutil/channel_layout.c: the standard table, parsers, descriptions and
 * the index/subset/compare/retype helpers. */
static void print_chl_fields(const AVChannelLayout *layout)
{
    char buf[1024];
    int ret = av_channel_layout_describe(layout, buf, sizeof(buf));
    printf(" %d %d %" PRIu64 " %d ", layout->order, layout->nb_channels,
           layout->order == AV_CHANNEL_ORDER_CUSTOM ? 0 : layout->u.mask, ret);
    print_opt_value(ret >= 0 ? buf : NULL);
}

static void channel_layout_records(void)
{
    static const char *const layouts[] = {
        "mono", "stereo", "5.1", "7.1", "FL+FR", "FL@Left+FR@Right",
        "FL@L", "2 channels (FL+FR)", "2 channels (FL)", "2 channels",
        "0 channels", "-1 channels", "3 channels (FL+FR)", "4c", "4C",
        "0x3", "0x0", "0xFFFFFFFF", "0x4000000000000000",
        "ambisonic 0", "ambisonic 1", "ambisonic 3", "ambisonic -1",
        "ambisonic 16", "2 channels (AMBI0+AMBI1)", "AMBI1", "AMBI-1",
        "bogus", "", "FL+", "+FL", "FL++FR", "FL@", "@Left",
        "NONE", "UNK", "UNSD", "USR5", "FL,FR",
    };
    static const char *const pairs[][2] = {
        { "stereo", "FL+FR" }, { "stereo", "2 channels (FL+FR)" },
        { "5.1", "5.1" }, { "mono", "stereo" }, { "FL@L", "FL" },
        { "FL@L", "FR@R" }, { "ambisonic 1", "ambisonic 1" },
    };
    static const int channels[] = {
        AV_CHAN_FRONT_LEFT, AV_CHAN_FRONT_RIGHT, AV_CHAN_FRONT_CENTER,
        AV_CHAN_LOW_FREQUENCY, AV_CHAN_BACK_LEFT, AV_CHAN_BACK_RIGHT,
        AV_CHAN_SIDE_LEFT, AV_CHAN_SIDE_RIGHT, AV_CHAN_NONE,
        AV_CHAN_UNUSED, AV_CHAN_UNKNOWN, AV_CHAN_AMBISONIC_BASE,
        AV_CHAN_AMBISONIC_BASE + 1, AV_CHAN_AMBISONIC_BASE + 10, 0x500, 0x1000,
    };
    void *opaque = NULL;
    const AVChannelLayout *standard;

    while ((standard = av_channel_layout_standard(&opaque))) {
        printf("chl_std");
        print_chl_fields(standard);
        printf("\n");
        for (int i = 0; i <= standard->nb_channels; i++) {
            int id = av_channel_layout_channel_from_index(standard, (unsigned)i);
            char name[64], desc[128];
            int name_ret = av_channel_name(name, sizeof(name), id);
            int desc_ret = av_channel_description(desc, sizeof(desc), id);
            printf("chl_std_chan %d %d %d ", i, id, name_ret);
            print_opt_value(name_ret >= 0 ? name : NULL);
            printf(" %d ", desc_ret);
            print_opt_value(desc_ret >= 0 ? desc : NULL);
            printf(" %d\n",
                   av_channel_layout_index_from_channel(standard, id));
        }
    }

    for (unsigned i = 0; i < sizeof(layouts) / sizeof(*layouts); i++) {
        AVChannelLayout layout = { 0 };
        int ret = av_channel_layout_from_string(&layout, layouts[i]);
        printf("chl_parse ");
        print_opt_value(layouts[i]);
        printf(" %d", ret);
        if (ret >= 0) {
            print_chl_fields(&layout);
            printf(" %d", av_channel_layout_check(&layout));
            for (int c = 0; c < layout.nb_channels; c++) {
                int id = av_channel_layout_channel_from_index(&layout, (unsigned)c);
                char name[64];
                int name_ret = av_channel_name(name, sizeof(name), id);
                printf(" %d ", id);
                print_opt_value(name_ret >= 0 ? name : NULL);
                printf(" %d", layout.order == AV_CHANNEL_ORDER_CUSTOM &&
                       layout.u.map[c].name[0] != 0);
            }
        }
        printf("\n");
        av_channel_layout_uninit(&layout);
    }

    for (unsigned i = 0; i < sizeof(pairs) / sizeof(*pairs); i++) {
        AVChannelLayout a = { 0 }, b = { 0 };
        int ra = av_channel_layout_from_string(&a, pairs[i][0]);
        int rb = av_channel_layout_from_string(&b, pairs[i][1]);
        printf("chl_cmp " );
        print_opt_value(pairs[i][0]);
        printf(" ");
        print_opt_value(pairs[i][1]);
        printf(" %d %d %d\n", ra, rb,
               ra >= 0 && rb >= 0 ? av_channel_layout_compare(&a, &b) : -9999);
        av_channel_layout_uninit(&a);
        av_channel_layout_uninit(&b);
    }

    {
        AVChannelLayout layout = { 0 };
        av_channel_layout_from_string(&layout, "5.1");
        for (unsigned i = 0; i < sizeof(channels) / sizeof(*channels); i++) {
            printf("chl_idx %d %d %d\n", channels[i],
                   av_channel_layout_index_from_channel(&layout, channels[i]),
                   av_channel_layout_channel_from_string(&layout, "FL"));
        }
        printf("chl_subset 5.1 %" PRIu64 " %" PRIu64 " %" PRIu64 "\n",
               av_channel_layout_subset(&layout, AV_CH_LAYOUT_STEREO),
               av_channel_layout_subset(&layout, UINT64_MAX),
               av_channel_layout_subset(&layout, 0));
        av_channel_layout_uninit(&layout);
    }

    {
        static const struct { const char *value; int order; int flags; } retypes[] = {
            { "stereo", AV_CHANNEL_ORDER_NATIVE, 0 },
            { "stereo", AV_CHANNEL_ORDER_CUSTOM, 0 },
            { "stereo", AV_CHANNEL_ORDER_AMBISONIC, 0 },
            { "4c", AV_CHANNEL_ORDER_NATIVE, 0 },
            { "ambisonic 1", AV_CHANNEL_ORDER_NATIVE, 0 },
            { "FL@L+FR@R", AV_CHANNEL_ORDER_NATIVE, 0 },
            { "FL@L+FR@R", AV_CHANNEL_ORDER_NATIVE,
              AV_CHANNEL_LAYOUT_RETYPE_FLAG_LOSSLESS },
        };
        for (unsigned i = 0; i < sizeof(retypes) / sizeof(*retypes); i++) {
            AVChannelLayout layout = { 0 };
            av_channel_layout_from_string(&layout, retypes[i].value);
            int ret = av_channel_layout_retype(&layout, retypes[i].order,
                                               retypes[i].flags);
            printf("chl_retype ");
            print_opt_value(retypes[i].value);
            printf(" %d %d %d", retypes[i].order, retypes[i].flags, ret);
            print_chl_fields(&layout);
            printf("\n");
            av_channel_layout_uninit(&layout);
        }
    }
}

/* libavutil/opt.c: the AVClass lookup tree, defaults, copying, dictionaries and
 * from-string parsing, exercised through a parent class with one child. */
typedef struct OptProbeChild {
    const AVClass *class;
    int ci;
    int cf;
} OptProbeChild;

typedef struct OptProbe {
    const AVClass *class;
    int i;
    char *name;
    AVChannelLayout ch;
    int flag;
    int ro;
    AVDictionary *dict;
    int b;
    int size[2];
    OptProbeChild child;
} OptProbe;

static const AVOption opt_probe_child_options[] = {
    { "ci", NULL, offsetof(OptProbeChild, ci), AV_OPT_TYPE_INT, { .i64 = 5 }, -10, 10, 0 },
    { "cf", NULL, offsetof(OptProbeChild, cf), AV_OPT_TYPE_FLAGS, { .i64 = 1 }, -1, UINT_MAX, 0, "child_flags" },
    { "ca", NULL, 0, AV_OPT_TYPE_CONST, { .i64 = 1 }, 0, 0, 0, "child_flags" },
    { "cb", NULL, 0, AV_OPT_TYPE_CONST, { .i64 = 4 }, 0, 0, 0, "child_flags" },
    { NULL },
};

static const AVClass opt_probe_child_class = {
    .class_name = "opt-probe-child",
    .item_name  = av_default_item_name,
    .option     = opt_probe_child_options,
    .version    = LIBAVUTIL_VERSION_INT,
};

static const AVOption opt_probe_options[] = {
    { "i", "int", offsetof(OptProbe, i), AV_OPT_TYPE_INT, { .i64 = 7 }, -10, 10, AV_OPT_FLAG_ENCODING_PARAM },
    { "name", "string", offsetof(OptProbe, name), AV_OPT_TYPE_STRING, { .str = "def" }, 0, 0, 0 },
    { "ch", "channel layout", offsetof(OptProbe, ch), AV_OPT_TYPE_CHLAYOUT, { .str = "stereo" }, 0, 0, 0 },
    { "flag", "flags", offsetof(OptProbe, flag), AV_OPT_TYPE_FLAGS, { .i64 = 1 }, -1, UINT_MAX, 0, "parent_flags" },
    { "ro", "read only", offsetof(OptProbe, ro), AV_OPT_TYPE_INT, { .i64 = 3 }, INT_MIN, INT_MAX, AV_OPT_FLAG_READONLY },
    { "dict", "dictionary", offsetof(OptProbe, dict), AV_OPT_TYPE_DICT, { .str = "a=1:b=2" }, 0, 0, 0 },
    { "b", "bool", offsetof(OptProbe, b), AV_OPT_TYPE_BOOL, { .i64 = -1 }, -1, 1, 0 },
    { "size", "image size", offsetof(OptProbe, size), AV_OPT_TYPE_IMAGE_SIZE, { .str = "320x240" }, 0, 0, 0 },
    { "pa", "parent flag a", 0, AV_OPT_TYPE_CONST, { .i64 = 1 }, 0, 0, 0, "parent_flags" },
    { "pb", "parent flag b", 0, AV_OPT_TYPE_CONST, { .i64 = 4 }, 0, 0, 0, "parent_flags" },
    { NULL },
};

static void *opt_probe_child_next(void *obj, void *prev)
{
    OptProbe *p = obj;
    return prev ? NULL : &p->child;
}

static const AVClass *opt_probe_child_class_iterate(void **iter)
{
    const AVClass *ret = *iter ? NULL : &opt_probe_child_class;
    *iter = ret ? (void *)1 : NULL;
    return ret;
}

static const AVClass opt_probe_class = {
    .class_name = "opt-probe",
    .item_name  = av_default_item_name,
    .option     = opt_probe_options,
    .version    = LIBAVUTIL_VERSION_INT,
    .child_next = opt_probe_child_next,
    .child_class_iterate = opt_probe_child_class_iterate,
};

static OptProbe new_probe(void)
{
    OptProbe p = { &opt_probe_class };
    p.child.class = &opt_probe_child_class;
    return p;
}

static void print_opt_string(const char *value)
{
    print_opt_value(value);
}

static void opt_probe_dict_record(const char *tag, int wrapper)
{
    OptProbe q = new_probe();
    AVDictionary *options = NULL;
    int ret;

    av_opt_set_defaults(&q);
    av_dict_set(&options, "i", "4", 0);
    av_dict_set(&options, "unknown", "x", 0);
    ret = wrapper ? av_opt_set_dict(&q, &options)
                  : av_opt_set_dict2(&q, &options, 0);
    printf("%s %d %d", tag, ret, av_dict_count(options));
    const AVDictionaryEntry *entry = NULL;
    while ((entry = av_dict_iterate(options, entry))) {
        printf(" ");
        print_opt_value(entry->key);
        printf(" ");
        print_opt_value(entry->value);
    }
    printf(" %d\n", q.i);
    av_dict_free(&options);
    av_dict_free(&q.dict);
    av_free(q.name);
    av_channel_layout_uninit(&q.ch);
}

static void opt_class_records(void)
{
    OptProbe p = new_probe();
    int ret;

    av_opt_set_defaults(&p);
    av_opt_set_defaults(&p.child);
    printf("optclass_def %d ", p.i);
    print_opt_string(p.name);
    printf(" ");
    char chbuf[256];
    av_channel_layout_describe(&p.ch, chbuf, sizeof(chbuf));
    print_opt_string(chbuf);
    printf(" %d ", p.flag);
    {
        char *dict = NULL;
        av_dict_get_string(p.dict, &dict, '=', ':');
        print_opt_string(dict);
        av_free(dict);
    }
    printf(" %d %dx%d %d %d\n", p.b, p.size[0], p.size[1], p.child.ci,
           p.child.cf);

    {
        const AVOption *option = NULL;
        int count = 0;
        while ((option = av_opt_next(&p, option))) {
            printf("optclass_next ");
            print_opt_value(option->name);
            printf("\n");
            count++;
        }
        printf("optclass_nextend %d\n", count);
    }

    {
        void *target = NULL;
        const AVOption *option = av_opt_find(&p, "ci", NULL, 0,
                                             AV_OPT_SEARCH_CHILDREN);
        printf("optclass_find %d ", option != NULL);
        print_opt_string(option ? option->name : NULL);
        option = av_opt_find2(&p, "ci", NULL, 0, AV_OPT_SEARCH_CHILDREN,
                              &target);
        printf(" %d %s\n", option != NULL,
               target == &p.child ? "child" : "other");
        option = av_opt_find(&p, "ci", NULL, 0, 0);
        printf("optclass_find_plain %d\n", option != NULL);
        option = av_opt_find(&p, "ci", NULL, 0,
                             AV_OPT_SEARCH_CHILDREN | AV_OPT_SEARCH_FAKE_OBJ);
        printf("optclass_find_fake %d\n", option != NULL);

        void *iter = NULL;
        const AVClass *child;
        while ((child = av_opt_child_class_iterate(&opt_probe_class, &iter))) {
            printf("optclass_childclass ");
            print_opt_value(child->class_name);
            printf("\n");
        }
    }

    p = new_probe();
    av_opt_set_defaults(&p);
    av_opt_set_defaults(&p.child);
    ret = av_opt_set(&p, "i", "5", 0);
    {
        int64_t value = 0;
        av_opt_get_int(&p, "i", 0, &value);
        printf("optclass_seti %d %" PRId64 "\n", ret, value);
    }
    ret = av_opt_set(&p, "i", "11", 0);
    printf("optclass_range %d\n", ret);
    ret = av_opt_set(&p, "ro", "1", 0);
    printf("optclass_readonly %d\n", ret);
    ret = av_opt_set(&p, "missing", "1", 0);
    printf("optclass_missing %d\n", ret);

    ret = av_opt_set(&p, "name", "hello", 0);
    {
        uint8_t *value = NULL;
        av_opt_get(&p, "name", 0, &value);
        printf("optclass_name %d ", ret);
        print_opt_value((const char *)value);
        printf("\n");
        av_free(value);
    }

    ret = av_opt_set(&p, "ch", "5.1", 0);
    {
        uint8_t *value = NULL;
        av_opt_get(&p, "ch", 0, &value);
        printf("optclass_ch %d ", ret);
        print_opt_value((const char *)value);
        printf("\n");
        av_free(value);
    }

    ret = av_opt_set(&p, "flag", "+pb", 0);
    printf("optclass_flags %d %d %d\n", ret,
           av_opt_flag_is_set(&p, "flag", "pa"),
           av_opt_flag_is_set(&p, "flag", "pb"));

    ret = av_opt_set(&p, "b", "yes", 0);
    {
        uint8_t *value = NULL;
        av_opt_get(&p, "b", 0, &value);
        printf("optclass_bool %d ", ret);
        print_opt_value((const char *)value);
        printf("\n");
        av_free(value);
    }

    ret = av_opt_set(&p, "size", "640x480", 0);
    {
        uint8_t *value = NULL;
        av_opt_get(&p, "size", 0, &value);
        printf("optclass_size %d ", ret);
        print_opt_value((const char *)value);
        printf("\n");
        av_free(value);
    }

    ret = av_opt_set(&p, "ci", "9", AV_OPT_SEARCH_CHILDREN);
    {
        int64_t value = 0;
        av_opt_get_int(&p, "ci", AV_OPT_SEARCH_CHILDREN, &value);
        printf("optclass_child %d %" PRId64 "\n", ret, value);
    }

    av_opt_set_defaults2(&p, AV_OPT_FLAG_ENCODING_PARAM,
                         AV_OPT_FLAG_ENCODING_PARAM);
    {
        int64_t value = 0;
        av_opt_get_int(&p, "i", 0, &value);
        printf("optclass_defaults2 %" PRId64 "\n", value);
    }

    {
        const AVOption *option = av_opt_find(&p, "i", NULL, 0, 0);
        printf("optclass_isdefault %d", av_opt_is_set_to_default(&p, option));
        av_opt_set(&p, "i", "5", 0);
        printf(" %d\n", av_opt_is_set_to_default(&p, option));
    }

    {
        OptProbe src = new_probe();
        OptProbe dst = new_probe();
        av_opt_set_defaults(&src);
        av_opt_set_defaults(&src.child);
        av_opt_set(&src, "name", "hello", 0);
        av_opt_set(&src, "ch", "5.1", 0);
        av_opt_copy(&dst, &src);
        uint8_t *value = NULL;
        av_opt_get(&dst, "name", 0, &value);
        printf("optclass_copy ");
        print_opt_value((const char *)value);
        av_free(value);
        av_opt_get(&dst, "ch", 0, &value);
        printf(" ");
        print_opt_value((const char *)value);
        av_free(value);
        av_opt_free(&src);
        av_opt_get(&src, "name", 0, &value);
        printf(" ");
        print_opt_value((const char *)value);
        av_free(value);
        av_opt_get(&src, "ch", 0, &value);
        printf(" ");
        print_opt_value((const char *)value);
        av_free(value);
        printf("\n");
        av_channel_layout_uninit(&dst.ch);
        av_dict_free(&dst.dict);
        av_free(dst.name);
        av_channel_layout_uninit(&src.ch);
        av_dict_free(&src.dict);
    }

    opt_probe_dict_record("optclass_dict", 0);
    opt_probe_dict_record("optclass_setdict", 1);

    {
        OptProbe q = new_probe();
        int r;
        av_opt_set_defaults(&q);
        av_opt_set_defaults(&q.child);

        r = av_opt_is_set_to_default_by_name(&q, "i", 0);
        printf("optclass_isdefault_name i 0 %d\n", r);
        av_opt_set(&q, "i", "5", 0);
        r = av_opt_is_set_to_default_by_name(&q, "i", 0);
        printf("optclass_isdefault_name i 0 %d\n", r);

        r = av_opt_is_set_to_default_by_name(&q, "ci",
                                             AV_OPT_SEARCH_CHILDREN);
        printf("optclass_isdefault_name ci %d %d\n",
               AV_OPT_SEARCH_CHILDREN, r);
        av_opt_set(&q, "ci", "9", AV_OPT_SEARCH_CHILDREN);
        r = av_opt_is_set_to_default_by_name(&q, "ci",
                                             AV_OPT_SEARCH_CHILDREN);
        printf("optclass_isdefault_name ci %d %d\n",
               AV_OPT_SEARCH_CHILDREN, r);
        r = av_opt_is_set_to_default_by_name(&q, "ci", 0);
        printf("optclass_isdefault_name ci 0 %d\n", r);
        r = av_opt_is_set_to_default_by_name(&q, "missing", 0);
        printf("optclass_isdefault_name missing 0 %d\n", r);

        r = av_opt_is_set_to_default_by_name(&q, "name", 0);
        printf("optclass_isdefault_name name 0 %d\n", r);
        av_opt_set(&q, "name", "def", 0);
        r = av_opt_is_set_to_default_by_name(&q, "name", 0);
        printf("optclass_isdefault_name name 0 %d\n", r);
        av_opt_set(&q, "name", "other", 0);
        r = av_opt_is_set_to_default_by_name(&q, "name", 0);
        printf("optclass_isdefault_name name 0 %d\n", r);

        r = av_opt_is_set_to_default_by_name(&q, "dict", 0);
        printf("optclass_isdefault_name dict 0 %d\n", r);
        av_opt_set(&q, "dict", "b=2:a=1", 0);
        r = av_opt_is_set_to_default_by_name(&q, "dict", 0);
        printf("optclass_isdefault_name dict 0 %d\n", r);

        av_dict_free(&q.dict);
        av_free(q.name);
        av_channel_layout_uninit(&q.ch);
    }

    {
        OptProbe q = new_probe();
        static const char *const shorthand[] = { "i", "name", NULL };
        av_opt_set_defaults(&q);
        ret = av_opt_set_from_string(&q, "3:hi", shorthand, "=", ":");
        uint8_t *value = NULL;
        av_opt_get(&q, "name", 0, &value);
        printf("optclass_from %d %d ", ret, q.i);
        print_opt_value((const char *)value);
        printf("\n");
        av_free(value);
        av_dict_free(&q.dict);
        av_free(q.name);
        av_channel_layout_uninit(&q.ch);
    }

    {
        static const char *const key_cases[] = {
            " key = value ", "name=hello,i=2", "plain", "name=",
            "=value", "a b=c", "a\\.b=c", NULL,
        };
        for (unsigned i = 0; key_cases[i]; i++) {
            const char *rest = key_cases[i];
            char *key = NULL, *value = NULL;
            ret = av_opt_get_key_value(&rest, "=", ",", 0, &key, &value);
            printf("optclass_key ");
            print_opt_value(key);
            printf(" ");
            print_opt_value(value);
            printf(" %d ", ret);
            print_opt_value(rest);
            printf("\n");
            av_free(key);
            av_free(value);
        }
    }
}

/* libavutil/opt.c: the typed av_opt_set_* and av_opt_get_* helpers, exercised
 * against one option of every writable type. */
typedef struct OptTyped {
    const AVClass *class;
    int i;
    unsigned u;
    int64_t i64;
    uint64_t u64;
    float f;
    double d;
    AVRational q;
    int flag;
    int b;
    int64_t dur;
    int pix;
    int smp;
    AVRational vr;
    int size[2];
    uint8_t *bin;
    int bin_len;
    AVDictionary *dict;
    int ro;
} OptTyped;

static const AVOption opt_typed_options[] = {
    { "i", "int", offsetof(OptTyped, i), AV_OPT_TYPE_INT, { .i64 = 7 }, -10, 10, AV_OPT_FLAG_ENCODING_PARAM },
    { "u", "unsigned int", offsetof(OptTyped, u), AV_OPT_TYPE_UINT, { .i64 = 3 }, 0, 20, AV_OPT_FLAG_ENCODING_PARAM },
    { "i64", "int64", offsetof(OptTyped, i64), AV_OPT_TYPE_INT64, { .i64 = 5 }, -100, 100, AV_OPT_FLAG_ENCODING_PARAM },
    { "u64", "uint64", offsetof(OptTyped, u64), AV_OPT_TYPE_UINT64, { .i64 = 4 }, 0, 100, AV_OPT_FLAG_ENCODING_PARAM },
    { "f", "float", offsetof(OptTyped, f), AV_OPT_TYPE_FLOAT, { .dbl = 1.5 }, -10, 10, AV_OPT_FLAG_ENCODING_PARAM },
    { "d", "double", offsetof(OptTyped, d), AV_OPT_TYPE_DOUBLE, { .dbl = 2.5 }, -10, 10, AV_OPT_FLAG_ENCODING_PARAM },
    { "q", "rational", offsetof(OptTyped, q), AV_OPT_TYPE_RATIONAL, { .dbl = 0.5 }, -10, 10, AV_OPT_FLAG_ENCODING_PARAM },
    { "flag", "flags", offsetof(OptTyped, flag), AV_OPT_TYPE_FLAGS, { .i64 = 1 }, -1, UINT_MAX, AV_OPT_FLAG_ENCODING_PARAM, "typed_flags" },
    { "fa", "flag a", 0, AV_OPT_TYPE_CONST, { .i64 = 1 }, 0, 0, AV_OPT_FLAG_ENCODING_PARAM, "typed_flags" },
    { "fb", "flag b", 0, AV_OPT_TYPE_CONST, { .i64 = 4 }, 0, 0, AV_OPT_FLAG_ENCODING_PARAM, "typed_flags" },
    { "b", "bool", offsetof(OptTyped, b), AV_OPT_TYPE_BOOL, { .i64 = -1 }, -1, 1, AV_OPT_FLAG_ENCODING_PARAM },
    { "dur", "duration", offsetof(OptTyped, dur), AV_OPT_TYPE_DURATION, { .i64 = 500000 }, 0, 10000000, AV_OPT_FLAG_ENCODING_PARAM },
    { "pix", "pixel format", offsetof(OptTyped, pix), AV_OPT_TYPE_PIXEL_FMT, { .i64 = 0 }, -1, 300, AV_OPT_FLAG_ENCODING_PARAM },
    { "smp", "sample format", offsetof(OptTyped, smp), AV_OPT_TYPE_SAMPLE_FMT, { .i64 = 1 }, -1, 20, AV_OPT_FLAG_ENCODING_PARAM },
    { "vr", "video rate", offsetof(OptTyped, vr), AV_OPT_TYPE_VIDEO_RATE, { .str = "25" }, 0, 1000, AV_OPT_FLAG_ENCODING_PARAM },
    { "size", "image size", offsetof(OptTyped, size), AV_OPT_TYPE_IMAGE_SIZE, { .str = "320x240" }, 0, 0, AV_OPT_FLAG_ENCODING_PARAM },
    { "bin", "binary", offsetof(OptTyped, bin), AV_OPT_TYPE_BINARY, { .str = NULL }, 0, 0, AV_OPT_FLAG_ENCODING_PARAM },
    { "dict", "dictionary", offsetof(OptTyped, dict), AV_OPT_TYPE_DICT, { .str = "a=1:b=2" }, 0, 0, AV_OPT_FLAG_ENCODING_PARAM },
    { "ro", "read only", offsetof(OptTyped, ro), AV_OPT_TYPE_INT, { .i64 = 3 }, INT_MIN, INT_MAX, AV_OPT_FLAG_ENCODING_PARAM | AV_OPT_FLAG_READONLY },
    { NULL },
};

static const AVClass opt_typed_class = {
    .class_name = "opt-typed",
    .item_name  = av_default_item_name,
    .option     = opt_typed_options,
    .version    = LIBAVUTIL_VERSION_INT,
};

static OptTyped new_typed(void)
{
    OptTyped t = { &opt_typed_class };
    av_opt_set_defaults(&t);
    return t;
}

static void typed_value_record(const char *record, const char *name,
                               const char *arg, int ret, OptTyped *t)
{
    uint8_t *value = NULL;
    int get_ret = av_opt_get(t, name, 0, &value);
    printf("%s ", record);
    print_opt_value(name);
    printf(" %s %d %d ", arg, ret, get_ret);
    print_opt_value((const char *)value);
    printf("\n");
    av_free(value);
}

static void typed_getint_record(OptTyped *t, const char *name)
{
    int64_t value = 0;
    int ret = av_opt_get_int(t, name, 0, &value);
    printf("opttyped_getint ");
    print_opt_value(name);
    printf(" %d %" PRId64 "\n", ret, value);
}

static void typed_getdouble_record(OptTyped *t, const char *name)
{
    double value = 0;
    int ret = av_opt_get_double(t, name, 0, &value);
    printf("opttyped_getdouble ");
    print_opt_value(name);
    printf(" %d %.17g\n", ret, value);
}

static void typed_getq_record(OptTyped *t, const char *name)
{
    AVRational value = { 0, 0 };
    int ret = av_opt_get_q(t, name, 0, &value);
    printf("opttyped_getq ");
    print_opt_value(name);
    printf(" %d %d %d\n", ret, value.num, value.den);
}

static void typed_getvrate_record(OptTyped *t, const char *name)
{
    AVRational value = { 0, 0 };
    int ret = av_opt_get_video_rate(t, name, 0, &value);
    printf("opttyped_getvrate ");
    print_opt_value(name);
    printf(" %d %d %d\n", ret, value.num, value.den);
}

static void typed_getpixel_record(OptTyped *t, const char *name)
{
    enum AVPixelFormat value = 0;
    int ret = av_opt_get_pixel_fmt(t, name, 0, &value);
    printf("opttyped_getpixel ");
    print_opt_value(name);
    printf(" %d %d\n", ret, value);
}

static void typed_getsample_record(OptTyped *t, const char *name)
{
    enum AVSampleFormat value = 0;
    int ret = av_opt_get_sample_fmt(t, name, 0, &value);
    printf("opttyped_getsample ");
    print_opt_value(name);
    printf(" %d %d\n", ret, value);
}

static void typed_getsize_record(OptTyped *t, const char *name)
{
    int width = 0, height = 0;
    int ret = av_opt_get_image_size(t, name, 0, &width, &height);
    printf("opttyped_getsize ");
    print_opt_value(name);
    printf(" %d %d %d\n", ret, width, height);
}

static void typed_getdict_record(OptTyped *t, const char *name)
{
    AVDictionary *copy = NULL;
    const AVDictionaryEntry *entry = NULL;
    int ret = av_opt_get_dict_val(t, name, 0, &copy);
    printf("opttyped_getdict ");
    print_opt_value(name);
    printf(" %d %d", ret, av_dict_count(copy));
    while ((entry = av_dict_iterate(copy, entry))) {
        printf(" ");
        print_opt_value(entry->key);
        printf(" ");
        print_opt_value(entry->value);
    }
    printf("\n");
    av_dict_free(&copy);
}

static void typed_setint_record(OptTyped *t, const char *name, int64_t value)
{
    char arg[32];
    snprintf(arg, sizeof(arg), "%" PRId64, value);
    int ret = av_opt_set_int(t, name, value, 0);
    typed_value_record("opttyped_setint", name, arg, ret, t);
}

static void typed_setdouble_record(OptTyped *t, const char *name, double value)
{
    char arg[40];
    snprintf(arg, sizeof(arg), "%.17g", value);
    int ret = av_opt_set_double(t, name, value, 0);
    typed_value_record("opttyped_setdouble", name, arg, ret, t);
}

static void typed_setq_record(OptTyped *t, const char *name, int num, int den)
{
    char arg[40];
    AVRational value = { num, den };
    snprintf(arg, sizeof(arg), "%d/%d", num, den);
    int ret = av_opt_set_q(t, name, value, 0);
    typed_value_record("opttyped_setq", name, arg, ret, t);
}

static void typed_setbin_record(OptTyped *t, const char *name, const char *arg,
                                const uint8_t *data, int len)
{
    int ret = av_opt_set_bin(t, name, data, len, 0);
    typed_value_record("opttyped_setbin", name, arg, ret, t);
}

static void typed_setimage_record(OptTyped *t, const char *name, int width, int height)
{
    char arg[40];
    snprintf(arg, sizeof(arg), "%dx%d", width, height);
    int ret = av_opt_set_image_size(t, name, width, height, 0);
    typed_value_record("opttyped_setimage", name, arg, ret, t);
}

static void typed_setpixel_record(OptTyped *t, const char *name, int value)
{
    char arg[32];
    snprintf(arg, sizeof(arg), "%d", value);
    int ret = av_opt_set_pixel_fmt(t, name, value, 0);
    typed_value_record("opttyped_setpixel", name, arg, ret, t);
}

static void typed_setsample_record(OptTyped *t, const char *name, int value)
{
    char arg[32];
    snprintf(arg, sizeof(arg), "%d", value);
    int ret = av_opt_set_sample_fmt(t, name, value, 0);
    typed_value_record("opttyped_setsample", name, arg, ret, t);
}

static void typed_setvrate_record(OptTyped *t, const char *name, int num, int den)
{
    char arg[40];
    AVRational value = { num, den };
    snprintf(arg, sizeof(arg), "%d/%d", num, den);
    int ret = av_opt_set_video_rate(t, name, value, 0);
    typed_value_record("opttyped_setvrate", name, arg, ret, t);
}

static void typed_setdict_record(OptTyped *t, const char *name, const char *arg,
                                 AVDictionary *value)
{
    int ret = av_opt_set_dict_val(t, name, value, 0);
    typed_value_record("opttyped_setdict", name, arg, ret, t);
}

static void opt_typed_records(void)
{
    static const uint8_t bin[] = { 0x00, 0xff, 0x10 };
    OptTyped t = new_typed();

    typed_getint_record(&t, "i");
    typed_getint_record(&t, "u");
    typed_getint_record(&t, "i64");
    typed_getint_record(&t, "u64");
    typed_getint_record(&t, "q");
    typed_getint_record(&t, "vr");
    typed_getint_record(&t, "size");
    typed_getint_record(&t, "missing");
    typed_getdouble_record(&t, "f");
    typed_getdouble_record(&t, "d");
    typed_getdouble_record(&t, "i");
    typed_getdouble_record(&t, "vr");
    typed_getq_record(&t, "q");
    typed_getq_record(&t, "i");
    typed_getq_record(&t, "vr");
    typed_getvrate_record(&t, "vr");
    typed_getpixel_record(&t, "pix");
    typed_getpixel_record(&t, "i");
    typed_getsample_record(&t, "smp");
    typed_getsample_record(&t, "i");
    typed_getsize_record(&t, "size");
    typed_getsize_record(&t, "i");
    typed_getdict_record(&t, "dict");
    typed_getdict_record(&t, "i");
    av_opt_free(&t);

    t = new_typed();
    typed_setint_record(&t, "i", 5);
    typed_setint_record(&t, "u", 9);
    typed_setint_record(&t, "i64", 42);
    typed_setint_record(&t, "u64", 17);
    typed_setint_record(&t, "f", 3);
    typed_setint_record(&t, "d", 4);
    typed_setint_record(&t, "q", 5);
    typed_setint_record(&t, "flag", 3);
    typed_setint_record(&t, "b", 1);
    typed_setint_record(&t, "dur", 1234);
    typed_setint_record(&t, "pix", 2);
    typed_setint_record(&t, "smp", 3);
    typed_setint_record(&t, "vr", 5);
    typed_setint_record(&t, "size", 0);
    typed_setint_record(&t, "size", 1);
    typed_setint_record(&t, "i", 11);
    typed_setint_record(&t, "ro", 1);
    typed_setint_record(&t, "missing", 1);
    av_opt_free(&t);

    t = new_typed();
    typed_setdouble_record(&t, "d", 2.25);
    typed_setdouble_record(&t, "i", 4.5);
    typed_setdouble_record(&t, "i", 5.5);
    typed_setdouble_record(&t, "f", 1.75);
    typed_setdouble_record(&t, "q", 0.25);
    typed_setdouble_record(&t, "vr", 12.5);
    typed_setdouble_record(&t, "i", 10.5);
    typed_setdouble_record(&t, "size", 0.0);
    typed_setdouble_record(&t, "missing", 1.0);
    av_opt_free(&t);

    t = new_typed();
    typed_setq_record(&t, "q", 3, 4);
    typed_setq_record(&t, "vr", 30000, 1001);
    typed_setq_record(&t, "i", 7, 2);
    typed_setq_record(&t, "d", 1, 3);
    typed_setq_record(&t, "q", 1, 0);
    typed_setq_record(&t, "q", 30, 1);
    av_opt_free(&t);

    t = new_typed();
    typed_setbin_record(&t, "bin", "00FF10", bin, 3);
    typed_setbin_record(&t, "bin", "n", NULL, 0);
    typed_setbin_record(&t, "i", "00FF10", bin, 3);
    av_opt_free(&t);

    t = new_typed();
    typed_setimage_record(&t, "size", 640, 480);
    typed_setimage_record(&t, "size", -1, 5);
    typed_setimage_record(&t, "i", 1, 2);
    av_opt_free(&t);

    t = new_typed();
    typed_setpixel_record(&t, "pix", 2);
    typed_setpixel_record(&t, "pix", -1);
    typed_setpixel_record(&t, "pix", 300);
    typed_setpixel_record(&t, "i", 2);
    av_opt_free(&t);

    t = new_typed();
    typed_setsample_record(&t, "smp", 3);
    typed_setsample_record(&t, "smp", 20);
    typed_setsample_record(&t, "smp", -2);
    typed_setsample_record(&t, "i", 1);
    av_opt_free(&t);

    t = new_typed();
    typed_setvrate_record(&t, "vr", 24000, 1001);
    typed_setvrate_record(&t, "q", 1, 2);
    typed_setvrate_record(&t, "vr", 1, 0);
    av_opt_free(&t);

    {
        AVDictionary *dictionary = NULL;
        t = new_typed();
        av_dict_set(&dictionary, "x", "3", 0);
        av_dict_set(&dictionary, "y", "4", 0);
        typed_setdict_record(&t, "dict", "x=3:y=4", dictionary);
        typed_setdict_record(&t, "dict", "n", NULL);
        typed_setdict_record(&t, "i", "x=3:y=4", dictionary);
        av_dict_free(&dictionary);
        av_opt_free(&t);
    }
}

/* libavutil/opt.c: av_opt_query_ranges(), av_opt_query_ranges_default() and
 * its per-class callback. */
typedef struct OptRange {
    const AVClass *class;
    int n;
} OptRange;

static const AVOption opt_range_options[] = {
    { "n", "range", offsetof(OptRange, n), AV_OPT_TYPE_INT, { .i64 = 0 }, -5, 5, AV_OPT_FLAG_ENCODING_PARAM },
    { NULL },
};

typedef struct OptArray {
    const AVClass *class;
    int *ia;
    unsigned ia_len;
    unsigned *fa;
    unsigned fa_len;
    double *da;
    unsigned da_len;
    char **sa;
    unsigned sa_len;
    int *ba;
    unsigned ba_len;
    int (*sizea)[2];
    unsigned sizea_len;
    AVDictionary **dicta;
    unsigned dicta_len;
    AVChannelLayout *chla;
    unsigned chla_len;
    int *na;
    unsigned na_len;
} OptArray;

static const AVOptionArrayDef opt_array_ia = { "1,2", 0, 5, ',' };
static const AVOptionArrayDef opt_array_fa = { "0x00000001,0x00000004", 0, 4, ',' };
static const AVOptionArrayDef opt_array_da = { "1.500000;2.500000", 1, 4, ';' };
static const AVOptionArrayDef opt_array_sa = { "a,b", 0, 3, ',' };
static const AVOptionArrayDef opt_array_ba = { "true,false", 0, 2, ',' };
static const AVOptionArrayDef opt_array_sizea = { "320x240,640x480", 0, 2, ',' };
static const AVOptionArrayDef opt_array_dicta = { "a=1,b=2", 0, 2, ',' };
static const AVOptionArrayDef opt_array_chla = { "stereo,mono", 0, 2, ',' };
static const AVOptionArrayDef opt_array_na = { NULL, 0, 0, ',' };

static const AVOption opt_array_options[] = {
    { "ia", "int array", offsetof(OptArray, ia), AV_OPT_TYPE_INT | AV_OPT_TYPE_FLAG_ARRAY, { .arr = &opt_array_ia }, -10, 10, AV_OPT_FLAG_ENCODING_PARAM },
    { "fa", "flags array", offsetof(OptArray, fa), AV_OPT_TYPE_FLAGS | AV_OPT_TYPE_FLAG_ARRAY, { .arr = &opt_array_fa }, -1, UINT_MAX, AV_OPT_FLAG_ENCODING_PARAM },
    { "da", "double array", offsetof(OptArray, da), AV_OPT_TYPE_DOUBLE | AV_OPT_TYPE_FLAG_ARRAY, { .arr = &opt_array_da }, -100, 100, AV_OPT_FLAG_ENCODING_PARAM },
    { "sa", "string array", offsetof(OptArray, sa), AV_OPT_TYPE_STRING | AV_OPT_TYPE_FLAG_ARRAY, { .arr = &opt_array_sa }, 0, 0, AV_OPT_FLAG_ENCODING_PARAM },
    { "ba", "bool array", offsetof(OptArray, ba), AV_OPT_TYPE_BOOL | AV_OPT_TYPE_FLAG_ARRAY, { .arr = &opt_array_ba }, -1, 1, AV_OPT_FLAG_ENCODING_PARAM },
    { "sizea", "image size array", offsetof(OptArray, sizea), AV_OPT_TYPE_IMAGE_SIZE | AV_OPT_TYPE_FLAG_ARRAY, { .arr = &opt_array_sizea }, 0, 0, AV_OPT_FLAG_ENCODING_PARAM },
    { "dicta", "dictionary array", offsetof(OptArray, dicta), AV_OPT_TYPE_DICT | AV_OPT_TYPE_FLAG_ARRAY, { .arr = &opt_array_dicta }, 0, 0, AV_OPT_FLAG_ENCODING_PARAM },
    { "chla", "layout array", offsetof(OptArray, chla), AV_OPT_TYPE_CHLAYOUT | AV_OPT_TYPE_FLAG_ARRAY, { .arr = &opt_array_chla }, 0, 0, AV_OPT_FLAG_ENCODING_PARAM },
    { "na", "no default array", offsetof(OptArray, na), AV_OPT_TYPE_INT | AV_OPT_TYPE_FLAG_ARRAY, { .arr = &opt_array_na }, -10, 10, AV_OPT_FLAG_ENCODING_PARAM },
    { NULL },
};

static const AVClass opt_array_class = {
    .class_name = "opt-array",
    .item_name  = av_default_item_name,
    .option     = opt_array_options,
    .version    = LIBAVUTIL_VERSION_INT,
};

static OptArray new_array(void)
{
    OptArray a = { &opt_array_class };
    av_opt_set_defaults(&a);
    return a;
}

static void opt_range_free(AVOptionRange **range)
{
    if (*range) {
        av_freep(&(*range)->str);
        av_freep(range);
    }
}

static int opt_range_query_ranges(AVOptionRanges **ranges_arg, void *obj,
                                  const char *key, int flags)
{
    AVOptionRanges *ranges = NULL;
    AVOptionRange **array = NULL;
    AVOptionRange *lo = NULL, *hi = NULL;

    (void)obj;
    (void)flags;
    if (!strcmp(key, "bad"))
        return AVERROR(EINVAL);

    ranges = av_mallocz(sizeof(*ranges));
    array = av_mallocz(2 * sizeof(*array));
    lo = av_mallocz(sizeof(*lo));
    hi = av_mallocz(sizeof(*hi));
    if (!ranges || !array || !lo || !hi)
        goto fail;

    lo->str = av_strdup("lo");
    hi->str = av_strdup("hi");
    if (!lo->str || !hi->str)
        goto fail;

    lo->value_min = 1;
    lo->value_max = 2;
    lo->component_min = 3;
    lo->component_max = 4;
    lo->is_range = 1;
    hi->value_min = 5;
    hi->value_max = 6;
    hi->component_min = 7;
    hi->component_max = 8;
    hi->is_range = 0;

    array[0] = lo;
    array[1] = hi;
    ranges->range = array;
    ranges->nb_ranges = 1;
    ranges->nb_components = 2;
    *ranges_arg = ranges;
    return 2;

fail:
    opt_range_free(&lo);
    opt_range_free(&hi);
    av_free(array);
    av_free(ranges);
    return AVERROR(ENOMEM);
}

static const AVClass opt_range_class = {
    .class_name = "opt-range",
    .item_name  = av_default_item_name,
    .option     = opt_range_options,
    .version    = LIBAVUTIL_VERSION_INT,
    .query_ranges = opt_range_query_ranges,
};

static OptRange new_range(void)
{
    OptRange r = { &opt_range_class };
    av_opt_set_defaults(&r);
    return r;
}

/* libavutil/opt.c: av_opt_show2() and av_opt_serialize(). */
static char opt_show2_log[65536];
static size_t opt_show2_len;

static void opt_show2_log_callback(void *avcl, int level, const char *fmt, va_list vl)
{
    int written;

    if ((level & 0xff) != AV_LOG_INFO)
        return;
    written = vsnprintf(opt_show2_log + opt_show2_len,
                        sizeof(opt_show2_log) - opt_show2_len, fmt, vl);
    if (written > 0)
        opt_show2_len += FFMIN((size_t)written,
                               sizeof(opt_show2_log) - opt_show2_len - 1);
}

static void opt_show2_record(void *obj, int req_flags, int rej_flags)
{
    int ret;

    opt_show2_len = 0;
    opt_show2_log[0] = 0;
    av_log_set_callback(opt_show2_log_callback);
    ret = av_opt_show2(obj, NULL, req_flags, rej_flags);
    av_log_set_callback(av_log_default_callback);

    printf("optshow2 %d %d %d ", req_flags, rej_flags, ret);
    print_opt_value(opt_show2_log);
    printf("\n");
}

static void opt_serialize_record(const char *record, void *obj, int opt_flags,
                                 int flags, int key_val_sep, int pairs_sep)
{
    char *buffer = NULL;
    int ret = av_opt_serialize(obj, opt_flags, flags, &buffer,
                               (char)key_val_sep, (char)pairs_sep);

    printf("%s %d %d %d %d %d ", record, opt_flags, flags,
           key_val_sep, pairs_sep, ret);
    print_opt_value(ret >= 0 ? buffer : NULL);
    printf("\n");
    av_free(buffer);
}

static void opt_query_print(const char *record, const char *key, int flags,
                            AVOptionRanges *ranges, int ret)
{
    int i, count = ranges ? ranges->nb_ranges * ranges->nb_components : 0;

    printf("%s ", record);
    print_opt_value(key);
    printf(" %d %d %d %d", flags, ret,
           ranges ? ranges->nb_ranges : 0,
           ranges ? ranges->nb_components : 0);
    for (i = 0; i < count; i++) {
        AVOptionRange *range = ranges->range[i];
        printf(" %d %.17g %.17g %.17g %.17g ", range->is_range,
               range->value_min, range->value_max,
               range->component_min, range->component_max);
        print_opt_value(range->str);
    }
    printf("\n");
}

static void opt_query_record(const char *record, void *obj, const char *key,
                             int flags, int use_default)
{
    AVOptionRanges *ranges = NULL;
    int ret = use_default ? av_opt_query_ranges_default(&ranges, obj, key, flags)
                          : av_opt_query_ranges(&ranges, obj, key, flags);

    opt_query_print(record, key, flags, ranges, ret);
    av_opt_freep_ranges(&ranges);
}

static void opt_query_records(void)
{
    static const char *keys[] = {
        "i", "u", "i64", "u64", "f", "d", "q", "flag", "b", "dur",
        "pix", "smp", "vr", "size", "bin", "dict", "ro", "fa", "missing",
    };
    OptTyped t = new_typed();
    OptProbe p;
    OptRange r;
    int i;

    for (i = 0; i < (int)(sizeof(keys) / sizeof(keys[0])); i++) {
        opt_query_record("optquery", &t, keys[i], 0, 0);
        opt_query_record("optquerydef", &t, keys[i], 0, 1);
    }
    opt_query_record("optquery", &t, "i", AV_OPT_MULTI_COMPONENT_RANGE, 0);
    opt_query_record("optquery", &t, "q", AV_OPT_MULTI_COMPONENT_RANGE, 0);
    opt_query_record("optquery", &t, "size", AV_OPT_MULTI_COMPONENT_RANGE, 0);
    opt_query_record("optquery", &t, "i", AV_OPT_SEARCH_FAKE_OBJ, 0);
    av_opt_free(&t);

    p = new_probe();
    av_opt_set_defaults(&p);
    av_opt_set_defaults(&p.child);
    opt_query_record("optquery", &p, "ci", AV_OPT_SEARCH_CHILDREN, 0);
    opt_query_record("optquerydef", &p, "ci", AV_OPT_SEARCH_CHILDREN, 1);
    opt_query_record("optquery", &p, "name", 0, 0);
    opt_query_record("optquery", &p, "i",
                     AV_OPT_SEARCH_CHILDREN | AV_OPT_SEARCH_FAKE_OBJ, 0);
    av_opt_free(&p);
    av_opt_free(&p.child);

    r = new_range();
    opt_query_record("optquery", &r, "n", 0, 0);
    opt_query_record("optquery", &r, "n", AV_OPT_MULTI_COMPONENT_RANGE, 0);
    opt_query_record("optquerydef", &r, "n", 0, 1);
    opt_query_record("optquery", &r, "bad", 0, 0);
    opt_query_record("optquery", &r, "missing", 0, 0);
    opt_show2_record(&r, AV_OPT_FLAG_ENCODING_PARAM, 0);
    av_opt_free(&r);
}

static void optarray_state_tail(OptArray *a, const char *name, int ret)
{
    uint8_t *val = NULL;
    unsigned size = 0;
    int getret = av_opt_get(a, name, 0, &val);
    int sizeret = av_opt_get_array_size(a, name, 0, &size);

    printf(" %d %d %d ", ret, getret, sizeret);
    print_opt_value((const char *)val);
    printf(" %u\n", size);
    av_free(val);
}

static void optarray_set_record(OptArray *a, const char *name, const char *value)
{
    int ret = av_opt_set(a, name, value, 0);

    printf("optarray_set ");
    print_opt_value(name);
    printf(" ");
    print_opt_value(value);
    optarray_state_tail(a, name, ret);
}

static void optarray_setint_record(OptArray *a, const char *name,
                                   unsigned start, unsigned nb,
                                   const int *values, int replace)
{
    int ret;

    printf("optarray_setint ");
    print_opt_value(name);
    printf(" %u %u %d", start, nb, replace);
    for (unsigned i = 0; i < nb; i++)
        printf(" %d", values[i]);
    ret = av_opt_set_array(a, name, replace ? AV_OPT_ARRAY_REPLACE : 0,
                           start, nb, AV_OPT_TYPE_INT, values);
    optarray_state_tail(a, name, ret);
}

static void optarray_setdouble_record(OptArray *a, const char *name,
                                      unsigned start, unsigned nb,
                                      const double *values, int replace)
{
    int ret;

    printf("optarray_setdouble ");
    print_opt_value(name);
    printf(" %u %u %d", start, nb, replace);
    for (unsigned i = 0; i < nb; i++)
        printf(" %.17g", values[i]);
    ret = av_opt_set_array(a, name, replace ? AV_OPT_ARRAY_REPLACE : 0,
                           start, nb, AV_OPT_TYPE_DOUBLE, values);
    optarray_state_tail(a, name, ret);
}

static void optarray_setstring_record(OptArray *a, const char *name,
                                      unsigned start, unsigned nb,
                                      const char *const *values, int replace)
{
    int ret;

    printf("optarray_setstring ");
    print_opt_value(name);
    printf(" %u %u %d", start, nb, replace);
    for (unsigned i = 0; i < nb; i++) {
        printf(" ");
        print_opt_value(values[i]);
    }
    ret = av_opt_set_array(a, name, replace ? AV_OPT_ARRAY_REPLACE : 0,
                           start, nb, AV_OPT_TYPE_STRING, values);
    optarray_state_tail(a, name, ret);
}

static void optarray_setimage_record(OptArray *a, const char *name,
                                     unsigned start, unsigned nb,
                                     const int (*values)[2], int replace)
{
    int ret;

    printf("optarray_setimage ");
    print_opt_value(name);
    printf(" %u %u %d", start, nb, replace);
    for (unsigned i = 0; i < nb; i++)
        printf(" %dx%d", values[i][0], values[i][1]);
    ret = av_opt_set_array(a, name, replace ? AV_OPT_ARRAY_REPLACE : 0,
                           start, nb, AV_OPT_TYPE_IMAGE_SIZE, values);
    optarray_state_tail(a, name, ret);
}

static void optarray_remove_record(OptArray *a, const char *name,
                                   unsigned start, unsigned nb)
{
    int ret = av_opt_set_array(a, name, 0, start, nb, AV_OPT_TYPE_INT, NULL);

    printf("optarray_remove ");
    print_opt_value(name);
    printf(" %u %u", start, nb);
    optarray_state_tail(a, name, ret);
}

static void optarray_size_record(const char *name, OptArray *a)
{
    unsigned size = 0;
    int ret = av_opt_get_array_size(a, name, 0, &size);

    printf("optarray_size ");
    print_opt_value(name);
    printf(" %d %u\n", ret, size);
}

static void optarray_default_record(const char *name, OptArray *a)
{
    uint8_t *val = NULL;
    unsigned size = 0;
    int getret = av_opt_get(a, name, 0, &val);
    int sizeret = av_opt_get_array_size(a, name, 0, &size);

    printf("optarray_default ");
    print_opt_value(name);
    printf(" %d %d ", getret, sizeret);
    print_opt_value((const char *)val);
    printf(" %u\n", size);
    av_free(val);
}

static void optarray_getint_record(const char *record, OptArray *a,
                                   const char *name, unsigned start,
                                   unsigned nb, enum AVOptionType type)
{
    int ret;

    printf("%s ", record);
    print_opt_value(name);
    printf(" %u %u %d", start, nb, type);
    if (type == AV_OPT_TYPE_INT) {
        int out[16] = { 0 };
        ret = av_opt_get_array(a, name, 0, start, nb, type, out);
        printf(" %d", ret);
        for (unsigned i = 0; i < nb; i++)
            printf(" %d", out[i]);
    } else {
        int64_t out[16] = { 0 };
        ret = av_opt_get_array(a, name, 0, start, nb, type, out);
        printf(" %d", ret);
        for (unsigned i = 0; i < nb; i++)
            printf(" %" PRId64, out[i]);
    }
    printf("\n");
}

static void optarray_getdouble_record(OptArray *a, const char *name,
                                      unsigned start, unsigned nb)
{
    double out[16] = { 0 };
    int ret = av_opt_get_array(a, name, 0, start, nb, AV_OPT_TYPE_DOUBLE, out);

    printf("optarray_getdouble ");
    print_opt_value(name);
    printf(" %u %u %d", start, nb, ret);
    for (unsigned i = 0; i < nb; i++)
        printf(" %.17g", out[i]);
    printf("\n");
}

static void optarray_getq_record(OptArray *a, const char *name,
                                 unsigned start, unsigned nb)
{
    AVRational out[16] = { { 0, 0 } };
    int ret = av_opt_get_array(a, name, 0, start, nb, AV_OPT_TYPE_RATIONAL, out);

    printf("optarray_getq ");
    print_opt_value(name);
    printf(" %u %u %d", start, nb, ret);
    for (unsigned i = 0; i < nb; i++)
        printf(" %d/%d", out[i].num, out[i].den);
    printf("\n");
}

static void optarray_getstring_record(OptArray *a, const char *name,
                                      unsigned start, unsigned nb)
{
    char *out[16] = { NULL };
    int ret = av_opt_get_array(a, name, 0, start, nb, AV_OPT_TYPE_STRING, out);

    printf("optarray_getstring ");
    print_opt_value(name);
    printf(" %u %u %d", start, nb, ret);
    for (unsigned i = 0; i < nb; i++) {
        printf(" ");
        print_opt_value(out[i]);
        av_free(out[i]);
    }
    printf("\n");
}

static void optarray_getsize_record(OptArray *a, const char *name,
                                    unsigned start, unsigned nb)
{
    int out[16][2] = { { 0, 0 } };
    int ret = av_opt_get_array(a, name, 0, start, nb, AV_OPT_TYPE_IMAGE_SIZE, out);

    printf("optarray_getsize ");
    print_opt_value(name);
    printf(" %u %u %d", start, nb, ret);
    for (unsigned i = 0; i < nb; i++)
        printf(" %dx%d", out[i][0], out[i][1]);
    printf("\n");
}

static void optarray_geterror_record(const char *record, void *obj,
                                     const char *name, unsigned start,
                                     unsigned nb)
{
    int out[16] = { 0 };
    int ret = av_opt_get_array(obj, name, 0, start, nb, AV_OPT_TYPE_INT, out);

    printf("%s ", record);
    print_opt_value(name);
    printf(" %u %u %d\n", start, nb, ret);
}

static void optarray_pair_state(OptArray *a, const char *name)
{
    uint8_t *val = NULL;
    unsigned size = 0;
    int getret = av_opt_get(a, name, 0, &val);
    int sizeret = av_opt_get_array_size(a, name, 0, &size);

    printf(" %s %d ", name, getret);
    print_opt_value((const char *)val);
    printf(" %d %u", sizeret, size);
    av_free(val);
}

static void optarray_copy_and_free_records(void)
{
    OptArray source = new_array();
    OptArray copy = { &opt_array_class };
    int ret = av_opt_copy(&copy, &source);

    printf("optarray_copy %d", ret);
    optarray_pair_state(&copy, "ia");
    optarray_pair_state(&copy, "sa");
    printf("\n");
    av_opt_free(&copy);
    av_opt_free(&source);

    source = new_array();
    av_opt_free(&source);
    printf("optarray_free");
    optarray_pair_state(&source, "ia");
    optarray_pair_state(&source, "sa");
    printf("\n");
    av_opt_free(&source);
}

static void optarray_isdefault_record(OptArray *a, const char *name)
{
    const AVOption *option = av_opt_find(a, name, NULL, 0, 0);
    int ret = option ? av_opt_is_set_to_default(a, option) : AVERROR_OPTION_NOT_FOUND;

    printf("optarray_isdefault ");
    print_opt_value(name);
    printf(" %d\n", ret);
}

static void optarray_records(void)
{
    static const char *names[] = {
        "ia", "fa", "da", "sa", "ba", "sizea", "dicta", "chla", "na",
    };
    static const int insert_one[] = { 7 };
    static const int replace_one[] = { 9 };
    static const int extend_two[] = { 8, 9 };
    static const int insert_three[] = { 8, 9, 10 };
    static const int bad_one[] = { 99 };
    static const char *string_numbers[] = { "5", "6" };
    static const double double_numbers[] = { 2.9, 3.9 };
    static const char *double_strings[] = { "6.5", "7.5" };
    static const char *string_values[] = { "x", "y" };
    static const int image_values[][2] = { { 1, 2 }, { 3, 4 } };
    static const int image_bad[] = { 1, 2 };
    OptTyped t;
    OptArray a = new_array();
    uint8_t *val = NULL;
    int ret;

    for (unsigned i = 0; i < sizeof(names) / sizeof(names[0]); i++) {
        optarray_default_record(names[i], &a);
        optarray_size_record(names[i], &a);
        optarray_isdefault_record(&a, names[i]);
    }

    optarray_getint_record("optarray_getint", &a, "ia", 0, 2, AV_OPT_TYPE_INT);
    optarray_getint_record("optarray_getint", &a, "ia", 0, 2, AV_OPT_TYPE_INT64);
    optarray_getint_record("optarray_getint", &a, "da", 0, 2, AV_OPT_TYPE_INT64);
    optarray_getint_record("optarray_getint", &a, "sa", 0, 2, AV_OPT_TYPE_INT64);
    optarray_getint_record("optarray_getint", &a, "sizea", 0, 2, AV_OPT_TYPE_INT64);
    optarray_getdouble_record(&a, "ia", 0, 2);
    optarray_getdouble_record(&a, "da", 0, 2);
    optarray_getdouble_record(&a, "sa", 0, 2);
    optarray_getq_record(&a, "ia", 0, 2);
    optarray_getq_record(&a, "da", 0, 2);
    optarray_getq_record(&a, "sizea", 0, 2);
    optarray_getstring_record(&a, "ia", 0, 2);
    optarray_getstring_record(&a, "da", 0, 2);
    optarray_getstring_record(&a, "sa", 0, 2);
    optarray_getstring_record(&a, "sizea", 0, 2);
    optarray_getstring_record(&a, "dicta", 0, 2);
    optarray_getstring_record(&a, "chla", 0, 2);
    optarray_getstring_record(&a, "na", 0, 0);
    optarray_getsize_record(&a, "sizea", 0, 2);
    optarray_geterror_record("optarray_geterror", &a, "ia", 2, 1);
    optarray_geterror_record("optarray_geterror", &a, "ia", 0, 0);
    optarray_geterror_record("optarray_geterror", &a, "ia", 3, 1);

    ret = av_opt_get(&a, "na", AV_OPT_ALLOW_NULL, &val);
    printf("optarray_allow_null %d ", ret);
    print_opt_value((const char *)val);
    printf("\n");
    av_free(val);

    optarray_copy_and_free_records();
    opt_show2_record(&a, AV_OPT_FLAG_ENCODING_PARAM, 0);
    opt_serialize_record("optserialize", &a, 0, 0, '=', ':');
    opt_serialize_record("optserialize", &a, 0,
                         AV_OPT_SERIALIZE_SKIP_DEFAULTS, '=', ':');
    av_opt_free(&a);

    a = new_array();
    optarray_set_record(&a, "ia", "3,4");
    optarray_isdefault_record(&a, "ia");
    optarray_set_record(&a, "ia", "x,4");
    optarray_set_record(&a, "ia", "1,2,3,4,5,6");
    optarray_set_record(&a, "ia", "1,2");
    optarray_isdefault_record(&a, "ia");
    optarray_set_record(&a, "da", "3.5;4.5");
    optarray_set_record(&a, "da", "");
    optarray_set_record(&a, "sa", "3\\,4,5");
    optarray_set_record(&a, "sa", "a,b,c,d");
    optarray_set_record(&a, "fa", "0x2,0x8");
    optarray_set_record(&a, "sizea", "640x480,1x2");
    optarray_set_record(&a, "na", "1,2,3");
    av_opt_free(&a);

    a = new_array();
    optarray_setint_record(&a, "ia", 1, 1, insert_one, 0);
    optarray_setint_record(&a, "ia", 1, 1, replace_one, 1);
    optarray_setint_record(&a, "ia", 1, 2, extend_two, 1);
    optarray_remove_record(&a, "ia", 0, 2);
    optarray_setstring_record(&a, "ia", 0, 2, string_numbers, 0);
    optarray_setdouble_record(&a, "ia", 0, 2, double_numbers, 1);
    optarray_setint_record(&a, "ia", 0, 1, bad_one, 1);
    ret = av_opt_set_array(&a, "ia", 0, 0, 1, AV_OPT_TYPE_IMAGE_SIZE, image_bad);
    printf("optarray_bad_type %d\n", ret);
    optarray_setint_record(&a, "ia", 0, 3, insert_three, 0);
    optarray_remove_record(&a, "ia", 2, 5);
    optarray_setint_record(&a, "ia", 10, 1, insert_one, 0);
    optarray_setdouble_record(&a, "da", 0, 2, double_numbers, 1);
    optarray_setstring_record(&a, "da", 0, 2, double_strings, 1);
    optarray_setstring_record(&a, "sa", 0, 2, string_values, 1);
    optarray_setimage_record(&a, "sizea", 0, 2, image_values, 1);
    av_opt_free(&a);

    t = new_typed();
    {
        unsigned size = 0;
        ret = av_opt_get_array_size(&t, "i", 0, &size);
    }
    printf("optarray_nonarray_size %d\n", ret);
    ret = av_opt_get_array(&t, "i", 0, 0, 1, AV_OPT_TYPE_INT, image_bad);
    printf("optarray_nonarray_get %d\n", ret);
    ret = av_opt_set_array(&t, "i", 0, 0, 1, AV_OPT_TYPE_INT, insert_one);
    printf("optarray_nonarray_set %d\n", ret);
    av_opt_free(&t);
}

static void opt_show_serialize_records(void)
{
    OptTyped t = new_typed();
    OptProbe p;

    opt_show2_record(&t, AV_OPT_FLAG_ENCODING_PARAM, 0);
    opt_show2_record(&t, AV_OPT_FLAG_ENCODING_PARAM, AV_OPT_FLAG_READONLY);
    opt_show2_record(&t, AV_OPT_FLAG_ENCODING_PARAM | AV_OPT_FLAG_READONLY, 0);

    p = new_probe();
    av_opt_set_defaults(&p);
    av_opt_set_defaults(&p.child);
    opt_show2_record(&p, AV_OPT_FLAG_ENCODING_PARAM, 0);
    opt_show2_record(&p, 0, 0);
    av_opt_free(&t);

    t = new_typed();
    opt_serialize_record("optserialize", &t, 0, 0, '=', ':');
    opt_serialize_record("optserialize", &t, AV_OPT_FLAG_ENCODING_PARAM,
                         AV_OPT_SERIALIZE_SKIP_DEFAULTS, '=', ':');
    av_opt_free(&t);

    t = new_typed();
    av_opt_set_int(&t, "i", 4, 0);
    av_opt_set_int(&t, "flag", 5, 0);
    av_opt_set_int(&t, "b", 1, 0);
    av_opt_set_int(&t, "dur", 1234, 0);
    av_opt_set_pixel_fmt(&t, "pix", 2, 0);
    av_opt_set_sample_fmt(&t, "smp", 3, 0);
    av_opt_set_q(&t, "vr", (AVRational){30000, 1001}, 0);
    av_opt_set_image_size(&t, "size", 640, 480, 0);
    {
        const uint8_t bin[] = { 0x00, 0xff, 0x10 };
        av_opt_set_bin(&t, "bin", bin, sizeof(bin), 0);
    }
    {
        AVDictionary *dictionary = NULL;
        av_dict_set(&dictionary, "x", "3", 0);
        av_dict_set(&dictionary, "y", "4", 0);
        av_opt_set_dict_val(&t, "dict", dictionary, 0);
        av_dict_free(&dictionary);
    }
    opt_serialize_record("optserialize", &t, 0, 0, '=', ':');
    opt_serialize_record("optserialize", &t, AV_OPT_FLAG_ENCODING_PARAM,
                         AV_OPT_SERIALIZE_SKIP_DEFAULTS, '=', ':');
    opt_serialize_record("optserialize", &t, AV_OPT_FLAG_READONLY, 0, '=', ':');
    opt_serialize_record("optserialize", &t, AV_OPT_FLAG_READONLY,
                         AV_OPT_SERIALIZE_OPT_FLAGS_EXACT, '=', ':');
    opt_serialize_record("optserialize", &t, AV_OPT_FLAG_ENCODING_PARAM,
                         AV_OPT_SERIALIZE_OPT_FLAGS_EXCLUDE, '=', ':');
    opt_serialize_record("optserialize", &t, 0,
                         AV_OPT_SERIALIZE_OPT_FLAGS_EXCLUDE, '=', ':');
    opt_serialize_record("optserialize", &t, 0, 0, 0, ':');
    opt_serialize_record("optserialize", &t, 0, 0, '=', '=');
    opt_serialize_record("optserialize", &t, 0, 0, '\\', ':');
    opt_serialize_record("optserialize", &t, 0, 0, '=', '\\');
    av_opt_free(&t);

    p = new_probe();
    av_opt_set_defaults(&p);
    av_opt_set_defaults(&p.child);
    av_opt_set(&p, "name", "x=y:z\\w", 0);
    av_opt_set_int(&p.child, "ci", 9, 0);
    opt_serialize_record("optserialize", &p, 0,
                         AV_OPT_SERIALIZE_SEARCH_CHILDREN, '=', ':');
    opt_serialize_record("optserialize", &p, 0,
                         AV_OPT_SERIALIZE_SEARCH_CHILDREN |
                         AV_OPT_SERIALIZE_SKIP_DEFAULTS, '=', ':');
    av_opt_set_int(&p, "i", 3, 0);
    opt_serialize_record("optserialize", &p, AV_OPT_FLAG_ENCODING_PARAM, 0, '=', ':');
    opt_serialize_record("optserialize", &p, AV_OPT_FLAG_ENCODING_PARAM,
                         AV_OPT_SERIALIZE_OPT_FLAGS_EXACT, '=', ':');
    av_opt_free(&p);
    av_opt_free(&p.child);
}

/* av_small_strptime(), av_timegm(), av_parse_time() and av_find_info_tag(). */
static void parseutils_time_records(void)
{
    static const struct { const char *s; const char *fmt; } strptime_cases[] = {
        { "2024-02-29", "%Y-%m-%d" },
        { "2024 - 02 - 29", "%Y - %m - %d" },
        { "20240229", "%Y%m%d" },
        { "2024-13-01", "%Y-%m-%d" },
        { "2024-02-30", "%Y-%m-%d" },
        { "23:59:58", "%H:%M:%S" },
        { "12:34:56 rest", "%T" },
        { "9999:59:59", "%J:%M:%S" },
        { "12345", "%J" },
        { "5:6", "%M:%S" },
        { "Feb 29", "%b %d" },
        { "February 29", "%B %d" },
        { "Sep", "%h" },
        { "janx", "%b" },
        { "Sept", "%B" },
        { "10000", "%Y" },
        { "24", "%H" },
        { "0", "%m" },
        { "13", "%m" },
        { "0", "%d" },
        { "60", "%S" },
        { "%%", "%%" },
        { "%", "%%" },
        { "x", "%q" },
        { "   2024", " %Y" },
        { "x", "%Y" },
        { "2024", "%Y%" },
        { "2024x", "%Y" },
        { "", "%Y" },
        { "12", "%H%M" },
    };
    static const struct { int year, mon, mday, hour, min, sec; } timegm_cases[] = {
        {   70,  0,  1,  0,  0,  0 },
        {   69, 11, 31, 23, 59, 59 },
        {  100,  1, 29, 12,  0,  0 },
        {    0,  0,  1,  0,  0,  0 },
        {-1900,  0,  1,  0,  0,  0 },
        { 8099, 11, 31, 23, 59, 59 },
        {  124,  1, 30,  0,  0,  0 },
        {  124, 12, 32,  0,  0,  0 },
        {   -1,  0,  1,  0,  0,  0 },
        { 9700,  1, 29, 12, 34, 56 },
    };
    static const struct { const char *s; int duration; } parse_time_cases[] = {
        { "01:02:03", 1 }, { "1:2:3.5", 1 }, { "12:34", 1 },
        { "1.5", 1 }, { "-1.5", 1 }, { "0", 1 }, { "-0", 1 },
        { "+5", 1 }, { " 5", 1 }, { "5 ", 1 },
        { "01:02:03.1234567", 1 }, { "00:00:00.0000009", 1 },
        { "1:2:3ms", 1 }, { "1:2:3us", 1 }, { "1:2:3s", 1 },
        { "1:2:3x", 1 }, { "1.5MS", 1 }, { "1:2:3:4", 1 },
        { "", 1 }, { "-", 1 }, { "bad", 1 },
        { "9223372036854.775807", 1 }, { "9223372036854.775808", 1 },
        { "-9223372036854.775807", 1 }, { "-9223372036854.775808", 1 },
        { "9223372036854775808", 1 }, { "-9223372036854775808", 1 },
        { "2024-02-29T12:34:56Z", 0 },
        { "2024-02-29 12:34:56Z", 0 },
        { "2024-02-29t12:34:56z", 0 },
        { "20240229T123456Z", 0 },
        { "2024 - 02 - 29 12:34:56Z", 0 },
        { "2024 - 02 - 29 T 12:34:56Z", 0 },
        { "2024-02-29T12:34:56.123456789Z", 0 },
        { "2024-02-29T12:34:56+02:00", 0 },
        { "2024-02-29T12:34:56-05:30", 0 },
        { "2024-02-29T12:34:56+0530", 0 },
        { "2024-02-29T12:34:56+05", 0 },
        { "2024-02-29T12:34:56+5", 0 },
        { "2024-02-29T12:34:56+25:00", 0 },
        { "2024-02-29T12:34:56+05:60", 0 },
        { "2024-02-29T12:34:56+", 0 },
        { "2024-02-29T12:34:56Zx", 0 },
        { "2024-02-29T12:34:56+05:30Z", 0 },
        { "2024-02-29", 0 },
        { "2024-02-29T12:34Z", 0 },
        { "2024-13-01T12:34:56Z", 0 },
        { "0000-01-01T00:00:00Z", 0 },
        { "9999-12-31T23:59:59Z", 0 },
    };
    static const struct { const char *info; const char *tag; int size; } info_cases[] = {
        { "?foo=bar&baz=qux", "foo", 16 },
        { "?foo=bar&baz=qux", "baz", 16 },
        { "?foo=bar&baz=qux", "nope", 16 },
        { "a=hello+world", "a", 32 },
        { "a=hello", "a", 5 },
        { "a=hello", "a", 1 },
        { "?flag", "flag", 8 },
        { "?flag", "other", 8 },
        { "a=&b=2", "a", 8 },
        { "a=&b=2", "b", 8 },
        { "a=1&&b=2", "b", 8 },
        { "a=1&", "", 8 },
        { "", "", 8 },
        { "?", "", 8 },
        { "a=1&b=2", "", 8 },
        { "a+b=1", "a+b", 8 },
    };

    for (unsigned i = 0; i < sizeof(strptime_cases) / sizeof(*strptime_cases); i++) {
        struct tm tm = {
            .tm_sec = 91, .tm_min = 92, .tm_hour = 93, .tm_mday = 94,
            .tm_mon = 95, .tm_year = 196, .tm_wday = 97, .tm_yday = 98,
            .tm_isdst = 99,
        };
        const char *input = strptime_cases[i].s;
        char *end = av_small_strptime(input, strptime_cases[i].fmt, &tm);
        printf("strptime ");
        print_opt_value(input);
        printf(" ");
        print_hex((const uint8_t *)strptime_cases[i].fmt, (int)strlen(strptime_cases[i].fmt));
        printf(" %d %d %d %d %d %d %d %d %d %d\n",
               end ? (int)(end - input) : -1, tm.tm_sec, tm.tm_min, tm.tm_hour,
               tm.tm_mday, tm.tm_mon, tm.tm_year, tm.tm_wday, tm.tm_yday,
               tm.tm_isdst);
    }

    for (unsigned i = 0; i < sizeof(timegm_cases) / sizeof(*timegm_cases); i++) {
        struct tm tm = {
            .tm_year = timegm_cases[i].year, .tm_mon = timegm_cases[i].mon,
            .tm_mday = timegm_cases[i].mday, .tm_hour = timegm_cases[i].hour,
            .tm_min = timegm_cases[i].min, .tm_sec = timegm_cases[i].sec,
        };
        printf("timegm %d %d %d %d %d %d %" PRId64 "\n",
               timegm_cases[i].year, timegm_cases[i].mon, timegm_cases[i].mday,
               timegm_cases[i].hour, timegm_cases[i].min, timegm_cases[i].sec,
               (int64_t)av_timegm(&tm));
    }

    for (unsigned i = 0; i < sizeof(parse_time_cases) / sizeof(*parse_time_cases); i++) {
        int64_t value;
        int ret = av_parse_time(&value, parse_time_cases[i].s, parse_time_cases[i].duration);
        printf("parsetime %d ", parse_time_cases[i].duration);
        print_opt_value(parse_time_cases[i].s);
        printf(" %d ", ret);
        if (!ret)
            printf("%" PRId64 "\n", value);
        else
            printf("-\n");
    }

    for (unsigned i = 0; i < sizeof(info_cases) / sizeof(*info_cases); i++) {
        char arg[64];
        memset(arg, 'X', sizeof(arg));
        int ret = av_find_info_tag(arg, info_cases[i].size, info_cases[i].tag,
                                   info_cases[i].info);
        printf("infotag ");
        print_opt_value(info_cases[i].info);
        printf(" ");
        print_opt_value(info_cases[i].tag);
        printf(" %d %d ", info_cases[i].size, ret);
        if (*arg)
            print_hex((const uint8_t *)arg, (int)strlen(arg));
        else
            printf("-");
        printf("\n");
    }
}

/* Ratio, video size/rate and color parsers from parseutils.c. */
static void parseutils_records(void)
{
    static const struct { const char *s; int max; } ratios[] = {
        { "16:9", 1001000 }, { "30000:1001", 1001000 },
        { "30000/1001", 1001000 }, { "2.5", 1000 }, { "1e3", 1001000 },
        { "16:9x", 1001000 }, { " 16 : 9", 1001000 }, { "16: 9", 1001000 },
        { "16:9 ", 1001000 }, { "0:0", 1001000 }, { "-3:2", 1001000 },
        { "1/0", 1001000 }, { "abc", 1001000 }, { "", 1001000 },
        { "16:9", 100 }, { "1:2:3", 1001000 }, { "16:9@2", 1001000 },
        { "0x10:2", 1001000 },
    };
    static const char *const sizes[] = {
        "vga", "VGA", "1920x1080", "1920X1080", "1920:1080",
        "1920 1080", "1920x1080x", "1920", "0x0", "-1x100",
        " 640 x 480", "640 480", "640.5x480", "12345x6789", "",
        "1080p", "1920*-1080", " 1920x1080",
    };
    static const char *const rates[] = {
        "ntsc", "pal", "film", "ntsc-film", "30000/1001", "25",
        "29.97", "0/0", "1/0", "-1/2", "0", "abc", "1e3", "16:9",
        "30000:1001", "24/1", "1001/30000", "30000/1001x", "",
    };
    static const struct { const char *s; int slen; } colors[] = {
        { "#ff0000", -1 }, { "ff0000", -1 }, { "0xff0000", -1 },
        { "0Xff0000", -1 }, { "red", -1 }, { "RED", -1 },
        { "AliceBlue", -1 }, { "Darkorange", -1 }, { "notacolor", -1 },
        { "#ff00", -1 }, { "#ff00000", -1 }, { "#ff0000@0.5", -1 },
        { "#ff0000@1", -1 }, { "#ff0000@0", -1 }, { "#ff0000@1.5", -1 },
        { "#ff0000@-0.1", -1 }, { "#ff0000@0x80", -1 },
        { "#ff0000@0x100", -1 }, { "#ff0000@0x", -1 },
        { "#ff0000@abc", -1 }, { "#ff0000@", -1 }, { "ff000000", -1 },
        { "ff000080", -1 }, { "0x11223344", -1 }, { "#11223344", -1 },
        { "", -1 }, { "#", -1 }, { "0x", -1 }, { "12345", -1 },
        { "1234567", -1 }, { "123456789", -1 }, { "#ff0000z", -1 },
        { "#ff0000@0x80extra", -1 }, { "#ff0000@0.5x", -1 },
        { "#ff0000@0.5", 7 }, { "#ff0000@0.5", 8 },
        { "#ff0000@0.5", 10 }, { "0x102030", 4 }, { "red", 2 },
        { "Red", 3 },
    };

    for (unsigned i = 0; i < sizeof(ratios) / sizeof(*ratios); i++) {
        AVRational q = { 0, 0 };
        int ret = av_parse_ratio(&q, ratios[i].s, ratios[i].max, 0, NULL);
        printf("ratio ");
        if (ratios[i].s[0])
            print_hex((const uint8_t *)ratios[i].s, (int)strlen(ratios[i].s));
        else
            printf("-");
        printf(" %d %d %d %d\n", ratios[i].max, ret, q.num, q.den);
    }
    for (unsigned i = 0; i < sizeof(sizes) / sizeof(*sizes); i++) {
        int width = 0, height = 0;
        int ret = av_parse_video_size(&width, &height, sizes[i]);
        printf("vsize ");
        if (sizes[i][0])
            print_hex((const uint8_t *)sizes[i], (int)strlen(sizes[i]));
        else
            printf("-");
        printf(" %d %d %d\n", ret, width, height);
    }
    for (unsigned i = 0; i < sizeof(rates) / sizeof(*rates); i++) {
        AVRational rate = { 0, 0 };
        int ret = av_parse_video_rate(&rate, rates[i]);
        printf("vrate ");
        if (rates[i][0])
            print_hex((const uint8_t *)rates[i], (int)strlen(rates[i]));
        else
            printf("-");
        printf(" %d %d %d\n", ret, rate.num, rate.den);
    }
    for (unsigned i = 0; i < sizeof(colors) / sizeof(*colors); i++) {
        uint8_t rgba[4] = { 0, 0, 0, 0 };
        int ret = av_parse_color(rgba, colors[i].s, colors[i].slen, NULL);
        printf("color ");
        if (colors[i].s[0])
            print_hex((const uint8_t *)colors[i].s, (int)strlen(colors[i].s));
        else
            printf("-");
        printf(" %d %d %02x%02x%02x%02x\n", colors[i].slen, ret,
               rgba[0], rgba[1], rgba[2], rgba[3]);
    }
    for (int i = -1; i <= 140; i++) {
        const uint8_t *rgb = NULL;
        const char *name = av_get_known_color_name(i, &rgb);
        printf("colorname %d ", i);
        if (name) {
            print_hex((const uint8_t *)name, (int)strlen(name));
            printf(" %02x%02x%02x\n", rgb[0], rgb[1], rgb[2]);
        } else {
            printf("- ------\n");
        }
    }
}

static void samplefmt_alloc_record(const char *tag, int array_alloc,
                                   int channels, int samples, int fmt, int align)
{
    uint8_t *single[8] = { 0 };
    uint8_t **allocated = NULL;
    uint8_t **planes = single;
    int linesize = -1;
    int ret, plane_count, block_align, data_size;

    if (array_alloc) {
        ret = av_samples_alloc_array_and_samples(&allocated, &linesize,
                                                  channels, samples, fmt, align);
        if (allocated)
            planes = allocated;
    } else {
        ret = av_samples_alloc(planes, &linesize, channels, samples, fmt, align);
    }

    printf("%s %d %d %d %d %d %d", tag, channels, samples, fmt, align, ret,
           linesize);
    if (ret >= 0) {
        plane_count = av_sample_fmt_is_planar(fmt) ? channels : 1;
        block_align = av_get_bytes_per_sample(fmt) *
                      (av_sample_fmt_is_planar(fmt) ? 1 : channels);
        data_size = samples * block_align;
        printf(" %d", plane_count);
        for (int ch = 0; ch < plane_count; ch++) {
            printf(" %d ", (int)(planes[ch] - planes[0]));
            print_hex(planes[ch], data_size);
        }
        av_freep(&planes[0]);
    } else {
        printf(" 0");
    }
    printf("\n");
    if (array_alloc)
        av_freep(&allocated);
}

/* libavutil/samplefmt.h: identifiers, metadata queries, format strings, buffer
 * sizes, and the fill/alloc/copy/silence helpers. */
static void samplefmt_records(void)
{
#define SFMT_ID(name) printf("sfmtid %s %d\n", #name, (int)AV_SAMPLE_FMT_##name)
    SFMT_ID(NONE);
    SFMT_ID(U8);
    SFMT_ID(S16);
    SFMT_ID(S32);
    SFMT_ID(FLT);
    SFMT_ID(DBL);
    SFMT_ID(U8P);
    SFMT_ID(S16P);
    SFMT_ID(S32P);
    SFMT_ID(FLTP);
    SFMT_ID(DBLP);
    SFMT_ID(S64);
    SFMT_ID(S64P);
    SFMT_ID(DSD);
    SFMT_ID(NB);
#undef SFMT_ID

    for (int fmt = -2; fmt <= AV_SAMPLE_FMT_NB + 1; fmt++) {
        printf("sfmt %d ", fmt);
        print_opt_value(av_get_sample_fmt_name(fmt));
        printf(" %d %d %d %d %d\n", av_get_bytes_per_sample(fmt),
               av_sample_fmt_is_planar(fmt), av_get_packed_sample_fmt(fmt),
               av_get_planar_sample_fmt(fmt), av_get_alt_sample_fmt(fmt, 1));
    }

    static const char *const names[] = {
        "u8", "s16", "s32", "flt", "dbl", "u8p", "s16p", "s32p", "fltp",
        "dblp", "s64", "s64p", "dsd", "U8", "S16P", "bogus", "",
        "u8p ",
    };
    for (unsigned i = 0; i < sizeof(names) / sizeof(*names); i++) {
        printf("sfmtname ");
        print_opt_value(names[i]);
        printf(" %d\n", av_get_sample_fmt(names[i]));
    }

    static const struct { int fmt, size; } strings[] = {
        { -2, 16 }, { -1, 16 }, { 0, 16 }, { 1, 16 }, { 9, 16 },
        { 12, 16 }, { 13, 16 }, { 100, 16 }, { 1, 0 }, { 1, 1 },
        { 1, 5 }, { 1, 12 }, { 1, 13 },
    };
    for (unsigned i = 0; i < sizeof(strings) / sizeof(*strings); i++) {
        char buf[16];
        char *ret;
        memset(buf, 0xAA, sizeof(buf));
        ret = av_get_sample_fmt_string(buf, strings[i].size, strings[i].fmt);
        printf("sfmtstr %d %d %d ", strings[i].fmt, strings[i].size,
               ret == buf);
        print_hex((const uint8_t *)buf, sizeof(buf));
        printf("\n");
    }

    static const struct { int channels, samples, fmt, align, null_linesize; } buffers[] = {
        { 2, 1024, AV_SAMPLE_FMT_U8, 0, 0 },
        { 1, 33, AV_SAMPLE_FMT_U8, 0, 0 },
        { 2, 1000, AV_SAMPLE_FMT_U8, 32, 0 },
        { 2, 1000, AV_SAMPLE_FMT_S16P, 32, 0 },
        { 1, 1, AV_SAMPLE_FMT_U8, 3, 0 },
        { 2, 2, AV_SAMPLE_FMT_U8, 3, 0 },
        { 2, 2, AV_SAMPLE_FMT_S16P, 1, 0 },
        { 0, 10, AV_SAMPLE_FMT_U8, 1, 0 },
        { 1, 0, AV_SAMPLE_FMT_U8, 1, 0 },
        { 1, 10, AV_SAMPLE_FMT_NONE, 1, 0 },
        { 1, 10, AV_SAMPLE_FMT_NB, 1, 0 },
        { 1, INT_MAX - 30, AV_SAMPLE_FMT_U8, 0, 0 },
        { INT_MAX, 2, AV_SAMPLE_FMT_U8, 1, 0 },
        { 2, INT_MAX / 2, AV_SAMPLE_FMT_U8, 32, 0 },
        { 1, 1024, AV_SAMPLE_FMT_DSD, 32, 0 },
        { 3, 100, AV_SAMPLE_FMT_S64P, 64, 0 },
        { 2, 1000, AV_SAMPLE_FMT_U8, 32, 1 },
    };
    for (unsigned i = 0; i < sizeof(buffers) / sizeof(*buffers); i++) {
        int linesize = -1;
        int ret = av_samples_get_buffer_size(
            buffers[i].null_linesize ? NULL : &linesize, buffers[i].channels,
            buffers[i].samples, buffers[i].fmt, buffers[i].align);
        printf("sfmtbuf %d %d %d %d %d %d %d\n", buffers[i].channels,
               buffers[i].samples, buffers[i].fmt, buffers[i].align, ret,
               buffers[i].null_linesize, linesize);
    }

    static const struct { int channels, samples, fmt, align, null_buf; } fills[] = {
        { 2, 10, AV_SAMPLE_FMT_U8, 1, 0 },
        { 2, 10, AV_SAMPLE_FMT_S16P, 1, 0 },
        { 2, 10, AV_SAMPLE_FMT_U8, 32, 0 },
        { 3, 5, AV_SAMPLE_FMT_S64P, 64, 0 },
        { 0, 10, AV_SAMPLE_FMT_U8, 1, 0 },
        { 2, 10, AV_SAMPLE_FMT_U8, 1, 1 },
    };
    for (unsigned i = 0; i < sizeof(fills) / sizeof(*fills); i++) {
        uint8_t data[4096];
        uint8_t *planes[8] = { 0 };
        int linesize = -1;
        int plane_count;
        int ret;

        memset(data, 0xAA, sizeof(data));
        ret = av_samples_fill_arrays(planes, &linesize,
                                     fills[i].null_buf ? NULL : data,
                                     fills[i].channels, fills[i].samples,
                                     fills[i].fmt, fills[i].align);
        printf("sfmtfill %d %d %d %d %d %d %d", fills[i].channels,
               fills[i].samples, fills[i].fmt, fills[i].align,
               fills[i].null_buf, ret, linesize);
        plane_count = ret < 0 ? 0 :
                      av_sample_fmt_is_planar(fills[i].fmt) ?
                      fills[i].channels : 1;
        for (int ch = 0; ch < plane_count; ch++)
            printf(" %d", planes[ch] ? (int)(planes[ch] - data) : -1);
        printf("\n");
    }

    samplefmt_alloc_record("sfmtalloc", 0, 2, 10, AV_SAMPLE_FMT_U8, 1);
    samplefmt_alloc_record("sfmtalloc", 0, 2, 10, AV_SAMPLE_FMT_U8, 32);
    samplefmt_alloc_record("sfmtalloc", 0, 2, 10, AV_SAMPLE_FMT_S16P, 32);
    samplefmt_alloc_record("sfmtalloc", 0, 3, 5, AV_SAMPLE_FMT_FLTP, 1);
    samplefmt_alloc_record("sfmtalloc", 0, 1, 4, AV_SAMPLE_FMT_DSD, 1);
    samplefmt_alloc_record("sfmtalloc", 0, 2, 10, AV_SAMPLE_FMT_S64P, 64);
    samplefmt_alloc_record("sfmtalloc", 0, 0, 10, AV_SAMPLE_FMT_U8, 1);
    samplefmt_alloc_record("sfmtalloc", 0, 1, 0, AV_SAMPLE_FMT_U8, 1);
    samplefmt_alloc_record("sfmtallocarr", 1, 2, 10, AV_SAMPLE_FMT_S16P, 32);
    samplefmt_alloc_record("sfmtallocarr", 1, 2, 10, AV_SAMPLE_FMT_U8, 1);

    {
        uint8_t *dst[8] = { 0 }, *src[8] = { 0 };
        int linesize = 0;
        int ret;

        av_samples_alloc(src, &linesize, 2, 8, AV_SAMPLE_FMT_S16P, 1);
        av_samples_alloc(dst, &linesize, 2, 8, AV_SAMPLE_FMT_S16P, 1);
        for (int ch = 0; ch < 2; ch++)
            for (int i = 0; i < 16; i++)
                src[ch][i] = (uint8_t)(ch * 16 + i);
        ret = av_samples_copy(dst, src, 2, 3, 4, 2, AV_SAMPLE_FMT_S16P);
        printf("sfmtcopy %d %d", ret, linesize);
        for (int ch = 0; ch < 2; ch++) {
            printf(" ");
            print_hex(dst[ch], 16);
        }
        printf("\n");
        av_freep(&dst[0]);
        av_freep(&src[0]);
    }

    static const struct { int fmt, offset, samples; } silences[] = {
        { AV_SAMPLE_FMT_U8P, 1, 2 },
        { AV_SAMPLE_FMT_S16P, 2, 3 },
        { AV_SAMPLE_FMT_DSD, 1, 2 },
        { AV_SAMPLE_FMT_FLT, 1, 2 },
    };
    for (unsigned i = 0; i < sizeof(silences) / sizeof(*silences); i++) {
        uint8_t *planes[8] = { 0 };
        int linesize = 0;
        int ret;
        int planar = av_sample_fmt_is_planar(silences[i].fmt);
        int plane_count = planar ? 2 : 1;
        int block_align = av_get_bytes_per_sample(silences[i].fmt) *
                          (planar ? 1 : 2);
        int data_size = 6 * block_align;

        av_samples_alloc(planes, &linesize, 2, 6, silences[i].fmt, 1);
        memset(planes[0], 0x11, linesize * plane_count);
        ret = av_samples_set_silence(planes, silences[i].offset,
                                     silences[i].samples, 2, silences[i].fmt);
        printf("sfmtsilence %d %d %d %d %d", silences[i].fmt,
               silences[i].offset, silences[i].samples, ret, linesize);
        for (int ch = 0; ch < plane_count; ch++) {
            printf(" ");
            print_hex(planes[ch], data_size);
        }
        printf("\n");
        av_freep(&planes[0]);
    }
}

static void print_pix_comp(const AVComponentDescriptor *comp)
{
    printf(" %d %d %d %d %d", comp->plane, comp->step, comp->offset,
           comp->shift, comp->depth);
}

/* libavutil/pixdesc.c: the catalog, name lookup and derived helpers. */
static void pixdesc_records(void)
{
    static const char *const extra_lookups[] = {
        "yuv420p", "rgb24", "gray", "gray8", "y8", "bgra", "rgb32", "bgr32",
        "argb", "rgba", "none", "bogus", "yuv420p10", "yuv420p10le",
        "yuv420p10be", "gbrp", "xyz12", "xyz12le", "monow", "pal8", "",
    };

    for (unsigned i = 0; i < sizeof(extra_lookups) / sizeof(*extra_lookups); i++) {
        printf("pixlookup ");
        print_opt_value(extra_lookups[i]);
        printf(" %d\n", av_get_pix_fmt(extra_lookups[i]));
    }

    for (int i = 0; i < AV_PIX_FMT_NB; i++) {
        const AVPixFmtDescriptor *desc = av_pix_fmt_desc_get(i);
        int h_shift = -1, v_shift = -1;
        int chroma_ret;

        printf("pixlookup ");
        print_opt_value(desc->name);
        printf(" %d\n", av_get_pix_fmt(desc->name));
        if (desc->alias) {
            char aliases[128];
            char *save = NULL;
            av_strlcpy(aliases, desc->alias, sizeof(aliases));
            for (char *alias = av_strtok(aliases, ",", &save); alias;
                 alias = av_strtok(NULL, ",", &save)) {
                printf("pixlookup ");
                print_opt_value(alias);
                printf(" %d\n", av_get_pix_fmt(alias));
            }
        }

        printf("pixdesc %d ", i);
        print_opt_value(av_get_pix_fmt_name(i));
        printf(" %d %d %d %d", desc->nb_components, desc->log2_chroma_w,
               desc->log2_chroma_h, (int)desc->flags);
        for (int c = 0; c < 4; c++)
            print_pix_comp(&desc->comp[c]);
        printf(" ");
        print_opt_value(desc->alias);
        chroma_ret = av_pix_fmt_get_chroma_sub_sample(i, &h_shift, &v_shift);
        printf(" %d %d %d %d %d %d %d %d\n",
               av_get_bits_per_pixel(desc), av_get_padded_bits_per_pixel(desc),
               av_pix_fmt_count_planes(i), chroma_ret, h_shift, v_shift,
               av_pix_fmt_swap_endianness(i), av_pix_fmt_desc_get_id(desc));
    }

    {
        static const int ids[] = { -1, AV_PIX_FMT_NB, INT_MIN, INT_MAX };
        for (unsigned i = 0; i < sizeof(ids) / sizeof(*ids); i++)
            printf("pixget %d %d\n", ids[i], av_pix_fmt_desc_get(ids[i]) != NULL);
    }

    {
        const AVPixFmtDescriptor *desc = NULL;
        int count = 0;
        while ((desc = av_pix_fmt_desc_next(desc))) {
            printf("pixnext %d ", count);
            print_opt_value(desc->name);
            printf("\n");
            count++;
        }
        printf("pixnextend %d\n", count);
    }
}

static void image_line_fill(uint8_t storage[4][1024], int linesize)
{
    for (int p = 0; p < 4; p++)
        for (int i = 0; i < 1024; i++)
            storage[p][i] = (uint8_t)(7 + p * 61 + i * 13 +
                                     (i / linesize) * 29);
}

static void image_line_read_record(int fmt, int x, int y, int c, int w,
                                   int pal, int elem)
{
    const AVPixFmtDescriptor *desc = av_pix_fmt_desc_get(fmt);
    uint8_t storage[4][1024];
    const uint8_t *data[4] = { storage[0], storage[1], storage[2], storage[3] };
    int linesize[4] = { 64, 64, 64, 64 };
    uint16_t dst16[64] = { 0 };
    uint32_t dst32[64] = { 0 };

    image_line_fill(storage, 64);
    if (elem == 4)
        av_read_image_line2(dst32, data, linesize, desc, x, y, c, w, pal, 4);
    else
        av_read_image_line(dst16, data, linesize, desc, x, y, c, w, pal);

    printf("imgread %d %d %d %d %d %d %d", fmt, x, y, c, w, pal, elem);
    for (int i = 0; i < w; i++)
        printf(" %08x", elem == 4 ? dst32[i] : dst16[i]);
    printf("\n");
}

static void image_line_write_record(int fmt, int x, int y, int c, int w,
                                    int elem, const uint32_t *values)
{
    const AVPixFmtDescriptor *desc = av_pix_fmt_desc_get(fmt);
    uint8_t storage[4][1024] = {{ 0 }};
    uint8_t *write_data[4] = { storage[0], storage[1], storage[2], storage[3] };
    const uint8_t *read_data[4] = { storage[0], storage[1], storage[2], storage[3] };
    int linesize[4] = { 64, 64, 64, 64 };
    uint16_t src16[64], dst16[64] = { 0 };
    uint32_t src32[64], dst32[64] = { 0 };
    int plane = desc->comp[c].plane;

    for (int i = 0; i < w; i++) {
        src16[i] = (uint16_t)values[i];
        src32[i] = values[i];
    }
    if (elem == 4)
        av_write_image_line2(src32, write_data, linesize, desc, x, y, c, w, 4);
    else
        av_write_image_line(src16, write_data, linesize, desc, x, y, c, w);

    printf("imgwrite %d %d %d %d %d %d ", fmt, x, y, c, w, elem);
    print_hex(storage[plane] + y * linesize[plane], 32);
    if (elem == 4)
        av_read_image_line2(dst32, read_data, linesize, desc, x, y, c, w, 0, 4);
    else
        av_read_image_line(dst16, read_data, linesize, desc, x, y, c, w, 0);
    for (int i = 0; i < w; i++)
        printf(" %08x", elem == 4 ? dst32[i] : dst16[i]);
    printf("\n");
}

/* libavutil/pixdesc.c: image-line access, color metadata names and chroma
 * positions. */
static void image_and_color_records(void)
{
    static const struct { int fmt, x, y, c, w, pal, elem; } reads[] = {
        { AV_PIX_FMT_YUV420P,    0, 0, 0, 4, 0, 2 },
        { AV_PIX_FMT_YUV420P,    2, 1, 1, 3, 0, 2 },
        { AV_PIX_FMT_RGB24,      1, 0, 0, 3, 0, 2 },
        { AV_PIX_FMT_RGB24,      1, 0, 1, 3, 0, 2 },
        { AV_PIX_FMT_RGBA,       1, 0, 3, 3, 0, 2 },
        { AV_PIX_FMT_YUV420P10LE,1, 1, 0, 3, 0, 2 },
        { AV_PIX_FMT_YUV420P10BE,1, 1, 2, 3, 0, 2 },
        { AV_PIX_FMT_RGB48LE,    0, 0, 1, 2, 0, 2 },
        { AV_PIX_FMT_RGB48BE,    0, 0, 2, 2, 0, 2 },
        { AV_PIX_FMT_MONOWHITE,  3, 0, 0, 8, 0, 2 },
        { AV_PIX_FMT_MONOBLACK,  5, 1, 0, 6, 0, 2 },
        { AV_PIX_FMT_BGR4,       1, 0, 1, 5, 0, 2 },
        { AV_PIX_FMT_PAL8,       0, 0, 0, 4, 1, 2 },
        { AV_PIX_FMT_PAL8,       0, 0, 0, 4, 0, 2 },
        { AV_PIX_FMT_XV30BE,     0, 0, 1, 3, 0, 2 },
        { AV_PIX_FMT_XV30BE,     0, 0, 3, 3, 0, 2 },
        { AV_PIX_FMT_XV30LE,     1, 0, 0, 3, 0, 2 },
        { AV_PIX_FMT_XV30LE,     1, 0, 3, 3, 0, 2 },
        { AV_PIX_FMT_GRAY32LE,   1, 0, 0, 2, 0, 4 },
        { AV_PIX_FMT_RGBAF32LE,  1, 0, 3, 2, 0, 4 },
        { AV_PIX_FMT_XYZ12LE,    1, 0, 0, 2, 0, 2 },
    };
    for (unsigned i = 0; i < sizeof(reads) / sizeof(*reads); i++)
        image_line_read_record(reads[i].fmt, reads[i].x, reads[i].y,
                               reads[i].c, reads[i].w, reads[i].pal,
                               reads[i].elem);

    static const uint32_t bytes3[] = { 5, 6, 7 };
    static const uint32_t rgb3[] = { 10, 20, 30 };
    static const uint32_t ten3[] = { 0x001, 0x3ff, 0x200 };
    static const uint32_t wide2[] = { 0x1234, 0xabcd };
    static const uint32_t mono8[] = { 1, 0, 1, 1, 0, 1, 0, 0 };
    static const uint32_t mono6[] = { 1, 0, 1, 1, 0, 1 };
    static const uint32_t bits5[] = { 1, 0, 1, 1, 0 };
    static const uint32_t pal4[] = { 1, 2, 3, 4 };
    static const uint32_t three[] = { 1, 2, 3 };
    static const uint32_t le3[] = { 0x101, 0x202, 0x303 };
    static const uint32_t alpha3[] = { 1, 2, 3 };
    static const uint32_t deep2[] = { 0x12345678, 0x9abcdef0 };
    static const uint32_t f32_2[] = { 0x3f800000, 0x40000000 };
    static const uint32_t xyz2[] = { 0x123, 0xabc };
    static const struct { int fmt, x, y, c, w, elem;
                          const uint32_t *values; } writes[] = {
        { AV_PIX_FMT_YUV420P,    1, 1, 1, 3, 2, bytes3 },
        { AV_PIX_FMT_RGB24,      0, 0, 2, 3, 2, rgb3 },
        { AV_PIX_FMT_YUV420P10LE,1, 0, 0, 3, 2, ten3 },
        { AV_PIX_FMT_YUV420P10BE,1, 0, 0, 3, 2, ten3 },
        { AV_PIX_FMT_RGB48BE,    0, 0, 2, 2, 2, wide2 },
        { AV_PIX_FMT_MONOWHITE,  2, 0, 0, 8, 2, mono8 },
        { AV_PIX_FMT_MONOBLACK,  5, 1, 0, 6, 2, mono6 },
        { AV_PIX_FMT_BGR4,       1, 0, 1, 5, 2, bits5 },
        { AV_PIX_FMT_PAL8,       0, 0, 0, 4, 2, pal4 },
        { AV_PIX_FMT_XV30BE,     0, 0, 1, 3, 2, three },
        { AV_PIX_FMT_XV30BE,     0, 0, 3, 3, 2, alpha3 },
        { AV_PIX_FMT_XV30LE,     1, 0, 0, 3, 2, le3 },
        { AV_PIX_FMT_XV30LE,     1, 0, 3, 3, 2, alpha3 },
        { AV_PIX_FMT_GRAY32LE,   1, 0, 0, 2, 4, deep2 },
        { AV_PIX_FMT_RGBAF32LE,  1, 0, 3, 2, 4, f32_2 },
        { AV_PIX_FMT_XYZ12LE,    0, 0, 0, 2, 2, xyz2 },
    };
    for (unsigned i = 0; i < sizeof(writes) / sizeof(*writes); i++)
        image_line_write_record(writes[i].fmt, writes[i].x, writes[i].y,
                                writes[i].c, writes[i].w, writes[i].elem,
                                writes[i].values);

    for (int i = -2; i < AVCOL_RANGE_NB + 2; i++) {
        printf("colrange %d ", i);
        print_opt_value(av_color_range_name(i));
        printf("\n");
    }
    for (int i = -2; i < AVCOL_PRI_NB + 2; i++) {
        printf("colpri %d ", i);
        print_opt_value(av_color_primaries_name(i));
        printf("\n");
    }
    for (int i = 254; i < AVCOL_PRI_EXT_NB + 2; i++) {
        printf("colpri %d ", i);
        print_opt_value(av_color_primaries_name(i));
        printf("\n");
    }
    for (int i = -2; i < AVCOL_TRC_NB + 2; i++) {
        printf("coltrc %d ", i);
        print_opt_value(av_color_transfer_name(i));
        printf("\n");
    }
    for (int i = 254; i < AVCOL_TRC_EXT_NB + 2; i++) {
        printf("coltrc %d ", i);
        print_opt_value(av_color_transfer_name(i));
        printf("\n");
    }
    for (int i = -2; i < AVCOL_SPC_NB + 2; i++) {
        printf("colspc %d ", i);
        print_opt_value(av_color_space_name(i));
        printf("\n");
    }
    for (int i = -2; i < AVCHROMA_LOC_NB + 2; i++) {
        printf("colloc %d ", i);
        print_opt_value(av_chroma_location_name(i));
        printf("\n");
    }
    for (int i = -2; i < AVALPHA_MODE_NB + 2; i++) {
        printf("colalpha %d ", i);
        print_opt_value(av_alpha_mode_name(i));
        printf("\n");
    }

    static const char *const names[] = {
        "unknown", "tv", "pc", "reserved", "bt709", "bt470m", "bt470bg",
        "smpte170m", "smpte240m", "film", "bt2020", "smpte428",
        "smpte431", "smpte432", "ebu3213", "vgamut", "linear", "log100",
        "log316", "iec61966-2-4", "bt1361e", "iec61966-2-1", "bt2020-10",
        "bt2020-12", "smpte2084", "arib-std-b67", "vlog", "gbr", "fcc",
        "ycgco", "bt2020nc", "bt2020c", "smpte2085", "chroma-derived-nc",
        "chroma-derived-c", "ictcp", "ipt-c2", "ycgco-re", "ycgco-ro",
        "unspecified", "left", "center", "topleft", "top", "bottomleft",
        "bottom", "premultiplied", "straight", "bogus", "", "BT709",
        "tv ",
    };
    for (unsigned i = 0; i < sizeof(names) / sizeof(*names); i++) {
        printf("colfromrange ");
        print_opt_value(names[i]);
        printf(" %d\n", av_color_range_from_name(names[i]));
        printf("colfrompri ");
        print_opt_value(names[i]);
        printf(" %d\n", av_color_primaries_from_name(names[i]));
        printf("colfromtrc ");
        print_opt_value(names[i]);
        printf(" %d\n", av_color_transfer_from_name(names[i]));
        printf("colfromspc ");
        print_opt_value(names[i]);
        printf(" %d\n", av_color_space_from_name(names[i]));
        printf("colfromloc ");
        print_opt_value(names[i]);
        printf(" %d\n", av_chroma_location_from_name(names[i]));
        printf("colfromalpha ");
        print_opt_value(names[i]);
        printf(" %d\n", av_alpha_mode_from_name(names[i]));
    }

    for (int i = -1; i < AVCHROMA_LOC_NB + 1; i++) {
        int xpos = -999, ypos = -999;
        int ret = av_chroma_location_enum_to_pos(&xpos, &ypos, i);
        printf("chromapos %d %d %d %d\n", i, ret, xpos, ypos);
    }
    static const int positions[][2] = {
        { 0, 0 }, { 0, 128 }, { 128, 0 }, { 128, 128 }, { 0, 256 },
        { 128, 256 }, { 256, 128 }, { -1, 0 }, { 0, -1 }, { 999, 999 },
        { 128, 384 },
    };
    for (unsigned i = 0; i < sizeof(positions) / sizeof(*positions); i++)
        printf("chromaposrev %d %d %d\n", positions[i][0], positions[i][1],
               av_chroma_location_pos_to_enum(positions[i][0], positions[i][1]));
}

/* libavutil/pixdesc.c: the loss flags and the two-format chooser. */
static void pixfmt_loss_records(void)
{
    static const int formats[] = {
        AV_PIX_FMT_YUV420P,     AV_PIX_FMT_YUV422P,    AV_PIX_FMT_YUV444P,
        AV_PIX_FMT_YUVJ420P,    AV_PIX_FMT_RGB24,      AV_PIX_FMT_RGBA,
        AV_PIX_FMT_GRAY8,       AV_PIX_FMT_GRAY16LE,   AV_PIX_FMT_PAL8,
        AV_PIX_FMT_YUV420P10LE, AV_PIX_FMT_RGB48LE,    AV_PIX_FMT_XYZ12LE,
        AV_PIX_FMT_GBRP,        AV_PIX_FMT_YUVA420P,   AV_PIX_FMT_VAAPI,
        AV_PIX_FMT_YUV444P16BE, AV_PIX_FMT_RGBAF32LE, AV_PIX_FMT_MONOWHITE,
        AV_PIX_FMT_NONE,        AV_PIX_FMT_NB,
    };

    for (unsigned d = 0; d < sizeof(formats) / sizeof(*formats); d++)
        for (unsigned s = 0; s < sizeof(formats) / sizeof(*formats); s++)
            for (int alpha = 0; alpha <= 1; alpha++)
                printf("pixloss %d %d %d %d\n", formats[d], formats[s],
                       alpha,
                       av_get_pix_fmt_loss(formats[d], formats[s], alpha));

    static const int best_formats[] = {
        AV_PIX_FMT_YUV420P, AV_PIX_FMT_YUV422P, AV_PIX_FMT_RGB24,
        AV_PIX_FMT_RGBA, AV_PIX_FMT_GRAY8, AV_PIX_FMT_PAL8,
        AV_PIX_FMT_YUV420P10LE, AV_PIX_FMT_VAAPI,
    };
    static const int masks[] = { 0, FF_LOSS_ALPHA, 0xFF };
    for (unsigned d1 = 0; d1 < sizeof(best_formats) / sizeof(*best_formats); d1++)
        for (unsigned d2 = 0; d2 < sizeof(best_formats) / sizeof(*best_formats); d2++)
            for (unsigned s = 0; s < sizeof(best_formats) / sizeof(*best_formats); s++)
                for (int alpha = 0; alpha <= 1; alpha++)
                    for (unsigned m = 0; m < sizeof(masks) / sizeof(*masks); m++) {
                        int loss = masks[m];
                        int best = av_find_best_pix_fmt_of_2(
                            best_formats[d1], best_formats[d2],
                            best_formats[s], alpha, &loss);
                        printf("pixbest %d %d %d %d %d %d %d\n",
                               best_formats[d1], best_formats[d2],
                               best_formats[s], alpha, masks[m], best, loss);
                    }

    static const struct { int dst1, dst2, src, alpha; } nulls[] = {
        { AV_PIX_FMT_NONE, AV_PIX_FMT_RGB24, AV_PIX_FMT_RGB24, 0 },
        { AV_PIX_FMT_RGB24, AV_PIX_FMT_NONE, AV_PIX_FMT_RGB24, 1 },
        { AV_PIX_FMT_NONE, AV_PIX_FMT_NONE, AV_PIX_FMT_GRAY8, 0 },
        { AV_PIX_FMT_RGB24, AV_PIX_FMT_GRAY8, AV_PIX_FMT_RGBA, 1 },
    };
    for (unsigned i = 0; i < sizeof(nulls) / sizeof(*nulls); i++)
        printf("pixbestnull %d %d %d %d %d\n", nulls[i].dst1,
               nulls[i].dst2, nulls[i].src, nulls[i].alpha,
               av_find_best_pix_fmt_of_2(nulls[i].dst1, nulls[i].dst2,
                                         nulls[i].src, nulls[i].alpha, NULL));
}

/* libavutil/pixdesc.c: the fixed-width pixel-format string formatter. */
static void pixfmt_string_records(void)
{
    static const struct { int fmt, size; } strings[] = {
        { -2, 64 }, { -1, 64 }, { 0, 64 },  { 1, 64 },   { 2, 64 },
        { 8, 64 },  { 11, 64 }, { 12, 64 }, { 29, 64 },  { 30, 64 },
        { 34, 64 }, { 199, 64 }, { 269, 64 },
        { -1, 0 },  { 0, 0 },   { 0, 1 },   { 0, 5 },    { 0, 11 },
        { 0, 12 },  { 0, 16 },  { 0, 29 },  { 0, 30 },   { 0, 31 },
    };
    for (unsigned i = 0; i < sizeof(strings) / sizeof(*strings); i++) {
        char buf[64];
        char *ret;
        memset(buf, 0xAA, sizeof(buf));
        ret = av_get_pix_fmt_string(buf, strings[i].size, strings[i].fmt);
        printf("pixstr %d %d %d ", strings[i].fmt, strings[i].size,
               ret == buf);
        print_hex((const uint8_t *)buf, sizeof(buf));
        printf("\n");
    }
}

/* libavutil/buffer.c: reference-counted buffers and pools. */
typedef struct BufferTestStats {
    int allocs;
    int frees;
    int pool_frees;
} BufferTestStats;

static AVBufferRef *buffer_test_alloc(void *opaque, size_t size)
{
    BufferTestStats *stats = opaque;
    stats->allocs++;
    return av_buffer_create(av_malloc(size), size, av_buffer_default_free,
                            stats, 0);
}

static void buffer_test_free(void *opaque, uint8_t *data)
{
    BufferTestStats *stats = opaque;
    stats->frees++;
    av_free(data);
}

static void buffer_test_pool_free(void *opaque)
{
    BufferTestStats *stats = opaque;
    stats->pool_frees++;
}

static void buffer_fill_pattern(uint8_t *data, size_t size)
{
    for (size_t i = 0; i < size; i++)
        data[i] = (uint8_t)(i * 7 + 3);
}

static void buffer_records(void)
{
    static const int alloc_sizes[] = { 1, 7, 64, 4096 };
    static const char *const realloc_cases[] = {
        "null", "grow", "shrink", "same", "shared", "create",
    };

    for (unsigned i = 0; i < sizeof(alloc_sizes) / sizeof(*alloc_sizes); i++) {
        AVBufferRef *ref = av_buffer_alloc((size_t)alloc_sizes[i]);
        printf("bufalloc %d %d %d\n", alloc_sizes[i],
               av_buffer_get_ref_count(ref), av_buffer_is_writable(ref));
        av_buffer_unref(&ref);

        ref = av_buffer_allocz((size_t)alloc_sizes[i]);
        int zeroed = 1;
        for (int j = 0; j < alloc_sizes[i]; j++)
            zeroed &= ref->data[j] == 0;
        printf("bufallocz %d %d %d %d\n", alloc_sizes[i],
               av_buffer_get_ref_count(ref), av_buffer_is_writable(ref),
               zeroed);
        av_buffer_unref(&ref);
    }

    {
        BufferTestStats stats = { 0 };
        uint8_t *data = av_malloc(16);
        buffer_fill_pattern(data, 16);
        AVBufferRef *ref = av_buffer_create(data, 16, buffer_test_free, &stats, 0);
        printf("bufcreate %d %d %d %d\n", (int)ref->size,
               av_buffer_get_ref_count(ref), av_buffer_is_writable(ref),
               av_buffer_get_opaque(ref) == &stats);
        av_buffer_unref(&ref);
        printf("bufcreatefree %d\n", stats.frees);

        stats.frees = 0;
        data = av_malloc(8);
        buffer_fill_pattern(data, 8);
        ref = av_buffer_create(data, 8, buffer_test_free, &stats,
                               AV_BUFFER_FLAG_READONLY);
        int writable = av_buffer_is_writable(ref);
        int ret = av_buffer_make_writable(&ref);
        printf("bufreadonly %d %d %d %d %016" PRIx64 "\n", writable, ret,
               av_buffer_is_writable(ref), av_buffer_get_ref_count(ref),
               fnv1a(ref->data, ref->size));
        av_buffer_unref(&ref);
    }

    {
        AVBufferRef *first = av_buffer_alloc(8);
        AVBufferRef *second = av_buffer_ref(first);
        printf("bufref %d %d %d %d\n", av_buffer_get_ref_count(first),
               av_buffer_get_ref_count(second), av_buffer_is_writable(first),
               av_buffer_is_writable(second));
        av_buffer_unref(&second);
        printf("bufrefdrop %d %d\n", av_buffer_get_ref_count(first),
               av_buffer_is_writable(first));
        av_buffer_unref(&first);
    }

    {
        AVBufferRef *first = av_buffer_alloc(8);
        buffer_fill_pattern(first->data, 8);
        AVBufferRef *second = av_buffer_ref(first);
        int ret = av_buffer_make_writable(&second);
        printf("bufmakewritable %d %d %d %d %016" PRIx64 " %016" PRIx64 "\n",
               ret, av_buffer_get_ref_count(first),
               av_buffer_get_ref_count(second),
               first->buffer != second->buffer, fnv1a(first->data, 8),
               fnv1a(second->data, 8));
        av_buffer_unref(&first);
        av_buffer_unref(&second);
    }

    {
        AVBufferRef *ref = NULL;
        int ret = av_buffer_realloc(&ref, 10);
        buffer_fill_pattern(ref->data, 10);
        printf("bufrealloc %s %d %d %016" PRIx64 "\n", realloc_cases[0], ret,
               (int)ref->size, fnv1a(ref->data, 10));
        ret = av_buffer_realloc(&ref, 20);
        printf("bufrealloc %s %d %d %016" PRIx64 "\n", realloc_cases[1], ret,
               (int)ref->size, fnv1a(ref->data, 10));
        ret = av_buffer_realloc(&ref, 4);
        printf("bufrealloc %s %d %d %016" PRIx64 "\n", realloc_cases[2], ret,
               (int)ref->size, fnv1a(ref->data, 4));
        ret = av_buffer_realloc(&ref, 4);
        printf("bufrealloc %s %d %d %016" PRIx64 "\n", realloc_cases[3], ret,
               (int)ref->size, fnv1a(ref->data, 4));
        av_buffer_unref(&ref);
    }

    {
        AVBufferRef *first = NULL;
        av_buffer_realloc(&first, 10);
        buffer_fill_pattern(first->data, 10);
        AVBufferRef *second = av_buffer_ref(first);
        int ret = av_buffer_realloc(&first, 20);
        printf("bufrealloc %s %d %d %016" PRIx64 " %016" PRIx64 "\n",
               realloc_cases[4], ret, (int)first->size,
               fnv1a(first->data, 10), fnv1a(second->data, 10));
        av_buffer_unref(&first);
        av_buffer_unref(&second);
    }

    {
        uint8_t *data = av_malloc(6);
        buffer_fill_pattern(data, 6);
        AVBufferRef *ref = av_buffer_create(data, 6, av_buffer_default_free, NULL, 0);
        int ret = av_buffer_realloc(&ref, 10);
        printf("bufrealloc %s %d %d %016" PRIx64 "\n", realloc_cases[5], ret,
               (int)ref->size, fnv1a(ref->data, 6));
        av_buffer_unref(&ref);
    }

    {
        AVBufferRef *first = av_buffer_alloc(4);
        AVBufferRef *second = av_buffer_alloc(8);
        buffer_fill_pattern(first->data, 4);
        buffer_fill_pattern(second->data, 8);
        int ret = av_buffer_replace(&first, second);
        printf("bufreplace cross %d %d %d %d %016" PRIx64 "\n", ret,
               first->buffer == second->buffer, av_buffer_get_ref_count(first),
               av_buffer_get_ref_count(second), fnv1a(first->data, 8));
        ret = av_buffer_replace(&first, second);
        printf("bufreplace same %d %d %d %d\n", ret,
               first->buffer == second->buffer, av_buffer_get_ref_count(first),
               av_buffer_get_ref_count(second));
        ret = av_buffer_replace(&first, NULL);
        printf("bufreplace null %d %d\n", ret, first == NULL);
        av_buffer_unref(&second);
    }

    {
        BufferTestStats stats = { 0 };
        AVBufferPool *pool = av_buffer_pool_init2(64, &stats,
                                                  buffer_test_alloc,
                                                  buffer_test_pool_free);
        AVBufferRef *first = av_buffer_pool_get(pool);
        AVBufferRef *second = av_buffer_pool_get(pool);
        printf("bufpool %d %d %d %d\n", stats.allocs,
               av_buffer_get_ref_count(first), av_buffer_is_writable(first),
               av_buffer_pool_buffer_get_opaque(first) == &stats);
        buffer_fill_pattern(first->data, 64);
        uint8_t *first_data = first->data;
        av_buffer_unref(&first);
        AVBufferRef *third = av_buffer_pool_get(pool);
        printf("bufpoolreuse %d %d %d %016" PRIx64 "\n", stats.allocs,
               third->data == first_data, av_buffer_get_ref_count(third),
               fnv1a(third->data, 64));
        av_buffer_pool_uninit(&pool);
        printf("bufpooluninit %d %d\n", stats.pool_frees, pool == NULL);
        av_buffer_unref(&second);
        printf("bufpoolfreed %d\n", stats.pool_frees);
        av_buffer_unref(&third);
        printf("bufpoolfreed %d\n", stats.pool_frees);
    }

    {
        AVBufferPool *pool = av_buffer_pool_init(16, NULL);
        AVBufferRef *first = av_buffer_pool_get(pool);
        uint8_t *data = first->data;
        av_buffer_unref(&first);
        AVBufferRef *second = av_buffer_pool_get(pool);
        printf("bufpooldefault %d %d %d\n", second != NULL,
               second->data == data,
               av_buffer_pool_buffer_get_opaque(second) == NULL);
        av_buffer_unref(&second);
        av_buffer_pool_uninit(&pool);
    }
}

/* libavutil/fifo.c: fixed-size-element FIFOs. */
typedef struct FifoCallbackState {
    int next;
    int max;
    int fail_after;
    int calls;
    int elem_size;
    uint64_t hash;
} FifoCallbackState;

static int fifo_fill_cb(void *opaque, void *buf, size_t *nb_elems)
{
    FifoCallbackState *state = opaque;
    size_t count;

    if (state->calls == state->fail_after)
        return AVERROR(EIO);
    count = FFMIN(*nb_elems, (size_t)state->max);
    for (size_t i = 0; i < count * state->elem_size; i++)
        ((uint8_t *)buf)[i] = state->next++;
    *nb_elems = count;
    state->calls++;
    return 0;
}

static int fifo_sink_cb(void *opaque, void *buf, size_t *nb_elems)
{
    FifoCallbackState *state = opaque;
    size_t count;

    if (state->calls == state->fail_after)
        return AVERROR(EIO);
    count = FFMIN(*nb_elems, (size_t)state->max);
    for (size_t i = 0; i < count * state->elem_size; i++) {
        state->hash ^= ((const uint8_t *)buf)[i];
        state->hash *= 1099511628211ULL;
    }
    *nb_elems = count;
    state->calls++;
    return 0;
}

static void fifo_snapshot(const char *label, int ret, AVFifo *fifo)
{
    uint8_t out[128];
    size_t can_read = av_fifo_can_read(fifo);
    size_t bytes = can_read * av_fifo_elem_size(fifo);
    int peek_ret = av_fifo_peek(fifo, out, can_read, 0);

    printf("fifostate %s %d %zu %zu", label, ret, can_read,
           av_fifo_can_write(fifo));
    if (peek_ret < 0)
        printf(" n");
    else if (bytes) {
        printf(" ");
        print_hex(out, (int)bytes);
    }
    printf("\n");
}

static AVFifo *fifo_create(const char *tag, size_t elems, size_t elem_size,
                           unsigned flags)
{
    AVFifo *fifo = av_fifo_alloc2(elems, elem_size, flags);

    printf("fifocreate %s %zu %zu %u %d", tag, elem_size, elems, flags,
           fifo != NULL);
    if (fifo)
        printf(" %zu %zu %zu", av_fifo_can_read(fifo),
               av_fifo_can_write(fifo), av_fifo_elem_size(fifo));
    else
        printf(" -1 -1 -1");
    printf("\n");
    return fifo;
}

static void fifo_records(void)
{
    uint8_t input[64];
    uint8_t out[128];

    for (size_t i = 0; i < sizeof(input); i++)
        input[i] = (uint8_t)(i * 7 + 3);

    {
        AVFifo *fifo = fifo_create("basic", 4, 2, 0);
        int ret = av_fifo_write(fifo, input, 3);
        fifo_snapshot("write3", ret, fifo);

        ret = av_fifo_peek(fifo, out, 2, 1);
        printf("fifopeek peek2 %d 1 2 ", ret);
        if (ret >= 0)
            print_hex(out, 4);
        printf(" %zu %zu\n", av_fifo_can_read(fifo), av_fifo_can_write(fifo));

        ret = av_fifo_read(fifo, out, 1);
        fifo_snapshot("read1", ret, fifo);
        ret = av_fifo_write(fifo, input + 6, 2);
        fifo_snapshot("write2wrap", ret, fifo);
        ret = av_fifo_write(fifo, input + 10, 1);
        fifo_snapshot("writefull", ret, fifo);
        ret = av_fifo_grow2(fifo, 2);
        fifo_snapshot("grow2", ret, fifo);
        ret = av_fifo_write(fifo, input + 10, 2);
        fifo_snapshot("writeaftergrow", ret, fifo);
        av_fifo_drain2(fifo, 3);
        fifo_snapshot("drain3", 0, fifo);
        ret = av_fifo_read(fifo, out, av_fifo_can_read(fifo));
        fifo_snapshot("readall", ret, fifo);
        av_fifo_reset2(fifo);
        fifo_snapshot("reset", 0, fifo);
        av_fifo_freep2(&fifo);
        printf("fifofreep %d\n", fifo == NULL);
    }

    {
        AVFifo *fifo = fifo_create("auto", 1, 3, AV_FIFO_FLAG_AUTO_GROW);
        av_fifo_auto_grow_limit(fifo, 4);
        int ret = av_fifo_write(fifo, input, 2);
        fifo_snapshot("autogrow2", ret, fifo);
        ret = av_fifo_write(fifo, input + 6, 2);
        fifo_snapshot("autofill", ret, fifo);
        ret = av_fifo_write(fifo, input + 12, 1);
        fifo_snapshot("autofull", ret, fifo);
        av_fifo_reset2(fifo);
        fifo_snapshot("autoreset", 0, fifo);
        av_fifo_freep2(&fifo);
    }

    {
        AVFifo *fifo = fifo_create("limit", 1, 3, AV_FIFO_FLAG_AUTO_GROW);
        av_fifo_auto_grow_limit(fifo, 2);
        int ret = av_fifo_write(fifo, input, 3);
        fifo_snapshot("autolimit", ret, fifo);
        av_fifo_freep2(&fifo);
    }

    {
        AVFifo *fifo = fifo_create("zero", 0, 2, 0);
        int ret = av_fifo_write(fifo, input, 1);
        fifo_snapshot("zerowrite", ret, fifo);
        av_fifo_freep2(&fifo);
    }

    fifo_create("zeroelem", 4, 0, 0);

    {
        AVFifo *fifo = fifo_create("invalid", 2, 2, 0);
        int ret = av_fifo_read(fifo, out, 1);
        printf("fifoinvalid emptyread %d %zu %zu\n", ret,
               av_fifo_can_read(fifo), av_fifo_can_write(fifo));
        av_fifo_write(fifo, input, 1);
        ret = av_fifo_peek(fifo, out, 1, 2);
        printf("fifoinvalid peekoffset %d %zu %zu\n", ret,
               av_fifo_can_read(fifo), av_fifo_can_write(fifo));
        av_fifo_freep2(&fifo);
    }

    {
        AVFifo *fifo = fifo_create("cbwrite", 4, 2, 0);
        FifoCallbackState state = { 1, 2, 100, 0, 2, 1469598103934665603ULL };
        size_t count = 4;
        int ret = av_fifo_write_from_cb(fifo, fifo_fill_cb, &state, &count);
        printf("fifocbwrite ok %d %zu %d %zu %zu\n", ret, count,
               state.calls, av_fifo_can_read(fifo), av_fifo_can_write(fifo));
        fifo_snapshot("cbwrite", ret, fifo);

        FifoCallbackState sink = { 0, 1, 100, 0, 2, 1469598103934665603ULL };
        count = 3;
        ret = av_fifo_read_to_cb(fifo, fifo_sink_cb, &sink, &count);
        printf("fifocbread ok %d %zu %d %zu %zu %016" PRIx64 "\n", ret,
               count, sink.calls, av_fifo_can_read(fifo),
               av_fifo_can_write(fifo), sink.hash);
        fifo_snapshot("cbread", ret, fifo);

        FifoCallbackState peek = { 0, 1, 100, 0, 2, 1469598103934665603ULL };
        count = 1;
        ret = av_fifo_peek_to_cb(fifo, fifo_sink_cb, &peek, &count, 0);
        printf("fifocbpeek ok %d %zu %d %zu %zu %016" PRIx64 "\n", ret,
               count, peek.calls, av_fifo_can_read(fifo),
               av_fifo_can_write(fifo), peek.hash);
        fifo_snapshot("cbpeek", ret, fifo);
        av_fifo_freep2(&fifo);
    }

    {
        AVFifo *fifo = fifo_create("cbwriteerr", 4, 2, 0);
        FifoCallbackState state = { 1, 2, 1, 0, 2, 1469598103934665603ULL };
        size_t count = 4;
        int ret = av_fifo_write_from_cb(fifo, fifo_fill_cb, &state, &count);
        printf("fifocbwrite err %d %zu %d %zu %zu\n", ret, count,
               state.calls, av_fifo_can_read(fifo), av_fifo_can_write(fifo));
        fifo_snapshot("cbwriteerr", ret, fifo);
        av_fifo_freep2(&fifo);
    }

    {
        AVFifo *fifo = fifo_create("cbreaderr", 4, 2, 0);
        av_fifo_write(fifo, input, 4);
        FifoCallbackState sink = { 0, 1, 1, 0, 2, 1469598103934665603ULL };
        size_t count = 4;
        int ret = av_fifo_read_to_cb(fifo, fifo_sink_cb, &sink, &count);
        printf("fifocbread err %d %zu %d %zu %zu %016" PRIx64 "\n", ret,
               count, sink.calls, av_fifo_can_read(fifo),
               av_fifo_can_write(fifo), sink.hash);
        fifo_snapshot("cbreaderr", ret, fifo);
        av_fifo_freep2(&fifo);
    }
}

/* libavutil/audio_fifo.c: sample-level audio FIFOs. */
#define AF_MAX_PLANES 8
#define AF_MAX_BYTES 512

static int af_buffers(int fmt, int channels)
{
    return av_sample_fmt_is_planar(fmt) ? channels : 1;
}

static int af_sample_size(int fmt, int channels)
{
    int bps = av_get_bytes_per_sample(fmt);
    return av_sample_fmt_is_planar(fmt) ? bps : bps * channels;
}

static void af_setup_planes(int fmt, int channels,
                            uint8_t data[AF_MAX_PLANES][AF_MAX_BYTES],
                            void *planes[AF_MAX_PLANES])
{
    int buffers = af_buffers(fmt, channels);
    for (int i = 0; i < buffers; i++)
        planes[i] = data[i];
}

static void af_print_data(const char *kind, const char *label, int ret,
                          int request, int offset, int actual, int size,
                          int space, int fmt, int channels,
                          uint8_t data[AF_MAX_PLANES][AF_MAX_BYTES])
{
    int buffers = af_buffers(fmt, channels);
    int sample_size = af_sample_size(fmt, channels);

    printf("%s %s %d %d %d %d %d %d", kind, label, ret, request, offset,
           actual, size, space);
    for (int i = 0; i < buffers; i++)
        printf(" %016" PRIx64,
               actual > 0 ? fnv1a(data[i], (size_t)actual * sample_size) : 0);
    printf("\n");
}

static void af_state(const char *label, AVAudioFifo *af, int ret, int fmt,
                     int channels)
{
    uint8_t data[AF_MAX_PLANES][AF_MAX_BYTES] = { { 0 } };
    void *planes[AF_MAX_PLANES];
    int size = av_audio_fifo_size(af);

    af_setup_planes(fmt, channels, data, planes);
    if (size > 0)
        av_audio_fifo_peek(af, planes, size);
    af_print_data("afstate", label, ret, -1, -1, size, size,
                  av_audio_fifo_space(af), fmt, channels, data);
}

static void af_peek(const char *label, AVAudioFifo *af, int fmt, int channels,
                    int request, int offset)
{
    uint8_t data[AF_MAX_PLANES][AF_MAX_BYTES] = { { 0 } };
    void *planes[AF_MAX_PLANES];
    int size = av_audio_fifo_size(af);
    int ret;

    af_setup_planes(fmt, channels, data, planes);
    ret = av_audio_fifo_peek_at(af, planes, request, offset);
    af_print_data("afpeek", label, ret, request, offset, ret > 0 ? ret : 0,
                  size, av_audio_fifo_space(af), fmt, channels, data);
}

static void af_read(const char *label, AVAudioFifo *af, int fmt, int channels,
                    int request)
{
    uint8_t data[AF_MAX_PLANES][AF_MAX_BYTES] = { { 0 } };
    void *planes[AF_MAX_PLANES];
    int ret;

    af_setup_planes(fmt, channels, data, planes);
    ret = av_audio_fifo_read(af, planes, request);
    af_print_data("afread", label, ret, request, -1, ret > 0 ? ret : 0,
                  av_audio_fifo_size(af), av_audio_fifo_space(af), fmt,
                  channels, data);
}

static void af_call(const char *label, AVAudioFifo *af, int ret)
{
    printf("afcall %s %d %d %d\n", label, ret, av_audio_fifo_size(af),
           av_audio_fifo_space(af));
}

static AVAudioFifo *af_alloc(const char *tag, int fmt, int channels,
                             int nb_samples)
{
    AVAudioFifo *af = av_audio_fifo_alloc(fmt, channels, nb_samples);

    printf("afalloc %s %d %d %d %d", tag, fmt, channels, nb_samples,
           af != NULL);
    if (af)
        printf(" %d %d", av_audio_fifo_size(af), av_audio_fifo_space(af));
    else
        printf(" -1 -1");
    printf("\n");
    return af;
}

static void audio_fifo_records(void)
{
    uint8_t src[AF_MAX_PLANES][AF_MAX_BYTES];
    void *in[AF_MAX_PLANES];
    int ret;

    for (int p = 0; p < AF_MAX_PLANES; p++)
        for (int i = 0; i < AF_MAX_BYTES; i++)
            src[p][i] = (uint8_t)(p * 53 + i * 17 + 3);

    {
        AVAudioFifo *af = af_alloc("fltp", AV_SAMPLE_FMT_FLTP, 2, 4);
        in[0] = src[0];
        in[1] = src[1];
        ret = av_audio_fifo_write(af, in, 3);
        af_state("fltp_write3", af, ret, AV_SAMPLE_FMT_FLTP, 2);
        af_peek("fltp_peek2", af, AV_SAMPLE_FMT_FLTP, 2, 2, 1);
        af_read("fltp_read1", af, AV_SAMPLE_FMT_FLTP, 2, 1);
        ret = av_audio_fifo_write(af, in, 3);
        af_state("fltp_growwrite", af, ret, AV_SAMPLE_FMT_FLTP, 2);
        af_peek("fltp_peek_past", af, AV_SAMPLE_FMT_FLTP, 2, 2, 4);
        ret = av_audio_fifo_drain(af, 2);
        af_state("fltp_drain2", af, ret, AV_SAMPLE_FMT_FLTP, 2);
        ret = av_audio_fifo_realloc(af, 20);
        af_state("fltp_realloc20", af, ret, AV_SAMPLE_FMT_FLTP, 2);
        ret = av_audio_fifo_realloc(af, 6);
        af_state("fltp_realloc6", af, ret, AV_SAMPLE_FMT_FLTP, 2);
        ret = av_audio_fifo_realloc(af, 1);
        af_state("fltp_realloc1", af, ret, AV_SAMPLE_FMT_FLTP, 2);
        ret = av_audio_fifo_write(af, in, 1);
        af_state("fltp_shrink_write1", af, ret, AV_SAMPLE_FMT_FLTP, 2);
        av_audio_fifo_reset(af);
        af_state("fltp_reset", af, 0, AV_SAMPLE_FMT_FLTP, 2);
        av_audio_fifo_free(af);
    }

    {
        AVAudioFifo *af = af_alloc("s16", AV_SAMPLE_FMT_S16, 2, 3);
        in[0] = src[2];
        ret = av_audio_fifo_write(af, in, 2);
        af_state("s16_write2", af, ret, AV_SAMPLE_FMT_S16, 2);
        af_peek("s16_peek2", af, AV_SAMPLE_FMT_S16, 2, 2, 0);
        af_read("s16_read1", af, AV_SAMPLE_FMT_S16, 2, 1);
        ret = av_audio_fifo_drain(af, 5);
        af_state("s16_drain5", af, ret, AV_SAMPLE_FMT_S16, 2);
        av_audio_fifo_free(af);
    }

    {
        AVAudioFifo *af = af_alloc("s16p3", AV_SAMPLE_FMT_S16P, 3, 2);
        in[0] = src[3];
        in[1] = src[4];
        in[2] = src[5];
        ret = av_audio_fifo_write(af, in, 2);
        af_state("s16p3_write2", af, ret, AV_SAMPLE_FMT_S16P, 3);
        af_peek("s16p3_peek1", af, AV_SAMPLE_FMT_S16P, 3, 1, 1);
        af_read("s16p3_read1", af, AV_SAMPLE_FMT_S16P, 3, 1);
        ret = av_audio_fifo_drain(af, 5);
        af_state("s16p3_drain5", af, ret, AV_SAMPLE_FMT_S16P, 3);
        av_audio_fifo_free(af);
    }

    {
        AVAudioFifo *af = af_alloc("s16wrap", AV_SAMPLE_FMT_S16, 1, 4);
        in[0] = src[7];
        ret = av_audio_fifo_write(af, in, 4);
        af_state("s16wrap_write4", af, ret, AV_SAMPLE_FMT_S16, 1);
        af_read("s16wrap_read2", af, AV_SAMPLE_FMT_S16, 1, 2);
        ret = av_audio_fifo_write(af, in, 2);
        af_state("s16wrap_write2", af, ret, AV_SAMPLE_FMT_S16, 1);
        ret = av_audio_fifo_write(af, in, 3);
        af_state("s16wrap_growwrite3", af, ret, AV_SAMPLE_FMT_S16, 1);
        av_audio_fifo_free(af);
    }

    af_alloc("badfmt", -1, 2, 4);
    af_alloc("badch", AV_SAMPLE_FMT_S16, 0, 4);
    af_alloc("badsamples", AV_SAMPLE_FMT_S16, 2, 0);

    {
        AVAudioFifo *af = af_alloc("invalid", AV_SAMPLE_FMT_S16, 1, 2);
        uint8_t out[AF_MAX_PLANES][AF_MAX_BYTES] = { { 0 } };
        void *planes[AF_MAX_PLANES];
        planes[0] = out[0];
        in[0] = src[6];

        ret = av_audio_fifo_realloc(af, -1);
        af_call("realloc_neg", af, ret);
        ret = av_audio_fifo_realloc(af, 0);
        af_call("realloc_zero", af, ret);
        ret = av_audio_fifo_peek(af, planes, -1);
        af_call("peek_neg", af, ret);
        ret = av_audio_fifo_peek_at(af, planes, 1, -1);
        af_call("peekat_neg", af, ret);
        ret = av_audio_fifo_peek(af, planes, 1);
        af_call("peek_empty", af, ret);
        ret = av_audio_fifo_read(af, planes, -1);
        af_call("read_neg", af, ret);
        ret = av_audio_fifo_read(af, planes, 0);
        af_call("read_empty", af, ret);
        ret = av_audio_fifo_drain(af, -1);
        af_call("drain_neg", af, ret);

        ret = av_audio_fifo_write(af, in, 2);
        af_state("invalid_write2", af, ret, AV_SAMPLE_FMT_S16, 1);
        ret = av_audio_fifo_peek_at(af, planes, 1, 2);
        af_call("peekat_offset", af, ret);
        af_peek("invalid_peek5", af, AV_SAMPLE_FMT_S16, 1, 5, 0);
        af_read("invalid_read5", af, AV_SAMPLE_FMT_S16, 1, 5);
        ret = av_audio_fifo_write(af, in, 2);
        af_state("invalid_write2b", af, ret, AV_SAMPLE_FMT_S16, 1);
        ret = av_audio_fifo_drain(af, 5);
        af_call("drain5", af, ret);
        av_audio_fifo_free(af);
    }
}

/* libavutil/csp.c: colorspace tables, gamma approximations and transfer
 * functions. */
static void csp_records(void)
{
    for (int csp = -1; csp <= AVCOL_SPC_NB; csp++) {
        const AVLumaCoefficients *c = av_csp_luma_coeffs_from_avcsp(csp);
        printf("cspcoef %d %d", csp, !!c);
        if (c)
            printf(" %d %d %d %d %d %d", c->cr.num, c->cr.den, c->cg.num,
                   c->cg.den, c->cb.num, c->cb.den);
        else
            printf(" 0 0 0 0 0 0");
        printf("\n");
    }

    static const int pri_ids[] = {
        -1, 0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 16, 17,
        18, 19, 20, 21, 22, 23, AVCOL_PRI_EXT_BASE, AVCOL_PRI_EXT_BASE + 1,
    };
    for (unsigned i = 0; i < sizeof(pri_ids) / sizeof(*pri_ids); i++) {
        int prm = pri_ids[i];
        const AVColorPrimariesDesc *d = av_csp_primaries_desc_from_id(prm);
        printf("csppri %d %d", prm, !!d);
        if (d)
            printf(" %d %d %d %d %d %d %d %d %d %d %d %d %d %d %d %d",
                   d->wp.x.num, d->wp.x.den, d->wp.y.num, d->wp.y.den,
                   d->prim.r.x.num, d->prim.r.x.den, d->prim.r.y.num,
                   d->prim.r.y.den, d->prim.g.x.num, d->prim.g.x.den,
                   d->prim.g.y.num, d->prim.g.y.den, d->prim.b.x.num,
                   d->prim.b.x.den, d->prim.b.y.num, d->prim.b.y.den);
        else
            printf(" 0 0 0 0 0 0 0 0 0 0 0 0 0 0 0 0");
        printf(" %d\n", d ? av_csp_primaries_id_from_desc(d) : -1);
    }

    {
        AVColorPrimariesDesc garbage = {
            .wp = { { 0, 1 }, { 0, 1 } },
            .prim = {
                .r = { { 0, 1 }, { 0, 1 } },
                .g = { { 0, 1 }, { 0, 1 } },
                .b = { { 0, 1 }, { 0, 1 } },
            },
        };
        printf("cspgarbage %d\n", av_csp_primaries_id_from_desc(&garbage));
    }

    {
        static const int deltas[] = { 9, 10, 99, 100, 101 };
        const AVColorPrimariesDesc *base = av_csp_primaries_desc_from_id(AVCOL_PRI_BT709);
        for (unsigned i = 0; i < sizeof(deltas) / sizeof(*deltas); i++) {
            AVColorPrimariesDesc near = *base;
            near.wp.x.num = base->wp.x.num + deltas[i];
            printf("cspthreshold %d %d\n", deltas[i],
                   av_csp_primaries_id_from_desc(&near));
        }
    }

    static const int gamma_ids[] = {
        0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 16, 17, 18,
        19, 256, 257,
    };
    for (unsigned i = 0; i < sizeof(gamma_ids) / sizeof(*gamma_ids); i++)
        printf("cspgamma %d %016" PRIx64 " %016" PRIx64 "\n", gamma_ids[i],
               bits_of(av_csp_approximate_trc_gamma(gamma_ids[i])),
               bits_of(av_csp_approximate_eotf_gamma(gamma_ids[i])));

    static const int trc_ids[] = {
        -1, 0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 16, 17,
        18, 19, 256, 257,
    };
    static const double trc_samples[] = {
        -0.5, 0.0, 0.001, 0.01, 0.018, 0.0181, 0.02, 0.1,
        0.5, 0.9, 1.0, 1.5, 4.0, 100.0,
    };
    for (unsigned i = 0; i < sizeof(trc_ids) / sizeof(*trc_ids); i++) {
        av_csp_trc_function trc = av_csp_trc_func_from_id(trc_ids[i]);
        av_csp_trc_function inv = av_csp_trc_func_inv_from_id(trc_ids[i]);
        for (unsigned j = 0; j < sizeof(trc_samples) / sizeof(*trc_samples); j++) {
            double x = trc_samples[j];
            double y = trc ? trc(x) : 0.0;
            double z = inv ? inv(x) : 0.0;
            printf("csptrc %d %016" PRIx64 " %d %016" PRIx64 " %d %016" PRIx64 "\n",
                   trc_ids[i], bits_of(x), !!trc, bits_of(y), !!inv, bits_of(z));
        }
    }

    static const double displays[][2] = {
        { 100.0, 0.1 }, { 1000.0, 0.01 }, { 203.0, 0.0001 },
    };
    static const double eotf_samples[][3] = {
        { 0.0, 0.0, 0.0 }, { 0.1, 0.5, 0.9 }, { 1.0, 1.0, 1.0 },
        { -0.1, 0.5, 1.5 },
    };
    for (unsigned i = 0; i < sizeof(trc_ids) / sizeof(*trc_ids); i++) {
        av_csp_eotf_function eotf = av_csp_itu_eotf(trc_ids[i]);
        av_csp_eotf_function inv = av_csp_itu_eotf_inv(trc_ids[i]);
        for (unsigned j = 0; j < sizeof(displays) / sizeof(*displays); j++) {
            for (unsigned k = 0; k < sizeof(eotf_samples) / sizeof(*eotf_samples); k++) {
                double out[3] = { eotf_samples[k][0], eotf_samples[k][1],
                                  eotf_samples[k][2] };
                double back[3] = { eotf_samples[k][0], eotf_samples[k][1],
                                   eotf_samples[k][2] };
                if (eotf)
                    eotf(displays[j][0], displays[j][1], out);
                if (inv)
                    inv(displays[j][0], displays[j][1], back);
                printf("cspeotf %d %016" PRIx64 " %016" PRIx64,
                       trc_ids[i], bits_of(displays[j][0]), bits_of(displays[j][1]));
                for (int c = 0; c < 3; c++)
                    printf(" %016" PRIx64, bits_of(eotf_samples[k][c]));
                printf(" %d", !!eotf);
                for (int c = 0; c < 3; c++)
                    printf(" %016" PRIx64, bits_of(out[c]));
                printf(" %d", !!inv);
                for (int c = 0; c < 3; c++)
                    printf(" %016" PRIx64, bits_of(back[c]));
                printf("\n");
            }
        }
    }
}

/* libavutil/display.c: display rotation and flip matrices. */
static void print_matrix_ints(const int32_t matrix[9])
{
    for (int i = 0; i < 9; i++)
        printf(" %d", matrix[i]);
}

static void display_records(void)
{
    static const double angles[] = {
        0.0, 30.0, 45.0, 90.0, 135.0, 180.0, -45.0, -90.0, 270.0, 360.0, 1e-9,
    };
    for (unsigned i = 0; i < sizeof(angles) / sizeof(*angles); i++) {
        int32_t matrix[9];
        av_display_rotation_set(matrix, angles[i]);
        printf("displayset %016" PRIx64, bits_of(angles[i]));
        print_matrix_ints(matrix);
        printf("\n");
    }

    static const int32_t matrices[][9] = {
        { 65536, 0, 0, 0, 65536, 0, 0, 0, 1 << 30 },
        { 0, 65536, 0, -65536, 0, 0, 0, 0, 1 << 30 },
        { -65536, 0, 0, 0, -65536, 0, 0, 0, 1 << 30 },
        { 0, -65536, 0, 65536, 0, 0, 0, 0, 1 << 30 },
        { 0, 0, 0, 0, 0, 0, 0, 0, 0 },
        { 12000, -34000, 500, 22000, 9000, -100, 700, 800, 1 << 30 },
        { 1, 2, 3, 4, 5, 6, 7, 8, 9 },
    };
    for (unsigned i = 0; i < sizeof(matrices) / sizeof(*matrices); i++) {
        printf("displayget");
        print_matrix_ints(matrices[i]);
        printf(" %016" PRIx64 "\n", bits_of(av_display_rotation_get(matrices[i])));
    }

    static const int flips[][2] = { { 1, 0 }, { 0, 1 }, { 1, 1 }, { 0, 0 } };
    for (unsigned i = 0; i < sizeof(flips) / sizeof(*flips); i++) {
        int32_t matrix[9];
        av_display_rotation_set(matrix, 45.0);
        printf("displayflip %d %d", flips[i][0], flips[i][1]);
        print_matrix_ints(matrix);
        av_display_matrix_flip(matrix, flips[i][0], flips[i][1]);
        print_matrix_ints(matrix);
        printf("\n");
    }
}

/* libavutil/uuid.c: UUID parsing and serialization. */
static void uuid_parse_record(const char *kind, const uint8_t *input, int size,
                              int ret, const AVUUID uuid)
{
    printf("%s ", kind);
    print_hex(input, size);
    printf(" %d", ret);
    if (!ret) {
        printf(" ");
        print_hex(uuid, sizeof(AVUUID));
    }
    printf("\n");
}

static void uuid_records(void)
{
    static const char *parse_cases[] = {
        "6021b21e-894e-43ff-8317-1ca891c1c49b",
        "6021B21E-894E-43FF-8317-1CA891C1C49B",
        "6021b21e-894E-43fF-8317-1CA891C1c49b",
        "6021b21e_894e_43ff_8317_1ca891c1c49b",
        "16a2c9f8-afbc-4767-8621-8cb2b27599",
        "75df62c2999b4bd38c9d8058fcde9123",
        "a1b9a05e-f1d1-464g-a951-1ba0a374f02",
        "279c66d432-7b39-41d5-966f-5e8138265c20",
        "6021b21e+894e+43ff+8317+1ca891c1c49b",
    };
    for (unsigned i = 0; i < sizeof(parse_cases) / sizeof(*parse_cases); i++) {
        AVUUID uuid = { 0 };
        int ret = av_uuid_parse(parse_cases[i], uuid);
        uuid_parse_record("uuidparse", (const uint8_t *)parse_cases[i],
                          strlen(parse_cases[i]), ret, uuid);
    }

    static const char range_nul[] = {
        '6', '0', '2', '1', 'b', '2', '1', 'e', '\0',
        '8', '9', '4', 'e', '-', '4', '3', 'f', 'f', '-', '8', '3', '1', '7',
        '-', '1', 'c', 'a', '8', '9', '1', 'c', '1', 'c', '4', '9', 'b',
    };
    static const char *parse_range_cases[] = {
        "6021b21e-894e-43ff-8317-1ca891c1c49b",
        "021b21e-894e-43ff-8317-1ca891c1c49b",
        "6021b21e-894e-43ff-8317-1ca891c1c49b0",
        "urn:uuid:6021b21e-894e-43ff-8317-1ca891c1c49b" + 9,
        range_nul,
    };
    static const size_t parse_range_lengths[] = { 36, 35, 37, 36, 36 };
    for (unsigned i = 0; i < sizeof(parse_range_cases) / sizeof(*parse_range_cases); i++) {
        AVUUID uuid = { 0 };
        int ret = av_uuid_parse_range(parse_range_cases[i],
                                      parse_range_cases[i] + parse_range_lengths[i], uuid);
        uuid_parse_record("uuidrange", (const uint8_t *)parse_range_cases[i],
                          parse_range_lengths[i], ret, uuid);
    }

    static const char *urn_cases[] = {
        "urn:uuid:6021b21e-894e-43ff-8317-1ca891c1c49b",
        "URN:UUID:6021B21E-894E-43FF-8317-1CA891C1C49B",
        "xurn:uuid:6021b21e-894e-43ff-8317-1ca891c1c49b",
        "urn:uuid:6021b21e-894e-43ff-8317-1ca891c1c49",
        "urn:uuid:6021b21e-894e-43ff-8317-1ca891c1c49b0",
        "urn:uuid:",
    };
    for (unsigned i = 0; i < sizeof(urn_cases) / sizeof(*urn_cases); i++) {
        AVUUID uuid = { 0 };
        int ret = av_uuid_urn_parse(urn_cases[i], uuid);
        uuid_parse_record("uuidurn", (const uint8_t *)urn_cases[i],
                          strlen(urn_cases[i]), ret, uuid);
    }

    static const uint8_t unparse_cases[][16] = {
        { 0x60, 0x21, 0xb2, 0x1e, 0x89, 0x4e, 0x43, 0xff,
          0x83, 0x17, 0x1c, 0xa8, 0x91, 0xc1, 0xc4, 0x9b },
        { 0 },
        { 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff,
          0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff },
        { 0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15 },
    };
    for (unsigned i = 0; i < sizeof(unparse_cases) / sizeof(*unparse_cases); i++) {
        char text[37];
        av_uuid_unparse(unparse_cases[i], text);
        printf("uuidunparse ");
        print_hex(unparse_cases[i], 16);
        printf(" %s\n", text);
    }

    static const uint8_t equal_cases[][2][16] = {
        { { 0x60, 0x21, 0xb2, 0x1e, 0x89, 0x4e, 0x43, 0xff,
             0x83, 0x17, 0x1c, 0xa8, 0x91, 0xc1, 0xc4, 0x9b },
          { 0x60, 0x21, 0xb2, 0x1e, 0x89, 0x4e, 0x43, 0xff,
             0x83, 0x17, 0x1c, 0xa8, 0x91, 0xc1, 0xc4, 0x9b } },
        { { 0x60, 0x21, 0xb2, 0x1e, 0x89, 0x4e, 0x43, 0xff,
             0x83, 0x17, 0x1c, 0xa8, 0x91, 0xc1, 0xc4, 0x9b },
          { 0 } },
        { { 0x60, 0x21, 0xb2, 0x1e, 0x89, 0x4e, 0x43, 0xff,
             0x83, 0x17, 0x1c, 0xa8, 0x91, 0xc1, 0xc4, 0x9b },
          { 0x60, 0x21, 0xb2, 0x1e, 0x89, 0x4e, 0x43, 0xff,
             0x83, 0x17, 0x1c, 0xa8, 0x91, 0xc1, 0xc4, 0x9a } },
        { { 0 }, { 0 } },
    };
    for (unsigned i = 0; i < sizeof(equal_cases) / sizeof(*equal_cases); i++) {
        printf("uuidequal ");
        print_hex(equal_cases[i][0], 16);
        printf(" ");
        print_hex(equal_cases[i][1], 16);
        printf(" %d\n", av_uuid_equal(equal_cases[i][0], equal_cases[i][1]));
    }
}

/* libavutil/timecode.c and timecode_internal.c: SMPTE timecode helpers. */
static void timecode_records(void)
{
    static const AVRational check_rates[] = {
        { 24, 1 }, { 25, 1 }, { 30, 1 }, { 48, 1 }, { 50, 1 }, { 60, 1 },
        { 100, 1 }, { 120, 1 }, { 150, 1 }, { 30000, 1001 }, { 15, 1 },
        { 12, 1 }, { 0, 0 }, { 30, 0 },
    };
    static const struct {
        AVRational rate;
        int flags;
        int start;
    } init_cases[] = {
        { { 25, 1 }, 0, 0 },
        { { 30, 1 }, AV_TIMECODE_FLAG_DROPFRAME, 0 },
        { { 24, 1 }, 0, 100 },
        { { 0, 1 }, 0, 0 },
        { { 25, 1 }, AV_TIMECODE_FLAG_DROPFRAME, 0 },
        { { 30000, 1001 }, AV_TIMECODE_FLAG_DROPFRAME, 0 },
        { { 25, 1 }, AV_TIMECODE_FLAG_ALLOWNEGATIVE, -100 },
        { { 25, 0 }, 0, 0 },
        { { 150, 1 }, 0, 0 },
    };
    static const struct {
        AVRational rate;
        int flags;
        int hh, mm, ss, ff;
    } component_cases[] = {
        { { 25, 1 }, 0, 0, 0, 0, 0 },
        { { 25, 1 }, 0, 1, 0, 0, 0 },
        { { 30, 1 }, 0, 1, 2, 3, 4 },
        { { 30000, 1001 }, AV_TIMECODE_FLAG_DROPFRAME, 1, 0, 0, 0 },
        { { 25, 1 }, 0, 2147483647, 0, 0, 0 },
        { { 0, 1 }, 0, 0, 0, 0, 0 },
    };
    static const struct {
        AVRational rate;
        const char *text;
    } parse_cases[] = {
        { { 30, 1 }, "00:01:02:03" },
        { { 30000, 1001 }, "00:01:00;02" },
        { { 30000, 1001 }, "01:00:00.00" },
        { { 25, 1 }, "notvalid" },
        { { 25, 1 }, " 1:2:3:4" },
        { { 25, 1 }, " \t1:2:3:4" },
        { { 25, 1 }, "1:2:3;4junk" },
        { { 30, 1 }, "1:2:3:4:5" },
        { { 30, 1 }, "1:2:3x4" },
    };
    static const struct {
        AVRational rate;
        int flags;
        int start;
        int frame;
    } string_cases[] = {
        { { 25, 1 }, 0, 0, 35 },
        { { 25, 1 }, 0, 0, 0 },
        { { 30, 1 }, 0, 0, 30 },
        { { 25, 1 }, AV_TIMECODE_FLAG_24HOURSMAX, 0, 25 * 3600 * 25 },
        { { 30000, 1001 }, AV_TIMECODE_FLAG_DROPFRAME, 0, 0 },
        { { 30000, 1001 }, AV_TIMECODE_FLAG_DROPFRAME, 0, 1800 },
        { { 30000, 1001 }, AV_TIMECODE_FLAG_DROPFRAME, 0, 1801 },
        { { 25, 1 }, AV_TIMECODE_FLAG_ALLOWNEGATIVE, -100, 0 },
        { { 25, 1 }, 0, -100, 0 },
        { { 50, 1 }, 0, 0, 12345 },
        { { 150, 1 }, 0, 0, 123456 },
    };
    static const struct {
        AVRational rate;
        int flags;
        int start;
        int frame;
    } frame_cases[] = {
        { { 25, 1 }, 0, 0, 0 },
        { { 25, 1 }, 0, 0, 35 },
        { { 25, 1 }, 0, 0, 91530 },
        { { 30000, 1001 }, AV_TIMECODE_FLAG_DROPFRAME, 0, 0 },
        { { 30000, 1001 }, AV_TIMECODE_FLAG_DROPFRAME, 0, 1800 },
        { { 30000, 1001 }, AV_TIMECODE_FLAG_DROPFRAME, 0, 3600 },
        { { 50, 1 }, 0, 0, 49 },
        { { 50, 1 }, 0, 0, 100 },
        { { 60000, 1001 }, 0, 0, 59 },
        { { 25, 1 }, 0, 100, 35 },
        { { 30000, 1001 }, AV_TIMECODE_FLAG_DROPFRAME, 100, 1800 },
    };
    static const struct {
        AVRational rate;
        int drop, hh, mm, ss, ff;
    } smpte_cases[] = {
        { { 24, 1 }, 0, 1, 2, 3, 4 },
        { { 25, 1 }, 0, 23, 59, 59, 24 },
        { { 30, 1 }, 0, 1, 2, 3, 4 },
        { { 30000, 1001 }, 1, 0, 1, 0, 2 },
        { { 50, 1 }, 0, 0, 0, 0, 49 },
        { { 50, 1 }, 0, 0, 0, 0, 50 },
        { { 50, 1 }, 0, 0, 0, 0, 51 },
        { { 60000, 1001 }, 0, 0, 0, 0, 59 },
        { { 30, 1 }, 0, 25, 60, -1, 41 },
        { { 30, 1 }, 0, 0, 0, 0, 40 },
    };
    static const struct {
        int frame;
        int fps;
    } adjust_cases[] = {
        { 0, 30 }, { 1800, 30 }, { 17982, 30 }, { 17983, 30 },
        { 35964, 30 }, { 1000, 25 }, { 1000, 0 }, { 3600, 60 },
        { -1800, 30 },
    };
    static const struct {
        AVRational rate;
        uint32_t tcsmpte;
        int prevent_df;
        int skip_field;
    } field_cases[] = {
        { { 30, 1 }, 0x01020304, 0, 0 },
        { { 50, 1 }, 0x01020304, 0, 0 },
        { { 50, 1 }, 0x81020304, 0, 0 },
        { { 60000, 1001 }, 0x01020304, 0, 0 },
        { { 60000, 1001 }, 0x01820304, 0, 0 },
        { { 30, 1 }, 0x0A0B0C0D, 0, 0 },
        { { 30, 1 }, 0x40000000, 1, 0 },
        { { 50, 1 }, 0x01020384, 0, 0 },
        { { 50, 1 }, 0x01020384, 0, 1 },
        { { 60000, 1001 }, 0x01820304, 0, 1 },
    };

    for (unsigned i = 0; i < sizeof(check_rates) / sizeof(*check_rates); i++)
        printf("tccheck %d %d %d\n", check_rates[i].num, check_rates[i].den,
               av_timecode_check_frame_rate(check_rates[i]));

    for (unsigned i = 0; i < sizeof(init_cases) / sizeof(*init_cases); i++) {
        AVTimecode tc;
        int ret = av_timecode_init(&tc, init_cases[i].rate, init_cases[i].flags,
                                   init_cases[i].start, NULL);
        printf("tcinit %d %d %d %d %d", init_cases[i].rate.num,
               init_cases[i].rate.den, init_cases[i].flags,
               init_cases[i].start, ret);
        if (ret < 0)
            printf(" -1 -1 -1 -1\n");
        else
            printf(" %u %d %d %d\n", tc.fps, tc.start, tc.rate.num, tc.rate.den);
    }

    for (unsigned i = 0; i < sizeof(component_cases) / sizeof(*component_cases); i++) {
        AVTimecode tc;
        int ret = av_timecode_init_from_components(
            &tc, component_cases[i].rate, component_cases[i].flags,
            component_cases[i].hh, component_cases[i].mm, component_cases[i].ss,
            component_cases[i].ff, NULL);
        printf("tcparts %d %d %d %d %d %d %d %d", component_cases[i].rate.num,
               component_cases[i].rate.den, component_cases[i].flags,
               component_cases[i].hh, component_cases[i].mm,
               component_cases[i].ss, component_cases[i].ff, ret);
        if (ret < 0)
            printf(" -1 -1\n");
        else
            printf(" %d %u\n", tc.start, tc.fps);
    }

    for (unsigned i = 0; i < sizeof(parse_cases) / sizeof(*parse_cases); i++) {
        AVTimecode tc;
        int ret = av_timecode_init_from_string(&tc, parse_cases[i].rate,
                                               parse_cases[i].text, NULL);
        printf("tcparse %d %d ", parse_cases[i].rate.num,
               parse_cases[i].rate.den);
        print_hex((const uint8_t *)parse_cases[i].text,
                  strlen(parse_cases[i].text));
        printf(" %d", ret);
        if (ret < 0)
            printf(" -1 -1\n");
        else
            printf(" %d %d\n", !!(tc.flags & AV_TIMECODE_FLAG_DROPFRAME),
                   tc.start);
    }

    for (unsigned i = 0; i < sizeof(string_cases) / sizeof(*string_cases); i++) {
        AVTimecode tc;
        char buf[AV_TIMECODE_STR_SIZE];
        int ret = av_timecode_init(&tc, string_cases[i].rate, string_cases[i].flags,
                                   string_cases[i].start, NULL);
        if (ret < 0)
            continue;
        av_timecode_make_string(&tc, buf, string_cases[i].frame);
        printf("tcstr %d %d %d %d %d %s\n", string_cases[i].rate.num,
               string_cases[i].rate.den, string_cases[i].flags,
               string_cases[i].start, string_cases[i].frame, buf);
    }

    for (unsigned i = 0; i < sizeof(frame_cases) / sizeof(*frame_cases); i++) {
        AVTimecode tc;
        int ret = av_timecode_init(&tc, frame_cases[i].rate, frame_cases[i].flags,
                                   frame_cases[i].start, NULL);
        if (ret < 0)
            continue;
        printf("tcsfromframe %d %d %d %d %d %08" PRIx32 "\n",
               frame_cases[i].rate.num, frame_cases[i].rate.den,
               frame_cases[i].flags, frame_cases[i].start,
               frame_cases[i].frame,
               av_timecode_get_smpte_from_framenum(&tc, frame_cases[i].frame));
    }

    for (unsigned i = 0; i < sizeof(smpte_cases) / sizeof(*smpte_cases); i++) {
        printf("tcsmpte %d %d %d %d %d %d %d %08" PRIx32 "\n",
               smpte_cases[i].rate.num, smpte_cases[i].rate.den,
               smpte_cases[i].drop, smpte_cases[i].hh, smpte_cases[i].mm,
               smpte_cases[i].ss, smpte_cases[i].ff,
               av_timecode_get_smpte(smpte_cases[i].rate, smpte_cases[i].drop,
                                     smpte_cases[i].hh, smpte_cases[i].mm,
                                     smpte_cases[i].ss, smpte_cases[i].ff));
    }

    {
        uint32_t tc30 = av_timecode_get_smpte((AVRational) { 30, 1 }, 0, 1, 2, 3, 4);
        uint32_t tc50 = av_timecode_get_smpte((AVRational) { 50, 1 }, 0, 0, 0, 0, 49);
        uint32_t tc60 = av_timecode_get_smpte((AVRational) { 60, 1 }, 0, 0, 0, 0, 59);
        char buf[AV_TIMECODE_STR_SIZE];

        printf("tcsmpte1 %08" PRIx32 " %s\n", tc30,
               av_timecode_make_smpte_tc_string(buf, tc30, 1));
        printf("tcsmpte2 %d %d %08" PRIx32 " %d %d %s\n", 50, 1, tc50, 0, 0,
               av_timecode_make_smpte_tc_string2(buf, (AVRational) { 50, 1 },
                                                 tc50, 0, 0));
        printf("tcsmpte2 %d %d %08" PRIx32 " %d %d %s\n", 60, 1, tc60, 1, 0,
               av_timecode_make_smpte_tc_string2(buf, (AVRational) { 60, 1 },
                                                 tc60, 1, 0));
        printf("tcsmpte2 %d %d %08" PRIx32 " %d %d %s\n", 60, 1, tc60, 1, 1,
               av_timecode_make_smpte_tc_string2(buf, (AVRational) { 60, 1 },
                                                 tc60, 1, 1));
        printf("tcsmpte2 %d %d %08" PRIx32 " %d %d %s\n", 30, 1, tc30, 0, 0,
               av_timecode_make_smpte_tc_string2(buf, (AVRational) { 30, 1 },
                                                 tc30, 0, 0));
        uint32_t tc_drop = av_timecode_get_smpte(
            (AVRational) { 30000, 1001 }, 1, 0, 1, 0, 2);
        printf("tcsmpte2 %d %d %08" PRIx32 " %d %d %s\n", 30000, 1001,
               tc_drop, 1, 0,
               av_timecode_make_smpte_tc_string2(
                   buf, (AVRational) { 30000, 1001 }, tc_drop, 1, 0));
        printf("tcsmpte2 %d %d %08" PRIx32 " %d %d %s\n", 30000, 1001,
               tc_drop, 0, 0,
               av_timecode_make_smpte_tc_string2(
                   buf, (AVRational) { 30000, 1001 }, tc_drop, 0, 0));
    }

    {
        uint32_t tc25 = (1u << 19) | (2u << 13) | (3u << 6) | 4u;
        char buf[AV_TIMECODE_STR_SIZE];
        printf("tcmpeg %08" PRIx32 " %s\n", tc25,
               av_timecode_make_mpeg_tc_string(buf, tc25));
        printf("tcmpeg %08" PRIx32 " %s\n", tc25 | (1u << 24),
               av_timecode_make_mpeg_tc_string(buf, tc25 | (1u << 24)));
    }

    for (unsigned i = 0; i < sizeof(adjust_cases) / sizeof(*adjust_cases); i++)
        printf("tcadjust %d %d %d\n", adjust_cases[i].frame,
               adjust_cases[i].fps,
               av_timecode_adjust_ntsc_framenum2(adjust_cases[i].frame,
                                                 adjust_cases[i].fps));

    for (unsigned i = 0; i < sizeof(field_cases) / sizeof(*field_cases); i++) {
        unsigned drop, hh, mm, ss, ff;
        ff_timecode_set_smpte(&drop, &hh, &mm, &ss, &ff,
                              field_cases[i].rate, field_cases[i].tcsmpte,
                              field_cases[i].prevent_df,
                              field_cases[i].skip_field);
        printf("tcfields %d %d %08" PRIx32 " %d %d %u %u %u %u %u\n",
               field_cases[i].rate.num, field_cases[i].rate.den,
               field_cases[i].tcsmpte, field_cases[i].prevent_df,
               field_cases[i].skip_field, drop, hh, mm, ss, ff);
    }
}

/* libavutil/frame.c and libavutil/side_data.c: frames and side-data arrays. */
static uint64_t frame_plane0_hash(const AVFrame *frame)
{
    int bytes = av_image_get_linesize(frame->format, frame->width, 0);
    uint64_t hash = 1469598103934665603ULL;

    if (!frame->data[0] || frame->linesize[0] <= 0 || frame->height <= 0 ||
        bytes <= 0)
        return 0;
    for (int y = 0; y < frame->height; y++) {
        const uint8_t *row = frame->data[0] + (size_t)y * frame->linesize[0];
        for (int x = 0; x < bytes; x++) {
            hash ^= row[x];
            hash *= 1099511628211ULL;
        }
    }
    return hash;
}

static struct AVChannelLayout frame_layout(unsigned mask)
{
    struct AVChannelLayout layout = { 0 };
    av_channel_layout_from_mask(&layout, mask);
    return layout;
}

static void frame_records(void)
{
    static const struct { int fmt, w, h, align; } videos[] = {
        { AV_PIX_FMT_YUV420P,   64, 48,  0 },
        { AV_PIX_FMT_YUV420P,    1,  1,  0 },
        { AV_PIX_FMT_RGB24,      5,  4,  0 },
        { AV_PIX_FMT_PAL8,       4,  3,  0 },
        { AV_PIX_FMT_YUVA420P,   4,  4,  0 },
        { AV_PIX_FMT_YUV420P10BE, 7, 5,  0 },
        { AV_PIX_FMT_YUV420P,   64, 48, 32 },
        { AV_PIX_FMT_MONOWHITE, 13,  7,  0 },
    };
    static const struct { int fmt, samples; unsigned mask; int align; } audios[] = {
        { AV_SAMPLE_FMT_S16,  16,  0x3,   0 },
        { AV_SAMPLE_FMT_FLTP, 32,  0x3,   0 },
        { AV_SAMPLE_FMT_FLTP,  8,  0x3ff, 0 },
        { AV_SAMPLE_FMT_FLTP,  8,  0x3ff, 32 },
    };

    for (int type = -1; type <= 39; type++) {
        const AVSideDataDescriptor *desc = av_frame_side_data_desc(type);
        const char *name = av_frame_side_data_name(type);
        printf("framesddesc %d %d %d ", type, desc != NULL,
               desc ? desc->props : 0);
        if (name)
            print_hex((const uint8_t *)name, strlen(name));
        else
            printf("-");
        printf("\n");
    }

    {
        AVFrame *frame = av_frame_alloc();
        printf("framedefault %d %d %d %d %" PRId64 " %" PRId64 " %" PRId64
               " %d %d %d %d %d %d %d %d %d %d %d %d %d %d %d %d %d %d\n",
               frame->format, frame->width, frame->height, frame->nb_samples,
               frame->pts, frame->pkt_dts, frame->best_effort_timestamp,
               frame->time_base.num, frame->time_base.den,
               frame->sample_aspect_ratio.num, frame->sample_aspect_ratio.den,
               frame->color_range, frame->color_primaries, frame->color_trc,
               frame->colorspace, frame->chroma_location, frame->alpha_mode,
               frame->flags, frame->pict_type, frame->ch_layout.order,
               frame->ch_layout.nb_channels, frame->data[0] != NULL,
               frame->buf[0] != NULL, frame->nb_side_data,
               frame->extended_data == frame->data);
        av_frame_free(&frame);
    }

    for (unsigned v = 0; v < sizeof(videos) / sizeof(*videos); v++) {
        AVFrame *frame = av_frame_alloc();
        frame->format = videos[v].fmt;
        frame->width = videos[v].w;
        frame->height = videos[v].h;
        int ret = av_frame_get_buffer(frame, videos[v].align);
        if (ret >= 0)
            memset(frame->data[0], 0, (size_t)frame->linesize[0] * frame->height);
        printf("framevideo %d %d %d %d %d", videos[v].fmt, videos[v].w,
               videos[v].h, videos[v].align, ret);
        for (int i = 0; i < 4; i++)
            printf(" %d", frame->linesize[i]);
        for (int i = 0; i < 4; i++)
            printf(" %" PRIdPTR,
                   ret >= 0 && frame->data[i] && frame->data[0]
                       ? frame->data[i] - frame->data[0]
                       : (ptrdiff_t)-1);
        int buffers = 0;
        for (int i = 0; i < 8; i++)
            buffers += frame->buf[i] != NULL;
        printf(" %d %d %d %d %d",
               ret >= 0 && frame->buf[0] ? (int)frame->buf[0]->size : 0,
               buffers, frame->extended_data == frame->data,
               av_frame_is_writable(frame), frame->nb_side_data);
        for (int i = 0; i < 4; i++)
            printf(" %d",
                   av_frame_get_plane_buffer(frame, i) == frame->buf[0]);
        printf(" %016" PRIx64 "\n", frame_plane0_hash(frame));
        av_frame_free(&frame);
    }

    for (unsigned a = 0; a < sizeof(audios) / sizeof(*audios); a++) {
        AVFrame *frame = av_frame_alloc();
        frame->format = audios[a].fmt;
        frame->nb_samples = audios[a].samples;
        frame->sample_rate = 48000;
        frame->ch_layout = frame_layout(audios[a].mask);
        int ret = av_frame_get_buffer(frame, audios[a].align);
        int planar = av_sample_fmt_is_planar(frame->format);
        int planes = planar ? frame->ch_layout.nb_channels : 1;
        printf("frameaudio %d %d %d %d %d %d %d", audios[a].fmt,
               audios[a].samples, frame->ch_layout.nb_channels, audios[a].mask,
               audios[a].align, ret, frame->linesize[0]);
        printf(" %d", planes);
        for (int i = 0; i < planes; i++) {
            AVBufferRef *buffer = i < 8 ? frame->buf[i]
                                        : frame->extended_buf[i - 8];
            uint8_t *plane = i < 8 ? frame->data[i] : frame->extended_data[i];
            int align = audios[a].align > 0 ? audios[a].align : 64;
            printf(" %d %d",
                   ret >= 0 && plane
                       ? (int)((uintptr_t)plane % (uintptr_t)align)
                       : -1,
                   ret >= 0 && buffer ? (int)buffer->size : 0);
        }
        int buffers = 0;
        for (int i = 0; i < 8; i++)
            buffers += frame->buf[i] != NULL;
        printf(" %d %d %d %d", buffers, frame->nb_extended_buf,
               frame->extended_data == frame->data,
               av_frame_is_writable(frame));
        for (int i = 0; i < planes; i++) {
            AVBufferRef *buffer = i < 8 ? frame->buf[i]
                                        : frame->extended_buf[i - 8];
            printf(" %d", av_frame_get_plane_buffer(frame, i) == buffer);
        }
        printf("\n");
        av_frame_free(&frame);
    }

    {
        static const struct {
            int fmt, w, h, left, top, right, bottom, flags;
        } crops[] = {
            { AV_PIX_FMT_YUV420P, 16, 16, 2, 2, 4, 4, 0 },
            { AV_PIX_FMT_YUV420P, 16, 16, 2, 2, 4, 4,
              AV_FRAME_CROP_UNALIGNED },
            { AV_PIX_FMT_RGB24, 5, 4, 1, 1, 1, 1,
              AV_FRAME_CROP_UNALIGNED },
            { AV_PIX_FMT_PAL8, 8, 8, 1, 1, 2, 2,
              AV_FRAME_CROP_UNALIGNED },
            { AV_PIX_FMT_MONOWHITE, 13, 7, 1, 2, 3, 1, 0 },
            { AV_PIX_FMT_RGB24, 4, 4, 0, 0, 4, 0, 0 },
        };
        for (unsigned c = 0; c < sizeof(crops) / sizeof(*crops); c++) {
            AVFrame *frame = av_frame_alloc();
            frame->format = crops[c].fmt;
            frame->width = crops[c].w;
            frame->height = crops[c].h;
            int get_ret = av_frame_get_buffer(frame, 0);
            if (get_ret >= 0)
                img_fill_pattern(frame->data[0],
                                 (size_t)frame->linesize[0] * frame->height);
            uint8_t *base = frame->data[0];
            frame->crop_left = crops[c].left;
            frame->crop_top = crops[c].top;
            frame->crop_right = crops[c].right;
            frame->crop_bottom = crops[c].bottom;
            int ret = av_frame_apply_cropping(frame, crops[c].flags);
            printf("framecrop %d %d %d %d %d %d %d %d %d %d %d %d %d",
                   crops[c].fmt, crops[c].w, crops[c].h, crops[c].left,
                   crops[c].top, crops[c].right, crops[c].bottom,
                   crops[c].flags, get_ret, ret, frame->width, frame->height,
                   frame->crop_left);
            printf(" %d %d %d", frame->crop_top, frame->crop_right,
                   frame->crop_bottom);
            for (int i = 0; i < 4; i++)
                printf(" %d", frame->linesize[i]);
            for (int i = 0; i < 4; i++)
                printf(" %" PRIdPTR,
                       ret >= 0 && frame->data[i] && base
                           ? frame->data[i] - base
                           : (ptrdiff_t)-1);
            printf(" %016" PRIx64 "\n",
                   ret >= 0 ? frame_plane0_hash(frame) : 0);
            av_frame_free(&frame);
        }
    }

    {
        AVFrame *src = av_frame_alloc();
        src->format = AV_PIX_FMT_YUV420P;
        src->width = 8;
        src->height = 6;
        int get_ret = av_frame_get_buffer(src, 0);
        for (int i = 0; i < 3; i++)
            img_fill_pattern(src->data[i],
                             (size_t)src->linesize[i] *
                                 (i == 1 || i == 2 ? 3 : 6));
        AVFrameSideData *sd = av_frame_new_side_data(
            src, AV_FRAME_DATA_A53_CC, 4);
        img_fill_pattern(sd->data, 4);
        AVFrame *ref = av_frame_alloc();
        int ref_ret = av_frame_ref(ref, src);
        printf("frameref %d %d %d %d %016" PRIx64 " %d %d\n", get_ret,
               ref_ret, ref->data[0] == src->data[0],
               ref->buf[0]->data == src->buf[0]->data,
               frame_plane0_hash(ref), ref->nb_side_data,
               ref->nb_side_data && ref->side_data[0]->data == sd->data);
        int write_ret = av_frame_make_writable(ref);
        printf("framemakewritable %d %d %d %016" PRIx64 "\n", write_ret,
               ref->data[0] != src->data[0], av_frame_is_writable(ref),
               frame_plane0_hash(ref));

        AVFrame *clone = av_frame_clone(src);
        printf("frameclone %d %d %d %016" PRIx64 " %d\n", clone != NULL,
               clone && clone->data[0] == src->data[0],
               clone ? clone->nb_side_data : -1,
               clone ? frame_plane0_hash(clone) : 0, get_ret);

        AVFrame *target = av_frame_alloc();
        target->format = AV_PIX_FMT_YUV420P;
        target->width = 2;
        target->height = 2;
        av_frame_get_buffer(target, 0);
        int replace_ret = av_frame_replace(target, src);
        printf("framereplace %d %d %d %016" PRIx64 " %d\n", replace_ret,
               target->data[0] == src->data[0], target->nb_side_data,
               frame_plane0_hash(target), target->width);

        AVFrame *moved = av_frame_alloc();
        av_frame_move_ref(moved, src);
        printf("framemove %d %d %d %016" PRIx64 "\n", moved->data[0] != NULL,
               moved->format, src->format, frame_plane0_hash(moved));
        av_frame_free(&moved);
        av_frame_free(&target);
        av_frame_free(&clone);
        av_frame_free(&ref);
        av_frame_free(&src);
    }

    {
        AVFrame *frame = av_frame_alloc();
        AVFrameSideData *first = av_frame_new_side_data(
            frame, AV_FRAME_DATA_PANSCAN, 6);
        img_fill_pattern(first->data, 6);
        printf("framesdnew %d %d %d %016" PRIx64 "", first != NULL,
               frame->nb_side_data, first ? first->type : -1,
               first ? fnv1a(first->data, first->size) : 0);
        printf(" %d %d\n", first ? first->size : 0,
               av_frame_side_data_get(frame->side_data,
                                      frame->nb_side_data,
                                      AV_FRAME_DATA_PANSCAN) != NULL);

        AVFrameSideData *duplicate = av_frame_new_side_data(
            frame, AV_FRAME_DATA_PANSCAN, 2);
        printf("framesddup %d %d\n", duplicate != NULL, frame->nb_side_data);
        AVFrameSideData *multi = av_frame_new_side_data(
            frame, AV_FRAME_DATA_SEI_UNREGISTERED, 3);
        img_fill_pattern(multi->data, 3);
        multi = av_frame_new_side_data(
            frame, AV_FRAME_DATA_SEI_UNREGISTERED, 2);
        img_fill_pattern(multi->data, 2);
        printf("framesdmulti %d %d %d\n", multi != NULL,
               frame->nb_side_data, multi ? multi->type : -1);

        av_frame_side_data_remove_by_props(&frame->side_data,
                                           &frame->nb_side_data,
                                           AV_SIDE_DATA_PROP_SIZE_DEPENDENT);
        printf("framesdprops %d", frame->nb_side_data);
        for (int i = 0; i < frame->nb_side_data; i++)
            printf(" %d", frame->side_data[i]->type);
        printf("\n");
        av_frame_free(&frame);
    }

    {
        AVFrameSideData **array = NULL;
        int count = 0;
        AVFrame *owner = av_frame_alloc();
        AVFrameSideData *source = av_frame_new_side_data(
            owner, AV_FRAME_DATA_PANSCAN, 4);
        img_fill_pattern(source->data, 4);
        int clone_ret = av_frame_side_data_clone(
            &array, &count, source, 0);
        printf("framesdclone %d %d %d %d %016" PRIx64 "", clone_ret, count,
               array && array[0]->buf->data == source->buf->data,
               av_buffer_get_ref_count(source->buf),
               array ? fnv1a(array[0]->data, array[0]->size) : 0);
        int duplicate_ret = av_frame_side_data_clone(
            &array, &count, source, 0);
        printf(" %d %d\n", duplicate_ret, count);
        int replace_ret = av_frame_side_data_clone(
            &array, &count, source, AV_FRAME_SIDE_DATA_FLAG_REPLACE);
        printf("framesdrepl %d %d %016" PRIx64 "\n", replace_ret, count,
               array ? fnv1a(array[0]->data, array[0]->size) : 0);
        av_frame_side_data_free(&array, &count);
        printf("framesdfree %d\n", count);

        AVBufferRef *buffer = av_buffer_alloc(4);
        img_fill_pattern(buffer->data, 4);
        int add_count = 0;
        AVFrameSideData **add_array = NULL;
        AVFrameSideData *added = av_frame_side_data_add(
            &add_array, &add_count, AV_FRAME_DATA_A53_CC, &buffer,
            AV_FRAME_SIDE_DATA_FLAG_NEW_REF);
        printf("framesdadd %d %d %d %d %d\n", added != NULL, add_count,
               buffer != NULL, added ? av_buffer_get_ref_count(added->buf) : 0,
               buffer ? av_buffer_get_ref_count(buffer) : 0);
        av_buffer_unref(&buffer);
        av_frame_side_data_free(&add_array, &add_count);

        AVFrame *moved = av_frame_alloc();
        av_frame_move_ref(moved, owner);
        printf("framesdframemove %d %d\n", owner->nb_side_data,
               moved->nb_side_data);
        av_frame_free(&moved);
        av_frame_free(&owner);
    }
}

/* libavutil/imgutils.c: image sizing, allocation, copying and filling. */
static void imgutils_records(void)
{
    static const char *const format_names[] = {
        "yuv420p", "yuv422p", "yuv444p", "rgb24", "rgba", "pal8",
        "monow", "gray", "rgb8", "bgr4_byte", "yuv420p10be", "vaapi",
        "none",
    };
    static const int widths[] = { 0, 1, 2, 7, 8, 17, 320 };
    static const int heights[] = { 0, 1, 2, 3, 7, 240 };
    static const int aligns[] = { 1, 4, 8, 32 };
    static const int planes[] = { 0, 1, 2, 3 };
    int formats[sizeof(format_names) / sizeof(*format_names)];

    for (unsigned i = 0; i < sizeof(format_names) / sizeof(*format_names); i++)
        formats[i] = av_get_pix_fmt(format_names[i]);

    for (int fmt = 0; fmt < AV_PIX_FMT_NB; fmt++) {
        const AVPixFmtDescriptor *desc = av_pix_fmt_desc_get(fmt);
        int steps[4], comps[4];
        av_image_fill_max_pixsteps(steps, comps, desc);
        printf("imgsteps %d %d %d %d %d %d %d %d %d\n", fmt,
               steps[0], steps[1], steps[2], steps[3],
               comps[0], comps[1], comps[2], comps[3]);
    }

    for (unsigned f = 0; f < sizeof(formats) / sizeof(*formats); f++) {
        for (unsigned w = 0; w < sizeof(widths) / sizeof(*widths); w++) {
            int linesizes[4];
            int ret = av_image_fill_linesizes(linesizes, formats[f], widths[w]);
            printf("imgfilllines %d %d %d %d %d %d %d\n", formats[f], widths[w],
                   ret, linesizes[0], linesizes[1], linesizes[2], linesizes[3]);
            for (unsigned p = 0; p < sizeof(planes) / sizeof(*planes); p++) {
                printf("imglinesize %d %d %d %d\n", formats[f], widths[w],
                       planes[p],
                       av_image_get_linesize(formats[f], widths[w], planes[p]));
            }
        }
    }

    for (unsigned f = 0; f < sizeof(formats) / sizeof(*formats); f++) {
        for (unsigned w = 0; w < sizeof(widths) / sizeof(*widths); w++) {
            int linesizes[4];
            int lret = av_image_fill_linesizes(linesizes, formats[f], widths[w]);
            if (lret < 0)
                continue;
            ptrdiff_t lines64[4];
            for (int i = 0; i < 4; i++)
                lines64[i] = linesizes[i];
            for (unsigned h = 0; h < sizeof(heights) / sizeof(*heights); h++) {
                size_t sizes[4];
                int ret = av_image_fill_plane_sizes(sizes, formats[f], heights[h],
                                                    lines64);
                printf("imgplanesizes %d %d %d %d %d %d %d %d %d %d %d %d %d\n",
                       formats[f], widths[w], heights[h], lret, ret,
                       linesizes[0], linesizes[1], linesizes[2], linesizes[3],
                       (int)sizes[0], (int)sizes[1], (int)sizes[2],
                       (int)sizes[3]);
            }
        }
    }

    for (unsigned f = 0; f < sizeof(formats) / sizeof(*formats); f++) {
        if (formats[f] < 0 || formats[f] >= AV_PIX_FMT_NB)
            continue;
        for (unsigned w = 0; w < sizeof(widths) / sizeof(*widths); w++) {
            for (unsigned h = 0; h < sizeof(heights) / sizeof(*heights); h++) {
                int linesizes[4];
                if (av_image_fill_linesizes(linesizes, formats[f], widths[w]) < 0)
                    continue;
                int size = av_image_get_buffer_size(formats[f], widths[w],
                                                    heights[h], 1);
                uint8_t *buf = size > 0 ? av_malloc((size_t)size) : NULL;
                uint8_t *data[4];
                int ret = av_image_fill_pointers(data, formats[f], heights[h], buf,
                                                 linesizes);
                printf("imgpointers %d %d %d %d", formats[f], widths[w],
                       heights[h], ret);
                for (int i = 0; i < 4; i++)
                    printf(" %" PRIdPTR,
                           data[i] ? data[i] - buf : (ptrdiff_t)-1);
                printf("\n");
                av_free(buf);

                uint8_t *query[4];
                int qret = av_image_fill_pointers(query, formats[f], heights[h],
                                                  NULL, linesizes);
                printf("imgpointers %d %d %d %d -1 -1 -1 -1\n", formats[f],
                       widths[w], heights[h], qret);
            }
        }
    }

    for (unsigned f = 0; f < sizeof(formats) / sizeof(*formats); f++) {
        if (formats[f] < 0 || formats[f] >= AV_PIX_FMT_NB)
            continue;
        for (unsigned w = 0; w < 4; w++) {
            for (unsigned h = 0; h < 4; h++) {
                for (unsigned a = 0; a < sizeof(aligns) / sizeof(*aligns); a++) {
                    uint8_t *data[4] = { 0 };
                    int linesizes[4] = { 0 };
                    int ret = av_image_alloc(data, linesizes, widths[w],
                                             heights[h], formats[f], aligns[a]);
                    printf("imgalloc %d %d %d %d %d", formats[f], widths[w],
                           heights[h], aligns[a], ret);
                    for (int i = 0; i < 4; i++)
                        printf(" %d", linesizes[i]);
                    for (int i = 0; i < 4; i++)
                        printf(" %" PRIdPTR,
                               ret >= 0 && data[i] ? data[i] - data[0]
                                                   : (ptrdiff_t)-1);
                    printf("\n");
                    if (ret >= 0)
                        av_free(data[0]);
                }
            }
        }
    }

    for (unsigned f = 0; f < sizeof(formats) / sizeof(*formats); f++) {
        for (unsigned w = 0; w < sizeof(widths) / sizeof(*widths); w++) {
            for (unsigned h = 0; h < sizeof(heights) / sizeof(*heights); h++) {
                for (unsigned a = 0; a < sizeof(aligns) / sizeof(*aligns); a++) {
                    printf("imgbufsize %d %d %d %d %d\n", formats[f],
                           widths[w], heights[h], aligns[a],
                           av_image_get_buffer_size(formats[f], widths[w],
                                                    heights[h], aligns[a]));
                }
            }
        }
    }

    static const struct { unsigned w, h; int64_t max_pixels; int fmt; } checks[] = {
        { 0, 1, INT64_MAX, AV_PIX_FMT_NONE },
        { 1, 0, INT64_MAX, AV_PIX_FMT_NONE },
        { 1, 1, INT64_MAX, AV_PIX_FMT_NONE },
        { 1920, 1080, INT64_MAX, AV_PIX_FMT_NONE },
        { 1920, 1080, 2073600, AV_PIX_FMT_NONE },
        { 1920, 1080, 2073599, AV_PIX_FMT_NONE },
        { 1, 1, 0, AV_PIX_FMT_NONE },
        { 100, 100, 9999, AV_PIX_FMT_NONE },
        { 100, 100, 10000, AV_PIX_FMT_NONE },
        { 0xffffffffu, 1, INT64_MAX, AV_PIX_FMT_NONE },
        { 0x80000000u, 1, INT64_MAX, AV_PIX_FMT_NONE },
        { 0x7fffffffu, 1, INT64_MAX, AV_PIX_FMT_NONE },
        { 4096, 4096, INT64_MAX, AV_PIX_FMT_YUV420P },
        { 4096, 4096, INT64_MAX, AV_PIX_FMT_RGB24 },
    };
    for (unsigned i = 0; i < sizeof(checks) / sizeof(*checks); i++) {
        printf("imgcheck %u %u %" PRId64 " %d %d\n", checks[i].w,
               checks[i].h, checks[i].max_pixels, checks[i].fmt,
               av_image_check_size2(checks[i].w, checks[i].h,
                                    checks[i].max_pixels, checks[i].fmt,
                                    0, NULL));
    }

    static const struct { unsigned w, h; int num, den; } sars[] = {
        { 1920, 1080, 0, 1 }, { 1920, 1080, 1, 1 }, { 1920, 1080, 4, 3 },
        { 1920, 1080, 3, 4 }, { 1920, 1080, 16, 9 }, { 1, 1, 1, 2 },
        { 1, 1, 2, 1 }, { 1920, 1080, 0, 0 }, { 1920, 1080, 1, 0 },
        { 1920, 1080, -1, 1 }, { 1920, 1080, 1, 100000 },
    };
    for (unsigned i = 0; i < sizeof(sars) / sizeof(*sars); i++) {
        AVRational sar = { sars[i].num, sars[i].den };
        printf("imgsar %u %u %d %d %d\n", sars[i].w, sars[i].h,
               sars[i].num, sars[i].den,
               av_image_check_sar(sars[i].w, sars[i].h, sar));
    }

    static const int copy_formats[] = {
        AV_PIX_FMT_YUV420P, AV_PIX_FMT_RGB24, AV_PIX_FMT_RGBA, AV_PIX_FMT_PAL8,
        AV_PIX_FMT_MONOWHITE, AV_PIX_FMT_GRAY8, AV_PIX_FMT_RGB8,
        AV_PIX_FMT_BGR4_BYTE, AV_PIX_FMT_YUV420P10BE, AV_PIX_FMT_RGBA64BE,
        AV_PIX_FMT_GBRAPF32BE,
    };
    static const int dims[][2] = { { 1, 1 }, { 3, 2 }, { 4, 3 } };
    static const uint32_t fill_color_values[4] = { 0x11, 0x22, 0x33, 0x44 };
    for (unsigned f = 0; f < sizeof(copy_formats) / sizeof(*copy_formats); f++) {
        for (unsigned d = 0; d < sizeof(dims) / sizeof(*dims); d++) {
            for (unsigned a = 0; a < 3; a++) {
                int align = aligns[a];
                int size = av_image_get_buffer_size(copy_formats[f], dims[d][0],
                                                    dims[d][1], align);
                if (size <= 0)
                    continue;
                uint8_t *src_buf = av_malloc((size_t)size);
                uint8_t *dst_buf = av_malloc((size_t)size);
                uint8_t *uc_buf = av_malloc((size_t)size);
                uint8_t *copy2_buf = av_malloc((size_t)size);
                uint8_t *src_data[4], *dst_data[4], *uc_data[4], *copy2_data[4];
                int src_lines[4], dst_lines[4];
                ptrdiff_t uc_lines[4];
                img_fill_pattern(src_buf, (size_t)size);
                memset(dst_buf, 0xAA, (size_t)size);
                memset(uc_buf, 0xAA, (size_t)size);
                memset(copy2_buf, 0xAA, (size_t)size);
                int ret = av_image_fill_arrays(src_data, src_lines, src_buf,
                                               copy_formats[f], dims[d][0],
                                               dims[d][1], align);
                av_image_fill_arrays(dst_data, dst_lines, dst_buf, copy_formats[f],
                                     dims[d][0], dims[d][1], align);
                av_image_fill_arrays(uc_data, dst_lines, uc_buf, copy_formats[f],
                                     dims[d][0], dims[d][1], align);
                av_image_fill_arrays(copy2_data, dst_lines, copy2_buf,
                                     copy_formats[f], dims[d][0], dims[d][1], align);
                for (int i = 0; i < 4; i++)
                    uc_lines[i] = dst_lines[i];
                av_image_copy(dst_data, dst_lines,
                              (const uint8_t * const *)src_data, src_lines,
                              copy_formats[f], dims[d][0], dims[d][1]);
                av_image_copy_uc_from(uc_data, uc_lines,
                                      (const uint8_t * const *)src_data,
                                      uc_lines, copy_formats[f], dims[d][0],
                                      dims[d][1]);
                av_image_copy2(copy2_data, dst_lines, src_data, src_lines,
                               copy_formats[f], dims[d][0], dims[d][1]);
                printf("imgcopy %d %d %d %d %d %d %016" PRIx64 " %016" PRIx64
                       " %016" PRIx64 "\n", copy_formats[f], dims[d][0], dims[d][1],
                       align, ret, size, fnv1a(dst_buf, (size_t)size),
                       fnv1a(uc_buf, (size_t)size), fnv1a(copy2_buf, (size_t)size));

                uint8_t *packed = av_malloc((size_t)size);
                memset(packed, 0xAA, (size_t)size);
                int packed_ret = av_image_copy_to_buffer(
                    packed, size, (const uint8_t * const *)src_data, src_lines,
                    copy_formats[f], dims[d][0], dims[d][1], align);
                printf("imgcopybuf %d %d %d %d %d %d %016" PRIx64 "\n",
                       copy_formats[f], dims[d][0], dims[d][1], align, packed_ret,
                       size, fnv1a(packed, (size_t)size));

                uint8_t *fill_buf = av_malloc((size_t)size);
                uint8_t *fill_data[4];
                int fill_lines[4];
                ptrdiff_t fill_lines64[4];
                av_image_fill_arrays(fill_data, fill_lines, fill_buf,
                                     copy_formats[f], dims[d][0], dims[d][1], align);
                for (int i = 0; i < 4; i++)
                    fill_lines64[i] = fill_lines[i];
                memset(fill_buf, 0xAA, (size_t)size);
                int fill_ret = av_image_fill_color(
                    fill_data, fill_lines64, copy_formats[f], fill_color_values,
                    dims[d][0], dims[d][1], 0);
                printf("imgfillcolor %d %d %d %d %d %016" PRIx64 "\n",
                       copy_formats[f], dims[d][0], dims[d][1], align, fill_ret,
                       fnv1a(fill_buf, (size_t)size));

                for (int range_index = 0; range_index < 2; range_index++) {
                    int range = range_index ? AVCOL_RANGE_JPEG : AVCOL_RANGE_MPEG;
                    memset(fill_buf, 0xAA, (size_t)size);
                    int black_ret = av_image_fill_black(
                        fill_data, fill_lines64, copy_formats[f], range,
                        dims[d][0], dims[d][1]);
                    printf("imgfillblack %d %d %d %d %d %d %016" PRIx64 "\n",
                           copy_formats[f], dims[d][0], dims[d][1], align,
                           range, black_ret, fnv1a(fill_buf, (size_t)size));
                }

                uint8_t *arrays_buf = av_malloc((size_t)size);
                uint8_t *arrays_data[4];
                int arrays_lines[4];
                int arrays_ret = av_image_fill_arrays(
                    arrays_data, arrays_lines, arrays_buf, copy_formats[f],
                    dims[d][0], dims[d][1], align);
                printf("imgfillarrays %d %d %d %d %d", copy_formats[f],
                       dims[d][0], dims[d][1], align, arrays_ret);
                for (int i = 0; i < 4; i++)
                    printf(" %d", arrays_lines[i]);
                for (int i = 0; i < 4; i++)
                    printf(" %" PRIdPTR,
                           arrays_data[i] ? arrays_data[i] - arrays_buf
                                          : (ptrdiff_t)-1);
                printf("\n");

                av_free(src_buf);
                av_free(dst_buf);
                av_free(uc_buf);
                av_free(copy2_buf);
                av_free(packed);
                av_free(fill_buf);
                av_free(arrays_buf);
            }
        }
    }

    {
        uint8_t src[64], dst[64], uc_dst[64];
        img_fill_pattern(src, sizeof(src));
        memset(dst, 0xAA, sizeof(dst));
        memset(uc_dst, 0xAA, sizeof(uc_dst));
        av_image_copy_plane(dst, 8, src, 7, 5, 4);
        av_image_copy_plane_uc_from(uc_dst, 8, src, 7, 5, 4);
        printf("imgcopyplane %016" PRIx64 " %016" PRIx64 "\n",
               fnv1a(dst, sizeof(dst)), fnv1a(uc_dst, sizeof(uc_dst)));
    }

    static const int pal_formats[] = {
        AV_PIX_FMT_RGB8, AV_PIX_FMT_BGR8, AV_PIX_FMT_RGB4_BYTE,
        AV_PIX_FMT_BGR4_BYTE, AV_PIX_FMT_GRAY8, AV_PIX_FMT_PAL8,
    };
    for (unsigned i = 0; i < sizeof(pal_formats) / sizeof(*pal_formats); i++) {
        uint32_t pal[256];
        memset(pal, 0xAA, sizeof(pal));
        int ret = avpriv_set_systematic_pal2(pal, pal_formats[i]);
        printf("imgputpal %d %d %016" PRIx64 "\n", pal_formats[i], ret,
               fnv1a((const uint8_t *)pal, sizeof(pal)));
    }
}

/* libavutil/mem.c and mem.h: limits, duplication, repeated copies and the
 * fast-growth policy. */
static void mem_records(void)
{
    static const size_t mults[][2] = {
        { 0, 0 }, { 1, 1 }, { 2, 3 }, { 255, 257 }, { 65535, 65535 },
        { SIZE_MAX, 1 }, { SIZE_MAX, 2 }, { SIZE_MAX / 2 + 1, 2 },
    };
    for (unsigned i = 0; i < sizeof(mults) / sizeof(*mults); i++) {
        size_t result = 0;
        int ret = av_size_mult(mults[i][0], mults[i][1], &result);
        printf("memmult %zu %zu %d %zu\n", mults[i][0], mults[i][1], ret,
               result);
    }

    printf("memdefault %d\n", INT_MAX);

    static const size_t limits[] = { 7, 16, 64 };
    static const size_t limit_sizes[] = { 0, 1, 7, 8, 16, 17 };
    for (unsigned i = 0; i < sizeof(limits) / sizeof(*limits); i++) {
        av_max_alloc(limits[i]);
        for (unsigned j = 0; j < sizeof(limit_sizes) / sizeof(*limit_sizes); j++) {
            void *p = av_malloc(limit_sizes[j]);
            printf("memlimit %zu %zu %d\n", limits[i], limit_sizes[j],
                   p != NULL);
            av_free(p);
        }
    }
    av_max_alloc(INT_MAX);

    static const size_t zero_sizes[] = { 0, 1, 3, 8, 17 };
    for (unsigned i = 0; i < sizeof(zero_sizes) / sizeof(*zero_sizes); i++) {
        uint8_t *p = av_mallocz(zero_sizes[i]);
        printf("memallocz %zu ", zero_sizes[i]);
        if (zero_sizes[i])
            print_hex(p, (int)zero_sizes[i]);
        else
            printf("-");
        printf("\n");
        av_free(p);
    }

    static const size_t arrays[][2] = {
        { 0, 0 }, { 1, 1 }, { 2, 3 }, { 7, 9 }, { 65535, 65535 },
        { 65536, 65536 },
    };
    for (unsigned i = 0; i < sizeof(arrays) / sizeof(*arrays); i++) {
        void *p = av_malloc_array(arrays[i][0], arrays[i][1]);
        printf("memmallocarray %zu %zu %d\n", arrays[i][0], arrays[i][1],
               p != NULL);
        av_free(p);
        p = av_calloc(arrays[i][0], arrays[i][1]);
        printf("memcalloc %zu %zu %d\n", arrays[i][0], arrays[i][1],
               p != NULL);
        av_free(p);
    }

    static const uint8_t dup_data[] = { 0x00, 0x01, 0x7f, 0x80, 0xff };
    static const size_t dup_sizes[] = { 0, 1, 5 };
    for (unsigned i = 0; i < sizeof(dup_sizes) / sizeof(*dup_sizes); i++) {
        uint8_t *p = av_memdup(dup_data, dup_sizes[i]);
        printf("memmemdup ");
        if (dup_sizes[i]) {
            print_hex(dup_data, (int)dup_sizes[i]);
            printf(" ");
            print_hex(p, (int)dup_sizes[i]);
        } else {
            printf("- -");
        }
        printf("\n");
        av_free(p);
    }

    static const char *strings[] = { "", "a", "hello", "hello world" };
    for (unsigned i = 0; i < sizeof(strings) / sizeof(*strings); i++) {
        char *p = av_strdup(strings[i]);
        size_t len = strlen(strings[i]) + 1;
        printf("memstrdup ");
        print_hex((const uint8_t *)strings[i], (int)len);
        printf(" ");
        print_hex((const uint8_t *)p, (int)len);
        printf("\n");
        av_free(p);
    }

    static const struct { const char *text; size_t in_len; size_t len; } ncases[] = {
        { "hello", 6, 0 },
        { "hello", 6, 3 },
        { "hello", 6, 5 },
        { "hello", 6, 7 },
        { "hello\0world", 11, 5 },
        { "hello\0world", 11, 11 },
    };
    for (unsigned i = 0; i < sizeof(ncases) / sizeof(*ncases); i++) {
        char *p = av_strndup(ncases[i].text, ncases[i].len);
        printf("memstrndup %zu ", ncases[i].len);
        print_hex((const uint8_t *)ncases[i].text, (int)ncases[i].in_len);
        printf(" ");
        print_hex((const uint8_t *)p, (int)strlen(p) + 1);
        printf("\n");
        av_free(p);
    }

    static const struct { int back; int cnt; } backs[] = {
        { 0, 5 },
        { 1, 1 }, { 1, 4 }, { 1, 7 }, { 1, 16 }, { 1, 40 },
        { 2, 3 }, { 2, 16 }, { 2, 33 },
        { 3, 2 }, { 3, 15 }, { 3, 31 },
        { 4, 4 }, { 4, 16 },
        { 5, 9 }, { 5, 16 }, { 5, 50 },
        { 7, 100 },
        { 8, 64 },
    };
    for (unsigned i = 0; i < sizeof(backs) / sizeof(*backs); i++) {
        uint8_t buf[128];
        memset(buf, 0xaa, sizeof(buf));
        for (int k = 0; k < backs[i].back; k++)
            buf[k] = (uint8_t)(0x10 + k);
        av_memcpy_backptr(buf + backs[i].back, backs[i].back, backs[i].cnt);
        printf("membackptr %d %d ", backs[i].back, backs[i].cnt);
        print_hex(buf, backs[i].back + backs[i].cnt);
        printf("\n");
    }

    static const struct { unsigned int size; size_t min; size_t limit; } fasts[] = {
        { 0, 0, INT_MAX },
        { 0, 1, INT_MAX },
        { 10, 10, INT_MAX },
        { 10, 11, INT_MAX },
        { 100, 101, INT_MAX },
        { 100, 200, INT_MAX },
        { 1000, 1500, INT_MAX },
        { 0, 64, 64 },
        { 0, 65, 64 },
        { 0, 100, 64 },
    };
    for (unsigned i = 0; i < sizeof(fasts) / sizeof(*fasts); i++) {
        unsigned int size = fasts[i].size;
        av_max_alloc(fasts[i].limit);
        uint8_t *p = av_fast_realloc(NULL, &size, fasts[i].min);
        printf("memfast %u %zu %zu %u\n", fasts[i].size, fasts[i].min,
               fasts[i].limit, size);
        av_free(p);
    }
    av_max_alloc(INT_MAX);

    static const size_t reallocs[][2] = {
        { 0, 0 }, { 0, 4 }, { 4, 4 }, { 4, 8 }, { 8, 4 }, { 8, 0 },
    };
    for (unsigned i = 0; i < sizeof(reallocs) / sizeof(*reallocs); i++) {
        size_t old_size = reallocs[i][0];
        size_t new_size = reallocs[i][1];
        size_t keep = old_size < new_size ? old_size : new_size;
        uint8_t *p = av_malloc(old_size);
        for (size_t k = 0; k < old_size; k++)
            p[k] = (uint8_t)(0x20 + k);
        uint8_t *q = av_realloc(p, new_size);
        printf("memrealloc %zu %zu %d ", old_size, new_size, q != NULL);
        if (q && keep)
            print_hex(q, (int)keep);
        else
            printf("-");
        printf("\n");
        av_free(q);
    }

    static const size_t realloc_fs[][2] = {
        { 0, 0 }, { 1, 8 }, { 7, 9 }, { 65535, 65535 }, { SIZE_MAX, 2 },
    };
    for (unsigned i = 0; i < sizeof(realloc_fs) / sizeof(*realloc_fs); i++) {
        void *p = av_realloc_f(NULL, realloc_fs[i][0], realloc_fs[i][1]);
        printf("memreallocf %zu %zu %d\n", realloc_fs[i][0],
               realloc_fs[i][1], p != NULL);
        av_free(p);
        p = av_realloc_array(NULL, realloc_fs[i][0], realloc_fs[i][1]);
        printf("memreallocarray %zu %zu %d\n", realloc_fs[i][0],
               realloc_fs[i][1], p != NULL);
        av_free(p);
    }
}

/* libavutil/log.c and log.h: constants, item helpers and line formatting. */
typedef struct LogTestContext {
    const AVClass *avc;
} LogTestContext;

static const AVClass log_item_class = {
    .class_name = "LogItem",
    .version = 60 << 16,
    .category = AV_CLASS_CATEGORY_DECODER,
};

static int log_format_line2_msg(int level, int line_size, int *print_prefix,
                                char *line, const char *fmt, ...)
{
    va_list vl;
    va_start(vl, fmt);
    int ret = av_log_format_line2(NULL, level, fmt, vl, line, line_size,
                                  print_prefix);
    va_end(vl);
    return ret;
}

static void log_records(void)
{
#define LOG_VALUE(name) printf(" %d", AV_LOG_##name)
    printf("logconst levels");
    LOG_VALUE(QUIET);
    LOG_VALUE(PANIC);
    LOG_VALUE(FATAL);
    LOG_VALUE(ERROR);
    LOG_VALUE(WARNING);
    LOG_VALUE(INFO);
    LOG_VALUE(VERBOSE);
    LOG_VALUE(DEBUG);
    LOG_VALUE(TRACE);
    LOG_VALUE(MAX_OFFSET);
    printf("\n");
#undef LOG_VALUE
#define LOG_FLAG(name) printf(" %d", AV_LOG_##name)
    printf("logconst flags");
    LOG_FLAG(SKIP_REPEATED);
    LOG_FLAG(PRINT_LEVEL);
    LOG_FLAG(PRINT_TIME);
    LOG_FLAG(PRINT_DATETIME);
    printf("\n");
#undef LOG_FLAG
#define LOG_CATEGORY(name) printf(" %d", AV_CLASS_CATEGORY_##name)
    printf("logconst categories");
    LOG_CATEGORY(NA);
    LOG_CATEGORY(INPUT);
    LOG_CATEGORY(OUTPUT);
    LOG_CATEGORY(MUXER);
    LOG_CATEGORY(DEMUXER);
    LOG_CATEGORY(ENCODER);
    LOG_CATEGORY(DECODER);
    LOG_CATEGORY(FILTER);
    LOG_CATEGORY(BITSTREAM_FILTER);
    LOG_CATEGORY(SWSCALER);
    LOG_CATEGORY(SWRESAMPLER);
    LOG_CATEGORY(HWDEVICE);
    LOG_CATEGORY(DEVICE_VIDEO_OUTPUT);
    LOG_CATEGORY(DEVICE_VIDEO_INPUT);
    LOG_CATEGORY(DEVICE_AUDIO_OUTPUT);
    LOG_CATEGORY(DEVICE_AUDIO_INPUT);
    LOG_CATEGORY(DEVICE_OUTPUT);
    LOG_CATEGORY(DEVICE_INPUT);
    LOG_CATEGORY(NB);
    printf("\n");
#undef LOG_CATEGORY
    printf("logconst state %u\n", (unsigned)AV_CLASS_STATE_INITIALIZED);
    printf("logconst c 5 %d\n", AV_LOG_C(5));

    static const int categories[] = {
        AV_CLASS_CATEGORY_NA,              AV_CLASS_CATEGORY_INPUT,
        AV_CLASS_CATEGORY_OUTPUT,          AV_CLASS_CATEGORY_MUXER,
        AV_CLASS_CATEGORY_DEMUXER,         AV_CLASS_CATEGORY_ENCODER,
        AV_CLASS_CATEGORY_DECODER,         AV_CLASS_CATEGORY_FILTER,
        AV_CLASS_CATEGORY_BITSTREAM_FILTER, AV_CLASS_CATEGORY_SWSCALER,
        AV_CLASS_CATEGORY_SWRESAMPLER,     AV_CLASS_CATEGORY_HWDEVICE,
        AV_CLASS_CATEGORY_DEVICE_VIDEO_OUTPUT, AV_CLASS_CATEGORY_DEVICE_VIDEO_INPUT,
        AV_CLASS_CATEGORY_DEVICE_AUDIO_OUTPUT, AV_CLASS_CATEGORY_DEVICE_AUDIO_INPUT,
        AV_CLASS_CATEGORY_DEVICE_OUTPUT,   AV_CLASS_CATEGORY_DEVICE_INPUT,
        AV_CLASS_CATEGORY_NB,              12, 99,
    };
    for (unsigned i = 0; i < sizeof(categories) / sizeof(*categories); i++) {
        int category = categories[i];
        printf("logcat %d %d %d\n", category,
               AV_IS_INPUT_DEVICE(category) ? 1 : 0,
               AV_IS_OUTPUT_DEVICE(category) ? 1 : 0);
    }

    LogTestContext item = { &log_item_class };
    printf("logitem %s %d %s %d\n", log_item_class.class_name,
           (int)log_item_class.category, av_default_item_name(&item),
           (int)av_default_get_category(&item));

    static const struct {
        int level;
        int prefix;
        int size;
        int flags;
        const char *msg;
    } formats[] = {
        { AV_LOG_INFO,    1, 32, 0,                 "hello\n" },
        { AV_LOG_INFO,    0, 32, 0,                 "hello\n" },
        { AV_LOG_INFO,    1, 32, 0,                 "no newline" },
        { AV_LOG_INFO,    1, 32, 0,                 "" },
        { AV_LOG_WARNING, 1, 32, AV_LOG_PRINT_LEVEL, "hot\n" },
        { AV_LOG_WARNING, 0, 32, AV_LOG_PRINT_LEVEL, "hot\n" },
        { AV_LOG_INFO,    1,  5, 0,                 "hello\n" },
        { AV_LOG_INFO,    1,  0, 0,                 "hello\n" },
    };
    for (unsigned i = 0; i < sizeof(formats) / sizeof(*formats); i++) {
        char line[64];
        int prefix = formats[i].prefix;
        int msg_len = (int)strlen(formats[i].msg);
        av_log_set_flags(formats[i].flags);
        memset(line, 0xaa, sizeof(line));
        int ret = log_format_line2_msg(formats[i].level, formats[i].size,
                                       &prefix, line, "%s", formats[i].msg);
        printf("logformat %d %d %d %d ", formats[i].level,
               formats[i].prefix, formats[i].size, formats[i].flags);
        if (msg_len)
            print_hex((const uint8_t *)formats[i].msg, msg_len);
        else
            printf("-");
        printf(" %d %d ", ret, prefix);
        if (formats[i].size)
            print_hex((const uint8_t *)line, formats[i].size);
        else
            printf("-");
        printf("\n");
    }
    av_log_set_flags(0);
}

/* libavutil/bswap.h and intreadwrite.h: swaps, byte-order access and block
 * helpers. The records use unaligned pointers for the unaligned macros and
 * 8-byte-aligned buffers for the *A macros. */
static void byteorder_records(void)
{
    static const uint8_t sample[16] = {
        0x01, 0x23, 0x45, 0x67, 0x89, 0xab, 0xcd, 0xef,
        0x10, 0x32, 0x54, 0x76, 0x98, 0xba, 0xdc, 0xfe,
    };
    static const uint16_t swap16_values[] = { 0x0000, 0x1234, 0xffff };
    static const uint32_t swap32_values[] = { 0x00000000, 0x12345678, 0xffffffff };
    static const uint64_t swap64_values[] = {
        0x0000000000000000ULL, 0x0123456789abcdefULL, 0xffffffffffffffffULL,
    };

#define READ_RECORD(name, macro, ptr, size) do { \
        printf("intread %s ", name); \
        print_hex((const uint8_t *)(ptr), size); \
        printf(" %" PRIx64 "\n", (uint64_t)(macro(ptr))); \
    } while (0)
#define WRITE_RECORD(name, macro, value, offset) do { \
        uint64_t buffer[4]; \
        memset(buffer, 0xaa, sizeof(buffer)); \
        macro((uint8_t *)buffer + (offset), (uint64_t)(value)); \
        printf("intwrite %s %" PRIx64 " ", name, (uint64_t)(value)); \
        print_hex((const uint8_t *)buffer, sizeof(buffer)); \
        printf("\n"); \
    } while (0)
#define COPY_RECORD(name, macro, offset) do { \
        uint64_t src[2], dst[4]; \
        uint8_t *src_bytes = (uint8_t *)src; \
        uint8_t *dst_bytes = (uint8_t *)dst; \
        for (int i = 0; i < 16; i++) src_bytes[i] = (uint8_t)(i * 3 + 1); \
        memset(dst, 0xaa, sizeof(dst)); \
        macro(dst_bytes + (offset), src_bytes); \
        printf("intcopy %s ", name); \
        print_hex(src_bytes, 16); \
        printf(" "); \
        print_hex(dst_bytes, sizeof(dst)); \
        printf("\n"); \
    } while (0)
#define ZERO_RECORD(name, macro) do { \
        uint64_t buffer[4]; \
        memset(buffer, 0xaa, sizeof(buffer)); \
        macro((uint8_t *)buffer); \
        printf("intzero %s ", name); \
        print_hex((const uint8_t *)buffer, sizeof(buffer)); \
        printf("\n"); \
    } while (0)

    for (unsigned i = 0; i < sizeof(swap16_values) / sizeof(*swap16_values); i++) {
        uint16_t value = swap16_values[i];
        printf("bswap 16 %04x %04x\n", (unsigned)value, (unsigned)av_bswap16(value));
    }
    for (unsigned i = 0; i < sizeof(swap32_values) / sizeof(*swap32_values); i++) {
        uint32_t value = swap32_values[i];
        printf("bswap 32 %08" PRIx32 " %08" PRIx32 "\n", value, av_bswap32(value));
    }
    for (unsigned i = 0; i < sizeof(swap64_values) / sizeof(*swap64_values); i++) {
        uint64_t value = swap64_values[i];
        printf("bswap 64 %016" PRIx64 " %016" PRIx64 "\n", value, av_bswap64(value));
    }

    READ_RECORD("rb8", AV_RB8, sample, 1);
    READ_RECORD("rl8", AV_RL8, sample, 1);
    READ_RECORD("rb16", AV_RB16, sample + 1, 2);
    READ_RECORD("rl16", AV_RL16, sample + 1, 2);
    READ_RECORD("rn16", AV_RN16, sample + 1, 2);
    READ_RECORD("rb24", AV_RB24, sample + 1, 3);
    READ_RECORD("rl24", AV_RL24, sample + 1, 3);
    READ_RECORD("rb32", AV_RB32, sample + 1, 4);
    READ_RECORD("rl32", AV_RL32, sample + 1, 4);
    READ_RECORD("rn32", AV_RN32, sample + 1, 4);
    READ_RECORD("rb48", AV_RB48, sample + 1, 6);
    READ_RECORD("rl48", AV_RL48, sample + 1, 6);
    READ_RECORD("rb64", AV_RB64, sample + 1, 8);
    READ_RECORD("rl64", AV_RL64, sample + 1, 8);
    READ_RECORD("rn64", AV_RN64, sample + 1, 8);

    uint64_t aligned[2];
    memcpy(aligned, sample, sizeof(aligned));
    READ_RECORD("rba16", AV_RB16A, (const uint8_t *)aligned, 2);
    READ_RECORD("rla16", AV_RL16A, (const uint8_t *)aligned, 2);
    READ_RECORD("rna16", AV_RN16A, (const uint8_t *)aligned, 2);
    READ_RECORD("rba32", AV_RB32A, (const uint8_t *)aligned, 4);
    READ_RECORD("rla32", AV_RL32A, (const uint8_t *)aligned, 4);
    READ_RECORD("rna32", AV_RN32A, (const uint8_t *)aligned, 4);
    READ_RECORD("rba64", AV_RB64A, (const uint8_t *)aligned, 8);
    READ_RECORD("rla64", AV_RL64A, (const uint8_t *)aligned, 8);
    READ_RECORD("rna64", AV_RN64A, (const uint8_t *)aligned, 8);

    WRITE_RECORD("wb8", AV_WB8, 0x5a, 1);
    WRITE_RECORD("wl8", AV_WL8, 0x5a, 1);
    WRITE_RECORD("wb16", AV_WB16, 0x1234, 1);
    WRITE_RECORD("wl16", AV_WL16, 0x1234, 1);
    WRITE_RECORD("wn16", AV_WN16, 0x1234, 1);
    WRITE_RECORD("wb24", AV_WB24, 0x123456, 1);
    WRITE_RECORD("wl24", AV_WL24, 0x123456, 1);
    WRITE_RECORD("wb32", AV_WB32, 0x12345678, 1);
    WRITE_RECORD("wl32", AV_WL32, 0x12345678, 1);
    WRITE_RECORD("wn32", AV_WN32, 0x12345678, 1);
    WRITE_RECORD("wb48", AV_WB48, 0x123456789abc, 1);
    WRITE_RECORD("wl48", AV_WL48, 0x123456789abc, 1);
    WRITE_RECORD("wb64", AV_WB64, 0x0123456789abcdef, 1);
    WRITE_RECORD("wl64", AV_WL64, 0x0123456789abcdef, 1);
    WRITE_RECORD("wn64", AV_WN64, 0x0123456789abcdef, 1);

    WRITE_RECORD("wba16", AV_WB16A, 0x1234, 0);
    WRITE_RECORD("wla16", AV_WL16A, 0x1234, 0);
    WRITE_RECORD("wna16", AV_WN16A, 0x1234, 0);
    WRITE_RECORD("wba32", AV_WB32A, 0x12345678, 0);
    WRITE_RECORD("wla32", AV_WL32A, 0x12345678, 0);
    WRITE_RECORD("wna32", AV_WN32A, 0x12345678, 0);
    WRITE_RECORD("wba64", AV_WB64A, 0x0123456789abcdef, 0);
    WRITE_RECORD("wla64", AV_WL64A, 0x0123456789abcdef, 0);
    WRITE_RECORD("wna64", AV_WN64A, 0x0123456789abcdef, 0);

    COPY_RECORD("copy16u", AV_COPY16U, 1);
    COPY_RECORD("copy32u", AV_COPY32U, 1);
    COPY_RECORD("copy64u", AV_COPY64U, 1);
    COPY_RECORD("copy128u", AV_COPY128U, 1);
    COPY_RECORD("copy16", AV_COPY16, 0);
    COPY_RECORD("copy32", AV_COPY32, 0);
    COPY_RECORD("copy64", AV_COPY64, 0);
    COPY_RECORD("copy128", AV_COPY128, 0);

    ZERO_RECORD("zero16", AV_ZERO16);
    ZERO_RECORD("zero32", AV_ZERO32);
    ZERO_RECORD("zero64", AV_ZERO64);
    ZERO_RECORD("zero128", AV_ZERO128);

    {
        uint64_t a = 0x0123456789abcdefULL;
        uint64_t b = 0xfedcba9876543210ULL;
        uint64_t old_a = a;
        uint64_t old_b = b;
        AV_SWAP64(&a, &b);
        printf("intswap64 %016" PRIx64 " %016" PRIx64 " %016" PRIx64 " %016" PRIx64 "\n",
               old_a, old_b, a, b);
    }

#undef READ_RECORD
#undef WRITE_RECORD
#undef COPY_RECORD
#undef ZERO_RECORD
}

static void print_hex_string(const char *s)
{
    for (; *s; s++)
        printf("%02x", (unsigned char)*s);
}

static int cmp_int(const void *va, const void *vb)
{
    int a = *(const int *)va;
    int b = *(const int *)vb;
    return (a > b) - (a < b);
}

typedef struct SortItem {
    int key;
    int tag;
} SortItem;

static int cmp_sort_item(const void *va, const void *vb)
{
    const SortItem *a = va;
    const SortItem *b = vb;
    return (a->key > b->key) - (a->key < b->key);
}

static void qsort_records(void)
{
    int a[] = { 5, -3, 9, 0, 2, 7, -8, 4, 1, 6 };
    AV_QSORT(a, FF_ARRAY_ELEMS(a), int, cmp_int);
    printf("qsort 5,-3,9,0,2,7,-8,4,1,6 ");
    for (unsigned i = 0; i < FF_ARRAY_ELEMS(a); i++)
        printf("%s%d", i ? "," : "", a[i]);
    printf("\n");

    int b[] = { 3, 1 };
    AV_QSORT(b, FF_ARRAY_ELEMS(b), int, cmp_int);
    printf("qsort 3,1 %d,%d\n", b[0], b[1]);

    int c[] = { 7 };
    AV_QSORT(c, FF_ARRAY_ELEMS(c), int, cmp_int);
    printf("qsort 7 %d\n", c[0]);

    int d[] = { 4, 1, 5, 2, 3 };
    int dtmp[FF_ARRAY_ELEMS(d)];
    int *dp = d;
    int *dt = dtmp;
    AV_MSORT(dp, dt, FF_ARRAY_ELEMS(d), int, cmp_int);
    printf("msort 4:0,1:0,5:0,2:0,3:0 ");
    for (unsigned i = 0; i < FF_ARRAY_ELEMS(d); i++)
        printf("%s%d:0", i ? "," : "", dp[i]);
    printf("\n");

    SortItem items[] = { { 2, 1 }, { 1, 2 }, { 2, 3 }, { 0, 4 }, { 1, 5 } };
    SortItem tmp[FF_ARRAY_ELEMS(items)];
    SortItem *p = items;
    SortItem *t = tmp;
    AV_MSORT(p, t, FF_ARRAY_ELEMS(items), SortItem, cmp_sort_item);
    printf("msort 2:1,1:2,2:3,0:4,1:5 ");
    for (unsigned i = 0; i < FF_ARRAY_ELEMS(items); i++)
        printf("%s%d:%d", i ? "," : "", p[i].key, p[i].tag);
    printf("\n");
}

static void print_hex_bytes(const void *data, size_t size)
{
    const unsigned char *bytes = data;
    for (size_t i = 0; i < size; i++)
        printf("%02x", bytes[i]);
}

static void avutil_core_records(void)
{
    for (int i = AVMEDIA_TYPE_UNKNOWN; i <= AVMEDIA_TYPE_NB + 1; i++) {
        const char *name = av_get_media_type_string(i);
        printf("medianame %d ", i);
        if (name)
            print_hex_string(name);
        else
            printf("-");
        printf("\n");
    }

    for (int i = AV_PICTURE_TYPE_NONE; i <= AV_PICTURE_TYPE_BI + 1; i++)
        printf("pictchar %d %d\n", i, (int)av_get_picture_type_char(i));

    static const uint32_t fourccs[] = {
        MKTAG('a', 'v', 'c', '1'), MKTAG('h', '2', '6', '4'),
        MKTAG('0', '0', '0', '0'), MKTAG('.', ' ', '-', '_'),
        MKTAG(0, 0, 0, 0), MKTAG(1, 255, 128, 32),
    };
    for (unsigned i = 0; i < FF_ARRAY_ELEMS(fourccs); i++) {
        char buf[AV_FOURCC_MAX_STRING_SIZE];
        av_fourcc_make_string(buf, fourccs[i]);
        printf("fourccstr %u ", fourccs[i]);
        print_hex_string(buf);
        printf("\n");
    }

    AVRational tb = av_get_time_base_q();
    printf("timebaseq %d %d\n", tb.num, tb.den);

    printf("avutver %u\n", avutil_version());
    printf("avutverparts %d %d %d\n", LIBAVUTIL_VERSION_MAJOR,
           LIBAVUTIL_VERSION_MINOR, LIBAVUTIL_VERSION_MICRO);
    printf("avutident ");
    print_hex_string(LIBAVUTIL_IDENT);
    printf("\n");

    printf("nopts %" PRId64 "\n", (int64_t)AV_NOPTS_VALUE);
}

static void video_enc_params_records(void)
{
    printf("veptype none %d\n", AV_VIDEO_ENC_PARAMS_NONE);
    printf("veptype vp9 %d\n", AV_VIDEO_ENC_PARAMS_VP9);
    printf("veptype h264 %d\n", AV_VIDEO_ENC_PARAMS_H264);
    printf("veptype mpeg2 %d\n", AV_VIDEO_ENC_PARAMS_MPEG2);

    struct VepLayout {
        AVVideoEncParams p;
        AVVideoBlockParams b;
    };
    printf("vepsize %zu %zu %zu\n", sizeof(AVVideoEncParams),
           sizeof(AVVideoBlockParams), offsetof(struct VepLayout, b));

    static const struct { int type; unsigned nb; } alloc_cases[] = {
        { AV_VIDEO_ENC_PARAMS_NONE, 0 }, { AV_VIDEO_ENC_PARAMS_VP9, 0 },
        { AV_VIDEO_ENC_PARAMS_H264, 1 }, { AV_VIDEO_ENC_PARAMS_MPEG2, 3 },
    };
    for (unsigned i = 0; i < FF_ARRAY_ELEMS(alloc_cases); i++) {
        size_t size = 0;
        AVVideoEncParams *par = av_video_enc_params_alloc(alloc_cases[i].type,
                                                          alloc_cases[i].nb, &size);
        printf("vepalloc %d %u %zu ", alloc_cases[i].type, alloc_cases[i].nb, size);
        print_hex_bytes(par, size);
        printf("\n");
        av_free(par);
    }

    static const struct { int type; unsigned nb; } side_cases[] = {
        { AV_VIDEO_ENC_PARAMS_H264, 0 }, { AV_VIDEO_ENC_PARAMS_MPEG2, 2 },
    };
    for (unsigned i = 0; i < FF_ARRAY_ELEMS(side_cases); i++) {
        AVFrame *frame = av_frame_alloc();
        av_video_enc_params_create_side_data(frame, side_cases[i].type, side_cases[i].nb);
        const AVFrameSideData *sd =
            av_frame_get_side_data(frame, AV_FRAME_DATA_VIDEO_ENC_PARAMS);
        printf("vepside %d %u %d %zu ", side_cases[i].type, side_cases[i].nb,
               sd->type, sd->size);
        print_hex_bytes(sd->data, sd->size);
        printf("\n");
        av_frame_free(&frame);
    }
}

static void stereo3d_records(void)
{
    AVStereo3D *stereo = av_stereo3d_alloc();
    printf("s3dsize %zu ", sizeof(AVStereo3D));
    for (size_t i = 0; i < sizeof(AVStereo3D); i++)
        printf("%02x", ((const unsigned char *)stereo)[i]);
    printf("\n");
    av_free(stereo);

    AVFrame *frame = av_frame_alloc();
    AVStereo3D *side = av_stereo3d_create_side_data(frame);
    printf("s3dside %d %zu ", AV_FRAME_DATA_STEREO3D, sizeof(AVStereo3D));
    for (size_t i = 0; i < sizeof(AVStereo3D); i++)
        printf("%02x", ((const unsigned char *)side)[i]);
    printf("\n");
    av_frame_free(&frame);

    for (unsigned i = 0; i <= AV_STEREO3D_UNSPEC + 1; i++) {
        printf("s3dtype %u ", i);
        print_hex_string(av_stereo3d_type_name(i));
        printf("\n");
    }
    static const char * const type_names[] = {
        "2D", "side by side", "top and bottom", "frame alternate",
        "checkerboard", "side by side (quincunx subsampling)",
        "interleaved lines", "interleaved columns", "unspecified",
    };
    for (unsigned i = 0; i < FF_ARRAY_ELEMS(type_names); i++) {
        printf("s3dfrom ");
        print_hex_string(type_names[i]);
        printf(" %d\n", av_stereo3d_from_name(type_names[i]));
    }
    printf("s3dfrom ");
    print_hex_string("no such type");
    printf(" %d\n", av_stereo3d_from_name("no such type"));

    for (unsigned i = 0; i <= AV_STEREO3D_VIEW_UNSPEC + 1; i++) {
        printf("s3dview %u ", i);
        print_hex_string(av_stereo3d_view_name(i));
        printf("\n");
    }
    static const char * const view_names[] = {
        "packed", "left", "right", "unspecified",
    };
    for (unsigned i = 0; i < FF_ARRAY_ELEMS(view_names); i++) {
        printf("s3dviewfrom ");
        print_hex_string(view_names[i]);
        printf(" %d\n", av_stereo3d_view_from_name(view_names[i]));
    }
    printf("s3dviewfrom ");
    print_hex_string("no such view");
    printf(" %d\n", av_stereo3d_view_from_name("no such view"));

    for (unsigned i = 0; i <= AV_PRIMARY_EYE_RIGHT + 1; i++) {
        printf("s3deye %u ", i);
        print_hex_string(av_stereo3d_primary_eye_name(i));
        printf("\n");
    }
    static const char * const eye_names[] = {
        "none", "left", "right",
    };
    for (unsigned i = 0; i < FF_ARRAY_ELEMS(eye_names); i++) {
        printf("s3deyefrom ");
        print_hex_string(eye_names[i]);
        printf(" %d\n", av_stereo3d_primary_eye_from_name(eye_names[i]));
    }
    printf("s3deyefrom ");
    print_hex_string("no such eye");
    printf(" %d\n", av_stereo3d_primary_eye_from_name("no such eye"));
}

static void ffmath_records(void)
{
    static const double doubles[] = {
        -300.0, -100.0, -10.0, -3.0, -1.0, -0.5, 0.0, 0.5,
        1.0, 2.0, 3.0, 10.0, 100.0, 308.0, 1.5, -1.5,
    };
    for (unsigned i = 0; i < sizeof(doubles) / sizeof(*doubles); i++) {
        double x = doubles[i];
        printf("ffexp10 %016" PRIx64 " %016" PRIx64 "\n",
               av_double2int(x), av_double2int(ff_exp10(x)));
    }

    static const float floats[] = {
        -30.0f, -10.0f, -1.0f, -0.5f, 0.0f, 0.5f, 1.0f, 2.0f,
        3.0f, 10.0f, 30.0f, 38.0f, 1.5f, -1.5f,
    };
    for (unsigned i = 0; i < sizeof(floats) / sizeof(*floats); i++) {
        float x = floats[i];
        printf("ffexp10f %08" PRIx32 " %08" PRIx32 "\n",
               av_float2int(x), av_float2int(ff_exp10f(x)));
    }

    static const struct { float x, y; } pows[] = {
        { 1.0f, 0.0f }, { 2.0f, 3.0f }, { 0.5f, 2.0f }, { 10.0f, -2.0f },
        { 1.5f, 2.5f }, { 1000.0f, 0.1f }, { 3.5f, 7.0f }, { 0.1f, -3.0f },
        { 2.0f, -0.5f }, { 123.456f, 1.234f },
    };
    for (unsigned i = 0; i < sizeof(pows) / sizeof(*pows); i++) {
        printf("fffastpowf %08" PRIx32 " %08" PRIx32 " %08" PRIx32 "\n",
               av_float2int(pows[i].x), av_float2int(pows[i].y),
               av_float2int(ff_fast_powf(pows[i].x, pows[i].y)));
    }
}

static void mastering_records(void)
{
    size_t size = 0;
    AVMasteringDisplayMetadata *md =
        av_mastering_display_metadata_alloc_size(&size);
    printf("mdalloc %zu ", size);
    print_hex((const uint8_t *)md, (int)size);
    printf("\n");
    av_freep(&md);

    AVContentLightMetadata *cl = av_content_light_metadata_alloc(&size);
    printf("clalloc %zu ", size);
    print_hex((const uint8_t *)cl, (int)size);
    printf("\n");
    av_freep(&cl);

    AVFrame *frame = av_frame_alloc();
    md = av_mastering_display_metadata_create_side_data(frame);
    AVFrameSideData *sd =
        av_frame_get_side_data(frame, AV_FRAME_DATA_MASTERING_DISPLAY_METADATA);
    printf("mdside %d %zu ", (int)sd->type, sd->size);
    print_hex(sd->data, (int)sd->size);
    printf("\n");
    av_frame_free(&frame);

    frame = av_frame_alloc();
    cl = av_content_light_metadata_create_side_data(frame);
    sd = av_frame_get_side_data(frame, AV_FRAME_DATA_CONTENT_LIGHT_LEVEL);
    printf("clside %d %zu ", (int)sd->type, sd->size);
    print_hex(sd->data, (int)sd->size);
    printf("\n");
    av_frame_free(&frame);
}

static void timestamp_records(void)
{
    static const int64_t stamps[] = {
        INT64_MIN, INT64_MIN + 1, -90000, -1, 0, 1, 23, 1000, 90000,
        1234567, INT64_C(1) << 40, INT64_MAX,
    };
    for (unsigned i = 0; i < sizeof(stamps) / sizeof(*stamps); i++)
        printf("tstr %" PRId64 " %s\n", stamps[i], av_ts2str(stamps[i]));

    static const struct { int64_t ts; int num; int den; } times[] = {
        { AV_NOPTS_VALUE, 1, 1000 },
        { AV_NOPTS_VALUE, -1, 1 },
        { 0, 1, 1000 },
        { 0, -1, 1 },
        { 1, 1, 1000 },
        { -1, 1, 1000 },
        { 1, 1, 3 },
        { 10, 1, 7 },
        { 123456, 1, 90000 },
        { 90000, 1, 90000 },
        { 1, 1001, 30000 },
        { 1, 1, 1000000000 },
        { -1, 1, 1000000000 },
        { INT64_MAX, 1000000, 1 },
        { INT64_MIN + 1, 1, 1 },
        { INT64_MIN + 1, -1000, 1 },
        { 100, 0, 1 },
        { 42, 24000, 1001 },
    };
    for (unsigned i = 0; i < sizeof(times) / sizeof(*times); i++) {
        AVRational tb = { times[i].num, times[i].den };
        printf("ttime %" PRId64 " %d %d %s\n", times[i].ts, times[i].num,
               times[i].den, av_ts2timestr(times[i].ts, &tb));
    }
}

static void md5_records(void)
{
    uint8_t buf[512];
    for (int i = 0; i < 512; i++)
        buf[i] = (uint8_t)(i * 37 + 11);

    static const int lengths[] = { 0, 1, 3, 55, 56, 57, 63, 64, 65, 200, 511, 512 };
    for (unsigned i = 0; i < sizeof(lengths) / sizeof(*lengths); i++) {
        uint8_t digest[16];
        av_md5_sum(digest, buf, lengths[i]);
        printf("md5 %d ", lengths[i]);
        print_hex(digest, 16);
        printf("\n");
    }

    static const int chunks[] = { 1, 7, 64 };
    for (unsigned i = 0; i < sizeof(chunks) / sizeof(*chunks); i++) {
        struct AVMD5 *ctx = av_md5_alloc();
        uint8_t digest[16];
        av_md5_init(ctx);
        for (int pos = 0; pos < 512; pos += chunks[i])
            av_md5_update(ctx, buf + pos, FFMIN(chunks[i], 512 - pos));
        av_md5_final(ctx, digest);
        printf("md5chunks 512 %d ", chunks[i]);
        print_hex(digest, 16);
        printf("\n");
        av_free(ctx);
    }
}

static void sha_records(void)
{
    uint8_t buf[512];
    for (int i = 0; i < 512; i++)
        buf[i] = (uint8_t)(i * 37 + 11);

    static const int bits[] = { 160, 224, 256 };
    static const int lengths[] = { 0, 1, 3, 55, 56, 57, 63, 64, 65, 200, 511, 512 };
    for (unsigned b = 0; b < sizeof(bits) / sizeof(*bits); b++) {
        for (unsigned i = 0; i < sizeof(lengths) / sizeof(*lengths); i++) {
            struct AVSHA *ctx = av_sha_alloc();
            uint8_t digest[32];
            av_sha_init(ctx, bits[b]);
            av_sha_update(ctx, buf, lengths[i]);
            av_sha_final(ctx, digest);
            printf("sha %d %d ", bits[b], lengths[i]);
            print_hex(digest, bits[b] / 8);
            printf("\n");
            av_free(ctx);
        }
    }

    static const int chunks[] = { 1, 7, 64 };
    for (unsigned b = 0; b < sizeof(bits) / sizeof(*bits); b++) {
        for (unsigned i = 0; i < sizeof(chunks) / sizeof(*chunks); i++) {
            struct AVSHA *ctx = av_sha_alloc();
            uint8_t digest[32];
            av_sha_init(ctx, bits[b]);
            for (int pos = 0; pos < 512; pos += chunks[i])
                av_sha_update(ctx, buf + pos, FFMIN(chunks[i], 512 - pos));
            av_sha_final(ctx, digest);
            printf("shachunks %d 512 %d ", bits[b], chunks[i]);
            print_hex(digest, bits[b] / 8);
            printf("\n");
            av_free(ctx);
        }
    }

    static const int bad_bits[] = { 0, 128, 512 };
    for (unsigned i = 0; i < sizeof(bad_bits) / sizeof(*bad_bits); i++) {
        struct AVSHA *ctx = av_sha_alloc();
        printf("shaerr %d %d\n", bad_bits[i], av_sha_init(ctx, bad_bits[i]));
        av_free(ctx);
    }
}

static void sha512_records(void)
{
    uint8_t buf[512];
    for (int i = 0; i < 512; i++)
        buf[i] = (uint8_t)(i * 37 + 11);

    static const int bits[] = { 224, 256, 384, 512 };
    static const int lengths[] = { 0, 1, 3, 111, 112, 113, 127, 128, 129, 200, 511, 512 };
    for (unsigned b = 0; b < sizeof(bits) / sizeof(*bits); b++) {
        for (unsigned i = 0; i < sizeof(lengths) / sizeof(*lengths); i++) {
            struct AVSHA512 *ctx = av_sha512_alloc();
            uint8_t digest[64];
            av_sha512_init(ctx, bits[b]);
            av_sha512_update(ctx, buf, lengths[i]);
            av_sha512_final(ctx, digest);
            printf("sha512 %d %d ", bits[b], lengths[i]);
            print_hex(digest, bits[b] / 8);
            printf("\n");
            av_free(ctx);
        }
    }

    static const int chunks[] = { 1, 7, 128 };
    for (unsigned b = 0; b < sizeof(bits) / sizeof(*bits); b++) {
        for (unsigned i = 0; i < sizeof(chunks) / sizeof(*chunks); i++) {
            struct AVSHA512 *ctx = av_sha512_alloc();
            uint8_t digest[64];
            av_sha512_init(ctx, bits[b]);
            for (int pos = 0; pos < 512; pos += chunks[i])
                av_sha512_update(ctx, buf + pos, FFMIN(chunks[i], 512 - pos));
            av_sha512_final(ctx, digest);
            printf("sha512chunks %d 512 %d ", bits[b], chunks[i]);
            print_hex(digest, bits[b] / 8);
            printf("\n");
            av_free(ctx);
        }
    }

    static const int bad_bits[] = { 0, 160, 1024 };
    for (unsigned i = 0; i < sizeof(bad_bits) / sizeof(*bad_bits); i++) {
        struct AVSHA512 *ctx = av_sha512_alloc();
        printf("sha512err %d %d\n", bad_bits[i], av_sha512_init(ctx, bad_bits[i]));
        av_free(ctx);
    }
}

static void hmac_records(void)
{
    uint8_t data[512], key[512];
    for (int i = 0; i < 512; i++) {
        data[i] = (uint8_t)(i * 37 + 11);
        key[i]  = (uint8_t)(i * 13 + 7);
    }

    static const struct {
        enum AVHMACType type;
        const char *name;
        int hashlen;
    } types[] = {
        { AV_HMAC_MD5,    "md5",    16 },
        { AV_HMAC_SHA1,   "sha1",   20 },
        { AV_HMAC_SHA224, "sha224", 28 },
        { AV_HMAC_SHA256, "sha256", 32 },
        { AV_HMAC_SHA384, "sha384", 48 },
        { AV_HMAC_SHA512, "sha512", 64 },
    };

    static const int key_lens[] = { 0, 1, 64, 65, 128, 129, 200 };
    static const int lengths[] = { 0, 1, 55, 56, 64, 65, 111, 112, 128, 129, 200, 512 };
    for (unsigned t = 0; t < sizeof(types) / sizeof(*types); t++) {
        for (unsigned k = 0; k < sizeof(key_lens) / sizeof(*key_lens); k++) {
            for (unsigned i = 0; i < sizeof(lengths) / sizeof(*lengths); i++) {
                AVHMAC *ctx = av_hmac_alloc(types[t].type);
                uint8_t out[64];
                int ret = av_hmac_calc(ctx, data, lengths[i], key, key_lens[k], out, sizeof(out));
                printf("hmaccalc %s %d %d %d ", types[t].name, key_lens[k], lengths[i], ret);
                print_hex(out, ret);
                printf("\n");
                av_hmac_free(ctx);
            }
        }
    }

    static const int chunks[] = { 1, 7, 64 };
    for (unsigned t = 0; t < sizeof(types) / sizeof(*types); t++) {
        for (unsigned c = 0; c < sizeof(chunks) / sizeof(*chunks); c++) {
            AVHMAC *ctx = av_hmac_alloc(types[t].type);
            uint8_t out[64];
            av_hmac_init(ctx, key, 130);
            for (int pos = 0; pos < 512; pos += chunks[c])
                av_hmac_update(ctx, data + pos, FFMIN(chunks[c], 512 - pos));
            int ret = av_hmac_final(ctx, out, sizeof(out));
            printf("hmacstream %s 130 512 %d %d ", types[t].name, chunks[c], ret);
            print_hex(out, ret);
            printf("\n");
            av_hmac_free(ctx);
        }
    }

    for (unsigned t = 0; t < sizeof(types) / sizeof(*types); t++) {
        const int outlens[] = { types[t].hashlen - 1, types[t].hashlen };
        for (unsigned o = 0; o < 2; o++) {
            AVHMAC *ctx = av_hmac_alloc(types[t].type);
            uint8_t out[64];
            memset(out, 0xAA, sizeof(out));
            av_hmac_init(ctx, key, 65);
            av_hmac_update(ctx, data, 200);
            int ret = av_hmac_final(ctx, out, outlens[o]);
            printf("hmacfinal %s %d %d ", types[t].name, outlens[o], ret);
            if (ret > 0)
                print_hex(out, ret);
            else
                printf("-");
            printf("\n");
            av_hmac_free(ctx);
        }
    }
}

static void aes_records(void)
{
    uint8_t key[32], in[64], out[64], iv[16], buf[64];
    for (int i = 0; i < 32; i++)
        key[i] = (uint8_t)(i * 7 + 3);
    for (int i = 0; i < 64; i++)
        in[i] = (uint8_t)(i * 11 + 5);

    static const int bits[] = { 128, 192, 256 };
    for (unsigned b = 0; b < sizeof(bits) / sizeof(*bits); b++) {
        for (int decrypt = 0; decrypt <= 1; decrypt++) {
            struct AVAES *ctx = av_aes_alloc();
            av_aes_init(ctx, key, bits[b], decrypt);
            av_aes_crypt(ctx, out, in, 4, NULL, decrypt);
            printf("aesecb %d %d ", bits[b], decrypt);
            print_hex(out, 64);
            printf("\n");
            av_free(ctx);
        }
    }

    for (unsigned b = 0; b < sizeof(bits) / sizeof(*bits); b++) {
        for (int decrypt = 0; decrypt <= 1; decrypt++) {
            struct AVAES *ctx = av_aes_alloc();
            av_aes_init(ctx, key, bits[b], decrypt);
            for (int i = 0; i < 16; i++)
                iv[i] = (uint8_t)(i * 3 + 1);
            av_aes_crypt(ctx, out, in, 4, iv, decrypt);
            printf("aescbc %d %d ", bits[b], decrypt);
            print_hex(out, 64);
            printf(" ");
            print_hex(iv, 16);
            printf("\n");
            av_free(ctx);
        }
    }

    for (unsigned b = 0; b < sizeof(bits) / sizeof(*bits); b++) {
        for (int decrypt = 0; decrypt <= 1; decrypt++) {
            struct AVAES *ctx = av_aes_alloc();
            av_aes_init(ctx, key, bits[b], decrypt);
            for (int i = 0; i < 16; i++)
                iv[i] = (uint8_t)(i * 3 + 1);
            memcpy(buf, in, 64);
            av_aes_crypt(ctx, buf, buf, 4, iv, decrypt);
            printf("aesinplace %d %d ", bits[b], decrypt);
            print_hex(buf, 64);
            printf(" ");
            print_hex(iv, 16);
            printf("\n");
            av_free(ctx);
        }
    }

    static const int bad_bits[] = { 0, 64, 512 };
    for (unsigned i = 0; i < sizeof(bad_bits) / sizeof(*bad_bits); i++) {
        struct AVAES *ctx = av_aes_alloc();
        printf("aeserr %d %d\n", bad_bits[i], av_aes_init(ctx, key, bad_bits[i], 0));
        av_free(ctx);
    }
}

static void aes_ctr_records(void)
{
    uint8_t key[16], in[64], out[64], buf[64];
    uint8_t iv8[8], iv16[16], low_iv[16], top_iv[16];
    for (int i = 0; i < 16; i++)
        key[i] = (uint8_t)(i * 7 + 3);
    for (int i = 0; i < 64; i++)
        in[i] = (uint8_t)(i * 11 + 5);
    for (int i = 0; i < 8; i++)
        iv8[i] = (uint8_t)(i * 3 + 1);
    for (int i = 0; i < 16; i++)
        iv16[i] = (uint8_t)(i * 5 + 2);
    memset(low_iv, 0, sizeof(low_iv));
    memset(low_iv + 8, 0xff, 8);
    low_iv[15] = 0xfe;
    memset(top_iv, 0xff, sizeof(top_iv));

    struct AVAESCTR *ctr = av_aes_ctr_alloc();
    av_aes_ctr_init(ctr, key);
    av_aes_ctr_set_iv(ctr, iv8);
    av_aes_ctr_crypt(ctr, out, in, 64);
    printf("aesctr ");
    print_hex(out, 64);
    printf(" ");
    print_hex(av_aes_ctr_get_iv(ctr), 16);
    printf("\n");
    av_aes_ctr_free(ctr);

    ctr = av_aes_ctr_alloc();
    av_aes_ctr_init(ctr, key);
    av_aes_ctr_set_iv(ctr, iv8);
    static const int lens[] = { 5, 11, 20, 28 };
    int pos = 0;
    for (int i = 0; i < 4; i++) {
        av_aes_ctr_crypt(ctr, out + pos, in + pos, lens[i]);
        pos += lens[i];
    }
    printf("aesctrchunks ");
    print_hex(out, 64);
    printf(" ");
    print_hex(av_aes_ctr_get_iv(ctr), 16);
    printf("\n");
    av_aes_ctr_free(ctr);

    ctr = av_aes_ctr_alloc();
    av_aes_ctr_init(ctr, key);
    av_aes_ctr_set_full_iv(ctr, iv16);
    av_aes_ctr_crypt(ctr, out, in, 32);
    printf("aesctrfull ");
    print_hex(out, 32);
    printf(" ");
    print_hex(av_aes_ctr_get_iv(ctr), 16);
    printf("\n");
    av_aes_ctr_free(ctr);

    ctr = av_aes_ctr_alloc();
    av_aes_ctr_init(ctr, key);
    av_aes_ctr_set_iv(ctr, iv8);
    memcpy(buf, in, 64);
    av_aes_ctr_crypt(ctr, buf, buf, 64);
    printf("aesctrinplace ");
    print_hex(buf, 64);
    printf(" ");
    print_hex(av_aes_ctr_get_iv(ctr), 16);
    printf("\n");
    av_aes_ctr_free(ctr);

    ctr = av_aes_ctr_alloc();
    av_aes_ctr_init(ctr, key);
    av_aes_ctr_set_iv(ctr, iv8);
    av_aes_ctr_crypt(ctr, out, in, 5);
    av_aes_ctr_increment_iv(ctr);
    av_aes_ctr_crypt(ctr, out + 5, in + 5, 11);
    printf("aesctrinc ");
    print_hex(out, 16);
    printf(" ");
    print_hex(av_aes_ctr_get_iv(ctr), 16);
    printf("\n");
    av_aes_ctr_free(ctr);

    ctr = av_aes_ctr_alloc();
    av_aes_ctr_init(ctr, key);
    av_aes_ctr_set_full_iv(ctr, low_iv);
    av_aes_ctr_crypt(ctr, out, in, 32);
    printf("aesctrwrap ");
    print_hex(out, 32);
    printf(" ");
    print_hex(av_aes_ctr_get_iv(ctr), 16);
    printf("\n");
    av_aes_ctr_free(ctr);

    ctr = av_aes_ctr_alloc();
    av_aes_ctr_init(ctr, key);
    av_aes_ctr_set_full_iv(ctr, top_iv);
    av_aes_ctr_increment_iv(ctr);
    av_aes_ctr_crypt(ctr, out, in, 16);
    printf("aesctrincwrap ");
    print_hex(out, 16);
    printf(" ");
    print_hex(av_aes_ctr_get_iv(ctr), 16);
    printf("\n");
    av_aes_ctr_free(ctr);
}

static void des_records(void)
{
    static const int key_lens[] = { 8, 24 };
    static const int bad_key_lens[] = { 0, 7, 16, 32 };
    uint8_t key[32], iv[8], out[64], buf[64];

    for (int i = 0; i < 32; i++)
        key[i] = (uint8_t)(i * 7 + 3);
    for (int i = 0; i < 8; i++)
        iv[i] = (uint8_t)(i * 5 + 2);

    for (unsigned i = 0; i < sizeof(key_lens) / sizeof(*key_lens); i++) {
        int key_len = key_lens[i];
        int key_bits = key_len * 8;
        AVDES *ctx = av_des_alloc();
        av_des_init(ctx, key, key_bits, 0);
        av_des_crypt(ctx, out, data, 1, NULL, 0);
        printf("desblock %d 0 ", key_len);
        print_hex(out, 8);
        printf("\n");
        av_des_crypt(ctx, out, data, 1, NULL, 1);
        printf("desblock %d 1 ", key_len);
        print_hex(out, 8);
        printf("\n");
        av_free(ctx);

        for (int decrypt = 0; decrypt < 2; decrypt++) {
            ctx = av_des_alloc();
            av_des_init(ctx, key, key_bits, decrypt);
            av_des_crypt(ctx, out, data, 8, NULL, decrypt);
            printf("desecb %d %d ", key_len, decrypt);
            print_hex(out, 64);
            printf("\n");
            av_free(ctx);

            ctx = av_des_alloc();
            av_des_init(ctx, key, key_bits, decrypt);
            memcpy(buf, iv, 8);
            av_des_crypt(ctx, out, data, 8, buf, decrypt);
            printf("descbc %d %d ", key_len, decrypt);
            print_hex(out, 64);
            printf(" ");
            print_hex(buf, 8);
            printf("\n");
            av_free(ctx);

            ctx = av_des_alloc();
            av_des_init(ctx, key, key_bits, decrypt);
            memcpy(buf, iv, 8);
            memcpy(out, data, 64);
            av_des_crypt(ctx, out, out, 8, buf, decrypt);
            printf("desinplace %d %d ", key_len, decrypt);
            print_hex(out, 64);
            printf(" ");
            print_hex(buf, 8);
            printf("\n");
            av_free(ctx);

            ctx = av_des_alloc();
            av_des_init(ctx, key, key_bits, decrypt);
            av_des_crypt(ctx, out, NULL, 1, NULL, decrypt);
            printf("desnull %d %d ", key_len, decrypt);
            print_hex(out, 8);
            printf("\n");
            av_free(ctx);
        }

        ctx = av_des_alloc();
        av_des_init(ctx, key, key_bits, 0);
        av_des_mac(ctx, out, data, 8);
        printf("desmac %d ", key_len);
        print_hex(out, 8);
        printf("\n");
        av_free(ctx);
    }

    for (unsigned i = 0; i < sizeof(bad_key_lens) / sizeof(*bad_key_lens); i++) {
        AVDES *ctx = av_des_alloc();
        int ret = av_des_init(ctx, key, bad_key_lens[i] * 8, 0);
        printf("deserr %d %d\n", bad_key_lens[i], ret);
        av_free(ctx);
    }
}

static void rc4_records(void)
{
    static const int key_lens[] = { 1, 5, 7, 8, 16, 32 };
    static const int chunks[] = { 5, 11, 20, 28 };
    uint8_t key[32], out[64], buf[64];

    for (int i = 0; i < 32; i++)
        key[i] = (uint8_t)(i * 7 + 3);

    for (unsigned i = 0; i < sizeof(key_lens) / sizeof(*key_lens); i++) {
        int len = key_lens[i];
        AVRC4 *ctx = av_rc4_alloc();
        av_rc4_init(ctx, key, len * 8, 0);
        av_rc4_crypt(ctx, out, NULL, 32, NULL, 0);
        printf("rc4ks %d ", len);
        print_hex(out, 32);
        printf("\n");
        av_free(ctx);

        ctx = av_rc4_alloc();
        av_rc4_init(ctx, key, len * 8, 0);
        av_rc4_crypt(ctx, out, data, 64, NULL, 0);
        printf("rc4crypt %d ", len);
        print_hex(out, 64);
        printf("\n");
        av_free(ctx);

        ctx = av_rc4_alloc();
        av_rc4_init(ctx, key, len * 8, 0);
        int pos = 0;
        for (int j = 0; j < 4; j++) {
            av_rc4_crypt(ctx, out + pos, data + pos, chunks[j], NULL, 0);
            pos += chunks[j];
        }
        printf("rc4chunks %d ", len);
        print_hex(out, 64);
        printf("\n");
        av_free(ctx);

        ctx = av_rc4_alloc();
        av_rc4_init(ctx, key, len * 8, 0);
        memcpy(buf, data, 64);
        av_rc4_crypt(ctx, buf, buf, 64, NULL, 0);
        printf("rc4inplace %d ", len);
        print_hex(buf, 64);
        printf("\n");
        av_free(ctx);
    }
}

static void murmur3_records(void)
{
    static const uint64_t seeds[] = { 0, 1, UINT64_C(0xdeadbeef), UINT64_MAX };
    static const int lengths[] = { 0, 1, 15, 16, 17, 31, 32, 64, 255, 512 };
    uint8_t hash[16];
    struct AVMurMur3 *ctx = av_murmur3_alloc();

    for (unsigned i = 0; i < sizeof(seeds) / sizeof(*seeds); i++) {
        for (unsigned j = 0; j < sizeof(lengths) / sizeof(*lengths); j++) {
            av_murmur3_init_seeded(ctx, seeds[i]);
            av_murmur3_update(ctx, data, lengths[j]);
            av_murmur3_final(ctx, hash);
            printf("murmur %016" PRIx64 " %d ", seeds[i], lengths[j]);
            print_hex(hash, sizeof(hash));
            printf("\n");
        }
    }
    av_free(ctx);

    static const int default_lengths[] = { 0, 1, 15, 16, 17, 512 };
    for (unsigned i = 0; i < sizeof(default_lengths) / sizeof(*default_lengths); i++) {
        ctx = av_murmur3_alloc();
        av_murmur3_init(ctx);
        av_murmur3_update(ctx, data, default_lengths[i]);
        av_murmur3_final(ctx, hash);
        printf("murmurdefault %d ", default_lengths[i]);
        print_hex(hash, sizeof(hash));
        printf("\n");
        av_free(ctx);
    }

    static const int chunks[][4] = {
        { 1, 15, 16, 32 },
        { 5, 11, 20, 28 },
        { 17, 1, 14, 32 },
        { 16, 0, 16, 32 },
    };
    static const uint64_t chunk_seeds[] = {
        0, UINT64_C(0x725acc55daddca55), UINT64_MAX,
    };
    for (unsigned i = 0; i < sizeof(chunks) / sizeof(*chunks); i++) {
        for (unsigned j = 0; j < sizeof(chunk_seeds) / sizeof(*chunk_seeds); j++) {
            int pos = 0;
            ctx = av_murmur3_alloc();
            av_murmur3_init_seeded(ctx, chunk_seeds[j]);
            printf("murmurchunks %016" PRIx64, chunk_seeds[j]);
            for (int k = 0; k < 4; k++) {
                av_murmur3_update(ctx, data + pos, chunks[i][k]);
                pos += chunks[i][k];
                printf(" %d", chunks[i][k]);
            }
            av_murmur3_final(ctx, hash);
            printf(" ");
            print_hex(hash, sizeof(hash));
            printf("\n");
            av_free(ctx);
        }
    }
}

static int lzo_unhex(const char *text, uint8_t *out)
{
    int len = strlen(text) / 2;
    for (int i = 0; i < len; i++) {
        unsigned int byte;
        sscanf(text + 2 * i, "%2x", &byte);
        out[i] = (uint8_t)byte;
    }
    return len;
}

static void time_records(void)
{
    int64_t before = av_gettime_relative();
    int sleep0 = av_usleep(0);
    int sleep1 = av_usleep(1000);
    int64_t after = av_gettime_relative();

    printf("time monotonic %d\n", av_gettime_relative_is_monotonic());
    printf("time gettime_positive %d\n", av_gettime() > 0);
    printf("time relative_nonnegative %d\n", before >= 0);
    printf("time relative_order %d\n", after >= before);
    printf("time sleep0_return %d\n", sleep0);
    printf("time sleep1_return %d\n", sleep1);
}

static void lzo_records(void)
{
    static const char pattern[] =
        "510b30557a9fc4e90e33587da2c7ec11365b80a5caef14395e83a8cdf2173c6186abd0f51a3f6489aed3f81d42678cb1d6fb20456a8fb4d9fe23486d92b7dc0126110000";
    static const char zeros[] =
        "02000000000020cb10000c000000000000000000000000000000110000";
    static const char repeat[] =
        "05414243444142434420c31c0000024142434441424344414243444142434441424344110000";
    static const struct { const char *name; const char *data; int out_size; } cases[] = {
        { "pattern64", pattern, 64 },
        { "zeros256", zeros, 256 },
        { "repeat256", repeat, 256 },
        { "pattern32", pattern, 32 },
        { "zeros16", zeros, 16 },
        { "empty", "", 16 },
        { "noout", pattern, 0 },
        { "badback", "11040000", 16 },
        { "baderror", "2041414141414141414141414141414100", 16 },
    };
    uint8_t in[1024] = { 0 }, out[1024] = { 0 };

    for (unsigned i = 0; i < sizeof(cases) / sizeof(*cases); i++) {
        int in_len = lzo_unhex(cases[i].data, in);
        int out_len = cases[i].out_size;
        int error = av_lzo1x_decode(out, &out_len, in, &in_len);
        int produced = cases[i].out_size - out_len;
        printf("lzo %s %d %d %d %d ", cases[i].name, cases[i].out_size, error,
               in_len, out_len);
        if (produced > 0)
            print_hex(out, produced);
        else
            printf("-");
        printf("\n");
    }
}

static void lfg_records(void)
{
    static const unsigned seeds[] = { 0, 1, 0xdeadbeef, 0xffffffff };
    for (unsigned i = 0; i < sizeof(seeds) / sizeof(*seeds); i++) {
        AVLFG ctx;
        av_lfg_init(&ctx, seeds[i]);
        printf("lfg %08x", seeds[i]);
        for (int j = 0; j < 70; j++)
            printf(" %08x", av_lfg_get(&ctx));
        printf("\n");
    }

    static const unsigned mlfg_seeds[] = { 1, 0xdeadbeef };
    for (unsigned i = 0; i < sizeof(mlfg_seeds) / sizeof(*mlfg_seeds); i++) {
        AVLFG ctx;
        av_lfg_init(&ctx, mlfg_seeds[i]);
        printf("mlfg %08x", mlfg_seeds[i]);
        for (int j = 0; j < 70; j++)
            printf(" %08x", av_mlfg_get(&ctx));
        printf("\n");
    }

    static const unsigned bmg_seeds[] = { 0, 1, 2, 0xdeadbeef };
    for (unsigned i = 0; i < sizeof(bmg_seeds) / sizeof(*bmg_seeds); i++) {
        AVLFG ctx;
        double out[2];
        av_lfg_init(&ctx, bmg_seeds[i]);
        av_bmg_get(&ctx, out);
        printf("bmg %08x %016" PRIx64 " %016" PRIx64 "\n", bmg_seeds[i],
               av_double2int(out[0]), av_double2int(out[1]));
    }

    uint8_t buf[512];
    for (int i = 0; i < 512; i++)
        buf[i] = (uint8_t)(i * 37 + 11);

    static const int lengths[] = { 0, 1, 63, 64, 65, 200, 512 };
    for (unsigned i = 0; i < sizeof(lengths) / sizeof(*lengths); i++) {
        AVLFG ctx;
        av_lfg_init_from_data(&ctx, buf, lengths[i]);
        printf("lfgdata %d", lengths[i]);
        for (int j = 0; j < 70; j++)
            printf(" %08x", av_lfg_get(&ctx));
        printf("\n");
    }

    AVLFG ctx;
    int ret = av_lfg_init_from_data(&ctx, buf, UINT_MAX / 128U + 1);
    printf("lfgdatalimit %u %d\n", UINT_MAX / 128U + 1, ret);
}

static void intfloat_records(void)
{
    static const uint32_t words32[] = {
        0x00000000, 0x80000000, 0x3f800000, 0xbf800000, 0x7f800000,
        0xff800000, 0x7fc00000, 0x7f800001, 0xffc00000, 0x00000001,
        0x007fffff, 0x00800000, 0x40490fdb, 0x7f7fffff, 0x42f60000,
        0x3eaaaaab,
    };
    for (unsigned i = 0; i < sizeof(words32) / sizeof(*words32); i++) {
        printf("intfloat32 %08" PRIx32 " %08" PRIx32 "\n", words32[i],
               av_float2int(av_int2float(words32[i])));
    }

    static const uint64_t words64[] = {
        UINT64_C(0x0000000000000000), UINT64_C(0x8000000000000000),
        UINT64_C(0x3ff0000000000000), UINT64_C(0xbff0000000000000),
        UINT64_C(0x7ff0000000000000), UINT64_C(0xfff0000000000000),
        UINT64_C(0x7ff8000000000000), UINT64_C(0x7ff0000000000001),
        UINT64_C(0x0000000000000001), UINT64_C(0x000fffffffffffff),
        UINT64_C(0x0010000000000000), UINT64_C(0x400921fb54442d18),
        UINT64_C(0x7fefffffffffffff),
    };
    for (unsigned i = 0; i < sizeof(words64) / sizeof(*words64); i++) {
        printf("intfloat64 %016" PRIx64 " %016" PRIx64 "\n", words64[i],
               av_double2int(av_int2double(words64[i])));
    }
}

int main(void)
{
    static const int lengths[] = { 0, 1, 2, 3, 4, 5, 7, 16, 31, 64, 255, 512 };
    static const struct { AVCRCId id; const char *name; } checksums[] = {
        { AV_CRC_8_ATM,      "crc8_atm"      },
        { AV_CRC_16_ANSI,    "crc16_ansi"    },
        { AV_CRC_16_CCITT,   "crc16_ccitt"   },
        { AV_CRC_32_IEEE,    "crc32_ieee"    },
        { AV_CRC_32_IEEE_LE, "crc32_ieee_le" },
        { AV_CRC_16_ANSI_LE, "crc16_ansi_le" },
        { AV_CRC_24_IEEE,    "crc24_ieee"    },
        { AV_CRC_8_EBU,      "crc8_ebu"      },
    };
    static const struct { const char *text; int size; int out_size; } decodes[] = {
        { "",                  0,  0  },
        { "",                  0,  8  },
        { "Zg==",              4,  8  },
        { "Zm8=",              4,  8  },
        { "Zm9v",              4,  8  },
        { "Zm9vYmFy",          8,  8  },
        { "Zm9vYmFy",          8,  2  },
        { "AAECAwQFBgcICQ==", 16, 16  },
        { "Zm9v!",             5,  8  },
        { "!!!!",              4,  8  },
        { "A",                 1,  8  },
        { "AA=A",              4,  8  },
        { "Zm9v\0YmFy",        9,  8  },
    };

    for (int i = 0; i < 512; i++)
        data[i] = (uint8_t)(i * 37 + 11);

    for (unsigned i = 0; i < sizeof(lengths) / sizeof(*lengths); i++) {
        int len = lengths[i];
        printf("adler %d %08x\n", len, av_adler32_update(1, data, len));
    }

    for (unsigned i = 0; i < sizeof(lengths) / sizeof(*lengths); i++) {
        char encoded[1024];
        int len = lengths[i];
        printf("encode %d %s\n", len,
               av_base64_encode(encoded, sizeof(encoded), data, len));
    }

    for (unsigned i = 0; i < sizeof(decodes) / sizeof(*decodes); i++) {
        uint8_t decoded[256];
        int size = decodes[i].out_size;
        memset(decoded, 0, sizeof(decoded));
        int written = av_base64_decode(decoded, decodes[i].text, size);
        printf("decode ");
        if (decodes[i].size)
            print_hex((const uint8_t *)decodes[i].text, decodes[i].size);
        else
            printf("-");
        printf(" %d %d ", size, written);
        if (written > 0)
            print_hex(decoded, written);
        else
            printf("-");
        printf("\n");
    }

    for (unsigned i = 0; i < sizeof(checksums) / sizeof(*checksums); i++) {
        const AVCRC *table = av_crc_get_table(checksums[i].id);
        for (unsigned j = 0; j < sizeof(lengths) / sizeof(*lengths); j++) {
            int len = lengths[j];
            printf("crc %s %d %08x\n", checksums[i].name, len,
                   av_crc(table, 0, data, len));
        }
    }

    static const struct { const char *name; int count; double threshold;
                          int min_order; int samples; } lls_cases[] = {
        { "order0",       0, 1e-12, 0,  0 },
        { "order1",       1, 1e-12, 0,  8 },
        { "order4",       4, 1e-12, 0, 16 },
        { "order8",       8, 1e-12, 0, 32 },
        { "order8_min2",  8, 1e-12, 2, 32 },
        { "order2_clamp", 2, 10.0,  0,  8 },
        { "order16",     16, 1e-12, 1, 64 },
        { "order32",     32, 1e-9,  0, 96 },
    };

    for (unsigned i = 0; i < sizeof(lls_cases) / sizeof(*lls_cases); i++)
        lls_case(lls_cases[i].name, lls_cases[i].count, lls_cases[i].threshold,
                 lls_cases[i].min_order, lls_cases[i].samples);

    cpu_record();
    cpu_flag_values();
    cpu_caps_records();
    x86_cpu_ext_records();
    error_records();
    mathematics_records();
    delta_records();
    intmath_records();
    common_records();
    mem_records();
    log_records();
    byteorder_records();
    avstring_records();
    bprint_records();
    dict_records();
    eval_records();
    parseutils_records();
    parseutils_time_records();
    opt_string_setter_records();
    opt_duration_records();
    opt_bool_records();
    opt_string_records();
    opt_dict_records();
    opt_format_records();
    opt_number_records();
    channel_layout_records();
    opt_class_records();
    opt_typed_records();
    opt_show_serialize_records();
    opt_query_records();
    optarray_records();
    samplefmt_records();
    pixdesc_records();
    image_and_color_records();
    pixfmt_loss_records();
    pixfmt_string_records();
    buffer_records();
    fifo_records();
    audio_fifo_records();
    csp_records();
    display_records();
    uuid_records();
    timecode_records();
    timestamp_records();
    mastering_records();
    ffmath_records();
    stereo3d_records();
    qsort_records();
    video_enc_params_records();
    avutil_core_records();
    frame_records();
    imgutils_records();
    intfloat_records();
    md5_records();
    sha_records();
    sha512_records();
    hmac_records();
    aes_records();
    aes_ctr_records();
    rc4_records();
    des_records();
    murmur3_records();
    lfg_records();
    lzo_records();
    time_records();

    return 0;
}
EOF

"$cc" -O2 -ffp-contract=off -I"$build" -I"$source_tree" "$tmp/reference.c" \
    "$build/libavutil/libavutil.a" -o "$tmp/reference" \
    -lm -lws2_32 -lbcrypt -lole32 -luuid

mkdir -p "$(dirname -- "$output")"
"$tmp/reference" > "$output"
echo "wrote $output ($(wc -l < "$output") lines)"
