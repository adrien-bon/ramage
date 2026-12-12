use std::{collections::BTreeMap, fmt};

/// Properties of an attribute, by name.
///
/// The value written right after the tag name (`[term=iron_price]`) is stored under the
/// tag name itself (`term`), like Yarn Spinner does.
pub type Properties = BTreeMap<String, Value>;

/// The value of an attribute property.
///
/// Same types as Yarn Spinner's `MarkupValue`: `3` is an integer, `2.5` a float, `true` and
/// `false` booleans, anything else (bare word or quoted) a string. There are no negative
/// numbers, as in Yarn Spinner: `[shake amp=-3]` is a syntax error. Quote the value
/// (`amp="-3"`, a string) and convert it where it is used.
///
/// ```
/// use ramage_core::{Value, parse};
///
/// let marked = parse(r#"[shake amp=3 speed=2.5 loop=true axis="x y"]!![/shake]"#).unwrap();
/// let shake = &marked.attributes()[0];
/// assert_eq!(shake.property("amp"), Some(&Value::Integer(3)));
/// assert_eq!(shake.property("speed").and_then(Value::as_f32), Some(2.5));
/// assert_eq!(shake.property("loop").and_then(Value::as_bool), Some(true));
/// assert_eq!(shake.property("axis").and_then(Value::as_str), Some("x y"));
/// ```
#[derive(Debug, Clone, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub enum Value {
    /// An integer, such as `3`.
    Integer(u32),
    /// A float, such as `2.5`.
    Float(f32),
    /// A string: a bare word (`happy`) or a quoted string (`"iron price"`).
    String(String),
    /// `true` or `false`.
    Bool(bool),
}

impl Value {
    /// The value as a number, if it is an integer or a float.
    #[must_use]
    pub fn as_f32(&self) -> Option<f32> {
        match self {
            Value::Integer(i) => Some(*i as f32),
            Value::Float(f) => Some(*f),
            _ => None,
        }
    }

    /// The value as an integer, if it is one: `3`, not `3.0`.
    #[must_use]
    pub fn as_u32(&self) -> Option<u32> {
        match self {
            Value::Integer(i) => Some(*i),
            _ => None,
        }
    }

    /// The value as a string slice, if it is a string.
    #[must_use]
    pub fn as_str(&self) -> Option<&str> {
        match self {
            Value::String(s) => Some(s),
            _ => None,
        }
    }

    /// The value as a boolean, if it is one.
    #[must_use]
    pub fn as_bool(&self) -> Option<bool> {
        match self {
            Value::Bool(b) => Some(*b),
            _ => None,
        }
    }

    /// Name of the value's type, for messages.
    #[must_use]
    pub fn type_name(&self) -> &'static str {
        match self {
            Value::Integer(_) => "integer",
            Value::Float(_) => "float",
            Value::String(_) => "string",
            Value::Bool(_) => "bool",
        }
    }
}

impl fmt::Display for Value {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Value::Integer(i) => write!(f, "{i}"),
            Value::Float(x) => write!(f, "{x}"),
            Value::String(s) => f.write_str(s),
            Value::Bool(b) => write!(f, "{b}"),
        }
    }
}

impl From<u32> for Value {
    fn from(value: u32) -> Self {
        Value::Integer(value)
    }
}

impl From<f32> for Value {
    fn from(value: f32) -> Self {
        Value::Float(value)
    }
}

impl From<bool> for Value {
    fn from(value: bool) -> Self {
        Value::Bool(value)
    }
}

impl From<String> for Value {
    fn from(value: String) -> Self {
        Value::String(value)
    }
}

impl From<&str> for Value {
    fn from(value: &str) -> Self {
        Value::String(value.to_owned())
    }
}
