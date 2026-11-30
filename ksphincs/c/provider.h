/*
 * The two hash functions behind an instance, named after the SHA-2 ones
 * SPHINCS+-SHA2 uses: h256 is SHA-256 or LSH-256-256 and h512 is SHA-512 or
 * LSH-512-512. A provider implements both, once, as kspx_<provider>_h256_init
 * and so on; an instance is compiled with KSPX_HASH set to its provider, and
 * the names below resolve to that provider's functions.
 *
 * finish hashes a copy of a state that absorbs one more input, leaving the
 * state as it was. finish_lanes does that for `lanes` inputs of equal length,
 * which a provider may hash in SIMD lanes. Every output is cut to its first
 * `outlen` bytes.
 */
#ifndef KSPX_PROVIDER_H
#define KSPX_PROVIDER_H

#include <stddef.h>
#include <stdint.h>

/* Room for any provider's state; each provider asserts that its own fits. */
typedef struct {
    uint64_t words[32];
} kspx_h256;

typedef struct {
    uint64_t words[64];
} kspx_h512;

#define KSPX_PASTE(a, b, c) a##b##c
#define KSPX_XPASTE(a, b, c) KSPX_PASTE(a, b, c)
#define KSPX_PROVIDED(f) KSPX_XPASTE(kspx_, KSPX_HASH, _##f)

#define h256_init KSPX_PROVIDED(h256_init)
#define h256_update KSPX_PROVIDED(h256_update)
#define h256_final KSPX_PROVIDED(h256_final)
#define h256_finish KSPX_PROVIDED(h256_finish)
#define h256_finish_lanes KSPX_PROVIDED(h256_finish_lanes)
#define h512_init KSPX_PROVIDED(h512_init)
#define h512_update KSPX_PROVIDED(h512_update)
#define h512_final KSPX_PROVIDED(h512_final)
#define h512_finish KSPX_PROVIDED(h512_finish)
#define h512_finish_lanes KSPX_PROVIDED(h512_finish_lanes)

void h256_init(kspx_h256 *state);
void h256_update(kspx_h256 *state, const uint8_t *in, size_t len);
void h256_final(uint8_t *out, size_t outlen, kspx_h256 *state);
void h256_finish(uint8_t *out, size_t outlen, const kspx_h256 *state,
                 const uint8_t *in, size_t len);
void h256_finish_lanes(uint8_t *const *out, size_t outlen,
                       const kspx_h256 *state, const uint8_t *const *in,
                       size_t len, size_t lanes);

void h512_init(kspx_h512 *state);
void h512_update(kspx_h512 *state, const uint8_t *in, size_t len);
void h512_final(uint8_t *out, size_t outlen, kspx_h512 *state);
void h512_finish(uint8_t *out, size_t outlen, const kspx_h512 *state,
                 const uint8_t *in, size_t len);
void h512_finish_lanes(uint8_t *const *out, size_t outlen,
                       const kspx_h512 *state, const uint8_t *const *in,
                       size_t len, size_t lanes);

#endif
