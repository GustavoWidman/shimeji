"""Reduces the committed measurements to the numbers and figures the paper
prints. Run from `nix develop` at the repository root:

    python3 paper/analysis/analyze.py

Reads, for each machine in MACHINES, its benchmark runs:
results/batch/<host>.tsv and results/batch/<host>-<n>.tsv, each with every
implementation the machine runs, shimeji's batches (NEON on the M6, AVX2 on
the i9) and mcrypto with its two-message LSH-256. Also reads the runs in
results/ksphincs/ of each machine that has them, named the same way
(SPHINCS+ and K-SPHINCS+ over KISA's C, on the i9 also KISA's AVX2 code,
and shimeji),
results/efficiency/<host>-<n>.tsv (each machine's efficiency cores),
results/servers/<host>-<n>.tsv (each server in SERVERS),
results/asm-barrier/*.tsv, paper/data/footprint-<host>.json (written by
footprint.py on each machine), results/toolchains/ (stable against nightly
rustc), results/fuzz/ (libFuzzer's final statistics), the earlier M6 run
results/batch/altar-2026-11-30.tsv and the crate's sources in src/ (lines
inside `unsafe`), and writes
paper/data/numbers.json and paper/figures/*.svg.

Medians and 95% percentile-bootstrap intervals follow `harness summary`:
10,000 resamples of a series, and for a ratio of two medians, each series
resampled independently. A series pools the repetitions of all of a
machine's runs. With more than one run, each resample first draws as many
runs as there are, with replacement and the same runs for every series of
the machine, and then the repetitions within each drawn run, so the
intervals hold the differences between runs as well. Speedups compare each machine's `metric`, and
K-SPHINCS+ speedups its `ksphincs` metric: cycles on the M6 and the
servers, time on the i9. The M6 keeps only the repetitions that ran on its two Super cores, 6
and 7, as the runs' summaries do.

Batched entries hash several messages per call and are timed per message:
`shimeji-batch*` and `mcrypto-batch`. They have cells and are compared in
`batch`; everything that compares one-message code (`best`, `geomean`,
`spread`, `derived` and the figure) leaves them out.
"""

import csv
import json
import math
import os
import re
from collections import defaultdict
from pathlib import Path

import matplotlib

matplotlib.use("svg")
import matplotlib.pyplot as plt  # noqa: E402
import numpy as np  # noqa: E402
from matplotlib import font_manager  # noqa: E402
from matplotlib.lines import Line2D  # noqa: E402
from matplotlib.patches import Patch, Rectangle  # noqa: E402
from matplotlib.ticker import FixedLocator, NullLocator  # noqa: E402
from matplotlib.transforms import blended_transform_factory  # noqa: E402

ROOT = Path(__file__).resolve().parents[2]
RESULTS = ROOT / "results"
DATA = ROOT / "paper" / "data"
FIGURES = ROOT / "paper" / "figures"

# `metric` is the series speedups compare. The M6 has no fixed clock, so
# its speedups are ratios of the cycles the core counts; the i9 runs at a
# fixed clock, where time and cycles give the same ratios, and time also
# holds for go-krypto, whose counted cycles miss the time its thread spends
# off the CPU. `ksphincs` is the same choice for K-SPHINCS+.
MACHINES = {
    "m6": {
        "host": "altar",
        "cpus": {6, 7},
        "efficiency_cpus": set(range(6)),
        "metric": "cycles_per_byte",
        "ksphincs": "cycles_per_op",
    },
    "i9": {
        "host": "desktop-nixos",
        "cpus": None,
        "efficiency_cpus": {28},
        "metric": "ns_per_message",
        "ksphincs": "ns_per_op",
    },
}
# Servers, by the host name of their runs in results/servers/.
SERVERS = {"n1": "oracle-2", "zen4": "epyc-9124p", "ampereone": "ampereone"}
# The paper reports one digest per family. The others differ only in IV
# and output length; `spread` below measures how little that changes.
DIGESTS = {"lsh256": "lsh256-256", "lsh512": "lsh512-512"}
FAMILY_DIGESTS = {
    "lsh256": ["lsh256-224", "lsh256-256"],
    "lsh512": ["lsh512-224", "lsh512-256", "lsh512-384", "lsh512-512"],
}
LENGTHS = [16, 64, 256, 1024, 4096, 16384, 1048576]
BLOCK = {"lsh256": 128, "lsh512": 256}
STEPS = {"lsh256": 26, "lsh512": 28}
RESAMPLES = 10_000
# A ratio closer to 1 than this prints with its interval.
CLOSE = 0.05

rng = np.random.default_rng(0x424F4F5453545250)
# The runs each resample draws, per number of runs, shared by every series
# with that many runs so that the two series of a ratio draw the same runs.
RUN_DRAWS = {}


def run_files(kind, host):
    """A machine's runs of one benchmark: results/<kind>/<host>.tsv, then
    results/<kind>/<host>-<n>.tsv."""
    first = RESULTS / kind / f"{host}.tsv"
    return ([first] if first.exists() else []) + sorted((RESULTS / kind).glob(f"{host}-[0-9].tsv"))


def read_runs(paths, cpus=None):
    """The header of the first run, every run's own header and rows, and
    the rows of all runs, each tagged with the index of its run."""
    runs = [read(p, cpus) for p in paths]
    rows = [dict(r, run=j) for j, (_, rr) in enumerate(runs) for r in rr]
    return runs[0][0], runs, rows


class Pooled(np.ndarray):
    """The repetitions of one series over all runs, with the index of the
    run of each in `run`."""

    def __array_finalize__(self, obj):
        self.run = getattr(obj, "run", None)


def pooled(values, runs):
    x = np.asarray(values, dtype=float).view(Pooled)
    x.run = np.asarray(runs)
    return x


def read(path, cpus=None):
    """The header comments as {key: value} and the rows of one result file."""
    header, lines = {}, []
    for line in open(path):
        if line.startswith("# "):
            key, _, value = line[2:].partition(": ")
            header.setdefault(key, value.strip())
        elif line.strip():
            lines.append(line)
    rows = [
        r for r in csv.DictReader(lines, delimiter="\t")
        if cpus is None or int(r["cpu"]) in cpus
    ]
    return header, rows


def series(rows):
    """{(digest, length, implementation): {column: Pooled}}."""
    out = defaultdict(lambda: defaultdict(list))
    for r in rows:
        s = out[(r["digest"], int(r["length"]), r["implementation"])]
        for col in ("ns_per_message", "ns_per_byte", "cycles_per_byte", "instructions_per_byte"):
            s[col].append(float(r[col]))
        s["run"].append(r.get("run", 0))
    return {k: {c: pooled(v, s["run"]) for c, v in s.items() if c != "run"} for k, s in out.items()}


