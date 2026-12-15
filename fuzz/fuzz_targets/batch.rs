//! A prefix and a batch of messages of fuzzed lengths: every lane of every
//! batch path, and of `finalize_batch` after the prefix, for all six
//! digests.

#![no_main]

use libfuzzer_sys::fuzz_target;

fuzz_target!(|data: &[u8]| {
    let input = shimeji_fuzz::Input::new(data);
    for digest in shimeji_fuzz::digests() {
        shimeji_fuzz::check_batch(digest, &input);
    }
});
