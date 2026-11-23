//! Device CMYK colors with channels in `0.0..=1.0`.

use crate::error::KernelError;

/// A validated CMYK color.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Cmyk {
    c: f32,
    m: f32,
    y: f32,
    k: f32,
}

impl Cmyk {
    /// Paper white (no ink).
    pub const WHITE: Cmyk = Cmyk {
        c: 0.0,
        m: 0.0,
        y: 0.0,
        k: 0.0,
    };

    /// Single-channel black (K100), never four-color black.
    pub const K100: Cmyk = Cmyk {
        c: 0.0,
        m: 0.0,
        y: 0.0,
        k: 1.0,
    };

    /// Validates each channel in the order c, m, y, k.
    pub fn new(c: f32, m: f32, y: f32, k: f32) -> Result<Cmyk, KernelError> {
        for (channel, value) in [('c', c), ('m', m), ('y', y), ('k', k)] {
            if !(0.0..=1.0).contains(&value) {
                return Err(KernelError::ColorOutOfRange { channel, value });
            }
        }
        Ok(Cmyk { c, m, y, k })
    }

    /// The channels as `[c, m, y, k]`.
    pub fn components(&self) -> [f32; 4] {
        [self.c, self.m, self.y, self.k]
    }
}
