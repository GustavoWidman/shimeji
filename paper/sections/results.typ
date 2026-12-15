#import "/lib.typ": *

= Results for one message <results>

#let fams = ("lsh256", "lsh512")
#let big = 1048576
#let fewer(m, fam, imp, other) = 1 - ipb(m, fam, big, imp) / ipb(m, fam, big, other)
#let spread(m) = n.spread.at(m).values().map(f => f.values()).flatten()
#let worst(m, fam) = calc.min(..lengths.map(l => best(m, fam, l).ratio))
#let slower(m, fam) = lengths.filter(l => best(m, fam, l).ratio < 1)
#let widest = lengths.sorted(key: l => best("i9", "lsh256", l).ratio).last()

We report LSH-256-256 and LSH-512-512, since the other four digests differ from them only in IV and output length. Over all six digests, shimeji's geometric-mean speedup over the fastest other implementation lies between #r2(calc.min(..spread("m6"))) and #r2(calc.max(..spread("m6"))) on the M6 and between #r2(calc.min(..spread("i9"))) and #r2(calc.max(..spread("i9"))) on the i9.#for fam in fams { for i in ("kisa-neon", "go-krypto-neon") { assert(ipc("m6", fam, big, i) < ipc("m6", fam, big, "kisa-ref") / 2) } }#for i in ("kisa-avx2", "lsh-simd-avx2") { for j in ("shimeji-ssse3", "kisa-ssse3", "lsh-simd-ssse3", "go-krypto-ssse3") { let r = ipc("i9", "lsh256", big, i) / ipc("i9", "lsh256", big, j); assert(r > 0.4 and r < 0.6) } }

== Instructions per Byte <ins>

#let lo(m, fam, imps, f) = calc.min(..imps.map(i => f(m, fam, big, i)))
#let hi(m, fam, imps, f) = calc.max(..imps.map(i => f(m, fam, big, i)))
#let integer = ("kisa-ref", "shimeji-portable", "shimeji")
#let ssse3 = ("shimeji-ssse3", "kisa-ssse3", "lsh-simd-ssse3", "go-krypto-ssse3")
#let avx2-512 = ("shimeji", "kisa-avx2", "lsh-simd-avx2", "go-krypto-avx2")
#let rate(m, imps) = (
  calc.min(..fams.map(f => lo(m, f, imps, ipc))),
  calc.max(..fams.map(f => hi(m, f, imps, ipc))),
)
#let less(fam) = 1 - cpb("m6", fam, big, "shimeji") / cpb("m6", fam, big, "kisa-ref")
#assert(ipb("i9", "lsh256", big, "shimeji") < lo("i9", "lsh256", ssse3, ipb))

@fig:ins plots each code path's speed relative to shimeji's default code on a 1 MiB message against the instructions it retires per byte. Cycles per byte are instructions per byte over instructions per cycle (IPC), so code that retires its instructions at the same rate lies on one grey curve, and code rises only by retiring fewer instructions or retiring them faster. The grey band spans shimeji's lead over the fastest other code, and the i9’s panels span a narrower range of speeds than the M6’s. Every code path the figure leaves out is slower than KISA's fastest code on the same machine.

#figure(
  image("/figures/instructions.svg", width: 100%),
  caption: [Speed against instructions per byte on a 1 MiB message],
) <fig:ins>

