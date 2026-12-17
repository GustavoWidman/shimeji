#import "/lib.typ": *

= Results for several messages <batch-results>

#let big = 1048576
#let shift = "shimeji-batch"
#let xar = "shimeji-batch-xar"
#let over(m, fam, imp, vs) = lengths.map(l => batch(m, fam, l, imp, vs).ratio)
#let span(xs) = [#r2(calc.min(..xs)) to #r2(calc.max(..xs))]
// KISA's fastest code: its C on the M6, its SSSE3 LSH-256 and AVX2 LSH-512 on the i9.
#for l in lengths {
  for imp in (shift, xar) { assert(batch("m6", "lsh512", l, imp, "vs_kisa_best").name == "kisa-ref") }
  assert(batch("m6", "lsh256", l, shift, "vs_kisa_best").name == "kisa-ref")
  assert(batch("i9", "lsh256", l, shift, "vs_kisa_best").name == "kisa-ssse3")
  assert(batch("i9", "lsh512", l, shift, "vs_kisa_best").name == "kisa-avx2")
}

// The series of @fig:batch, and how far any 95% interval of theirs reaches from its speedup.
#let plotted = (("m6", "lsh256", shift), ("m6", "lsh512", xar), ("m6", "lsh256", "mcrypto-batch"), ("i9", "lsh256", shift), ("i9", "lsh512", shift), ("i9", "lsh256", "mcrypto-batch"))
#let reach = calc.max(..plotted.map(((m, f, i)) => lengths.map(l => { let b = batch(m, f, l, i, "vs_kisa_best"); calc.max(b.hi / b.ratio - 1, 1 - b.lo / b.ratio) })).flatten())
@fig:batch shows the speedup per message of shimeji's batches, and of mcrypto's two-message LSH-256, over KISA's fastest code on each machine: its C code on the M6, and on the i9 its SSSE3 code for LSH-256 and its AVX2 code for LSH-512. The LSH-512 batch on the M6 is the one with XAR, and the 95% interval of each speedup in the figure lies within #fix(calc.ceil(reach * 1000) / 10, 1)% of it.

On the M6, four LSH-256 messages per register run #span(over("m6", "lsh256", shift, "vs_kisa_best")) times as fast as KISA's C and #span(over("m6", "lsh256", shift, "vs_shimeji")) times as fast as `digest`. On long messages the batch retires #r1(ipb("m6", "lsh256", big, shift)) instructions per byte, fewer than the NEON code of KISA and go-krypto, which holds one message in a register, since one NEON instruction works on four messages.#assert(("kisa-neon", "go-krypto-neon").all(i => ipb("m6", "lsh256", big, i) > ipb("m6", "lsh256", big, shift))) It retires them at #r1(ipc("m6", "lsh256", big, shift)) per cycle, where KISA's NEON code reaches #r1(ipc("m6", "lsh256", big, "kisa-neon")), because the eight chains of a step are independent and no word moves between lanes.#assert(ipc("m6", "lsh256", big, shift) > 2 * ipc("m6", "lsh256", big, "kisa-neon"))

With `shl` and `sri`, two LSH-512 messages per register run #span(over("m6", "lsh512", shift, "vs_kisa")) times as fast as KISA's C but only #span(over("m6", "lsh512", shift, "vs_shimeji")) times as fast as `digest`, with every 95% interval between #fix(calc.min(..lengths.map(l => batch("m6", "lsh512", l, shift, "vs_shimeji").lo)), 3) and #fix(calc.max(..lengths.map(l => batch("m6", "lsh512", l, shift, "vs_shimeji").hi)), 3). The batch retires #r1(ipb("m6", "lsh512", big, shift)) instructions per byte against the hybrid code's #r1(ipb("m6", "lsh512", big, "shimeji")), but at #r1(ipc("m6", "lsh512", big, shift)) per cycle instead of #r1(ipc("m6", "lsh512", big, "shimeji")).#assert(ipc("m6", "lsh512", big, shift) < ipc("m6", "lsh512", big, "shimeji")) XAR brings it down to #r1(ipb("m6", "lsh512", big, xar)) instructions per byte, and the batch then runs #span(over("m6", "lsh512", xar, "vs_kisa")) times as fast as KISA's C and #span(over("m6", "lsh512", xar, "vs_shimeji")) times as fast as `digest`.#assert(lengths.all(l => batch("m6", "lsh512", l, xar, "vs_kisa").ratio > batch("m6", "lsh512", l, shift, "vs_kisa").ratio))#assert(over("m6", "lsh512", xar, "vs_shimeji").all(r => r > 1))#assert(ipb("m6", "lsh512", big, xar) < ipb("m6", "lsh512", big, shift)) For comparison, Bang et al. measured about 2.0 times the throughput of sequential C for four LSH-256 messages and 0.99 times for two LSH-512 messages on an Apple M1 @bang2026batched.

#figure(
  image("/figures/batches.svg", width: 100%),
  caption: [Speedup per message of the batches over KISA's fastest code],
) <fig:batch>

