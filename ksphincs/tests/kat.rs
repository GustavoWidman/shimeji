//! The sha2 instances must reproduce the official known-answer tests of
//! SPHINCS+-SHA2: for every framework and parameter set, the response file
//! that the reference implementation's `PQCgenKAT_sign` writes, rebuilt here,
//! must have the SHA-256 that `refs/sphincsplus/SHA256SUMS` lists. This
//! checks the frameworks and the hash layer that the LSH instances share.

use aes::Aes256;
use aes::cipher::generic_array::GenericArray;
use aes::cipher::{BlockEncrypt, KeyInit};
use ksphincs::{Framework, Hash, Instance};
use sha2::{Digest, Sha256};

/// NIST's AES-256 CTR_DRBG from `rng.c`, without derivation function or
/// reseeding, as the known-answer generator uses it.
struct Drbg {
    key: [u8; 32],
    v: [u8; 16],
}

impl Drbg {
    fn new(entropy: &[u8]) -> Self {
        let mut drbg = Drbg {
            key: [0; 32],
            v: [0; 16],
        };
        drbg.update(Some(entropy));
        drbg
    }

    fn block(&mut self) -> [u8; 16] {
        for byte in self.v.iter_mut().rev() {
            *byte = byte.wrapping_add(1);
            if *byte != 0 {
                break;
            }
        }
        let mut block = GenericArray::clone_from_slice(&self.v);
        Aes256::new(GenericArray::from_slice(&self.key)).encrypt_block(&mut block);
        block.into()
    }

    fn update(&mut self, provided: Option<&[u8]>) {
        let mut temp = [0u8; 48];
        for chunk in temp.chunks_mut(16) {
            chunk.copy_from_slice(&self.block());
        }
        if let Some(provided) = provided {
            for (t, p) in temp.iter_mut().zip(provided) {
                *t ^= p;
            }
        }
        self.key.copy_from_slice(&temp[..32]);
        self.v.copy_from_slice(&temp[32..]);
    }

    fn random(&mut self, len: usize) -> Vec<u8> {
        let mut out = Vec::with_capacity(len);
        while out.len() < len {
            let block = self.block();
            let take = (len - out.len()).min(16);
            out.extend_from_slice(&block[..take]);
        }
        self.update(None);
        out
    }
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02X}")).collect()
}

/// The response file `PQCsignKAT_<sk bytes>.rsp` of the reference
/// implementation's known-answer generator.
fn response(instance: &Instance) -> String {
    let p = instance.params;
    let entropy: Vec<u8> = (0..48).collect();
    let mut drbg = Drbg::new(&entropy);
    let requests: Vec<(Vec<u8>, Vec<u8>)> = (0..100)
        .map(|i| {
            let seed = drbg.random(48);
            let message = drbg.random(33 * (i + 1));
            (seed, message)
        })
        .collect();

    let mut rsp = String::from("# SPHINCS+\n\n");
    for (count, (seed, message)) in requests.iter().enumerate() {
        let mut drbg = Drbg::new(seed);
        let (pk, sk) = instance.keypair(&drbg.random(p.seed_bytes()));
        let sig = instance.sign(&sk, message, &drbg.random(p.n));
        assert!(
            instance.verify(&sig, message, &pk),
            "{} count {count}",
            instance.name()
        );
        let sm = [sig, message.clone()].concat();
        rsp += &format!(
            "count = {count}\nseed = {}\nmlen = {}\nmsg = {}\npk = {}\nsk = {}\nsmlen = {}\nsm = {}\n\n",
            hex(seed),
            message.len(),
            hex(message),
            hex(&pk),
            hex(&sk),
            sm.len(),
            hex(&sm),
        );
    }
    rsp
}

fn expected(set: &str) -> String {
    let sums = include_str!("../../refs/sphincsplus/SHA256SUMS");
    let name = format!("sphincs-sha2-{set}-simple");
    sums.lines()
        .find_map(|line| {
            let (sum, instance) = line.split_once(' ')?;
            (instance == name).then(|| sum.to_owned())
        })
        .unwrap_or_else(|| panic!("no checksum for {name}"))
}

fn check(framework: Framework, set: &str) {
    let instance = ksphincs::instances()
        .find(|i| i.hash == Hash::Sha2 && i.framework == framework && i.params.name == set)
        .unwrap();
    let digest = Sha256::digest(response(instance).as_bytes());
    let got: String = digest.iter().map(|b| format!("{b:02x}")).collect();
    assert_eq!(got, expected(set), "{}", instance.name());
}

macro_rules! kat {
    ($($(#[$attr:meta])* $name:ident: $framework:ident, $set:literal;)+) => {$(
        #[test]
        $(#[$attr])*
        fn $name() {
            check(Framework::$framework, $set);
        }
    )+};
}

kat! {
    x1_128f: X1, "128f";
    x1_192f: X1, "192f";
    x1_256f: X1, "256f";
    x4_128f: X4, "128f";
    x4_192f: X4, "192f";
    x4_256f: X4, "256f";
    x8_128f: X8, "128f";
    x8_192f: X8, "192f";
    x8_256f: X8, "256f";
}

// 100 signatures of a small parameter set take 15 to 40 CPU seconds.
kat! {
    #[ignore = "slow: run with --include-ignored"]
    x1_128s: X1, "128s";
    #[ignore = "slow: run with --include-ignored"]
    x1_192s: X1, "192s";
    #[ignore = "slow: run with --include-ignored"]
    x1_256s: X1, "256s";
    #[ignore = "slow: run with --include-ignored"]
    x4_128s: X4, "128s";
    #[ignore = "slow: run with --include-ignored"]
    x4_192s: X4, "192s";
    #[ignore = "slow: run with --include-ignored"]
    x4_256s: X4, "256s";
    #[ignore = "slow: run with --include-ignored"]
    x8_128s: X8, "128s";
    #[ignore = "slow: run with --include-ignored"]
    x8_192s: X8, "192s";
    #[ignore = "slow: run with --include-ignored"]
    x8_256s: X8, "256s";
}
