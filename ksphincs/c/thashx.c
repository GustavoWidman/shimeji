/*
 * thash and prf_addr for KSPX_LANES (4 or 8) inputs at once, the interface of
 * the reference implementation's four- and eight-message frameworks. All
 * lanes of a call have inputs of the same length, so they reach the provider
 * as one finish_lanes call; the provider decides whether they share SIMD
 * lanes.
 */
#include <stdint.h>
#include <string.h>

#include "params.h"
#include "provider.h"
#include "utils.h"

#if KSPX_LANES == 4
#include "hashx4.h"
#include "thashx4.h"
#elif KSPX_LANES == 8
#include "hashx8.h"
#include "thashx8.h"
#else
#error "KSPX_LANES must be 4 or 8"
#endif

#define KSPX_ADDR_BYTES 22

static void thash_lanes(unsigned char *const out[KSPX_LANES],
                        const unsigned char *const in[KSPX_LANES],
                        unsigned int inblocks, const spx_ctx *ctx,
                        const uint32_t *addrs)
{
    const size_t len = KSPX_ADDR_BYTES + inblocks * SPX_N;
    SPX_VLA(uint8_t, bufs, KSPX_LANES * len);
    const uint8_t *tails[KSPX_LANES];
    int j;

    for (j = 0; j < KSPX_LANES; j++) {
        uint8_t *buf = bufs + j * len;

        memcpy(buf, addrs + 8 * j, KSPX_ADDR_BYTES);
        memcpy(buf + KSPX_ADDR_BYTES, in[j], inblocks * SPX_N);
        tails[j] = buf;
    }
#if SPX_SHA512
    if (inblocks > 1) {
        h512_finish_lanes(out, SPX_N, &ctx->seeded512, tails, len, KSPX_LANES);
        return;
    }
#endif
    h256_finish_lanes(out, SPX_N, &ctx->seeded256, tails, len, KSPX_LANES);
}

static void prf_addr_lanes(unsigned char *const out[KSPX_LANES],
                           const spx_ctx *ctx, const uint32_t *addrs)
{
    uint8_t bufs[KSPX_LANES][KSPX_ADDR_BYTES + SPX_N];
    const uint8_t *tails[KSPX_LANES];
    int j;

    for (j = 0; j < KSPX_LANES; j++) {
        memcpy(bufs[j], addrs + 8 * j, KSPX_ADDR_BYTES);
        memcpy(bufs[j] + KSPX_ADDR_BYTES, ctx->sk_seed, SPX_N);
        tails[j] = bufs[j];
    }
    h256_finish_lanes(out, SPX_N, &ctx->seeded256, tails,
                      KSPX_ADDR_BYTES + SPX_N, KSPX_LANES);
}

#if KSPX_LANES == 4
void thashx4(unsigned char *out0, unsigned char *out1, unsigned char *out2,
             unsigned char *out3, const unsigned char *in0,
             const unsigned char *in1, const unsigned char *in2,
             const unsigned char *in3, unsigned int inblocks,
             const spx_ctx *ctx, uint32_t addrx4[4 * 8])
{
    unsigned char *const out[4] = {out0, out1, out2, out3};
    const unsigned char *const in[4] = {in0, in1, in2, in3};

    thash_lanes(out, in, inblocks, ctx, addrx4);
}

void prf_addrx4(unsigned char *out0, unsigned char *out1,
                unsigned char *out2, unsigned char *out3,
                const spx_ctx *ctx, const uint32_t addrx4[4 * 8])
{
    unsigned char *const out[4] = {out0, out1, out2, out3};

    prf_addr_lanes(out, ctx, addrx4);
}
#else
void thashx8(unsigned char *out0, unsigned char *out1, unsigned char *out2,
             unsigned char *out3, unsigned char *out4, unsigned char *out5,
             unsigned char *out6, unsigned char *out7,
             const unsigned char *in0, const unsigned char *in1,
             const unsigned char *in2, const unsigned char *in3,
             const unsigned char *in4, const unsigned char *in5,
             const unsigned char *in6, const unsigned char *in7,
             unsigned int inblocks, const spx_ctx *ctx,
             uint32_t addrx8[8 * 8])
{
    unsigned char *const out[8] = {out0, out1, out2, out3,
                                   out4, out5, out6, out7};
    const unsigned char *const in[8] = {in0, in1, in2, in3,
                                        in4, in5, in6, in7};

    thash_lanes(out, in, inblocks, ctx, addrx8);
}

void prf_addrx8(unsigned char *out0, unsigned char *out1,
                unsigned char *out2, unsigned char *out3,
                unsigned char *out4, unsigned char *out5,
                unsigned char *out6, unsigned char *out7,
                const spx_ctx *ctx, const uint32_t addrx8[8 * 8])
{
    unsigned char *const out[8] = {out0, out1, out2, out3,
                                   out4, out5, out6, out7};

    prf_addr_lanes(out, ctx, addrx8);
}
#endif
