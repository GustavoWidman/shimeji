"""Draws the charts of the readme and prints its table, from the numbers the
paper reports. Run from the repository root after paper/analysis/analyze.py:

    python3 docs/charts.py

Reads paper/data/numbers.json and writes docs/<chart>-light.svg and
docs/<chart>-dark.svg.
"""

import json
from html import escape
from pathlib import Path

DOCS = Path(__file__).resolve().parent
NUMBERS = json.loads((DOCS.parent / "paper" / "data" / "numbers.json").read_text())

THEMES = {
    "light": {"ink": "#1f2328", "muted": "#59636e", "ours": "#d6002a", "other": "#8c959f"},
    "dark": {"ink": "#f0f6fc", "muted": "#9198a1", "ours": "#ff5066", "other": "#7d8590"},
}

WIDTH = 600
LABELS = 212  # where the bars start
VALUES = 62  # what the longest bar leaves for its number
ROW = 27
BAR = 15

CPUS = {
    "m6": "apple m6",
    "i9": "intel core i9-13900k, held at 3 ghz",
}

# One row per implementation, the fastest of its code paths on the CPU.
OTHERS = {
    "mcrypto, 2 at once": ["mcrypto-batch"],
    "kisa's c": ["kisa-ref", "kisa-neon", "kisa-sse2", "kisa-ssse3", "kisa-avx2"],
    "kim et al. (c)": ["lsh-simd-sse2", "lsh-simd-ssse3", "lsh-simd-avx2"],
    "choi and seo (c)": ["pbkdf2-lsh-sse2"],
    "crypto++ (c++)": ["cryptopp-ref", "cryptopp-ssse3", "cryptopp-avx2"],
    "digestpp (c++)": ["digestpp"],
    "go-krypto (go)": ["go-krypto-neon", "go-krypto-ssse3", "go-krypto-avx2"],
    "mcrypto (mojo)": ["mcrypto"],
    "allcrypt (rust)": ["allcrypt"],
    "lsh256 (rust)": ["lsh256-rs"],
}


def speed(machine, lanes):
    """GB/s of LSH-256-256 on 1 MiB messages. `ns` is time per byte."""
    cells = NUMBERS["cells"][machine]["lsh256"][str(1 << 20)]
    rows = [
        (f"shimeji, {lanes} at once", 1 / cells["shimeji-batch"]["ns"], True),
        ("shimeji", 1 / cells["shimeji"]["ns"], True),
    ]
    others = []
    for label, names in OTHERS.items():
        times = [cells[name]["ns"] for name in names if name in cells]
        if times:
            others.append((label, 1 / min(times), False))
    return rows + sorted(others, key=lambda row: -row[1])


def signing(machine):
    """Milliseconds of one K-SPHINCS+-128f signature. A provider's row is its
    fastest way to call the hash."""
    cells = NUMBERS["ksphincs"][machine]["sets"]["128f"]["sign"]["cells"]

    def least(*providers):
        return min(c["ns"] for name, c in cells.items() if name.split("/")[0] in providers) / 1e6

    return [
        ("shimeji, batches", least("shimeji-batch"), True),
        ("shimeji, one by one", least("shimeji"), True),
        ("kisa's c", least("kisa-ref", "kisa-simd"), False),
    ]


def text(x, y, content, color, size=15, weight=400, anchor="start"):
    return (
        f'<text x="{x}" y="{y}" fill="{color}" font-size="{size}" font-weight="{weight}"'
        f' text-anchor="{anchor}">{escape(content)}</text>'
    )


def bar(x, y, width, color):
    """Square at the baseline, rounded at the end that carries the value."""
    r = min(4, width)
    return (
        f'<path fill="{color}" d="M{x} {y}h{width - r:.1f}a{r} {r} 0 0 1 {r} {r}'
        f'v{BAR - 2 * r}a{r} {r} 0 0 1 -{r} {r}h-{width - r:.1f}z"/>'
    )


def chart(name, title, panels, digits):
    """One panel of bars per CPU, all on one scale."""
    longest = max(value for _, rows in panels for _, value, _ in rows)
    for theme, ink in THEMES.items():
        parts = [text(0, 17, title, ink["ink"], 16, 600)]
        y = 26
        for heading, rows in panels:
            y += 24
            parts.append(text(0, y, heading, ink["muted"], 14))
            y += 10
            for label, value, ours in rows:
                middle = y + ROW / 2
                parts.append(
                    text(0, middle + 5, label, ink["ink"], 15, 600 if ours else 400)
                )
                width = value / longest * (WIDTH - LABELS - VALUES)
                color = ink["ours" if ours else "other"]
                parts.append(bar(LABELS, middle - BAR / 2, width, color))
                parts.append(
                    text(
                        round(LABELS + width + 8, 1),
                        middle + 5,
                        f"{value:.{digits}f}",
                        ink["ink"],
                        15,
                        600 if ours else 400,
                    )
                )
                y += ROW
        spoken = "; ".join(
            f"{heading}: " + ", ".join(f"{label} {value:.{digits}f}" for label, value, _ in rows)
            for heading, rows in panels
        )
        (DOCS / f"{name}-{theme}.svg").write_text(
            f'<svg xmlns="http://www.w3.org/2000/svg" width="{WIDTH}" height="{y + 4}"'
            f' viewBox="0 0 {WIDTH} {y + 4}" role="img"'
            ' font-family="-apple-system, BlinkMacSystemFont, \'Segoe UI\', \'Noto Sans\','
            ' Helvetica, Arial, sans-serif">\n'
            f"<title>{escape(title)}. {escape(spoken)}</title>\n" + "\n".join(parts) + "\n</svg>\n"
        )


def table():
    """How many times as fast, as geometric means over the paper's lengths:
    one message against the fastest other code, and a batch against one
    message at a time."""
    rows = []
    for name, label in (("m6", "apple m6"), ("i9", "intel core i9-13900k")):
        batches = NUMBERS["batch_geomean"][name]
        rows.append(
            [label]
            + [NUMBERS["geomean"][name][family] for family in ("lsh256", "lsh512")]
            + [max(b["vs_shimeji"] for n, b in batches[family].items() if n.startswith("shimeji"))
               for family in ("lsh256", "lsh512")]
        )
    for name, label in (
        ("n1", "arm neoverse n1"),
        ("ampereone", "ampereone"),
        ("zen4", "amd epyc 9124"),
    ):
        means = [NUMBERS["servers"][name][family]["geomean"] for family in ("lsh256", "lsh512")]
        rows.append(
            [label]
            + [mean["vs_best"] for mean in means]
            + [max(mean["batch_vs_shimeji"].values()) for mean in means]
        )
    print("| cpu | lsh-256 | lsh-512 | lsh-256 batch | lsh-512 batch |")
    print("| --- | ---: | ---: | ---: | ---: |")
    for label, *ratios in rows:
        print(f"| {label} | " + " | ".join(f"{ratio:.2f}x" for ratio in ratios) + " |")


chart(
    "speed",
    "lsh-256-256 on one thread, gigabytes per second",
    [(CPUS["m6"], speed("m6", 4)), (CPUS["i9"], speed("i9", 8))],
    2,
)
chart(
    "signing",
    "one k-sphincs+-128f signature, milliseconds (less is better)",
    [(CPUS[machine], signing(machine)) for machine in CPUS],
    1,
)
table()
