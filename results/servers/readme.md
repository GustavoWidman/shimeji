# runs on servers, 2026-12-16 and 2026-12-17

LSH-256-256 and LSH-512-512 on CPUs of other designs than the M6 and the i9,
with rustc 1.102.0-nightly (2026-11-12), clang 21.1.8 and Mojo 1.0.0. each
`.tsv` has one row per repetition and a header with the host, compiler
versions and every flag; each `-summary.txt` is `harness summary` of it.

- `oracle-2-1.tsv`, `oracle-2-2.tsv`, `oracle-2-3.tsv`: an Arm Neoverse N1
  (r3p1), in a KVM virtual machine of Oracle Cloud with two cores, NixOS on
  Linux 7.3.8. Linux on ARM does not name the CPU in `/proc/cpuinfo`, so the
  `cpu` line of the headers is empty. three runs of the same command, one
  after the other, with little else running: `harness bench --cpu 0
  --digest lsh256-256,lsh512-512 --impl <list> --reps 30`, where the list
  names every implementation of the M6's runs but the two below. 4,410
  repetitions each, all on CPU 0.
- the N1 does not have the SHA-3 extension, so there is no
  `shimeji-batch-xar`. go-krypto is missing because its NEON code for LSH
  runs `eor3`, an instruction of that extension, without checking that the
  CPU has it, and stops there on an illegal instruction.
- the median clock is 2.98 GHz, and single repetitions ran as low as 1.2
  GHz by the clock on the wall, because the host shares its cores between
  virtual machines and the cycle counter counts only the thread. the paper
  compares implementations on this CPU by the cycles its counters report.
- `ampereone-1.tsv`, `ampereone-2.tsv`, `ampereone-3.tsv`: an AmpereOne
  A192-32X, which Linux reports as Ampere-1a, in a KVM virtual machine of
  Cherry Servers with four cores, Ubuntu 24.04 on Linux 6.8.0. the `cpu`
  line of the headers is empty, as on the N1. three runs of `harness bench
  --cpu 2 --digest lsh256-256,lsh512-512 --reps 30`, one after the other,
  with every implementation the harness builds there. 5,040 repetitions
  each, all on CPU 2, with interrupts that can move kept off CPU 2 and
  `kernel.perf_event_paranoid` at 1. the median clock is 3.17 GHz, and
  single repetitions ran as low as 2.2 GHz by the clock on the wall.
- the AmpereOne has the SHA-3 extension, so its harness was built with
  `RUSTFLAGS="-C target-feature=+sha3"`, which `shimeji-batch-xar` needs.
  of the implementations the N1 also ran, only shimeji's LSH-512 batch
  retires a different number of instructions per byte with it; every other
  one is within 0.1% of its count on the N1.
- `epyc-9124p-1.tsv`, `epyc-9124p-2.tsv`, `epyc-9124p-3.tsv`: an AMD EPYC
  9124 (Zen 4), 16 cores of two threads each, a bare-metal server of Cherry
  Servers with Ubuntu 24.04 on Linux 6.8.0 and nothing else running. three
  runs of `harness bench --cpu 8 --digest lsh256-256,lsh512-512 --reps 30`,
  one after the other, with every implementation the harness builds there.
  7,980 repetitions each, all on CPU 8. the other thread of CPU 8's core
  was offline, every core ran the `performance` governor, interrupts that
  can move were kept off CPU 8, and `kernel.perf_event_paranoid` was 1 so
  that the counters count. the median clock is 2.99 GHz.
- on the EPYC, digestpp's LSH-512 ran up to 1.44 times slower in the first
  run than in the other two, at the same instructions per byte and with
  repetitions within 0.7% of each other inside each run. no other series
  differs between runs by more than 10%, and digestpp is never the fastest
  code there.
- the runs are at commit e4a255c, whose library and reference code are those
  of the runs in `../batch/` and `../efficiency/`.