def boot_medians(x):
    """Medians of RESAMPLES resamples of `x`, over its runs when it has more
    than one."""
    run = getattr(x, "run", None)
    x = np.asarray(x)
    labels = [] if run is None else sorted(set(run.tolist()))
    if len(labels) < 2:
        idx = rng.integers(0, len(x), size=(RESAMPLES, len(x)))
        return np.median(x[idx], axis=1)
    groups = [x[run == label] for label in labels]
    k = len(groups)
    if k not in RUN_DRAWS:
        RUN_DRAWS[k] = rng.integers(0, k, size=(RESAMPLES, k))
    drawn = RUN_DRAWS[k]
    width = max(len(g) for g in groups)
    slots = []
    for j in range(k):
        slot = np.full((RESAMPLES, width), np.nan)
        for r, g in enumerate(groups):
            pick = drawn[:, j] == r
            slot[pick, : len(g)] = g[rng.integers(0, len(g), size=(int(pick.sum()), len(g)))]
        slots.append(slot)
    return np.nanmedian(np.concatenate(slots, axis=1), axis=1)


def interval(draws):
    draws = np.sort(draws)
    at = lambda q: float(draws[int(round((len(draws) - 1) * q))])  # noqa: E731
    return at(0.025), at(0.975)


def ratio(base, other):
    """Median of `base` over median of `other`, with a 95% interval."""
    point = float(np.median(base) / np.median(other))
    lo, hi = interval(boot_medians(base) / boot_medians(other))
    return {"ratio": point, "lo": lo, "hi": hi}


def geomean(xs):
    xs = list(xs)
    return math.exp(sum(math.log(x) for x in xs) / len(xs))


def cell(s, length):
    ns = s["ns_per_message"]
    lo, hi = interval(boot_medians(ns))
    cyc = float(np.median(s["cycles_per_byte"]))
    ins = float(np.median(s["instructions_per_byte"]))
    return {
        "n": len(ns),
        "ns": float(np.median(ns)) / length,
        "ns_lo": lo / length,
        "ns_hi": hi / length,
        "cyc": cyc,
        "ins": ins,
        "ipc": ins / cyc,
    }


def is_batched(name):
    """Entries that hash several messages per call and are timed per message:
    shimeji's batches and mcrypto's two-message LSH-256."""
    return name.startswith(("shimeji-batch", "mcrypto-batch"))


def is_other(name):
    """One-message implementations of every project but shimeji."""
    return not name.startswith("shimeji") and not is_batched(name)


def one_message(name):
    """The one-message entry of a batched entry's project: shimeji for
    shimeji-batch*, mcrypto for mcrypto-batch."""
    return name.split("-batch")[0]


def main():
    numbers = {"machines": {}, "cells": {}, "best": {}, "geomean": {}, "spread": {}}
    raw = {}
    for m, spec in MACHINES.items():
        paths = run_files("batch", spec["host"])
        header, runs, rows = read_runs(paths, spec["cpus"])
        _, _, all_rows = read_runs(paths)
        s = series(rows)
        raw[m] = s
        # The clock of each repetition is cycles over time. go-krypto's loop
        # runs inside the Go runtime, which takes the timed thread off the
        # CPU for part of the loop, so its cycles are left out.
        clocks = [
            r["cycles_per_byte"] / r["ns_per_byte"]
            for (d, l, i), r in s.items() if not i.startswith("go-krypto")
        ]
        go_clock = {
            str(length): float(np.median(np.concatenate([
                s[k]["cycles_per_byte"] / s[k]["ns_per_byte"]
                for k in s if k[1] == length and k[2].startswith("go-krypto")
            ])))
            for length in LENGTHS
        }
        numbers["machines"][m] = {
            "header": header,
            "runs": [
                {"file": p.name, "commit": h["commit"][:7], "os": h["os"], "started": h["started"], "repetitions": len(rr)}
                for p, (h, rr) in zip(paths, runs)
            ],
            "repetitions": len(rows),
            "repetitions_all": len(all_rows),
            "reps": int(header["method"].split()[0]),
            "clock_ghz": float(np.median(np.concatenate(clocks))),
            "go_clock_ghz": go_clock,
            # The median clock of each implementation at each length, all
            # digests together: on the M6 it depends on the code.
            "clock_by_impl": {
                i: {
                    str(length): float(np.median(np.concatenate([
                        s[k]["cycles_per_byte"] / s[k]["ns_per_byte"]
                        for k in s if k[1] == length and k[2] == i
                    ])))
                    for length in LENGTHS
                }
                for i in sorted({k[2] for k in s})
            },
            "implementations": sorted({k[2] for k in s}),
        }
        metric = spec["metric"]
        numbers["cells"][m] = {}
        numbers["best"][m] = {}
        numbers["geomean"][m] = {}
        numbers["spread"][m] = {}
        for fam, digest in DIGESTS.items():
            cells = {}
            best = {}
            for length in LENGTHS:
                here = {i: s[(digest, length, i)] for (d, l, i) in s if d == digest and l == length}
                cells[str(length)] = {i: cell(v, length) for i, v in here.items()}
                others = {i: v for i, v in here.items() if is_other(i)}
                name = min(others, key=lambda i: np.median(others[i][metric]))
                second = min(
                    (i for i in others if i != name),
                    key=lambda i: np.median(others[i][metric]),
                )
                best[str(length)] = {
                    "name": name,
                    "second": second,
                    **ratio(others[name][metric], here["shimeji"][metric]),
                    "close": False,
                    "vs_kisa": ratio(here["kisa-ref"][metric], here["shimeji"][metric]),
                    # The same speedup in time, with the clock each ran at.
                    "time_ratio": float(
                        np.median(others[name]["ns_per_message"]) / np.median(here["shimeji"]["ns_per_message"])
                    ),
                }
                b = best[str(length)]
                b["close"] = abs(b["ratio"] - 1) < CLOSE
            numbers["cells"][m][fam] = cells
            numbers["best"][m][fam] = best
            numbers["geomean"][m][fam] = geomean(best[str(length)]["ratio"] for length in LENGTHS)
            # The other digests of the family differ only in IV and output
            # length: the geometric mean of shimeji's ratio to the fastest
            # other implementation, for each digest.
            spread = {}
            for d in FAMILY_DIGESTS[fam]:
                ratios = []
                for length in LENGTHS:
                    here = {i: v for (dd, l, i), v in s.items() if dd == d and l == length}
                    t = {i: np.median(v[metric]) for i, v in here.items()}
                    fastest = min(t[i] for i in t if is_other(i))
                    ratios.append(fastest / t["shimeji"])
                spread[d] = geomean(ratios)
            numbers["spread"][m][fam] = spread

    # Each batched entry per message at each length, over KISA's portable C
    # (vs_kisa), KISA's fastest variant (vs_kisa_best), the fastest
    # one-message implementation of any project (vs_best), its own
    # project's one-message entry (vs_single) and shimeji's (vs_shimeji);
    # the ratios over a chosen entry name it. shimeji counts once in
    # vs_best, as `shimeji`, which runs its fastest code path: the entries
    # that force one path time the same kernel on that path, and the
    # fastest of two equal series is noise. batch_geomean holds each
    # ratio's geometric mean over the lengths.
    numbers["batch"] = {}
    numbers["batch_geomean"] = {}
    for m, s in raw.items():
        metric = MACHINES[m]["metric"]
        numbers["batch"][m] = {}
        numbers["batch_geomean"][m] = {}
        for fam, digest in DIGESTS.items():
            names = sorted({i for (d, l, i) in s if d == digest and is_batched(i)})
            if not names:
                continue
            batch = {}
            for length in LENGTHS:
                t = {i: v[metric] for (d, l, i), v in s.items() if d == digest and l == length}
                kisa = min((i for i in t if i.startswith("kisa")), key=lambda i: np.median(t[i]))
                fastest = min((i for i in t if i == "shimeji" or is_other(i)), key=lambda i: np.median(t[i]))
                batch[str(length)] = {
                    i: {
                        "vs_kisa": ratio(t["kisa-ref"], t[i]),
                        "vs_kisa_best": {"name": kisa, **ratio(t[kisa], t[i])},
                        "vs_best": {"name": fastest, **ratio(t[fastest], t[i])},
                        "vs_single": {"name": one_message(i), **ratio(t[one_message(i)], t[i])},
                        "vs_shimeji": ratio(t["shimeji"], t[i]),
                    }
                    for i in names
                }
            numbers["batch"][m][fam] = batch
            numbers["batch_geomean"][m][fam] = {
                i: {vs: geomean(batch[str(length)][i][vs]["ratio"] for length in LENGTHS) for vs in batch["16"][i]}
                for i in names
            }

    numbers["ksphincs"] = ksphincs()
    numbers["efficiency"] = efficiency()
    numbers["barrier"] = barrier()
    # The known-answer vectors tests/kat.rs checks.
    kat = {
        f.name: sum(line.startswith("Digest:") for line in f.read_text().splitlines())
        for f in sorted((ROOT / "refs" / "kat").glob("*.txt"))
    }
    numbers["kat"] = {"files": kat, "total": sum(kat.values())}
    numbers["fuzz"] = fuzz()
    numbers["footprint"] = {
        m: json.loads((DATA / f"footprint-{spec['host']}.json").read_text())
        for m, spec in MACHINES.items()
    }
    numbers["derived"] = derived(numbers)
    numbers["toolchains"] = toolchains()
    numbers["rerun"] = rerun()
    numbers["language"] = language(numbers)
    numbers["unsafe"] = unsafe_lines()
    numbers["relative"] = relative(numbers)
    numbers["instructions"] = instructions(numbers)
    # Last, so that their draws leave the other intervals as they are.
    numbers["servers"] = servers()
    numbers["ksphincs"].update(ksphincs({
        m: {"host": host, "cpus": None, "ksphincs": "cycles_per_op"} for m, host in SERVERS.items()
    }))
    DATA.mkdir(parents=True, exist_ok=True)
    (DATA / "numbers.json").write_text(json.dumps(numbers, indent=1, sort_keys=True) + "\n")
    figures(numbers)


