#import "/lib.typ": *

#let KS = box[K-SPHINCS#super(typographic: false)[+]]

= Limitations <limitations>

#let fams = ("lsh256", "lsh512")
#let i9-best = fams.map(f => lengths.map(l => best("i9", f, l).ratio)).flatten()
#let i9-dip = lengths.filter(l => best("i9", "lsh512", l).ratio < 1)
#let i9-e512 = n.efficiency.i9.lsh512.geomean.vs_best
#assert(i9-e512 < 1)
#assert(i9-dip.len() == 1 and best("i9", "lsh512", i9-dip.first()).name == "kisa-avx2" and lengths.all(l => best("i9", "lsh256", l).ratio > 1))
*Hardware and compilers.* We measured three CPUs, one each from Apple, Arm and Intel, and none with AVX-512. The Neoverse N1 ran in a virtual machine, so for it we report cycles and not time. clang compiled all C and C++ code, and another compiler can change these baselines, as Bang et al.’s two baselines show (@ksphincs).

*One message.* On the i9’s P-cores, shimeji's speedup over the fastest other code is at most #r2(calc.max(..i9-best)) at any length, and KISA's AVX2 code hashes LSH-512 faster at #size(i9-dip.first()). On its E-cores, shimeji's LSH-512 runs at only #r2(i9-e512) times the speed of the fastest other code, since `digest` uses AVX2 on both kinds of core.

*Batches.* The batch speedups are for messages of equal length. When the lengths differ, the longer messages finish one at a time. XAR needs the SHA-3 extension at compile time, which Rust's Linux target for ARM does not enable by default, and without it the LSH-512 batch is no faster than `digest` on the M6’s Super cores and slower on the N1.

*#KS.* Our instance fixes details that Sim et al. leave open, so other instances do not verify its signatures, and we timed it only on the M6 and on the i9’s P-cores.
