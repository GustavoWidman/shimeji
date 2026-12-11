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

@tab:batch gives the speedup per message of shimeji's batches over KISA's fastest code on each machine: its C code on the M6, and on the i9 its SSSE3 code for LSH-256 and its AVX2 code for LSH-512. The LSH-512 batch on the M6 is the one with XAR. On the M6, four LSH-256 messages per register run #span(over("m6", "lsh256", shift, "vs_kisa_best")) times as fast as KISA's C and #span(over("m6", "lsh256", shift, "vs_shimeji")) times as fast as `digest`. On long messages the batch retires #r1(ipb("m6", "lsh256", big, shift)) instructions per byte, fewer than the NEON code of KISA and go-krypto, which holds one message in a register, since one NEON instruction works on four messages.#assert(("kisa-neon", "go-krypto-neon").all(i => ipb("m6", "lsh256", big, i) > ipb("m6", "lsh256", big, shift))) It retires them at #r1(ipc("m6", "lsh256", big, shift)) per cycle, where KISA's NEON code reaches #r1(ipc("m6", "lsh256", big, "kisa-neon")), because the eight chains of a step are independent and no word moves between lanes.#assert(ipc("m6", "lsh256", big, shift) > 2 * ipc("m6", "lsh256", big, "kisa-neon"))

#let cols = (("m6", "lsh256", shift), ("m6", "lsh512", xar), ("i9", "lsh256", shift), ("i9", "lsh512", shift))
#let ratio-cell(m, fam, l, imp) = {
  let r = batch(m, fam, l, imp, "vs_kisa_best")
  if calc.abs(r.ratio - 1) < 0.05 {
    stack(spacing: 1.5pt, [#r2(r.ratio)], text(size: 6pt)[\[#fix(r.lo, 3), #fix(r.hi, 3)\]])
  } else [#r2(r.ratio)]
}
#figure(
  table(
    columns: (auto, 1fr, 1fr, 1fr, 1fr),
    align: (left, center, center, center, center),
    stroke: none,
    table.hline(),
    table.header(
      [], table.cell(colspan: 2)[Apple M6, NEON], table.cell(colspan: 2)[i9-13900K, AVX2],
      table.hline(start: 1, end: 3, stroke: 0.5pt), table.hline(start: 3, end: 5, stroke: 0.5pt),
      [Length], [LSH-256 ×4], [LSH-512 ×2], [LSH-256 ×8], [LSH-512 ×4],
    ),
    table.hline(stroke: 0.5pt),
    ..lengths.map(l => ([#size(l)], ..cols.map(((m, fam, imp)) => ratio-cell(m, fam, l, imp)))).flatten(),
    table.hline(stroke: 0.5pt),
    [Geo. mean], ..cols.map(((m, fam, imp)) => [#r2(batch-geo(m, fam, imp, "vs_kisa_best"))]),
    table.hline(),
  ),
  caption: [Speedup per message of shimeji's batches over KISA's fastest code],
) <tab:batch>

With `shl` and `sri`, two LSH-512 messages per register run #span(over("m6", "lsh512", shift, "vs_kisa")) times as fast as KISA's C but only #span(over("m6", "lsh512", shift, "vs_shimeji")) times as fast as `digest`. The batch retires #r1(ipb("m6", "lsh512", big, shift)) instructions per byte against the hybrid code's #r1(ipb("m6", "lsh512", big, "shimeji")), but at #r1(ipc("m6", "lsh512", big, shift)) per cycle instead of #r1(ipc("m6", "lsh512", big, "shimeji")).#assert(ipc("m6", "lsh512", big, shift) < ipc("m6", "lsh512", big, "shimeji")) XAR brings it down to #r1(ipb("m6", "lsh512", big, xar)) instructions per byte, and the batch then runs #span(over("m6", "lsh512", xar, "vs_kisa")) times as fast as KISA's C and #span(over("m6", "lsh512", xar, "vs_shimeji")) times as fast as `digest`.#assert(lengths.all(l => batch("m6", "lsh512", l, xar, "vs_kisa").ratio > batch("m6", "lsh512", l, shift, "vs_kisa").ratio))#assert(over("m6", "lsh512", xar, "vs_shimeji").all(r => r > 1))#assert(ipb("m6", "lsh512", big, xar) < ipb("m6", "lsh512", big, shift)) For comparison, Bang et al. measured about 2.0 times the throughput of sequential C for four LSH-256 messages and 0.99 times for two LSH-512 messages on an Apple M1 @bang2026batched. On the M6’s Efficiency cores (@efficiency), the four-message LSH-256 batch runs #r2(n.efficiency.lsh256.geomean.batch.at(shift)) times as fast as KISA's C and the LSH-512 batch with XAR #r2(n.efficiency.lsh512.geomean.batch.at(xar)) times, as geometric means over the lengths, against #r2(batch-geo("m6", "lsh256", shift, "vs_kisa_best")) and #r2(batch-geo("m6", "lsh512", xar, "vs_kisa_best")) on the Super cores.

On the i9, eight LSH-256 messages per AVX2 register run #span(over("i9", "lsh256", shift, "vs_kisa_best")) times as fast as KISA's SSSE3 code and #span(over("i9", "lsh256", shift, "vs_shimeji")) times as fast as `digest`. The batch retires #r1(ipb("i9", "lsh256", big, shift)) instructions per byte, as many as Kim et al.’s AVX2 code. It retires them at #r1(ipc("i9", "lsh256", big, shift)) per cycle, where that code reaches #r1(ipc("i9", "lsh256", big, "lsh-simd-avx2")), because no word crosses the 128-bit halves of a register.#assert(calc.abs(ipb("i9", "lsh256", big, shift) / ipb("i9", "lsh256", big, "lsh-simd-avx2") - 1) < 0.03)#assert(ipc("i9", "lsh256", big, shift) > 2 * ipc("i9", "lsh256", big, "lsh-simd-avx2")) Four LSH-512 messages run #span(over("i9", "lsh512", shift, "vs_kisa_best")) times as fast as KISA's AVX2 code and #span(over("i9", "lsh512", shift, "vs_shimeji")) times as fast as `digest`. They retire more instructions per byte than `digest`, #r1(ipb("i9", "lsh512", big, shift)) against #r1(ipb("i9", "lsh512", big, "shimeji")), but at #r1(ipc("i9", "lsh512", big, shift)) per cycle instead of #r1(ipc("i9", "lsh512", big, "shimeji")), since the batch has eight independent chains per step where `digest`, with four words to a register, has two.#assert(ipb("i9", "lsh512", big, shift) > ipb("i9", "lsh512", big, "shimeji"))#assert(ipc("i9", "lsh512", big, shift) > ipc("i9", "lsh512", big, "shimeji"))

#let mb = "mcrypto-batch"
mcrypto's two-message LSH-256 interleaves the compression functions of two messages, so that the instructions of each fill the other's latency. As geometric means over the lengths, it runs #r2(batch-geo("m6", "lsh256", mb, "vs_single")) and #r2(batch-geo("i9", "lsh256", mb, "vs_single")) times as fast per message as mcrypto's one-message code on the M6 and the i9, and at #r2(batch-geo("m6", "lsh256", mb, "vs_kisa_best")) and #r2(batch-geo("i9", "lsh256", mb, "vs_kisa_best")) times the speed of KISA's fastest code.#assert(("m6", "i9").all(m => batch-geo(m, "lsh256", shift, "vs_kisa_best") > batch-geo(m, "lsh256", mb, "vs_kisa_best")))
