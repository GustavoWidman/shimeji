/*
 * PRF, PRF_msg and H_msg of SPHINCS+-SHA2 (round 3.1) over a provider's
 * h256 and h512, with the block lengths KSPX_BLOCK256 and KSPX_BLOCK512 of
 * the provider's hashes: 64 and 128 bytes for SHA-256 and SHA-512, 128 and
 * 256 for LSH-256 and LSH-512.
 *
 *   PRF(PK.seed, SK.seed, ADRS) =
 *       h256(PK.seed || 0^(B256 - n) || ADRSc || SK.seed)
 *   PRF_msg(SK.prf, OptRand, M) = HMAC-hX(SK.prf, OptRand || M)
 *   H_msg(R, PK.seed, PK.root, M) =
 *       MGF1-hX(R || PK.seed || hX(R || PK.seed || PK.root || M), m)
 *
 * hX is h256 for n = 16 and h512 for n = 24 and 32, every output is cut to
 * its first n bytes (m for H_msg), and ADRSc is the 22-byte compressed
 * address.
 */
#include <stdint.h>
#include <string.h>

#include "address.h"
#include "hash.h"
#include "params.h"
#include "provider.h"
#include "utils.h"

#define KSPX_ADDR_BYTES 22

#if SPX_SHA512
#define KSPX_BLOCKX KSPX_BLOCK512
#define KSPX_OUTX 64
typedef kspx_h512 kspx_hx;
#define hx_init h512_init
#define hx_update h512_update
#define hx_final h512_final
#else
#define KSPX_BLOCKX KSPX_BLOCK256
#define KSPX_OUTX 32
typedef kspx_h256 kspx_hx;
#define hx_init h256_init
#define hx_update h256_update
#define hx_final h256_final
#endif

#if KSPX_BLOCK512 < KSPX_BLOCK256 || SPX_N > KSPX_BLOCK256
#error "PK.seed must fit in one block of each hash"
#endif

void initialize_hash_function(spx_ctx *ctx)
{
    uint8_t block[KSPX_BLOCK512] = {0};

    memcpy(block, ctx->pub_seed, SPX_N);
    h256_init(&ctx->seeded256);
    h256_update(&ctx->seeded256, block, KSPX_BLOCK256);
#if SPX_SHA512
    h512_init(&ctx->seeded512);
    h512_update(&ctx->seeded512, block, KSPX_BLOCK512);
#endif
}

void prf_addr(unsigned char *out, const spx_ctx *ctx, const uint32_t addr[8])
{
    uint8_t buf[KSPX_ADDR_BYTES + SPX_N];

    memcpy(buf, addr, KSPX_ADDR_BYTES);
    memcpy(buf + KSPX_ADDR_BYTES, ctx->sk_seed, SPX_N);
    h256_finish(out, SPX_N, &ctx->seeded256, buf, sizeof buf);
}

void gen_message_random(unsigned char *R, const unsigned char *sk_prf,
                        const unsigned char *optrand,
                        const unsigned char *m, unsigned long long mlen,
                        const spx_ctx *ctx)
{
    uint8_t pad[KSPX_BLOCKX];
    uint8_t inner[KSPX_OUTX];
    kspx_hx state;
    int i;

    (void)ctx;

    memset(pad, 0x36, sizeof pad);
    for (i = 0; i < SPX_N; i++) {
        pad[i] ^= sk_prf[i];
    }
    hx_init(&state);
    hx_update(&state, pad, sizeof pad);
    hx_update(&state, optrand, SPX_N);
    hx_update(&state, m, (size_t)mlen);
    hx_final(inner, sizeof inner, &state);

    memset(pad, 0x5c, sizeof pad);
    for (i = 0; i < SPX_N; i++) {
        pad[i] ^= sk_prf[i];
    }
    hx_init(&state);
    hx_update(&state, pad, sizeof pad);
    hx_update(&state, inner, sizeof inner);
    hx_final(R, SPX_N, &state);
}

static void mgf1(uint8_t *out, size_t outlen, uint8_t *seed, size_t seedlen)
{
    uint32_t counter;
    kspx_hx state;

    for (counter = 0; outlen > 0; counter++) {
        size_t take = outlen < KSPX_OUTX ? outlen : KSPX_OUTX;

        u32_to_bytes(seed + seedlen, counter);
        hx_init(&state);
        hx_update(&state, seed, seedlen + 4);
        hx_final(out, take, &state);
        out += take;
        outlen -= take;
    }
}

void hash_message(unsigned char *digest, uint64_t *tree, uint32_t *leaf_idx,
                  const unsigned char *R, const unsigned char *pk,
                  const unsigned char *m, unsigned long long mlen,
                  const spx_ctx *ctx)
{
#define SPX_TREE_BITS (SPX_TREE_HEIGHT * (SPX_D - 1))
#define SPX_TREE_BYTES ((SPX_TREE_BITS + 7) / 8)
#define SPX_LEAF_BITS SPX_TREE_HEIGHT
#define SPX_LEAF_BYTES ((SPX_LEAF_BITS + 7) / 8)
#define SPX_DGST_BYTES (SPX_FORS_MSG_BYTES + SPX_TREE_BYTES + SPX_LEAF_BYTES)
#if SPX_TREE_BITS > 64
#error "64 bits cannot index every subtree"
#endif

    /* R || PK.seed || hX(R || PK.seed || PK.root || M) || counter */
    uint8_t seed[2 * SPX_N + KSPX_OUTX + 4];
    uint8_t buf[SPX_DGST_BYTES];
    const uint8_t *bufp = buf;
    kspx_hx state;

    (void)ctx;

    hx_init(&state);
    hx_update(&state, R, SPX_N);
    hx_update(&state, pk, SPX_PK_BYTES);
    hx_update(&state, m, (size_t)mlen);
    hx_final(seed + 2 * SPX_N, KSPX_OUTX, &state);
    memcpy(seed, R, SPX_N);
    memcpy(seed + SPX_N, pk, SPX_N);
    mgf1(buf, SPX_DGST_BYTES, seed, 2 * SPX_N + KSPX_OUTX);

    memcpy(digest, bufp, SPX_FORS_MSG_BYTES);
    bufp += SPX_FORS_MSG_BYTES;

    if (SPX_D == 1) {
        *tree = 0;
    } else {
        *tree = bytes_to_ull(bufp, SPX_TREE_BYTES);
        *tree &= (~(uint64_t)0) >> (64 - SPX_TREE_BITS);
    }
    bufp += SPX_TREE_BYTES;

    *leaf_idx = (uint32_t)bytes_to_ull(bufp, SPX_LEAF_BYTES);
    *leaf_idx &= (~(uint32_t)0) >> (32 - SPX_LEAF_BITS);
}
