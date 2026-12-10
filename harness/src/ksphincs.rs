//! `harness ksphincs` times key generation, signing and verification of the
//! SPHINCS+ instances of the `ksphincs` crate, and `harness ksphincs-summary`
//! summarizes its results.

use std::collections::BTreeSet;
use std::fmt::Write as _;
use std::fs::{self, File};
use std::hint::black_box;
use std::io::{BufWriter, Write};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant, SystemTime};

use harness::SplitMix64;
use ksphincs::{Hash, Instance};

use crate::bench::{WARMUP, commit, io, utc};
use crate::counters::{self, Counters};
use crate::summary::{interval, median, median_or_dash, resample};
use crate::{options, parse_list, platform};

const OPERATIONS: [&str; 3] = ["keygen", "sign", "verify"];

const SEED: u64 = 0x4b53_5048_494e_4353;

/// Bytes of the signed message, as in the reference implementation's
/// benchmark.
const MESSAGE: usize = 32;

const CONSTRUCTION: &str = "the sha2 rows are SPHINCS+-SHA2 (round 3.1, simple); \
    the others are K-SPHINCS+, the same construction with LSH-256-256 for SHA-256 \
    and LSH-512-512 for SHA-512, PK.seed padded to their 128- and 256-byte blocks";

/// The message, the key seed and the optrand of an `n`-byte parameter set:
/// the same bytes for every instance.
fn inputs(n: usize) -> [Vec<u8>; 3] {
    let mut rng = SplitMix64::new(SEED);
    [MESSAGE, 3 * n, n].map(|len| {
        let mut bytes = vec![0; len];
        rng.fill(&mut bytes);
        bytes
    })
}

/// One instance with its inputs, a key pair and a signature of the message.
struct Prepared {
    instance: &'static Instance,
    message: Vec<u8>,
    seed: Vec<u8>,
    optrand: Vec<u8>,
    pk: Vec<u8>,
    sk: Vec<u8>,
    sig: Vec<u8>,
}

impl Prepared {
    fn new(instance: &'static Instance) -> Self {
        let [message, seed, optrand] = inputs(instance.params.n);
        let (pk, sk) = instance.keypair(&seed);
        let sig = instance.sign(&sk, &message, &optrand);
        assert!(instance.verify(&sig, &message, &pk), "{}", instance.name());
        Prepared {
            instance,
            message,
            seed,
            optrand,
            pk,
            sk,
            sig,
        }
    }

    #[inline(never)]
    fn time(&mut self, operation: &str, iters: u64) -> Duration {
        let instance = self.instance;
        let start = Instant::now();
        match operation {
            "keygen" => {
                for _ in 0..iters {
                    instance.keypair_into(
                        black_box(&mut self.pk),
                        black_box(&mut self.sk),
                        black_box(&self.seed),
                    );
                }
            }
            "sign" => {
                for _ in 0..iters {
                    instance.sign_into(
                        black_box(&mut self.sig),
                        black_box(&self.sk),
                        black_box(&self.message),
                        black_box(&self.optrand),
                    );
                }
            }
            "verify" => {
                for _ in 0..iters {
                    let valid = instance.verify(
                        black_box(&self.sig),
                        black_box(&self.message),
                        black_box(&self.pk),
                    );
                    assert!(black_box(valid));
                }
            }
            _ => unreachable!(),
        }
        start.elapsed()
    }

    fn calibrate(&mut self, operation: &str, min: Duration) -> u64 {
        let mut iters = 1u64;
        loop {
            let elapsed = self.time(operation, iters);
            if elapsed >= min {
                return iters;
            }
            let scale = min.as_secs_f64() / elapsed.as_secs_f64().max(1e-9);
            iters = (iters as f64 * scale.min(100.0) * 1.05).ceil() as u64;
        }
    }
}

