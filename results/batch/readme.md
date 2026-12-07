# M6 runs with batches, 2026-12-07

the measurements the paper reports for the M6: every implementation of the
one-message runs in `../single/`, plus mcrypto and the batches of shimeji
and mcrypto, taken at commit 243780b with rustc 1.102.0-nightly
(2026-11-12), clang 21.1.8 and Mojo 1.0.0. `altar.tsv` has one row per
repetition and a header with the host, compiler versions and every flag;
`altar-summary.txt` is `harness summary` of it.

- `altar.tsv`: Apple M6, macOS. the thread runs at QoS user-interactive and
  records the core of every repetition; the summary keeps the repetitions on
  the two Super cores (6 and 7), 14,728 of 15,120. command: `harness bench
  --reps 30`, summary with `--cpus 6,7`.
- `shimeji-batch` is `digest_batch` with `shl` and `sri` (four LSH-256 or
  two LSH-512 messages per call), and `shimeji-batch-xar` the LSH-512 batch
  with `xar`. `mcrypto` is mcrypto's one-message LSH, and `mcrypto-batch`
  its `lsh256_two_into`, two LSH-256 messages per call. each row of a
  batched entry is time and counts per message.
- before timing each digest and length, the benchmark checked that every
  implementation's digests of the messages it timed equal those of
  shimeji's portable code.

cycles divided by nanoseconds gives the clock each repetition ran at. the
M6 sets its clock itself: the median is 4.23 to 4.30 GHz for every
implementation but `mcrypto-batch` (4.53 GHz), while single repetitions ran
as low as 2.7 GHz. the paper therefore compares implementations on the M6
by the cycles its counters report.
