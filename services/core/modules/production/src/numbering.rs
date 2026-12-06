/// Format for pilot wristband numbering. Legacy Studio codes keep their original text.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DecimalNumberFormat {
    prefix: String,
    digits: u32,
}

impl DecimalNumberFormat {
    pub fn printed_number(prefix: &str, digits: u32) -> Option<Self> {
        Self::new(prefix, digits, 6)
    }

    pub fn qr_uid(prefix: &str, digits: u32) -> Option<Self> {
        Self::new(prefix, digits, 10)
    }

    fn new(prefix: &str, digits: u32, max_digits: u32) -> Option<Self> {
        if prefix.len() > 4
            || !prefix.bytes().all(|byte| byte.is_ascii_alphanumeric())
            || !(1..=max_digits).contains(&digits)
        {
            return None;
        }
        Some(Self {
            prefix: prefix.to_ascii_uppercase(),
            digits,
        })
    }

    /// The prefix in capitals.
    pub fn prefix(&self) -> &str {
        &self.prefix
    }

    pub fn capacity(&self) -> u64 {
        10_u64.pow(self.digits)
    }

    /// Last value in a nonempty consecutive range that fits the selected width.
    pub fn last_number(&self, first: u64, quantity: u64) -> Option<u64> {
        first
            .checked_add(quantity.checked_sub(1)?)
            .filter(|&last| last < self.capacity())
    }

    pub fn code(&self, number: u64) -> Option<String> {
        (number < self.capacity()).then(|| {
            let width = self.digits as usize;
            format!("{}{number:0width$}", self.prefix)
        })
    }

    /// Match the complete code, including its exact prefix and numeric width.
    pub fn contains_code(&self, code: &str) -> bool {
        code.strip_prefix(&self.prefix).is_some_and(|suffix| {
            suffix.len() == self.digits as usize && suffix.bytes().all(|byte| byte.is_ascii_digit())
        })
    }
}
