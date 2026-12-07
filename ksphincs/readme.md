# ksphincs

SPHINCS+ with LSH in place of SHA-2, which Sim et al. call K-SPHINCS+,
built from the SPHINCS+ reference implementation so that the same signing
code runs on KISA's LSH and on shimeji's, one message or a batch of
messages per call. `harness ksphincs` times it (`harness/readme.md`), and
the tests in `tests/` check it.

## the construction

K-SPHINCS+ here is SPHINCS+-SHA2 of round 3.1, simple instances, with
SHA-256 replaced by LSH-256-256 and SHA-512 by LSH-512-512, everything else
as the SHA-2 instantiation has it:

```
F, H, T_l(PK.seed, ADRS, M)     = Trunc_n(h(PK.seed || 0^(B - n) || ADRSc || M))
PRF(PK.seed, SK.seed, ADRS)     = Trunc_n(LSH-256-256(PK.seed || 0^(128 - n) || ADRSc || SK.seed))
PRF_msg(SK.prf, OptRand, M)     = Trunc_n(HMAC-hX(SK.prf, OptRand || M))
H_msg(R, PK.seed, PK.root, M)   = MGF1-hX(R || PK.seed || hX(R || PK.seed || PK.root || M), m)
```

- `h` is LSH-256-256 (block length `B` = 128 bytes) for F, and for H and
  T_l when n = 16; with n = 24 and 32, H and T_l use LSH-512-512 (`B` =
  256). hX, for PRF_msg and H_msg, is LSH-256-256 when n = 16 and
  LSH-512-512 otherwise. this is where round 3.1 uses SHA-256 and SHA-512.
- `Trunc_n` keeps the first n bytes of the 32- or 64-byte digest, and MGF1
  the first m bytes of its output.
- ADRSc is the SHA-2 instantiation's 22-byte compressed address.
- HMAC pads its key to the hash's block length, 128 or 256 bytes, and MGF1
  appends a 4-byte big-endian counter, as over SHA-2.
- PK.seed is padded with zeros to one block of the hash that reads it: 128
  bytes for LSH-256 and 256 for LSH-512, where SPHINCS+-SHA2 pads to the 64
  bytes of SHA-256 and the 128 of SHA-512. the first compression then
  depends on PK.seed alone, and each key pair computes it once per hash
  (`initialize_hash_function`); every F, H, T_l and PRF continues from
  that chaining variable. padding to 64 bytes instead would leave PK.seed
  and the address in the same LSH block, and nothing to precompute.

the parameters are those of SPHINCS+
(`refs/sphincsplus/ref/params/params-sphincs-sha2-*.h`):
128f, 128s, 192f, 192s, 256f and 256s, with w = 16. keys and signatures
have the sizes of SPHINCS+-SHA2.

### sources

- Sim, Eum, Song, Yang, Kim and Seo, "K-XMSS and K-SPHINCS+: Enhancing
  Hash-Based Signatures with Korean Cryptography", Sensors 23(17):7558,
  2023, doi:10.3390/s23177558, define K-SPHINCS+ by replacing the hash of
  SPHINCS+ with LSH-256 in all six functions (their equation 14), and
  implement it at 256f-simple. they do not say how a digest is cut to n
  bytes, how H_msg reaches m bytes, whether PK.seed is padded, or which
  SPHINCS+ round they start from; LSH-256 in every function at 256f is the
  round 3 SPHINCS+-SHA-256, before round 3.1 moved H, T_l, PRF_msg and
  H_msg of the 192- and 256-bit sets to SHA-512. their code
  (https://github.com/minjoo97/K-XMSS-K-SPHINCS-project) has K-SPHINCS+
  with CHAM only and no license.
- Bang, Cho, Hyoung, Kim and Seo, "Batched LSH on ARMv8 NEON and Its
  Application to K-SPHINCS+", IACR ePrint 2026/2351, batch four LSH-256
  messages in the WOTS+ chains, FORS leaves and Merkle trees of the
  SPHINCS+ reference framework, with six parameter sets. their abstract
  does not give the instantiation either.
- the construction above is therefore the SHA-2 instantiation of the
  SPHINCS+ specification, version 3.1, and of its reference code
  (`refs/sphincsplus`), with LSH-256-256 and LSH-512-512 for SHA-256 and
  SHA-512 and their block lengths for SHA-2's.

## instances

every instance is one parameter set, one framework and one hash provider,
compiled from the same C code with its own symbol prefix,
`kspx_<provider>_<framework>_<set>_`.

frameworks, the reference implementation's code that turns signing into
hash calls (`build.rs` assembles each in its own directory):

- `x1`: `ref/`, one message per call (`thash`, `prf_addr`);
- `x4`: the four-message files of `shake-avx2/` (`thashx4`, `prf_addrx4`):
  four WOTS+ keys, FORS leaves or tree nodes per call;
- `x8`: the eight-message files of `sha2-avx2/` (`thashx8`, `prf_addrx8`).

the rest, `sign.c`, `address.c` and `utils.c`, is the same in all three.

providers, which compute the hashes (`c/provider.h`):

- `sha2`: SHA-256 and SHA-512 from the reference implementation's `sha2.c`,
  so that these instances are SPHINCS+-SHA2;
- `kisa-ref`: LSH from KISA's portable C code (`refs/kisa/*/ref`), the
  baseline of the K-SPHINCS+ papers;
- `kisa-simd`: LSH from KISA's SIMD code, one message per call: LSH-256
  from its SSSE3 code (`refs/kisa/lsh256/ssse3`) and LSH-512 from its
  AVX2 code (`refs/kisa/lsh512/avx2`), the fastest of KISA's variants of
  each on an i9-13900K (`results/single/desktop-nixos.tsv`). built for
  x86-64 only, and its instances are listed only on CPUs with AVX2, which
  also have SSSE3;
- `shimeji`: LSH from shimeji, one message per call;
- `shimeji-batch`: the messages of one `thashx4` or `thashx8` call in
  SIMD lanes, through shimeji's `finalize_batch` on the state that
  absorbed PK.seed: four LSH-256 or two LSH-512 messages per NEON
  register on aarch64, eight or four per AVX2 register on x86-64. built
  into `x4` and `x8` only. a call with fewer messages than a batch has
  lanes, as an `x4` call to LSH-256 with AVX2, fills the idle lanes with
  copies of its last message.

every provider other than `sha2` gives the same keys and signatures. a
one-message provider in `x4` or `x8` hashes the messages of a call one
after another, including the lanes that the reference code leaves unused
at the top of a tree or at the end of a WOTS+ public key's chains.

`c/` holds the hash layer, written once over a provider: `hash.c`
(`initialize_hash_function`, PRF, PRF_msg, H_msg), `thash.c` and
`thashx.c`, and `params.h` and `context.h`, which replace the reference
ones to prefix the symbols and to keep each provider's states. the two
KISA providers are `provider_kisa.c`, compiled once for each, next to the
`lsh.h` of its variants of KISA's code, one file for both families. a
state holds KISA's context, which the provider copies to the stack for
every call: the SIMD contexts want 32-byte alignment, which a state does
not have. `src/` lists the instances that this CPU runs with safe key
generation, signing and verification, exports the shimeji providers to
C, and hands signing its optrand through the reference code's
`randombytes`.
