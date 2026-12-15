#import "/lib.typ": *

= Method <method>

#let hm = n.machines.m6.header
#let hi = n.machines.i9.header
#let go-clock(lo, hi) = lengths.filter(l => l >= lo and l <= hi).map(l => n.machines.i9.go_clock_ghz.at(str(l)))
// The median over the lengths of each implementation's clock on the M6, and
// how far its speedups in time lie from those in cycles.
#let m6-clocks = n.machines.m6.clock_by_impl.pairs().filter(p => not p.at(0).starts-with("go-krypto")).map(p => p.at(1).values().sorted().at(3))
// Stable against nightly rustc on each machine: shimeji's code paths and KISA's C.
#let tc = n.toolchains
#assert(tc.m6.rustc == tc.i9.rustc)
#let tc-ours(m) = ("lsh256", "lsh512").map(f => tc.at(m).at(f).pairs().filter(p => p.at(0).starts-with("shimeji")).map(p => p.at(1))).flatten()
#let tc-ins = calc.max(..("m6", "i9").map(m => tc-ours(m).map(x => calc.max(calc.abs(x.ins_lo - 1), calc.abs(x.ins_hi - 1)))).flatten())
#let tc-speed(m) = [#r2(calc.min(..tc-ours(m).map(x => x.speed))) to #r2(calc.max(..tc-ours(m).map(x => x.speed)))]
#let tc-kisa(m) = [#r2(tc.at(m).lsh256.at("kisa-ref").speed) and #r2(tc.at(m).lsh512.at("kisa-ref").speed)]
#let rr = n.rerun
#let both(a, b) = if r2(a) == r2(b) [#r2(a) for both families] else [#r2(a) and #r2(b)]
#let rx = rr.runs
#let c1 = rx.at(0).commit
#let c2 = rx.at(1).commit
#assert(rx.len() == 3 and rx.at(2).commit == c2 and n.machines.m6.runs.map(r => r.commit) == rx.map(r => r.commit))
#assert(n.machines.i9.runs.map(r => r.commit) == rx.map(r => r.commit))
#let ri = rr.i9.runs
#let i9-gave(fam) = { let xs = ri.map(r => r2(r.at(fam))); let (a, b) = (xs.sorted().first(), xs.sorted().last()); if a == b [#a] else [#a to #b] }
#let linux = n.machines.i9.runs.map(r => r.os.split(" ").at(1)).dedup()
#assert(linux.len() == 2 and n.machines.m6.runs.map(r => r.os).dedup().len() == 1)
#assert(r2(rx.at(1).ghz) == r2(rx.at(2).ghz) and ("lsh256", "lsh512").all(f => r2(rx.at(1).at(f)) == r2(rx.at(2).at(f))))
#let gave(x) = both(x.lsh256, x.lsh512)
// How far the K-SPHINCS+ speedups of two M6 runs lie apart, over every
// parameter set, operation and shimeji instance.
#let kr = n.ksphincs.m6.per_run
#let kdiff(a, b) = kr.at(a).sets.pairs().map(((s, ops)) => ops.pairs().map(((op, insts)) => insts.pairs().map(((i, x)) => calc.abs(x / kr.at(b).sets.at(s).at(op).at(i) - 1)))).flatten()
#let KS = box[K-SPHINCS#super(typographic: false)[+]]
#let time-gap = calc.max(..("lsh256", "lsh512").map(f => lengths.map(l => calc.abs(best("m6", f, l).time_ratio / best("m6", f, l).ratio - 1))).flatten())

We measured on an Apple M6 running macOS 27.2 and an Intel Core i9-13900K running NixOS 27.05 with Linux #linux.join(" and "), with rustc #hm.rustc.split(" ").at(1) (opt-level 3, fat LTO), clang #hm.cc.split(" ").at(2) (`-O3`), Go #hm.go.split(" ").at(2).slice(2) and Mojo #hm.mojo.split(" ").at(1) (`-O3`) on both. rustc is the nightly release that the system configuration of both machines installs. shimeji uses no nightly feature. Built with stable rustc #tc.m6.rustc.stable.split(" ").at(1), it retires the same instructions per byte as the nightly build to within #r2(100 * tc-ins)% on both machines, and runs at #tc-speed("m6") times its speed on the M6 and #tc-speed("i9") times on the i9, as geometric means over the lengths, while KISA's C, the same code in both builds, runs at #tc-kisa("m6") times on the M6 and #tc-kisa("i9") times on the i9. macOS cannot pin a thread to a core of the M6, so the harness runs at the user-interactive quality of service and keeps only the repetitions that ran on the two Super cores, #num(n.machines.m6.repetitions) of #num(n.machines.m6.repetitions_all) in three runs. The i9 ran with Turbo Boost off and every core at its base clock, 3.0 GHz on the P-cores, with the harness pinned to CPU 8, one thread of a P-core isolated from other tasks, interrupts and timer ticks, whose sibling thread stayed idle. The harness reads the counters through `thread_selfcounts` in user and kernel mode on the M6, and through `perf_event_open` in user mode on the i9.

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

We report medians with 95% percentile-bootstrap intervals from 10,000 resamples, resampling the repetitions of the two series of a ratio independently. When a speedup at one length lies within 5% of 1, the text also gives its interval. The i9’s clock is fixed, so its cycles are time at 3.0 GHz and its speedups are ratios of time. The Go runtime takes go-krypto's thread off the CPU for part of its loop, so its counters show a clock of only #r1(calc.min(..go-clock(16, 4096))) to #r1(calc.max(..go-clock(16, 4096))) GHz up to 4 KiB, and we quote them only at 1 MiB. The M6 sets its own clock, and the median clock of an implementation ranged from #r2(calc.min(..m6-clocks)) to #r2(calc.max(..m6-clocks)) GHz. Its speedups are therefore ratios of the cycles that the core counts, which differ from ratios of time by at most #r1(100 * time-gap)%. Unless a sentence names other runs, every measured number comes from three runs on each machine, one at commit #c1 and two at #c2. The two commits differ only in a harness option for the thread's quality of service, which these runs leave at its default. The repository keeps each run with the machine's settings and the command.

A series pools the repetitions of a machine's three runs, and each resample first draws three runs with replacement, the same three for every series, and then repetitions within each run, so that the intervals include the differences between runs. On the M6, the run at #c1 ran at a median #r2(rx.at(0).ghz) GHz and gave one-message speedups over KISA's C of #gave(rx.at(0)), and the two at #c2 ran at #r2(rx.at(1).ghz) GHz and each gave #gave(rx.at(1)). An earlier run of the same AArch64 code, at commit #rr.earlier.commit, ran at #r2(rr.earlier.ghz) GHz and gave #gave(rr.earlier). All four retired the same instructions per byte to within #r2(100 * rr.ins_diff)%. The #KS speedups of the two runs at #c2 agree to within #pct(calc.max(..kdiff(1, 2))), and those of the run at #c1 differ from them by up to #pct(calc.max(..kdiff(0, 1), ..kdiff(0, 2))). The three i9 runs gave speedups over the fastest other implementation of #i9-gave("lsh256") for LSH-256 and #i9-gave("lsh512") for LSH-512, and the medians of shimeji's default code differ between them by at most #r1(100 * rr.i9.own_diff)%.
