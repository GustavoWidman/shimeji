#import "/lib.typ": *

= Introduction

LSH-256 and LSH-512 are the hash functions defined in the Korean standard KS X 3262 @kim2014lsh. In Korean cryptographic designs they take the place that SHA-2 usually has elsewhere, for example in PBKDF2 @choi2021pbkdf2 and in the hash-based signature schemes K-XMSS, #box[K-SPHINCS#super(typographic: false)[+]] @sim2022kxmss and K-LMS @kang2026klms. A hash-based signature calls its hash function thousands of times to produce a single signature, and most of these calls are on short inputs. Because of this, the speed of the signature scheme depends mostly on how fast LSH can hash short messages, and on how many of them it can hash at the same time.

Today there are optimized implementations of LSH in three languages. KISA, the Korea Internet & Security Agency, distributes one in C @kisa2026lsh, the Crypto++ library has one in C++ @dai2026cryptopp, and the go-krypto library has one in Go @ryuanerin2026gokrypto. All three have hand-written SIMD (Single Instruction, Multiple Data) code for x86, and the C and Go versions also have SIMD code for ARM. In Rust, LSH has only portable implementations, among them the allcrypt crate @allcrypt2026 and the lsh256 crate @lsh256rs2026.

In this paper we present shimeji, an implementation of LSH-256 and LSH-512 written entirely in Rust, and we compare it with these implementations on an Apple M6 and on an Intel Core i9-13900K. shimeji has two code paths. The first one, the single-message path, hashes one message at a time, which is what every existing implementation does. The second one, the batched path, hashes several independent messages at the same time by putting one message in each SIMD lane. With 32-bit words (LSH-256), a 128-bit NEON register has room for four messages, and with 64-bit words (LSH-512) it has room for two; a 256-bit AVX2 register fits eight and four, respectively.

The idea of batching messages across lanes is not ours. Gueron and Krasnov used it for SHA-1 and SHA-2 in 2012 @gueron2012simultaneous, and it has already been applied to LSH-256 on NEON @bang2026batched and on AVX-512 @lee2026avx512, as we describe in @related. Our contributions are:
- LSH-256 and LSH-512 in pure Rust, single-message and batched, checked against KISA's code and Crypto++'s test vectors;
- a single-message path for ARM that runs the steps on the integer units while NEON expands the message @becker2022hybrid;
- batched LSH-256 and LSH-512 for AVX2, to our knowledge the first batched LSH on AVX2 and the first batched LSH-512 on x86;
- a two-message LSH-512 batch for NEON, faster than sequential C, using XAR, which XORs and rotates in one step;
- a comparison of LSH implementations in C, C++, Go and Rust in cycles and instructions per byte.
