//! Prints the LSH-256-256 digest of each file, or of standard input, the way
//! `sha256sum` does for SHA-256.
//!
//! ```sh
//! cargo run --release --example lshsum -- Cargo.toml LICENSE
//! ```

use std::fs::File;
use std::io::{self, Read};
use std::process::ExitCode;

use shimeji::Lsh256_256;

fn lshsum(mut input: impl Read) -> io::Result<String> {
    let mut hasher = Lsh256_256::new();
    let mut buffer = [0; 64 * 1024];
    loop {
        match input.read(&mut buffer) {
            Ok(0) => break,
            Ok(len) => hasher.update(&buffer[..len]),
            Err(e) if e.kind() == io::ErrorKind::Interrupted => {}
            Err(e) => return Err(e),
        }
    }
    Ok(hasher
        .finalize()
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect())
}

fn main() -> ExitCode {
    let mut names: Vec<_> = std::env::args_os().skip(1).collect();
    if names.is_empty() {
        names.push("-".into());
    }
    let mut code = ExitCode::SUCCESS;
    for name in names {
        let digest = if name == "-" {
            lshsum(io::stdin().lock())
        } else {
            File::open(&name).and_then(lshsum)
        };
        match digest {
            Ok(digest) => println!("{digest}  {}", name.display()),
            Err(e) => {
                eprintln!("lshsum: {}: {e}", name.display());
                code = ExitCode::FAILURE;
            }
        }
    }
    code
}
