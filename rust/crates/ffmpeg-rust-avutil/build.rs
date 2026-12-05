//! Assembles the retained x86 assembly copied under `rust/asm/`.
//!
//! The original build compiles `.asm` sources with
//! `nasm -f <format> -I<source root>/ -I<file dir>/ -Pconfig.asm`
//! (`ffbuild/common.mak`). This script does the same, using the
//! configure-generated `config.asm` recorded under `rust/asm/config/` and the
//! per-format source list under `rust/asm/selection/`. The assembly itself is
//! never modified; see "Assembly and ISA-specific code policy" in `RUST.md`.

use std::env;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    println!("cargo:rustc-check-cfg=cfg(ffmpeg_rust_asm)");

    let manifest_dir =
        PathBuf::from(env::var_os("CARGO_MANIFEST_DIR").expect("CARGO_MANIFEST_DIR is set"));
    let asm_root = manifest_dir.join("..").join("..").join("asm");
    let out_dir = PathBuf::from(env::var_os("OUT_DIR").expect("OUT_DIR is set"));

    let Some(format) = nasm_format() else {
        // No nasm output format for this target: nothing to assemble here.
        write_have_module(&out_dir, "");
        return;
    };

    // The CPUEXT predicate families of `libavutil/x86/cpu.h` test
    // configure-time HAVE_* defines; give the port the recorded values.
    let recorded_config = fs::read_to_string(asm_root.join("config").join(format!("{format}.asm")))
        .unwrap_or_default();
    write_have_module(&out_dir, &recorded_config);
    let selection_path = asm_root.join("selection").join(format!("{format}.txt"));
    println!("cargo:rerun-if-changed={}", selection_path.display());
    let Ok(selection) = fs::read_to_string(&selection_path) else {
        return;
    };
    let sources: Vec<&str> = selection
        .lines()
        .map(str::trim)
        .filter(|line| !line.is_empty() && !line.starts_with('#'))
        .collect();
    if sources.is_empty() {
        return;
    }

    let config = asm_root.join("config").join(format!("{format}.asm"));
    println!("cargo:rerun-if-changed={}", config.display());
    assert!(
        config.is_file(),
        "missing assembler config for {format}: {}",
        config.display()
    );

    // The Rust x86 detection reports these extensions without build-time gates
    // of its own, and the lls dispatch assumes the kernels are assembled; fail
    // loudly if the recorded configuration stops enabling either set.
    let config_text = fs::read_to_string(&config).expect("read the assembler config");
    for define in [
        "HAVE_SSE",
        "HAVE_AVX",
        "HAVE_AVX2",
        "HAVE_AVX512",
        "HAVE_AVX512ICL",
        "HAVE_AVXVNNI",
        "HAVE_SSE2_EXTERNAL",
        "HAVE_AVX_EXTERNAL",
        "HAVE_FMA3_EXTERNAL",
    ] {
        assert!(
            config_text
                .lines()
                .any(|line| line.split_whitespace().eq(["%define", define, "1"])),
            "{define} is not enabled in {}; the x86 CPU dispatch assumes it",
            config.display()
        );
    }

    let nasm = env::var("NASM").unwrap_or_else(|_| "nasm".to_string());
    for source in sources {
        let src = asm_root.join(source);
        println!("cargo:rerun-if-changed={}", src.display());
        let obj = out_dir.join("asm").join(source).with_extension("obj");
        if let Some(parent) = obj.parent() {
            fs::create_dir_all(parent).expect("create object directory");
        }
        let output = Command::new(&nasm)
            .arg("-f")
            .arg(format)
            .arg(format!("-I{}/", asm_root.display()))
            .arg(format!(
                "-I{}/",
                src.parent().expect("source has a parent").display()
            ))
            .arg(format!("-P{}", config.display()))
            .arg("-o")
            .arg(&obj)
            .arg(&src)
            .output()
            .unwrap_or_else(|error| {
                panic!("cannot run `{nasm}`: {error}; set NASM or install nasm")
            });
        assert!(
            output.status.success(),
            "nasm failed for {source}:\n{}{}",
            String::from_utf8_lossy(&output.stdout),
            String::from_utf8_lossy(&output.stderr),
        );
        println!("cargo:rustc-link-arg={}", obj.display());
    }

    println!("cargo:rustc-cfg=ffmpeg_rust_asm");
}

