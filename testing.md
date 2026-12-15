# testing

run everything from `nix develop`, whose nightly rustc has the sanitizers.

```sh
# known-answer, batch and doc tests, and the harness's differential test
cargo test --workspace --release
```

`tests/kat.rs` hashes every known-answer message with `digest`, with one
`update`, through eight sequences of `update` calls cut at seeded random
offsets, some of them empty and about half of them within two bytes of a
block boundary, and in every lane of `digest_batch`. a failure prints the
offsets and the seed, and `KAT_SEED` (decimal or `0x` hex) reruns the test
with another seed. `tests/batch.rs` compares every lane of `digest_batch`
and, on aarch64, LSH-512's `digest_batch_shift` with `digest`, for equal and
unequal lengths, and every lane of `finalize_batch` with cloning the hasher,
updating the clone with the tail and finalizing it, after prefixes on and
off block boundaries.

## addresssanitizer

the same suites, with the rust code and the harness's C and C++ built with
ASan. `RUSTC_WRAPPER` is cleared because a caching wrapper would hand back
uninstrumented objects, and `--target` keeps the sanitizer out of build
scripts. the target is the host's, so the commands are the same on aarch64
macos and x86-64 linux.

```sh
host=$(rustc -vV | sed -n 's/^host: //p')
export RUSTC_WRAPPER= ASAN_OPTIONS=detect_leaks=0
RUSTFLAGS=-Zsanitizer=address RUSTDOCFLAGS=-Zsanitizer=address \
  CFLAGS=-fsanitize=address CXXFLAGS=-fsanitize=address \
  cargo test --workspace --release --target $host
RUSTFLAGS=-Zsanitizer=address \
  cargo clippy --workspace --all-targets --release --target $host -- -D warnings
```

`CFLAGS` and `CXXFLAGS` reach KISA's C code, the `lsh-simd` and
`pbkdf2-lsh` code on x86-64, and the Crypto++ and digestpp shims, which the
`cc` crate compiles. Crypto++ itself is built by its own makefile with fixed
flags, and go-krypto by `go build`, so those two run in the sanitized
process without instrumentation of their own. shimeji never allocates, so
leak checking, which linux runs by default, would only judge the reference
libraries and is off.

## fuzzing

`fuzz/` holds two libFuzzer targets for `cargo fuzz`, built with ASan, that
check all six digests against the `lsh256` crate and against shimeji's
portable code, `digest_portable`, which the `kernels` feature exposes.

`stream` reads a message and the lengths of a sequence of `update` calls,
and checks `digest_portable`, `digest`, the streaming hasher and, on x86-64,
the SSSE3 and AVX2 kernels through `digest_ssse3` and `digest_avx2` when the
CPU runs them. on aarch64, `digest` and the streaming hasher run the integer
steps with the NEON message schedule; on x86-64 they take the AVX2 kernel
if the CPU runs it, else the SSSE3 kernel, else the portable code.

`batch` reads a prefix length and one length per lane, or one for all
lanes, and checks every lane of `digest_batch` and of `finalize_batch` on a
hasher that absorbed the prefix. a flag cuts the prefix down to whole
blocks, so that `finalize_batch` hashes in SIMD lanes from the hasher's
chaining variable instead of finishing each tail alone. on aarch64,
`digest_batch` hashes 4 LSH-256 or 2 LSH-512 messages in NEON lanes, with
LSH-512's rotations in the SHA-3 `xar` instruction when the build enables
the `sha3` target feature, as it does on apple silicon, and the target also
checks `digest_batch_shift`, whose LSH-512 rotations are `shl` and `sri`. on
x86-64 with AVX2, `digest_batch` hashes 8 LSH-256 or 4 LSH-512 messages in
`ymm` lanes. lanes of unequal block counts finish their remaining blocks
one message at a time.

the committed seeds in `fuzz/seeds/` come from `fuzz/seeds.py`. the fuzzer
keeps what it finds in `fuzz/corpus/` and crashes in `fuzz/artifacts/`,
which git ignores.

```sh
cd fuzz
export RUSTC_WRAPPER=
# 20 minutes per target, both at once. libfuzzer needs the corpus
# directories to exist.
for t in stream batch; do
  mkdir -p corpus/$t
  cargo fuzz run $t corpus/$t seeds/$t -- \
    -max_total_time=1200 -max_len=8192 -print_final_stats=1 > $t.log 2>&1 &
done
wait
# executions, and coverage from the last status line
grep -h -e stat::number_of_executed_units -e DONE stream.log batch.log
# replay and minimize a crash
cargo fuzz run stream artifacts/stream/crash-<hash>
cargo fuzz tmin stream artifacts/stream/crash-<hash>
```

## x86-64

on x86-64 linux, from `nix develop` at the repository root, run the
addresssanitizer block, then the fuzzing block. both targets then check the
SSSE3 and AVX2 kernels, and `batch` the AVX2 batches, on a CPU with AVX2.

on aarch64 macos, the fuzz crate and shimeji's x86-64 code still compile
for `x86_64-apple-darwin`, with the standard library built from the
toolchain's source:

```sh
cd fuzz
cargo clippy -Zbuild-std=std,panic_abort --target x86_64-apple-darwin \
  --lib --bins -- -D warnings
```
