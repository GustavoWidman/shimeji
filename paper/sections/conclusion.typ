#import "/lib.typ": *

#let KS = box[K-SPHINCS#super(typographic: false)[+]]

= Conclusion <conclusion>

#let fams = ("lsh256", "lsh512")
#let lang = n.language
#let sv(m, k) = fams.map(f => n.servers.at(m).at(f).geomean.at(k))
#let ag(k) = sv("n1", k)
#let cores = (("m6", "i9").map(m => fams.map(f => (lang.at(m).at(f).rust_vs_c, lang.at(m).at(f).technique))), ("n1", "ampereone", "zen4").map(m => sv(m, "rust_vs_c").zip(sv(m, "technique")))).flatten().chunks(2)
#let rust-c = cores.map(c => c.at(0))
#let technique = cores.map(c => c.at(1))
#assert(cores.all(c => c.at(1) > c.at(0)))
#assert(sv("ampereone", "vs_best").at(0) < 1 and lengths.filter(l => n.servers.ampereone.lsh256.lengths.at(str(l)).vs_best.name == "mcrypto").len() > lengths.len() / 2)
We asked how fast LSH runs in pure Rust, on one message and on several at once, and how much of that speed comes from the technique rather than the language. As geometric means over messages from 16 bytes to 1 MiB, shimeji, which we compared with nine other implementations, hashes one message of LSH-256 and LSH-512 #if r2(geo("m6", "lsh256")) == r2(geo("m6", "lsh512")) [#r2(geo("m6", "lsh256")) times] else [#r2(geo("m6", "lsh256")) and #r2(geo("m6", "lsh512")) times] as fast as the fastest of them on the Apple M6, #r2(ag("vs_best").at(0)) and #r2(ag("vs_best").at(1)) times on an Arm Neoverse N1, and #r2(geo("i9", "lsh256")) and #r2(geo("i9", "lsh512")) times on the P-cores of an Intel Core i9-13900K, where the fastest other code is SIMD code as well. On an AmpereOne, it hashes LSH-512 #r2(sv("ampereone", "vs_best").at(1)) times as fast, but LSH-256 at only #r2(sv("ampereone", "vs_best").at(0)) times the speed of the fastest other code, mostly mcrypto's, and on an AMD EPYC 9124 it matches the fastest SIMD code, at #r2(sv("zen4", "vs_best").at(0)) and #r2(sv("zen4", "vs_best").at(1)) times its speed.

Most of the speedup over KISA's portable C comes from the technique. On these five cores, shimeji's portable Rust runs at #r2(calc.min(..rust-c)) to #r2(calc.max(..rust-c)) times the speed of that C, and its default code #r2(calc.min(..technique)) to #r2(calc.max(..technique)) times as fast as the portable Rust, by more on each core than the portable Rust gains over the C. On ARM, the integer units run the steps while NEON expands the message schedule. On both x86 CPUs, KISA's and Kim et al.’s AVX2 code for LSH-256 runs slower than their SSSE3 code, because permutes across the halves of a register lie on the critical path of every step, and shimeji's lane orders keep them off it.

Hashing several messages at once is faster still. With one message in each SIMD lane, LSH-256 and LSH-512 batches run #r2(batch-geo("m6", "lsh256", "shimeji-batch", "vs_kisa_best")) and #r2(batch-geo("m6", "lsh512", "shimeji-batch-xar", "vs_kisa_best")) times as fast per message as KISA's C on the M6, and #r2(batch-geo("i9", "lsh256", "shimeji-batch", "vs_kisa_best")) and #r2(batch-geo("i9", "lsh512", "shimeji-batch", "vs_kisa_best")) times as fast as KISA's fastest code on the i9. In #KS, the batches sign #r2(calc.min(..ks-sign("m6"))) to #r2(calc.max(..ks-sign("m6"))) times as fast as KISA's C on the M6 and #r2(calc.min(..ks-sign("i9"))) to #r2(calc.max(..ks-sign("i9"))) times as fast as its SIMD code on the i9, and #r2(calc.min(..ks-sign("zen4"))) to #r2(calc.max(..ks-sign("zen4"))) times on the EPYC.
