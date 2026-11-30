/*
 * Stands in for the reference implementation's params.h. It includes the
 * parameter set named by KSPX_PARAMS_FILE and prefixes every external symbol
 * of the instance with KSPX_PREFIX, the API functions too, so that instances
 * of several parameter sets, providers and frameworks link into one program.
 */
#ifndef KSPX_PARAMS_H
#define KSPX_PARAMS_H

#include KSPX_PARAMS_FILE

#define KSPX_CAT(a, b) a##b
#define KSPX_XCAT(a, b) KSPX_CAT(a, b)
#undef SPX_NAMESPACE
#define SPX_NAMESPACE(s) KSPX_XCAT(KSPX_PREFIX, s)

#define crypto_sign_secretkeybytes SPX_NAMESPACE(crypto_sign_secretkeybytes)
#define crypto_sign_publickeybytes SPX_NAMESPACE(crypto_sign_publickeybytes)
#define crypto_sign_bytes SPX_NAMESPACE(crypto_sign_bytes)
#define crypto_sign_seedbytes SPX_NAMESPACE(crypto_sign_seedbytes)
#define crypto_sign_seed_keypair SPX_NAMESPACE(crypto_sign_seed_keypair)
#define crypto_sign_keypair SPX_NAMESPACE(crypto_sign_keypair)
#define crypto_sign_signature SPX_NAMESPACE(crypto_sign_signature)
#define crypto_sign_verify SPX_NAMESPACE(crypto_sign_verify)
#define crypto_sign SPX_NAMESPACE(crypto_sign)
#define crypto_sign_open SPX_NAMESPACE(crypto_sign_open)

#endif
