#import "/lib.typ": *

= Method <method>

#let hm = n.machines.m6.header
#let hi = n.machines.i9.header
#let go-clock(lo, hi) = lengths.filter(l => l >= lo and l <= hi).map(l => n.machines.i9.go_clock_ghz.at(str(l)))
// The median over the lengths of each implementation's clock on the M6, and
// how far its speedups in time lie from those in cycles.
#let m6-clocks = n.machines.m6.clock_by_impl.pairs().filter(p => not p.at(0).starts-with("go-krypto")).map(p => p.at(1).values().sorted().at(3))
#let time-gap = calc.max(..("lsh256", "lsh512").map(f => lengths.map(l => calc.abs(best("m6", f, l).time_ratio / best("m6", f, l).ratio - 1))).flatten())

We measured on two machines (@tab:machines). macOS cannot pin a thread to a core of the M6, so the harness runs at the user-interactive quality of service and keeps only the repetitions that ran on the two Super cores, #num(n.machines.m6.repetitions) of #num(n.machines.m6.repetitions_all). The i9 ran with Turbo Boost off, every core at its 3.0 GHz base clock, and the harness pinned to CPU 8, one thread of a P-core isolated from other tasks, interrupts and timer ticks (`isolcpus`, `nohz_full`, `rcu_nocbs`) whose sibling thread stayed idle.

#figure(
  table(
    columns: (auto, 1fr, 1fr),
    align: (left, left, left),
    stroke: none,
    table.hline(),
    table.header([], [Apple M6], [Intel Core i9-13900K]),
    table.hline(stroke: 0.5pt),
    [Clock], [not fixed; #r2(n.machines.m6.clock_ghz) GHz median], [3.0 GHz, fixed],
    [System], [macOS 27.2], [NixOS 26.11, Linux 7.3.4],
    [Counters], [`thread_selfcounts`, user + kernel], [`perf_event_open`, user],
    [Compilers], table.cell(colspan: 2)[rustc #hm.rustc.split(" ").at(1) (opt-level 3, fat LTO); clang #hm.cc.split(" ").at(2) (`-O3`); Go #hm.go.split(" ").at(2).slice(2)],
    table.hline(),
  ),
  caption: [The two machines and how the benchmark ran on each.],
) <tab:machines>

Since every implementation runs from one binary in one process, all of them see the same environment and initial stack alignment, which alone can change a measured time by several percent @mytkowicz2009wrong, and every comparison in @results rests first on retired instructions, which code layout does not change.

== Implementations

@tab:impls lists the implementations. All C and C++ code is built by the same clang, with `-msse2`, `-mssse3` or `-mavx2` for the SIMD variants, and all Rust code by the same rustc with shimeji's release profile.

#figure(
  table(
    columns: (auto, auto, auto, auto, 1fr),
    align: (left, left, left, left, left),
    stroke: none,
    table.hline(),
    table.header([], [Lang.], [Version], [M6], [i9]),
    table.hline(stroke: 0.5pt),
    [shimeji], [Rust], [#hm.commit.slice(0, 7)], [hybrid, NEON batch, portable], [AVX2, SSSE3, portable],
    [KISA @kisa2026lsh], [C], [200cd30], [C, NEON], [C, SSE2, SSSE3, AVX2],
    [Kim et al. @kim2019simd], [C], [7bf958f], [–], [SSE2, SSSE3, AVX2],
    [Choi–Seo @choi2020code], [C], [be7026c], [–], [SSE2],
    [Crypto++ @dai2026cryptopp], [C++], [5873a73], [portable], [AVX2],
    [digestpp @kerukuro2026digestpp], [C++], [4beae75], [portable], [portable],
    [lsh256 crate @lsh256rs2026], [Rust], [4dea1cc], [portable], [portable],
    [allcrypt @allcrypt2026], [Rust], [0.8.1], [portable], [portable],
    [go-krypto @ryuanerin2026gokrypto], [Go], [#hm.at("go-krypto").split(" ").at(1)], [NEON], [SSSE3, AVX2],
    table.hline(),
  ),
  caption: [The implementations, the version or commit each was built from (KISA's is that of the SUPERCOP mirror), and the code measured on each machine. A dash marks code that does not run there.],
) <tab:impls>

Several implementations needed work before they could be compared. digestpp rotates by computing `x >> (32 - n)`, which C++ leaves undefined for the rotation by zero in $gamma$, and clang 21 then returns wrong digests at `-O1` and above, also for digestpp's own test vectors; we patch its rotation to mask the shift count. clang rejects KISA's LSH-512 NEON code, which passes a shift count to an intrinsic that requires an immediate, so a header of ours turns those intrinsics into switches that compile to the same instructions. go-krypto needs Go 1.26, because Go 1.27 no longer aligns the slices that its assembly loads with aligned SSE instructions. Crypto++ has no LSH-512-224, which our shim derives from its LSH-512 class. Kim et al.’s code derives the IV by running the steps on an empty state for every digest but LSH-256-256 and LSH-512-512, the two we report. Choi and Seo's code has no license, so the build downloads it at a pinned commit and checks its digests. Despite its name, the lsh256 crate also implements LSH-512.

== Harness and statistics

The harness holds every implementation in one registry, which the differential test and the benchmark both iterate, and passes the message, the output and the function pointer through `black_box`. A batched entry hashes four LSH-256 or two LSH-512 messages of one length per call, and its time and counts are divided by the number of messages. Before it times a length, the benchmark hashes the messages it will time with every implementation and stops unless each digest equals that of shimeji's portable code, which @correctness checks against KISA's code and the Crypto++ vectors. The benchmark measures messages of 16 bytes to 16 KiB in powers of four, and of 1 MiB. For each length, it calibrates every implementation so that one timed loop lasts at least 20 ms and, after 500 ms of warm-up, runs #n.machines.m6.reps repetitions of each implementation in alternating order. The entries of KISA, Kim et al., Choi and Seo, and go-krypto time a loop in their own language, since a call through Rust's foreign function interface or cgo costs about as much as hashing a short message. The harness reads the cycle and instruction counters of the thread around each timed loop.

The Go runtime takes go-krypto's thread off the CPU for part of its loop, so on the i9 its counted cycles give a clock of only #r1(calc.min(..go-clock(16, 4096))) to #r1(calc.max(..go-clock(16, 4096))) GHz up to 4 KiB. We therefore give cycles on the i9 as time at the fixed clock for every implementation, and quote go-krypto's counters only at 1 MiB. We report medians with 95% percentile-bootstrap intervals from 10,000 resamples, resampling the two series of a ratio independently. The i9's clock is fixed, so its speedups are ratios of time. The M6 sets its own clock, and in our run the median clock of an implementation ranged from #r2(calc.min(..m6-clocks)) to #r2(calc.max(..m6-clocks)) GHz. Its speedups are therefore ratios of the cycles that the core counts, which do not depend on the clock. Ratios of time differ from them by at most #r1(100 * time-gap)%.
