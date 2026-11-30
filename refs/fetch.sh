#!/usr/bin/env bash
set -euo pipefail

supercop=200cd30ca1f501463bd5cdd3da115a20d688d8fb
lshsimd=7bf958ff72e2bc0bb1482b4b29bd22370cd99c9c
sphincsplus=7ec789ace6874d875f4bb84cb61b81155398167e

refs=$(cd "$(dirname "$0")" && pwd)
cd "$refs"

fetch() {
  mkdir -p "$(dirname "$2")"
  curl -fsSL --retry 3 -o "$2" "$1"
}

for alg in lsh256 lsh512; do
  for variant in ref sse2 ssse3 avx2 neon; do
    for file in lsh-impl.c lsh-impl.h lsh.c lsh.h lsh_def.h lsh_local.h; do
      fetch "https://raw.githubusercontent.com/jedisct1/supercop/$supercop/crypto_hash/$alg/$variant/$file" \
        "kisa/$alg/$variant/$file"
    done
  done
done

: "${CRYPTOPP_SRC:?run from nix develop, which points CRYPTOPP_SRC at the Crypto++ commit flake.nix pins}"
mkdir -p kat
for file in lsh256.txt lsh512.txt lsh512_256.txt; do
  install -m 644 "$CRYPTOPP_SRC/TestVectors/$file" "kat/$file"
done

lshsimd_url=https://raw.githubusercontent.com/JuYoungjin/LSH-SIMD-Implementation/$lshsimd
fetch "$lshsimd_url/LICENSE" lsh-simd/LICENSE
for variant in SSE2:SSE SSSE3:SSE AVX2:AVX2; do
  dir=${variant%%:*}
  header=${variant##*:}
  local_dir=lsh-simd/$(tr '[:upper:]' '[:lower:]' <<<"$dir")
  for file in lsh_common.h \
    "lsh256_ref_${header}_OPT.h" "lsh256_ref_${dir}_OPT.c" \
    "lsh512_ref_${header}_OPT.h" "lsh512_ref_${dir}_OPT.c"; do
    fetch "$lshsimd_url/$dir/$file" "$local_dir/$file"
  done
done

spx_url=https://raw.githubusercontent.com/sphincs/sphincsplus/$sphincsplus
spx_files=(
  LICENSE README.md SHA256SUMS
  LICENSES/0BSD.txt LICENSES/CC0-1.0.txt LICENSES/MIT-0.txt
  LICENSES/LicenseRef-SPHINCS-PLUS-Public-Domain.txt
)
for file in address.c address.h api.h context.h fors.c fors.h hash.h \
  merkle.c merkle.h params.h randombytes.h sha2.c sha2.h sha2_offsets.h \
  sign.c thash.h utils.c utils.h utilsx1.c utilsx1.h wots.c wots.h \
  wotsx1.c wotsx1.h; do
  spx_files+=("ref/$file")
done
for set in 128f 128s 192f 192s 256f 256s; do
  spx_files+=("ref/params/params-sphincs-sha2-$set.h")
done
for lanes in shake-avx2:4 sha2-avx2:8; do
  dir=${lanes%%:*}
  x=x${lanes##*:}
  for file in fors.c merkle.c wots.c "utils$x.c" "utils$x.h" "hash$x.h" \
    "thash$x.h" "wots$x.h"; do
    spx_files+=("$dir/$file")
  done
done
for file in "${spx_files[@]}"; do
  fetch "$spx_url/$file" "sphincsplus/$file"
done

if [[ ${1:-} == --update ]]; then
  find kisa kat lsh-simd sphincsplus -type f | LC_ALL=C sort | xargs shasum -a 256 > SHA256SUMS
else
  shasum -a 256 --quiet -c SHA256SUMS
fi