On the M6, KISA's C and shimeji's portable and hybrid variants run the steps on the integer units at #r1(rate("m6", integer).at(0)) to #r1(rate("m6", integer).at(1)) instructions per cycle, so their speed follows their instruction count. The hybrid variant retires #pct(fewer("m6", "lsh256", "shimeji", "kisa-ref")) fewer instructions per byte of LSH-256 than KISA's C and #pct(fewer("m6", "lsh512", "shimeji", "kisa-ref")) fewer of LSH-512, and takes #if pct(less("lsh256")) == pct(less("lsh512")) [#pct(less("lsh256")) fewer cycles on both] else [#pct(less("lsh256")) and #pct(less("lsh512")) fewer cycles]. The NEON code of KISA and go-krypto retires fewer instructions than KISA's C, but at less than half its rate, so it needs more cycles.#for fam in fams { for i in ("kisa-neon", "go-krypto-neon") { assert(cpb("m6", fam, big, i) > cpb("m6", fam, big, "kisa-ref")) } } mcrypto's code retires the fewest instructions per byte of any one-message code, #r1(ipb("m6", "lsh256", big, "mcrypto")) for LSH-256 and #r1(ipb("m6", "lsh512", big, "mcrypto")) for LSH-512, but at #r1(ipc("m6", "lsh256", big, "mcrypto")) and #r1(ipc("m6", "lsh512", big, "mcrypto")) per cycle, and runs at #r2(speedup("m6", "lsh256", big, "mcrypto", "kisa-ref")) and #r2(speedup("m6", "lsh512", big, "mcrypto", "kisa-ref")) times the speed of KISA's C.#for fam in fams { let c = n.cells.m6.at(fam).at(str(big)); assert(c.keys().filter(i => not is-batched(i) and i != "mcrypto").all(i => c.at(i).ins > c.mcrypto.ins)); assert(cpb("m6", fam, big, "mcrypto") > cpb("m6", fam, big, "kisa-ref")) } Of the other two Rust crates, allcrypt is the faster, and shimeji's portable variant alone is #r2(speedup("m6", "lsh256", big, "shimeji-portable", "allcrypt")) and #r2(speedup("m6", "lsh512", big, "shimeji-portable", "allcrypt")) times as fast as allcrypt on long messages of LSH-256 and LSH-512.#for fam in fams { assert(ns("m6", fam, big, "allcrypt") < ns("m6", fam, big, "lsh256-rs")) }


#for m in ("m6", "i9") { for fam in fams {
  let c = n.cells.at(m).at(fam).at(str(big))
  let kisa = calc.min(..c.keys().filter(i => i.starts-with("kisa")).map(i => c.at(i).ns))
  let shown = n.instructions.at(m).at(fam).keys()
  for (i, v) in c.pairs() { if not is-batched(i) and i != "shimeji-avx2" and i not in shown { assert(v.ns > kisa) } }
} }


On the i9, the SSSE3 code of shimeji, KISA, Kim et al. and go-krypto retires #r1(lo("i9", "lsh256", ssse3, ipb)) to #r1(hi("i9", "lsh256", ssse3, ipb)) instructions per byte of LSH-256. shimeji's has the highest rate of the four, since no permute sits on its critical path,#assert(ssse3.slice(1).all(i => ipc("i9", "lsh256", big, i) < ipc("i9", "lsh256", big, "shimeji-ssse3"))) and its AVX2 build retires fewer instructions than any of them. KISA's and Kim et al.’s AVX2 code retire still fewer,#for i in ("kisa-avx2", "lsh-simd-avx2") { assert(ipb("i9", "lsh256", big, i) < ipb("i9", "lsh256", big, "shimeji")) } but at about half the rate, since lane-crossing permutes sit on the critical path of every step, and both run slower than their own SSSE3 code.#for v in ("kisa", "lsh-simd") { assert(cpb("i9", "lsh256", big, v + "-avx2") > cpb("i9", "lsh256", big, v + "-ssse3")) } For LSH-512, the AVX2 kernels of shimeji, KISA, Kim et al. and go-krypto retire #r1(lo("i9", "lsh512", avx2-512, ipb)) to #r1(hi("i9", "lsh512", avx2-512, ipb)) instructions per byte and spend #r1(lo("i9", "lsh512", avx2-512, cpb) * block.lsh512 / steps.lsh512) to #r1(hi("i9", "lsh512", avx2-512, cpb) * block.lsh512 / steps.lsh512) cycles per step, bound by the chain of the mix function and the permutes between steps. shimeji's SSSE3 kernel of LSH-512, which runs only on CPUs without AVX2, is slower than KISA's and Kim et al.’s SSSE3 code.#assert(cpb("i9", "lsh512", big, "shimeji-ssse3") > calc.max(cpb("i9", "lsh512", big, "kisa-ssse3"), cpb("i9", "lsh512", big, "lsh-simd-ssse3")))

== Cycles per Byte <cycles>

@fig:speed shows the speed of every other implementation relative to shimeji's, in cycles on the M6 and in time on the i9: each bar is the geometric mean over the lengths, and the line across it spans the slowest and the fastest length.

#figure(
  image("/figures/relative-speed.svg", width: 100%),
  caption: [Speed of every other implementation relative to shimeji],
) <fig:speed>

