macro_rules! shimeji_hash {
    ($lsh256:ident, $lsh512:ident, $method:ident $(, $unwrap:ident)?) => {
        fn $lsh256(message: &[u8], out: &mut [u8]) {
            use shimeji::{Lsh256_224, Lsh256_256};
            match out.len() {
                28 => out.copy_from_slice(&Lsh256_224::$method(message)$(.$unwrap())?),
                32 => out.copy_from_slice(&Lsh256_256::$method(message)$(.$unwrap())?),
                len => panic!("LSH-256 has no {len}-byte digest"),
            }
        }

        fn $lsh512(message: &[u8], out: &mut [u8]) {
            use shimeji::{Lsh512_224, Lsh512_256, Lsh512_384, Lsh512_512};
            match out.len() {
                28 => out.copy_from_slice(&Lsh512_224::$method(message)$(.$unwrap())?),
                32 => out.copy_from_slice(&Lsh512_256::$method(message)$(.$unwrap())?),
                48 => out.copy_from_slice(&Lsh512_384::$method(message)$(.$unwrap())?),
                64 => out.copy_from_slice(&Lsh512_512::$method(message)$(.$unwrap())?),
                len => panic!("LSH-512 has no {len}-byte digest"),
            }
        }
    };
}

mod allcrypt;
#[cfg(any(
    all(
        target_arch = "aarch64",
        target_feature = "neon",
        target_endian = "little"
    ),
    target_arch = "x86_64"
))]
mod batch;
mod cryptopp;
mod digestpp;
mod gokrypto;
mod kisa;
mod lsh256rs;
#[cfg(target_arch = "x86_64")]
mod lshsimd;
mod mcrypto;
#[cfg(target_arch = "x86_64")]
mod pbkdf2lsh;
#[cfg(target_arch = "x86_64")]
mod x86;

pub const BUILD_INFO: &str = include_str!(concat!(env!("OUT_DIR"), "/build-info.txt"));

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Family {
    Lsh256,
    Lsh512,
}

impl Family {
    pub const fn digest_lengths(self) -> &'static [usize] {
        match self {
            Family::Lsh256 => &[28, 32],
            Family::Lsh512 => &[28, 32, 48, 64],
        }
    }

    pub const fn name(self) -> &'static str {
        match self {
            Family::Lsh256 => "lsh256",
            Family::Lsh512 => "lsh512",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Digest {
    pub family: Family,
    pub bytes: usize,
}

impl Digest {
    pub fn all() -> impl Iterator<Item = Digest> {
        [Family::Lsh256, Family::Lsh512]
            .into_iter()
            .flat_map(|family| {
                family
                    .digest_lengths()
                    .iter()
                    .map(move |&bytes| Digest { family, bytes })
            })
    }

    pub fn name(self) -> String {
        format!("{}-{}", self.family.name(), 8 * self.bytes)
    }

    pub fn parse(name: &str) -> Option<Digest> {
        Digest::all().find(|digest| digest.name() == name)
    }
}

pub type Hash = fn(&[u8], &mut [u8]);
pub type Repeat = fn(&[u8], &mut [u8], u64);

#[derive(Clone, Copy)]
pub enum Call {
    /// Hashes one message. `repeat` hashes it a given number of times in a
    /// loop in the implementation's own language.
    Single { hash: Hash, repeat: Option<Repeat> },
    /// Hashes `lanes` equal-length messages laid end to end into their
    /// digests, laid end to end.
    Batch { lanes: usize, hash: Hash },
}

pub struct Implementation {
    pub name: &'static str,
    pub family: Family,
    pub digest_lengths: &'static [usize],
    pub call: Call,
    pub available: fn() -> bool,
}

impl Implementation {
    pub fn digests(&self) -> impl Iterator<Item = Digest> + '_ {
        self.digest_lengths.iter().map(|&bytes| Digest {
            family: self.family,
            bytes,
        })
    }

    pub fn lanes(&self) -> usize {
        match self.call {
            Call::Single { .. } => 1,
            Call::Batch { lanes, .. } => lanes,
        }
    }

    pub fn hash(&self, messages: &[u8], out: &mut [u8]) {
        match self.call {
            Call::Single { hash, .. } | Call::Batch { hash, .. } => hash(messages, out),
        }
    }
}

