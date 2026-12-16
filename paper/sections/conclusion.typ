#import "/lib.typ": *

#let KS = box[K-SPHINCS#super(typographic: false)[+]]

= Conclusion <conclusion>

#let fams = ("lsh256", "lsh512")
#let lang = n.language
#let a1 = n.servers.n1
#let ag(k) = fams.map(f => a1.at(f).geomean.at(k))
#let rust-c = (("m6", "i9").map(m => fams.map(f => lang.at(m).at(f).rust_vs_c)), ag("rust_vs_c")).flatten()
#let technique = (("m6", "i9").map(m => fams.map(f => lang.at(m).at(f).technique)), ag("technique")).flatten()
#assert(calc.min(..technique) > calc.max(..rust-c))
We asked how fast LSH runs in pure Rust, on one message and on several at once, and how much of that speed comes from the technique rather than the language. As geometric means over messages from 16 bytes to 1 MiB, shimeji, which we compared with nine other implementations, hashes one message of LSH-256 and LSH-512 #if r2(geo("m6", "lsh256")) == r2(geo("m6", "lsh512")) [#r2(geo("m6", "lsh256")) times] else [#r2(geo("m6", "lsh256")) and #r2(geo("m6", "lsh512")) times] as fast as the fastest of them on the Apple M6, #r2(ag("vs_best").at(0)) and #r2(ag("vs_best").at(1)) times on an Arm Neoverse N1, and #r2(geo("i9", "lsh256")) and #r2(geo("i9", "lsh512")) times on the P-cores of an Intel Core i9-13900K, where the fastest other code is SIMD code as well.

Most of the speedup over KISA's portable C comes from the technique. On these three cores, shimeji's portable Rust runs at #r2(calc.min(..rust-c)) to #r2(calc.max(..rust-c)) times the speed of that C, and its default code #r2(calc.min(..technique)) to #r2(calc.max(..technique)) times as fast as the portable Rust. On ARM, the integer units run the steps while NEON expands the message schedule. On x86, KISA's and Kim et al.’s AVX2 code for LSH-256 runs slower than their SSSE3 code, because permutes across the halves of a register lie on the critical path of every step, and shimeji's lane orders keep them off it.

Hashing several messages at once is faster still. With one message in each SIMD lane, LSH-256 and LSH-512 batches run #r2(batch-geo("m6", "lsh256", "shimeji-batch", "vs_kisa_best")) and #r2(batch-geo("m6", "lsh512", "shimeji-batch-xar", "vs_kisa_best")) times as fast per message as KISA's C on the M6, and #r2(batch-geo("i9", "lsh256", "shimeji-batch", "vs_kisa_best")) and #r2(batch-geo("i9", "lsh512", "shimeji-batch", "vs_kisa_best")) times as fast as KISA's fastest code on the i9. In #KS, the batches sign #r2(calc.min(..ks-sign("m6"))) to #r2(calc.max(..ks-sign("m6"))) times as fast as KISA's C on the M6 and #r2(calc.min(..ks-sign("i9"))) to #r2(calc.max(..ks-sign("i9"))) times as fast as its SIMD code on the i9.
