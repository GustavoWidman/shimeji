/*
 * The tweakable hash of SPHINCS+-SHA2's simple instances (round 3.1) over a
 * provider: F, H and T_l are
 *
 *   h(PK.seed || 0^(B - n) || ADRSc || M)
 *
 * cut to n bytes, where h is h256 (block length B = KSPX_BLOCK256) for F,
 * and for H and T_l too when n = 16; with n = 24 and 32, H and T_l use h512
 * (B = KSPX_BLOCK512). The padded PK.seed fills the first block, so each call
 * continues from the state that absorbed it.
 */
#include <stdint.h>
#include <string.h>

#include "params.h"
#include "provider.h"
#include "thash.h"
#include "utils.h"

#define KSPX_ADDR_BYTES 22

void thash(unsigned char *out, const unsigned char *in, unsigned int inblocks,
           const spx_ctx *ctx, uint32_t addr[8])
{
    const size_t len = KSPX_ADDR_BYTES + inblocks * SPX_N;
    SPX_VLA(uint8_t, buf, len);

    memcpy(buf, addr, KSPX_ADDR_BYTES);
    memcpy(buf + KSPX_ADDR_BYTES, in, inblocks * SPX_N);
#if SPX_SHA512
    if (inblocks > 1) {
        h512_finish(out, SPX_N, &ctx->seeded512, buf, len);
        return;
    }
#endif
    h256_finish(out, SPX_N, &ctx->seeded256, buf, len);
}