pub static IMPLEMENTATIONS: &[Implementation] = &[
    Implementation {
        name: "shimeji",
        family: Family::Lsh256,
        digest_lengths: Family::Lsh256.digest_lengths(),
        call: Call::Single {
            hash: shimeji_lsh256,
            repeat: None,
        },
        available: always,
    },
    Implementation {
        name: "shimeji",
        family: Family::Lsh512,
        digest_lengths: Family::Lsh512.digest_lengths(),
        call: Call::Single {
            hash: shimeji_lsh512,
            repeat: None,
        },
        available: always,
    },
    Implementation {
        name: "shimeji-portable",
        family: Family::Lsh256,
        digest_lengths: Family::Lsh256.digest_lengths(),
        call: Call::Single {
            hash: portable_lsh256,
            repeat: None,
        },
        available: always,
    },
    Implementation {
        name: "shimeji-portable",
        family: Family::Lsh512,
        digest_lengths: Family::Lsh512.digest_lengths(),
        call: Call::Single {
            hash: portable_lsh512,
            repeat: None,
        },
        available: always,
    },
    #[cfg(target_arch = "x86_64")]
    x86::SSSE3_256,
    #[cfg(target_arch = "x86_64")]
    x86::SSSE3_512,
    #[cfg(target_arch = "x86_64")]
    x86::AVX2_256,
    #[cfg(target_arch = "x86_64")]
    x86::AVX2_512,
    #[cfg(target_arch = "x86_64")]
    batch::LSH256,
    #[cfg(target_arch = "x86_64")]
    batch::LSH512,
    #[cfg(all(
        target_arch = "aarch64",
        target_feature = "neon",
        target_endian = "little"
    ))]
    batch::LSH256,
    #[cfg(all(
        target_arch = "aarch64",
        target_feature = "neon",
        target_endian = "little"
    ))]
    batch::LSH512_SHIFT,
    #[cfg(all(
        target_arch = "aarch64",
        target_feature = "neon",
        target_endian = "little",
        target_feature = "sha3"
    ))]
    batch::LSH512_XAR,
    kisa::REF_256,
    kisa::REF_512,
    #[cfg(kisa_neon)]
    kisa::NEON_256,
    #[cfg(kisa_neon)]
    kisa::NEON_512,
    #[cfg(kisa_sse2)]
    kisa::SSE2_256,
    #[cfg(kisa_sse2)]
    kisa::SSE2_512,
    #[cfg(kisa_ssse3)]
    kisa::SSSE3_256,
    #[cfg(kisa_ssse3)]
    kisa::SSSE3_512,
    #[cfg(kisa_avx2)]
    kisa::AVX2_256,
    #[cfg(kisa_avx2)]
    kisa::AVX2_512,
    #[cfg(target_arch = "x86_64")]
    lshsimd::SSE2_256,
    #[cfg(target_arch = "x86_64")]
    lshsimd::SSE2_512,
    #[cfg(target_arch = "x86_64")]
    lshsimd::SSSE3_256,
    #[cfg(target_arch = "x86_64")]
    lshsimd::SSSE3_512,
    #[cfg(target_arch = "x86_64")]
    lshsimd::AVX2_256,
    #[cfg(target_arch = "x86_64")]
    lshsimd::AVX2_512,
    #[cfg(target_arch = "x86_64")]
    pbkdf2lsh::SSE2_256,
    cryptopp::REF_256,
    cryptopp::REF_512,
    cryptopp::SSSE3_256,
    cryptopp::SSSE3_512,
    cryptopp::AVX2_256,
    cryptopp::AVX2_512,
    digestpp::LSH256,
    digestpp::LSH512,
    lsh256rs::LSH256,
    lsh256rs::LSH512,
    allcrypt::LSH256,
    allcrypt::LSH512,
    #[cfg(target_arch = "aarch64")]
    gokrypto::NEON_256,
    #[cfg(target_arch = "aarch64")]
    gokrypto::NEON_512,
    #[cfg(target_arch = "x86_64")]
    gokrypto::SSE2_256,
    #[cfg(target_arch = "x86_64")]
    gokrypto::SSSE3_256,
    #[cfg(target_arch = "x86_64")]
    gokrypto::SSE2_512,
    #[cfg(target_arch = "x86_64")]
    gokrypto::SSSE3_512,
    #[cfg(target_arch = "x86_64")]
    gokrypto::AVX2_512,
    mcrypto::LSH256,
    mcrypto::LSH512,
    mcrypto::LSH256_TWO,
];

pub fn implementations() -> impl Iterator<Item = &'static Implementation> {
    IMPLEMENTATIONS.iter().filter(|imp| (imp.available)())
}

fn always() -> bool {
    true
}

shimeji_hash!(shimeji_lsh256, shimeji_lsh512, digest);
shimeji_hash!(portable_lsh256, portable_lsh512, digest_portable);

pub struct SplitMix64(u64);

impl SplitMix64 {
    pub const fn new(seed: u64) -> Self {
        SplitMix64(seed)
    }

    pub fn next_u64(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        z ^ (z >> 31)
    }

    pub fn below(&mut self, n: usize) -> usize {
        (self.next_u64() % n as u64) as usize
    }

    pub fn fill(&mut self, buf: &mut [u8]) {
        for chunk in buf.chunks_mut(8) {
            chunk.copy_from_slice(&self.next_u64().to_le_bytes()[..chunk.len()]);
        }
    }
}
