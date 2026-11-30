/*
 * The sha2 provider: SHA-256 and SHA-512 from the reference implementation's
 * sha2.c, whose incremental functions the build renames to
 * kspx_sha256_inc_init and so on. They absorb whole blocks only, so a state
 * also buffers the bytes of a partial block.
 */
#include <stddef.h>
#include <stdint.h>
#include <string.h>

#define KSPX_HASH sha2
#include "provider.h"

void kspx_sha256_inc_init(uint8_t *state);
void kspx_sha256_inc_blocks(uint8_t *state, const uint8_t *in, size_t inblocks);
void kspx_sha256_inc_finalize(uint8_t *out, uint8_t *state, const uint8_t *in,
                              size_t inlen);
void kspx_sha512_inc_init(uint8_t *state);
void kspx_sha512_inc_blocks(uint8_t *state, const uint8_t *in, size_t inblocks);
void kspx_sha512_inc_finalize(uint8_t *out, uint8_t *state, const uint8_t *in,
                              size_t inlen);

struct sha256_state {
    uint8_t inc[40];
    uint8_t buf[64];
    size_t len;
};

struct sha512_state {
    uint8_t inc[72];
    uint8_t buf[128];
    size_t len;
};

_Static_assert(sizeof(struct sha256_state) <= sizeof(kspx_h256),
               "the SHA-256 state fits a kspx_h256");
_Static_assert(sizeof(struct sha512_state) <= sizeof(kspx_h512),
               "the SHA-512 state fits a kspx_h512");

#define PROVIDER(h, sha, block, digest_bytes)                                  \
    static void sha##_absorb(struct sha##_state *s, const uint8_t *in,         \
                             size_t len)                                       \
    {                                                                          \
        if (s->len > 0) {                                                      \
            size_t take = block - s->len < len ? block - s->len : len;         \
            memcpy(s->buf + s->len, in, take);                                 \
            s->len += take;                                                    \
            in += take;                                                        \
            len -= take;                                                       \
            if (s->len < block) {                                              \
                return;                                                        \
            }                                                                  \
            kspx_##sha##_inc_blocks(s->inc, s->buf, 1);                        \
            s->len = 0;                                                        \
        }                                                                      \
        if (len >= block) {                                                    \
            kspx_##sha##_inc_blocks(s->inc, in, len / block);                  \
            in += len / block * block;                                         \
            len %= block;                                                      \
        }                                                                      \
        memcpy(s->buf, in, len);                                               \
        s->len = len;                                                          \
    }                                                                          \
                                                                               \
    static void sha##_squeeze(uint8_t *out, size_t outlen,                     \
                              struct sha##_state *s)                           \
    {                                                                          \
        uint8_t digest[digest_bytes];                                          \
        kspx_##sha##_inc_finalize(digest, s->inc, s->buf, s->len);             \
        memcpy(out, digest, outlen);                                           \
    }                                                                          \
                                                                               \
    void h##_init(kspx_##h *state)                                             \
    {                                                                          \
        struct sha##_state s;                                                  \
        kspx_##sha##_inc_init(s.inc);                                          \
        s.len = 0;                                                             \
        memcpy(state, &s, sizeof s);                                           \
    }                                                                          \
                                                                               \
    void h##_update(kspx_##h *state, const uint8_t *in, size_t len)            \
    {                                                                          \
        struct sha##_state s;                                                  \
        memcpy(&s, state, sizeof s);                                           \
        sha##_absorb(&s, in, len);                                             \
        memcpy(state, &s, sizeof s);                                           \
    }                                                                          \
                                                                               \
    void h##_final(uint8_t *out, size_t outlen, kspx_##h *state)               \
    {                                                                          \
        struct sha##_state s;                                                  \
        memcpy(&s, state, sizeof s);                                           \
        sha##_squeeze(out, outlen, &s);                                        \
    }                                                                          \
                                                                               \
    void h##_finish(uint8_t *out, size_t outlen, const kspx_##h *state,        \
                    const uint8_t *in, size_t len)                             \
    {                                                                          \
        struct sha##_state s;                                                  \
        memcpy(&s, state, sizeof s);                                           \
        sha##_absorb(&s, in, len);                                             \
        sha##_squeeze(out, outlen, &s);                                        \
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

PROVIDER(h256, sha256, 64, 32)
PROVIDER(h512, sha512, 128, 64)