#let rel = n.relative
#let crates = ("m6", "i9").map(m => fams.map(f => ("allcrypt", "lsh256-rs").map(i => rel.at(m).at(f).at(i).geomean))).flatten()
#assert(rel.pairs().all(((m, fs)) => fs.pairs().all(((f, xs)) => xs.pairs().all(((i, r)) => r.geomean < 1 and (r.hi < 1 or (m, f, i) == ("i9", "lsh512", "kisa-avx2"))))))
As a geometric mean over the lengths, every other implementation is slower than shimeji on both machines, and only KISA's AVX2 code of LSH-512 on the i9 is faster at any length. The other two Rust crates run at #r2(calc.min(..crates)) to #r2(calc.max(..crates)) of shimeji's speed.

On the M6, KISA's portable C is the fastest other implementation at every length,#for fam in fams { for l in lengths { assert(best("m6", fam, l).name == "kisa-ref") } } and as a geometric mean over the lengths shimeji is #if r2(geo("m6", "lsh256")) == r2(geo("m6", "lsh512")) [#r2(geo("m6", "lsh256")) times as fast as it for both families.] else [#r2(geo("m6", "lsh256")) and #r2(geo("m6", "lsh512")) times as fast as it for LSH-256 and LSH-512.] Bang et al. measured their single-message NEON cores at 0.75 to 0.90 times the speed of KISA's C compiled by clang on an M1 @bang2026batched. On long messages on the M6, KISA's NEON code runs at #r2(speedup("m6", "lsh256", big, "kisa-neon", "kisa-ref")) and #r2(speedup("m6", "lsh512", big, "kisa-neon", "kisa-ref")) times the speed of KISA's C for LSH-256 and LSH-512, and go-krypto's at #pair(speedup("m6", "lsh256", big, "go-krypto-neon", "kisa-ref"), speedup("m6", "lsh512", big, "go-krypto-neon", "kisa-ref")).

#let kisa-up = lengths.filter(l => best("i9", "lsh256", l).name == "kisa-ssse3").last()
On the i9, the fastest other implementation of LSH-256 is KISA's SSSE3 code on messages up to #size(kisa-up) and Kim et al.’s on longer ones,#for l in lengths { assert(best("i9", "lsh256", l).name == if l <= kisa-up { "kisa-ssse3" } else { "lsh-simd-ssse3" }) } and as a geometric mean shimeji is #r2(geo("i9", "lsh256")) times as fast. Its speedup at each length lies between #r2(calc.min(..lengths.map(l => best("i9", "lsh256", l).ratio))) and #r2(calc.max(..lengths.map(l => best("i9", "lsh256", l).ratio))), and no 95% interval reaches below #fix(calc.min(..lengths.map(l => best("i9", "lsh256", l).lo)), 3). For LSH-512 the four AVX2 kernels lie within #pct(hi("i9", "lsh512", avx2-512, cpb) / lo("i9", "lsh512", avx2-512, cpb) - 1) of each other on long messages,#assert(hi("i9", "lsh512", avx2-512, cpb) / lo("i9", "lsh512", avx2-512, cpb) < 1.05) and shimeji's geometric-mean speedup is #r2(geo("i9", "lsh512")). #let dip = slower("i9", "lsh512")
#let rest = lengths.filter(l => l not in dip).map(l => best("i9", "lsh512", l))
#assert(dip.len() == 1 and best("i9", "lsh512", dip.first()).name == "kisa-avx2")KISA's AVX2 code is faster at #size(dip.first()), where shimeji runs at #r2(worst("i9", "lsh512")) of its speed, with a 95% interval of #fix(best("i9", "lsh512", dip.first()).lo, 3) to #fix(best("i9", "lsh512", dip.first()).hi, 3). At the other lengths shimeji's speedup lies between #r2(calc.min(..rest.map(b => b.ratio))) and #r2(calc.max(..rest.map(b => b.ratio))), and no 95% interval reaches below #fix(calc.min(..rest.map(b => b.lo)), 3). Lee et al. moved the state into AVX-512 registers and report 1.16 and 1.61 times the speed of KISA's AVX2 code for LSH-256 and LSH-512 on 4 KiB messages on an Intel Tiger Lake core @lee2026avx512. The i9 has no AVX-512, and at 4 KiB shimeji's AVX2 code runs at #r2(speedup("i9", "lsh256", 4096, "shimeji", "kisa-avx2")) and #r2(speedup("i9", "lsh512", 4096, "shimeji", "kisa-avx2")) times the speed of the same KISA code, the latter with a 95% interval of #fix(best("i9", "lsh512", 4096).lo, 3) to #fix(best("i9", "lsh512", 4096).hi, 3).#assert(best("i9", "lsh512", 4096).name == "kisa-avx2")

