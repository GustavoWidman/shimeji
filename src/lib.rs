//! LSH-256 and LSH-512, the hash functions of the Korean standard KS X 3262.
//!
//! ```
//! let digest = shimeji::Lsh256_256::digest(b"abc");
//! assert_eq!(digest.len(), 32);
//! ```
//!
//! `digest_batch` hashes several independent messages at once, one per lane
//! of a SIMD register: [`lsh256::LANES`] for LSH-256 and [`lsh512::LANES`]
//! for LSH-512, 4 and 2 in a NEON register on aarch64, 8 and 4 in an AVX2
//! register on x86-64. x86-64 CPUs without AVX2, and other targets, hash
//! them one by one.
//!
//! ```
//! use shimeji::{Lsh256_256, lsh256};
//!
//! let names = [b"one".as_slice(), b"two", b"three", b"four"];
//! let messages: [&[u8]; lsh256::LANES] = core::array::from_fn(|k| names[k % 4]);
//! let digests = Lsh256_256::digest_batch(messages);
//! assert_eq!(digests[2], Lsh256_256::digest(b"three"));
//! ```
#![no_std]
#![allow(non_camel_case_types)]

mod lsh;
pub mod lsh256;
pub mod lsh512;
#[cfg(all(
    target_arch = "aarch64",
    target_feature = "neon",
    target_endian = "little"
))]
mod neon;
mod word;
#[cfg(target_arch = "x86_64")]
mod x86;

pub use lsh256::Lsh256;
pub use lsh512::Lsh512;

/// LSH-256-224.
pub type Lsh256_224 = Lsh256<28>;
/// LSH-256-256.
pub type Lsh256_256 = Lsh256<32>;
/// LSH-512-224.
pub type Lsh512_224 = Lsh512<28>;
/// LSH-512-256.
pub type Lsh512_256 = Lsh512<32>;
/// LSH-512-384.
pub type Lsh512_384 = Lsh512<48>;
/// LSH-512-512.
pub type Lsh512_512 = Lsh512<64>;
