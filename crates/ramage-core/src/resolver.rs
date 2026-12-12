use std::borrow::Cow;

use crate::escape;

/// A value passed to a localized message.
#[derive(Debug, Clone, PartialEq)]
pub enum ArgValue {
    /// A string, escaped by [`Args::escaped`] before insertion.
    String(String),
    /// An integer, kept exact (plural rules apply).
    Integer(i64),
    /// A number, formatted by the localization engine (plural rules apply).
    Number(f64),
    /// `true` or `false`, inserted as text (Fluent selectors match `[true]` and `[false]`).
    Bool(bool),
}

impl std::fmt::Display for ArgValue {
    /// Strings as is, whole numbers without a decimal part (`18`, not `18.0`).
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            ArgValue::String(s) => f.write_str(s),
            ArgValue::Integer(i) => write!(f, "{i}"),
            ArgValue::Number(n) if n.fract() == 0.0 && n.abs() < 1e15 => write!(f, "{}", *n as i64),
            ArgValue::Number(n) => write!(f, "{n}"),
            ArgValue::Bool(b) => write!(f, "{b}"),
        }
    }
}

macro_rules! integer_from {
    ($($t:ty),*) => {$(
        impl From<$t> for ArgValue {
            fn from(value: $t) -> Self {
                ArgValue::Integer(value.into())
            }
        }
    )*};
}
integer_from!(i8, i16, i32, i64, u8, u16, u32);

macro_rules! wide_integer_from {
    ($($t:ty),*) => {$(
        impl From<$t> for ArgValue {
            /// Exact up to `i64::MAX`, a [`ArgValue::Number`] beyond.
            fn from(value: $t) -> Self {
                match i64::try_from(value) {
                    Ok(value) => ArgValue::Integer(value),
                    Err(_) => ArgValue::Number(value as f64),
                }
            }
        }
    )*};
}
wide_integer_from!(u64, usize, isize, i128, u128);

impl From<f32> for ArgValue {
    fn from(value: f32) -> Self {
        ArgValue::Number(value.into())
    }
}

impl From<f64> for ArgValue {
    fn from(value: f64) -> Self {
        ArgValue::Number(value)
    }
}

impl From<bool> for ArgValue {
    fn from(value: bool) -> Self {
        ArgValue::Bool(value)
    }
}

impl From<char> for ArgValue {
    fn from(value: char) -> Self {
        ArgValue::String(value.into())
    }
}

impl From<String> for ArgValue {
    fn from(value: String) -> Self {
        ArgValue::String(value)
    }
}

impl From<&String> for ArgValue {
    fn from(value: &String) -> Self {
        ArgValue::String(value.clone())
    }
}

impl From<&str> for ArgValue {
    fn from(value: &str) -> Self {
        ArgValue::String(value.to_owned())
    }
}

impl From<Cow<'_, str>> for ArgValue {
    fn from(value: Cow<'_, str>) -> Self {
        ArgValue::String(value.into_owned())
    }
}

/// Named arguments of a localized message, in insertion order.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Args(Vec<(String, ArgValue)>);

impl Args {
    /// No argument.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Adds (or replaces) an argument.
    #[must_use]
    pub fn with(mut self, name: impl Into<String>, value: impl Into<ArgValue>) -> Self {
        self.set(name, value);
        self
    }

    /// Sets an argument, replacing a previous value of the same name.
    pub fn set(&mut self, name: impl Into<String>, value: impl Into<ArgValue>) {
        let name = name.into();
        let value = value.into();
        match self.0.iter_mut().find(|(n, _)| *n == name) {
            Some(entry) => entry.1 = value,
            None => self.0.push((name, value)),
        }
    }

    /// An argument by name.
    #[must_use]
    pub fn get(&self, name: &str) -> Option<&ArgValue> {
        self.0.iter().find(|(n, _)| n == name).map(|(_, v)| v)
    }

    /// The arguments, in insertion order.
    pub fn iter(&self) -> impl Iterator<Item = (&str, &ArgValue)> {
        self.0.iter().map(|(n, v)| (n.as_str(), v))
    }

    /// Whether there is no argument.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    /// The same arguments with every string [`escape`]d, ready to be inserted into a message
    /// that will be parsed: a value cannot inject tags. Borrowed when no string needs it (the
    /// usual case), so that nothing is copied.
    ///
    /// ```
    /// use std::borrow::Cow;
    /// use ramage_core::{ArgValue, Args};
    ///
    /// let args = Args::new().with("name", "[b]Ada[/b]").with("gold", 3);
    /// assert_eq!(args.escaped().get("name"), Some(&ArgValue::from(r"\[b\]Ada\[/b\]")));
    /// assert!(matches!(Args::new().with("name", "Ada").escaped(), Cow::Borrowed(_)));
    /// ```
    #[must_use]
    pub fn escaped(&self) -> Cow<'_, Args> {
        let needs_escape =
            |value: &ArgValue| matches!(value, ArgValue::String(s) if s.contains(['[', ']', '\\']));
        if !self.0.iter().any(|(_, value)| needs_escape(value)) {
            return Cow::Borrowed(self);
        }
        Cow::Owned(Args(
            self.0
                .iter()
                .map(|(name, value)| {
                    let value = match value {
                        ArgValue::String(s) => ArgValue::String(escape(s).into_owned()),
                        _ => value.clone(),
                    };
                    (name.clone(), value)
                })
                .collect(),
        ))
    }
}

/// Source of localized strings: the only point of contact with a localization crate.
///
/// The returned string still contains its markup; string arguments must have been inserted
/// escaped (see [`Args::escaped`]).
pub trait TextResolver: Send + Sync + 'static {
    /// The string for `key` in the active language, with `args` inserted.
    fn resolve(&self, key: &str, args: &Args) -> Option<String>;

    /// A number that changes when the strings change without the resolver being replaced, so
    /// that resolved texts are rebuilt. Resolvers rebuilt on every change (the usual case:
    /// installing a new resolver already rebuilds the texts) keep the default, 0.
    fn revision(&self) -> u64 {
        0
    }
}

/// A resolver that knows no key: for applications that only use literal texts.
#[derive(Debug, Clone, Copy, Default)]
pub struct NullResolver;

impl TextResolver for NullResolver {
    fn resolve(&self, _key: &str, _args: &Args) -> Option<String> {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn conversions_keep_integers_exact() {
        assert_eq!(ArgValue::from(42u8), ArgValue::Integer(42));
        assert_eq!(ArgValue::from(-3i32), ArgValue::Integer(-3));
        let big = (1u64 << 53) + 1;
        assert_eq!(ArgValue::from(big).to_string(), big.to_string());
        assert_eq!(ArgValue::from(u64::MAX), ArgValue::Number(u64::MAX as f64));
        assert_eq!(ArgValue::from(2.5f32).to_string(), "2.5");
        assert_eq!(ArgValue::from(18.0).to_string(), "18");
        assert_eq!(ArgValue::from(true).to_string(), "true");
        assert_eq!(ArgValue::from('x'), ArgValue::String("x".into()));
        assert_eq!(
            ArgValue::from(Cow::Borrowed("a")),
            ArgValue::String("a".into())
        );
        assert_eq!(
            ArgValue::from(&String::from("a")),
            ArgValue::String("a".into())
        );
    }
}
