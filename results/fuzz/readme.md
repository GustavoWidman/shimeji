# fuzzing, 2026-12-14 and 2026-12-15

both targets of `fuzz/` (see `testing.md`), 20 minutes each, at the same time,
built with AddressSanitizer: on the Apple M6 at commit 0c714e3 and on the Intel
Core i9-13900K at commit 9b41c3d, which holds the same library and targets.
each `<host>-<target>.txt` keeps libFuzzer's seed, its first and last status
lines and its final statistics.

no run found a digest that differs from the lsh256 crate's or from shimeji's
portable code, and none an invalid memory access. `stream` covers every code
path the CPU runs, through random `update` calls, and `batch` every lane of
the batches: NEON on the M6, AVX2 on the i9.
