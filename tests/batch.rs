use shimeji::{
    Lsh256_224, Lsh256_256, Lsh512_224, Lsh512_256, Lsh512_384, Lsh512_512, lsh256, lsh512,
};

mod common;

use common::SplitMix64;

macro_rules! check {
    ($hasher:ty, $batch:ident, $lens:expr, $rng:expr) => {{
        let messages: Vec<Vec<u8>> = $lens.iter().map(|&len| $rng.bytes(len)).collect();
        let batch: [&[u8]; _] = core::array::from_fn(|k| messages[k].as_slice());
        let digests = <$hasher>::$batch(batch);
        for k in 0..batch.len() {
            assert_eq!(
                digests[k],
                <$hasher>::digest(batch[k]),
                "{} lane {k} of lengths {:?}",
                stringify!($hasher),
                $lens
            );
        }
    }};
}

macro_rules! equal_lengths {
    ($($name:ident: $hasher:ty, $batch:ident, $lanes:expr;)+) => {$(
        #[test]
        fn $name() {
            let mut rng = SplitMix64(0x6571_7561_6c00);
            for len in 0..=2048 {
                check!($hasher, $batch, [len; $lanes], rng);
            }
        }
    )+};
}

macro_rules! unequal_lengths {
    ($($name:ident: $hasher:ty, $batch:ident, $lanes:expr;)+) => {$(
        #[test]
        fn $name() {
            let mut rng = SplitMix64(0x756e_6571_7561_6c00);
            for _ in 0..2000 {
                let max = [3, 300, 1100][rng.below(3)];
                let lens: [usize; $lanes] = core::array::from_fn(|_| rng.below(max));
                check!($hasher, $batch, lens, rng);
            }
            for k in 0..$lanes {
                let mut lens = [0; $lanes];
                lens[k] = 1000;
                check!($hasher, $batch, lens, rng);
                lens = [1000; $lanes];
                lens[k] = 0;
                check!($hasher, $batch, lens, rng);
            }
        }
    )+};
}

equal_lengths! {
    equal_lsh256_224: Lsh256_224, digest_batch, lsh256::LANES;
    equal_lsh256_256: Lsh256_256, digest_batch, lsh256::LANES;
    equal_lsh512_224: Lsh512_224, digest_batch, lsh512::LANES;
    equal_lsh512_256: Lsh512_256, digest_batch, lsh512::LANES;
    equal_lsh512_384: Lsh512_384, digest_batch, lsh512::LANES;
    equal_lsh512_512: Lsh512_512, digest_batch, lsh512::LANES;
}

unequal_lengths! {
    unequal_lsh256_224: Lsh256_224, digest_batch, lsh256::LANES;
    unequal_lsh256_256: Lsh256_256, digest_batch, lsh256::LANES;
    unequal_lsh512_224: Lsh512_224, digest_batch, lsh512::LANES;
    unequal_lsh512_256: Lsh512_256, digest_batch, lsh512::LANES;
    unequal_lsh512_384: Lsh512_384, digest_batch, lsh512::LANES;
    unequal_lsh512_512: Lsh512_512, digest_batch, lsh512::LANES;
}

#[cfg(all(
    target_arch = "aarch64",
    target_feature = "neon",
    target_endian = "little"
))]
mod shift {
    use super::*;

    equal_lengths! {
        equal_lsh512_224: Lsh512_224, digest_batch_shift, lsh512::LANES;
        equal_lsh512_256: Lsh512_256, digest_batch_shift, lsh512::LANES;
        equal_lsh512_384: Lsh512_384, digest_batch_shift, lsh512::LANES;
        equal_lsh512_512: Lsh512_512, digest_batch_shift, lsh512::LANES;
    }

    unequal_lengths! {
        unequal_lsh512_224: Lsh512_224, digest_batch_shift, lsh512::LANES;
        unequal_lsh512_256: Lsh512_256, digest_batch_shift, lsh512::LANES;
        unequal_lsh512_384: Lsh512_384, digest_batch_shift, lsh512::LANES;
        unequal_lsh512_512: Lsh512_512, digest_batch_shift, lsh512::LANES;
    }
}