def derived(numbers):
    """Per-block and per-step quantities the implementation section uses:
    instructions per block from the counters at 1 MiB, cycles per step, and
    instruction counts of the block functions from footprint.py."""
    out = {}
    for m in MACHINES:
        out[m] = {}
        for fam in DIGESTS:
            cells = numbers["cells"][m][fam]["1048576"]
            out[m][fam] = {
                i: {
                    "ins_block": c["ins"] * BLOCK[fam],
                    "cyc_block": c["cyc"] * BLOCK[fam],
                    "ins_step": c["ins"] * BLOCK[fam] / STEPS[fam],
                    "cyc_step": c["cyc"] * BLOCK[fam] / STEPS[fam],
                }
                for i, c in cells.items() if not is_batched(i)
            }
    return out


def ksphincs(machines=MACHINES):
    """K-SPHINCS+ on each of `machines` with runs in results/ksphincs/, keyed by
    machine: for each parameter set and operation, the median cycles, time
    and instructions of every instance (provider and framework), and the
    speedup of each shimeji instance, in the machine's `ksphincs` metric,
    over KISA's C with one message per call (vs_kisa) and over KISA's
    fastest instance in any framework and with any KISA provider
    (vs_kisa_best, which names it). `per_run` gives each run on its own:
    its median clock and the vs_kisa_best point estimates of every
    shimeji instance."""
    columns = {"cyc": "cycles_per_op", "ns": "ns_per_op", "ins": "instructions_per_op"}
    out = {}
    for m, spec in machines.items():
        paths = run_files("ksphincs", spec["host"])
        if not paths:
            continue
        header, runs, rows = read_runs(paths, spec["cpus"])
        _, _, all_rows = read_runs(paths)
        cells = defaultdict(lambda: defaultdict(list))
        for r in rows:
            k = (r["params"], r["operation"], f'{r["hash"]}/{r["framework"]}')
            for c in columns.values():
                cells[k][c].append(float(r[c]))
            cells[k]["run"].append(r["run"])
        cells = {k: {c: pooled(v, s["run"]) for c, v in s.items() if c != "run"} for k, s in cells.items()}
        metric = spec["ksphincs"]
        o_m = out[m] = {
            "header": header,
            "runs": [
                {"file": p.name, "commit": h["commit"][:7], "started": h["started"], "repetitions": len(rr)}
                for p, (h, rr) in zip(paths, runs)
            ],
            "repetitions": len(rows),
            "repetitions_all": len(all_rows),
            "metric": metric,
            "sets": {},
        }
        for (params, op, inst), s in sorted(cells.items()):
            o = o_m["sets"].setdefault(params, {}).setdefault(op, {"cells": {}, "vs_kisa": {}, "vs_kisa_best": {}})
            o["cells"][inst] = {short: float(np.median(s[c])) for short, c in columns.items()}
        o_m["per_run"] = []
        for j in range(len(runs)):
            mine = {k: {c: v[c][v[c].run == j] for c in v} for k, v in cells.items()}
            per = {
                "ghz": float(np.median(np.concatenate([v["cycles_per_op"] / v["ns_per_op"] for v in mine.values()]))),
                "sets": {},
            }
            for (params, op, inst) in mine:
                if not inst.startswith("shimeji"):
                    continue
                t = {i: np.median(mine[(params, op, i)][metric]) for (p_, o_, i) in mine if p_ == params and o_ == op}
                kisa = min((i for i in t if i.startswith("kisa")), key=lambda i: t[i])
                per["sets"].setdefault(params, {}).setdefault(op, {})[inst] = float(t[kisa] / t[inst])
            o_m["per_run"].append(per)
        for params, ops in o_m["sets"].items():
            for op, o in ops.items():
                t = {inst: cells[(params, op, inst)][metric] for inst in o["cells"]}
                kisa = min((i for i in t if i.startswith("kisa")), key=lambda i: np.median(t[i]))
                for inst in sorted(t):
                    if inst.startswith("shimeji"):
                        o["vs_kisa"][inst] = ratio(t["kisa-ref/x1"], t[inst])
                        o["vs_kisa_best"][inst] = {"name": kisa, **ratio(t[kisa], t[inst])}
    return out


