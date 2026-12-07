//! For each parameter set: every K-SPHINCS+ instance that this CPU runs,
//! whichever framework and LSH provider, derives the same keys and signatures
//! from the same seed, optrand and message, and so does every SPHINCS+-SHA2
//! instance; every signature verifies, and flipping one bit of the message or
//! of the signature makes it fail.

use ksphincs::{Hash, Instance};

struct SplitMix64(u64);

impl SplitMix64 {
    fn bytes(&mut self, len: usize) -> Vec<u8> {
        (0..len)
            .map(|_| {
                self.0 = self.0.wrapping_add(0x9e37_79b9_7f4a_7c15);
                let mut z = self.0;
                z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
                z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
                (z ^ (z >> 31)) as u8
            })
            .collect()
    }
}

#[derive(PartialEq, Eq, Debug)]
struct Outputs {
    pk: Vec<u8>,
    sk: Vec<u8>,
    sigs: Vec<Vec<u8>>,
}

fn flips(instance: &Instance, pk: &[u8], message: &[u8], sig: &[u8]) {
    let name = instance.name();
    assert!(instance.verify(sig, message, pk), "{name}: valid signature");
    let mut other = message.to_vec();
    match other.first_mut() {
        Some(byte) => *byte ^= 1,
        None => other.push(0),
    }
    assert!(!instance.verify(sig, &other, pk), "{name}: other message");
    let p = instance.params;
    let wots = p.n + (p.a + 1) * p.k * p.n;
    // R, the FORS signature, the first WOTS+ signature, the last
    // authentication path.
    for at in [0, p.n + 5, wots + 5, sig.len() - 1] {
        let mut bad = sig.to_vec();
        bad[at] ^= 0x10;
        assert!(
            !instance.verify(&bad, message, pk),
            "{name}: bit flipped at byte {at}"
        );
    }
    assert!(
        !instance.verify(&sig[1..], message, pk),
        "{name}: short signature"
    );
}

fn check(set: &str, lengths: &[usize]) {
    let mut rng = SplitMix64(0x6b73_7068_696e_6373);
    let instances: Vec<&Instance> = ksphincs::instances()
        .filter(|i| i.params.name == set)
        .collect();
    let p = instances[0].params;
    let seed = rng.bytes(p.seed_bytes());
    let messages: Vec<Vec<u8>> = lengths.iter().map(|&len| rng.bytes(len)).collect();
    let optrands: Vec<Vec<u8>> = lengths.iter().map(|_| rng.bytes(p.n)).collect();

    let mut lsh: Option<(String, Outputs)> = None;
    let mut sha2: Option<(String, Outputs)> = None;
    for instance in instances {
        let (pk, sk) = instance.keypair(&seed);
        let sigs: Vec<Vec<u8>> = messages
            .iter()
            .zip(&optrands)
            .map(|(message, optrand)| instance.sign(&sk, message, optrand))
            .collect();
        flips(instance, &pk, &messages[0], &sigs[0]);
        let outputs = Outputs { pk, sk, sigs };
        let first = if instance.hash.is_lsh() {
            &mut lsh
        } else {
            &mut sha2
        };
        match first {
            Some((name, expected)) => assert!(
                *expected == outputs,
                "{} differs from {name}",
                instance.name()
            ),
            None => *first = Some((instance.name(), outputs)),
        }
    }
    let (lsh, sha2) = (lsh.unwrap().1, sha2.unwrap().1);
    assert_ne!(lsh.pk, sha2.pk);
}

#[test]
fn providers_cover_every_framework() {
    for set in &ksphincs::PARAMS {
        let count = |hash| {
            ksphincs::instances()
                .filter(|i| i.params.name == set.name && i.hash == hash)
                .count()
        };
        assert_eq!(count(Hash::Sha2), 3);
        assert_eq!(count(Hash::KisaRef), 3);
        #[cfg(target_arch = "x86_64")]
        assert_eq!(
            count(Hash::KisaSimd),
            if is_x86_feature_detected!("ssse3") && is_x86_feature_detected!("avx2") {
                3
            } else {
                0
            }
        );
        assert_eq!(count(Hash::Shimeji), 3);
        assert_eq!(count(Hash::ShimejiBatch), 2);
    }
}

/// Lengths around the block lengths of LSH-256 (128 bytes) and LSH-512 (256
/// bytes), which H_msg and PRF_msg cross after their prefixes.
const LENGTHS: &[usize] = &[0, 1, 31, 64, 95, 128, 200, 223, 256, 1000];

#[test]
fn set_128f() {
    check("128f", LENGTHS);
}

#[test]
fn set_192f() {
    check("192f", LENGTHS);
}

#[test]
fn set_256f() {
    check("256f", LENGTHS);
}

#[test]
fn set_128s() {
    check("128s", &[33]);
}

#[test]
fn set_192s() {
    check("192s", &[33]);
}

#[test]
fn set_256s() {
    check("256s", &[33]);
}
