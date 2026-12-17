# shimeji

An implementation of LSH-256 and LSH-512, the hash functions of the Korean
standard KS X 3262, in Rust.

Gustavo Wagon Widman and João Victor Wandermurem, Computer Engineering,
Instituto de Tecnologia e Liderança (Inteli), São Paulo, Brazil. Advised by
Bryan Kano Ferreira.

The paper is [fast_lsh_256_and_lsh_512_in_pure_rust_on_arm_and_x86.pdf](fast_lsh_256_and_lsh_512_in_pure_rust_on_arm_and_x86.pdf). Its typst sources are in `paper/`.

## Overview

LSH is a family of wide-pipe Merkle–Damgård hash functions. Korean
cryptography uses it where other standards use SHA-2, in PBKDF2 and in the
hash-based signature schemes K-XMSS, K-SPHINCS+ and K-LMS. Its optimized
implementations include KISA's reference code in C, Crypto++ in C++,
go-krypto in Go and mcrypto in Mojo. The Rust implementations, among them
the allcrypt and lsh256 crates, are portable code without SIMD.

shimeji implements both functions and all six digest lengths in Rust, with a
compression function for each kind of CPU:

- On little-endian aarch64, the steps run on the integer units while NEON
  registers hold and expand the message schedule.
- On x86-64, the state lives in SSSE3 or AVX2 registers, in lane orders that
  keep word permutations off the critical path of each step. The crate reads
  the CPU's features with `cpuid` on first use and picks AVX2, then SSSE3,
  then the portable code.
- Elsewhere, the portable code runs.

`digest_batch` hashes several messages at once, one per vector lane: four
LSH-256 or two LSH-512 messages in a NEON register on aarch64, and eight or
four in an AVX2 register on x86-64. When the build enables the SHA-3
extension, as Rust's aarch64 target for macOS does, the LSH-512 lanes rotate
with `xar`, which also absorbs the XOR of the step constant. Without that
extension an LSH-512 batch is no faster than one `digest` per message on an
Apple M6, and slower than that on an Arm Neoverse N1. On x86-64 CPUs without
AVX2, and on other targets, `digest_batch` hashes the messages one after
another. `finalize_batch` finishes as many hashes from one hasher's
state, so that a prefix the messages share is compressed once.

The paper describes the implementation and measures it against nine other
implementations in C, C++, Go, Mojo and Rust on an Apple M6 and an Intel
Core i9-13900K, against six of them on an Arm Neoverse N1, seven on an
AmpereOne and all nine on an AMD EPYC 9124. It also measures K-SPHINCS+,
SPHINCS+ with LSH in place of SHA-2, built from the SPHINCS+ reference code
with LSH from KISA's C code, from KISA's SSSE3 and AVX2 code on x86-64, or
from shimeji (`ksphincs/readme.md` gives the construction).

## Using the crate

```sh
cargo add shimeji
```

```rust
use shimeji::{Lsh256_256, Lsh512_512, lsh256};

// A whole message in one call.
let digest: [u8; 32] = Lsh256_256::digest(b"abc");

// A message that arrives in parts.
let mut hasher = Lsh512_512::new();
hasher.update(b"a");
hasher.update(b"bc");
let digest: [u8; 64] = hasher.finalize();

// lsh256::LANES messages at once, one per vector lane: four on aarch64,
// eight on x86-64.
let messages: [&[u8]; lsh256::LANES] = core::array::from_fn(|_| b"abc".as_slice());
let digests: [[u8; 32]; lsh256::LANES] = Lsh256_256::digest_batch(messages);
```