def efficiency():
    """Each machine's efficiency cores: the runs in results/efficiency/, made
    with `harness bench --qos background` on the M6, which keeps the thread on
    CPUs 0 to 5, and with `harness bench --cpu 28` on the i9. Per machine,
    family and length, in cycles, with the repetitions of all runs: the
    speedup of shimeji's default code over KISA's C (vs_kisa), over the
    fastest other one-message implementation (vs_best, which names it) and
    over its own portable variant (technique), the speedup of the portable
    variant over KISA's C (rust_vs_c), the speedup of each batch over KISA's
    C (batch), and every implementation's instructions per cycle; then the
    geometric means of the speedups over the lengths, and of each batch's
    over shimeji's default code (batch_vs_shimeji) and over KISA's fastest
    code at each length (batch_vs_kisa_best)."""
    return {m: core_runs("efficiency", spec["host"], spec["efficiency_cpus"]) for m, spec in MACHINES.items()}


def servers():
    """The same as `efficiency` for each server in SERVERS, from the runs in
    results/servers/, and on x86-64 the speedups of one implementation over
    another that show what the lane-crossing permutes cost (`over`)."""
    out = {}
    for m, host in SERVERS.items():
        out[m] = core_runs("servers", host)
        for fam in DIGESTS:
            per = out[m][fam]["lengths"]
            pairs = [(v + "-avx2", v + "-ssse3") for v in ("kisa", "lsh-simd", "shimeji")] + [
                ("shimeji", "shimeji-ssse3"), ("shimeji", "kisa-avx2"), ("shimeji", "kisa-ssse3"),
            ]
            out[m][fam]["over"] = {
                f"{a}/{b}": geomean(c["cyc"][b] / c["cyc"][a] for c in per.values())
                for a, b in pairs
                if all(a in c["cyc"] and b in c["cyc"] for c in per.values())
            }
    return out


def core_runs(kind, host, cpus=None):
    """The runs results/<kind>/<host>-<n>.tsv of one kind of core, reduced as
    `efficiency` describes."""
    paths = run_files(kind, host)
    header, runs, rows = read_runs(paths, cpus)
    _, _, all_rows = read_runs(paths)
    s = series(rows)
    cyc = "cycles_per_byte"
    out = {
        "header": header,
        "runs": [
            {"file": p.name, "commit": h["commit"][:7], "started": h["started"], "repetitions": len(rr)}
            for p, (h, rr) in zip(paths, runs)
        ],
        "repetitions": len(rows),
        "repetitions_all": len(all_rows),
        "clock_ghz": float(np.median(np.concatenate([
            v[cyc] / v["ns_per_byte"] for k, v in s.items() if not k[2].startswith("go-krypto")
        ]))),
    }
    for fam, digest in DIGESTS.items():
        lengths = sorted({l for (d, l, i) in s if d == digest})
        if not lengths:
            continue
        per = {}
        for length in lengths:
            t = {i: v for (d, l, i), v in s.items() if d == digest and l == length}
            fastest = min((i for i in t if is_other(i)), key=lambda i: np.median(t[i][cyc]))
            c = {
                "vs_kisa": ratio(t["kisa-ref"][cyc], t["shimeji"][cyc]),
                "vs_best": {"name": fastest, **ratio(t[fastest][cyc], t["shimeji"][cyc])},
                "batch": {i: ratio(t["kisa-ref"][cyc], t[i][cyc]) for i in sorted(t) if i.startswith("shimeji-batch")},
                "ipc": {i: float(np.median(v["instructions_per_byte"]) / np.median(v[cyc])) for i, v in sorted(t.items())},
                "cyc": {i: float(np.median(v[cyc])) for i, v in sorted(t.items())},
            }
            if "shimeji-portable" in t:
                c["technique"] = ratio(t["shimeji-portable"][cyc], t["shimeji"][cyc])
                c["rust_vs_c"] = ratio(t["kisa-ref"][cyc], t["shimeji-portable"][cyc])
            per[str(length)] = c
        first = per[str(lengths[0])]
        out[fam] = {
            "lengths": per,
            "geomean": {
                **{k: geomean(per[str(l)][k]["ratio"] for l in lengths) for k in ("vs_kisa", "vs_best", "technique", "rust_vs_c") if k in first},
                "batch": {i: geomean(per[str(l)]["batch"][i]["ratio"] for l in lengths) for i in first["batch"]},
                "batch_vs_shimeji": {i: geomean(per[str(l)]["cyc"]["shimeji"] / per[str(l)]["cyc"][i] for l in lengths) for i in first["batch"]},
                "batch_vs_kisa_best": {i: geomean(min(v for k, v in per[str(l)]["cyc"].items() if k.startswith("kisa")) / per[str(l)]["cyc"][i] for l in lengths) for i in first["batch"]},
            },
        }
    return out


def barrier():
    """Cycles per byte of the LSH-512 AVX2 kernel without the empty `asm!`
    over those with it, per length, with 95% intervals."""
    groups = defaultdict(lambda: defaultdict(list))
    for path in sorted((RESULTS / "asm-barrier").glob("*.tsv")):
        variant = path.name.split("-")[0]
        _, rows = read(path)
        for r in rows:
            groups[variant][int(r["length"])].append(
                (float(r["cycles_per_byte"]), float(r["instructions_per_byte"]))
            )
    out = {}
    for length in sorted(groups["with"]):
        w = np.array(groups["with"][length])
        o = np.array(groups["without"][length])
        out[str(length)] = {
            "n": len(w),
            **ratio(o[:, 0], w[:, 0]),
            "cyc_with": float(np.median(w[:, 0])),
            "cyc_without": float(np.median(o[:, 0])),
            "ins_with": float(np.median(w[:, 1])),
            "ins_without": float(np.median(o[:, 1])),
        }
    return out