/// Whether shimeji's `finalize_batch` hashes in SIMD lanes, as it does on
/// x86-64 CPUs with AVX2 and on little-endian aarch64.
#[cfg(target_arch = "x86_64")]
fn batches_in_simd() -> bool {
    is_x86_feature_detected!("avx2")
}

#[cfg(not(target_arch = "x86_64"))]
fn batches_in_simd() -> bool {
    cfg!(all(
        target_arch = "aarch64",
        target_feature = "neon",
        target_endian = "little"
    ))
}

/// Whether `instance` is timed: a shimeji-batch instance only where its
/// batches run in SIMD, and only in a framework whose calls fill whole
/// LSH-256 batches, `x4` and `x8` for NEON's four lanes and `x8` for AVX2's
/// eight. LSH-512 batches have half as many lanes, so these frameworks fill
/// them too.
fn timed(instance: &Instance) -> bool {
    instance.hash != Hash::ShimejiBatch
        || (batches_in_simd()
            && instance
                .framework
                .lanes()
                .is_multiple_of(shimeji::lsh256::LANES))
}

/// The hashes of the instances that this CPU runs, in the crate's order:
/// `sha2`, `kisa-ref`, `kisa-simd` on x86-64 CPUs with AVX2, `shimeji` and
/// `shimeji-batch`.
fn hash_names() -> Vec<&'static str> {
    let mut names = Vec::new();
    for instance in ksphincs::instances() {
        let name = instance.hash.name();
        if !names.contains(&name) {
            names.push(name);
        }
    }
    names
}

fn select<'a>(
    opts: &std::collections::HashMap<String, String>,
    name: &str,
    all: &[&'a str],
) -> Result<Vec<&'a str>, String> {
    let Some(list) = opts.get(name) else {
        return Ok(all.to_vec());
    };
    let names: Vec<String> = parse_list(list, name)?;
    names
        .iter()
        .map(|n| {
            all.iter()
                .find(|a| **a == n)
                .copied()
                .ok_or(format!("unknown {name} {n}; one of {}", all.join(",")))
        })
        .collect()
}

