#import "/lib.typ": *

#let KS = box[K-SPHINCS#super(typographic: false)[+]]
#let SP = box[SPHINCS#super(typographic: false)[+]]

= Signing with #KS <ksphincs>

#let sets = ("128f", "128s", "192f", "192s", "256f", "256s")
#let ops = ("keygen", "sign", "verify")
// Speedup over KISA's fastest instance, in any framework and with any KISA
// provider, in the machine's metric.
#let gain(m, ps, op, inst) = n.ksphincs.at(m).sets.at(ps).at(op).vs_kisa_best.at(inst).ratio
#let fastest(m, ps, op, inst) = n.ksphincs.at(m).sets.at(ps).at(op).vs_kisa_best.at(inst).name
#let over(m, op, inst) = sets.map(s => gain(m, s, op, inst))
#let span(xs) = [#r2(calc.min(..xs)) to #r2(calc.max(..xs))]
#let ms(m, ps, op, inst) = n.ksphincs.at(m).sets.at(ps).at(op).cells.at(inst).ns / 1e6
// The one-message instance of each provider runs in x1.
#let one = "shimeji/x1"

Sim et al. define #KS as #SP with LSH-256 in place of its hash function @sim2022kxmss, but leave open how a digest is cut to $n$ bytes, how the message hash reaches its length and how the public seed is absorbed. We follow the SHA-2 instances of #SP @bernstein2019sphincs in round 3.1 of NIST's process @aumasson2022sphincs, with LSH-256-256 in place of SHA-256 and LSH-512-512 in place of SHA-512, digests cut to their first $n$ bytes, and the public seed padded with zeros to one LSH block. The first compression then depends on the seed alone, so each key computes it once and every later hash continues from its CV. Bang et al. chose otherwise: the 32-byte addresses of the SHAKE instance, LSH-256 for every function but the message hash, and one LSH-512 digest as the message hash @bang2026batched. The two instances give different keys and signatures from the same seeds, and no published test vectors fix one, so neither interoperates with the other.

We build it on the #SP reference code @sphincsplus2026, whose frameworks hash one, four or eight messages per call and so compute that many WOTS#super[+] chains, FORS leaves or tree nodes together. KISA's C code, KISA's SIMD code on the i9, which is SSSE3 code for LSH-256 and AVX2 code for LSH-512, and shimeji's `digest` hash one message per call. shimeji's `finalize_batch` hashes the messages of a call in SIMD lanes and starts each from the seed's CV. With SHA-2, the same frameworks reproduce the official #SP known-answer tests, and with LSH every provider produces the same keys and signatures, byte for byte.

#let kisa-fastest(m) = sets.map(s => ops.map(op => fastest(m, s, op, ks-batch.at(m)))).flatten().dedup()
#assert(kisa-fastest("m6").all(k => k.starts-with("kisa-ref/")))
#assert(kisa-fastest("i9").all(k => k.starts-with("kisa-simd/")))
We compare shimeji's batches, four messages per call on the M6 and eight on the i9, with the fastest KISA instance of each parameter set and operation, in any framework. That instance runs KISA's C code on the M6 and its SIMD code on the i9. Over the six parameter sets, signing with the batches is #span(over("m6", "sign", ks-batch.m6)) times as fast on the M6 and #span(over("i9", "sign", ks-batch.i9)) times as fast on the i9, key generation #span(over("m6", "keygen", ks-batch.m6)) and #span(over("i9", "keygen", ks-batch.i9)) times, and verification #span(over("m6", "verify", ks-batch.m6)) and #span(over("i9", "verify", ks-batch.i9)) times. With `digest`, one message per call, signing is #span(over("m6", "sign", one)) times as fast on the M6, but runs at #span(over("i9", "sign", one)) times the speed of KISA's SIMD code on the i9.#assert(over("m6", "sign", one).all(r => r > 1))#assert(over("i9", "sign", one).all(r => r < 1))#assert(("m6", "i9").all(m => sets.all(s => gain(m, s, "sign", ks-batch.at(m)) > gain(m, s, "sign", one))))
#let kisa-sign(m) = sets.map(s => ms(m, s, "sign", fastest(m, s, "sign", ks-batch.at(m))))
KISA's fastest code signs in #r1(calc.min(..kisa-sign("m6"))) to #r1(calc.max(..kisa-sign("m6"))) ms on the M6 and #r1(calc.min(..kisa-sign("i9"))) to #r1(calc.max(..kisa-sign("i9"))) ms on the i9. Bang et al. report signing 2.5 to 2.6 times as fast with their four-message NEON core on an Apple M1 @bang2026batched, but with their own instance and another baseline: KISA's C compiled by GCC 11.4 in a Linux virtual machine, timed by the wall clock. Against C compiled by clang, the compiler of our baseline, their core gives about 2.0 times the throughput of sequential C on four LSH-256 messages, and 2.6 times against GCC's code. shimeji's four-message batch runs #r2(batch-geo("m6", "lsh256", "shimeji-batch", "vs_kisa_best")) times as fast as KISA's C compiled by clang. Most of the distance between their 2.5 and our #r2(calc.min(..over("m6", "sign", ks-batch.m6))) thus lies in the baseline's compiler. We found no public copy of their code, so we could not run it on the M6.
