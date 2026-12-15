"""Writes the seed corpus to seeds/<target>/: inputs whose messages, pieces,
prefixes and lanes have lengths on and next to the LSH-256 (128-byte) and
LSH-512 (256-byte) block boundaries, in the format that src/lib.rs decodes."""

import pathlib
import struct

BOUNDARIES = [0, 1, 127, 128, 129, 255, 256, 257, 511, 512, 513, 1023, 1024]


def body(n, salt):
    return bytes((salt + 131 * i) % 251 for i in range(n))


def write(target, name, data):
    path = pathlib.Path(__file__).parent / "seeds" / target / name
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_bytes(data)


def lengths(values):
    return b"".join(struct.pack("<H", v) for v in values)


for n in BOUNDARIES + [1025, 2048, 2049]:
    for cuts in [[], [128, 0, 256], [1, 255, 0, 128]]:
        name = f"len{n}-cuts{'-'.join(map(str, cuts)) or 'none'}"
        write("stream", name, bytes([len(cuts)]) + lengths(cuts) + body(n, n))

EQUAL, WHOLE = 1, 2

for n in BOUNDARIES:
    write("batch", f"equal{n}", bytes([EQUAL]) + lengths([0] + [n] * 8) + body(8 * n, n))
for lanes in [
    [0, 128, 256, 1024, 127, 129, 255, 257],
    [1024, 0, 0, 0, 0, 0, 0, 0],
    [255, 256, 257, 256, 128, 128, 128, 129],
    [512, 513, 511, 512, 512, 512, 512, 512],
]:
    name = "lanes" + "-".join(map(str, lanes))
    data = lengths([0] + lanes) + body(sum(lanes), len(lanes))
    write("batch", name, b"\x00" + data)
for prefix in [1, 127, 128, 255, 256, 512, 1024]:
    for flags, kind in [(EQUAL | WHOLE, "equal"), (WHOLE, "lanes")]:
        lanes = [300] * 8 if flags & EQUAL else [0, 1, 128, 300, 255, 256, 257, 700]
        data = lengths([prefix] + lanes) + body(prefix + sum(lanes), prefix)
        write("batch", f"prefix{prefix}-{kind}", bytes([flags]) + data)
    data = lengths([prefix] + [200] * 8) + body(prefix + 1600, prefix)
    write("batch", f"prefix{prefix}-partial", bytes([EQUAL]) + data)
