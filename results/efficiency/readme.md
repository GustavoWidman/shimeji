# runs on the efficiency cores, 2026-12-11

the M6's six efficiency cores, CPUs 0 to 5, measured at commit fc2f002 with
rustc 1.102.0-nightly (2026-11-12), clang 21.1.8 and Mojo 1.0.0. each
`.tsv` has one row per repetition and a header with the host, compiler
versions and every flag; each `-summary.txt` is `harness summary` of it.

- `altar-1.tsv`, `altar-2.tsv`, `altar-3.tsv`: Apple M6, macOS, three runs
  of the same command, interleaved with the runs of `../batch/` and
  `../ksphincs/` taken the same morning. command: `harness bench --qos
  background --digest lsh256-256,lsh512-512 --reps 30`, summary with
  `--cpus 0,1,2,3,4,5`.
- macOS cannot pin a thread to a core, but it keeps a thread at QoS
  background on the efficiency cores: all 15,120 repetitions ended on CPUs
  0 to 5.
- the median clock is 0.97 GHz, so the paper compares implementations on
  these cores by the cycles their counters report, as on the Super cores.