def toolchains():
    """The same harness built by stable and by nightly rustc and run
    alternately, results/toolchains/<host>-<toolchain>-<n>.tsv. Per machine,
    family and implementation: the stable build's instructions per byte over
    the nightly build's (lowest and highest over the lengths), and the
    stable build's speed relative to the nightly build's in cycles, as a
    geometric mean over the lengths with the lowest and highest length.
    KISA's C, which clang compiles the same way for both builds, shows how
    far two builds of identical code differ from run to run."""
    out = {}
    for m, spec in MACHINES.items():
        runs = {}
        for tc in ("nightly", "stable"):
            paths = sorted((RESULTS / "toolchains").glob(f"{spec['host']}-{tc}-*.tsv"))
            if not paths:
                break
            rows = []
            for path in paths:
                header, r = read(path, spec["cpus"])
                rows += r
            runs[tc] = {"rustc": header["rustc"], "series": series(rows), "files": len(paths)}
        if len(runs) < 2:
            continue
        n, s = runs["nightly"]["series"], runs["stable"]["series"]
        fams = {}
        for fam, digest in DIGESTS.items():
            fams[fam] = {}
            for name in sorted({k[2] for k in n if k[0] == digest}):
                ins = [
                    float(np.median(s[(digest, l, name)]["instructions_per_byte"]) / np.median(n[(digest, l, name)]["instructions_per_byte"]))
                    for l in LENGTHS
                ]
                speed = [
                    float(np.median(n[(digest, l, name)]["cycles_per_byte"]) / np.median(s[(digest, l, name)]["cycles_per_byte"]))
                    for l in LENGTHS
                ]
                fams[fam][name] = {
                    "ins_lo": min(ins), "ins_hi": max(ins),
                    "speed": geomean(speed), "speed_lo": min(speed), "speed_hi": max(speed),
                    "n": min(len(s[(digest, l, name)]["cycles_per_byte"]) for l in LENGTHS),
                }
        out[m] = {
            "rustc": {tc: runs[tc]["rustc"] for tc in runs},
            "files": runs["nightly"]["files"],
            **fams,
        }
    return out


def rerun():
    """Each M6 run on its own: the runs of the benchmark, then an earlier run
    of code whose aarch64 paths are those of the others,
    results/batch/altar-2026-11-30.tsv. Per run, the median clock over all
    repetitions and shimeji's geometric-mean speedup over KISA's C for one
    message; across the runs, the largest relative difference from the first
    run in the instructions per byte of the series those speedups compare.
    `i9` holds the same for the i9, see `rerun_i9`."""
    spec = MACHINES["m6"]
    paths = run_files("batch", spec["host"]) + [RESULTS / "batch" / "altar-2026-11-30.tsv"]
    runs, all_series = [], []
    for path in paths:
        header, rows = read(path, spec["cpus"])
        s = series(rows)
        all_series.append(s)
        runs.append({
            "file": path.name,
            "commit": header["commit"][:7],
            "ghz": float(np.median([float(r["cycles_per_byte"]) / float(r["ns_per_byte"]) for r in rows])),
            **{
                fam: geomean(
                    np.median(s[(digest, l, "kisa-ref")]["cycles_per_byte"]) / np.median(s[(digest, l, "shimeji")]["cycles_per_byte"])
                    for l in LENGTHS
                )
                for fam, digest in DIGESTS.items()
            },
        })
    first = all_series[0]
    keys = [(digest, l, name) for digest in DIGESTS.values() for l in LENGTHS for name in ("shimeji", "kisa-ref")]
    return {
        "runs": runs[:-1],
        "earlier": runs[-1],
        "ins_diff": max(
            abs(float(np.median(other[k]["instructions_per_byte"]) / np.median(first[k]["instructions_per_byte"])) - 1)
            for other in all_series[1:] for k in keys
        ),
        "i9": rerun_i9(),
    }


def rerun_i9():
    """Each i9 run on its own: shimeji's geometric-mean speedup over the
    fastest other implementation at each length, in time, and the largest
    relative difference between two runs' medians of shimeji's default code,
    over both reported digests and every length."""
    spec = MACHINES["i9"]
    metric = spec["metric"]
    paths = run_files("batch", spec["host"])
    runs, medians = [], []
    for path in paths:
        header, rows = read(path, spec["cpus"])
        t = {k: float(np.median(v[metric])) for k, v in series(rows).items()}
        medians.append(t)
        runs.append({
            "file": path.name,
            "commit": header["commit"][:7],
            **{
                fam: geomean(
                    min(v for (d, l2, i), v in t.items() if d == digest and l2 == l and is_other(i)) / t[(digest, l, "shimeji")]
                    for l in LENGTHS
                )
                for fam, digest in DIGESTS.items()
            },
        })
    own = [[t[(digest, l, "shimeji")] for t in medians] for digest in DIGESTS.values() for l in LENGTHS]
    return {"runs": runs, "own_diff": max(max(x) / min(x) - 1 for x in own)}


def fuzz():
    """Executions of each fuzz target on each machine, from libFuzzer's final
    statistics, and the longest time one target ran, in seconds. A run that
    ended early on a finding prints no `Done` line and fails here."""
    out = {"total": 0, "seconds": 0}
    for m, spec in MACHINES.items():
        out[m] = {}
        for target in ("stream", "batch"):
            text = (RESULTS / "fuzz" / f"{spec['host']}-{target}.txt").read_text()
            runs, seconds = map(int, re.search(r"^Done (\d+) runs in (\d+) second", text, re.M).groups())
            out[m][target] = runs
            out["total"] += runs
            out["seconds"] = max(out["seconds"], seconds)
    return out


def language(numbers):
    """Per machine and family, geometric means over the lengths, in the
    machine's metric: shimeji's portable variant over KISA's portable C,
    which use the same technique in two languages, and shimeji's default
    code over its portable variant, the same language with two techniques."""
    out = {}
    for m, spec in MACHINES.items():
        key = "cyc" if spec["metric"] == "cycles_per_byte" else "ns"
        cells = numbers["cells"][m]
        out[m] = {
            fam: {
                "rust_vs_c": geomean(cells[fam][str(l)]["kisa-ref"][key] / cells[fam][str(l)]["shimeji-portable"][key] for l in LENGTHS),
                "technique": geomean(cells[fam][str(l)]["shimeji-portable"][key] / cells[fam][str(l)]["shimeji"][key] for l in LENGTHS),
            }
            for fam in DIGESTS
        }
    return out


