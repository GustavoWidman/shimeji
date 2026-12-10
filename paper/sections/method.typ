#import "/lib.typ": *

= Method <method>

#let hm = n.machines.m6.header
#let hi = n.machines.i9.header
#let go-clock(lo, hi) = lengths.filter(l => l >= lo and l <= hi).map(l => n.machines.i9.go_clock_ghz.at(str(l)))
// The median over the lengths of each implementation's clock on the M6, and
// how far its speedups in time lie from those in cycles.
#let m6-clocks = n.machines.m6.clock_by_impl.pairs().filter(p => not p.at(0).starts-with("go-krypto")).map(p => p.at(1).values().sorted().at(3))
// Stable against nightly rustc on the M6: shimeji's code paths and KISA's C.
#let tc = n.toolchains.m6
#let tc-ours = ("lsh256", "lsh512").map(f => tc.at(f).pairs().filter(p => p.at(0).starts-with("shimeji")).map(p => p.at(1))).flatten()
#let tc-ins = calc.max(..tc-ours.map(x => calc.max(calc.abs(x.ins_lo - 1), calc.abs(x.ins_hi - 1))))
#let tc-speed = tc-ours.map(x => x.speed)
#let rr = n.rerun
#let both(a, b) = if r2(a) == r2(b) [#r2(a) for both families] else [#r2(a) and #r2(b)]
#let time-gap = calc.max(..("lsh256", "lsh512").map(f => lengths.map(l => calc.abs(best("m6", f, l).time_ratio / best("m6", f, l).ratio - 1))).flatten())

We measured on an Apple M6 running macOS 27.2 and an Intel Core i9-13900K running NixOS 27.05 with Linux #hi.os.split(" ").at(1), with rustc #hm.rustc.split(" ").at(1) (opt-level 3, fat LTO), clang #hm.cc.split(" ").at(2) (`-O3`), Go #hm.go.split(" ").at(2).slice(2) and Mojo #hm.mojo.split(" ").at(1) (`-O3`) on both. rustc is the nightly release that the system configuration of both machines installs. shimeji uses no nightly feature, and built with stable rustc #tc.rustc.stable.split(" ").at(1) on the M6, it retires the same instructions per byte to within #r2(100 * tc-ins)% and runs at #r2(calc.min(..tc-speed)) to #r2(calc.max(..tc-speed)) times the speed of the nightly build, as geometric means over the lengths, while KISA's C, the same code in both builds, runs at #r2(tc.lsh256.at("kisa-ref").speed) and #r2(tc.lsh512.at("kisa-ref").speed) times. macOS cannot pin a thread to a core of the M6, so the harness runs at the user-interactive quality of service and keeps only the repetitions that ran on the two Super cores, #num(n.machines.m6.repetitions) of #num(n.machines.m6.repetitions_all). The i9 ran with Turbo Boost off and every core at its 3.0 GHz base clock, with the harness pinned to CPU 8, one thread of a P-core isolated from other tasks, interrupts and timer ticks, whose sibling thread stayed idle. The harness reads the counters through `thread_selfcounts` in user and kernel mode on the M6, and through `perf_event_open` in user mode on the i9.

Every implementation runs from one binary in one process, so all of them see the same environment and initial stack alignment, which alone can change a measured time by several percent @mytkowicz2009wrong. @tab:impls lists them with the code measured on each machine, besides shimeji's portable variant, which runs on both. KISA's version is the commit of the SUPERCOP mirror. clang builds all C and C++ code, with #box[`-msse2`], #box[`-mssse3`] or #box[`-mavx2`] for the SIMD variants, and rustc builds all Rust code with shimeji's release profile. Mojo compiles for the host CPU unless given a target, so we give it the target of the other compilers: on the M6 the Apple M1, which clang and rustc target by default, and on the i9 the x86-64 baseline with AVX2, as #box[`-mavx2`] gives KISA's AVX2 variant. mcrypto has one code path, written with vectors of eight words, and no dispatch at run time.