#let lang = n.language
These speedups mix two comparisons, one between languages and one between techniques. With the same technique, shimeji's portable variant runs at #r2(lang.m6.lsh256.rust_vs_c) and #r2(lang.m6.lsh512.rust_vs_c) times the speed of KISA's portable C on the M6 and at #r2(lang.i9.lsh256.rust_vs_c) and #r2(lang.i9.lsh512.rust_vs_c) times on the i9, as geometric means over the lengths. With the same language, shimeji's default code runs #r2(lang.m6.lsh256.technique) and #r2(lang.m6.lsh512.technique) times as fast as its portable variant on the M6 and #r2(lang.i9.lsh256.technique) and #r2(lang.i9.lsh512.technique) times on the i9. Each technique ratio is larger than the matching language ratio, so most of shimeji's speedup over KISA's portable C comes from the technique, which is the hybrid split on the M6 and the vector kernels on the i9. On the i9 the two ratios multiply to #r2(lang.i9.lsh256.rust_vs_c * lang.i9.lsh256.technique) and #r2(lang.i9.lsh512.rust_vs_c * lang.i9.lsh512.technique), the speedups over KISA's portable C. The fastest other implementations there also compute in vector registers, and over them shimeji's speedup is only #r2(geo("i9", "lsh256")) and #r2(geo("i9", "lsh512")).#assert(fams.all(f => calc.abs(calc.pow(lengths.map(l => speedup("i9", f, l, "shimeji", "kisa-ref")).product(), 1 / lengths.len()) / (lang.i9.at(f).rust_vs_c * lang.i9.at(f).technique) - 1) < 0.005))#assert(("m6", "i9").all(m => fams.all(f => lang.at(m).at(f).technique > lang.at(m).at(f).rust_vs_c)))

#let peak(m, fam) = measured(m, "stack", fam, "shimeji")
#let peaks = ("m6", "i9").map(m => fams.map(f => peak(m, f))).flatten()
#let extra = calc.min(..("m6", "i9").map(m => fams.map(f => kisa-least-stack(m, f) / peak(m, f) - 1)).flatten())
#assert(extra > 0)

Neither shimeji nor KISA's code allocates memory. Hashing a 1000-byte message, shimeji's default code peaks at #num(calc.min(..peaks)) to #num(calc.max(..peaks)) bytes of stack, measured as the deepest word that the call overwrites in a fresh thread's stack filled with a known pattern. Every variant of KISA's code takes at least #pct(calc.floor(extra * 100) / 100) more on the same machine and digest, since it keeps its context and its expanded sub-messages on the stack.

== Efficiency Cores <efficiency>

#let e = n.efficiency.m6
#let ei = n.efficiency.i9
#let eg(fam, k) = e.at(fam).geomean.at(k)
#let eig(fam, k) = ei.at(fam).geomean.at(k)
#let e-others(x, fam) = lengths.map(l => x.at(fam).lengths.at(str(l)).vs_best)
#let e-ipc = fams.map(f => integer.map(i => e.at(f).lengths.at(str(big)).ipc.at(i))).flatten()
#assert(e.runs.len() == 3 and e.runs.all(r => r.commit == e.runs.at(0).commit) and e.repetitions == e.repetitions_all)
#assert(fams.all(f => eg(f, "vs_kisa") > geo("m6", f) and eg(f, "rust_vs_c") > lang.m6.at(f).rust_vs_c and eg(f, "technique") > 1))
#assert(calc.max(..e-ipc) < rate("m6", integer).at(0))

