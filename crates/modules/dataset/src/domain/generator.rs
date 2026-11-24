//! Drawing random codes that were never issued before.

use std::collections::HashSet;

use super::{DomainError, QrFormat};

/// A source of unbiased random indexes (a CSPRNG in production).
pub(crate) trait RandomSource {
    /// A uniformly random value in `0..n` (`n` ≥ 1).
    fn index(&mut self, n: u32) -> u32;
}

/// `count` new codes in `format`. Codes for which `taken` is true, and
/// codes already drawn in this batch, are drawn again. Gives up with
/// [`DomainError::Exhausted`] after `count × 20` draws in all.
pub(crate) fn generate(
    format: &QrFormat,
    count: u32,
    taken: &dyn Fn(&str) -> bool,
    rng: &mut dyn RandomSource,
) -> Result<Vec<String>, DomainError> {
    let symbols: Vec<char> = format.charset.symbols().chars().collect();
    let n = symbols.len() as u32;
    let mut drawn = HashSet::with_capacity(count as usize);
    let mut codes = Vec::with_capacity(count as usize);
    let budget = u64::from(count) * 20;
    let mut draws = 0_u64;
    while codes.len() < count as usize {
        if draws >= budget {
            return Err(DomainError::Exhausted { needed: count });
        }
        draws += 1;
        let mut code = String::with_capacity(format.text_len());
        code.push_str(&format.prefix);
        for _ in 0..format.length {
            code.push(symbols[rng.index(n) as usize]);
        }
        if drawn.contains(&code) || taken(&code) {
            continue;
        }
        drawn.insert(code.clone());
        codes.push(code);
    }
    Ok(codes)
}
