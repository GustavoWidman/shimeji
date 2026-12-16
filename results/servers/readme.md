# runs on servers, 2026-12-16

LSH-256-256 and LSH-512-512 on CPUs of other designs than the M6 and the i9,
with rustc 1.102.0-nightly (2026-11-12), clang 21.1.8 and Mojo 1.0.0. each
`.tsv` has one row per repetition and a header with the host, compiler
versions and every flag; each `-summary.txt` is `harness summary` of it.

- `oracle-2-1.tsv`, `oracle-2-2.tsv`, `oracle-2-3.tsv`: an Arm Neoverse N1
  (r3p1), in a KVM virtual machine of Oracle Cloud with two cores, NixOS on
  Linux 7.3.8. Linux on ARM does not name the CPU in `/proc/cpuinfo`, so the
  `cpu` line of the headers is empty. three runs of the same command, one
  after the other, with the machine otherwise idle: `harness bench --cpu 0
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
- the runs are at commit e4a255c, whose library and reference code are those
  of the runs in `../batch/` and `../efficiency/`.
