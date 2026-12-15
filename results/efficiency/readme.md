# runs on the efficiency cores, 2026-12-11 and 2026-12-15

both machines have small cores next to the ones `../batch/` measures. these
runs measure LSH-256-256 and LSH-512-512 on them, with rustc 1.102.0-nightly
(2026-11-12), clang 21.1.8 and Mojo 1.0.0. each `.tsv` has one row per
repetition and a header with the host, compiler versions and every flag;
each `-summary.txt` is `harness summary` of it.

- `altar-1.tsv`, `altar-2.tsv`, `altar-3.tsv`: the six efficiency cores of
  the Apple M6, CPUs 0 to 5, macOS, at commit fc2f002 on 2026-12-11. three
  runs of the same command, interleaved with the runs of `../batch/` and
  `../ksphincs/` taken the same morning. command: `harness bench --qos
  background --digest lsh256-256,lsh512-512 --reps 30`, summary with
  `--cpus 0,1,2,3,4,5`.
- macOS cannot pin a thread to a core, but it keeps a thread at QoS
  background on the efficiency cores: all 15,120 repetitions ended on CPUs
  0 to 5. the median clock is 0.97 GHz.
- `desktop-nixos-1.tsv`, `desktop-nixos-2.tsv`, `desktop-nixos-3.tsv`: one
  efficiency core of the Intel Core i9-13900K, CPU 28, NixOS on Linux 7.3.8,
  at commit 4870fce on 2026-12-15. three runs of the same command,
  interleaved with the runs of `../batch/` and `../ksphincs/` taken the same
  morning: `harness bench --cpu 28 --digest lsh256-256,lsh512-512 --reps
  30`. 7,980 repetitions each, all on CPU 28. `shimeji-bench-mode on` held
  it at its 2.2 GHz base clock, and `isolcpus`, `nohz_full` and `rcu_nocbs`
  kept CPUs 28-31, the cluster that shares its L2 cache, free of other work.
- commit 4870fce counts cycles and instructions on the PMU of the core the
  thread is pinned to, which fc2f002 does only for the P-cores. the two
  measure the same library and reference code.
- the paper compares implementations on these cores by the cycles their
  counters report.