def unsafe_lines():
    """Lines of code in src/, without blank and comment lines, and those of
    them inside `unsafe` blocks and functions, per file and in total."""
    files, total, inside = {}, 0, 0
    for path in sorted((ROOT / "src").rglob("*.rs")):
        text = path.read_text()
        lines = text.split("\n")
        code = {i for i, l in enumerate(lines) if l.strip() and not l.strip().startswith("//")}
        covered = set()
        for match in re.finditer(r"\bunsafe\s+(?:fn\b[^{;]*)?\{", text):
            depth = 0
            for end in range(match.end() - 1, len(text)):
                depth += {"{": 1, "}": -1}.get(text[end], 0)
                if depth == 0:
                    break
            first, last = text.count("\n", 0, match.start()), text.count("\n", 0, end)
            covered |= code & set(range(first, last + 1))
        files[str(path.relative_to(ROOT))] = {"code": len(code), "unsafe": len(covered)}
        total += len(code)
        inside += len(covered)
    return {"files": files, "code": total, "unsafe": inside}


# Names the paper uses for each registry entry.
LABELS = {
    "shimeji": "shimeji",
    "shimeji-portable": "shimeji, portable",
    "shimeji-ssse3": "shimeji, SSSE3",
    "shimeji-avx2": "shimeji, AVX2",
    "kisa-ref": "KISA C",
    "kisa-neon": "KISA NEON",
    "kisa-sse2": "KISA SSE2",
    "kisa-ssse3": "KISA SSSE3",
    "kisa-avx2": "KISA AVX2",
    "lsh-simd-sse2": "Kim et al. SSE2",
    "lsh-simd-ssse3": "Kim et al. SSSE3",
    "lsh-simd-avx2": "Kim et al. AVX2",
    "pbkdf2-lsh-sse2": "Choi–Seo SSE2",
    "cryptopp-ref": "Crypto++",
    "cryptopp-avx2": "Crypto++ AVX2",
    "digestpp": "digestpp",
    "lsh256-rs": "lsh256 crate",
    "allcrypt": "allcrypt",
    "go-krypto-neon": "go-krypto NEON",
    "go-krypto-ssse3": "go-krypto SSSE3",
    "go-krypto-avx2": "go-krypto AVX2",
    "mcrypto": "mcrypto",
}

def plot_style():
    fonts = Path(os.environ["TYPST_FONT_PATHS"]) / "opentype"
    for f in fonts.glob("texgyretermes-*.otf"):
        font_manager.fontManager.addfont(str(f))
    plt.rcParams.update({
        "font.family": "TeX Gyre Termes",
        "font.size": 7,
        "axes.linewidth": 0.5,
        "axes.titlesize": 7,
        "xtick.major.width": 0.5,
        "ytick.major.width": 0.5,
        "lines.markersize": 3,
        "svg.fonttype": "none",
        "svg.hashsalt": "shimeji",
        "legend.fontsize": 6.5,
        "legend.frameon": False,
    })
    FIGURES.mkdir(parents=True, exist_ok=True)


def frame(ax):
    ax.tick_params(length=2, pad=1.5)
    ax.set_axisbelow(True)
    for side in ("top", "right"):
        ax.spines[side].set_visible(False)


MACHINE_NAMES = {"m6": "Apple M6", "i9": "i9-13900K"}
FAMILY_NAMES = {"lsh256": "LSH-256", "lsh512": "LSH-512"}


def relative(numbers):
    """The speed of every other one-message implementation relative to
    shimeji's in the machine's metric, the time or cycles of shimeji over
    its own, as the geometric mean, the lowest and the highest over the
    lengths."""
    out = {}
    for m in MACHINES:
        key = "cyc" if MACHINES[m]["metric"] == "cycles_per_byte" else "ns"
        out[m] = {}
        for fam in DIGESTS:
            cells = numbers["cells"][m][fam]
            out[m][fam] = {}
            for name in cells["16"]:
                if is_other(name):
                    r = [cells[str(n)]["shimeji"][key] / cells[str(n)][name][key] for n in LENGTHS]
                    out[m][fam][name] = {"geomean": geomean(r), "lo": min(r), "hi": max(r)}
    return out


def relative_speed(numbers, m):
    """The rows of the speed figure for a machine, (label, {family:
    (geometric mean, lowest, highest)}), fastest first by the mean over the
    families. go-krypto has SSSE3 code only for LSH-256 and AVX2 code only
    for LSH-512, so its two i9 entries share a row."""
    found = {}
    for fam, imps in numbers["relative"][m].items():
        for name, r in imps.items():
            label = "go-krypto" if m == "i9" and name.startswith("go-krypto") else LABELS[name]
            found.setdefault(label, {})[fam] = (r["geomean"], r["lo"], r["hi"])
    order = sorted(found, key=lambda k: -geomean(v[0] for v in found[k].values()))
    return [(k, found[k]) for k in order]


# Code paths of the instruction figure, per machine. Every code path left
# out is slower than KISA's fastest code on the machine, which the paper
# checks. go-krypto takes its SSSE3 code for LSH-256 and its AVX2 code for
# LSH-512 on the i9.
INSTRUCTION_ROWS = {
    "m6": ["shimeji", "shimeji-portable", "kisa-ref", "kisa-neon", "go-krypto-neon", "mcrypto"],
    "i9": ["shimeji", "shimeji-ssse3", "kisa-ssse3", "kisa-avx2", "lsh-simd-ssse3", "lsh-simd-avx2", "go-krypto", "mcrypto"],
}


def instructions(numbers):
    """For each code path of the instruction figure, its instructions per
    byte and per cycle on a 1 MiB message and its speed relative to
    shimeji's in the machine's metric."""
    out = {}
    for m in MACHINES:
        key = "cyc" if MACHINES[m]["metric"] == "cycles_per_byte" else "ns"
        out[m] = {}
        for fam in DIGESTS:
            cells = numbers["cells"][m][fam]["1048576"]
            out[m][fam] = {}
            for row in INSTRUCTION_ROWS[m]:
                name = row
                if row == "go-krypto":
                    name = "go-krypto-ssse3" if fam == "lsh256" else "go-krypto-avx2"
                c = cells[name]
                out[m][fam][name] = {
                    "ipb": c["ins"],
                    "ipc": c["ipc"],
                    "speed": cells["shimeji"][key] / c[key],
                }
    return out


