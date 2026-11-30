= The LSH family <lsh>

We summarize LSH-256 as specified in @kim2014lsh and note what changes in LSH-512; @tab:params lists the parameters that differ. LSH is a wide-pipe Merkle–Damgård construction @lucks2005failure on 32-bit words (LSH-256) or 64-bit words (LSH-512). Its chaining variable (CV) has sixteen words, twice the size of the longest digest, and the compression function mixes one block of 32 words into it. The message is padded with the byte 0x80 and zero bytes up to the end of a block, with no length field, and the bytes of a block are read as little-endian words. The initialization vector (IV), the initial value of the CV, is a fixed table for each digest length. The tables are not arbitrary. Running the steps without a message on a CV that holds the largest digest length in bytes in word 0, the output length in bits in word 1 and zeros elsewhere gives them back, which is how Kim et al.'s code derives most of its IVs @kim2019simd. The first word of the LSH-256-256 IV, 0x46A10F1F, comes out this way.

#figure(
  table(columns: (auto, auto, auto), inset: (x: 2pt, y: 2pt), align: left, stroke: none,
    table.hline(), table.header([], [LSH-256], [LSH-512]), table.hline(stroke: 0.5pt),
    [Word size $w$], [32 bits], [64 bits],
    [CV], [64 bytes], [128 bytes],
    [Block], [128 bytes], [256 bytes],
    [Steps $N_s$], [26], [28],
    [$(alpha, beta)$, even steps], [(29, 1)], [(23, 59)],
    [$(alpha, beta)$, odd steps], [(5, 17)], [(7, 3)],
    [$gamma_0, ..., gamma_7$], [0, 8, 16, 24, 24, 16, 8, 0], [0, 16, 32, 48, 8, 24, 40, 56],
    [Digest bits], [224, 256], [224, 256, 384, 512], table.hline()),
  caption: [Parameters of LSH-256 and LSH-512.],
) <tab:params>

*Message expansion.* The compression function reads the block as two sub-messages, $M_0$ (words 0 to 15) and $M_1$ (words 16 to 31), and expands them into $N_s + 1$ sub-messages:

#math.equation(block: true, numbering: "(1)")[$ M_j[l] = M_(j-1)[l] ⊞ M_(j-2)[tau(l)] $]

for $2 <= j <= N_s$ and $0 <= l < 16$, where $⊞$ is addition modulo $2^w$ and $tau$ is a fixed permutation within each half of a sub-message, $tau = (3, 2, 0, 1, 7, 4, 5, 6)$ on words 0 to 7 and the same plus 8 on words 8 to 15. The expansion depends only on the block and not on the CV, so it can run before or alongside the steps.

*Steps.* A state $T$ starts as the CV and goes through $N_s$ steps. In step $j$, the sub-message $M_j$ is XORed into $T$, and each of the eight column pairs $(X, Y) = (T[l], T[l+8])$, $0 <= l < 8$, goes through the mix function, which computes in this order

$ X arrow.l X ⊞ Y, quad X arrow.l (X <<< alpha_j) ⊕ "SC"_j[l], $

$ Y arrow.l X ⊞ Y, quad Y arrow.l Y <<< beta_j, $

$ X arrow.l X ⊞ Y, quad Y arrow.l Y <<< gamma_l, $

where $<<<$ is rotation to the left and $"SC"_j$ is a vector of eight step constants fixed by the specification. $alpha_j$ and $beta_j$ depend on the parity of $j$, and $gamma_l$ depends only on the column; all the $gamma_l$ are multiples of eight, so the last rotation moves whole bytes. Inside a pair the mix function is a serial chain, but the eight pairs are independent. The step ends by permuting the sixteen words by $sigma$: position $i$ receives word $s(i)$, with $s = (6, 4, 5, 7, 12, 15, 14, 13, 2, 0, 1, 3, 8, 11, 10, 9)$. After the last step, $T ⊕ M_(N_s)$ becomes the new CV, and the digest is the XOR of the two halves of the final CV, truncated to the digest length.
