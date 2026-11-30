//! `lib.rs` compiles this module only when the `neon` target feature is
//! enabled for the whole build, as it is on every standard aarch64 target.
//! That is what every `unsafe` block below relies on: they call NEON
//! intrinsics, which are unsafe only because they require that feature, and
//! nothing else unless their own comment says so.

use core::arch::aarch64::*;

use crate::word::{Lanes, Word};

#[inline(always)]
pub(crate) fn load16(bytes: &[u8]) -> uint8x16_t {
    let bytes: &[u8; 16] = bytes[..16].try_into().unwrap();
    // SAFETY: `bytes` is 16 readable bytes; `ld1` has no alignment requirement.
    unsafe { vld1q_u8(bytes.as_ptr()) }
}

const fn rotl_bytes(word: usize, bits: u32) -> [u8; 16] {
    let shift = bits as usize / 8;
    let mut index = [0u8; 16];
    let mut i = 0;
    while i < 16 {
        index[i] = (i / word * word + (i % word + word - shift) % word) as u8;
        i += 1;
    }
    index
}

#[inline(always)]
pub(crate) fn tbl(v: uint8x16_t, index: [u8; 16]) -> uint8x16_t {
    // SAFETY: NEON is enabled (module docs).
    unsafe { vqtbl1q_u8(v, load16(&index)) }
}

impl Word<u32> for uint32x4_t {
    type Proof = ();
    #[inline(always)]
    fn proof(self) {}
    #[inline(always)]
    fn splat((): (), w: u32) -> Self {
        // SAFETY: NEON is enabled (module docs).
        unsafe { vdupq_n_u32(w) }
    }
    #[inline(always)]
    fn add(self, other: Self) -> Self {
        // SAFETY: NEON is enabled (module docs).
        unsafe { vaddq_u32(self, other) }
    }
    #[inline(always)]
    fn xor(self, other: Self) -> Self {
        // SAFETY: NEON is enabled (module docs).
        unsafe { veorq_u32(self, other) }
    }
    #[inline(always)]
    fn rotl(self, n: u32) -> Self {
        // SAFETY: NEON is enabled (module docs).
        unsafe {
            macro_rules! shift {
                ($n:literal) => {
                    vsriq_n_u32::<{ 32 - $n }>(vshlq_n_u32::<$n>(self), self)
                };
            }
            let bytes = vreinterpretq_u8_u32(self);
            match n {
                0 => self,
                8 => vreinterpretq_u32_u8(tbl(bytes, const { rotl_bytes(4, 8) })),
                16 => vreinterpretq_u32_u16(vrev32q_u16(vreinterpretq_u16_u32(self))),
                24 => vreinterpretq_u32_u8(tbl(bytes, const { rotl_bytes(4, 24) })),
                1 => shift!(1),
                5 => shift!(5),
                17 => shift!(17),
                29 => shift!(29),
                _ => unreachable!(),
            }
        }
    }
}

impl Lanes<u32, 4> for uint32x4_t {
    #[inline(always)]
    fn to_lanes(self) -> [u32; 4] {
        // SAFETY: NEON is enabled (module docs).
        unsafe {
            [
                vgetq_lane_u32::<0>(self),
                vgetq_lane_u32::<1>(self),
                vgetq_lane_u32::<2>(self),
                vgetq_lane_u32::<3>(self),
            ]
        }
    }
    #[inline(always)]
    fn load((): (), blocks: [&[u8]; 4]) -> [Self; 32] {
        // SAFETY: NEON is enabled (module docs).
        unsafe {
            let mut m = [vdupq_n_u32(0); 32];
            for g in 0..8 {
                let [a, b, c, d] =
                    blocks.map(|block| vreinterpretq_u32_u8(load16(&block[16 * g..])));
                let ab0 = vreinterpretq_u64_u32(vtrn1q_u32(a, b));
                let ab1 = vreinterpretq_u64_u32(vtrn2q_u32(a, b));
                let cd0 = vreinterpretq_u64_u32(vtrn1q_u32(c, d));
                let cd1 = vreinterpretq_u64_u32(vtrn2q_u32(c, d));
                m[4 * g] = vreinterpretq_u32_u64(vtrn1q_u64(ab0, cd0));
                m[4 * g + 1] = vreinterpretq_u32_u64(vtrn1q_u64(ab1, cd1));
                m[4 * g + 2] = vreinterpretq_u32_u64(vtrn2q_u64(ab0, cd0));
                m[4 * g + 3] = vreinterpretq_u32_u64(vtrn2q_u64(ab1, cd1));
            }
            m
        }
    }
}

