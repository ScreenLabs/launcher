//! Shared pack, update manifest and file hashing primitives.
//!
//! Kept free of network, async and GUI dependencies so `xtask` builds in a few
//! seconds while still validating and serializing the exact same types that
//! `launcher` reads at runtime.

pub mod hash;
pub mod pack;
pub mod update;
