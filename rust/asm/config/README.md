# Assembler configuration

`win64.asm` is the `config.asm` that the original build generates with
`configure`. It is a byte-for-byte copy: the Rust build passes it to nasm with
`-P`, exactly as `ffbuild/common.mak` does.

It was produced from the tracked original `configure`, run out of tree so that
nothing was written into the source tree:

```sh
mkdir -p /tmp/ffbuild && cd /tmp/ffbuild
C:/path/to/FFmpeg-rust/configure --disable-everything --disable-programs \
    --disable-doc --disable-network --disable-autodetect
cp config.asm C:/path/to/FFmpeg-rust/rust/asm/config/win64.asm
```

Recorded 2026-12-01 and regenerated 2026-12-07 with gcc 16.2.0 (MSYS2 UCRT64) and GNU Make 4.4.1 on
Windows, with NASM 3.02; the compiler the file was configured with is recorded
in its own `%define` values. The `--disable-everything` options only turn components off;
the `ARCH_*` and `HAVE_*` values that select assembly paths are assembler and
host capabilities. Regenerate this file whenever the configure feature list
changes: nasm treats an undefined macro in `%if` as an error, so the file must
stay complete for every selected source.

One file is needed per nasm output format (`win64`, `elf64`, `macho64`, ...).
Only `win64` exists so far, so only win64 targets assemble retained assembly.
