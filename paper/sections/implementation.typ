#import "/lib.typ": *

= Hashing one message <impl>

shimeji's single-message path has one compression function, written in Rust and generic over the type of a word and the type of a sub-message, and we build it in four variants. The portable variant runs on every target. On AArch64, the hybrid variant runs the steps of the same function in general-purpose registers and keeps its message schedule in NEON registers. On x86-64, two kernels written with intrinsics, one for SSSE3 and one for AVX2, keep the state in vector registers. `digest` and the streaming hasher use the hybrid variant on little-endian AArch64 and the fastest kernel the CPU supports on x86-64. When we give retired instructions per block, they come from the hardware counters on 1 MiB messages; when we count instructions in the code itself (static counts), they come from the disassembly of the release build.

== The portable variant <portable>

The compression function is fully unrolled: a macro writes out all 26 or 28 steps and the message expansion between them. Because of this, the word permutation $sigma$ at the end of a step only determines which variables the next step reads, and it compiles to no instruction at all. On AArch64, the disassembly of the portable LSH-512 block function has only #mnem("m6", "lsh512", "shimeji-portable", "mov") register moves among its #num(insns("m6", "lsh512", "shimeji-portable")) instructions.

AArch64 needs four instructions to build a 64-bit step constant, so LLVM would spend $4 dot 8 dot 28 = 896$ instructions per LSH-512 block building them in place. We read them instead through a pointer passed through `core::hint::black_box`, and one `ldp` then loads two constants, for 112 loads per block.

== The integer and vector units together <hybrid>

#let p = "shimeji-portable"
#let h = "shimeji"
#let loads(imp) = mnem("m6", "lsh512", imp, "ldr", "ldp", "ldp.q")
#let stores(imp) = mnem("m6", "lsh512", imp, "str", "stp", "stp.q")
#let save(a, b) = 1 - b / a

On AArch64 the portable step keeps the sixteen words of the state and the temporaries of the mix function in general-purpose registers. There are only 31 of them, too few to also hold the 32 words of the two sub-messages that the message expansion needs, so LLVM keeps the message schedule on the stack. In the disassembly, the portable LSH-512 block function has #loads(p) loads and #stores(p) stores, and #num(16 * 27) of its #num(mnem("m6", "lsh512", p, "add")) additions expand the schedule, sixteen for each of the 27 sub-messages after the first two. The rotations cost little, because AArch64’s `eor` can rotate its second operand within the same instruction. Of the three rotations of a column, only $beta$ needs an instruction of its own, since its result feeds an addition, which gives #mnem("m6", "lsh512", p, "ror") `ror` per block. In all, portable LSH-512 retires #num(per("m6", "lsh512", p).ins_block) instructions per block at #r1(ipc("m6", "lsh512", 1048576, p)) per cycle on the M6, or #r1(per("m6", "lsh512", p).cyc_step) cycles per step (@tab:arm). KISA's C code retires more instructions at a higher rate and takes #r1(per("m6", "lsh512", "kisa-ref").cyc_step) cycles per step.