On a Super core, the integer code paths retire #r1(rate("m6", integer).at(0)) to #r1(rate("m6", integer).at(1)) instructions per cycle, and the hybrid split runs the message schedule on vector units that the scalar steps leave idle. The M6’s six Efficiency cores run the same code paths at #r1(calc.min(..e-ipc)) to #r1(calc.max(..e-ipc)) instructions per cycle on a 1 MiB message. macOS keeps a thread at the background quality of service on these cores, and three runs of the benchmark there, for LSH-256-256 and LSH-512-512 at commit #e.runs.at(0).commit, gave #num(e.repetitions) repetitions, all on CPUs 0 to 5, at a median clock of #r2(e.clock_ghz) GHz. As geometric means over the lengths, shimeji's default code runs #r2(eg("lsh256", "technique")) and #r2(eg("lsh512", "technique")) times as fast as its portable variant on these cores, against #r2(lang.m6.lsh256.technique) and #r2(lang.m6.lsh512.technique) on the Super cores, so the split still pays on the narrower core. Its speedup over KISA's C grows from #pair(geo("m6", "lsh256"), geo("m6", "lsh512")) to #r2(eg("lsh256", "vs_kisa")) and #r2(eg("lsh512", "vs_kisa")), because shimeji's portable variant, at #r2(lang.m6.lsh256.rust_vs_c) and #r2(lang.m6.lsh512.rust_vs_c) times the speed of KISA's C on a Super core, runs #r2(eg("lsh256", "rust_vs_c")) and #r2(eg("lsh512", "rust_vs_c")) times as fast as it here. The fastest other code on these cores is mcrypto's on most lengths, and over the fastest at each length the speedups are #pair(eg("lsh256", "vs_best"), eg("lsh512", "vs_best")).#assert(fams.all(f => { let c = e-others(e, f).filter(b => b.name == "mcrypto").len(); c > lengths.len() / 2 and e-others(e, f).all(b => b.name in ("mcrypto", "kisa-ref")) })) Both kinds of core are Apple's own designs, and we did not measure an Arm Cortex core.

#let e-ssse3 = ("shimeji-ssse3", "kisa-ssse3", "lsh-simd-ssse3")
#let e-rate(imps) = { let xs = imps.map(i => ei.lsh512.lengths.at(str(big)).ipc.at(i)); (calc.min(..xs), calc.max(..xs)) }
#let p-rate(imps) = (lo("i9", "lsh512", imps, ipc), hi("i9", "lsh512", imps, ipc))
#let e256 = e-others(ei, "lsh256")
#assert(ei.runs.len() == 3 and ei.runs.all(r => r.commit == ei.runs.at(0).commit) and ei.repetitions == ei.repetitions_all and r1(ei.clock_ghz) == "2.2")
#assert(fams.all(f => e-others(ei, f).all(b => b.name in ("kisa-ssse3", "lsh-simd-ssse3"))))
#assert(avx2-512.all(i => e-rate((i,)).at(1) < 0.6 * ipc("i9", "lsh512", big, i)) and e-ssse3.all(i => e-rate((i,)).at(0) > 0.9 * ipc("i9", "lsh512", big, i)))
The i9’s sixteen E-cores run the same AVX2 instructions as its P-cores, but split a 256-bit instruction into two micro-operations, and `vpermq` takes six cycles on them instead of three @abel2019uops. Three runs pinned to one of them, CPU 28, at its #r1(ei.clock_ghz) GHz base clock and at commit #ei.runs.at(0).commit, gave #num(ei.repetitions) repetitions. The fastest other code there is the SSSE3 code of KISA or Kim et al. at every length. shimeji's LSH-256 kernel keeps its state in 128-bit registers and as a geometric mean runs at #r2(eig("lsh256", "vs_best")) times the speed of the fastest other code, between #r2(calc.min(..e256.map(b => b.ratio))) and #r2(calc.max(..e256.map(b => b.ratio))) at each length, with every 95% interval between #fix(calc.min(..e256.map(b => b.lo)), 3) and #fix(calc.max(..e256.map(b => b.hi)), 3). Its LSH-512 kernel fills 256-bit registers and runs at only #r2(eig("lsh512", "vs_best")) times that speed. On a 1 MiB message, the AVX2 kernels of LSH-512 retire #r1(e-rate(avx2-512).at(0)) to #r1(e-rate(avx2-512).at(1)) instructions per cycle here against #r1(p-rate(avx2-512).at(0)) to #r1(p-rate(avx2-512).at(1)) on a P-core, while the SSSE3 code of shimeji, KISA and Kim et al. keeps at least #pct(calc.floor(100 * calc.min(..e-ssse3.map(i => e-rate((i,)).at(0) / ipc("i9", "lsh512", big, i)))) / 100) of its rate. Both kinds of core report the same CPU features, so `digest`, which chooses its kernel by them, runs the AVX2 kernel on both.
