//! Turns fuzzer input into messages, the pieces of a streaming pass, a
//! prefix and the lanes of a batch, and checks every path that computes each
//! of the six digests against the independent `lsh256` crate and against
//! shimeji's portable code.

use std::sync::LazyLock;

use shimeji::{Lsh256_224, Lsh256_256, Lsh512_224, Lsh512_256, Lsh512_384, Lsh512_512};

/// Longest piece, prefix or lane length a header can ask for: four LSH-512
/// blocks, so every value the fuzzer tries is near a block boundary of some
/// size.
const MAX_LEN: usize = 1024;

type One = fn(&[u8]) -> Option<Vec<u8>>;
type Batch = fn(&[&[u8]]) -> Vec<Vec<u8>>;
type Finalize = fn(&[u8], &[&[u8]]) -> Vec<Vec<u8>>;

pub struct Digest {
    pub name: &'static str,
    /// The `lsh256` crate.
    reference: fn(&[u8]) -> Vec<u8>,
    /// `digest_portable`: shimeji's compression function on plain integers.
    portable: fn(&[u8]) -> Vec<u8>,
    /// One-message paths: `digest`, which on aarch64 runs the integer steps
    /// with the NEON message schedule and on x86-64 the fastest kernel the
    /// CPU runs, and on x86-64 the SSSE3 and AVX2 kernels when the CPU runs
    /// them.
    one: Vec<(&'static str, One)>,
    /// The streaming hasher, given one `update` per piece.
    stream: fn(&[&[u8]]) -> Vec<u8>,
    pub lanes: usize,
    pub block: usize,
    /// `digest_batch`, and on aarch64 LSH-512's `digest_batch_shift`.
    batches: Vec<(&'static str, Batch)>,
    /// `finalize_batch` on a hasher that absorbed the prefix in one `update`.
    finalize: Finalize,
}

macro_rules! digest {
    ($name:literal, $hasher:ty, $family:ident, $reference:expr $(, $shift:ident)?) => {{
        type H = $hasher;
        #[allow(unused_mut)]
        let mut one: Vec<(&'static str, One)> = vec![("digest", |m| Some(H::digest(m).to_vec()))];
        #[cfg(target_arch = "x86_64")]
        one.extend::<[(&'static str, One); 2]>([
            ("digest_ssse3", |m| H::digest_ssse3(m).map(|d| d.to_vec())),
            ("digest_avx2", |m| H::digest_avx2(m).map(|d| d.to_vec())),
        ]);
        #[allow(unused_mut)]
        let mut batches: Vec<(&'static str, Batch)> = vec![("digest_batch", |m| {
            H::digest_batch(m.try_into().unwrap()).map(|d| d.to_vec()).to_vec()
        })];
        $(
            #[cfg(all(target_arch = "aarch64", target_feature = "neon", target_endian = "little"))]
            batches.push((stringify!($shift), |m| {
                H::$shift(m.try_into().unwrap()).map(|d| d.to_vec()).to_vec()
            }));
        )?
        Digest {
            name: $name,
            reference: |m| $reference(m).to_vec(),
            portable: |m| H::digest_portable(m).to_vec(),
            one,
            stream: |pieces| {
                let mut hasher = H::new();
                for piece in pieces {
                    hasher.update(piece);
                }
                hasher.finalize().to_vec()
            },
            lanes: shimeji::$family::LANES,
            block: shimeji::$family::BLOCK,
            batches,
            finalize: |prefix, tails| {
                let mut hasher = H::new();
                hasher.update(prefix);
                hasher
                    .finalize_batch(tails.try_into().unwrap())
                    .map(|d| d.to_vec())
                    .to_vec()
            },
        }
    }};
}

static DIGESTS: LazyLock<[Digest; 6]> = LazyLock::new(|| {
    use lsh256::{Lsh256, Lsh512};
    [
        digest!("LSH-256-224", Lsh256_224, lsh256, Lsh256::hash_224),
        digest!("LSH-256-256", Lsh256_256, lsh256, Lsh256::hash_256),
        digest!(
            "LSH-512-224",
            Lsh512_224,
            lsh512,
            Lsh512::hash_512_224,
            digest_batch_shift
        ),
        digest!(
            "LSH-512-256",
            Lsh512_256,
            lsh512,
            Lsh512::hash_512_256,
            digest_batch_shift
        ),
        digest!(
            "LSH-512-384",
            Lsh512_384,
            lsh512,
            Lsh512::hash_384,
            digest_batch_shift
        ),
        digest!(
            "LSH-512-512",
            Lsh512_512,
            lsh512,
            Lsh512::hash_512,
            digest_batch_shift
        ),
    ]
});

pub fn digests() -> &'static [Digest; 6] {
    &DIGESTS
}

/// Reads two bytes as a length up to `MAX_LEN`.
fn length(bytes: &[u8; 2]) -> usize {
    usize::from(u16::from_le_bytes(*bytes)) % (MAX_LEN + 1)
}

