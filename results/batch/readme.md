# runs with batches, 2026-12-07 to 2026-12-15

the measurements the paper reports: every implementation of the one-message
runs in `../single/`, plus mcrypto and the batches of shimeji and mcrypto,
taken at commit 243780b on 2026-12-07 and, for the `-2` and `-3` files, at
commit fc2f002, on 2026-12-11 on the M6 and on 2026-12-15 on the i9, with
rustc 1.102.0-nightly (2026-11-12), clang 21.1.8 and Mojo 1.0.0. the two
commits differ only in the harness's `--qos` option, which these runs leave
at its default. each `.tsv` has one row per repetition and a header with the
host, compiler versions and every flag; each `-summary.txt` is `harness
summary` of it. the paper pools the three runs of each machine.

- `desktop-nixos.tsv`, `desktop-nixos-2.tsv`, `desktop-nixos-3.tsv`: Intel
  Core i9-13900K, NixOS, three runs of the same command.
  `shimeji-bench-mode on` (turbo off, every core at its base clock, 3.0 GHz
  on the P-cores, performance governor, IRQs moved off CPUs 8-15), harness
  pinned to CPU 8, which the kernel keeps out of scheduling, timer ticks and
  RCU callbacks (`isolcpus`, `nohz_full`, `rcu_nocbs` on CPUs 8-15).
  command: `harness bench --cpu 8 --reps 30`. 23,310 repetitions each, all
  on CPU 8. the first run is on Linux 7.3.6, the other two on 7.3.8, with
  CPUs 28-31 isolated as well for the runs in `../efficiency/`.
- `altar.tsv`, `altar-2.tsv`, `altar-3.tsv`: Apple M6, macOS, three runs
  of the same command. the thread runs at QoS user-interactive and records
  the core of every repetition; the summaries keep the repetitions on the
  two Super cores (6 and 7): 14,728, 15,058 and 15,110 of 15,120. command:
  `harness bench --reps 30`, summary with `--cpus 6,7`.
- `altar-2026-11-30.tsv`: an earlier M6 run, at commit fd3fb0f, with the
  same command. the commits from fd3fb0f to 243780b change only x86-64 code,
  so it measures the same aarch64 code as `altar.tsv`, without mcrypto.
  13,426 of 13,440 repetitions ran on cores 6 and 7. `analyze.py` checks its
  one-message speedups against those of the three runs, and the paper's
  numbers leave it out.
- `shimeji-batch` is `digest_batch`: four LSH-256 or two LSH-512 messages
  per call with `shl` and `sri` on the M6, eight or four with AVX2 on the
  i9. `shimeji-batch-xar` is the M6's LSH-512 batch with `xar`. `mcrypto`
  is mcrypto's one-message LSH, and `mcrypto-batch` its `lsh256_two_into`,
  two LSH-256 messages per call. each row of a batched entry is time and
  counts per message.
- before timing each digest and length, the benchmark checked that every
  implementation's digests of the messages it timed equal those of
  shimeji's portable code.

cycles divided by nanoseconds gives the clock each repetition ran at. on
desktop-nixos the median is 3.00 GHz for every implementation and length
except go-krypto's, whose loop runs inside the Go runtime: at 16 to 4096
bytes its median falls to 2.3 to 2.9 GHz, because the timed thread spends
part of the loop off the CPU while the cycle counter counts only that
thread, and at 1 MiB it is 2.99 GHz. the M6 sets its clock itself: in `altar.tsv`
the median is 4.23 to 4.30 GHz for every implementation but `mcrypto-batch`
(4.53 GHz), while single repetitions ran as low as 2.7 GHz, and in
`altar-2.tsv` and `altar-3.tsv` it is 4.48 to 4.67 GHz for every
implementation. the paper
therefore compares implementations on the M6 by the cycles its counters
report.
