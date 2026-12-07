/*
 * The KISA providers: LSH-256-256 and LSH-512-512 from a variant of KISA's
 * code for each: its portable C code (refs/kisa/lsh256/ref and lsh512/ref)
 * for the kisa provider, and its SSSE3 LSH-256 (lsh256/ssse3) and AVX2
 * LSH-512 (lsh512/avx2) for kisa_simd. The build compiles this file once per
 * provider, next to the lsh.h of the provider's variants, which defines both
 * contexts, with KSPX_HASH set to the provider, and renames KISA's functions
 * to kspx_<provider>_lsh256_init and so on. A state holds KISA's context;
 * finish copies it, and finish_lanes hashes one input after another.
 *
 * KISA's SIMD lsh.h aligns the contexts to 32 bytes, and the code compiled
 * against it may move their fields with aligned vector instructions, while a
 * state is aligned only to 8. Every function therefore works on a context on
 * the stack, which has the context's alignment, copied from and to the state.
 */
#include <stddef.h>
#include <stdint.h>
#include <string.h>

/* KISA's SIMD lsh.h declares two functions without prototypes. */
#pragma GCC diagnostic push
#pragma GCC diagnostic ignored "-Wstrict-prototypes"
#include "lsh.h"
#pragma GCC diagnostic pop

#include "provider.h"

_Static_assert(sizeof(struct LSH256_Context) <= sizeof(kspx_h256),
               "KISA's LSH-256 context fits a kspx_h256");
_Static_assert(sizeof(struct LSH512_Context) <= sizeof(kspx_h512),
               "KISA's LSH-512 context fits a kspx_h512");

/* KISA's function f of family lsh256 or lsh512, as the build renames it. */
#define KISA(family, f) KSPX_PROVIDED(family##_##f)

#define PROVIDER(h, context, family, algtype, digest_bytes)                    \
    lsh_err KISA(family, init)(context *ctx, const lsh_type type);             \
    lsh_err KISA(family, update)(context *ctx, const lsh_u8 *data,             \
                                 size_t databitlen);                           \
    lsh_err KISA(family, final)(context *ctx, lsh_u8 *hashval);                \
                                                                               \
    void h##_init(kspx_##h *state)                                             \
    {                                                                          \
        context ctx;                                                           \
        KISA(family, init)(&ctx, algtype);                                     \
        memcpy(state, &ctx, sizeof ctx);                                       \
    }                                                                          \
                                                                               \
    void h##_update(kspx_##h *state, const uint8_t *in, size_t len)            \
    {                                                                          \
        context ctx;                                                           \
        memcpy(&ctx, state, sizeof ctx);                                       \
        KISA(family, update)(&ctx, in, 8 * len);                               \
        memcpy(state, &ctx, sizeof ctx);                                       \
    }                                                                          \
                                                                               \
    void h##_final(uint8_t *out, size_t outlen, kspx_##h *state)               \
    {                                                                          \
        context ctx;                                                           \
        uint8_t digest[digest_bytes];                                          \
        memcpy(&ctx, state, sizeof ctx);                                       \
        KISA(family, final)(&ctx, digest);                                     \
        memcpy(out, digest, outlen);                                           \
    }                                                                          \
                                                                               \
    void h##_finish(uint8_t *out, size_t outlen, const kspx_##h *state,        \
                    const uint8_t *in, size_t len)                             \
    {                                                                          \
        context ctx;                                                           \
        uint8_t digest[digest_bytes];                                          \
        memcpy(&ctx, state, sizeof ctx);                                       \
        KISA(family, update)(&ctx, in, 8 * len);                               \
        KISA(family, final)(&ctx, digest);                                     \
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

PROVIDER(h256, struct LSH256_Context, lsh256, LSH_TYPE_256_256, 32)
PROVIDER(h512, struct LSH512_Context, lsh512, LSH_TYPE_512_512, 64)
