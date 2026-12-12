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

    /// Removes an argument, and returns its value if it was set.
    pub fn remove(&mut self, name: &str) -> Option<ArgValue> {
        let index = self.0.iter().position(|(n, _)| n == name)?;
        Some(self.0.remove(index).1)
    }

    /// The number of arguments.
    #[must_use]
    pub fn len(&self) -> usize {
        self.0.len()
    }

    /// The arguments, in insertion order.
    pub fn iter(&self) -> impl Iterator<Item = (&str, &ArgValue)> {
        self.into_iter()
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

impl<K: Into<String>, V: Into<ArgValue>> Extend<(K, V)> for Args {
    /// Sets each argument, replacing a previous value of the same name.
    fn extend<I: IntoIterator<Item = (K, V)>>(&mut self, iter: I) {
        for (name, value) in iter {
            self.set(name, value);
        }
    }
}

impl<K: Into<String>, V: Into<ArgValue>> FromIterator<(K, V)> for Args {
    /// The arguments, in order; a name given twice keeps its last value.
    ///
    /// ```
    /// use ramage_core::Args;
    ///
    /// let args: Args = [("gold", 12), ("iron", 3)].into_iter().collect();
    /// assert_eq!(args, Args::new().with("gold", 12).with("iron", 3));
    /// ```
    fn from_iter<I: IntoIterator<Item = (K, V)>>(iter: I) -> Self {
        let mut args = Args::new();
        args.extend(iter);
        args
    }
}

impl<'a> IntoIterator for &'a Args {
    type Item = (&'a str, &'a ArgValue);
    type IntoIter = std::iter::Map<
        std::slice::Iter<'a, (String, ArgValue)>,
        fn(&'a (String, ArgValue)) -> (&'a str, &'a ArgValue),
    >;

    fn into_iter(self) -> Self::IntoIter {
        self.0.iter().map(|(n, v)| (n.as_str(), v))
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
    fn args_are_a_collection() {
        let mut args: Args = [("a", 1), ("b", 2), ("a", 3)].into_iter().collect();
        assert_eq!(args.len(), 2);
        assert_eq!(args.get("a"), Some(&ArgValue::Integer(3)));
        args.extend([("c", "x")]);
        let names: Vec<&str> = (&args).into_iter().map(|(name, _)| name).collect();
        assert_eq!(names, ["a", "b", "c"]);
        assert_eq!(args.remove("b"), Some(ArgValue::Integer(2)));
        assert_eq!(args.remove("b"), None);
        assert_eq!(args.len(), 2);
    }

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
