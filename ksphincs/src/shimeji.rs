//! The shimeji and shimeji_batch providers of `c/provider.h`. A state holds a
//! shimeji hasher. Both providers finish one input with a clone of it; for
//! several inputs, shimeji finishes them one after another and shimeji_batch
//! passes them to `finalize_batch`, `LANES` at a time.

use core::slice;

use shimeji::{Lsh256_256, Lsh512_512, lsh256, lsh512};

/// `kspx_h256` and `kspx_h512` of `c/provider.h`.
#[repr(C)]
struct H256([u64; 32]);
#[repr(C)]
struct H512([u64; 64]);

/// # Safety
///
/// `data` is null with `len` 0, or valid for reading `len` bytes.
unsafe fn bytes<'a>(data: *const u8, len: usize) -> &'a [u8] {
    if len == 0 {
        &[]
    } else {
        // SAFETY: the caller's contract.
        unsafe { slice::from_raw_parts(data, len) }
    }
}

macro_rules! provider {
    (
        $hasher:ty, $state:ty, $lanes:path,
        $init:ident, $update:ident, $finalize:ident, $finish:ident, $finish_lanes:ident,
        $batch_init:ident, $batch_update:ident, $batch_finalize:ident, $batch_finish:ident,
        $batch_finish_lanes:ident $(,)?
    ) => {
        const _: () = assert!(
            size_of::<$hasher>() <= size_of::<$state>()
                && align_of::<$hasher>() <= align_of::<$state>()
        );

        /// # Safety
        ///
        /// `state` is valid for writing a state.
        #[unsafe(no_mangle)]
        unsafe extern "C" fn $init(state: *mut $state) {
            // SAFETY: the state has room for a hasher at sufficient alignment.
            unsafe { state.cast::<$hasher>().write(<$hasher>::new()) }
        }

        /// # Safety
        ///
        /// `state` was initialized by this provider, and `data` as for
        /// [`bytes`].
        #[unsafe(no_mangle)]
        unsafe extern "C" fn $update(state: *mut $state, data: *const u8, len: usize) {
            // SAFETY: the caller's contract.
            unsafe { (*state.cast::<$hasher>()).update(bytes(data, len)) }
        }

        /// # Safety
        ///
        /// `state` was initialized by this provider, and `out` is valid for
        /// writing `outlen` bytes, at most a digest.
        #[unsafe(no_mangle)]
        unsafe extern "C" fn $finalize(out: *mut u8, outlen: usize, state: *mut $state) {
            // SAFETY: the caller's contract.
            unsafe {
                let digest = state.cast::<$hasher>().read().finalize();
                out.copy_from_nonoverlapping(digest.as_ptr(), outlen);
            }
        }

        /// # Safety
        ///
        /// As for the update and finalize functions.
        #[unsafe(no_mangle)]
        unsafe extern "C" fn $finish(
            out: *mut u8,
            outlen: usize,
            state: *const $state,
            data: *const u8,
            len: usize,
        ) {
            // SAFETY: the caller's contract.
            unsafe {
                let mut hasher = (*state.cast::<$hasher>()).clone();
                hasher.update(bytes(data, len));
                let digest = hasher.finalize();
                out.copy_from_nonoverlapping(digest.as_ptr(), outlen);
            }
        }

        /// # Safety
        ///
        /// As for the finish function, for each of the `lanes` pointers in
        /// `out` and `data`.
        #[unsafe(no_mangle)]
        unsafe extern "C" fn $finish_lanes(
            out: *const *mut u8,
            outlen: usize,
            state: *const $state,
            data: *const *const u8,
            len: usize,
            lanes: usize,
        ) {
            for k in 0..lanes {
                // SAFETY: the caller's contract.
                unsafe { $finish(*out.add(k), outlen, state, *data.add(k), len) }
            }
        }

        /// # Safety
        ///
        /// As for the shimeji provider's function.
        #[unsafe(no_mangle)]
        unsafe extern "C" fn $batch_init(state: *mut $state) {
            // SAFETY: the caller's contract.
            unsafe { $init(state) }
        }

        /// # Safety
        ///
        /// As for the shimeji provider's function.
        #[unsafe(no_mangle)]
        unsafe extern "C" fn $batch_update(state: *mut $state, data: *const u8, len: usize) {
            // SAFETY: the caller's contract.
            unsafe { $update(state, data, len) }
        }

        /// # Safety
        ///
        /// As for the shimeji provider's function.
        #[unsafe(no_mangle)]
        unsafe extern "C" fn $batch_finalize(out: *mut u8, outlen: usize, state: *mut $state) {
            // SAFETY: the caller's contract.
            unsafe { $finalize(out, outlen, state) }
        }

        /// # Safety
        ///
        /// As for the shimeji provider's function.
        #[unsafe(no_mangle)]
        unsafe extern "C" fn $batch_finish(
            out: *mut u8,
            outlen: usize,
            state: *const $state,
            data: *const u8,
            len: usize,
        ) {
            // SAFETY: the caller's contract.
            unsafe { $finish(out, outlen, state, data, len) }
        }

        /// Hashes the inputs `LANES` at a time; a last, partial group fills
        /// its idle lanes with copies of its first input.
        ///
        /// # Safety
        ///
        /// As for the shimeji provider's function.
        #[unsafe(no_mangle)]
        unsafe extern "C" fn $batch_finish_lanes(
            out: *const *mut u8,
            outlen: usize,
            state: *const $state,
            data: *const *const u8,
            len: usize,
            lanes: usize,
        ) {
            // SAFETY: the caller's contract.
            let (hasher, out, data) = unsafe {
                (
                    &*state.cast::<$hasher>(),
                    slice::from_raw_parts(out, lanes),
                    slice::from_raw_parts(data, lanes),
                )
            };
            for (out, data) in out.chunks($lanes).zip(data.chunks($lanes)) {
                // SAFETY: the caller's contract.
                let tails =
                    core::array::from_fn(|k| unsafe { bytes(data[k.min(data.len() - 1)], len) });
                let digests = hasher.finalize_batch(tails);
                for (out, digest) in out.iter().zip(&digests) {
                    // SAFETY: the caller's contract.
                    unsafe { out.copy_from_nonoverlapping(digest.as_ptr(), outlen) };
                }
            }
        }
    };
}

provider!(
    Lsh256_256,
    H256,
    lsh256::LANES,
    kspx_shimeji_h256_init,
    kspx_shimeji_h256_update,
    kspx_shimeji_h256_final,
    kspx_shimeji_h256_finish,
    kspx_shimeji_h256_finish_lanes,
    kspx_shimeji_batch_h256_init,
    kspx_shimeji_batch_h256_update,
    kspx_shimeji_batch_h256_final,
    kspx_shimeji_batch_h256_finish,
    kspx_shimeji_batch_h256_finish_lanes,
);

provider!(
    Lsh512_512,
    H512,
    lsh512::LANES,
    kspx_shimeji_h512_init,
    kspx_shimeji_h512_update,
    kspx_shimeji_h512_final,
    kspx_shimeji_h512_finish,
    kspx_shimeji_h512_finish_lanes,
    kspx_shimeji_batch_h512_init,
    kspx_shimeji_batch_h512_update,
    kspx_shimeji_batch_h512_final,
    kspx_shimeji_batch_h512_finish,
    kspx_shimeji_batch_h512_finish_lanes,
);
