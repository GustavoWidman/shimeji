//! SPHINCS+ and K-SPHINCS+ (SPHINCS+ with LSH) from the SPHINCS+ reference
//! implementation, on several hash providers, for testing and timing.
//!
//! Every [`Instance`] is one parameter set ([`PARAMS`]), one framework
//! ([`Framework`]: how many messages the code hands to the hash per call) and
//! one hash provider ([`Hash`]). The `sha2` instances are SPHINCS+-SHA2; the
//! others are K-SPHINCS+ and produce the same keys and signatures, whichever
//! provider computes LSH. [`instances`] lists those whose provider this CPU
//! runs.

use core::ffi::c_int;
use std::cell::RefCell;

mod shimeji;

/// Build information for result headers: compilers, flags and the
/// SPHINCS+ commit.
pub const BUILD_INFO: &str = include_str!(concat!(env!("OUT_DIR"), "/build-info.txt"));

/// A SPHINCS+ parameter set, with `w = 16`.
pub struct Params {
    /// `128f`, `128s` and so on, simple instances.
    pub name: &'static str,
    pub n: usize,
    /// Height of the hypertree.
    pub h: usize,
    /// Layers of the hypertree.
    pub d: usize,
    /// Height of each FORS tree.
    pub a: usize,
    /// Number of FORS trees.
    pub k: usize,
}

impl Params {
    pub const fn seed_bytes(&self) -> usize {
        3 * self.n
    }

    pub const fn public_key_bytes(&self) -> usize {
        2 * self.n
    }

    pub const fn secret_key_bytes(&self) -> usize {
        4 * self.n
    }

    /// `n` bytes of randomness, FORS and the hypertree's WOTS+ signatures
    /// and authentication paths; with `w = 16`, WOTS+ has `2n + 3` chains.
    pub const fn signature_bytes(&self) -> usize {
        let wots = (2 * self.n + 3) * self.n;
        self.n + (self.a + 1) * self.k * self.n + self.d * wots + self.h * self.n
    }
}

pub static PARAMS: [Params; 6] = [
    Params {
        name: "128f",
        n: 16,
        h: 66,
        d: 22,
        a: 6,
        k: 33,
    },
    Params {
        name: "128s",
        n: 16,
        h: 63,
        d: 7,
        a: 12,
        k: 14,
    },
    Params {
        name: "192f",
        n: 24,
        h: 66,
        d: 22,
        a: 8,
        k: 33,
    },
    Params {
        name: "192s",
        n: 24,
        h: 63,
        d: 7,
        a: 14,
        k: 17,
    },
    Params {
        name: "256f",
        n: 32,
        h: 68,
        d: 17,
        a: 9,
        k: 35,
    },
    Params {
        name: "256s",
        n: 32,
        h: 64,
        d: 8,
        a: 14,
        k: 22,
    },
];

/// Who computes the hash functions.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Hash {
    /// SHA-256 and SHA-512 from the reference implementation: SPHINCS+-SHA2.
    Sha2,
    /// LSH from KISA's portable C code.
    KisaRef,
    /// LSH from KISA's SIMD code, one message per call: its SSSE3 LSH-256
    /// and its AVX2 LSH-512, the fastest of KISA's variants for each on the
    /// benchmarks' x86-64 machine, an i9-13900K. Built for x86-64 and
    /// available on CPUs with AVX2, which also have SSSE3.
    #[cfg(target_arch = "x86_64")]
    KisaSimd,
    /// LSH from shimeji, one message per call.
    Shimeji,
    /// LSH from shimeji, the messages of a multi-message call in SIMD lanes.
    ShimejiBatch,
}

impl Hash {
    pub const fn name(self) -> &'static str {
        match self {
            Hash::Sha2 => "sha2",
            Hash::KisaRef => "kisa-ref",
            #[cfg(target_arch = "x86_64")]
            Hash::KisaSimd => "kisa-simd",
            Hash::Shimeji => "shimeji",
            Hash::ShimejiBatch => "shimeji-batch",
        }
    }

    pub const fn is_lsh(self) -> bool {
        !matches!(self, Hash::Sha2)
    }

    /// Whether this CPU runs the provider's code: kisa-simd needs SSSE3 and
    /// AVX2, and every other provider runs wherever it is built.
    pub fn is_available(self) -> bool {
        match self {
            #[cfg(target_arch = "x86_64")]
            Hash::KisaSimd => {
                std::arch::is_x86_feature_detected!("ssse3")
                    && std::arch::is_x86_feature_detected!("avx2")
            }
            _ => true,
        }
    }
}

/// The reference implementation's code that builds SPHINCS+ from hash
/// calls.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Framework {
    /// `ref/`: one message per call.
    X1,
    /// `shake-avx2/`: four messages per call.
    X4,
    /// `sha2-avx2/`: eight messages per call.
    X8,
}

impl Framework {
    pub const fn name(self) -> &'static str {
        match self {
            Framework::X1 => "x1",
            Framework::X4 => "x4",
            Framework::X8 => "x8",
        }
    }

    /// Messages that one call of the framework hands to the hash.
    pub const fn lanes(self) -> usize {
        match self {
            Framework::X1 => 1,
            Framework::X4 => 4,
            Framework::X8 => 8,
        }
    }
}

