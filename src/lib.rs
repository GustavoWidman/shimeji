//! LSH-256 and LSH-512, the cryptographic hash functions of the Korean
//! standard KS X 3262, in pure Rust: `no_std`, no dependencies, and SIMD code
//! for ARM and x86-64.
//!
//! This is not locality-sensitive hashing, which has the same abbreviation.
//!
//! # One message
//!
//! ```
//! use shimeji::Lsh256_256;
//!
//! let digest: [u8; 32] = Lsh256_256::digest(b"abc");
//!
//! // The same message, arriving in parts.
//! let mut hasher = Lsh256_256::new();
//! hasher.update(b"a");
//! hasher.update(b"bc");
//! assert_eq!(hasher.finalize(), digest);
//! ```
//!
//! The six types are named after the function and the length of the digest in
//! bits, from [`Lsh256_224`] to [`Lsh512_512`]. They all give different
//! digests of the same message, also where the lengths are equal. One message
//! at a time, LSH-256 is the faster function up to 64 bytes and LSH-512 from
//! 256 bytes up.
//!
//! # Several messages at once
//!
//! `digest_batch` hashes [`lsh256::LANES`] or [`lsh512::LANES`] independent
//! messages, one per lane of a SIMD register: 4 and 2 on aarch64, 8 and 4 on
//! x86-64 CPUs with AVX2. Other CPUs hash them one by one, with the same
//! result. It pays off most when the messages have the same length.
//!
//! ```
//! use shimeji::{Lsh256_256, lsh256};
//!
//! let names = [b"one".as_slice(), b"two", b"three", b"four"];
//! let messages: [&[u8]; lsh256::LANES] = core::array::from_fn(|k| names[k % 4]);
//! let digests = Lsh256_256::digest_batch(messages);
//! assert_eq!(digests[2], Lsh256_256::digest(b"three"));
//! ```
//!
//! When the messages share a prefix, such as a key, `finalize_batch`
//! ([LSH-256](Lsh256::finalize_batch), [LSH-512](Lsh512::finalize_batch))
//! finishes several of them from one hasher that has absorbed it.
//!
//! # Which code runs
//!
//! On x86-64, the first hash asks the CPU which features it has, and the crate
//! runs its AVX2, SSSE3 or portable code. On aarch64, the choice is made when
//! the crate is compiled: every such CPU has NEON, and LSH-512 batches are
//! faster in builds with the `sha3` target feature, which Rust enables by
//! default on macOS and not on Linux.
//!
//! The [readme](https://github.com/GustavoWidman/shimeji#how-fast) compares
//! its speed with other implementations.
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

/// Runs the readme's examples with the documentation's.
#[cfg(doctest)]
#[doc = include_str!("../readme.md")]
struct Readme;