#figure(
  table(
    columns: (auto, auto, auto, 1fr),
    align: (left, left, left, left),
    stroke: none,
    table.hline(),
    table.header([], [Version], [M6], [i9]),
    table.hline(stroke: 0.5pt),
    [shimeji], [#hm.commit.slice(0, 7)], [hybrid, batch], [AVX2, SSSE3, batch],
    [KISA @kisa2026lsh], [200cd30], [C, NEON], [C, SSE2, SSSE3, AVX2],
    [Kim et al. @kim2019simd], [7bf958f], [–], [SSE2, SSSE3, AVX2],
    [Choi–Seo @choi2020code], [be7026c], [–], [SSE2],
    [Crypto++ @dai2026cryptopp], [5873a73], [portable], [AVX2],
    [digestpp @kerukuro2026digestpp], [4beae75], [portable], [portable],
    [lsh256 crate @lsh256rs2026], [4dea1cc], [portable], [portable],
    [allcrypt @allcrypt2026], [0.8.1], [portable], [portable],
    [go-krypto @ryuanerin2026gokrypto], [#hm.at("go-krypto").split(" ").at(1)], [NEON], [SSSE3, AVX2],
    [mcrypto @mcrypto2026], [7c5ba02], [NEON, batch], [AVX2, batch],
    table.hline(),
  ),
  caption: [Implementations, versions and code measured on each machine],
) <tab:impls>

digestpp rotates with #box[`x >> (32 - n)`], which C++ leaves undefined for a rotation by zero and which clang 21 compiles into wrong digests, so we mask the shift count. clang rejects KISA's LSH-512 NEON code, which passes variables to intrinsics that take immediates, so a header of ours turns those intrinsics into switches that compile to the same instructions.

The harness passes the message, the output and the function pointer of every implementation through `black_box`. A batched entry hashes several messages of one length per call: four LSH-256 or two LSH-512 messages on the M6 and eight or four on the i9 for shimeji, and two LSH-256 messages for mcrypto. Its time and counts are divided by the number of messages. Before it times a length, the benchmark hashes the messages with every implementation and stops unless each digest equals that of shimeji's portable code. It measures messages of 16 bytes to 16 KiB in powers of four, and of 1 MiB. For each length, it calibrates every implementation so that one timed loop lasts at least 20 ms, and after 500 ms of warm-up it runs #n.machines.m6.reps repetitions of each implementation in alternating order, reading the thread's cycle and instruction counters around each loop. The entries of KISA, Kim et al., Choi and Seo, and go-krypto time the loop in their own language, since a call through Rust's foreign function interface or cgo costs about as much as hashing a short message.

We report medians with 95% percentile-bootstrap intervals from 10,000 resamples, resampling the two series of a ratio independently, and the tables give the interval of a ratio within 5% of 1. The i9’s clock is fixed, so its cycles are time at 3.0 GHz and its speedups are ratios of time. The Go runtime takes go-krypto's thread off the CPU for part of its loop, so its counters show a clock of only #r1(calc.min(..go-clock(16, 4096))) to #r1(calc.max(..go-clock(16, 4096))) GHz up to 4 KiB, and we quote them only at 1 MiB. The M6 sets its own clock, and the median clock of an implementation ranged from #r2(calc.min(..m6-clocks)) to #r2(calc.max(..m6-clocks)) GHz. Its speedups are therefore ratios of the cycles that the core counts, which differ from ratios of time by at most #r1(100 * time-gap)%. Every measured number in the tables and the figure comes from one run per machine at commit #hm.commit.slice(0, 7), kept in the repository with the machine's settings and the commands. An earlier M6 run of the same AArch64 code, at commit #rr.earlier.commit, ran at a median #r2(rr.earlier.ghz) GHz instead of #r2(rr.reported.ghz), retired the same instructions per byte to within #r2(100 * rr.ins_diff)%, and gave one-message speedups of #both(rr.earlier.lsh256, rr.earlier.lsh512) instead of #both(rr.reported.lsh256, rr.reported.lsh512).#assert(rr.reported.commit == hm.commit.slice(0, 7))
