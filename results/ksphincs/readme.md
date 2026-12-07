# K-SPHINCS+ runs, 2026-12-07

key generation, signing and verification of SPHINCS+-SHA2 and K-SPHINCS+
(`ksphincs/readme.md` defines the construction) on the M6, taken at commit
243780b after the runs in `../batch/` and with the same compilers.
`altar.tsv` has one row per repetition of one hash provider, framework,
parameter set and operation, with nanoseconds, cycles and retired
instructions per operation; `altar-summary.txt` is `harness
ksphincs-summary` of it, with speedups over KISA's C in the `x1` framework
and over the fastest KISA series of each parameter set and operation.

- Apple M6, macOS, QoS user-interactive, unpinned. the summary keeps the
  repetitions on the two Super cores (6 and 7), 5,807 of 5,940, and at
  least 25 of the 30 of every series. command: `harness ksphincs --reps
  30`, summary with `--cpus 6,7`.
- `hash` is the provider: `sha2` (SPHINCS+-SHA2), `kisa-ref` (KISA's
  portable C), `shimeji` (one message per call) or `shimeji-batch`
  (`finalize_batch`, four LSH-256 or two LSH-512 messages per NEON
  register). `framework` is the reference code's `x1` (one message per
  hash call), `x4` or `x8` (four or eight); `shimeji-batch` runs only in
  `x4` and `x8`.
- every instance of a parameter set derives its keys from the same seed and
  signs the same 32-byte message, and the K-SPHINCS+ instances give the
  same keys and signatures.
