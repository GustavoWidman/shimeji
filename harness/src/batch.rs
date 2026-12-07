use shimeji::{Lsh256_224, Lsh256_256, Lsh512_224, Lsh512_256, Lsh512_384, Lsh512_512};
use shimeji::{lsh256, lsh512};

use crate::{Call, Family, Implementation};

pub(crate) const LSH256: Implementation = Implementation {
    name: "shimeji-batch",
    family: Family::Lsh256,
    digest_lengths: Family::Lsh256.digest_lengths(),
    call: Call::Batch {
        lanes: lsh256::LANES,
        hash: lsh256,
    },
    available: runs_in_simd,
};

#[cfg(target_arch = "x86_64")]
pub(crate) const LSH512: Implementation = Implementation {
    name: "shimeji-batch",
    family: Family::Lsh512,
    digest_lengths: Family::Lsh512.digest_lengths(),
    call: Call::Batch {
        lanes: lsh512::LANES,
        hash: lsh512,
    },
    available: runs_in_simd,
};

#[cfg(target_arch = "aarch64")]
pub(crate) const LSH512_SHIFT: Implementation = Implementation {
    name: "shimeji-batch",
    family: Family::Lsh512,
    digest_lengths: Family::Lsh512.digest_lengths(),
    call: Call::Batch {
        lanes: lsh512::LANES,
        hash: lsh512_shift,
    },
    available: runs_in_simd,
};

#[cfg(target_feature = "sha3")]
pub(crate) const LSH512_XAR: Implementation = Implementation {
    name: "shimeji-batch-xar",
    family: Family::Lsh512,
    digest_lengths: Family::Lsh512.digest_lengths(),
    call: Call::Batch {
        lanes: lsh512::LANES,
        hash: lsh512_xar,
    },
    available: runs_in_simd,
};

#[cfg(target_arch = "aarch64")]
fn runs_in_simd() -> bool {
    true
}

/// `digest_batch` hashes in AVX2 lanes when the CPU has AVX2, and one message
/// at a time otherwise.
#[cfg(target_arch = "x86_64")]
fn runs_in_simd() -> bool {
    is_x86_feature_detected!("avx2")
}

fn split<const L: usize>(messages: &[u8]) -> [&[u8]; L] {
    let len = messages.len() / L;
    core::array::from_fn(|k| &messages[k * len..(k + 1) * len])
}

fn lsh256(messages: &[u8], out: &mut [u8]) {
    let messages = split(messages);
    match out.len() / lsh256::LANES {
        28 => out.copy_from_slice(Lsh256_224::digest_batch(messages).as_flattened()),
        32 => out.copy_from_slice(Lsh256_256::digest_batch(messages).as_flattened()),
        len => panic!("LSH-256 has no {len}-byte digest"),
    }
}

macro_rules! lsh512 {
    ($name:ident, $method:ident) => {
        fn $name(messages: &[u8], out: &mut [u8]) {
            let messages = split(messages);
            match out.len() / lsh512::LANES {
                28 => out.copy_from_slice(Lsh512_224::$method(messages).as_flattened()),
                32 => out.copy_from_slice(Lsh512_256::$method(messages).as_flattened()),
                48 => out.copy_from_slice(Lsh512_384::$method(messages).as_flattened()),
                64 => out.copy_from_slice(Lsh512_512::$method(messages).as_flattened()),
                len => panic!("LSH-512 has no {len}-byte digest"),
            }
        }
    };
}

#[cfg(target_arch = "aarch64")]
lsh512!(lsh512_shift, digest_batch_shift);
#[cfg(target_arch = "x86_64")]
lsh512!(lsh512, digest_batch);
#[cfg(target_feature = "sha3")]
lsh512!(lsh512_xar, digest_batch);
