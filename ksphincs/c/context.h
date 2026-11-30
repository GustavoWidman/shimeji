#ifndef SPX_CONTEXT_H
#define SPX_CONTEXT_H

#include <stdint.h>

#include "params.h"
#include "provider.h"

typedef struct {
    uint8_t pub_seed[SPX_N];
    uint8_t sk_seed[SPX_N];
    /* Each hash after absorbing PK.seed padded with zeros to one block. */
    kspx_h256 seeded256;
#if SPX_SHA512
    kspx_h512 seeded512;
#endif
} spx_ctx;

#endif