# Axes of the instruction figure per machine, and the instructions per cycle
# of its guide curves.
INSTRUCTION_AXES = {
    "m6": {"x": (5, 40), "y": (0.35, 1.07), "xticks": [8, 16, 32], "yticks": [0.4, 0.6, 0.8, 1], "ipc": [2, 4, 8]},
    "i9": {"x": (2.2, 16), "y": (0.64, 1.06), "xticks": [4, 8, 16], "yticks": [0.7, 0.8, 0.9, 1], "ipc": [1.5, 2, 3, 4]},
}
# Labels of the instruction figure: the code path a label sits beside, its
# text (one label can name a cluster of points), its offset from the point
# in points and its horizontal alignment.
INSTRUCTION_LABELS = {
    ("m6", "lsh256"): [
        ("shimeji", "shimeji, hybrid", -4.5, 0, "right"),
        ("kisa-ref", "KISA C", 0, 6, "center"),
        ("shimeji-portable", "shimeji, portable", -1, -6, "center"),
        ("mcrypto", "mcrypto", 0, 6, "center"),
        ("kisa-neon", "KISA, go-krypto NEON", 4.5, 0, "left"),
    ],
    ("m6", "lsh512"): [
        ("shimeji", "shimeji, hybrid", 4.5, 0, "left"),
        ("kisa-ref", "KISA C", 4.5, 0, "left"),
        ("shimeji-portable", "shimeji, portable", 4.5, -1.5, "left"),
        ("mcrypto", "mcrypto", 0, 6, "center"),
        ("kisa-neon", "KISA, go-krypto\nNEON", 6.5, -2, "left"),
    ],
    ("i9", "lsh256"): [
        ("shimeji", "shimeji, AVX2", -4, 0.5, "right"),
        ("shimeji-ssse3", "shimeji, SSSE3", 4, 0.5, "left"),
        ("lsh-simd-ssse3", "Kim et al. SSSE3", -4, 0, "right"),
        ("go-krypto-ssse3", "go-krypto, KISA SSSE3", 4.5, -1, "left"),
        ("kisa-avx2", "KISA, Kim et al.\nAVX2, mcrypto", 4.5, 2, "left"),
    ],
    ("i9", "lsh512"): [
        ("shimeji", "shimeji, AVX2", 0, 6, "center"),
        ("go-krypto-avx2", "go-krypto", 4.5, 1, "left"),
        ("kisa-avx2", "KISA AVX2", 5, -2.5, "left"),
        ("lsh-simd-avx2", "Kim et al.\nAVX2", -4, 0, "right"),
        ("mcrypto", "mcrypto", 0, -5, "center"),
        ("lsh-simd-ssse3", "Kim et al. SSSE3", -3.5, 0, "right"),
        ("kisa-ssse3", "KISA SSSE3", -3.5, 0, "right"),
        ("shimeji-ssse3", "shimeji, SSSE3", -3.5, 0, "right"),
    ],
}
GUIDE = "#bdbdbd"
LEAD = "#e6e6e6"


def instruction_figure(numbers):
    """Figure: each code path's speed relative to shimeji's against its
    instructions per byte on a 1 MiB message, over curves of equal
    instructions per cycle and a band from the fastest other code up to
    shimeji."""
    fig, axes = plt.subplots(2, 2, figsize=(3.5, 3.2))
    for r, m in enumerate(MACHINES):
        spec = INSTRUCTION_AXES[m]
        (x0, x1), (y0, y1) = spec["x"], spec["y"]
        for c, fam in enumerate(DIGESTS):
            ax = axes[r][c]
            pts = numbers["instructions"][m][fam]
            assert all(x0 < p["ipb"] < x1 and y0 < p["speed"] < y1 for p in pts.values())
            ax.set_xscale("log")
            ax.set_xlim(x0, x1)
            ax.set_ylim(y0, y1)
            best = max(p["speed"] for i, p in pts.items() if not i.startswith("shimeji"))
            ax.axhspan(best, 1, color=LEAD, linewidth=0, zorder=0)
            # A code path at k instructions per cycle runs at shimeji's
            # cycles per byte times k over its own instructions per byte.
            ours = pts["shimeji"]["ipb"] / pts["shimeji"]["ipc"]
            xs = np.geomspace(x0, x1, 80)
            for k in spec["ipc"]:
                ax.plot(xs, ours * k / xs, color=GUIDE, linewidth=0.5, zorder=1)
                top = ours * k / y1
                if x0 < top < x1:
                    ax.text(top, y1, f"{k:g}", fontsize=5, color="#7a7a7a", ha="center", va="bottom")
                else:
                    # Clear of the tick labels, just right of the curve.
                    at = x0 * 1.12
                    ax.text(at, ours * k / at, f" {k:g}", fontsize=5, color="#7a7a7a", ha="left", va="bottom")
            for i, p in pts.items():
                own = i.startswith("shimeji")
                ax.plot(p["ipb"], p["speed"], "o", color="black" if own else "#8a8a8a",
                        markerfacecolor="black" if own else "white", markersize=3.4,
                        markeredgewidth=0.7, zorder=3)
            for i, text, dx, dy, ha in INSTRUCTION_LABELS[(m, fam)]:
                ax.annotate(text, (pts[i]["ipb"], pts[i]["speed"]), xytext=(dx, dy),
                            textcoords="offset points", fontsize=5.5, ha=ha, va="center",
                            zorder=4, linespacing=1.0)
            ax.xaxis.set_major_locator(FixedLocator(spec["xticks"]))
            ax.xaxis.set_minor_locator(NullLocator())
            ax.xaxis.set_major_formatter(matplotlib.ticker.FormatStrFormatter("%g"))
            ax.yaxis.set_major_locator(FixedLocator(spec["yticks"]))
            ax.yaxis.set_major_formatter(matplotlib.ticker.FormatStrFormatter("%g"))
            ax.set_title(f"{MACHINE_NAMES[m]}, {FAMILY_NAMES[fam]}", pad=8)
            frame(ax)
            if c == 0:
                ax.set_ylabel("Speed relative to shimeji")
            if r == 1:
                ax.set_xlabel("Instructions per byte")
    handles = [Line2D([], [], color=GUIDE, linewidth=0.5), Patch(color=LEAD, linewidth=0)]
    fig.legend(handles, ["Equal instructions per cycle", "Lead over the fastest other code"],
               loc="upper center", ncol=2, handlelength=1.8, columnspacing=1.2)
    fig.tight_layout(pad=0.2, h_pad=0.5, w_pad=0.8, rect=(0, 0, 1, 0.94))
    fig.savefig(FIGURES / "instructions.svg", metadata={"Date": None})
    plt.close(fig)


