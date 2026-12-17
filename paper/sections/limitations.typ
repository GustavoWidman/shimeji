#import "/lib.typ": *

#let KS = box[K-SPHINCS#super(typographic: false)[+]]

= Limitations <limitations>

#let fams = ("lsh256", "lsh512")
#let i9-best = fams.map(f => lengths.map(l => best("i9", f, l).ratio)).flatten()
#let i9-dip = lengths.filter(l => best("i9", "lsh512", l).ratio < 1)
#let i9-e512 = n.efficiency.i9.lsh512.geomean.vs_best
#assert(i9-e512 < 1)
#let a2 = n.servers.ampereone
#let z4 = n.servers.zen4
#let a2-lose = lengths.filter(l => a2.lsh256.lengths.at(str(l)).vs_best.ratio < 1)
#let z4-best = fams.map(f => lengths.map(l => z4.at(f).lengths.at(str(l)).vs_best.ratio)).flatten()
#assert(a2-lose == lengths.slice(2))
#assert(i9-dip.len() == 1 and best("i9", "lsh512", i9-dip.first()).name == "kisa-avx2" and lengths.all(l => best("i9", "lsh256", l).ratio > 1))
*Hardware and compilers.* We measured five CPUs, from Apple, Arm, Ampere, Intel and AMD. Only the EPYC has AVX-512, and none of the implementations uses it. The Neoverse N1 and the AmpereOne ran in virtual machines, so for them we report cycles and not time. clang compiled all C and C++ code, and another compiler can change these baselines, as Bang et al.’s two baselines show (@ksphincs).

*One message.* On the i9’s P-cores, shimeji's speedup over the fastest other code is at most #r2(calc.max(..i9-best)) at any length, and KISA's AVX2 code hashes LSH-512 faster at #size(i9-dip.first()). On its E-cores, shimeji's LSH-512 runs at only #r2(i9-e512) times the speed of the fastest other code, since `digest` uses AVX2 on both kinds of core. On the AmpereOne, mcrypto's LSH-256 is faster than shimeji's from #size(a2-lose.first()) on, and on the EPYC shimeji's speedup over the fastest other code is at most #r2(calc.max(..z4-best)).

*Batches.* The batch speedups are for messages of equal length. When the lengths differ, the longer messages finish one at a time. XAR needs the SHA-3 extension at compile time, which Rust's Linux target for ARM does not enable by default, and without it the LSH-512 batch is no faster than `digest` on the M6’s Super cores and slower on the N1.

*#KS.* Our instance fixes details that Sim et al. leave open, so other instances do not verify its signatures, and we timed it only on the M6, the i9’s P-cores and the EPYC.