pub fn main(args: &[String]) -> Result<(), String> {
    let (opts, rest) = options(
        &args[1..],
        &[
            "hash",
            "framework",
            "params",
            "op",
            "reps",
            "min-time-ms",
            "cpu",
            "qos",
            "out",
        ],
    )?;
    if let Some(arg) = rest.first() {
        return Err(format!("unexpected argument {arg}"));
    }
    let hashes = select(&opts, "hash", &hash_names())?;
    let frameworks = select(&opts, "framework", &["x1", "x4", "x8"])?;
    let sets: Vec<&str> = ksphincs::PARAMS.iter().map(|p| p.name).collect();
    let sets = select(&opts, "params", &sets)?;
    let operations = select(&opts, "op", &OPERATIONS)?;
    let reps: usize = opts
        .get("reps")
        .map_or(Ok(20), |n| n.parse().map_err(|_| "bad --reps"))?;
    let min_ms: u64 = opts
        .get("min-time-ms")
        .map_or(Ok(20), |n| n.parse().map_err(|_| "bad --min-time-ms"))?;
    let cpu: Option<usize> = opts
        .get("cpu")
        .map(|n| n.parse().map_err(|_| "bad --cpu"))
        .transpose()?;

    let selected: Vec<&'static Instance> = ksphincs::instances()
        .filter(|i| {
            timed(i)
                && hashes.contains(&i.hash.name())
                && frameworks.contains(&i.framework.name())
                && sets.contains(&i.params.name)
        })
        .collect();
    if selected.is_empty() {
        return Err("no instance matches the selection".into());
    }

    let placement = platform::place(cpu, opts.get("qos").map(String::as_str))?;
    let counters = Counters::open();
    let counted = match &counters {
        Ok(_) => counters::METHOD.to_owned(),
        Err(err) => format!("none ({err}); cycle and instruction columns are empty"),
    };
    let counters = counters.ok();
    let host = platform::hostname();
    let started = utc(SystemTime::now());
    let path = match opts.get("out") {
        Some(path) => PathBuf::from(path),
        None => {
            let dir = Path::new(env!("CARGO_MANIFEST_DIR"))
                .parent()
                .unwrap()
                .join("results");
            fs::create_dir_all(&dir).map_err(|e| format!("{}: {e}", dir.display()))?;
            dir.join(format!(
                "{host}-ksphincs-{}.tsv",
                started.replace([':', '-'], "")
            ))
        }
    };
    let file = File::create(&path).map_err(|e| format!("{}: {e}", path.display()))?;
    let mut out = BufWriter::new(file);

    let mut header = format!(
        "host: {host}\nos: {}\ncpu: {}\ncommit: {}\nstarted: {started}\ncommand: harness {}\nthread: {placement}\n\
         method: {reps} repetitions per (instance, operation), each one loop of at least {min_ms} ms \
         and at least one call, instance order alternating ABBA within each parameter set and operation, \
         after {} ms of warm-up; each instance signs and verifies the same {MESSAGE}-byte message \
         with keys from the same seed\nconstruction: {CONSTRUCTION}\ncounters: {counted}\n",
        platform::output("uname", &["-srm"]),
        platform::cpu_model(),
        commit(),
        args.join(" "),
        WARMUP.as_millis(),
    );
    header.push_str(ksphincs::BUILD_INFO);
    for line in header.lines() {
        writeln!(out, "# {line}").map_err(io)?;
    }
    writeln!(
        out,
        "hash\tframework\tparams\toperation\trepetition\titerations\tns_per_op\t\
         cycles_per_op\tinstructions_per_op\tcpu\thost"
    )
    .map_err(io)?;

    let min_time = Duration::from_millis(min_ms);
    {
        let mut warm = Prepared::new(selected[0]);
        let deadline = Instant::now() + WARMUP;
        while Instant::now() < deadline {
            warm.time("sign", 1);
        }
    }

    for set in &sets {
        let mut prepared: Vec<Prepared> = selected
            .iter()
            .filter(|i| i.params.name == *set)
            .map(|&i| Prepared::new(i))
            .collect();
        for &operation in &operations {
            let iters: Vec<u64> = prepared
                .iter_mut()
                .map(|p| p.calibrate(operation, min_time))
                .collect();
            eprintln!(
                "{set} {operation}: {}",
                prepared
                    .iter()
                    .map(|p| format!("{}/{}", p.instance.hash.name(), p.instance.framework.name()))
                    .collect::<Vec<_>>()
                    .join(" ")
            );
            for rep in 0..reps {
                let order: Vec<usize> = match rep % 2 {
                    0 => (0..prepared.len()).collect(),
                    _ => (0..prepared.len()).rev().collect(),
                };
                for i in order {
                    let p = &mut prepared[i];
                    let before = counters.as_ref().map(Counters::read);
                    let elapsed = p.time(operation, iters[i]);
                    let after = counters.as_ref().map(Counters::read);
                    let core = platform::current_cpu();
                    let per_op = |n: Option<u64>| {
                        n.map_or(String::new(), |n| {
                            format!("{:.1}", n as f64 / iters[i] as f64)
                        })
                    };
                    let counts = before.zip(after).and_then(|(b, a)| b.until(a));
                    writeln!(
                        out,
                        "{}\t{}\t{set}\t{operation}\t{rep}\t{}\t{:.1}\t{}\t{}\t{core}\t{host}",
                        p.instance.hash.name(),
                        p.instance.framework.name(),
                        iters[i],
                        elapsed.as_nanos() as f64 / iters[i] as f64,
                        per_op(counts.map(|c| c.cycles)),
                        per_op(counts.map(|c| c.instructions)),
                    )
                    .map_err(io)?;
                }
            }
        }
    }
    out.flush().map_err(io)?;
    eprintln!("wrote {}", path.display());
    Ok(())
}

