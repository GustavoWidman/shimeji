//! Prints how fast this machine hashes, in gigabytes per second on one
//! thread: one message per call with `digest`, and `LANES` messages per call
//! with `digest_batch`.
//!
//! ```sh
//! cargo run --release --example speed
//! ```
//!
//! It is a quick look. `harness/` is the benchmark: it compares the other
//! implementations, reads the CPU's cycle counters and gives intervals.

use std::hint::black_box;
use std::time::{Duration, Instant};

use shimeji::{Lsh256_256, Lsh512_512, lsh256, lsh512};

/// The fastest of several short runs, since anything else the machine does
/// can only slow a run down.
fn gigabytes_per_second(bytes_per_call: usize, mut call: impl FnMut()) -> f64 {
    let mut calls = 1;
    let mut best = f64::MAX;
    let start = Instant::now();
    while start.elapsed() < Duration::from_millis(300) {
        let run = Instant::now();
        for _ in 0..calls {
            call();
        }
        let elapsed = run.elapsed();
        if elapsed < Duration::from_millis(1) {
            calls *= 2;
        } else {
            best = best.min(elapsed.as_secs_f64() / calls as f64);
        }
    }
    bytes_per_call as f64 / best / 1e9
}

macro_rules! row {
    ($name:literal, $hasher:ty, $family:ident, $len:expr) => {{
        let messages: Vec<Vec<u8>> = (0..$family::LANES)
            .map(|lane| vec![lane as u8; $len])
            .collect();
        let lanes: [&[u8]; $family::LANES] = core::array::from_fn(|lane| messages[lane].as_slice());
        let one = gigabytes_per_second($len, || {
            black_box(<$hasher>::digest(black_box(lanes[0])));
        });
        let batch = gigabytes_per_second($len * $family::LANES, || {
            black_box(<$hasher>::digest_batch(black_box(lanes)));
        });
        println!("{:<13}{:>9}{one:>12.2}{batch:>16.2}", $name, size($len));
    }};
}

fn size(len: usize) -> String {
    match len {
        0..1024 => format!("{len} B"),
        1024..1_048_576 => format!("{} KiB", len / 1024),
        _ => format!("{} MiB", len / 1_048_576),
    }
}

fn main() {
    println!(
        "{:<13}{:>9}{:>12}{:>16}",
        "GB/s", "message", "digest", "digest_batch"
    );
    for len in [64, 1024, 1 << 20] {
        row!("lsh-256-256", Lsh256_256, lsh256, len);
    }
    for len in [64, 1024, 1 << 20] {
        row!("lsh-512-512", Lsh512_512, lsh512, len);
    }
}
