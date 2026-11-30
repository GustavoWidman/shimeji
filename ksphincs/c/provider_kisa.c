/*
 * The kisa provider: LSH-256-256 and LSH-512-512 from KISA's portable C code
 * (refs/kisa/lsh256/ref and lsh512/ref), whose functions the build renames
 * to kspx_kisa_lsh256_init and so on. A state holds KISA's context; finish
 * copies it, and finish_lanes hashes one input after another.
 */
#include <stddef.h>
#include <stdint.h>
#include <string.h>

#include "lsh.h"

#define KSPX_HASH kisa
#include "provider.h"

lsh_err kspx_kisa_lsh256_init(struct LSH256_Context *ctx,
                              const lsh_type algtype);
lsh_err kspx_kisa_lsh256_update(struct LSH256_Context *ctx, const lsh_u8 *data,
                                size_t databitlen);
lsh_err kspx_kisa_lsh256_final(struct LSH256_Context *ctx, lsh_u8 *hashval);
lsh_err kspx_kisa_lsh512_init(struct LSH512_Context *ctx,
                              const lsh_type algtype);
lsh_err kspx_kisa_lsh512_update(struct LSH512_Context *ctx, const lsh_u8 *data,
                                size_t databitlen);
lsh_err kspx_kisa_lsh512_final(struct LSH512_Context *ctx, lsh_u8 *hashval);

_Static_assert(sizeof(struct LSH256_Context) <= sizeof(kspx_h256),
               "KISA's LSH-256 context fits a kspx_h256");
_Static_assert(sizeof(struct LSH512_Context) <= sizeof(kspx_h512),
               "KISA's LSH-512 context fits a kspx_h512");

#define PROVIDER(h, context, kisa, algtype, digest_bytes)                      \
    void h##_init(kspx_##h *state)                                             \
    {                                                                          \
        context ctx;                                                           \
        kisa##_init(&ctx, algtype);                                            \
        memcpy(state, &ctx, sizeof ctx);                                       \
    }                                                                          \
                                                                               \
    void h##_update(kspx_##h *state, const uint8_t *in, size_t len)            \
    {                                                                          \
        context ctx;                                                           \
        memcpy(&ctx, state, sizeof ctx);                                       \
        kisa##_update(&ctx, in, 8 * len);                                      \
        memcpy(state, &ctx, sizeof ctx);                                       \
    }                                                                          \
                                                                               \
    void h##_final(uint8_t *out, size_t outlen, kspx_##h *state)               \
    {                                                                          \
        context ctx;                                                           \
        uint8_t digest[digest_bytes];                                          \
        memcpy(&ctx, state, sizeof ctx);                                       \
        kisa##_final(&ctx, digest);                                            \
        memcpy(out, digest, outlen);                                           \
    }                                                                          \
                                                                               \
    void h##_finish(uint8_t *out, size_t outlen, const kspx_##h *state,        \
                    const uint8_t *in, size_t len)                             \
    {                                                                          \
        context ctx;                                                           \
        uint8_t digest[digest_bytes];                                          \
        memcpy(&ctx, state, sizeof ctx);                                       \
        kisa##_update(&ctx, in, 8 * len);                                      \
        kisa##_final(&ctx, digest);                                            \
        memcpy(out, digest, outlen);                                           \
    }                                                                          \
                                                                               \
    void h##_finish_lanes(uint8_t *const *out, size_t outlen,                  \
                          const kspx_##h *state, const uint8_t *const *in,     \
                          size_t len, size_t lanes)                            \
    {                                                                          \
        size_t j;                                                              \
        for (j = 0; j < lanes; j++) {                                          \
            h##_finish(out[j], outlen, state, in[j], len);                     \
        }                                                                      \
    }

PROVIDER(h256, struct LSH256_Context, kspx_kisa_lsh256, LSH_TYPE_256_256, 32)
PROVIDER(h512, struct LSH512_Context, kspx_kisa_lsh512, LSH_TYPE_512_512, 64)
