//! A message for the person using the app: a key into the UI's message
//! catalog (`apps/native/console/src/lib/i18n/en/errors.ts`) and the values
//! of its `{slots}`. Errors describe themselves this way, so the UI shows
//! them in its language; their English `Display` is for logs only.

use std::fmt;

/// A catalog key and its slot values.
#[derive(Debug, Clone, PartialEq)]
pub struct Message {
    pub key: &'static str,
    pub params: Vec<(&'static str, Param)>,
}

/// The value of one `{slot}`.
#[derive(Debug, Clone, PartialEq)]
pub enum Param {
    /// Shown as is (a name, a file path, a library's own error text).
    Text(String),
    /// Formatted for the UI language.
    Number(f64),
    /// Another message (or a label), translated in turn.
    Message(Message),
}

impl Message {
    pub fn new(key: &'static str) -> Self {
        Self {
            key,
            params: Vec::new(),
        }
    }

    /// Fills `{name}` with `value`.
    #[must_use]
    pub fn with(mut self, name: &'static str, value: impl Into<Param>) -> Self {
        self.params.push((name, value.into()));
        self
    }
}

impl From<Message> for Param {
    fn from(message: Message) -> Self {
        Self::Message(message)
    }
}

impl From<String> for Param {
    fn from(text: String) -> Self {
        Self::Text(text)
    }
}

impl From<&str> for Param {
    fn from(text: &str) -> Self {
        Self::Text(text.to_owned())
    }
}

impl From<char> for Param {
    fn from(c: char) -> Self {
        Self::Text(c.to_string())
    }
}

macro_rules! number_param {
    ($($t:ty),*) => {$(
        impl From<$t> for Param {
            fn from(n: $t) -> Self {
                Self::Number(n as f64)
            }
        }
    )*};
}
number_param!(u8, u16, u32, u64, usize, i16, i32, i64, f32, f64);

/// `key {slot: value, …}`, for logs.
impl fmt::Display for Message {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.key)?;
        if self.params.is_empty() {
            return Ok(());
        }
        f.write_str(" {")?;
        for (i, (name, value)) in self.params.iter().enumerate() {
            if i > 0 {
                f.write_str(", ")?;
            }
            write!(f, "{name}: ")?;
            match value {
                Param::Text(text) => write!(f, "{text:?}")?,
                Param::Number(n) => write!(f, "{n}")?,
                Param::Message(m) => write!(f, "{m}")?,
            }
        }
        f.write_str("}")
    }
}
