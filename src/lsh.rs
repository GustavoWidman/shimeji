macro_rules! lsh {
    (
        $(#[$doc:meta])*
        hasher: $hasher:ident,
        word: $w:ty,
        steps: $steps:literal,
        pairs: [$($pair:literal)+],
        rotations: { even: ($alpha_e:literal, $beta_e:literal), odd: ($alpha_o:literal, $beta_o:literal) },
        gamma: $gamma:expr,
        sc0: $sc0:expr,
        ivs: { $($n:literal => $iv:expr),+ $(,)? },
        batch: { neon: ($neon_lanes:literal, $neon:ty), x86: ($x86_lanes:literal, $x86:ty) },
        neon_message: $neon_message:ty,
    ) => {
        use crate::word::Word;

        const WORD: usize = core::mem::size_of::<$w>();

        /// Bytes in one message block (32 words).
        pub const BLOCK: usize = 32 * WORD;

        /// Messages hashed together by `digest_batch`, one per lane of a
        /// NEON register on aarch64 and of an AVX2 register on x86-64.
        pub const LANES: usize = if cfg!(target_arch = "x86_64") { $x86_lanes } else { $neon_lanes };

        const STEPS: usize = $steps;
        const GAMMA: [u32; 8] = $gamma;
        const ALPHA: [u32; 2] = [$alpha_e, $alpha_o];
        const BETA: [u32; 2] = [$beta_e, $beta_o];
        const TAU: [usize; 8] = [3, 2, 0, 1, 7, 4, 5, 6];
        const SIGMA: [usize; 16] = [6, 4, 5, 7, 12, 15, 14, 13, 2, 0, 1, 3, 8, 11, 10, 9];

        const SC: [[$w; 8]; STEPS] = {
            let mut sc: [[$w; 8]; STEPS] = [[0; 8]; STEPS];
            sc[0] = $sc0;
            let mut j = 1;
            while j < STEPS {
                let mut l = 0;
                while l < 8 {
                    sc[j][l] = sc[j - 1][l].wrapping_add(sc[j - 1][l].rotate_left(8));
                    l += 1;
                }
                j += 1;
            }
            sc
        };

        /// The step constants for the portable code. On aarch64, LSH-512's
        /// go behind a pointer the optimizer cannot see through: with the
        /// values in sight, LLVM builds each 64-bit constant from a `mov`
        /// and three `movk`, while from memory one `ldp` loads two of them.
        /// LSH-256's 32-bit constants take two instructions each, and
        /// x86-64 loads any constant with one, so both stay immediates.
        #[inline(always)]
        fn sc() -> &'static [[$w; 8]; STEPS] {
            if cfg!(target_arch = "aarch64") && WORD == 8 {
                core::hint::black_box(&SC)
            } else {
                &SC
            }
        }

        #[inline(always)]
        fn step<V: Word<$w>>(mut s: [V; 16], m: &[V; 16], sc: &[$w; 8], alpha: u32, beta: u32) -> [V; 16] {
            for k in 0..16 {
                s[k] = s[k].xor(m[k]);
            }
            for k in 0..8 {
                let mut x = s[k];
                let mut y = s[k + 8];
                x = x.add(y).rotl_xor(alpha, sc[k]);
                y = y.add(x).rotl(beta);
                x = x.add(y);
                y = y.rotl(GAMMA[k]);
                s[k] = x;
                s[k + 8] = y;
            }
            core::array::from_fn(|k| s[SIGMA[k]])
        }

        pub(crate) trait SubMessage<V>: Copy {
            fn expand(older: Self, newer: &Self) -> Self;
            fn words(&self) -> [V; 16];
        }

        impl<V: Word<$w>> SubMessage<V> for [V; 16] {
            #[inline(always)]
            fn expand(older: Self, newer: &Self) -> Self {
                core::array::from_fn(|k| newer[k].add(older[TAU[k % 8] + k / 8 * 8]))
            }
            #[inline(always)]
            fn words(&self) -> [V; 16] {
                *self
            }
        }

        #[cfg(any(feature = "kernels", not(all(target_arch = "aarch64", target_feature = "neon", target_endian = "little"))))]
        #[inline(always)]
        fn load(block: &[u8]) -> [$w; 32] {
            core::array::from_fn(|k| {
                <$w>::from_le_bytes(block[WORD * k..WORD * (k + 1)].try_into().unwrap())
            })
        }

        #[inline(always)]
        fn halves<V: Copy>(block: [V; 32]) -> [[V; 16]; 2] {
            [core::array::from_fn(|k| block[k]), core::array::from_fn(|k| block[16 + k])]
        }

        #[inline(always)]
        fn compress<V: Word<$w>, M: SubMessage<V>>(cv: &mut [V; 16], [mut even, mut odd]: [M; 2], sc: &[[$w; 8]; STEPS]) {
            let mut s = *cv;
            s = step(s, &even.words(), &sc[0], ALPHA[0], BETA[0]);
            s = step(s, &odd.words(), &sc[1], ALPHA[1], BETA[1]);
            $(
                even = M::expand(even, &odd);
                s = step(s, &even.words(), &sc[2 * $pair], ALPHA[0], BETA[0]);
                odd = M::expand(odd, &even);
                s = step(s, &odd.words(), &sc[2 * $pair + 1], ALPHA[1], BETA[1]);
            )+
            let last = M::expand(even, &odd).words();
            for k in 0..16 {
                cv[k] = s[k].xor(last[k]);
            }
        }

        type Blocks = fn(&mut [$w; 16], &[u8]);

        #[cfg(any(feature = "kernels", not(all(target_arch = "aarch64", target_feature = "neon", target_endian = "little"))))]
        fn portable(cv: &mut [$w; 16], blocks: &[u8]) {
            for block in blocks.chunks_exact(BLOCK) {
                compress(cv, halves(load(block)), sc());
            }
        }

        #[cfg(all(target_arch = "aarch64", target_feature = "neon", target_endian = "little"))]
        fn neon_schedule(cv: &mut [$w; 16], blocks: &[u8]) {
            for block in blocks.chunks_exact(BLOCK) {
                compress(cv, <$neon_message>::load(block), sc());
            }
        }

        #[cfg(all(target_arch = "aarch64", target_feature = "neon", target_endian = "little"))]
        #[inline]
        fn fastest() -> Blocks {
            neon_schedule
        }

        #[cfg(target_arch = "x86_64")]
        #[inline]
        fn fastest() -> Blocks {
            x86::fastest().unwrap_or(portable)
        }

        #[cfg(not(any(target_arch = "x86_64", all(target_arch = "aarch64", target_feature = "neon", target_endian = "little"))))]
        #[inline]
        fn fastest() -> Blocks {
            portable
        }

        /// LSH appends a single `0x80` byte and zeros, with no length field,
        /// and always ends with this padded block.
        fn finish<const N: usize>(mut cv: [$w; 16], rest: &[u8], blocks: Blocks) -> [u8; N] {
            let mut last = [0u8; BLOCK];
            last[..rest.len()].copy_from_slice(rest);
            last[rest.len()] = 0x80;
            blocks(&mut cv, &last);
            output(&cv)
        }

        fn output<const N: usize>(cv: &[$w; 16]) -> [u8; N] {
            let mut h = [0u8; 8 * WORD];
            for k in 0..8 {
                h[WORD * k..WORD * (k + 1)].copy_from_slice(&(cv[k] ^ cv[k + 8]).to_le_bytes());
            }
            h[..N].try_into().unwrap()
        }

        $(#[$doc])*
        #[derive(Clone)]
        pub struct $hasher<const N: usize> {
            cv: [$w; 16],
            buf: [u8; BLOCK],
            len: usize,
        }

        impl<const N: usize> $hasher<N> {
            const IV: [$w; 16] = match N {
                $($n => $iv,)+
                _ => panic!("unsupported digest length"),
            };

            /// Starts a new hash.
            pub const fn new() -> Self {
                Self { cv: Self::IV, buf: [0; BLOCK], len: 0 }
            }

            /// Absorbs `data`.
            pub fn update(&mut self, mut data: &[u8]) {
                if self.len > 0 {
                    let take = (BLOCK - self.len).min(data.len());
                    self.buf[self.len..self.len + take].copy_from_slice(&data[..take]);
                    self.len += take;
                    data = &data[take..];
                    if self.len < BLOCK {
                        return;
                    }
                    fastest()(&mut self.cv, &self.buf);
                    self.len = 0;
                }
                let whole = data.len() / BLOCK * BLOCK;
                if whole > 0 {
                    fastest()(&mut self.cv, &data[..whole]);
                }
                let rest = &data[whole..];
                self.buf[..rest.len()].copy_from_slice(rest);
                self.len = rest.len();
            }

            /// Pads the last block, absorbs it and returns the digest.
            pub fn finalize(self) -> [u8; N] {
                finish(self.cv, &self.buf[..self.len], fastest())
            }

            /// Hashes `data` in one call.
            pub fn digest(data: &[u8]) -> [u8; N] {
                Self::digest_with(data, fastest())
            }

            #[cfg(feature = "kernels")]
            #[doc(hidden)]
            pub fn digest_portable(data: &[u8]) -> [u8; N] {
                Self::digest_with(data, portable)
            }

            fn digest_with(data: &[u8], blocks: Blocks) -> [u8; N] {
                Self::continue_with(Self::IV, data, blocks)
            }

            fn continue_with(mut cv: [$w; 16], data: &[u8], blocks: Blocks) -> [u8; N] {
                let whole = data.len() / BLOCK * BLOCK;
                if whole > 0 {
                    blocks(&mut cv, &data[..whole]);
                }
                finish(cv, &data[whole..], blocks)
            }

            /// Hashes `LANES` independent messages, returning their digests in
            /// the same order.
            ///
            /// On little-endian aarch64, and on x86-64 CPUs with AVX2, the
            /// messages share the SIMD unit, one per vector lane: every block
            /// that all of them have, counting each message's padded last
            /// block, is compressed for all lanes at once. Messages of equal
            /// length, or with equally many blocks, are therefore hashed
            /// entirely in SIMD. When the block counts differ, the longer
            /// messages finish their remaining blocks one message at a time,
            /// as [`digest`](Self::digest) would. Other CPUs hash each message
            /// alone, with [`digest`](Self::digest). The digests are the same
            /// either way.
            pub fn digest_batch(messages: [&[u8]; LANES]) -> [[u8; N]; LANES] {
                Self::batch_from(&Self::IV, messages)
            }

            /// Finishes `LANES` hashes that all continue from this hasher's
            /// state, the `k`-th absorbing `tails[k]`, and returns their
            /// digests in order: the digests of cloning the hasher once per
            /// tail, updating each clone with its tail and finalizing it.
            ///
            /// A prefix that many messages share, such as a key padded to a
            /// whole block, is then compressed once instead of once per
            /// message.
            ///
            /// ```
            /// use shimeji::{Lsh256_256, lsh256};
            ///
            /// let mut keyed = Lsh256_256::new();
            /// keyed.update(&[7; lsh256::BLOCK]);
            /// let tails: [&[u8]; lsh256::LANES] = core::array::from_fn(|_| b"tail".as_slice());
            /// let mut one = keyed.clone();
            /// one.update(b"tail");
            /// assert_eq!(keyed.finalize_batch(tails)[0], one.finalize());
            /// ```
            ///
            /// When the hasher holds no partial block, as after
            /// [`new`](Self::new) or after absorbing a multiple of [`BLOCK`]
            /// bytes, the tails are hashed as
            /// [`digest_batch`](Self::digest_batch) hashes its messages, one
            /// per SIMD lane, starting from the hasher's chaining variable.
            /// Otherwise each tail is finished alone.
            pub fn finalize_batch(&self, tails: [&[u8]; LANES]) -> [[u8; N]; LANES] {
                if self.len > 0 {
                    return tails.map(|tail| {
                        let mut hasher = self.clone();
                        hasher.update(tail);
                        hasher.finalize()
                    });
                }
                Self::batch_from(&self.cv, tails)
            }

            #[inline(always)]
            fn batch_from(cv: &[$w; 16], messages: [&[u8]; LANES]) -> [[u8; N]; LANES] {
                #[cfg(all(target_arch = "aarch64", target_feature = "neon", target_endian = "little"))]
                return Self::batch::<$neon>((), cv, messages);
                #[cfg(target_arch = "x86_64")]
                if let Some(avx2) = crate::x86::Avx2::detect() {
                    // SAFETY: `avx2` proves that the CPU runs AVX2.
                    return unsafe { Self::batch_avx2(avx2, cv, messages) };
                }
                #[cfg(not(all(target_arch = "aarch64", target_feature = "neon", target_endian = "little")))]
                messages.map(|message| Self::continue_with(*cv, message, fastest()))
            }

            #[cfg(target_arch = "x86_64")]
            #[target_feature(enable = "avx2")]
            fn batch_avx2(avx2: crate::x86::Avx2, start: &[$w; 16], messages: [&[u8]; LANES]) -> [[u8; N]; LANES] {
                Self::batch::<$x86>(avx2, start, messages)
            }

            /// Inlined so that it compiles with the target features of its
            /// caller.
            #[cfg(any(target_arch = "x86_64", all(target_arch = "aarch64", target_feature = "neon", target_endian = "little")))]
            #[inline(always)]
            fn batch<V: crate::word::Lanes<$w, LANES>>(proof: V::Proof, start: &[$w; 16], messages: [&[u8]; LANES]) -> [[u8; N]; LANES] {
                #[cfg(not(target_arch = "x86_64"))]
                let mut last = [[0u8; BLOCK]; LANES];
                // 32-byte aligned on x86-64, so that no AVX2 load from the
                // padded blocks crosses a cache line. LLVM then also aligns
                // the frame to 32 bytes, which keeps the compression's `ymm`
                // spills from crossing cache lines.
                #[cfg(target_arch = "x86_64")]
                #[repr(align(32))]
                struct Aligned<T>(T);
                #[cfg(target_arch = "x86_64")]
                let mut aligned = Aligned([[0u8; BLOCK]; LANES]);
                #[cfg(target_arch = "x86_64")]
                let last = &mut aligned.0;
                let mut blocks = [0; LANES];
                for k in 0..LANES {
                    let full = messages[k].len() / BLOCK;
                    let rest = &messages[k][BLOCK * full..];
                    last[k][..rest.len()].copy_from_slice(rest);
                    last[k][rest.len()] = 0x80;
                    blocks[k] = full + 1;
                }
                let block = |k: usize, i: usize| -> &[u8] {
                    if i + 1 < blocks[k] { &messages[k][BLOCK * i..BLOCK * (i + 1)] } else { &last[k] }
                };
                let shared = blocks.into_iter().min().unwrap();
                let mut cv: [V; 16] = core::array::from_fn(|j| V::splat(proof, start[j]));
                for i in 0..shared {
                    compress(&mut cv, halves(V::load(proof, core::array::from_fn(|k| block(k, i)))), &SC);
                }
                #[cfg(target_arch = "x86_64")]
                let cv = V::split(cv);
                #[cfg(not(target_arch = "x86_64"))]
                let cv = cv.map(V::to_lanes);
                core::array::from_fn(|k| {
                    #[cfg(target_arch = "x86_64")]
                    let mut cv = cv[k];
                    #[cfg(not(target_arch = "x86_64"))]
                    let mut cv: [$w; 16] = core::array::from_fn(|j| cv[j][k]);
                    for i in shared..blocks[k] {
                        fastest()(&mut cv, block(k, i));
                    }
                    output(&cv)
                })
            }
        }

        impl<const N: usize> Default for $hasher<N> {
            fn default() -> Self {
                Self::new()
            }
        }
    };
}

pub(crate) use lsh;
