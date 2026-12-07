# Exports mcrypto's LSH to C. Each function hashes into a digest of
# `output_length` bytes, which selects the digest, and returns 0, or 1 when
# mcrypto raises, as it does for a digest length it does not have.

from mcrypto.hashes.lsh256 import lsh256_into
from mcrypto.hashes.lsh512 import lsh512_into


@export("mcrypto_lsh256")
def mcrypto_lsh256(
    message: Pointer[UInt8, ImmutAnyOrigin],
    length: Int,
    output: Pointer[UInt8, MutAnyOrigin],
    output_length: Int,
) abi("C") -> Int32:
    try:
        lsh256_into(
            8 * output_length,
            Span(unsafe_ptr=message, length=length),
            Span(unsafe_ptr=output, length=output_length),
        )
        return 0
    except:
        return 1


@export("mcrypto_lsh512")
def mcrypto_lsh512(
    message: Pointer[UInt8, ImmutAnyOrigin],
    length: Int,
    output: Pointer[UInt8, MutAnyOrigin],
    output_length: Int,
) abi("C") -> Int32:
    try:
        lsh512_into(
            8 * output_length,
            Span(unsafe_ptr=message, length=length),
            Span(unsafe_ptr=output, length=output_length),
        )
        return 0
    except:
        return 1
