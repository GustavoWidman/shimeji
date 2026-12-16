#import "/lib.typ": *

#let KS = box[K-SPHINCS#super(typographic: false)[+]]

= Conclusion <conclusion>

#let fams = ("lsh256", "lsh512")
#let lang = n.language
#let eff(fam, k) = n.efficiency.m6.at(fam).geomean.at(k)
#let i9-e512 = n.efficiency.i9.lsh512.geomean.vs_best
#assert(i9-e512 < 1)
#assert(eff("lsh256", "vs_kisa") > geo("m6", "lsh256") and eff("lsh512", "vs_kisa") > geo("m6", "lsh512"))
We presented shimeji, an implementation of LSH-256 and LSH-512 in pure Rust, and compared it with nine other implementations on an Apple M6 and an Intel Core i9-13900K. On the M6, shimeji runs the steps on the integer units while NEON expands the message schedule. As geometric means over messages from 16 bytes to 1 MiB, it hashes one message of LSH-256 and LSH-512 #if r2(geo("m6", "lsh256")) == r2(geo("m6", "lsh512")) [#r2(geo("m6", "lsh256")) times] else [#r2(geo("m6", "lsh256")) and #r2(geo("m6", "lsh512")) times] as fast as KISA's C, the fastest other code there, and #r2(eff("lsh256", "vs_kisa")) and #r2(eff("lsh512", "vs_kisa")) times as fast on the Efficiency cores. On the i9’s P-cores, where the fastest other code is SIMD code as well, the geometric means are #r2(geo("i9", "lsh256")) and #r2(geo("i9", "lsh512")). There, KISA's and Kim et al.’s AVX2 code for LSH-256 runs slower than their SSSE3 code, because permutes across the halves of a register lie on the critical path of every step. shimeji's lane orders keep them off it.

#let portable = ("m6", "i9").map(m => fams.map(f => lang.at(m).at(f).rust_vs_c)).flatten()
With the same technique, shimeji's portable Rust runs at #r2(calc.min(..portable)) to #r2(calc.max(..portable)) times the speed of KISA's portable C. Hashing several messages at once is faster still. With one message in each SIMD lane, LSH-256 and LSH-512 batches run #r2(batch-geo("m6", "lsh256", "shimeji-batch", "vs_kisa_best")) and #r2(batch-geo("m6", "lsh512", "shimeji-batch-xar", "vs_kisa_best")) times as fast per message as KISA's C on the M6, and #r2(batch-geo("i9", "lsh256", "shimeji-batch", "vs_kisa_best")) and #r2(batch-geo("i9", "lsh512", "shimeji-batch", "vs_kisa_best")) times as fast as KISA's fastest code on the i9. In #KS, the batches sign #r2(calc.min(..ks-sign("m6"))) to #r2(calc.max(..ks-sign("m6"))) times as fast as KISA's C on the M6 and #r2(calc.min(..ks-sign("i9"))) to #r2(calc.max(..ks-sign("i9"))) times as fast as its SIMD code on the i9.

#let i9-best = fams.map(f => lengths.map(l => best("i9", f, l).ratio)).flatten()
#let i9-dip = lengths.filter(l => best("i9", "lsh512", l).ratio < 1)
#assert(i9-dip.len() == 1 and best("i9", "lsh512", i9-dip.first()).name == "kisa-avx2" and lengths.all(l => best("i9", "lsh256", l).ratio > 1))
*Limitations.* We measured two ARM CPUs and one x86 CPU, and the Neoverse N1 in a virtual machine. On the i9’s P-cores, shimeji's one-message speedup over the fastest other code is at most #r2(calc.max(..i9-best)), and KISA's AVX2 code hashes LSH-512 faster at #size(i9-dip.first()). On its E-cores, shimeji's LSH-512 runs at only #r2(i9-e512) times the speed of the fastest other code, since `digest` uses AVX2 on both kinds of core. The batch speedups are for messages of equal length; when the lengths differ, the longer messages finish one at a time. XAR needs the SHA-3 extension at compile time, which Rust's Linux target for ARM does not enable by default. Our #KS instance fixes details that Sim et al. leave open, so other instances do not verify its signatures.
