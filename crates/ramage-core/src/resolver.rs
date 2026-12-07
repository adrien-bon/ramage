use std::borrow::Cow;

use crate::escape;

/// A value passed to a localized message.
#[derive(Debug, Clone, PartialEq)]
pub enum ArgValue {
    /// A string, escaped by [`Args::escaped`] before insertion.
    String(String),
    /// A number, formatted by the localization engine (plural rules apply).
    Number(f64),
}

impl std::fmt::Display for ArgValue {
    /// Strings as is, whole numbers without a decimal part (`18`, not `18.0`).
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            ArgValue::String(s) => f.write_str(s),
            ArgValue::Number(n) if n.fract() == 0.0 && n.abs() < 1e15 => write!(f, "{}", *n as i64),
            ArgValue::Number(n) => write!(f, "{n}"),
        }
    }
}

macro_rules! number_from {
    ($($t:ty),*) => {$(
        impl From<$t> for ArgValue {
            fn from(value: $t) -> Self {
                ArgValue::Number(value as f64)
            }
        }
    )*};
}
number_from!(i8, i16, i32, i64, u8, u16, u32, u64, usize, isize, f32, f64);

impl From<String> for ArgValue {
    fn from(value: String) -> Self {
        ArgValue::String(value)
    }
}

impl From<&str> for ArgValue {
    fn from(value: &str) -> Self {
        ArgValue::String(value.to_owned())
    }
}

/// Named arguments of a localized message, in insertion order.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Args(Vec<(String, ArgValue)>);

impl Args {
    /// No argument.
    pub fn new() -> Self {
        Self::default()
    }

    /// Adds (or replaces) an argument.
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
    pub fn get(&self, name: &str) -> Option<&ArgValue> {
        self.0.iter().find(|(n, _)| n == name).map(|(_, v)| v)
    }

    /// The arguments, in insertion order.
    pub fn iter(&self) -> impl Iterator<Item = (&str, &ArgValue)> {
        self.0.iter().map(|(n, v)| (n.as_str(), v))
    }

    /// Whether there is no argument.
    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    /// The same arguments with every string [`escape`]d, ready to be inserted into a message
    /// that will be parsed: a value cannot inject tags.
    pub fn escaped(&self) -> Args {
        Args(
            self.0
                .iter()
                .map(|(name, value)| {
                    let value = match value {
                        ArgValue::String(s) => match escape(s) {
                            Cow::Borrowed(_) => value.clone(),
                            Cow::Owned(s) => ArgValue::String(s),
                        },
                        ArgValue::Number(_) => value.clone(),
                    };
                    (name.clone(), value)
                })
                .collect(),
        )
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
