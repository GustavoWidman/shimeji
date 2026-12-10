mod bench;
mod counters;
mod footprint;
mod ksphincs;
mod platform;
mod summary;

use std::collections::HashMap;
use std::process::ExitCode;

const USAGE: &str = "\
usage:
  harness bench [--impl NAMES] [--digest NAMES] [--len BYTES] [--reps N]
                [--min-time-ms MS] [--cpu N] [--qos CLASS] [--out FILE]

  Lists are comma-separated. Defaults: every available implementation, all
  six digests, lengths 16,64,256,1024,4096,16384,1048576, 20 repetitions,
  20 ms per timed loop, results/<host>-<UTC time>.tsv. --cpu pins the thread
  (Linux only). --qos sets the thread's QoS class (macOS only):
  user-interactive (default), user-initiated, default, utility or
  background, which keeps the thread on the efficiency cores.

  harness summary FILE [--baseline NAME] [--cpus LIST] [--resamples N]

  Prints the median and a 95% bootstrap interval per (digest, length,
  implementation), and the speedup over --baseline (default kisa-ref).
  --cpus keeps only repetitions that ended on the listed CPUs.

  harness footprint

  Prints, for shimeji's, KISA's and mcrypto's code paths, the bytes of a
  hasher's state and the peak stack of hashing one message.

  harness ksphincs [--hash NAMES] [--framework NAMES] [--params NAMES]
                   [--op NAMES] [--reps N] [--min-time-ms MS] [--cpu N]
                   [--qos CLASS] [--out FILE]

  Times SPHINCS+ and K-SPHINCS+ key generation, signing and verification.
  Defaults: the hashes this CPU runs, sha2,kisa-ref,shimeji,shimeji-batch
  and on x86_64 with AVX2 kisa-simd, frameworks x1,x4,x8, parameter sets
  128f,128s,192f,192s,256f,256s, operations keygen,sign,verify, 20
  repetitions, 20 ms per timed loop, results/<host>-ksphincs-<UTC time>.tsv.
  --cpu and --qos as for bench.

  harness ksphincs-summary FILE [--baseline NAME] [--cpus LIST]
                                [--resamples N]

  As summary, per (parameter set, operation, hash/framework), with the
  speedup over --baseline (default kisa-ref/x1) and over the parameter set
  and operation's fastest KISA series.";

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let result = match args.first().map(String::as_str) {
        Some("bench") => bench::main(&args),
        Some("summary") => summary::main(&args),
        Some("footprint") => footprint::main(&args),
        Some("ksphincs") => ksphincs::main(&args),
        Some("ksphincs-summary") => ksphincs::summary(&args),
        _ => Err(USAGE.to_owned()),
    };
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(err) => {
            eprintln!("{err}");
            ExitCode::FAILURE
        }
    }
}

fn options(
    args: &[String],
    known: &[&str],
) -> Result<(HashMap<String, String>, Vec<String>), String> {
    let mut named = HashMap::new();
    let mut positional = Vec::new();
    let mut args = args.iter();
    while let Some(arg) = args.next() {
        match arg.strip_prefix("--") {
            Some(name) if known.contains(&name) => {
                let value = args
                    .next()
                    .ok_or(format!("--{name} needs a value\n\n{USAGE}"))?;
                named.insert(name.to_owned(), value.clone());
            }
            Some(name) => return Err(format!("unknown option --{name}\n\n{USAGE}")),
            None => positional.push(arg.clone()),
        }
    }
    Ok((named, positional))
}

fn parse_list<T: std::str::FromStr>(list: &str, what: &str) -> Result<Vec<T>, String> {
    list.split(',')
        .map(|item| {
            item.trim()
                .parse()
                .map_err(|_| format!("bad {what}: {item}"))
        })
        .collect()
}
