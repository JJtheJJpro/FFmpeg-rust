//! Differential test against the compiled original implementation.
//!
//! `rust/tests/data/avutil-reference.txt` is produced by
//! `rust/scripts/gen_avutil_reference.sh`, which builds a small driver against
//! the `libavutil.a` of an out-of-tree build of the original tree and records
//! adler32, base64, CRC, LLS, CPU detection, CPU-cap parsing and x86 CPUEXT
//! predicate results. Nothing here links the original code:
//! the file is a recorded reference, and the Rust port must reproduce it.

use ffmpeg_rust_avutil::channel_layout::{AVChannelLayout, AVChannelOrder};
#[cfg(any(target_arch = "x86", target_arch = "x86_64"))]
use ffmpeg_rust_avutil::cpu;
use ffmpeg_rust_avutil::crc::{AvCrcId, CrcTable};
use ffmpeg_rust_avutil::lls::{self, LlsModel};
use ffmpeg_rust_avutil::{
    adler32, aes, aes_ctr, audio_fifo, avstring, avutil, base64, bprint, bswap, buffer,
    channel_layout, common, crc, csp, des, dict, display, error, eval, ffmath, fifo, frame, hmac,
    imgutils, intfloat, intmath, intreadwrite, lfg, log, lzo, mastering_display_metadata,
    mathematics, md5, mem, murmur3, opt, parseutils, pixdesc, pixfmt, qsort, rational, rc4,
    samplefmt, sha, sha512, side_data, stereo3d, time, timecode, timecode_internal, timestamp,
    utils, uuid, version, video_enc_params,
};
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

const REFERENCE: &str = include_str!("../../../tests/data/avutil-reference.txt");

/// The deterministic input the reference driver uses: `data[i] = i * 37 + 11`.
fn data() -> [u8; 512] {
    let mut data = [0u8; 512];
    for (i, byte) in data.iter_mut().enumerate() {
        *byte = (i * 37 + 11) as u8;
    }
    data
}

/// Arguments of every reference line with the given record kind.
fn cases(kind: &'static str) -> Vec<Vec<&'static str>> {
    REFERENCE
        .lines()
        .filter_map(|line| {
            let mut parts = line.split_whitespace();
            (parts.next()? == kind).then(|| parts.collect())
        })
        .collect()
}

/// Cases for a record kind, failing when the file has none of that kind.
fn required_cases(kind: &'static str) -> Vec<Vec<&'static str>> {
    let found = cases(kind);
    assert!(
        !found.is_empty(),
        "reference records for {kind} are missing"
    );
    found
}

/// A hex field where `-` stands for the empty string.
fn hex_field(text: &str) -> Vec<u8> {
    if text == "-" {
        Vec::new()
    } else {
        hex_decode(text)
    }
}

/// A field the driver writes as `n` for a NULL pointer, `-` for an empty
/// string, and hex otherwise.
fn nullable_field(text: &str) -> Option<Vec<u8>> {
    if text == "n" {
        None
    } else {
        Some(hex_field(text))
    }
}

fn hex_decode(text: &str) -> Vec<u8> {
    text.as_bytes()
        .chunks(2)
        .map(|pair| {
            u8::from_str_radix(core::str::from_utf8(pair).unwrap(), 16)
                .unwrap_or_else(|_| panic!("invalid hex field {text:?}"))
        })
        .collect()
}

fn hex_encode(bytes: &[u8]) -> String {
    bytes.iter().map(|byte| format!("{byte:02x}")).collect()
}

fn crc_id(name: &str) -> AvCrcId {
    match name {
        "crc8_atm" => AvCrcId::Crc8Atm,
        "crc16_ansi" => AvCrcId::Crc16Ansi,
        "crc16_ccitt" => AvCrcId::Crc16Ccitt,
        "crc32_ieee" => AvCrcId::Crc32Ieee,
        "crc32_ieee_le" => AvCrcId::Crc32IeeeLe,
        "crc16_ansi_le" => AvCrcId::Crc16AnsiLe,
        "crc24_ieee" => AvCrcId::Crc24Ieee,
        "crc8_ebu" => AvCrcId::Crc8Ebu,
        other => panic!("unknown CRC in the reference file: {other}"),
    }
}

#[test]
fn adler32_matches_the_compiled_original() {
    let data = data();
    let lines = cases("adler");
    assert!(
        !lines.is_empty(),
        "no adler32 records in the reference file"
    );

    for fields in lines {
        let len: usize = fields[0].parse().unwrap();
        let expected = u32::from_str_radix(fields[1], 16).unwrap();
        assert_eq!(
            adler32::adler32_update(1, &data[..len]),
            expected,
            "adler32 of {len} bytes"
        );
    }
}

#[test]
fn base64_encode_matches_the_compiled_original() {
    let data = data();
    let lines = cases("encode");
    assert!(!lines.is_empty(), "no encode records in the reference file");

    for fields in lines {
        let len: usize = fields[0].parse().unwrap();
        let expected = fields.get(1).copied().unwrap_or("");
        let mut out = vec![0u8; base64::base64_encode_size(len)];
        let written =
            base64::base64_encode(&mut out, &data[..len]).expect("buffer sized for the input");
        assert_eq!(
            core::str::from_utf8(&out[..written]).unwrap(),
            expected,
            "base64 of {len} bytes"
        );
        assert_eq!(out[written], 0, "NUL terminator for {len} bytes");
    }
}

#[test]
fn base64_decode_matches_the_compiled_original() {
    let lines = cases("decode");
    assert!(!lines.is_empty(), "no decode records in the reference file");

    for fields in lines {
        let input = if fields[0] == "-" {
            Vec::new()
        } else {
            hex_decode(fields[0])
        };
        let out_size: usize = fields[1].parse().unwrap();
        let expected_written: i32 = fields[2].parse().unwrap();
        let expected_out = fields[3];

        let mut out = vec![0u8; out_size];
        let written = base64::base64_decode(&mut out, &input);

        assert_eq!(
            written,
            expected_written,
            "decode of {} bytes into {out_size}",
            input.len()
        );
        if written > 0 {
            assert_eq!(
                hex_encode(&out[..written as usize]),
                expected_out,
                "decoded bytes of {:?}",
                core::str::from_utf8(&input)
            );
        }
    }
}

#[test]
fn solve_lls_matches_the_compiled_original() {
    let lines = cases("lls");
    assert!(!lines.is_empty(), "no lls records in the reference file");

    for fields in lines {
        let name = fields[0];
        let count: usize = fields[1].parse().unwrap();
        let min_order: u16 = fields[2].parse().unwrap();
        let samples: usize = fields[3].parse().unwrap();
        let threshold = f64::from_bits(u64::from_str_radix(fields[4], 16).unwrap());
        let expected: Vec<u64> = fields[5..]
            .iter()
            .map(|value| u64::from_str_radix(value, 16).unwrap())
            .collect();

        // The same samples and the same accumulation order as the driver.
        let mut model = LlsModel::zeroed();
        model.indep_count = count as i32;
        for s in 0..samples {
            let var: Vec<f64> = (0..=count)
                .map(|i| (((s * 37 + i * 13 + 7) % 29) as f64) * 0.125 - 1.5)
                .collect();
            for (i, &vi) in var.iter().enumerate() {
                for (cell, &vj) in model.covariance[i][i..].iter_mut().zip(&var[i..]) {
                    *cell += vi * vj;
                }
            }
        }

        lls::solve_lls(&mut model, threshold, min_order);

        let mut actual = Vec::with_capacity(expected.len());
        for (j, row) in model.coeff[..count].iter().enumerate() {
            actual.extend(row[..=j].iter().map(|value| value.to_bits()));
        }
        actual.extend(model.variance[..count].iter().map(|value| value.to_bits()));

        assert_eq!(actual, expected, "lls case {name}");
    }
}

#[test]
fn crc_matches_the_compiled_original() {
    let data = data();
    let lines = cases("crc");
    assert!(!lines.is_empty(), "no CRC records in the reference file");

    for fields in lines {
        let id = crc_id(fields[0]);
        let len: usize = fields[1].parse().unwrap();
        let expected = u32::from_str_radix(fields[2], 16).unwrap();
        assert_eq!(
            crc::crc(CrcTable::for_id(id), 0, &data[..len]),
            expected,
            "{id:?} of {len} bytes"
        );
    }
}

/// CPUID leaves as `(eax, ebx, ecx, edx)`.
#[cfg(target_arch = "x86_64")]
fn cpuid_registers(leaf: u32, subleaf: u32) -> (u32, u32, u32, u32) {
    let registers = core::arch::x86_64::__cpuid_count(leaf, subleaf);
    (registers.eax, registers.ebx, registers.ecx, registers.edx)
}

/// CPUID leaves as `(eax, ebx, ecx, edx)`.
#[cfg(target_arch = "x86")]
fn cpuid_registers(leaf: u32, subleaf: u32) -> (u32, u32, u32, u32) {
    let registers = core::arch::x86::__cpuid_count(leaf, subleaf);
    (registers.eax, registers.ebx, registers.ecx, registers.edx)
}

#[cfg(any(target_arch = "x86", target_arch = "x86_64"))]
#[test]
fn cpu_flags_match_the_compiled_original() {
    let lines = cases("cpu");
    assert!(!lines.is_empty(), "no cpu record in the reference file");

    for fields in lines {
        let vendor = (
            u32::from_str_radix(fields[0], 16).unwrap(),
            u32::from_str_radix(fields[1], 16).unwrap(),
            u32::from_str_radix(fields[2], 16).unwrap(),
        );
        let family: u32 = fields[3].parse().unwrap();
        let model: u32 = fields[4].parse().unwrap();
        let flags: i32 = fields[5].parse().unwrap();
        let align: usize = fields[6].parse().unwrap();

        // The recorded flags describe one CPU, so the comparison only means
        // something on the CPU they were recorded from.
        let leaf0 = cpuid_registers(0, 0);
        let leaf1 = cpuid_registers(1, 0);
        let host_vendor = (leaf0.1, leaf0.3, leaf0.2);
        let host_family = ((leaf1.0 >> 8) & 0xf) + ((leaf1.0 >> 20) & 0xff);
        let host_model = ((leaf1.0 >> 4) & 0xf) + ((leaf1.0 >> 12) & 0xf0);
        if host_vendor != vendor || host_family != family || host_model != model {
            eprintln!("skipping the cpu record: it was recorded on a different CPU");
            continue;
        }

        assert_eq!(cpu::get_cpu_flags(), flags, "cpu flags");
        assert_eq!(cpu::cpu_max_align(), align, "cpu max align");
    }
}

#[cfg(any(target_arch = "x86", target_arch = "x86_64"))]
#[test]
fn cpu_flag_values_match_the_original_header() {
    let mut recorded: Vec<(&str, i64)> = cases("flag")
        .iter()
        .map(|fields| (fields[0], fields[1].parse().unwrap()))
        .collect();
    assert!(
        !recorded.is_empty(),
        "no flag records in the reference file"
    );

    let mut expected: Vec<(&str, i64)> = vec![
        ("FORCE", cpu::AV_CPU_FLAG_FORCE as i64),
        ("MMX", cpu::AV_CPU_FLAG_MMX as i64),
        ("MMXEXT", cpu::AV_CPU_FLAG_MMXEXT as i64),
        ("MMX2", cpu::AV_CPU_FLAG_MMX2 as i64),
        ("3DNOW", cpu::AV_CPU_FLAG_3DNOW as i64),
        ("SSE", cpu::AV_CPU_FLAG_SSE as i64),
        ("SSE2", cpu::AV_CPU_FLAG_SSE2 as i64),
        ("SSE2SLOW", cpu::AV_CPU_FLAG_SSE2SLOW as i64),
        ("3DNOWEXT", cpu::AV_CPU_FLAG_3DNOWEXT as i64),
        ("SSE3", cpu::AV_CPU_FLAG_SSE3 as i64),
        ("SSE3SLOW", cpu::AV_CPU_FLAG_SSE3SLOW as i64),
        ("SSSE3", cpu::AV_CPU_FLAG_SSSE3 as i64),
        ("SSSE3SLOW", cpu::AV_CPU_FLAG_SSSE3SLOW as i64),
        ("ATOM", cpu::AV_CPU_FLAG_ATOM as i64),
        ("SSE4", cpu::AV_CPU_FLAG_SSE4 as i64),
        ("SSE42", cpu::AV_CPU_FLAG_SSE42 as i64),
        ("AESNI", cpu::AV_CPU_FLAG_AESNI as i64),
        ("CLMUL", cpu::AV_CPU_FLAG_CLMUL as i64),
        ("AVX", cpu::AV_CPU_FLAG_AVX as i64),
        ("AVXSLOW", cpu::AV_CPU_FLAG_AVXSLOW as i64),
        ("XOP", cpu::AV_CPU_FLAG_XOP as i64),
        ("FMA4", cpu::AV_CPU_FLAG_FMA4 as i64),
        ("CMOV", cpu::AV_CPU_FLAG_CMOV as i64),
        ("AVX2", cpu::AV_CPU_FLAG_AVX2 as i64),
        ("FMA3", cpu::AV_CPU_FLAG_FMA3 as i64),
        ("BMI1", cpu::AV_CPU_FLAG_BMI1 as i64),
        ("BMI2", cpu::AV_CPU_FLAG_BMI2 as i64),
        ("AVX512", cpu::AV_CPU_FLAG_AVX512 as i64),
        ("AVX512ICL", cpu::AV_CPU_FLAG_AVX512ICL as i64),
        ("AVXVNNI", cpu::AV_CPU_FLAG_AVXVNNI as i64),
        ("SLOW_GATHER", cpu::AV_CPU_FLAG_SLOW_GATHER as i64),
        ("ALTIVEC", cpu::AV_CPU_FLAG_ALTIVEC as i64),
        ("VSX", cpu::AV_CPU_FLAG_VSX as i64),
        ("POWER8", cpu::AV_CPU_FLAG_POWER8 as i64),
        ("ARMV5TE", cpu::AV_CPU_FLAG_ARMV5TE as i64),
        ("ARMV6", cpu::AV_CPU_FLAG_ARMV6 as i64),
        ("ARMV6T2", cpu::AV_CPU_FLAG_ARMV6T2 as i64),
        ("VFP", cpu::AV_CPU_FLAG_VFP as i64),
        ("VFPV3", cpu::AV_CPU_FLAG_VFPV3 as i64),
        ("NEON", cpu::AV_CPU_FLAG_NEON as i64),
        ("ARMV8", cpu::AV_CPU_FLAG_ARMV8 as i64),
        ("VFP_VM", cpu::AV_CPU_FLAG_VFP_VM as i64),
        ("DOTPROD", cpu::AV_CPU_FLAG_DOTPROD as i64),
        ("I8MM", cpu::AV_CPU_FLAG_I8MM as i64),
        ("SVE", cpu::AV_CPU_FLAG_SVE as i64),
        ("SVE2", cpu::AV_CPU_FLAG_SVE2 as i64),
        ("SME", cpu::AV_CPU_FLAG_SME as i64),
        ("ARM_CRC", cpu::AV_CPU_FLAG_ARM_CRC as i64),
        ("SME2", cpu::AV_CPU_FLAG_SME2 as i64),
        ("SME_I16I64", cpu::AV_CPU_FLAG_SME_I16I64 as i64),
        ("SETEND", cpu::AV_CPU_FLAG_SETEND as i64),
        ("PMULL", cpu::AV_CPU_FLAG_PMULL as i64),
        ("EOR3", cpu::AV_CPU_FLAG_EOR3 as i64),
        ("ARM_AES", cpu::AV_CPU_FLAG_ARM_AES as i64),
        ("MMI", cpu::AV_CPU_FLAG_MMI as i64),
        ("MSA", cpu::AV_CPU_FLAG_MSA as i64),
        ("LSX", cpu::AV_CPU_FLAG_LSX as i64),
        ("LASX", cpu::AV_CPU_FLAG_LASX as i64),
        ("RVI", cpu::AV_CPU_FLAG_RVI as i64),
        ("RVV_I32", cpu::AV_CPU_FLAG_RVV_I32 as i64),
        ("RVV_F32", cpu::AV_CPU_FLAG_RVV_F32 as i64),
        ("RVV_I64", cpu::AV_CPU_FLAG_RVV_I64 as i64),
        ("RVV_F64", cpu::AV_CPU_FLAG_RVV_F64 as i64),
        ("RVB_BASIC", cpu::AV_CPU_FLAG_RVB_BASIC as i64),
        ("RV_ZVBB", cpu::AV_CPU_FLAG_RV_ZVBB as i64),
        ("RV_MISALIGNED", cpu::AV_CPU_FLAG_RV_MISALIGNED as i64),
        ("RVB", cpu::AV_CPU_FLAG_RVB as i64),
        ("SIMD128", cpu::AV_CPU_FLAG_SIMD128 as i64),
    ];

    recorded.sort_unstable();
    expected.sort_unstable();
    assert_eq!(recorded, expected);
}

#[cfg(any(target_arch = "x86", target_arch = "x86_64"))]
#[test]
fn x86_cpu_ext_predicates_match_the_compiled_original() {
    use ffmpeg_rust_avutil::x86::cpu as x;

    type Predicate = (&'static str, fn(i32) -> bool);
    let predicates: &[Predicate] = &[
        ("X86_MMX", x::x86_mmx),
        ("X86_MMXEXT", x::x86_mmxext),
        ("X86_SSE", x::x86_sse),
        ("X86_SSE2", x::x86_sse2),
        ("X86_SSE2_FAST", x::x86_sse2_fast),
        ("X86_SSE2_SLOW", x::x86_sse2_slow),
        ("X86_SSE3", x::x86_sse3),
        ("X86_SSE3_FAST", x::x86_sse3_fast),
        ("X86_SSE3_SLOW", x::x86_sse3_slow),
        ("X86_SSSE3", x::x86_ssse3),
        ("X86_SSSE3_FAST", x::x86_ssse3_fast),
        ("X86_SSSE3_SLOW", x::x86_ssse3_slow),
        ("X86_SSE4", x::x86_sse4),
        ("X86_SSE42", x::x86_sse42),
        ("X86_AVX", x::x86_avx),
        ("X86_AVX_FAST", x::x86_avx_fast),
        ("X86_AVX_SLOW", x::x86_avx_slow),
        ("X86_XOP", x::x86_xop),
        ("X86_FMA3", x::x86_fma3),
        ("X86_FMA4", x::x86_fma4),
        ("X86_AVX2", x::x86_avx2),
        ("X86_AESNI", x::x86_aesni),
        ("X86_CLMUL", x::x86_clmul),
        ("X86_AVX512", x::x86_avx512),
        ("X86_AVXVNNI", x::x86_avxvnni),
        ("EXTERNAL_MMX", x::external_mmx),
        ("EXTERNAL_MMXEXT", x::external_mmxext),
        ("EXTERNAL_SSE", x::external_sse),
        ("EXTERNAL_SSE2", x::external_sse2),
        ("EXTERNAL_SSE2_FAST", x::external_sse2_fast),
        ("EXTERNAL_SSE2_SLOW", x::external_sse2_slow),
        ("EXTERNAL_SSE3", x::external_sse3),
        ("EXTERNAL_SSE3_FAST", x::external_sse3_fast),
        ("EXTERNAL_SSE3_SLOW", x::external_sse3_slow),
        ("EXTERNAL_SSSE3", x::external_ssse3),
        ("EXTERNAL_SSSE3_FAST", x::external_ssse3_fast),
        ("EXTERNAL_SSSE3_SLOW", x::external_ssse3_slow),
        ("EXTERNAL_SSE4", x::external_sse4),
        ("EXTERNAL_SSE42", x::external_sse42),
        ("EXTERNAL_AVX", x::external_avx),
        ("EXTERNAL_AVX_FAST", x::external_avx_fast),
        ("EXTERNAL_AVX_SLOW", x::external_avx_slow),
        ("EXTERNAL_XOP", x::external_xop),
        ("EXTERNAL_FMA3", x::external_fma3),
        ("EXTERNAL_FMA3_FAST", x::external_fma3_fast),
        ("EXTERNAL_FMA3_SLOW", x::external_fma3_slow),
        ("EXTERNAL_FMA4", x::external_fma4),
        ("EXTERNAL_AVX2", x::external_avx2),
        ("EXTERNAL_AVX2_FAST", x::external_avx2_fast),
        ("EXTERNAL_AVX2_SLOW", x::external_avx2_slow),
        ("EXTERNAL_AESNI", x::external_aesni),
        ("EXTERNAL_CLMUL", x::external_clmul),
        ("EXTERNAL_AVX512", x::external_avx512),
        ("EXTERNAL_AVX512ICL", x::external_avx512icl),
        ("EXTERNAL_AVXVNNI", x::external_avxvnni),
        ("INLINE_MMX", x::inline_mmx),
        ("INLINE_MMXEXT", x::inline_mmxext),
        ("INLINE_SSE", x::inline_sse),
        ("INLINE_SSE2", x::inline_sse2),
        ("INLINE_SSE2_FAST", x::inline_sse2_fast),
        ("INLINE_SSE2_SLOW", x::inline_sse2_slow),
        ("INLINE_SSE3", x::inline_sse3),
        ("INLINE_SSE3_FAST", x::inline_sse3_fast),
        ("INLINE_SSE3_SLOW", x::inline_sse3_slow),
        ("INLINE_SSSE3", x::inline_ssse3),
        ("INLINE_SSSE3_FAST", x::inline_ssse3_fast),
        ("INLINE_SSSE3_SLOW", x::inline_ssse3_slow),
        ("INLINE_SSE4", x::inline_sse4),
        ("INLINE_SSE42", x::inline_sse42),
        ("INLINE_AVX", x::inline_avx),
        ("INLINE_AVX_FAST", x::inline_avx_fast),
        ("INLINE_AVX_SLOW", x::inline_avx_slow),
        ("INLINE_XOP", x::inline_xop),
        ("INLINE_FMA3", x::inline_fma3),
        ("INLINE_FMA4", x::inline_fma4),
        ("INLINE_AVX2", x::inline_avx2),
        ("INLINE_AESNI", x::inline_aesni),
    ];

    let lines = cases("x86ext");
    assert!(!lines.is_empty(), "no x86ext records in the reference file");

    let mut covered: Vec<&str> = lines.iter().map(|fields| fields[0]).collect();
    covered.sort_unstable();
    covered.dedup();
    assert_eq!(
        covered.len(),
        predicates.len(),
        "the reference must cover every predicate"
    );

    for fields in lines {
        let name = fields[0];
        let flags = u32::from_str_radix(fields[1], 16).unwrap() as i32;
        let expected = fields[2] == "1";
        let predicate = predicates
            .iter()
            .find_map(|&(candidate, predicate)| (candidate == name).then_some(predicate))
            .unwrap_or_else(|| panic!("unknown predicate in the reference file: {name}"));
        assert_eq!(predicate(flags), expected, "{name} with flags {flags:#x}");
    }
}

#[cfg(any(target_arch = "x86", target_arch = "x86_64"))]
#[test]
fn cpu_caps_parsing_matches_the_compiled_original() {
    let lines = cases("caps");
    assert!(
        !lines.is_empty(),
        "no cpu caps records in the reference file"
    );

    for fields in lines {
        // The driver prints the empty input as `""` so the line keeps three
        // fields.
        let input = if fields[0] == "\"\"" { "" } else { fields[0] };
        let expected_ret: i32 = fields[1].parse().unwrap();
        let expected_flags = u32::from_str_radix(fields[2], 16).unwrap();

        let mut flags = 0;
        let ret = cpu::parse_cpu_caps(&mut flags, input);
        assert_eq!(ret, expected_ret, "{input:?}: return value");
        assert_eq!(flags, expected_flags, "{input:?}: flags");
    }
}

/// Parse the `a b` fields of a rational record.
fn rational_fields(fields: &[&str], offset: usize) -> rational::Rational {
    rational::make_q(
        fields[offset].parse().unwrap(),
        fields[offset + 1].parse().unwrap(),
    )
}

#[test]
fn intmath_matches_the_compiled_original() {
    for fields in cases("log2") {
        let value = u32::from_str_radix(fields[0], 16).unwrap();
        let expected: i32 = fields[1].parse().unwrap();
        assert_eq!(intmath::av_log2(value), expected, "av_log2({value:#x})");
    }

    for fields in cases("log2_16") {
        let value = u32::from_str_radix(fields[0], 16).unwrap();
        let expected: i32 = fields[1].parse().unwrap();
        assert_eq!(
            intmath::av_log2_16bit(value),
            expected,
            "av_log2_16bit({value:#x})"
        );
    }

    for fields in cases("clz") {
        let value = u32::from_str_radix(fields[0], 16).unwrap();
        let expected: u32 = fields[1].parse().unwrap();
        assert_eq!(intmath::ff_clz(value), expected, "ff_clz({value:#x})");
    }

    for fields in cases("ctz") {
        let value = u32::from_str_radix(fields[0], 16).unwrap();
        let expected: i32 = fields[1].parse().unwrap();
        assert_eq!(
            intmath::ff_ctz(value as i32),
            expected,
            "ff_ctz({value:#x})"
        );
    }

    for fields in cases("ctzll") {
        let value = u64::from_str_radix(fields[0], 16).unwrap();
        let expected: i32 = fields[1].parse().unwrap();
        assert_eq!(
            intmath::ff_ctzll(value as i64),
            expected,
            "ff_ctzll({value:#x})"
        );
    }

    for fields in cases("parity") {
        let value = u32::from_str_radix(fields[0], 16).unwrap();
        let expected: i32 = fields[1].parse().unwrap();
        assert_eq!(intmath::av_parity(value), expected, "av_parity({value:#x})");
    }
}

#[test]
fn common_integer_helpers_match_the_compiled_original() {
    for fields in cases("clip") {
        let a: i32 = fields[0].parse().unwrap();
        let amin: i32 = fields[1].parse().unwrap();
        let amax: i32 = fields[2].parse().unwrap();
        let expected: i32 = fields[3].parse().unwrap();
        assert_eq!(
            common::av_clip(a, amin, amax),
            expected,
            "av_clip({a}, {amin}, {amax})"
        );
    }

    for fields in cases("clip64") {
        let a: i64 = fields[0].parse().unwrap();
        let amin: i64 = fields[1].parse().unwrap();
        let amax: i64 = fields[2].parse().unwrap();
        let expected: i64 = fields[3].parse().unwrap();
        assert_eq!(
            common::av_clip64(a, amin, amax),
            expected,
            "av_clip64({a}, {amin}, {amax})"
        );
    }

    for fields in cases("clipu8") {
        let a: i32 = fields[0].parse().unwrap();
        let expected: u8 = fields[1].parse().unwrap();
        assert_eq!(common::av_clip_uint8(a), expected, "av_clip_uint8({a})");
    }
    for fields in cases("clipi8") {
        let a: i32 = fields[0].parse().unwrap();
        let expected: i8 = fields[1].parse().unwrap();
        assert_eq!(common::av_clip_int8(a), expected, "av_clip_int8({a})");
    }
    for fields in cases("clipu16") {
        let a: i32 = fields[0].parse().unwrap();
        let expected: u16 = fields[1].parse().unwrap();
        assert_eq!(common::av_clip_uint16(a), expected, "av_clip_uint16({a})");
    }
    for fields in cases("clipi16") {
        let a: i32 = fields[0].parse().unwrap();
        let expected: i16 = fields[1].parse().unwrap();
        assert_eq!(common::av_clip_int16(a), expected, "av_clip_int16({a})");
    }
    for fields in cases("clipl") {
        let a: i64 = fields[0].parse().unwrap();
        let expected: i32 = fields[1].parse().unwrap();
        assert_eq!(common::av_clipl_int32(a), expected, "av_clipl_int32({a})");
    }
    for fields in cases("clipintp2") {
        let a: i32 = fields[0].parse().unwrap();
        let p: i32 = fields[1].parse().unwrap();
        let expected: i32 = fields[2].parse().unwrap();
        assert_eq!(
            common::av_clip_intp2(a, p),
            expected,
            "av_clip_intp2({a}, {p})"
        );
    }
    for fields in cases("clipuintp2") {
        let a: i32 = fields[0].parse().unwrap();
        let p: i32 = fields[1].parse().unwrap();
        let expected: u32 = fields[2].parse().unwrap();
        assert_eq!(
            common::av_clip_uintp2(a, p),
            expected,
            "av_clip_uintp2({a}, {p})"
        );
    }
    for fields in cases("zeroextend") {
        let a = u32::from_str_radix(fields[0], 16).unwrap();
        let p: u32 = fields[1].parse().unwrap();
        let expected = u32::from_str_radix(fields[2], 16).unwrap();
        assert_eq!(
            common::av_zero_extend(a, p),
            expected,
            "av_zero_extend({a:#x}, {p})"
        );
    }

    for fields in cases("satadd32") {
        let a: i32 = fields[0].parse().unwrap();
        let b: i32 = fields[1].parse().unwrap();
        let expected: i32 = fields[2].parse().unwrap();
        assert_eq!(
            common::av_sat_add32(a, b),
            expected,
            "av_sat_add32({a}, {b})"
        );
    }
    for fields in cases("satsub32") {
        let a: i32 = fields[0].parse().unwrap();
        let b: i32 = fields[1].parse().unwrap();
        let expected: i32 = fields[2].parse().unwrap();
        assert_eq!(
            common::av_sat_sub32(a, b),
            expected,
            "av_sat_sub32({a}, {b})"
        );
    }
    for fields in cases("satdadd32") {
        let a: i32 = fields[0].parse().unwrap();
        let b: i32 = fields[1].parse().unwrap();
        let expected: i32 = fields[2].parse().unwrap();
        assert_eq!(
            common::av_sat_dadd32(a, b),
            expected,
            "av_sat_dadd32({a}, {b})"
        );
    }
    for fields in cases("satdsub32") {
        let a: i32 = fields[0].parse().unwrap();
        let b: i32 = fields[1].parse().unwrap();
        let expected: i32 = fields[2].parse().unwrap();
        assert_eq!(
            common::av_sat_dsub32(a, b),
            expected,
            "av_sat_dsub32({a}, {b})"
        );
    }
    for fields in cases("satadd64") {
        let a: i64 = fields[0].parse().unwrap();
        let b: i64 = fields[1].parse().unwrap();
        let expected: i64 = fields[2].parse().unwrap();
        assert_eq!(
            common::av_sat_add64(a, b),
            expected,
            "av_sat_add64({a}, {b})"
        );
    }
    for fields in cases("satsub64") {
        let a: i64 = fields[0].parse().unwrap();
        let b: i64 = fields[1].parse().unwrap();
        let expected: i64 = fields[2].parse().unwrap();
        assert_eq!(
            common::av_sat_sub64(a, b),
            expected,
            "av_sat_sub64({a}, {b})"
        );
    }

    for fields in cases("ceillog2") {
        let value: i32 = fields[0].parse().unwrap();
        let expected: i32 = fields[1].parse().unwrap();
        assert_eq!(
            common::av_ceil_log2(value),
            expected,
            "av_ceil_log2({value})"
        );
    }
    for fields in cases("popcount") {
        let value = u32::from_str_radix(fields[0], 16).unwrap();
        let expected: i32 = fields[1].parse().unwrap();
        assert_eq!(
            common::av_popcount(value),
            expected,
            "av_popcount({value:#x})"
        );
    }
    for fields in cases("popcount64") {
        let value = u64::from_str_radix(fields[0], 16).unwrap();
        let expected: i32 = fields[1].parse().unwrap();
        assert_eq!(
            common::av_popcount64(value),
            expected,
            "av_popcount64({value:#x})"
        );
    }
    for fields in cases("parity32") {
        let value = u32::from_str_radix(fields[0], 16).unwrap();
        let expected: i32 = fields[1].parse().unwrap();
        assert_eq!(common::av_parity(value), expected, "av_parity({value:#x})");
    }

    for fields in cases("rshift") {
        let a: i32 = fields[0].parse().unwrap();
        let b: i32 = fields[1].parse().unwrap();
        let expected: i32 = fields[2].parse().unwrap();
        assert_eq!(common::rshift(a, b), expected, "rshift({a}, {b})");
    }
    for fields in cases("roundeddiv") {
        let a: i32 = fields[0].parse().unwrap();
        let b: i32 = fields[1].parse().unwrap();
        let expected: i32 = fields[2].parse().unwrap();
        assert_eq!(common::rounded_div(a, b), expected, "rounded_div({a}, {b})");
    }
    for fields in cases("ceilrshift") {
        let a: i32 = fields[0].parse().unwrap();
        let b: i32 = fields[1].parse().unwrap();
        let expected: i32 = fields[2].parse().unwrap();
        assert_eq!(
            common::av_ceil_rshift(a, b),
            expected,
            "av_ceil_rshift({a}, {b})"
        );
    }
    for fields in cases("ffudiv") {
        let a: i32 = fields[0].parse().unwrap();
        let b: i32 = fields[1].parse().unwrap();
        let expected: i32 = fields[2].parse().unwrap();
        assert_eq!(common::ffudiv(a, b), expected, "ffudiv({a}, {b})");
    }
    for fields in cases("ffumod") {
        let a: i32 = fields[0].parse().unwrap();
        let b: i32 = fields[1].parse().unwrap();
        let expected: i32 = fields[2].parse().unwrap();
        assert_eq!(common::ffumod(a, b), expected, "ffumod({a}, {b})");
    }

    for fields in cases("ffabs") {
        let a: i32 = fields[0].parse().unwrap();
        let expected: i32 = fields[1].parse().unwrap();
        assert_eq!(common::ffabs(a), expected, "ffabs({a})");
    }
    for fields in cases("ffsign") {
        let a: i32 = fields[0].parse().unwrap();
        let expected: i32 = fields[1].parse().unwrap();
        assert_eq!(common::ffsign(a), expected, "ffsign({a})");
    }
    for fields in cases("ffnabs") {
        let a: i32 = fields[0].parse().unwrap();
        let expected: i32 = fields[1].parse().unwrap();
        assert_eq!(common::ffnabs(a), expected, "ffnabs({a})");
    }
    for fields in cases("ffabsu") {
        let a: i32 = fields[0].parse().unwrap();
        let expected: u32 = fields[1].parse().unwrap();
        assert_eq!(common::ffabsu(a), expected, "ffabsu({a})");
    }
    for fields in cases("ffabs64u") {
        let a: i64 = fields[0].parse().unwrap();
        let expected: u64 = fields[1].parse().unwrap();
        assert_eq!(common::ffabs64u(a), expected, "ffabs64u({a})");
    }
}

#[test]
fn common_float_and_utf_helpers_match_the_compiled_original() {
    for fields in cases("clipf") {
        let a = f32::from_bits(u32::from_str_radix(fields[0], 16).unwrap());
        let amin = f32::from_bits(u32::from_str_radix(fields[1], 16).unwrap());
        let amax = f32::from_bits(u32::from_str_radix(fields[2], 16).unwrap());
        let expected = u32::from_str_radix(fields[3], 16).unwrap();
        assert_eq!(
            common::av_clipf(a, amin, amax).to_bits(),
            expected,
            "av_clipf({a}, {amin}, {amax})"
        );
    }

    for fields in cases("clipd") {
        let a = f64::from_bits(u64::from_str_radix(fields[0], 16).unwrap());
        let amin = f64::from_bits(u64::from_str_radix(fields[1], 16).unwrap());
        let amax = f64::from_bits(u64::from_str_radix(fields[2], 16).unwrap());
        let expected = u64::from_str_radix(fields[3], 16).unwrap();
        assert_eq!(
            common::av_clipd(a, amin, amax).to_bits(),
            expected,
            "av_clipd({a}, {amin}, {amax})"
        );
    }

    for fields in cases("utf8") {
        let input = hex_decode(fields[0]);
        let mut remaining = &input[..];
        let result = common::get_utf8(&mut remaining);
        let expected_ok = fields[1] == "1";
        let expected_pos: usize = fields[2].parse().unwrap();
        assert_eq!(result.is_some(), expected_ok, "validity of {}", fields[0]);
        assert_eq!(
            input.len() - remaining.len(),
            expected_pos,
            "consumed bytes of {}",
            fields[0]
        );
        if let Some(value) = result {
            assert_eq!(
                value,
                u32::from_str_radix(fields[3], 16).unwrap(),
                "value of {}",
                fields[0]
            );
        }
    }

    for fields in cases("utf16") {
        let count: usize = fields[0].parse().unwrap();
        let words: Vec<u16> = fields[1..=count]
            .iter()
            .map(|word| u16::from_str_radix(word, 16).unwrap())
            .collect();
        let expected_ok = fields[count + 1] == "1";
        let expected_pos: usize = fields[count + 2].parse().unwrap();
        let mut remaining = &words[..];
        let result = common::get_utf16(&mut remaining);
        assert_eq!(result.is_some(), expected_ok, "validity of {words:?}");
        assert_eq!(
            words.len() - remaining.len(),
            expected_pos,
            "consumed words of {words:?}"
        );
        if let Some(value) = result {
            assert_eq!(
                value,
                u32::from_str_radix(fields[count + 3], 16).unwrap(),
                "value of {words:?}"
            );
        }
    }

    for fields in cases("pututf8") {
        let value = u32::from_str_radix(fields[0], 16).unwrap();
        let expected_len: usize = fields[1].parse().unwrap();
        let mut out = Vec::new();
        common::put_utf8(value, |byte| out.push(byte));
        assert_eq!(out.len(), expected_len, "encoded length of {value:#x}");
        assert_eq!(hex_encode(&out), fields[2], "encoding of {value:#x}");
    }

    for fields in cases("pututf16") {
        let value = u32::from_str_radix(fields[0], 16).unwrap();
        let expected_len: usize = fields[1].parse().unwrap();
        let mut out = Vec::new();
        common::put_utf16(value, |word| out.push(word));
        assert_eq!(out.len(), expected_len, "encoded length of {value:#x}");
        let actual: Vec<String> = out.iter().map(|word| format!("{word:04x}")).collect();
        assert_eq!(
            actual.join(" "),
            fields[2..].join(" "),
            "encoding of {value:#x}"
        );
    }
}

#[test]
fn error_strings_match_the_compiled_original() {
    let lines = cases("err");
    assert!(
        !lines.is_empty(),
        "no error string records in the reference file"
    );

    for fields in lines {
        let errnum: i32 = fields[0].parse().unwrap();
        let size: usize = fields[1].parse().unwrap();
        let expected_ret: i32 = fields[2].parse().unwrap();
        let expected = fields[3];

        // The driver fills the rest of the buffer with 0xAA, so the comparison
        // covers the bytes the original leaves untouched as well.
        let mut buf = [0xAAu8; 64];
        let ret = ffmpeg_rust_avutil::error::av_strerror(errnum, &mut buf[..size]);
        assert_eq!(ret, expected_ret, "av_strerror({errnum}, size {size})");
        assert_eq!(
            hex_encode(&buf),
            expected,
            "av_strerror({errnum}, size {size}) buffer"
        );
    }
}

#[test]
fn gcd_matches_the_compiled_original() {
    let lines = cases("gcd");
    assert!(!lines.is_empty(), "no gcd records in the reference file");

    for fields in lines {
        let a: i64 = fields[0].parse().unwrap();
        let b: i64 = fields[1].parse().unwrap();
        let expected: i64 = fields[2].parse().unwrap();
        assert_eq!(mathematics::gcd(a, b), expected, "gcd({a}, {b})");
    }
}

#[test]
fn rescaling_matches_the_compiled_original() {
    let lines = cases("rescale");
    assert!(
        !lines.is_empty(),
        "no rescale records in the reference file"
    );

    for fields in lines {
        let a: i64 = fields[0].parse().unwrap();
        let b: i64 = fields[1].parse().unwrap();
        let c: i64 = fields[2].parse().unwrap();
        let rnd: i32 = fields[3].parse().unwrap();
        let expected: i64 = fields[4].parse().unwrap();
        assert_eq!(
            mathematics::rescale_rnd(a, b, c, rnd),
            expected,
            "rescale_rnd({a}, {b}, {c}, {rnd})"
        );
    }

    for fields in cases("rescaleq") {
        let a: i64 = fields[0].parse().unwrap();
        let bq = rational_fields(&fields, 1);
        let cq = rational_fields(&fields, 3);
        let rnd: i32 = fields[5].parse().unwrap();
        let expected: i64 = fields[6].parse().unwrap();
        assert_eq!(
            mathematics::rescale_q_rnd(a, bq, cq, rnd),
            expected,
            "rescale_q_rnd({a}, {bq:?}, {cq:?}, {rnd})"
        );
    }
}

#[test]
fn reduce_and_rational_arithmetic_match_the_compiled_original() {
    let lines = cases("reduce");
    assert!(!lines.is_empty(), "no reduce records in the reference file");

    for fields in lines {
        let num: i64 = fields[0].parse().unwrap();
        let den: i64 = fields[1].parse().unwrap();
        let max: i64 = fields[2].parse().unwrap();
        let expected_exact = fields[3] == "1";
        let expected_num: i32 = fields[4].parse().unwrap();
        let expected_den: i32 = fields[5].parse().unwrap();

        let mut result_num = 0;
        let mut result_den = 0;
        let exact = rational::reduce(&mut result_num, &mut result_den, num, den, max);
        assert_eq!(exact, expected_exact, "reduce({num}, {den}, {max}) exact");
        assert_eq!(
            (result_num, result_den),
            (expected_num, expected_den),
            "reduce({num}, {den}, {max})"
        );
    }

    for fields in cases("qop") {
        let a = rational_fields(&fields, 1);
        let b = rational_fields(&fields, 3);
        let expected_num: i32 = fields[5].parse().unwrap();
        let expected_den: i32 = fields[6].parse().unwrap();
        let result = match fields[0] {
            "mul" => rational::mul_q(a, b),
            "div" => rational::div_q(a, b),
            "add" => rational::add_q(a, b),
            "sub" => rational::sub_q(a, b),
            other => panic!("unknown rational operation: {other}"),
        };
        assert_eq!(
            (result.num, result.den),
            (expected_num, expected_den),
            "{} of {a:?} and {b:?}",
            fields[0]
        );
    }

    for fields in cases("cmpq") {
        let a = rational_fields(&fields, 0);
        let b = rational_fields(&fields, 2);
        let expected: i32 = fields[4].parse().unwrap();
        assert_eq!(rational::cmp_q(a, b), expected, "cmp_q({a:?}, {b:?})");
    }

    for fields in cases("q2d") {
        let a = rational_fields(&fields, 0);
        let expected = u64::from_str_radix(fields[2], 16).unwrap();
        assert_eq!(rational::q2d(a).to_bits(), expected, "q2d({a:?})");
    }
}

#[test]
fn double_to_rational_matches_the_compiled_original() {
    let lines = cases("d2q");
    assert!(!lines.is_empty(), "no d2q records in the reference file");

    for fields in lines {
        let value = f64::from_bits(u64::from_str_radix(fields[0], 16).unwrap());
        let max: i32 = fields[1].parse().unwrap();
        let expected_num: i32 = fields[2].parse().unwrap();
        let expected_den: i32 = fields[3].parse().unwrap();
        let result = rational::d2q(value, max);
        assert_eq!(
            (result.num, result.den),
            (expected_num, expected_den),
            "d2q({value:e}, {max})"
        );
    }
}

#[test]
fn nearest_rationals_match_the_compiled_original() {
    for fields in cases("nearer") {
        let q = rational_fields(&fields, 0);
        let q1 = rational_fields(&fields, 2);
        let q2 = rational_fields(&fields, 4);
        let expected: i32 = fields[6].parse().unwrap();
        assert_eq!(
            rational::nearer_q(q, q1, q2),
            expected,
            "nearer_q({q:?}, {q1:?}, {q2:?})"
        );
    }

    for fields in cases("nearest") {
        let name = fields[0];
        let q = rational_fields(&fields, 1);
        let expected: usize = fields[3].parse().unwrap();
        let list = nearest_list(name);
        assert_eq!(
            rational::find_nearest_q_idx(q, &list),
            expected,
            "find_nearest_q_idx({q:?}) in {name}"
        );
    }
}

/// The lists `nearest_cases` in the reference driver uses, in order.
fn nearest_list(name: &str) -> Vec<rational::Rational> {
    let q = rational::make_q;
    match name {
        "thirds" => vec![q(1, 2), q(2, 5), q(3, 7), q(5, 12), q(0, 0)],
        "fps" => vec![q(24, 1), q(25, 1), q(30000, 1001), q(24000, 1001), q(0, 0)],
        "zeros" => vec![q(-1, 2), q(0, 1), q(1, 2), q(0, 0)],
        "tie" => vec![q(1, 3), q(2, 3), q(0, 0)],
        other => panic!("unknown nearest list: {other}"),
    }
}

#[test]
fn integer_float_and_gcd_q_match_the_compiled_original() {
    for fields in cases("q2intfloat") {
        let q = rational_fields(&fields, 0);
        let expected = u32::from_str_radix(fields[2], 16).unwrap();
        assert_eq!(rational::q2intfloat(q), expected, "q2intfloat({q:?})");
    }

    for fields in cases("gcdq") {
        let a = rational_fields(&fields, 0);
        let b = rational_fields(&fields, 2);
        let max_den: i32 = fields[4].parse().unwrap();
        let def = rational_fields(&fields, 5);
        let expected = rational_fields(&fields, 7);
        let result = rational::gcd_q(a, b, max_den, def);
        assert_eq!(
            (result.num, result.den),
            (expected.num, expected.den),
            "gcd_q({a:?}, {b:?}, {max_den}, {def:?})"
        );
    }
}

#[test]
fn timestamp_comparison_matches_the_compiled_original() {
    for fields in cases("comparets") {
        let ts_a: i64 = fields[0].parse().unwrap();
        let tb_a = rational_fields(&fields, 1);
        let ts_b: i64 = fields[3].parse().unwrap();
        let tb_b = rational_fields(&fields, 4);
        let expected: i32 = fields[6].parse().unwrap();
        assert_eq!(
            mathematics::compare_ts(ts_a, tb_a, ts_b, tb_b),
            expected,
            "compare_ts({ts_a}, {tb_a:?}, {ts_b}, {tb_b:?})"
        );
    }

    for fields in cases("comparemod") {
        let a = u64::from_str_radix(fields[0], 16).unwrap();
        let b = u64::from_str_radix(fields[1], 16).unwrap();
        let mod_ = u64::from_str_radix(fields[2], 16).unwrap();
        let expected: i64 = fields[3].parse().unwrap();
        assert_eq!(
            mathematics::compare_mod(a, b, mod_),
            expected,
            "compare_mod({a:#x}, {b:#x}, {mod_:#x})"
        );
    }
}

/// The stateful runs `delta_sequence()` records, keyed by name.
fn delta_config(
    name: &str,
) -> (
    rational::Rational,
    rational::Rational,
    rational::Rational,
    i64,
) {
    let q = rational::make_q;
    match name {
        "audio" => (
            q(1, 48000),
            q(1, 48000),
            q(1, 1000),
            mathematics::AV_NOPTS_VALUE,
        ),
        "audio0" => (q(1, 48000), q(1, 48000), q(1, 1000), 0),
        "same" => (
            q(1, 1000),
            q(1, 1000),
            q(1, 1000),
            mathematics::AV_NOPTS_VALUE,
        ),
        "coarse" => (
            q(1, 100),
            q(1, 1000),
            q(1, 1000),
            mathematics::AV_NOPTS_VALUE,
        ),
        "video" => (
            q(1001, 30000),
            q(1, 90000),
            q(1, 90000),
            mathematics::AV_NOPTS_VALUE,
        ),
        other => panic!("unknown av_rescale_delta case: {other}"),
    }
}

#[test]
fn rescale_delta_matches_the_compiled_original() {
    let steps: [(i64, i32); 5] = [(0, 480), (480, 480), (960, 441), (1401, 480), (1881, 960)];
    let mut last_by_name: std::collections::HashMap<&str, i64> = std::collections::HashMap::new();

    for fields in cases("delta") {
        let name = fields[0];
        let index: usize = fields[1].parse().unwrap();
        let ts: i64 = fields[2].parse().unwrap();
        let duration: i32 = fields[3].parse().unwrap();
        let expected_out: i64 = fields[4].parse().unwrap();
        let expected_last: i64 = fields[5].parse().unwrap();

        let (in_tb, fs_tb, out_tb, first_last) = delta_config(name);
        let last = last_by_name.entry(name).or_insert(first_last);

        let (expected_ts, expected_duration) = steps[index];
        assert_eq!((ts, duration), (expected_ts, expected_duration));

        let out = mathematics::rescale_delta(in_tb, ts, fs_tb, duration, last, out_tb);
        assert_eq!(out, expected_out, "av_rescale_delta {name} step {index}");
        assert_eq!(*last, expected_last, "av_rescale_delta {name} state");
    }
}

#[test]
fn add_stable_and_bessel_match_the_compiled_original() {
    for fields in cases("addstable") {
        let ts_tb = rational_fields(&fields, 0);
        let ts: i64 = fields[2].parse().unwrap();
        let inc_tb = rational_fields(&fields, 3);
        let inc: i64 = fields[5].parse().unwrap();
        let expected: i64 = fields[6].parse().unwrap();
        assert_eq!(
            mathematics::add_stable(ts_tb, ts, inc_tb, inc),
            expected,
            "add_stable({ts_tb:?}, {ts}, {inc_tb:?}, {inc})"
        );
    }

    let lines = cases("bessel");
    assert!(!lines.is_empty(), "no bessel records in the reference file");
    for fields in lines {
        let input = f64::from_bits(u64::from_str_radix(fields[0], 16).unwrap());
        let expected = u64::from_str_radix(fields[1], 16).unwrap();
        assert_eq!(
            mathematics::bessel_i0(input).to_bits(),
            expected,
            "bessel_i0({input:e})"
        );
    }
}

#[test]
fn avstring_prefixes_and_searches_match_the_compiled_original() {
    for fields in cases("strstart") {
        let s = hex_field(fields[0]);
        let prefix = hex_field(fields[1]);
        let expected = (fields[2] == "1").then(|| hex_field(fields[3]));
        assert_eq!(
            avstring::av_strstart(&s, &prefix).map(<[u8]>::to_vec),
            expected,
            "strstart({s:?}, {prefix:?})"
        );
    }

    for fields in cases("stristart") {
        let s = hex_field(fields[0]);
        let prefix = hex_field(fields[1]);
        let expected = (fields[2] == "1").then(|| hex_field(fields[3]));
        assert_eq!(
            avstring::av_stristart(&s, &prefix).map(<[u8]>::to_vec),
            expected,
            "stristart({s:?}, {prefix:?})"
        );
    }

    for fields in cases("stristr") {
        let haystack = hex_field(fields[0]);
        let needle = hex_field(fields[1]);
        let expected: i32 = fields[2].parse().unwrap();
        let actual = avstring::av_stristr(&haystack, &needle)
            .map(|rest| (haystack.len() - rest.len()) as i32)
            .unwrap_or(-1);
        assert_eq!(actual, expected, "stristr({haystack:?}, {needle:?})");
    }

    for fields in cases("strnstr") {
        let haystack = hex_field(fields[0]);
        let needle = hex_field(fields[1]);
        let length: usize = fields[2].parse().unwrap();
        let expected: i32 = fields[3].parse().unwrap();
        let actual = avstring::av_strnstr(&haystack, &needle, length)
            .map(|rest| (haystack.len() - rest.len()) as i32)
            .unwrap_or(-1);
        assert_eq!(
            actual, expected,
            "strnstr({haystack:?}, {needle:?}, {length})"
        );
    }
}

#[test]
fn avstring_copies_match_the_compiled_original() {
    for fields in cases("strlcpy") {
        let src = hex_field(fields[0]);
        let size: usize = fields[1].parse().unwrap();
        let expected = hex_field(fields[2]);
        let expected_ret: usize = fields[3].parse().unwrap();

        let mut buf = vec![0xaau8; size];
        let ret = avstring::av_strlcpy(&mut buf, &src);

        assert_eq!(ret, expected_ret, "strlcpy({src:?}, {size})");
        assert_eq!(buf, expected, "strlcpy({src:?}, {size})");
    }

    for fields in cases("strlcat") {
        let dst = hex_field(fields[0]);
        let src = hex_field(fields[1]);
        let size: usize = fields[2].parse().unwrap();
        let expected = hex_field(fields[3]);
        let expected_ret: usize = fields[4].parse().unwrap();

        // The driver starts from a 16-byte buffer holding `dst`.
        let mut buf = vec![0xaau8; size.max(dst.len() + 1)];
        buf[..dst.len()].copy_from_slice(&dst);
        buf[dst.len()] = 0;
        let ret = avstring::av_strlcat(&mut buf, &src);

        assert_eq!(ret, expected_ret, "strlcat({dst:?}, {src:?}, {size})");
        assert_eq!(
            &buf[..size],
            &expected[..],
            "strlcat({dst:?}, {src:?}, {size})"
        );
    }

    for fields in cases("strlcatf") {
        let size: usize = fields[0].parse().unwrap();
        let expected = hex_field(fields[1]);
        let expected_ret: usize = fields[2].parse().unwrap();

        let mut buf = vec![0xaau8; size];
        buf[..3].copy_from_slice(b"ab\0");
        let ret = avstring::av_strlcatf(&mut buf, format_args!("{}:{}", "c", -7));

        assert_eq!(ret, expected_ret, "strlcatf size {size}");
        assert_eq!(buf, expected, "strlcatf size {size}");
    }

    for fields in cases("asprintf") {
        let expected = hex_field(fields[0]);
        let actual = avstring::av_asprintf(format_args!("{}:{}", "xy", 42));
        assert_eq!(actual.as_bytes(), &expected[..]);
    }

    for fields in cases("strnlen") {
        let s = hex_field(fields[0]);
        let len: usize = fields[1].parse().unwrap();
        let expected: usize = fields[2].parse().unwrap();
        assert_eq!(
            avstring::av_strnlen(&s, len),
            expected,
            "strnlen({s:?}, {len})"
        );
    }
}

#[test]
fn avstring_tokenizers_match_the_compiled_original() {
    for fields in cases("token") {
        let input = hex_field(fields[0]);
        let expected_token = hex_field(fields[1]);
        let expected_rest = hex_field(fields[2]);

        let mut cursor: &[u8] = &input;
        let token = avstring::av_get_token(&mut cursor, b",");

        assert_eq!(token, expected_token, "get_token({input:?})");
        assert_eq!(cursor, &expected_rest[..], "get_token({input:?}) rest");
    }

    for fields in cases("strtok") {
        let input = hex_field(fields[0]);
        let expected_final = hex_field(fields[fields.len() - 1]);
        let expected_tokens: Vec<Vec<u8>> = fields[1..fields.len() - 1]
            .iter()
            .map(|field| hex_field(field))
            .collect();

        let mut buf = input;
        let mut pos = 0;
        let mut tokens = Vec::new();
        while let Some(token) = avstring::av_strtok(&mut buf, b",", &mut pos) {
            tokens.push(token.to_vec());
        }

        assert_eq!(tokens, expected_tokens, "strtok tokens");
        assert_eq!(buf, expected_final, "strtok final buffer");
    }
}

#[test]
fn avstring_case_and_replace_match_the_compiled_original() {
    for fields in cases("casecmp") {
        let a = hex_field(fields[0]);
        let b = hex_field(fields[1]);
        let expected: i32 = fields[2].parse().unwrap();
        assert_eq!(
            avstring::av_strcasecmp(&a, &b),
            expected,
            "strcasecmp({a:?}, {b:?})"
        );
    }

    for fields in cases("ncasecmp") {
        let a = hex_field(fields[0]);
        let b = hex_field(fields[1]);
        let n: usize = fields[2].parse().unwrap();
        let expected: i32 = fields[3].parse().unwrap();
        assert_eq!(
            avstring::av_strncasecmp(&a, &b, n),
            expected,
            "strncasecmp({a:?}, {b:?}, {n})"
        );
    }

    for fields in cases("strireplace") {
        let s = hex_field(fields[0]);
        let from = hex_field(fields[1]);
        let to = hex_field(fields[2]);
        let expected = hex_field(fields[3]);
        assert_eq!(
            avstring::av_strireplace(&s, &from, &to),
            expected,
            "strireplace({s:?}, {from:?}, {to:?})"
        );
    }
}

#[test]
fn avstring_paths_and_names_match_the_compiled_original() {
    for fields in cases("basename") {
        let path = hex_field(fields[0]);
        let expected = hex_field(fields[1]);
        assert_eq!(
            avstring::av_basename(&path),
            &expected[..],
            "basename({path:?})"
        );
    }

    for fields in cases("dirname") {
        let path = hex_field(fields[0]);
        let expected = hex_field(fields[1]);
        let mut buf = path.clone();
        assert_eq!(
            avstring::av_dirname(&mut buf),
            &expected[..],
            "dirname({path:?})"
        );
    }

    for fields in cases("match_name") {
        let name = hex_field(fields[0]);
        let names = hex_field(fields[1]);
        let expected = fields[2] == "1";
        assert_eq!(
            avstring::av_match_name(&name, &names),
            expected,
            "match_name({name:?}, {names:?})"
        );
    }

    for fields in cases("append_path") {
        let path = nullable_field(fields[0]);
        let component = nullable_field(fields[1]);
        let expected = hex_field(fields[2]);
        assert_eq!(
            avstring::av_append_path_component(path.as_deref(), component.as_deref()),
            expected,
            "append_path({path:?}, {component:?})"
        );
    }
}

#[test]
fn avstring_escape_matches_the_compiled_original() {
    for fields in cases("escape") {
        let src = hex_field(fields[0]);
        let special = (fields[1] != "-").then(|| hex_field(fields[1]));
        let mode: i32 = fields[2].parse().unwrap();
        let flags: i32 = fields[3].parse().unwrap();
        let expected = hex_field(fields[4]);
        let expected_len: usize = fields[5].parse().unwrap();

        let actual = avstring::av_escape(&src, special.as_deref(), mode, flags);
        assert_eq!(
            actual, expected,
            "escape({src:?}, mode {mode}, flags {flags})"
        );
        assert_eq!(actual.len(), expected_len, "escape length");
    }
}

#[test]
fn avstring_utf8_decode_matches_the_compiled_original() {
    for fields in cases("utf8_decode") {
        let input = hex_field(fields[0]);
        let flags: u32 = fields[1].parse().unwrap();
        let expected_ret: i32 = fields[2].parse().unwrap();
        let expected_codepoint: i32 = fields[3].parse().unwrap();
        let expected_offset: usize = fields[4].parse().unwrap();

        let mut codepoint = -12345;
        let mut rest: &[u8] = &input;
        let ret = avstring::av_utf8_decode(&mut codepoint, &mut rest, flags);

        assert_eq!(ret, expected_ret, "utf8_decode({input:?}, {flags})");
        assert_eq!(
            codepoint, expected_codepoint,
            "utf8_decode({input:?}, {flags})"
        );
        assert_eq!(
            input.len() - rest.len(),
            expected_offset,
            "utf8_decode({input:?}, {flags}) offset"
        );
    }
}

#[test]
fn avstring_misc_matches_the_compiled_original() {
    for fields in cases("match_list") {
        let name = hex_field(fields[0]);
        let list = hex_field(fields[1]);
        let separator = fields[2].as_bytes()[0];
        let expected = fields[3] == "1";
        assert_eq!(
            avstring::av_match_list(&name, &list, separator),
            expected,
            "match_list({name:?}, {list:?}, {separator})"
        );
    }

    for fields in cases("char") {
        let c: i32 = fields[0].parse().unwrap();
        assert_eq!(avstring::av_isdigit(c), fields[1] == "1", "isdigit({c})");
        assert_eq!(avstring::av_isgraph(c), fields[2] == "1", "isgraph({c})");
        assert_eq!(avstring::av_isspace(c), fields[3] == "1", "isspace({c})");
        assert_eq!(
            avstring::av_toupper(c),
            fields[4].parse::<i32>().unwrap(),
            "toupper({c})"
        );
        assert_eq!(
            avstring::av_tolower(c),
            fields[5].parse::<i32>().unwrap(),
            "tolower({c})"
        );
        assert_eq!(avstring::av_isxdigit(c), fields[6] == "1", "isxdigit({c})");
    }
}

#[test]
fn bprint_init_and_appends_match_the_compiled_original() {
    for fields in cases("bprint_init") {
        let size_init: u32 = fields[0].parse().unwrap();
        let size_max: u32 = fields[1].parse().unwrap();
        let buf = bprint::av_bprint_init(size_init, size_max);
        let expected = (
            fields[2].parse::<u32>().unwrap(),
            fields[3].parse::<u32>().unwrap(),
            fields[4].parse::<u32>().unwrap(),
            fields[5] == "1",
        );
        assert_eq!(
            (buf.len(), buf.size(), buf.size_max(), buf.is_complete()),
            expected,
            "init({size_init}, {size_max})"
        );
    }

    for fields in cases("bprint_append") {
        let size_max: u32 = fields[0].parse().unwrap();
        let data = hex_field(fields[1]);
        let expected_state = (
            fields[2].parse::<u32>().unwrap(),
            fields[3].parse::<u32>().unwrap(),
            fields[4] == "1",
        );
        let expected_out = hex_field(fields[5]);
        let expected_out_len: usize = fields[6].parse().unwrap();

        let mut buf = bprint::av_bprint_init(0, size_max);
        bprint::av_bprint_append_data(&mut buf, &data);
        assert_eq!(
            (buf.len(), buf.size(), buf.is_complete()),
            expected_state,
            "append {data:?} with size_max {size_max}"
        );
        let out = bprint::av_bprint_finalize(&mut buf);
        assert_eq!(out, expected_out);
        assert_eq!(out.len(), expected_out_len);
    }

    for fields in cases("bprint_chars") {
        let size_max: u32 = fields[0].parse().unwrap();
        let c = u8::from_str_radix(fields[1], 16).unwrap();
        let n: u32 = fields[2].parse().unwrap();
        let expected_state = (
            fields[3].parse::<u32>().unwrap(),
            fields[4].parse::<u32>().unwrap(),
            fields[5] == "1",
        );
        let expected_out = hex_field(fields[6]);
        let expected_out_len: usize = fields[7].parse().unwrap();

        let mut buf = bprint::av_bprint_init(0, size_max);
        bprint::av_bprint_chars(&mut buf, c, n);
        assert_eq!(
            (buf.len(), buf.size(), buf.is_complete()),
            expected_state,
            "chars({c:#04x}, {n}) with size_max {size_max}"
        );
        let out = bprint::av_bprint_finalize(&mut buf);
        assert_eq!(out, expected_out);
        assert_eq!(out.len(), expected_out_len);
    }

    for fields in cases("bprint_printf") {
        let size_max: u32 = fields[0].parse().unwrap();
        let text = String::from_utf8(hex_field(fields[1])).unwrap();
        let value: i32 = fields[2].parse().unwrap();
        let expected_state = (
            fields[3].parse::<u32>().unwrap(),
            fields[4].parse::<u32>().unwrap(),
            fields[5] == "1",
        );
        let expected_out = hex_field(fields[6]);
        let expected_out_len: usize = fields[7].parse().unwrap();

        let mut buf = bprint::av_bprint_init(0, size_max);
        bprint::av_bprintf(&mut buf, format_args!("{text}|{value}"));
        assert_eq!(
            (buf.len(), buf.size(), buf.is_complete()),
            expected_state,
            "bprintf {text:?} with size_max {size_max}"
        );
        let out = bprint::av_bprint_finalize(&mut buf);
        assert_eq!(out, expected_out);
        assert_eq!(out.len(), expected_out_len);
    }

    for fields in cases("bprint_exact") {
        let expected_state = (
            fields[0].parse::<u32>().unwrap(),
            fields[1].parse::<u32>().unwrap(),
            fields[2] == "1",
        );
        let expected_out_len: usize = fields[3].parse().unwrap();

        let data = vec![b'x'; 2000];
        let mut buf = bprint::av_bprint_init(0, 2000);
        bprint::av_bprint_append_data(&mut buf, &data);
        assert_eq!((buf.len(), buf.size(), buf.is_complete()), expected_state);
        let out = bprint::av_bprint_finalize(&mut buf);
        assert_eq!(out.len(), expected_out_len);
        assert!(out.iter().all(|&byte| byte == b'x'));
    }
}

#[test]
fn bprint_get_clear_and_escape_match_the_compiled_original() {
    for fields in cases("bprint_get") {
        let size_max: u32 = fields[0].parse().unwrap();
        let request: u32 = fields[1].parse().unwrap();
        let expected_actual: usize = fields[2].parse().unwrap();
        let expected_state = (
            fields[3].parse::<u32>().unwrap(),
            fields[4].parse::<u32>().unwrap(),
            fields[5] == "1",
        );
        let expected_mem = fields[6] == "1";

        let mut buf = bprint::av_bprint_init(0, size_max);
        let (actual, nonempty) = {
            let area = bprint::av_bprint_get_buffer(&mut buf, request);
            (area.len(), !area.is_empty())
        };
        assert_eq!(
            actual, expected_actual,
            "get_buffer({request}) with size_max {size_max}"
        );
        assert_eq!((buf.size(), buf.len(), buf.is_complete()), expected_state);
        assert_eq!(nonempty, expected_mem);
    }

    for fields in cases("bprint_clear") {
        let size_max: u32 = fields[0].parse().unwrap();
        let expected_state = (
            fields[1].parse::<u32>().unwrap(),
            fields[2].parse::<u32>().unwrap(),
            fields[3] == "1",
        );
        let expected_out = hex_field(fields[4]);
        let expected_out_len: usize = fields[5].parse().unwrap();

        let mut buf = bprint::av_bprint_init(0, size_max);
        bprint::av_bprint_append_data(&mut buf, b"abcdefghij");
        bprint::av_bprint_clear(&mut buf);
        assert_eq!((buf.len(), buf.size(), buf.is_complete()), expected_state);
        let out = bprint::av_bprint_finalize(&mut buf);
        assert_eq!(out, expected_out);
        assert_eq!(out.len(), expected_out_len);
    }

    for fields in cases("bprint_escape") {
        let size_max: u32 = fields[0].parse().unwrap();
        let mode: i32 = fields[1].parse().unwrap();
        let flags: i32 = fields[2].parse().unwrap();
        let special = (fields[3] != "-").then(|| hex_field(fields[3]));
        let src = hex_field(fields[4]);
        let expected_state = (
            fields[5].parse::<u32>().unwrap(),
            fields[6].parse::<u32>().unwrap(),
            fields[7] == "1",
        );
        let expected_out = hex_field(fields[8]);
        let expected_out_len: usize = fields[9].parse().unwrap();

        let mut buf = bprint::av_bprint_init(1, size_max);
        bprint::av_bprint_escape(&mut buf, &src, special.as_deref(), mode, flags);
        assert_eq!(
            (buf.len(), buf.size(), buf.is_complete()),
            expected_state,
            "bprint_escape({src:?}, mode {mode}, flags {flags}, size_max {size_max})"
        );
        let out = bprint::av_bprint_finalize(&mut buf);
        assert_eq!(out, expected_out);
        assert_eq!(out.len(), expected_out_len);
    }
}

#[cfg(windows)]
#[test]
fn bprint_strftime_matches_the_compiled_original() {
    let tm = bprint::Tm {
        tm_year: 124,
        tm_mon: 1,
        tm_mday: 29,
        tm_hour: 13,
        tm_min: 45,
        tm_sec: 6,
        ..bprint::Tm::default()
    };
    for fields in cases("bprint_strftime") {
        let fmt = hex_field(fields[0]);
        let expected_state = (
            fields[1].parse::<u32>().unwrap(),
            fields[2].parse::<u32>().unwrap(),
            fields[3] == "1",
        );
        let expected_out = hex_field(fields[4]);
        let expected_out_len: usize = fields[5].parse().unwrap();

        let mut buf = bprint::av_bprint_init(0, bprint::AV_BPRINT_SIZE_UNLIMITED);
        bprint::av_bprint_strftime(&mut buf, &fmt, &tm);
        assert_eq!(
            (buf.len(), buf.size(), buf.is_complete()),
            expected_state,
            "strftime {fmt:?}"
        );
        let out = bprint::av_bprint_finalize(&mut buf);
        assert_eq!(out, expected_out);
        assert_eq!(out.len(), expected_out_len);
    }

    for fields in cases("bprint_strftime_bounded") {
        let expected_state = (
            fields[0].parse::<u32>().unwrap(),
            fields[1].parse::<u32>().unwrap(),
            fields[2] == "1",
        );
        let expected_out = hex_field(fields[3]);
        let expected_out_len: usize = fields[4].parse().unwrap();

        let tm = bprint::Tm {
            tm_year: 124,
            tm_mon: 0,
            tm_mday: 2,
            ..bprint::Tm::default()
        };
        let mut buf = bprint::av_bprint_init(1, 8);
        bprint::av_bprint_strftime(&mut buf, b"%Y-%m-%d", &tm);
        assert_eq!((buf.len(), buf.size(), buf.is_complete()), expected_state);
        let out = bprint::av_bprint_finalize(&mut buf);
        assert_eq!(out, expected_out);
        assert_eq!(out.len(), expected_out_len);
    }

    for fields in cases("bprint_strftime_marker") {
        let expected_state = (
            fields[0].parse::<u32>().unwrap(),
            fields[1].parse::<u32>().unwrap(),
            fields[2] == "1",
        );
        let expected_out = hex_field(fields[3]);
        let expected_out_len: usize = fields[4].parse().unwrap();

        let tm = bprint::Tm {
            tm_year: 124,
            ..bprint::Tm::default()
        };
        let fmt = b"%Y".repeat(300);
        let mut buf = bprint::av_bprint_init(1, 8);
        bprint::av_bprint_strftime(&mut buf, &fmt, &tm);
        assert_eq!((buf.len(), buf.size(), buf.is_complete()), expected_state);
        let out = bprint::av_bprint_finalize(&mut buf);
        assert_eq!(out, expected_out);
        assert_eq!(out.len(), expected_out_len);
    }
}

#[test]
fn dict_operations_match_the_compiled_original() {
    let expected_entries = |fields: &[&str], count: usize| {
        (0..count)
            .map(|index| dict::AVDictionaryEntry {
                key: hex_field(fields[3 + 2 * index]),
                value: hex_field(fields[4 + 2 * index]),
            })
            .collect::<Vec<_>>()
    };

    for fields in cases("dict") {
        let name = fields[0];
        let expected_ret: i32 = fields[1].parse().unwrap();
        let count: usize = fields[2].parse().unwrap();
        let expected = expected_entries(&fields, count);
        let mut dictionary = dict::AVDictionary::default();
        let mut ret = 0;

        match name {
            "order" => {
                dict::av_dict_set(&mut dictionary, b"a", Some(b"1"), 0);
                dict::av_dict_set(&mut dictionary, b"b", Some(b"2"), 0);
                dict::av_dict_set(&mut dictionary, b"c", Some(b"3"), 0);
                ret = dict::av_dict_set(&mut dictionary, b"b", Some(b"9"), 0);
            }
            "append" => {
                dict::av_dict_set(&mut dictionary, b"a", Some(b"1"), 0);
                dict::av_dict_set(&mut dictionary, b"b", Some(b"2"), 0);
                ret = dict::av_dict_set(&mut dictionary, b"a", Some(b"3"), dict::AV_DICT_APPEND);
            }
            "overwrite" => {
                dict::av_dict_set(&mut dictionary, b"a", Some(b"1"), 0);
                ret = dict::av_dict_set(
                    &mut dictionary,
                    b"a",
                    Some(b"2"),
                    dict::AV_DICT_DONT_OVERWRITE,
                );
            }
            "overwrite_delete" => {
                dict::av_dict_set(&mut dictionary, b"a", Some(b"1"), 0);
                dict::av_dict_set(
                    &mut dictionary,
                    b"a",
                    Some(b"2"),
                    dict::AV_DICT_DONT_OVERWRITE,
                );
                ret = dict::av_dict_set(&mut dictionary, b"a", None, dict::AV_DICT_DONT_OVERWRITE);
            }
            "multi" => {
                dict::av_dict_set(&mut dictionary, b"a", Some(b"1"), 0);
                dict::av_dict_set(&mut dictionary, b"a", Some(b"2"), dict::AV_DICT_MULTIKEY);
                dict::av_dict_set(
                    &mut dictionary,
                    b"a",
                    Some(b"2"),
                    dict::AV_DICT_MULTIKEY | dict::AV_DICT_DEDUP,
                );
                ret = dict::av_dict_set(
                    &mut dictionary,
                    b"a",
                    Some(b"3"),
                    dict::AV_DICT_MULTIKEY | dict::AV_DICT_DEDUP,
                );
            }
            "multi_delete" => {
                dict::av_dict_set(&mut dictionary, b"a", Some(b"1"), 0);
                dict::av_dict_set(&mut dictionary, b"a", Some(b"2"), dict::AV_DICT_MULTIKEY);
                dict::av_dict_set(
                    &mut dictionary,
                    b"a",
                    Some(b"2"),
                    dict::AV_DICT_MULTIKEY | dict::AV_DICT_DEDUP,
                );
                dict::av_dict_set(
                    &mut dictionary,
                    b"a",
                    Some(b"3"),
                    dict::AV_DICT_MULTIKEY | dict::AV_DICT_DEDUP,
                );
                ret = dict::av_dict_set(&mut dictionary, b"a", None, dict::AV_DICT_MULTIKEY);
            }
            "delete" => {
                dict::av_dict_set(&mut dictionary, b"a", Some(b"1"), 0);
                dict::av_dict_set(&mut dictionary, b"b", Some(b"2"), 0);
                dict::av_dict_set(&mut dictionary, b"c", Some(b"3"), 0);
                ret = dict::av_dict_set(&mut dictionary, b"b", None, 0);
            }
            "delete_all" => {
                dict::av_dict_set(&mut dictionary, b"a", Some(b"1"), 0);
                dict::av_dict_set(&mut dictionary, b"b", Some(b"2"), 0);
                dict::av_dict_set(&mut dictionary, b"c", Some(b"3"), 0);
                dict::av_dict_set(&mut dictionary, b"b", None, 0);
                dict::av_dict_set(&mut dictionary, b"a", None, 0);
                dict::av_dict_set(&mut dictionary, b"c", None, 0);
            }
            "empty_key" => {
                ret = dict::av_dict_set(&mut dictionary, b"", Some(b"v"), 0);
            }
            "set_int" => {
                ret = dict::av_dict_set_int(&mut dictionary, b"x", -42, 0);
            }
            "lookup_dict" => {
                dict::av_dict_set(&mut dictionary, b"Foo", Some(b"1"), 0);
                dict::av_dict_set(&mut dictionary, b"foo:bar", Some(b"2"), 0);
                ret = dict::av_dict_set(&mut dictionary, b"FOO2", Some(b"3"), 0);
            }
            "parse_ok" => {
                ret = dict::av_dict_parse_string(&mut dictionary, b"a=1,b=2,c=3", b"=", b",", 0);
            }
            "parse_escaped" => {
                ret = dict::av_dict_parse_string(
                    &mut dictionary,
                    b"a\\,b=c\\,d,x=' y '",
                    b"=",
                    b",",
                    0,
                );
            }
            "parse_partial" => {
                ret = dict::av_dict_parse_string(&mut dictionary, b"a=1,b", b"=", b",", 0);
            }
            "copy_plain" => {
                let mut source = dict::AVDictionary::default();
                dict::av_dict_set(&mut source, b"a", Some(b"1"), 0);
                dict::av_dict_set(&mut source, b"b", Some(b"2"), 0);
                ret = dict::av_dict_copy(&mut dictionary, &source, 0);
            }
            "copy_source" => {
                dict::av_dict_set(&mut dictionary, b"A", Some(b"1"), dict::AV_DICT_MATCH_CASE);
                ret =
                    dict::av_dict_set(&mut dictionary, b"a", Some(b"2"), dict::AV_DICT_MATCH_CASE);
            }
            "copy_case_dupes" => {
                let mut source = dict::AVDictionary::default();
                dict::av_dict_set(&mut source, b"A", Some(b"1"), dict::AV_DICT_MATCH_CASE);
                dict::av_dict_set(&mut source, b"a", Some(b"2"), dict::AV_DICT_MATCH_CASE);
                ret = dict::av_dict_copy(&mut dictionary, &source, 0);
            }
            "copy_ignore_suffix" => {
                let mut source = dict::AVDictionary::default();
                dict::av_dict_set(&mut source, b"a:b", Some(b"2"), 0);
                dict::av_dict_set(&mut source, b"a", Some(b"1"), 0);
                ret = dict::av_dict_copy(&mut dictionary, &source, dict::AV_DICT_IGNORE_SUFFIX);
            }
            other => panic!("unknown dictionary case in the reference file: {other}"),
        }

        assert_eq!(ret, expected_ret, "{name} return value");
        assert_eq!(dictionary.entries(), expected.as_slice(), "{name} entries");
        assert_eq!(dictionary.count(), count as i32, "{name} count");
    }
}

#[test]
fn dict_lookups_match_the_compiled_original() {
    for fields in cases("dict_get") {
        let name = fields[0];
        let expected = fields[1..]
            .chunks(2)
            .map(|pair| dict::AVDictionaryEntry {
                key: hex_field(pair[0]),
                value: hex_field(pair[1]),
            })
            .collect::<Vec<_>>();

        let mut lookup = dict::AVDictionary::default();
        dict::av_dict_set(&mut lookup, b"Foo", Some(b"1"), 0);
        dict::av_dict_set(&mut lookup, b"foo:bar", Some(b"2"), 0);
        dict::av_dict_set(&mut lookup, b"FOO2", Some(b"3"), 0);
        let mut empty = dict::AVDictionary::default();
        dict::av_dict_set(&mut empty, b"", Some(b"v"), 0);

        let (dictionary, key, flags) = match name {
            "empty_key_get" => (&empty, b"".as_slice(), 0),
            "lookup_plain" => (&lookup, b"foo".as_slice(), 0),
            "lookup_case" => (&lookup, b"FOO".as_slice(), dict::AV_DICT_MATCH_CASE),
            "lookup_suffix" => (&lookup, b"foo:".as_slice(), dict::AV_DICT_IGNORE_SUFFIX),
            "lookup_suffix_all" => (&lookup, b"".as_slice(), dict::AV_DICT_IGNORE_SUFFIX),
            "lookup_suffix_case" => (&lookup, b"FOO".as_slice(), dict::AV_DICT_IGNORE_SUFFIX),
            other => panic!("unknown dictionary lookup in the reference file: {other}"),
        };

        let mut actual = Vec::new();
        let mut cursor = None;
        while let Some((index, entry)) = dict::av_dict_get(dictionary, key, cursor, flags) {
            actual.push(entry.clone());
            cursor = Some(index);
        }
        assert_eq!(actual.as_slice(), expected.as_slice(), "{name}");
    }
}

#[test]
fn dict_serialization_matches_the_compiled_original() {
    for fields in cases("dict_string") {
        let name = fields[0];
        let expected_ret: i32 = fields[1].parse().unwrap();
        let expected_output = nullable_field(fields[2]);

        let mut dictionary = dict::AVDictionary::default();
        let (key_val_sep, pairs_sep) = match name {
            "string_basic" => {
                dict::av_dict_set(&mut dictionary, b"a", Some(b"1"), 0);
                dict::av_dict_set(&mut dictionary, b"b", Some(b"2"), 0);
                (b':', b',')
            }
            "string_escape" => {
                dict::av_dict_set(&mut dictionary, b"a,b", Some(b"c:d"), 0);
                dict::av_dict_set(&mut dictionary, b"e\\f", Some(b" g "), 0);
                (b':', b',')
            }
            "string_same_sep" => (b':', b':'),
            "string_backslash" => (b'\\', b','),
            "string_nul" => (0, b','),
            "string_empty" => (b':', b','),
            "string_empty_pair" => {
                dict::av_dict_set(&mut dictionary, b"", Some(b""), 0);
                (b':', b',')
            }
            other => panic!("unknown dictionary string in the reference file: {other}"),
        };

        let actual = dict::av_dict_get_string(&dictionary, key_val_sep, pairs_sep);
        let expected = if expected_ret < 0 {
            Err(expected_ret)
        } else {
            Ok(expected_output.expect("a successful serialization has output"))
        };
        assert_eq!(actual, expected, "{name}");
    }
}

#[test]
fn eval_expressions_match_the_compiled_original() {
    for fields in cases("expr") {
        let expression = hex_field(fields[0]);
        let expected_ret: i32 = fields[1].parse().unwrap();
        let parsed = eval::av_expr_parse::<()>(&expression, &[], &[], &[], &[], &[]);
        if expected_ret < 0 {
            assert_eq!(parsed.err(), Some(expected_ret), "parse {expression:?}");
        } else {
            let mut parsed = parsed.expect("valid expression");
            let value = eval::av_expr_eval(&mut parsed, &[], &mut ());
            assert_eq!(
                format!("{:016x}", value.to_bits()),
                fields[2],
                "eval {expression:?}"
            );
        }
    }
}

#[test]
fn eval_counting_matches_the_compiled_original() {
    for fields in cases("expr_const") {
        let expected_ret: i32 = fields[0].parse().unwrap();
        let expected_bits = fields[1];
        let expected_count_ret: i32 = fields[2].parse().unwrap();
        let mut expression = eval::av_expr_parse::<()>(
            b"a+b*2+a",
            &[b"a".as_slice(), b"b".as_slice()],
            &[],
            &[],
            &[],
            &[],
        )
        .expect("valid expression");
        assert_eq!(expected_ret, 0);
        let value = eval::av_expr_eval(&mut expression, &[10.0, 4.0], &mut ());
        assert_eq!(format!("{:016x}", value.to_bits()), expected_bits);
        let mut counts = [0u32; 2];
        assert_eq!(
            eval::av_expr_count_vars(&expression, &mut counts),
            expected_count_ret
        );
        assert_eq!(counts[0].to_string(), fields[3]);
        assert_eq!(counts[1].to_string(), fields[4]);
    }

    for fields in cases("expr_func") {
        fn identity(_: &mut (), value: f64) -> f64 {
            value
        }
        let expected_ret: i32 = fields[0].parse().unwrap();
        let expected_bits = fields[1];
        let expected_count_ret: i32 = fields[2].parse().unwrap();
        let mut expression = eval::av_expr_parse::<()>(
            b"f(1)+f(2)+f(3)",
            &[],
            &[b"f".as_slice()],
            &[identity],
            &[],
            &[],
        )
        .expect("valid expression");
        assert_eq!(expected_ret, 0);
        let value = eval::av_expr_eval(&mut expression, &[], &mut ());
        assert_eq!(format!("{:016x}", value.to_bits()), expected_bits);
        let mut counts = [0u32; 1];
        assert_eq!(
            eval::av_expr_count_func(&expression, &mut counts, 1),
            expected_count_ret
        );
        assert_eq!(counts[0].to_string(), fields[3]);
    }
}

#[test]
fn eval_random_state_matches_the_compiled_original() {
    for fields in cases("expr_random") {
        let expected_ret: i32 = fields[0].parse().unwrap();
        assert_eq!(expected_ret, 0);
        let mut expression = eval::av_expr_parse::<()>(b"random(0)", &[], &[], &[], &[], &[])
            .expect("valid expression");
        for expected in &fields[1..] {
            let value = eval::av_expr_eval(&mut expression, &[], &mut ());
            assert_eq!(format!("{:016x}", value.to_bits()), *expected);
        }
    }
}

#[test]
fn strtod_matches_the_compiled_original() {
    for fields in cases("strtod") {
        let input = hex_field(fields[0]);
        let expected_bits = u64::from_str_radix(fields[1], 16).unwrap();
        let expected_consumed: usize = fields[2].parse().unwrap();
        let (value, consumed) = eval::av_strtod(&input);
        assert_eq!(consumed, expected_consumed, "{input:?}");
        if f64::from_bits(expected_bits).is_nan() {
            assert!(value.is_nan(), "{input:?}");
        } else {
            assert_eq!(value.to_bits(), expected_bits, "{input:?}");
        }
    }
}

#[cfg(windows)]
#[test]
fn parseutils_time_matches_the_compiled_original() {
    fn encoded_field(field: &str) -> Vec<u8> {
        if field == "-" {
            Vec::new()
        } else {
            hex_field(field)
        }
    }

    for fields in cases("strptime") {
        let input = encoded_field(fields[0]);
        let fmt = hex_field(fields[1]);
        let expected_end: i32 = fields[2].parse().unwrap();
        let expected_tm = parseutils::Tm {
            tm_sec: fields[3].parse().unwrap(),
            tm_min: fields[4].parse().unwrap(),
            tm_hour: fields[5].parse().unwrap(),
            tm_mday: fields[6].parse().unwrap(),
            tm_mon: fields[7].parse().unwrap(),
            tm_year: fields[8].parse().unwrap(),
            tm_wday: fields[9].parse().unwrap(),
            tm_yday: fields[10].parse().unwrap(),
            tm_isdst: fields[11].parse().unwrap(),
        };
        let sentinel = parseutils::Tm {
            tm_sec: 91,
            tm_min: 92,
            tm_hour: 93,
            tm_mday: 94,
            tm_mon: 95,
            tm_year: 196,
            tm_wday: 97,
            tm_yday: 98,
            tm_isdst: 99,
        };
        let mut tm = sentinel;
        let result = parseutils::av_small_strptime(&input, &fmt, &mut tm);
        match result {
            Some(rest) => assert_eq!(
                (input.len() - rest.len()) as i32,
                expected_end,
                "{input:?} {fmt:?}"
            ),
            None => assert_eq!(expected_end, -1, "{input:?} {fmt:?}"),
        }
        assert_eq!(tm, expected_tm, "{input:?} {fmt:?}");
    }

    for fields in cases("timegm") {
        let tm = parseutils::Tm {
            tm_year: fields[0].parse().unwrap(),
            tm_mon: fields[1].parse().unwrap(),
            tm_mday: fields[2].parse().unwrap(),
            tm_hour: fields[3].parse().unwrap(),
            tm_min: fields[4].parse().unwrap(),
            tm_sec: fields[5].parse().unwrap(),
            ..parseutils::Tm::default()
        };
        assert_eq!(
            parseutils::av_timegm(&tm),
            fields[6].parse().unwrap(),
            "{tm:?}"
        );
    }

    for fields in cases("parsetime") {
        let duration = fields[0] == "1";
        let input = encoded_field(fields[1]);
        let expected_ret: i32 = fields[2].parse().unwrap();
        match parseutils::av_parse_time(&input, duration) {
            Ok(value) => {
                assert_eq!(expected_ret, 0, "{input:?}: return value");
                assert_eq!(value, fields[3].parse::<i64>().unwrap(), "{input:?}");
            }
            Err(error) => {
                assert_eq!(error, expected_ret, "{input:?}: return value");
                assert!(expected_ret < 0, "{input:?}: expected success");
            }
        }
    }

    for fields in cases("infotag") {
        let info = encoded_field(fields[0]);
        let tag = encoded_field(fields[1]);
        let size: usize = fields[2].parse().unwrap();
        let expected_ret = fields[3] == "1";
        let expected_arg = match fields.get(4) {
            None | Some(&"-") => Vec::new(),
            Some(field) => hex_field(field),
        };
        let mut arg = [0x58u8; 64];
        assert_eq!(
            parseutils::av_find_info_tag(&mut arg[..size], &tag, &info),
            expected_ret,
            "{info:?} {tag:?}"
        );
        let written = arg[..size]
            .iter()
            .position(|byte| *byte == 0)
            .unwrap_or(size);
        assert_eq!(&arg[..written], expected_arg.as_slice(), "{info:?} {tag:?}");
    }
}

#[cfg(windows)]
#[test]
fn opt_duration_setter_matches_the_compiled_original() {
    fn encoded_field(field: &str) -> Option<Vec<u8>> {
        match field {
            "n" => None,
            "-" => Some(Vec::new()),
            _ => Some(hex_field(field)),
        }
    }

    for fields in cases("optduration") {
        let name = hex_field(fields[0]);
        let input = encoded_field(fields[1]);
        let expected_ret: i32 = fields[2].parse().unwrap();
        let (min, max) = match name.as_slice() {
            b"duration" => (-10_000_000.0, 10_000_000.0),
            b"duration_wide" => (i64::MIN as f64, i64::MAX as f64),
            _ => panic!("unknown option {name:?}"),
        };
        match opt::set_string_duration(input.as_deref(), min, max) {
            Ok(value) => {
                assert_eq!(expected_ret, 0, "{input:?}: return value");
                assert_eq!(value, fields[3].parse::<i64>().unwrap(), "{input:?}");
            }
            Err(error) => {
                assert_eq!(error, expected_ret, "{input:?}: return value");
                assert!(expected_ret < 0, "{input:?}: expected success");
            }
        }
    }
}

#[test]
fn opt_string_setters_match_the_compiled_original() {
    fn encoded_field(field: &str) -> Option<Vec<u8>> {
        match field {
            "n" => None,
            "-" => Some(Vec::new()),
            _ => Some(hex_field(field)),
        }
    }

    for fields in cases("optsize") {
        let input = encoded_field(fields[0]);
        let expected_ret: i32 = fields[1].parse().unwrap();
        let expected = [fields[2].parse().unwrap(), fields[3].parse().unwrap()];
        match opt::set_string_image_size(input.as_deref()) {
            Ok(value) => {
                assert_eq!(expected_ret, 0, "{input:?}: return value");
                assert_eq!(value, expected, "{input:?}");
            }
            Err(error) => {
                assert_eq!(error, expected_ret, "{input:?}: return value");
                assert!(expected_ret < 0, "{input:?}: expected success");
            }
        }
    }

    for fields in cases("optrate") {
        let input = hex_field(fields[0]);
        let expected_ret: i32 = fields[1].parse().unwrap();
        let expected = rational::make_q(fields[2].parse().unwrap(), fields[3].parse().unwrap());
        match opt::set_video_rate(&input, 0.0, i32::MAX as f64) {
            Ok(value) => {
                assert_eq!(expected_ret, 0, "{input:?}: return value");
                assert_eq!(value, expected, "{input:?}");
            }
            Err(error) => {
                assert_eq!(error, expected_ret, "{input:?}: return value");
                assert!(expected_ret < 0, "{input:?}: expected success");
            }
        }
    }

    for fields in cases("optcolor") {
        let input = encoded_field(fields[0]);
        let expected_ret: i32 = fields[1].parse().unwrap();
        match opt::set_string_color(input.as_deref()) {
            Ok(value) => {
                assert_eq!(expected_ret, 0, "{input:?}: return value");
                if input.is_none() {
                    assert_eq!(value, None, "null value");
                } else {
                    let value = value.expect("parsed color");
                    assert_eq!(
                        format!(
                            "{:02x}{:02x}{:02x}{:02x}",
                            value[0], value[1], value[2], value[3]
                        ),
                        fields[2],
                        "{input:?}"
                    );
                }
            }
            Err(error) => {
                assert_eq!(error, expected_ret, "{input:?}: return value");
                assert!(expected_ret < 0, "{input:?}: expected success");
            }
        }
    }
}

#[test]
fn opt_bool_setter_matches_the_compiled_original() {
    for fields in cases("optbool") {
        let name = hex_field(fields[0]);
        let input = nullable_field(fields[1]);
        let expected_ret: i32 = fields[2].parse().unwrap();
        let expected: i32 = fields[3].parse().unwrap();
        let (min, max) = match name.as_slice() {
            b"bool" => (-1.0, 1.0),
            b"bool_wide" => (f64::from(i32::MIN), f64::from(i32::MAX)),
            _ => panic!("unknown boolean option {name:?}"),
        };
        match opt::set_string_bool(input.as_deref(), min, max) {
            Ok(Some(value)) => {
                assert_eq!(expected_ret, 0, "{input:?}: return value");
                assert_eq!(value, expected, "{input:?}");
            }
            Ok(None) => {
                assert_eq!(expected_ret, 0, "{input:?}: return value");
                assert_eq!(expected, 77, "{input:?}: null must leave the field");
            }
            Err(error) => {
                assert_eq!(error, expected_ret, "{input:?}: return value");
                assert_eq!(expected, 77, "{input:?}: failure must leave the field");
            }
        }
    }
}

#[test]
fn opt_string_and_binary_setters_match_the_compiled_original() {
    for fields in cases("optstr") {
        let input = nullable_field(fields[0]);
        let expected_ret: i32 = fields[1].parse().unwrap();
        let expected = nullable_field(fields[2]);
        assert_eq!(expected_ret, 0, "{input:?}: return value");
        assert_eq!(opt::set_string(input.as_deref()), expected, "{input:?}");
    }

    for fields in cases("optbin") {
        let input = nullable_field(fields[0]);
        let expected_ret: i32 = fields[1].parse().unwrap();
        let expected_len: usize = fields[2].parse().unwrap();
        // The driver prints `-` when the cleared destination has zero length.
        let expected = (fields[3] != "-").then(|| hex_field(fields[3]));
        // `opt_set_elem()` rejects null for every type except string, pixel and
        // sample format, image size, duration, color and boolean.
        let Some(input) = input else {
            assert_eq!(expected_ret, -22, "null must be rejected");
            assert_eq!(expected_len, 0, "null must leave the field");
            assert_eq!(expected, None, "null must leave the field");
            continue;
        };
        match opt::set_string_binary(Some(&input)) {
            Ok(value) => {
                assert_eq!(expected_ret, 0, "{input:?}: return value");
                assert_eq!(
                    value.as_ref().map_or(0, Vec::len),
                    expected_len,
                    "{input:?}: length"
                );
                assert_eq!(value, expected, "{input:?}");
            }
            Err(error) => {
                assert_eq!(error, expected_ret, "{input:?}: return value");
                assert_eq!(expected_len, 0, "{input:?}: failure must clear");
                assert_eq!(expected, None, "{input:?}: failure must clear");
            }
        }
    }
}

/// The option table `opt_number_records()` uses, by name.
fn number_option(name: &[u8]) -> opt::NumberOption<'static> {
    use opt::{NumberOption, NumberType};
    match name {
        b"int" => NumberOption {
            kind: NumberType::Int,
            default: 7.0,
            min: -100.0,
            max: 100.0,
            constants: &[],
        },
        b"num" => NumberOption {
            kind: NumberType::Int,
            default: 0.0,
            min: 0.0,
            max: 100.0,
            constants: &[("one", 1), ("two", 2)],
        },
        b"uint" => NumberOption {
            kind: NumberType::UInt,
            default: 7.0,
            min: 0.0,
            max: u32::MAX as f64,
            constants: &[],
        },
        b"int64" => NumberOption {
            kind: NumberType::Int64,
            default: 7.0,
            min: i64::MIN as f64,
            max: i64::MAX as f64,
            constants: &[],
        },
        b"uint64" => NumberOption {
            kind: NumberType::UInt64,
            default: 7.0,
            min: 0.0,
            max: u64::MAX as f64,
            constants: &[],
        },
        b"float" => NumberOption {
            kind: NumberType::Float,
            default: 1.5,
            min: -10.0,
            max: 10.0,
            constants: &[],
        },
        b"double" => NumberOption {
            kind: NumberType::Double,
            default: 1.5,
            min: -10.0,
            max: 10.0,
            constants: &[],
        },
        b"rational" => NumberOption {
            kind: NumberType::Rational,
            default: 1.0 / 3.0,
            min: -100.0,
            max: 100.0,
            constants: &[],
        },
        other => panic!(
            "unknown numeric option {:?}",
            String::from_utf8_lossy(other)
        ),
    }
}

/// A numeric value as a tag and bits, so NaN and negative zero compare.
fn number_bits(value: opt::NumberValue) -> (u8, u64) {
    match value {
        opt::NumberValue::Int(value) => (0, u64::from(value as u32)),
        opt::NumberValue::UInt(value) => (1, u64::from(value)),
        opt::NumberValue::Int64(value) => (2, value as u64),
        opt::NumberValue::UInt64(value) => (3, value),
        opt::NumberValue::Float(value) => (4, u64::from(value.to_bits())),
        opt::NumberValue::Double(value) => (5, value.to_bits()),
        opt::NumberValue::Rational(value) => (
            6,
            (u64::from(value.num as u32) << 32) | u64::from(value.den as u32),
        ),
    }
}

#[test]
fn opt_numeric_setters_match_the_compiled_original() {
    for fields in cases("optnum") {
        let name = hex_field(fields[0]);
        let input = nullable_field(fields[1]);
        let expected_ret: i32 = fields[2].parse().unwrap();
        let option = number_option(&name);

        let Some(input) = input else {
            assert_eq!(expected_ret, -22, "{name:?}: null must be rejected");
            assert_eq!(fields[3], "888", "{name:?}: null must leave the field");
            continue;
        };

        match opt::set_string_number(&option, &input) {
            Ok(value) => {
                assert_eq!(expected_ret, 0, "{name:?} {input:?}: return value");
                let expected = match option.kind {
                    opt::NumberType::Int => opt::NumberValue::Int(fields[3].parse().unwrap()),
                    opt::NumberType::UInt => opt::NumberValue::UInt(fields[3].parse().unwrap()),
                    opt::NumberType::Int64 => opt::NumberValue::Int64(fields[3].parse().unwrap()),
                    opt::NumberType::UInt64 => opt::NumberValue::UInt64(fields[3].parse().unwrap()),
                    opt::NumberType::Float => opt::NumberValue::Float(f32::from_bits(
                        u32::from_str_radix(fields[3], 16).unwrap(),
                    )),
                    opt::NumberType::Double => opt::NumberValue::Double(f64::from_bits(
                        u64::from_str_radix(fields[3], 16).unwrap(),
                    )),
                    opt::NumberType::Rational => opt::NumberValue::Rational(rational::make_q(
                        fields[3].parse().unwrap(),
                        fields[4].parse().unwrap(),
                    )),
                };
                assert_eq!(
                    number_bits(value),
                    number_bits(expected),
                    "{name:?} {input:?}"
                );
            }
            Err(error) => {
                assert_eq!(error, expected_ret, "{name:?} {input:?}: return value");
                let sentinel = match option.kind {
                    opt::NumberType::Float => fields[3] == "3fe00000",
                    opt::NumberType::Double => fields[3] == "4006000000000000",
                    opt::NumberType::Rational => fields[3] == "3" && fields[4] == "4",
                    _ => fields[3] == "888",
                };
                assert!(sentinel, "{name:?} {input:?}: failure must leave the field");
            }
        }
    }
}

#[test]
fn parseutils_matches_the_compiled_original() {
    fn encoded_field(field: &str) -> Vec<u8> {
        if field == "-" {
            Vec::new()
        } else {
            hex_field(field)
        }
    }

    for fields in cases("ratio") {
        let input = encoded_field(fields[0]);
        let max: i32 = fields[1].parse().unwrap();
        let expected_ret: i32 = fields[2].parse().unwrap();
        let expected = rational::make_q(fields[3].parse().unwrap(), fields[4].parse().unwrap());
        match parseutils::av_parse_ratio(&input, max) {
            Ok(value) => {
                assert_eq!(expected_ret, 0, "{input:?}: return value");
                assert_eq!(value, expected, "{input:?}");
            }
            Err(error) => {
                assert_eq!(error, expected_ret, "{input:?}: return value");
                assert!(expected_ret < 0, "{input:?}: expected success");
            }
        }
    }

    for fields in cases("vsize") {
        let input = encoded_field(fields[0]);
        let expected_ret: i32 = fields[1].parse().unwrap();
        let expected = (fields[2].parse().unwrap(), fields[3].parse().unwrap());
        match parseutils::av_parse_video_size(&input) {
            Ok(value) => {
                assert_eq!(expected_ret, 0, "{input:?}: return value");
                assert_eq!(value, expected, "{input:?}");
            }
            Err(error) => {
                assert_eq!(error, expected_ret, "{input:?}: return value");
                assert!(expected_ret < 0, "{input:?}: expected success");
            }
        }
    }

    for fields in cases("vrate") {
        let input = encoded_field(fields[0]);
        let expected_ret: i32 = fields[1].parse().unwrap();
        let expected = rational::make_q(fields[2].parse().unwrap(), fields[3].parse().unwrap());
        match parseutils::av_parse_video_rate(&input) {
            Ok(value) => {
                assert_eq!(expected_ret, 0, "{input:?}: return value");
                assert_eq!(value, expected, "{input:?}");
            }
            Err(error) => {
                assert_eq!(error, expected_ret, "{input:?}: return value");
                assert!(expected_ret < 0, "{input:?}: expected success");
            }
        }
    }

    for fields in cases("color") {
        let input = encoded_field(fields[0]);
        let slen: i32 = fields[1].parse().unwrap();
        let expected_ret: i32 = fields[2].parse().unwrap();
        match parseutils::av_parse_color(&input, slen) {
            Ok(value) => {
                assert_eq!(expected_ret, 0, "{input:?}: return value");
                assert_eq!(
                    format!(
                        "{:02x}{:02x}{:02x}{:02x}",
                        value[0], value[1], value[2], value[3]
                    ),
                    fields[3],
                    "{input:?}"
                );
            }
            Err(error) => {
                assert_eq!(error, expected_ret, "{input:?}: return value");
                assert!(expected_ret < 0, "{input:?}: expected success");
            }
        }
    }

    for fields in cases("colorname") {
        let index: i32 = fields[0].parse().unwrap();
        match parseutils::av_get_known_color_name(index) {
            Some((name, rgb)) => {
                assert_eq!(name.as_bytes(), hex_field(fields[1]), "{index}");
                assert_eq!(
                    format!("{:02x}{:02x}{:02x}", rgb[0], rgb[1], rgb[2]),
                    fields[2],
                    "{index}"
                );
            }
            None => assert_eq!(fields[1], "-", "{index}"),
        }
    }
}

#[test]
fn bprint_grow_matches_the_compiled_original() {
    for fields in cases("bprint_grow") {
        let first: u32 = fields[0].parse().unwrap();
        let second: u32 = fields[1].parse().unwrap();
        let size: u32 = fields[2].parse().unwrap();
        let complete = fields[3] == "1";

        let mut buf = bprint::av_bprint_init(0, bprint::AV_BPRINT_SIZE_COUNT_ONLY);
        bprint::av_bprint_chars(&mut buf, b'x', 0xFFFF_FFF0);
        assert_eq!(buf.len(), first);
        bprint::av_bprint_chars(&mut buf, b'x', 0x20);
        assert_eq!(
            (buf.len(), buf.size(), buf.is_complete()),
            (second, size, complete)
        );
    }
}

#[test]
fn opt_dictionary_setter_matches_the_compiled_original() {
    for fields in cases("optdict") {
        let input = nullable_field(fields[0]);
        let expected_ret: i32 = fields[1].parse().unwrap();
        let expected_count: usize = fields[2].parse().unwrap();
        let expected: Vec<dict::AVDictionaryEntry> = fields[3..]
            .chunks(2)
            .map(|pair| dict::AVDictionaryEntry {
                key: hex_field(pair[0]),
                value: hex_field(pair[1]),
            })
            .collect();
        assert_eq!(expected.len(), expected_count, "{input:?}: record count");

        let Some(input) = input else {
            assert_eq!(expected_ret, -22, "null must be rejected");
            assert_eq!(expected_count, 0, "null must leave the dictionary empty");
            continue;
        };
        match opt::set_string_dict(Some(&input)) {
            Ok(value) => {
                assert_eq!(expected_ret, 0, "{input:?}: return value");
                assert_eq!(value.count() as usize, expected_count, "{input:?}: count");
                assert_eq!(value.entries(), expected.as_slice(), "{input:?}: entries");
            }
            Err(error) => {
                assert_eq!(error, expected_ret, "{input:?}: return value");
                assert_eq!(
                    expected_count, 0,
                    "{input:?}: failure must discard the parsed entries"
                );
            }
        }
    }
}

#[test]
fn opt_format_setters_match_the_compiled_original() {
    for fields in cases("optfmt") {
        let name = hex_field(fields[0]);
        let input = nullable_field(fields[1]);
        let expected_ret: i32 = fields[2].parse().unwrap();
        let (min, max, pixel) = match name.as_slice() {
            b"pix_fmt" => (-1.0, f64::from(pixfmt::AV_PIX_FMT_NB - 1), true),
            b"pix_fmt_0" => (0.0, 0.0, true),
            b"pix_fmt_tight" => (
                f64::from(pixfmt::AV_PIX_FMT_RGB24),
                f64::from(pixfmt::AV_PIX_FMT_BGR24),
                true,
            ),
            b"sample_fmt" => (-1.0, f64::from(samplefmt::AV_SAMPLE_FMT_NB - 1), false),
            b"sample_fmt_0" => (0.0, 0.0, false),
            b"sample_fmt_tight" => (
                f64::from(samplefmt::AV_SAMPLE_FMT_U8),
                f64::from(samplefmt::AV_SAMPLE_FMT_S16),
                false,
            ),
            other => panic!("unknown format option {:?}", String::from_utf8_lossy(other)),
        };
        let expected: i32 = fields[if pixel { 3 } else { 4 }].parse().unwrap();
        let untouched: i32 = fields[if pixel { 4 } else { 3 }].parse().unwrap();
        assert_eq!(untouched, 777, "{name:?}: only the selected field changes");

        let result = if pixel {
            opt::set_string_pixel_fmt(input.as_deref(), min, max)
        } else {
            opt::set_string_sample_fmt(input.as_deref(), min, max)
        };
        match result {
            Ok(value) => {
                assert_eq!(expected_ret, 0, "{name:?} {input:?}: return value");
                assert_eq!(value, expected, "{name:?} {input:?}");
            }
            Err(error) => {
                assert_eq!(error, expected_ret, "{name:?} {input:?}: return value");
                assert_eq!(
                    expected, 777,
                    "{name:?} {input:?}: failure must leave the field"
                );
            }
        }
    }
}

#[test]
fn samplefmt_matches_the_compiled_original() {
    for fields in cases("sfmtid") {
        let expected: i32 = fields[1].parse().unwrap();
        let actual = match fields[0] {
            "NONE" => samplefmt::AV_SAMPLE_FMT_NONE,
            "U8" => samplefmt::AV_SAMPLE_FMT_U8,
            "S16" => samplefmt::AV_SAMPLE_FMT_S16,
            "S32" => samplefmt::AV_SAMPLE_FMT_S32,
            "FLT" => samplefmt::AV_SAMPLE_FMT_FLT,
            "DBL" => samplefmt::AV_SAMPLE_FMT_DBL,
            "U8P" => samplefmt::AV_SAMPLE_FMT_U8P,
            "S16P" => samplefmt::AV_SAMPLE_FMT_S16P,
            "S32P" => samplefmt::AV_SAMPLE_FMT_S32P,
            "FLTP" => samplefmt::AV_SAMPLE_FMT_FLTP,
            "DBLP" => samplefmt::AV_SAMPLE_FMT_DBLP,
            "S64" => samplefmt::AV_SAMPLE_FMT_S64,
            "S64P" => samplefmt::AV_SAMPLE_FMT_S64P,
            "DSD" => samplefmt::AV_SAMPLE_FMT_DSD,
            "NB" => samplefmt::AV_SAMPLE_FMT_NB,
            other => panic!("unknown sample format constant {other}"),
        };
        assert_eq!(actual, expected, "{}", fields[0]);
    }

    for fields in cases("sfmt") {
        let fmt: i32 = fields[0].parse().unwrap();
        let expected_name = nullable_field(fields[1]);
        assert_eq!(
            samplefmt::av_get_sample_fmt_name(fmt).map(str::as_bytes),
            expected_name.as_deref(),
            "name of {fmt}"
        );
        let expected: Vec<i32> = fields[2..7]
            .iter()
            .map(|field| field.parse().unwrap())
            .collect();
        assert_eq!(
            vec![
                samplefmt::av_get_bytes_per_sample(fmt),
                samplefmt::av_sample_fmt_is_planar(fmt),
                samplefmt::av_get_packed_sample_fmt(fmt),
                samplefmt::av_get_planar_sample_fmt(fmt),
                samplefmt::av_get_alt_sample_fmt(fmt, 1),
            ],
            expected,
            "metadata of {fmt}"
        );
    }

    for fields in cases("sfmtname") {
        let name = hex_field(fields[0]);
        let expected: i32 = fields[1].parse().unwrap();
        assert_eq!(samplefmt::av_get_sample_fmt(&name), expected, "{name:?}");
    }

    for fields in cases("sfmtstr") {
        let fmt: i32 = fields[0].parse().unwrap();
        let size: usize = fields[1].parse().unwrap();
        assert_eq!(fields[2], "1", "the original always returns buf");
        let mut buf = [0xAAu8; 16];
        let _ = samplefmt::av_get_sample_fmt_string(&mut buf[..size], fmt);
        assert_eq!(hex_encode(&buf), fields[3], "{fmt} with size {size}");
    }

    for fields in cases("sfmtbuf") {
        let channels: i32 = fields[0].parse().unwrap();
        let samples: i32 = fields[1].parse().unwrap();
        let fmt: i32 = fields[2].parse().unwrap();
        let align: i32 = fields[3].parse().unwrap();
        let expected_ret: i32 = fields[4].parse().unwrap();
        let null_linesize = fields[5] == "1";
        let expected_linesize: i32 = fields[6].parse().unwrap();
        let mut linesize = -1;
        let ret = samplefmt::av_samples_get_buffer_size(
            if null_linesize {
                None
            } else {
                Some(&mut linesize)
            },
            channels,
            samples,
            fmt,
            align,
        );
        assert_eq!(
            ret, expected_ret,
            "{channels} channels, {samples} samples, format {fmt}, align {align}"
        );
        assert_eq!(
            linesize, expected_linesize,
            "{channels} channels, {samples} samples, format {fmt}, align {align}"
        );
    }

    for fields in cases("sfmtfill") {
        let channels: i32 = fields[0].parse().unwrap();
        let samples: i32 = fields[1].parse().unwrap();
        let fmt: i32 = fields[2].parse().unwrap();
        let align: i32 = fields[3].parse().unwrap();
        let null_buf = fields[4] == "1";
        let expected_ret: i32 = fields[5].parse().unwrap();
        let expected_linesize: i32 = fields[6].parse().unwrap();
        let mut data = [0xAAu8; 4096];
        let base = data.as_ptr() as usize;
        let result = if null_buf {
            samplefmt::av_samples_fill_arrays(None, channels, samples, fmt, align)
        } else {
            samplefmt::av_samples_fill_arrays(Some(&mut data), channels, samples, fmt, align)
        };
        match result {
            Ok(arrays) => {
                assert_eq!(arrays.size(), expected_ret);
                assert_eq!(arrays.linesize(), expected_linesize);
                if null_buf {
                    assert!(arrays.planes().is_empty());
                    assert_eq!(fields[7], "-1");
                    assert_eq!(fields.len(), 8);
                } else {
                    assert_eq!(fields.len(), 7 + arrays.planes().len());
                    for (index, plane) in arrays.planes().iter().enumerate() {
                        let offset = (plane.as_ptr() as usize - base) as i32;
                        assert_eq!(fields[7 + index].parse::<i32>(), Ok(offset));
                        assert!(plane.iter().all(|&byte| byte == 0xAA));
                    }
                }
            }
            Err(error) => {
                assert_eq!(error, expected_ret);
                assert_eq!(expected_linesize, -1);
                assert_eq!(fields.len(), 7);
            }
        }
    }

    for (tag, array_alloc) in [("sfmtalloc", false), ("sfmtallocarr", true)] {
        for fields in cases(tag) {
            let channels: i32 = fields[0].parse().unwrap();
            let samples: i32 = fields[1].parse().unwrap();
            let fmt: i32 = fields[2].parse().unwrap();
            let align: i32 = fields[3].parse().unwrap();
            let expected_ret: i32 = fields[4].parse().unwrap();
            let expected_linesize: i32 = fields[5].parse().unwrap();
            let result = if array_alloc {
                samplefmt::av_samples_alloc_array_and_samples(channels, samples, fmt, align)
            } else {
                samplefmt::av_samples_alloc(channels, samples, fmt, align)
            };
            match result {
                Ok(buffer) => {
                    assert_eq!(buffer.data().len() as i32, expected_ret);
                    assert_eq!(buffer.linesize(), expected_linesize);
                    let plane_count: usize = fields[6].parse().unwrap();
                    assert_eq!(buffer.planes().len(), plane_count);
                    assert_eq!(fields.len(), 7 + plane_count * 2);
                    let planar = samplefmt::av_sample_fmt_is_planar(fmt) != 0;
                    let block_align =
                        samplefmt::av_get_bytes_per_sample(fmt) * if planar { 1 } else { channels };
                    let data_size = (samples * block_align) as usize;
                    let base = buffer.data().as_ptr() as usize;
                    for (index, plane) in buffer.planes().iter().enumerate() {
                        let offset = (plane.as_ptr() as usize - base) as i32;
                        assert_eq!(fields[7 + index * 2].parse::<i32>(), Ok(offset));
                        assert_eq!(hex_encode(&plane[..data_size]), fields[8 + index * 2]);
                    }
                }
                Err(error) => {
                    assert_eq!(error, expected_ret);
                    assert_eq!(expected_linesize, -1);
                    assert_eq!(fields[6], "0");
                    assert_eq!(fields.len(), 7);
                }
            }
        }
    }

    let fields = &cases("sfmtcopy")[0];
    let mut src = samplefmt::av_samples_alloc(2, 8, samplefmt::AV_SAMPLE_FMT_S16P, 1).unwrap();
    for (channel, plane) in src.planes_mut().iter_mut().enumerate() {
        for (index, byte) in plane.iter_mut().enumerate() {
            *byte = (channel * 16 + index) as u8;
        }
    }
    let mut dst = samplefmt::av_samples_alloc(2, 8, samplefmt::AV_SAMPLE_FMT_S16P, 1).unwrap();
    assert_eq!(samplefmt::av_samples_copy(&mut dst, &src, 2, 3, 4), Ok(()));
    assert_eq!(fields[0], "0");
    assert_eq!(fields[1].parse::<i32>(), Ok(dst.linesize()));
    assert_eq!(hex_encode(dst.planes()[0]), fields[2]);
    assert_eq!(hex_encode(dst.planes()[1]), fields[3]);

    for fields in cases("sfmtsilence") {
        let fmt: i32 = fields[0].parse().unwrap();
        let offset: i32 = fields[1].parse().unwrap();
        let samples: i32 = fields[2].parse().unwrap();
        let expected_ret: i32 = fields[3].parse().unwrap();
        let expected_linesize: i32 = fields[4].parse().unwrap();
        let mut buffer = samplefmt::av_samples_alloc(2, 6, fmt, 1).unwrap();
        buffer.data_mut().fill(0x11);
        assert_eq!(
            samplefmt::av_samples_set_silence(&mut buffer, offset, samples),
            Ok(())
        );
        assert_eq!(expected_ret, 0);
        assert_eq!(buffer.linesize(), expected_linesize);
        let plane_count = fields.len() - 5;
        assert_eq!(buffer.planes().len(), plane_count);
        for (index, plane) in buffer.planes().iter().enumerate() {
            assert_eq!(hex_encode(plane), fields[5 + index]);
        }
    }
}

#[test]
fn pixdesc_matches_the_compiled_original() {
    for fields in cases("pixlookup") {
        let name = hex_field(fields[0]);
        let expected: i32 = fields[1].parse().unwrap();
        assert_eq!(pixdesc::av_get_pix_fmt(&name), expected, "{name:?}");
    }

    for fields in cases("pixdesc") {
        let id: i32 = fields[0].parse().unwrap();
        let expected_name = String::from_utf8(hex_field(fields[1])).unwrap();
        let desc = pixdesc::av_pix_fmt_desc_get(id).expect("descriptor in range");
        assert_eq!(desc.name, expected_name, "name of {id}");
        assert_eq!(pixdesc::av_get_pix_fmt_name(id), Some(desc.name));
        assert_eq!(
            i32::from(desc.nb_components),
            fields[2].parse::<i32>().unwrap(),
            "components of {id}"
        );
        assert_eq!(
            i32::from(desc.log2_chroma_w),
            fields[3].parse::<i32>().unwrap(),
            "chroma width of {id}"
        );
        assert_eq!(
            i32::from(desc.log2_chroma_h),
            fields[4].parse::<i32>().unwrap(),
            "chroma height of {id}"
        );
        assert_eq!(
            desc.flags,
            fields[5].parse::<i32>().unwrap(),
            "flags of {id}"
        );
        for (component, comp) in desc.comp.iter().enumerate() {
            let comp = *comp;
            let base = 6 + component * 5;
            assert_eq!(
                comp.plane,
                fields[base].parse::<i32>().unwrap(),
                "plane of component {component} of {id}"
            );
            assert_eq!(
                comp.step,
                fields[base + 1].parse::<i32>().unwrap(),
                "step of component {component} of {id}"
            );
            assert_eq!(
                comp.offset,
                fields[base + 2].parse::<i32>().unwrap(),
                "offset of component {component} of {id}"
            );
            assert_eq!(
                comp.shift,
                fields[base + 3].parse::<i32>().unwrap(),
                "shift of component {component} of {id}"
            );
            assert_eq!(
                comp.depth,
                fields[base + 4].parse::<i32>().unwrap(),
                "depth of component {component} of {id}"
            );
        }
        assert_eq!(
            desc.alias.map(str::as_bytes),
            nullable_field(fields[26]).as_deref(),
            "alias of {id}"
        );
        assert_eq!(
            pixdesc::av_get_bits_per_pixel(desc),
            fields[27].parse::<i32>().unwrap(),
            "bits per pixel of {id}"
        );
        assert_eq!(
            pixdesc::av_get_padded_bits_per_pixel(desc),
            fields[28].parse::<i32>().unwrap(),
            "padded bits per pixel of {id}"
        );
        assert_eq!(
            pixdesc::av_pix_fmt_count_planes(id),
            Ok(fields[29].parse::<i32>().unwrap()),
            "planes of {id}"
        );
        let chroma_ret: i32 = fields[30].parse().unwrap();
        let h_shift: i32 = fields[31].parse().unwrap();
        let v_shift: i32 = fields[32].parse().unwrap();
        match pixdesc::av_pix_fmt_get_chroma_sub_sample(id) {
            Ok(value) => {
                assert_eq!(chroma_ret, 0, "chroma return of {id}");
                assert_eq!(value, (h_shift, v_shift), "chroma of {id}");
            }
            Err(error) => {
                assert_eq!(error, chroma_ret, "chroma return of {id}");
                assert!(chroma_ret < 0, "chroma of {id}");
            }
        }
        assert_eq!(
            pixdesc::av_pix_fmt_swap_endianness(id),
            fields[33].parse::<i32>().unwrap(),
            "endianness swap of {id}"
        );
        assert_eq!(
            pixdesc::av_pix_fmt_desc_get_id(desc),
            fields[34].parse::<i32>().unwrap(),
            "descriptor id of {id}"
        );
    }

    for fields in cases("pixget") {
        let id: i32 = fields[0].parse().unwrap();
        assert_eq!(
            pixdesc::av_pix_fmt_desc_get(id).is_some(),
            fields[1] == "1",
            "descriptor {id}"
        );
    }

    let expected_next: Vec<String> = cases("pixnext")
        .into_iter()
        .map(|fields| String::from_utf8(hex_field(fields[1])).unwrap())
        .collect();
    let expected_end: usize = cases("pixnextend")[0][0].parse().unwrap();
    assert_eq!(expected_next.len(), expected_end);

    let mut descriptor = None;
    let mut actual_next = Vec::new();
    while let Some(current) = pixdesc::av_pix_fmt_desc_next(descriptor) {
        actual_next.push(current.name.to_owned());
        descriptor = Some(current);
    }
    assert_eq!(actual_next, expected_next);
}

fn reference_image_line_storage() -> Vec<Vec<u8>> {
    (0..4)
        .map(|plane| {
            (0..1024)
                .map(|index| (7 + plane * 61 + index * 13 + (index / 64) * 29) as u8)
                .collect()
        })
        .collect()
}

#[test]
fn pixdesc_color_and_image_line_match_the_compiled_original() {
    fn text(field: &str) -> Option<String> {
        nullable_field(field).map(|bytes| String::from_utf8(bytes).unwrap())
    }

    fn check_result(actual: Result<i32, i32>, expected: i32, what: &str) {
        match actual {
            Ok(value) => assert_eq!(value, expected, "{what}"),
            Err(error) => assert_eq!(error, expected, "{what}"),
        }
    }

    for fields in cases("colrange") {
        let value: i32 = fields[0].parse().unwrap();
        assert_eq!(
            pixdesc::av_color_range_name(value).map(str::to_owned),
            text(fields[1]),
            "range name {value}"
        );
    }
    for fields in cases("colpri") {
        let value: i32 = fields[0].parse().unwrap();
        assert_eq!(
            pixdesc::av_color_primaries_name(value).map(str::to_owned),
            text(fields[1]),
            "primaries name {value}"
        );
    }
    for fields in cases("coltrc") {
        let value: i32 = fields[0].parse().unwrap();
        assert_eq!(
            pixdesc::av_color_transfer_name(value).map(str::to_owned),
            text(fields[1]),
            "transfer name {value}"
        );
    }
    for fields in cases("colspc") {
        let value: i32 = fields[0].parse().unwrap();
        assert_eq!(
            pixdesc::av_color_space_name(value).map(str::to_owned),
            text(fields[1]),
            "space name {value}"
        );
    }
    for fields in cases("colloc") {
        let value: i32 = fields[0].parse().unwrap();
        assert_eq!(
            pixdesc::av_chroma_location_name(value).map(str::to_owned),
            text(fields[1]),
            "location name {value}"
        );
    }
    for fields in cases("colalpha") {
        let value: i32 = fields[0].parse().unwrap();
        assert_eq!(
            pixdesc::av_alpha_mode_name(value).map(str::to_owned),
            text(fields[1]),
            "alpha name {value}"
        );
    }

    for fields in cases("colfromrange") {
        let name = hex_field(fields[0]);
        let expected: i32 = fields[1].parse().unwrap();
        check_result(
            pixdesc::av_color_range_from_name(&name),
            expected,
            &format!("range from {name:?}"),
        );
    }
    for fields in cases("colfrompri") {
        let name = hex_field(fields[0]);
        let expected: i32 = fields[1].parse().unwrap();
        check_result(
            pixdesc::av_color_primaries_from_name(&name),
            expected,
            &format!("primaries from {name:?}"),
        );
    }
    for fields in cases("colfromtrc") {
        let name = hex_field(fields[0]);
        let expected: i32 = fields[1].parse().unwrap();
        check_result(
            pixdesc::av_color_transfer_from_name(&name),
            expected,
            &format!("transfer from {name:?}"),
        );
    }
    for fields in cases("colfromspc") {
        let name = hex_field(fields[0]);
        let expected: i32 = fields[1].parse().unwrap();
        check_result(
            pixdesc::av_color_space_from_name(&name),
            expected,
            &format!("space from {name:?}"),
        );
    }
    for fields in cases("colfromloc") {
        let name = hex_field(fields[0]);
        let expected: i32 = fields[1].parse().unwrap();
        check_result(
            pixdesc::av_chroma_location_from_name(&name),
            expected,
            &format!("location from {name:?}"),
        );
    }
    for fields in cases("colfromalpha") {
        let name = hex_field(fields[0]);
        let expected: i32 = fields[1].parse().unwrap();
        check_result(
            pixdesc::av_alpha_mode_from_name(&name),
            expected,
            &format!("alpha from {name:?}"),
        );
    }

    for fields in cases("chromapos") {
        let value: i32 = fields[0].parse().unwrap();
        let expected_ret: i32 = fields[1].parse().unwrap();
        let expected_x: i32 = fields[2].parse().unwrap();
        let expected_y: i32 = fields[3].parse().unwrap();
        match pixdesc::av_chroma_location_enum_to_pos(value) {
            Ok((x, y)) => {
                assert_eq!(expected_ret, 0, "chroma position {value}");
                assert_eq!((x, y), (expected_x, expected_y), "chroma position {value}");
            }
            Err(error) => {
                assert_eq!(error, expected_ret, "chroma position {value}");
                assert_eq!((expected_x, expected_y), (-999, -999));
            }
        }
    }
    for fields in cases("chromaposrev") {
        let x: i32 = fields[0].parse().unwrap();
        let y: i32 = fields[1].parse().unwrap();
        assert_eq!(
            pixdesc::av_chroma_location_pos_to_enum(x, y),
            fields[2].parse::<i32>().unwrap(),
            "chroma position ({x}, {y})"
        );
    }

    for fields in cases("imgread") {
        let fmt: i32 = fields[0].parse().unwrap();
        let x: i32 = fields[1].parse().unwrap();
        let y: i32 = fields[2].parse().unwrap();
        let c: i32 = fields[3].parse().unwrap();
        let w: i32 = fields[4].parse().unwrap();
        let palette = fields[5] == "1";
        let desc = pixdesc::av_pix_fmt_desc_get(fmt).unwrap();
        let storage = reference_image_line_storage();
        let planes: Vec<&[u8]> = storage.iter().map(Vec::as_slice).collect();
        let mut values = vec![0u32; w as usize];
        pixdesc::av_read_image_line2(&mut values, &planes, &[64; 4], desc, x, y, c, w, palette)
            .unwrap_or_else(|error| panic!("read {}: {error}", desc.name));
        let expected: Vec<u32> = fields[7..]
            .iter()
            .map(|field| u32::from_str_radix(field, 16).unwrap())
            .collect();
        assert_eq!(values, expected, "read {} c{c}", desc.name);
    }

    for fields in cases("imgwrite") {
        let fmt: i32 = fields[0].parse().unwrap();
        let x: i32 = fields[1].parse().unwrap();
        let y: i32 = fields[2].parse().unwrap();
        let c: i32 = fields[3].parse().unwrap();
        let w: i32 = fields[4].parse().unwrap();
        let desc = pixdesc::av_pix_fmt_desc_get(fmt).unwrap();
        let values: Vec<u32> = fields[7..]
            .iter()
            .map(|field| u32::from_str_radix(field, 16).unwrap())
            .collect();
        assert_eq!(values.len(), w as usize);
        let mut storage = vec![vec![0u8; 1024]; 4];
        {
            let mut planes: Vec<&mut [u8]> = storage.iter_mut().map(Vec::as_mut_slice).collect();
            pixdesc::av_write_image_line2(&values, &mut planes, &[64; 4], desc, x, y, c, w)
                .unwrap_or_else(|error| panic!("write {}: {error}", desc.name));
        }
        let plane = desc.comp[c as usize].plane as usize;
        let row_start = y as usize * 64;
        assert_eq!(
            hex_encode(&storage[plane][row_start..row_start + 32]),
            fields[6],
            "bytes of {} c{c}",
            desc.name
        );
        let planes: Vec<&[u8]> = storage.iter().map(Vec::as_slice).collect();
        let mut actual = vec![0u32; w as usize];
        pixdesc::av_read_image_line2(&mut actual, &planes, &[64; 4], desc, x, y, c, w, false)
            .unwrap_or_else(|error| panic!("readback {}: {error}", desc.name));
        assert_eq!(actual, values, "write {} c{c}", desc.name);
    }
}

#[test]
fn pixdesc_loss_and_best_pix_fmt_match_the_compiled_original() {
    for fields in cases("pixloss") {
        let dst: i32 = fields[0].parse().unwrap();
        let src: i32 = fields[1].parse().unwrap();
        let has_alpha: i32 = fields[2].parse().unwrap();
        assert_eq!(
            pixdesc::av_get_pix_fmt_loss(dst, src, has_alpha),
            fields[3].parse::<i32>().unwrap(),
            "loss from {src} to {dst} with alpha {has_alpha}"
        );
    }

    for fields in cases("pixbest") {
        let dst1: i32 = fields[0].parse().unwrap();
        let dst2: i32 = fields[1].parse().unwrap();
        let src: i32 = fields[2].parse().unwrap();
        let has_alpha: i32 = fields[3].parse().unwrap();
        let initial_loss: i32 = fields[4].parse().unwrap();
        let mut loss = initial_loss;
        let best = pixdesc::av_find_best_pix_fmt_of_2(dst1, dst2, src, has_alpha, Some(&mut loss));
        assert_eq!(
            best,
            fields[5].parse::<i32>().unwrap(),
            "best of {dst1} and {dst2} for {src}"
        );
        assert_eq!(
            loss,
            fields[6].parse::<i32>().unwrap(),
            "loss of best of {dst1} and {dst2} for {src}"
        );
    }

    for fields in cases("pixbestnull") {
        let dst1: i32 = fields[0].parse().unwrap();
        let dst2: i32 = fields[1].parse().unwrap();
        let src: i32 = fields[2].parse().unwrap();
        let has_alpha: i32 = fields[3].parse().unwrap();
        assert_eq!(
            pixdesc::av_find_best_pix_fmt_of_2(dst1, dst2, src, has_alpha, None),
            fields[4].parse::<i32>().unwrap(),
            "best of {dst1} and {dst2} for {src} without a loss pointer"
        );
    }
}

#[test]
fn pixdesc_string_matches_the_compiled_original() {
    for fields in cases("pixstr") {
        let fmt: i32 = fields[0].parse().unwrap();
        let size: usize = fields[1].parse().unwrap();
        assert_eq!(fields[2], "1", "return pointer for format {fmt}");
        let expected = hex_field(fields[3]);
        let end = expected[..size]
            .iter()
            .position(|&byte| byte == 0)
            .unwrap_or(size);
        let mut buf = [0xAAu8; 64];
        {
            let returned = pixdesc::av_get_pix_fmt_string(&mut buf[..size], fmt);
            assert_eq!(returned, &expected[..end], "returned string for {fmt}");
        }
        assert_eq!(hex_encode(&buf), fields[3], "buffer for format {fmt}");
    }
}

fn layout_order(code: i32) -> channel_layout::AVChannelOrder {
    match code {
        0 => channel_layout::AVChannelOrder::Unspec,
        1 => channel_layout::AVChannelOrder::Native,
        2 => channel_layout::AVChannelOrder::Custom,
        3 => channel_layout::AVChannelOrder::Ambisonic,
        _ => panic!("unknown channel order {code}"),
    }
}

#[test]
fn channel_layouts_match_the_compiled_reference() {
    let standard = cases("chl_std");
    let standard_channels = cases("chl_std_chan");
    assert_eq!(standard.len(), channel_layout::STANDARD_LAYOUTS.len());

    let mut channel_index = 0;
    let mut layout_index = 0;
    for fields in &standard {
        let expected = channel_layout::AVChannelLayout::standard_next(&mut layout_index).unwrap();
        assert_eq!(fields[0].parse::<i32>().unwrap(), 1);
        assert_eq!(fields[1].parse::<i32>().unwrap(), expected.nb_channels);
        assert_eq!(fields[2].parse::<u64>().unwrap(), expected.mask);
        let layout = channel_layout::AVChannelLayout::from_mask(expected.mask).unwrap();
        assert_eq!(layout.describe().unwrap(), hex_field(fields[4]));
        assert!(layout.check());

        for index in 0..=expected.nb_channels {
            let channel = &standard_channels[channel_index];
            channel_index += 1;
            assert_eq!(channel[0].parse::<i32>().unwrap(), index);
            let id = layout.channel_from_index(index);
            assert_eq!(id, channel[1].parse::<i32>().unwrap());
            assert_eq!(
                channel_layout::channel_name(id),
                hex_field(channel[3]),
                "name of channel {index} in {}",
                expected.name
            );
            assert_eq!(
                channel_layout::channel_description(id),
                hex_field(channel[5]),
                "description of channel {index} in {}",
                expected.name
            );
            let expected_index = channel[6].parse::<i32>().unwrap();
            match layout.index_from_channel(id) {
                Ok(actual) => assert_eq!(actual, expected_index),
                Err(error) => assert_eq!(error, expected_index),
            }
        }
    }
    assert_eq!(channel_index, standard_channels.len());

    for fields in cases("chl_parse") {
        let input = hex_field(fields[0]);
        let expected_ret = fields[1].parse::<i32>().unwrap();
        match channel_layout::AVChannelLayout::from_string(&input) {
            Ok(layout) => {
                assert_eq!(expected_ret, 0, "parse {}", String::from_utf8_lossy(&input));
                assert_eq!(layout.order, layout_order(fields[2].parse().unwrap()));
                assert_eq!(layout.nb_channels, fields[3].parse::<i32>().unwrap());
                assert_eq!(layout.mask, fields[4].parse::<u64>().unwrap());
                let describe_ret = fields[5].parse::<i32>().unwrap();
                if describe_ret >= 0 {
                    assert_eq!(layout.describe().unwrap(), hex_field(fields[6]));
                }
                assert_eq!(
                    layout.check(),
                    fields[7] == "1",
                    "check {}",
                    String::from_utf8_lossy(&input)
                );
                let mut columns = 8;
                for index in 0..layout.nb_channels {
                    assert_eq!(
                        layout.channel_from_index(index),
                        fields[columns].parse::<i32>().unwrap(),
                        "channel {index} of {}",
                        String::from_utf8_lossy(&input)
                    );
                    assert_eq!(
                        channel_layout::channel_name(layout.channel_from_index(index)),
                        hex_field(fields[columns + 1]),
                        "name of channel {index} of {}",
                        String::from_utf8_lossy(&input)
                    );
                    let custom_name = layout.order == channel_layout::AVChannelOrder::Custom
                        && layout
                            .map
                            .get(index as usize)
                            .is_some_and(|channel| !channel.name_bytes().is_empty());
                    assert_eq!(custom_name, fields[columns + 2] == "1");
                    columns += 3;
                }
                assert_eq!(columns, fields.len());
            }
            Err(error) => assert_eq!(
                error,
                expected_ret,
                "parse {}",
                String::from_utf8_lossy(&input)
            ),
        }
    }

    for fields in cases("chl_cmp") {
        let a = channel_layout::AVChannelLayout::from_string(&hex_field(fields[0])).unwrap();
        let b = channel_layout::AVChannelLayout::from_string(&hex_field(fields[1])).unwrap();
        assert_eq!(fields[2].parse::<i32>().unwrap(), 0);
        assert_eq!(fields[3].parse::<i32>().unwrap(), 0);
        assert_eq!(a.compare(&b), fields[4].parse::<i32>().unwrap());
    }

    let layout = channel_layout::AVChannelLayout::from_string(b"5.1").unwrap();
    for fields in cases("chl_idx") {
        let channel = fields[0].parse::<i32>().unwrap();
        let expected = fields[1].parse::<i32>().unwrap();
        match layout.index_from_channel(channel) {
            Ok(actual) => assert_eq!(actual, expected),
            Err(error) => assert_eq!(error, expected),
        }
        assert_eq!(layout.channel_from_string(b"FL"), 0);
    }

    let subset = cases("chl_subset");
    assert_eq!(subset.len(), 1);
    assert_eq!(layout.subset(3), subset[0][1].parse::<u64>().unwrap());
    assert_eq!(
        layout.subset(u64::MAX),
        subset[0][2].parse::<u64>().unwrap()
    );
    assert_eq!(layout.subset(0), subset[0][3].parse::<u64>().unwrap());

    for fields in cases("chl_retype") {
        let mut layout =
            channel_layout::AVChannelLayout::from_string(&hex_field(fields[0])).unwrap();
        let order = layout_order(fields[1].parse().unwrap());
        let flags = fields[2].parse::<i32>().unwrap();
        let expected_ret = fields[3].parse::<i32>().unwrap();
        match layout.retype(order, flags) {
            Ok(actual) => {
                assert_eq!(actual, expected_ret);
                assert_eq!(layout.order, layout_order(fields[4].parse().unwrap()));
                assert_eq!(layout.nb_channels, fields[5].parse::<i32>().unwrap());
                assert_eq!(layout.mask, fields[6].parse::<u64>().unwrap());
                if fields[7].parse::<i32>().unwrap() >= 0 {
                    assert_eq!(layout.describe().unwrap(), hex_field(fields[8]));
                }
            }
            Err(error) => assert_eq!(error, expected_ret),
        }
    }
}

static PROBE_CHILD_OPTIONS: [opt::AVOption; 4] = [
    opt::AVOption {
        name: "ci",
        help: "child int",
        offset: 0,
        kind: opt::OptionType::Int,
        default: opt::OptionDefault::Int(5),
        min: -10.0,
        max: 10.0,
        flags: 0,
        unit: None,
    },
    opt::AVOption {
        name: "cf",
        help: "child flags",
        offset: 1,
        kind: opt::OptionType::Flags,
        default: opt::OptionDefault::Int(1),
        min: -1.0,
        max: u32::MAX as f64,
        flags: 0,
        unit: Some("child_flags"),
    },
    opt::AVOption {
        name: "ca",
        help: "child flag a",
        offset: 0,
        kind: opt::OptionType::Const,
        default: opt::OptionDefault::Int(1),
        min: 0.0,
        max: 0.0,
        flags: 0,
        unit: Some("child_flags"),
    },
    opt::AVOption {
        name: "cb",
        help: "child flag b",
        offset: 0,
        kind: opt::OptionType::Const,
        default: opt::OptionDefault::Int(4),
        min: 0.0,
        max: 0.0,
        flags: 0,
        unit: Some("child_flags"),
    },
];
static PROBE_CHILD_CLASS: opt::AVClass = opt::AVClass {
    class_name: "opt-probe-child",
    options: &PROBE_CHILD_OPTIONS,
    child_classes: &[],
    query_ranges: None,
};
static PROBE_CHILD_CLASSES: [&opt::AVClass; 1] = [&PROBE_CHILD_CLASS];
static PROBE_OPTIONS: [opt::AVOption; 10] = [
    opt::AVOption {
        name: "i",
        help: "int",
        offset: 0,
        kind: opt::OptionType::Int,
        default: opt::OptionDefault::Int(7),
        min: -10.0,
        max: 10.0,
        flags: opt::AV_OPT_FLAG_ENCODING_PARAM,
        unit: None,
    },
    opt::AVOption {
        name: "name",
        help: "string",
        offset: 1,
        kind: opt::OptionType::String,
        default: opt::OptionDefault::Bytes(Some(b"def")),
        min: 0.0,
        max: 0.0,
        flags: 0,
        unit: None,
    },
    opt::AVOption {
        name: "ch",
        help: "channel layout",
        offset: 2,
        kind: opt::OptionType::ChLayout,
        default: opt::OptionDefault::Bytes(Some(b"stereo")),
        min: 0.0,
        max: 0.0,
        flags: 0,
        unit: None,
    },
    opt::AVOption {
        name: "flag",
        help: "flags",
        offset: 3,
        kind: opt::OptionType::Flags,
        default: opt::OptionDefault::Int(1),
        min: -1.0,
        max: u32::MAX as f64,
        flags: 0,
        unit: Some("parent_flags"),
    },
    opt::AVOption {
        name: "ro",
        help: "read only",
        offset: 4,
        kind: opt::OptionType::Int,
        default: opt::OptionDefault::Int(3),
        min: i32::MIN as f64,
        max: i32::MAX as f64,
        flags: opt::AV_OPT_FLAG_READONLY,
        unit: None,
    },
    opt::AVOption {
        name: "dict",
        help: "dictionary",
        offset: 5,
        kind: opt::OptionType::Dict,
        default: opt::OptionDefault::Bytes(Some(b"a=1:b=2")),
        min: 0.0,
        max: 0.0,
        flags: 0,
        unit: None,
    },
    opt::AVOption {
        name: "b",
        help: "bool",
        offset: 6,
        kind: opt::OptionType::Bool,
        default: opt::OptionDefault::Int(-1),
        min: -1.0,
        max: 1.0,
        flags: 0,
        unit: None,
    },
    opt::AVOption {
        name: "size",
        help: "image size",
        offset: 7,
        kind: opt::OptionType::ImageSize,
        default: opt::OptionDefault::Bytes(Some(b"320x240")),
        min: 0.0,
        max: 0.0,
        flags: 0,
        unit: None,
    },
    opt::AVOption {
        name: "pa",
        help: "parent flag a",
        offset: 0,
        kind: opt::OptionType::Const,
        default: opt::OptionDefault::Int(1),
        min: 0.0,
        max: 0.0,
        flags: 0,
        unit: Some("parent_flags"),
    },
    opt::AVOption {
        name: "pb",
        help: "parent flag b",
        offset: 0,
        kind: opt::OptionType::Const,
        default: opt::OptionDefault::Int(4),
        min: 0.0,
        max: 0.0,
        flags: 0,
        unit: Some("parent_flags"),
    },
];
static PROBE_CLASS: opt::AVClass = opt::AVClass {
    class_name: "opt-probe",
    options: &PROBE_OPTIONS,
    child_classes: &PROBE_CHILD_CLASSES,
    query_ranges: None,
};

fn probe() -> opt::OptObject {
    let mut object = opt::OptObject::with_defaults(&PROBE_CLASS);
    object.add_child(opt::OptObject::with_defaults(&PROBE_CHILD_CLASS));
    object
}

static TYPED_OPTIONS: [opt::AVOption; 19] = [
    opt::AVOption {
        name: "i",
        help: "int",
        offset: 0,
        kind: opt::OptionType::Int,
        default: opt::OptionDefault::Int(7),
        min: -10.0,
        max: 10.0,
        flags: opt::AV_OPT_FLAG_ENCODING_PARAM,
        unit: None,
    },
    opt::AVOption {
        name: "u",
        help: "unsigned int",
        offset: 1,
        kind: opt::OptionType::UInt,
        default: opt::OptionDefault::Int(3),
        min: 0.0,
        max: 20.0,
        flags: opt::AV_OPT_FLAG_ENCODING_PARAM,
        unit: None,
    },
    opt::AVOption {
        name: "i64",
        help: "int64",
        offset: 2,
        kind: opt::OptionType::Int64,
        default: opt::OptionDefault::Int(5),
        min: -100.0,
        max: 100.0,
        flags: opt::AV_OPT_FLAG_ENCODING_PARAM,
        unit: None,
    },
    opt::AVOption {
        name: "u64",
        help: "uint64",
        offset: 3,
        kind: opt::OptionType::UInt64,
        default: opt::OptionDefault::Int(4),
        min: 0.0,
        max: 100.0,
        flags: opt::AV_OPT_FLAG_ENCODING_PARAM,
        unit: None,
    },
    opt::AVOption {
        name: "f",
        help: "float",
        offset: 4,
        kind: opt::OptionType::Float,
        default: opt::OptionDefault::Double(1.5),
        min: -10.0,
        max: 10.0,
        flags: opt::AV_OPT_FLAG_ENCODING_PARAM,
        unit: None,
    },
    opt::AVOption {
        name: "d",
        help: "double",
        offset: 5,
        kind: opt::OptionType::Double,
        default: opt::OptionDefault::Double(2.5),
        min: -10.0,
        max: 10.0,
        flags: opt::AV_OPT_FLAG_ENCODING_PARAM,
        unit: None,
    },
    opt::AVOption {
        name: "q",
        help: "rational",
        offset: 6,
        kind: opt::OptionType::Rational,
        default: opt::OptionDefault::Double(0.5),
        min: -10.0,
        max: 10.0,
        flags: opt::AV_OPT_FLAG_ENCODING_PARAM,
        unit: None,
    },
    opt::AVOption {
        name: "flag",
        help: "flags",
        offset: 7,
        kind: opt::OptionType::Flags,
        default: opt::OptionDefault::Int(1),
        min: -1.0,
        max: u32::MAX as f64,
        flags: opt::AV_OPT_FLAG_ENCODING_PARAM,
        unit: Some("typed_flags"),
    },
    opt::AVOption {
        name: "fa",
        help: "flag a",
        offset: 0,
        kind: opt::OptionType::Const,
        default: opt::OptionDefault::Int(1),
        min: 0.0,
        max: 0.0,
        flags: opt::AV_OPT_FLAG_ENCODING_PARAM,
        unit: Some("typed_flags"),
    },
    opt::AVOption {
        name: "fb",
        help: "flag b",
        offset: 0,
        kind: opt::OptionType::Const,
        default: opt::OptionDefault::Int(4),
        min: 0.0,
        max: 0.0,
        flags: opt::AV_OPT_FLAG_ENCODING_PARAM,
        unit: Some("typed_flags"),
    },
    opt::AVOption {
        name: "b",
        help: "bool",
        offset: 8,
        kind: opt::OptionType::Bool,
        default: opt::OptionDefault::Int(-1),
        min: -1.0,
        max: 1.0,
        flags: opt::AV_OPT_FLAG_ENCODING_PARAM,
        unit: None,
    },
    opt::AVOption {
        name: "dur",
        help: "duration",
        offset: 9,
        kind: opt::OptionType::Duration,
        default: opt::OptionDefault::Int(500_000),
        min: 0.0,
        max: 10_000_000.0,
        flags: opt::AV_OPT_FLAG_ENCODING_PARAM,
        unit: None,
    },
    opt::AVOption {
        name: "pix",
        help: "pixel format",
        offset: 10,
        kind: opt::OptionType::PixelFmt,
        default: opt::OptionDefault::Int(0),
        min: -1.0,
        max: 300.0,
        flags: opt::AV_OPT_FLAG_ENCODING_PARAM,
        unit: None,
    },
    opt::AVOption {
        name: "smp",
        help: "sample format",
        offset: 11,
        kind: opt::OptionType::SampleFmt,
        default: opt::OptionDefault::Int(1),
        min: -1.0,
        max: 20.0,
        flags: opt::AV_OPT_FLAG_ENCODING_PARAM,
        unit: None,
    },
    opt::AVOption {
        name: "vr",
        help: "video rate",
        offset: 12,
        kind: opt::OptionType::VideoRate,
        default: opt::OptionDefault::Bytes(Some(b"25")),
        min: 0.0,
        max: 1000.0,
        flags: opt::AV_OPT_FLAG_ENCODING_PARAM,
        unit: None,
    },
    opt::AVOption {
        name: "size",
        help: "image size",
        offset: 13,
        kind: opt::OptionType::ImageSize,
        default: opt::OptionDefault::Bytes(Some(b"320x240")),
        min: 0.0,
        max: 0.0,
        flags: opt::AV_OPT_FLAG_ENCODING_PARAM,
        unit: None,
    },
    opt::AVOption {
        name: "bin",
        help: "binary",
        offset: 14,
        kind: opt::OptionType::Binary,
        default: opt::OptionDefault::None,
        min: 0.0,
        max: 0.0,
        flags: opt::AV_OPT_FLAG_ENCODING_PARAM,
        unit: None,
    },
    opt::AVOption {
        name: "dict",
        help: "dictionary",
        offset: 15,
        kind: opt::OptionType::Dict,
        default: opt::OptionDefault::Bytes(Some(b"a=1:b=2")),
        min: 0.0,
        max: 0.0,
        flags: opt::AV_OPT_FLAG_ENCODING_PARAM,
        unit: None,
    },
    opt::AVOption {
        name: "ro",
        help: "read only",
        offset: 16,
        kind: opt::OptionType::Int,
        default: opt::OptionDefault::Int(3),
        min: i32::MIN as f64,
        max: i32::MAX as f64,
        flags: opt::AV_OPT_FLAG_ENCODING_PARAM | opt::AV_OPT_FLAG_READONLY,
        unit: None,
    },
];
static TYPED_CLASS: opt::AVClass = opt::AVClass {
    class_name: "opt-typed",
    options: &TYPED_OPTIONS,
    child_classes: &[],
    query_ranges: None,
};

fn typed() -> opt::OptObject {
    opt::OptObject::with_defaults(&TYPED_CLASS)
}

static RANGE_OPTIONS: [opt::AVOption; 1] = [opt::AVOption {
    name: "n",
    help: "range",
    offset: 0,
    kind: opt::OptionType::Int,
    default: opt::OptionDefault::Int(0),
    min: -5.0,
    max: 5.0,
    flags: opt::AV_OPT_FLAG_ENCODING_PARAM,
    unit: None,
}];

fn range_query_ranges(
    _object: &opt::OptObject,
    key: &[u8],
    _flags: i32,
) -> Result<opt::AVOptionRanges, i32> {
    if key == b"bad" {
        return Err(ffmpeg_rust_avutil::error::AVERROR_EINVAL);
    }
    Ok(opt::AVOptionRanges {
        range: vec![
            opt::AVOptionRange {
                str: Some(b"lo".to_vec()),
                value_min: 1.0,
                value_max: 2.0,
                component_min: 3.0,
                component_max: 4.0,
                is_range: 1,
            },
            opt::AVOptionRange {
                str: Some(b"hi".to_vec()),
                value_min: 5.0,
                value_max: 6.0,
                component_min: 7.0,
                component_max: 8.0,
                is_range: 0,
            },
        ],
        nb_ranges: 1,
        nb_components: 2,
    })
}

static RANGE_CLASS: opt::AVClass = opt::AVClass {
    class_name: "opt-range",
    options: &RANGE_OPTIONS,
    child_classes: &[],
    query_ranges: Some(range_query_ranges),
};

fn range() -> opt::OptObject {
    opt::OptObject::with_defaults(&RANGE_CLASS)
}

static ARRAY_IA: opt::AVOptionArrayDef = opt::AVOptionArrayDef {
    def: Some(b"1,2"),
    size_min: 0,
    size_max: 5,
    sep: b',',
};
static ARRAY_FA: opt::AVOptionArrayDef = opt::AVOptionArrayDef {
    def: Some(b"0x00000001,0x00000004"),
    size_min: 0,
    size_max: 4,
    sep: b',',
};
static ARRAY_DA: opt::AVOptionArrayDef = opt::AVOptionArrayDef {
    def: Some(b"1.500000;2.500000"),
    size_min: 1,
    size_max: 4,
    sep: b';',
};
static ARRAY_SA: opt::AVOptionArrayDef = opt::AVOptionArrayDef {
    def: Some(b"a,b"),
    size_min: 0,
    size_max: 3,
    sep: b',',
};
static ARRAY_BA: opt::AVOptionArrayDef = opt::AVOptionArrayDef {
    def: Some(b"true,false"),
    size_min: 0,
    size_max: 2,
    sep: b',',
};
static ARRAY_SIZEA: opt::AVOptionArrayDef = opt::AVOptionArrayDef {
    def: Some(b"320x240,640x480"),
    size_min: 0,
    size_max: 2,
    sep: b',',
};
static ARRAY_DICTA: opt::AVOptionArrayDef = opt::AVOptionArrayDef {
    def: Some(b"a=1,b=2"),
    size_min: 0,
    size_max: 2,
    sep: b',',
};
static ARRAY_CHLA: opt::AVOptionArrayDef = opt::AVOptionArrayDef {
    def: Some(b"stereo,mono"),
    size_min: 0,
    size_max: 2,
    sep: b',',
};
static ARRAY_NA: opt::AVOptionArrayDef = opt::AVOptionArrayDef {
    def: None,
    size_min: 0,
    size_max: 0,
    sep: b',',
};

static ARRAY_OPTIONS: [opt::AVOption; 9] = [
    opt::AVOption {
        name: "ia",
        help: "int array",
        offset: 0,
        kind: opt::OptionType::Int,
        default: opt::OptionDefault::Array(Some(&ARRAY_IA)),
        min: -10.0,
        max: 10.0,
        flags: opt::AV_OPT_FLAG_ENCODING_PARAM,
        unit: None,
    },
    opt::AVOption {
        name: "fa",
        help: "flags array",
        offset: 1,
        kind: opt::OptionType::Flags,
        default: opt::OptionDefault::Array(Some(&ARRAY_FA)),
        min: -1.0,
        max: u32::MAX as f64,
        flags: opt::AV_OPT_FLAG_ENCODING_PARAM,
        unit: None,
    },
    opt::AVOption {
        name: "da",
        help: "double array",
        offset: 2,
        kind: opt::OptionType::Double,
        default: opt::OptionDefault::Array(Some(&ARRAY_DA)),
        min: -100.0,
        max: 100.0,
        flags: opt::AV_OPT_FLAG_ENCODING_PARAM,
        unit: None,
    },
    opt::AVOption {
        name: "sa",
        help: "string array",
        offset: 3,
        kind: opt::OptionType::String,
        default: opt::OptionDefault::Array(Some(&ARRAY_SA)),
        min: 0.0,
        max: 0.0,
        flags: opt::AV_OPT_FLAG_ENCODING_PARAM,
        unit: None,
    },
    opt::AVOption {
        name: "ba",
        help: "bool array",
        offset: 4,
        kind: opt::OptionType::Bool,
        default: opt::OptionDefault::Array(Some(&ARRAY_BA)),
        min: -1.0,
        max: 1.0,
        flags: opt::AV_OPT_FLAG_ENCODING_PARAM,
        unit: None,
    },
    opt::AVOption {
        name: "sizea",
        help: "image size array",
        offset: 5,
        kind: opt::OptionType::ImageSize,
        default: opt::OptionDefault::Array(Some(&ARRAY_SIZEA)),
        min: 0.0,
        max: 0.0,
        flags: opt::AV_OPT_FLAG_ENCODING_PARAM,
        unit: None,
    },
    opt::AVOption {
        name: "dicta",
        help: "dictionary array",
        offset: 6,
        kind: opt::OptionType::Dict,
        default: opt::OptionDefault::Array(Some(&ARRAY_DICTA)),
        min: 0.0,
        max: 0.0,
        flags: opt::AV_OPT_FLAG_ENCODING_PARAM,
        unit: None,
    },
    opt::AVOption {
        name: "chla",
        help: "layout array",
        offset: 7,
        kind: opt::OptionType::ChLayout,
        default: opt::OptionDefault::Array(Some(&ARRAY_CHLA)),
        min: 0.0,
        max: 0.0,
        flags: opt::AV_OPT_FLAG_ENCODING_PARAM,
        unit: None,
    },
    opt::AVOption {
        name: "na",
        help: "no default array",
        offset: 8,
        kind: opt::OptionType::Int,
        default: opt::OptionDefault::Array(Some(&ARRAY_NA)),
        min: -10.0,
        max: 10.0,
        flags: opt::AV_OPT_FLAG_ENCODING_PARAM,
        unit: None,
    },
];

static ARRAY_CLASS: opt::AVClass = opt::AVClass {
    class_name: "opt-array",
    options: &ARRAY_OPTIONS,
    child_classes: &[],
    query_ranges: None,
};

fn array() -> opt::OptObject {
    opt::OptObject::with_defaults(&ARRAY_CLASS)
}

fn check_query(
    records: &[Vec<&'static str>],
    next: &mut usize,
    key: &[u8],
    flags: i32,
    actual: Result<opt::AVOptionRanges, i32>,
) {
    let fields = &records[*next];
    *next += 1;
    assert_eq!(fields[0], hex_encode(key));
    assert_eq!(fields[1].parse::<i32>(), Ok(flags));
    match actual {
        Ok(ranges) => {
            let count = ranges.nb_ranges as usize * ranges.nb_components as usize;
            assert_eq!(fields[2].parse::<i32>(), Ok(ranges.nb_components));
            assert_eq!(fields[3].parse::<i32>(), Ok(ranges.nb_ranges));
            assert_eq!(fields[4].parse::<i32>(), Ok(ranges.nb_components));
            assert_eq!(fields.len(), 5 + count * 6);
            assert!(ranges.range.len() >= count);
            for (index, range) in ranges.range.iter().take(count).enumerate() {
                let base = 5 + index * 6;
                assert_eq!(fields[base].parse::<i32>(), Ok(range.is_range));
                assert_eq!(fields[base + 1].parse::<f64>(), Ok(range.value_min));
                assert_eq!(fields[base + 2].parse::<f64>(), Ok(range.value_max));
                assert_eq!(fields[base + 3].parse::<f64>(), Ok(range.component_min));
                assert_eq!(fields[base + 4].parse::<f64>(), Ok(range.component_max));
                assert_eq!(nullable_field(fields[base + 5]), range.str);
            }
        }
        Err(error) => {
            assert_eq!(fields[2].parse::<i32>(), Ok(error));
            assert_eq!(fields[3], "0");
            assert_eq!(fields[4], "0");
            assert_eq!(fields.len(), 5);
        }
    }
}

#[test]
fn option_classes_match_the_compiled_reference() {
    let defaults = &cases("optclass_def")[0];
    let object = probe();
    assert_eq!(object.get_int(b"i", 0), Ok(defaults[0].parse().unwrap()));
    assert_eq!(
        object.get(b"name", 0).unwrap().unwrap(),
        hex_field(defaults[1])
    );
    assert_eq!(
        object.get(b"ch", 0).unwrap().unwrap(),
        hex_field(defaults[2])
    );
    assert_eq!(object.get_int(b"flag", 0), Ok(defaults[3].parse().unwrap()));
    assert_eq!(
        object.get(b"dict", 0).unwrap().unwrap(),
        hex_field(defaults[4])
    );
    assert_eq!(object.get_int(b"b", 0), Ok(defaults[5].parse().unwrap()));
    assert_eq!(
        object.get(b"size", 0).unwrap().unwrap(),
        defaults[6].as_bytes().to_vec()
    );
    assert_eq!(
        object.get_int(b"ci", opt::AV_OPT_SEARCH_CHILDREN),
        Ok(defaults[7].parse().unwrap())
    );
    assert_eq!(
        object.get_int(b"cf", opt::AV_OPT_SEARCH_CHILDREN),
        Ok(defaults[8].parse().unwrap())
    );

    let expected_next: Vec<Vec<u8>> = cases("optclass_next")
        .into_iter()
        .map(|fields| hex_field(fields[0]))
        .collect();
    let mut actual_next = Vec::new();
    let mut option = object.next_option(None);
    while let Some(current) = option {
        actual_next.push(current.name.as_bytes().to_vec());
        option = object.next_option(Some(current));
    }
    assert_eq!(actual_next, expected_next);
    assert_eq!(
        cases("optclass_nextend")[0][0].parse::<usize>().unwrap(),
        actual_next.len()
    );

    let find = &cases("optclass_find")[0];
    assert_eq!(find[0], "1");
    let found = object
        .find(b"ci", None, 0, opt::AV_OPT_SEARCH_CHILDREN)
        .unwrap();
    assert_eq!(found.option.name.as_bytes(), hex_field(find[1]));
    assert_eq!(found.class.class_name, "opt-probe-child");
    assert_eq!(find[2], "1");
    assert_eq!(find[3], "child");
    assert!(object.find(b"ci", None, 0, 0).is_none());
    assert_eq!(cases("optclass_find_plain")[0][0], "0");
    assert!(
        object
            .find(
                b"ci",
                None,
                0,
                opt::AV_OPT_SEARCH_CHILDREN | opt::AV_OPT_SEARCH_FAKE_OBJ,
            )
            .is_some()
    );
    assert_eq!(cases("optclass_find_fake")[0][0], "1");
    let mut class_index = 0;
    let child_class = object.child_class_iterate(&mut class_index).unwrap();
    assert_eq!(
        child_class.class_name.as_bytes(),
        hex_field(cases("optclass_childclass")[0][0])
    );
    assert!(object.child_class_iterate(&mut class_index).is_none());

    let mut object = probe();
    let records = cases("optclass_seti");
    assert_eq!(object.set(b"i", Some(b"5"), 0), Ok(()));
    assert_eq!(object.get_int(b"i", 0), Ok(records[0][1].parse().unwrap()));
    assert_eq!(object.get_int(b"i", 0), Ok(5));
    assert_eq!(
        object.set(b"i", Some(b"11"), 0),
        Err(cases("optclass_range")[0][0].parse().unwrap())
    );
    assert_eq!(
        object.set(b"ro", Some(b"1"), 0),
        Err(cases("optclass_readonly")[0][0].parse().unwrap())
    );
    assert_eq!(
        object.set(b"missing", Some(b"1"), 0),
        Err(cases("optclass_missing")[0][0].parse().unwrap())
    );

    let record = &cases("optclass_name")[0];
    assert_eq!(object.set(b"name", Some(b"hello"), 0), Ok(()));
    assert_eq!(record[0], "0");
    assert_eq!(
        object.get(b"name", 0).unwrap().unwrap(),
        hex_field(record[1])
    );

    let record = &cases("optclass_ch")[0];
    assert_eq!(object.set(b"ch", Some(b"5.1"), 0), Ok(()));
    assert_eq!(object.get(b"ch", 0).unwrap().unwrap(), hex_field(record[1]));

    let flags = &cases("optclass_flags")[0];
    assert_eq!(object.set(b"flag", Some(b"+pb"), 0), Ok(()));
    assert_eq!(flags[0], "0");
    assert_eq!(object.flag_is_set(b"flag", b"pa"), 1);
    assert_eq!(object.flag_is_set(b"flag", b"pb"), 4);

    let record = &cases("optclass_bool")[0];
    assert_eq!(object.set(b"b", Some(b"yes"), 0), Ok(()));
    assert_eq!(object.get(b"b", 0).unwrap().unwrap(), hex_field(record[1]));

    let record = &cases("optclass_size")[0];
    assert_eq!(object.set(b"size", Some(b"640x480"), 0), Ok(()));
    assert_eq!(
        object.get(b"size", 0).unwrap().unwrap(),
        hex_field(record[1])
    );

    let record = &cases("optclass_child")[0];
    assert_eq!(
        object.set(b"ci", Some(b"9"), opt::AV_OPT_SEARCH_CHILDREN),
        Ok(())
    );
    assert_eq!(
        object.get_int(b"ci", opt::AV_OPT_SEARCH_CHILDREN),
        Ok(record[1].parse().unwrap())
    );

    object.set_defaults2(
        opt::AV_OPT_FLAG_ENCODING_PARAM,
        opt::AV_OPT_FLAG_ENCODING_PARAM,
    );
    assert_eq!(
        object.get_int(b"i", 0),
        Ok(cases("optclass_defaults2")[0][0].parse().unwrap())
    );

    let is_default = &cases("optclass_isdefault")[0];
    let field = *object.find(b"i", None, 0, 0).unwrap().option;
    assert_eq!(object.is_set_to_default(&field), Ok(is_default[0] == "1"));
    object.set(b"i", Some(b"5"), 0).unwrap();
    assert_eq!(object.is_set_to_default(&field), Ok(is_default[1] == "1"));

    let copy = &cases("optclass_copy")[0];
    let mut source = probe();
    source.set(b"name", Some(b"hello"), 0).unwrap();
    source.set(b"ch", Some(b"5.1"), 0).unwrap();
    let mut destination = opt::OptObject::new(&PROBE_CLASS);
    destination.copy_from(&source).unwrap();
    assert_eq!(
        destination.get(b"name", 0).unwrap().unwrap(),
        hex_field(copy[0])
    );
    assert_eq!(
        destination.get(b"ch", 0).unwrap().unwrap(),
        hex_field(copy[1])
    );
    source.free();
    assert_eq!(source.get(b"name", 0).unwrap().unwrap(), hex_field(copy[2]));
    assert_eq!(source.get(b"ch", 0).unwrap().unwrap(), hex_field(copy[3]));

    let dict = &cases("optclass_dict")[0];
    let mut object = probe();
    let mut options = dict::AVDictionary::default();
    dict::av_dict_set(&mut options, b"i", Some(b"4"), 0);
    dict::av_dict_set(&mut options, b"unknown", Some(b"x"), 0);
    object.set_dict2(&mut options, 0).unwrap();
    assert_eq!(dict[0], "0");
    assert_eq!(options.entries().len(), dict[1].parse::<usize>().unwrap());
    assert_eq!(options.entries()[0].key, hex_field(dict[2]));
    assert_eq!(options.entries()[0].value, hex_field(dict[3]));
    assert_eq!(object.get_int(b"i", 0), Ok(dict[4].parse().unwrap()));

    let wrapper = &cases("optclass_setdict")[0];
    let mut object = probe();
    let mut options = dict::AVDictionary::default();
    dict::av_dict_set(&mut options, b"i", Some(b"4"), 0);
    dict::av_dict_set(&mut options, b"unknown", Some(b"x"), 0);
    object.set_dict(&mut options).unwrap();
    assert_eq!(wrapper[0], "0");
    assert_eq!(
        options.entries().len(),
        wrapper[1].parse::<usize>().unwrap()
    );
    assert_eq!(options.entries()[0].key, hex_field(wrapper[2]));
    assert_eq!(options.entries()[0].value, hex_field(wrapper[3]));
    assert_eq!(object.get_int(b"i", 0), Ok(wrapper[4].parse().unwrap()));

    fn check_default(
        object: &opt::OptObject,
        records: &[Vec<&'static str>],
        next: &mut usize,
        name: &[u8],
        flags: i32,
    ) {
        let fields = &records[*next];
        *next += 1;
        assert_eq!(fields[0], core::str::from_utf8(name).unwrap());
        assert_eq!(fields[1].parse::<i32>(), Ok(flags));
        let expected: i32 = fields[2].parse().unwrap();
        match object.is_set_to_default_by_name(name, flags) {
            Ok(actual) => {
                assert!(expected >= 0, "{name:?} was expected to fail");
                assert_eq!(actual, expected != 0);
            }
            Err(error) => assert_eq!(error, expected),
        }
    }

    let records = cases("optclass_isdefault_name");
    let records = records.as_slice();
    let mut next = 0;
    let mut object = probe();
    check_default(&object, records, &mut next, b"i", 0);
    object.set(b"i", Some(b"5"), 0).unwrap();
    check_default(&object, records, &mut next, b"i", 0);
    check_default(
        &object,
        records,
        &mut next,
        b"ci",
        opt::AV_OPT_SEARCH_CHILDREN,
    );
    object
        .set(b"ci", Some(b"9"), opt::AV_OPT_SEARCH_CHILDREN)
        .unwrap();
    check_default(
        &object,
        records,
        &mut next,
        b"ci",
        opt::AV_OPT_SEARCH_CHILDREN,
    );
    check_default(&object, records, &mut next, b"ci", 0);
    check_default(&object, records, &mut next, b"missing", 0);
    check_default(&object, records, &mut next, b"name", 0);
    object.set(b"name", Some(b"def"), 0).unwrap();
    check_default(&object, records, &mut next, b"name", 0);
    object.set(b"name", Some(b"other"), 0).unwrap();
    check_default(&object, records, &mut next, b"name", 0);
    check_default(&object, records, &mut next, b"dict", 0);
    object.set(b"dict", Some(b"b=2:a=1"), 0).unwrap();
    check_default(&object, records, &mut next, b"dict", 0);
    assert_eq!(next, records.len());

    let from = &cases("optclass_from")[0];
    let mut object = probe();
    let shorthand: [&[u8]; 2] = [b"i", b"name"];
    assert_eq!(
        object
            .set_from_string(b"3:hi", Some(&shorthand), b"=", b":")
            .unwrap(),
        from[0].parse::<i32>().unwrap()
    );
    assert_eq!(object.get_int(b"i", 0), Ok(from[1].parse().unwrap()));
    assert_eq!(object.get(b"name", 0).unwrap().unwrap(), hex_field(from[2]));

    let key_cases = [
        b" key = value ".as_slice(),
        b"name=hello,i=2",
        b"plain",
        b"name=",
        b"=value",
        b"a b=c",
        b"a\\.b=c",
    ];
    for (fields, input) in cases("optclass_key").iter().zip(key_cases) {
        let mut rest = input;
        let result = opt::get_key_value(&mut rest, b"=", b",", 0);
        let expected_ret = fields[2].parse::<i32>().unwrap();
        match result {
            Ok((key, value)) => {
                assert_eq!(expected_ret, 0);
                match key {
                    Some(key) => assert_eq!(key, hex_field(fields[0])),
                    None => assert_eq!(fields[0], "n"),
                }
                assert_eq!(value, hex_field(fields[1]));
                assert_eq!(rest, hex_field(fields[3]));
            }
            Err(error) => assert_eq!(error, expected_ret),
        }
    }
}

#[test]
fn typed_helpers_match_the_compiled_reference() {
    let object = typed();
    for fields in cases("opttyped_getint") {
        let name = hex_field(fields[0]);
        let expected_ret: i32 = fields[1].parse().unwrap();
        let expected: i64 = fields[2].parse().unwrap();
        match object.get_int(&name, 0) {
            Ok(actual) => {
                assert_eq!(expected_ret, 0);
                assert_eq!(actual, expected);
            }
            Err(error) => assert_eq!(error, expected_ret),
        }
    }
    for fields in cases("opttyped_getdouble") {
        let name = hex_field(fields[0]);
        let expected_ret: i32 = fields[1].parse().unwrap();
        let expected: f64 = fields[2].parse().unwrap();
        match object.get_double(&name, 0) {
            Ok(actual) => {
                assert_eq!(expected_ret, 0);
                assert_eq!(actual, expected);
            }
            Err(error) => assert_eq!(error, expected_ret),
        }
    }
    for fields in cases("opttyped_getq") {
        let name = hex_field(fields[0]);
        let expected_ret: i32 = fields[1].parse().unwrap();
        let expected = rational::Rational {
            num: fields[2].parse().unwrap(),
            den: fields[3].parse().unwrap(),
        };
        match object.get_q(&name, 0) {
            Ok(actual) => {
                assert_eq!(expected_ret, 0);
                assert_eq!(actual, expected);
            }
            Err(error) => assert_eq!(error, expected_ret),
        }
    }
    for fields in cases("opttyped_getvrate") {
        let name = hex_field(fields[0]);
        let expected_ret: i32 = fields[1].parse().unwrap();
        let expected = rational::Rational {
            num: fields[2].parse().unwrap(),
            den: fields[3].parse().unwrap(),
        };
        match object.get_video_rate(&name, 0) {
            Ok(actual) => {
                assert_eq!(expected_ret, 0);
                assert_eq!(actual, expected);
            }
            Err(error) => assert_eq!(error, expected_ret),
        }
    }
    for fields in cases("opttyped_getpixel") {
        let name = hex_field(fields[0]);
        let expected_ret: i32 = fields[1].parse().unwrap();
        let expected: i32 = fields[2].parse().unwrap();
        match object.get_pixel_fmt(&name, 0) {
            Ok(actual) => {
                assert_eq!(expected_ret, 0);
                assert_eq!(actual, expected);
            }
            Err(error) => assert_eq!(error, expected_ret),
        }
    }
    for fields in cases("opttyped_getsample") {
        let name = hex_field(fields[0]);
        let expected_ret: i32 = fields[1].parse().unwrap();
        let expected: i32 = fields[2].parse().unwrap();
        match object.get_sample_fmt(&name, 0) {
            Ok(actual) => {
                assert_eq!(expected_ret, 0);
                assert_eq!(actual, expected);
            }
            Err(error) => assert_eq!(error, expected_ret),
        }
    }
    for fields in cases("opttyped_getsize") {
        let name = hex_field(fields[0]);
        let expected_ret: i32 = fields[1].parse().unwrap();
        let expected: [i32; 2] = [fields[2].parse().unwrap(), fields[3].parse().unwrap()];
        match object.get_image_size(&name, 0) {
            Ok(actual) => {
                assert_eq!(expected_ret, 0);
                assert_eq!(actual, expected);
            }
            Err(error) => assert_eq!(error, expected_ret),
        }
    }
    for fields in cases("opttyped_getdict") {
        let name = hex_field(fields[0]);
        let expected_ret: i32 = fields[1].parse().unwrap();
        let expected_count: usize = fields[2].parse().unwrap();
        match object.get_dict_val(&name, 0) {
            Ok(actual) => {
                assert_eq!(expected_ret, 0);
                assert_eq!(actual.entries().len(), expected_count);
                for (entry, pair) in actual.entries().iter().zip(fields[3..].chunks(2)) {
                    assert_eq!(entry.key, hex_field(pair[0]));
                    assert_eq!(entry.value, hex_field(pair[1]));
                }
            }
            Err(error) => assert_eq!(error, expected_ret),
        }
    }

    let mut object = typed();
    for fields in cases("opttyped_setint") {
        let name = hex_field(fields[0]);
        let argument: i64 = fields[1].parse().unwrap();
        let expected_ret: i32 = fields[2].parse().unwrap();
        let expected_get: i32 = fields[3].parse().unwrap();
        match object.set_int(&name, argument, 0) {
            Ok(()) => assert_eq!(expected_ret, 0),
            Err(error) => assert_eq!(error, expected_ret),
        }
        match object.get(&name, 0) {
            Ok(Some(actual)) => {
                assert_eq!(expected_get, 0);
                assert_eq!(actual, hex_field(fields[4]));
            }
            Ok(None) => panic!("unexpected null for {}", String::from_utf8_lossy(&name)),
            Err(error) => assert_eq!(error, expected_get),
        }
    }
    object = typed();
    for fields in cases("opttyped_setdouble") {
        let name = hex_field(fields[0]);
        let argument: f64 = fields[1].parse().unwrap();
        let expected_ret: i32 = fields[2].parse().unwrap();
        let expected_get: i32 = fields[3].parse().unwrap();
        match object.set_double(&name, argument, 0) {
            Ok(()) => assert_eq!(expected_ret, 0),
            Err(error) => assert_eq!(error, expected_ret),
        }
        match object.get(&name, 0) {
            Ok(Some(actual)) => {
                assert_eq!(expected_get, 0);
                assert_eq!(actual, hex_field(fields[4]));
            }
            Ok(None) => panic!("unexpected null for {}", String::from_utf8_lossy(&name)),
            Err(error) => assert_eq!(error, expected_get),
        }
    }
    object = typed();
    for fields in cases("opttyped_setq") {
        let name = hex_field(fields[0]);
        let (num, den) = fields[1].split_once('/').unwrap();
        let expected_ret: i32 = fields[2].parse().unwrap();
        let expected_get: i32 = fields[3].parse().unwrap();
        let argument = rational::Rational {
            num: num.parse().unwrap(),
            den: den.parse().unwrap(),
        };
        match object.set_q(&name, argument, 0) {
            Ok(()) => assert_eq!(expected_ret, 0),
            Err(error) => assert_eq!(error, expected_ret),
        }
        match object.get(&name, 0) {
            Ok(Some(actual)) => {
                assert_eq!(expected_get, 0);
                assert_eq!(actual, hex_field(fields[4]));
            }
            Ok(None) => panic!("unexpected null for {}", String::from_utf8_lossy(&name)),
            Err(error) => assert_eq!(error, expected_get),
        }
    }
    object = typed();
    for fields in cases("opttyped_setvrate") {
        let name = hex_field(fields[0]);
        let (num, den) = fields[1].split_once('/').unwrap();
        let expected_ret: i32 = fields[2].parse().unwrap();
        let expected_get: i32 = fields[3].parse().unwrap();
        let argument = rational::Rational {
            num: num.parse().unwrap(),
            den: den.parse().unwrap(),
        };
        match object.set_video_rate(&name, argument, 0) {
            Ok(()) => assert_eq!(expected_ret, 0),
            Err(error) => assert_eq!(error, expected_ret),
        }
        match object.get(&name, 0) {
            Ok(Some(actual)) => {
                assert_eq!(expected_get, 0);
                assert_eq!(actual, hex_field(fields[4]));
            }
            Ok(None) => panic!("unexpected null for {}", String::from_utf8_lossy(&name)),
            Err(error) => assert_eq!(error, expected_get),
        }
    }
    object = typed();
    for fields in cases("opttyped_setbin") {
        let name = hex_field(fields[0]);
        let data = (fields[1] != "n").then(|| hex_field(fields[1]));
        let expected_ret: i32 = fields[2].parse().unwrap();
        let expected_get: i32 = fields[3].parse().unwrap();
        match object.set_bin(&name, data.as_deref(), 0) {
            Ok(()) => assert_eq!(expected_ret, 0),
            Err(error) => assert_eq!(error, expected_ret),
        }
        match object.get(&name, 0) {
            Ok(Some(actual)) => {
                assert_eq!(expected_get, 0);
                assert_eq!(actual, hex_field(fields[4]));
            }
            Ok(None) => panic!("unexpected null for {}", String::from_utf8_lossy(&name)),
            Err(error) => assert_eq!(error, expected_get),
        }
    }
    object = typed();
    for fields in cases("opttyped_setimage") {
        let name = hex_field(fields[0]);
        let (width, height) = fields[1].split_once('x').unwrap();
        let expected_ret: i32 = fields[2].parse().unwrap();
        let expected_get: i32 = fields[3].parse().unwrap();
        match object.set_image_size(&name, width.parse().unwrap(), height.parse().unwrap(), 0) {
            Ok(()) => assert_eq!(expected_ret, 0),
            Err(error) => assert_eq!(error, expected_ret),
        }
        match object.get(&name, 0) {
            Ok(Some(actual)) => {
                assert_eq!(expected_get, 0);
                assert_eq!(actual, hex_field(fields[4]));
            }
            Ok(None) => panic!("unexpected null for {}", String::from_utf8_lossy(&name)),
            Err(error) => assert_eq!(error, expected_get),
        }
    }
    object = typed();
    for fields in cases("opttyped_setpixel") {
        let name = hex_field(fields[0]);
        let argument: i32 = fields[1].parse().unwrap();
        let expected_ret: i32 = fields[2].parse().unwrap();
        let expected_get: i32 = fields[3].parse().unwrap();
        match object.set_pixel_fmt(&name, argument, 0) {
            Ok(()) => assert_eq!(expected_ret, 0),
            Err(error) => assert_eq!(error, expected_ret),
        }
        match object.get(&name, 0) {
            Ok(Some(actual)) => {
                assert_eq!(expected_get, 0);
                assert_eq!(actual, hex_field(fields[4]));
            }
            Ok(None) => panic!("unexpected null for {}", String::from_utf8_lossy(&name)),
            Err(error) => assert_eq!(error, expected_get),
        }
    }
    object = typed();
    for fields in cases("opttyped_setsample") {
        let name = hex_field(fields[0]);
        let argument: i32 = fields[1].parse().unwrap();
        let expected_ret: i32 = fields[2].parse().unwrap();
        let expected_get: i32 = fields[3].parse().unwrap();
        match object.set_sample_fmt(&name, argument, 0) {
            Ok(()) => assert_eq!(expected_ret, 0),
            Err(error) => assert_eq!(error, expected_ret),
        }
        match object.get(&name, 0) {
            Ok(Some(actual)) => {
                assert_eq!(expected_get, 0);
                assert_eq!(actual, hex_field(fields[4]));
            }
            Ok(None) => panic!("unexpected null for {}", String::from_utf8_lossy(&name)),
            Err(error) => assert_eq!(error, expected_get),
        }
    }
    object = typed();
    for fields in cases("opttyped_setdict") {
        let name = hex_field(fields[0]);
        let expected_ret: i32 = fields[2].parse().unwrap();
        let expected_get: i32 = fields[3].parse().unwrap();
        let argument = if fields[1] == "n" {
            None
        } else {
            let mut parsed = dict::AVDictionary::default();
            for pair in fields[1].split(':') {
                let (key, value) = pair.split_once('=').unwrap();
                dict::av_dict_set(&mut parsed, key.as_bytes(), Some(value.as_bytes()), 0);
            }
            Some(parsed)
        };
        match object.set_dict_val(&name, argument.as_ref(), 0) {
            Ok(()) => assert_eq!(expected_ret, 0),
            Err(error) => assert_eq!(error, expected_ret),
        }
        match object.get(&name, 0) {
            Ok(Some(actual)) => {
                assert_eq!(expected_get, 0);
                assert_eq!(actual, hex_field(fields[4]));
            }
            Ok(None) => panic!("unexpected null for {}", String::from_utf8_lossy(&name)),
            Err(error) => assert_eq!(error, expected_get),
        }
    }
}

#[test]
fn query_ranges_match_the_compiled_reference() {
    const TYPED_KEYS: [&[u8]; 19] = [
        b"i", b"u", b"i64", b"u64", b"f", b"d", b"q", b"flag", b"b", b"dur", b"pix", b"smp", b"vr",
        b"size", b"bin", b"dict", b"ro", b"fa", b"missing",
    ];
    let records = cases("optquery");
    let defaults = cases("optquerydef");
    let mut next = 0;
    let mut default_next = 0;

    for key in TYPED_KEYS {
        let object = typed();
        check_query(&records, &mut next, key, 0, object.query_ranges(key, 0));
        let object = typed();
        check_query(
            &defaults,
            &mut default_next,
            key,
            0,
            object.query_ranges_default(key, 0),
        );
    }
    for key in [b"i".as_slice(), b"q", b"size"] {
        let object = typed();
        check_query(
            &records,
            &mut next,
            key,
            opt::AV_OPT_MULTI_COMPONENT_RANGE,
            object.query_ranges(key, opt::AV_OPT_MULTI_COMPONENT_RANGE),
        );
    }
    let object = typed();
    check_query(
        &records,
        &mut next,
        b"i",
        opt::AV_OPT_SEARCH_FAKE_OBJ,
        object.query_ranges(b"i", opt::AV_OPT_SEARCH_FAKE_OBJ),
    );

    let object = probe();
    check_query(
        &records,
        &mut next,
        b"ci",
        opt::AV_OPT_SEARCH_CHILDREN,
        object.query_ranges(b"ci", opt::AV_OPT_SEARCH_CHILDREN),
    );
    let object = probe();
    check_query(
        &defaults,
        &mut default_next,
        b"ci",
        opt::AV_OPT_SEARCH_CHILDREN,
        object.query_ranges_default(b"ci", opt::AV_OPT_SEARCH_CHILDREN),
    );
    let object = probe();
    check_query(
        &records,
        &mut next,
        b"name",
        0,
        object.query_ranges(b"name", 0),
    );
    let object = probe();
    let flags = opt::AV_OPT_SEARCH_CHILDREN | opt::AV_OPT_SEARCH_FAKE_OBJ;
    check_query(
        &records,
        &mut next,
        b"i",
        flags,
        object.query_ranges(b"i", flags),
    );

    let object = range();
    check_query(&records, &mut next, b"n", 0, object.query_ranges(b"n", 0));
    let object = range();
    check_query(
        &records,
        &mut next,
        b"n",
        opt::AV_OPT_MULTI_COMPONENT_RANGE,
        object.query_ranges(b"n", opt::AV_OPT_MULTI_COMPONENT_RANGE),
    );
    let object = range();
    check_query(
        &defaults,
        &mut default_next,
        b"n",
        0,
        object.query_ranges_default(b"n", 0),
    );
    let object = range();
    check_query(
        &records,
        &mut next,
        b"bad",
        0,
        object.query_ranges(b"bad", 0),
    );
    let object = range();
    check_query(
        &records,
        &mut next,
        b"missing",
        0,
        object.query_ranges(b"missing", 0),
    );

    assert_eq!(next, records.len());
    assert_eq!(default_next, defaults.len());
}

fn check_array_state(
    object: &opt::OptObject,
    name: &[u8],
    actual: Result<(), i32>,
    expected_ret: i32,
    expected: (&str, &str, &str, &str),
) {
    let (expected_get, expected_size_ret, expected_value, expected_size) = expected;
    match actual {
        Ok(()) => assert_eq!(expected_ret, 0),
        Err(error) => assert_eq!(error, expected_ret),
    }
    match object.get(name, 0) {
        Ok(Some(value)) => {
            assert_eq!(expected_get, "0");
            assert_eq!(Some(value), nullable_field(expected_value));
        }
        Ok(None) => {
            assert_eq!(expected_get, "0");
            assert_eq!(nullable_field(expected_value), None);
        }
        Err(error) => assert_eq!(expected_get.parse::<i32>(), Ok(error)),
    }
    match object.get_array_size(name, 0) {
        Ok(size) => {
            assert_eq!(expected_size_ret, "0");
            assert_eq!(size, expected_size.parse::<u32>().unwrap());
        }
        Err(error) => assert_eq!(expected_size_ret.parse::<i32>(), Ok(error)),
    }
}

fn array_op_cases() -> Vec<(&'static str, Vec<&'static str>)> {
    REFERENCE
        .lines()
        .filter_map(|line| {
            let mut parts = line.split_whitespace();
            let kind = parts.next()?;
            matches!(
                kind,
                "optarray_setint"
                    | "optarray_setdouble"
                    | "optarray_setstring"
                    | "optarray_setimage"
                    | "optarray_remove"
                    | "optarray_bad_type"
            )
            .then(|| (kind, parts.collect()))
        })
        .collect()
}

#[test]
fn array_options_match_the_compiled_reference() {
    const NAMES: [&[u8]; 9] = [
        b"ia", b"fa", b"da", b"sa", b"ba", b"sizea", b"dicta", b"chla", b"na",
    ];
    let defaults = cases("optarray_default");
    let sizes = cases("optarray_size");
    let is_default = cases("optarray_isdefault");
    let object = array();
    assert_eq!(defaults.len(), NAMES.len());
    assert_eq!(sizes.len(), NAMES.len());
    for (index, name) in NAMES.into_iter().enumerate() {
        let fields = &defaults[index];
        assert_eq!(fields[0], hex_encode(name));
        assert_eq!(fields[1], "0");
        assert_eq!(object.get(name, 0).unwrap(), nullable_field(fields[3]));
        assert_eq!(fields[2], "0");
        assert_eq!(
            object.get_array_size(name, 0),
            Ok(fields[4].parse().unwrap())
        );
        assert_eq!(sizes[index][0], hex_encode(name));
        assert_eq!(sizes[index][1], "0");
        assert_eq!(sizes[index][2], fields[4]);
        let option = object.find(name, None, 0, 0).unwrap().option;
        assert_eq!(
            object.is_set_to_default(option),
            Ok(is_default[index][1] == "1"),
            "is_set_to_default({})",
            String::from_utf8_lossy(name)
        );
    }

    for fields in cases("optarray_getint") {
        let name = hex_field(fields[0]);
        let start = fields[1].parse().unwrap();
        let nb = fields[2].parse().unwrap();
        let type_id: i32 = fields[3].parse().unwrap();
        let expected_ret: i32 = fields[4].parse().unwrap();
        let output = if type_id == 2 {
            opt::ArrayOutputType::Exact
        } else {
            opt::ArrayOutputType::Int64
        };
        match object.get_array(&name, 0, start, nb, output) {
            Ok(opt::ArrayOutput::Exact(values)) => {
                assert_eq!(type_id, 2);
                assert_eq!(expected_ret, 0);
                for (value, field) in values.iter().zip(&fields[5..]) {
                    let opt::OptValue::Int(value) = value else {
                        panic!("non-int exact array element")
                    };
                    assert_eq!(*value, field.parse::<i32>().unwrap());
                }
            }
            Ok(opt::ArrayOutput::Int64(values)) => {
                assert_eq!(type_id, 3);
                assert_eq!(expected_ret, 0);
                for (value, field) in values.iter().zip(&fields[5..]) {
                    assert_eq!(*value, field.parse::<i64>().unwrap());
                }
            }
            Ok(_) => panic!("unexpected array output type"),
            Err(error) => assert_eq!(error, expected_ret),
        }
    }

    for fields in cases("optarray_getdouble") {
        let name = hex_field(fields[0]);
        let start = fields[1].parse().unwrap();
        let nb = fields[2].parse().unwrap();
        let expected_ret: i32 = fields[3].parse().unwrap();
        match object.get_array(&name, 0, start, nb, opt::ArrayOutputType::Double) {
            Ok(opt::ArrayOutput::Double(values)) => {
                assert_eq!(expected_ret, 0);
                for (value, field) in values.iter().zip(&fields[4..]) {
                    assert_eq!(*value, field.parse::<f64>().unwrap());
                }
            }
            Ok(_) => panic!("unexpected array output type"),
            Err(error) => assert_eq!(error, expected_ret),
        }
    }

    for fields in cases("optarray_getq") {
        let name = hex_field(fields[0]);
        let start = fields[1].parse().unwrap();
        let nb = fields[2].parse().unwrap();
        let expected_ret: i32 = fields[3].parse().unwrap();
        match object.get_array(&name, 0, start, nb, opt::ArrayOutputType::Rational) {
            Ok(opt::ArrayOutput::Rational(values)) => {
                assert_eq!(expected_ret, 0);
                for (value, field) in values.iter().zip(&fields[4..]) {
                    assert_eq!(field, &format!("{}/{}", value.num, value.den));
                }
            }
            Ok(_) => panic!("unexpected array output type"),
            Err(error) => assert_eq!(error, expected_ret),
        }
    }

    for fields in cases("optarray_getstring") {
        let name = hex_field(fields[0]);
        let start = fields[1].parse().unwrap();
        let nb = fields[2].parse().unwrap();
        let expected_ret: i32 = fields[3].parse().unwrap();
        match object.get_array(&name, 0, start, nb, opt::ArrayOutputType::String) {
            Ok(opt::ArrayOutput::String(values)) => {
                assert_eq!(expected_ret, 0);
                for (value, field) in values.iter().zip(&fields[4..]) {
                    assert_eq!(value.as_deref(), nullable_field(field).as_deref());
                }
            }
            Ok(_) => panic!("unexpected array output type"),
            Err(error) => assert_eq!(error, expected_ret),
        }
    }

    for fields in cases("optarray_getsize") {
        let name = hex_field(fields[0]);
        let start = fields[1].parse().unwrap();
        let nb = fields[2].parse().unwrap();
        let expected_ret: i32 = fields[3].parse().unwrap();
        match object.get_array(&name, 0, start, nb, opt::ArrayOutputType::Exact) {
            Ok(opt::ArrayOutput::Exact(values)) => {
                assert_eq!(expected_ret, 0);
                for (value, field) in values.iter().zip(&fields[4..]) {
                    let opt::OptValue::ImageSize(size) = value else {
                        panic!("non-image-size exact array element")
                    };
                    assert_eq!(field, &format!("{}x{}", size[0], size[1]));
                }
            }
            Ok(_) => panic!("unexpected array output type"),
            Err(error) => assert_eq!(error, expected_ret),
        }
    }

    for fields in cases("optarray_geterror") {
        let name = hex_field(fields[0]);
        let start = fields[1].parse().unwrap();
        let nb = fields[2].parse().unwrap();
        let expected_ret: i32 = fields[3].parse().unwrap();
        match object.get_array(&name, 0, start, nb, opt::ArrayOutputType::Int64) {
            Ok(opt::ArrayOutput::Int64(values)) => {
                assert_eq!(expected_ret, 0);
                assert!(values.is_empty());
            }
            Ok(_) => panic!("unexpected array output type"),
            Err(error) => assert_eq!(error, expected_ret),
        }
    }

    let allow_null = cases("optarray_allow_null");
    assert_eq!(allow_null.len(), 1);
    assert_eq!(allow_null[0][0], "0");
    assert_eq!(object.get(b"na", opt::AV_OPT_ALLOW_NULL), Ok(None));

    let copy_records = cases("optarray_copy");
    assert_eq!(copy_records.len(), 1);
    let fields = &copy_records[0];
    let source = array();
    let mut copy = opt::OptObject::new(&ARRAY_CLASS);
    assert_eq!(copy.copy_from(&source), Ok(()));
    assert_eq!(fields[0], "0");
    assert_eq!(fields[1], "ia");
    assert_eq!(copy.get(b"ia", 0).unwrap(), nullable_field(fields[3]));
    assert_eq!(
        copy.get_array_size(b"ia", 0),
        Ok(fields[5].parse().unwrap())
    );
    assert_eq!(fields[6], "sa");
    assert_eq!(copy.get(b"sa", 0).unwrap(), nullable_field(fields[8]));
    assert_eq!(
        copy.get_array_size(b"sa", 0),
        Ok(fields[10].parse().unwrap())
    );

    let free_records = cases("optarray_free");
    assert_eq!(free_records.len(), 1);
    let fields = &free_records[0];
    let mut object = array();
    object.free();
    for (index, name) in [b"ia", b"sa"].into_iter().enumerate() {
        let base = index * 5;
        assert_eq!(fields[base], String::from_utf8_lossy(name));
        assert_eq!(fields[base + 1], "0");
        assert_eq!(
            object.get(name, 0).unwrap(),
            nullable_field(fields[base + 2])
        );
        assert_eq!(fields[base + 3], "0");
        assert_eq!(
            object.get_array_size(name, 0),
            Ok(fields[base + 4].parse().unwrap())
        );
    }

    let mut object = array();
    for fields in cases("optarray_set") {
        let name = hex_field(fields[0]);
        let value = nullable_field(fields[1]);
        let result = object.set(&name, value.as_deref(), 0);
        check_array_state(
            &object,
            &name,
            result,
            fields[2].parse().unwrap(),
            (fields[3], fields[4], fields[5], fields[6]),
        );
    }
    let mut object = array();
    object.set(b"ia", Some(b"3,4"), 0).unwrap();
    let option = object.find(b"ia", None, 0, 0).unwrap().option;
    assert_eq!(
        object.is_set_to_default(option),
        Ok(is_default[9][1] == "1")
    );
    object.set(b"ia", Some(b"1,2"), 0).unwrap();
    let option = object.find(b"ia", None, 0, 0).unwrap().option;
    assert_eq!(
        object.is_set_to_default(option),
        Ok(is_default[10][1] == "1")
    );

    let mut object = array();
    for (kind, fields) in array_op_cases() {
        if kind == "optarray_bad_type" {
            let result =
                object.set_array(b"ia", 0, 0, 1, Some(&[opt::OptValue::ImageSize([1, 2])]));
            assert_eq!(result, Err(fields[0].parse().unwrap()));
            continue;
        }
        let name = hex_field(fields[0]);
        let start: u32 = fields[1].parse().unwrap();
        let nb: u32 = fields[2].parse().unwrap();
        match kind {
            "optarray_setint" | "optarray_setdouble" | "optarray_setstring" => {
                let replace: i32 = fields[3].parse().unwrap();
                let values = match kind {
                    "optarray_setint" => fields[4..4 + nb as usize]
                        .iter()
                        .map(|value| opt::OptValue::Int(value.parse().unwrap()))
                        .collect::<Vec<_>>(),
                    "optarray_setdouble" => fields[4..4 + nb as usize]
                        .iter()
                        .map(|value| opt::OptValue::Double(value.parse().unwrap()))
                        .collect::<Vec<_>>(),
                    _ => fields[4..4 + nb as usize]
                        .iter()
                        .map(|value| opt::OptValue::String(nullable_field(value)))
                        .collect::<Vec<_>>(),
                };
                let result = object.set_array(
                    &name,
                    if replace == 1 {
                        opt::AV_OPT_ARRAY_REPLACE
                    } else {
                        0
                    },
                    start,
                    nb,
                    Some(&values),
                );
                let tail = 4 + nb as usize;
                check_array_state(
                    &object,
                    &name,
                    result,
                    fields[tail].parse().unwrap(),
                    (
                        fields[tail + 1],
                        fields[tail + 2],
                        fields[tail + 3],
                        fields[tail + 4],
                    ),
                );
            }
            "optarray_setimage" => {
                let replace: i32 = fields[3].parse().unwrap();
                let values = fields[4..4 + nb as usize]
                    .iter()
                    .map(|value| {
                        let (width, height) = value.split_once('x').unwrap();
                        opt::OptValue::ImageSize([width.parse().unwrap(), height.parse().unwrap()])
                    })
                    .collect::<Vec<_>>();
                let result = object.set_array(
                    &name,
                    if replace == 1 {
                        opt::AV_OPT_ARRAY_REPLACE
                    } else {
                        0
                    },
                    start,
                    nb,
                    Some(&values),
                );
                let tail = 4 + nb as usize;
                check_array_state(
                    &object,
                    &name,
                    result,
                    fields[tail].parse().unwrap(),
                    (
                        fields[tail + 1],
                        fields[tail + 2],
                        fields[tail + 3],
                        fields[tail + 4],
                    ),
                );
            }
            "optarray_remove" => {
                let result = object.set_array(&name, 0, start, nb, None);
                check_array_state(
                    &object,
                    &name,
                    result,
                    fields[3].parse().unwrap(),
                    (fields[4], fields[5], fields[6], fields[7]),
                );
            }
            other => panic!("unexpected array operation {other}"),
        }
    }

    let mut typed_object = typed();
    let nonarray_size = cases("optarray_nonarray_size");
    let nonarray_get = cases("optarray_nonarray_get");
    let nonarray_set = cases("optarray_nonarray_set");
    assert_eq!(nonarray_size.len(), 1);
    assert_eq!(nonarray_get.len(), 1);
    assert_eq!(nonarray_set.len(), 1);
    assert_eq!(
        typed_object.get_array_size(b"i", 0),
        Err(nonarray_size[0][0].parse().unwrap())
    );
    assert_eq!(
        typed_object
            .get_array(b"i", 0, 0, 1, opt::ArrayOutputType::Exact)
            .map(|_| ()),
        Err(nonarray_get[0][0].parse().unwrap())
    );
    assert_eq!(
        typed_object.set_array(b"i", 0, 0, 1, Some(&[opt::OptValue::Int(1)])),
        Err(nonarray_set[0][0].parse().unwrap())
    );
}

#[test]
fn show2_and_serialization_match_the_compiled_reference() {
    let typed_object = typed();
    let probe_object = probe();
    let range_object = range();
    let array_object = array();
    let show_cases = [
        (
            opt::AV_OPT_FLAG_ENCODING_PARAM,
            0,
            typed_object.show2(opt::AV_OPT_FLAG_ENCODING_PARAM, 0),
        ),
        (
            opt::AV_OPT_FLAG_ENCODING_PARAM,
            opt::AV_OPT_FLAG_READONLY,
            typed_object.show2(opt::AV_OPT_FLAG_ENCODING_PARAM, opt::AV_OPT_FLAG_READONLY),
        ),
        (
            opt::AV_OPT_FLAG_ENCODING_PARAM | opt::AV_OPT_FLAG_READONLY,
            0,
            typed_object.show2(
                opt::AV_OPT_FLAG_ENCODING_PARAM | opt::AV_OPT_FLAG_READONLY,
                0,
            ),
        ),
        (
            opt::AV_OPT_FLAG_ENCODING_PARAM,
            0,
            probe_object.show2(opt::AV_OPT_FLAG_ENCODING_PARAM, 0),
        ),
        (0, 0, probe_object.show2(0, 0)),
        (
            opt::AV_OPT_FLAG_ENCODING_PARAM,
            0,
            range_object.show2(opt::AV_OPT_FLAG_ENCODING_PARAM, 0),
        ),
        (
            opt::AV_OPT_FLAG_ENCODING_PARAM,
            0,
            array_object.show2(opt::AV_OPT_FLAG_ENCODING_PARAM, 0),
        ),
    ];
    let show_records = cases("optshow2");
    assert_eq!(show_records.len(), show_cases.len());
    for (fields, (req, rej, actual)) in show_records.iter().zip(show_cases) {
        assert_eq!(fields[0].parse::<i32>(), Ok(req));
        assert_eq!(fields[1].parse::<i32>(), Ok(rej));
        assert_eq!(fields[2], "0");
        assert_eq!(actual, hex_field(fields[3]));
    }

    let mut calls = Vec::new();
    let object = typed();
    calls.push((0, 0, b'=', b':', object.serialize(0, 0, b'=', b':')));
    calls.push((
        opt::AV_OPT_FLAG_ENCODING_PARAM,
        opt::AV_OPT_SERIALIZE_SKIP_DEFAULTS,
        b'=',
        b':',
        object.serialize(
            opt::AV_OPT_FLAG_ENCODING_PARAM,
            opt::AV_OPT_SERIALIZE_SKIP_DEFAULTS,
            b'=',
            b':',
        ),
    ));
    let mut object = typed();
    object.set_int(b"i", 4, 0).unwrap();
    object.set_int(b"flag", 5, 0).unwrap();
    object.set_int(b"b", 1, 0).unwrap();
    object.set_int(b"dur", 1234, 0).unwrap();
    object.set_pixel_fmt(b"pix", 2, 0).unwrap();
    object.set_sample_fmt(b"smp", 3, 0).unwrap();
    object
        .set_q(b"vr", rational::make_q(30000, 1001), 0)
        .unwrap();
    object.set_image_size(b"size", 640, 480, 0).unwrap();
    object
        .set_bin(b"bin", Some(&[0x00, 0xff, 0x10]), 0)
        .unwrap();
    let dictionary = opt::set_string_dict(Some(b"x=3:y=4")).unwrap();
    object.set_dict_val(b"dict", Some(&dictionary), 0).unwrap();
    for (opt_flags, flags, key_val_sep, pairs_sep) in [
        (0, 0, b'=', b':'),
        (
            opt::AV_OPT_FLAG_ENCODING_PARAM,
            opt::AV_OPT_SERIALIZE_SKIP_DEFAULTS,
            b'=',
            b':',
        ),
        (opt::AV_OPT_FLAG_READONLY, 0, b'=', b':'),
        (
            opt::AV_OPT_FLAG_READONLY,
            opt::AV_OPT_SERIALIZE_OPT_FLAGS_EXACT,
            b'=',
            b':',
        ),
        (
            opt::AV_OPT_FLAG_ENCODING_PARAM,
            opt::AV_OPT_SERIALIZE_OPT_FLAGS_EXCLUDE,
            b'=',
            b':',
        ),
        (0, opt::AV_OPT_SERIALIZE_OPT_FLAGS_EXCLUDE, b'=', b':'),
        (0, 0, 0, b':'),
        (0, 0, b'=', b'='),
        (0, 0, b'\\', b':'),
        (0, 0, b'=', b'\\'),
    ] {
        calls.push((
            opt_flags,
            flags,
            key_val_sep,
            pairs_sep,
            object.serialize(opt_flags, flags, key_val_sep, pairs_sep),
        ));
    }
    let mut object = probe();
    object.set(b"name", Some(b"x=y:z\\w"), 0).unwrap();
    object
        .set_int(b"ci", 9, opt::AV_OPT_SEARCH_CHILDREN)
        .unwrap();
    calls.push((
        0,
        opt::AV_OPT_SERIALIZE_SEARCH_CHILDREN,
        b'=',
        b':',
        object.serialize(0, opt::AV_OPT_SERIALIZE_SEARCH_CHILDREN, b'=', b':'),
    ));
    calls.push((
        0,
        opt::AV_OPT_SERIALIZE_SEARCH_CHILDREN | opt::AV_OPT_SERIALIZE_SKIP_DEFAULTS,
        b'=',
        b':',
        object.serialize(
            0,
            opt::AV_OPT_SERIALIZE_SEARCH_CHILDREN | opt::AV_OPT_SERIALIZE_SKIP_DEFAULTS,
            b'=',
            b':',
        ),
    ));
    object.set_int(b"i", 3, 0).unwrap();
    calls.push((
        opt::AV_OPT_FLAG_ENCODING_PARAM,
        0,
        b'=',
        b':',
        object.serialize(opt::AV_OPT_FLAG_ENCODING_PARAM, 0, b'=', b':'),
    ));
    calls.push((
        opt::AV_OPT_FLAG_ENCODING_PARAM,
        opt::AV_OPT_SERIALIZE_OPT_FLAGS_EXACT,
        b'=',
        b':',
        object.serialize(
            opt::AV_OPT_FLAG_ENCODING_PARAM,
            opt::AV_OPT_SERIALIZE_OPT_FLAGS_EXACT,
            b'=',
            b':',
        ),
    ));
    let array_object = array();
    calls.push((0, 0, b'=', b':', array_object.serialize(0, 0, b'=', b':')));
    calls.push((
        0,
        opt::AV_OPT_SERIALIZE_SKIP_DEFAULTS,
        b'=',
        b':',
        array_object.serialize(0, opt::AV_OPT_SERIALIZE_SKIP_DEFAULTS, b'=', b':'),
    ));

    let serialize_records = cases("optserialize");
    assert_eq!(serialize_records.len(), calls.len());
    for (fields, (opt_flags, flags, key_val_sep, pairs_sep, expected)) in
        serialize_records.iter().zip(calls)
    {
        assert_eq!(fields[0].parse::<i32>(), Ok(opt_flags));
        assert_eq!(fields[1].parse::<i32>(), Ok(flags));
        assert_eq!(fields[2].parse::<u8>(), Ok(key_val_sep));
        assert_eq!(fields[3].parse::<u8>(), Ok(pairs_sep));
        match expected {
            Ok(actual) => {
                assert_eq!(fields[4], "0");
                assert_eq!(actual, hex_field(fields[5]));
            }
            Err(error) => assert_eq!(fields[4].parse::<i32>(), Ok(error)),
        }
    }
}

#[test]
fn imgutils_max_steps_match_the_compiled_original() {
    let records = cases("imgsteps");
    assert!(!records.is_empty(), "no imgsteps records");
    for fields in records {
        let fmt: i32 = fields[0].parse().unwrap();
        let desc = pixdesc::av_pix_fmt_desc_get(fmt).unwrap();
        let actual = imgutils::av_image_fill_max_pixsteps(desc);
        let expected_steps: [i32; 4] = std::array::from_fn(|i| fields[1 + i].parse().unwrap());
        let expected_comps: [i32; 4] = std::array::from_fn(|i| fields[5 + i].parse().unwrap());
        assert_eq!(
            actual.max_pixsteps, expected_steps,
            "steps for format {fmt}"
        );
        assert_eq!(
            actual.max_pixstep_comps, expected_comps,
            "components for format {fmt}"
        );
    }
}

#[test]
fn imgutils_linesizes_match_the_compiled_original() {
    let records = cases("imgfilllines");
    assert!(!records.is_empty(), "no imgfilllines records");
    for fields in records {
        let fmt: i32 = fields[0].parse().unwrap();
        let width: i32 = fields[1].parse().unwrap();
        let expected_ret: i32 = fields[2].parse().unwrap();
        let expected: [i32; 4] = std::array::from_fn(|i| fields[3 + i].parse().unwrap());
        let actual = imgutils::av_image_fill_linesizes(fmt, width);
        if expected_ret < 0 {
            assert_eq!(actual, Err(expected_ret), "fill lines for {fmt}/{width}");
        } else {
            assert_eq!(actual, Ok(expected), "fill lines for {fmt}/{width}");
        }
    }

    for fields in cases("imglinesize") {
        let fmt: i32 = fields[0].parse().unwrap();
        let width: i32 = fields[1].parse().unwrap();
        let plane: i32 = fields[2].parse().unwrap();
        let expected: i32 = fields[3].parse().unwrap();
        let actual = imgutils::av_image_get_linesize(fmt, width, plane);
        if expected < 0 {
            assert_eq!(actual, Err(expected), "line size for {fmt}/{width}/{plane}");
        } else {
            assert_eq!(actual, Ok(expected), "line size for {fmt}/{width}/{plane}");
        }
    }
}

#[test]
fn imgutils_plane_sizes_match_the_compiled_original() {
    let records = cases("imgplanesizes");
    assert!(!records.is_empty(), "no imgplanesizes records");
    for fields in records {
        let fmt: i32 = fields[0].parse().unwrap();
        let width: i32 = fields[1].parse().unwrap();
        let height: i32 = fields[2].parse().unwrap();
        let expected_ret: i32 = fields[4].parse().unwrap();
        let linesizes: [i64; 4] = std::array::from_fn(|i| fields[5 + i].parse().unwrap());
        let expected: [usize; 4] = std::array::from_fn(|i| fields[9 + i].parse().unwrap());
        let actual = imgutils::av_image_fill_plane_sizes(fmt, height, &linesizes);
        if expected_ret < 0 {
            assert_eq!(
                actual,
                Err(expected_ret),
                "plane sizes for {fmt}/{width}/{height}"
            );
        } else {
            assert_eq!(
                actual,
                Ok(expected),
                "plane sizes for {fmt}/{width}/{height}"
            );
        }
    }
}

#[test]
fn imgutils_pointers_and_allocation_match_the_compiled_original() {
    let records = cases("imgpointers");
    assert!(!records.is_empty(), "no imgpointers records");
    for fields in records {
        let fmt: i32 = fields[0].parse().unwrap();
        let width: i32 = fields[1].parse().unwrap();
        let height: i32 = fields[2].parse().unwrap();
        let expected_ret: i32 = fields[3].parse().unwrap();
        let offsets: [i64; 4] = std::array::from_fn(|i| fields[4 + i].parse().unwrap());
        if expected_ret <= 0 || offsets.iter().all(|&offset| offset < 0) {
            continue;
        }
        let mut buffer = vec![0u8; expected_ret as usize];
        let linesizes = imgutils::av_image_fill_linesizes(fmt, width).unwrap();
        let actual =
            imgutils::av_image_fill_pointers(Some(&mut buffer), fmt, height, &linesizes).unwrap();
        assert_eq!(
            actual.size(),
            expected_ret,
            "pointer size for {fmt}/{width}"
        );
        let plane_count = offsets.iter().take_while(|&&offset| offset >= 0).count();
        assert_eq!(actual.planes().len(), plane_count);
        for index in 0..plane_count {
            let end = offsets[index + 1..]
                .iter()
                .find(|&&offset| offset >= 0)
                .copied()
                .unwrap_or(expected_ret as i64);
            assert_eq!(
                actual.planes()[index].len() as i64,
                end - offsets[index],
                "plane {index} length for {fmt}/{width}/{height}"
            );
        }
    }

    let records = cases("imgalloc");
    assert!(!records.is_empty(), "no imgalloc records");
    for fields in records {
        let fmt: i32 = fields[0].parse().unwrap();
        let width: i32 = fields[1].parse().unwrap();
        let height: i32 = fields[2].parse().unwrap();
        let align: i32 = fields[3].parse().unwrap();
        let expected_ret: i32 = fields[4].parse().unwrap();
        let expected_lines: [i32; 4] = std::array::from_fn(|i| fields[5 + i].parse().unwrap());
        let offsets: [i64; 4] = std::array::from_fn(|i| fields[9 + i].parse().unwrap());
        let actual = imgutils::av_image_alloc(width, height, fmt, align);
        if expected_ret < 0 {
            assert_eq!(
                actual.err(),
                Some(expected_ret),
                "allocation error for {fmt}/{width}x{height}/{align}"
            );
            continue;
        }
        let buffer = actual.unwrap();
        assert_eq!(buffer.size(), expected_ret);
        assert_eq!(buffer.linesizes(), expected_lines);
        assert_eq!(buffer.data().len(), expected_ret as usize + align as usize);
        let plane_count = offsets.iter().take_while(|&&offset| offset >= 0).count();
        let planes = buffer.planes();
        assert_eq!(planes.len(), plane_count);
        for index in 0..plane_count {
            let end = offsets[index + 1..]
                .iter()
                .find(|&&offset| offset >= 0)
                .copied()
                .unwrap_or(expected_ret as i64);
            assert_eq!(
                planes[index].len() as i64,
                end - offsets[index],
                "allocated plane {index} length for {fmt}/{width}x{height}/{align}"
            );
        }
    }
}

#[test]
fn imgutils_buffer_sizes_checks_and_sar_match_the_compiled_original() {
    let records = cases("imgbufsize");
    assert!(!records.is_empty(), "no imgbufsize records");
    for fields in records {
        let fmt: i32 = fields[0].parse().unwrap();
        let width: i32 = fields[1].parse().unwrap();
        let height: i32 = fields[2].parse().unwrap();
        let align: i32 = fields[3].parse().unwrap();
        let expected: i32 = fields[4].parse().unwrap();
        let actual = imgutils::av_image_get_buffer_size(fmt, width, height, align);
        if expected < 0 {
            assert_eq!(
                actual,
                Err(expected),
                "buffer size for {fmt}/{width}/{height}"
            );
        } else {
            assert_eq!(
                actual,
                Ok(expected),
                "buffer size for {fmt}/{width}/{height}"
            );
        }
    }

    let records = cases("imgcheck");
    assert!(!records.is_empty(), "no imgcheck records");
    for fields in records {
        let width: u32 = fields[0].parse().unwrap();
        let height: u32 = fields[1].parse().unwrap();
        let max_pixels: i64 = fields[2].parse().unwrap();
        let fmt: i32 = fields[3].parse().unwrap();
        let expected: i32 = fields[4].parse().unwrap();
        let actual = imgutils::av_image_check_size2(width, height, max_pixels, fmt);
        if expected < 0 {
            assert_eq!(actual, Err(expected), "size check for {width}x{height}");
        } else {
            assert_eq!(actual, Ok(()), "size check for {width}x{height}");
        }
    }

    let records = cases("imgsar");
    assert!(!records.is_empty(), "no imgsar records");
    for fields in records {
        let width: u32 = fields[0].parse().unwrap();
        let height: u32 = fields[1].parse().unwrap();
        let num: i32 = fields[2].parse().unwrap();
        let den: i32 = fields[3].parse().unwrap();
        let expected: i32 = fields[4].parse().unwrap();
        let sar = rational::Rational { num, den };
        let actual = imgutils::av_image_check_sar(width, height, sar);
        if expected < 0 {
            assert_eq!(actual, Err(expected), "SAR check for {num}/{den}");
        } else {
            assert_eq!(actual, Ok(()), "SAR check for {num}/{den}");
        }
    }
}

fn fnv1a(bytes: &[u8]) -> u64 {
    let mut hash = 1_469_598_103_934_665_603_u64;
    for &byte in bytes {
        hash ^= u64::from(byte);
        hash = hash.wrapping_mul(1_099_511_628_211);
    }
    hash
}

fn hash_field(text: &str) -> u64 {
    u64::from_str_radix(text, 16).unwrap()
}

fn pattern(size: usize) -> Vec<u8> {
    (0..size).map(|index| (index * 37 + 11) as u8).collect()
}

#[test]
fn imgutils_copy_and_fill_match_the_compiled_original() {
    let records = cases("imgcopy");
    assert!(!records.is_empty(), "no imgcopy records");
    for fields in records {
        let fmt: i32 = fields[0].parse().unwrap();
        let width: i32 = fields[1].parse().unwrap();
        let height: i32 = fields[2].parse().unwrap();
        let align: i32 = fields[3].parse().unwrap();
        let size: usize = fields[5].parse().unwrap();
        let expected_dst = hash_field(fields[6]);
        let expected_uc = hash_field(fields[7]);
        let expected_copy2 = hash_field(fields[8]);

        let mut src = pattern(size);
        let src_arrays =
            imgutils::av_image_fill_arrays(Some(&mut src), fmt, width, height, align).unwrap();
        let src_lines = src_arrays.linesizes();
        let src_planes: Vec<&[u8]> = src_arrays.planes().iter().map(|plane| &**plane).collect();

        let mut dst = vec![0xAA; size];
        let mut dst_arrays =
            imgutils::av_image_fill_arrays(Some(&mut dst), fmt, width, height, align).unwrap();
        imgutils::av_image_copy(
            dst_arrays.planes_mut(),
            &src_lines,
            &src_planes,
            &src_lines,
            fmt,
            width,
            height,
        )
        .unwrap();
        drop(dst_arrays);
        assert_eq!(fnv1a(&dst), expected_dst, "copy {fmt}/{width}x{height}");

        let mut uc = vec![0xAA; size];
        let mut uc_arrays =
            imgutils::av_image_fill_arrays(Some(&mut uc), fmt, width, height, align).unwrap();
        let src_lines64: [i64; 4] = src_lines.map(i64::from);
        let uc_lines: [i64; 4] = uc_arrays.linesizes().map(i64::from);
        imgutils::av_image_copy_uc_from(
            uc_arrays.planes_mut(),
            &uc_lines,
            &src_planes,
            &src_lines64,
            fmt,
            width,
            height,
        )
        .unwrap();
        drop(uc_arrays);
        assert_eq!(fnv1a(&uc), expected_uc, "uc copy {fmt}/{width}x{height}");

        let mut copy2 = vec![0xAA; size];
        let mut copy2_arrays =
            imgutils::av_image_fill_arrays(Some(&mut copy2), fmt, width, height, align).unwrap();
        imgutils::av_image_copy2(
            copy2_arrays.planes_mut(),
            &src_lines,
            &src_planes,
            &src_lines,
            fmt,
            width,
            height,
        )
        .unwrap();
        drop(copy2_arrays);
        assert_eq!(
            fnv1a(&copy2),
            expected_copy2,
            "copy2 {fmt}/{width}x{height}"
        );

        assert_eq!(src_arrays.size(), fields[4].parse::<i32>().unwrap());
    }

    for fields in cases("imgcopybuf") {
        let fmt: i32 = fields[0].parse().unwrap();
        let width: i32 = fields[1].parse().unwrap();
        let height: i32 = fields[2].parse().unwrap();
        let align: i32 = fields[3].parse().unwrap();
        let expected_ret: i32 = fields[4].parse().unwrap();
        let size: usize = fields[5].parse().unwrap();
        let expected_hash = hash_field(fields[6]);
        let mut src = pattern(size);
        let src_arrays =
            imgutils::av_image_fill_arrays(Some(&mut src), fmt, width, height, align).unwrap();
        let src_lines = src_arrays.linesizes();
        let src_planes: Vec<&[u8]> = src_arrays.planes().iter().map(|plane| &**plane).collect();
        let mut packed = vec![0xAA; size];
        let ret = imgutils::av_image_copy_to_buffer(
            &mut packed,
            &src_planes,
            &src_lines,
            fmt,
            width,
            height,
            align,
        )
        .unwrap();
        assert_eq!(ret, expected_ret);
        assert_eq!(
            fnv1a(&packed),
            expected_hash,
            "packed {fmt}/{width}x{height}"
        );
    }

    for fields in cases("imgfillcolor") {
        let fmt: i32 = fields[0].parse().unwrap();
        let width: i32 = fields[1].parse().unwrap();
        let height: i32 = fields[2].parse().unwrap();
        let align: i32 = fields[3].parse().unwrap();
        let expected_ret: i32 = fields[4].parse().unwrap();
        let expected_hash = hash_field(fields[5]);
        let size = imgutils::av_image_get_buffer_size(fmt, width, height, align).unwrap();
        let mut buffer = vec![0xAA; size as usize];
        let mut arrays =
            imgutils::av_image_fill_arrays(Some(&mut buffer), fmt, width, height, align).unwrap();
        let lines = arrays.linesizes().map(i64::from);
        imgutils::av_image_fill_color(
            arrays.planes_mut(),
            &lines,
            fmt,
            &[0x11, 0x22, 0x33, 0x44],
            width,
            height,
            0,
        )
        .unwrap();
        assert_eq!(expected_ret, 0);
        drop(arrays);
        assert_eq!(
            fnv1a(&buffer),
            expected_hash,
            "fill color {fmt}/{width}x{height}"
        );
    }

    for fields in cases("imgfillblack") {
        let fmt: i32 = fields[0].parse().unwrap();
        let width: i32 = fields[1].parse().unwrap();
        let height: i32 = fields[2].parse().unwrap();
        let align: i32 = fields[3].parse().unwrap();
        let range: i32 = fields[4].parse().unwrap();
        let expected_ret: i32 = fields[5].parse().unwrap();
        let expected_hash = hash_field(fields[6]);
        let size = imgutils::av_image_get_buffer_size(fmt, width, height, align).unwrap();
        let mut buffer = vec![0xAA; size as usize];
        let mut arrays =
            imgutils::av_image_fill_arrays(Some(&mut buffer), fmt, width, height, align).unwrap();
        let lines = arrays.linesizes().map(i64::from);
        imgutils::av_image_fill_black(arrays.planes_mut(), &lines, fmt, range, width, height)
            .unwrap();
        assert_eq!(expected_ret, 0);
        drop(arrays);
        assert_eq!(
            fnv1a(&buffer),
            expected_hash,
            "fill black {fmt}/{width}x{height}"
        );
    }

    for fields in cases("imgfillarrays") {
        let fmt: i32 = fields[0].parse().unwrap();
        let width: i32 = fields[1].parse().unwrap();
        let height: i32 = fields[2].parse().unwrap();
        let align: i32 = fields[3].parse().unwrap();
        let expected_ret: i32 = fields[4].parse().unwrap();
        let expected_lines: [i32; 4] = std::array::from_fn(|i| fields[5 + i].parse().unwrap());
        let offsets: [i64; 4] = std::array::from_fn(|i| fields[9 + i].parse().unwrap());
        if expected_ret < 0 {
            continue;
        }
        let mut buffer = vec![0u8; expected_ret as usize];
        let arrays =
            imgutils::av_image_fill_arrays(Some(&mut buffer), fmt, width, height, align).unwrap();
        assert_eq!(arrays.size(), expected_ret);
        assert_eq!(arrays.linesizes(), expected_lines);
        let plane_count = offsets.iter().take_while(|&&offset| offset >= 0).count();
        assert_eq!(arrays.planes().len(), plane_count);
        for index in 0..plane_count {
            let end = offsets[index + 1..]
                .iter()
                .find(|&&offset| offset >= 0)
                .copied()
                .unwrap_or(expected_ret as i64);
            assert_eq!(
                arrays.planes()[index].len() as i64,
                end - offsets[index],
                "filled array plane {index} for {fmt}/{width}x{height}"
            );
        }
    }

    for fields in cases("imgcopyplane") {
        let expected_dst = hash_field(fields[0]);
        let expected_uc = hash_field(fields[1]);
        let src = pattern(64);
        let mut dst = vec![0xAA; 64];
        let mut uc = vec![0xAA; 64];
        imgutils::av_image_copy_plane(&mut dst, 8, &src, 7, 5, 4).unwrap();
        imgutils::av_image_copy_plane_uc_from(&mut uc, 8, &src, 7, 5, 4).unwrap();
        assert_eq!(fnv1a(&dst), expected_dst);
        assert_eq!(fnv1a(&uc), expected_uc);
    }

    for fields in cases("imgputpal") {
        let fmt: i32 = fields[0].parse().unwrap();
        let expected_ret: i32 = fields[1].parse().unwrap();
        let mut pal = [0xAAAA_AAAAu32; 256];
        let actual = imgutils::avpriv_set_systematic_pal2(&mut pal, fmt);
        if expected_ret < 0 {
            assert_eq!(actual, Err(expected_ret));
            continue;
        }
        actual.unwrap();
        let bytes: Vec<u8> = pal.iter().flat_map(|value| value.to_ne_bytes()).collect();
        assert_eq!(fnv1a(&bytes), hash_field(fields[2]), "palette {fmt}");
    }
}

fn buffer_pattern(size: usize) -> Vec<u8> {
    (0..size).map(|index| (index * 7 + 3) as u8).collect()
}

#[test]
fn buffer_alloc_create_and_ref_match_the_compiled_original() {
    for fields in cases("bufalloc") {
        let size: usize = fields[0].parse().unwrap();
        let expected_count: usize = fields[1].parse().unwrap();
        let expected_writable: i32 = fields[2].parse().unwrap();
        let buffer = buffer::av_buffer_alloc(size).unwrap();
        assert_eq!(buffer.size(), size);
        assert_eq!(buffer::av_buffer_get_ref_count(&buffer), expected_count);
        assert_eq!(i32::from(buffer.is_writable()), expected_writable);
    }

    for fields in cases("bufallocz") {
        let size: usize = fields[0].parse().unwrap();
        let expected_count: usize = fields[1].parse().unwrap();
        let expected_writable: i32 = fields[2].parse().unwrap();
        let expected_zeroed: i32 = fields[3].parse().unwrap();
        let buffer = buffer::av_buffer_allocz(size).unwrap();
        assert_eq!(buffer.size(), size);
        assert_eq!(buffer::av_buffer_get_ref_count(&buffer), expected_count);
        assert_eq!(i32::from(buffer.is_writable()), expected_writable);
        assert_eq!(
            i32::from(buffer.data().iter().all(|&byte| byte == 0)),
            expected_zeroed
        );
    }

    for fields in cases("bufcreate") {
        let size: usize = fields[0].parse().unwrap();
        let expected_count: usize = fields[1].parse().unwrap();
        let expected_writable: i32 = fields[2].parse().unwrap();
        let expected_opaque: i32 = fields[3].parse().unwrap();
        let marker: buffer::BufferOpaque = Arc::new(());
        let buffer = buffer::av_buffer_create(buffer_pattern(size), 0, Some(marker), None);
        assert_eq!(buffer.size(), size);
        assert_eq!(buffer::av_buffer_get_ref_count(&buffer), expected_count);
        assert_eq!(i32::from(buffer.is_writable()), expected_writable);
        assert_eq!(
            i32::from(buffer::av_buffer_get_opaque(&buffer).is_some()),
            expected_opaque
        );
    }

    for fields in cases("bufcreatefree") {
        let expected_frees: usize = fields[0].parse().unwrap();
        let releases = Arc::new(AtomicUsize::new(0));
        let release_count = Arc::clone(&releases);
        let buffer = buffer::av_buffer_create(
            buffer_pattern(16),
            0,
            None,
            Some(Box::new(move || {
                release_count.fetch_add(1, Ordering::SeqCst);
            })),
        );
        assert_eq!(releases.load(Ordering::SeqCst), 0);
        drop(buffer);
        assert_eq!(releases.load(Ordering::SeqCst), expected_frees);
    }

    for fields in cases("bufreadonly") {
        let expected_before: i32 = fields[0].parse().unwrap();
        let expected_ret: i32 = fields[1].parse().unwrap();
        let expected_after: i32 = fields[2].parse().unwrap();
        let expected_count: usize = fields[3].parse().unwrap();
        let expected_hash = hash_field(fields[4]);
        let mut buffer = buffer::av_buffer_create(
            buffer_pattern(8),
            buffer::AV_BUFFER_FLAG_READONLY,
            None,
            None,
        );
        assert_eq!(i32::from(buffer.is_writable()), expected_before);
        let ret = buffer::av_buffer_make_writable(&mut buffer);
        assert_eq!(i32::from(ret.is_ok()), i32::from(expected_ret == 0));
        assert_eq!(i32::from(buffer.is_writable()), expected_after);
        assert_eq!(buffer::av_buffer_get_ref_count(&buffer), expected_count);
        assert_eq!(fnv1a(buffer.data()), expected_hash);
    }

    for fields in cases("bufref") {
        let expected_first: usize = fields[0].parse().unwrap();
        let expected_second: usize = fields[1].parse().unwrap();
        let expected_first_writable: i32 = fields[2].parse().unwrap();
        let expected_second_writable: i32 = fields[3].parse().unwrap();
        let first = buffer::av_buffer_alloc(8).unwrap();
        let second = buffer::av_buffer_ref(&first);
        assert_eq!(buffer::av_buffer_get_ref_count(&first), expected_first);
        assert_eq!(buffer::av_buffer_get_ref_count(&second), expected_second);
        assert_eq!(i32::from(first.is_writable()), expected_first_writable);
        assert_eq!(i32::from(second.is_writable()), expected_second_writable);
    }

    for fields in cases("bufrefdrop") {
        let expected_count: usize = fields[0].parse().unwrap();
        let expected_writable: i32 = fields[1].parse().unwrap();
        let first = buffer::av_buffer_alloc(8).unwrap();
        drop(buffer::av_buffer_ref(&first));
        assert_eq!(buffer::av_buffer_get_ref_count(&first), expected_count);
        assert_eq!(i32::from(first.is_writable()), expected_writable);
    }

    for fields in cases("bufmakewritable") {
        let expected_ret: i32 = fields[0].parse().unwrap();
        let expected_first: usize = fields[1].parse().unwrap();
        let expected_second: usize = fields[2].parse().unwrap();
        let expected_different: i32 = fields[3].parse().unwrap();
        let expected_first_hash = hash_field(fields[4]);
        let expected_second_hash = hash_field(fields[5]);
        let first = buffer::av_buffer_create(buffer_pattern(8), 0, None, None);
        let mut second = buffer::av_buffer_ref(&first);
        let ret = buffer::av_buffer_make_writable(&mut second);
        assert_eq!(i32::from(ret.is_ok()), i32::from(expected_ret == 0));
        assert_eq!(buffer::av_buffer_get_ref_count(&first), expected_first);
        assert_eq!(buffer::av_buffer_get_ref_count(&second), expected_second);
        assert_eq!(
            i32::from(!first.is_same_buffer(&second)),
            expected_different
        );
        assert_eq!(fnv1a(first.data()), expected_first_hash);
        assert_eq!(fnv1a(second.data()), expected_second_hash);
    }
}

#[test]
fn buffer_realloc_and_replace_match_the_compiled_original() {
    for fields in cases("bufrealloc") {
        let case = fields[0];
        let expected_ret: i32 = fields[1].parse().unwrap();
        let expected_size: usize = fields[2].parse().unwrap();
        let expected_hash = hash_field(fields[3]);
        assert_eq!(expected_ret, 0);
        match case {
            "null" => {
                let mut option = None;
                buffer::av_buffer_realloc(&mut option, 10).unwrap();
                let buffer = option.as_mut().unwrap();
                buffer
                    .data_mut()
                    .unwrap()
                    .copy_from_slice(&buffer_pattern(10));
                assert_eq!(buffer.size(), expected_size);
                assert_eq!(fnv1a(buffer.data()), expected_hash);
            }
            "grow" => {
                let mut option = None;
                buffer::av_buffer_realloc(&mut option, 10).unwrap();
                option
                    .as_mut()
                    .unwrap()
                    .data_mut()
                    .unwrap()
                    .copy_from_slice(&buffer_pattern(10));
                buffer::av_buffer_realloc(&mut option, 20).unwrap();
                let buffer = option.as_ref().unwrap();
                assert_eq!(buffer.size(), expected_size);
                assert_eq!(fnv1a(&buffer.data()[..10]), expected_hash);
            }
            "shrink" => {
                let mut option = None;
                buffer::av_buffer_realloc(&mut option, 10).unwrap();
                option
                    .as_mut()
                    .unwrap()
                    .data_mut()
                    .unwrap()
                    .copy_from_slice(&buffer_pattern(10));
                buffer::av_buffer_realloc(&mut option, 4).unwrap();
                let buffer = option.as_ref().unwrap();
                assert_eq!(buffer.size(), expected_size);
                assert_eq!(fnv1a(buffer.data()), expected_hash);
            }
            "same" => {
                let mut option = None;
                buffer::av_buffer_realloc(&mut option, 4).unwrap();
                option
                    .as_mut()
                    .unwrap()
                    .data_mut()
                    .unwrap()
                    .copy_from_slice(&buffer_pattern(4));
                buffer::av_buffer_realloc(&mut option, 4).unwrap();
                let buffer = option.as_ref().unwrap();
                assert_eq!(buffer.size(), expected_size);
                assert_eq!(fnv1a(buffer.data()), expected_hash);
            }
            "shared" => {
                let expected_shared_hash = hash_field(fields[4]);
                let mut option = None;
                buffer::av_buffer_realloc(&mut option, 10).unwrap();
                option
                    .as_mut()
                    .unwrap()
                    .data_mut()
                    .unwrap()
                    .copy_from_slice(&buffer_pattern(10));
                let shared = buffer::av_buffer_ref(option.as_ref().unwrap());
                buffer::av_buffer_realloc(&mut option, 20).unwrap();
                let buffer = option.as_ref().unwrap();
                assert_eq!(buffer.size(), expected_size);
                assert_eq!(fnv1a(&buffer.data()[..10]), expected_hash);
                assert_eq!(fnv1a(shared.data()), expected_shared_hash);
            }
            "create" => {
                let mut option = Some(buffer::av_buffer_create(buffer_pattern(6), 0, None, None));
                buffer::av_buffer_realloc(&mut option, 10).unwrap();
                let buffer = option.as_ref().unwrap();
                assert_eq!(buffer.size(), expected_size);
                assert_eq!(fnv1a(&buffer.data()[..6]), expected_hash);
            }
            other => panic!("unknown bufrealloc case {other}"),
        }
    }

    for fields in cases("bufreplace") {
        match fields[0] {
            "cross" => {
                let expected_ret: i32 = fields[1].parse().unwrap();
                let expected_same: i32 = fields[2].parse().unwrap();
                let expected_first: usize = fields[3].parse().unwrap();
                let expected_second: usize = fields[4].parse().unwrap();
                let expected_hash = hash_field(fields[5]);
                let mut first = buffer::av_buffer_alloc(4).unwrap();
                first
                    .data_mut()
                    .unwrap()
                    .copy_from_slice(&buffer_pattern(4));
                let second = buffer::av_buffer_create(buffer_pattern(8), 0, None, None);
                let mut dst = Some(first);
                buffer::av_buffer_replace(&mut dst, Some(&second));
                assert_eq!(expected_ret, 0);
                assert_eq!(
                    i32::from(dst.as_ref().unwrap().is_same_buffer(&second)),
                    expected_same
                );
                assert_eq!(buffer::av_buffer_get_ref_count(&second), expected_first);
                assert_eq!(
                    buffer::av_buffer_get_ref_count(dst.as_ref().unwrap()),
                    expected_second
                );
                assert_eq!(fnv1a(dst.as_ref().unwrap().data()), expected_hash);
            }
            "same" => {
                let expected_ret: i32 = fields[1].parse().unwrap();
                let expected_same: i32 = fields[2].parse().unwrap();
                let expected_first: usize = fields[3].parse().unwrap();
                let expected_second: usize = fields[4].parse().unwrap();
                let second = buffer::av_buffer_create(buffer_pattern(8), 0, None, None);
                let mut dst = Some(buffer::av_buffer_ref(&second));
                buffer::av_buffer_replace(&mut dst, Some(&second));
                assert_eq!(expected_ret, 0);
                assert_eq!(
                    i32::from(dst.as_ref().unwrap().is_same_buffer(&second)),
                    expected_same
                );
                assert_eq!(
                    buffer::av_buffer_get_ref_count(dst.as_ref().unwrap()),
                    expected_first
                );
                assert_eq!(buffer::av_buffer_get_ref_count(&second), expected_second);
            }
            "null" => {
                let expected_ret: i32 = fields[1].parse().unwrap();
                let expected_null: i32 = fields[2].parse().unwrap();
                let mut dst = Some(buffer::av_buffer_alloc(4).unwrap());
                buffer::av_buffer_replace(&mut dst, None);
                assert_eq!(expected_ret, 0);
                assert_eq!(i32::from(dst.is_none()), expected_null);
            }
            other => panic!("unknown bufreplace case {other}"),
        }
    }
}

#[test]
fn buffer_pool_matches_the_compiled_original() {
    let pool_records = cases("bufpool");
    let reuse_records = cases("bufpoolreuse");
    let uninit_records = cases("bufpooluninit");
    let freed_records = cases("bufpoolfreed");
    assert_eq!(pool_records.len(), 1);
    assert_eq!(reuse_records.len(), 1);
    assert_eq!(uninit_records.len(), 1);
    assert_eq!(freed_records.len(), 2);

    let fields = &pool_records[0];
    let expected_allocs: usize = fields[0].parse().unwrap();
    let expected_count: usize = fields[1].parse().unwrap();
    let expected_writable: i32 = fields[2].parse().unwrap();
    let expected_opaque: i32 = fields[3].parse().unwrap();

    let allocs = Arc::new(AtomicUsize::new(0));
    let frees = Arc::new(AtomicUsize::new(0));
    let marker: buffer::BufferOpaque = Arc::new("pool".to_string());
    let alloc_counter = Arc::clone(&allocs);
    let alloc_marker = Arc::clone(&marker);
    let free_counter = Arc::clone(&frees);
    let pool = buffer::av_buffer_pool_init2(
        64,
        Some(Arc::clone(&marker)),
        Some(Box::new(move |size, _pool_opaque| {
            alloc_counter.fetch_add(1, Ordering::SeqCst);
            Some((vec![0; size], Some(Arc::clone(&alloc_marker))))
        })),
        Some(Box::new(move || {
            free_counter.fetch_add(1, Ordering::SeqCst);
        })),
    );
    let mut first = buffer::av_buffer_pool_get(&pool).unwrap();
    let second = buffer::av_buffer_pool_get(&pool).unwrap();
    assert_eq!(allocs.load(Ordering::SeqCst), expected_allocs);
    assert_eq!(buffer::av_buffer_get_ref_count(&first), expected_count);
    assert_eq!(i32::from(first.is_writable()), expected_writable);
    assert_eq!(
        i32::from(buffer::av_buffer_pool_buffer_get_opaque(&first).is_some()),
        expected_opaque
    );

    first
        .data_mut()
        .unwrap()
        .copy_from_slice(&buffer_pattern(64));
    let first_pointer = first.data().as_ptr();
    drop(first);
    let third = buffer::av_buffer_pool_get(&pool).unwrap();
    let fields = &reuse_records[0];
    assert_eq!(
        allocs.load(Ordering::SeqCst),
        fields[0].parse::<usize>().unwrap()
    );
    assert_eq!(
        i32::from(third.data().as_ptr() == first_pointer),
        fields[1].parse::<i32>().unwrap()
    );
    assert_eq!(
        buffer::av_buffer_get_ref_count(&third),
        fields[2].parse::<usize>().unwrap()
    );
    assert_eq!(fnv1a(third.data()), hash_field(fields[3]));

    buffer::av_buffer_pool_uninit(pool);
    let fields = &uninit_records[0];
    assert_eq!(
        frees.load(Ordering::SeqCst),
        fields[0].parse::<usize>().unwrap()
    );
    assert_eq!(1, fields[1].parse::<i32>().unwrap());
    drop(second);
    assert_eq!(
        frees.load(Ordering::SeqCst),
        freed_records[0][0].parse::<usize>().unwrap()
    );
    drop(third);
    assert_eq!(
        frees.load(Ordering::SeqCst),
        freed_records[1][0].parse::<usize>().unwrap()
    );
}

#[test]
fn buffer_default_pool_matches_the_compiled_original() {
    for fields in cases("bufpooldefault") {
        let expected_nonnull: i32 = fields[0].parse().unwrap();
        let expected_reused: i32 = fields[1].parse().unwrap();
        let expected_no_opaque: i32 = fields[2].parse().unwrap();
        let pool = buffer::av_buffer_pool_init(16);
        let first = buffer::av_buffer_pool_get(&pool).unwrap();
        let pointer = first.data().as_ptr();
        drop(first);
        let second = buffer::av_buffer_pool_get(&pool).unwrap();
        assert_eq!(1, expected_nonnull);
        assert_eq!(
            i32::from(second.data().as_ptr() == pointer),
            expected_reused
        );
        assert_eq!(
            i32::from(buffer::av_buffer_pool_buffer_get_opaque(&second).is_none()),
            expected_no_opaque
        );
        buffer::av_buffer_pool_uninit(pool);
    }
}

fn fifo_state(fifo: &fifo::Fifo, label: &str) -> i32 {
    let record = cases("fifostate")
        .into_iter()
        .find(|fields| fields[0] == label)
        .unwrap_or_else(|| panic!("no fifostate record for {label}"));
    let ret: i32 = record[1].parse().unwrap();
    assert_eq!(fifo.can_read(), record[2].parse::<usize>().unwrap());
    assert_eq!(fifo.can_write(), record[3].parse::<usize>().unwrap());
    let mut bytes = vec![0u8; fifo.can_read() * fifo.elem_size()];
    fifo::av_fifo_peek(fifo, &mut bytes, 0).unwrap();
    assert_eq!(hex_encode(&bytes), record.get(4).copied().unwrap_or(""));
    ret
}

fn fifo_ret(result: Result<(), i32>) -> i32 {
    result.err().unwrap_or(0)
}

fn fifo_case(kind: &'static str, label: &str) -> Vec<&'static str> {
    cases(kind)
        .into_iter()
        .find(|fields| fields[0] == label)
        .unwrap_or_else(|| panic!("no {kind} record for {label}"))
}

#[test]
fn fifo_matches_the_compiled_original() {
    for fields in cases("fifocreate") {
        let elem_size: usize = fields[1].parse().unwrap();
        let elems: usize = fields[2].parse().unwrap();
        let flags: u32 = fields[3].parse().unwrap();
        let expected_ok = fields[4] == "1";
        let created = fifo::av_fifo_alloc2(elems, elem_size, flags);
        assert_eq!(created.is_ok(), expected_ok, "fifocreate {}", fields[0]);
        if let Ok(fifo) = created {
            assert_eq!(
                fifo.can_read(),
                fields[5].parse::<usize>().unwrap(),
                "fifocreate {} can_read",
                fields[0]
            );
            assert_eq!(
                fifo.can_write(),
                fields[6].parse::<usize>().unwrap(),
                "fifocreate {} can_write",
                fields[0]
            );
            assert_eq!(
                fifo.elem_size(),
                fields[7].parse::<usize>().unwrap(),
                "fifocreate {} elem_size",
                fields[0]
            );
        }
    }

    let input: Vec<u8> = (0..64).map(|index| (index * 7 + 3) as u8).collect();
    let mut fifo = fifo::av_fifo_alloc2(4, 2, 0).unwrap();
    assert_eq!(
        fifo_ret(fifo::av_fifo_write(&mut fifo, &input[..6])),
        fifo_state(&fifo, "write3")
    );

    let record = fifo_case("fifopeek", "peek2");
    let mut peek = [0u8; 4];
    assert_eq!(
        fifo_ret(fifo::av_fifo_peek(&fifo, &mut peek, 1)),
        record[1].parse::<i32>().unwrap()
    );
    assert_eq!(hex_encode(&peek), record[4]);
    assert_eq!(fifo.can_read(), record[5].parse::<usize>().unwrap());
    assert_eq!(fifo.can_write(), record[6].parse::<usize>().unwrap());

    let mut out = [0u8; 2];
    assert_eq!(
        fifo_ret(fifo::av_fifo_read(&mut fifo, &mut out)),
        fifo_state(&fifo, "read1")
    );
    assert_eq!(
        fifo_ret(fifo::av_fifo_write(&mut fifo, &input[6..10])),
        fifo_state(&fifo, "write2wrap")
    );
    assert_eq!(
        fifo_ret(fifo::av_fifo_write(&mut fifo, &input[10..12])),
        fifo_state(&fifo, "writefull")
    );
    assert_eq!(
        fifo_ret(fifo::av_fifo_grow2(&mut fifo, 2)),
        fifo_state(&fifo, "grow2")
    );
    assert_eq!(
        fifo_ret(fifo::av_fifo_write(&mut fifo, &input[10..14])),
        fifo_state(&fifo, "writeaftergrow")
    );
    assert_eq!(
        fifo_ret(fifo::av_fifo_drain2(&mut fifo, 3)),
        fifo_state(&fifo, "drain3")
    );
    let mut all = [0u8; 16];
    let bytes = fifo.can_read() * fifo.elem_size();
    assert_eq!(
        fifo_ret(fifo::av_fifo_read(&mut fifo, &mut all[..bytes])),
        fifo_state(&fifo, "readall")
    );
    fifo::av_fifo_reset2(&mut fifo);
    assert_eq!(0, fifo_state(&fifo, "reset"));
    assert_eq!(cases("fifofreep")[0][0], "1");
    let mut freed = Some(fifo);
    fifo::av_fifo_freep2(&mut freed);
    assert!(freed.is_none());

    let mut fifo = fifo::av_fifo_alloc2(1, 3, fifo::AV_FIFO_FLAG_AUTO_GROW).unwrap();
    fifo::av_fifo_auto_grow_limit(&mut fifo, 4);
    assert_eq!(
        fifo_ret(fifo::av_fifo_write(&mut fifo, &input[..6])),
        fifo_state(&fifo, "autogrow2")
    );
    assert_eq!(
        fifo_ret(fifo::av_fifo_write(&mut fifo, &input[6..12])),
        fifo_state(&fifo, "autofill")
    );
    assert_eq!(
        fifo_ret(fifo::av_fifo_write(&mut fifo, &input[12..15])),
        fifo_state(&fifo, "autofull")
    );
    fifo::av_fifo_reset2(&mut fifo);
    assert_eq!(0, fifo_state(&fifo, "autoreset"));

    let mut limited = fifo::av_fifo_alloc2(1, 3, fifo::AV_FIFO_FLAG_AUTO_GROW).unwrap();
    fifo::av_fifo_auto_grow_limit(&mut limited, 2);
    assert_eq!(
        fifo_ret(fifo::av_fifo_write(&mut limited, &input[..9])),
        fifo_state(&limited, "autolimit")
    );

    let mut empty = fifo::av_fifo_alloc2(0, 2, 0).unwrap();
    assert_eq!(
        fifo_ret(fifo::av_fifo_write(&mut empty, &input[..2])),
        fifo_state(&empty, "zerowrite")
    );

    let mut invalid = fifo::av_fifo_alloc2(2, 2, 0).unwrap();
    let record = fifo_case("fifoinvalid", "emptyread");
    assert_eq!(
        fifo_ret(fifo::av_fifo_read(&mut invalid, &mut out)),
        record[1].parse::<i32>().unwrap()
    );
    assert_eq!(invalid.can_read(), record[2].parse::<usize>().unwrap());
    assert_eq!(invalid.can_write(), record[3].parse::<usize>().unwrap());
    fifo::av_fifo_write(&mut invalid, &input[..2]).unwrap();
    let record = fifo_case("fifoinvalid", "peekoffset");
    assert_eq!(
        fifo_ret(fifo::av_fifo_peek(&invalid, &mut out, 2)),
        record[1].parse::<i32>().unwrap()
    );
    assert_eq!(invalid.can_read(), record[2].parse::<usize>().unwrap());
    assert_eq!(invalid.can_write(), record[3].parse::<usize>().unwrap());

    let mut fifo = fifo::av_fifo_alloc2(4, 2, 0).unwrap();
    let mut next = 1u8;
    let mut calls = 0;
    let written = fifo::av_fifo_write_from_cb(&mut fifo, 4, |buf| {
        calls += 1;
        let bytes = buf.len().min(4);
        for byte in &mut buf[..bytes] {
            *byte = next;
            next = next.wrapping_add(1);
        }
        Ok(bytes)
    });
    let record = fifo_case("fifocbwrite", "ok");
    assert_eq!(
        written.as_ref().err().copied().unwrap_or(0),
        record[1].parse::<i32>().unwrap()
    );
    assert_eq!(written.unwrap(), record[2].parse::<usize>().unwrap());
    assert_eq!(calls, record[3].parse::<usize>().unwrap());
    assert_eq!(fifo.can_read(), record[4].parse::<usize>().unwrap());
    assert_eq!(fifo.can_write(), record[5].parse::<usize>().unwrap());
    assert_eq!(0, fifo_state(&fifo, "cbwrite"));

    let mut consumed = Vec::new();
    calls = 0;
    let read = fifo::av_fifo_read_to_cb(&mut fifo, 3, |buf| {
        calls += 1;
        consumed.extend_from_slice(&buf[..2]);
        Ok(2)
    });
    let record = fifo_case("fifocbread", "ok");
    assert_eq!(
        read.as_ref().err().copied().unwrap_or(0),
        record[1].parse::<i32>().unwrap()
    );
    assert_eq!(read.unwrap(), record[2].parse::<usize>().unwrap());
    assert_eq!(calls, record[3].parse::<usize>().unwrap());
    assert_eq!(fifo.can_read(), record[4].parse::<usize>().unwrap());
    assert_eq!(fifo.can_write(), record[5].parse::<usize>().unwrap());
    assert_eq!(fnv1a(&consumed), hash_field(record[6]));
    assert_eq!(0, fifo_state(&fifo, "cbread"));

    let mut peeked = Vec::new();
    calls = 0;
    let read = fifo::av_fifo_peek_to_cb(&fifo, 1, 0, |buf| {
        calls += 1;
        peeked.extend_from_slice(buf);
        Ok(2)
    });
    let record = fifo_case("fifocbpeek", "ok");
    assert_eq!(
        read.as_ref().err().copied().unwrap_or(0),
        record[1].parse::<i32>().unwrap()
    );
    assert_eq!(read.unwrap(), record[2].parse::<usize>().unwrap());
    assert_eq!(calls, record[3].parse::<usize>().unwrap());
    assert_eq!(fifo.can_read(), record[4].parse::<usize>().unwrap());
    assert_eq!(fifo.can_write(), record[5].parse::<usize>().unwrap());
    assert_eq!(fnv1a(&peeked), hash_field(record[6]));
    assert_eq!(0, fifo_state(&fifo, "cbpeek"));

    let mut fifo = fifo::av_fifo_alloc2(4, 2, 0).unwrap();
    let mut next = 1u8;
    let mut calls = 0;
    let written = fifo::av_fifo_write_from_cb(&mut fifo, 4, |buf| {
        if calls == 1 {
            return Err(error::AVERROR_EIO);
        }
        calls += 1;
        for byte in &mut buf[..4] {
            *byte = next;
            next = next.wrapping_add(1);
        }
        Ok(4)
    });
    let record = fifo_case("fifocbwrite", "err");
    assert_eq!(written.err(), Some(record[1].parse().unwrap()));
    assert_eq!(calls, record[3].parse::<usize>().unwrap());
    assert_eq!(fifo.can_read(), record[4].parse::<usize>().unwrap());
    assert_eq!(fifo.can_write(), record[5].parse::<usize>().unwrap());
    assert_eq!(
        fifo_state(&fifo, "cbwriteerr"),
        record[1].parse::<i32>().unwrap()
    );

    let mut fifo = fifo::av_fifo_alloc2(4, 2, 0).unwrap();
    fifo::av_fifo_write(&mut fifo, &input[..8]).unwrap();
    let mut consumed = Vec::new();
    let mut calls = 0;
    let read = fifo::av_fifo_read_to_cb(&mut fifo, 4, |buf| {
        if calls == 1 {
            return Err(error::AVERROR_EIO);
        }
        calls += 1;
        consumed.extend_from_slice(&buf[..2]);
        Ok(2)
    });
    let record = fifo_case("fifocbread", "err");
    assert_eq!(read.err(), Some(record[1].parse().unwrap()));
    assert_eq!(calls, record[3].parse::<usize>().unwrap());
    assert_eq!(fifo.can_read(), record[4].parse::<usize>().unwrap());
    assert_eq!(fifo.can_write(), record[5].parse::<usize>().unwrap());
    assert_eq!(fnv1a(&consumed), hash_field(record[6]));
    assert_eq!(
        fifo_state(&fifo, "cbreaderr"),
        record[1].parse::<i32>().unwrap()
    );
}

fn af_case(kind: &'static str, label: &str) -> Vec<&'static str> {
    cases(kind)
        .into_iter()
        .find(|fields| fields[0] == label)
        .unwrap_or_else(|| panic!("no {kind} record for {label}"))
}

fn af_plane_count(fmt: i32, channels: i32) -> usize {
    if samplefmt::av_sample_fmt_is_planar(fmt) != 0 {
        channels as usize
    } else {
        1
    }
}

fn af_sample_size(fmt: i32, channels: i32) -> usize {
    let bytes = samplefmt::av_get_bytes_per_sample(fmt) as usize;
    if samplefmt::av_sample_fmt_is_planar(fmt) != 0 {
        bytes
    } else {
        bytes * channels as usize
    }
}

fn af_source() -> Vec<Vec<u8>> {
    (0..8)
        .map(|plane| {
            (0..512)
                .map(|index| (plane * 53 + index * 17 + 3) as u8)
                .collect()
        })
        .collect()
}

fn af_hashes(record: &[&str], buffers: &[Vec<u8>], actual: usize, sample_size: usize) {
    for (index, buffer) in buffers.iter().enumerate() {
        assert_eq!(
            if actual == 0 {
                0
            } else {
                fnv1a(&buffer[..actual * sample_size])
            },
            hash_field(record[7 + index])
        );
    }
}

fn af_state(fifo: &audio_fifo::AudioFifo, fmt: i32, channels: i32, label: &str) -> i32 {
    let record = af_case("afstate", label);
    let ret: i32 = record[1].parse().unwrap();
    let actual: usize = record[4].parse().unwrap();
    assert_eq!(actual, record[5].parse::<usize>().unwrap());
    assert_eq!(fifo.size(), actual as i32);
    assert_eq!(fifo.space(), record[6].parse::<i32>().unwrap());

    let planes = af_plane_count(fmt, channels);
    let sample_size = af_sample_size(fmt, channels);
    let mut buffers = vec![vec![0u8; actual * sample_size]; planes];
    if actual > 0 {
        let mut slices: Vec<&mut [u8]> = buffers.iter_mut().map(Vec::as_mut_slice).collect();
        assert_eq!(fifo.peek(&mut slices, actual as i32), Ok(actual as i32));
    }
    af_hashes(&record, &buffers, actual, sample_size);
    ret
}

fn af_peek(fifo: &audio_fifo::AudioFifo, fmt: i32, channels: i32, label: &str) -> i32 {
    let record = af_case("afpeek", label);
    let ret: i32 = record[1].parse().unwrap();
    let request: i32 = record[2].parse().unwrap();
    let offset: i32 = record[3].parse().unwrap();
    let actual: usize = record[4].parse().unwrap();
    assert_eq!(fifo.size(), record[5].parse::<i32>().unwrap());
    assert_eq!(fifo.space(), record[6].parse::<i32>().unwrap());

    let planes = af_plane_count(fmt, channels);
    let sample_size = af_sample_size(fmt, channels);
    let mut buffers = vec![vec![0u8; actual * sample_size]; planes];
    let got = {
        let mut slices: Vec<&mut [u8]> = buffers.iter_mut().map(Vec::as_mut_slice).collect();
        fifo.peek_at(&mut slices, request, offset)
    };
    match got {
        Ok(count) => assert_eq!(count, ret),
        Err(error) => assert_eq!(error, ret),
    }
    if ret > 0 {
        assert_eq!(ret, actual as i32);
    }
    af_hashes(&record, &buffers, actual, sample_size);
    ret
}

fn af_read(fifo: &mut audio_fifo::AudioFifo, fmt: i32, channels: i32, label: &str) -> i32 {
    let record = af_case("afread", label);
    let ret: i32 = record[1].parse().unwrap();
    let request: i32 = record[2].parse().unwrap();
    let actual: usize = record[4].parse().unwrap();

    let planes = af_plane_count(fmt, channels);
    let sample_size = af_sample_size(fmt, channels);
    let mut buffers = vec![vec![0u8; actual * sample_size]; planes];
    let got = {
        let mut slices: Vec<&mut [u8]> = buffers.iter_mut().map(Vec::as_mut_slice).collect();
        fifo.read(&mut slices, request)
    };
    match got {
        Ok(count) => assert_eq!(count, ret),
        Err(error) => assert_eq!(error, ret),
    }
    if ret > 0 {
        assert_eq!(ret, actual as i32);
    }
    assert_eq!(fifo.size(), record[5].parse::<i32>().unwrap());
    assert_eq!(fifo.space(), record[6].parse::<i32>().unwrap());
    af_hashes(&record, &buffers, actual, sample_size);
    ret
}

fn af_call(fifo: &audio_fifo::AudioFifo, label: &str, ret: i32) {
    let record = af_case("afcall", label);
    assert_eq!(ret, record[1].parse::<i32>().unwrap());
    assert_eq!(fifo.size(), record[2].parse::<i32>().unwrap());
    assert_eq!(fifo.space(), record[3].parse::<i32>().unwrap());
}

#[test]
fn audio_fifo_matches_the_compiled_original() {
    for fields in cases("afalloc") {
        let fmt: i32 = fields[1].parse().unwrap();
        let channels: i32 = fields[2].parse().unwrap();
        let samples: i32 = fields[3].parse().unwrap();
        let expected_ok = fields[4] == "1";
        let created = audio_fifo::av_audio_fifo_alloc(fmt, channels, samples);
        assert_eq!(created.is_ok(), expected_ok, "afalloc {}", fields[0]);
        if let Ok(fifo) = created {
            assert_eq!(fifo.size(), fields[5].parse::<i32>().unwrap());
            assert_eq!(fifo.space(), fields[6].parse::<i32>().unwrap());
        }
    }

    let source = af_source();
    let mut fifo = audio_fifo::av_audio_fifo_alloc(samplefmt::AV_SAMPLE_FMT_FLTP, 2, 4).unwrap();
    let input = [source[0].as_slice(), source[1].as_slice()];
    assert_eq!(
        fifo.write(&input, 3).unwrap(),
        af_state(&fifo, samplefmt::AV_SAMPLE_FMT_FLTP, 2, "fltp_write3")
    );
    assert_eq!(
        af_peek(&fifo, samplefmt::AV_SAMPLE_FMT_FLTP, 2, "fltp_peek2"),
        2
    );
    assert_eq!(
        af_read(&mut fifo, samplefmt::AV_SAMPLE_FMT_FLTP, 2, "fltp_read1"),
        1
    );
    assert_eq!(
        fifo.write(&input, 3).unwrap(),
        af_state(&fifo, samplefmt::AV_SAMPLE_FMT_FLTP, 2, "fltp_growwrite")
    );
    assert_eq!(
        af_peek(&fifo, samplefmt::AV_SAMPLE_FMT_FLTP, 2, "fltp_peek_past"),
        error::AVERROR_EINVAL
    );
    fifo.drain(2).unwrap();
    assert_eq!(
        0,
        af_state(&fifo, samplefmt::AV_SAMPLE_FMT_FLTP, 2, "fltp_drain2")
    );
    fifo.realloc(20).unwrap();
    assert_eq!(
        0,
        af_state(&fifo, samplefmt::AV_SAMPLE_FMT_FLTP, 2, "fltp_realloc20")
    );
    fifo.realloc(6).unwrap();
    assert_eq!(
        0,
        af_state(&fifo, samplefmt::AV_SAMPLE_FMT_FLTP, 2, "fltp_realloc6")
    );
    fifo.realloc(1).unwrap();
    assert_eq!(
        0,
        af_state(&fifo, samplefmt::AV_SAMPLE_FMT_FLTP, 2, "fltp_realloc1")
    );
    assert_eq!(
        fifo.write(&input, 1).unwrap(),
        af_state(
            &fifo,
            samplefmt::AV_SAMPLE_FMT_FLTP,
            2,
            "fltp_shrink_write1"
        )
    );
    fifo.reset();
    assert_eq!(
        0,
        af_state(&fifo, samplefmt::AV_SAMPLE_FMT_FLTP, 2, "fltp_reset")
    );
    let mut freed = Some(fifo);
    audio_fifo::av_audio_fifo_free(&mut freed);
    assert!(freed.is_none());

    let mut fifo = audio_fifo::av_audio_fifo_alloc(samplefmt::AV_SAMPLE_FMT_S16, 2, 3).unwrap();
    let input = [source[2].as_slice()];
    assert_eq!(
        fifo.write(&input, 2).unwrap(),
        af_state(&fifo, samplefmt::AV_SAMPLE_FMT_S16, 2, "s16_write2")
    );
    assert_eq!(
        af_peek(&fifo, samplefmt::AV_SAMPLE_FMT_S16, 2, "s16_peek2"),
        2
    );
    assert_eq!(
        af_read(&mut fifo, samplefmt::AV_SAMPLE_FMT_S16, 2, "s16_read1"),
        1
    );
    fifo.drain(5).unwrap();
    assert_eq!(
        0,
        af_state(&fifo, samplefmt::AV_SAMPLE_FMT_S16, 2, "s16_drain5")
    );

    let mut fifo = audio_fifo::av_audio_fifo_alloc(samplefmt::AV_SAMPLE_FMT_S16P, 3, 2).unwrap();
    let input = [
        source[3].as_slice(),
        source[4].as_slice(),
        source[5].as_slice(),
    ];
    assert_eq!(
        fifo.write(&input, 2).unwrap(),
        af_state(&fifo, samplefmt::AV_SAMPLE_FMT_S16P, 3, "s16p3_write2")
    );
    assert_eq!(
        af_peek(&fifo, samplefmt::AV_SAMPLE_FMT_S16P, 3, "s16p3_peek1"),
        1
    );
    assert_eq!(
        af_read(&mut fifo, samplefmt::AV_SAMPLE_FMT_S16P, 3, "s16p3_read1"),
        1
    );
    fifo.drain(5).unwrap();
    assert_eq!(
        0,
        af_state(&fifo, samplefmt::AV_SAMPLE_FMT_S16P, 3, "s16p3_drain5")
    );

    let mut fifo = audio_fifo::av_audio_fifo_alloc(samplefmt::AV_SAMPLE_FMT_S16, 1, 4).unwrap();
    let input = [source[7].as_slice()];
    assert_eq!(
        fifo.write(&input, 4).unwrap(),
        af_state(&fifo, samplefmt::AV_SAMPLE_FMT_S16, 1, "s16wrap_write4")
    );
    assert_eq!(
        af_read(&mut fifo, samplefmt::AV_SAMPLE_FMT_S16, 1, "s16wrap_read2"),
        2
    );
    assert_eq!(
        fifo.write(&input, 2).unwrap(),
        af_state(&fifo, samplefmt::AV_SAMPLE_FMT_S16, 1, "s16wrap_write2")
    );
    assert_eq!(
        fifo.write(&input, 3).unwrap(),
        af_state(&fifo, samplefmt::AV_SAMPLE_FMT_S16, 1, "s16wrap_growwrite3")
    );

    let mut fifo = audio_fifo::av_audio_fifo_alloc(samplefmt::AV_SAMPLE_FMT_S16, 1, 2).unwrap();
    let mut no_planes: [&mut [u8]; 0] = [];
    let ret = fifo.realloc(-1).err().unwrap_or(0);
    af_call(&fifo, "realloc_neg", ret);
    let ret = fifo.realloc(0).err().unwrap_or(0);
    af_call(&fifo, "realloc_zero", ret);
    let ret = fifo.peek(&mut no_planes, -1).err().unwrap_or(0);
    af_call(&fifo, "peek_neg", ret);
    let ret = fifo.peek_at(&mut no_planes, 1, -1).err().unwrap_or(0);
    af_call(&fifo, "peekat_neg", ret);
    let ret = fifo.peek(&mut no_planes, 1).err().unwrap_or(0);
    af_call(&fifo, "peek_empty", ret);
    let ret = fifo.read(&mut no_planes, -1).err().unwrap_or(0);
    af_call(&fifo, "read_neg", ret);
    let ret = fifo.read(&mut no_planes, 0).unwrap_or(0);
    af_call(&fifo, "read_empty", ret);
    let ret = fifo.drain(-1).err().unwrap_or(0);
    af_call(&fifo, "drain_neg", ret);

    let input = [source[6].as_slice()];
    assert_eq!(
        fifo.write(&input, 2).unwrap(),
        af_state(&fifo, samplefmt::AV_SAMPLE_FMT_S16, 1, "invalid_write2")
    );
    let ret = fifo.peek_at(&mut no_planes, 1, 2).err().unwrap_or(0);
    af_call(&fifo, "peekat_offset", ret);
    assert_eq!(
        af_peek(&fifo, samplefmt::AV_SAMPLE_FMT_S16, 1, "invalid_peek5"),
        2
    );
    assert_eq!(
        af_read(&mut fifo, samplefmt::AV_SAMPLE_FMT_S16, 1, "invalid_read5"),
        2
    );
    assert_eq!(
        fifo.write(&input, 2).unwrap(),
        af_state(&fifo, samplefmt::AV_SAMPLE_FMT_S16, 1, "invalid_write2b")
    );
    let ret = fifo.drain(5).err().unwrap_or(0);
    af_call(&fifo, "drain5", ret);
}

fn csp_xy(fields: &[&str], first: usize) -> csp::CieXy {
    csp::CieXy {
        x: tc_rate(fields, first),
        y: tc_rate(fields, first + 2),
    }
}

fn csp_zero_xy() -> csp::CieXy {
    csp::CieXy {
        x: rational::make_q(0, 1),
        y: rational::make_q(0, 1),
    }
}

fn reference_f64(field: &str) -> f64 {
    f64::from_bits(u64::from_str_radix(field, 16).unwrap())
}

fn reference_f32(field: &str) -> f32 {
    f32::from_bits(u32::from_str_radix(field, 16).unwrap())
}

fn assert_f64_bits(got: f64, field: &str) {
    let expected = reference_f64(field);
    if expected.is_nan() {
        assert!(got.is_nan(), "expected NaN, got {got:?}");
    } else {
        assert_eq!(got.to_bits(), expected.to_bits(), "got {got:?}");
    }
}

// The C build and the Rust standard library can round `pow` and `log`
// differently by one ULP. Transfer records keep the exact C bit pattern and
// allow that single-step difference.
fn assert_f64_close_bits(got: f64, field: &str) {
    let expected = reference_f64(field);
    if expected.is_nan() {
        assert!(got.is_nan(), "expected NaN, got {got:?}");
        return;
    }
    let got_bits = got.to_bits();
    let expected_bits = expected.to_bits();
    let distance = got_bits.abs_diff(expected_bits);
    assert!(
        distance <= 1,
        "expected {expected:?} ({expected_bits:016x}), got {got:?} ({got_bits:016x})"
    );
}

// The C build and the Rust standard library can round `exp2`, `log` and `exp`
// differently by one ULP. These records allow that single-step difference.
fn assert_f32_close_bits(got: f32, field: &str) {
    let expected = reference_f32(field);
    if expected.is_nan() {
        assert!(got.is_nan(), "expected NaN, got {got:?}");
        return;
    }
    let got_bits = got.to_bits();
    let expected_bits = expected.to_bits();
    let distance = got_bits.abs_diff(expected_bits);
    assert!(
        distance <= 1,
        "expected {expected:?} ({expected_bits:08x}), got {got:?} ({got_bits:08x})"
    );
}

#[test]
fn csp_matches_the_compiled_original() {
    for fields in cases("cspcoef") {
        let id: i32 = fields[0].parse().unwrap();
        let expected = (fields[1] == "1").then(|| csp::LumaCoefficients {
            cr: tc_rate(&fields, 2),
            cg: tc_rate(&fields, 4),
            cb: tc_rate(&fields, 6),
        });
        assert_eq!(csp::av_csp_luma_coeffs_from_avcsp(id), expected);
    }

    for fields in cases("csppri") {
        let id: i32 = fields[0].parse().unwrap();
        let got = csp::av_csp_primaries_desc_from_id(id);
        if fields[1] == "0" {
            assert_eq!(got, None);
            continue;
        }
        let expected = csp::ColorPrimariesDesc {
            wp: csp_xy(&fields, 2),
            prim: csp::PrimaryCoefficients {
                r: csp_xy(&fields, 6),
                g: csp_xy(&fields, 10),
                b: csp_xy(&fields, 14),
            },
        };
        assert_eq!(got, Some(expected));
        assert_eq!(
            csp::av_csp_primaries_id_from_desc(&expected),
            fields[18].parse::<i32>().unwrap()
        );
    }

    for fields in cases("cspgarbage") {
        let garbage = csp::ColorPrimariesDesc {
            wp: csp_zero_xy(),
            prim: csp::PrimaryCoefficients {
                r: csp_zero_xy(),
                g: csp_zero_xy(),
                b: csp_zero_xy(),
            },
        };
        assert_eq!(
            csp::av_csp_primaries_id_from_desc(&garbage),
            fields[0].parse::<i32>().unwrap()
        );
    }

    for fields in cases("cspthreshold") {
        let delta: i32 = fields[0].parse().unwrap();
        let mut near = csp::av_csp_primaries_desc_from_id(pixfmt::AVCOL_PRI_BT709).unwrap();
        near.wp.x = rational::make_q(near.wp.x.num + delta, near.wp.x.den);
        assert_eq!(
            csp::av_csp_primaries_id_from_desc(&near),
            fields[1].parse::<i32>().unwrap()
        );
    }

    for fields in cases("cspgamma") {
        let id: i32 = fields[0].parse().unwrap();
        assert_f64_bits(csp::av_csp_approximate_trc_gamma(id), fields[1]);
        assert_f64_bits(csp::av_csp_approximate_eotf_gamma(id), fields[2]);
    }

    for fields in cases("csptrc") {
        let id: i32 = fields[0].parse().unwrap();
        let input = f64::from_bits(u64::from_str_radix(fields[1], 16).unwrap());
        let trc = csp::av_csp_trc_func_from_id(id);
        assert_eq!(trc.is_some(), fields[2] == "1");
        if let Some(trc) = trc {
            assert_f64_close_bits(trc(input), fields[3]);
        }
        let inv = csp::av_csp_trc_func_inv_from_id(id);
        assert_eq!(inv.is_some(), fields[4] == "1");
        if let Some(inv) = inv {
            assert_f64_close_bits(inv(input), fields[5]);
        }
    }

    for fields in cases("cspeotf") {
        let id: i32 = fields[0].parse().unwrap();
        let lw = f64::from_bits(u64::from_str_radix(fields[1], 16).unwrap());
        let lb = f64::from_bits(u64::from_str_radix(fields[2], 16).unwrap());
        let input = [
            f64::from_bits(u64::from_str_radix(fields[3], 16).unwrap()),
            f64::from_bits(u64::from_str_radix(fields[4], 16).unwrap()),
            f64::from_bits(u64::from_str_radix(fields[5], 16).unwrap()),
        ];
        let eotf = csp::av_csp_itu_eotf(id);
        assert_eq!(eotf.is_some(), fields[6] == "1");
        if let Some(eotf) = eotf {
            let got = eotf(lw, lb, input);
            for (channel, field) in got.iter().zip(&fields[7..10]) {
                assert_f64_close_bits(*channel, field);
            }
        }
        let inv = csp::av_csp_itu_eotf_inv(id);
        assert_eq!(inv.is_some(), fields[10] == "1");
        if let Some(inv) = inv {
            let got = inv(lw, lb, input);
            for (channel, field) in got.iter().zip(&fields[11..14]) {
                assert_f64_close_bits(*channel, field);
            }
        }
    }
}

fn display_matrix(fields: &[&str], first: usize) -> display::DisplayMatrix {
    let mut matrix = [0; 9];
    for (index, value) in matrix.iter_mut().enumerate() {
        *value = fields[first + index].parse().unwrap();
    }
    matrix
}

#[test]
fn display_matches_the_compiled_original() {
    for fields in cases("displayset") {
        let angle = reference_f64(fields[0]);
        let mut matrix = [0; 9];
        display::av_display_rotation_set(&mut matrix, angle);
        assert_eq!(matrix, display_matrix(&fields, 1), "angle {angle}");
    }

    for fields in cases("displayget") {
        let matrix = display_matrix(&fields, 0);
        assert_f64_close_bits(display::av_display_rotation_get(&matrix), fields[9]);
    }

    for fields in cases("displayflip") {
        let horizontal = fields[0] == "1";
        let vertical = fields[1] == "1";
        let mut matrix = display_matrix(&fields, 2);
        display::av_display_matrix_flip(&mut matrix, horizontal, vertical);
        assert_eq!(
            matrix,
            display_matrix(&fields, 11),
            "flip {horizontal} {vertical}"
        );
    }
}

fn uuid_bytes(field: &str) -> uuid::Uuid {
    hex_decode(field).try_into().unwrap()
}

#[test]
fn uuid_matches_the_compiled_original() {
    for fields in cases("uuidparse") {
        let input = String::from_utf8(hex_decode(fields[0])).unwrap();
        let ret: i32 = fields[1].parse().unwrap();
        let got = uuid::av_uuid_parse(&input);
        assert_eq!(got.as_ref().err().copied(), (ret < 0).then_some(ret));
        if ret == 0 {
            assert_eq!(got.unwrap(), uuid_bytes(fields[2]));
        }
    }

    for fields in cases("uuidrange") {
        let input = hex_decode(fields[0]);
        let ret: i32 = fields[1].parse().unwrap();
        let got = uuid::av_uuid_parse_range(&input);
        assert_eq!(got.as_ref().err().copied(), (ret < 0).then_some(ret));
        if ret == 0 {
            assert_eq!(got.unwrap(), uuid_bytes(fields[2]));
        }
    }

    for fields in cases("uuidurn") {
        let input = String::from_utf8(hex_decode(fields[0])).unwrap();
        let ret: i32 = fields[1].parse().unwrap();
        let got = uuid::av_uuid_urn_parse(&input);
        assert_eq!(got.as_ref().err().copied(), (ret < 0).then_some(ret));
        if ret == 0 {
            assert_eq!(got.unwrap(), uuid_bytes(fields[2]));
        }
    }

    for fields in cases("uuidunparse") {
        assert_eq!(uuid::av_uuid_unparse(&uuid_bytes(fields[0])), fields[1]);
    }

    for fields in cases("uuidequal") {
        assert_eq!(
            uuid::av_uuid_equal(&uuid_bytes(fields[0]), &uuid_bytes(fields[1])),
            fields[2] == "1"
        );
    }
}

fn byteorder_read(kind: &str, buf: &[u8]) -> Option<u64> {
    match kind {
        "rb8" | "rl8" => intreadwrite::av_rb8(buf).map(u64::from),
        "rb16" => intreadwrite::av_rb16(buf).map(u64::from),
        "rl16" => intreadwrite::av_rl16(buf).map(u64::from),
        "rn16" => intreadwrite::av_rn16(buf).map(u64::from),
        "rb24" => intreadwrite::av_rb24(buf).map(u64::from),
        "rl24" => intreadwrite::av_rl24(buf).map(u64::from),
        "rb32" => intreadwrite::av_rb32(buf).map(u64::from),
        "rl32" => intreadwrite::av_rl32(buf).map(u64::from),
        "rn32" => intreadwrite::av_rn32(buf).map(u64::from),
        "rb48" => intreadwrite::av_rb48(buf),
        "rl48" => intreadwrite::av_rl48(buf),
        "rb64" => intreadwrite::av_rb64(buf),
        "rl64" => intreadwrite::av_rl64(buf),
        "rn64" => intreadwrite::av_rn64(buf),
        "rba16" => intreadwrite::av_rba16(buf).map(u64::from),
        "rla16" => intreadwrite::av_rla16(buf).map(u64::from),
        "rna16" => intreadwrite::av_rna16(buf).map(u64::from),
        "rba32" => intreadwrite::av_rba32(buf).map(u64::from),
        "rla32" => intreadwrite::av_rla32(buf).map(u64::from),
        "rna32" => intreadwrite::av_rna32(buf).map(u64::from),
        "rba64" => intreadwrite::av_rba64(buf),
        "rla64" => intreadwrite::av_rla64(buf),
        "rna64" => intreadwrite::av_rna64(buf),
        other => panic!("unknown byte-order read {other}"),
    }
}

fn native_byteorder_record(kind: &str) -> bool {
    kind.starts_with("rn") || kind.starts_with("wn")
}

fn byteorder_write(kind: &str, buf: &mut [u8], value: u64) -> Option<()> {
    match kind {
        "wb8" => intreadwrite::av_wb8(buf, value as u8),
        "wl8" => intreadwrite::av_wl8(buf, value as u8),
        "wb16" => intreadwrite::av_wb16(buf, value as u16),
        "wl16" => intreadwrite::av_wl16(buf, value as u16),
        "wn16" => intreadwrite::av_wn16(buf, value as u16),
        "wb24" => intreadwrite::av_wb24(buf, value as u32),
        "wl24" => intreadwrite::av_wl24(buf, value as u32),
        "wb32" => intreadwrite::av_wb32(buf, value as u32),
        "wl32" => intreadwrite::av_wl32(buf, value as u32),
        "wn32" => intreadwrite::av_wn32(buf, value as u32),
        "wb48" => intreadwrite::av_wb48(buf, value),
        "wl48" => intreadwrite::av_wl48(buf, value),
        "wb64" => intreadwrite::av_wb64(buf, value),
        "wl64" => intreadwrite::av_wl64(buf, value),
        "wn64" => intreadwrite::av_wn64(buf, value),
        "wba16" => intreadwrite::av_wba16(buf, value as u16),
        "wla16" => intreadwrite::av_wla16(buf, value as u16),
        "wna16" => intreadwrite::av_wna16(buf, value as u16),
        "wba32" => intreadwrite::av_wba32(buf, value as u32),
        "wla32" => intreadwrite::av_wla32(buf, value as u32),
        "wna32" => intreadwrite::av_wna32(buf, value as u32),
        "wba64" => intreadwrite::av_wba64(buf, value),
        "wla64" => intreadwrite::av_wla64(buf, value),
        "wna64" => intreadwrite::av_wna64(buf, value),
        other => panic!("unknown byte-order write {other}"),
    }
}

fn byteorder_copy(kind: &str, dst: &mut [u8], src: &[u8]) -> Option<()> {
    match kind {
        "copy16u" => intreadwrite::av_copy16u(dst, src),
        "copy32u" => intreadwrite::av_copy32u(dst, src),
        "copy64u" => intreadwrite::av_copy64u(dst, src),
        "copy128u" => intreadwrite::av_copy128u(dst, src),
        "copy16" => intreadwrite::av_copy16(dst, src),
        "copy32" => intreadwrite::av_copy32(dst, src),
        "copy64" => intreadwrite::av_copy64(dst, src),
        "copy128" => intreadwrite::av_copy128(dst, src),
        other => panic!("unknown byte-order copy {other}"),
    }
}

fn byteorder_zero(kind: &str, dst: &mut [u8]) -> Option<()> {
    match kind {
        "zero16" => intreadwrite::av_zero16(dst),
        "zero32" => intreadwrite::av_zero32(dst),
        "zero64" => intreadwrite::av_zero64(dst),
        "zero128" => intreadwrite::av_zero128(dst),
        other => panic!("unknown byte-order zero {other}"),
    }
}

#[test]
fn byteorder_matches_the_compiled_original() {
    for fields in cases("bswap") {
        let bits: u32 = fields[0].parse().unwrap();
        let input = u64::from_str_radix(fields[1], 16).unwrap();
        let expected = u64::from_str_radix(fields[2], 16).unwrap();
        let got = match bits {
            16 => u64::from(bswap::av_bswap16(input as u16)),
            32 => u64::from(bswap::av_bswap32(input as u32)),
            64 => bswap::av_bswap64(input),
            other => panic!("unknown swap width {other}"),
        };
        assert_eq!(got, expected, "swap {bits} of {input:#x}");
    }

    let big_endian = cfg!(target_endian = "big");
    for fields in cases("intread") {
        let kind = fields[0];
        if big_endian && native_byteorder_record(kind) {
            continue;
        }
        let input = hex_decode(fields[1]);
        let expected = u64::from_str_radix(fields[2], 16).unwrap();
        assert_eq!(byteorder_read(kind, &input), Some(expected), "read {kind}");
    }

    for fields in cases("intwrite") {
        let kind = fields[0];
        if big_endian && native_byteorder_record(kind) {
            continue;
        }
        let value = u64::from_str_radix(fields[1], 16).unwrap();
        let expected = hex_decode(fields[2]);
        let mut buf = vec![0xaa; expected.len()];
        let offset = if kind.contains('a') { 0 } else { 1 };
        assert_eq!(
            byteorder_write(kind, &mut buf[offset..], value),
            Some(()),
            "write {kind}"
        );
        assert_eq!(buf, expected, "write {kind}");
    }

    for fields in cases("intcopy") {
        let kind = fields[0];
        let src = hex_decode(fields[1]);
        let expected = hex_decode(fields[2]);
        let mut dst = vec![0xaa; expected.len()];
        let offset = usize::from(kind.ends_with('u'));
        assert_eq!(
            byteorder_copy(kind, &mut dst[offset..], &src),
            Some(()),
            "copy {kind}"
        );
        assert_eq!(dst, expected, "copy {kind}");
    }

    for fields in cases("intzero") {
        let kind = fields[0];
        let expected = hex_decode(fields[1]);
        let mut buf = vec![0xaa; expected.len()];
        assert_eq!(byteorder_zero(kind, &mut buf), Some(()), "zero {kind}");
        assert_eq!(buf, expected, "zero {kind}");
    }

    for fields in cases("intswap64") {
        let mut a = hex_decode(fields[0]);
        let mut b = hex_decode(fields[1]);
        assert_eq!(intreadwrite::av_swap64(&mut a, &mut b), Some(()));
        assert_eq!(a, hex_decode(fields[2]));
        assert_eq!(b, hex_decode(fields[3]));
    }
}

fn log_values(fields: &[&str]) -> Vec<i32> {
    fields.iter().map(|field| field.parse().unwrap()).collect()
}

#[test]
fn log_matches_the_compiled_original() {
    for fields in cases("logconst") {
        match fields[0] {
            "levels" => assert_eq!(
                log_values(&fields[1..]),
                [
                    log::AV_LOG_QUIET,
                    log::AV_LOG_PANIC,
                    log::AV_LOG_FATAL,
                    log::AV_LOG_ERROR,
                    log::AV_LOG_WARNING,
                    log::AV_LOG_INFO,
                    log::AV_LOG_VERBOSE,
                    log::AV_LOG_DEBUG,
                    log::AV_LOG_TRACE,
                    log::AV_LOG_MAX_OFFSET,
                ]
            ),
            "flags" => assert_eq!(
                log_values(&fields[1..]),
                [
                    log::AV_LOG_SKIP_REPEATED,
                    log::AV_LOG_PRINT_LEVEL,
                    log::AV_LOG_PRINT_TIME,
                    log::AV_LOG_PRINT_DATETIME,
                ]
            ),
            "categories" => assert_eq!(
                log_values(&fields[1..]),
                [
                    log::AV_CLASS_CATEGORY_NA,
                    log::AV_CLASS_CATEGORY_INPUT,
                    log::AV_CLASS_CATEGORY_OUTPUT,
                    log::AV_CLASS_CATEGORY_MUXER,
                    log::AV_CLASS_CATEGORY_DEMUXER,
                    log::AV_CLASS_CATEGORY_ENCODER,
                    log::AV_CLASS_CATEGORY_DECODER,
                    log::AV_CLASS_CATEGORY_FILTER,
                    log::AV_CLASS_CATEGORY_BITSTREAM_FILTER,
                    log::AV_CLASS_CATEGORY_SWSCALER,
                    log::AV_CLASS_CATEGORY_SWRESAMPLER,
                    log::AV_CLASS_CATEGORY_HWDEVICE,
                    log::AV_CLASS_CATEGORY_DEVICE_VIDEO_OUTPUT,
                    log::AV_CLASS_CATEGORY_DEVICE_VIDEO_INPUT,
                    log::AV_CLASS_CATEGORY_DEVICE_AUDIO_OUTPUT,
                    log::AV_CLASS_CATEGORY_DEVICE_AUDIO_INPUT,
                    log::AV_CLASS_CATEGORY_DEVICE_OUTPUT,
                    log::AV_CLASS_CATEGORY_DEVICE_INPUT,
                    log::AV_CLASS_CATEGORY_NB,
                ]
            ),
            "state" => assert_eq!(
                fields[1].parse::<u32>().unwrap(),
                log::AV_CLASS_STATE_INITIALIZED
            ),
            "c" => {
                let input: i32 = fields[1].parse().unwrap();
                assert_eq!(log::av_log_c(input), fields[2].parse::<i32>().unwrap());
            }
            other => panic!("unknown log constant {other}"),
        }
    }

    for fields in cases("logcat") {
        let category = fields[0].parse::<i32>().unwrap();
        assert_eq!(
            log::av_is_input_device(category),
            fields[1] == "1",
            "input predicate for category {category}"
        );
        assert_eq!(
            log::av_is_output_device(category),
            fields[2] == "1",
            "output predicate for category {category}"
        );
    }

    for fields in cases("logitem") {
        const ITEM: &str = "LogItem";
        assert_eq!(fields[0], ITEM);
        let category = fields[1].parse::<i32>().unwrap();
        let context = log::LogContext::new(ITEM, category);
        assert_eq!(log::av_default_item_name(&context), fields[2]);
        assert_eq!(
            log::av_default_get_category(&context),
            fields[3].parse::<i32>().unwrap()
        );
    }

    for fields in cases("logformat") {
        let level = fields[0].parse::<i32>().unwrap();
        let mut prefix = fields[1] == "1";
        let size = fields[2].parse::<usize>().unwrap();
        let flags = fields[3].parse::<i32>().unwrap();
        let message = if fields[4] == "-" {
            String::new()
        } else {
            String::from_utf8(hex_decode(fields[4])).unwrap()
        };
        let expected_ret = fields[5].parse::<usize>().unwrap();
        let expected_prefix = fields[6] == "1";
        let expected_line = if fields[7] == "-" {
            Vec::new()
        } else {
            hex_decode(fields[7])
        };

        log::av_log_set_flags(flags);
        let mut line = vec![0xaa; size];
        let ret = log::av_log_format_line2(
            None,
            level,
            format_args!("{message}"),
            &mut line,
            &mut prefix,
        );
        assert_eq!(ret, expected_ret);
        assert_eq!(prefix, expected_prefix);
        assert_eq!(line, expected_line);
    }
    log::av_log_set_flags(0);
}

#[test]
fn mem_matches_the_compiled_original() {
    mem::av_max_alloc(mem::AV_MAX_ALLOC_DEFAULT);

    for fields in cases("memmult") {
        let (Ok(a), Ok(b)) = (fields[0].parse::<usize>(), fields[1].parse::<usize>()) else {
            // A 32-bit host cannot represent the recorded 64-bit sizes.
            continue;
        };
        let expected: i32 = fields[2].parse().unwrap();
        match mem::av_size_mult(a, b) {
            Ok(product) => {
                assert_eq!(expected, 0, "unexpected overflow for {a} * {b}");
                assert_eq!(product, fields[3].parse::<usize>().unwrap());
            }
            Err(error) => assert_eq!(error, expected),
        }
    }

    for fields in cases("memdefault") {
        assert_eq!(
            fields[0].parse::<usize>().unwrap(),
            mem::AV_MAX_ALLOC_DEFAULT
        );
    }

    for fields in cases("memlimit") {
        let limit: usize = fields[0].parse().unwrap();
        let size: usize = fields[1].parse().unwrap();
        mem::av_max_alloc(limit);
        assert_eq!(
            mem::av_malloc(size).is_some(),
            fields[2] == "1",
            "limit {limit}, size {size}"
        );
    }
    mem::av_max_alloc(mem::AV_MAX_ALLOC_DEFAULT);

    for fields in cases("memallocz") {
        let size: usize = fields[0].parse().unwrap();
        let block = mem::av_mallocz(size).unwrap();
        assert_eq!(block, vec![0; size]);
        assert_eq!(block, hex_field(fields[1]));
    }

    for fields in cases("memmallocarray") {
        let nmemb: usize = fields[0].parse().unwrap();
        let size: usize = fields[1].parse().unwrap();
        assert_eq!(
            mem::av_malloc_array(nmemb, size).is_some(),
            fields[2] == "1",
            "av_malloc_array({nmemb}, {size})"
        );
    }

    for fields in cases("memcalloc") {
        let nmemb: usize = fields[0].parse().unwrap();
        let size: usize = fields[1].parse().unwrap();
        assert_eq!(
            mem::av_calloc(nmemb, size).is_some(),
            fields[2] == "1",
            "av_calloc({nmemb}, {size})"
        );
    }

    for fields in cases("memmemdup") {
        let input = hex_field(fields[0]);
        assert_eq!(mem::av_memdup(&input), hex_field(fields[1]));
    }

    for fields in cases("memstrdup") {
        let input = hex_field(fields[0]);
        assert_eq!(mem::av_strdup(&input), hex_field(fields[1]));
    }

    for fields in cases("memstrndup") {
        let len: usize = fields[0].parse().unwrap();
        let input = hex_field(fields[1]);
        assert_eq!(mem::av_strndup(&input, len), hex_field(fields[2]));
    }

    for fields in cases("membackptr") {
        let back: usize = fields[0].parse().unwrap();
        let count: usize = fields[1].parse().unwrap();
        let mut buffer = vec![0xaa; back + count];
        for (index, byte) in buffer[..back].iter_mut().enumerate() {
            *byte = (0x10 + index) as u8;
        }
        mem::av_memcpy_backptr(&mut buffer, back, back, count).unwrap();
        assert_eq!(buffer, hex_field(fields[2]), "back {back}, count {count}");
    }

    for fields in cases("memfast") {
        let current: usize = fields[0].parse().unwrap();
        let min_size: usize = fields[1].parse().unwrap();
        let limit: usize = fields[2].parse().unwrap();
        let expected: usize = fields[3].parse().unwrap();
        mem::av_max_alloc(limit);
        assert_eq!(
            mem::av_fast_realloc_size(current, min_size).unwrap_or(0),
            expected,
            "current {current}, min {min_size}, limit {limit}"
        );
    }
    mem::av_max_alloc(mem::AV_MAX_ALLOC_DEFAULT);

    for fields in cases("memrealloc") {
        let old: usize = fields[0].parse().unwrap();
        let new: usize = fields[1].parse().unwrap();
        let mut block: Vec<u8> = (0..old).map(|index| (0x20 + index) as u8).collect();
        let ok = mem::av_realloc(&mut block, new);
        assert_eq!(ok, fields[2] == "1", "realloc {old} to {new}");
        if ok {
            assert_eq!(block.len(), new);
            let keep = old.min(new);
            assert_eq!(&block[..keep], hex_field(fields[3]).as_slice());
        }
    }

    for fields in cases("memreallocf") {
        let (Ok(nelem), Ok(elsize)) = (fields[0].parse::<usize>(), fields[1].parse::<usize>())
        else {
            continue;
        };
        let mut block = Vec::new();
        assert_eq!(
            mem::av_realloc_f(&mut block, nelem, elsize),
            fields[2] == "1",
            "av_realloc_f({nelem}, {elsize})"
        );
    }

    for fields in cases("memreallocarray") {
        let (Ok(nmemb), Ok(size)) = (fields[0].parse::<usize>(), fields[1].parse::<usize>()) else {
            continue;
        };
        let mut block = Vec::new();
        assert_eq!(
            mem::av_realloc_array(&mut block, nmemb, size),
            fields[2] == "1",
            "av_realloc_array({nmemb}, {size})"
        );
    }

    mem::av_max_alloc(mem::AV_MAX_ALLOC_DEFAULT);
}

#[test]
fn intfloat_matches_the_compiled_original() {
    for fields in cases("intfloat32") {
        let bits = u32::from_str_radix(fields[0], 16).unwrap();
        assert_eq!(
            intfloat::av_float2int(intfloat::av_int2float(bits)),
            u32::from_str_radix(fields[1], 16).unwrap(),
            "intfloat32 {bits:08x}"
        );
    }

    for fields in cases("intfloat64") {
        let bits = u64::from_str_radix(fields[0], 16).unwrap();
        assert_eq!(
            intfloat::av_double2int(intfloat::av_int2double(bits)),
            u64::from_str_radix(fields[1], 16).unwrap(),
            "intfloat64 {bits:016x}"
        );
    }
}

#[test]
fn md5_matches_the_compiled_original() {
    let data = data();
    for fields in required_cases("md5") {
        let len: usize = fields[0].parse().unwrap();
        assert_eq!(
            md5::av_md5_sum(&data[..len]).as_slice(),
            hex_field(fields[1]).as_slice(),
            "md5 len {len}"
        );
    }

    for fields in required_cases("md5chunks") {
        let len: usize = fields[0].parse().unwrap();
        let chunk: usize = fields[1].parse().unwrap();
        let mut ctx = md5::Md5::new();
        for piece in data[..len].chunks(chunk) {
            ctx.update(piece);
        }
        assert_eq!(
            ctx.finalize().as_slice(),
            hex_field(fields[2]).as_slice(),
            "md5 {len} in {chunk}-byte chunks"
        );
    }
}

#[test]
fn sha_matches_the_compiled_original() {
    let data = data();
    for fields in required_cases("sha") {
        let bits: u32 = fields[0].parse().unwrap();
        let len: usize = fields[1].parse().unwrap();
        let mut ctx = sha::Sha::new(bits).unwrap();
        ctx.update(&data[..len]);
        let digest = ctx.finalize();
        assert_eq!(
            &digest[..bits as usize / 8],
            hex_field(fields[2]).as_slice(),
            "sha{bits} len {len}"
        );
    }

    for fields in required_cases("shachunks") {
        let bits: u32 = fields[0].parse().unwrap();
        let len: usize = fields[1].parse().unwrap();
        let chunk: usize = fields[2].parse().unwrap();
        let mut ctx = sha::Sha::new(bits).unwrap();
        for piece in data[..len].chunks(chunk) {
            ctx.update(piece);
        }
        let digest = ctx.finalize();
        assert_eq!(
            &digest[..bits as usize / 8],
            hex_field(fields[3]).as_slice(),
            "sha{bits} {len} in {chunk}-byte chunks"
        );
    }

    for fields in required_cases("shaerr") {
        let bits: u32 = fields[0].parse().unwrap();
        let expected: i32 = fields[1].parse().unwrap();
        let err = sha::Sha::new(bits).err().expect("invalid width accepted");
        assert_eq!(err, expected, "sha init {bits}");
    }
}

#[test]
fn sha512_matches_the_compiled_original() {
    let data = data();
    for fields in required_cases("sha512") {
        let bits: u32 = fields[0].parse().unwrap();
        let len: usize = fields[1].parse().unwrap();
        let mut ctx = sha512::Sha512::new(bits).unwrap();
        ctx.update(&data[..len]);
        let digest = ctx.finalize();
        assert_eq!(
            &digest[..bits as usize / 8],
            hex_field(fields[2]).as_slice(),
            "sha512-{bits} len {len}"
        );
    }

    for fields in required_cases("sha512chunks") {
        let bits: u32 = fields[0].parse().unwrap();
        let len: usize = fields[1].parse().unwrap();
        let chunk: usize = fields[2].parse().unwrap();
        let mut ctx = sha512::Sha512::new(bits).unwrap();
        for piece in data[..len].chunks(chunk) {
            ctx.update(piece);
        }
        let digest = ctx.finalize();
        assert_eq!(
            &digest[..bits as usize / 8],
            hex_field(fields[3]).as_slice(),
            "sha512-{bits} {len} in {chunk}-byte chunks"
        );
    }

    for fields in required_cases("sha512err") {
        let bits: u32 = fields[0].parse().unwrap();
        let expected: i32 = fields[1].parse().unwrap();
        let err = sha512::Sha512::new(bits)
            .err()
            .expect("invalid width accepted");
        assert_eq!(err, expected, "sha512 init {bits}");
    }
}

fn hmac_type(name: &str) -> hmac::HmacType {
    use hmac::HmacType;
    match name {
        "md5" => HmacType::Md5,
        "sha1" => HmacType::Sha1,
        "sha224" => HmacType::Sha224,
        "sha256" => HmacType::Sha256,
        "sha384" => HmacType::Sha384,
        "sha512" => HmacType::Sha512,
        other => panic!("unknown HMAC type in the reference file: {other}"),
    }
}

#[test]
fn hmac_matches_the_compiled_original() {
    let data = data();
    let mut key = [0u8; 512];
    for (i, byte) in key.iter_mut().enumerate() {
        *byte = (i * 13 + 7) as u8;
    }

    for fields in required_cases("hmaccalc") {
        let kind = hmac_type(fields[0]);
        let key_len: usize = fields[1].parse().unwrap();
        let len: usize = fields[2].parse().unwrap();
        let written: usize = fields[3].parse().unwrap();
        let mut out = [0u8; 64];
        let ret = hmac::av_hmac_calc(kind, &key[..key_len], &data[..len], &mut out).unwrap();
        assert_eq!(ret, written, "hmac {kind:?} key {key_len} len {len}");
        assert_eq!(
            &out[..ret],
            hex_field(fields[4]).as_slice(),
            "hmac {kind:?} key {key_len} len {len}"
        );
    }

    for fields in required_cases("hmacstream") {
        let kind = hmac_type(fields[0]);
        let key_len: usize = fields[1].parse().unwrap();
        let len: usize = fields[2].parse().unwrap();
        let chunk: usize = fields[3].parse().unwrap();
        let written: usize = fields[4].parse().unwrap();
        let mut ctx = hmac::Hmac::new(kind, &key[..key_len]);
        for piece in data[..len].chunks(chunk) {
            ctx.update(piece);
        }
        let mut out = [0u8; 64];
        let ret = ctx.finalize(&mut out).unwrap();
        assert_eq!(ret, written, "hmac {kind:?} stream chunk {chunk}");
        assert_eq!(
            &out[..ret],
            hex_field(fields[5]).as_slice(),
            "hmac {kind:?} stream chunk {chunk}"
        );
    }

    for fields in required_cases("hmacfinal") {
        let kind = hmac_type(fields[0]);
        let out_len: usize = fields[1].parse().unwrap();
        let expected: i32 = fields[2].parse().unwrap();
        let mut out = [0xaau8; 64];
        let mut ctx = hmac::Hmac::new(kind, &key[..65]);
        ctx.update(&data[..200]);
        let ret = ctx.finalize(&mut out[..out_len]);
        if expected < 0 {
            assert_eq!(ret.unwrap_err(), expected, "hmac {kind:?} outlen {out_len}");
            assert!(
                out.iter().all(|byte| *byte == 0xaa),
                "hmac {kind:?} outlen {out_len} wrote to out"
            );
        } else {
            assert_eq!(
                ret.unwrap(),
                expected as usize,
                "hmac {kind:?} outlen {out_len}"
            );
            assert_eq!(
                &out[..expected as usize],
                hex_field(fields[3]).as_slice(),
                "hmac {kind:?} outlen {out_len}"
            );
        }
    }
}

#[test]
fn aes_matches_the_compiled_original() {
    let mut key = [0u8; 32];
    for (i, byte) in key.iter_mut().enumerate() {
        *byte = (i * 7 + 3) as u8;
    }
    let mut input = [0u8; 64];
    for (i, byte) in input.iter_mut().enumerate() {
        *byte = (i * 11 + 5) as u8;
    }
    let mut iv_initial = [0u8; 16];
    for (i, byte) in iv_initial.iter_mut().enumerate() {
        *byte = (i * 3 + 1) as u8;
    }

    for fields in required_cases("aesecb") {
        let bits: u32 = fields[0].parse().unwrap();
        let decrypt = fields[1] == "1";
        let mut out = [0u8; 64];
        aes::Aes::new(&key[..bits as usize / 8], bits, decrypt)
            .unwrap()
            .crypt(&input, &mut out, 4, None)
            .unwrap();
        assert_eq!(
            out.as_slice(),
            hex_field(fields[2]).as_slice(),
            "aes-{bits} ecb decrypt {decrypt}"
        );
    }

    for kind in ["aescbc", "aesinplace"] {
        for fields in required_cases(kind) {
            let bits: u32 = fields[0].parse().unwrap();
            let decrypt = fields[1] == "1";
            let mut iv = iv_initial;
            let mut out = [0u8; 64];
            let ctx = aes::Aes::new(&key[..bits as usize / 8], bits, decrypt).unwrap();
            if kind == "aescbc" {
                ctx.crypt(&input, &mut out, 4, Some(&mut iv)).unwrap();
            } else {
                out.copy_from_slice(&input);
                ctx.crypt_in_place(&mut out, 4, Some(&mut iv)).unwrap();
            }
            assert_eq!(
                out.as_slice(),
                hex_field(fields[2]).as_slice(),
                "aes-{bits} {kind} decrypt {decrypt}"
            );
            assert_eq!(
                iv.as_slice(),
                hex_field(fields[3]).as_slice(),
                "aes-{bits} {kind} iv decrypt {decrypt}"
            );
        }
    }

    for fields in required_cases("aeserr") {
        let bits: u32 = fields[0].parse().unwrap();
        let expected: i32 = fields[1].parse().unwrap();
        let err = aes::Aes::new(&key, bits, false)
            .err()
            .expect("invalid width accepted");
        assert_eq!(err, expected, "aes init {bits}");
    }
}

#[test]
fn des_matches_the_compiled_original() {
    let data = data();
    let mut key = [0u8; 32];
    for (i, byte) in key.iter_mut().enumerate() {
        *byte = (i * 7 + 3) as u8;
    }
    let mut iv = [0u8; 8];
    for (i, byte) in iv.iter_mut().enumerate() {
        *byte = (i * 5 + 2) as u8;
    }

    for fields in required_cases("desblock") {
        let key_len: usize = fields[0].parse().unwrap();
        let decrypt = fields[1] == "1";
        let des = des::Des::new(&key[..key_len]).unwrap();
        let input: [u8; 8] = data[..8].try_into().unwrap();
        let out = if decrypt {
            des.decrypt_block(input)
        } else {
            des.encrypt_block(input)
        };
        assert_eq!(hex_encode(&out), fields[2], "{key_len}-byte key");
    }

    for fields in required_cases("desecb") {
        let key_len: usize = fields[0].parse().unwrap();
        let decrypt = fields[1] == "1";
        let des = des::Des::new(&key[..key_len]).unwrap();
        let mut out = [0u8; 64];
        des.crypt(&data[..64], &mut out, None, decrypt).unwrap();
        assert_eq!(hex_encode(&out), fields[2], "{key_len}-byte key");
    }

    for kind in ["descbc", "desinplace"] {
        for fields in required_cases(kind) {
            let key_len: usize = fields[0].parse().unwrap();
            let decrypt = fields[1] == "1";
            let des = des::Des::new(&key[..key_len]).unwrap();
            let mut updated_iv = iv;
            let mut out = [0u8; 64];
            if kind == "descbc" {
                des.crypt(&data[..64], &mut out, Some(&mut updated_iv), decrypt)
                    .unwrap();
            } else {
                out.copy_from_slice(&data[..64]);
                des.crypt_in_place(&mut out, Some(&mut updated_iv), decrypt)
                    .unwrap();
            }
            assert_eq!(hex_encode(&out), fields[2], "{kind}, {key_len}-byte key");
            assert_eq!(hex_encode(&updated_iv), fields[3], "{kind}, IV");
        }
    }

    for fields in required_cases("desnull") {
        let key_len: usize = fields[0].parse().unwrap();
        let decrypt = fields[1] == "1";
        let des = des::Des::new(&key[..key_len]).unwrap();
        let out = if decrypt {
            des.decrypt_block([0u8; 8])
        } else {
            des.encrypt_block([0u8; 8])
        };
        assert_eq!(hex_encode(&out), fields[2], "{key_len}-byte key");
    }

    for fields in required_cases("desmac") {
        let key_len: usize = fields[0].parse().unwrap();
        let des = des::Des::new(&key[..key_len]).unwrap();
        let mac = des.mac(&data[..64]).unwrap().unwrap();
        assert_eq!(hex_encode(&mac), fields[1], "{key_len}-byte key");
    }

    for fields in required_cases("deserr") {
        let key_len: usize = fields[0].parse().unwrap();
        let expected: i32 = fields[1].parse().unwrap();
        assert_eq!(
            des::Des::new(&key[..key_len]).err(),
            Some(expected),
            "{key_len}-byte key"
        );
    }
}

#[test]
fn lzo_matches_the_compiled_original() {
    const PATTERN: &str = "510b30557a9fc4e90e33587da2c7ec11365b80a5caef14395e83a8cdf2173c6186abd0f51a3f6489aed3f81d42678cb1d6fb20456a8fb4d9fe23486d92b7dc0126110000";
    const ZEROS: &str = "02000000000020cb10000c000000000000000000000000000000110000";
    const REPEAT: &str =
        "05414243444142434420c31c0000024142434441424344414243444142434441424344110000";

    for fields in required_cases("lzo") {
        let name = fields[0];
        let out_size: usize = fields[1].parse().unwrap();
        let expected_error: u32 = fields[2].parse().unwrap();
        let expected_in_left: usize = fields[3].parse().unwrap();
        let expected_out_left: usize = fields[4].parse().unwrap();
        let expected_out = if fields[5] == "-" { "" } else { fields[5] };
        let input = match name {
            "pattern64" | "pattern32" | "noout" => hex_decode(PATTERN),
            "zeros256" | "zeros16" => hex_decode(ZEROS),
            "repeat256" => hex_decode(REPEAT),
            "empty" => Vec::new(),
            "badback" => hex_decode("11040000"),
            "baderror" => hex_decode("2041414141414141414141414141414100"),
            other => panic!("unknown LZO case: {other}"),
        };

        let mut out = vec![0u8; out_size];
        let result = lzo::av_lzo1x_decode(&mut out, &input);
        assert_eq!(result.error, expected_error, "{name}");
        assert_eq!(input.len() - result.read, expected_in_left, "{name}");
        assert_eq!(out_size - result.written, expected_out_left, "{name}");
        assert_eq!(hex_encode(&out[..result.written]), expected_out, "{name}");
    }
}

#[test]
fn time_matches_the_compiled_original() {
    for fields in required_cases("time") {
        let expected = fields[1] == "1";
        match fields[0] {
            "monotonic" => assert_eq!(
                time::av_gettime_relative_is_monotonic(),
                expected,
                "monotonic"
            ),
            "gettime_positive" => assert_eq!(time::av_gettime() > 0, expected, "gettime_positive"),
            "relative_nonnegative" => assert_eq!(
                time::av_gettime_relative() >= 0,
                expected,
                "relative_nonnegative"
            ),
            "relative_order" => {
                let before = time::av_gettime_relative();
                time::av_usleep(1000);
                let after = time::av_gettime_relative();
                assert_eq!(after >= before, expected, "relative_order");
            }
            "sleep0_return" => {
                assert_eq!(fields[1], "0");
                time::av_usleep(0);
            }
            "sleep1_return" => {
                assert_eq!(fields[1], "0");
                time::av_usleep(1000);
            }
            other => panic!("unknown time case: {other}"),
        }
    }
}

#[test]
fn rc4_matches_the_compiled_original() {
    let data = data();
    let key: Vec<u8> = (0..32).map(|i| (i * 7 + 3) as u8).collect();

    for fields in required_cases("rc4ks") {
        let len: usize = fields[0].parse().unwrap();
        let mut rc4 = rc4::Rc4::new(&key[..len]).unwrap();
        let mut out = [0u8; 32];
        rc4.keystream(&mut out);
        assert_eq!(hex_encode(&out), fields[1], "{len}-byte key");
    }

    for fields in required_cases("rc4crypt") {
        let len: usize = fields[0].parse().unwrap();
        let mut rc4 = rc4::Rc4::new(&key[..len]).unwrap();
        let mut out = [0u8; 64];
        rc4.crypt(&data[..64], &mut out).unwrap();
        assert_eq!(hex_encode(&out), fields[1], "{len}-byte key");
    }

    for fields in required_cases("rc4chunks") {
        let len: usize = fields[0].parse().unwrap();
        let mut rc4 = rc4::Rc4::new(&key[..len]).unwrap();
        let mut out = [0u8; 64];
        let mut pos = 0;
        for chunk in [5, 11, 20, 28] {
            rc4.crypt(&data[pos..pos + chunk], &mut out[pos..pos + chunk])
                .unwrap();
            pos += chunk;
        }
        assert_eq!(hex_encode(&out), fields[1], "{len}-byte key");
    }

    for fields in required_cases("rc4inplace") {
        let len: usize = fields[0].parse().unwrap();
        let mut rc4 = rc4::Rc4::new(&key[..len]).unwrap();
        let mut out = [0u8; 64];
        out.copy_from_slice(&data[..64]);
        rc4.crypt_in_place(&mut out);
        assert_eq!(hex_encode(&out), fields[1], "{len}-byte key");
    }
}

#[test]
fn murmur3_matches_the_compiled_original() {
    let data = data();

    for fields in required_cases("murmur") {
        let seed = u64::from_str_radix(fields[0], 16).unwrap();
        let len: usize = fields[1].parse().unwrap();
        let mut hash = murmur3::Murmur3::new_seeded(seed);
        hash.update(&data[..len]);
        assert_eq!(
            hex_encode(&hash.finalize()),
            fields[2],
            "seed {seed:#x}, {len} bytes"
        );
    }

    for fields in required_cases("murmurdefault") {
        let len: usize = fields[0].parse().unwrap();
        let mut hash = murmur3::Murmur3::new();
        hash.update(&data[..len]);
        assert_eq!(hex_encode(&hash.finalize()), fields[1], "{len} bytes");
    }

    for fields in required_cases("murmurchunks") {
        let seed = u64::from_str_radix(fields[0], 16).unwrap();
        let lens: Vec<usize> = fields[1..5]
            .iter()
            .map(|field| field.parse().unwrap())
            .collect();
        let mut hash = murmur3::Murmur3::new_seeded(seed);
        let mut pos = 0;
        for &len in &lens {
            hash.update(&data[pos..pos + len]);
            pos += len;
        }
        assert_eq!(pos, 64, "chunked input length");
        assert_eq!(
            hex_encode(&hash.finalize()),
            fields[5],
            "seed {seed:#x}, chunks {lens:?}"
        );
    }
}

#[test]
fn aes_ctr_matches_the_compiled_original() {
    let mut key = [0u8; aes_ctr::KEY_SIZE];
    for (i, byte) in key.iter_mut().enumerate() {
        *byte = (i * 7 + 3) as u8;
    }
    let mut input = [0u8; 64];
    for (i, byte) in input.iter_mut().enumerate() {
        *byte = (i * 11 + 5) as u8;
    }
    let mut iv = [0u8; aes_ctr::IV_SIZE];
    for (i, byte) in iv.iter_mut().enumerate() {
        *byte = (i * 3 + 1) as u8;
    }
    let mut full_iv = [0u8; 16];
    for (i, byte) in full_iv.iter_mut().enumerate() {
        *byte = (i * 5 + 2) as u8;
    }

    for kind in [
        "aesctr",
        "aesctrchunks",
        "aesctrfull",
        "aesctrinplace",
        "aesctrinc",
        "aesctrwrap",
        "aesctrincwrap",
    ] {
        for fields in required_cases(kind) {
            let out_len = match kind {
                "aesctrfull" | "aesctrwrap" => 32,
                "aesctrinc" | "aesctrincwrap" => 16,
                _ => 64,
            };
            let mut out = [0u8; 64];
            let mut ctr = aes_ctr::AesCtr::new(&key).unwrap();
            match kind {
                "aesctr" => {
                    ctr.set_iv(&iv);
                    ctr.crypt(&input[..out_len], &mut out[..out_len]).unwrap();
                }
                "aesctrchunks" => {
                    ctr.set_iv(&iv);
                    let mut pos = 0;
                    for len in [5, 11, 20, 28] {
                        ctr.crypt(&input[pos..pos + len], &mut out[pos..pos + len])
                            .unwrap();
                        pos += len;
                    }
                }
                "aesctrfull" => {
                    ctr.set_full_iv(&full_iv);
                    ctr.crypt(&input[..out_len], &mut out[..out_len]).unwrap();
                }
                "aesctrinplace" => {
                    ctr.set_iv(&iv);
                    out.copy_from_slice(&input);
                    ctr.crypt_in_place(&mut out);
                }
                "aesctrinc" => {
                    ctr.set_iv(&iv);
                    ctr.crypt(&input[..5], &mut out[..5]).unwrap();
                    ctr.increment_iv();
                    ctr.crypt(&input[5..16], &mut out[5..16]).unwrap();
                }
                "aesctrwrap" => {
                    let mut wrap = [0u8; 16];
                    wrap[8..].fill(0xff);
                    wrap[15] = 0xfe;
                    ctr.set_full_iv(&wrap);
                    ctr.crypt(&input[..out_len], &mut out[..out_len]).unwrap();
                }
                "aesctrincwrap" => {
                    ctr.set_full_iv(&[0xff; 16]);
                    ctr.increment_iv();
                    ctr.crypt(&input[..out_len], &mut out[..out_len]).unwrap();
                }
                _ => unreachable!(),
            }
            assert_eq!(
                &out[..out_len],
                hex_field(fields[0]).as_slice(),
                "{kind} output"
            );
            assert_eq!(
                ctr.iv().as_slice(),
                hex_field(fields[1]).as_slice(),
                "{kind} counter"
            );
        }
    }
}

#[test]
fn lfg_matches_the_compiled_original() {
    let data = data();

    for fields in required_cases("lfg") {
        let seed = u32::from_str_radix(fields[0], 16).unwrap();
        let mut lfg = lfg::Lfg::new(seed);
        for (step, expected) in fields[1..].iter().enumerate() {
            assert_eq!(
                lfg.get(),
                u32::from_str_radix(expected, 16).unwrap(),
                "lfg seed {seed:08x} step {step}"
            );
        }
    }

    for fields in required_cases("mlfg") {
        let seed = u32::from_str_radix(fields[0], 16).unwrap();
        let mut lfg = lfg::Lfg::new(seed);
        for (step, expected) in fields[1..].iter().enumerate() {
            assert_eq!(
                lfg.mlfg_get(),
                u32::from_str_radix(expected, 16).unwrap(),
                "mlfg seed {seed:08x} step {step}"
            );
        }
    }

    for fields in required_cases("bmg") {
        let seed = u32::from_str_radix(fields[0], 16).unwrap();
        let mut lfg = lfg::Lfg::new(seed);
        let [x, y] = lfg.bmg_get();
        assert_f64_close_bits(x, fields[1]);
        assert_f64_close_bits(y, fields[2]);
    }

    for fields in required_cases("lfgdata") {
        let len: usize = fields[0].parse().unwrap();
        let mut lfg = lfg::Lfg::from_data(&data[..len]).unwrap();
        for (step, expected) in fields[1..].iter().enumerate() {
            assert_eq!(
                lfg.get(),
                u32::from_str_radix(expected, 16).unwrap(),
                "lfgdata len {len} step {step}"
            );
        }
    }

    for fields in required_cases("lfgdatalimit") {
        let len: usize = fields[0].parse().unwrap();
        let expected: i32 = fields[1].parse().unwrap();
        let too_long = vec![0u8; len];
        assert!(matches!(
            lfg::Lfg::from_data(&too_long),
            Err(error) if error == expected
        ));
    }
}

#[test]
fn timestamp_matches_the_compiled_original() {
    for fields in required_cases("tstr") {
        let ts: i64 = fields[0].parse().unwrap();
        assert_eq!(timestamp::av_ts_make_string(ts), fields[1], "ts {ts}");
    }

    for fields in required_cases("ttime") {
        let ts: i64 = fields[0].parse().unwrap();
        let tb = rational::make_q(fields[1].parse().unwrap(), fields[2].parse().unwrap());
        assert_eq!(
            timestamp::av_ts_make_time_string(ts, tb),
            fields[3],
            "ts {ts}, tb {tb:?}"
        );
    }
}

#[test]
fn mastering_display_metadata_matches_the_compiled_original() {
    for fields in required_cases("mdalloc") {
        let md = mastering_display_metadata::AVMasteringDisplayMetadata::default();
        assert_eq!(
            fields[0].parse::<usize>().unwrap(),
            mastering_display_metadata::MASTERING_DISPLAY_METADATA_SIZE
        );
        assert_eq!(md.to_bytes().as_slice(), hex_field(fields[1]).as_slice());
        assert_eq!(
            mastering_display_metadata::AVMasteringDisplayMetadata::from_bytes(&md.to_bytes()),
            Some(md)
        );
    }

    for fields in required_cases("clalloc") {
        let cl = mastering_display_metadata::AVContentLightMetadata::default();
        assert_eq!(
            fields[0].parse::<usize>().unwrap(),
            mastering_display_metadata::CONTENT_LIGHT_METADATA_SIZE
        );
        assert_eq!(
            hex_field(fields[1]),
            vec![0u8; mastering_display_metadata::CONTENT_LIGHT_METADATA_SIZE]
        );
        assert_eq!((cl.max_cll, cl.max_fall), (0, 0));
    }

    for fields in required_cases("mdside") {
        let mut frame = frame::Frame::default();
        let side_data =
            mastering_display_metadata::av_mastering_display_metadata_create_side_data(&mut frame)
                .unwrap();
        assert_eq!(side_data.type_, fields[0].parse::<i32>().unwrap());
        assert_eq!(side_data.size(), fields[1].parse::<usize>().unwrap());
        assert_eq!(side_data.data(), hex_field(fields[2]).as_slice());
    }

    for fields in required_cases("clside") {
        let mut frame = frame::Frame::default();
        let side_data =
            mastering_display_metadata::av_content_light_metadata_create_side_data(&mut frame)
                .unwrap();
        assert_eq!(side_data.type_, fields[0].parse::<i32>().unwrap());
        assert_eq!(side_data.size(), fields[1].parse::<usize>().unwrap());
        assert_eq!(side_data.data(), hex_field(fields[2]).as_slice());
    }
}

#[test]
fn avutil_core_matches_the_compiled_original() {
    for fields in required_cases("medianame") {
        let value: i32 = fields[0].parse().unwrap();
        let expected = if fields[1] == "-" {
            None
        } else {
            Some(hex_field(fields[1]))
        };
        assert_eq!(
            utils::av_get_media_type_string(value).map(|name| name.as_bytes().to_vec()),
            expected
        );
    }

    for fields in required_cases("pictchar") {
        let value: i32 = fields[0].parse().unwrap();
        assert_eq!(
            utils::av_get_picture_type_char(value) as u32,
            fields[1].parse::<u32>().unwrap()
        );
    }

    for fields in required_cases("fourccstr") {
        let fourcc: u32 = fields[0].parse().unwrap();
        assert_eq!(
            utils::av_fourcc_make_string(fourcc).as_bytes(),
            hex_field(fields[1]).as_slice()
        );
    }

    for fields in required_cases("timebaseq") {
        assert_eq!(
            utils::av_get_time_base_q(),
            rational::Rational {
                num: fields[0].parse().unwrap(),
                den: fields[1].parse().unwrap(),
            }
        );
    }

    for fields in required_cases("avutver") {
        assert_eq!(version::avutil_version(), fields[0].parse::<u32>().unwrap());
    }

    for fields in required_cases("avutverparts") {
        assert_eq!(version::LIBAVUTIL_VERSION_MAJOR, fields[0].parse().unwrap());
        assert_eq!(version::LIBAVUTIL_VERSION_MINOR, fields[1].parse().unwrap());
        assert_eq!(version::LIBAVUTIL_VERSION_MICRO, fields[2].parse().unwrap());
    }

    for fields in required_cases("avutident") {
        assert_eq!(
            version::LIBAVUTIL_IDENT.as_bytes(),
            hex_field(fields[0]).as_slice()
        );
    }

    for fields in required_cases("nopts") {
        assert_eq!(avutil::AV_NOPTS_VALUE, fields[0].parse::<i64>().unwrap());
    }
}

#[test]
fn video_enc_params_matches_the_compiled_original() {
    use video_enc_params::{
        AV_VIDEO_BLOCK_PARAMS_SIZE, AV_VIDEO_ENC_PARAMS_BLOCKS_OFFSET, AV_VIDEO_ENC_PARAMS_H264,
        AV_VIDEO_ENC_PARAMS_MPEG2, AV_VIDEO_ENC_PARAMS_NONE, AV_VIDEO_ENC_PARAMS_SIZE,
        AV_VIDEO_ENC_PARAMS_VP9, AVVideoEncParams,
    };

    for fields in required_cases("veptype") {
        let expected = match fields[0] {
            "none" => AV_VIDEO_ENC_PARAMS_NONE,
            "vp9" => AV_VIDEO_ENC_PARAMS_VP9,
            "h264" => AV_VIDEO_ENC_PARAMS_H264,
            "mpeg2" => AV_VIDEO_ENC_PARAMS_MPEG2,
            other => panic!("unknown type {other}"),
        };
        assert_eq!(expected, fields[1].parse::<i32>().unwrap());
    }

    for fields in required_cases("vepsize") {
        assert_eq!(AV_VIDEO_ENC_PARAMS_SIZE, fields[0].parse().unwrap());
        assert_eq!(AV_VIDEO_BLOCK_PARAMS_SIZE, fields[1].parse().unwrap());
        assert_eq!(
            AV_VIDEO_ENC_PARAMS_BLOCKS_OFFSET,
            fields[2].parse().unwrap()
        );
    }

    for fields in required_cases("vepalloc") {
        let type_: i32 = fields[0].parse().unwrap();
        let nb: u32 = fields[1].parse().unwrap();
        let params = video_enc_params::av_video_enc_params_alloc(type_, nb).unwrap();
        assert_eq!(params.size(), fields[2].parse::<usize>().unwrap());
        assert_eq!(
            params.to_bytes().as_slice(),
            hex_field(fields[3]).as_slice()
        );
        assert_eq!(
            AVVideoEncParams::from_bytes(&params.to_bytes()),
            Some(params)
        );
    }

    for fields in required_cases("vepside") {
        let type_: i32 = fields[0].parse().unwrap();
        let nb: u32 = fields[1].parse().unwrap();
        let mut frame = frame::Frame::default();
        let side_data =
            video_enc_params::av_video_enc_params_create_side_data(&mut frame, type_, nb).unwrap();
        assert_eq!(side_data.type_, fields[2].parse::<i32>().unwrap());
        assert_eq!(side_data.size(), fields[3].parse::<usize>().unwrap());
        assert_eq!(side_data.data(), hex_field(fields[4]).as_slice());
    }
}

#[derive(Debug, PartialEq, Eq)]
struct QsortItem {
    key: i32,
    tag: i32,
}

fn parse_qsort_item(pair: &str) -> QsortItem {
    let (key, tag) = pair.split_once(':').unwrap();
    QsortItem {
        key: key.parse().unwrap(),
        tag: tag.parse().unwrap(),
    }
}

#[test]
fn qsort_matches_the_compiled_original() {
    for fields in required_cases("qsort") {
        let mut values: Vec<i32> = fields[0].split(',').map(|v| v.parse().unwrap()).collect();
        qsort::av_qsort(&mut values, |a, b| (a > b) as i32 - (a < b) as i32);
        let expected: Vec<i32> = fields[1].split(',').map(|v| v.parse().unwrap()).collect();
        assert_eq!(values, expected);
    }

    for fields in required_cases("msort") {
        let mut items: Vec<QsortItem> = fields[0].split(',').map(parse_qsort_item).collect();
        qsort::av_msort(&mut items, |a, b| {
            (a.key > b.key) as i32 - (a.key < b.key) as i32
        });
        let expected: Vec<QsortItem> = fields[1].split(',').map(parse_qsort_item).collect();
        assert_eq!(items, expected);
    }
}

#[test]
fn stereo3d_matches_the_compiled_original() {
    for fields in required_cases("s3dsize") {
        assert_eq!(
            fields[0].parse::<usize>().unwrap(),
            stereo3d::AV_STEREO3D_SIZE
        );
        let defaults = stereo3d::AVStereo3D::default();
        assert_eq!(
            defaults.to_bytes().as_slice(),
            hex_field(fields[1]).as_slice()
        );
        assert_eq!(
            stereo3d::AVStereo3D::from_bytes(&defaults.to_bytes()),
            Some(defaults)
        );
    }

    for fields in required_cases("s3dtype") {
        let value: u32 = fields[0].parse().unwrap();
        assert_eq!(
            stereo3d::av_stereo3d_type_name(value).as_bytes(),
            hex_field(fields[1]).as_slice()
        );
    }

    for fields in required_cases("s3dfrom") {
        let name = String::from_utf8(hex_field(fields[0])).unwrap();
        let expected: i32 = fields[1].parse().unwrap();
        assert_eq!(
            stereo3d::av_stereo3d_from_name(&name),
            (expected >= 0).then_some(expected)
        );
    }

    for fields in required_cases("s3dview") {
        let value: u32 = fields[0].parse().unwrap();
        assert_eq!(
            stereo3d::av_stereo3d_view_name(value).as_bytes(),
            hex_field(fields[1]).as_slice()
        );
    }

    for fields in required_cases("s3dviewfrom") {
        let name = String::from_utf8(hex_field(fields[0])).unwrap();
        let expected: i32 = fields[1].parse().unwrap();
        assert_eq!(
            stereo3d::av_stereo3d_view_from_name(&name),
            (expected >= 0).then_some(expected)
        );
    }

    for fields in required_cases("s3deye") {
        let value: u32 = fields[0].parse().unwrap();
        assert_eq!(
            stereo3d::av_stereo3d_primary_eye_name(value).as_bytes(),
            hex_field(fields[1]).as_slice()
        );
    }

    for fields in required_cases("s3deyefrom") {
        let name = String::from_utf8(hex_field(fields[0])).unwrap();
        let expected: i32 = fields[1].parse().unwrap();
        assert_eq!(
            stereo3d::av_stereo3d_primary_eye_from_name(&name),
            (expected >= 0).then_some(expected)
        );
    }

    for fields in required_cases("s3dside") {
        let mut frame = frame::Frame::default();
        let side_data = stereo3d::av_stereo3d_create_side_data(&mut frame).unwrap();
        assert_eq!(side_data.type_, fields[0].parse::<i32>().unwrap());
        assert_eq!(side_data.size(), fields[1].parse::<usize>().unwrap());
        assert_eq!(side_data.data(), hex_field(fields[2]).as_slice());
    }
}

#[test]
fn ffmath_matches_the_compiled_original() {
    for fields in required_cases("ffexp10") {
        let x = f64::from_bits(u64::from_str_radix(fields[0], 16).unwrap());
        assert_f64_close_bits(ffmath::ff_exp10(x), fields[1]);
    }

    for fields in required_cases("ffexp10f") {
        let x = f32::from_bits(u32::from_str_radix(fields[0], 16).unwrap());
        assert_f32_close_bits(ffmath::ff_exp10f(x), fields[1]);
    }

    for fields in required_cases("fffastpowf") {
        let x = f32::from_bits(u32::from_str_radix(fields[0], 16).unwrap());
        let y = f32::from_bits(u32::from_str_radix(fields[1], 16).unwrap());
        assert_f32_close_bits(ffmath::ff_fast_powf(x, y), fields[2]);
    }
}

fn tc_rate(fields: &[&str], first: usize) -> rational::Rational {
    rational::make_q(
        fields[first].parse().unwrap(),
        fields[first + 1].parse().unwrap(),
    )
}

#[test]
fn timecode_matches_the_compiled_original() {
    for fields in cases("tccheck") {
        assert_eq!(
            timecode::av_timecode_check_frame_rate(tc_rate(&fields, 0)),
            fields[2].parse::<i32>().unwrap()
        );
    }

    for fields in cases("tcinit") {
        let rate = tc_rate(&fields, 0);
        let flags: u32 = fields[2].parse().unwrap();
        let start: i32 = fields[3].parse().unwrap();
        let ret: i32 = fields[4].parse().unwrap();
        let got = timecode::av_timecode_init(rate, flags, start);
        if ret < 0 {
            assert_eq!(got.err(), Some(ret));
        } else {
            let tc = got.unwrap();
            assert_eq!(tc.fps, fields[5].parse::<u32>().unwrap());
            assert_eq!(tc.start, fields[6].parse::<i32>().unwrap());
            assert_eq!(tc.rate, tc_rate(&fields, 7));
        }
    }

    for fields in cases("tcparts") {
        let got = timecode::av_timecode_init_from_components(
            tc_rate(&fields, 0),
            fields[2].parse().unwrap(),
            fields[3].parse().unwrap(),
            fields[4].parse().unwrap(),
            fields[5].parse().unwrap(),
            fields[6].parse().unwrap(),
        );
        let ret: i32 = fields[7].parse().unwrap();
        if ret < 0 {
            assert_eq!(got.err(), Some(ret));
        } else {
            let tc = got.unwrap();
            assert_eq!(tc.start, fields[8].parse::<i32>().unwrap());
            assert_eq!(tc.fps, fields[9].parse::<u32>().unwrap());
        }
    }

    for fields in cases("tcparse") {
        let text = String::from_utf8(hex_decode(fields[2])).unwrap();
        let got = timecode::av_timecode_init_from_string(tc_rate(&fields, 0), &text);
        let ret: i32 = fields[3].parse().unwrap();
        if ret < 0 {
            assert_eq!(got.err(), Some(ret));
        } else {
            let tc = got.unwrap();
            assert_eq!(
                tc.flags & timecode::AV_TIMECODE_FLAG_DROPFRAME != 0,
                fields[4] == "1"
            );
            assert_eq!(tc.start, fields[5].parse::<i32>().unwrap());
        }
    }

    for fields in cases("tcstr") {
        let tc = timecode::av_timecode_init(
            tc_rate(&fields, 0),
            fields[2].parse().unwrap(),
            fields[3].parse().unwrap(),
        )
        .unwrap();
        assert_eq!(
            timecode::av_timecode_make_string(&tc, fields[4].parse().unwrap()),
            fields[5]
        );
    }

    for fields in cases("tcsfromframe") {
        let tc = timecode::av_timecode_init(
            tc_rate(&fields, 0),
            fields[2].parse().unwrap(),
            fields[3].parse().unwrap(),
        )
        .unwrap();
        assert_eq!(
            timecode::av_timecode_get_smpte_from_framenum(&tc, fields[4].parse().unwrap()),
            u32::from_str_radix(fields[5], 16).unwrap()
        );
    }

    for fields in cases("tcsmpte") {
        assert_eq!(
            timecode::av_timecode_get_smpte(
                tc_rate(&fields, 0),
                fields[2].parse().unwrap(),
                fields[3].parse().unwrap(),
                fields[4].parse().unwrap(),
                fields[5].parse().unwrap(),
                fields[6].parse().unwrap(),
            ),
            u32::from_str_radix(fields[7], 16).unwrap()
        );
    }

    for fields in cases("tcsmpte1") {
        assert_eq!(
            timecode::av_timecode_make_smpte_tc_string(
                u32::from_str_radix(fields[0], 16).unwrap(),
                true,
            ),
            fields[1]
        );
    }

    for fields in cases("tcsmpte2") {
        assert_eq!(
            timecode::av_timecode_make_smpte_tc_string2(
                tc_rate(&fields, 0),
                u32::from_str_radix(fields[2], 16).unwrap(),
                fields[3] == "1",
                fields[4] == "1",
            ),
            fields[5]
        );
    }

    for fields in cases("tcmpeg") {
        assert_eq!(
            timecode::av_timecode_make_mpeg_tc_string(u32::from_str_radix(fields[0], 16).unwrap()),
            fields[1]
        );
    }

    for fields in cases("tcadjust") {
        assert_eq!(
            timecode::av_timecode_adjust_ntsc_framenum2(
                fields[0].parse().unwrap(),
                fields[1].parse().unwrap(),
            ),
            fields[2].parse::<i32>().unwrap()
        );
    }

    for fields in cases("tcfields") {
        let got = timecode_internal::ff_timecode_set_smpte(
            tc_rate(&fields, 0),
            u32::from_str_radix(fields[2], 16).unwrap(),
            fields[3] == "1",
            fields[4] == "1",
        );
        assert_eq!(got.drop, fields[5] == "1");
        assert_eq!(got.hh, fields[6].parse::<u32>().unwrap());
        assert_eq!(got.mm, fields[7].parse::<u32>().unwrap());
        assert_eq!(got.ss, fields[8].parse::<u32>().unwrap());
        assert_eq!(got.ff, fields[9].parse::<u32>().unwrap());
    }
}

fn channel_layout(mask: u64) -> AVChannelLayout {
    AVChannelLayout {
        order: AVChannelOrder::Native,
        nb_channels: mask.count_ones() as i32,
        mask,
        map: Vec::new(),
    }
}

fn frame_plane0_hash(frame: &frame::Frame) -> u64 {
    if frame.height <= 0 || frame.linesize[0] <= 0 {
        return 0;
    }
    let bytes = imgutils::av_image_get_linesize(frame.format, frame.width, 0).unwrap();
    if bytes <= 0 {
        return 0;
    }
    let data = frame.data(0).unwrap();
    let mut hash = 1_469_598_103_934_665_603u64;
    for row in 0..frame.height as usize {
        let start = row * frame.linesize[0] as usize;
        for byte in &data[start..start + bytes as usize] {
            hash ^= u64::from(*byte);
            hash = hash.wrapping_mul(1_099_511_628_211);
        }
    }
    hash
}

fn fill_frame_plane(frame: &mut frame::Frame, plane: usize, rows: usize) {
    let size = frame.linesize[plane] as usize * rows;
    let bytes = pattern(size);
    frame.data_mut(plane).unwrap()[..size].copy_from_slice(&bytes);
}

#[test]
fn frame_defaults_and_side_data_descriptors_match_the_compiled_original() {
    let records = cases("framedefault");
    assert_eq!(records.len(), 1);
    let fields = &records[0];
    let frame = frame::av_frame_alloc();
    let at = |index: usize| fields[index].parse::<i64>().unwrap();
    assert_eq!(frame.format, at(0) as i32);
    assert_eq!(frame.width, at(1) as i32);
    assert_eq!(frame.height, at(2) as i32);
    assert_eq!(frame.nb_samples, at(3) as i32);
    assert_eq!(frame.pts, at(4));
    assert_eq!(frame.pkt_dts, at(5));
    assert_eq!(frame.best_effort_timestamp, at(6));
    assert_eq!(frame.time_base.num, at(7) as i32);
    assert_eq!(frame.time_base.den, at(8) as i32);
    assert_eq!(frame.sample_aspect_ratio.num, at(9) as i32);
    assert_eq!(frame.sample_aspect_ratio.den, at(10) as i32);
    assert_eq!(frame.color_range, at(11) as i32);
    assert_eq!(frame.color_primaries, at(12) as i32);
    assert_eq!(frame.color_trc, at(13) as i32);
    assert_eq!(frame.colorspace, at(14) as i32);
    assert_eq!(frame.chroma_location, at(15) as i32);
    assert_eq!(frame.alpha_mode, at(16) as i32);
    assert_eq!(frame.flags, at(17) as i32);
    assert_eq!(frame.pict_type, at(18) as i32);
    assert_eq!(frame.ch_layout.order as i32, at(19) as i32);
    assert_eq!(frame.ch_layout.nb_channels, at(20) as i32);
    assert_eq!(i32::from(frame.data(0).is_some()), at(21) as i32);
    assert_eq!(i32::from(frame.buffer(0).is_some()), at(22) as i32);
    assert_eq!(frame.side_data().len(), at(23) as usize);
    assert_eq!(
        i32::from(frame.uses_extended_data_array()),
        1 - at(24) as i32
    );

    for fields in cases("framesddesc") {
        let type_: i32 = fields[0].parse().unwrap();
        let has_descriptor: i32 = fields[1].parse().unwrap();
        let props: u32 = fields[2].parse().unwrap();
        let name = if fields[3] == "-" {
            None
        } else {
            Some(String::from_utf8(hex_decode(fields[3])).unwrap())
        };
        let descriptor = frame::av_frame_side_data_desc(type_);
        assert_eq!(i32::from(descriptor.is_some()), has_descriptor);
        assert_eq!(
            descriptor.map(|descriptor| descriptor.props),
            (has_descriptor == 1).then_some(props)
        );
        assert_eq!(
            descriptor.map(|descriptor| descriptor.name),
            name.as_deref()
        );
        assert_eq!(frame::av_frame_side_data_name(type_), name.as_deref());
    }
}

#[test]
fn frame_video_buffers_match_the_compiled_original() {
    for fields in cases("framevideo") {
        let format: i32 = fields[0].parse().unwrap();
        let width: i32 = fields[1].parse().unwrap();
        let height: i32 = fields[2].parse().unwrap();
        let align: i32 = fields[3].parse().unwrap();
        let ret: i32 = fields[4].parse().unwrap();
        let mut frame = frame::Frame::video(format, width, height);
        assert_eq!(
            frame::av_frame_get_buffer(&mut frame, align).is_ok(),
            ret == 0
        );
        if ret != 0 {
            continue;
        }
        for plane in 0..4 {
            assert_eq!(
                frame.linesize[plane],
                fields[5 + plane].parse::<i32>().unwrap()
            );
        }
        let base = frame.data(0).unwrap().as_ptr();
        for plane in 0..4 {
            let expected: i64 = fields[9 + plane].parse().unwrap();
            let actual = frame
                .data(plane)
                .map_or(-1, |data| (data.as_ptr() as isize - base as isize) as i64);
            assert_eq!(actual, expected, "{format} {width}x{height} plane {plane}");
        }
        assert_eq!(frame.buffer(0).unwrap().size(), fields[13].parse().unwrap());
        assert_eq!(frame.buffer_count(), fields[14].parse().unwrap());
        assert_eq!(
            i32::from(frame.uses_extended_data_array()),
            1 - fields[15].parse::<i32>().unwrap()
        );
        assert_eq!(i32::from(frame.is_writable()), fields[16].parse().unwrap());
        assert_eq!(frame.side_data().len(), fields[17].parse().unwrap());
        for plane in 0..4 {
            let expected: i32 = fields[18 + plane].parse().unwrap();
            let actual = i32::from(
                frame::av_frame_get_plane_buffer(&frame, plane as i32)
                    .is_some_and(|buffer| buffer.is_same_buffer(frame.buffer(0).unwrap())),
            );
            assert_eq!(actual, expected);
        }
        assert_eq!(frame_plane0_hash(&frame), hash_field(fields[22]));
    }
}

#[test]
fn frame_audio_buffers_match_the_compiled_original() {
    for fields in cases("frameaudio") {
        let format: i32 = fields[0].parse().unwrap();
        let nb_samples: i32 = fields[1].parse().unwrap();
        let channels: i32 = fields[2].parse().unwrap();
        let mask: u64 = fields[3].parse().unwrap();
        let align: i32 = fields[4].parse().unwrap();
        let ret: i32 = fields[5].parse().unwrap();
        let mut frame = frame::Frame::audio(format, nb_samples, channel_layout(mask));
        frame.sample_rate = 48_000;
        assert_eq!(frame.ch_layout.nb_channels, channels);
        assert_eq!(
            frame::av_frame_get_buffer(&mut frame, align).is_ok(),
            ret == 0
        );
        if ret != 0 {
            continue;
        }
        assert_eq!(frame.linesize[0], fields[6].parse::<i32>().unwrap());
        let planes: usize = fields[7].parse().unwrap();
        let expected_align = if align > 0 { align as usize } else { 64 };
        for plane in 0..planes {
            let expected_remainder: usize = fields[8 + plane * 2].parse().unwrap();
            let expected_size: usize = fields[9 + plane * 2].parse().unwrap();
            let buffer = frame.buffer(plane).unwrap();
            let data = frame.data(plane).unwrap();
            assert_eq!(data.as_ptr() as usize % expected_align, expected_remainder);
            assert_eq!(buffer.size(), expected_size);
        }
        let next = 8 + planes * 2;
        assert_eq!(frame.buffer_count(), fields[next].parse().unwrap());
        assert_eq!(
            frame.extended_buffer_count(),
            fields[next + 1].parse().unwrap()
        );
        assert_eq!(
            i32::from(frame.uses_extended_data_array()),
            1 - fields[next + 2].parse::<i32>().unwrap()
        );
        assert_eq!(
            i32::from(frame.is_writable()),
            fields[next + 3].parse().unwrap()
        );
        for plane in 0..planes {
            let expected: i32 = fields[next + 4 + plane].parse().unwrap();
            let actual = i32::from(
                frame::av_frame_get_plane_buffer(&frame, plane as i32)
                    .is_some_and(|buffer| buffer.is_same_buffer(frame.buffer(plane).unwrap())),
            );
            assert_eq!(actual, expected);
        }
    }
}

#[test]
fn frame_cropping_matches_the_compiled_original() {
    for fields in cases("framecrop") {
        let format: i32 = fields[0].parse().unwrap();
        let width: i32 = fields[1].parse().unwrap();
        let height: i32 = fields[2].parse().unwrap();
        let mut frame = frame::Frame::video(format, width, height);
        assert_eq!(
            frame::av_frame_get_buffer(&mut frame, 0).is_ok(),
            fields[8] == "0"
        );
        fill_frame_plane(&mut frame, 0, height as usize);
        let base = frame.data(0).unwrap().as_ptr();
        frame.crop_left = fields[3].parse().unwrap();
        frame.crop_top = fields[4].parse().unwrap();
        frame.crop_right = fields[5].parse().unwrap();
        frame.crop_bottom = fields[6].parse().unwrap();
        let flags: i32 = fields[7].parse().unwrap();
        let expected_ret: i32 = fields[9].parse().unwrap();
        let result = frame::av_frame_apply_cropping(&mut frame, flags);
        assert_eq!(result.is_ok(), expected_ret == 0);
        if expected_ret != 0 {
            assert_eq!(result.err(), Some(expected_ret));
            continue;
        }
        assert_eq!(frame.width, fields[10].parse::<i32>().unwrap());
        assert_eq!(frame.height, fields[11].parse::<i32>().unwrap());
        assert_eq!(frame.crop_left, fields[12].parse::<usize>().unwrap());
        assert_eq!(frame.crop_top, fields[13].parse::<usize>().unwrap());
        assert_eq!(frame.crop_right, fields[14].parse::<usize>().unwrap());
        assert_eq!(frame.crop_bottom, fields[15].parse::<usize>().unwrap());
        for plane in 0..4 {
            assert_eq!(
                frame.linesize[plane],
                fields[16 + plane].parse::<i32>().unwrap()
            );
        }
        for plane in 0..4 {
            let expected: i64 = fields[20 + plane].parse().unwrap();
            let actual = frame
                .data(plane)
                .map_or(-1, |data| (data.as_ptr() as isize - base as isize) as i64);
            assert_eq!(actual, expected);
        }
        assert_eq!(frame_plane0_hash(&frame), hash_field(fields[24]));
    }
}

#[test]
fn frame_ref_clone_replace_and_move_match_the_compiled_original() {
    let ref_record = &cases("frameref")[0];
    let get_ret: i32 = ref_record[0].parse().unwrap();
    let ref_ret: i32 = ref_record[1].parse().unwrap();
    let data_same: i32 = ref_record[2].parse().unwrap();
    let buffer_data_same: i32 = ref_record[3].parse().unwrap();
    let expected_hash = hash_field(ref_record[4]);
    let side_count: usize = ref_record[5].parse().unwrap();
    let side_data_same: i32 = ref_record[6].parse().unwrap();

    let mut src = frame::Frame::video(pixfmt::AV_PIX_FMT_YUV420P, 8, 6);
    assert_eq!(
        frame::av_frame_get_buffer(&mut src, 0).is_ok(),
        get_ret == 0
    );
    fill_frame_plane(&mut src, 0, 6);
    fill_frame_plane(&mut src, 1, 3);
    fill_frame_plane(&mut src, 2, 3);
    let side = frame::av_frame_new_side_data(&mut src, frame::AV_FRAME_DATA_A53_CC, 4).unwrap();
    side.data_mut().unwrap().copy_from_slice(&pattern(4));
    let side_pointer = side.data().as_ptr();

    let mut reference = frame::Frame::default();
    assert_eq!(
        frame::av_frame_ref(&mut reference, &src).is_ok(),
        ref_ret == 0
    );
    assert_eq!(
        i32::from(reference.data(0).unwrap().as_ptr() == src.data(0).unwrap().as_ptr()),
        data_same
    );
    assert_eq!(
        i32::from(
            reference.buffer(0).unwrap().data().as_ptr() == src.buffer(0).unwrap().data().as_ptr()
        ),
        buffer_data_same
    );
    assert_eq!(frame_plane0_hash(&reference), expected_hash);
    assert_eq!(reference.side_data().len(), side_count);
    assert_eq!(
        i32::from(reference.side_data()[0].data().as_ptr() == side_pointer),
        side_data_same
    );

    let write_record = &cases("framemakewritable")[0];
    let write_ret: i32 = write_record[0].parse().unwrap();
    let data_differs: i32 = write_record[1].parse().unwrap();
    let writable: i32 = write_record[2].parse().unwrap();
    let write_hash = hash_field(write_record[3]);
    assert_eq!(
        frame::av_frame_make_writable(&mut reference).is_ok(),
        write_ret == 0
    );
    assert_eq!(
        i32::from(reference.data(0).unwrap().as_ptr() != src.data(0).unwrap().as_ptr()),
        data_differs
    );
    assert_eq!(i32::from(reference.is_writable()), writable);
    assert_eq!(frame_plane0_hash(&reference), write_hash);

    let clone_record = &cases("frameclone")[0];
    let clone = frame::av_frame_clone(&src).unwrap();
    assert_eq!(1, clone_record[0].parse::<i32>().unwrap());
    assert_eq!(
        i32::from(clone.data(0).unwrap().as_ptr() == src.data(0).unwrap().as_ptr()),
        clone_record[1].parse::<i32>().unwrap()
    );
    assert_eq!(clone.side_data().len(), clone_record[2].parse().unwrap());
    assert_eq!(frame_plane0_hash(&clone), hash_field(clone_record[3]));

    let replace_record = &cases("framereplace")[0];
    let mut target = frame::Frame::video(pixfmt::AV_PIX_FMT_YUV420P, 2, 2);
    frame::av_frame_get_buffer(&mut target, 0).unwrap();
    assert_eq!(
        frame::av_frame_replace(&mut target, &src).is_ok(),
        replace_record[0].parse::<i32>().unwrap() == 0
    );
    assert_eq!(
        i32::from(target.data(0).unwrap().as_ptr() == src.data(0).unwrap().as_ptr()),
        replace_record[1].parse::<i32>().unwrap()
    );
    assert_eq!(target.side_data().len(), replace_record[2].parse().unwrap());
    assert_eq!(frame_plane0_hash(&target), hash_field(replace_record[3]));
    assert_eq!(target.width, replace_record[4].parse().unwrap());

    let move_record = &cases("framemove")[0];
    let mut moved = frame::Frame::default();
    frame::av_frame_move_ref(&mut moved, &mut src);
    assert_eq!(
        i32::from(moved.data(0).is_some()),
        move_record[0].parse::<i32>().unwrap()
    );
    assert_eq!(moved.format, move_record[1].parse::<i32>().unwrap());
    assert_eq!(src.format, move_record[2].parse::<i32>().unwrap());
    assert_eq!(frame_plane0_hash(&moved), hash_field(move_record[3]));
}

#[test]
fn frame_side_data_matches_the_compiled_original() {
    let new_record = &cases("framesdnew")[0];
    let mut frame = frame::Frame::default();
    let (first_type, first_size, first_hash) = {
        let first =
            frame::av_frame_new_side_data(&mut frame, frame::AV_FRAME_DATA_PANSCAN, 6).unwrap();
        first.data_mut().unwrap().copy_from_slice(&pattern(6));
        (first.type_, first.size(), fnv1a(first.data()))
    };
    assert_eq!(1, new_record[0].parse::<i32>().unwrap());
    assert_eq!(frame.side_data().len(), new_record[1].parse().unwrap());
    assert_eq!(first_type, new_record[2].parse::<i32>().unwrap());
    assert_eq!(first_hash, hash_field(new_record[3]));
    assert_eq!(first_size, new_record[4].parse().unwrap());
    assert_eq!(
        frame::av_frame_get_side_data(&frame, frame::AV_FRAME_DATA_PANSCAN).is_some(),
        new_record[5] == "1"
    );

    let duplicate = frame::av_frame_new_side_data(&mut frame, frame::AV_FRAME_DATA_PANSCAN, 2);
    let duplicate_record = &cases("framesddup")[0];
    assert_eq!(duplicate.is_ok(), duplicate_record[0] == "1");
    assert_eq!(
        frame.side_data().len(),
        duplicate_record[1].parse().unwrap()
    );

    for size in [3, 2] {
        let multi =
            frame::av_frame_new_side_data(&mut frame, frame::AV_FRAME_DATA_SEI_UNREGISTERED, size)
                .unwrap();
        multi.data_mut().unwrap().copy_from_slice(&pattern(size));
    }
    let multi_record = &cases("framesdmulti")[0];
    assert_eq!(frame.side_data().len(), multi_record[1].parse().unwrap());
    assert_eq!(frame.side_data()[3].type_, multi_record[2].parse().unwrap());

    let props_record = &cases("framesdprops")[0];
    frame::av_frame_side_data_remove_by_props(
        frame.side_data_mut(),
        frame::AV_SIDE_DATA_PROP_SIZE_DEPENDENT as i32,
    );
    assert_eq!(frame.side_data().len(), props_record[0].parse().unwrap());
    for (index, fields) in props_record[1..].iter().enumerate() {
        assert_eq!(
            frame.side_data()[index].type_,
            fields.parse::<i32>().unwrap()
        );
    }

    let clone_record = &cases("framesdclone")[0];
    let mut owner = frame::Frame::default();
    let source =
        frame::av_frame_new_side_data(&mut owner, frame::AV_FRAME_DATA_PANSCAN, 4).unwrap();
    source.data_mut().unwrap().copy_from_slice(&pattern(4));
    let mut array = Vec::new();
    side_data::av_frame_side_data_clone(&mut array, source, 0).unwrap();
    assert_eq!(array.len(), clone_record[1].parse().unwrap());
    assert_eq!(
        i32::from(array[0].buffer().is_same_buffer(source.buffer())),
        clone_record[2].parse().unwrap()
    );
    assert_eq!(
        buffer::av_buffer_get_ref_count(source.buffer()),
        clone_record[3].parse().unwrap()
    );
    assert_eq!(fnv1a(array[0].data()), hash_field(clone_record[4]));
    assert_eq!(
        side_data::av_frame_side_data_clone(&mut array, source, 0).err(),
        Some(error::AVERROR_EEXIST)
    );
    let clone_record = &cases("framesdclone")[0];
    assert_eq!(
        clone_record[5].parse::<i32>().unwrap(),
        error::AVERROR_EEXIST
    );
    let replace_record = &cases("framesdrepl")[0];
    side_data::av_frame_side_data_clone(&mut array, source, frame::AV_FRAME_SIDE_DATA_FLAG_REPLACE)
        .unwrap();
    assert_eq!(array.len(), replace_record[1].parse().unwrap());
    assert_eq!(fnv1a(array[0].data()), hash_field(replace_record[2]));
    side_data::av_frame_side_data_free(&mut array);
    assert!(array.is_empty());

    let add_record = &cases("framesdadd")[0];
    let mut add_array = Vec::new();
    let mut buffer = Some(buffer::av_buffer_alloc(4).unwrap());
    buffer
        .as_mut()
        .unwrap()
        .data_mut()
        .unwrap()
        .copy_from_slice(&pattern(4));
    let added = side_data::av_frame_side_data_add(
        &mut add_array,
        frame::AV_FRAME_DATA_A53_CC,
        &mut buffer,
        frame::AV_FRAME_SIDE_DATA_FLAG_NEW_REF,
    )
    .unwrap();
    let added_refcount = buffer::av_buffer_get_ref_count(added.buffer());
    assert_eq!(add_record[0].parse::<i32>().unwrap(), 1);
    assert_eq!(add_array.len(), add_record[1].parse().unwrap());
    assert_eq!(i32::from(buffer.is_some()), add_record[2].parse().unwrap());
    assert_eq!(added_refcount, add_record[3].parse().unwrap());
    assert_eq!(
        buffer::av_buffer_get_ref_count(buffer.as_ref().unwrap()),
        add_record[4].parse().unwrap()
    );
    side_data::av_frame_side_data_free(&mut add_array);

    let move_record = &cases("framesdframemove")[0];
    let mut moved = frame::Frame::default();
    frame::av_frame_move_ref(&mut moved, &mut owner);
    assert_eq!(owner.side_data().len(), move_record[0].parse().unwrap());
    assert_eq!(moved.side_data().len(), move_record[1].parse().unwrap());
}