#let a1 = n.servers.n1
#let a2 = n.servers.ampereone
#let a-cyc(fam, imp) = a1.at(fam).lengths.at(str(big)).cyc.at(imp)
#assert(n.efficiency.m6.lsh256.geomean.batch_vs_kisa_best.at(shift) > batch-geo("m6", "lsh256", shift, "vs_kisa_best") and n.efficiency.m6.lsh512.geomean.batch_vs_kisa_best.at(xar) > batch-geo("m6", "lsh512", xar, "vs_kisa_best"))
#assert(lengths.all(l => { let c = a1.lsh512.lengths.at(str(l)).cyc; c.at(shift) > c.shimeji }))
On the M6’s Efficiency cores, both batches gain more over KISA's C than on the Super cores (@tab:cores). On the Neoverse N1, which has no XAR, the LSH-256 batch runs #r2(a1.lsh256.geomean.batch_vs_shimeji.at(shift)) times as fast as `digest` but the LSH-512 batch at only #r2(a1.lsh512.geomean.batch_vs_shimeji.at(shift)) times its speed, as geometric means over the lengths. On a 1 MiB message the two batches take #r1(a-cyc("lsh256", shift)) and #r1(a-cyc("lsh512", shift)) cycles per byte, while `digest` takes #r1(a-cyc("lsh256", "shimeji")) for LSH-256 and only #r1(a-cyc("lsh512", "shimeji")) for LSH-512, because a general-purpose register holds twice as many bytes of its words. Without XAR, LSH-512 messages are therefore better hashed one at a time on this core. On the AmpereOne, which has XAR, the LSH-512 batch runs #r2(a2.lsh512.geomean.batch_vs_shimeji.at(xar)) times as fast as `digest` with it and #r2(a2.lsh512.geomean.batch_vs_shimeji.at(shift)) times with `shl` and `sri`.#assert(a2.lsh512.geomean.batch_vs_shimeji.at(xar) > a2.lsh512.geomean.batch_vs_shimeji.at(shift))

On the i9, eight LSH-256 messages per AVX2 register run #span(over("i9", "lsh256", shift, "vs_kisa_best")) times as fast as KISA's SSSE3 code and #span(over("i9", "lsh256", shift, "vs_shimeji")) times as fast as `digest`. The batch retires #r1(ipb("i9", "lsh256", big, shift)) instructions per byte, as many as Kim et al.’s AVX2 code. It retires them at #r1(ipc("i9", "lsh256", big, shift)) per cycle, where that code reaches #r1(ipc("i9", "lsh256", big, "lsh-simd-avx2")), because no word crosses the 128-bit halves of a register.#assert(calc.abs(ipb("i9", "lsh256", big, shift) / ipb("i9", "lsh256", big, "lsh-simd-avx2") - 1) < 0.03)#assert(ipc("i9", "lsh256", big, shift) > 2 * ipc("i9", "lsh256", big, "lsh-simd-avx2")) Four LSH-512 messages run #span(over("i9", "lsh512", shift, "vs_kisa_best")) times as fast as KISA's AVX2 code and #span(over("i9", "lsh512", shift, "vs_shimeji")) times as fast as `digest`. They retire more instructions per byte than `digest`, #r1(ipb("i9", "lsh512", big, shift)) against #r1(ipb("i9", "lsh512", big, "shimeji")), but at #r1(ipc("i9", "lsh512", big, shift)) per cycle instead of #r1(ipc("i9", "lsh512", big, "shimeji")), since the batch has eight independent chains per step where `digest`, with four words to a register, has two.#assert(ipb("i9", "lsh512", big, shift) > ipb("i9", "lsh512", big, "shimeji"))#assert(ipc("i9", "lsh512", big, shift) > ipc("i9", "lsh512", big, "shimeji"))

// A batch per message over the fastest one-message code, shimeji's included, on the i9’s E-cores.
#let e-batch(fam) = {
  let per = lengths.map(l => {
    let c = n.efficiency.i9.at(fam).lengths.at(str(l)).cyc
    calc.min(..c.keys().filter(i => not is-batched(i)).map(i => c.at(i))) / c.at(shift)
  })
  (geomean: calc.pow(per.product(), 1 / per.len()), least: calc.min(..per))
}
#assert(("lsh256", "lsh512").all(f => e-batch(f).least > 1))
On the i9’s E-cores (@cores), the batches run only #r2(e-batch("lsh256").geomean) and #r2(e-batch("lsh512").geomean) times as fast per message as the fastest one-message code, as geometric means over the lengths, since they compute in 256-bit registers.

#let mb = "mcrypto-batch"
mcrypto's two-message LSH-256 interleaves the compression functions of two messages, so that the instructions of each fill the other's latency. As geometric means over the lengths, it runs #r2(batch-geo("m6", "lsh256", mb, "vs_single")) and #r2(batch-geo("i9", "lsh256", mb, "vs_single")) times as fast per message as mcrypto's one-message code on the M6 and the i9, and at #r2(batch-geo("m6", "lsh256", mb, "vs_kisa_best")) and #r2(batch-geo("i9", "lsh256", mb, "vs_kisa_best")) times the speed of KISA's fastest code.#assert(("m6", "i9").all(m => batch-geo(m, "lsh256", shift, "vs_kisa_best") > batch-geo(m, "lsh256", mb, "vs_kisa_best")))
#let per-msg(m, l) = n.cells.at(m).lsh256.at(str(l)).at(mb).ins * l
#let copy(m) = calc.round(per-msg(m, 64) - per-msg(m, 16))
#let at64(m) = batch(m, "lsh256", 64, mb, "vs_kisa_best").ratio
#assert(lengths.filter(l => calc.rem(l, block.lsh256) != 0) == (16, 64))
#assert(("m6", "i9").all(m => lengths.all(l => batch(m, "lsh256", l, mb, "vs_kisa_best").ratio >= at64(m))))
mcrypto copies the partial last block of a message one byte at a time, so its two-message code retires #num(copy("m6")) and #num(copy("i9")) more instructions per message at 64 bytes than at 16 on the M6 and the i9, and at 64 bytes runs at #pair(at64("m6"), at64("i9")) times the speed of KISA's fastest code.
