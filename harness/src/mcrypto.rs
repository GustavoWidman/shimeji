//! mcrypto's LSH, compiled from Mojo by `build.rs` for one target: on x86_64
//! that target has AVX2, and the entries are available only on CPUs with it.
//! `mcrypto-batch` is its LSH-256 of two equal-length messages, which
//! interleaves their compression functions.

use crate::{Call, Family, Implementation};

type Export = unsafe extern "C" fn(*const u8, usize, *mut u8, usize) -> i32;

unsafe extern "C" {
    fn mcrypto_lsh256(msg: *const u8, msglen: usize, out: *mut u8, outlen: usize) -> i32;
    fn mcrypto_lsh512(msg: *const u8, msglen: usize, out: *mut u8, outlen: usize) -> i32;
    fn mcrypto_lsh256_two(msgs: *const u8, msglen: usize, out: *mut u8, outlen: usize) -> i32;
}

fn call(export: Export, message: &[u8], out: &mut [u8]) {
    // SAFETY: mcrypto reads `message.len()` bytes and writes `out.len()`.
    let err = unsafe { export(message.as_ptr(), message.len(), out.as_mut_ptr(), out.len()) };
    assert_eq!(err, 0, "mcrypto has no {}-byte digest", out.len());
}

fn lsh256(message: &[u8], out: &mut [u8]) {
    call(mcrypto_lsh256, message, out)
}

fn lsh512(message: &[u8], out: &mut [u8]) {
    call(mcrypto_lsh512, message, out)
}

/// Two messages of `messages.len() / 2` bytes into two digests of
/// `out.len() / 2` bytes.
fn lsh256_two(messages: &[u8], out: &mut [u8]) {
    let (len, outlen) = (messages.len() / 2, out.len() / 2);
    // SAFETY: mcrypto reads `2 * len` bytes and writes `2 * outlen`.
    let err = unsafe { mcrypto_lsh256_two(messages.as_ptr(), len, out.as_mut_ptr(), outlen) };
    assert_eq!(err, 0, "mcrypto has no {outlen}-byte digest");
}

fn available() -> bool {
    #[cfg(target_arch = "x86_64")]
    return is_x86_feature_detected!("avx2");
    #[cfg(not(target_arch = "x86_64"))]
    return true;
}

pub(crate) const LSH256: Implementation = Implementation {
    name: "mcrypto",
    family: Family::Lsh256,
    digest_lengths: Family::Lsh256.digest_lengths(),
    call: Call::Single {
        hash: lsh256,
        repeat: None,
    },
    available,
};

pub(crate) const LSH512: Implementation = Implementation {
    name: "mcrypto",
    family: Family::Lsh512,
    digest_lengths: Family::Lsh512.digest_lengths(),
    call: Call::Single {
        hash: lsh512,
        repeat: None,
    },
    available,
};

pub(crate) const LSH256_TWO: Implementation = Implementation {
    name: "mcrypto-batch",
    family: Family::Lsh256,
    digest_lengths: Family::Lsh256.digest_lengths(),
    call: Call::Batch {
        lanes: 2,
        hash: lsh256_two,
    },
    available,
};
