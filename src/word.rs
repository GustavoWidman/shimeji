pub(crate) trait Word<W>: Copy {
    /// Evidence that the CPU runs the instructions of `Self`'s methods: every
    /// value of `Self` holds one, and only a proof creates the first value.
    type Proof: Copy;
    fn proof(self) -> Self::Proof;
    fn splat(proof: Self::Proof, w: W) -> Self;
    fn add(self, other: Self) -> Self;
    fn xor(self, other: Self) -> Self;
    fn rotl(self, n: u32) -> Self;
    #[inline(always)]
    fn rotl_xor(self, n: u32, c: W) -> Self {
        self.rotl(n).xor(Self::splat(self.proof(), c))
    }
}

#[cfg(all(
    target_arch = "aarch64",
    target_feature = "neon",
    target_endian = "little"
))]
pub(crate) trait Lanes<W, const L: usize>: Word<W> {
    fn to_lanes(self) -> [W; L];
    fn load(proof: Self::Proof, blocks: [&[u8]; L]) -> [Self; 32];
}

macro_rules! scalar {
    ($($w:ty),+) => {$(
        impl Word<$w> for $w {
            type Proof = ();
            #[inline(always)]
            fn proof(self) {}
            #[inline(always)]
            fn splat((): (), w: $w) -> Self {
                w
            }
            #[inline(always)]
            fn add(self, other: Self) -> Self {
                self.wrapping_add(other)
            }
            #[inline(always)]
            fn xor(self, other: Self) -> Self {
                self ^ other
            }
            #[inline(always)]
            fn rotl(self, n: u32) -> Self {
                self.rotate_left(n)
            }
        }
    )+};
}

scalar!(u32, u64);
