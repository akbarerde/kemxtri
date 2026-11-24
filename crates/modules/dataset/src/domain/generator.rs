//! Drawing unique UIDs.

use std::collections::HashSet;

use super::{DomainError, column};

/// A source of unbiased random indexes (a CSPRNG in production).
pub(crate) trait RandomSource {
    /// A uniformly random value in `0..n` (`n` ≥ 1).
    fn index(&mut self, n: u32) -> u32;
}

/// `count` new UIDs: `prefix-` (when the prefix is not empty) and `length`
/// hexadecimal characters. UIDs for which `taken` is true, and UIDs
/// already drawn in this batch, are drawn again. Gives up with
/// [`DomainError::Exhausted`] after `count × 20` draws in all.
pub(crate) fn generate(
    prefix: &str,
    length: u32,
    count: u32,
    taken: &dyn Fn(&str) -> bool,
    rng: &mut dyn RandomSource,
) -> Result<Vec<String>, DomainError> {
    let symbols: Vec<char> = column::HEX.chars().collect();
    let n = symbols.len() as u32;
    let lead = column::lead(prefix);
    let mut drawn = HashSet::with_capacity(count as usize);
    let mut codes = Vec::with_capacity(count as usize);
    let budget = u64::from(count) * 20;
    let mut draws = 0_u64;
    while codes.len() < count as usize {
        if draws >= budget {
            return Err(DomainError::Exhausted { rows: count });
        }
        draws += 1;
        let mut code = String::with_capacity(lead.len() + length as usize);
        code.push_str(&lead);
        for _ in 0..length {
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