The digest length in bytes is a type parameter. `Lsh256<28>` and
`Lsh256<32>` are LSH-256-224 and LSH-256-256, and `Lsh512<28>`, `<32>`,
`<48>` and `<64>` are LSH-512-224, -256, -384 and -512. The aliases
`Lsh256_224` to `Lsh512_512` name the six, and any other length fails to
compile. The crate is `no_std`, has no dependencies and needs Rust 1.94 or
later. [docs.rs/shimeji](https://docs.rs/shimeji) has its documentation.

## Testing

- **Known-answer tests.** `tests/kat.rs` checks the 735 test vectors that
  Crypto++ publishes for LSH-256-224, LSH-256-256, LSH-512-256, LSH-512-384
  and LSH-512-512. Each message is hashed in one call, in one `update`, and
  in eight sequences of `update` calls cut at seeded random offsets, about
  half of them within two bytes of a block boundary. `KAT_SEED` sets the
  seed.
- **Differential test.** The `harness` crate links the other implementations
  into one binary: KISA's C code in each of its variants, Kim et al.'s and
  Choi and Seo's SIMD C code, Crypto++, digestpp, go-krypto, mcrypto, the
  lsh256 crate and allcrypt. `harness/tests/kat.rs` checks each of them,
  every lane of a batch included, against the Crypto++ test vectors.
  `harness/tests/differential.rs` hashes every length from 0 to 3000 bytes,
  plus lengths around 64 KiB and 1 MiB, at varying buffer offsets, with
  every implementation and code path the CPU runs and all six digests, and
  requires the digest of shimeji's portable code. LSH-512-224 has no
  published test vector, so this comparison and fuzzing check it.
- **K-SPHINCS+ tests.** `ksphincs/tests/` builds the same SPHINCS+
  frameworks with SHA-2 and requires the official SPHINCS+-SHA2 known-answer
  checksums, then requires every LSH provider (KISA's C, KISA's SIMD code
  where the CPU runs it, shimeji one message per call, shimeji's batches) to
  give the same keys and signatures, and every signature to verify and to
  fail once a bit of it or of the message flips. The small-signature
  known-answer tests run with
  `cargo test -p ksphincs --release -- --include-ignored`.
- **Batch tests.** `tests/batch.rs` requires every lane of `digest_batch` to
  equal `digest`, for all six digests, at every equal length from 0 to 2048
  bytes and in 2000 batches of random unequal lengths: with AVX2 on x86-64,
  and with `xar` and with `shl` and `sri` on aarch64. It also requires
  `finalize_batch` to equal finishing each message alone. The known-answer
  tests also hash every vector through `digest_batch`.
- **Fuzzing and AddressSanitizer.** `fuzz/` holds two libFuzzer targets that
  compare every code path and every batch lane, for all six digests, with the
  lsh256 crate and with shimeji's portable code. All suites also run with the
  Rust, C and C++ code built under AddressSanitizer. `testing.md` gives the
  commands.

GitHub Actions runs on every push: rustfmt, clippy and rustdoc, the crate's
tests on the pinned nightly, stable and Rust 1.94, the known-answer and
differential tests of the harness and the K-SPHINCS+ tests, on x86-64 Linux
and on aarch64 macOS, then AddressSanitizer and a minute of each fuzz target
on Linux. A push with a new version in `Cargo.toml` publishes it to
crates.io once these pass.

## Benchmarks

`harness bench` times every implementation on every digest at message
lengths from 16 bytes to 1 MiB. Each repetition is one loop of at least
20 ms; the implementations alternate in ABBA order, and the thread's cycle
and instruction counters are read around each loop. A batched entry is
timed per message. Before it times a digest and length, the benchmark checks
that every implementation computes the same digests of the messages it is
about to time as shimeji's portable code. `harness summary`
reduces a results file to medians with 95% bootstrap intervals, and
`harness footprint` prints the state and stack each implementation uses.
`harness/readme.md` describes each implementation's build and the method in
detail.

`results/` holds the runs the paper reports, each with a readme that gives
the machine, its settings and the commands. `paper/analysis/analyze.py`
turns them into the numbers and the figures the paper prints.

## Building

`nix develop` opens a shell with the pinned Rust nightly toolchain, clang,
Go 1.26, the Mojo 1.0.0 compiler, the pinned Crypto++, digestpp and mcrypto
sources, Python with matplotlib, and typst with the TeX Gyre fonts the paper
is set in. The Mojo compiler is under the Modular Community License, which
is not a free software license, so `flake.nix` allows that one package by
name and fetches it from Modular's conda channel. The crate uses no
nightly features, and `nix develop .#stable` opens the same shell with
stable Rust.

```sh
# known-answer tests, documentation examples and the differential test
cargo test --workspace --release

# the library's checks: format, lints, documentation, packaging and tests
nix flake check

# a benchmark run, and its summary
cargo run -p harness --release -- bench --out results/run.tsv
cargo run -p harness --release -- summary results/run.tsv

# the numbers, the figures and the paper
python3 paper/analysis/analyze.py
paper/build.sh

# download the reference code and test vectors again, then check them
# against refs/SHA256SUMS
refs/fetch.sh
```

## Repository layout

```text
src/        the crate: the LSH construction, the parameters of LSH-256 and
            LSH-512, and the NEON and x86-64 code
tests/      known-answer tests and batch tests
fuzz/       libFuzzer targets and their seeds
testing.md  how to run the tests, AddressSanitizer and the fuzz targets
harness/    the other implementations, built side by side, the differential
            test and the benchmark
ksphincs/   K-SPHINCS+ on the SPHINCS+ reference code, with LSH from KISA or
            from shimeji
refs/       KISA's LSH code, Kim et al.'s SIMD code, the SPHINCS+ reference
            code and the Crypto++ test vectors, pinned, with checksums
results/    the benchmark and fuzzing runs the paper reports
paper/      typst sources, bibliography, analysis scripts and figures
fast_lsh_256_and_lsh_512_in_pure_rust_on_arm_and_x86.pdf
            the compiled paper, named after its title by paper/build.sh
flake.nix   the nix development shells, the crate's package and its checks
nix/        the crate's package and checks, and the Mojo compiler, packaged
            from Modular's conda channel
.github/    the checks on every push and the releases to crates.io
```

## License

shimeji is distributed under the MIT license, in `LICENSE`. The files in
`refs/` keep their own terms. KISA's code is copyright 2016 NSR under the
MIT license, Kim et al.'s code is copyright 2019 JuYoungjin under the MIT
license, Crypto++ places its test vectors in the public domain, and the
SPHINCS+ reference code is in the public domain and offered under CC0-1.0,
0BSD or MIT-0. mcrypto, which `flake.nix` fetches, is under the MIT license.
Choi and Seo's code has no license, so the harness downloads it at a pinned
commit for each build instead of keeping it here. `refs/readme.md` gives the
sources.