/// Splits off a header of `count` two-byte lengths, or as many as `data`
/// holds after `skip` bytes, and returns them with the bytes after them.
fn header(data: &[u8], skip: usize, count: usize) -> (Vec<usize>, &[u8]) {
    let data = data.get(skip..).unwrap_or_default();
    let count = count.min(data.len() / 2);
    let (lengths, rest) = data.split_at(2 * count);
    (lengths.as_chunks().0.iter().map(length).collect(), rest)
}

/// Takes consecutive slices of the given lengths from `data`, each cut
/// short where `data` runs out.
fn slices(mut data: &[u8], lengths: impl IntoIterator<Item = usize>) -> (Vec<&[u8]>, &[u8]) {
    let slices = lengths
        .into_iter()
        .map(|len| {
            let (slice, rest) = data.split_at(len.min(data.len()));
            data = rest;
            slice
        })
        .collect();
    (slices, data)
}

/// `data[0] % 16` piece lengths, then the message. The pieces cover the
/// message in order: each takes its length, or what is left, and one last
/// piece takes the rest. Lengths of 0 are empty updates.
pub fn pieces(data: &[u8]) -> (&[u8], Vec<&[u8]>) {
    let count = data.first().map_or(0, |&b| usize::from(b % 16));
    let (lengths, message) = header(data, 1, count);
    let (mut pieces, rest) = slices(message, lengths);
    pieces.push(rest);
    (message, pieces)
}

/// A prefix and the lanes of a batch, read from `data`: a flag byte, the
/// prefix length, eight lane lengths, then the bytes that the prefix and
/// then the lanes take in order, each its length or what is left.
///
/// Bit 0 of the flag byte gives every lane the length of the first; bit 1
/// cuts the prefix down to whole blocks of the family, so that
/// `finalize_batch` hashes in SIMD lanes. Each family reads as many lane
/// lengths as it has lanes.
pub struct Input<'a> {
    flags: u8,
    prefix: &'a [u8],
    lengths: Vec<usize>,
    pool: &'a [u8],
}

impl<'a> Input<'a> {
    pub fn new(data: &'a [u8]) -> Self {
        let flags = data.first().copied().unwrap_or_default();
        let (mut lengths, pool) = header(data, 1, 9);
        lengths.resize(9, 0);
        let prefix = lengths.remove(0).min(pool.len());
        if flags & 1 != 0 {
            lengths = vec![lengths[0]; 8];
        }
        let (prefix, pool) = pool.split_at(prefix);
        Input {
            flags,
            prefix,
            lengths,
            pool,
        }
    }

    pub fn prefix(&self, digest: &Digest) -> &'a [u8] {
        if self.flags & 2 != 0 {
            &self.prefix[..self.prefix.len() / digest.block * digest.block]
        } else {
            self.prefix
        }
    }

    pub fn lanes(&self, digest: &Digest) -> Vec<&'a [u8]> {
        slices(self.pool, self.lengths.iter().copied().take(digest.lanes)).0
    }
}

/// The reference digest of `message`, after checking that the portable
/// code agrees with it.
fn reference(digest: &Digest, message: &[u8]) -> Vec<u8> {
    let want = (digest.reference)(message);
    assert_eq!(
        (digest.portable)(message),
        want,
        "{} digest_portable against lsh256 on {} bytes",
        digest.name,
        message.len()
    );
    want
}

/// Every one-message path and the streaming hasher must return the
/// reference digest of `message`.
pub fn check_one(digest: &Digest, message: &[u8], pieces: &[&[u8]]) {
    let want = reference(digest, message);
    for (path, hash) in &digest.one {
        if let Some(got) = hash(message) {
            assert_eq!(
                got,
                want,
                "{} {path} on {} bytes",
                digest.name,
                message.len()
            );
        }
    }
    let lengths: Vec<usize> = pieces.iter().map(|p| p.len()).collect();
    assert_eq!(
        (digest.stream)(pieces),
        want,
        "{} streaming in updates of {lengths:?} bytes",
        digest.name
    );
}

/// Every lane of every batch path must return the reference digest of its
/// message, and every lane of `finalize_batch` that of the prefix followed
/// by its tail.
pub fn check_batch(digest: &Digest, input: &Input) {
    let messages = input.lanes(digest);
    let lengths: Vec<usize> = messages.iter().map(|m| m.len()).collect();
    let want: Vec<Vec<u8>> = messages.iter().map(|m| reference(digest, m)).collect();
    for (path, hash) in &digest.batches {
        for (k, got) in hash(&messages).into_iter().enumerate() {
            assert_eq!(
                got, want[k],
                "{} {path} lane {k} of lengths {lengths:?}",
                digest.name
            );
        }
    }
    let prefix = input.prefix(digest);
    for (k, got) in (digest.finalize)(prefix, &messages).into_iter().enumerate() {
        let want = reference(digest, &[prefix, messages[k]].concat());
        assert_eq!(
            got,
            want,
            "{} finalize_batch lane {k} after {} bytes, of lengths {lengths:?}",
            digest.name,
            prefix.len()
        );
    }
}