const COLUMNS: [&str; 8] = [
    "hash",
    "framework",
    "params",
    "operation",
    "ns_per_op",
    "cycles_per_op",
    "instructions_per_op",
    "cpu",
];

struct Row {
    series: String,
    cell: (String, String),
    ns: f64,
    cycles: Option<f64>,
    instructions: Option<f64>,
    cpu: usize,
}

fn parse(text: &str) -> Result<Vec<Row>, String> {
    let mut lines = text
        .lines()
        .filter(|line| !line.starts_with('#') && !line.is_empty());
    let header: Vec<&str> = lines.next().ok_or("no header row")?.split('\t').collect();
    let column = |name: &str| {
        header
            .iter()
            .position(|&h| h == name)
            .ok_or(format!("no column {name} in {header:?}"))
    };
    let [
        hash,
        framework,
        params,
        operation,
        ns,
        cycles,
        instructions,
        cpu,
    ] = COLUMNS
        .iter()
        .map(|name| column(name))
        .collect::<Result<Vec<_>, _>>()?
        .try_into()
        .unwrap();
    lines
        .map(|line| {
            let fields: Vec<&str> = line.split('\t').collect();
            let bad = || format!("bad row: {line}");
            if fields.len() != header.len() {
                return Err(bad());
            }
            let counter = |i: usize| match fields[i] {
                "" => Ok(None),
                field => field.parse().map(Some).map_err(|_| bad()),
            };
            Ok(Row {
                series: format!("{}/{}", fields[hash], fields[framework]),
                cell: (fields[params].to_owned(), fields[operation].to_owned()),
                ns: fields[ns].parse().map_err(|_| bad())?,
                cycles: counter(cycles)?,
                instructions: counter(instructions)?,
                cpu: fields[cpu].parse().map_err(|_| bad())?,
            })
        })
        .collect()
}

#[derive(Default)]
struct Series {
    ns: Vec<f64>,
    cycles: Vec<f64>,
    instructions: Vec<f64>,
    cpus: BTreeSet<usize>,
}

/// The series of one parameter set and operation, by hash and framework, in
/// the order of the file.
struct Cell {
    key: (String, String),
    series: Vec<(String, Series)>,
}

