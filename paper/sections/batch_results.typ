#import "/lib.typ": *

= Results for several messages <batch-results>

#let big = 1048576
#let b(fam, l, imp, vs) = batch("m6", fam, l, imp, vs)
#let over(fam, imp, vs) = lengths.map(l => b(fam, l, imp, vs).ratio)
#let span(xs) = [#r2(calc.min(..xs)) to #r2(calc.max(..xs))]
#let shift = "shimeji-batch"
#let xar = "shimeji-batch-xar"
#let single = n.cells.m6.lsh256.at(str(big)).keys().filter(i => not i.starts-with("shimeji-batch"))

@tab:batch gives the speedup per message of shimeji's batches on the M6, over KISA's C code, the fastest other implementation there, and over shimeji's own `digest`, which runs the hybrid code of @hybrid. Four LSH-256 messages per register run #span(over("lsh256", shift, "vs_kisa")) times as fast as KISA's C, #r2(batch-geo("m6", "lsh256", shift, "vs_kisa")) as a geometric mean over the lengths, and #span(over("lsh256", shift, "vs_shimeji")) times as fast as `digest`.#assert(over("lsh256", shift, "vs_kisa").all(r => r > 1)) On long messages the batch retires #r1(ipb("m6", "lsh256", big, shift)) instructions per byte, fewer than any single-message code in @tab:ins, since one NEON instruction works on four messages.#assert(single.all(i => ipb("m6", "lsh256", big, i) > ipb("m6", "lsh256", big, shift))) It retires them at #r1(ipc("m6", "lsh256", big, shift)) per cycle, where KISA's single-message NEON code reaches #r1(ipc("m6", "lsh256", big, "kisa-neon")), because the eight chains of a step are independent and no word moves between lanes.#assert(ipc("m6", "lsh256", big, shift) > 2 * ipc("m6", "lsh256", big, "kisa-neon"))

#let ratio-cell(fam, l, imp, vs) = {
  let r = b(fam, l, imp, vs)
  if calc.abs(r.ratio - 1) < 0.05 {
    stack(spacing: 1.5pt, [#r2(r.ratio)], text(size: 6pt)[\[#fix(r.lo, 3), #fix(r.hi, 3)\]])
  } else [#r2(r.ratio)]
}
#figure(
  table(
    columns: (auto, 1fr, 1fr, 1fr, 1fr, 1fr),
    align: (left, center, center, center, center, center),
    stroke: none,
    table.hline(),
    table.header(
      [], table.cell(colspan: 2, align: center)[LSH-256, four lanes], table.cell(colspan: 3, align: center)[LSH-512, two lanes],
      [Length], [vs. KISA C], [vs. `digest`], [`shl`, `sri` vs. KISA C], [XAR vs. KISA C], [XAR vs. `digest`],
    ),
    table.hline(stroke: 0.5pt),
    ..lengths.map(l => (
      [#size(l)],
      ratio-cell("lsh256", l, shift, "vs_kisa"),
      ratio-cell("lsh256", l, shift, "vs_shimeji"),
      ratio-cell("lsh512", l, shift, "vs_kisa"),
      ratio-cell("lsh512", l, xar, "vs_kisa"),
      ratio-cell("lsh512", l, xar, "vs_shimeji"),
    )).flatten(),
    table.hline(),
  ),
  caption: [Speedup per message of shimeji's batches on the M6 over KISA's C code and over shimeji's one-message `digest`, as ratios of cycles. Ratios within 5% of 1 show their 95% interval.],
) <tab:batch>

With `shl` and `sri`, two LSH-512 messages per register run #span(over("lsh512", shift, "vs_kisa")) times as fast as KISA's C but #span(over("lsh512", shift, "vs_shimeji")) times as fast as `digest`. On long messages the batch retires #r1(ipb("m6", "lsh512", big, shift)) instructions per byte against the hybrid code's #r1(ipb("m6", "lsh512", big, "shimeji")), but at #r1(ipc("m6", "lsh512", big, shift)) per cycle instead of #r1(ipc("m6", "lsh512", big, "shimeji")).#assert(ipc("m6", "lsh512", big, shift) < ipc("m6", "lsh512", big, "shimeji")) XAR brings the batch down to #r1(ipb("m6", "lsh512", big, xar)) instructions per byte, and it runs #span(over("lsh512", xar, "vs_kisa")) times as fast as KISA's C and #span(over("lsh512", xar, "vs_shimeji")) times as fast as `digest`.#assert(lengths.all(l => b("lsh512", l, xar, "vs_kisa").ratio > b("lsh512", l, shift, "vs_kisa").ratio))#assert(over("lsh512", xar, "vs_shimeji").all(r => r > 1))#assert(ipb("m6", "lsh512", big, xar) < ipb("m6", "lsh512", big, shift))

Bang et al. measured about 2.0 times the throughput of sequential C for four LSH-256 messages and 0.99 times for two LSH-512 messages, on an Apple M1 @bang2026batched. On the M6, as geometric means over the lengths, shimeji's four-message LSH-256 batch runs #r2(batch-geo("m6", "lsh256", shift, "vs_kisa")) times as fast as KISA's C, and its two-message LSH-512 batch #r2(batch-geo("m6", "lsh512", xar, "vs_kisa")) times with XAR and #r2(batch-geo("m6", "lsh512", shift, "vs_kisa")) times without.
