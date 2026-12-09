//! The operating system's CSPRNG as the domain's random source.

use rand::RngExt;
use rand::rand_core::UnwrapErr;
use rand::rngs::SysRng;

use crate::domain::RandomSource;

/// Unbiased random indexes straight from the OS generator.
pub(crate) struct OsRandom(UnwrapErr<SysRng>);

impl OsRandom {
    pub(crate) fn new() -> Self {
        Self(UnwrapErr(SysRng))
    }
}

impl RandomSource for OsRandom {
    fn index(&mut self, n: u32) -> u32 {
        self.0.random_range(0..n)
    }
}