/// Every `HAVE_*` define the `CPUEXT_*` families of `libavutil/x86/cpu.h` test.
const HAVE_GATES: &[&str] = &[
    // CPUEXT: the plain feature gates.
    "HAVE_MMX",
    "HAVE_MMXEXT",
    "HAVE_SSE",
    "HAVE_SSE2",
    "HAVE_SSE3",
    "HAVE_SSSE3",
    "HAVE_SSE4",
    "HAVE_SSE42",
    "HAVE_AVX",
    "HAVE_XOP",
    "HAVE_FMA3",
    "HAVE_FMA4",
    "HAVE_AVX2",
    "HAVE_AESNI",
    "HAVE_CLMUL",
    "HAVE_AVX512",
    "HAVE_AVXVNNI",
    // CPUEXT_SUFFIX(..., _EXTERNAL, ...): the external assembly gates.
    "HAVE_MMX_EXTERNAL",
    "HAVE_MMXEXT_EXTERNAL",
    "HAVE_SSE_EXTERNAL",
    "HAVE_SSE2_EXTERNAL",
    "HAVE_SSE3_EXTERNAL",
    "HAVE_SSSE3_EXTERNAL",
    "HAVE_SSE4_EXTERNAL",
    "HAVE_SSE42_EXTERNAL",
    "HAVE_AVX_EXTERNAL",
    "HAVE_XOP_EXTERNAL",
    "HAVE_FMA3_EXTERNAL",
    "HAVE_FMA4_EXTERNAL",
    "HAVE_AVX2_EXTERNAL",
    "HAVE_AESNI_EXTERNAL",
    "HAVE_CLMUL_EXTERNAL",
    "HAVE_AVX512_EXTERNAL",
    "HAVE_AVX512ICL_EXTERNAL",
    "HAVE_AVXVNNI_EXTERNAL",
    // CPUEXT_SUFFIX(..., _INLINE, ...): the C inline assembly gates.
    "HAVE_MMX_INLINE",
    "HAVE_MMXEXT_INLINE",
    "HAVE_SSE_INLINE",
    "HAVE_SSE2_INLINE",
    "HAVE_SSE3_INLINE",
    "HAVE_SSSE3_INLINE",
    "HAVE_SSE4_INLINE",
    "HAVE_SSE42_INLINE",
    "HAVE_AVX_INLINE",
    "HAVE_XOP_INLINE",
    "HAVE_FMA3_INLINE",
    "HAVE_FMA4_INLINE",
    "HAVE_AVX2_INLINE",
    "HAVE_AESNI_INLINE",
];

/// Write the recorded configure defines as constants for `src/x86/cpu.rs`.
fn write_have_module(out_dir: &Path, config: &str) {
    let mut source = String::from(
        "// Generated by build.rs from rust/asm/config/<format>.asm.\n\
         // These are the configure-time gates the original CPUEXT macros test.\n",
    );
    for &name in HAVE_GATES {
        let enabled = config
            .lines()
            .any(|line| line.split_whitespace().eq(["%define", name, "1"]));
        source.push_str(&format!("pub const {name}: bool = {enabled};\n"));
    }
    fs::write(out_dir.join("have.rs"), source).expect("write the HAVE_* constants");
}

/// The nasm output format the original build selects for this target.
fn nasm_format() -> Option<&'static str> {
    let arch = env::var("CARGO_CFG_TARGET_ARCH").ok()?;
    let os = env::var("CARGO_CFG_TARGET_OS").ok()?;
    match (arch.as_str(), os.as_str()) {
        ("x86_64", "windows") => Some("win64"),
        ("x86", "windows") => Some("win32"),
        ("x86_64", "linux" | "android" | "freebsd" | "netbsd" | "openbsd" | "dragonfly") => {
            Some("elf64")
        }
        ("x86", "linux" | "android" | "freebsd" | "netbsd" | "openbsd" | "dragonfly") => {
            Some("elf32")
        }
        ("x86_64", "macos" | "ios") => Some("macho64"),
        _ => None,
    }
}