impl Word<u64> for uint64x2_t {
    type Proof = ();
    #[inline(always)]
    fn proof(self) {}
    #[inline(always)]
    fn splat((): (), w: u64) -> Self {
        // SAFETY: NEON is enabled (module docs).
        unsafe { vdupq_n_u64(w) }
    }
    #[inline(always)]
    fn add(self, other: Self) -> Self {
        // SAFETY: NEON is enabled (module docs).
        unsafe { vaddq_u64(self, other) }
    }
    #[inline(always)]
    fn xor(self, other: Self) -> Self {
        // SAFETY: NEON is enabled (module docs).
        unsafe { veorq_u64(self, other) }
    }
    #[inline(always)]
    fn rotl(self, n: u32) -> Self {
        // SAFETY: NEON is enabled (module docs).
        unsafe {
            macro_rules! shift {
                ($n:literal) => {
                    vsriq_n_u64::<{ 64 - $n }>(vshlq_n_u64::<$n>(self), self)
                };
            }
            macro_rules! bytes {
                ($n:literal) => {
                    vreinterpretq_u64_u8(tbl(
                        vreinterpretq_u8_u64(self),
                        const { rotl_bytes(8, $n) },
                    ))
                };
            }
            match n {
                0 => self,
                32 => vreinterpretq_u64_u32(vrev64q_u32(vreinterpretq_u32_u64(self))),
                8 => bytes!(8),
                16 => bytes!(16),
                24 => bytes!(24),
                40 => bytes!(40),
                48 => bytes!(48),
                56 => bytes!(56),
                3 => shift!(3),
                7 => shift!(7),
                23 => shift!(23),
                59 => shift!(59),
                _ => unreachable!(),
            }
        }
    }
}

impl Lanes<u64, 2> for uint64x2_t {
    #[inline(always)]
    fn to_lanes(self) -> [u64; 2] {
        // SAFETY: NEON is enabled (module docs).
        unsafe { [vgetq_lane_u64::<0>(self), vgetq_lane_u64::<1>(self)] }
    }
    #[inline(always)]
    fn load((): (), blocks: [&[u8]; 2]) -> [Self; 32] {
        // SAFETY: NEON is enabled (module docs).
        unsafe {
            let mut m = [vdupq_n_u64(0); 32];
            for g in 0..16 {
                let [a, b] = blocks.map(|block| vreinterpretq_u64_u8(load16(&block[16 * g..])));
                m[2 * g] = vzip1q_u64(a, b);
                m[2 * g + 1] = vzip2q_u64(a, b);
            }
            m
        }
    }
}

/// Two LSH-512 lanes whose rotations use the ARMv8.2 SHA-3 instruction
/// `xar`, which computes `(a ^ b)` rotated right by an immediate.
///
/// The step's first rotation and its constant fold into one `xar`:
/// `rotl(x, n) ^ c` is `xar(x, rotr(c, n), 64 - n)`, because rotating
/// `x ^ rotr(c, n)` left by `n` gives `rotl(x, n) ^ c`.
///
/// Built only when the `sha3` target feature is enabled for the whole build,
/// which is what the `unsafe` blocks below rely on besides NEON.
#[cfg(target_feature = "sha3")]
#[derive(Clone, Copy)]
pub(crate) struct Xar(uint64x2_t);

#[cfg(target_feature = "sha3")]
impl Word<u64> for Xar {
    type Proof = ();
    #[inline(always)]
    fn proof(self) {}
    #[inline(always)]
    fn splat((): (), w: u64) -> Self {
        Self(Word::splat((), w))
    }
    #[inline(always)]
    fn add(self, other: Self) -> Self {
        Self(self.0.add(other.0))
    }
    #[inline(always)]
    fn xor(self, other: Self) -> Self {
        Self(self.0.xor(other.0))
    }
    #[inline(always)]
    fn rotl(self, n: u32) -> Self {
        self.rotl_xor(n, 0)
    }
    #[inline(always)]
    fn rotl_xor(self, n: u32, c: u64) -> Self {
        // SAFETY: NEON and SHA-3 are enabled (module docs, type docs).
        unsafe {
            let b = vdupq_n_u64(c.rotate_right(n));
            macro_rules! xar {
                ($($n:literal)+) => {
                    match n {
                        0 => Self(veorq_u64(self.0, b)),
                        $($n => Self(vxarq_u64::<{ 64 - $n }>(self.0, b)),)+
                        _ => unreachable!(),
                    }
                };
            }
            xar!(3 7 8 16 23 24 32 40 48 56 59)
        }
    }
}

#[cfg(target_feature = "sha3")]
impl Lanes<u64, 2> for Xar {
    #[inline(always)]
    fn to_lanes(self) -> [u64; 2] {
        self.0.to_lanes()
    }
    #[inline(always)]
    fn load((): (), blocks: [&[u8]; 2]) -> [Self; 32] {
        uint64x2_t::load((), blocks).map(Self)
    }
}

#[cfg(target_feature = "sha3")]
pub(crate) type Lsh512Lanes = Xar;
#[cfg(not(target_feature = "sha3"))]
pub(crate) type Lsh512Lanes = uint64x2_t;
