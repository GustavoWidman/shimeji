# shimeji

[![crates.io](https://img.shields.io/crates/v/shimeji?logo=rust&color=orange)](https://crates.io/crates/shimeji)
[![docs.rs](https://img.shields.io/docsrs/shimeji)](https://docs.rs/shimeji)
[![license](https://img.shields.io/badge/license-MIT-lightgrey)](LICENSE)

korea's standard hash functions, in pure rust.

lsh-256 and lsh-512 are what korean cryptography uses where everyone else
reaches for sha-2. shimeji implements both of them, in all six digest sizes,
with simd code for arm and x86. it has no dependencies, it's `no_std`, and it
can hash several messages at once, which is where most of the speed is.

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="https://raw.githubusercontent.com/GustavoWidman/shimeji/main/docs/speed-dark.svg">
  <img src="docs/speed-light.svg" alt="bar chart of lsh-256-256 speed on one thread, in gigabytes per second. apple m6: shimeji hashing 4 messages at once 3.05, shimeji 1.87, the fastest other code 1.58. intel core i9-13900k held at 3 ghz: shimeji hashing 8 messages at once 2.19, shimeji 1.04, the fastest other code 1.16">
</picture>

those are 1 MiB messages, and every other implementation is there with its
fastest code for that cpu. [how fast](#how-fast) has the rest, including where
shimeji loses.

## do you need this?

you need it when korea is on the other end. lsh is a national standard (ks x
3262), korea's cryptographic module validation program (kcmvp) approves it, and
it stands in for sha-2 in korean designs: pbkdf2, and the hash-based signatures
k-xmss, k-sphincs+ and k-lms. if nobody asked you for lsh by name, sha-2 or
blake3 is the easier choice.

this is not locality-sensitive hashing, which goes by the same three letters.
if you want similar things to land in the same bucket, you're looking for a
different crate.

rust already had lsh, but only as portable code without simd. shimeji exists to
find out how fast it gets in pure rust, and how much of that speed comes from
the language and how much from the technique. it's mostly the technique, and
[the paper](#the-paper) has the numbers.

## using it

```sh
cargo add shimeji
```

```rust
use shimeji::{Lsh256_256, Lsh512_512, lsh256};

// a whole message in one call
let digest: [u8; 32] = Lsh256_256::digest(b"abc");

// a message that arrives in parts
let mut hasher = Lsh512_512::new();
hasher.update(b"a");
hasher.update(b"bc");
let digest: [u8; 64] = hasher.finalize();

// several messages at once: LANES is 4 on arm and 8 on x86-64
let messages: [&[u8]; lsh256::LANES] = [b"abc"; lsh256::LANES];
let digests: [[u8; 32]; lsh256::LANES] = Lsh256_256::digest_batch(messages);
```

there are six types, from `Lsh256_224` to `Lsh512_512`. the first number is the
function and the second is the digest size in bits, so `Lsh256_256` gives you 32
bytes. they all give different digests, so if you're talking to someone else's
system, find out which one it uses. if the choice is yours: one message at a
time, lsh-256 is faster up to 64 bytes and lsh-512 from 256 bytes up, on every
cpu in the paper.

`finalize_batch` is for messages that start the same way, like everything
hashed under one key. feed the shared part to a hasher once, then finish several
messages from there. [docs.rs/shimeji](https://docs.rs/shimeji) covers the
whole api. it needs rust 1.94 or later.

## trying it

clone the repository and you can run two small programs with nothing but rust
installed. `lshsum` is `sha256sum` for lsh:

```console
$ printf abc | cargo run --release --example lshsum
5fbf365daea5446a7053c52b57404d77a07a5f48a1f7c1963a0898ba1b714741  -
```

`speed` measures your own machine in about four seconds, in gigabytes per
second. this is an apple m6:

```console
$ cargo run --release --example speed
GB/s           message      digest    digest_batch
lsh-256-256       64 B        0.88            1.32
lsh-256-256      1 KiB        1.66            2.66
lsh-256-256      1 MiB        1.90            3.03
lsh-512-512       64 B        0.78            0.88
lsh-512-512      1 KiB        2.70            2.94
lsh-512-512      1 MiB        3.47            3.88
```

## how fast

the paper measures shimeji against nine other implementations, in c, c++, go,
mojo and rust, on five cpus. this is how many times as fast it is, averaged
(geometric mean) over messages from 16 bytes to 1 MiB:

| cpu | lsh-256 | lsh-512 | lsh-256 batch | lsh-512 batch |
| --- | ---: | ---: | ---: | ---: |
| apple m6 | 1.25x | 1.25x | 1.55x | 1.10x |
| intel core i9-13900k | 1.06x | 1.02x | 2.15x | 1.41x |
| arm neoverse n1 | 1.16x | 1.36x | 1.38x | 0.69x |
| ampereone | 0.95x | 1.19x | 1.89x | 1.22x |
| amd epyc 9124 | 1.01x | 1.05x | 1.76x | 1.23x |

- the first two columns are one message, against the fastest other code on that
  cpu at each length.
- the last two are a batch, per message, against shimeji hashing them one at a
  time.

on the m6 and the neoverse it's well ahead, one message at a time. on x86 the
best c is simd code too, so that's close to a tie, and the gain is in the
batches.

batches matter because of signatures. a hash-based signature calls the hash
thousands of times, mostly on short inputs that don't depend on each other. this
is one k-sphincs+ signature, sphincs+ with lsh inside, with everything but the
hash calls kept the same:

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="https://raw.githubusercontent.com/GustavoWidman/shimeji/main/docs/signing-dark.svg">
  <img src="docs/signing-light.svg" alt="bar chart of the time to make one k-sphincs+-128f signature, in milliseconds. apple m6: shimeji in batches 5.4, shimeji one by one 8.7, kisa's c 10.0. intel core i9-13900k held at 3 ghz: shimeji in batches 7.8, shimeji one by one 17.2, kisa's c 17.3">
</picture>

kisa is the korea internet & security agency, which distributes lsh's c code.

## how it works

lsh goes over each block in 26 or 28 steps. a step mixes eight independent pairs
of words with additions, rotations and xors, then shuffles the words. what makes
that fast depends on the cpu:

- **on arm**, the steps run on the ordinary integer registers while neon
  prepares the message words on the side. running the steps in neon too takes
  fewer instructions but more time: plain neon has no rotate, and it has fewer
  independent things to do at once.
- **on x86-64**, everything lives in ssse3 or avx2 registers, and the next step
  has to wait for the shuffle. in lsh-256, shimeji keeps the words in an order
  where the shuffle happens inside a rotation that was needed anyway. kisa's and
  kim et al.'s avx2 code moves words between the halves of a register in every
  step instead, which is why it's slower than their own ssse3 code. lsh-512
  can't avoid that move, but shimeji makes it only every other step.
- **in a batch**, each message gets its own lane of the register, so no word
  ever has to change lanes. that's 4 lsh-256 or 2 lsh-512 messages with neon,
  and 8 or 4 with avx2.
- **everywhere else**, plain portable rust.

on x86-64 the crate asks the cpu what it supports the first time it hashes
something. there's nothing to configure.

## is it correct?

- the 735 test vectors that crypto++ publishes for lsh all pass: in one call, in
  pieces cut at random places, and in every lane of a batch.
- every length from 0 to 3000 bytes gives the same digest as the nine other
  implementations, for every digest size each of them has.
- two fuzzers compare it with an independent rust implementation. they ran 8
  million inputs without a mismatch, and every push runs them for another
  minute.
- the tests also run under addresssanitizer, because the simd code uses
  `unsafe`.

lsh-512-224 has no published test vectors that i know of, so that one is only
checked against the other implementations. [testing.md](testing.md) has every
command.

## sharp edges

- **it isn't certified or audited.** kcmvp approves the algorithm, not this
  crate. if you need a validated module, this isn't one.
- **it doesn't implement the `digest` traits.** it won't plug into the `hmac` or
  `pbkdf2` crates by itself.
- **batches like messages of the same length.** when the lengths differ, the
  longer messages finish one at a time. the digests are right either way.
- **on arm linux, lsh-512 batches need a flag.** they're fast because of the
  `xar` instruction, which rust enables by default on macs but not on linux. if
  your cpu has it, build with `RUSTFLAGS="-C target-feature=+sha3"`. if it
  doesn't, call `digest` in a loop: on a neoverse n1, which has no `xar`, the
  batch runs at 0.69 times that speed.
- **it isn't the fastest everywhere.** on an ampereone, mcrypto hashes lsh-256
  faster from 256 bytes up. on intel's efficiency cores, lsh-512 runs at 0.76
  times the speed of the fastest other code, since shimeji uses avx2 there too.
- **it doesn't wipe memory.** if you hash secrets, traces of them can stay on
  the stack.

## the paper

[fast lsh-256 and lsh-512 in pure rust on arm and x86](fast_lsh_256_and_lsh_512_in_pure_rust_on_arm_and_x86.pdf),
by gustavo widman and joão victor wandermurem, advised by bryan kano ferreira,
at inteli in são paulo. it explains everything above in detail, measures it and
says where it doesn't help. the raw runs are in `results/`, and github's "cite
this repository" button has the citation.

## file structure

```text
.
├── src/            # the crate, and the only thing on crates.io
├── examples/       # lshsum and speed
├── tests/          # the published vectors, and batches against single messages
├── fuzz/           # the fuzzers and their seeds
├── harness/        # the nine other implementations, the test that compares
│                   # them all, and the benchmark
├── ksphincs/       # k-sphincs+ on the sphincs+ reference code
├── refs/           # other people's code and test vectors, pinned
├── results/        # every benchmark run the paper reports
├── paper/          # the paper's typst sources and its analysis scripts
├── docs/           # the charts above, and the script that draws them
└── nix/            # the crate's checks, and a mojo compiler
```

`harness/`, `ksphincs/`, `refs/` and each folder of `results/` have a readme of
their own.

## hacking on it

the crate itself needs rust and nothing else:

```sh
# the vectors, the batches and the examples in the docs. a few seconds
cargo test
```

comparing it with everyone else takes clang, go, a mojo compiler and pinned
copies of their code, so that part comes from nix:

```sh
nix develop

# all of the above, plus every other implementation and k-sphincs+
cargo test --workspace --release

# what ci runs on the crate: format, lints, docs, packaging, and the tests on
# nightly, stable and rust 1.94
nix flake check

# a benchmark run, and its summary
cargo run -p harness --release -- bench --out results/run.tsv
cargo run -p harness --release -- summary results/run.tsv

# the paper's numbers and figures, the paper, and the charts above
python3 paper/analysis/analyze.py
paper/build.sh
python3 docs/charts.py
```

mojo's compiler isn't free software, and `flake.nix` allows that one package by
name. only the comparison needs it.

`main` only changes through pull requests. each one runs the tests above on
x86-64 linux, arm linux and an apple silicon mac, and fuzzes every target for a
minute. commits are conventional commits with a scope, like
`fix(neon): keep the last lane`. a pull request also raises the version in
`Cargo.toml` and both lock files, unless it's labeled `no-release`.

once a new version lands on `main`, ci publishes it to crates.io, tags the
release and moves the `stable` branch to it. a merge that raises no version
publishes nothing.

## license

shimeji is MIT. the code in `refs/` belongs to other people and keeps its own
terms, all of them permissive or public domain.
[refs/readme.md](refs/readme.md) lists each one with its source.

---

if you end up using this for something real, tell me. i'd like to know what.