#figure(
  table(
    columns: (auto, auto, auto, auto, auto, auto, auto),
    align: (left, right, right, right, right, right, right),
    stroke: none,
    table.hline(),
    table.header(
      [], table.cell(colspan: 3, align: center)[LSH-256], table.cell(colspan: 3, align: center)[LSH-512],
    ),
    table.hline(start: 1, end: 4, stroke: 0.5pt), table.hline(start: 4, end: 7, stroke: 0.5pt),
    [], [Ins.], [IPC], [Cyc.], [Ins.], [IPC], [Cyc.],
    table.hline(stroke: 0.5pt),
    ..("kisa-ref", "shimeji-portable", "kisa-neon", "go-krypto-neon", "shimeji").map(imp => (
      [#label.at(imp)],
      ..("lsh256", "lsh512").map(fam => (
        [#num(per("m6", fam, imp).ins_block)],
        [#r1(ipc("m6", fam, 1048576, imp))],
        [#r1(per("m6", fam, imp).cyc_step)],
      )).flatten(),
    )).flatten(),
    table.hline(),
  ),
  caption: [Retired instructions per block (Ins.), instructions per cycle (IPC) and cycles per step (Cyc.) of one message of 1 MiB on the M6. KISA C and shimeji's portable variant run on the integer units, KISA NEON and go-krypto NEON on NEON, and shimeji's hybrid variant on both.],
) <tab:arm>

KISA's NEON code, go-krypto and every single-message core of Bang et al. @bang2026batched run the step in NEON. This cuts the instruction count, because one NEON instruction works on two words of LSH-512 or four of LSH-256: KISA's NEON code retires #pct(save(per("m6", "lsh512", "kisa-ref").ins_block, per("m6", "lsh512", "kisa-neon").ins_block)) fewer instructions per LSH-512 block than its C code. However, it retires them at #r1(ipc("m6", "lsh512", 1048576, "kisa-neon")) per cycle instead of #r1(ipc("m6", "lsh512", 1048576, "kisa-ref")), and takes #r1(per("m6", "lsh512", "kisa-neon").cyc_step) cycles per step. Two things make the NEON step latency-bound. First, NEON has no rotate instruction, so every rotation becomes a shift and a shift-and-insert, two dependent instructions on the path from one addition to the next. Second, the eight columns of a step fill only four vector registers of LSH-512 words, or two of LSH-256 words, so a step has four or two independent chains of dependent instructions where the scalar code has eight. Bang et al. found the same on an Apple M1, where none of their NEON cores beat KISA's portable C compiled by clang.

shimeji splits the work between the two units instead, following the hybrid Keccak of Becker and Kannwischer @becker2022hybrid: the integer units run the steps, and NEON holds and expands the message schedule, which the step only reads. A sub-message of LSH-512 takes eight vector registers of two words each, and a sub-message of LSH-256 takes four registers of four words, so the two live sub-messages occupy 16 or 8 of the 32 vector registers and never spill. Expanding an LSH-512 sub-message takes eight vector additions and #count(int(mnem("m6", "lsh512", h, "ext.16b") / 27)) `ext` instructions for $tau$. Expanding an LSH-256 sub-message takes four additions and #count(int(mnem("m6", "lsh256", h, "ext.16b", "rev64.4s") / 25)) `ext` and `rev64` instructions. The step takes each sub-message through the stack, with four stores of register pairs and eight `ldp` of word pairs per step. We pass this buffer through `black_box`, because without it LLVM forwards the stored vectors to the scalar reads as sixteen lane moves (`fmov`, `mov`), which cost more than the twelve memory instructions.

In the disassembly of the LSH-512 block function, the hybrid variant has #mnem("m6", "lsh512", h, "add") integer additions instead of #num(mnem("m6", "lsh512", p, "add")), #loads(h) loads instead of #loads(p), and #stores(h) stores instead of #stores(p), plus #mnem("m6", "lsh512", h, "add.2d") vector additions and #mnem("m6", "lsh512", h, "ext.16b") `ext` for NEON. Measured by the counters, the block shrinks from #num(per("m6", "lsh512", p).ins_block) to #num(per("m6", "lsh512", h).ins_block) retired instructions, #pct(save(per("m6", "lsh512", p).ins_block, per("m6", "lsh512", h).ins_block)) fewer. The rate rises from #r1(ipc("m6", "lsh512", 1048576, p)) to #r1(ipc("m6", "lsh512", 1048576, h)) instructions per cycle, because the vector instructions run on units that the scalar step leaves idle. A step takes #r1(per("m6", "lsh512", h).cyc_step) cycles instead of #r1(per("m6", "lsh512", p).cyc_step). For LSH-256 the block goes from #num(per("m6", "lsh256", p).ins_block) to #num(per("m6", "lsh256", h).ins_block) instructions and the step from #r1(per("m6", "lsh256", p).cyc_step) to #r1(per("m6", "lsh256", h).cyc_step) cycles. Bang et al. left the hybrid design out of their study @bang2026batched, and on the M6 it is the fastest of the implementations we measured for one LSH message.

== SSSE3 and AVX2 <x86>

#let ssse3 = "shimeji-ssse3"
#let avx2 = "shimeji-avx2"

*LSH-256.* The sixteen 32-bit words of the state fit in four 128-bit registers: $p$ holds words 0 to 3, $q$ words 4 to 7, $r$ words 8 to 11 and $s$ words 12 to 15. A step mixes word $l$ with word $l + 8$, so its arithmetic works lane by lane on $p$ with $r$ and on $q$ with $s$. The permutation $sigma$ moves whole registers, $(p, q, r, s) <- (q, s, p, r)$, and it also reorders the four words inside each register, by one fixed order $F$ in the new $p$ and $r$ and by another, $G$, in the new $q$ and $s$. KISA's SSSE3 code restores the canonical order after every step with four `pshufd`, which sit on the critical path of the step. We never restore it. Instead, all four registers share one lane order, which advances by $F$ each step, and since $F$ has order three, the lane order repeats every three steps. The new $q$ and $s$ come from the $Y$ outputs of the mix function, which the step rotates by $gamma$ anyway, and because $gamma$ moves whole bytes, one `pshufb` per register both rotates every word and moves it into the order of the next step. We store the step constants in the lane order of each step, and one `pshufd` per register puts the message words into that order, off the critical path, except on every third step, when the order is canonical. The critical path of a step therefore has no shuffle beyond the two `pshufb` that $gamma$ needs in any layout. In the disassembly, the AVX2 block function has #mnem("i9", "lsh256", avx2, "vpshufb") `vpshufb`, two per step, and #mnem("i9", "lsh256", avx2, "vpshufd") `vpshufd`, all but four of which work on the message schedule; those four return the state to canonical order at the end of the block.

The AVX2 build of LSH-256 is the same code in VEX encoding, whose three-operand instructions save the register copies that the two-operand forms of SSE need. The SSSE3 block function has #mnem("i9", "lsh256", ssse3, "movdqa") `movdqa` and the AVX2 one has #mnem("i9", "lsh256", avx2, "vmovdqa") `vmovdqa`, and the static size of the block function goes from #num(insns("i9", "lsh256", ssse3)) to #num(insns("i9", "lsh256", avx2)) instructions. We keep 128-bit registers on purpose, because in 256-bit registers, with $p$ and $q$ in one and $r$ and $s$ in the other, $sigma$ needs two lane-crossing permutes per step on the critical path, and a lane-crossing permute takes three cycles on Intel cores @abel2019uops. KISA's and Kim et al.’s AVX2 code are built that way, and @results shows what it costs them.

*LSH-512.* Sixteen 64-bit words fill four 256-bit registers, $p$, $q$, $r$ and $s$, with the same assignment of words and the same structure of $sigma$. Here a word moves between the two 128-bit halves of a register only through `vpermq`, which takes three cycles and runs on a single port @abel2019uops. KISA's AVX2 code applies four `vpermq` to the state in every step, 112 per block, all on the critical path. Some crossing cannot be avoided, because the pairs of words that three consecutive steps mix connect all sixteen words, so at least one step in every three must move words across halves. In shimeji, the even steps move none. They start in a lane order in which words 1 and 2 of each register are swapped; the new $p$ and $r$ take the order that $sigma$ leaves them in, and the new $q$ and $s$ return to the even order through the `vpshufb` of $gamma$, which reorders words within halves. The odd steps then return $p$, $r$ and $s$ to the even order with three `vpermq`, 42 per block. Since the message expansion also works in the even order, the $q$ and $s$ quarters of a sub-message are always in the order of the step, and an odd step reorders only the $p$ and $r$ quarters of its sub-message. Adding four `vpermq` for $tau$ in each expansion and eight that put each block in order as it is loaded, the disassembly of the block function has #mnem("i9", "lsh512", avx2, "vpermq") `vpermq`, eight of which convert the CV on entry and exit. CPUs without AVX2 get an SSSE3 kernel of LSH-512 that keeps the state in eight 128-bit registers in canonical order. On first use, shimeji detects SSSE3 and AVX2 with `cpuid` and `xgetbv`, caches the answer, and from then on calls the fastest kernel through a function pointer.

== Correctness <correctness>

The known-answer tests check all #n.kat.total LSH test vectors of Crypto++, which cover five of the six digests, hashing each message whole and in calls to `update` cut at random offsets. A differential test hashes every length from 0 to 3000 bytes, plus four lengths around 64 KiB and 1 MiB, with all six digests and every implementation of @tab:impls on both machines, and requires every digest to equal that of shimeji's portable variant. It is the only check for LSH-512-224.