type SeedKeypair = unsafe extern "C" fn(*mut u8, *mut u8, *const u8) -> c_int;
type Signature = unsafe extern "C" fn(*mut u8, *mut usize, *const u8, usize, *const u8) -> c_int;
type Verify = unsafe extern "C" fn(*const u8, usize, *const u8, usize, *const u8) -> c_int;

pub struct Instance {
    pub hash: Hash,
    pub framework: Framework,
    pub params: &'static Params,
    seed_keypair: SeedKeypair,
    signature: Signature,
    verify: Verify,
}

include!(concat!(env!("OUT_DIR"), "/instances.rs"));

/// The instances whose provider this CPU runs ([`Hash::is_available`]).
pub fn instances() -> impl Iterator<Item = &'static Instance> {
    INSTANCES
        .iter()
        .filter(|instance| instance.hash.is_available())
}

impl Instance {
    /// `sha2/x4/128f`, `kisa-ref/x1/256s` and so on.
    pub fn name(&self) -> String {
        format!(
            "{}/{}/{}",
            self.hash.name(),
            self.framework.name(),
            self.params.name
        )
    }

    /// Derives a key pair from `seed` (SK.seed, SK.prf and PK.seed, `3n`
    /// bytes) into `pk` and `sk`.
    pub fn keypair_into(&self, pk: &mut [u8], sk: &mut [u8], seed: &[u8]) {
        let p = self.params;
        assert_eq!(seed.len(), p.seed_bytes(), "seed length");
        assert_eq!(pk.len(), p.public_key_bytes(), "public key length");
        assert_eq!(sk.len(), p.secret_key_bytes(), "secret key length");
        // SAFETY: the buffers have the lengths the parameter set requires.
        let err = unsafe { (self.seed_keypair)(pk.as_mut_ptr(), sk.as_mut_ptr(), seed.as_ptr()) };
        assert_eq!(err, 0, "crypto_sign_seed_keypair");
    }

    /// Signs `message` with `sk` into `sig`; `optrand` is the `n` bytes of
    /// randomness that make signing non-deterministic.
    pub fn sign_into(&self, sig: &mut [u8], sk: &[u8], message: &[u8], optrand: &[u8]) {
        let p = self.params;
        assert_eq!(sig.len(), p.signature_bytes(), "signature length");
        assert_eq!(sk.len(), p.secret_key_bytes(), "secret key length");
        assert_eq!(optrand.len(), p.n, "optrand length");
        RANDOM.with_borrow_mut(|random| {
            random.clear();
            random.extend_from_slice(optrand);
        });
        let mut len = 0;
        // SAFETY: the buffers have the lengths the parameter set requires,
        // and `randombytes` hands out the `n` bytes of `optrand`.
        let err = unsafe {
            (self.signature)(
                sig.as_mut_ptr(),
                &mut len,
                message.as_ptr(),
                message.len(),
                sk.as_ptr(),
            )
        };
        assert_eq!(err, 0, "crypto_sign_signature");
        assert_eq!(len, sig.len(), "signature length");
        assert!(
            RANDOM.with_borrow(Vec::is_empty),
            "signing took less randomness than given"
        );
    }

    pub fn verify(&self, sig: &[u8], message: &[u8], pk: &[u8]) -> bool {
        assert_eq!(
            pk.len(),
            self.params.public_key_bytes(),
            "public key length"
        );
        // SAFETY: `pk` has the length the parameter set requires, and the
        // reference code rejects a signature of the wrong length.
        let err = unsafe {
            (self.verify)(
                sig.as_ptr(),
                sig.len(),
                message.as_ptr(),
                message.len(),
                pk.as_ptr(),
            )
        };
        err == 0
    }

    /// Returns the public and the secret key.
    pub fn keypair(&self, seed: &[u8]) -> (Vec<u8>, Vec<u8>) {
        let mut pk = vec![0; self.params.public_key_bytes()];
        let mut sk = vec![0; self.params.secret_key_bytes()];
        self.keypair_into(&mut pk, &mut sk, seed);
        (pk, sk)
    }

    pub fn sign(&self, sk: &[u8], message: &[u8], optrand: &[u8]) -> Vec<u8> {
        let mut sig = vec![0; self.params.signature_bytes()];
        self.sign_into(&mut sig, sk, message, optrand);
        sig
    }
}

thread_local! {
    /// Bytes for the next `randombytes` calls of this thread.
    static RANDOM: RefCell<Vec<u8>> = const { RefCell::new(Vec::new()) };
}

/// The reference code's source of randomness, which signing calls for its
/// `n` bytes of optrand. It hands out the bytes that [`Instance::sign_into`]
/// put aside, so that signatures are reproducible.
///
/// # Safety
///
/// `x` must be valid for writing `xlen` bytes.
#[unsafe(no_mangle)]
unsafe extern "C" fn randombytes(x: *mut u8, xlen: u64) {
    let xlen = usize::try_from(xlen).unwrap();
    RANDOM.with_borrow_mut(|random| {
        assert!(xlen <= random.len(), "randombytes: no randomness was given");
        // SAFETY: the caller passes `xlen` writable bytes.
        unsafe { core::ptr::copy_nonoverlapping(random.as_ptr(), x, xlen) };
        random.drain(..xlen);
    });
}
