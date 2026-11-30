#import "/lib.typ": *

#let KS = box[K-SPHINCS#super(typographic: false)[+]]
#let SP = box[SPHINCS#super(typographic: false)[+]]

= Signing with #KS <ksphincs>

#let ks = n.ksphincs.sets
#let sets = ("128f", "128s", "192f", "192s", "256f", "256s")
#let gain(ps, op, inst) = ks.at(ps).at(op).vs_kisa.at(inst).ratio
#let over(op, inst) = sets.map(s => gain(s, op, inst))
#let span(xs) = [#r2(calc.min(..xs)) to #r2(calc.max(..xs))]
#let ms(ps, op, inst) = ks.at(ps).at(op).cells.at(inst).ns / 1e6

Sim et al. define #KS as #SP with LSH-256 in place of its hash function @sim2022kxmss, but leave open how a digest is cut to $n$ bytes, how the message hash reaches its length and how the public seed is absorbed. We follow the SHA-2 instances of #SP @bernstein2019sphincs as round 3.1 of NIST's process specifies them @aumasson2022sphincs, with SHA-256 replaced by LSH-256-256 and SHA-512 by LSH-512-512, digests cut to their first $n$ bytes, and the public seed padded with zeros to one LSH block. The first compression then depends on the seed alone, so each key computes it once and every later hash continues from its CV.

We build it on the #SP reference code @sphincsplus2026. One framework of that code hashes one message per call. Another computes four WOTS#super[+] chains, FORS leaves or tree nodes together, in calls that hash four messages. Three providers supply LSH: KISA's C code and shimeji's `digest`, one message per call, and shimeji's `finalize_batch`, which starts the four messages of a call from the seed's CV in NEON lanes. With SHA-2 in place of LSH, the same frameworks reproduce the official #SP known-answer tests, and with LSH all three providers produce the same keys and signatures, byte for byte.

#figure(
  table(
    columns: (auto, auto, 1fr, 1fr, 1fr, 1fr, 1fr, 1fr),
    align: (left, right, center, center, center, center, center, center),
    stroke: none,
    table.hline(),
    table.header(
      [], [KISA C], table.cell(colspan: 2, align: center)[Key generation], table.cell(colspan: 2, align: center)[Signing], table.cell(colspan: 2, align: center)[Verification],
      [Set], [sign (ms)], [`digest`], [batch], [`digest`], [batch], [`digest`], [batch],
    ),
    table.hline(stroke: 0.5pt),
    ..sets.map(s => (
      [#s], [#r1(ms(s, "sign", "kisa-ref/x1"))],
      ..("keygen", "sign", "verify").map(op => ([#r2(gain(s, op, "shimeji/x1"))], [#r2(gain(s, op, "shimeji-batch/x4"))])).flatten(),
    )).flatten(),
    table.hline(),
  ),
  caption: [#KS on the M6: KISA's C signing time, and the speedup in cycles over KISA's C of shimeji's `digest`, one message per call, and of shimeji's four-message batches, for each operation and #SP parameter set.],
) <tab:ksphincs>

@tab:ksphincs gives the result on the M6. With shimeji's batches, signing is #span(over("sign", "shimeji-batch/x4")) times as fast as with KISA's C, and key generation #span(over("keygen", "shimeji-batch/x4")) times. With `digest`, one message per call, signing is #span(over("sign", "shimeji/x1")) times as fast.#assert(sets.all(s => gain(s, "sign", "shimeji-batch/x4") > gain(s, "sign", "shimeji/x1"))) Verification is #span(over("verify", "shimeji-batch/x4")) times as fast. Bang et al. report 2.5 to 2.6 times faster signing with their four-message NEON core, against sequential C on an Apple M1 @bang2026batched.
