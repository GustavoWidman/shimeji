use harness::{Digest, Family, implementations};

struct Vector {
    digest: Digest,
    message: Vec<u8>,
    expected: Vec<u8>,
}

fn hex(s: &str) -> Vec<u8> {
    let s: String = s.split_whitespace().collect();
    (0..s.len())
        .step_by(2)
        .map(|i| u8::from_str_radix(&s[i..i + 2], 16).unwrap())
        .collect()
}

/// Parses a message field: hex, optionally split by spaces, where a token
/// `r<count>` repeats the token after it `count` times.
fn message(field: &str) -> Vec<u8> {
    let mut out = Vec::new();
    let mut repeat = 1;
    for token in field.split_whitespace() {
        match token.strip_prefix('r') {
            Some(count) => repeat = count.parse().unwrap(),
            None => {
                out.extend(hex(token).repeat(repeat));
                repeat = 1;
            }
        }
    }
    out
}

fn digest(name: &str) -> Digest {
    let (family, bytes) = match name {
        "LSH-224" => (Family::Lsh256, 28),
        "LSH-256" => (Family::Lsh256, 32),
        "LSH-384" => (Family::Lsh512, 48),
        "LSH-512" => (Family::Lsh512, 64),
        "LSH-512-256" => (Family::Lsh512, 32),
        other => panic!("no digest named {other}"),
    };
    Digest { family, bytes }
}

/// Crypto++'s test vectors in `refs/kat`.
fn vectors() -> Vec<Vector> {
    let mut out = Vec::new();
    for file in ["lsh256.txt", "lsh512.txt", "lsh512_256.txt"] {
        let path = format!("{}/../refs/kat/{file}", env!("CARGO_MANIFEST_DIR"));
        let text = std::fs::read_to_string(path).unwrap();
        let mut name = String::new();
        let mut pending = None;
        for line in text.lines() {
            if let Some(v) = line.strip_prefix("Name:") {
                name = v.trim().to_owned();
            } else if let Some(v) = line.strip_prefix("Message:") {
                pending = Some(message(v));
            } else if let Some(v) = line.strip_prefix("Digest:") {
                out.push(Vector {
                    digest: digest(&name),
                    message: pending.take().unwrap(),
                    expected: hex(v),
                });
            }
        }
    }
    out
}

/// Every registry entry computes every test vector of its digests; an entry
/// that hashes several messages per call hashes the vector's message in
/// every lane.
#[test]
fn every_implementation_computes_the_test_vectors() {
    let vectors = vectors();
    assert_eq!(vectors.len(), 735, "vector count");
    let mut failures = Vec::new();
    let mut checked = 0usize;
    for imp in implementations() {
        for v in vectors
            .iter()
            .filter(|v| imp.digests().any(|d| d == v.digest))
        {
            let lanes = imp.lanes();
            let mut got = vec![0u8; lanes * v.digest.bytes];
            imp.hash(&v.message.repeat(lanes), &mut got);
            checked += lanes;
            if got.chunks(v.digest.bytes).any(|d| d != v.expected) {
                failures.push(format!(
                    "{} {} length {}",
                    imp.name,
                    v.digest.name(),
                    v.message.len()
                ));
            }
        }
    }
    assert!(
        failures.is_empty(),
        "{} of the digests differ from the test vectors, first: {:?}",
        failures.len(),
        &failures[..failures.len().min(10)]
    );
    eprintln!("{checked} digests checked against the test vectors");
}
