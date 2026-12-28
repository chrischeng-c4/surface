// SPDX-License-Identifier: MIT OR Apache-2.0

//! The steps of the loops over a line that the tests of Surface watch, so that
//! they can tell that the work grows with the length of the text. Without the
//! `test-hooks` feature nothing is counted.

#[cfg(all(feature = "std", feature = "test-hooks"))]
std::thread_local! {
    static STEPS: core::cell::Cell<u64> = const { core::cell::Cell::new(0) };
    static SHAPED_FACES: core::cell::Cell<u64> = const { core::cell::Cell::new(0) };
}

/// Count `_steps` of this thread.
#[inline]
pub(crate) fn add(_steps: usize) {
    #[cfg(all(feature = "std", feature = "test-hooks"))]
    STEPS.with(|total| total.set(total.get().wrapping_add(_steps as u64)));
}

/// The steps of this thread since the last call.
#[cfg(feature = "test-hooks")]
pub(crate) fn take() -> u64 {
    #[cfg(feature = "std")]
    return STEPS.with(|total| total.replace(0));
    #[cfg(not(feature = "std"))]
    0
}

/// Count one shaped face on this thread.
#[inline]
pub(crate) fn add_shaped_face() {
    #[cfg(all(feature = "std", feature = "test-hooks"))]
    SHAPED_FACES.with(|total| total.set(total.get().wrapping_add(1)));
}

/// The faces shaped on this thread since the last call.
#[cfg(feature = "test-hooks")]
pub(crate) fn take_shaped_faces() -> u64 {
    #[cfg(feature = "std")]
    return SHAPED_FACES.with(|total| total.replace(0));
    #[cfg(not(feature = "std"))]
    0
}