def speed_figure(numbers):
    """Figure: the speed of every other implementation relative to
    shimeji's, one panel per machine and family."""
    rows = {m: relative_speed(numbers, m) for m in MACHINES}
    fig, axes = plt.subplots(
        2, 2, figsize=(3.5, 3.3), sharex=True,
        gridspec_kw={"height_ratios": [len(rows[m]) + 1.2 for m in MACHINES]},
    )
    for r, m in enumerate(MACHINES):
        labels = [k for k, _ in rows[m]]
        for c, fam in enumerate(DIGESTS):
            ax = axes[r][c]
            for y, (_, fams) in enumerate(rows[m]):
                if fam not in fams:
                    ax.text(1.05, y, "–", va="center", ha="left", fontsize=5.5)
                    continue
                g, lo, hi = fams[fam]
                ax.barh(y, g, height=0.62, color="#c8c8c8", linewidth=0)
                ax.plot([lo, hi], [y, y], color="#3a3a3a", linewidth=0.6, solid_capstyle="butt")
                ax.text(1.05, y, f"{g:.2f}", va="center", ha="left", fontsize=5.5)
            ax.axvline(1, color="black", linewidth=0.8)
            ax.set_ylim(len(labels) - 0.5, -0.7)
            ax.set_yticks(range(len(labels)))
            ax.set_yticklabels(labels if c == 0 else [])
            ax.set_xlim(0, 1.27)
            ax.xaxis.set_major_locator(FixedLocator([0, 0.25, 0.5, 0.75, 1]))
            ax.xaxis.set_major_formatter(matplotlib.ticker.FormatStrFormatter("%g"))
            ax.grid(True, axis="x", color="#e0e0e0", linewidth=0.4)
            ax.set_title(f"{MACHINE_NAMES[m]}, {FAMILY_NAMES[fam]}", pad=2)
            frame(ax)
            ax.tick_params(axis="y", length=0)
            ax.spines["left"].set_visible(False)
    for ax in axes[1]:
        ax.set_xlabel("Speed relative to shimeji")
    fig.tight_layout(pad=0.2, h_pad=0.5, w_pad=0.4)
    fig.savefig(FIGURES / "relative-speed.svg", metadata={"Date": None})
    plt.close(fig)


# Series of the batch figure: family, entry per machine, label and style.
BATCH_SERIES = [
    ("lsh256", {"m6": "shimeji-batch", "i9": "shimeji-batch"}, "shimeji, LSH-256",
     dict(color="black", marker="o", markerfacecolor="black", linewidth=1.0)),
    ("lsh512", {"m6": "shimeji-batch-xar", "i9": "shimeji-batch"}, "shimeji, LSH-512",
     dict(color="black", marker="s", markerfacecolor="black", markersize=2.7, linewidth=1.0)),
    ("lsh256", {"m6": "mcrypto-batch", "i9": "mcrypto-batch"}, "mcrypto, LSH-256",
     dict(color="#8a8a8a", marker="o", markerfacecolor="white", linewidth=0.8)),
]
# Where the batch figure names each series in the M6 panel: the length
# index the label sits over and its offset above the line in points.
BATCH_LABELS = {"shimeji, LSH-256": (2.5, 5), "shimeji, LSH-512": (4.5, 6), "mcrypto, LSH-256": (4.5, 3)}


def batch_figure(numbers):
    """Figure: the speedup per message of shimeji's batches and of
    mcrypto's two-message LSH-256 over KISA's fastest code, by length.
    The lengths up to 16 KiB step by a factor of four and sit evenly
    spaced; 1 MiB sits past a break in the axis."""
    xs = list(range(len(LENGTHS) - 1)) + [len(LENGTHS) - 0.3]
    cut = (xs[-2] + xs[-1]) / 2
    fig, axes = plt.subplots(1, 2, figsize=(3.5, 1.7), sharey=True)
    for ax, m in zip(axes, MACHINES):
        ax.axhline(1, color="#9e9e9e", linewidth=0.6, zorder=1)
        for fam, imp, label, style in BATCH_SERIES:
            y = [numbers["batch"][m][fam][str(n)][imp[m]]["vs_kisa_best"]["ratio"] for n in LENGTHS]
            color = style["color"]
            ax.plot(xs[:-1], y[:-1], color=color, linewidth=style["linewidth"], zorder=2)
            ax.plot(xs[-2:], y[-2:], color=color, linewidth=0.6, linestyle=(0, (1, 1.5)), zorder=2)
            ax.plot(xs, y, linestyle="none", marker=style["marker"], color=color,
                    markerfacecolor=style["markerfacecolor"], markersize=style.get("markersize", 3),
                    markeredgewidth=0.6, zorder=3)
            if m == "m6":
                at, dy = BATCH_LABELS[label]
                lo, hi = int(at), min(int(at) + 1, len(xs) - 1)
                base = y[lo] + (y[hi] - y[lo]) * (at - lo)
                ax.annotate(label, (at, base), xytext=(0, dy), textcoords="offset points",
                            fontsize=5.5, ha="center", va="bottom", color="black")
        if m == "m6":
            ax.annotate("KISA's fastest code", (xs[-1], 1), xytext=(0, -2), textcoords="offset points",
                        fontsize=5.5, ha="right", va="top", color="#6e6e6e")
        ax.set_xlim(-0.5, xs[-1] + 0.5)
        ax.xaxis.set_major_locator(FixedLocator(xs))
        ax.xaxis.set_minor_locator(NullLocator())
        ax.set_xticklabels(["16", "64", "256", "1K", "4K", "16K", "1M"])
        ax.set_ylim(0.6, 2.6)
        ax.yaxis.set_major_locator(FixedLocator([1, 1.5, 2, 2.5]))
        ax.yaxis.set_major_formatter(matplotlib.ticker.FormatStrFormatter("%g"))
        ax.grid(True, axis="y", color="#e8e8e8", linewidth=0.4)
        ax.set_title(MACHINE_NAMES[m], pad=2)
        frame(ax)
        # Break marks on the length axis between 16 KiB and 1 MiB.
        trans = blended_transform_factory(ax.transData, ax.transAxes)
        ax.add_patch(Rectangle((cut - 0.12, -0.02), 0.24, 0.04, transform=trans,
                               color="white", clip_on=False, zorder=5))
        for dx in (-0.08, 0.08):
            ax.plot([cut + dx - 0.06, cut + dx + 0.06], [-0.025, 0.025], transform=trans,
                    color="black", linewidth=0.5, clip_on=False, zorder=6)
    axes[0].set_ylabel("Speedup per message")
    fig.tight_layout(pad=0.2, w_pad=0.6, rect=(0, 0.07, 1, 1))
    fig.text(0.5, 0.01, "Message length (bytes)", ha="center", va="bottom")
    fig.savefig(FIGURES / "batches.svg", metadata={"Date": None})
    plt.close(fig)


def figures(numbers):
    plot_style()
    instruction_figure(numbers)
    speed_figure(numbers)
    batch_figure(numbers)


if __name__ == "__main__":
    main()
