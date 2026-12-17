# K-SPHINCS+ runs, 2026-12-07 to 2026-12-17

key generation, signing and verification of SPHINCS+-SHA2 and K-SPHINCS+
(`ksphincs/readme.md` defines the construction) on the M6 and the i9, each
taken after the run of `../batch/` with the same commit and compilers:
243780b on 2026-12-07 and, for the `-2` and `-3` files, fc2f002, on
2026-12-11 on the M6 and on 2026-12-15 on the i9; and on the EPYC of
`../servers/`. the paper pools the three runs of each machine.
each `.tsv` has one row per repetition of one hash provider, framework,
parameter set and operation, with nanoseconds, cycles and retired
instructions per operation; each `-summary.txt` is `harness
ksphincs-summary` of it, with speedups over KISA's C in the `x1` framework
and over the fastest KISA series of each parameter set and operation.

- `desktop-nixos.tsv`, `desktop-nixos-2.tsv`, `desktop-nixos-3.tsv`: Intel
  Core i9-13900K, NixOS, in bench mode with the harness pinned to CPU 8, as
  in `../batch/`, three runs of the same command: `harness ksphincs --cpu 8
  --reps 30`. 7,020 repetitions each, all on CPU 8.
- `epyc-9124p-1.tsv`, `epyc-9124p-2.tsv`, `epyc-9124p-3.tsv`: AMD EPYC
  9124, the server of `../servers/`, set up as for its runs there and taken
  right after them on 2026-12-17, at commit e4a255c: `harness ksphincs
  --cpu 8 --reps 30`, three runs. 7,020 repetitions each, all on CPU 8.
  the paper compares this machine in cycles.
- `altar.tsv`, `altar-2.tsv`, `altar-3.tsv`: Apple M6, macOS, QoS
  user-interactive, unpinned, three runs of the same command. the summaries
  keep the repetitions on the two Super cores (6 and 7): 5,807, 5,934 and
  5,937 of 5,940, and at least 25 of the 30 of every series. command:
  `harness ksphincs --reps 30`, summary with `--cpus 6,7`.
- `hash` is the provider: `sha2` (SPHINCS+-SHA2), `kisa-ref` (KISA's
  portable C), `kisa-simd` (KISA's SSSE3 LSH-256 and AVX2 LSH-512, on
  x86-64 only), `shimeji` (one message per call) or `shimeji-batch`
  (`finalize_batch`: four LSH-256 or two LSH-512 messages per NEON
  register on the M6, eight or four per AVX2 register on x86-64).
  `framework` is the reference code's `x1` (one message per hash call), `x4`
  or `x8` (four or eight); `shimeji-batch` runs in `x4` and `x8` on the M6
  and in `x8` on x86-64.
- every instance of a parameter set derives its keys from the same seed and
  signs the same 32-byte message, and the K-SPHINCS+ instances give the
  same keys and signatures.
