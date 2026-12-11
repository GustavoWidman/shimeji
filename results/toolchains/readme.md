# stable and nightly rustc, 2026-12-10 and 2026-12-11

the same harness built twice on each machine: with rustc 1.102.0-nightly
(2026-11-12), the compiler of every other run in `results/`, and with
rustc 1.99.1, the stable release that `nix develop .#stable` provides.
clang 21.1.8 builds KISA's C the same way in both.

on each machine the two builds ran one after the other, three times each,
in the order nightly, stable, nightly, stable, nightly, stable, so every
series has 30 repetitions per build.

- `altar-*.tsv`: Apple M6, macOS, 2026-12-10, at commit 90812e1. each run
  is `harness bench --impl shimeji,shimeji-portable,shimeji-batch,shimeji-batch-xar,kisa-ref --digest lsh256-256,lsh512-512 --reps 10`.
  as in the other M6 runs, the analysis keeps the repetitions on the two
  Super cores (6 and 7): 1,840 of 1,890 for the nightly build and 1,843 of
  1,890 for the stable one.
- `desktop-nixos-*.tsv`: Intel Core i9-13900K, NixOS, 2026-12-11, at
  commit fc2f002, in bench mode with the harness pinned to CPU 8, as in
  `../batch/`. each run is `harness bench --cpu 8 --impl shimeji,shimeji-portable,shimeji-batch,kisa-ref --digest lsh256-256,lsh512-512 --reps 10`.
  all 3,360 repetitions ran on CPU 8.

KISA's C is the same code in both builds, so how far its speed differs
between them is how far two builds of identical code differ.