pub fn summary(args: &[String]) -> Result<(), String> {
    let (opts, files) = options(&args[1..], &["baseline", "cpus", "resamples"])?;
    let [file] = files.as_slice() else {
        return Err("ksphincs-summary takes one results file".into());
    };
    let baseline = opts.get("baseline").map_or("kisa-ref/x1", String::as_str);
    let cpus: Option<Vec<usize>> = opts
        .get("cpus")
        .map(|list| parse_list(list, "CPU"))
        .transpose()?;
    let resamples: usize = opts
        .get("resamples")
        .map_or(Ok(10_000), |n| n.parse().map_err(|_| "bad --resamples"))?;

    let text = std::fs::read_to_string(file).map_err(|e| format!("{file}: {e}"))?;
    let mut out = String::new();
    for line in text.lines().filter(|line| line.starts_with('#')) {
        writeln!(out, "{line}").unwrap();
    }
    let mut rows = parse(&text)?;
    if let Some(cpus) = &cpus {
        let before = rows.len();
        rows.retain(|row| cpus.contains(&row.cpu));
        writeln!(
            out,
            "# summary: kept {} of {before} repetitions, those that ended on CPUs {cpus:?}",
            rows.len()
        )
        .unwrap();
    }
    writeln!(
        out,
        "# summary: median and 95% bootstrap interval ({resamples} resamples); \
         speedup = {baseline} median / median"
    )
    .unwrap();
    writeln!(
        out,
        "# summary: fastest KISA = median of the parameter set and operation's \
         fastest KISA series (kisa-*) / median\n"
    )
    .unwrap();
    writeln!(
        out,
        "{:<6} {:<7} {:<20} {:>3} {:>11} {:>25} {:>11} {:>11} {:>7} {:>17} {:>12} {:>17}  cpus",
        "params",
        "op",
        "hash/framework",
        "n",
        "ms",
        "95% interval",
        "Mcycles",
        "Minstr",
        "speedup",
        "95% interval",
        "fastest KISA",
        "95% interval"
    )
    .unwrap();

    let mut cells: Vec<Cell> = Vec::new();
    for row in rows {
        let cell = match cells.iter().position(|cell| cell.key == row.cell) {
            Some(i) => &mut cells[i].series,
            None => {
                cells.push(Cell {
                    key: row.cell.clone(),
                    series: Vec::new(),
                });
                &mut cells.last_mut().unwrap().series
            }
        };
        let series = match cell.iter().position(|(name, _)| *name == row.series) {
            Some(i) => &mut cell[i].1,
            None => {
                cell.push((row.series.clone(), Series::default()));
                &mut cell.last_mut().unwrap().1
            }
        };
        series.ns.push(row.ns);
        series.cycles.extend(row.cycles.map(|c| c / 1e6));
        series
            .instructions
            .extend(row.instructions.map(|i| i / 1e6));
        series.cpus.insert(row.cpu);
    }

    let mut rng = SplitMix64::new(0x424f_4f54_5354_5250);
    // The fastest KISA column resamples from a generator of its own, so that
    // the other columns' intervals do not depend on it.
    let mut kisa_rng = SplitMix64::new(0x4b49_5341_4641_5354);
    for Cell {
        key: (set, operation),
        series: cell,
    } in &cells
    {
        let base = cell
            .iter()
            .find(|(name, _)| name == baseline)
            .map(|(_, series)| series);
        let kisa = fastest_kisa(cell);
        for (name, series) in cell {
            let ms: Vec<f64> = series.ns.iter().map(|ns| ns / 1e6).collect();
            let med = median(ms.clone());
            let (lo, hi) = interval(
                (0..resamples)
                    .map(|_| median(resample(&mut rng, &ms)))
                    .collect(),
            );
            let speedup = speedup_over(&mut rng, resamples, base, series, 7);
            let over_kisa = speedup_over(&mut kisa_rng, resamples, kisa, series, 12);
            let cpus: Vec<String> = series.cpus.iter().map(usize::to_string).collect();
            writeln!(
                out,
                "{set:<6} {operation:<7} {name:<20} {:>3} {med:>11.4} {:>25} {:>11} {:>11} {speedup} {over_kisa}  {}",
                ms.len(),
                format!("[{lo:.4}, {hi:.4}]"),
                median_or_dash(&series.cycles),
                median_or_dash(&series.instructions),
                cpus.join(","),
            )
            .unwrap();
        }
    }
    print!("{out}");
    Ok(())
}

/// The cell's KISA series, `kisa-ref` or `kisa-simd` in any framework, with
/// the lowest median time.
fn fastest_kisa(cell: &[(String, Series)]) -> Option<&Series> {
    cell.iter()
        .filter(|(name, _)| name.starts_with("kisa-"))
        .map(|(_, series)| (median(series.ns.clone()), series))
        .min_by(|a, b| a.0.total_cmp(&b.0))
        .map(|(_, series)| series)
}

/// The median time of `base` over that of `series`, `width` wide, and its
/// 95% bootstrap interval, or dashes without a base.
fn speedup_over(
    rng: &mut SplitMix64,
    resamples: usize,
    base: Option<&Series>,
    series: &Series,
    width: usize,
) -> String {
    let Some(base) = base else {
        return format!("{:>width$} {:>17}", "-", "-");
    };
    let point = median(base.ns.clone()) / median(series.ns.clone());
    let (lo, hi) = interval(
        (0..resamples)
            .map(|_| median(resample(rng, &base.ns)) / median(resample(rng, &series.ns)))
            .collect(),
    );
    format!("{point:>width$.3} {:>17}", format!("[{lo:.3}, {hi:.3}]"))
}
