//! A message and the pieces of a streaming pass over it: `digest`, the
//! portable code, the x86-64 kernels and the streaming hasher, for all six
//! digests.

#![no_main]

use libfuzzer_sys::fuzz_target;

fuzz_target!(|data: &[u8]| {
    let (message, pieces) = shimeji_fuzz::pieces(data);
    for digest in shimeji_fuzz::digests() {
        shimeji_fuzz::check_one(digest, message, &pieces);
    }
});
